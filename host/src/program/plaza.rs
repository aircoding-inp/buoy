//! The plaza: which plugins there are for which game, getting, renewing and removing them, and the program itself.
//!
//! Each plugin belongs to one game and is fetched, renewed, switched off and removed by itself.

use super::*;
use crate::shop::{self, Address, Index, News, Task};

/// How old the list may get before it is looked for again, by itself and when the player opens the plaza.
const OLD_MS: u64 = 6 * 3600 * 1000;
const STALE: Duration = Duration::from_secs(300);
/// What the program itself is called among all that is fetched.
const SELF: &str = "";
/// Its folder beside those of the plugins, while it is being fetched.
const PROGRAM: &str = "program";
/// Begins what is said of a new program that has come and could not take the old one's place; the page knows it.
const UNPLACED: &str = "not put: ";

#[derive(Default)]
pub(super) struct Shop {
    list: Index,
    looks: bool,
    why: Option<String>,
    looked: Option<Instant>,
    tasks: Option<Sender<Task>>,
    /// How many bytes are there of all that is being fetched, and of how many; and why something did not come.
    work: BTreeMap<String, (u64, u64)>,
    faults: BTreeMap<String, String>,
    /// Plugins whose data is being asked for again, and why that failed.
    data: BTreeMap<String, Option<String>>,
    /// The file with the picture of each game, those that are being fetched, and whether that was begun in this run.
    art: BTreeMap<String, String>,
    paints: BTreeSet<String>,
    painted: bool,
}
impl Shop { /// Where the list wants what players send, or nothing.
    pub(super) fn feedback(&self) -> &str { &self.list.feedback }
    pub(super) fn commons(&self) -> (&str, &str) { (&self.list.commons, &self.list.commons_key) } }
/// How old data that changes in place may get.
const DATA_OLD: Duration = Duration::from_secs(24 * 3600);

fn version() -> &'static str { env!("CARGO_PKG_VERSION") }

/// Takes out of what a plugin has kept what can be fetched or made again.
fn lighten(state: &Path) {
    for part in std::fs::read_dir(state).into_iter().flatten().flatten().map(|f| f.path()) {
        let _ = std::fs::remove_dir_all(part.join("data"));
        let _ = std::fs::remove_file(part.join("compiled.bin"));
    }
}

impl Program {
    fn file(&self) -> PathBuf { self.world.data.join("shop.json") }
    /// What was known the last time.
    pub(super) fn remember(&mut self) {
        if let Ok(i) = std::fs::read(self.file()).map_err(|e| e.to_string()).and_then(|b| Index::read(&b, &self.world.shop.key)) { self.shop.list = i; }
        for f in std::fs::read_dir(self.pictures()).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()) {
            let Some((game, which)) = f.rsplit_once('-').filter(|n| n.1.len() == 8 && !n.1.contains('.')) else { continue };
            if self.listed(game, which).is_some() || !self.shop.art.contains_key(game) { self.shop.art.insert(game.into(), f); }
        }
        if let Some(p) = &self.world.program { shop::clean(p); }
        // What a download that broke off has left waits there for the next one.
        for f in std::fs::read_dir(self.world.data.join("new")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(if n == PROGRAM { self.program_newer() } else { self.shop.list.plugin(&n).is_some() }) { let _ = std::fs::remove_dir_all(f.path()); }
        }
        // What another plugin of the same name has kept waits for that one to come back, but not what it had fetched: see `change_hands`.
        for of in std::fs::read_dir(self.world.data.join("aside")).into_iter().flatten().flatten() { for f in std::fs::read_dir(of.path()).into_iter().flatten().flatten() { lighten(&f.path()); } }
    }
    fn task(&mut self, t: Task) -> Result<(), String> {
        if self.shop.tasks.is_none() {
            let (line, net, at): (Line, _, Address) = (self.line.clone(), (self.world.net)()?, self.world.shop.clone());
            self.shop.tasks = Some(shop::worker(at, net, move |n| line.tell(Msg::Shop(n))));
        }
        self.shop.tasks.as_ref().and_then(|s| s.send(t).ok()).ok_or_else(|| { self.shop.tasks = None; "没能开始下载，重试一次".to_string() })
    }

    // ---- pictures of the games, by their makers

    fn pictures(&self) -> PathBuf { self.world.data.join("pictures") }
    fn listed(&self, game: &str, which: &str) -> Option<&shop::Art> { self.shop.list.game(game)?.art.iter().find(|a| a.name() == which) }
    /// Each on a thread of its own: a slow server holds up neither the others nor a plugin. One that is there stays until the list has
    /// others. A phone fetches none of a game that it does not offer.
    fn fetch_art(&mut self) {
        let there = |g: &shop::Game| self.shop.art.get(&g.id).and_then(|f| self.listed(&g.id, f.rsplit_once('-')?.1)).is_some();
        let lack: Vec<(String, Vec<shop::Art>)> = self.shop.list.games.iter().filter(|g| (!self.world.phone || self.on_phones(&g.id)) && !g.art.is_empty() && !self.shop.paints.contains(&g.id) && !there(g)).map(|g| (g.id.clone(), g.art.clone())).collect();
        for (game, all) in lack {
            let Ok(net) = (self.world.net)() else { return };
            let (line, folder) = (self.line.clone(), self.pictures());
            self.shop.paints.insert(game.clone());
            std::thread::spawn(move || { let got = shop::art(&*net, &game, &all, &folder); line.tell(Msg::Shop(News::Art { game, got })) });
        }
    }
    /// The page's name for it, and what of it stays in sight.
    pub(super) fn art(&self, game: &str) -> Option<(String, String)> {
        let file = self.shop.art.get(game)?;
        let name = format!("art-{file}");
        self.shelve(&name, self.pictures().join(file));
        Some((name, file.rsplit_once('-').and_then(|n| self.listed(game, n.1)).map(|a| a.eye.clone()).unwrap_or_default()))
    }

    // ---- the list

    pub(super) fn known(&self) -> &Index { &self.shop.list }
    pub(super) fn look(&mut self) -> Result<(), String> {
        self.look_guests();
        if self.shop.looks { return Ok(()); }
        self.task(Task::Look)?;
        (self.shop.looks, self.shop.looked) = (true, Some(Instant::now()));
        Ok(())
    }
    /// By itself.
    pub(super) fn look_now_and_then(&mut self) {
        if !std::mem::replace(&mut self.shop.painted, true) { self.fetch_art(); }
        let old = self.shop.list.serial == 0 || self.kept.with != version() || now_ms().saturating_sub(self.kept.looked) > OLD_MS;
        if self.shop.looked.is_none() && old && let Err(e) = self.look() { self.shop.why = Some(e); }
    }

    // ---- what is new

    /// What concerns this kind of program, also of versions that it is not yet.
    fn all_notes(&self) -> impl Iterator<Item = &shop::Note> {
        let kind = if self.world.phone { shop::PHONE } else { shop::PC };
        self.shop.list.told().into_iter().filter(move |n| n.is_for(kind))
    }
    /// What this version brings, in a few words; a title with nothing but its number is none.
    fn headline(&self, of: &str) -> Option<&str> { self.all_notes().find(|n| n.program == of && !n.title.contains(of)).map(|n| n.title.as_str()) }
    pub(super) fn notes(&self) -> Value { let mut v = told(self.all_notes(), &self.kept.read, version()); if self.fresh() { v["quiet"] = json!(true); } v }
    /// Whoever never had a list has nothing behind him that could have changed: all of it is as new as the program, and nothing opens by itself.
    fn fresh(&self) -> bool { self.shop.list.serial == 0 && self.kept.looked == 0 && self.kept.read.is_empty() }
    /// He has seen all that this program has, or wants to see it again. What a later version brings is new to him when he has it.
    pub(super) fn quiet_notes(&mut self, on: bool) {
        self.kept.read = if on { self.all_notes().filter(|n| !shop::later(&n.program, version())).map(|n| n.id()).collect() } else { BTreeSet::new() };
        self.keep();
    }
    pub(super) fn plaza_opened(&mut self) -> Result<(), String> {
        self.fetch_art();
        self.fetch_covers();
        if self.shop.why.is_none() && self.shop.looked.is_some_and(|l| l.elapsed() < STALE) { Ok(()) } else { self.look() }
    }

    // ---- what is there

    fn ours(&self, id: &str) -> bool { self.plugins.get(id).is_some_and(|f| f.origin.from == Via::Ours) }
    fn has(&self, id: &str) -> bool { self.plugins.contains_key(id) }
    /// Whether the list has something later than what is there, or something for what cannot be used.
    fn newer(&self, id: &str) -> bool {
        let Some(p) = self.shop.list.plugin(id) else { return false };
        match self.plugins.get(id).map(|f| &f.is) { None | Some(Err(_)) => true, Some(Ok(w)) => shop::later(&p.package.version, &w.is.version) }
    }
    /// All games, first those of which a plugin is there, then as the list has them.
    pub(super) fn all_games(&self) -> Vec<(String, String)> {
        let called = |g: &str| self.shop.list.game(g).map(|g| g.name.clone()).or_else(|| self.wholes().find(|w| w.game().id == g).map(|w| w.game().name.clone().unwrap_or(w.face().name.clone()))).unwrap_or_default();
        // In the order of the list, whatever he has: a game keeps its place.
        let mut all: Vec<(String, String)> = self.shop.list.games.iter().filter(|g| !g.packs.is_empty()).map(|g| (g.id.clone(), g.name.clone())).collect();
        for (g, _) in self.windows() { if !all.iter().any(|a| a.0 == g) { let n = called(&g); all.push((g, n)); } }
        if self.world.phone { all.retain(|(g, _)| self.on_phones(g)); }
        all
    }
    /// Whether a plugin knows the game on phones: one that is there, or one that would be fetched.
    fn on_phones(&self, game: &str) -> bool {
        self.wholes().any(|w| w.game().id == game && !w.game().window.apps.is_empty()) || self.shop.list.game(game).is_some_and(|g| g.packs.iter().any(|p| self.shop.list.plugin(&p.id).is_some_and(|p| p.phone)))
    }
    /// The program that would take the place of this one.
    fn own(&self) -> &shop::Package { if self.world.phone { &self.shop.list.phone } else { &self.shop.list.program } }
    fn to_renew(&self) -> Vec<String> { self.plugins.keys().filter(|p| self.ours(p) && self.newer(p) && self.fits(p)).cloned().collect() }
    fn fits(&self, id: &str) -> bool { self.shop.list.plugin(id).is_none_or(|p| p.fits()) }
    fn program_newer(&self) -> bool { self.world.program.is_some() && shop::later(&self.own().version, version()) }

    // ---- getting and removing

    fn begin(&mut self, id: &str) -> Result<(), String> {
        if self.shop.work.contains_key(id) { return Ok(()); }
        let (package, have) = if id == SELF { (Some(self.own().clone()), self.world.program.clone().unwrap_or_default()) }
            else { (self.shop.list.plugin(id).map(|x| x.package.clone()), self.plugins.get(id).map_or_else(|| self.world.plugins.join(id), |f| f.folder.clone())) };
        let package = package.ok_or("这个插件已下架")?;
        let (size, to) = (package.size(), self.world.data.join("new").join(if id == SELF { PROGRAM } else { id }));
        let t = if id == SELF { self.bring(package, have, to) } else { Task::Get { what: id.into(), package, have, to } };
        self.task(t)?;
        self.shop.faults.remove(id);
        self.shop.work.insert(id.into(), (0, size));
        Ok(())
    }
    pub(super) fn get(&mut self, id: &str) -> Result<(), String> {
        if !self.newer(id) { return Ok(()); }
        if !self.fits(id) { return Err("先更新 Buoy".into()); }
        // Who fetches it wants it.
        if !self.has(id) && self.kept.plugins.get_mut(id).is_some_and(|a| std::mem::take(&mut a.off)) { self.keep(); }
        self.begin(id)
    }
    /// All plugins that have something later, or the program, which begins anew then. `free`: the program this once not over Mirror 酱.
    pub(super) fn renew(&mut self, program: bool, free: bool) -> Result<(), String> {
        if program {
            if !self.program_newer() || self.shop.work.contains_key(SELF) { return Ok(()); }
            (self.mirror.brings, self.mirror.fault) = (!free && self.mirror.takes().is_some(), None);
            return self.begin(SELF);
        }
        for p in self.to_renew() { self.get(&p)?; }
        Ok(())
    }
    pub(super) fn use_it(&mut self, open: &mut Option<Open>, id: &str, on: bool) {
        self.about(id).off = !on;
        self.keep();
        if on { self.take_seat(open, id); } else { self.leave(open, id); }
    }
    /// What the player has done in it stays. One that the list does not have may be the only copy there is: it is moved away and not destroyed.
    pub(super) fn remove(&mut self, open: &mut Option<Open>, id: &str) -> Result<(), String> {
        let Some(folder) = self.plugins.get(id).map(|f| f.folder.clone()) else { return Ok(()) };
        self.leave(open, id);
        lighten(&self.state(id));
        let done = if self.ours(id) && self.shop.list.plugin(id).is_some() { std::fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display())) } else {
            let away = self.world.data.join("deleted").join(id);
            let _ = std::fs::remove_dir_all(&away);
            shop::put_folder(&folder, &away)
        }.map_err(|e| self.instead("没删掉，再试一次", id, e));
        self.shop.faults.remove(id);
        self.forget_guest(id);
        self.scan_again(open);
        // It is still there, and goes on.
        if done.is_err() { self.take_seat(open, id); }
        done
    }

    // ---- data that changes in place

    /// The files that a part of a plugin has fetched.
    pub(super) fn data_of(&self, id: &str, m: &Manifest) -> Files {
        let at = self.state(id).join(&m.id);
        let mut settings: BTreeMap<String, String> = m.setting.iter().filter_map(|s| Some((s.id.clone(), s.text()?))).collect();
        settings.extend(std::fs::read(at.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()).unwrap_or_default());
        let folder = self.plugins.get(id).and_then(|f| { let w = f.is.as_ref().ok()?; w.manifests().position(|p| p.id == m.id).and_then(|i| w.folders(&f.folder).nth(i)) }).unwrap_or_default();
        Files::new(folder, &m.sources(&settings), at.join("data"))
    }
    /// Asks its authors for data that changes in place: when it is old, when the plugin now asks for something else, or because the player wants it.
    pub(super) fn data_again(&mut self, id: &str, now: bool) -> Result<(), String> {
        if self.about(id).fetch != Some(true) || self.shop.data.get(id).is_some_and(|why| why.is_none()) { return Ok(()); }
        let Some(w) = self.whole(id) else { return Ok(()) };
        let mut all = vec![];
        for m in w.manifests().filter(|m| m.data.iter().any(|d| d.live)) {
            let Some((files, when, other)) = self.data_of(id, m).live() else { continue };
            if now || other || when.elapsed().is_ok_and(|e| e >= DATA_OLD) { all.extend(files); }
        }
        if all.is_empty() { return Ok(()); }
        self.task(Task::Data { what: id.into(), all, to: self.world.data.join("new").join(format!("data-{id}")) })?;
        self.shop.data.insert(id.into(), None);
        Ok(())
    }
    /// For the page: when it was asked for, whether it is being asked for now, and why that failed.
    pub(super) fn data_state(&self, id: &str, m: &Manifest) -> Value {
        if !m.data.iter().any(|d| d.live) { return Value::Null; }
        let Some((_, when, _)) = self.data_of(id, m).live() else { return Value::Null };
        let s = self.shop.data.get(id);
        json!({ "at": when.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64), "busy": s.is_some_and(|w| w.is_none()), "why": s.cloned().flatten() })
    }

    // ---- what the thread that fetches says

    pub(super) fn news(&mut self, open: &mut Option<Open>, n: News) -> Result<(), String> {
        self.world.journal.say_if(|| match &n {
            News::List(Ok((i, _))) => Some(format!("the plaza has list {}", i.serial)), News::List(Err(e)) => Some(format!("! the plaza: {e}")),
            News::Data { what, new: Ok(n) } => Some(std::iter::once(format!("data {what}: {} files are new", n.files.len())).chain(n.silent.iter().map(|e| format!("a spare source: {e}"))).collect::<Vec<_>>().join("; ")), News::Data { what, new: Err(e) } => Some(format!("! data {what}: {e}")),
            News::Art { game, got: Ok(f) } => Some(format!("the picture {f} of {game} fetched")), News::Art { game, got: Err(e) } => Some(format!("! no picture of {game}: {e}")),
            News::Mirror { got: Ok(_), .. } => Some("Mirror: the key is good".into()), News::Mirror { got: Err(f), .. } => Some(format!("! Mirror: {}: {}", f.kind.id(), f.why)),
            News::Coming { .. } => None, News::Failed { what, why } => Some(format!("! {} could not be fetched: {why}", if what == SELF { "the program" } else { what })), News::Here { what, version, .. } => Some(format!("{} {version} fetched", if what == SELF { "the program" } else { what })),
        });
        match n {
            News::List(r) => {
                self.shop.looks = false;
                match r {
                    Ok((i, text)) => {
                        self.shop.why = None;
                        let first = self.fresh();
                        if i.serial >= self.shop.list.serial { files::put(&self.file(), &text).map_err(|e| self.unsaved("the plaza's list", e))?; self.shop.list = i; }
                        self.kept.looked = now_ms();
                        // A new program brings its plugins along: its page has buttons of which an older plugin knows nothing. Until all have come,
                        // and as long as the list is older than this program, it looks at each start.
                        let behind = self.kept.with != version();
                        if behind && self.to_renew().is_empty() && !shop::later(version(), &self.own().version) { self.kept.with = version().into(); }
                        if first { self.quiet_notes(true); } else { self.keep(); }
                        if behind { self.renew(false, false)?; }
                        self.fetch_art();
                    }
                    Err(e) => self.shop.why = Some(e),
                }
                Ok(())
            }
            News::Art { game, got } => {
                self.shop.paints.remove(&game);
                if let Ok(f) = got && let Some(old) = self.shop.art.insert(game, f.clone()) && old != f { let _ = std::fs::remove_file(self.pictures().join(old)); }
                Ok(())
            }
            News::Data { what: id, new } => {
                let new = match new { Ok(n) => n, Err(e) => { self.shop.data.insert(id, Some(e)); return Ok(()) } };
                self.shop.data.remove(&id);
                for files in self.whole(&id).into_iter().flat_map(|w| w.manifests()).map(|m| self.data_of(&id, m)) {
                    let Some((all, ..)) = files.live() else { continue };
                    files.asked();
                    // As old as this answer, also what has not changed.
                    for f in all.into_iter().flat_map(|l| l.files) { if let Ok(f) = std::fs::File::options().write(true).open(&f.to) { let _ = f.set_modified(std::time::SystemTime::now()); } }
                }
                if new.files.is_empty() { return Ok(()); }
                self.without(open, &id, |_| new.files.iter().try_for_each(|(from, to)| std::fs::rename(from, to).map_err(|e| format!("{}: {e}", to.display())))).map_err(|e| self.unkept(&format!("data {id}"), e))
            }
            News::Coming { what, bytes } => { if let Some(b) = self.shop.work.get_mut(&what) { b.0 = bytes; } Ok(()) }
            News::Mirror { key, got, renews } => self.mirror_said(&key, got, renews),
            News::Failed { what, why } => { self.failed(&what, why); Ok(()) }
            News::Here { what, version, folder } => {
                let r = if what == SELF { self.replace(&folder) } else { self.settle(open, &what, &version, &folder) };
                self.shop.work.remove(&what);
                // Without the folder, which may name him.
                if let Err(e) = r { self.world.journal.say(|| format!("! {} is here and did not take its place: {}", if what == SELF { "the program" } else { &what }, e.rsplit(": ").next().unwrap_or_default())); self.failed(&what, e); }
                Ok(())
            }
        }
    }
    fn failed(&mut self, what: &str, why: String) {
        self.shop.work.remove(what);
        self.shop.faults.insert(what.into(), why);
    }
    pub(super) fn failed_program(&mut self, why: &str) { self.failed(SELF, why.into()); }
    /// Another line or another key: why the program did not come before no longer counts.
    pub(super) fn forget_failure(&mut self) { self.mirror.fault = None; self.shop.faults.remove(SELF); }
    fn replace(&mut self, new: &Path) -> Result<(), String> {
        let into = self.world.program.clone().ok_or("no program")?;
        let names: Vec<String> = self.own().files.iter().map(|f| f.name.clone()).collect();
        // It has come whole: what fails now is not the line.
        shop::put_files(new, &names, &into).map_err(|e| format!("{UNPLACED}{e}"))?;
        (self.world.again)()
    }
    fn settle(&mut self, open: &mut Option<Open>, id: &str, version: &str, new: &Path) -> Result<(), String> {
        let w = Whole::at(new, For::Player)?;
        if w.is.id != id || w.is.version != version { return Err(format!("{} {} instead of {id} {version}", w.is.id, w.is.version)); }
        let to = self.plugins.get(id).map_or_else(|| self.world.plugins.join(id), |f| f.folder.clone());
        let print = self.origins.print(new, &w)?;
        let origin = Origin { from: Via::Ours, print, since: self.origins.get(id).filter(|o| o.from == Via::Ours).map_or_else(now_ms, |o| o.since), deeds: Deeds::of(&w), ..Origin::default() };
        self.leave(open, id);
        // Without its origin the next look would take it for something that somebody has put there.
        let r = shop::put_folder(new, &to).and_then(|()| self.settled(id, &origin));
        self.scan_again(open);
        self.take_seat(open, id);
        r
    }

    // ---- what the page knows

    /// How large it is, how far it has come, and why it did not.
    fn coming(&self, id: &str, size: u64) -> (u64, Option<f64>, Option<&String>) {
        (size, self.shop.work.get(id).map(|(got, of)| if *of > 0 { (*got).min(*of) as f64 / *of as f64 } else { 0.0 }), self.shop.faults.get(id))
    }
    /// The plugins for a game: those on the list, and what else he has.
    pub(super) fn offers(&self, game: &str) -> Vec<Value> {
        let listed: Vec<&shop::Offer> = self.shop.list.game(game).into_iter().flat_map(|g| &g.packs).filter(|p| !self.world.phone || self.has(&p.id) || self.shop.list.plugin(&p.id).is_some_and(|p| p.phone)).collect();
        let more = self.of_game(game).into_iter().filter(|p| listed.iter().all(|l| l.id != *p));
        let all: Vec<(String, Vec<String>)> = listed.iter().map(|l| (l.id.clone(), l.tags.clone())).chain(more.map(|p| { let tags = self.whole(&p).map(|w| w.is.tags.clone()).unwrap_or_default(); (p, tags) })).collect();
        all.into_iter().map(|(id, tags)| {
            let (is, entry) = (self.whole(&id).map(|w| &w.is), self.shop.list.plugin(&id));
            let (size, done, why) = self.coming(&id, entry.map_or(0, |p| p.package.size()));
            let name = is.map(|m| &m.name).or(entry.map(|p| &p.name)).unwrap_or(&id);
            let about = self.kept.plugins.get(&id).cloned().unwrap_or_default();
            json!({ "id": id, "name": name, "tags": tags, "there": is.is_some(), "on": is.is_some() && !about.off, "ours": entry.is_some() || self.ours(&id), "new": is.is_some() && self.newer(&id), "size": size, "done": done, "why": why, "early": !self.fits(&id), "version": is.map(|m| &m.version), "home": about.home.first() })
        }).collect()
    }
    pub(super) fn plaza(&self) -> Value {
        let s = &self.shop;
        let bad: Vec<Value> = self.plugins.iter().filter_map(|(n, f)| Some(json!({ "id": n, "name": if f.name.is_empty() { n } else { &f.name }, "why": f.is.as_ref().err()?, "known": !f.name.is_empty() }))).collect();
        let (size, done, why) = self.coming(SELF, self.own().size());
        let new = self.program_newer();
        let by = if done.is_some() || why.is_some() { self.mirror.brings } else { self.mirror.takes().is_some() };
        json!({ "looks": s.looks, "known": s.list.serial > 0, "why": s.why, "bad": bad, "mirror": self.mirror_state(), "news": self.to_renew().len(),
            "program": { "version": version(), "new": new.then_some(&self.own().version), "says": new.then(|| self.headline(&self.own().version)).flatten(), "size": size, "done": done, "why": why, "by": if by { "mirror" } else { "free" }, "fault": self.mirror.fault.map(|k| k.id()) } })
    }
}

/// The notes for the page, the newest first. `read`: he does not want to see this one again. `later`: it is of a version that this program
/// is not yet, and is nothing unread until it is. `quiet`: of what this program has, he has seen all.
fn told<'a>(notes: impl Iterator<Item = &'a shop::Note>, read: &BTreeSet<String>, version: &str) -> Value {
    let mut quiet = true;
    let all: Vec<Value> = notes.map(|n| {
        let (later, seen) = (shop::later(&n.program, version), read.contains(&n.id()));
        quiet &= later || seen;
        let mut v = json!(n);
        v["read"] = json!(seen);
        if later { v["later"] = json!(true); }
        v
    }).collect();
    json!({ "all": all, "quiet": quiet })
}

pub(super) fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

#[cfg(test)]
mod tests {
    use super::*;

    /// Unread is what this program has and he has not put away: not what a later version will bring, and nothing where there is nothing.
    #[test]
    fn what_counts_as_unread() {
        let note = |program: &str, title: &str| shop::Note { program: program.into(), title: title.into(), date: "2026-12-31".into(), text: vec!["a".into()], ..Default::default() };
        let (later, own, word) = (note("0.4.2", "Buoy 0.4.2"), note("0.4.0", "Buoy 0.4.0"), note("", "to all"));
        let all = [later.clone(), own.clone(), word.clone()];
        let of = |read: &[&shop::Note]| told(all.iter(), &read.iter().map(|n| n.id()).collect::<BTreeSet<_>>(), "0.4.0");
        let v = of(&[]);
        assert_eq!((&v["quiet"], &v["all"][0]["later"], &v["all"][1]["later"], &v["all"][0]["title"]), (&json!(false), &json!(true), &Value::Null, &json!("Buoy 0.4.2")), "the later one is told, first, and marked");
        assert_eq!(v["all"].as_array().unwrap().iter().map(|n| n["read"] == true).collect::<Vec<_>>(), [false; 3]);
        assert_eq!(of(&[&own])["quiet"], false, "a word to all is unread too");
        let v = of(&[&own, &word]);
        assert_eq!((&v["quiet"], &v["all"][0]["read"], &v["all"][1]["read"], &v["all"][2]["read"]), (&json!(true), &json!(false), &json!(true), &json!(true)), "the later one does not count");
        assert_eq!(of(&[&later])["quiet"], false, "and having put that one away says nothing of the rest");
        // The same list in the program that it was later for: now it is his, and unread.
        let v = told(all.iter(), &[own.id(), word.id()].into(), "0.4.2");
        assert_eq!((&v["quiet"], &v["all"][0]["later"], &v["all"][0]["read"]), (&json!(false), &Value::Null, &json!(false)));
        // A line that was mended is the same note; another title or date is another.
        let mended = shop::Note { text: vec!["b".into()], new: vec![shop::Change { of: "地图".into(), text: "b".into() }], ..own.clone() };
        let v = told([&mended].into_iter(), &[own.id()].into(), "0.4.0");
        assert_eq!((&v["quiet"], &v["all"][0]["new"][0]["of"]), (&json!(true), &json!("地图")), "groups go to the page as they are");
        assert_eq!(told([&note("0.4.0", "Buoy 0.4.0 再说一次")].into_iter(), &[own.id()].into(), "0.4.0")["quiet"], false);
        assert_eq!(told(std::iter::empty(), &BTreeSet::new(), "0.4.0"), json!({ "all": [], "quiet": true }), "nothing known, nothing to open");
    }
}
