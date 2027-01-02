//! The program behind its window: which games and plugins there are, the game that is open, and what the window's page
//! knows of it. It draws no window of its own and goes on without one.
//!
//! The page gets everything as one JSON value whenever something in it has changed, and sends back what the player does as
//! `{"do": …}`. `Program::order` lists what it may send.

mod account;
mod commons;
mod feedback;
mod guests;
mod heirs;
mod joins;
mod mirror;
mod plaza;
mod shots;
mod usage;
/// Unix time in milliseconds.
pub fn now_ms() -> u64 { plaza::now_ms() }

use crate::draw::{layout, paint::Painter, skin::Skin};
use crate::files::{self, Files, Net, Where};
use crate::host::{Common, Host, Overlay, Source, Told};
use crate::hub::{Game, Hub, Options, Stage};
use crate::journal::{self, Journal};
use crate::keys::{Action, Before, Given, Keys};
use crate::live::{self, Sight, show};
use crate::manifest::{Manifest, Window};
use crate::me::{self, Me as MeFolder, Mended};
use crate::origins::{Origin, Origins, Via};
use crate::overlay::{Own, Panel, Pictures, Scene};
use crate::package::{Deeds, Taken, Whole};
use crate::picture::{Image, Rect, Shot};
use crate::seal;
use crate::shop::{Address, News};
use crate::store::Page;
use crate::traffic::Traffic;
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
    /// Whether there is a window that can be seen: for a small one below on the screen nothing is made.
    Window(bool),
    /// From the thread that fetches plugins and the program.
    Shop(News),
    /// From the threads that fetch plugins by others.
    Guest(guests::Got),
    /// From the thread that sends what the player wants to tell.
    Sent(feedback::Sent),
    /// From the threads that ask for what players put down for each other.
    Commons(commons::Got),
    /// From the threads that let him in, and that lay his records together.
    Account(Box<account::Told>),
    /// From the thread that sends the text of a run that is over.
    Usage(usage::Went),
    Quit,
}

type Wake = Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;
/// Tells the program something, from any thread.
#[derive(Clone)]
pub struct Line { send: Sender<Msg>, wake: Wake }
impl Msg {
    /// For the log: what it is, without what it brings.
    fn name(&self) -> String {
        match self {
            Msg::Do(v) => ["do", "what", "id"].iter().filter_map(|k| v[k].as_str()).filter(|t| !t.is_empty()).map(journal::id).collect::<Vec<_>>().join(" "),
            Msg::Window(_) => "the window".into(),
            Msg::Shop(_) => "news from the plaza".into(),
            Msg::Guest(_) => "news of plugins by others".into(),
            Msg::Sent(_) => "a feedback".into(),
            Msg::Commons(_) => "news from the players".into(),
            Msg::Account(_) => "news of the account".into(),
            Msg::Usage(_) => "a log that went".into(),
            Msg::Quit => "the end".into(),
        }
    }
}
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
    /// Which of these windows is in front.
    pub front: Box<dyn Fn(&[&Window]) -> Option<usize> + Send>,
    /// Whose controller is there: "xbox", "playstation" or "switch".
    pub pad: Box<dyn Fn() -> Option<&'static str> + Send>,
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
    /// He has called the window with a key while he played. True: it comes before all else; false: only the page has to be there, which
    /// says itself whether the window is to lie on the game.
    pub show: Box<dyn Fn(bool) + Send>,
    pub shelf: Shelf,
    /// Where what happens is written down, and how a file is shown to the player in its folder.
    pub journal: Journal,
    pub reveal: Box<dyn Fn(&Path) + Send>,
    /// Whether the program has something to do without its window: a game is being guided, or would be as soon as it is played.
    pub guides: Arc<AtomicBool>,
}

/// What is kept in `program.json`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept { /// The one chosen last.
    game: String, games: BTreeMap<String, Of>, plugins: BTreeMap<String, About>,
    /// His own order of the games: the first is his favourite. Those that are not in it follow.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    order: Vec<String>,
    /// When it last looked for new versions, in Unix milliseconds.
    looked: u64,
    /// What is new that he does not want to see again.
    read: BTreeSet<String>,
    /// The version of this program with which our plugins were last all as the list has them.
    with: String,
    /// Whether the text of his runs goes to our service.
    usage: usage::Kept }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Of {
    /// When it was guided last, in Unix milliseconds.
    last: u64,
    ground: Ground,
    /// The plugin that goes on with what was kept for the game until 0.3.6, and with what an older program beside this one still has.
    #[serde(skip_serializing_if = "String::is_empty")]
    heir: String,
    /// Until 0.3.6 this was kept for each game; it goes over to its plugins, see `heirs`.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    off: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    fetch: BTreeMap<String, bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    home: Vec<(String, f64, String)>,
}
/// Of one plugin.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct About {
    /// The player has switched it off.
    off: bool,
    /// Whether it may fetch from the network, as far as he has said so.
    fetch: Option<bool>,
    /// The numbers of its home when it guided last.
    home: Vec<(String, f64, String)>,
}
/// What the window shows behind everything: a picture by the game's makers, the game as it was seen last, a picture of the player's,
/// or none. `last` was what everybody had before there were any by the makers, chosen or not.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Ground { #[default] #[serde(alias = "last")] Art, Seen, Own, None }
/// The game as it was seen last, and the picture of the player's.
const SEEN: &str = "last.png";
/// What is kept for all games.
const SETTINGS: &str = "program.json";
/// What the player presses.
const KEYS: &str = "keys.json";
/// Until a file that could not be written is tried again.
const RETRY: Duration = Duration::from_secs(5);
const OWN: &str = "own";
/// Under this name the shelf has the file of the player's own map: no plugin can be called so.
const MINE: &str = "my/";

/// A plugin's folder; `Err`: why it cannot be used. `face`: how the window looks for its game.
struct Found { folder: PathBuf, is: Result<Whole, String>, face: Value, origin: Origin, /// Of one that is all right but may not be used; else nothing.
    name: String }

/// The game that is open, with a seat for each of its plugins that is on.
struct Open {
    game: String,
    on: Arc<AtomicBool>,
    sight: Arc<Sight>,
    common: Common,
    told: Told,
    /// Gone before the seats: it shows what they have.
    _overlay: Option<Overlay>,
    seats: BTreeMap<String, Seat>,
    /// How its window was written down last.
    window: String,
    state: Game,
    /// Since when it has been in front, and when a picture of it was taken last.
    front: Option<Instant>,
    taken: Option<Instant>,
}
/// One plugin in the open game. No other knows of it.
struct Seat {
    host: Host,
    /// Why a part could not be loaded.
    faults: BTreeMap<String, String>,
    /// Panels as they were seen last, each at its fullest: a sleeping plugin shows none, and the player sets them up here.
    seen: BTreeMap<(String, String), Arc<Panel>>,
    /// What stands on the page for those that nobody has seen yet, see `samples`. Never written down.
    samples: BTreeMap<(String, String), Arc<Panel>>,
    drawn: u64,
    joins: joins::Joins,
    /// It is ours and knows the places of the game: what players put down for each other goes with it.
    land: bool,
}
impl Open {
    fn land(&self) -> Option<(&Host, &Open)> { self.seats.values().find(|s| s.land).map(|s| (&s.host, self)) }
    /// A plugin of which something runs.
    fn seat(&mut self, id: &str) -> Result<&mut Seat, String> { self.seats.get_mut(id).ok_or(format!("{id} is not on")) }
}

/// On a PC a game is guided as long as one of its functions is on; on a phone the player begins it, because Android asks him each time.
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
    fn alone(&self, at: &crate::picture::Rect) -> bool { self.of.alone(at) }
}

/// The rate of captures until the one that disturbs the game least is known, see docs/interface-notes.md.
const EVERY_MS: u32 = 100;
/// How often the page hears of changes while a game is guided.
const TELL: Duration = Duration::from_millis(100);
const LOOK: Duration = Duration::from_secs(1);
/// Whoever presses something notices when nothing happens for so long.
const LONG: Duration = Duration::from_millis(300);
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
    mirror: mirror::Mirror,
    feedback: feedback::Feedback,
    commons: commons::Commons,
    shots: shots::Shots,
    usage: usage::Usage,
    account: account::Account,
    inbox: Option<Receiver<Msg>>,
    kept: Kept,
    plugins: BTreeMap<String, Found>,
    origins: Origins,
    window: bool,
    /// The page shows the panels.
    panels: bool,
    painter: Option<Painter>,
    painted: BTreeMap<(String, String), (Arc<Panel>, Own, String, Value, (i32, i32))>,
    /// What the player presses, in all games.
    keys: Keys,
    /// Pictures of plugins that were found, and the numbers for new names.
    images: BTreeMap<(String, String), String>,
    /// The list of places that a plugin's map is drawn from: its version, and its name for the page.
    maps: BTreeMap<String, (String, String)>,
    /// The pictures that the page needs for the part of a map that is seen.
    wants: (String, String, BTreeSet<String>),
    names: u64,
    /// Which games have a window now.
    there: BTreeSet<String>,
    /// Whose controller is there.
    pad: Option<&'static str>,
    looked: Option<Instant>,
    /// When it was looked which game is in front, and the one that is, if another is open.
    faced: Option<Instant>,
    turn: Option<String>,
    told: (Option<Instant>, String),
    /// The last, with its number, and for how many milliseconds it is shown if not for as long as others.
    says: (u64, String, u64),
    /// The backups of the files that belong to no game.
    me: MeFolder,
    /// What was broken, until the page has shown it.
    mended: Vec<Mended>,
    /// What could not be written, by its file, and when it was tried last; and files that are there and could not be read: they are left alone.
    unwritten: BTreeMap<PathBuf, Page>,
    tried: Instant,
    shut: BTreeSet<PathBuf>,
    /// The last run ended by itself, and the player has not said anything to that yet.
    crashed: bool,
    /// Plugins that the record from before 0.4.0 could not be given to yet: they get no seat, or they would begin an empty one in its place.
    late: BTreeSet<String>,
    /// What the player's clock says, and the day that there are backups of.
    clock: Box<dyn Fn() -> u64 + Send>,
    day: u64,
    traffic: Traffic,
}

/// What in an order says a word of the page's or an id. All else is the player's: what he has written, or where he wants a file.
const OURS: [&str; 15] = ["do", "game", "in", "plugin", "id", "what", "how", "press", "part", "line", "of", "route", "map", "looks", "sign"];
/// What went wrong with an order, for the log.
fn without(text: &str, order: &Value) -> String {
    fn his<'a>(key: &str, v: &'a Value, to: &mut Vec<&'a str>) {
        match v {
            Value::String(s) if s.chars().count() > 1 && !(OURS.contains(&key) && journal::id(s) == *s) => to.push(s),
            Value::Array(l) => l.iter().for_each(|v| his(key, v, to)),
            Value::Object(o) => o.iter().for_each(|(k, v)| his(k, v, to)),
            _ => {}
        }
    }
    let mut all = vec![];
    his("", order, &mut all);
    all.sort_by_key(|s| std::cmp::Reverse(s.len()));
    let mut text = text.to_string();
    for s in all { text = text.replace(s, journal::HIDDEN); }
    journal::unquoted(&text)
}
fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

impl Program {
    pub fn new(mut world: World) -> (Program, Line) {
        let (begun, traffic) = (Instant::now(), Traffic::default());
        let (net, sums) = (world.net, traffic.clone());
        world.net = Box::new(move || Ok(sums.counted(net()?)));
        let (send, inbox) = channel();
        let wake = Wake::default();
        let line = Line { send, wake };
        let crashed = world.journal.crashed();
        let origins = Origins::read(&world.data);
        let me = MeFolder::of_all(&world.data);
        let mut p = Program { origins, keys: Keys::default(), me, mended: vec![], unwritten: BTreeMap::new(), tried: Instant::now(), shut: BTreeSet::new(), world, line: line.clone(), account: Default::default(), shop: Default::default(), guests: Default::default(), mirror: Default::default(), feedback: Default::default(), commons: Default::default(), shots: Default::default(), usage: Default::default(), inbox: Some(inbox), kept: Kept::default(), plugins: BTreeMap::new(), window: false, panels: false, painter: None, painted: BTreeMap::new(), images: BTreeMap::new(), maps: BTreeMap::new(), wants: Default::default(), names: 0, there: BTreeSet::new(), pad: None, looked: None, faced: None, turn: None, told: (None, String::new()), says: (0, String::new(), 0), crashed, late: BTreeSet::new(), clock: Box::new(|| now_ms().saturating_add_signed(crate::machine::ahead_of_utc_ms())), day: 0, traffic };
        // As it was before this program makes anything of it.
        p.back_up();
        p.day = (p.clock)() / me::DAY_MS;
        p.kept = p.mend(SETTINGS, "设置", |b| serde_json::from_slice(b).ok()).unwrap_or_default();
        p.remember_usage();
        p.keys = p.mend(KEYS, "按键", |b| serde_json::from_slice(b).ok()).unwrap_or_else(|| Keys { before: keys_of(&p.world.data), games: BTreeMap::new() });
        // The list says which names are ours.
        p.remember();
        p.hide_online();
        p.remember_guests();
        p.remember_mirror();
        p.scan();
        p.remember_draft();
        p.remember_commons();
        p.world.journal.say(|| format!("began in {} ms: {} plugins, {} of them on, last game {}{}", begun.elapsed().as_millis(), p.plugins.len(), p.plugins.keys().filter(|i| p.is_on(i)).count(), journal::id(&p.kept.game), crate::machine::free(&p.world.data).map_or(String::new(), |n| format!(", {} GB free on the disk", n >> 30))));
        (p, line)
    }
    /// Another clock to tell the days of the backups by, in milliseconds: a test does not wait for tomorrow.
    pub fn with_clock(self, clock: impl Fn() -> u64 + Send + 'static) -> Program { Program { clock: Box::new(clock), ..self } }

    /// Until told to quit.
    pub fn run(mut self) {
        let Some(inbox) = self.inbox.take() else { return };
        let mut open: Option<Open> = None;
        loop {
            let m = match &mut open {
                Some(o) if !o.seats.is_empty() => loop {
                    self.tick(Some(o));
                    match inbox.try_recv() { Ok(m) => break Some(m), Err(TryRecvError::Disconnected) => break Some(Msg::Quit), Err(TryRecvError::Empty) => if self.turn.is_some() { break None } }
                    Host::round(&o.common, &mut o.seats.values_mut().map(|s| &mut s.host).collect::<Vec<_>>(), &mut o.told);
                },
                o => {
                    self.tick(o.as_mut());
                    match inbox.recv_timeout(if self.turn.is_some() { Duration::ZERO } else if self.window || !self.world.phone && self.world.guides.load(Relaxed) { LOOK } else if !self.unwritten.is_empty() { RETRY } else { Duration::from_secs(3600) }) { Ok(m) => Some(m), Err(RecvTimeoutError::Timeout) => None, Err(RecvTimeoutError::Disconnected) => Some(Msg::Quit) }
                }
            };
            let (begun, what) = (Instant::now(), m.as_ref().map(Msg::name));
            match m {
                None => {}
                Some(Msg::Quit) => break,
                Some(Msg::Window(on)) => {
                    self.window = on;
                    self.told.1.clear();
                    if on { self.usage_seen(); }
                    // The page may still be there, and show what it showed when it is seen again.
                    if !on { self.unpaint(); self.told.0 = None; if let Some(o) = &open { arranged(o); } }
                }
                Some(Msg::Shop(n)) => {
                    let list = matches!(n, News::List(_));
                    if let Err(e) = self.news(&mut open, n) { self.say(e); }
                    // It may have a name now that somebody else goes by, stop one, or tell that one is ours: whose what it has kept is may be another then.
                    if list {
                        self.hide_online();
                        let others: Vec<String> = open.iter().flat_map(|o| o.seats.keys()).filter(|p| self.origins.from(p) != Via::Ours && self.known().plugin(p).is_some()).cloned().collect();
                        for p in &others { self.leave(&mut open, p); }
                        self.scan_again(&mut open);
                        for p in &others { self.take_seat(&mut open, p); }
                    }
                }
                Some(Msg::Guest(g)) => { self.told.0 = None; if let Err(e) = self.guest(&mut open, g) { self.say(e); } }
                Some(Msg::Account(t)) => { self.told.0 = None; self.account_told(&mut open, *t); }
                Some(Msg::Commons(g)) => { self.told.0 = None; if let Err(e) = self.commons_got(&mut open, g) { self.say(e); } }
                Some(Msg::Usage(w)) => self.usage_went(w),
                Some(Msg::Sent(s)) => { self.told.0 = None; self.sent(s); }
                Some(Msg::Do(v)) if self.of_page(&v) => {}
                Some(Msg::Do(v)) => {
                    self.told.0 = None;
                    self.note_order(&v);
                    // A reason in English is for the log alone.
                    if let Err(e) = self.order(&mut open, &v) { let log = without(&e, &v); self.say_but(if e.is_ascii() { String::new() } else { e }, &log); }
                }
            }
            if let Some(g) = self.turn.take() && let Err(e) = self.enter(&mut open, &g) { self.say(e); }
            self.serve(&mut open);
            if begun.elapsed() >= LONG { self.world.journal.say(|| format!("slow: {} took {} ms", what.as_deref().unwrap_or("the game in front"), begun.elapsed().as_millis())); }
        }
        self.close(&mut open);
        self.write_again();
        self.traffic.tell(&self.world.journal, true);
    }

    /// The plugins of a game, those that are ours first, then who has been here longer.
    fn of_game(&self, game: &str) -> Vec<String> {
        let mut all: Vec<(&String, &Found)> = self.plugins.iter().filter(|(_, f)| f.is.as_ref().is_ok_and(|w| w.game().id == game)).collect();
        all.sort_by_key(|(_, f)| (f.origin.from != Via::Ours, f.origin.since));
        all.into_iter().map(|p| p.0.clone()).collect()
    }
    fn whole(&self, id: &str) -> Option<&Whole> { self.plugins.get(id)?.is.as_ref().ok() }
    fn is_on(&self, id: &str) -> bool { !self.kept.plugins.get(id).is_some_and(|a| a.off) }
    /// Whether a plugin of this game is on.
    fn works(&self, game: &str) -> bool { self.of_game(game).iter().any(|p| self.is_on(p)) }
    /// The games of the plugins that are there, and how the window of each is found.
    fn windows(&self) -> Vec<(String, Window)> {
        let games: BTreeSet<&str> = self.wholes().map(|w| w.game().id.as_str()).collect();
        games.into_iter().filter_map(|g| Some((g.to_string(), self.whole(self.of_game(g).first()?)?.game().window.clone()))).collect()
    }
    /// On a PC the game that is open is guided as soon as there is something to do in it.
    fn serve(&mut self, open: &mut Option<Open>) {
        if self.world.phone { return; }
        let any = self.plugins.keys().any(|p| self.whole(p).is_some() && self.is_on(p));
        self.world.guides.store(any, Relaxed);
        let Some(o) = open else { return };
        let on = !o.seats.is_empty();
        if o.on.swap(on, Relaxed) == on { return; }
        self.note_guides(&o.game, on);
        if !on { self.left(o); }
    }
    fn note_guides(&self, game: &str, on: bool) { self.world.journal.say(|| format!("guiding in {game}: {}", if on { "on" } else { "off" })); }
    /// On a PC the game in front is the one that is open.
    fn face_the_game(&mut self, open: Option<&str>) {
        if self.world.phone || self.faced.is_some_and(|f| f.elapsed() < LOOK) { return; }
        self.faced = Some(Instant::now());
        let games = self.windows();
        let front = (self.world.front)(&games.iter().map(|g| &g.1).collect::<Vec<_>>()).map(|i| games[i].0.clone());
        self.turn = front.filter(|g| Some(g.as_str()) != open && self.works(g));
    }

    /// Why something did not work goes into the log, and the player reads `text`.
    fn instead(&self, text: &str, what: &str, why: impl std::fmt::Display) -> String { self.world.journal.say(|| format!("! {what}: {why}")); text.into() }
    /// The disk did not take a file.
    fn unsaved(&self, what: &str, why: impl std::fmt::Display) -> String { self.instead(files::FULL, &format!("{what} not written"), why) }
    /// Something was not kept, and the disk need not be why.
    fn unkept(&self, what: &str, why: impl std::fmt::Display) -> String { self.instead("没存上，再试一次", &format!("{what} not kept"), why) }
    /// To the player.
    fn say(&mut self, text: String) { let log = text.clone(); self.say_but(text, &log); }
    /// The same when his own words are in it, or where a file of his lies: `log` says it without them.
    fn say_but(&mut self, text: String, log: &str) {
        self.world.journal.say(|| format!("! said: {log}"));
        self.says = (self.says.0 + 1, text, 0);
    }
    /// What the player does. Of what he has written or picked only that it was there.
    fn note_order(&self, v: &Value) {
        // Those that the page sends by itself all the time, what the hub writes down anyway, what the player writes, and his key.
        let what = v["do"].as_str().unwrap_or("?");
        if ["cdk", "sign", "hello", "healed", "scan", "say", "page", "draft", "shot", "pictures"].contains(&what) { return; }
        let v_what = v["what"].as_str().unwrap_or_default();
        self.world.journal.say(|| format!("> {}{}", journal::id(what), v.as_object().into_iter().flatten().filter(|o| *o.0 != "do").filter_map(|(k, v)| match v {
            Value::String(s) if s.is_empty() => None,
            // `value` is a word of the page's where he chooses what he looks at or what comes of the pictures of others.
            Value::String(s) => Some(format!(" {k} {}", if OURS.contains(&k.as_str()) || k == "value" && what == "commons" && ["looks", "pictures"].contains(&v_what) { journal::id(s) } else { journal::HIDDEN.into() })),
            Value::Bool(_) | Value::Number(_) => Some(format!(" {k} {v}")),
            // Of a list only how long it is.
            Value::Array(l) => Some(format!(" {k} x {}", l.len())),
            _ => None,
        }).collect::<String>()));
    }
    /// What the page says of itself, for the log alone: nobody waits for an answer. Whether it is that.
    fn of_page(&self, v: &Value) -> bool {
        let j = &self.world.journal;
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        let line = |t: &str| journal::unquoted(t).chars().take(400).map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
        match t("do") {
            // The version of the browser that draws it, when there was something to see first, and what went wrong in it.
            "drawn" => j.say(|| format!("page: drawn by browser {}", line(t("by")))),
            "shown" => j.say(|| format!("page: there {} ms after it began to load, {} ms after the log began", v["ms"], j.age())),
            "fault" => j.say(|| format!("! page: {}", line(t("text")))),
            // Where he is, what he presses, and what came late after that. Each of these talks for itself, so that it cannot crowd out the rest.
            "at" => j.note(now_ms(), "page", || format!("at {}", journal::id(t("page")))),
            "press" => j.note(now_ms(), "page", || format!("press {}{}", journal::id(t("act")), ["id", "to", "of"].iter().filter(|k| !t(k).is_empty()).map(|k| format!(" {k} {}", journal::id(t(k)))).collect::<String>())),
            "slow" => j.note(now_ms(), "page", || format!("slow: {} took {} ms", journal::id(t("what")), v["ms"])),
            _ => return false,
        }
        true
    }

    // ---- what there is

    fn scan(&mut self) { self.find(); self.go_on(); }
    fn find(&mut self) {
        let mut all: Vec<PathBuf> = std::fs::read_dir(&self.world.plugins).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.join("plugin.toml").is_file()).collect();
        all.sort();
        self.plugins.clear();
        // Why, and by which name the player knows it, if the reason is one for him.
        let (mut good, mut bad, mut loose) = (vec![], vec![], vec![]);
        for folder in all {
            let text = std::fs::read_to_string(folder.join("plugin.toml")).unwrap_or_default();
            match Whole::at(&folder, For::Player) {
                Ok(w) if w.files().iter().all(|f| folder.join(f).is_file()) => good.push((folder, w)),
                Ok(w) => bad.push((folder, "a file of it is missing".to_string(), w.is.name)),
                // Until 0.3.6 a plugin could belong to no game.
                Err(_) if let Some(m) = Manifest::read(&text, For::Player).ok().filter(|m| m.game.is_none() && m.parts.is_empty()) => loose.push((folder, Whole { is: m.clone(), parts: vec![(String::new(), m)] })),
                Err(_) if crate::package::newer(&text).is_some() => { let n = name(&folder); bad.push((folder, crate::package::EARLY.into(), n)); }
                Err(e) => bad.push((folder, e, String::new())),
            }
        }
        let now = now_ms();
        let list = self.known().clone();
        if self.origins.first && let Err(e) = self.origins.begin(&good.iter().chain(&loose).cloned().collect::<Vec<_>>(), &list, now) { self.world.journal.say(|| format!("! where the plugins come from not written, again at the next start: {e}")); }
        let mut sorted = vec![];
        for (folder, w) in good { match self.origins.of(&folder, &w, &list, now) { Ok(o) => sorted.push((folder, w, o)), Err(e) => bad.push((folder, e, String::new())) } }
        for (folder, w) in loose {
            match self.origins.of(&folder, &w, &list, now) {
                Ok(o) if o.from == Via::Ours => sorted.push((folder, w, o)),
                _ => bad.push((folder, "等作者更新后才能用".into(), w.is.name)),
            }
        }
        let apart = match self.put_together(&sorted) {
            Ok(true) => return self.find(),
            Ok(false) => false,
            Err(e) => { self.world.journal.say(|| format!("! plugins not put together: {e}")); self.say("插件没更新完，打开「插件」重试".into()); true }
        };
        sorted.retain(|(_, w, _)| w.parts.iter().any(|p| p.1.game.is_some()));
        // Ours first, then who has been here longer.
        sorted.sort_by_key(|(_, _, o)| (o.from != Via::Ours, o.since));
        let taken = Taken::listed(self.known());
        for (folder, w, origin) in sorted {
            let id = w.is.id.clone();
            let why = if self.plugins.contains_key(&id) { Some(format!("已有同名插件 {id}")) } else if apart && self.apart(&w, &origin) { Some("没更新完".into()) } else { self.stopped(&id, &origin).map(|w| format!("已下架：{w}")).or_else(|| self.not_beside(&w, &origin, &taken)) };
            match why.map_or(Ok(()), Err).and_then(|()| self.settled(&id, &origin).map_err(|e| self.instead("没启用，重启 Buoy 再试", &id, e))) {
                Ok(()) => { self.plugins.insert(id, Found { face: face(&folder, &w), folder, is: Ok(w), origin, name: String::new() }); }
                // The player reads this one, by the name that he knows.
                Err(e) => { self.plugins.insert(self.free(&name(&folder)), Found { folder, is: Err(e), face: Value::Null, origin, name: w.is.name }); }
            }
        }
        for (folder, e, called) in bad {
            self.plugins.insert(self.free(&name(&folder)), Found { folder, is: Err(e), face: Value::Null, origin: Origin::default(), name: called });
        }
    }
    /// What was kept goes on in the plugins that are there now, and so do the keys.
    fn go_on(&mut self) {
        if let Err(e) = self.inherit() { self.world.journal.say(|| format!("! what was kept before 0.4.0 not taken over: {e}")); self.say("旧的收集记录打不开，请点「反馈」告诉我们".into()); }
        self.deal();
    }
    /// The same, and the open game goes on without what is gone and with what can be used only now.
    fn scan_again(&mut self, open: &mut Option<Open>) {
        let ready = |p: &Program| -> BTreeSet<String> { p.plugins.keys().filter(|i| p.whole(i).is_some() && !p.late.contains(*i)).cloned().collect() };
        let had = ready(self);
        self.find();
        // First: what still runs of one that is gone writes in its folder to the end, and another may go on with that.
        self.stop_guests(open);
        self.go_on();
        for id in ready(self).difference(&had) { self.take_seat(open, id); }
    }
    /// A folder may be called as the plugin in another one is.
    fn free(&self, name: &str) -> String { let mut n = name.to_string(); while self.plugins.contains_key(&n) { n.push('\''); } n }
    /// Why it cannot be used together with those that are there already.
    fn not_beside(&self, w: &Whole, origin: &Origin, taken: &Taken) -> Option<String> {
        if origin.from == Via::Ours { return None; }
        if let Err(b) = taken.allows(&w.is) { return Some(format!("{}，没有启用", b.say)); }
        let (g, plain) = (w.game(), |t: &String| t.split_whitespace().collect::<String>().to_lowercase());
        // Another game with the same window: the program would open one for the other.
        self.wholes().map(|o| (o, o.game())).filter(|(_, of)| of.id != g.id).find_map(|(o, of)| {
            ((of.window.class == g.window.class || of.window.class.is_empty() || g.window.class.is_empty()) && of.window.title.iter().any(|t| g.window.title.iter().any(|u| plain(t) == plain(u)))).then(|| format!("「{}」认的是同一个游戏窗口", o.is.name))
        })
    }
    /// Writes down where it came from. What another of that name has kept is put aside, and what this one had is there again; what it may
    /// fetch is asked anew if it is another's, or fetches from elsewhere.
    fn settled(&mut self, id: &str, origin: &Origin) -> Result<(), String> {
        let old = self.origins.get(id).cloned();
        if old.as_ref() == Some(origin) { return Ok(()); }
        // The same to the byte is the same plugin, whoever it is known to be by now.
        if let Some(old) = &old && old.line() != origin.line() && old.print != origin.print { self.change_hands(id, &old.line(), &origin.line())?; }
        if origin.from != Via::Ours && old.as_ref().is_none_or(|o| o.line() != origin.line() || !origin.deeds.new_to(&o.deeds).from.is_empty()) && self.kept.plugins.get_mut(id).is_some_and(|a| a.fetch.take().is_some()) { self.keep(); }
        self.origins.put(id, origin.clone())
    }
    fn change_hands(&self, id: &str, old: &str, new: &str) -> Result<(), String> {
        let (at, aside) = (self.state(id), |line: &str| self.world.data.join("aside").join(id).join(seal::hex(&Sha256::digest(line)[..8])));
        for (from, to) in [(at.clone(), aside(old)), (aside(new), at)] {
            if !from.is_dir() || to.exists() { continue; }
            let say = |e: std::io::Error| format!("{}: {e}", to.display());
            if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(say)?; }
            std::fs::rename(&from, &to).map_err(say)?;
        }
        Ok(())
    }
    fn wholes(&self) -> impl Iterator<Item = &Whole> { self.plugins.values().filter_map(|f| f.is.as_ref().ok()) }
    /// The folder for all that a plugin has kept.
    fn state(&self, id: &str) -> PathBuf { self.world.data.join("plugins").join(id) }
    /// The one for what belongs to no plugin of a game: its pictures. Not beside `program.json`: a game may have any name.
    fn game_at(&self, game: &str) -> PathBuf { self.world.data.join("games").join(game) }
    fn of(&mut self, game: &str) -> &mut Of { self.kept.games.entry(game.into()).or_default() }
    fn about(&mut self, id: &str) -> &mut About { self.kept.plugins.entry(id.into()).or_default() }
    fn keep(&mut self) {
        let known = !self.lies(SETTINGS);
        let r = serde_json::to_vec_pretty(&self.kept).map_err(|e| e.to_string()).and_then(|b| self.write(SETTINGS, b));
        // Once is enough: it is tried again.
        if let Err(e) = r && !known { self.say(self.unsaved(SETTINGS, e)); }
    }

    // ---- what belongs to no game, on the disk

    /// One of these files, healed if it was broken.
    fn mend<T>(&mut self, name: &str, what: &'static str, good: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
        match self.me.mend(name, true, good) {
            Ok((is, how)) => { if let Some(h) = how { self.world.journal.say(|| format!("! {name} was broken: {h:?}")); self.mended.push((what, h)); } is }
            Err(e) => { self.world.journal.say(|| format!("! {e}")); self.shut.insert(self.world.data.join(name)); None }
        }
    }
    fn write(&mut self, name: &str, bytes: Vec<u8>) -> Result<(), String> {
        let path = self.world.data.join(name);
        // What is in it would be lost.
        if self.shut.contains(&path) { return Err(format!("{name} could not be read, so it is not written")); }
        let p = Page::new(path.clone(), bytes);
        let r = p.write();
        if r.is_err() { self.unwritten.insert(path, p); self.tried = Instant::now(); } else { self.unwritten.remove(&path); }
        r
    }
    /// Whether the file is as it was written last.
    fn lies(&self, name: &str) -> bool { let path = self.world.data.join(name); !self.unwritten.contains_key(&path) && !self.shut.contains(&path) }
    fn write_again(&mut self) {
        self.tried = Instant::now();
        let waited = self.unwritten.len();
        self.unwritten.retain(|_, p| p.write().is_err());
        if self.unwritten.len() < waited { self.world.journal.say(|| format!("{} of {waited} files that could not be written are written now", waited - self.unwritten.len())); }
    }
    fn back_up(&self) {
        match self.me.back_up((self.clock)()) {
            Ok((made, out)) => { if made { self.world.journal.say(|| "backup of the settings made".into()); } for f in out { self.world.journal.say(|| format!("! {f} cannot be read and is not in the backup")); } }
            Err(e) => self.world.journal.say(|| format!("! no backup of the settings: {e}")),
        }
    }

    // ---- the game that is open

    fn enter(&mut self, open: &mut Option<Open>, game: &str) -> Result<(), String> {
        if open.as_ref().is_some_and(|o| o.game == game) { return Ok(()); }
        self.close(open);
        // On his first day there was nothing yet when the program began.
        self.back_up();
        self.kept.game = game.into();
        self.keep();
        // Without a plugin nothing says how its window is found, and nobody has to do anything in it.
        let Some((_, window)) = self.windows().into_iter().find(|w| w.0 == game) else { return Ok(()) };
        let (on, sight) = (Arc::new(AtomicBool::new(false)), Arc::new(Sight::new(self.world.journal.clone())));
        let common = Common::new(Box::new(Gate { on: on.clone(), sight: sight.clone(), of: (self.world.source)(&window, sight.clone()) }), None).map_err(|e| self.instead("没打开，再试一次", game, e))?;
        let overlay = self.world.overlay.then(|| Overlay::new(&common, sight.clone(), show::Options { keys: true }));
        *self.line.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(common.waker()));
        *open = Some(Open { game: game.into(), on, sight, common, told: Told::default(), _overlay: overlay, seats: BTreeMap::new(), window: String::new(), state: Game::Gone, front: None, taken: None });
        self.world.journal.say(|| format!("{game} is open"));
        // The page shows the game at once; what its plugins have to say follows.
        self.tell(open.as_ref());
        for id in self.of_game(game) { self.take_seat(open, &id); }
        Ok(())
    }
    /// Begins a plugin in the open game, if it is one of that game, is on, and does not run yet. A game that was waiting for its first one opens.
    fn take_seat(&mut self, open: &mut Option<Open>, id: &str) {
        let Some(game) = self.whole(id).map(|w| w.game().id.clone()) else { return };
        if open.is_none() && self.kept.game == game { if let Err(e) = self.enter(open, &game) { self.say(e); } return; }
        if !self.is_on(id) || open.as_ref().is_none_or(|o| o.game != game || o.seats.contains_key(id)) { return; }
        // Once more: whatever held the old record may have let go of it. Then it gets its seat there.
        if self.late.contains(id) { return self.scan_again(open); }
        let Some(o) = open.as_mut() else { return };
        match self.seat(o, id) {
            Ok(s) => {
                if s.land { self.commons_enter(&s.host, &game); }
                o.seats.insert(id.into(), s);
                let _ = self.data_again(id, false);
            }
            Err(e) => { let name = self.whole(id).map_or_else(String::new, |w| w.is.name.clone()); self.say(self.instead(&format!("「{name}」没打开，关掉再打开"), id, e)); }
        }
    }
    fn seat(&mut self, o: &Open, id: &str) -> Result<Seat, String> {
        let ours = self.origins.from(id) == Via::Ours;
        if !ours { self.usage_not_this(); }
        let w = self.whole(id).ok_or("no such plugin")?.clone();
        // Nothing is fetched before the player says so on the plugin's own page.
        let fetches = self.about(id).fetch == Some(true);
        let agreed = if fetches { w.manifests().map(|m| m.id.clone()).collect() } else { BTreeSet::new() };
        let options = Options { who: For::Player, state: self.state(id), every_ms: EVERY_MS, agreed, chosen: BTreeMap::new(), game: Some(o.game.clone()), phone: self.world.phone, ours };
        let mut host = Host::beside(id, options, &o.common, (self.world.net)()?.into())?;
        host.log(self.world.journal.clone());
        host.hub().map_weighs(self.known().game(&o.game).and_then(|g| g.map.as_ref()).map(|m| m.size));
        let seen = panels(&std::fs::read(self.state(id).join("panels.json")).unwrap_or_default(), &w);
        let mut s = Seat { host, faults: BTreeMap::new(), seen, samples: samples(&w, &self.plugins[id].folder, self.world.phone), drawn: 0, joins: self.joins(id), land: ours && w.gives("places@1") };
        for m in w.manifests() { self.add(&mut s, id, &m.id); }
        Ok(s)
    }
    /// Ends a plugin in the open game. What it shows on its page goes with it.
    fn leave(&mut self, open: &mut Option<Open>, id: &str) {
        let Some(o) = open.as_mut() else { return };
        let Some(mut s) = o.seats.remove(id) else { return };
        self.keep_seat(id, &mut s, o.front.is_some());
        if s.land { self.commons_leave(&s.host, &o.game); }
        drop(s);
        self.world.journal.say(|| format!("{id} has ended"));
        self.forget_pictures(id);
    }
    /// With a plugin out of the way: another version of it, or other data. After that it goes on as it was.
    fn without<T>(&mut self, open: &mut Option<Open>, id: &str, what: impl FnOnce(&mut Program) -> T) -> T {
        self.leave(open, id);
        let done = what(self);
        self.take_seat(open, id);
        done
    }
    fn add(&self, s: &mut Seat, id: &str, part: &str) {
        s.faults.remove(part);
        let Some(f) = self.plugins.get(id) else { return };
        let Some(folder) = f.is.as_ref().ok().and_then(|w| w.manifests().position(|m| m.id == part).and_then(|i| w.folders(&f.folder).nth(i))) else { return };
        s.host.hub().set_keys(self.given(&self.whole(id).map_or_else(String::new, |w| w.game().id.clone())).within(id));
        if let Err(e) = s.host.add(&folder) { s.host.hub().report(part, &format!("cannot be loaded: {e}")); s.faults.insert(part.into(), e); }
    }
    /// All that is stopped begins again at once.
    fn raise(&self, s: &mut Seat, id: &str) {
        let all: BTreeSet<String> = { let h = s.host.hub(); h.slots.values().filter(|s| matches!(s.stage, Stage::Stopped(_))).map(|s| s.me.id.to_string()).chain(s.faults.keys().cloned()).collect() };
        for part in all { self.add(s, id, &part); }
    }
    fn close(&mut self, open: &mut Option<Open>) {
        let Some(o) = open.as_mut() else { return };
        self.left(o);
        let game = o.game.clone();
        for id in o.seats.keys().cloned().collect::<Vec<_>>() { self.leave(open, &id); }
        self.world.journal.say(|| format!("{game} is closed"));
        *open = None;
        if self.world.phone { self.world.guides.store(false, Relaxed); }
        *self.line.wake.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.show_panels(false);
        self.wants = Default::default();
        self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).clear();
        // His pictures of the games had their names there too.
        self.shots_anew();
    }
    /// What the window shows of a plugin later is written down.
    fn keep_seat(&mut self, id: &str, s: &mut Seat, played: bool) {
        self.mended.append(&mut s.host.hub().mended);
        let numbers: Vec<_> = { let hub = s.host.hub(); hub.slots.values().filter_map(|s| { let (n, note) = number(s.pages.get("home@1")?)?; Some((s.manifest.name.clone(), n, note)) }).collect() };
        // None yet, if it ends before its parts have begun.
        if !numbers.is_empty() { self.about(id).home = numbers; }
        if played && let Err(e) = files::put(&self.state(id).join("panels.json"), &written(&s.seen, self.whole(id))) { s.host.hub().report("", &e); }
    }
    /// The game is no longer in front, or no longer guided.
    fn left(&mut self, o: &mut Open) {
        let played = o.front.take().is_some();
        for (id, s) in &mut o.seats { self.keep_seat(id, s, played); }
        if played { self.of(&o.game).last = now_ms(); }
        self.keep();
    }

    /// Looks at everything once, and tells the page.
    fn tick(&mut self, mut open: Option<&mut Open>) {
        if !self.unwritten.is_empty() && self.tried.elapsed() >= RETRY { self.write_again(); }
        self.traffic.tell(&self.world.journal, false);
        // Another day: a copy of how everything was before it, and not while he plays, because that takes a while.
        let now = (self.clock)();
        if now / me::DAY_MS != self.day && open.as_ref().is_none_or(|o| o.state != Game::Front) {
            self.day = now / me::DAY_MS;
            self.back_up();
            for s in open.iter().flat_map(|o| o.seats.values()) { s.host.hub().back_up(now); }
        }
        if let Some(o) = &mut open {
            let (mut walks, mut clear, mut state, mut size) = (None, true, Game::Gone, (0, 0));
            let (mut shots, mut wish) = (vec![], None);
            for (id, s) in &mut o.seats {
                self.mended.append(&mut s.host.hub().mended);
                if !s.joins.is_empty() { self.join(id, s); }
                let said: Vec<String> = s.host.hub().slots.values_mut().filter_map(|s| s.pages.remove("said@1")).collect();
                for text in said.iter().filter_map(|p| serde_json::from_str::<Value>(p).ok()?["text"].as_str().map(str::to_string)) { let log = journal::unquoted(&text); self.say_but(text, &log); }
                let mut hub = s.host.hub();
                shots.append(&mut hub.shots());
                wish = hub.wish().or(wish);
                if hub.drawn != s.drawn { s.drawn = hub.drawn; notice(&hub, &s.samples, &mut s.seen); }
                (state, size) = (hub.game, hub.size);
                if hub.open.iter().any(|s| s.ends_with(":walking")) { walks = Some(id.clone()); }
                clear &= !hub.ours.iter().any(|r| r.meets(&part(hub.size)));
            }
            if !shots.is_empty() || wish.is_some() { let game = o.game.clone(); self.shots_take(&game, shots, wish); }
            if state != o.state {
                o.state = state;
                if state == Game::Front && self.world.journal.on() && let Some((w, _)) = o.sight.game() {
                    let now = crate::machine::window(w);
                    if now != o.window { self.world.journal.say(|| format!("the game's window: {now}")); o.window = now; }
                }
                if state == Game::Front { o.front.get_or_insert_with(Instant::now); } else if o.front.is_some() { self.left(o); }
            }
            let due = o.front.is_some_and(|f| f.elapsed() >= FIRST) && o.taken.is_none_or(|t| t.elapsed() >= AGAIN);
            if due && clear && let Some(s) = walks.and_then(|w| o.seats.get(&w)) && matches!(self.of(&o.game).ground, Ground::Art | Ground::Seen) { o.taken = Some(Instant::now()); take(&s.host, size, self.game_at(&o.game).join(SEEN)); }
        }
        self.commons_tick(open.as_ref().and_then(|o| o.land()));
        self.account_tick(open.as_deref());
        self.usage_tick(open.as_ref().is_some_and(|o| o.state == Game::Front));
        self.face_the_game(open.as_ref().map(|o| o.game.as_str()));
        if !self.window { return; }
        self.look_now_and_then();
        if self.looked.is_none_or(|l| l.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            let games = self.windows();
            let there = (self.world.there)(&games.iter().map(|g| &g.1).collect::<Vec<_>>());
            self.there = games.into_iter().zip(there).filter(|t| t.1).map(|t| t.0.0).collect();
            if !self.world.phone { self.pad = (self.world.pad)(); }
        }
        // While the game runs the host wakes up all the time.
        let on = open.as_ref().is_some_and(|o| o.on.load(Relaxed));
        if on && self.told.0.is_some_and(|t| t.elapsed() < TELL) { return; }
        self.told.0 = Some(Instant::now());
        self.tell(open.as_deref());
    }
    fn tell(&mut self, open: Option<&Open>) {
        if !self.window { return; }
        let games = self.games();
        // How many of them he has put in order himself: one, if he has only a favourite.
        let ordered = self.kept.order.iter().filter(|o| games.iter().any(|g| g["id"] == **o)).count();
        let all = json!({ "games": games, "ordered": ordered, "last": self.kept.game, "open": open.map(|o| self.opened(o)), "weighed": self.weighed_state(), "keys": self.keys(open), "shop": self.plaza(), "guests": self.guests(), "says": self.says, "healed": me::says(&self.mended), "crashed": self.crashed, "usage": self.usage_state(), "feedback": self.feedback_state(), "commons": self.commons_state(open.and_then(|o| o.land())), "notes": self.notes() }).to_string();
        if all != self.told.1 { (self.world.out)(all.clone()); self.told.1 = all; }
    }

    // ---- what the page knows

    /// Every action there is in a game, whether its plugin is on or off: the program's own, then those of the plugins as they stand.
    fn actions(&self, game: &str) -> Vec<Action> {
        let theirs = self.wholes().filter(|w| w.game().id == game).flat_map(|w| w.parts.iter().flat_map(move |(p, m)| m.key.iter().map(move |k| (w.is.id.clone(), if p.is_empty() { k.id.clone() } else { format!("{p}/{}", k.id) }, k.default.clone()))));
        crate::hub::OWN.map(|k| (String::new(), k.0.to_string(), k.1.to_string())).into_iter().chain(theirs).collect()
    }
    /// Gives a press to every action that has none, in each game: who came first is given first. What a plugin has that cannot be read just now waits for it.
    fn deal(&mut self) {
        if self.world.phone { return; }
        let old = self.keys.clone();
        for (g, _) in self.windows() {
            let (all, mut given) = (self.actions(&g), self.keys.games.remove(&g).unwrap_or_default());
            given.settle(&all, |a| self.keys.before.wish(a), |n| n.split_once('/').is_some_and(|(p, _)| self.plugins.get(p).is_some_and(|f| f.is.is_err())));
            self.keys.games.insert(g, given);
        }
        if self.keys != old && let Err(e) = self.keep_keys(None) { self.say(e); }
    }
    /// What the player presses for a key of a part of a plugin, as the page writes it. Nothing where he has given it none, and on a phone.
    fn pressed(&self, w: &Whole, part: &str, key: &crate::manifest::Key) -> Option<String> {
        if self.world.phone { return None; }
        let folder = &w.parts.iter().find(|p| p.1.id == part)?.0;
        let id = if folder.is_empty() { key.id.clone() } else { format!("{folder}/{}", key.id) };
        self.given(&w.game().id).press(&w.is.id, &id, &key.default).map(|p| crate::keys::shown(&p))
    }
    /// The game whose keys the page shows: the one that is open, that was last, or the first there is.
    fn keyed(&self, open: Option<&Open>) -> String {
        open.map(|o| o.game.clone()).or_else(|| Some(self.kept.game.clone()).filter(|g| !g.is_empty())).or_else(|| Some(self.windows().into_iter().next()?.0)).unwrap_or_default()
    }
    fn given(&self, game: &str) -> Given { self.keys.games.get(game).cloned().unwrap_or_default() }
    fn keys(&self, open: Option<&Open>) -> Value {
        if self.world.phone { return Value::Null; }
        let (logs, game) = (self.world.journal.folder().is_some(), self.keyed(open));
        let (actions, given) = (self.actions(&game), self.given(&game));
        let mut plugins: Vec<&String> = vec![];
        for a in &actions { if !plugins.contains(&&a.0) { plugins.push(&a.0); } }
        let of: Vec<Value> = plugins.into_iter().map(|p| {
            let mut first = given.clone();
            first.first(&actions, p, false);
            json!({ "id": p, "name": self.whole(p).map_or("Buoy", |w| &w.is.name), "held": given.held(p), "own": first != given })
        }).collect();
        let all: Vec<Value> = actions.iter().filter(|(p, id, _)| logs || !p.is_empty() || id != "note").map(|(p, id, like)| {
            let (part, key) = id.split_once('/').unwrap_or((p, id));
            // By what the next press does, where the plugin runs and that is known.
            let now = open.and_then(|o| o.seats.get(p)).and_then(|s| s.host.hub().key_name(part, key).map(String::from));
            let name = now.or_else(|| self.whole(p).and_then(|w| w.part(part)).and_then(|m| m.key.iter().find(|k| k.id == key)).map(|k| k.name.clone())).unwrap_or_default();
            let press = given.press(p, id, like).unwrap_or_default();
            let taken = open.is_some_and(|o| o.seats.iter().any(|(i, s)| (p.is_empty() || i == p) && s.host.hub().held_by_others(part, key)));
            json!({ "plugin": p, "id": id, "name": name, "press": press, "text": crate::keys::shown(&press), "buttons": given.buttons(p, id), "taken": taken })
        }).collect();
        json!({ "game": game, "plugins": of, "all": all, "pad": self.pad })
    }

    fn keep_keys(&mut self, open: Option<&Open>) -> Result<(), String> {
        if let Some(o) = open { let given = self.given(&o.game); for (id, s) in &o.seats { s.host.hub().set_keys(given.within(id)); } o.common.wake(); }
        let b = serde_json::to_vec_pretty(&self.keys).map_err(|e| e.to_string())?;
        self.write(KEYS, b).map_err(|e| if self.shut.contains(&self.world.data.join(KEYS)) { self.unkept(KEYS, e) } else { self.unsaved(KEYS, e) })
    }

    /// All there are in his order, each with its plugins, whether he has one of them or not.
    fn games(&mut self) -> Vec<Value> {
        sorted(self.all_games(), &self.kept.order).into_iter().map(|(id, name)| {
            let how = self.of(&id).ground;
            let (seen, own, (art, eye)) = (self.kept_picture(&id, SEEN), self.kept_picture(&id, OWN), self.art(&id).unzip());
            let picture = match how { Ground::Art => art.clone().or(seen.clone()), Ground::Seen => seen.clone(), Ground::Own => own.clone(), Ground::None => None };
            let face = self.of_game(&id).first().map(|p| self.plugins[p].face.clone());
            let (last, plugins, listed) = (self.of(&id).last, self.offers(&id), self.known().game(&id));
            json!({ "id": id, "name": name, "face": face, "color": listed.and_then(|g| g.color.as_ref()), "map": listed.and_then(|g| g.map.as_ref()).map(|m| json!({ "name": m.name, "size": m.size })), "picture": picture, "art": art, "eye": eye, "seen": seen, "own": own, "ground": how, "last": last, "there": self.there.contains(&id), "plugins": plugins })
        }).collect()
    }
    fn kept_picture(&self, game: &str, which: &str) -> Option<String> {
        let file = self.game_at(game).join(which);
        let at = file.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        let name = format!("{which}-{game}-{at}");
        self.shelve(&name, file);
        Some(name)
    }
    fn shelve(&self, name: &str, file: PathBuf) {
        let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
        if !shelf.contains_key(name) { shelf.insert(name.into(), Where::Disk(file)); }
    }
    fn opened(&mut self, o: &Open) -> Value {
        let on = o.on.load(Relaxed);
        let state = match o.state { _ if !on => "off", Game::Gone => "gone", Game::Covered => "covered", Game::Front => "front" };
        let plugins: Vec<Value> = o.seats.iter().map(|(id, s)| self.seated(id, s)).collect();
        json!({ "game": o.game, "state": state, "plugins": plugins, "shots": self.shots_state(&o.game) })
    }
    /// One that runs: what each of its parts has to say.
    fn seated(&mut self, id: &str, s: &Seat) -> Value {
        let Some(w) = self.whole(id).cloned() else { return Value::Null };
        let h = &s.host;
        let (ours, mut asked, mut parts) = (self.origins.from(id) == Via::Ours, vec![], vec![]);
        for m in w.manifests() {
            let part = &m.id;
            let fault = s.faults.get(part).cloned();
            let (stage, why, home, mut choice, map, maps, way, settings) = {
                let hub = h.hub();
                let slot = hub.slots.get(part);
                // One that waits for a part that has stopped has stopped too, for the player.
                let given = |f: &String| w.manifests().find(|o| o.gives.contains(f)).and_then(|o| hub.trouble(&o.id));
                let (stage, why) = match (fault, slot.map(|s| &s.stage)) { (Some(e), _) => ("stopped", e), (_, Some(Stage::Stopped(w))) if hub.trouble(part).is_some() => ("stopped", w.clone()), _ if let Some(says) = m.needs.iter().find_map(given) => ("stopped", says.into()), (_, Some(Stage::Runs)) => ("runs", String::new()), _ => ("starts", String::new()) };
                let page = |form: &str| slot.and_then(|s| s.pages.get(form)).filter(|p| words::page(form, p).is_ok()).and_then(|p| serde_json::from_str::<Value>(p).ok());
                // A key that the game gets just now is none to speak of.
                let key = |k: &str| m.key.iter().find(|x| x.id == k).filter(|x| hub.has(&x.with)).and_then(|x| self.pressed(&w, part, x));
                // One that goes with a fact is there if a part of this plugin gives that, also before it has: he sets up what will be.
                let used = |with: &Option<String>| hub.has(with) || with.as_ref().is_some_and(|f| w.gives(f));
                // `line`: what stands under its name. One that waits for the words of another part is not there while none has any.
                let settings: Vec<Value> = m.setting.iter().filter(|s| used(&s.with)).filter_map(|s| Some((s, s.told(w.manifests(), self.world.phone, key)?))).map(|(s, line)| json!({ "id": s.id, "name": s.name, "line": line, "panel": s.panel.as_ref().or(m.panel.iter().find(|n| n.id == s.id).map(|n| &n.id)), "value": hub.setting(part, &s.id).map(String::from).or(s.text()), "choices": s.choices.iter().filter(|c| used(&c.2)).map(|c| [&c.0, &c.1]).collect::<Vec<_>>(), "yes": s.choices.is_empty() && s.default.is_bool(), "number": s.default.is_integer() || s.default.is_float() })).collect();
                { let map = page("map@1"); let maps = map.is_some().then(|| { let mut all = hub.maps.all(); all["walk"] = json!(hub.walk().map(|(far, places)| json!({ "far": (far / 10.0).round() * 10.0, "places": places }))); (all, hub.maps.mine()) }); (stage, why, page("home@1"), page("choice@1"), map, maps, page("way@1"), settings) }
            };
            for f in choice.iter_mut().flat_map(images) { let new = f.as_str().filter(|f| !f.is_empty()).and_then(|f| self.image(h, id, part, f)); *f = json!(new); }
            let map = map.and_then(|mut m| { m["file"] = json!(self.map(h, id, part, m["file"].as_str()?, m["version"].as_str()?)?); Some(m) });
            // His own entries besides, for the editors: `places@1` says only what comes of them.
            let maps = maps.map(|(mut all, [mine, roads, ways, led, trail])| {
                // Each has a place of its own on the shelf, or one would drive out the other.
                let mut put = |on: &str, of: Option<(String, String)>| of.and_then(|(file, version)| Some(json!({ "file": self.map(h, id, on, &file, &version)?, "version": version })));
                (all["mine"], all["roads"], all["lit"], all["led"], all["trail"]) = (json!(put(MINE, mine)), json!(put("my/routes", roads)), json!(put("my/ways", ways)), json!(put("my/led", led)), json!(put("my/trail", trail)));
                all
            });
            if !m.data.is_empty() {
                let names = |whole: bool| { let mut all: Vec<&str> = m.data.iter().filter(|d| d.whole || !whole).map(|d| if d.name.is_empty() { m.name.as_str() } else { &d.name }).collect(); all.dedup(); all.join("、") };
                let mut from: Vec<String> = m.data.iter().flat_map(|d| d.from.all()).filter_map(|f| f.trim_start_matches("https://").split('/').next()).map(site).map(String::from).collect();
                // On a server that many share its name says nothing of whose it is.
                if !ours { from = m.data.iter().flat_map(|d| d.from.all()).map(|a| crate::package::whose(a)).collect(); }
                from.sort();
                from.dedup();
                let (all, missing, why) = h.hub().whole(part);
                let live = self.data_state(id, m);
                // Lists are made of what has come, so nobody knows the number of files beforehand; how many bytes are there never goes back.
                let got = (missing > 0 || stage == "starts").then(|| h.hub().got(part));
                // What lies here of it, the sources of one name together: `all` and `here` files, `failed` that did not come; `busy` while all of it comes because he said so.
                let parts: Vec<Value> = h.hub().data(part).into_iter().map(|d| json!({ "name": if d.name.is_empty() { &m.name } else { &d.name }, "whole": d.whole, "all": d.all, "here": d.here, "bytes": d.bytes, "failed": d.failed, "busy": d.busy })).collect();
                // Agreed to for all sources of a plugin at once.
                asked.push(json!({ "plugin": part, "name": names(false), "from": from.join("、"), "on": self.about(id).fetch, "whole": names(true), "all": all, "missing": missing, "got": got, "why": why, "live": live, "parts": parts }));
            }
            parts.push(json!({ "id": part, "name": m.name, "stage": stage, "why": why, "home": home, "choice": choice, "map": map, "maps": maps, "way": way, "settings": settings }));
        }
        // Where he is on the map, while that is known.
        let here = h.hub().facts.get("position@1").and_then(|f| serde_json::from_str::<Value>(&f.payload).ok()).filter(|p| p["chart"].is_string() && p["x"].is_number()).map(|p| json!({ "chart": p["chart"], "x": p["x"], "y": p["y"], "turn": p["turn"], "on": p["on"] }));
        let people = { let hub = h.hub(); hub.records.people(hub.now) };
        let (of, part, wants) = self.wants.clone();
        let pictures: serde_json::Map<_, _> = wants.into_iter().filter(|_| of == id).filter_map(|f| { let n = self.image(h, id, &part, &f)?; Some((f, json!(n))) }).collect();
        // Also before anything has come: he chooses one, and then its ground is fetched.
        let maps = h.hub().maps.all();
        json!({ "id": id, "parts": parts, "pictures": pictures, "maps": maps, "fetch": asked, "here": here, "people": people, "panels": if self.panels { self.panels(id, s) } else { vec![] } })
    }
    /// The page's name for a picture of a part of a plugin.
    fn image(&mut self, h: &Host, id: &str, part: &str, file: &str) -> Option<String> {
        let key = (format!("{id}/{part}"), file.to_string());
        if let Some(n) = self.images.get(&key) { return Some(n.clone()); }
        let at = h.hub().file(part, file).ok()?;
        let n = self.put(at, if file.ends_with(".json") { ".json" } else { "" });
        self.images.insert(key, n.clone());
        Some(n)
    }
    /// The same for a list of places, which is another one with each version.
    fn map(&mut self, h: &Host, id: &str, part: &str, file: &str, version: &str) -> Option<String> {
        let of = format!("{id}/{part}");
        if let Some((v, n)) = self.maps.get(&of) && v == version { return Some(n.clone()); }
        let at = h.hub().file(part, file).ok()?;
        let n = self.put(at, ".json");
        if let Some(old) = self.maps.insert(of.clone(), (version.into(), n.clone())) {
            // With other places the charts may be others too.
            let gone: Vec<_> = self.images.extract_if(.., |k, _| k.0 == of && k.1.ends_with(".json")).map(|i| i.1).chain([old.1]).collect();
            self.unshelve(gone);
        }
        Some(n)
    }
    /// All that the page has of a plugin that has ended.
    fn forget_pictures(&mut self, id: &str) {
        let its = |of: &str| of.split('/').next() == Some(id);
        let gone = self.images.extract_if(.., |k, _| its(&k.0)).map(|i| i.1).chain(self.maps.extract_if(.., |k, _| its(k)).map(|m| m.1.1)).chain(self.painted.extract_if(.., |k, _| its(&k.0)).map(|p| p.1.2)).collect();
        self.unshelve(gone);
    }
    fn unshelve(&self, gone: Vec<String>) { let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()); for f in gone { shelf.remove(&f); } }
    /// `kind`: what its name ends with where the bytes do not tell what it is.
    fn put(&mut self, at: Where, kind: &str) -> String {
        self.names += 1;
        let n = format!("p{}{kind}", self.names);
        self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).insert(n.clone(), at);
        n
    }

    fn show_panels(&mut self, on: bool) {
        self.panels = on;
        if !on { self.unpaint(); }
    }
    fn unpaint(&mut self) {
        self.painter = None;
        let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
        for p in std::mem::take(&mut self.painted).into_values() { shelf.remove(&p.2); }
    }
    /// The panels as the overlay's own painter draws them.
    fn panels(&mut self, id: &str, s: &Seat) -> Vec<Value> {
        let Some(w) = self.whole(id) else { return vec![] };
        let h = &s.host;
        let (scene, size, all, news) = {
            let mut hub = h.hub();
            // What was really seen is in the place of its sample.
            let there: BTreeMap<_, _> = s.samples.iter().chain(&s.seen).collect();
            let used = |with: &Option<String>| hub.has(with) || with.as_ref().is_some_and(|f| w.gives(f));
            let all: Vec<(String, Arc<Panel>, Own)> = there.into_iter().filter(|((p, i), _)| hub.slots.get(p).is_some_and(|s| s.manifest.panel.iter().all(|n| n.id != *i || used(&n.with)))).filter_map(|((p, i), panel)| Some((p.clone(), hub.edged(&hub.spoken(panel, true)?), hub.own(p, i)))).collect();
            let mut scene = hub.scene();
            let mut found = Pictures::new();
            for (plugin, panel, _) in &all { for i in panel.images() { if let Ok(at) = hub.file(plugin, i) { found.insert((plugin.clone(), i.into()), (0, at)); } } }
            // Those that are not with the game are on the screen while he arranges them: there he takes them with the mouse.
            let loose: Vec<(String, Arc<Panel>)> = all.iter().filter(|a| a.2.screen.is_some()).map(|a| (a.0.clone(), a.1.clone())).collect();
            let theirs = found.iter().filter(|(k, _)| loose.iter().any(|l| l.0 == k.0 && l.1.images().any(|i| i == k.1.as_str()))).map(|(k, v)| (k.clone(), v.clone())).collect();
            let news = hub.arrange(Some((loose, theirs)));
            scene.pictures = Arc::new(found);
            (scene, self.pixels(&hub), all, news)
        };
        if news { h.wake(); }
        all.into_iter().filter_map(|(plugin, panel, own)| {
            let key = (format!("{id}/{plugin}"), panel.id.clone());
            let has = panel.images().filter(|i| scene.pictures.contains_key(&(plugin.clone(), i.to_string()))).count();
            // Where on the screen one lies that is not with the game is not painted.
            if self.painted.get(&key).is_none_or(|p| (&p.0, p.1) != (&panel, own.laid()) || p.3["has"] != has || p.3["wide"] != size.0 || p.3["high"] != size.1) {
                let (image, at, pushed) = match self.paint(&scene, &plugin, &panel, own, size) { Ok(i) => i, Err(e) => { h.hub().report("", &format!("the preview: {e}")); return None } };
                let hang = layout::hang(&panel, size);
                let at = json!({ "x": at.x, "y": at.y, "w": at.w, "h": at.h, "wide": size.0, "high": size.1, "has": has });
                let name = self.put(Where::Bytes(image.png().ok()?.into()), "");
                if let Some(old) = self.painted.insert(key.clone(), (panel, own.laid(), name, at, ((hang.0 + pushed.0).round() as i32, (hang.1 + pushed.1).round() as i32))) { self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).remove(&old.2); }
            }
            let p = self.painted.get(&key)?;
            // Such a one is told where it lies as seen from the game's picture, which may be far beside it.
            let mut at = p.3.clone();
            if let Some(to) = own.screen {
                let game = live::game_at().map_or((0, 0), |g| (g.x, g.y));
                for (k, by) in [("x", to[0] - p.4.0 - game.0), ("y", to[1] - p.4.1 - game.1)] { let there = at[k].as_i64().unwrap_or(0) + by as i64; at[k] = json!(there); }
            }
            let name = self.whole(id).and_then(|w| w.part(&plugin)).and_then(|m| m.panel.iter().find(|n| n.id == key.1).map(|n| &n.name).or(Some(&m.name)));
            Some(json!({ "plugin": plugin, "id": key.1, "name": name, "image": p.2, "at": at, "x": own.x, "y": own.y, "unit": size.1, "size": own.size, "shade": own.shade, "locked": own.locked, "screen": own.screen, "free": p.0.free(), "own": own.look() != h.hub().first() }))
        }).collect()
    }
    /// As large as the game's picture is, or was when it was last seen.
    fn pixels(&self, hub: &Hub) -> (u32, u32) { if hub.size.1 > 0 { hub.size } else { shape(&self.game_at(hub.options.game.as_deref().unwrap_or_default()).join(SEEN)).unwrap_or((2560, 1440)) } }
    fn paint(&mut self, scene: &Scene, plugin: &str, panel: &Arc<Panel>, own: Own, size: (u32, u32)) -> crate::draw::canvas::Result<(Image, Rect, (f32, f32))> {
        let painter = match &mut self.painter { Some(p) => p, none => none.insert(Painter::new()?) };
        let mut scene = scene.clone();
        // Its pictures are those of what is in the scene, and nothing is while no game runs.
        scene.panels = vec![(plugin.to_string(), panel.clone())];
        scene.own = [((plugin.to_string(), panel.id.clone()), own)].into();
        painter.alone(&scene, plugin, panel, size)
    }

    // ---- what the player does

    fn order(&mut self, open: &mut Option<Open>, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        let on = v["on"].as_bool().unwrap_or_default();
        match t("do") {
            // A new page knows nothing yet.
            "hello" => { self.show_panels(false); if let Some(o) = open.as_ref() { arranged(o); } self.told.1.clear(); return Ok(()) }
            "healed" => { if t("text") == me::says(&self.mended) { self.mended.clear(); } return Ok(()) }
            "enter" => return self.enter(open, t("game")),
            "shots" => return self.shots_order(v),
            // Only where the program is tried out: one of its own keys, as if he had pressed it in the game.
            "own-key" if cfg!(debug_assertions) => { if let Some(o) = open { if let Some(s) = o.seats.values().next() { s.host.hub().own_key(t("id")); } o.common.wake(); } return Ok(()) }
            // The window lies on the game with what is said at one place, or no longer; `none`: nothing is said where he is, and he hears so there.
            "zone" => {
                if v["none"] == true && let Some(s) = open.iter().flat_map(|o| o.seats.values()).next() { s.host.hub().nothing_near(); }
                return Ok(());
            }
            // `why`: what went wrong, for the log alone.
            "say" => {
                let (log, why): (_, String) = (journal::unquoted(t("text")), journal::unquoted(t("why")).chars().take(400).map(|c| if c.is_control() { ' ' } else { c }).collect());
                if !why.is_empty() { self.world.journal.say(|| format!("! {why}")); }
                self.say_but(t("text").into(), &log);
                // What only tells that something has begun goes again soon.
                self.says.2 = v["ms"].as_u64().unwrap_or(0).min(20_000);
                return Ok(());
            }
            "scan" => { self.scan_again(open); return Ok(()) }
            "add" | "accept" | "refuse" => return self.guest_order(open, v),
            "plaza" => { self.scan_again(open); self.ask_later(); return self.plaza_opened() }
            "look" => return self.look(),
            "draft" | "shot" | "unshot" | "send" | "seen" | "pack" => return self.feedback_order(v),
            "commons" => return self.commons_order(open, v),
            "sign" => return self.account_order(open, v),
            "calm" => { self.crashed = false; return Ok(()) }
            "read" => { self.quiet_notes(on); return Ok(()) }
            "usage" => { self.usage_on(on); return Ok(()) }
            "get" => return self.get(t("id")),
            "use" => { self.use_it(open, t("id"), on); return Ok(()) }
            "remove" => return self.remove(open, t("id")),
            "renew" => return self.renew(v["what"] == "program", v["line"] == "free"),
            "line" | "cdk" | "cdk-check" => return self.mirror_order(v),
            // Empty: as the list has them.
            "order" => {
                self.kept.order = in_order(v["games"].as_array().into_iter().flatten().filter_map(Value::as_str), &self.all_games());
                self.keep();
                return Ok(());
            }
            "ground" => return self.set_ground(t("game"), t("how"), t("file")),
            "key" | "buttons" | "key-swap" | "hold" | "keys-first" => {
                let game = self.keyed(open.as_ref());
                let (all, plugin, id, sure, pad) = (self.actions(&game), t("plugin"), t("id"), v["sure"] == true, v["pad"] == true);
                let given = self.keys.games.entry(game.clone()).or_default();
                match t("do") {
                    "key" => given.set(&all, plugin, id, t("press"), sure)?,
                    "buttons" => given.set_buttons(&all, plugin, id, v["press"].as_u64().and_then(|b| b.try_into().ok()).unwrap_or(0), sure)?,
                    "key-swap" => given.swap(&all, plugin, id, t("with"), pad)?,
                    "hold" => given.hold(plugin),
                    _ => given.first(&all, plugin, pad),
                }
                for a in all.iter().filter(|a| a.0 == plugin) { let press = given.press(&a.0, &a.1, "").unwrap_or_default(); self.world.journal.say(|| format!("{plugin} key {} is {press}", a.1)); }
                return self.keep_keys(open.as_ref());
            }
            _ => {}
        }
        let o = open.as_mut().ok_or("no game is open")?;
        match t("do") {
            "start" if self.world.phone => {
                if o.on.swap(on, Relaxed) != on { self.note_guides(&o.game, on); }
                self.world.guides.store(on, Relaxed);
                if on { for (id, s) in &mut o.seats { self.raise(s, id); } } else { self.left(o); }
                o.common.wake();
                return Ok(());
            }
            "panels" => { self.show_panels(on); if !on { arranged(o); } return Ok(()) }
            _ => {}
        }
        // `in`: the plugin; `plugin`: which part of it.
        let (of, plugin, id) = (t("in"), t("plugin"), t("id"));
        let played = o.game.clone();
        let s = o.seat(of)?;
        let host = &mut s.host;
        match t("do") {
            // To its page, which has events of its own.
            // A file that it offers there: `file` is the plugin's name for it, `to` where the player wants it.
            "export" if v["map"].is_string() => {
                let b = host.hub().maps.export(t("map"))?;
                files::put(Path::new(t("to")), &b).map_err(|e| self.unsaved("an export", without(&e, v)))?;
                self.say("已导出".into());
            }
            "export" if v["route"].is_string() => {
                let b = host.hub().route_file(t("route"), self.commons.name())?;
                files::put(Path::new(t("to")), &b).map_err(|e| self.unsaved("an export", without(&e, v)))?;
                self.say("已导出".into());
            }
            "export" => {
                let at = host.hub().file(plugin, t("file")).map_err(|_| "没有可以导出的")?;
                let b = at.read().map_err(|e| { self.world.journal.say(|| format!("! an export not read: {e}")); "没有可以导出的" })?;
                files::put(Path::new(t("to")), &b).map_err(|e| self.unsaved("an export", without(&e, v)))?;
                self.say("已导出".into());
            }
            "page" => { let value = match &v["value"] { Value::String(s) => s.clone(), v => v.to_string() }; host.hub().page(plugin, id, &value)?; }
            // Maps and routes of the player's own.
            // A picture that he made with the key lies beside his map, under the name that a note of his gives it.
            "map" if t("what") == "shot" && v["from"].is_string() => { let b = self.shot(&played, t("from")).ok_or("the picture is gone")?; host.hub().maps.shot(t("id"), t("file"), &b)?; }
            // Words of his that all could read are for himself from now on. Their pictures come beside his map first, then they are a note there, and only
            // then they go from where all read them: if a picture is not here, nothing of it happens.
            "map" if t("what") == "hush" => {
                let files: Vec<&str> = v["files"].as_array().into_iter().flatten().filter_map(Value::as_str).take(1 + crate::maps::MORE).collect();
                let pictures = (0..files.len()).map(|i| self.said_picture(&if i == 0 { t("say").to_string() } else { format!("{}+{i}", t("say")) }).ok_or("图片还没下到，稍后再试")).collect::<Result<Vec<_>, _>>()?;
                for (f, b) in files.iter().zip(&pictures) { host.hub().maps.shot(t("id"), f, b)?; }
                host.hub().map(&json!({ "what": "set", "id": v["id"], "of": [["notes", v["note"], v["entry"]]] })).map_err(|e| { self.world.journal.say(|| format!("! map hush: {e}")); "没能改好地图" })?;
                return self.commons_order(open, &json!({ "do": "commons", "what": "unsay", "id": v["say"] }));
            }
            "map" => {
                let said = host.hub().map(v).map_err(|e| { self.world.journal.say(|| format!("! map {}: {}", journal::id(t("what")), without(&e, v))); if let Some(why) = crate::maps::unfit(&e) { return why } match t("what") { "bring" => "这不是这个游戏的地图", "route" => "这不是这个游戏的路线", _ => "没能改好地图" } })?;
                if t("what") == "route" { self.say_but(said.clone(), "a route is imported"); }
                if t("what") == "bring" && !said.is_empty() { let name = host.hub().maps.map(&said).map(|m| m.map.name.clone()).unwrap_or_default(); self.say_but(format!("已换成「{name}」"), &format!("the map {said} is in use")); }
            }
            "account" => host.hub().account(v).map_err(|e| { self.world.journal.say(|| format!("! account {}: {}", journal::id(t("what")), without(&e, v))); "没能改好，再试一次" })?,
            "set" => {
                host.hub().set_setting(plugin, id, t("value"))?;
                // Other data: the plugins begin anew with it.
                if self.whole(of).and_then(|w| w.part(plugin)).is_some_and(|m| m.chooses(id)) { self.without(open, of, |_| ()); return Ok(()); }
            }
            "pictures" => self.wants = (of.into(), plugin.into(), v["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).take(400).collect()),
            // What he does with the sources that he knows by one name: all of it, again what did not come, no more of it, or away with what is here.
            "data" if v["what"].is_string() => {
                let own = self.whole(of).and_then(|w| w.part(plugin)).map(|m| m.name.clone()).unwrap_or_default();
                let mut hub = host.hub();
                let name = hub.data(plugin).into_iter().map(|d| d.name).find(|n| if n.is_empty() { own == t("name") } else { n == t("name") }).ok_or("no data of that name")?;
                match t("what") {
                    "all" | "again" => { hub.want_data(plugin, &name, t("what") == "again")?; }
                    "stop" => hub.stop_data(plugin, &name),
                    "drop" => {
                        hub.drop_data(plugin, &name)?;
                        // What the page had of it is gone too, whichever plugin it asked through that reads these files: it asks again for what it still shows.
                        let gone = { let shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()); self.images.extract_if(.., |_, n| !matches!(shelf.get(n), Some(Where::Disk(p)) if p.exists()) && !matches!(shelf.get(n), Some(Where::Bytes(_)))).map(|i| i.1).collect() };
                        drop(hub);
                        self.unshelve(gone);
                    }
                    other => return Err(format!("unknown order \"{other}\" for data")),
                }
            }
            "data" => return self.data_again(of, true),
            "put" => {
                let mut hub = host.hub();
                let was = hub.own(plugin, id);
                let n = |k: &str, or: f32| v[k].as_f64().map_or(or, |n| n as f32);
                // Where on the screen it lies the page only tells when it has moved it.
                let screen = v["screen"].as_array().and_then(|a| Some([a.first()?.as_f64()?.round() as i32, a.get(1)?.as_f64()?.round() as i32])).or(was.screen);
                hub.put(plugin, id, v["size"].is_number().then(|| Own { x: n("x", was.x), y: n("y", was.y), size: n("size", was.size), shade: n("shade", was.shade), locked: v["locked"].as_bool().unwrap_or(was.locked), screen }))?;
            }
            // With the game again, or no longer: then it stays on the screen where it lies now, wherever the game's window goes. Turned back,
            // it is where it lies as far as the game's picture reaches.
            "follow" if !self.world.phone => {
                let which = (plugin.to_string(), id.to_string());
                let panel = s.seen.get(&which).or_else(|| s.samples.get(&which)).ok_or("no such panel")?;
                let mut hub = host.hub();
                let (was, size) = (hub.own(plugin, id), self.pixels(&hub));
                let (hang, unit, game) = (layout::hang(&hub.edged(panel), size), crate::picture::unit(size), live::game_at().map_or((0.0, 0.0), |g| (g.x as f32, g.y as f32)));
                let to = match (on, was.screen) {
                    (false, None) => Own { screen: Some([(game.0 + hang.0 + was.x * unit).round() as i32, (game.1 + hang.1 + was.y * unit).round() as i32]), ..was },
                    (true, Some(at)) => Own { x: (at[0] as f32 - game.0 - hang.0) / unit, y: (at[1] as f32 - game.1 - hang.1) / unit, screen: None, ..was },
                    _ => was,
                };
                hub.put(plugin, id, Some(to))?;
            }
            "fetch" => {
                self.about(of).fetch = Some(on);
                self.keep();
                let parts: Vec<String> = self.whole(of).into_iter().flat_map(|w| w.manifests()).filter(|m| !m.data.is_empty()).map(|m| m.id.clone()).collect();
                for p in parts { host.hub().let_fetch(&p, on); }
            }
            // What could not be fetched is waited with for a while; the player does not want to wait. A plugin that begins anew has nothing to wait for.
            "again" if host.hub().whole(plugin).2.is_some() => { self.without(open, of, |_| ()); return Ok(()) }
            "again" => { self.add(s, of, plugin); self.raise(s, of); }
            other => return Err(format!("unknown order \"{other}\"")),
        }
        o.common.wake();
        Ok(())
    }
    fn set_ground(&mut self, game: &str, how: &str, file: &str) -> Result<(), String> {
        if !self.all_games().iter().any(|g| g.0 == game) { return Err("no such game".into()); }
        // `mine`: the one he has picked before.
        if how == "own" {
            let b = std::fs::read(file).map_err(|e| e.to_string()).and_then(|b| Image::decode(&b).map(|_| b)).map_err(|e| { self.world.journal.say(|| format!("! a picture not read: {e}")); "这张图打不开，请选 PNG、JPG 或 WebP" })?;
            files::put(&self.game_at(game).join(OWN), &b).map_err(|e| self.unsaved("a picture of his", e))?;
        }
        self.of(game).ground = match how { "seen" => Ground::Seen, "own" | "mine" => Ground::Own, "none" => Ground::None, _ => Ground::Art };
        self.keep();
        Ok(())
    }
}

/// The games in his order, and after them the others as they were.
fn sorted(mut all: Vec<(String, String)>, order: &[String]) -> Vec<(String, String)> {
    all.sort_by_key(|g| order.iter().position(|o| *o == g.0).unwrap_or(usize::MAX));
    all
}
/// What the page says of an order: each once, and only games there are.
fn in_order<'a>(said: impl Iterator<Item = &'a str>, all: &[(String, String)]) -> Vec<String> {
    let mut order: Vec<String> = vec![];
    for id in said { if all.iter().any(|g| g.0 == id) && !order.iter().any(|o| o == id) { order.push(id.into()); } }
    order
}

fn face(folder: &Path, w: &Whole) -> Value {
    let own = w.parts.iter().find_map(|(p, m)| Some((p, m.game.as_ref()?.skin.as_ref()?))).and_then(|(p, s)| std::fs::read_to_string(folder.join(p).join(s)).ok()).and_then(|t| Skin::read(&t).ok()).unwrap_or_default().window;
    let colors = [("color", own.color), ("accent", own.accent), ("shade", own.shade), ("sky", own.sky), ("ground", own.ground)].map(|(n, c)| (n.to_string(), json!(c.to_string())));
    std::iter::once(("title".to_string(), json!(own.title))).chain(colors).collect::<serde_json::Map<_, _>>().into()
}

/// The player's keys at first: those that he has given them in his games, where they were kept until 0.3.4.
fn keys_of(data: &Path) -> Before {
    let inside = |f: &Path| -> Vec<PathBuf> { std::fs::read_dir(f).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
    let mut old: Vec<(std::time::SystemTime, String, String)> = vec![];
    for game in inside(&data.join("games")) {
        for folder in inside(&game).into_iter().chain([game.clone()]) {
            let (at, plugin) = (folder.join(KEYS), if folder == game { String::new() } else { name(&folder) });
            let Some(keys) = std::fs::read(&at).ok().and_then(|b| serde_json::from_slice::<BTreeMap<String, String>>(&b).ok()) else { continue };
            let when = at.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            old.extend(keys.into_iter().map(|(id, press)| (when, format!("{plugin}/{id}"), press)));
        }
    }
    old.sort_by(|a, b| b.0.cmp(&a.0));
    Before::of_games(&old.into_iter().map(|(_, n, p)| (n, p)).collect::<Vec<_>>())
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

/// A screen 1440 high with the shape of the one a part was kept of: a phone's is far wider than a monitor.
fn shape(png: &Path) -> Option<(u32, u32)> {
    let mut head = [0; 24];
    std::io::Read::read_exact(&mut std::fs::File::open(png).ok()?, &mut head).ok()?;
    let n = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let (w, h) = (n(16), n(20));
    (head.starts_with(b"\x89PNG") && w > 0 && h > 0).then(|| ((w as f32 / PART.2 / (h as f32 / PART.3) * 1440.0).round().clamp(720.0, 7680.0) as u32, 1440))
}
/// A panel says more at one time than at another; the fullest stays.
/// The fullest that was seen of each: a panel that only says how to begin is not how it looks while it guides, so it takes no fuller one's
/// place, and not that of the part's own sample either.
fn notice(hub: &Hub, samples: &BTreeMap<(String, String), Arc<Panel>>, seen: &mut BTreeMap<(String, String), Arc<Panel>>) {
    // As its plugin made it: what players say in it is another thing every time.
    for (plugin, p) in hub.scene_as(false).panels.into_iter().filter(|(_, p)| p.movable && p.outline().is_none()) {
        let key = (plugin, p.id.clone());
        if seen.get(&key).or_else(|| samples.get(&key)).is_none_or(|s| s.pieces.len() <= p.pieces.len()) { seen.insert(key, p); }
    }
}
/// With the version of the part that drew each: another version may draw it another way.
fn written(seen: &BTreeMap<(String, String), Arc<Panel>>, w: Option<&Whole>) -> Vec<u8> {
    let version = |plugin: &str| w.and_then(|w| w.manifests().find(|m| m.id == plugin)).map(|m| m.version.clone());
    json!(seen.iter().map(|((plugin, _), p)| json!({ "plugin": plugin, "version": version(plugin), "panel": **p })).collect::<Vec<_>>()).to_string().into_bytes()
}
/// Those that cannot be read are left out: they are only a preview.
/// He no longer arranges the panels of this game: those that are not with it let the mouse through again, and are gone while nothing runs.
fn arranged(o: &Open) { for s in o.seats.values() { if s.host.hub().arrange(None) { s.host.wake(); } } }
/// Only what this version of the part has drawn: the page shows a panel as it looks now, and offers what can be set about that.
fn panels(b: &[u8], w: &Whole) -> BTreeMap<(String, String), Arc<Panel>> {
    #[derive(Deserialize)]
    struct Of { plugin: String, #[serde(default)] version: String, panel: Panel }
    readable::<Of>(b).into_iter().filter(|o| w.manifests().any(|m| m.id == o.plugin && m.version == o.version)).map(|o| ((o.plugin, o.panel.id.clone()), Arc::new(o.panel))).collect()
}
fn readable<T: serde::de::DeserializeOwned>(b: &[u8]) -> Vec<T> { serde_json::from_slice::<Vec<Value>>(b).unwrap_or_default().into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect() }
/// How the panels of each part look, by the part itself: `panels.json` beside its plugin.toml, for the page until they have been seen in the
/// game. `with`: only where another part gives this fact; `phone`: only on a phone, or only on a PC.
fn samples(w: &Whole, own: &Path, phone: bool) -> BTreeMap<(String, String), Arc<Panel>> {
    #[derive(Deserialize)]
    struct Of { panel: Panel, with: Option<String>, phone: Option<bool> }
    w.manifests().zip(w.folders(own)).flat_map(|(m, folder)| {
        // More than that is no look at a few panels.
        let b = std::fs::read(folder.join("panels.json")).ok().filter(|b| b.len() <= 64 << 10).unwrap_or_default();
        let fits = |o: &Of| o.panel.movable && o.panel.outline().is_none() && m.panel.iter().any(|n| n.id == o.panel.id) && o.phone.is_none_or(|p| p == phone) && o.with.as_ref().is_none_or(|f| w.gives(f));
        readable::<Of>(&b).into_iter().filter(fits).map(|o| ((m.id.clone(), o.panel.id.clone()), Arc::new(o.panel))).collect::<Vec<_>>()
    }).collect()
}

fn part(size: (u32, u32)) -> Rect { let (w, h) = (size.0 as f32, size.1 as f32); Rect { x: (w * PART.0) as i32, y: (h * PART.1) as i32, w: (w * PART.2) as u32, h: (h * PART.3) as u32 } }
/// A picture for the window, written by a thread of its own: making the file takes a while.
fn take(h: &Host, size: (u32, u32), to: PathBuf) {
    let Some(p) = part(size).inside(size).and_then(|at| h.picture(at)).and_then(|of| h.hub().unnamed(Shot { at: of.at, of })).map(|s| s.of) else { return };
    std::thread::spawn(move || {
        // One that is dark all over says nothing: a loading screen, a black moment.
        if p.px.chunks_exact(4 * 97).filter(|p| p[..3].iter().any(|c| *c > 40)).count() * 5 < p.px.len() / (4 * 97) { return; }
        let i = Image { w: p.at.w, h: p.at.h, rgba: p.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() };
        if let Err(e) = i.png().and_then(|b| files::put(&to, &b)) { eprintln!("{e}"); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_the_games() {
        let all = |ids: &str| ids.split(' ').map(|i| (i.to_string(), i.to_uppercase())).collect::<Vec<_>>();
        let (now, order) = (all("a b c d"), |said: &str, all: &[(String, String)]| in_order(said.split(' '), all));
        let seen = |all: &[(String, String)], order: &[String]| sorted(all.to_vec(), order).into_iter().map(|g| g.0).collect::<Vec<_>>().join(" ");
        let his = order("d x b d a b c", &now);
        assert_eq!(his, ["d", "b", "a", "c"], "each once, and none that there is not");
        assert_eq!(seen(&now, &his), "d b a c");
        assert_eq!(seen(&all("e a b f c d"), &his), "d b a c e f", "what is new comes after his own, as the list has it");
        assert_eq!(seen(&all("a b c"), &his), "b a c", "one that is gone leaves no gap");
        assert_eq!(seen(&now, &order("c", &now)), "c a b d", "a favourite alone moves nothing else");
        assert_eq!(seen(&now, &[]), "a b c d");
        // A file of before knows none, and one without an order says nothing of it.
        let old: Kept = serde_json::from_str(r#"{"game":"a"}"#).unwrap();
        assert!(old.order.is_empty() && !serde_json::to_string(&old).unwrap().contains("order"));
        let kept = serde_json::to_string(&Kept { order: his.clone(), ..Kept::default() }).unwrap();
        assert_eq!(serde_json::from_str::<Kept>(&kept).unwrap().order, his);
    }
}
