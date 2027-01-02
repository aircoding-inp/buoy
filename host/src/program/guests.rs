//! Plugins by others: from a file, from a repository on GitHub, or from the community's list. How each comes in, what the player sees
//! before that, and how it goes away.
//!
//! One at a time: it is fetched, looked through and shown, and only then the player says whether it may stay. A new version that does
//! nothing more than the one before needs no second word.

use super::*;
use crate::community::{Community, Entry, Stop};
use crate::github;
use crate::host::safely;
use crate::package::{self, Bad};
use crate::shop::{self, List};

/// How often GitHub is asked for later versions of what was imported.
const ASK: Duration = Duration::from_secs(6 * 3600);
const TELL_MS: Duration = Duration::from_millis(120);

/// Looked through, and not yet there.
pub struct Package { files: package::Files, whole: Whole, from: Via, repo: String, print: String }
/// `far`: it may work with a file that somebody else has fetched.
pub struct Fault { say: String, why: String, far: bool }
impl std::convert::From<Bad> for Fault { fn from(b: Bad) -> Fault { Fault { far: b.say == github::NO_WAY, say: b.say.into(), why: b.why } } }

pub enum Got {
    Community(Result<(Community, Vec<u8>), String>),
    /// Of the one with this number.
    Coming(u64, u64),
    Here(u64, Result<Box<Package>, Fault>),
    /// Later versions on GitHub, by the plugins' ids.
    Later(BTreeMap<String, String>),
    /// Pictures of those on the community's list; why the last failed one did.
    Covers(Option<String>),
}

/// The one that is coming in.
struct Now { number: u64, /// What the player has asked for, in his words or by its name.
    what: String, bytes: u64, size: u64, package: Option<Package>, fault: Option<Fault> }

#[derive(Default)]
pub(super) struct Guests { list: Community, looks: bool, why: Option<String>, number: u64, now: Option<Now>, later: BTreeMap<String, String>, asked: Option<Instant>, /// The plaza was opened; its pictures are being fetched.
    seen: bool, paints: bool }

/// The part of it that the player reads.
fn shown(d: &Deeds) -> Value {
    let whose: BTreeSet<String> = d.from.iter().map(|a| package::whose(a)).collect();
    json!({ "keys": d.keys, "from": whose })
}

impl Program {
    fn community_file(&self) -> PathBuf { self.world.data.join("community.json") }
    pub(super) fn remember_guests(&mut self) {
        if let Some(a) = &self.world.community && let Ok(c) = std::fs::read(self.community_file()).map_err(|e| e.to_string()).and_then(|b| Community::read(&b, &a.key)) { self.guests.list = c; }
    }
    /// Whether it was taken off the lists, and why. Ours may stop any, the community's only what came through it.
    pub(super) fn stopped(&self, id: &str, o: &Origin) -> Option<String> {
        if o.from == Via::Ours { return None; }
        Stop::meets(&self.known().stopped, id, &o.print).or_else(|| Stop::meets(&self.guests.list.stopped, id, &o.print).filter(|_| o.from == Via::Community))
    }

    // ---- what there is to have

    /// Together with the shop's own list.
    pub(super) fn look_guests(&mut self) {
        if self.guests.looks { return; }
        let (Some(at), Ok(net)) = (self.world.community.clone(), (self.world.net)()) else { return };
        let line = self.line.clone();
        self.guests.looks = true;
        std::thread::spawn(move || line.tell(Msg::Guest(Got::Community(safely(|| shop::look::<Community>(&at, &*net)).unwrap_or_else(|| Err("a mistake of the program".into()))))));
    }
    /// The player looks at the plaza: whether those that were imported have something later.
    pub(super) fn ask_later(&mut self) {
        if self.world.phone || self.guests.asked.is_some_and(|a| a.elapsed() < ASK) { return; }
        let all: Vec<(String, String, String)> = self.plugins.iter().filter(|p| p.1.origin.from == Via::Import && !p.1.origin.repo.is_empty()).filter_map(|(id, f)| Some((id.clone(), f.origin.repo.clone(), f.is.as_ref().ok()?.is.version.clone()))).collect();
        let Ok(net) = (self.world.net)() else { return };
        self.guests.asked = Some(Instant::now());
        if all.is_empty() { return; }
        let line = self.line.clone();
        std::thread::spawn(move || {
            let later = safely(|| all.into_iter().filter_map(|(id, repo, has)| github::latest(&*net, &repo).ok().and_then(|l| l.version().filter(|v| shop::later(v, &has)).map(|v| (id, v.to_string())))).collect());
            line.tell(Msg::Guest(Got::Later(later.unwrap_or_default())));
        });
    }


    // ---- their pictures

    fn covers(&self) -> PathBuf { self.world.data.join("covers") }
    /// Of those that are not there yet, once the player looks. Those that no list has any more go.
    pub(super) fn fetch_covers(&mut self) {
        self.guests.seen = true;
        let (Some(at), false) = (&self.world.community, self.guests.paints) else { return };
        let (list, folder) = (&self.guests.list, self.covers());
        let all: BTreeSet<&str> = list.plugins.iter().filter_map(|e| Some(e.cover.as_ref()?.sha256.as_str())).collect();
        for f in std::fs::read_dir(&folder).into_iter().flatten().flatten() { if !all.contains(f.file_name().to_string_lossy().as_ref()) { let _ = std::fs::remove_file(f.path()); } }
        let lack: Vec<(Vec<String>, String)> = list.plugins.iter().filter(|e| !self.plugins.contains_key(&e.id) && (!self.world.phone || e.phone)).filter_map(|e| e.cover.as_ref()).filter(|c| !folder.join(&c.sha256).exists()).map(|c| (list.from(at, &c.at), c.sha256.clone())).collect();
        let (false, Ok(net)) = (lack.is_empty(), (self.world.net)()) else { return };
        let line = self.line.clone();
        self.guests.paints = true;
        std::thread::spawn(move || {
            let mut why = None;
            for (from, sha) in lack {
                let got = from.iter().find_map(|url| net.get(url, &mut |_| ()).ok().filter(|b| package::print(b) == sha));
                match got { Some(b) => if let Err(e) = files::put(&folder.join(&sha), &b) { why = Some(e); }, None => why = Some(format!("{}: not the picture on the list", from.first().map_or("", |f| f))) }
            }
            line.tell(Msg::Guest(Got::Covers(why)));
        });
    }
    /// The page's name for its picture: the one in its folder, or the one from the list.
    fn cover(&self, id: &str, folder: Option<&Path>, of: Option<&Entry>) -> Option<String> {
        let (name, file) = match folder {
            Some(at) => { let file = at.join(package::cover(|n| at.join(n).is_file())?); (format!("cover-{id}-{}", file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()), file) }
            None => { let sha = &of?.cover.as_ref()?.sha256; (format!("cover-{sha}"), self.covers().join(sha)) }
        };
        if !file.is_file() { return None; }
        self.shelve(&name, file);
        Some(name)
    }

    // ---- coming in

    pub(super) fn guest_order(&mut self, open: &mut Option<Open>, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        match t("do") {
            "add" => { self.usage_not_this(); self.begin_guest(v) }
            "accept" => {
                let Some(p) = self.guests.now.as_mut().and_then(|n| n.package.take()) else { return Ok(()) };
                self.guests.now = None;
                self.usage_not_this();
                self.settle_guest(open, p)
            }
            // What is still being fetched for it finds nobody there.
            "refuse" => { self.guests.now = None; Ok(()) }
            _ => Ok(()),
        }
    }
    /// `file`: of the player's; `repo`: what he has typed; `community`: an id on that list; `id`: one that is there, for its later version.
    fn begin_guest(&mut self, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().filter(|t| !t.is_empty());
        self.guests.number += 1;
        let number = self.guests.number;
        let begun = |what: &str, size: u64| Now { number, what: what.into(), bytes: 0, size, package: None, fault: None };
        let bad = |what: &str, say: &str| Now { fault: Some(Fault { say: say.into(), why: String::new(), far: false }), ..begun(what, 0) };
        let there = t("id").and_then(|i| self.plugins.get(i));
        let entry = t("community").or(t("id").filter(|_| there.is_some_and(|f| f.origin.from == Via::Community))).and_then(|i| self.guests.list.plugin(i)).cloned();
        let repo = there.map(|f| f.origin.repo.clone()).filter(|r| !r.is_empty()).or(t("repo").and_then(github::repo));
        // Of a plugin that is there the player agrees to its own repository only, wherever GitHub sends us.
        let same = there.is_some();
        let work: Box<dyn FnOnce(&dyn Net, &mut dyn FnMut(u64)) -> Result<Package, Fault> + Send> = if let Some(e) = entry {
            let Some(at) = &self.world.community else { return Ok(()) };
            if !e.fits() { self.guests.now = Some(bad(&e.name, "先更新 Buoy")); return Ok(()); }
            let from = self.guests.list.from(at, &e.at);
            self.guests.now = Some(begun(&e.name, e.size));
            Box::new(move |net, so_far| community(net, &from, &e, so_far))
        } else if let Some(f) = t("file").map(PathBuf::from) {
            self.guests.now = Some(begun(&name(&f), 0));
            Box::new(move |_, _| {
                let long = f.metadata().map_err(|e| Fault { say: "文件打不开".into(), why: e.to_string(), far: false })?.len();
                if long > package::MOST as u64 { return Err(Bad { say: "这个插件包太大", why: format!("{long} bytes") }.into()); }
                opened(&std::fs::read(&f).map_err(|e| Fault { say: "文件打不开".into(), why: e.to_string(), far: false })?, Via::Import, "")
            })
        } else if self.world.phone { return Ok(()) } else if let Some(r) = repo {
            self.guests.now = Some(begun(&r, 0));
            Box::new(move |net, so_far| {
                let l = github::latest(net, &r)?;
                if same && !l.repo.eq_ignore_ascii_case(&r) { return Err(Fault { say: format!("仓库已经搬到 {}，要重新导入", l.repo), why: r, far: false }); }
                let p = opened(&github::package(net, &l, so_far)?, Via::Import, &l.repo)?;
                // What the player sees comes from the package; a release that is called otherwise is a mistake, or meant to mislead.
                if l.version() != Some(&p.whole.is.version) { return Err(Fault { say: format!("发布的标签 {} 和插件的版本 {} 对不上", l.tag.chars().take(30).collect::<String>(), p.whole.is.version), why: l.repo, far: false }); }
                Ok(p)
            })
        } else { self.guests.now = Some(bad(t("repo").unwrap_or_default(), "这不是 GitHub 仓库的地址")); return Ok(()) };
        let (net, line) = ((self.world.net)()?, self.line.clone());
        std::thread::spawn(move || {
            let mut told = Instant::now();
            let done = safely(|| work(&*net, &mut |n| if told.elapsed() >= TELL_MS { told = Instant::now(); line.tell(Msg::Guest(Got::Coming(number, n))); }));
            line.tell(Msg::Guest(Got::Here(number, done.unwrap_or_else(|| Err(Fault { say: "这个插件包读不出来".into(), why: "a mistake of the program".into(), far: false })).map(Box::new))));
        });
        Ok(())
    }
    pub(super) fn guest(&mut self, open: &mut Option<Open>, g: Got) -> Result<(), String> {
        match g {
            Got::Community(r) => {
                self.guests.looks = false;
                self.world.journal.say(|| match &r { Ok((c, _)) => format!("the community has list {}", c.serial), Err(e) => format!("! the community's list: {e}") });
                match r {
                    Ok((c, text)) => { self.guests.why = None; if c.serial >= self.guests.list.serial { files::put(&self.community_file(), &text).map_err(|e| self.unsaved("the community's list", e))?; self.guests.list = c; } }
                    Err(e) => self.guests.why = Some(e),
                }
                self.scan_again(open);
                if self.guests.seen { self.fetch_covers(); }
            }
            Got::Covers(why) => { self.guests.paints = false; if let Some(e) = why { self.world.journal.say(|| format!("! a picture of the community: {e}")); } }
            Got::Later(all) => self.guests.later = all,
            Got::Coming(n, bytes) => if let Some(now) = self.guests.now.as_mut().filter(|w| w.number == n) { now.bytes = bytes; },
            Got::Here(n, r) => {
                if self.guests.now.as_ref().is_none_or(|w| w.number != n) { return Ok(()); }
                let r = r.and_then(|p| match self.no_room(&p) { Some(say) => Err(Fault { say, why: p.whole.is.id.clone(), far: false }), None => Ok(*p) });
                match r {
                    // Nothing in it that he has not agreed to with the one before.
                    Ok(p) if self.plugins.get(&p.whole.is.id).is_some_and(|f| f.is.is_ok() && f.origin.from == p.from && Deeds::of(&p.whole).new_to(&f.origin.deeds).is_empty()) && !p.repo.is_empty() => { self.guests.now = None; return self.settle_guest(open, p); }
                    Ok(p) => if let Some(w) = &mut self.guests.now { w.package = Some(p); },
                    Err(f) => {
                        self.world.journal.say(|| format!("! a plugin of others: {}: {}", f.say, f.why));
                        if let Some(w) = &mut self.guests.now { w.fault = Some(f); }
                    }
                }
            }
        }
        Ok(())
    }
    /// Why it cannot come in beside what is there.
    fn no_room(&self, p: &Package) -> Option<String> {
        let m = &p.whole.is;
        let o = Origin { from: p.from, repo: p.repo.clone(), print: p.print.clone(), ..Origin::default() };
        if let Some(why) = self.stopped(&m.id, &o) { return Some(format!("这个插件已下架：{why}")); }
        // A file takes the place of whichever is there: that is how an author tries what he has made.
        if let Some(f) = self.plugins.get(&m.id) && let Ok(old) = &f.is && !p.repo.is_empty() && f.origin.line() != o.line() { return Some(format!("已经有一个叫 {} 的插件「{}」，先删除它", m.id, old.is.name)); }
        self.not_beside(&p.whole, &o, &Taken::listed(self.known()))
    }
    fn settle_guest(&mut self, open: &mut Option<Open>, p: Package) -> Result<(), String> {
        // Something else may have come meanwhile.
        if let Some(e) = self.no_room(&p) { return Err(e); }
        let id = p.whole.is.id.clone();
        let old = self.plugins.get(&id).filter(|f| f.is.is_ok()).map(|f| (f.folder.clone(), f.origin.clone()));
        let new = self.world.data.join("new").join(format!("guest-{id}"));
        let _ = std::fs::remove_dir_all(&new);
        for (n, b) in &p.files { files::put(&new.join(n), b).map_err(|e| self.unsaved("a plugin of others", e))?; }
        // Something that is no plugin, or cannot be used, may lie where it would go.
        let to = old.as_ref().map(|o| o.0.clone()).unwrap_or_else(|| std::iter::once(id.clone()).chain((2..).map(|n| format!("{id}-{n}"))).map(|n| self.world.plugins.join(n)).find(|f| !f.exists()).unwrap_or_default());
        let repo = if p.repo.is_empty() { old.as_ref().map(|o| o.1.repo.clone()).unwrap_or_default() } else { p.repo.clone() };
        let origin = Origin { from: p.from, repo, print: p.print.clone(), since: old.as_ref().map_or_else(now_ms, |o| o.1.since), deeds: Deeds::of(&p.whole) };
        self.leave(open, &id);
        let done = shop::put_folder(&new, &to).and_then(|()| self.settled(&id, &origin));
        self.guests.later.remove(&id);
        self.scan_again(open);
        self.take_seat(open, &id);
        done.map_err(|e| self.instead("没装上，再试一次", &id, e))?;
        self.world.journal.say(|| format!("{id} {} is there, {:?} {}", p.whole.is.version, origin.from, origin.print));
        Ok(())
    }

    // ---- what is there

    pub(super) fn forget_guest(&mut self, id: &str) { self.guests.later.remove(id); }
    /// Those that were taken off a list run no longer, also in a game that is guided just now.
    pub(super) fn stop_guests(&mut self, open: &mut Option<Open>) {
        let gone: Vec<String> = open.iter().flat_map(|o| o.seats.keys()).filter(|p| self.whole(p).is_none()).cloned().collect();
        for id in gone { self.leave(open, &id); }
    }

    // ---- what the page knows

    pub(super) fn guests(&self) -> Value {
        let g = &self.guests;
        let mut all: Vec<Value> = self.plugins.iter().filter(|p| p.1.origin.from != Via::Ours).filter_map(|(id, f)| {
            let w = f.is.as_ref().ok()?;
            let m = &w.is;
            let listed = g.list.plugin(id).filter(|_| f.origin.from == Via::Community).filter(|e| shop::later(&e.version, &m.version));
            let new = listed.map(|e| e.version.clone()).or_else(|| g.later.get(id).filter(|v| shop::later(v, &m.version)).cloned());
            Some(json!({ "id": id, "name": m.name, "author": m.author, "about": m.about, "tags": m.tags, "cover": self.cover(id, Some(&f.folder), None), "version": m.version, "community": f.origin.from == Via::Community, "repo": f.origin.repo, "there": true, "new": new, "game": w.game().id, "on": self.is_on(id), "does": shown(&Deeds::of(w)) }))
        }).collect();
        let taken = Taken::listed(self.known());
        for e in g.list.plugins.iter().filter(|e| !self.plugins.contains_key(&e.id) && !taken.plugins.contains(&e.id) && (!self.world.phone || e.phone)) {
            // One from before 0.4.0 that goes on from what another says: it could not run.
            let Some((game, _)) = &e.deeds.game else { continue };
            all.push(json!({ "id": e.id, "name": e.name, "author": e.author, "about": e.about, "tags": e.tags, "cover": self.cover(&e.id, None, Some(e)), "version": e.version, "community": true, "repo": e.repo, "there": false, "size": e.size, "game": game, "on": false, "does": shown(&e.deeds) }));
        }
        json!({ "all": all, "why": g.why, "now": g.now.as_ref().map(|n| json!({ "what": n.what, "done": if n.size > 0 { Some((n.bytes as f64 / n.size as f64).min(1.0)) } else { None },
            "fault": n.fault.as_ref().map(|f| json!({ "say": f.say, "why": f.why, "far": f.far })), "card": n.package.as_ref().map(|p| self.card(p)) })) })
    }
    /// What it does, as it says itself: what the player has to know before it comes in. `new`: only what is new, if it is there already.
    fn card(&self, p: &Package) -> Value {
        let (m, all) = (&p.whole.is, Deeds::of(&p.whole));
        let old = self.plugins.get(&m.id).filter(|f| f.is.is_ok());
        let new = old.map(|f| all.new_to(&f.origin.deeds));
        let g = p.whole.game();
        let game = self.known().game(&g.id).map(|g| g.name.clone()).or(g.name.clone()).unwrap_or(p.whole.face().name.clone());
        json!({ "id": m.id, "name": m.name, "author": m.author, "about": m.about, "version": m.version, "home": m.home, "repo": p.repo, "community": p.from == Via::Community,
            "old": old.and_then(|f| f.is.as_ref().ok()).map(|w| &w.is.version), "game": game, "does": shown(&all), "new": new.as_ref().map(shown) })
    }
}

fn opened(zip: &[u8], from: Via, repo: &str) -> Result<Package, Fault> {
    let files = package::open(zip)?;
    let whole = package::check(&files, For::Player)?;
    package::runs(&files, &whole).map_err(|why| Bad { say: "这个插件包读不出来", why })?;
    let print = crate::origins::print(whole.files().iter().map(|n| &files[n][..]));
    Ok(Package { files, whole, from, repo: repo.into(), print })
}
fn community(net: &dyn Net, from: &[String], e: &Entry, so_far: &mut dyn FnMut(u64)) -> Result<Package, Fault> {
    let mut why = "no address".to_string();
    for url in from {
        match net.get(url, so_far) {
            Ok(b) if seal::hex(&Sha256::digest(&b)) == e.sha256 => {
                let p = opened(&b, Via::Community, &e.repo)?;
                // The list says what was looked through.
                if p.whole.is.id != e.id || p.whole.is.version != e.version { return Err(Fault { say: "这个插件包和名单对不上".into(), why: format!("{} {}", p.whole.is.id, p.whole.is.version), far: false }); }
                return Ok(p);
            }
            Ok(_) => why = format!("{url}: another file than the list says"),
            Err(e) => why = format!("{url}: {e}"),
        }
    }
    Err(Fault { say: "没下完".into(), why, far: false })
}
