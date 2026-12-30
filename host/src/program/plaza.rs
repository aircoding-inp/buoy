//! The plaza: which plugins there are for which game, getting, renewing and removing them, and the program itself.
//!
//! What a player gets is a function in a game, such as collecting in one of them. That it takes two plugins, the one that knows the
//! game and the one that collects in all of them, is nobody's business but ours.

use super::*;
use crate::shop::{self, Address, Index, News, Task};

/// How old the list may get before it is looked for again, by itself and when the player opens the plaza.
const OLD_MS: u64 = 6 * 3600 * 1000;
const STALE: Duration = Duration::from_secs(300);
/// What the program itself is called among all that is fetched.
const SELF: &str = "";
/// Its folder beside those of the plugins, while it is being fetched.
const PROGRAM: &str = "program";

#[derive(Default)]
pub(super) struct Shop {
    list: Index,
    looks: bool,
    why: Option<String>,
    looked: Option<Instant>,
    tasks: Option<Sender<Task>>,
    /// How many bytes are there of all that is being fetched.
    work: BTreeMap<String, u64>,
    gets: Vec<Get>,
    /// Plugins of a game whose data is being asked for again, and why that failed.
    data: BTreeMap<(String, String), Option<String>>,
    /// The file with the picture of each game, those that are being fetched, and whether that was begun in this run.
    art: BTreeMap<String, String>,
    paints: BTreeSet<String>,
    painted: bool,
}
impl Shop { /// Where the list wants what players send, or nothing.
    pub(super) fn feedback(&self) -> &str { &self.list.feedback } }
/// How old data that changes in place may get.
const DATA_OLD: Duration = Duration::from_secs(24 * 3600);
/// What was asked for: a function in a game, or the program for no game.
struct Get { game: String, id: String, /// Each with its size.
    parts: Vec<(String, u64)>, why: Option<String> }

fn version() -> &'static str { env!("CARGO_PKG_VERSION") }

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
    }
    fn task(&mut self, t: Task) -> Result<(), String> {
        if self.shop.tasks.is_none() {
            let (line, net, at): (Line, _, Address) = (self.line.clone(), (self.world.net)()?, self.world.shop.clone());
            self.shop.tasks = Some(shop::worker(at, net, move |n| line.tell(Msg::Shop(n))));
        }
        self.shop.tasks.as_ref().and_then(|s| s.send(t).ok()).ok_or_else(|| { self.shop.tasks = None; "下载出错了，再试一次".to_string() })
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
    /// By itself, unless the player does not want that.
    pub(super) fn look_now_and_then(&mut self) {
        if !self.kept.quiet && !std::mem::replace(&mut self.shop.painted, true) { self.fetch_art(); }
        let old = self.shop.list.serial == 0 || now_ms().saturating_sub(self.kept.looked) > OLD_MS;
        if self.shop.looked.is_none() && !self.kept.quiet && old && let Err(e) = self.look() { self.shop.why = Some(e); }
    }

    // ---- what is new

    /// What concerns this program.
    fn own_notes(&self) -> Vec<&shop::Note> {
        let kind = if self.world.phone { shop::PHONE } else { shop::PC };
        self.shop.list.notes.iter().filter(|n| n.is_for(kind) && !shop::later(&n.program, version())).collect()
    }
    /// `quiet`: the player has seen all of it and does not want to see it again.
    pub(super) fn notes(&self) -> Value {
        let all = self.own_notes();
        json!({ "all": all, "quiet": all.iter().all(|n| self.kept.read.contains(&n.id())) })
    }
    pub(super) fn quiet_notes(&mut self, on: bool) {
        self.kept.read = if on { self.own_notes().iter().map(|n| n.id()).collect() } else { BTreeSet::new() };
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
        match self.plugins.get(id).map(|f| &f.is) { None | Some(Err(_)) => true, Some(Ok(m)) => shop::later(&p.package.version, &m.version) }
    }
    pub(super) fn is_on(&self, game: &str, id: &str) -> bool { !self.kept.games.get(game).is_some_and(|o| o.off.contains(id)) }
    /// The plugin that brings the game, there or not.
    fn by(&self, game: &str) -> Option<String> { self.bringer(game).map(|m| m.id.clone()).or_else(|| self.shop.list.game(game)?.by.clone()) }
    /// All games, first those that are there, then as the list has them.
    fn all_games(&self) -> Vec<(String, String)> {
        let there = self.manifests().filter_map(|m| Some((m.game.as_ref()?.id.clone(), m.name.clone())));
        let mut all: Vec<(String, String)> = there.collect();
        for g in &self.shop.list.games { if !all.iter().any(|a| a.0 == g.id) { all.push((g.id.clone(), g.name.clone())); } }
        if self.world.phone { all.retain(|(g, _)| self.on_phones(g)); }
        all
    }
    /// Whether the plugin that brings the game knows it on phones: the one that is there, or the one that would be fetched.
    fn on_phones(&self, game: &str) -> bool {
        self.bringer(game).and_then(|m| m.game.as_ref()).is_some_and(|g| !g.window.apps.is_empty()) || self.by(game).and_then(|b| self.shop.list.plugin(&b)).is_some_and(|p| p.phone)
    }
    /// The program that would take the place of this one.
    fn own(&self) -> &shop::Package { if self.world.phone { &self.shop.list.phone } else { &self.shop.list.program } }
    /// The functions for a game: the id, whether it is new to the game itself. Those on the list, and what the player has put there himself.
    fn offers(&self, game: &str) -> Vec<(String, bool)> {
        let mut all: Vec<(String, bool)> = self.shop.list.game(game).map(|g| g.plugins.iter().map(|o| (o.id.clone(), o.trial)).collect()).unwrap_or_default();
        for f in self.functions(game).into_iter().filter(|f| self.ours(f)) { if !all.iter().any(|a| a.0 == f) { all.push((f, false)); } }
        all
    }
    /// Which plugins have to be fetched for this function to be there as the list has it.
    fn lacks(&self, game: &str, id: &str) -> Vec<String> { self.by(game).into_iter().chain([id.to_string()]).filter(|p| self.newer(p)).collect() }
    fn stands(&self, game: &str, id: &str) -> bool { self.by(game).is_some_and(|b| self.has(&b)) && self.has(id) && self.is_on(game, id) }
    fn to_renew(&self) -> Vec<(String, String)> {
        self.all_games().into_iter().flat_map(|(g, _)| self.offers(&g).into_iter().map(move |o| (g.clone(), o.0))).filter(|(g, f)| self.stands(g, f)).filter(|(g, f)| { let l = self.lacks(g, f); !l.is_empty() && l.iter().all(|p| self.fits(p)) }).collect()
    }
    fn fits(&self, id: &str) -> bool { self.shop.list.plugin(id).is_none_or(|p| p.fits()) }
    fn program_newer(&self) -> bool { self.world.program.is_some() && shop::later(&self.own().version, version()) }

    // ---- getting and removing

    fn begin(&mut self, game: &str, id: &str, parts: Vec<String>) -> Result<(), String> {
        let mut all = vec![];
        for p in parts {
            let (package, have) = if p == SELF { (Some(self.own().clone()), self.world.program.clone().unwrap_or_default()) }
                else { (self.shop.list.plugin(&p).map(|x| x.package.clone()), self.plugins.get(&p).map_or_else(|| self.world.plugins.join(&p), |f| f.folder.clone())) };
            let package = package.ok_or("插件广场里没有它")?;
            all.push((p.clone(), package.size()));
            if self.shop.work.contains_key(&p) { continue; }
            let to = self.world.data.join("new").join(if p == SELF { PROGRAM } else { &p });
            self.task(Task::Get { what: p.clone(), package, have, to })?;
            self.shop.work.insert(p, 0);
        }
        self.shop.gets.retain(|g| (g.game.as_str(), g.id.as_str()) != (game, id));
        self.shop.gets.push(Get { game: game.into(), id: id.into(), parts: all, why: None });
        Ok(())
    }
    pub(super) fn get(&mut self, open: &mut Option<(Host, Open)>, game: &str, id: &str) -> Result<(), String> {
        let parts = self.lacks(game, id);
        if parts.iter().any(|p| !self.fits(p)) { return Err("先更新浮标".into()); }
        // Only what was asked for, and only where: a plugin that comes to the PC would else begin in all games that it fits. What still
        // comes counts as there, or two asked for at once would switch each other off.
        let gets = || self.shop.gets.iter().filter(|g| !g.game.is_empty());
        let asked = |game: &str, id: &str| gets().any(|g| g.game == game && g.id == id);
        let mut off: Vec<(String, String)> = vec![];
        if !self.has(id) {
            let games: BTreeSet<String> = self.manifests().filter_map(|m| Some(m.game.as_ref()?.id.clone())).chain(gets().map(|g| g.game.clone())).collect();
            off.extend(games.into_iter().filter(|g| g != game && !asked(g, id)).map(|g| (g, id.to_string())));
        }
        if !self.by(game).is_some_and(|b| self.has(&b)) {
            let all: BTreeSet<String> = self.manifests().filter(|m| m.game.is_none()).map(|m| m.id.clone()).chain(gets().map(|g| g.id.clone())).collect();
            off.extend(all.into_iter().filter(|i| i != id && !asked(game, i)).map(|i| (game.to_string(), i)));
        }
        for (g, i) in off { self.of(&g).off.insert(i); }
        self.of(game).off.remove(id);
        self.keep();
        if parts.is_empty() {
            if let Some((h, o)) = open && o.game == game && !h.hub().slots.contains_key(id) { self.add(h, o, id); }
            return Ok(());
        }
        self.begin(game, id, parts)
    }
    /// All plugins that have something later, or the program, which begins anew then.
    pub(super) fn renew(&mut self, open: &mut Option<(Host, Open)>, program: bool) -> Result<(), String> {
        if program { return if self.program_newer() { self.begin("", "", vec![SELF.into()]) } else { Ok(()) }; }
        for (g, f) in self.to_renew() { self.get(open, &g, &f)?; }
        Ok(())
    }
    /// Takes a function out of a game, and with the last one the game. What the player has done in it stays.
    pub(super) fn remove(&mut self, open: &mut Option<(Host, Open)>, game: &str, id: &str) -> Result<(), String> {
        self.of(game).off.insert(id.into());
        if let Some((h, o)) = open.as_mut().filter(|o| o.1.game == game) { h.remove(id); o.faults.remove(id); o.seen.retain(|k, _| k.0 != id); }
        let mut away = vec![];
        self.lighten(game, id);
        if !self.functions(game).iter().any(|f| self.is_on(game, f)) && let Some(b) = self.bringer(game).map(|m| m.id.clone()) {
            if open.as_ref().is_some_and(|o| o.1.game == game) { self.close(open); }
            self.lighten(game, &b);
            away.push(b);
        }
        let used = self.manifests().filter_map(|m| m.game.as_ref().filter(|_| !away.contains(&m.id))).any(|g| self.is_on(&g.id, id) && self.functions(&g.id).iter().any(|f| f == id));
        if !used { away.push(id.into()); }
        self.keep();
        // What the list does not have may be the only copy there is.
        let mut done = Ok(());
        for p in away.iter().filter(|p| self.shop.list.plugin(p).is_some()) {
            if let Some(f) = self.plugins.get(p) { done = done.and(std::fs::remove_dir_all(&f.folder).map_err(|e| format!("{}: {e}", f.folder.display()))); }
        }
        self.scan();
        done
    }
    /// What can be fetched or made again.
    pub(super) fn lighten(&self, game: &str, id: &str) {
        let at = self.state(game).join(id);
        let _ = std::fs::remove_dir_all(at.join("data"));
        let _ = std::fs::remove_file(at.join("compiled.bin"));
    }

    // ---- data that changes in place

    /// If this game is open: closes it, to go on with it later just as it was.
    pub(super) fn pause(&mut self, open: &mut Option<(Host, Open)>, game: &str, also_guided: bool) -> Option<(String, bool)> {
        let own = open.as_ref().filter(|o| o.1.game == game).map(|o| (o.1.game.clone(), o.1.on.load(Relaxed))).filter(|o| also_guided || !o.1)?;
        self.close(open);
        Some(own)
    }
    pub(super) fn go_on(&mut self, open: &mut Option<(Host, Open)>, own: Option<(String, bool)>) -> Result<(), String> {
        let Some((game, on)) = own else { return Ok(()) };
        self.enter(open, &game)?;
        if let Some((_, o)) = open { o.on.store(on, Relaxed); self.world.guides.store(on, Relaxed); }
        Ok(())
    }
    /// The files a plugin has fetched for this game.
    fn data_of(&self, game: &str, m: &Manifest) -> Files {
        let at = self.state(game).join(&m.id);
        let mut settings: BTreeMap<String, String> = m.setting.iter().filter_map(|s| Some((s.id.clone(), s.text()?))).collect();
        settings.extend(std::fs::read(at.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()).unwrap_or_default());
        let folder = self.plugins.get(&m.id).map(|f| f.folder.clone()).unwrap_or_default();
        Files::new(folder, &m.sources(&settings), at.join("data"))
    }
    /// Asks its authors for data that changes in place: when it is old, when the plugin now asks for something else, or because the player wants it.
    pub(super) fn data_again(&mut self, game: &str, id: &str, now: bool) -> Result<(), String> {
        let key = (game.to_string(), id.to_string());
        if self.shop.data.get(&key).is_some_and(|why| why.is_none()) || !now && self.kept.quiet { return Ok(()); }
        let Some(m) = self.plugins.get(id).and_then(|f| f.is.as_ref().ok()).filter(|m| m.data.iter().any(|d| d.live)) else { return Ok(()) };
        if self.kept.games.get(game).and_then(|o| o.fetch.get(id)) != Some(&true) { return Ok(()); }
        let Some((all, when, other)) = self.data_of(game, m).live() else { return Ok(()) };
        if !now && !other && when.elapsed().is_ok_and(|e| e < DATA_OLD) { return Ok(()); }
        self.task(Task::Data { what: format!("{game}/{id}"), all, to: self.world.data.join("new").join(format!("data-{game}-{id}")) })?;
        self.shop.data.insert(key, None);
        Ok(())
    }
    /// For the page: when it was asked for, whether it is being asked for now, and why that failed.
    pub(super) fn data_state(&self, game: &str, m: &Manifest) -> Value {
        if !m.data.iter().any(|d| d.live) { return Value::Null; }
        let Some((_, when, _)) = self.data_of(game, m).live() else { return Value::Null };
        let s = self.shop.data.get(&(game.to_string(), m.id.clone()));
        json!({ "at": when.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64), "busy": s.is_some_and(|w| w.is_none()), "why": s.cloned().flatten() })
    }

    // ---- what the thread that fetches says

    pub(super) fn news(&mut self, open: &mut Option<(Host, Open)>, n: News) -> Result<(), String> {
        self.world.journal.say_if(|| match &n {
            News::List(Ok((i, _))) => Some(format!("the plaza has list {}", i.serial)), News::List(Err(e)) => Some(format!("! the plaza: {e}")),
            News::Data { what, new: Ok(n) } => Some(format!("data {what}: {} files are new", n.len())), News::Data { what, new: Err(e) } => Some(format!("! data {what}: {e}")),
            News::Art { game, got: Ok(f) } => Some(format!("the picture {f} of {game} fetched")), News::Art { game, got: Err(e) } => Some(format!("! no picture of {game}: {e}")),
            News::Coming { .. } => None, News::Failed { what, why } => Some(format!("! {} could not be fetched: {why}", if what == SELF { "the program" } else { what })), News::Here { what, version, .. } => Some(format!("{} {version} fetched", if what == SELF { "the program" } else { what })),
        });
        match n {
            News::List(r) => {
                self.shop.looks = false;
                match r {
                    Ok((i, text)) => {
                        self.shop.why = None;
                        self.kept.looked = now_ms();
                        if i.serial >= self.shop.list.serial { files::put(&self.file(), &text)?; self.shop.list = i; }
                        self.keep();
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
            News::Data { what, new } => {
                let Some((game, id)) = what.split_once('/') else { return Ok(()) };
                let key = (game.to_string(), id.to_string());
                let new = match new { Ok(n) => n, Err(e) => { self.shop.data.insert(key, Some(e)); return Ok(()) } };
                self.shop.data.remove(&key);
                if let Ok(m) = self.plugins.get(id).map_or(Err(()), |f| f.is.as_ref().map_err(|_| ())) && let files = self.data_of(game, m) && let Some((all, ..)) = files.live() {
                    files.asked();
                    // As old as this answer, also what has not changed.
                    for f in all { if let Ok(f) = std::fs::File::options().write(true).open(&f.to) { let _ = f.set_modified(std::time::SystemTime::now()); } }
                }
                if new.is_empty() { return Ok(()); }
                let own = self.pause(open, game, true);
                let done = new.iter().try_for_each(|(from, to)| std::fs::rename(from, to).map_err(|e| format!("{}: {e}", to.display())));
                self.go_on(open, own).and(done)
            }
            News::Coming { what, bytes } => { if let Some(b) = self.shop.work.get_mut(&what) { *b = bytes; } Ok(()) }
            News::Failed { what, why } => { self.failed(&what, why); Ok(()) }
            News::Here { what, version, folder } => {
                let r = if what == SELF { self.replace(&folder) } else { self.settle(open, &what, &version, &folder) };
                self.shop.work.remove(&what);
                if let Err(e) = r { self.failed(&what, e); }
                let work = &self.shop.work;
                self.shop.gets.retain(|g| g.why.is_some() || g.parts.iter().any(|p| work.contains_key(&p.0)));
                Ok(())
            }
        }
    }
    fn failed(&mut self, what: &str, why: String) {
        self.shop.work.remove(what);
        for g in self.shop.gets.iter_mut().filter(|g| g.parts.iter().any(|p| p.0 == what)) { g.why = Some(why.clone()); }
    }
    fn replace(&mut self, new: &Path) -> Result<(), String> {
        let into = self.world.program.clone().ok_or("no program")?;
        let names: Vec<String> = self.own().files.iter().map(|f| f.name.clone()).collect();
        shop::put_files(new, &names, &into)?;
        (self.world.again)()
    }
    fn settle(&mut self, open: &mut Option<(Host, Open)>, id: &str, version: &str, new: &Path) -> Result<(), String> {
        let m = std::fs::read_to_string(new.join("plugin.toml")).map_err(|e| e.to_string()).and_then(|t| Manifest::read(&t, For::Player))?;
        if m.id != id || m.version != version { return Err(format!("{} {} instead of {id} {version}", m.id, m.version)); }
        let to = self.plugins.get(id).map_or_else(|| self.world.plugins.join(id), |f| f.folder.clone());
        // A game that is open begins anew with its plugin.
        let game = open.as_ref().map(|o| o.1.game.clone()).filter(|g| self.bringer(g).is_some_and(|b| b.id == id));
        let own = game.and_then(|g| self.pause(open, &g, true));
        let print = self.origins.print(new)?;
        let origin = Origin { from: Via::Ours, print, since: self.origins.get(id).filter(|o| o.from == Via::Ours).map_or_else(now_ms, |o| o.since), deeds: Deeds::of(&m), ..Origin::default() };
        // Without it the next look would take it for something that somebody has put there.
        let r = shop::put_folder(new, &to).and_then(|()| self.settled(id, &origin));
        self.scan();
        if own.is_some() { self.go_on(open, own)?; } else if let Some((h, o)) = open && r.is_ok() && self.functions(&o.game).iter().any(|f| f == id) && self.is_on(&o.game, id) {
            self.add(h, o, id);
        }
        r
    }

    // ---- what the page knows

    pub(super) fn plaza(&self) -> Value {
        let s = &self.shop;
        let how = |game: &str, id: &str, parts: &[String]| {
            let g = s.gets.iter().find(|g| g.game == game && g.id == id);
            let size: u64 = parts.iter().filter_map(|p| if p == SELF { Some(self.own().size()) } else { s.list.plugin(p).map(|p| p.package.size()) }).sum();
            // Another function may already be waiting for the same plugin.
            let coming = g.is_some_and(|g| g.why.is_none()) || self.stands(game, id) && parts.iter().any(|p| s.work.contains_key(p));
            let all: Vec<(String, u64)> = g.filter(|g| g.why.is_none()).map(|g| g.parts.clone()).unwrap_or_default();
            let (sum, got) = all.iter().fold((0, 0), |(a, b), (p, n)| (a + n, b + s.work.get(p).map_or(*n, |w| (*w).min(*n))));
            (size, coming.then(|| if sum > 0 { got as f64 / sum as f64 } else { 0.0 }), g.and_then(|g| g.why.clone()))
        };
        // A game for which there is nothing to have is not shown.
        let games: Vec<Value> = self.all_games().into_iter().filter_map(|(game, name)| {
            let by = self.by(&game);
            let plugins: Vec<Value> = self.offers(&game).into_iter().map(|(id, trial)| {
                let parts = self.lacks(&game, &id);
                let (size, done, why) = how(&game, &id, &parts);
                let is = self.plugins.get(&id).map(|f| &f.is);
                let name = match is { Some(Ok(m)) => m.name.clone(), _ => s.list.plugin(&id).map_or(id.clone(), |p| p.name.clone()) };
                let there = self.stands(&game, &id);
                let versions: Vec<String> = by.iter().chain([&id]).filter_map(|p| Some(format!("{p} {}", self.plugins.get(p)?.is.as_ref().ok()?.version))).collect();
                let tags = s.list.game(&game).and_then(|g| g.plugins.iter().find(|o| o.id == id)).map(|o| o.tags.clone()).unwrap_or_default();
                json!({ "id": id, "name": name, "trial": trial, "tags": tags, "there": there, "new": there && !parts.is_empty(), "size": size, "done": done, "why": why, "early": parts.iter().any(|p| !self.fits(p)),
                    "listed": s.list.plugin(&id).is_some(), "versions": versions.join(" · ") })
            }).collect();
            let (picture, eye) = self.art(&game).unzip();
            (!plugins.is_empty()).then(|| json!({ "id": game, "name": name, "picture": picture, "eye": eye, "color": self.shop.list.game(&game).and_then(|g| g.color.clone()), "there": self.bringer(&game).is_some(), "plugins": plugins }))
        }).collect();
        let bad: Vec<Value> = self.plugins.iter().filter_map(|(n, f)| Some(json!({ "id": n, "name": if f.name.is_empty() { n } else { &f.name }, "why": f.is.as_ref().err()?, "known": !f.name.is_empty() }))).collect();
        let (size, done, why) = how("", "", &[SELF.to_string()]);
        let new = self.program_newer();
        json!({ "looks": s.looks, "known": s.list.serial > 0, "why": s.why, "quiet": self.kept.quiet, "games": games, "bad": bad, "news": self.to_renew().len(),
            "program": { "version": version(), "new": new.then_some(&self.own().version), "size": size, "done": done, "why": why } })
    }
}

pub(super) fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
