//! The program behind its window: which games and plugins there are, the game that is open, and what the window's page
//! knows of it. It draws no window of its own and goes on without one.
//!
//! The page gets everything as one JSON value whenever something in it has changed, and sends back what the player does as
//! `{"do": …}`. `Program::order` lists what it may send.

mod feedback;
mod guests;
mod joins;
mod plaza;
/// Unix time in milliseconds.
pub fn now_ms() -> u64 { plaza::now_ms() }

use crate::draw::{paint::Painter, skin::Skin};
use crate::files::{self, Files, Net, Where};
use crate::host::{Host, Source};
use crate::hub::{Game, Hub, Options, Stage};
use crate::journal::Journal;
use crate::live::{Sight, show};
use crate::manifest::{Manifest, Window};
use crate::origins::{Origin, Origins, Via};
use crate::overlay::{Own, Panel, Pictures, Scene};
use crate::package::{Deeds, Taken};
use crate::picture::{Image, Rect};
use crate::seal;
use crate::shop::{Address, News};
use crate::words::{self, For};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Msg {
    /// From the page.
    Do(Value),
    /// Whether there is a window that wants to know.
    Window(bool),
    /// From the thread that fetches plugins and the program.
    Shop(News),
    /// From the threads that fetch plugins by others.
    Guest(guests::Got),
    /// From the thread that sends what the player wants to tell.
    Sent(feedback::Sent),
    Quit,
}

type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;
/// Tells the program something, from any thread.
#[derive(Clone)]
pub struct Line { send: Sender<Msg>, wake: Wake }
impl Line {
    pub fn tell(&self, m: Msg) {
        let _ = self.send.send(m);
        if let Some(w) = &*self.wake.lock().unwrap_or_else(|e| e.into_inner()) { w(); }
    }
}

/// Pictures for the page, by the names it knows them by.
pub type Shelf = Arc<Mutex<BTreeMap<String, Where>>>;

/// What the program needs of the world around it.
pub struct World {
    /// The folder with `plugins`, and the one for all that is kept.
    pub plugins: PathBuf,
    pub data: PathBuf,
    /// Where pictures of the game with this window come from.
    pub source: Box<dyn Fn(&Window, Arc<Sight>) -> Box<dyn Source> + Send>,
    /// Which of these windows are there.
    pub there: Box<dyn Fn(&[&Window]) -> Vec<bool> + Send>,
    pub net: Box<dyn Fn() -> Result<Box<dyn Net>, String> + Send>,
    pub shop: Address,
    /// The list of plugins by others, if there is one.
    pub community: Option<Address>,
    /// The folder with the program's own files, if it may renew them, and how it begins anew.
    pub program: Option<PathBuf>,
    /// On a phone only games are offered that their plugins know there, and nothing has keys.
    pub phone: bool,
    pub again: Box<dyn Fn() -> Result<(), String> + Send>,
    /// Whether the overlay is shown.
    pub overlay: bool,
    /// The page's JSON.
    pub out: Box<dyn Fn(String) + Send>,
    pub shelf: Shelf,
    /// Where what happens is written down, and how a file is shown to the player in its folder.
    pub journal: Journal,
    pub reveal: Box<dyn Fn(&Path) + Send>,
    /// Whether a game is being guided, with the window or without.
    pub guides: Arc<AtomicBool>,
}

/// What is kept in `program.json`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept { /// The one chosen last.
    game: String, games: BTreeMap<String, Of>,
    /// The player does not want it to look for new versions by itself; when it did last, in Unix milliseconds.
    quiet: bool, looked: u64,
    /// What is new that he does not want to see again.
    read: BTreeSet<String> }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Of {
    /// Functions that the player has taken away.
    off: BTreeSet<String>,
    /// Whether plugins may fetch from the network, as far as the player has said so.
    fetch: BTreeMap<String, bool>,
    /// When it was guided last, in Unix milliseconds.
    last: u64,
    /// The numbers of its home then.
    home: Vec<(String, f64, String)>,
    ground: Ground,
}
/// What the window shows behind everything: a picture by the game's makers, the game as it was seen last, a picture of the player's,
/// or none. `last` was what everybody had before there were any by the makers, chosen or not.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Ground { #[default] #[serde(alias = "last")] Art, Seen, Own, None }
/// The game as it was seen last, and the picture of the player's.
const SEEN: &str = "last.png";
const OWN: &str = "own";

/// A plugin's folder; `Err`: why it cannot be used. `face`: how the window looks for its game.
struct Found { folder: PathBuf, is: Result<Manifest, String>, face: Value, origin: Origin, /// Of one that is all right but may not be used; else nothing.
    name: String }

struct Open {
    game: String,
    on: Arc<AtomicBool>,
    sight: Arc<Sight>,
    /// How its window was written down last.
    window: String,
    /// Why a plugin could not be loaded.
    faults: BTreeMap<String, String>,
    /// Panels as they were seen last, each at its fullest: a sleeping plugin shows none, and the player sets them up here.
    seen: BTreeMap<(String, String), Arc<Panel>>,
    drawn: u64,
    state: Game,
    /// Since when it has been in front, and when a picture of it was taken last.
    front: Option<Instant>,
    taken: Option<Instant>,
    joins: joins::Joins,
}

/// While nothing is guided, the game counts as gone: no picture is taken, no key held, nothing shown.
struct Gate { on: Arc<AtomicBool>, sight: Arc<Sight>, of: Box<dyn Source> }
impl Source for Gate {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) {
        if self.on.load(Relaxed) { return self.of.game(now); }
        self.sight.set_game(None);
        (Game::Gone, (0, 0))
    }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<crate::picture::Picture>> { if self.on.load(Relaxed) { self.of.take(now, parts) } else { None } }
    fn free(&self, at: &crate::picture::Rect) -> bool { self.of.free(at) }
}

/// The rate of captures until the one that disturbs the game least is known, see docs/interface-notes.md.
const EVERY_MS: u32 = 100;
/// How often the page hears of changes while a game is guided.
const TELL: Duration = Duration::from_millis(100);
const LOOK: Duration = Duration::from_secs(1);
/// The picture for the window: some time after the game came to the front, then rarely, because every capture disturbs it.
const FIRST: Duration = Duration::from_secs(15);
const AGAIN: Duration = Duration::from_secs(600);
/// Its part of the game's picture, in shares: without the corners, where games show the map and the player's number. The player
/// stands left of its middle.
const PART: (f32, f32, f32, f32) = (0.26, 0.14, 0.60, 0.72);

pub struct Program {
    world: World,
    line: Line,
    shop: plaza::Shop,
    guests: guests::Guests,
    feedback: feedback::Feedback,
    inbox: Option<Receiver<Msg>>,
    kept: Kept,
    plugins: BTreeMap<String, Found>,
    origins: Origins,
    window: bool,
    /// The page shows the panels.
    panels: bool,
    painter: Option<Painter>,
    painted: BTreeMap<(String, String), (Arc<Panel>, Own, String, Value)>,
    /// Pictures of plugins that were found, and the numbers for new names.
    images: BTreeMap<(String, String), String>,
    /// The list of places that a plugin's map is drawn from: its version, and its name for the page.
    maps: BTreeMap<String, (String, String)>,
    /// The pictures that the page needs for the part of a map that is seen.
    wants: (String, BTreeSet<String>),
    names: u64,
    /// Which games have a window now.
    there: BTreeSet<String>,
    looked: Option<Instant>,
    told: (Option<Instant>, String),
    says: (u64, String),
    /// The last run ended by itself, and the player has not said anything to that yet.
    crashed: bool,
}

fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

impl Program {
    pub fn new(world: World) -> (Program, Line) {
        let (send, inbox) = channel();
        let wake = Wake::default();
        let file = world.data.join("program.json");
        let mut says = (0, String::new());
        let kept = match std::fs::read(&file) {
            Err(_) => Kept::default(),
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
                // Kept for whoever wants to repair it; the next save would write over it.
                let _ = std::fs::rename(&file, file.with_extension("bad"));
                says = (1, format!("设置读不出来，已恢复默认：{e}"));
                Kept::default()
            }),
        };
        let line = Line { send, wake };
        let crashed = world.journal.crashed();
        if says.0 > 0 { world.journal.say(|| format!("! {}", says.1)); }
        let origins = Origins::read(&world.data);
        let mut p = Program { origins, world, line: line.clone(), shop: Default::default(), guests: Default::default(), feedback: Default::default(), inbox: Some(inbox), kept, plugins: BTreeMap::new(), window: false, panels: false, painter: None, painted: BTreeMap::new(), images: BTreeMap::new(), maps: BTreeMap::new(), wants: Default::default(), names: 0, there: BTreeSet::new(), looked: None, told: (None, String::new()), says, crashed };
        // The list says which names are ours.
        p.remember();
        p.remember_guests();
        p.scan();
        p.remember_draft();
        (p, line)
    }

    /// Until told to quit.
    pub fn run(mut self) {
        let Some(inbox) = self.inbox.take() else { return };
        let mut open: Option<(Host, Open)> = None;
        loop {
            let m = match &mut open {
                Some((host, o)) => {
                    let mut got = None;
                    host.run(|h| {
                        self.tick(Some((h, o)));
                        got = match inbox.try_recv() { Ok(m) => Some(m), Err(TryRecvError::Empty) => None, Err(TryRecvError::Disconnected) => Some(Msg::Quit) };
                        got.is_some()
                    });
                    got
                }
                None => {
                    self.tick(None);
                    match inbox.recv_timeout(if self.window { LOOK } else { Duration::from_secs(3600) }) { Ok(m) => Some(m), Err(RecvTimeoutError::Timeout) => None, Err(RecvTimeoutError::Disconnected) => Some(Msg::Quit) }
                }
            };
            match m {
                None => {}
                Some(Msg::Quit) => break,
                Some(Msg::Window(on)) => {
                    self.window = on;
                    self.told.1.clear();
                    if !on { self.show_panels(false); self.told.0 = None; }
                }
                Some(Msg::Shop(n)) => {
                    let list = matches!(n, News::List(_));
                    if let Err(e) = self.news(&mut open, n) { self.say(e); }
                    // It may have a name now that somebody else goes by, stop one, or tell that one is ours: a game that is open knows them as they were.
                    if list {
                        let game = open.as_ref().map(|o| o.1.game.clone()).filter(|g| self.bringer(g).map(|b| b.id.clone()).into_iter().chain(self.functions(g)).any(|p| self.plugins[&p].origin.from != Via::Ours && self.known().plugin(&p).is_some()));
                        let own = game.and_then(|g| self.pause(&mut open, &g, true));
                        self.scan();
                        self.stop_guests(&mut open);
                        if own.as_ref().is_some_and(|o| self.bringer(&o.0).is_some()) && let Err(e) = self.go_on(&mut open, own) { self.say(e); }
                    }
                }
                Some(Msg::Guest(g)) => { self.told.0 = None; if let Err(e) = self.guest(&mut open, g) { self.say(e); } }
                Some(Msg::Sent(s)) => { self.told.0 = None; self.sent(s); }
                Some(Msg::Do(v)) => {
                    self.told.0 = None;
                    self.note_order(&v);
                    if let Err(e) = self.order(&mut open, &v) { self.say(e); }
                }
            }
        }
        self.close(&mut open);
    }

    /// To the player.
    fn say(&mut self, text: String) {
        self.world.journal.say(|| format!("! said: {text}"));
        self.says = (self.says.0 + 1, text);
    }
    /// What the player does, without files of his and long texts.
    fn note_order(&self, v: &Value) {
        let short = |v: &Value| match v { Value::String(s) if s.len() > 60 => None, Value::String(s) => Some(s.clone()), Value::Bool(_) | Value::Number(_) => Some(v.to_string()), _ => None };
        // Those that the page sends by itself all the time, what the hub writes down anyway, and what the player writes.
        if ["hello", "scan", "say", "page", "draft", "shot", "drawn", "fault", "pictures"].contains(&v["do"].as_str().unwrap_or_default()) { return; }
        self.world.journal.say(|| format!("> {}{}", v["do"].as_str().unwrap_or("?"), ["game", "plugin", "id", "what", "how", "on", "value", "press", "size", "shade"].iter().filter_map(|k| Some(format!(" {k} {}", short(&v[*k])?))).collect::<String>()));
    }

    // ---- what there is

    fn scan(&mut self) {
        let mut all: Vec<PathBuf> = std::fs::read_dir(&self.world.plugins).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.join("plugin.toml").is_file() && f.join("plugin.wasm").is_file()).collect();
        all.sort();
        self.plugins.clear();
        // Why, and by which name the player knows it, if the reason is one for him.
        let (mut good, mut bad) = (vec![], vec![]);
        for folder in all {
            let text = std::fs::read_to_string(folder.join("plugin.toml")).unwrap_or_default();
            match Manifest::read(&text, For::Player) {
                Ok(m) => good.push((folder, m)),
                Err(_) if crate::package::newer(&text).is_some() => { let n = name(&folder); bad.push((folder, crate::package::EARLY.into(), n)); }
                Err(e) => bad.push((folder, e, String::new())),
            }
        }
        let now = now_ms();
        let list = self.known().clone();
        if self.origins.first && let Err(e) = self.origins.begin(&good, &list, now) { self.say(format!("没能保存：{e}")); }
        let mut sorted = vec![];
        for (folder, m) in good { match self.origins.of(&folder, &m, &list, now) { Ok(o) => sorted.push((folder, m, o)), Err(e) => bad.push((folder, e, String::new())) } }
        // Ours first, then who has been here longer.
        sorted.sort_by_key(|(_, _, o)| (o.from != Via::Ours, o.since));
        let taken = Taken::listed(self.known());
        for (folder, m, origin) in sorted {
            let why = if self.plugins.contains_key(&m.id) { Some(format!("已有同名插件 {}", m.id)) } else { self.stopped(&m.id, &origin).map(|w| format!("已下架：{w}")).or_else(|| self.not_beside(&m, &origin, &taken)) };
            match why.map_or(Ok(()), Err).and_then(|()| self.settled(&m.id, &origin)) {
                Ok(()) => { self.plugins.insert(m.id.clone(), Found { face: face(&folder, Some(&m)), folder, is: Ok(m), origin, name: String::new() }); }
                // The player reads this one, by the name that he knows.
                Err(e) => { self.plugins.insert(self.free(&name(&folder)), Found { folder, is: Err(e), face: Value::Null, origin, name: m.name }); }
            }
        }
        for (folder, e, called) in bad {
            self.plugins.insert(self.free(&name(&folder)), Found { folder, is: Err(e), face: Value::Null, origin: Origin::default(), name: called });
        }
    }
    /// A folder may be called as the plugin in another one is.
    fn free(&self, name: &str) -> String { let mut n = name.to_string(); while self.plugins.contains_key(&n) { n.push('\''); } n }
    /// Why it cannot be used together with those that are there already.
    fn not_beside(&self, m: &Manifest, origin: &Origin, taken: &Taken) -> Option<String> {
        if origin.from != Via::Ours && let Err(b) = taken.allows(m) { return Some(format!("{}，没有启用", b.say)); }
        let g = m.game.as_ref()?;
        let plain = |t: &String| t.split_whitespace().collect::<String>().to_lowercase();
        self.manifests().filter(|o| o.id != m.id).filter_map(|o| Some((o, o.game.as_ref()?))).find_map(|(o, of)| {
            if of.id == g.id { return Some(format!("「{}」已经带来了这个游戏", o.name)); }
            // Two that find the same window: the program would open one game for the other.
            (origin.from != Via::Ours && (of.window.class == g.window.class || of.window.class.is_empty() || g.window.class.is_empty()) && of.window.title.iter().any(|t| g.window.title.iter().any(|u| plain(t) == plain(u)))).then(|| format!("「{}」认的是同一个游戏窗口", o.name))
        })
    }
    /// Writes down where it came from. What another of that name has kept is put aside, and what this one had is there again; what it may
    /// fetch is asked anew if it is another's, or fetches from elsewhere.
    fn settled(&mut self, id: &str, origin: &Origin) -> Result<(), String> {
        let old = self.origins.get(id).cloned();
        if old.as_ref() == Some(origin) { return Ok(()); }
        // The same to the byte is the same plugin, whoever it is known to be by now.
        if let Some(old) = &old && old.line() != origin.line() && old.print != origin.print { self.change_hands(id, &old.line(), &origin.line())?; }
        if old.as_ref().is_none_or(|o| o.line() != origin.line() || !origin.deeds.new_to(&o.deeds).from.is_empty()) && self.kept.games.values_mut().fold(false, |any, g| g.fetch.remove(id).is_some() || any) { self.keep(); }
        self.origins.put(id, origin.clone())
    }
    fn change_hands(&self, id: &str, old: &str, new: &str) -> Result<(), String> {
        let (games, aside) = (self.world.data.join("games"), |line: &str| self.world.data.join("aside").join(id).join(seal::hex(&Sha256::digest(line)[..8])));
        let within = |at: &Path| std::fs::read_dir(at).into_iter().flatten().flatten().map(|g| g.file_name()).collect::<Vec<_>>();
        let go = |from: PathBuf, to: PathBuf| -> Result<(), String> {
            if !from.is_dir() || to.exists() { return Ok(()); }
            let say = |e: std::io::Error| format!("{}: {e}", to.display());
            if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(say)?; }
            std::fs::rename(&from, &to).map_err(say)
        };
        for g in within(&games) { go(games.join(&g).join(id), aside(old).join(&g))?; }
        for g in within(&aside(new)) { go(aside(new).join(&g), games.join(&g).join(id))?; }
        Ok(())
    }
    fn manifests(&self) -> impl Iterator<Item = &Manifest> { self.plugins.values().filter_map(|f| f.is.as_ref().ok()) }
    /// The plugin that brings this game.
    fn bringer(&self, game: &str) -> Option<&Manifest> { self.manifests().find(|m| m.game.as_ref().is_some_and(|g| g.id == game)) }
    /// What can be added to a game: all that finds there what it needs.
    fn functions(&self, game: &str) -> Vec<String> {
        let screens = |m: &&Manifest| m.awake_on.as_ref().is_none_or(|all| all.iter().any(|a| a.starts_with("*:") || a.split(':').next() == Some(game)));
        let mut fit: Vec<&Manifest> = self.manifests().filter(|m| m.game.is_none()).filter(screens).collect();
        loop {
            let gives: BTreeSet<&String> = self.bringer(game).into_iter().chain(fit.iter().copied()).flat_map(|m| &m.gives).collect();
            let n = fit.len();
            fit.retain(|m| m.needs.iter().all(|f| gives.contains(f)));
            if fit.len() == n { return fit.into_iter().map(|m| m.id.clone()).collect(); }
        }
    }
    /// The folder for all that is kept of a game. Not beside `program.json`: a game may have any name.
    fn state(&self, game: &str) -> PathBuf { self.world.data.join("games").join(game) }
    fn of(&mut self, game: &str) -> &mut Of { self.kept.games.entry(game.into()).or_default() }
    fn keep(&mut self) {
        let r = serde_json::to_vec_pretty(&self.kept).map_err(|e| e.to_string()).and_then(|b| files::put(&self.world.data.join("program.json"), &b));
        if let Err(e) = r { self.say(format!("没能保存：{e}")); }
    }

    // ---- the game that is open

    fn enter(&mut self, open: &mut Option<(Host, Open)>, game: &str) -> Result<(), String> {
        if open.as_ref().is_some_and(|o| o.1.game == game) { return Ok(()); }
        self.close(open);
        let m = self.bringer(game).ok_or(format!("没有这个游戏：{game}"))?.clone();
        let window = m.game.as_ref().map(|g| g.window.clone()).ok_or("")?;
        let (on, sight) = (Arc::new(AtomicBool::new(false)), Arc::new(Sight::new(self.world.journal.clone())));
        let gate = Gate { on: on.clone(), sight: sight.clone(), of: (self.world.source)(&window, sight.clone()) };
        let agreed = self.of(game).fetch.iter().filter(|f| *f.1).map(|f| f.0.clone()).collect();
        let options = Options { who: For::Player, state: self.state(game), every_ms: EVERY_MS, agreed, chosen: BTreeMap::new(), game: Some(game.into()), phone: self.world.phone, ours: Some(self.plugins.iter().filter(|p| p.1.is.is_ok() && p.1.origin.from == Via::Ours).map(|p| p.0.clone()).collect()) };
        let mut host = Host::new(options, Box::new(gate), (self.world.net)()?, None)?;
        host.log(self.world.journal.clone());
        if self.world.overlay { host.show(sight.clone(), show::Options { keys: true, moves: true }); }
        *self.line.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(host.waker()));
        let seen = panels(&std::fs::read(self.state(game).join("panels.json")).unwrap_or_default());
        let mut o = Open { game: game.into(), on, sight, window: String::new(), faults: BTreeMap::new(), seen, drawn: 0, state: Game::Gone, front: None, taken: None, joins: self.joins(game) };
        self.kept.game = game.into();
        self.keep();
        // The page shows the game at once; what its plugins have to say follows.
        self.tell(Some((&host, &o)));
        let off = self.of(game).off.clone();
        let bringer = m.id.clone();
        for id in std::iter::once(m.id).chain(self.functions(game).into_iter().filter(|f| !off.contains(f))) { self.add(&mut host, &mut o, &id); }
        *open = Some((host, o));
        for id in std::iter::once(bringer).chain(self.functions(game)) { let _ = self.data_again(game, &id, false); }
        Ok(())
    }
    fn add(&self, host: &mut Host, o: &mut Open, id: &str) {
        o.faults.remove(id);
        let Some(f) = self.plugins.get(id) else { return };
        if let Err(e) = host.add(&f.folder) { host.hub().report(id, &format!("cannot be loaded: {e}")); o.faults.insert(id.into(), e); }
    }
    /// All that is stopped begins again at once.
    fn raise(&self, host: &mut Host, o: &mut Open) {
        let all: BTreeSet<String> = { let h = host.hub(); h.slots.values().filter(|s| matches!(s.stage, Stage::Stopped(_))).map(|s| s.me.id.to_string()).chain(o.faults.keys().cloned()).collect() };
        for id in all { self.add(host, o, &id); }
    }
    fn close(&mut self, open: &mut Option<(Host, Open)>) {
        let Some((host, mut o)) = open.take() else { return };
        self.left(&host, &mut o);
        self.world.guides.store(false, Relaxed);
        *self.line.wake.lock().unwrap_or_else(|e| e.into_inner()) = None;
        drop(host);
        self.show_panels(false);
        self.images.clear();
        self.maps.clear();
        self.wants = Default::default();
        self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    /// The game is no longer in front, or no longer guided: what the window shows of it later is written down.
    fn left(&mut self, h: &Host, o: &mut Open) {
        let numbers: Vec<_> = { let hub = h.hub(); hub.slots.values().filter_map(|s| { let (n, note) = number(s.pages.get("home@1")?)?; Some((s.manifest.name.clone(), n, note)) }).collect() };
        // None yet, if it is left before its plugins have begun.
        if !numbers.is_empty() { self.of(&o.game).home = numbers; }
        if o.front.take().is_some() {
            self.of(&o.game).last = h.hub().now;
            let r = files::put(&self.state(&o.game).join("panels.json"), &written(&o.seen));
            if let Err(e) = r { h.hub().report("", &e); }
        }
        self.keep();
    }

    /// Looks at everything once, and tells the page.
    fn tick(&mut self, mut open: Option<(&Host, &mut Open)>) {
        if let Some((h, o)) = &mut open {
            if !o.joins.is_empty() { self.join(h, o); }
            let said: Vec<String> = h.hub().slots.values_mut().filter_map(|s| s.pages.remove("said@1")).collect();
            for text in said.iter().filter_map(|p| serde_json::from_str::<Value>(p).ok()?["text"].as_str().map(str::to_string)) { self.say(text); }
            let (state, size, walks, clear) = { let hub = h.hub(); if hub.drawn != o.drawn { o.drawn = hub.drawn; notice(&hub, &mut o.seen); } (hub.game, hub.size, hub.open.iter().any(|s| s.ends_with(":walking")), !hub.ours.iter().any(|r| r.meets(&part(hub.size)))) };
            if state != o.state {
                o.state = state;
                if state == Game::Front && self.world.journal.on() && let Some((w, _)) = o.sight.game() {
                    let now = crate::machine::window(w);
                    if now != o.window { self.world.journal.say(|| format!("the game's window: {now}")); o.window = now; }
                }
                if state == Game::Front { o.front.get_or_insert_with(Instant::now); } else if o.front.is_some() { self.left(h, o); }
            }
            let due = o.front.is_some_and(|f| f.elapsed() >= FIRST) && o.taken.is_none_or(|t| t.elapsed() >= AGAIN);
            if due && walks && clear && matches!(self.of(&o.game).ground, Ground::Art | Ground::Seen) { o.taken = Some(Instant::now()); take(h, size, self.state(&o.game).join(SEEN)); }
        }
        if !self.window { return; }
        self.look_now_and_then();
        if self.looked.is_none_or(|l| l.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            let games: Vec<(String, &Window)> = self.manifests().filter_map(|m| m.game.as_ref()).map(|g| (g.id.clone(), &g.window)).collect();
            let there = (self.world.there)(&games.iter().map(|g| g.1).collect::<Vec<_>>());
            let there = games.into_iter().zip(there).filter(|t| t.1).map(|t| t.0.0).collect();
            self.there = there;
        }
        // While the game runs the host wakes up all the time.
        let on = open.as_ref().is_some_and(|(_, o)| o.on.load(Relaxed));
        if on && self.told.0.is_some_and(|t| t.elapsed() < TELL) { return; }
        self.told.0 = Some(Instant::now());
        self.tell(open.map(|(h, o)| (h, &*o)));
    }
    fn tell(&mut self, open: Option<(&Host, &Open)>) {
        if !self.window { return; }
        let all = json!({ "games": self.games(), "last": self.kept.game, "open": open.map(|(h, o)| self.opened(h, o)), "shop": self.plaza(), "guests": self.guests(), "says": [self.says.0, self.says.1], "crashed": self.crashed, "feedback": self.feedback_state(), "notes": self.notes() }).to_string();
        if all != self.told.1 { (self.world.out)(all.clone()); self.told.1 = all; }
    }

    // ---- what the page knows

    fn games(&mut self) -> Vec<Value> {
        let all: Vec<(String, String, Value)> = self.manifests().filter_map(|m| {
            let g = m.game.as_ref()?;
            Some((g.id.clone(), m.name.clone(), self.plugins.get(&m.id)?.face.clone()))
        }).collect();
        all.into_iter().map(|(id, name, face)| {
            let how = self.of(&id).ground;
            let seen = matches!(how, Ground::Art | Ground::Seen).then(|| self.kept_picture(&id, SEEN)).flatten();
            let picture = match how { Ground::Art => self.art(&id).map(|a| a.0).or(seen.clone()), Ground::Seen => seen.clone(), Ground::Own => self.kept_picture(&id, OWN), Ground::None => None };
            let of = self.of(&id);
            json!({ "id": id, "name": name, "face": face, "picture": picture, "seen": seen, "ground": of.ground, "last": of.last, "home": of.home.first(), "there": self.there.contains(&id) })
        }).collect()
    }
    fn kept_picture(&self, game: &str, which: &str) -> Option<String> {
        let file = self.state(game).join(which);
        let at = file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        let name = format!("{which}-{game}-{at}");
        self.shelve(&name, file);
        Some(name)
    }
    fn shelve(&self, name: &str, file: PathBuf) {
        let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
        if !shelf.contains_key(name) { shelf.insert(name.into(), Where::Disk(file)); }
    }
    fn opened(&mut self, h: &Host, o: &Open) -> Value {
        let functions = self.functions(&o.game);
        let bringer = self.bringer(&o.game).map(|m| m.id.clone()).unwrap_or_default();
        let mut asked = vec![];
        let mut plugins = vec![];
        for id in std::iter::once(bringer.clone()).chain(functions) {
            let Some(m) = self.plugins.get(&id).and_then(|f| f.is.as_ref().ok()).cloned() else { continue };
            let is_function = id != bringer;
            let added = !is_function || !self.of(&o.game).off.contains(&id);
            let fault = o.faults.get(&id).cloned();
            let (stage, why, home, mut choice, map, settings, keys) = {
                let hub = h.hub();
                let slot = hub.slots.get(&id);
                let (stage, why) = match (fault, slot.map(|s| &s.stage)) { (Some(e), _) => ("stopped", e), (_, Some(Stage::Stopped(w))) if hub.trouble(&id).is_some() => ("stopped", w.clone()), _ if is_function && !m.needs.is_empty() && let Some(says) = hub.trouble(&bringer) => ("stopped", says.into()), (_, Some(Stage::Runs)) => ("runs", String::new()), _ => ("starts", String::new()) };
                let page = |form: &str| slot.and_then(|s| s.pages.get(form)).filter(|p| words::page(form, p).is_ok()).and_then(|p| serde_json::from_str::<Value>(p).ok());
                let settings: Vec<Value> = m.setting.iter().filter(|s| hub.has(&s.with)).map(|s| json!({ "id": s.id, "name": s.name, "value": hub.setting(&id, &s.id).map(String::from).or(s.text()), "choices": s.choices, "yes": s.choices.is_empty() && s.default.is_bool(), "number": s.default.is_integer() || s.default.is_float() })).collect();
                let keys: Vec<Value> = m.key.iter().filter(|k| !self.world.phone && hub.has(&k.with)).map(|k| json!({ "id": k.id, "name": k.name, "press": hub.press(&id, &k.id).unwrap_or(&k.default), "taken": hub.held_by_others(&id, &k.id) })).collect();
                (stage, why, page("home@1"), page("choice@1"), page("map@1"), settings, keys)
            };
            for f in choice.iter_mut().flat_map(images) { let new = f.as_str().filter(|f| !f.is_empty()).and_then(|f| self.image(h, &id, f)); *f = json!(new); }
            let map = map.and_then(|mut m| { m["file"] = json!(self.map(h, &id, m["file"].as_str()?, m["version"].as_str()?)?); Some(m) });
            // Agreed to for all sources of a plugin at once.
            if added && !m.data.is_empty() {
                let names = |whole: bool| { let mut all: Vec<&str> = m.data.iter().filter(|d| d.whole || !whole).map(|d| if d.name.is_empty() { m.name.as_str() } else { &d.name }).collect(); all.dedup(); all.join("、") };
                let mut from: Vec<String> = m.data.iter().flat_map(|d| d.from.all()).filter_map(|f| f.trim_start_matches("https://").split('/').next()).map(site).map(String::from).collect();
                // On a server that many share its name says nothing of whose it is.
                if self.origins.from(&id) != Via::Ours { from = m.data.iter().flat_map(|d| d.from.all()).map(|a| crate::package::whose(a)).collect(); }
                from.sort();
                from.dedup();
                let (all, missing, why) = h.hub().whole(&id);
                let live = self.data_state(&o.game, &m);
                asked.push(json!({ "plugin": id, "name": names(false), "from": from.join("、"), "on": self.of(&o.game).fetch.get(&id), "whole": names(true), "all": all, "missing": missing, "why": why, "live": live }));
            }
            plugins.push(json!({ "id": id, "name": m.name, "function": is_function, "added": added, "stage": stage, "why": why, "home": home, "choice": choice, "map": map, "settings": settings, "keys": keys }));
        }
        let on = o.on.load(Relaxed);
        let state = match o.state { _ if !on => "off", Game::Gone => "gone", Game::Covered => "covered", Game::Front => "front" };
        let own: Vec<Value> = { let hub = h.hub(); hub.host_keys().into_iter().filter(|_| !self.world.phone).map(|(_, id)| json!({ "id": id, "press": hub.press("", &id), "taken": hub.held_by_others("", &id) })).collect() };
        let (of, wants) = self.wants.clone();
        let pictures: serde_json::Map<_, _> = wants.into_iter().filter_map(|f| { let n = self.image(h, &of, &f)?; Some((f, json!(n))) }).collect();
        json!({ "game": o.game, "state": state, "pictures": pictures, "plugins": plugins, "fetch": asked, "keys": own, "panels": if self.panels { self.panels(h, o) } else { vec![] } })
    }
    /// The page's name for a picture of a plugin.
    fn image(&mut self, h: &Host, plugin: &str, file: &str) -> Option<String> {
        let key = (plugin.to_string(), file.to_string());
        if let Some(n) = self.images.get(&key) { return Some(n.clone()); }
        let at = h.hub().file(plugin, file).ok()?;
        let n = self.put(at, if file.ends_with(".json") { ".json" } else { "" });
        self.images.insert(key, n.clone());
        Some(n)
    }
    /// The same for a list of places, which is another one with each version.
    fn map(&mut self, h: &Host, plugin: &str, file: &str, version: &str) -> Option<String> {
        if let Some((v, n)) = self.maps.get(plugin) && v == version { return Some(n.clone()); }
        let at = h.hub().file(plugin, file).ok()?;
        let n = self.put(at, ".json");
        if let Some(old) = self.maps.insert(plugin.into(), (version.into(), n.clone())) {
            // With other places the charts may be others too.
            let gone: Vec<_> = self.images.extract_if(.., |k, _| k.0 == plugin && k.1.ends_with(".json")).map(|i| i.1).chain([old.1]).collect();
            let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
            for f in gone { shelf.remove(&f); }
        }
        Some(n)
    }
    /// `kind`: what its name ends with where the bytes do not tell what it is.
    fn put(&mut self, at: Where, kind: &str) -> String {
        self.names += 1;
        let n = format!("p{}{kind}", self.names);
        self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).insert(n.clone(), at);
        n
    }

    fn show_panels(&mut self, on: bool) {
        self.panels = on;
        if on { return; }
        self.painter = None;
        let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
        for p in std::mem::take(&mut self.painted).into_values() { shelf.remove(&p.2); }
    }
    /// The panels as the overlay's own painter draws them.
    fn panels(&mut self, h: &Host, o: &Open) -> Vec<Value> {
        let (scene, size, all) = {
            let mut hub = h.hub();
            let all: Vec<(String, Arc<Panel>, Own)> = o.seen.iter().filter(|((p, i), _)| hub.slots.get(p).is_some_and(|s| s.manifest.panel.iter().all(|n| n.id != *i || hub.has(&n.with)))).map(|((p, i), panel)| (p.clone(), hub.edged(panel), hub.own(p, i))).collect();
            let mut scene = hub.scene();
            let mut found = Pictures::new();
            for (plugin, panel, _) in &all { for i in panel.images() { if let Ok(at) = hub.file(plugin, i) { found.insert((plugin.clone(), i.into()), (0, at)); } } }
            scene.pictures = Arc::new(found);
            (scene, if hub.size.1 > 0 { hub.size } else { (2560, 1440) }, all)
        };
        all.into_iter().filter_map(|(plugin, panel, own)| {
            let key = (plugin.clone(), panel.id.clone());
            if self.painted.get(&key).is_none_or(|p| (&p.0, p.1) != (&panel, own)) {
                let (image, at) = match self.paint(&scene, &plugin, &panel, own, size) { Ok(i) => i, Err(e) => { h.hub().report("", &format!("the preview: {e}")); return None } };
                let at = json!({ "x": at.x, "y": at.y, "w": at.w, "h": at.h, "wide": size.0, "high": size.1 });
                let name = self.put(Where::Bytes(image.png().ok()?.into()), "");
                if let Some(old) = self.painted.insert(key.clone(), (panel, own, name, at)) { self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).remove(&old.2); }
            }
            let p = self.painted.get(&key)?;
            let name = self.plugins.get(&plugin).and_then(|f| f.is.as_ref().ok()).and_then(|m| m.panel.iter().find(|n| n.id == key.1).map(|n| &n.name).or(Some(&m.name)));
            Some(json!({ "plugin": plugin, "id": key.1, "name": name, "image": p.2, "at": p.3, "size": own.size, "shade": own.shade, "own": own != h.hub().first() }))
        }).collect()
    }
    fn paint(&mut self, scene: &Scene, plugin: &str, panel: &Arc<Panel>, own: Own, size: (u32, u32)) -> crate::draw::canvas::Result<(Image, Rect)> {
        let painter = match &mut self.painter { Some(p) => p, none => none.insert(Painter::new()?) };
        let mut scene = scene.clone();
        // Its pictures are those of what is in the scene, and nothing is while no game runs.
        scene.panels = vec![(plugin.to_string(), panel.clone())];
        scene.own = [((plugin.to_string(), panel.id.clone()), own)].into();
        painter.alone(&scene, plugin, panel, size)
    }

    // ---- what the player does

    fn order(&mut self, open: &mut Option<(Host, Open)>, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        let on = v["on"].as_bool().unwrap_or_default();
        match t("do") {
            // A new page knows nothing yet.
            "hello" => { self.told.1.clear(); return Ok(()) }
            "enter" => return self.enter(open, t("game")),
            // Back to all games: one that is guided goes on.
            "leave" => { if open.as_ref().is_some_and(|o| !o.1.on.load(Relaxed)) { self.close(open); } return Ok(()) }
            "say" => return Err(t("text").into()),
            // Of the page itself: the version of the browser that draws it, and what went wrong in it.
            "drawn" => { let by: String = t("by").chars().take(40).collect(); self.world.journal.say(|| format!("page: drawn by browser {by}")); return Ok(()) }
            "fault" => { let what: String = t("text").chars().take(400).map(|c| if c.is_control() { ' ' } else { c }).collect(); self.world.journal.say(|| format!("! page: {what}")); return Ok(()) }
            "scan" => { self.scan(); return Ok(()) }
            "add" | "accept" | "refuse" | "use" | "delete" => return self.guest_order(open, v),
            "plaza" => { self.scan(); self.ask_later(); return self.plaza_opened() }
            "look" => return self.look(),
            "draft" | "shot" | "unshot" | "send" | "seen" | "pack" => return self.feedback_order(v),
            "calm" => { self.crashed = false; return Ok(()) }
            "quiet" => { self.kept.quiet = on; self.keep(); return Ok(()) }
            "read" => { self.quiet_notes(on); return Ok(()) }
            "get" => return self.get(open, t("game"), t("id")),
            "remove" => return self.remove(open, t("game"), t("id")),
            "renew" => return self.renew(open, v["what"] == "program"),
            "ground" => return self.set_ground(t("game"), t("how"), t("file")),
            _ => {}
        }
        let (host, o) = open.as_mut().ok_or("no game is open")?;
        let (plugin, id) = (t("plugin"), t("id"));
        match t("do") {
            "start" => {
                o.on.store(on, Relaxed);
                self.world.guides.store(on, Relaxed);
                if on { self.raise(host, o); } else { self.left(host, o); }
            }
            // To its page, which has events of its own.
            // A file that it offers there: `file` is the plugin's name for it, `to` where the player wants it.
            "export" => {
                let at = host.hub().file(plugin, t("file")).map_err(|_| "没有可以导出的")?;
                at.read().and_then(|b| files::put(Path::new(t("to")), &b)).map_err(|e| format!("没能保存：{e}"))?;
                self.say("已导出".into());
            }
            // Before 0.3.5 they are taken back one by one.
            "page" if id == "back" && v["value"]["ids"].is_array() && self.plugins.get(plugin).and_then(|f| f.is.as_ref().ok()).and_then(|m| crate::contract::parts(&m.interface)).is_some_and(|i| i < (0, 3, 5)) => {
                for i in v["value"]["ids"].as_array().into_iter().flatten() { host.hub().page(plugin, id, &json!({ "id": i }).to_string())?; }
            }
            "page" => { let value = match &v["value"] { Value::String(s) => s.clone(), v => v.to_string() }; host.hub().page(plugin, id, &value)?; }
            "set" => {
                host.hub().set_setting(plugin, id, t("value"))?;
                // Other data: the plugins begin anew with it.
                if self.plugins.get(plugin).and_then(|f| f.is.as_ref().ok()).is_some_and(|m| m.chooses(id)) {
                    let game = o.game.clone();
                    let own = self.pause(open, &game, true);
                    return self.go_on(open, own);
                }
            }
            "pictures" => self.wants = (plugin.into(), v["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).take(400).collect()),
            "data" => { let game = o.game.clone(); return self.data_again(&game, plugin, true); }
            "key" => host.hub().set_key(plugin, id, t("press"))?,
            "put" => {
                let mut hub = host.hub();
                let was = hub.own(plugin, id);
                let n = |k: &str, or: f32| v[k].as_f64().map_or(or, |n| n as f32);
                hub.put(plugin, id, v["size"].is_number().then(|| Own { size: n("size", 1.0), shade: n("shade", 1.0), ..was }))?;
            }
            "panels" => self.show_panels(on),
            "fetch" => { self.of(&o.game).fetch.insert(plugin.into(), on); self.keep(); host.hub().let_fetch(plugin, on); }
            "again" => { self.add(host, o, plugin); self.raise(host, o); }
            other => return Err(format!("unknown order \"{other}\"")),
        }
        host.wake();
        Ok(())
    }
    fn set_ground(&mut self, game: &str, how: &str, file: &str) -> Result<(), String> {
        self.bringer(game).ok_or("no such game")?;
        if how == "own" {
            let b = std::fs::read(file).map_err(|e| e.to_string())?;
            Image::decode(&b).map_err(|_| "这张图打不开，请选 PNG、JPG 或 WebP")?;
            files::put(&self.state(game).join(OWN), &b)?;
        }
        self.of(game).ground = match how { "seen" => Ground::Seen, "own" => Ground::Own, "none" => Ground::None, _ => Ground::Art };
        self.keep();
        Ok(())
    }
}

fn face(folder: &Path, m: Option<&Manifest>) -> Value {
    let Some(g) = m.and_then(|m| m.game.as_ref()) else { return Value::Null };
    let own = g.skin.as_ref().and_then(|s| std::fs::read_to_string(folder.join(s)).ok()).and_then(|t| Skin::read(&t).ok()).unwrap_or_default().window;
    let colors = [("color", own.color), ("accent", own.accent), ("shade", own.shade), ("sky", own.sky), ("ground", own.ground)].map(|(n, c)| (n.to_string(), json!(c.to_string())));
    std::iter::once(("title".to_string(), json!(own.title))).chain(colors).collect::<serde_json::Map<_, _>>().into()
}

/// Whose a host is: its last two names, or three below such as "com.cn".
fn site(host: &str) -> &str {
    let mut dots = host.rmatch_indices('.').map(|d| d.0);
    let (Some(last), Some(second)) = (dots.next(), dots.next()) else { return host };
    let at = if host.len() - last == 3 && last - second <= 4 { dots.next() } else { Some(second) };
    at.map_or(host, |a| &host[a + 1..])
}
fn number(page: &str) -> Option<(f64, String)> { let v: Value = serde_json::from_str(page).ok()?; Some((v["number"].as_f64()?, v["note"].as_str()?.into())) }

/// The places of all names of pictures in a page.
fn images(choice: &mut Value) -> Vec<&mut Value> {
    let Some(c) = choice.as_object_mut() else { return vec![] };
    let mut all = vec![];
    for (k, v) in c.iter_mut() {
        let list = v.as_array_mut().into_iter().flatten();
        match k.as_str() {
            "groups" => all.extend(list.filter_map(|g| g.get_mut("kinds")?.as_array_mut()).flatten().filter_map(|k| k.get_mut("image"))),
            "recent" => all.extend(list.filter_map(|r| r.get_mut("image"))),
            _ => {}
        }
    }
    all
}

/// A panel says more at one time than at another; the fullest stays.
fn notice(hub: &Hub, seen: &mut BTreeMap<(String, String), Arc<Panel>>) {
    for (plugin, p) in hub.scene().panels.into_iter().filter(|(_, p)| p.movable && p.outline().is_none()) {
        let key = (plugin, p.id.clone());
        if seen.get(&key).is_none_or(|s| s.pieces.len() <= p.pieces.len()) { seen.insert(key, p); }
    }
}
fn written(seen: &BTreeMap<(String, String), Arc<Panel>>) -> Vec<u8> {
    json!(seen.iter().map(|((plugin, _), p)| json!({ "plugin": plugin, "panel": **p })).collect::<Vec<_>>()).to_string().into_bytes()
}
/// Those that cannot be read are left out: they are only a preview.
fn panels(b: &[u8]) -> BTreeMap<(String, String), Arc<Panel>> {
    #[derive(Deserialize)]
    struct Of { plugin: String, panel: Panel }
    let all: Vec<Value> = serde_json::from_slice(b).unwrap_or_default();
    all.into_iter().filter_map(|v| serde_json::from_value::<Of>(v).ok()).map(|o| ((o.plugin, o.panel.id.clone()), Arc::new(o.panel))).collect()
}

fn part(size: (u32, u32)) -> Rect { let (w, h) = (size.0 as f32, size.1 as f32); Rect { x: (w * PART.0) as i32, y: (h * PART.1) as i32, w: (w * PART.2) as u32, h: (h * PART.3) as u32 } }
/// A picture for the window, written by a thread of its own: making the file takes a while.
fn take(h: &Host, size: (u32, u32), to: PathBuf) {
    let Some(p) = part(size).inside(size).and_then(|at| h.picture(at)) else { return };
    std::thread::spawn(move || {
        // One that is dark all over says nothing: a loading screen, a black moment.
        if p.px.chunks_exact(4 * 97).filter(|p| p[..3].iter().any(|c| *c > 40)).count() * 5 < p.px.len() / (4 * 97) { return; }
        let i = Image { w: p.at.w, h: p.at.h, rgba: p.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() };
        if let Err(e) = i.png().and_then(|b| files::put(&to, &b)) { eprintln!("{e}"); }
    });
}
