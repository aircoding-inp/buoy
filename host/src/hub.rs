//! One game and its plugins: who hears what and when, and what each of them has asked for.
//! Nothing here waits, reads the screen or calls a plugin; host.rs does.

mod own;
pub use own::{Kept, Voice, Wish, hundredths};
pub mod told;
mod tracks;

use crate::contract::{Area, Cut, Event};
use crate::atlas::Place;
use crate::draw::skin::Skin;
use crate::files::{Far, Files, Found, Lack, Where};
use crate::journal::{self, Journal, Moment, Why};
use crate::keys::{self, Given};
use crate::manifest::{self, Manifest};
use crate::maps::Maps;
use crate::me::{Me as MeFolder, Mended};
use crate::moments::{Moments, Said};
use crate::package;
use crate::overlay::{Marks, Own, Panel, Pictures, Piece, Scene, View};
use crate::picture::{self, Image, Rect, Shot};
use crate::record::{Records, Turn};
use crate::route::{self, Is, Trail};
use crate::store::{self, Page, Store};
use crate::words::{self, For};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc::Sender};
use std::time::Instant;

pub struct Options {
    pub who: For,
    /// The folder for all that is kept for this game.
    pub state: PathBuf,
    /// The one clock of all captures. Looks fall on its ticks, so those of several plugins share a picture.
    /// Which rate the game bears best is measured, see docs/plan.md.
    pub every_ms: u32,
    /// Plugins whose data sources the player agreed to.
    pub agreed: BTreeSet<String>,
    /// We have made the plugin whose parts run here; to all others applies package.rs, `stranger`.
    pub ours: bool,
    /// Which plugin is to give a fact that several offer.
    pub chosen: BTreeMap<String, String>,
    /// The game that is played. Screens of others are not looked for. None: all are.
    pub game: Option<String>,
    /// Games keep their interface away from a phone's camera: how far is found out.
    pub phone: bool,
}

/// The game's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game { Front, Covered, Gone }


impl Game { fn word(self) -> &'static str { match self { Game::Front => "front", Game::Covered => "covered", Game::Gone => "gone" } } }

/// One loaded plugin. When it is loaded again `life` differs, so late calls of the old one are recognised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Me { pub id: Arc<str>, pub life: u64 }

/// `room`: how many milliseconds the plugin may work before it has to go slowly; None: as long as it likes.
pub enum Order {
    Start { now: u64, settings: Vec<(String, String)>, room: Option<f64> },
    /// `seen`: the pictures the `changed` events were judged on.
    Handle { now: u64, events: Vec<Event>, seen: Vec<Shot>, room: Option<f64> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// For facts that nobody gives.
    Waits,
    /// Starts when its turn comes: one after the other in a replay, and after the first look at the game.
    Ready,
    Starts,
    Runs,
    Stopped(String),
}

pub struct Slot {
    pub me: Me,
    pub manifest: Arc<Manifest>,
    pub stage: Stage,
    /// Some of what it cannot do without is still to be fetched.
    pub lacks: bool,
    /// Of what is on the lists it has made and is fetched as a whole: how many files, and which are missing.
    made: (usize, Missing),
    /// When something of its files came last.
    came: u64,
    /// None: a plugin without a program, played by a test.
    orders: Option<Sender<Order>>,
    /// Since when it has been working on an order.
    pub busy: Option<Instant>,
    pub awake: bool,
    queue: Vec<Item>,
    told: Told,
    heard: Heard,
    settings: BTreeMap<String, String>,
    /// They could not be written yet.
    unset: bool,
    pub store: Store,
    files: Files,
    /// Of a game's plugin: how all drawings look.
    skin: Option<Arc<Skin>>,
    watches: BTreeMap<String, Watch>,
    timers: BTreeMap<String, Timer>,
    /// The newest last.
    answers: VecDeque<(String, Result<Vec<Place>, String>)>,
    pub panels: BTreeMap<String, Arc<Panel>>,
    pub views: BTreeMap<String, View>,
    pub marks: BTreeMap<String, Arc<Marks>>,
    pub pages: BTreeMap<String, String>,
    pub stats: Stats,
    /// Where it has looked besides, and when last; what it gave for the log last, and when a copy of that went there, with its grey cells.
    looks: Vec<(Rect, u64)>,
    /// Where the picture tells who the player is.
    private: Vec<Area>,
    gave: Option<(u64, Shot)>,
    logged: (u64, Vec<u8>),
    strayed: (u64, Vec<u8>),
    /// Since when, and how much of its own time it has used since then.
    lately: (u64, f64),
    /// How much of its own time it had used beyond its share, and when; since when its events wait for that.
    owes: (u64, f64),
    held: Option<u64>,
    /// Since when it runs.
    began: u64,
}
fn settings_page(state: &Path, plugin: &str, all: &BTreeMap<String, String>) -> Option<Page> { Some(Page::new(state.join(plugin).join("settings.json"), serde_json::to_vec_pretty(all).ok()?)) }
/// How often a plugin was stopped without having run well for a while in between, and when it begins again: None if not by itself.
struct Fall { times: usize, again: Option<u64> }

/// `work`: what the host did for it that takes long; how often, and how many milliseconds in all and at most.
#[derive(Clone, Default, Debug)]
pub struct Stats { pub handled: u64, pub start_ms: f64, pub longest_ms: f64, pub all_ms: f64, /// The most it worked within `WHILE_MS`.
    pub busiest_ms: f64, pub memory: usize, pub calls: BTreeMap<&'static str, u64>, pub work: BTreeMap<&'static str, (u64, f64, f64)> }

/// What the plugin has been told, up to the end of its queue.
#[derive(Default)]
struct Told { game: Option<Game>, size: Option<(u32, u32)>, open: BTreeSet<String>, facts: BTreeMap<String, u64> }
/// What it has heard, up to the last events handed over: later ones it cannot know of when it asks for something.
#[derive(Default)]
struct Heard { wakes: u64, open: BTreeSet<String>, closings: BTreeMap<String, u64> }
/// The moment of a question, as the plugin saw it.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked { wakes: u64, open: Vec<(String, u64)> }

enum Item { Woke, News(News) }
struct News { kind: &'static str, id: String, value: String, seen: Option<Shot>, asked: Option<Asked> }

struct Watch { serial: u64, area: Area, every_ms: u32, min: f32, still_ms: u32, next: u64, reported: Option<Arc<[u8]>>, last: Option<Arc<[u8]>>, rests_since: u64 }
#[derive(Clone, Copy)]
enum Timer { At(u64), Left(u64) }

pub struct Fact { pub payload: String, pub at: u64, pub by: String, pub keep: bool, serial: u64 }

/// One description of a screen; several can be of the same one.
/// Without looks it follows a fact.
struct ScreenDef { serial: u64, name: String, by: String, looks: Vec<Look>, fact: Option<String>, seen: Seen }
/// How well a screen's description fits, for its author: between `low` and `high` there must be room.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// How often it opened.
    pub times: u32,
    /// The lowest score of its worst look while it was open.
    pub low: f32,
    /// The highest while it was not.
    pub high: f32,
    open: bool,
}
/// `low`: its lowest score while the screen was open.
struct Look { area: Area, cells: Vec<u8>, score: f32, file: String, low: f32 }
const CELLS: u32 = 24;

pub type Work = Box<dyn FnOnce() -> Result<Vec<Place>, String> + Send>;
pub struct Job { pub me: Me, pub id: String, pub near: bool, pub name: &'static str, pub asked: Asked, pub work: Work }

/// A look that is due.
pub struct Want { pub at: Rect, of: Of }
enum Of { Watch { me: Me, id: String, serial: u64 }, Screen { of: u64, look: usize }, /// Everywhere that this look can be.
    Aside { of: u64, look: usize }, /// What he sees near a place that he goes to: for the log alone, taken along with others.
    Scene }

impl Want {
    /// The size of the grey copy by which it is judged.
    fn cells(&self) -> (u32, u32) { match self.of { Of::Screen { .. } => (CELLS, CELLS), Of::Aside { .. } => (1, 1), Of::Watch { .. } => (self.at.w.min(64), self.at.h.min(64)), Of::Scene => (0, 0) } }
    /// Not worth anything by itself: left out where something of our own lies there.
    pub fn is_extra(&self) -> bool { matches!(self.of, Of::Scene) }
}
/// What was taken for a look.
pub struct Taken { shot: Shot, gray: Arc<[u8]> }
/// The grey copies made of one moment, each once: many plugins look at the same place.
#[derive(Default)]
pub struct Copies(Vec<(Rect, (u32, u32), Arc<[u8]>)>);
impl Copies {
    pub fn of(&mut self, want: &Want, shot: Shot) -> Taken {
        let to = want.cells();
        let known = self.0.iter().find(|c| c.0 == want.at && c.1 == to).map(|c| c.2.clone());
        let gray = known.unwrap_or_else(|| {
            let g: Arc<[u8]> = if to.0 == 0 { [].into() } else { shot.read(shot.whole(), to, crate::contract::Format::Gray8).into() };
            self.0.push((want.at, to, g.clone()));
            g
        });
        Taken { shot, gray }
    }
}

pub struct Report { pub at: u64, pub plugin: String, pub text: String, pub times: u32 }

/// How many different reports of one plugin are kept.
const REPORTS: usize = 200;
const MORE: &str = "more different reports than are kept";
/// A report for the log: what the program itself could not read may be quoted in it.
fn told(plugin: &str, text: &str) -> String { if plugin.is_empty() { journal::unquoted(text) } else { text.into() } }
/// The part of a core that a plugin may use for itself, so that it does not take one away from the game; and how many milliseconds it may
/// be ahead of that, for what comes all at once. Who has used more waits until it is his again: on a slow phone everything takes longer, and
/// a place that comes late is better than none.
pub const SHARE: f64 = 0.25;
pub const AHEAD_MS: f64 = 1000.0;
/// For the numbers of the log, and between two lines there about the same.
pub const WHILE_MS: u64 = 10_000;
/// A plugin that was stopped begins again after so long, each time later, and in the end not at all; one that has run for `WELL_MS` since
/// has all its tries again.
const AGAIN_MS: [u64; 5] = [2_000, 10_000, 30_000, 120_000, 600_000];
const WELL_MS: u64 = 300_000;
/// How many answers of searches a plugin can still read.
const ANSWERS: usize = 16;
/// How often the screens are checked.
const SCREENS_MS: u32 = 250;
const ASIDE_MS: u64 = 1000;
/// In the list of times: the game is not in front.
pub const AWAY: &str = "";
/// How long something new may stay unwritten.
const WRITE_MS: u64 = 2000;
/// The keys of the host itself, until the player takes others: for keeping a moment in the log, for writing down the way he walks, and for
/// putting down a sign.
pub const OWN: [(&str, &str); 5] = [("note", "Alt+J"), ("walk", "Alt+R"), ("mark", "Alt+P"), ("near", "Alt+V"), ("shot", "Alt+S")];
/// How often a picture for the log is taken, at most; what a plugin gives for it may not be larger than this share of the game's, and what
/// is kept because the player says so not larger than that one: never the whole.
const LOG_MS: u64 = 3000;
/// How often the minimap is kept while he is lost, once that has lasted so long; and what he sees near a place that he goes to.
const STRAY_MS: u64 = 1000;
const SCENE_MS: u64 = 2000;
const SMALL: u64 = 8;
const LARGE: f32 = 0.75;
/// How long ago a plugin may have looked somewhere for that to count as what it reads now.
const LOOKED_MS: u64 = 20_000;
/// How long it stays over the game that something was done.
const SIGN_MS: u64 = 2500;
/// When a file that could not be fetched may be asked for again.
const RETRY_MS: [u64; 3] = [5_000, 15_000, 30_000];
/// And one that the servers will not give.
const REFUSED_MS: u64 = 600_000;
/// So often it goes unsaid that a server was not reached, while others of the plugin's files come: mostly the next try gets it.
const UNSAID: usize = 2;
/// But where nothing comes at all it is said so long after all servers have failed, or while one is asked and gives nothing for so long.
const NOTHING_MS: u64 = 2000;
const SILENT_MS: u64 = 20_000;
/// Why a file is missing that a plugin could not read: it came, but it is not what it should be.
const SPOILT: &str = "it cannot be read";

/// A file that did not come: when that was, since when, how often in a row, and why.
struct Failed { at: u64, since: u64, times: usize, why: String }
impl Failed {
    /// Asked again soon the answer would be the same.
    fn refused(&self) -> bool { crate::files::refused(&self.why) || crate::files::unwritten(&self.why) || self.why == SPOILT }
    fn next(&self) -> u64 { self.at + if self.refused() && (self.times > UNSAID || crate::files::unwritten(&self.why)) { REFUSED_MS } else { RETRY_MS[(self.times - 1).min(RETRY_MS.len() - 1)] } }
}

/// A file on its way: since when it is asked for, if it is heard how it comes along, and how much of it was there at most.
#[derive(Default)]
struct Coming { since: Option<u64>, bytes: u64 }

/// What the player is told of the data sources that he knows by one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Stock { pub name: String, /// Fetched as a whole before the plugin begins; the others file by file, when one is first needed.
    pub whole: bool, /// How many files there are; nobody knows while a list of them has not come.
    pub all: Option<usize>, /// How many of them are here, and how many bytes lie in their folders.
    pub here: usize, pub bytes: u64, /// How many were tried since the program began and did not come.
    pub failed: usize, /// He asked for all of it, or again for what did not come, and that is still on its way.
    pub busy: bool }

/// What a plugin cannot do without: the name, where it goes, and how much it is needed.
type Missing = Vec<(String, PathBuf, Lack)>;
/// Whether a plugin has to wait for this one.
fn needed(m: &(String, PathBuf, Lack), failed: &BTreeMap<PathBuf, Failed>) -> bool { m.2 == Lack::Must || m.2 == Lack::Tried && !failed.contains_key(&m.1) }
/// Whether a plugin cannot begin yet.
fn waits(files: &Files, failed: &BTreeMap<PathBuf, Failed>) -> bool { files.whole(None).1.iter().any(|m| needed(m, failed)) }
/// The same of all the lists that it has made: how many files are on them, and which it has to wait for.
fn listed(files: &Files, store: &Store, failed: &BTreeMap<PathBuf, Failed>) -> (usize, Missing) {
    let (all, mut missing) = files.whole(Some(&|n| store.get(n).cloned()));
    missing.retain(|m| needed(m, failed));
    (all, missing)
}

pub struct Hub {
    pub options: Options,
    /// Milliseconds of Unix time. host.rs sets it before anything happens.
    pub now: u64,
    /// Time is real: who has used more than his share waits, and who was stopped begins again. In a replay neither is so, or the same
    /// recording would not always give the same; there it is only told.
    pub live: bool,
    falls: BTreeMap<String, Fall>,
    pub game: Game,
    pub size: (u32, u32),
    /// Where the overlay is in the game's picture now: nowhere, but where a system records it too.
    pub ours: Vec<Rect>,
    pub open: BTreeSet<String>,
    /// Every screen that was open at some time.
    known: BTreeSet<String>,
    /// Screens that stay as they were set, whatever the picture shows: for trying things out.
    fixed: BTreeSet<String>,
    /// For authors: from when to when a screen was open, and the game not in front.
    pub times: Vec<(String, u64, Option<u64>)>,
    pub slots: BTreeMap<String, Slot>,
    pub facts: BTreeMap<String, Fact>,
    /// Chart and place that `position@1` named last.
    player: Option<(String, f64, f64)>,
    /// When a fact was last taken back, counted as `Fact::serial`.
    lost: BTreeMap<String, u64>,
    kept: Store,
    /// Where the player has put panels, by plugin and panel.
    places: Store,
    own: BTreeMap<(String, String), Own>,
    /// He arranges the panels now: those of them that are not with the game, as they were last seen, and their pictures. See `arrange`.
    arranged: Option<(Vec<(String, Arc<Panel>)>, Pictures)>,
    screens: Vec<ScreenDef>,
    screens_next: u64,
    /// How far the game's interface keeps away from the sides, how far it may, both as parts of the height, and when to look for it again.
    inset: f32,
    reach: f32,
    aside_next: u64,
    /// The tick of the last capture.
    looked_on: Option<u64>,
    jobs: VecDeque<Job>,
    fetches: VecDeque<Far>,
    /// What the player wants of sources that are fetched file by file: it comes after all that somebody waits for, in the order of its names.
    later: BTreeMap<PathBuf, Far>,
    /// The lists that have to come before that, each with the plugin and the name of its sources.
    wished: BTreeMap<PathBuf, (String, String)>,
    /// The plugins and names of the sources of which that is still on its way.
    bulk: BTreeSet<(String, String)>,
    fetching: BTreeSet<PathBuf>,
    coming: BTreeMap<PathBuf, Coming>,
    failed: BTreeMap<PathBuf, Failed>,
    /// How often a file came that its plugin could not read.
    spoilt: BTreeMap<PathBuf, usize>,
    /// When the next of them may be asked for again.
    again: Option<u64>,
    /// Asked for and not there yet: plugin and name, the file that has to come first, and whether he has heard that it failed. Who asked hears of it.
    awaited: BTreeMap<(String, String), (PathBuf, bool)>,
    /// Keys that another program holds, by plugin and key.
    keys_taken: BTreeSet<(String, String)>,
    plays: Option<&'static str>,
    /// What the player presses.
    keys: Given,
    /// The log, what is judged for it, a moment that is to be kept, how often that was tried, and until when it is shown that it was.
    journal: Journal,
    moments: Moments,
    /// The player's way for the log; the place he is about, who says so, and when it is looked at next.
    trail: Trail,
    visits: Option<(Me, String, u64)>,
    /// Whether pictures show the whole screen, not the game alone: something else may be on them.
    pub whole: bool,
    moment: Option<(Why, u32)>,
    /// The sign that a picture is wanted for, since when, and that picture until it is sure that no menu was on it.
    photo: Option<own::Pictured>,
    /// Whether a picture is made of what he sees, when the next one is due, and the last one.
    view: (bool, u64, Option<(u64, Arc<[u8]>)>),
    /// The pictures that he has made with the key, until the program has laid them down: when, where he stood, and the picture; and where he
    /// stood when he asked for the one that is being made.
    shots: Vec<own::Kept>, shot_at: Option<serde_json::Value>,
    /// He wants the window, to see what is said around him or to put something down there: which of the two, and where he stands.
    wish: Option<own::Wish>,
    sign: Option<(u64, String)>,
    marks: own::Marks,
    /// When a fact was written down last, and how many files have come since the last summary.
    said: BTreeMap<String, u64>,
    came: u32,
    unwritten: Option<u64>,
    /// What plugins that have ended could not write. Nobody else has it any more.
    strays: Vec<Page>,
    /// What was broken and has not been told yet: the program takes it from here for the window.
    pub mended: Vec<Mended>,
    serial: u64,
    pub drawn: u64,
    /// About how many bytes the game's map takes until the guide can begin, where that was measured; and when what is here of it was weighed last.
    map_bytes: Option<u64>,
    weighed: u64,
    /// Where the pictures on the overlay were found. It is kept while something shows them: a fact's publisher can be silent for a while.
    pictures: Arc<Pictures>,
    plain: Arc<Skin>,
    /// The player's own; who gives `places@1` and what he says, which plugins read as the map in use has it; and when that is made anew.
    pub maps: Maps,
    pub records: Records,
    tracks: tracks::Tracks,
    /// Examples of the times in which he was lost.
    gaps: crate::lost::Lost,
    told: told::Told,
    ground: Option<(String, String)>,
    lay_at: Option<u64>,
    going: Option<own::Going>,
    /// The charts that some view has shown.
    shown: BTreeSet<String>,
    pub reports: Vec<Report>,
    /// For authors: every event and every call, as it happens.
    pub trace: Option<Box<dyn FnMut(String) + Send>>,
}

fn news(kind: &'static str, id: &str, value: &str) -> News { News { kind, id: id.into(), value: value.into(), seen: None, asked: None } }

impl Slot {
    /// A newer event of some kinds makes a waiting one pointless.
    fn tell(&mut self, n: News) {
        // But that a fact was gone in between is heard.
        if n.kind == "fact" && n.value == "new" { self.queue.retain(|i| !matches!(i, Item::News(o) if o.kind == "fact" && o.id == n.id && o.value == "new")); }
        else if matches!(n.kind, "fact" | "changed" | "timer" | "found") { self.forget(n.kind, &n.id); }
        self.queue.push(Item::News(n));
    }
    fn forget(&mut self, kind: &str, id: &str) { self.queue.retain(|i| !matches!(i, Item::News(o) if o.kind == kind && o.id == id)); }
    fn images(&self) -> impl Iterator<Item = &str> { self.panels.values().flat_map(|p| p.images()).chain(self.marks.values().flat_map(|m| m.images())) }
    fn asks(&self) -> Asked { Asked { wakes: self.heard.wakes, open: self.heard.open.iter().filter(|s| self.manifest.names(s)).map(|s| (s.clone(), self.heard.closings.get(s).copied().unwrap_or(0))).collect() } }
    /// Whether an answer may still arrive: not after waking, nor after one of its own screens that was open has closed.
    fn awaits(&self, a: &Asked) -> bool { a.wakes == self.heard.wakes && a.open.iter().all(|(s, n)| self.heard.closings.get(s).copied().unwrap_or(0) == *n) }
    /// How much more than its share it has used by now, in milliseconds.
    fn owed(&self, now: u64) -> f64 { (self.owes.1 - SHARE * now.saturating_sub(self.owes.0) as f64).max(0.0) }
    /// When it may go on, if something waits for it.
    fn free(&self) -> Option<u64> { (self.stage == Stage::Runs && self.busy.is_none() && !self.queue.is_empty()).then(|| self.owes.0 + ((self.owes.1 - AHEAD_MS).max(0.0) / SHARE).ceil() as u64) }
    /// It gets an order now.
    fn takes(&mut self, now: u64, live: bool) -> Option<f64> {
        self.owes = (now, self.owed(now));
        self.busy = Some(Instant::now());
        live.then(|| (AHEAD_MS - self.owes.1).max(0.0))
    }
    fn clear(&mut self) {
        self.queue.clear(); self.watches.clear(); self.timers.clear(); self.answers.clear();
        self.panels.clear(); self.views.clear(); self.marks.clear(); self.pages.clear();
        self.busy = None; self.awake = false; self.orders = None;
    }
}

impl Hub {
    pub fn new(options: Options, now: u64) -> Result<Hub, String> {
        let (kept, told) = Store::open(options.state.join("facts.bin"))?;
        let me = MeFolder::new(&options.state);
        // Before anything of it is opened: what a new program makes of the files begins with the first `open`.
        let backed = me.back_up(now.saturating_add_signed(crate::machine::ahead_of_utc_ms()));
        let places = me.mend("places.bin", true, |b| store::good(b).then_some(()))?.1;
        let mended = places.map(|h| ("悬浮框位置", h)).into_iter().collect();
        let (places, told_too) = Store::open(options.state.join("places.bin"))?;
        let (maps, told_of_maps) = Maps::open(me.clone(), options.state.join("made"), now)?;
        let (records, told_of_records) = Records::open(me)?;
        let mut hub = Hub {
            maps, records, tracks: Default::default(), gaps: Default::default(), told: Default::default(), ground: None, lay_at: None, going: None, marks: Default::default(), now, live: false, falls: BTreeMap::new(), game: Game::Gone, size: (0, 0), ours: vec![], open: BTreeSet::new(), known: BTreeSet::new(), fixed: BTreeSet::new(), times: vec![], slots: BTreeMap::new(), facts: BTreeMap::new(), player: None, lost: BTreeMap::new(), kept, places, own: BTreeMap::new(), screens: vec![], screens_next: 0, inset: 0.0, reach: 0.0, aside_next: 0, looked_on: None,
            jobs: VecDeque::new(), fetches: VecDeque::new(), later: BTreeMap::new(), wished: BTreeMap::new(), bulk: BTreeSet::new(), fetching: BTreeSet::new(), coming: BTreeMap::new(), failed: BTreeMap::new(), spoilt: BTreeMap::new(), again: None, awaited: BTreeMap::new(), keys_taken: BTreeSet::new(), arranged: None, plays: None, keys: Given::default(), journal: Journal::default(), photo: None, view: Default::default(), shots: vec![], shot_at: None, wish: None, moments: Moments::default(), trail: Trail::default(), visits: None, whole: false, moment: None, sign: None, said: BTreeMap::new(), came: 0,
            unwritten: None, strays: vec![], mended, serial: 0, drawn: 0, map_bytes: None, weighed: 0, pictures: Arc::default(), plain: Default::default(), shown: BTreeSet::new(), reports: vec![], trace: None, options,
        };
        for t in [told, told_too].into_iter().flatten().chain(told_of_maps).chain(told_of_records) { hub.report("", &t); }
        hub.backed(backed);
        if hub.records.later() { hub.say("收集记录来自更新的 Buoy，更新后再继续".into()); }
        // Pictures of signs that are gone. Not when something was broken: then one that is missing may come back.
        if hub.maps.healed.is_empty() { hub.maps.tidy(); }
        hub.tell_healed();
        hub.last_walk();
        hub.give_route();
        hub.give_ways();
        hub.own = hub.places.iter().filter_map(|(n, v)| Some((n.split_once('/').map(|(p, i)| (p.to_string(), i.to_string()))?, serde_json::from_slice::<Own>(v).ok()?.sane()))).collect();
        // A phone's screen is the game.
        if hub.options.phone { for o in hub.own.values_mut() { o.screen = None; } }
        for (name, v) in hub.kept.iter() {
            let Ok((by, at, payload)) = serde_json::from_slice::<(String, u64, String)>(v) else { continue };
            hub.serial += 1;
            hub.facts.insert(name.clone(), Fact { payload, at, by, keep: true, serial: hub.serial });
        }
        Ok(hub)
    }
    /// The copy of another day than the one it began on. `now_ms`: by the player's clock.
    pub fn back_up(&mut self, now_ms: u64) { let r = MeFolder::new(&self.options.state).back_up(now_ms); self.backed(r); }
    fn backed(&mut self, r: Result<(bool, Vec<String>), String>) {
        match r {
            Ok((made, out)) => { if made { self.note("", || "backup made".into()); } for f in out { self.report("", &format!("{f} cannot be read and is not in the backup")); } }
            Err(e) => self.report("", &format!("no backup: {e}")),
        }
    }

    /// Something worth knowing for whoever looks after the plugins. The same one again is only counted.
    pub fn report(&mut self, plugin: &str, text: &str) {
        if let Some(r) = self.reports.iter_mut().find(|r| r.plugin == plugin && r.text == text) {
            r.times += 1;
            if let n @ (10 | 100 | 1000) = r.times { self.note(plugin, || format!("! {n} times: {}", told(plugin, text))); }
            return;
        }
        if text != MORE && self.reports.iter().filter(|r| r.plugin == plugin).count() >= REPORTS { return self.report(plugin, MORE); }
        self.trace(plugin, || format!("! {text}"));
        self.note(plugin, || format!("! {}", told(plugin, text)));
        self.reports.push(Report { at: self.now, plugin: plugin.into(), text: text.into(), times: 1 });
    }
    pub fn trace(&mut self, plugin: &str, text: impl FnOnce() -> String) {
        if let Some(t) = &mut self.trace { t(format!("{:9.2} {plugin:<10} {}", self.now as f64 / 1000.0 % 100_000.0, text())); }
    }

    // ---- the log

    pub fn keep_log(&mut self, j: Journal) {
        self.journal = j;
        let journal = self.journal.clone();
        self.begin_track(&journal);
        self.list_for_log();
        self.note("", || self.records.stands());
        if let Some(id) = self.giver("led@1").map(str::to_string) && self.slots.get(&id).is_some_and(|s| s.stage == Stage::Runs) { self.told_start(&id); }
        for r in &self.reports { self.note(&r.plugin, || format!("! {}", told(&r.plugin, &r.text))); }
    }
    fn list_for_log(&self) { self.journal.head(self.slots.values().map(|s| format!("{} {}", s.me.id, s.manifest.version)).collect::<Vec<_>>().join(", ")); }
    /// For the log on the player's PC. What happens many times a second does not belong there.
    pub fn note(&self, plugin: &str, text: impl FnOnce() -> String) { self.journal.note(self.now, plugin, text); }
    pub fn logs(&self) -> bool { self.journal.on() }
    fn judged_by(&mut self, (text, why): Said) {
        if let Some(t) = text { self.note("", || t); }
        // The player's own word counts more.
        if let Some(w) = why && self.moment.is_none() && self.logs() { self.moment = Some((w, 0)); }
        if let Some(w @ (Why::Jump | Why::Differs)) = why { self.doubted(w.word()); }
    }
    /// A fact is new, or gone.
    fn note_fact(&mut self, name: &str, payload: Option<&str>) {
        if !self.logs() && !self.gaps.is_on() { return; }
        let v = || payload.and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok());
        let said = match name {
            // Carried on is not known: that he is found somewhere else then is no jump.
            "position@1" => self.moments.position(self.now, v().filter(|v| v["off"].is_null()).as_ref()),
            "map@1" => self.moments.map(self.now, v().as_ref()),
            "taken@1" => self.moments.taken(self.now, v().as_ref()),
            "doing@1" => self.moments.doing(v().as_ref()),
            "got@1" => self.moments.got(v().as_ref()),
            "led@1" => { self.note_led(payload); (None, None) }
            "route@1" => (None, None),
            "places@1" | "ways@1" => {
                if name == "places@1" && let Some(t) = v().and_then(|v| Some(v["version"].as_str()?.to_string())) { self.trail.places(&t); }
                (None, None)
            }
            _ => {
                if payload.is_some() && self.said.get(name).is_some_and(|t| self.now < t + WHILE_MS) { return; }
                self.said.insert(name.into(), self.now);
                (Some(format!("{name} {}", payload.map_or("gone".into(), |p| v().map_or_else(|| format!("{} bytes", p.len()), |v| journal::cut(&journal::ids(v).to_string(), 200).to_string())))), None)
            }
        };
        self.judged_by(said);
    }
    fn note_led(&mut self, payload: Option<&str>) {
        let pair = |payload: Option<&str>| -> Option<(String, Option<String>)> {
            let v = payload.and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())?;
            Some((v["to"].as_str()?.into(), v["way"].as_str().map(String::from)))
        };
        let old = self.facts.get("led@1").and_then(|f| pair(Some(&f.payload)));
        let new = pair(payload);
        if old == new { return; }
        let text = match new {
            Some((to, way)) => format!("led {} {}", journal::own(&to), way.as_deref().unwrap_or("straight")),
            None => "led none".into(),
        };
        self.note("", || text);
    }
    /// The player wants this moment in the log.
    pub fn noted(&mut self) { self.doubted("noted"); if self.logs() { self.moment = Some((Why::Noted, 0)); } }
    /// A plugin has read this just now, and it shows nothing else.
    pub fn keep(&mut self, me: &Me, shot: Shot) -> Result<(), String> {
        let (now, all) = (self.now, self.size.0 as u64 * self.size.1 as u64);
        if shot.at.w as u64 * shot.at.h as u64 * SMALL > all { return Err(format!("a frame of {} x {} is more than an eighth of the picture", shot.at.w, shot.at.h)); }
        if !self.logs() && !self.gaps.is_on() { return Ok(()); }
        let (size, lost, journal) = (self.size, self.trail.lost(), self.journal.clone());
        let Some(shot) = self.unnamed(shot) else { return Ok(()) };
        // Who sleeps looks at nothing: what he gives then may be of a menu.
        // Nor is a place that is missing while the map still comes an example of one that was not recognised.
        if self.giver("position@1") == Some(&*me.id) && self.slots.get(&*me.id).is_some_and(|s| s.awake) && !self.facts.contains_key("loading@1") { let e = self.gaps.picture(now, &shot); self.gap(e); }
        if !self.logs() { return Ok(()); }
        let Some(s) = self.slot(me) else { return Ok(()) };
        s.gave = Some((now, shot.clone()));
        // He is lost: from the beginning on, for as long as there is hope to find out later where that was.
        if lost.is_some_and(|t| now >= t + STRAY_MS && now < t + route::STRAY_MS) && now >= s.strayed.0 + STRAY_MS {
            let gray = shot.read(shot.whole(), (32, 32), crate::contract::Format::Gray8);
            if s.strayed.1.len() != gray.len() || picture::differs(&s.strayed.1, &gray) >= 0.02 { s.strayed = (now, gray); journal.stray(now, shot.clone()); }
        }
        if now < s.logged.0 + LOG_MS { return Ok(()); }
        let gray = shot.read(shot.whole(), (32, 32), crate::contract::Format::Gray8);
        s.logged.0 = now;
        if s.logged.1.len() == gray.len() && picture::differs(&s.logged.1, &gray) < 0.02 { return Ok(()); }
        s.logged.1 = gray;
        self.journal.piece(now, size, shot);
        let why = self.moments.piece(now);
        self.judged_by((None, why));
        Ok(())
    }
    /// A plugin says how the player's visit to a place goes.
    pub fn visit(&mut self, me: &Me, place: &str, how: &'static str) {
        if !self.logs() || self.slot(me).is_none() { return; }
        let place: String = place.chars().take(80).collect();
        if how == "near" && let Some((old_me, old_place, _)) = &self.visits && (&*old_me.id != &*me.id || old_place != &place) {
            self.journal.visit(self.now, old_place, "missed");
        }
        self.visits = (how == "near").then(|| (me.clone(), place.clone(), self.now));
        self.journal.visit(self.now, &place, how);
    }
    /// Once a second: where the player is, or why that is not known.
    pub fn follow(&mut self) {
        if !self.trail.due(self.now) { return; }
        let open = |n: &str| self.open.iter().any(|o| o.ends_with(n));
        // While its plugin sleeps, the place is an old one.
        let here = self.facts.get("position@1").filter(|f| self.slots.get(&f.by).is_some_and(|s| s.awake));
        let is = match (self.game, here) {
            (Game::Gone, _) => Is::Not("gone"),
            (Game::Covered, _) => Is::Not("away"),
            (_, Some(f)) => Is::Here(&f.payload),
            _ => Is::Not(if open(":map") { "map" } else if open(":walking") { "lost" } else { "menu" }),
        };
        if let Some(s) = self.slots.values().find(|s| s.manifest.game.is_some()) { self.trail.game(&s.me.id, &s.manifest.version); }
        for l in self.trail.look(self.now, is) { self.journal.way(self.now, l); }
    }
    /// The game is no longer guided.
    pub fn leave(&mut self) { if let Some(l) = self.trail.end() { self.journal.way(self.now, l); } }
    /// A plugin has looked there.
    pub fn looked_at(&mut self, me: &Me, at: Rect) {
        let now = self.now;
        if !self.logs() { return; }
        let Some(s) = self.slot(me) else { return };
        s.looks.retain(|l| l.0 != at && now < l.1 + LOOKED_MS);
        if s.looks.len() < 8 { s.looks.push((at, now)); }
    }
    /// Where the picture tells who the player is. The areas of one that is loaded again hold until it gives them anew.
    pub fn private(&mut self, me: &Me, areas: Vec<Area>) { if let Some(s) = self.slot(me) { s.private = areas; } }
    fn private_parts(&self) -> impl Iterator<Item = Rect> {
        // As long as nobody knows how far a phone's game keeps away from the camera: all the way that it may.
        let most = if self.inset == 0.0 { self.reach } else { self.inset };
        self.slots.values().flat_map(|s| &s.private).map(move |a| {
            let (a, b) = (self.place(a), picture::place(&picture::inward(a, most), self.size));
            let x = a.x.min(b.x);
            // The edges of each area are rounded on their own.
            Rect { x: x - 1, y: a.y - 1, w: (a.right().max(b.right()) - x) as u32 + 2, h: a.h + 2 }
        })
    }
    /// What may be kept of this picture: all of it, but black where it tells who the player is. Nothing if it is only that.
    pub fn unnamed(&self, shot: Shot) -> Option<Shot> {
        let own: Vec<Rect> = self.private_parts().filter(|r| r.meets(&shot.at)).collect();
        if own.iter().any(|r| r.holds(&shot.at)) { return None; }
        if own.is_empty() { return Some(shot); }
        let mut p = shot.of.cut(shot.at);
        for r in own { p.blacken(r); }
        Some(Shot { at: shot.at, of: Arc::new(p) })
    }
    /// A moment that is to be kept, and for one the player has noted, the parts of the picture that belong to it: what the plugins read.
    pub fn moment(&mut self) -> Option<(Why, Vec<Rect>)> {
        let m = self.moment.as_mut()?;
        m.1 += 1;
        let (why, tries) = *m;
        // Not in front any more, or something of our own lies over it all the time: then without.
        if why != Why::Noted || self.game != Game::Front || tries > 20 { return Some((why, vec![])); }
        let most = self.size.0 as f32 * self.size.1 as f32 * LARGE;
        Some((why, self.read_by_plugins().into_iter().filter(|r| r.w as f32 * r.h as f32 <= most && !self.private_parts().any(|p| p.holds(r))).collect()))
    }
    /// Where the game's interface has this area.
    pub fn inward(&self, a: &Area) -> Area { picture::inward(a, self.inset) }
    pub fn edged(&self, p: &Arc<Panel>) -> Arc<Panel> { if self.inset == 0.0 { p.clone() } else { Arc::new(Panel { at: self.inward(&p.at), ..(**p).clone() }) } }
    pub fn place(&self, a: &Area) -> Rect { picture::place(&self.inward(a), self.size) }
    /// The parts of the picture that plugins read now, or did a moment ago.
    fn read_by_plugins(&self) -> Vec<Rect> {
        let mut all: Vec<Rect> = vec![];
        for s in self.slots.values().filter(|s| s.awake) {
            let looks = s.looks.iter().filter(|l| self.now < l.1 + LOOKED_MS).map(|l| l.0);
            for r in s.watches.values().map(|w| self.place(&w.area)).chain(looks).filter_map(|r| r.inside(self.size)) { if !all.contains(&r) { all.push(r); } }
        }
        all
    }
    /// The same with what the host itself reads: where a system records the overlay too, nothing may be drawn there.
    pub fn reads(&self) -> Vec<Rect> {
        self.read_by_plugins().into_iter().chain(self.screens.iter().flat_map(|d| &d.looks).filter_map(|l| self.place(&l.area).inside(self.size))).collect()
    }
    /// It goes to the log, with what was just seen for it.
    pub fn keep_moment(&mut self, why: Why, mut now: Vec<Shot>) {
        self.moment = None;
        if why != Why::Noted { now = self.slots.values().filter_map(|s| s.gave.as_ref()).filter(|g| self.now < g.0 + LOG_MS).map(|g| g.1.clone()).collect(); }
        now = now.into_iter().filter_map(|s| self.unnamed(s)).collect();
        self.journal.moment(self.now, Moment { why, text: self.stands(), open: self.open.iter().cloned().collect(), size: self.size, now });
        if why == Why::Noted { self.say("问题已标记".into()); }
    }
    /// How everything stands, a line each.
    fn stands(&self) -> String {
        let mut t = format!("the game is {}, {} x {}; open: {}", self.game.word(), self.size.0, self.size.1, self.open.iter().cloned().collect::<Vec<_>>().join(", "));
        for (n, f) in self.facts.iter().filter(|(n, _)| ["position@1", "map@1"].contains(&n.as_str())) { t += &format!("\n{n}, {} ms old: {}", self.now.saturating_sub(f.at), f.payload); }
        for s in self.slots.values() {
            let how = match &s.stage { Stage::Waits => if s.lacks { "waits for files" } else { "waits" }, Stage::Ready => "ready", Stage::Starts => "starts", Stage::Runs => if s.awake { "awake" } else { "asleep" }, Stage::Stopped(_) => "stopped" };
            t += &format!("\n{} {}: {how}; watches {}; {} waiting events", s.me.id, s.manifest.version, s.watches.keys().cloned().collect::<Vec<_>>().join(", "), s.queue.len());
        }
        t
    }
    /// For the summary of a while: for how long the player was known, in milliseconds, and how many files have come.
    pub fn lately(&mut self) -> (u64, u32) { (self.moments.known(self.now), std::mem::take(&mut self.came)) }

    // ---- loading and stopping

    /// `orders`: where the plugin's thread listens. Whoever had this id before is gone after this, but goes on if this
    /// one has a mistake.
    pub fn load(&mut self, manifest: Manifest, folder: PathBuf, life: u64, orders: Option<Sender<Order>>) -> Result<Me, String> {
        let id = manifest.id.clone();
        if !self.options.ours { package::stranger(&manifest, |name| std::fs::read(folder.join(name)).ok())?; }
        let state = self.options.state.join(&id);
        let mut settings: BTreeMap<String, String> = manifest.setting.iter().filter_map(|s| Some((s.id.clone(), s.text()?))).collect();
        // Those of the one before go to the disk first.
        if self.slots.contains_key(&id) { self.write(&id); }
        if self.strays.iter().any(|p| p.is(&state.join("store.bin")) || p.is(&state.join("settings.json"))) { self.write_strays()?; }
        let (own, healed) = MeFolder::new(&self.options.state).mend(&format!("{id}/settings.json"), false, |b| serde_json::from_slice::<BTreeMap<String, String>>(b).ok())?;
        // A choice of an earlier version may be gone.
        for (k, v) in own.into_iter().flatten() { if let Some(s) = settings.get_mut(&k) && manifest.setting.iter().any(|m| m.id == k && m.takes(&v).is_ok()) { *s = v; } }
        if let Some(h) = healed { self.report(&id, "settings.json was broken"); self.mend(vec![("设置", h)]); }
        let mut files = Files::new(folder, &manifest.sources(&settings), state.join("data"));
        let mut screens = vec![];
        for (name, s) in manifest.screens().filter(|(n, _)| self.options.game.as_deref().is_none_or(|g| n.split(':').next() == Some(g))) {
            let looks = s.looks.iter().map(|l| {
                let Found::Here(p) = files.find(&l.file, |_| None) else { return Err(format!("screen {name}: no file \"{}\" in the plugin's folder", l.file)) };
                let shot = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| Image::decode(&b)).map_err(|e| format!("{}: {e}", l.file))?.shot();
                Ok(Look { area: l.area()?, cells: shot.read(shot.whole(), (CELLS, CELLS), crate::contract::Format::Gray8), score: l.score, file: l.file.clone(), low: 1.0 })
            }).collect::<Result<Vec<_>, String>>()?;
            self.serial += 1;
            screens.push(ScreenDef { serial: self.serial, name, by: id.clone(), looks, fact: s.fact.clone(), seen: Seen { times: 0, low: 1.0, high: 0.0, open: false } });
        }
        if self.options.phone { self.reach = manifest.game.as_ref().map_or(self.reach, |g| self.reach.max(g.inset)); }
        let skin = manifest.game.as_ref().and_then(|g| g.skin.as_ref()).map(|name| {
            let Found::Here(p) = files.find(name, |_| None) else { return Err(format!("no file \"{name}\" in the plugin's folder")) };
            std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| Skin::read(&t)).map(Arc::new).map_err(|e| format!("{name}: {e}"))
        }).transpose()?;
        let private = self.slots.get(&id).map(|s| s.private.clone()).unwrap_or_default();
        self.take_out(&id);
        let (store, told) = Store::open(state.join("store.bin")).map(|(s, told)| (s.wide(), told))?;
        if let Some(t) = told { self.report(&id, &t); }
        self.screens.extend(screens);
        let me = Me { id: id.as_str().into(), life };
        // Its files can be found from now on: whoever uses a fact it left behind has to look again.
        self.serial += 1;
        for f in self.facts.values_mut().filter(|f| f.by == id) { f.serial = self.serial; }
        let puppet = orders.is_none();
        self.note(&id, || format!("loaded, version {}{}", manifest.version, settings.iter().map(|(k, v)| format!(", {k} = {}", if manifest.setting.iter().any(|d| d.id == *k && d.written()) { journal::HIDDEN.into() } else { v.clone() })).collect::<String>()));
        // Also of the lists that it made the last time: it makes them again only if they are others now.
        let made = listed(&files, &store, &self.failed);
        self.slots.insert(id, Slot {
            me: me.clone(), manifest: Arc::new(manifest), stage: if puppet { Stage::Runs } else { Stage::Waits }, lacks: waits(&files, &self.failed), made, came: 0, orders, busy: None, awake: false,
            queue: vec![], told: Told::default(), heard: Heard::default(), settings, unset: false, store, files, skin, watches: BTreeMap::new(), timers: BTreeMap::new(), answers: VecDeque::new(),
            panels: BTreeMap::new(), views: BTreeMap::new(), marks: BTreeMap::new(), pages: BTreeMap::new(), stats: Stats::default(), looks: vec![], private, gave: None, logged: (0, vec![]), strayed: (0, vec![]), lately: (self.now, 0.0), owes: (self.now, 0.0), held: None, began: self.now,
        });
        self.list_for_log();
        // What another plugin said before the one came that is to say it.
        let old: Vec<String> = self.facts.iter().filter(|(n, f)| !f.keep && self.giver(n).is_some_and(|g| g != f.by)).map(|(n, _)| n.clone()).collect();
        self.lose(old);
        self.drawn += 1;
        // Its files may be others now, for all who use them.
        for p in Arc::make_mut(&mut self.pictures).values_mut() { self.serial += 1; p.0 = self.serial; }
        self.look_anew();
        self.begin();
        self.spread();
        Ok(me)
    }
    pub fn unload(&mut self, id: &str) {
        self.take_out(id);
        self.look_anew();
    }
    fn take_out(&mut self, id: &str) {
        let Some(s) = self.slots.get(id) else { return };
        let own: Vec<String> = s.manifest.screens().map(|s| s.0).collect();
        self.write(id);
        self.end(id);
        self.slots.remove(id);
        self.screens.retain(|s| s.by != id);
        // A screen that only this plugin described would stay open for ever.
        for s in own { if !self.judged(&s) && !self.fixed.contains(&s) { self.set_screen(&s, false); } }
        self.spread();
    }

    /// Starts those that waited only for a fact's publisher or for their files.
    fn begin(&mut self) {
        let ready: Vec<String> = self.slots.values().filter(|s| s.stage == Stage::Waits && !s.lacks && s.manifest.needs.iter().all(|n| self.facts.contains_key(n) || self.giver(n).is_some())).map(|s| s.me.id.to_string()).collect();
        for id in ready { if let Some(s) = self.slots.get_mut(&id) { s.stage = Stage::Ready; } }
    }
    fn lose(&mut self, names: Vec<String>) {
        for n in names {
            if self.facts.remove(&n).is_none() { continue }
            self.told_fact(&n);
            match &*n { "position@1" => { self.track_gone(); self.gap_at(None, false); } "doing@1" => self.track_doing(None), "got@1" => self.track_got(None), _ => {} }
            self.serial += 1;
            self.note_fact(&n, None);
            if self.renames(&n) { self.drawn += 1; }
            self.lost.insert(n, self.serial);
        }
        self.follow_facts();
    }
    /// The one plugin that may publish this fact.
    fn giver(&self, fact: &str) -> Option<&str> {
        let offers: Vec<&Slot> = self.slots.values().filter(|s| !matches!(s.stage, Stage::Stopped(_)) && s.manifest.gives.iter().any(|g| g == fact)).collect();
        // The player's choice.
        if let Some(c) = self.options.chosen.get(fact).and_then(|c| offers.iter().find(|s| **c == *s.me.id)) { return Some(&c.me.id); }
        // Who gives it now, else one that runs, else one that may run some day.
        offers.iter().find(|s| self.facts.get(fact).is_some_and(|f| f.by == *s.me.id)).or(offers.iter().find(|s| s.stage != Stage::Waits)).or(offers.first()).map(|s| &*s.me.id)
    }

    /// The plugin has finished an order; how long it took without what the host did for it, and for how much of that it had a core: while the
    /// game takes them all, what waits is no burden.
    pub fn done(&mut self, me: &Me, result: Result<(), String>, (spent_ms, worked_ms): (f64, f64), memory: usize) {
        let Some(s) = self.slots.get_mut(&*me.id).filter(|s| s.me == *me) else { return };
        s.busy = None;
        s.stats.memory = s.stats.memory.max(memory);
        s.stats.all_ms += spent_ms;
        // While it worked its share went on.
        s.owes = (self.now, (s.owes.1 + worked_ms - SHARE * self.now.saturating_sub(s.owes.0) as f64).max(0.0));
        if s.stage == Stage::Starts { s.stats.start_ms = spent_ms; } else { s.stats.handled += 1; s.stats.longest_ms = s.stats.longest_ms.max(spent_ms); s.lately.1 += worked_ms; s.stats.busiest_ms = s.stats.busiest_ms.max(s.lately.1); }
        let mut much = false;
        if self.now >= s.lately.0 + WHILE_MS { much = !self.live && s.lately.1 > SHARE * (self.now - s.lately.0) as f64; s.lately = (self.now, 0.0); }
        if result.is_ok() && s.stage == Stage::Starts { s.began = self.now; }
        let starts = s.stage == Stage::Starts;
        if much { self.report(&me.id, &format!("used more than {:.0} % of a core for {} s: in the game its events would have to wait", SHARE * 100.0, WHILE_MS / 1000)); }
        match result {
            Ok(()) => if starts { if let Some(s) = self.slots.get_mut(&*me.id) { s.stage = Stage::Runs; } self.note(&me.id, || format!("runs, began in {spent_ms:.0} ms")); self.spread(); },
            Err(why) => { self.stop(&me.id, &why); }
        }
    }
    pub fn stop(&mut self, id: &str, why: &str) {
        let well = self.slots.get(id).is_some_and(|s| s.stage == Stage::Runs && self.now >= s.began + WELL_MS);
        let times = if well { 1 } else { self.falls.get(id).map_or(0, |f| f.times) + 1 };
        let pause = AGAIN_MS.get(times - 1).filter(|_| self.live);
        self.falls.insert(id.into(), Fall { times, again: pause.map(|p| self.now + p) });
        // Each time a line, also when it is the same fault again.
        let line = format!("! stopped: {why}{}", match pause { Some(p) => format!("; begins again in {} s", p / 1000), None if self.live => "; does not begin again by itself".into(), None => String::new() });
        self.trace(id, || line.clone());
        self.note(id, || line);
        match self.reports.iter_mut().find(|r| r.plugin == id && r.text.strip_prefix("stopped: ") == Some(why)) { Some(r) => r.times += 1, None => self.reports.push(Report { at: self.now, plugin: id.into(), text: format!("stopped: {why}"), times: 1 }) }
        self.write(id);
        self.end(id);
        if let Some(s) = self.slots.get_mut(id) { s.stage = Stage::Stopped(why.into()); }
        self.look_anew();
        self.spread();
    }
    /// Those whose pause is over, each once.
    pub fn risen(&mut self) -> Vec<String> { let now = self.now; self.falls.iter_mut().filter_map(|(id, f)| f.again.take_if(|a| *a <= now).map(|_| id.clone())).collect() }
    /// The player, or a new version, begins it anew: what was before does not count.
    pub fn forgive(&mut self, id: &str) { self.falls.remove(id); }
    /// What the player reads of a plugin that is stopped. One that is back in a moment is not worth a word.
    pub fn trouble(&self, id: &str) -> Option<&'static str> {
        self.slots.get(id).filter(|s| matches!(s.stage, Stage::Stopped(_)))?;
        match self.falls.get(id) { Some(Fall { times: 1, again: Some(_) }) => None, Some(Fall { again: Some(_), .. }) => Some("指引正在恢复"), _ => Some("指引已停止") }
    }
    /// Takes back all that lives only as long as its plugin.
    fn end(&mut self, id: &str) {
        if let Some(s) = self.slots.get_mut(id) { s.clear(); }
        if let Some((_, place, _)) = self.visits.take_if(|v| &*v.0.id == id) { self.journal.visit(self.now, &place, "left"); }
        self.jobs.retain(|j| &*j.me.id != id);
        self.awaited.retain(|a, _| a.0 != id);
        Arc::make_mut(&mut self.pictures).retain(|p, _| p.0 != id);
        // What is being fetched right now still comes, the rest of its own files does not.
        let own = self.options.state.join(id);
        let (of_it, others) = self.fetches.drain(..).partition(|f| f.to.starts_with(&own));
        self.fetches = others;
        for f in Vec::<Far>::from(of_it) { self.fetching.remove(&f.to); }
        self.unwish(&own);
        let own = self.facts.iter().filter(|(_, f)| !f.keep && f.by == id).map(|(n, _)| n.clone()).collect();
        self.lose(own);
        self.drawn += 1;
    }

    // ---- who hears what

    pub fn set_game(&mut self, game: Game, size: (u32, u32)) {
        if (game, size) == (self.game, self.size) { return; }
        if game != self.game || game != Game::Gone { self.note("", || format!("the game is {}, {} x {}", game.word(), size.0, size.1)); }
        // The last size stays while there is no window.
        if size.0 > 0 && size.1 > 0 { self.size = size; }
        if game == Game::Front { self.end_time(AWAY); } else { self.begin_time(AWAY); }
        // What he arranges is shown only while he is not in the game.
        if self.arranged.is_some() && (game == Game::Front) != (self.game == Game::Front) { self.drawn += 1; }
        self.game = game;
        self.told_all("game", || game.word().into());
        // A new one begins without any.
        if game == Game::Gone { let e = self.gaps.gone(); self.gap(e); self.unsure(); self.end_walk(); self.player = None; for s in self.open.difference(&self.fixed).cloned().collect::<Vec<_>>() { self.change(&s, false); } }
        self.screens_next = 0;
        if !self.falls.is_empty() { self.drawn += 1; }
        self.spread();
    }
    pub fn set_screen(&mut self, name: &str, open: bool) {
        if self.change(name, open) { self.spread(); }
    }
    /// It stays so, whatever the picture shows; None: no longer.
    pub fn fix_screen(&mut self, name: &str, open: Option<bool>) {
        match open {
            Some(o) => { self.fixed.insert(name.into()); self.set_screen(name, o); }
            None => { self.fixed.remove(name); if !self.judged(name) { self.set_screen(name, false); } }
        }
    }
    /// Whether some plugin says how to recognise this screen.
    fn judged(&self, name: &str) -> bool { self.screens.iter().any(|d| d.name == name) }
    /// Whether that is something new.
    fn change(&mut self, name: &str, open: bool) -> bool {
        if open == self.open.contains(name) { return false; }
        self.note("", || format!("{name} {}", if open { "open" } else { "closed" }));
        self.told_all("screen", || serde_json::json!([name, open]));
        if open { self.open.insert(name.into()); self.known.insert(name.into()); self.begin_time(name); } else { self.open.remove(name); self.end_time(name); }
        // What was looked at on the screen before is not read on this one.
        for s in self.slots.values_mut() { s.looks.clear(); }
        true
    }
    fn begin_time(&mut self, what: &str) { let on = self.times.iter().rev().find(|t| t.0 == what).is_some_and(|t| t.2.is_none());
        if self.options.who == For::Developer && !on && self.times.len() < 10_000 { self.times.push((what.into(), self.now, None)); } }
    fn end_time(&mut self, what: &str) { let now = self.now; if let Some(t) = self.times.iter_mut().rev().find(|t| t.0 == what) { t.2.get_or_insert(now); } }
    /// Tells every plugin that is awake, wakes up or falls asleep by it what is new. After every single change, so that none is lost.
    fn spread(&mut self) {
        let Hub { slots, facts, lost, open, now, game, size, drawn, options, .. } = self;
        for s in slots.values_mut().filter(|s| s.stage == Stage::Runs) {
            let awake = *game == Game::Front && (s.manifest.awake_on.is_none() || open.iter().any(|o| s.manifest.names(o)));
            if !awake && !s.awake { continue; }
            if awake && !s.awake {
                s.queue.push(Item::Woke);
                for w in s.watches.values_mut() { (w.reported, w.last, w.next) = (None, None, now.div_ceil(options.every_ms as u64)); }
                for t in s.timers.values_mut() { if let Timer::Left(l) = *t { *t = Timer::At(*now + l); } }
            }
            let mut all = vec![];
            if s.told.game != Some(*game) { s.told.game = Some(*game); all.push(news("game", "", game.word())); }
            if s.told.size.replace(*size).is_some_and(|t| t != *size) { all.push(news("game", "", "size")); }
            for o in s.told.open.difference(open) { all.push(news("screen", o, "closed")); }
            for o in open.difference(&s.told.open) { all.push(news("screen", o, "open")); }
            s.told.open.clone_from(open);
            for n in s.manifest.reads() {
                match (facts.get(n), s.told.facts.get(n)) {
                    (Some(f), told) if told != Some(&f.serial) => {
                        if told.is_some_and(|t| lost.get(n).is_some_and(|l| l > t)) { all.push(news("fact", n, "gone")); }
                        s.told.facts.insert(n.clone(), f.serial);
                        all.push(news("fact", n, "new"));
                    }
                    (None, Some(_)) => { s.told.facts.remove(n); all.push(news("fact", n, "gone")); }
                    _ => {}
                }
            }
            for n in all { s.tell(n); }
            if !awake { for t in s.timers.values_mut() { if let Timer::At(at) = *t { *t = Timer::Left(at.saturating_sub(*now)); } } }
            if awake != s.awake { *drawn += 1; }
            s.awake = awake;
        }
    }
    /// Whether another one that gives what this one needs has yet to start. Those that need each other do not wait.
    /// Who has said some of it in its `start` has said what it knows there: it may still be opening its map for seconds.
    fn gives_first(&self, id: &str) -> bool {
        let before = |id: &str| -> Vec<String> { self.slots.get(id).into_iter().flat_map(|s| &s.manifest.needs).filter_map(|n| self.giver(n)).filter(|g| *g != id).map(String::from).collect() };
        before(id).into_iter().any(|g| {
            if !self.slots.get(&g).is_some_and(|s| matches!(s.stage, Stage::Ready | Stage::Starts) || s.stage == Stage::Waits && s.lacks) { return false; }
            // A kept one may be of an earlier day.
            if self.slots.get(id).is_some_and(|s| s.manifest.needs.iter().any(|n| self.facts.get(n).is_some_and(|f| f.by == g && !f.keep))) { return false; }
            let (mut all, mut i) = (vec![g], 0);
            while let Some(next) = all.get(i).map(|g| before(g)) { for n in next { if !all.contains(&n) { all.push(n); } } i += 1; }
            !all.iter().any(|a| a == id)
        })
    }
    /// Hands over what waits for this plugin. False: nothing to do for it now.
    pub fn deliver(&mut self, id: &str) -> bool {
        let (now, live) = (self.now, self.live);
        // What it needs should be there when it starts: a plugin that sleeps does not hear of what comes later.
        let first = self.slots.get(id).is_some_and(|s| s.stage == Stage::Ready) && self.gives_first(id);
        if let Some(s) = self.slots.get_mut(id).filter(|s| s.stage == Stage::Ready && !first) {
            s.stage = Stage::Starts;
            let settings = s.settings.clone().into_iter().collect();
            let room = s.takes(now, live);
            if let Some(o) = &s.orders { let _ = o.send(Order::Start { now, settings, room }); }
            // It cannot have changed any of its own yet: it would need what is locked here.
            self.told_start(id);
            return true;
        }
        let Some(s) = self.slots.get_mut(id).filter(|s| s.busy.is_none() && s.stage == Stage::Runs && !s.queue.is_empty()) else { return false };
        // What the player does is heard at once: he cannot press so often that it matters.
        if live && s.free().is_some_and(|t| t > now) && !s.queue.iter().any(|i| matches!(i, Item::News(n) if ["key", "page", "setting"].contains(&n.kind))) {
            if s.held.is_none() { s.held = Some(now); }
            return false;
        }
        let held = s.held.take().map(|t| (s.me.clone(), now.saturating_sub(t)));
        if let Some((me, ms)) = held { self.worked(&me, "held back", ms as f64); }
        let Some(s) = self.slots.get_mut(id) else { return false };
        let traced = self.trace.is_some();
        let (mut events, mut seen) = (vec![], vec![]);
        for i in std::mem::take(&mut s.queue) {
            let n = match i { Item::Woke => { s.heard.wakes += 1; continue; } Item::News(n) => n };
            if n.asked.as_ref().is_some_and(|a| !s.awaits(a)) { continue; }
            if n.kind == "screen" {
                if n.value == "open" { s.heard.open.insert(n.id.clone()); }
                else { s.heard.open.remove(&n.id); *s.heard.closings.entry(n.id.clone()).or_default() += 1; }
            }
            seen.extend(n.seen);
            events.push(Event { kind: n.kind.into(), id: n.id, value: n.value });
        }
        if events.is_empty() { return false; }
        // Nobody would say that a puppet is done.
        let room = if s.orders.is_some() { s.takes(now, live) } else { None };
        let told: Vec<String> = events.iter().filter(|_| traced).map(|e| format!("> {} {} {}", e.kind, e.id, e.value)).collect();
        if let Some(o) = &s.orders {
            let _ = o.send(Order::Handle { now, events, seen, room });
        }
        for t in told { self.trace(id, || t); }
        true
    }

    // ---- what the player does

    pub fn key(&mut self, plugin: &str, id: &str) -> Result<(), String> {
        let front = self.game == Game::Front;
        self.note(plugin, || format!("key {id}"));
        self.told(plugin, "key", || id.into());
        let s = self.runs(plugin)?;
        if !s.manifest.key.iter().any(|k| k.id == id) { return Err(words::unknown("key", id, &s.manifest.key.iter().map(|k| k.id.as_str()).collect::<Vec<_>>())); }
        if s.awake { s.tell(news("key", id, "")); return Ok(()); }
        self.trace(plugin, || format!("! key {id}: not heard, {}", if front { "the plugin sleeps" } else { "the game is not in front" }));
        Ok(())
    }
    pub fn page(&mut self, plugin: &str, id: &str, value: &str) -> Result<(), String> {
        // What he imports is a file of his.
        self.note(plugin, || match serde_json::from_str::<serde_json::Value>(value) {
            Ok(v) if id != "import" && value.len() <= 200 => format!("page {id} {}", journal::ids(v)),
            _ => format!("page {id}, {} bytes", value.len()),
        });
        if id != "import" && let Ok(v) = serde_json::from_str(value) { self.told_page(plugin, id, v); }
        self.runs(plugin)?.tell(news("page", id, value));
        Ok(())
    }
    pub fn set_setting(&mut self, plugin: &str, id: &str, value: &str) -> Result<(), String> {
        let s = self.slots.get_mut(plugin).ok_or(format!("no plugin \"{plugin}\""))?;
        let def = s.manifest.setting.iter().find(|d| d.id == id).ok_or_else(|| words::unknown("setting", id, &s.manifest.setting.iter().map(|d| d.id.as_str()).collect::<Vec<_>>()))?;
        def.takes(value).map_err(|e| format!("setting \"{id}\": {e}"))?;
        let written = def.written();
        self.journal.note(self.now, plugin, || format!("setting {id} = {}", if written { journal::HIDDEN } else { value }));
        s.settings.insert(id.into(), value.into());
        if s.stage == Stage::Runs || s.stage == Stage::Starts { s.tell(news("setting", id, value)); }
        let page = settings_page(&self.options.state, plugin, &s.settings);
        // It holds, and is tried again with the rest.
        let r = page.map_or(Ok(()), |p| p.write());
        if r.is_err() { s.unset = true; self.note_unwritten(); }
        if !written { self.told(plugin, "setting", || serde_json::json!([id, value])); }
        r
    }
    pub fn setting(&self, plugin: &str, id: &str) -> Option<&str> { self.slots.get(plugin)?.settings.get(id).map(String::as_str) }
    /// The player has moved a panel; None: back to where the plugin wants it.
    pub fn put(&mut self, plugin: &str, panel: &str, own: Option<Own>) -> Result<(), String> {
        let own = own.map(Own::sane).map(|o| if self.options.phone { Own { screen: None, ..o } } else { o }).filter(|o| *o != self.first());
        let bytes = own.map(|o| serde_json::to_vec(&o)).transpose().map_err(|e| e.to_string())?;
        self.places.set(&format!("{plugin}/{panel}"), bytes.as_deref())?;
        if self.places.changed() { self.note_unwritten(); }
        let of = (plugin.to_string(), panel.to_string());
        match own { Some(o) => { self.own.insert(of, o); } None => { self.own.remove(&of); } }
        self.drawn += 1;
        Ok(())
    }
    pub fn own(&self, plugin: &str, panel: &str) -> Own { self.own.get(&(plugin.to_string(), panel.to_string())).copied().unwrap_or_else(|| self.first()) }
    /// He arranges the panels now, or with None no longer. Given are those that are not with the game, as they are shown to him, and where
    /// their pictures are: while he is not in the game they are on the screen all the same, and there he takes them with the mouse.
    /// Whether that is news.
    pub fn arrange(&mut self, loose: Option<(Vec<(String, Arc<Panel>)>, Pictures)>) -> bool {
        let same = match (&self.arranged, &loose) { (Some(a), Some(b)) => a.0 == b.0 && a.1.keys().eq(b.1.keys()), (a, b) => a.is_none() && b.is_none() };
        if !same { self.arranged = loose; self.drawn += 1; }
        !same
    }
    /// What a movable panel is until the player changes it. A phone is small: what is right on a monitor would be letters one millimetre high.
    pub fn first(&self) -> Own { Own { size: if self.options.phone { 1.5 } else { 1.0 }, ..Own::default() } }
    /// What the player presses for this key of a plugin; without a plugin, of the host itself.
    pub fn press(&self, plugin: &str, id: &str) -> Option<String> {
        let default = if plugin.is_empty() { OWN.iter().find(|k| k.0 == id)?.1 } else { &self.slots.get(plugin)?.manifest.key.iter().find(|k| k.id == id)?.default };
        self.keys.press(plugin, id, default)
    }
    /// Whose controller he plays with now, if he does: the panels name its buttons.
    pub fn plays_with(&mut self, kind: Option<&'static str>) { if self.plays != kind { self.plays = kind; self.drawn += 1; } }
    pub fn set_keys(&mut self, keys: Given) { self.keys = keys; self.drawn += 1; }
    /// What stands for this key in a panel: what the player presses, or on a phone, where he touches the panel itself, what it does.
    fn called(&self, plugin: &str, id: &str) -> Option<String> {
        if cfg!(windows) {
            if let Some(b) = self.plays.and_then(|k| keys::on(k, self.keys.buttons(plugin, id))) { return Some(b); }
            return self.press(plugin, id).map(|p| keys::shown(&p));
        }
        self.key_name(plugin, id).map(String::from)
    }
    /// What a key does now, in the player's words: one that undoes what it did before has another name `while` that lasts.
    pub fn key_name(&self, plugin: &str, id: &str) -> Option<&str> { self.slots.get(plugin)?.manifest.key.iter().find(|k| k.id == id).map(|k| k.called(|f| self.facts.contains_key(f))) }
    /// Whether a key is called otherwise while this fact is there: where its name stands, it is written anew.
    fn renames(&self, fact: &str) -> bool { self.slots.values().any(|s| s.manifest.key.iter().any(|k| k.whilst.as_ref().is_some_and(|w| w.0 == fact))) }
    /// The keys of the plugins that are awake, by plugin and id, with their names: on a phone they are buttons.
    pub fn touches(&self) -> Vec<(String, String, String)> { self.slots.values().filter(|s| s.awake).flat_map(|s| s.manifest.key.iter().filter(|k| self.has(&k.with)).map(|k| (s.me.id.to_string(), k.id.clone(), k.called(|f| self.facts.contains_key(f)).to_string()))).collect() }
    /// Whether there is a use for a key, a setting or a panel that goes `with` this fact.
    pub fn has(&self, with: &Option<String>) -> bool { with.as_ref().is_none_or(|f| self.facts.contains_key(f)) }
    /// What the player presses for which key of which plugin, of those that are awake: the others leave it to the game.
    pub fn keys(&self) -> Vec<(keys::Press, String, String)> {
        self.slots.values().filter(|s| s.awake).flat_map(|s| s.manifest.key.iter().filter(|k| self.has(&k.with)).filter_map(|k| Some((keys::read(&self.press(&s.me.id, &k.id)?).ok()?, s.me.id.to_string(), k.id.clone())))).collect()
    }
    /// The same for the keys of the host itself, by id.
    pub fn host_keys(&self) -> Vec<(keys::Press, String)> { OWN.iter().filter(|k| k.0 != "note" || self.logs()).filter_map(|k| Some((keys::read(&self.press("", k.0)?).ok()?, k.0.to_string()))).collect() }
    /// The same on a controller: the buttons of each press.
    pub fn pad(&self) -> Vec<(u16, String, String)> {
        self.keys().into_iter().map(|k| (k.1, k.2)).chain(self.host_keys().into_iter().map(|k| (String::new(), k.1))).map(|(p, k)| (self.keys.buttons(&p, &k), p, k)).filter(|k| k.0 != 0).collect()
    }
    pub fn held_by_others(&self, plugin: &str, id: &str) -> bool { self.keys_taken.contains(&(plugin.to_string(), id.to_string())) }
    /// Which of them another program holds.
    pub fn taken(&mut self, keys: BTreeSet<(String, String)>) {
        if keys == self.keys_taken { return; }
        for (p, k) in keys.difference(&self.keys_taken).cloned().collect::<Vec<_>>() { self.report(&p, &format!("key \"{k}\": another program holds it")); }
        self.keys_taken = keys;
        self.drawn += 1;
    }
    fn runs(&mut self, plugin: &str) -> Result<&mut Slot, String> {
        self.slots.get_mut(plugin).filter(|s| s.stage == Stage::Runs).ok_or(format!("\"{plugin}\" does not run"))
    }

    // ---- facts

    pub fn publish(&mut self, by: &str, name: &str, payload: Option<String>, keep: bool) -> Result<(), String> {
        if let Some(g) = self.giver(name) && g != by { return Err(format!("\"{name}\" is given by \"{g}\"")); }
        if self.options.who == For::Developer && let Some(p) = &payload { words::fact(name, p)?; }
        if name == "collected@1" { self.brought(payload.as_deref()); }
        if name == "led@1" { self.led_over(payload.as_deref()); self.track_led(payload.as_deref()); }
        if name == "position@1" && payload.is_none() { self.track_gone(); }
        if let Some(v) = payload.as_ref().and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok()) {
            // A place that is only carried on is good enough to lead him, not to lead others by.
            let sure = name != "position@1" || v["off"].is_null();
            if name == "position@1" { if sure { self.track_position(&v); } else { self.track_gone(); } self.gap_at(Some(&v), !sure); }
            if name == "doing@1" { self.track_doing(Some(&v)); }
            if name == "got@1" { self.track_got(Some(&v)); }
            if name == "taken@1" { self.told_finds(&v); }
            if name == "collected@1" { self.track_collected(&v); }
            if sure && self.going.is_some() && ["position@1", "collected@1"].contains(&name) { self.walked(name, &v); }
        }
        let payload = if name == "places@1" { self.ground = payload.clone().map(|p| (by.to_string(), p)); self.lay_at = None; payload.map(|p| self.laid(by, p)) } else { payload };
        if name == "places@1" { self.track_places(payload.as_deref(), by); }
        self.serial += 1;
        let bytes = payload.as_ref().filter(|_| keep).map(|p| serde_json::to_vec(&(by, self.now, p))).transpose().map_err(|e| e.to_string())?;
        self.kept.set(name, bytes.as_deref())?;
        if self.kept.changed() { self.unwritten.get_or_insert(self.now); }
        if name == "position@1" && let Some(p) = payload.as_ref().and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok()) {
            self.player = (|| Some((p["chart"].as_str()?.to_string(), p["x"].as_f64()?, p["y"].as_f64()?)))();
            // Paths begin there.
            if self.slots.values().any(|s| s.marks.values().any(|m| m.path)) { self.drawn += 1; }
        }
        if payload.is_some() || name == "led@1" { self.note_fact(name, payload.as_deref()); }
        match payload {
            // Files may lie with whoever publishes it from now on.
            Some(payload) => {
                let (new, names) = (!self.facts.contains_key(name), self.renames(name));
                if self.facts.insert(name.into(), Fact { payload, at: self.now, by: by.into(), keep, serial: self.serial }).is_none_or(|f| f.by != by) { self.look_anew(); }
                if new && names { self.drawn += 1; }
            }
            None => self.lose(vec![name.into()]),
        }
        self.told_fact(name);
        if name == "position@1" { self.near_mark(); }
        self.begin();
        self.follow_facts();
        self.spread();
        if name == "places@1" { self.reach(name); }
        Ok(())
    }
    /// Screens that are open while a fact is there.
    fn follow_facts(&mut self) {
        let all: Vec<(String, bool)> = self.screens.iter().filter_map(|d| Some((d.name.clone(), self.facts.contains_key(d.fact.as_ref()?)))).filter(|s| !self.fixed.contains(&s.0)).collect();
        for (name, open) in all { self.change(&name, open); }
    }

    // ---- time

    /// Fires what has come due by `now`.
    pub fn advance(&mut self, now: u64) {
        self.now = self.now.max(now);
        let now = self.now;
        let mut due: Vec<(u64, String, String)> = vec![];
        for s in self.slots.values() { for (id, t) in &s.timers { if let Timer::At(at) = t { if *at <= now { due.push((*at, s.me.id.to_string(), id.clone())); } } } }
        due.sort();
        for (_, plugin, id) in due { if let Some(s) = self.slots.get_mut(&plugin) { s.timers.remove(&id); s.tell(news("timer", &id, "")); } }
        if self.sign.take_if(|t| t.0 <= now).is_some() { self.drawn += 1; }
        self.leave_mark();
        if self.lay_at.is_some_and(|t| t <= now) { self.lay_again(); }
        if self.again.take_if(|t| *t <= now).is_some() { self.ask_again(None); self.find_pictures(false); }
        self.give_loading();
    }
    /// When something is due next that is known now.
    pub fn due(&self) -> Option<u64> {
        let timers = self.slots.values().flat_map(|s| s.timers.values()).filter_map(|t| match t { Timer::At(at) => Some(*at), Timer::Left(_) => None });
        let every = self.options.every_ms as u64;
        let looks = self.slots.values().filter(|s| s.awake).flat_map(|s| s.watches.values()).map(|w| w.next);
        let looks = looks.chain(self.looks_for_screens().then_some(self.screens_next)).min().filter(|_| self.game == Game::Front);
        let free = self.looked_on.map_or(0, |t| t + 1);
        let falls = self.falls.values().filter_map(|f| f.again);
        let held = self.slots.values().filter(|_| self.live).filter_map(|s| s.free()).filter(|t| *t > self.now);
        timers.chain(falls).chain(held).chain(looks.map(|t| t.max(free) * every)).chain(self.unwritten.map(|t| t + WRITE_MS)).chain(self.again).chain(self.lay_at).chain(self.sign.as_ref().map(|s| s.0)).chain(self.mark_due()).chain(self.moment.map(|_| self.now + every)).chain(self.photo.as_ref().map(|_| self.now + every)).min()
    }
    /// What is to be written to the disk by now; everything if `all`. The record comes first: a plugin's store may say that something is in it.
    pub fn writes(&mut self, all: bool) -> Vec<Page> {
        for t in std::mem::take(&mut self.maps.stored) { self.note("", || t); }
        if !all && self.unwritten.is_none_or(|t| self.now < t + WRITE_MS) { return vec![]; }
        self.unwritten = None;
        let walk = self.walk_page(all);
        let state = &self.options.state;
        let set: Vec<Page> = self.slots.iter_mut().filter_map(|(id, s)| std::mem::take(&mut s.unset).then(|| settings_page(state, id, &s.settings)).flatten()).collect();
        self.records.take().chain(std::mem::take(&mut self.strays)).chain(set).chain(self.slots.values_mut().filter_map(|s| s.store.take())).chain(self.kept.take()).chain(self.places.take()).chain(walk).collect()
    }
    /// What a plugin that ends has kept must not wait. It is not written before the record either.
    fn write(&mut self, id: &str) { if let Err(e) = self.write_now(id) { self.report(id, &e); } }
    /// What could not be written is tried again.
    pub fn write_now(&mut self, id: &str) -> Result<(), String> {
        let Some(s) = self.slots.get_mut(id) else { return Ok(()) };
        self.strays.extend(s.store.take());
        if std::mem::take(&mut s.unset) { self.strays.extend(settings_page(&self.options.state, id, &s.settings)); }
        let r = self.write_strays();
        if r.is_err() { self.note_unwritten(); }
        r
    }
    /// To the disk, and into the log how long it took.
    fn to_disk(&self, p: &Page) -> Result<(), String> {
        let begun = std::time::Instant::now();
        p.write()?;
        self.note("", || p.said(begun.elapsed().as_secs_f64() * 1000.0));
        Ok(())
    }
    fn write_strays(&mut self) -> Result<(), String> {
        let first: Vec<Page> = self.records.take().collect();
        if let Some(e) = first.iter().find_map(|p| self.to_disk(p).err()) {
            for p in &first { self.records.again(p); }
            return Err(e);
        }
        while let Some(p) = self.strays.first() { self.to_disk(p)?; self.strays.remove(0); }
        Ok(())
    }
    /// This could not be written: once more, in a while.
    pub fn write_again(&mut self, p: Page) {
        let mut known = self.records.has(&p) || self.kept.has(&p) || self.places.has(&p) || self.is_walk(&p);
        for (id, s) in &mut self.slots {
            if s.store.has(&p) { s.store.again(&p); known = true; }
            if p.is(&self.options.state.join(id).join("settings.json")) { s.unset = true; known = true; }
        }
        self.kept.again(&p);
        self.places.again(&p);
        self.records.again(&p);
        if !known { self.strays.push(p); }
        self.note_unwritten();
    }
    /// Whether something still waits to be written.
    pub fn owes(&self) -> bool { self.unwritten.is_some() }
    /// Another account plays, or the player has changed the record in the window: whoever uses it reads it again.
    pub fn record_changed(&mut self) { self.tell_of_record("new"); }
    fn tell_of_record(&mut self, what: &str) {
        let nobodys = std::mem::take(&mut self.records.nobodys);
        if nobodys > 0 { self.note("", || format!("{nobodys} marks were made while nobody was read, and are nobody's")); }
        self.note("", || self.records.stands());
        self.told_record();
        self.note_unwritten();
        self.tell_healed();
        for s in self.slots.values_mut().filter(|s| s.stage == Stage::Runs) { s.tell(news("record", "", what)); }
    }
    /// Another may play from now on. What is nobody's by that is no longer shown as his.
    fn unsure(&mut self) { if self.records.unsure() { self.record_changed(); } }
    /// The game shows who plays; nothing: that another may from now on.
    pub fn plays(&mut self, who: &str) {
        if who.is_empty() { return self.unsure(); }
        match self.records.seen(self.now, who) {
            Ok(Turn::Other) => { self.note("", || "account changed".into()); self.record_changed(); }
            // The same account, but known by another folder too.
            Ok(Turn::More) => { self.note("", || "two records are one".into()); self.record_changed(); }
            Ok(Turn::Sure) => self.tell_of_record("sure"),
            Ok(Turn::Nothing) => {}
            Err(e) => self.report("", &e),
        }
    }
    /// What the player does with the records of several accounts.
    pub fn account(&mut self, v: &serde_json::Value) -> Result<(), String> {
        let (t, now) = (|k: &str| v[k].as_str().unwrap_or_default(), self.now);
        match t("what") {
            "name" => self.records.name(t("id"), t("name"), now)?,
            "give" => self.records.hand_over(t("id"), t("to"), now)?,
            "back" => self.records.take_back(now)?,
            other => return Err(format!("unknown order \"{other}\" for an account")),
        }
        self.record_changed();
        Ok(())
    }
    pub fn note_unwritten(&mut self) { self.unwritten.get_or_insert(self.now); }

    // ---- looks

    /// The looks that are due on this tick of the clock.
    pub fn wants(&mut self) -> Vec<Want> {
        let mut all = vec![];
        if self.game != Game::Front { return all; }
        let tick = self.now / self.options.every_ms as u64;
        if self.looked_on == Some(tick) { return all; }
        for s in self.slots.values().filter(|s| s.awake) {
            for (id, w) in &s.watches {
                if w.next <= tick { all.push(Want { at: self.place(&w.area), of: Of::Watch { me: s.me.clone(), id: id.clone(), serial: w.serial } }); }
            }
        }
        if self.screens_next <= tick && self.looks_for_screens() {
            self.screens_next = beat(tick, ticks(SCREENS_MS, self.options.every_ms));
            for d in &self.screens { for (i, l) in d.looks.iter().enumerate() { all.push(Want { at: self.place(&l.area), of: Of::Screen { of: d.serial, look: i } }); } }
            if self.reach > 0.0 && self.aside_next <= self.now && !self.screens.iter().any(|d| !d.looks.is_empty() && self.open.contains(&d.name)) {
                self.aside_next = self.now + ASIDE_MS;
                for d in &self.screens { for (i, l) in d.looks.iter().enumerate() {
                    let (a, b) = (picture::place(&l.area, self.size), picture::place(&picture::inward(&l.area, self.reach), self.size));
                    let x = a.x.min(b.x);
                    all.push(Want { at: Rect { x, w: (a.right().max(b.right()) - x) as u32, ..a }, of: Of::Aside { of: d.serial, look: i } });
                } }
            }
        }
        // Only when the picture is taken anyway: every time costs the game something.
        if !all.is_empty() && !self.whole && let Some((me, _, next)) = &self.visits && *next <= self.now
            && self.slots.get(&*me.id).is_some_and(|s| s.me == *me && s.awake) && self.open.iter().any(|o| o.ends_with(":walking")) {
            all.push(Want { at: route::middle(self.size), of: Of::Scene });
        }
        if !all.is_empty() { self.looked_on = Some(tick); }
        all
    }
    /// How far aside all looks of a screen match, and match best.
    fn aside(&self, all: &[(Want, Option<Taken>)]) -> Option<f32> {
        let unit = picture::unit(self.size);
        let mut best: Option<(f32, f32)> = None;
        for d in &self.screens {
            let strips: Vec<(&Look, &Shot)> = all.iter().filter_map(|(w, t)| match w.of { Of::Aside { of, look } if of == d.serial => Some((d.looks.get(look)?, &t.as_ref()?.shot)), _ => None }).collect();
            if strips.is_empty() || strips.len() < d.looks.len() { continue; }
            for by in (0..=(self.reach * unit) as u32).map(|px| px as f32 / unit) {
                let worst = strips.iter().try_fold(1f32, |worst, (l, s)| {
                    let at = picture::place(&picture::inward(&l.area, by), self.size);
                    let score = picture::alike(&Shot { of: s.of.clone(), at }.read(Cut { x: 0, y: 0, w: at.w, h: at.h }, (CELLS, CELLS), crate::contract::Format::Gray8), &l.cells);
                    (score >= l.score).then_some(worst.min(score))
                });
                if let Some(s) = worst && best.is_none_or(|b| s > b.0) { best = Some((s, by)); }
            }
        }
        best.map(|b| b.1)
    }
    /// So far the game's interface keeps away from the sides.
    pub fn keep_aside(&mut self, by: f32) {
        if by == self.inset { return; }
        self.note("", || format!("the game's interface keeps {:.0} pixels away from the sides", by * picture::unit(self.size)));
        (self.inset, self.screens_next) = (by, 0);
    }
    fn looks_for_screens(&self) -> bool { self.screens.iter().any(|d| !d.looks.is_empty()) }
    /// Judges the pictures taken for `wants`. None: that part is not in the picture.
    pub fn looked(&mut self, all: Vec<(Want, Option<Taken>)>) {
        let (now, every) = (self.now, self.options.every_ms);
        // What was taken now lies where it was thought to be before.
        if let Some(by) = self.aside(&all) { self.keep_aside(by); }
        // Of each description of a screen: whether all its looks match, and the score of the worst.
        let mut whole: BTreeMap<u64, Vec<(usize, f32)>> = BTreeMap::new();
        for (want, taken) in &all {
            let Of::Screen { of, look } = want.of else { continue };
            let Some(l) = self.screens.iter().find(|d| d.serial == of).and_then(|d| d.looks.get(look)) else { continue };
            whole.entry(of).or_default().push((look, taken.as_ref().map_or(0.0, |t| picture::alike(&t.gray, &l.cells))));
        }
        let mut screens: BTreeMap<String, bool> = BTreeMap::new();
        for d in &mut self.screens {
            let Some(scores) = whole.get(&d.serial) else { continue };
            let (open, worst) = (scores.iter().all(|(i, s)| *s >= d.looks[*i].score), scores.iter().fold(1f32, |a, s| a.min(s.1)));
            let s = &mut d.seen;
            if open { s.low = s.low.min(worst); if !s.open { s.times += 1; } for (i, n) in scores { let l = &mut d.looks[*i]; l.low = l.low.min(*n); } } else { s.high = s.high.max(worst); }
            s.open = open;
            *screens.entry(d.name.clone()).or_default() |= open;
        }
        // All of them at once, and before the watches: what they show belongs to the new screen.
        let mut other = false;
        for (name, open) in screens { other |= !self.fixed.contains(&name) && self.change(&name, open); }
        if other { self.spread(); }
        for (want, taken) in all {
            if let (Of::Scene, Some(t), Some(v)) = (&want.of, &taken, &mut self.visits) { v.2 = now + SCENE_MS; if let Some(s) = self.unnamed(t.shot.clone()) { self.journal.scene(now, s); } }
            let Of::Watch { me, id, serial } = want.of else { continue };
            let Some(s) = self.slots.get_mut(&*me.id).filter(|s| s.me == me && s.awake) else { continue };
            let Some(w) = s.watches.get_mut(&id).filter(|w| w.serial == serial) else { continue };
            w.next = beat(now / every as u64, ticks(w.every_ms, every));
            let Some(Taken { shot, gray }) = taken else { self.report(&me.id, &format!("watch {id}: its area is outside the picture")); continue };
            let new = |old: &Option<Arc<[u8]>>| old.as_ref().is_none_or(|o| picture::differs(o, &gray) > w.min);
            if new(&w.last) { w.rests_since = now; }
            let tell = new(&w.reported) && now - w.rests_since >= w.still_ms as u64;
            if tell { w.reported = Some(gray.clone()); }
            w.last = Some(gray);
            if tell { s.tell(News { seen: Some(shot), ..news("changed", &id, "") }); }
        }
    }
    pub fn screens(&self) -> impl Iterator<Item = (&str, Seen)> { self.screens.iter().map(|d| (d.name.as_str(), d.seen)) }
    /// For authors: of each description with more than one look, how low each of them fell while the screen was open.
    pub fn looks(&self) -> Vec<String> { self.screens.iter().map(|d| if d.looks.len() < 2 || d.seen.times == 0 { String::new() } else { d.looks.iter().map(|l| format!("{} {:.2}", l.file, l.low)).collect::<Vec<_>>().join(", ") }).collect() }

    /// For authors: names that nothing here answers to.
    pub fn slips(&self) -> Vec<String> {
        let known: BTreeSet<&str> = self.screens.iter().map(|d| d.name.as_str()).chain(self.known.iter().map(|o| o.as_str())).collect();
        let mut all = vec![];
        for s in self.slots.values() {
            for w in s.manifest.awake_on.iter().flatten().filter(|w| !known.iter().any(|k| manifest::matches(w, k))) { all.push(format!("{}: awake-on: {}", s.me.id, words::unknown("screen", w, &known.iter().copied().collect::<Vec<_>>()))); }
            for m in s.marks.values().filter(|m| !self.shown.contains(&m.chart)) { all.push(format!("{}: marks on the chart \"{}\": no view has shown it", s.me.id, m.chart)); }
        }
        all
    }

    // ---- searches

    /// The next search for a thread that has nothing to do; near ones first, because a player who walks waits for them.
    pub fn job(&mut self) -> Option<Job> {
        let Hub { jobs, slots, .. } = self;
        jobs.retain(|j| slots.get(&*j.me.id).is_some_and(|s| s.me == j.me && s.awaits(&j.asked)));
        let at = jobs.iter().position(|j| j.near).unwrap_or(0);
        jobs.remove(at)
    }
    /// The host has worked for a plugin.
    pub fn worked(&mut self, me: &Me, at: &'static str, ms: f64) {
        if let Some(s) = self.slot(me) { let w = s.stats.work.entry(at).or_default(); *w = (w.0 + 1, w.1 + ms, w.2.max(ms)); }
    }
    pub fn found(&mut self, me: &Me, id: &str, asked: Asked, answer: Result<Vec<Place>, String>) {
        let Some(s) = self.slots.get_mut(&*me.id).filter(|s| s.me == *me && s.awaits(&asked)) else { return };
        s.answers.retain(|a| a.0 != id);
        if s.answers.len() == ANSWERS { s.answers.pop_front(); }
        s.answers.push_back((id.into(), answer));
        if s.awake { s.tell(News { asked: Some(asked), ..news("found", id, "") }); }
    }

    // ---- files

    /// A plugin asks for a file. If it is not there yet, a `file` event tells how that ended, and "here" also comes after "failed", once a later try gets it.
    pub fn ask_file(&mut self, plugin: &str, name: &str) -> Result<Where, Miss> {
        let r = self.file(plugin, name);
        if let Err(Miss::Coming(_, first) | Miss::Failed(_, first)) = &r { self.awaited.insert((plugin.into(), name.into()), (first.clone(), false)); }
        r
    }
    /// Whether the player lets this plugin fetch from its sources. If no longer: what is being fetched right now still comes.
    pub fn let_fetch(&mut self, plugin: &str, on: bool) {
        if on { self.options.agreed.insert(plugin.into()); } else {
            self.options.agreed.remove(plugin);
            let own = self.options.state.join(plugin).join("data");
            let fetching = &mut self.fetching;
            self.fetches.retain(|f| { let stays = !f.to.starts_with(&own); if !stays { fetching.remove(&f.to); } stays });
            self.unwish(&own);
        }
        self.ask_again(None);
        self.find_pictures(false);
    }
    /// What the player wanted of the files below this folder is not fetched any more.
    fn unwish(&mut self, below: &Path) {
        let fetching = &mut self.fetching;
        self.later.retain(|to, _| { let stays = !to.starts_with(below); if !stays { fetching.remove(to); } stays });
        self.wished.retain(|to, _| !to.starts_with(below));
    }
    /// Files may lie elsewhere now.
    fn look_anew(&mut self) {
        self.ask_again(None);
        self.find_pictures(true);
    }
    /// Whether one of the facts this plugin needs is missing just now, and with it the files of its publisher.
    fn silent(&self, plugin: &str) -> bool { self.slots.get(plugin).is_some_and(|s| s.manifest.needs.iter().any(|n| !self.facts.contains_key(n) && self.giver(n).is_some())) }
    /// What a plugin cannot do without: how many files there are, how many of them are missing, and why they do not come.
    pub fn whole(&self, plugin: &str) -> (usize, usize, Option<String>) {
        let Some(s) = self.slots.get(plugin) else { return (0, 0, None) };
        let own = s.lacks.then(|| s.files.whole(None));
        let (all, missing) = own.as_ref().unwrap_or(&s.made);
        (*all, missing.len(), missing.iter().filter(|m| m.2 != Lack::Later).find_map(|m| self.said(&m.1, s.came)))
    }
    /// `came`: when anything of the plugin's files came last.
    fn said(&self, to: &PathBuf, came: u64) -> Option<String> {
        let failed = self.failed.get(to).filter(|f| match &*f.why {
            // The first time it is fetched again at once, and nobody has to know.
            SPOILT => f.times > UNSAID,
            _ => f.times > UNSAID || f.refused() || f.at >= came && self.now >= f.since.max(came) + NOTHING_MS,
        });
        let silent = || self.coming.get(to).and_then(|c| c.since).filter(|at| self.now >= came.max(*at) + SILENT_MS).map(|_| "the servers say nothing".to_string());
        failed.map(|f| f.why.clone()).or_else(silent)
    }
    /// How many bytes of a plugin's data are here, with what has come of the files on their way: it never goes back.
    pub fn got(&self, plugin: &str) -> u64 { crate::files::weight(self.options.state.join(plugin).join("data"), &self.coming_of(plugin)) }
    /// About how many bytes the game's map takes until the guide can begin, where somebody has measured that.
    pub fn map_weighs(&mut self, bytes: Option<u64>) { self.map_bytes = bytes.filter(|b| *b > 0); }
    /// What has come of the plugin's files that are not there yet.
    pub fn coming_of(&self, plugin: &str) -> BTreeMap<PathBuf, u64> {
        let own = self.options.state.join(plugin);
        self.coming.iter().filter(|(to, c)| c.bytes > 0 && to.starts_with(&own)).map(|(to, c)| (to.clone(), c.bytes)).collect()
    }
    /// So much of a file is there now.
    pub fn comes(&mut self, to: &Path, bytes: u64) {
        let Some(c) = self.coming.get_mut(to) else { return };
        // Never less than before, also when another server begins with it anew.
        c.bytes = c.bytes.max(bytes);
        self.heard_from(to);
    }
    fn heard_from(&mut self, to: &Path) {
        let id = to.strip_prefix(&self.options.state).ok().and_then(|p| p.iter().next()).and_then(|id| id.to_str());
        if let Some(s) = id.and_then(|id| self.slots.get_mut(id)) { s.came = self.now; }
    }
    /// A plugin cannot read a file that has come: it goes away and is fetched again, soon the first time. A file that lies in the plugin's
    /// folder or that somebody has made here stays.
    pub fn spoilt(&mut self, plugin: &str, name: &str) {
        let name = crate::cut::of(name).map_or(name, |c| c.0);
        let Ok(Where::Disk(to)) = self.file(plugin, name) else { return };
        let Some(by) = self.slots.keys().find(|id| to.starts_with(self.options.state.join(id).join("data"))).cloned() else { return };
        self.report(plugin, &format!("{name} cannot be read and is fetched again"));
        if let Err(e) = std::fs::remove_file(&to) { return self.report(plugin, &format!("{name}: {e}")); }
        let times = self.spoilt.entry(to.clone()).or_default();
        *times += 1;
        let f = Failed { at: self.now, since: self.now, times: if *times == 1 { 1 } else { UNSAID + 1 }, why: SPOILT.into() };
        self.again = Some(self.again.map_or(f.next(), |a| a.min(f.next())));
        self.failed.insert(to.clone(), f);
        if let Some(s) = self.slots.get_mut(&by) { s.files.changed(); s.lacks = waits(&s.files, &self.failed); s.made = listed(&s.files, &s.store, &self.failed); }
        self.awaited.insert((plugin.into(), name.into()), (to, false));
        self.find_pictures(true);
    }
    /// For those who wait for this file, or for all.
    fn ask_again(&mut self, came: Option<&PathBuf>) {
        if came.is_none() {
            let whole: Vec<(String, String)> = self.slots.iter().filter(|(id, _)| self.options.agreed.contains(*id)).flat_map(|(id, s)| s.files.whole(None).1.into_iter().chain(s.made.1.iter().cloned()).map(move |(n, ..)| (id.clone(), n))).collect();
            for (id, name) in whole { let _ = self.file(&id, &name); }
        }
        let (again, others) = std::mem::take(&mut self.awaited).into_iter().partition(|(_, (first, _))| came.is_none_or(|c| c == first));
        self.awaited = others;
        for ((id, name), (before, told)) in BTreeMap::from(again) {
            let how = match self.file(&id, &name) {
                Ok(_) => "here",
                // Something else has to come first, or its next try is still to come.
                Err(Miss::Coming(_, first)) => { self.awaited.insert((id, name), (first, told)); continue }
                // It is tried again, so he goes on waiting, and hears only once that it failed.
                Err(Miss::Failed(_, first)) => { self.awaited.insert((id.clone(), name.clone()), (first, told || came.is_some())); if told || came.is_none() { continue } "failed" }
                Err(Miss::Nowhere(_)) if self.silent(&id) => { self.awaited.insert((id, name), (before, told)); continue }
                Err(_) => "failed",
            };
            if let Some(s) = self.slots.get_mut(&id).filter(|s| matches!(s.stage, Stage::Starts | Stage::Runs)) { s.tell(news("file", &name, how)); }
        }
    }
    /// If it is far away it is being fetched from now on.
    pub fn file(&mut self, plugin: &str, name: &str) -> Result<Where, Miss> {
        let Some((picture, part)) = crate::cut::of(name) else { return self.whole_file(plugin, name) };
        let of = self.whole_file(plugin, picture)?;
        if !picture.ends_with(".json") { return Ok(Where::Cut(Arc::new(crate::cut::part(of, part)))) }
        let b = of.read().map_err(Miss::Nowhere)?;
        crate::cut::cut(&b, part, |tile| self.whole_file(plugin, tile)).map(|c| Where::Cut(Arc::new(c)))
    }
    fn whole_file(&mut self, plugin: &str, name: &str) -> Result<Where, Miss> {
        if let Some(p) = self.maps.file(name) { return Ok(Where::Disk(p)); }
        let needs = self.slots.get(plugin).map(|s| s.manifest.needs.clone()).unwrap_or_default();
        let publishers = needs.iter().filter_map(|n| self.facts.get(n)).map(|f| f.by.clone());
        let (mut far, mut unknown) = (None, None);
        for id in std::iter::once(plugin.to_string()).chain(publishers) {
            let Some(s) = self.slots.get_mut(&id) else { continue };
            let store = &s.store;
            let found = s.files.find(name, |n| store.get(n).cloned());
            if let Found::Here(p) = found { return Ok(Where::Disk(p)); }
            if let Found::Far(f) = found { far = Some((id, f)); break; }
            if let Some(v) = s.store.get(name) { return Ok(Where::Bytes(v.as_slice().into())); }
            // A list that cannot be had, or not yet, does not hide what comes after it.
            if let Found::List(f) = found {
                let agreed = self.options.agreed.contains(&id);
                if agreed && self.failed.get(&f.to).is_none_or(|f| self.now >= f.next()) { far = Some((id, f)); break; }
                // One that will be tried again says more than one the player has yet to agree to.
                if unknown.as_ref().is_none_or(|(u, _)| agreed && !self.options.agreed.contains(u)) { unknown = Some((id, f)); }
            }
        }
        let far = far.or(unknown);
        let Some((id, far)) = far else { return Err(Miss::Nowhere(format!("no file \"{name}\" in the plugin's folder, its data sources, its store or with the facts there"))) };
        if !self.options.agreed.contains(&id) { return Err(Miss::Coming(format!("\"{name}\" has to be fetched, and the player has not agreed to that yet"), far.to)); }
        let coming = Err(Miss::Coming(format!("\"{name}\" is being fetched"), far.to.clone()));
        if self.fetching.contains(&far.to) {
            // Somebody waits for it now: it no longer comes after all the rest.
            if let Some(f) = self.later.remove(&far.to) { self.fetches.push_back(f); }
            return coming;
        }
        if let Some(f) = self.failed.get(&far.to).filter(|f| self.now < f.next()) {
            self.again = Some(self.again.map_or(f.next(), |a| a.min(f.next())));
            return Err(Miss::Failed(format!("\"{name}\" could not be fetched: {}", f.why), far.to));
        }
        self.fetching.insert(far.to.clone());
        self.fetches.push_back(far);
        coming
    }
    pub fn fetch(&mut self) -> Option<Far> {
        let far = self.fetches.pop_front().or_else(|| self.later.pop_first().map(|f| f.1))?;
        self.coming.entry(far.to.clone()).or_default().since = far.tells().then_some(self.now);
        Some(far)
    }
    pub fn to_fetch(&self) -> bool { !self.fetches.is_empty() || !self.later.is_empty() }
    pub fn fetched(&mut self, far: &Far, result: Result<(), String>) {
        self.fetching.remove(&far.to);
        match result {
            Ok(()) => { self.came += 1; self.failed.remove(&far.to); self.coming.remove(&far.to); self.heard_from(&far.to); for s in self.slots.values_mut() { s.files.came(&far.to); } }
            Err(why) => {
                self.report("", &why);
                if let Some(c) = self.coming.get_mut(&far.to) { c.since = None; }
                let (since, times) = self.failed.get(&far.to).map_or((self.now, 0), |f| (f.since, f.times));
                let f = Failed { at: self.now, since, times: times + 1, why };
                self.again = Some(self.again.map_or(f.next(), |a| a.min(f.next())));
                self.failed.insert(far.to.clone(), f);
            }
        }
        // One that did not come is still missing, but one that can be spared was tried.
        let failed = self.failed.contains_key(&far.to);
        for s in self.slots.values_mut() {
            s.made.1.retain(|m| m.1 != far.to || failed && m.2 == Lack::Must);
            if s.lacks { s.lacks = waits(&s.files, &self.failed); }
        }
        // A list of which he wants all: now it is known what that is.
        if let Some((plugin, name)) = self.wished.remove(&far.to) && !failed { let _ = self.want_data(&plugin, &name, false); }
        self.begin();
        self.ask_again(Some(&far.to));
        self.find_pictures(false);
        self.give_loading();
    }

    // ---- what the player does with the data

    /// What he is told of a plugin's data, the sources of one name together, in the order of the manifest.
    pub fn data(&mut self, plugin: &str) -> Vec<Stock> {
        let Hub { slots, failed, fetching, bulk, .. } = self;
        let Some(s) = slots.get_mut(plugin) else { return vec![] };
        let store = &s.store;
        s.files.groups(|n| store.get(n).cloned()).iter().map(|g| {
            let of = |to: &&PathBuf| g.missing.contains_key(*to) || g.lists.contains(*to);
            let key = (plugin.to_string(), g.name.clone());
            // The last of it has come, or will not.
            if bulk.contains(&key) && !fetching.iter().any(|to| of(&to)) { bulk.remove(&key); }
            Stock { name: g.name.clone(), whole: g.whole, all: g.all, here: g.here, bytes: g.bytes, failed: failed.keys().filter(of).count(), busy: bulk.contains(&key) }
        }).collect()
    }
    /// He wants every file of these sources, or `again` those that did not come: how many are asked for now. They are fetched after all
    /// that somebody waits for; a list that nobody has yet comes first, and then what it names.
    pub fn want_data(&mut self, plugin: &str, name: &str, again: bool) -> Result<usize, String> {
        if !self.options.agreed.contains(plugin) { return Err(format!("the player has not agreed to what \"{plugin}\" fetches")); }
        let s = self.slots.get_mut(plugin).ok_or_else(|| format!("no plugin \"{plugin}\""))?;
        let store = &s.store;
        let (files, lists) = s.files.lacking(name, |n| store.get(n).cloned())?;
        let mut asked = 0;
        for far in lists {
            if !again { self.wished.insert(far.to.clone(), (plugin.into(), name.into())); }
            if again && !self.failed.contains_key(&far.to) { continue }
            self.failed.remove(&far.to);
            if self.fetching.insert(far.to.clone()) { self.fetches.push_back(far); asked += 1; }
        }
        for far in files {
            if again && !self.failed.contains_key(&far.to) { continue }
            self.failed.remove(&far.to);
            if self.fetching.insert(far.to.clone()) { self.later.insert(far.to.clone(), far); asked += 1; }
        }
        if asked > 0 { self.bulk.insert((plugin.into(), name.into())); }
        self.note(plugin, || format!("data {name}: {asked} files asked for{}", if again { " again" } else { "" }));
        Ok(asked)
    }
    /// He no longer wants all of them. What is on its way still comes, and what a plugin asks for.
    pub fn stop_data(&mut self, plugin: &str, name: &str) {
        let Hub { slots, later, wished, fetching, bulk, .. } = self;
        bulk.remove(&(plugin.to_string(), name.to_string()));
        let Some(s) = slots.get_mut(plugin) else { return };
        let store = &s.store;
        let Some(g) = s.files.groups(|n| store.get(n).cloned()).iter().find(|g| g.name == name) else { return };
        let before = later.len();
        later.retain(|to, _| { let stays = !g.missing.contains_key(to); if !stays { fetching.remove(to); } stays });
        wished.retain(|to, _| !g.lists.contains(to));
        let left = before - later.len();
        self.note(plugin, || format!("data {name}: {left} files no longer asked for"));
    }
    /// He takes away what has come of these sources: how many files and bytes that were. What somebody shows or waits for is fetched
    /// again at once, and who shows it hears how that ends.
    pub fn drop_data(&mut self, plugin: &str, name: &str) -> Result<(usize, u64), String> {
        let s = self.slots.get_mut(plugin).ok_or_else(|| format!("no plugin \"{plugin}\""))?;
        let (files, bytes, dirs) = s.files.drop_group(name)?;
        self.bulk.remove(&(plugin.to_string(), name.to_string()));
        let of = |to: &Path| dirs.iter().any(|d| to.starts_with(d));
        // What was on its way when he said so still comes; nothing else of it is wanted any more.
        let mut out: Vec<PathBuf> = self.later.extract_if(.., |to, _| of(to)).map(|f| f.0).collect();
        self.fetches.retain(|f| { let stays = !of(&f.to); if !stays { out.push(f.to.clone()); } stays });
        for to in out { self.fetching.remove(&to); }
        self.wished.retain(|to, _| !of(to));
        self.failed.retain(|to, _| !of(to));
        self.spoilt.retain(|to, _| !of(to));
        let fetching = &self.fetching;
        self.coming.retain(|to, _| !of(to) || fetching.contains(to));
        let shown: Vec<_> = self.pictures.iter().filter_map(|(k, p)| match &p.1 { Where::Disk(to) if of(to) => Some((k.clone(), to.clone())), _ => None }).collect();
        for (key, to) in shown { self.awaited.entry(key).or_insert((to, false)); }
        self.note(plugin, || format!("data {name} taken away: {files} files, {bytes} bytes"));
        self.look_anew();
        Ok((files, bytes))
    }
    /// Looks for the pictures on the overlay, all of them or those that were not there so far, and fetches them if need be.
    fn find_pictures(&mut self, all: bool) {
        let shown: BTreeSet<(String, String)> = self.slots.values().flat_map(|s| s.images().map(|i| (s.me.id.to_string(), i.to_string()))).filter(|k| all || !self.pictures.contains_key(k)).collect();
        for key in shown { if let Err(e) = self.find_picture(&key) { self.report(&key.0, &e); } }
    }
    /// The error: nobody has a file of this name.
    fn find_picture(&mut self, key: &(String, String)) -> Result<(), String> {
        match self.file(&key.0, &key.1) {
            Ok(at) => if self.pictures.get(key).is_none_or(|p| p.1 != at) {
                self.serial += 1;
                self.drawn += 1;
                Arc::make_mut(&mut self.pictures).insert(key.clone(), (self.serial, at));
            },
            // Whoever may have it says nothing just now, as while a menu is open: what was found before stays.
            Err(_) if self.silent(&key.0) => {}
            Err(e) => {
                if self.pictures.contains_key(key) { self.drawn += 1; Arc::make_mut(&mut self.pictures).remove(key); }
                match e {
                    Miss::Nowhere(e) => return Err(e),
                    // The player looks at the place where it is missing: before all that is fetched for later.
                    Miss::Coming(_, to) => if let Some(f) = self.fetches.iter().position(|f| f.to == to).and_then(|i| self.fetches.remove(i)) { self.fetches.push_front(f); },
                    Miss::Failed(..) => {}
                }
            }
        }
        Ok(())
    }
    /// A plugin has made this file, made it anew or taken it away.
    pub fn made(&mut self, by: &str, name: &str) {
        if let Some(s) = self.slots.get_mut(by) {
            s.files.made(name);
            let store = &s.store;
            let list = |n: &str| (n == name).then(|| store.get(n).cloned()).flatten();
            let (all, missing) = s.files.whole(Some(&list));
            if all > 0 {
                s.files.sweep(list);
                s.made = listed(&s.files, store, &self.failed);
                // All that is on it, as nothing works without it.
                if self.options.agreed.contains(by) { for (n, ..) in missing { let _ = self.file(by, &n); } }
            }
        }
        let shown: Vec<_> = self.slots.values().filter(|s| s.images().any(|i| i == name)).map(|s| (s.me.id.to_string(), name.to_string())).collect();
        for key in shown { let _ = self.find_picture(&key); }
    }
    /// A plugin shows these in one more drawing, and those no longer in the one that was there.
    fn use_pictures(&mut self, plugin: &str, what: &str, new: BTreeSet<&str>, old: BTreeSet<&str>) {
        for i in &new {
            let key = (plugin.to_string(), i.to_string());
            if !self.pictures.contains_key(&key) && let Err(e) = self.find_picture(&key) { self.report(plugin, &format!("{what}: {e}")); }
        }
        let Some(s) = self.slots.get(plugin) else { return };
        let gone: Vec<_> = old.difference(&new).filter(|o| !s.images().any(|i| i == **o)).map(|o| (plugin.to_string(), o.to_string())).filter(|k| self.pictures.contains_key(k)).collect();
        for k in gone { Arc::make_mut(&mut self.pictures).remove(&k); }
    }

    // ---- drawings

    pub fn show(&mut self, plugin: &str, panel: Arc<Panel>) {
        let Some(s) = self.slots.get_mut(plugin) else { return };
        if s.panels.get(&panel.id) == Some(&panel) { return; }
        let old = s.panels.insert(panel.id.clone(), panel.clone());
        self.drawn += 1;
        self.frames(plugin, &panel);
        self.use_pictures(plugin, &format!("panel {}", panel.id), panel.images().collect(), old.iter().flat_map(|o| o.images()).collect());
    }
    pub fn scene(&self) -> Scene { self.scene_as(true) }
    /// `said`: with what players say in the panels that have a place for it; else those are as their plugins made them.
    pub fn scene_as(&self, said: bool) -> Scene {
        let skin = self.slots.values().find_map(|s| s.skin.clone()).unwrap_or_else(|| self.plain.clone());
        let mut all = Scene { serial: self.drawn, player: self.player.clone(), skin, panels: vec![], views: vec![], marks: vec![], own: self.own.clone(), pictures: self.pictures.clone(), arrange: false };
        for s in self.slots.values().filter(|s| s.awake) {
            let id = s.me.id.to_string();
            // A key that does nothing is not shown, nor the words after it.
            let dead = |p: &Piece| matches!(p, Piece::Key(k, _) if self.keys_taken.contains(&(id.clone(), k.clone())) || s.manifest.key.iter().any(|m| m.id == *k && !self.has(&m.with)));
            let now = |p: &Piece| match p { Piece::Key(k, _) => Piece::Key(k.clone(), self.called(&id, k).unwrap_or_default()), p => p.clone() };
            let left = |all: &[Piece]| all.iter().enumerate().filter(|(i, p)| !dead(p) && !(matches!(p, Piece::Text(..)) && *i > 0 && dead(&all[i - 1]))).map(|(_, p)| now(p)).collect();
            all.panels.extend(s.panels.values().map(|p| (id.clone(), if p.pieces.iter().any(|p| matches!(p, Piece::Key(..))) { Arc::new(Panel { pieces: left(&p.pieces), ..(**p).clone() }) } else { p.clone() })));
            all.views.extend(s.views.iter().map(|(k, v)| (id.clone(), k.clone(), v.clone())));
            all.marks.extend(s.marks.iter().map(|(k, m)| (id.clone(), k.clone(), m.clone())));
        }
        if said { all.panels = all.panels.into_iter().filter_map(|(id, p)| Some((id, self.spoken(&p, false)?))).collect(); }
        all.panels.extend(self.mark_panels());
        for (_, p) in &mut all.panels { *p = self.edged(p); }
        for (id, p) in all.panels.iter().filter(|p| p.1.movable) { all.own.entry((id.clone(), p.id.clone())).or_insert_with(|| self.first()); }
        // Only where nothing else tells that there is guidance.
        let trouble = || self.slots.keys().find_map(|id| self.trouble(id)).filter(|_| self.game == Game::Front && all.panels.is_empty() && all.views.is_empty() && all.marks.is_empty());
        if let Some(says) = self.sign.as_ref().map(|s| s.1.as_str()).or_else(trouble) {
            let at = Area { origin: crate::contract::Corner::Bottom, x: -0.2, y: -0.2, w: 0.4, h: 0.08 };
            all.panels.push((String::new(), Arc::new(Panel { id: "noted".into(), at, movable: false, pieces: vec![Piece::Text(says.into(), "text")] })));
        }
        if let Some((loose, pictures)) = self.arranged.as_ref().filter(|_| self.game != Game::Front) {
            all.arrange = true;
            for (id, p) in loose { if !all.panels.iter().any(|q| q.0 == *id && q.1.id == p.id) { all.panels.push((id.clone(), p.clone())); } }
            if !pictures.is_empty() { let mut found = (*all.pictures).clone(); for (k, v) in pictures { found.entry(k.clone()).or_insert_with(|| v.clone()); } all.pictures = Arc::new(found); }
        }
        all
    }

    // ---- what plugin.rs passes on for a plugin

    /// Whether one more of these is allowed. Each costs a little all the time; without a bound a slip in a loop would cost all there is.
    pub fn room(&self, me: &Me, what: &'static str, id: &str) -> Result<(), String> {
        let Some(s) = self.slots.get(&*me.id).filter(|s| s.me == *me) else { return Ok(()) };
        let (n, there, most) = match what {
            "watches" => (s.watches.len(), s.watches.contains_key(id), 64),
            "timers" => (s.timers.len(), s.timers.contains_key(id), 256),
            "views" => (s.views.len(), s.views.contains_key(id), 16),
            "lists of marks" => (s.marks.len(), s.marks.contains_key(id), 64),
            "panels" => (s.panels.len(), s.panels.contains_key(id), 64),
            _ => (self.jobs.iter().filter(|j| j.me == *me).count(), self.jobs.iter().any(|j| j.me == *me && j.id == id), 16),
        };
        if there || n < most { Ok(()) } else { Err(format!("more than {most} {what} at a time")) }
    }
    /// None: this life of the plugin is over.
    pub fn slot(&mut self, me: &Me) -> Option<&mut Slot> { self.slots.get_mut(&*me.id).filter(|s| s.me == *me && !matches!(s.stage, Stage::Stopped(_))) }
    pub fn watch(&mut self, me: &Me, id: &str, area: Area, every_ms: u32, min: f32, still_ms: u32) {
        self.serial += 1;
        let (serial, now, first) = (self.serial, self.now, self.now.div_ceil(self.options.every_ms as u64));
        let Some(s) = self.slot(me) else { return };
        s.forget("changed", id);
        s.watches.insert(id.into(), Watch { serial, area, every_ms, min, still_ms, next: first, reported: None, last: None, rests_since: now });
    }
    pub fn unwatch(&mut self, me: &Me, id: &str) { if let Some(s) = self.slot(me) { s.watches.remove(id); s.forget("changed", id); } }
    pub fn after(&mut self, me: &Me, id: &str, ms: u32) {
        let now = self.now;
        let Some(s) = self.slot(me) else { return };
        s.forget("timer", id);
        // At least 1, or a plugin that sets it again and again would stop time.
        let ms = ms.max(1) as u64;
        s.timers.insert(id.into(), if s.awake { Timer::At(now + ms) } else { Timer::Left(ms) });
    }
    pub fn cancel(&mut self, me: &Me, id: &str) { if let Some(s) = self.slot(me) { s.timers.remove(id); s.forget("timer", id); } }
    pub fn ask(&mut self, me: &Me, id: &str, name: &'static str, near: bool, work: Work) {
        let Some(asked) = self.slot(me).map(|s| s.asks()) else { return };
        let job = Job { me: me.clone(), id: id.into(), name, near, asked, work };
        // In the place of the one it replaces, or who asks again and again would never get its turn.
        match self.jobs.iter_mut().find(|j| j.me == *me && j.id == id) { Some(j) => *j = job, None => self.jobs.push_back(job) }
    }
    pub fn answer(&mut self, me: &Me, id: &str) -> Result<Vec<Place>, String> {
        self.slot(me).and_then(|s| s.answers.iter().find(|a| a.0 == id).map(|a| a.1.clone())).unwrap_or_else(|| Err(format!("no answer for \"{id}\" yet")))
    }
    pub fn hide(&mut self, me: &Me, id: &str) {
        let Some(s) = self.slot(me) else { return };
        let Some(old) = s.panels.remove(id) else { return };
        self.drawn += 1;
        self.use_pictures(&me.id, "", BTreeSet::new(), old.images().collect());
    }
    pub fn view(&mut self, me: &Me, id: &str, view: Option<View>) {
        if let Some(v) = view.as_ref().filter(|v| v.round) { self.gaps.metres(v.scale); }
        let Some(s) = self.slot(me) else { return };
        match view { Some(v) => { let chart = v.chart.clone(); s.views.insert(id.into(), v); self.shown.insert(chart); } None => if s.views.remove(id).is_none() { return; } }
        self.drawn += 1;
    }
    pub fn marks(&mut self, me: &Me, id: &str, marks: Marks) {
        let Some(s) = self.slot(me) else { return };
        if s.marks.get(id).map(|m| &**m) == Some(&marks) { return; }
        let new = Arc::new(marks);
        let empty = new.items.is_empty() && new.veil.is_none();
        let old = if empty { s.marks.remove(id) } else { s.marks.insert(id.into(), new.clone()) };
        if empty && old.is_none() { return; }
        self.drawn += 1;
        self.use_pictures(&me.id, &format!("marks {id}"), new.images().collect(), old.iter().flat_map(|o| o.images()).collect());
    }
}

/// Why a file is not there. Each says it in words for the author.
#[derive(Debug)]
#[derive(Clone)]
pub enum Miss {
    Nowhere(String),
    /// Being fetched, or as soon as the player agrees; and which file that is: the one asked for, or the list it stands on.
    Coming(String, PathBuf),
    /// Not long ago, so it is not tried again yet; and which file that is.
    Failed(String, PathBuf),
}
impl From<String> for Miss { fn from(why: String) -> Miss { Miss::Nowhere(why) } }
impl Miss { pub fn why(self) -> String { match self { Miss::Nowhere(w) | Miss::Coming(w, _) | Miss::Failed(w, _) => w } } }

/// How many ticks of the clock are at least this long.
fn ticks(ms: u32, every: u32) -> u64 { ms.max(1).div_ceil(every) as u64 }
/// The next of the moments that lie so many ticks apart, the same for whoever asks: what several plugins look at then is one picture.
fn beat(tick: u64, apart: u64) -> u64 { (tick + apart).div_ceil(apart) * apart }
