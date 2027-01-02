//! What the plugins of most games have in common: they find the player by laying the minimap upon the game's map, and tell what
//! is to be collected there. What differs is a `Game`: how its minimap looks, and how its map and places are read.
//!
//! The map comes in two sizes. The small one shows all of it and is there first: on it the player is looked for everywhere. Of the
//! large one only a window around him is fetched and kept.
mod pieces;
mod arrow;
mod big;
mod inside;
mod carry;
pub mod clues;
pub mod heights;
mod printed;
mod shape;
mod sight;
mod tint;
pub mod map;

pub use buoy;
use big::Spot;
pub use big::Open;
pub use clues::{Clue, Count, Found, Plays, See, Shown, Told};
pub use map::{Chart, Grid, Made, Tile};
pub use printed::{Line, Stroke};
pub use shape::Shape;
pub use tint::Tint;
pub use who::Who;
use buoy::{Area, Corner, Cut, Event, Point, Settings, atlas, capture, facts, json, log, overlay, store, timer, touch};

/// How the minimap looks. Lengths in pixels of a picture 1440 high; the game draws it alike in every size.
pub struct Look {
    /// Its middle, from this corner, and how large it is there, 1 as the lengths below say; several if the game's interface comes in more
    /// than one form, as for a controller or on a phone.
    pub corner: Corner, pub at: &'static [(f32, f32, f32)],
    /// How far it shows nothing but the map, and from where on, with the arrow and what surrounds it in the middle.
    pub outer: f32, pub inner: f32,
    /// Metres in a pixel; several if the game changes that.
    pub metres: &'static [f64],
    /// How many of these, the first ones, he is looked for with everywhere: looking with all of them takes longer. The others
    /// have their turn after that if the game says so: `Game::IN_TURN`.
    pub first: usize,
    /// Signs drawn on the map, which are not compared.
    pub sign: fn([i32; 3]) -> bool,
    /// How much of the ground they have to leave for a search everywhere, from 0 to 1. The host begins where what is compared is 16 cells
    /// wide: with less of it that is on a map twice as fine, and takes 16 times as long.
    pub left: f32,
    /// How bright a pixel is that is compared: `light`, unless what lies under the map shines through it.
    pub light: fn([i32; 3]) -> i32,
    /// Only thin bright lines are compared: by how much, times this, a pixel is brighter than those around it.
    pub lines: Option<i32>,
    /// Where brightness tells nothing he is followed by this, if the map's large pictures are WebP.
    pub tint: Option<Tint>,
    /// The colour of what the game lays over ground he has not uncovered, and how wide the sector of light is that shows where he looks,
    /// in degrees, from and to: neither is on the map, and where they leave enough of the ground they are not compared. The sea may have
    /// the colour of the cover, on the minimap and on the map: where that colour takes so much that too little is left, it is compared.
    pub veil: Option<fn([i32; 3]) -> bool>,
    pub sector: Option<(f32, f32)>,
    pub arrow: Arrow,
    pub open: Open,
}
/// What the player is on it: his arrow, and what the game draws in its place, as while he flies; how far from the middle that reaches.
/// `within`: the colour of what the game draws around it, if other screens have something in that place that looks like the arrow.
pub struct Arrow { pub shapes: &'static [Shape], pub reach: f32, pub within: Option<fn([i32; 3]) -> bool> }

pub fn light([r, g, b]: [i32; 3]) -> i32 { (r * 77 + g * 151 + b * 28) >> 8 }

pub type Lists = &'static [(&'static str, &'static str)];
pub trait Game: Default + 'static {
    const LOOK: Look;
    /// What players call the map that the places are from.
    const MAP: &'static str;
    /// The same as `at` for a phone, if it is another there, as in a game without a camera in its screen: how far it keeps away from that
    /// is found out by the arrow.
    const PHONE: &'static [(f32, f32, f32)] = &[];
    /// Where the minimap shows too little for the small map: how many pixels wide it is on the maps seen from afar, and from which score on and by how
    /// much of a lead a place counts then. So little is shown that much is alike: of 541 made minimaps, 162 of them on no map, a lead of 0.1 gave 11
    /// wrong places, 0.15 two, and 0.2 none.
    const AFAR: f64 = 12.5;
    const LEADS: (f32, f32) = (PROVEN, 0.2);
    /// The opened map shows something else than the minimap where the official one has nothing: that is left out there.
    const OPEN_GAPS: bool = false;
    /// How far the opened map has to be ahead of any other place to be taken for it, from a score of 0.65 on.
    const AHEAD: f32 = 0.1;
    /// When the first zooms found nothing everywhere, the others are tried, in turn: for a game that shows them for long. More zooms are
    /// more that looks alike: in 星穹铁道 three more pictures of 60 were placed right that way, and four wrong.
    const IN_TURN: bool = false;
    /// Once he is lost he is looked for around the last certain place on the large map first, as far as he can have come, as where the
    /// minimap is too narrow for the small one: for a game on whose small map a minimap is seldom found again.
    const BACK: bool = false;
    /// Where the game prints the player's place on the screen, if it does: in the metres of its charts.
    const PRINTED: Option<Line> = None;
    /// Where it prints the player's number, on a PC and on a phone: whose record holds.
    const WHO: &'static [Who] = &[];
    /// The lists of the pictures of the kinds, and how the addresses on each begin: its source.
    const ICONS: Lists;
    /// The same for the pictures of the small map, which the host fetches as a whole, and of the large one, fetched when needed.
    const SMALL: Lists = &[("small.txt", "")];
    const LARGE: Lists = &[("large.txt", "")];
    /// The same for the photos of the places, each fetched when it is needed, if there are any.
    const PHOTOS: Lists = &[];
    /// The lists of what `read` asks for besides, if it does: `Places::more`. Their sources are not `whole`.
    const MORE: Lists = &[];
    /// What the files of its data sources come to.
    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, settings: &Settings) -> Result<Made, String>;
    /// Whether it ever says that something is collected: by a clue, on the opened map or by a count of all. Then the player can choose whether that
    /// marks it for him, from the start.
    fn takes() -> bool { false }
    /// Where else on the screen the game tells what is collected, while the minimap is there.
    const CLUES: &'static [Clue] = &[];
    /// The same on a phone, if they lie elsewhere there.
    const PHONE_CLUES: &'static [Clue] = Self::CLUES;
    /// The clue of this id has changed, or the time that was asked for has passed.
    fn clue(&mut self, _id: &str, _see: &See) -> Told { Told::default() }
    /// The large map is open and rests; anew each time it has moved. `None`: it was closed.
    fn opened(&mut self, _shown: Option<&Shown>, _see: &See) -> Told { Told::default() }
    /// For a game that remembers what somebody has taken: after `Unsure` it is not known whose the new is, until one of the others is said. Returns
    /// what is certain only now that all of it is of the same one.
    fn plays(&mut self, _: Plays) -> Vec<String> { vec![] }
}

const PLACES: &str = "places.json";
const WINDOW: &str = "window.json";
/// The two places where he is looked for with all scales once he is lost: around the last one, and what the opened map showed.
const BACK: &str = "back.json";
const SHOWN: &str = "shown.json";
/// How far a phone's interface keeps away from the side, as it was found out last: that differs from phone to phone, not from day to day.
const SIDES: &str = "aside.txt";
const EVERY: u32 = 100;
/// Cells across the picture that is searched for.
const SIDE: u32 = 96;
/// A small map larger than this is searched in parts, which lap over each other; where nothing is drawn there is none.
const PART: u32 = 2048;
const LAP: u32 = 96;
/// The least width of the minimap on a map, in its pixels, that he can be found with.
const LEAST: f64 = 26.0;
/// The window of the large map, in its pixels, and how close to its edge he may come before it moves on.
const WIDE: u32 = 2048;

/// Where the minimap shows too little for the small map, the maps are looked through in cuts of so many pixels of the one between, which
/// lap over each other by more than the minimap is wide. First from afar, so coarse that the minimap is `AFAR` pixels wide; that only
/// sorts out, so of the best places of all cuts `CLOSER` are looked at on the map between, so many of its pixels around. The host takes
/// `AT_ONCE` of them at a time.
const CUT: u32 = 512;
const CUT_LAP: u32 = 48;
const CLOSER: usize = 32;
const AT_ONCE: usize = 16;
/// How well a place on the small map has to fit to be looked at from closer.
const WORTH: f32 = 0.4;
const NEAR: f32 = 6.0;

/// How often to look on a phone how far the interface keeps away from the camera, in milliseconds, and how far that may be, in pixels of
/// a picture 1440 high.
const ASIDE: u32 = 450;
const MOST_ASIDE: f32 = 240.0;

/// What he can cover in a second, and a little for what the last place was off; in metres.
const SPEED: f64 = 40.0;
const SLACK: f64 = 4.0;
/// A place counts from this score on: found everywhere on the small map, where it also has to lead all others by so much, and
/// followed from a place known before.
const ENOUGH: f32 = 0.5;
const LEAD: f32 = 0.1;
const FOLLOWS: f32 = 0.36;
/// Or this share of what the last one had: he may have gone further than he can walk. Then so many metres around are searched, and what
/// is found there has to be as good as before and to lead: he may as well be on another map, and somewhere here it is always a little alike.
/// As good it has to be too once the minimap was gone for a while, as when he travelled.
const DROP: f32 = 0.6;
const ALIKE: f32 = 0.85;
/// What was good a moment ago counts so much less with every picture.
const FADES: f32 = 0.01;
/// The small map alone convinces nobody: on a part of it with hardly anything drawn some spot is always a little alike. A place found
/// there counts once the large map shows it as well as this.
const PROVEN: f32 = 0.6;
const AROUND: f64 = 150.0;
/// Where the place is printed the picture only tells which chart it is on.
const PICTURE: f32 = 0.35;
/// So far from the last place he is looked for with all scales, at most, in metres.
const BACK_MOST: f64 = 600.0;
/// Lost he is looked for by colour around where he was. What is found so counts from such a score and lead
/// on at once, and with less if it moves along with him. With 63 real minimaps looked for 150 m around 28000 places all over the map, a lead of 0.1
/// took two wrong places at once, the larger of the two by 0.21. The right ones led by about 0.4 and more, but for one.
/// How often, in milliseconds.
const TINTS: u64 = 2000;
const TINTED: [(f32, f32); 2] = [(0.9, 0.25), (0.85, 0.05)];
/// How much of the minimap has to lie on what is drawn of a map, for him to be found there at first. Where a map ends only a part is
/// compared, and a part is soon like something.
const COVERED: f64 = 0.75;
/// A place with less than that on the map says nothing against another one: at the rim of 无限暖暖 a strip of a seventh to a third of the minimap
/// had up to 0.83, and took the lead from the right place.
const RIVALS: f64 = 0.4;
/// One that leads less counts once it has moved along with him so many times in a row, by so many metres each time: a wrong one would
/// jump about.
const MOVES: u32 = 2;
const MOVED: f64 = 3.0;
/// Without a place the arrow alone tells that he walks, once the minimap has changed so many times with it: a menu stands still.
const STIRS: u32 = 3;
/// How long the arrow may be gone before that means something, in milliseconds.
const BLIND: u32 = 600;
/// Nobody leaves the world and enters it with another account in less, in milliseconds.
const OUT: u32 = 5000;
/// Milliseconds until the next look for an arrow that was not read.
const GLANCE: u32 = 150;
/// Milliseconds.
const REST: u32 = 10_000;
/// How much of the ground the signs have to leave where the place is printed: with that much ten of ten real minimaps were still found everywhere.
const LEFT: f32 = 0.45;
/// How much of the ground has to be left where the cover and the sector of light are not compared. A player of 鸣潮 stood where the
/// cover left a quarter of it, and that was found at every look.
const SEEN: f32 = 0.2;
/// How far the picture may be from what is printed, in metres; and further one of the two is wrong, and nobody knows which.
const PRINTS: f64 = 8.0;
const OTHER: f64 = 30.0;
/// He is still on the last map if he is no further from the last place, in metres.
const STAYS: f64 = 60.0;
/// Where the minimap is like nothing and the last place is far, what is printed counts after so many readings in a row that agree, over so
/// many milliseconds, and only where a single map has such a place.
const ALONE: (u32, u64) = (6, 1500);
/// How often what is printed is read while the minimap tells the place, and while it tells nothing, in milliseconds.
const CHECKS: u64 = 1000;
const READS: u32 = 250;
/// And while nobody knows yet where on a phone it begins: to look everywhere takes 40 ms on a PC, ten times as long as to read it again.
const SEEKS: u64 = 1500;
/// After the last file that `read` asked for has come, in milliseconds: they come one after the other.
const MORE: u32 = 3000;
/// So long the last place holds after the last time that could be read: a bright spot behind it is soon passed.
const HOLDS: u64 = 2000;
/// After a search everywhere that found nothing he is not looked for so again before so many times as long as it took have passed, first and
/// from the third on, but no longer than that, in milliseconds. A slow phone needs ten seconds for one, and there may be no map of where he is.
const PAUSES: (u64, u64) = (1, 5);
const LONGEST: u64 = 30_000;
/// How often he is looked for around the last place and the opened map while the search everywhere waits.
const SOON: u64 = 1000;
/// Where only the minimap itself tells how far he went: so far between two looks at most, in metres, and how sure that is.
const CARRIED: f64 = 20.0;
const UNSURE: f32 = 0.3;

#[derive(Clone, Copy)]
struct Seen { chart: usize, x: f64, y: f64, at: u64, /// Metres in a pixel of a picture 1440 high.
    metres: f64 }
#[derive(Clone, Copy, PartialEq)]
enum Busy { No, Near { at: u64, window: bool, wide: bool }, Whole { at: u64, how: How } }
/// Where he is looked for. `Wide`: further around than he can have walked. Once he is lost, `All`: everywhere, and if that does not tell,
/// where the `Opened` map was, and then `Fine`, as if the minimap showed less. If it can show so little that the small map is too coarse
/// for it, all scales are tried on the large one before that, for only there the right one can win: `Back` around the last place, and
/// where the opened map was `Shown`. `Here`: on the floors where he was; `Inside`: on all floors. `Printed`: where the game says he is, on every chart that has such a place,
/// and if that does not tell `Below`: on the floors there.
#[derive(Clone, Copy, PartialEq)]
enum How { Near, Wide, Printed, Below, Here, Back, Shown, All, Opened, Fine, Inside }
/// `mid`: of the map between instead, and only as much of it as a cut has.
struct Window { file: &'static str, chart: usize, x: u32, y: u32, sheets: Option<atlas::Sheets>, mid: bool }

/// Of a chart, of its small map or of its large one: from where and how large.
struct Part { chart: usize, from: (u32, u32), size: (u32, u32) }

/// The search from afar and then closer, with one picture: the best places so far, their cuts, and where in metres. First on the ground, and if that
/// does not tell, on the floors `inside` too: what was found on the ground counts against them.
struct Fine { what: atlas::Patch, inside: bool, round: usize, tops: Vec<(f32, Seen)>, tried: Vec<usize>, on: Option<atlas::Sheets>, found: Vec<atlas::Place>,
    /// The best places on the small map, where no one led: from closer they differ.
    wide: Vec<(f32, Seen)> }

pub struct Reader<G: Game> {
    charts: Vec<Chart>,
    parts: Vec<Part>,
    small: Option<atlas::Sheets>,
    pieces: pieces::Pieces,
    /// The cuts, on the map between, those of floors last; and those of the ground seen from afar, for each length a pixel can have that is too short for the small map.
    cuts: Vec<Part>,
    far: Vec<atlas::Sheets>,
    fine: Option<Fine>,
    wide: Vec<(f32, Seen)>,
    /// The small map and those are of use only while it is not known where he is, and they are most of what this plugin takes.
    resting: bool,
    window: Option<Window>,
    /// The same around the last place that is certain, and around what the opened map showed.
    back: Option<Window>,
    shown: Option<Window>,
    /// Around a last place on a floor the ground is looked at that it lies in, in turn with the floor.
    up: bool,
    /// The minimap can show less than can be found on the small map.
    narrow: bool,
    /// Which of the places it can have on the screen the minimap was last seen at.
    form: usize,
    /// The search under way is for where he was before he was brought elsewhere.
    outdated: bool,
    /// A file did not come from any of its addresses: what is missing of the small map may stay so, and nobody waits for it any longer.
    stuck: bool,
    /// The only charts he can be on, as the game's plugin has read, if it has; none of them where nobody can be looked for there.
    only: Option<Vec<usize>>,
    /// How far the game's interface keeps away from the edge on a phone, and what was just seen of that.
    aside: f32,
    /// The same when a place was last found, and kept for the next day: only then it is certain.
    home: f32,
    /// That was found out, now or another day.
    sided: bool,
    /// Where in the minimap's middle the arrow's point is, in cells beside it: as it was while his place was proven, which a window's frame
    /// moves but no walking, and as it was read last.
    point: Option<(f32, f32)>,
    spot: (f32, f32),
    /// Whether `slide` is about to look.
    sliding: bool,
    slid: Option<f32>,
    /// Where there the text of the printed place begins.
    prints: Option<printed::Lies>,
    who: who::Reader,
    seeing: bool,
    covered: bool,
    busy: Busy,
    /// The minimap has changed since the last picture, and when that was first heard.
    stale: bool,
    moved: u64,
    last: Option<Seen>,
    /// The last place that was told.
    sure: Option<Seen>,
    following: bool,
    proven: bool,
    score: f32,
    /// As good as it has just been: one picture after the other a wrong place may get a little worse without being noticed.
    good: f32,
    turn: f32,
    drawn: Vec<shape::Drawn>,
    /// The best place that did not count yet, and how often it has moved along; one for each way he is looked for, as `others` says.
    maybe: [Option<(Seen, u32)>; 2],
    /// The place that is not certain yet was found on the small map.
    coarse: bool,
    fails: u32,
    /// When the search for him began that is under way, in all its steps.
    began: u64,
    /// Whether he is looked for next as the minimap seldom is.
    others: bool,
    wait: u64,
    /// Until then not even around the last place.
    soon: u64,
    blind: bool,
    /// The arrow is not there; and for so long that somebody else may have signed in.
    gone: bool,
    left: bool,
    /// The minimap was gone for a while: he may be somewhere else since.
    away: bool,
    /// When he was found after he had been lost.
    came: u64,
    /// The minimap as it was at the last look, and the last place carried on from picture to picture where the map tells nothing; whether
    /// the place that is told now is such a one, and when he was last looked for further around meanwhile.
    shot: Option<carry::Shot>,
    carry: Option<carry::Carry>,
    carried: bool,
    around: u64,
    /// It is told that he walks; how often the minimap has changed with the arrow on it; and what is seen now may be something else.
    walks: bool,
    stirs: u32,
    stirred: bool,
    bare: bool,
    told: Option<(Seen, f32, Option<f64>)>,
    /// The last place that the game printed and that counts, and when that was.
    printed: Option<(f64, f64, u64)>,
    /// Since when it was read again and again without a place, and how often.
    alone: Option<(u64, u32)>,
    shapes: Option<printed::Shapes>,
    mean: printed::Mean,
    /// Where he was in the last moments.
    track: printed::Track,
    height: printed::Height,
    tally: printed::Tally,
    /// When that was last tried.
    tried: u64,
    /// The minimap tells nothing: what is printed is looked at by itself, for a minimap that shows nothing does not change either.
    reads: bool,
    /// The files `read` asked for that have not come yet, and what it is read with.
    more: Vec<String>,
    settings: Settings,
    /// Other floors that look the same where he is.
    or: Vec<usize>,
    /// The best score anywhere, while it is looked closer.
    top: f32,
    /// How much of the minimap could be compared then, for the log: of little a lot is alike.
    ground: f32,
    /// The colour of the ground where he is, once it was needed.
    tint: Option<tint::Ground>,
    /// Until then not again, once he is lost.
    tints: u64,
    /// Where it put him since he was lost, if that was not enough yet.
    tinted: Option<Seen>,
    big: big::Big,
    inside: inside::Inside,
    /// The game, and what it has shown of its places so far.
    game: G,
    known: clues::Known,
    /// Its files could not be read: they are read again once one has come anew.
    unread: bool,
}

/// Makes this game's reader the plugin.
#[macro_export]
macro_rules! game { ($game:ty) => { type ThisReader = $crate::Reader<$game>; $crate::buoy::plugin!(ThisReader); }; }

fn version(b: &[u8]) -> String { format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))) }
fn keep(name: &str, b: &[u8]) { if store::get(name).is_none_or(|old| old != b) && let Err(e) = store::set(name, Some(b)) { log(&format!("{name}: {e}")); } }

impl<G: Game> buoy::Plugin for Reader<G> {
    fn start(_: u64, settings: Settings) -> Self {
        let mut s = Self::fresh(settings);
        s.recall();
        s
    }
    fn handle(&mut self, now: u64, events: Vec<Event>) {
        for e in events {
            match e.parts() {
                ("game", _, "covered" | "gone") => { self.covered = true; self.walk(false); self.sight(now, false) }
                ("game", _, "front") => { self.covered = false; self.sight(now, true) }
                ("changed", "minimap", _) => { self.stirred = true; self.changed(now); self.go(now) }
                ("changed", "printed", _) if self.reads => { self.changed(now); self.go(now) }
                ("changed", "printed", _) => self.rises(now),
                ("changed" | "timer", id, _) if id.starts_with(clues::CLUE) => self.clue(now, &id[clues::CLUE.len()..]),
                ("timer", "again", _) => self.go(now),
                ("timer", who::TIMER, _) => if self.who.look() { self.other_number() }
                // What comes after that may be the game in another window.
                ("timer", "left", _) => { (self.left, self.point) = (true, None); self.enters() }
                ("record", ..) => self.whose(),
                ("timer", "aside", _) => self.slide(now),
                ("timer", "rest", _) => self.rest(),
                ("timer", "bare", _) => self.walk(false),
                ("timer", "glance", _) => if self.blind { self.changed(now); self.go(now) }
                ("timer", "blind", _) => { self.lost_arrow(); self.away = true; self.walk(false); self.unknown(); (self.fails, self.wait) = (0, 0); self.watch_open(now, true) }
                ("changed", "open", _) => self.open_moved(now),
                ("changed", "open-rests", _) | ("timer", "open-again", _) => self.open_rests(now),
                ("changed", "open-panel", _) => self.open_panel(now),
                ("found", id, _) if id.starts_with("open") => self.open_found(now, id),
                ("timer", "open-files", _) => self.drop_open(),
                ("timer", "files", _) => { self.open(now); self.changed(now); self.go(now) }
                ("found", "near", _) => self.near(now),
                ("found", "whole", _) => self.whole(now),
                ("found", id, _) if id.starts_with("inside-") => self.compared(now, id),
                ("file", name, "here") if self.more.iter().any(|m| m == name) => timer::after("more", MORE),
                // An answer that is still to come would be taken for one about the new charts.
                ("timer", "more", _) => if self.busy == Busy::No && self.big.idle() { self.anew(now) } else { timer::after("more", SOON as u32) },
                // They come one after the other. What failed the host will have tried again after a minute.
                ("file", _, how) => {
                    if how != "failed" && std::mem::take(&mut self.unread) { self.take_in(); }
                    if how == "failed" { self.stuck = true; }
                    timer::after("files", if how == "failed" { 61_000 } else { 300 });
                }
                _ => {}
            }
        }
    }
}

impl<G: Game> Reader<G> {
    const SIZE: f32 = G::LOOK.outer * 2.0;
    fn forms() -> &'static [(f32, f32, f32)] { if !G::PHONE.is_empty() && touch() { G::PHONE } else { G::LOOK.at } }
    fn clues() -> &'static [Clue] { if touch() { G::PHONE_CLUES } else { G::CLUES } }
    fn minimap(form: usize) -> Area {
        let (x, y, size) = Self::forms()[form];
        Area { origin: G::LOOK.corner, x: (x - G::LOOK.outer * size) / 1440.0, y: (y - G::LOOK.outer * size) / 1440.0, w: Self::SIZE * size / 1440.0, h: Self::SIZE * size / 1440.0 }
    }

    /// As it begins, but for what the game has shown.
    fn fresh(settings: Settings) -> Self {
        let mut s = Reader { charts: vec![], parts: vec![], small: None, pieces: Default::default(), stuck: false, cuts: vec![], far: vec![], shot: None, carry: None, carried: false, around: 0, fine: None, wide: vec![], resting: false, window: None, back: None, shown: None, up: false, narrow: false, form: 0, outdated: false, only: None, inside: Default::default(), tint: None, sided: false, point: None, spot: (0.0, 0.0), tints: 0, tinted: None, mean: Default::default(), aside: 0.0, home: 0.0, sliding: false, slid: None, who: who::Reader::new(G::WHO), prints: None, seeing: false, covered: false, busy: Busy::No, stale: false, moved: 0, last: None, sure: None, following: false, proven: false, score: 0.0, good: 0.0, turn: 0.0, drawn: arrow::drawn(&G::LOOK), maybe: [None; 2], coarse: false, fails: 0, began: 0, others: false, wait: 0, soon: 0, blind: false, gone: false, left: false, away: false, came: 0, walks: false, stirs: 0, stirred: false, bare: false, told: None, printed: None, alone: None, shapes: None, track: Default::default(), height: Default::default(), tally: Default::default(), tried: 0, reads: false, more: vec![], settings, or: vec![], top: 0.0, ground: 0.0, big: Default::default(), game: G::default(), known: Default::default(), unread: false };
        // A name that is on no list yet, such as a room's, would have the host look for the lists themselves where the files come from.
        if !G::MORE.is_empty() { for (list, _) in [G::MORE, G::SMALL, G::LARGE, G::ICONS, G::PHOTOS].into_iter().flatten().filter(|l| store::get(l.0).is_none()) { keep(list, b""); } }
        s.take_in();
        if touch() && let Some(a) = store::get(SIDES).and_then(|b| String::from_utf8(b).ok()?.parse::<f32>().ok()).filter(|a| (0.0..=MOST_ASIDE).contains(a)) {
            (s.aside, s.home, s.sided) = (a, a, true);
            capture::aside(a / 1440.0);
        }
        s
    }

    /// Every fault of a game begins with the name of the file: one that is there and cannot be read has to come again.
    fn take_in(&mut self) {
        match self.game.read(&|f| store::file(f).map_err(|e| format!("{f}: {e}")), &self.settings) {
            Ok(m) => self.know(m),
            Err(e) => {
                log(&e);
                if let Some((f, _)) = e.split_once(": ") && store::file(f).is_ok() { store::spoilt(f); }
                self.unread = true;
            }
        }
    }

    /// Reads all of it again and looks for him from the beginning: charts have come between those that were there.
    fn anew(&mut self, now: u64) {
        let (seeing, covered) = (self.seeing, self.covered);
        self.walk(false);
        self.sight(now, false);
        // What the game has shown is still so.
        let known = std::mem::take(&mut self.known);
        *self = Self::fresh(Settings(std::mem::take(&mut self.settings.0)));
        (self.known, self.covered) = (known, covered);
        self.sight(now, seeing);
    }

    fn know(&mut self, m: Made) {
        let places = m.places.replacen('{', &format!(r#"{{"map":{{"name":"{}"}},"#, G::MAP), 1).into_bytes();
        keep(PLACES, &places);
        let lists = |all: Lists, files: &[(&str, &str)]| for (list, from) in all { keep(list, files.iter().filter_map(|(n, a)| Some(format!("{n}\t{}\n", a.strip_prefix(from)?))).collect::<String>().as_bytes()); };
        fn named(t: &Tile) -> (&str, &str) { (&t.name, &t.address) }
        lists(G::ICONS, &m.icons.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect::<Vec<_>>());
        lists(G::LARGE, &m.charts.iter().flat_map(|c| [c.large.as_ref().filter(|g| c.mid.as_ref().is_none_or(|m| m.per != g.per)), c.fine.as_ref()]).flatten().flat_map(|g| &g.tiles).map(named).collect::<Vec<_>>());
        lists(G::PHOTOS, &m.photos.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect::<Vec<_>>());
        if !m.told.is_empty() { keep("told.txt", m.told.iter().map(|(n, a)| format!("{n}\t{a}\n")).collect::<String>().as_bytes()); }
        if !G::PHOTOS.is_empty() && let Err(e) = facts::publish("photos@1", (!m.photos.is_empty()).then_some("{}"), false) { log(&format!("publish: {e}")); }
        for l in &m.left { log(l); }
        let lacked = m.more.iter().filter(|f| store::file(&f.0).is_err()).count();
        lists(G::MORE, &m.more.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect::<Vec<_>>());
        // Whoever asks for a file hears when it is there.
        self.more = m.more.into_iter().map(|f| f.0).filter(|f| store::file(f).is_err()).collect();
        // Some lay there already and were only on no list: nobody will say that they are here.
        if self.more.len() < lacked { timer::after("more", MORE); }
        for (i, c) in m.charts.iter().enumerate() { if let Some(p) = c.picture() { keep(&format!("chart-{i}.json"), p.as_bytes()); } }
        // A map that was not made so small has the same pictures for both.
        let mut had = std::collections::HashSet::new();
        lists(G::SMALL, &m.charts.iter().flat_map(|c| c.small.tiles.iter().chain(c.mid.iter().flat_map(|m| &m.tiles))).filter(|t| had.insert(&t.name)).map(named).collect::<Vec<_>>());
        self.charts = m.charts.into_iter().filter(Chart::compared).collect();
        self.charts.sort_by_key(|c| c.inside);
        self.parts = self.charts.iter().enumerate().filter(|(_, c)| !c.inside).flat_map(|(chart, c)| c.small.parts(PART, LAP).into_iter().map(move |(from, size)| Part { chart, from, size })).collect();
        self.pieces = Default::default();
        for (i, p) in self.parts.iter().enumerate() { keep(&format!("part-{i}.json"), self.charts[p.chart].small.plan(p.from, p.size).as_bytes()); }
        let cuts = |inside: bool| self.charts.iter().enumerate().filter(move |(_, c)| c.inside == inside).filter_map(|(chart, c)| Some((chart, c.mid.as_ref()?))).flat_map(|(chart, g)| g.parts(CUT, CUT_LAP).into_iter().map(move |(from, size)| Part { chart, from, size }));
        let ground: Vec<Part> = cuts(false).collect();
        self.inside.cuts = ground.len();
        self.cuts = ground.into_iter().chain(cuts(true)).collect();
        for i in 0..self.inside.cuts { self.plan_cut(i); self.plan_far(i, false); }
        if let Err(e) = facts::publish("places@1", Some(&json::json!({ "file": PLACES, "version": version(&places) }).to_string()), false) { log(&format!("publish: {e}")); }
        self.narrow = !self.short().is_empty();
        self.plan_inside();
        self.plan_open();
    }
    /// The lengths of a pixel with which the minimap is too small on the small map.
    fn short(&self) -> Vec<f64> {
        let small = self.charts.first().map_or(1.0, |c| c.small.per);
        G::LOOK.metres.iter().copied().filter(|m| (Self::SIZE as f64 * m / small) < LEAST).collect()
    }
    /// Those with which he is looked for from afar: on a floor all of them, for the small map has none.
    fn lengths(&self, inside: bool) -> Vec<f64> { if inside { G::LOOK.metres.to_vec() } else { self.short() } }
    fn plan_cut(&self, i: usize) { let p = &self.cuts[i]; if let Some(mid) = &self.charts[p.chart].mid { keep(&format!("cut-{i}.json"), mid.plan(p.from, p.size).as_bytes()); } }
    fn plan_far(&self, i: usize, inside: bool) {
        let p = &self.cuts[i];
        let c = &self.charts[p.chart];
        let Some(mid) = &c.mid else { return };
        for (k, m) in self.lengths(inside).into_iter().enumerate() { keep(&format!("far-{k}-{i}.json"), c.small.plan_of(mid, p.from, p.size, self.afar(m)).as_bytes()); }
    }
    fn open_far(&self, cuts: std::ops::Range<usize>, inside: bool) -> Vec<atlas::Sheets> {
        let open = |k: usize| atlas::Sheets::open(&cuts.clone().map(|i| format!("far-{k}-{i}.json")).collect::<Vec<_>>()).ok();
        (0..self.lengths(inside).len()).map(open).collect::<Option<_>>().unwrap_or_default()
    }
    /// Metres in a pixel of the maps seen from afar, never fewer than the small map has.
    fn afar(&self, metres: f64) -> f64 { let small = self.charts.first().map_or(1.0, |c| c.small.per); let per = Self::SIZE as f64 * metres / G::AFAR; if per < small * 1.05 { small } else { per } }
    /// Whether he can be looked for from closer. The cuts from afar are laid only when needed.
    fn reaches(&mut self) -> bool {
        if self.inside.cuts == 0 { return false }
        // Where the minimap is wide enough on the small map at every length, only the best places of that are looked at from closer.
        if self.short().is_empty() { return !self.wide.is_empty() }
        if self.far.is_empty() { self.far = self.open_far(0..self.inside.cuts, false); }
        !self.far.is_empty()
    }
    /// The sheets that are not open yet. What is missing for one is on its way then, and a `file` event tells of it.
    fn open(&mut self, now: u64) {
        self.open_small(now);
        if self.waits() { return }
        for w in [&mut self.window, &mut self.back, &mut self.shown].into_iter().flatten().filter(|w| w.sheets.is_none()) { w.sheets = atlas::Sheets::open(&[w.file.into()]).ok(); }
        self.open_inside();
    }
    /// Ask for one group first, so a ready part can be searched while the rest is still coming.
    fn open_small(&mut self, now: u64) {
        if self.resting || self.charts.is_empty() { return }
        if self.pieces.is_empty() {
            let mut first: Vec<usize> = self.on_parts(self.printed_spots(now)).into_iter().map(|(i, _)| i).collect();
            if first.is_empty() { first = self.parts.iter().enumerate().filter(|(_, p)| p.chart == 0).map(|(i, _)| i).collect(); }
            let late = self.parts.iter().enumerate().filter(|(_, p)| self.charts[p.chart].late).map(|(i, _)| i).collect();
            self.pieces = pieces::Pieces::new(self.parts.len(), first, late);
        }
        let file = |i: &usize| format!("part-{i}.json");
        let before = self.pieces.there.clone();
        if self.pieces.open(|i| atlas::Sheets::open(&[file(&i)]).is_ok()) || self.small.is_none() && !self.pieces.there.is_empty() {
            self.small = atlas::Sheets::open(&self.pieces.there.iter().map(file).collect::<Vec<_>>()).ok();
            self.drop_open();
            // One came between those that were there: what is still being looked for would be found on the wrong one.
            if self.busy != Busy::No && !self.pieces.there.starts_with(&before) { self.outdated = true; }
        }
    }
    /// Whether parts of the small map are still on their way: the one he is on may be among them.
    fn waits(&self) -> bool { !self.pieces.all() && !self.stuck }
    fn small_sheet(&self, part: usize) -> Option<usize> { self.pieces.there.iter().position(|i| *i == part) }
    /// Once he has been followed for a while on the large map alone.
    fn rest(&mut self) {
        if !self.following { return }
        if !self.proven || self.window.as_ref().is_none_or(|w| w.sheets.is_none()) { return timer::after("rest", REST) }
        (self.small, self.fine, self.resting) = (None, None, true);
        self.far.clear();
        self.inside.rest();
    }
    /// The part of the large map he is on.
    fn follow(&mut self, s: Seen) {
        if self.window.as_ref().is_some_and(|w| self.holds(w, s.chart, s.x, s.y)) { return }
        // A place that is not certain yet does not take away the map around the last one that was.
        if !self.proven && self.back.is_none() && let Some(b) = self.sure { self.back = self.window.take_if(|w| w.sheets.is_some() && w.chart == b.chart); }
        if let Some(w) = self.around(WINDOW, s.chart, s.x, s.y, false) { self.window = Some(w); self.open(s.at); }
    }
    /// Which size of its chart a window is a part of, and how much of that at most.
    fn grid(&self, chart: usize, mid: bool) -> Option<&Grid> { let c = &self.charts[chart]; if mid { c.mid.as_ref() } else { c.large.as_ref() } }
    fn widest(mid: bool) -> u32 { if mid { CUT } else { WIDE } }
    /// Whether that lies in it, and not close to its edge.
    fn holds(&self, w: &Window, chart: usize, x: f64, y: f64) -> bool {
        let Some(g) = self.grid(chart, w.mid).filter(|_| w.chart == chart) else { return false };
        let at = g.pixel(x, y);
        let inside = |p: f64, from: u32, all: u32| { let size = all.min(Self::widest(w.mid)); let edge = size as f64 / 6.0; (p - from as f64 > edge || from == 0) && ((from + size) as f64 - p > edge || from + size >= all) };
        inside(at.x, w.x, g.size.0) && inside(at.y, w.y, g.size.1)
    }
    /// The part of the large map around this place, or of the one between, not open yet.
    fn around(&self, file: &'static str, chart: usize, x: f64, y: f64, mid: bool) -> Option<Window> {
        let (g, wide) = (self.grid(chart, mid)?, Self::widest(mid));
        let at = g.pixel(x, y);
        let start = |p: f64, all: u32| (p - all.min(wide) as f64 / 2.0).clamp(0.0, (all - all.min(wide)) as f64) as u32;
        let (x, y) = (start(at.x, g.size.0), start(at.y, g.size.1));
        keep(file, g.plan((x, y), (g.size.0.min(wide), g.size.1.min(wide))).as_bytes());
        Some(Window { file, chart, x, y, sheets: None, mid })
    }
    /// Where he is looked for with all scales, and how far around: the last place, or what the opened map showed.
    fn beside(&mut self, now: u64, how: How) -> Option<(Spot, f64)> {
        let (spot, far) = match how {
            How::Back => {
                let s = self.sure?;
                // A floor he may have left: then for the ground it lies in.
                let chart = if self.up && s.chart >= self.inside.outside { (0..self.inside.outside).find(|g| self.floors(*g, s.chart)).unwrap_or(s.chart) } else { s.chart };
                (Spot { chart, x: s.x, y: s.y, around: 0.0 }, (SPEED * now.saturating_sub(s.at) as f64 / 1000.0 + SLACK).min(BACK_MOST))
            }
            _ => { let s = self.big.hints(now).pop()?; (s, s.around) }
        };
        if how == How::Back && self.back.is_none() { self.back = self.window.take_if(|w| w.sheets.is_some() && w.chart == spot.chart); }
        let old = if how == How::Back { self.back.take() } else { self.shown.take() };
        let new = match old.filter(|w| self.holds(w, spot.chart, spot.x, spot.y)) { Some(w) => Some(w), None => self.around(if how == How::Back { BACK } else { SHOWN }, spot.chart, spot.x, spot.y, false) };
        *(if how == How::Back { &mut self.back } else { &mut self.shown }) = new;
        self.open(now);
        Some((spot, far))
    }

    fn sight(&mut self, now: u64, on: bool) {
        if on == std::mem::replace(&mut self.seeing, on) { return }
        self.who.on(on);
        (self.gone, self.left) = (false, false);
        timer::cancel("left");
        if on {
            self.unsure();
            if let Err(e) = capture::watch("minimap", Self::minimap(self.form), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
            if let Some(line) = G::PRINTED && let Err(e) = capture::watch("printed", line.area(), EVERY, 0.0, 0) { log(&format!("watch: {e}")); }
            for c in Self::clues() { if let Err(e) = capture::watch(&format!("{}{}", clues::CLUE, c.id), c.at, c.every, c.change, c.still) { log(&format!("watch: {e}")); } }
            (self.fails, self.wait) = (0, 0);
            self.changed(now);
            self.go(now);
        } else {
            for c in Self::clues() { capture::unwatch(&format!("{}{}", clues::CLUE, c.id)); }
            capture::unwatch("minimap");
            if G::PRINTED.is_some() { capture::unwatch("printed"); }
            if let Some(l) = self.tally.sum(now, true) { log(&l); }
            self.reads = false;
            timer::cancel("again");
            (self.busy, self.outdated) = (Busy::No, false);
            self.unknown();
            self.watch_open(now, false);
        }
    }
    /// The world was left or entered: the number has to be read anew.
    fn enters(&mut self) { self.who.on(true); self.unsure(); }
    fn changed(&mut self, now: u64) { if !std::mem::replace(&mut self.stale, true) { self.moved = now } }

    /// Starts the next search, unless one is under way or there is nothing new to see.
    fn go(&mut self, now: u64) {
        if !self.seeing || self.covered || !self.stale || self.busy != Busy::No { return }
        // Until the next search only whether the minimap is still there.
        if now < self.wait && (!self.backs() || now < self.soon) {
            if self.reads { self.read(now, true); }
            // By colour he is looked for meanwhile, for that is only around one place.
            if self.printed_at(now).is_none() { if !self.told_by_tint(now) { self.arrow(); } return }
        }
        self.seek(now, How::Near);
    }
    /// The minimap with its arrow. Without one it is covered, or this is another screen.
    fn arrow(&mut self) -> Option<(usize, capture::Frame, f32)> {
        if let Some((form, frame, found)) = Self::now(&self.drawn, self.form, self.sided, self.point) {
            let turn = found.turn;
            self.spot = (found.x, found.y);
            if std::mem::take(&mut self.blind) { timer::cancel("blind"); }
            if std::mem::take(&mut self.gone) { timer::cancel("left"); }
            if std::mem::take(&mut self.left) { self.enters(); }
            self.stands(&frame);
            // Without a direction the last one holds.
            return Some((form, frame, turn.unwrap_or(self.turn)));
        }
        self.stale = false;
        if !G::PHONE.is_empty() && touch() { self.slide_in(ASIDE); }
        if !std::mem::replace(&mut self.blind, true) { timer::after("blind", BLIND); }
        if !std::mem::replace(&mut self.gone, true) { timer::after("left", OUT); }
        // While he stands nothing changes there, so nobody would look again before it counts as lost.
        timer::after("glance", GLANCE);
        None
    }
    /// In which form it has the arrow just now, at first that which it had last, and which way that points.
    pub(crate) fn now(drawn: &[shape::Drawn], first: usize, sided: bool, known: Option<(f32, f32)>) -> Option<(usize, capture::Frame, shape::Found)> {
        let forms = Self::forms().len();
        for form in (first..first + forms).map(|f| f % forms) {
            let frame = capture::look(Self::minimap(form))?;
            let Some(found) = arrow::read(&frame, &G::LOOK, drawn, known) else { continue };
            // As long as nobody knows where along the edge it is, something else there may look like it.
            if !sided && !G::PHONE.is_empty() && touch() && !arrow::within(&frame, &G::LOOK) { continue }
            return Some((form, frame, found));
        }
        None
    }
    /// What there was instead of the arrow, if the minimap is still there: only so can one find out later why it was not read.
    fn lost_arrow(&self) {
        let Some(frame) = capture::look(Self::minimap(self.form)) else { return };
        if G::LOOK.arrow.within.is_none() || arrow::within(&frame, &G::LOOK) { log(&format!("no arrow: {}", arrow::seen(&frame, &G::LOOK, &self.drawn))); }
    }
    /// While he walks the minimap changes all the time, and none of that may put it off.
    fn slide_in(&mut self, ms: u32) { if !std::mem::replace(&mut self.sliding, true) { timer::after("aside", ms); } }
    /// On a phone: where along the edge the arrow is now. The same place twice, and everything the game draws at the sides lies so far in.
    fn slide(&mut self, now: u64) {
        self.sliding = false;
        if !self.seeing || self.covered || self.following { return }
        let reach = G::LOOK.arrow.reach;
        let left = matches!(G::LOOK.corner, Corner::TopLeft | Corner::Left | Corner::BottomLeft);
        let found = Self::forms().iter().find_map(|(x, y, size)| {
            let side = reach * size;
            // As if nothing were known yet of how far it keeps away.
            let from = if left { x - side - self.aside } else { x - side - MOST_ASIDE + self.aside };
            let frame = capture::look(Area { origin: G::LOOK.corner, x: from / 1440.0, y: (y - side) / 1440.0, w: (2.0 * side + MOST_ASIDE) / 1440.0, h: 2.0 * side / 1440.0 })?;
            let at = arrow::along(&frame, &G::LOOK, &self.drawn, MOST_ASIDE / size, if left { self.home } else { MOST_ASIDE - self.home } / size)? * size;
            Some(if left { at } else { MOST_ASIDE - at })
        });
        let Some(by) = found else { self.slid = None; return self.slide_in(ASIDE) };
        match self.slid.replace(by) {
            // As it was: nothing is to be found out, only the map of where he is.
            Some(old) if (old - by).abs() < 3.0 && ((old + by) / 2.0 - self.aside).abs() < 3.0 && !self.blind => (self.slid, self.sided) = (None, true),
            Some(old) if (old - by).abs() < 3.0 => {
                (self.slid, self.prints, self.sided) = (None, None, true);
                // What was looked at until now was something else.
                (self.fails, self.wait) = (0, 0);
                // Right at the edge it comes to a little less than nothing, and the host takes no such number: then the two would look at different places.
                self.aside = ((old + by) / 2.0).clamp(0.0, MOST_ASIDE);
                capture::aside(self.aside / 1440.0);
                self.changed(now);
                timer::after("again", 200);
            }
            _ => self.slide_in(ASIDE / 3),
        }
    }
    fn seek(&mut self, now: u64, mut how: How) {
        let alone = self.following && self.last.is_some_and(|l| self.window.as_ref().is_some_and(|w| w.chart == l.chart && w.sheets.is_some()));
        if self.resting && !alone { self.resting = false; self.open(now); timer::after("rest", REST); }
        if self.small.is_none() && !alone {
            self.read(now, true);
            self.open(now);
            if self.small.is_none() { return }
        }
        let Some((form, frame, turn)) = self.arrow() else {
            // There was no picture yet.
            if self.stale { timer::after("again", 200); }
            return;
        };
        self.stale = false;
        if how == How::Near {
            self.began = now;
            self.read(now, self.reads || !self.following);
        }
        let printed = self.printed_at(now);
        // Soon there is another, and a search everywhere takes long.
        if how == How::Near && !self.following && printed.is_none() && self.track.waits(now) { self.reads = true; self.changed(now); return timer::after("again", READS) }
        // Further than he can have walked: he was brought there, and it may be another map.
        if how == How::Near && self.following && let (Some(p), Some(l)) = (printed, self.last) && buoy::far(p.0 - l.x, p.1 - l.y) > SPEED * now.saturating_sub(l.at) as f64 / 1000.0 + OTHER {
            (self.following, self.proven) = (false, false);
            // The small map may be closed: from the start, with what has just been read.
            self.changed(now);
            return self.seek(now, How::Near);
        }
        if how == How::Near && !self.following && printed.is_none() && self.told_by_tint(now) { return }
        // On no map there is nothing to compare it with, and a search near nothing is one everywhere.
        let mut spots = if how == How::Near && !self.following { self.on_parts(self.printed_spots(now)).into_iter().filter(|(i, _)| self.small_sheet(*i).is_some()).collect() } else { vec![] };
        if !spots.is_empty() { how = How::Printed; }
        if how == How::Near && !(self.following && self.last.is_some()) { how = if self.inside.ready() && self.sure.is_some() { How::Here } else if self.backs() { How::Back } else { How::All }; }
        // Without the map there, or while it is on its way, the next is tried.
        let mut beside = None;
        for (this, next) in [(How::Back, How::Shown), (How::Shown, How::All)] {
            if how != this { continue }
            beside = self.beside(now, this).filter(|_| (if this == How::Back { &self.back } else { &self.shown }).as_ref().is_some_and(|w| w.sheets.is_some()));
            if beside.is_none() { how = next; }
        }
        if how == How::All && now < self.wait {
            self.changed(now);
            self.soon = now + SOON;
            return timer::after("again", SOON.min(self.wait - now) as u32);
        }
        // What is on no map may be a sign on the opened one that looks like the arrow.
        if self.fails == 0 { self.watch_open(now, false); }
        self.turn = turn;
        let cells = cells(&frame, &G::LOOK);
        self.shot = Some(carry::Shot::of(&frame, cells.lit.clone()));
        capture::keep(&frame);
        if std::mem::replace(&mut self.form, form) != form && let Err(e) = capture::watch("minimap", Self::minimap(form), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
        // Little is needed to follow him, and where the place is printed only a few metres are searched.
        let near = self.following && self.last.is_some();
        let left = if near { 0.0 } else if matches!(how, How::Printed | How::Below) { G::LOOK.left.min(LEFT) } else { G::LOOK.left };
        // A part of the picture is soon like some other place: where that may be anywhere, or on another chart that has the printed place too,
        // all of it is compared.
        let cells = if near || matches!(how, How::Back | How::Here) || matches!(how, How::Printed | How::Below) && self.only_chart(now).is_some() { cells } else { cells.whole() };
        let Some(what) = patch(&cells, &G::LOOK, left) else { self.later(now); return self.watch_open(now, true) };
        self.ground = what.mask.iter().filter(|m| **m > 0).count() as f32 / (SIDE * SIDE) as f32 / std::f32::consts::FRAC_PI_4;
        if how == How::Here && self.seek_here(now, &what) { return }
        if how == How::Below { if !self.seek_below(now, &what) { self.later(now); } return }
        if how == How::Inside { return self.seek_inside(now, what) }
        let cell = (Self::SIZE / SIDE as f32) as f64;
        let search = |per: f64, near: Vec<atlas::Place>, radius: f64| atlas::Search { turns: vec![0.0], scales: G::LOOK.metres.iter().map(|m| (m * cell / per) as f32).collect(), near, radius: (radius / per) as f32 };
        let place = |sheet: usize, at: Point, from: (u32, u32)| atlas::Place { sheet: sheet as u32, at: Point { x: at.x - from.0 as f64, y: at.y - from.1 as f64 }, scale: 0.0, turn: 0.0, score: 0.0, runner_up: 0.0 };
        if let Some((spot, far)) = beside {
            if let Some(w) = if how == How::Back { &self.back } else { &self.shown } && let (Some(on), Some(g)) = (&w.sheets, &self.charts[w.chart].large) {
                atlas::locate("whole", on, &what, &search(g.per, vec![place(0, g.pixel(spot.x, spot.y), (w.x, w.y))], far));
            }
            self.busy = Busy::Whole { at: now, how };
        } else if let Some(l) = self.last.filter(|_| self.following) {
            // As long as no change was heard he has stood still.
            let since = now.saturating_sub(l.at.max(self.moved.saturating_sub(2 * EVERY as u64))) as f64 / 1000.0;
            let wide = how == How::Wide;
            let radius = if wide { AROUND } else if printed.is_some() { PRINTS } else { SPEED * since + SLACK + self.doubt() };
            let l = printed.filter(|_| !wide).map_or(l, |(x, y)| Seen { x, y, ..l });
            let c = &self.charts[l.chart];
            let window = self.window.as_ref().filter(|w| w.chart == l.chart).and_then(|w| Some((w, w.sheets.as_ref()?, c.large.as_ref()?)));
            match window {
                Some((w, on, g)) => atlas::locate("near", on, &what, &search(g.per, vec![place(0, g.pixel(l.x, l.y), (w.x, w.y))], radius)),
                None => if let Some(small) = &self.small { atlas::locate("near", small, &what, &search(c.small.per, self.parts.iter().enumerate().filter(|(_, p)| p.chart == l.chart).filter_map(|(i, p)| Some((p, place(self.small_sheet(i)?, c.small.pixel(l.x, l.y), p.from)))).filter(|(p, at)| (0.0..p.size.0 as f64).contains(&at.at.x) && (0.0..p.size.1 as f64).contains(&at.at.y)).map(|(_, at)| at).collect(), radius)) },
            }
            let on_window = window.is_some();
            if on_window && self.proven && !self.carried && !wide { self.compares(now, &what, l, radius); }
            self.busy = Busy::Near { at: now, window: on_window, wide };
        } else {
            // Every chart has as many metres in a pixel of its small map, and of its large one.
            let wide = |scale: f32, per: f64| scale as f64 * SIDE as f64 >= LEAST && per > 0.0;
            let mut search_all = search(self.charts[0].small.per, vec![], 0.0);
            if how == How::Fine {
                let mut f = Fine { what, inside: false, round: 0, tops: vec![], tried: vec![], on: None, found: vec![], wide: std::mem::take(&mut self.wide) };
                // Nothing is looked for from afar then.
                if self.short().is_empty() && !self.closer(&mut f) { self.nowhere(now); return self.go(now) }
                self.fine = Some(f);
                self.busy = Busy::Whole { at: now, how };
                return self.from_afar();
            }
            if let Some(small) = &self.small {
                // Around a place that is known all of them cost little.
                if how == How::All { if self.others { search_all.scales.drain(..G::LOOK.first); } else { search_all.scales.truncate(G::LOOK.first); } }
                search_all.scales.retain(|s| wide(*s, 1.0));
                if matches!(how, How::Opened | How::Printed) {
                    let hints = if how == How::Opened { self.hinted(now) } else { std::mem::take(&mut spots) };
                    search_all.radius = hints.iter().map(|(_, h)| h.around / self.charts[0].small.per).fold(0.0, f64::max) as f32;
                    search_all.near = hints.iter().filter_map(|(i, h)| { let p = &self.parts[*i]; Some(place(self.small_sheet(*i)?, self.charts[p.chart].small.pixel(h.x, h.y), p.from)) }).collect();
                }
                atlas::locate("whole", small, &what, &search_all);
            }
            self.busy = Busy::Whole { at: now, how };
        }
    }
    fn answer(id: &str) -> Vec<atlas::Place> { atlas::places(id).unwrap_or_else(|e| { log(&format!("{id}: {e}")); vec![] }) }

    fn near(&mut self, now: u64) {
        let Busy::Near { at, window, wide } = self.busy else { return };
        self.busy = Busy::No;
        if std::mem::take(&mut self.outdated) { return self.go(now) }
        let chart = self.last.map_or(0, |l| l.chart);
        // As a minimap begins to show less, all it is compared with fits a little worse each time, until something else fits better.
        let was = if self.narrow { self.good } else { self.score };
        let best = Self::answer("near").into_iter().next().filter(|p| p.score >= if window && !self.proven { PROVEN } else if wide { ENOUGH.max(self.good * ALIKE).max(p.runner_up + LEAD) } else if self.away { FOLLOWS.max(was * ALIKE) } else { FOLLOWS.max(was * DROP) }).filter(|p| !wide || self.covered(false, p, at));
        if best.is_none() && self.proven {
            self.read(now, true);
            if self.told_by_print(now, at) { return self.go(now) }
            if self.printed.is_some_and(|p| now < p.2 + HOLDS) || self.track.waits(now) {
                // Also where nothing moves.
                self.reads = true;
                self.changed(at);
                return timer::after("again", READS)
            }
            if self.told_by_tint(now) { return self.go(now) }
        }
        // While he is carried on he need not be looked for further around with every picture.
        if best.is_none() && self.proven && (wide || self.carried && now < self.around + SOON) && self.carry_on(now, at) { return self.go(now) }
        match (best, &self.window) {
            (Some(p), Some(w)) if window => {
                let Some(g) = &self.charts[chart].large else { return };
                let s = Self::seen(chart, g, (w.x, w.y), &p, at);
                self.found(now, s, p.score, true);
            }
            (Some(p), _) => { let s = self.seen_on(false, &p, at); self.found(now, s, p.score, self.proven) }
            (None, _) if !self.proven => {
                self.following = false;
                // On a small map something is soon alike that he is not at, and he may stand where it shows nothing of him.
                if std::mem::take(&mut self.coarse) {
                    if self.reaches() { self.changed(at); return self.seek(now, How::Fine) }
                    if self.may_inside(now) { self.changed(at); return self.seek(now, How::Inside) }
                }
                self.later(now)
            }
            (None, _) if !wide => { self.around = now; self.changed(at); return self.seek(now, How::Wide) }
            // Then everywhere, on a new picture.
            (None, _) => { (self.following, self.proven) = (false, false); self.unknown(); self.changed(at) }
        }
        self.go(now);
    }
    /// The next round of it: with one length of a pixel after the other from afar, and then closer.
    fn from_afar(&self) {
        let Some(f) = &self.fine else { return };
        let cell = (Self::SIZE / SIDE as f32) as f64;
        let (short, far) = (self.lengths(f.inside), if f.inside { &self.inside.far } else { &self.far });
        let search = |per: f64, metres: &[f64], near: Vec<atlas::Place>| atlas::Search { turns: vec![0.0], scales: metres.iter().map(|m| (m * cell / per) as f32).collect(), near, radius: NEAR };
        if let Some(m) = short.get(f.round) { return atlas::locate("whole", &far[f.round], &f.what, &search(self.afar(*m), &[*m], vec![])) }
        let (Some(on), Some(mid)) = (&f.on, &self.charts[0].mid) else { return };
        let near = f.tops.iter().skip((f.round - short.len()) * AT_ONCE).take(AT_ONCE).filter_map(|(_, s)| { let (cut, at) = self.cut(s)?; Some(atlas::Place { sheet: f.tried.iter().position(|t| *t == cut)? as u32, at, scale: 0.0, turn: 0.0, score: 0.0, runner_up: 0.0 }) }).collect();
        // Those of the small map show more ground.
        let longest = short.iter().copied().fold(0.0, f64::max) * 1.05;
        let all = if f.tops.iter().any(|t| t.1.metres > longest) { G::LOOK.metres.to_vec() } else { short };
        atlas::locate("whole", on, &f.what, &search(mid.per, &all, near));
    }
    /// The cut in which this place lies furthest from the edges, and where in it.
    fn cut(&self, s: &Seen) -> Option<(usize, Point)> {
        let at = self.charts[s.chart].mid.as_ref()?.pixel(s.x, s.y);
        let edge = |p: &Part| { let (x, y) = (at.x - p.from.0 as f64, at.y - p.from.1 as f64); x.min(y).min(p.size.0 as f64 - x).min(p.size.1 as f64 - y) };
        let (i, p) = self.cuts.iter().enumerate().filter(|(_, p)| p.chart == s.chart).max_by(|a, b| edge(a.1).total_cmp(&edge(b.1)))?;
        Some((i, Point { x: at.x - p.from.0 as f64, y: at.y - p.from.1 as f64 }))
    }
    /// What that found; nothing yet if it goes on.
    fn fine_found(&mut self, at: u64) -> Option<Vec<atlas::Place>> {
        let mut f = self.fine.take()?;
        let (found, lengths) = (Self::answer("whole"), self.lengths(f.inside));
        let Some(m) = lengths.get(f.round).copied() else {
            f.found.extend(found.into_iter().map(|p| atlas::Place { sheet: f.tried[p.sheet as usize] as u32, ..p }));
            f.round += 1;
            if (f.round - lengths.len()) * AT_ONCE < f.tops.len() { return self.goes_on(f, at) }
            f.found.sort_by(|a, b| b.score.total_cmp(&a.score));
            return Some(self.fine_ends(f));
        };
        let from = if f.inside { self.inside.cuts } else { 0 };
        for p in found {
            let part = &self.cuts[from + p.sheet as usize];
            let Some(from) = self.charts[part.chart].mid.as_ref().map(|g| g.metres(Point { x: part.from.0 as f64, y: part.from.1 as f64 })) else { continue };
            let (x, y) = (from.0 + p.at.x * self.afar(m), from.1 + p.at.y * self.afar(m));
            if self.charts[part.chart].small.covers(x, y, G::LOOK.outer as f64 * m) >= COVERED { f.tops.push((p.score, Seen { chart: part.chart, x, y, at, metres: m })); }
        }
        f.round += 1;
        if f.round == lengths.len() && !self.closer(&mut f) { return Some(self.fine_ends(f)) }
        self.goes_on(f, at)
    }
    /// The best places so far, and the cuts of the map between that they lie on. False if there is nothing to look at from closer.
    fn closer(&self, f: &mut Fine) -> bool {
        f.tops.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut best: Vec<(f32, Seen)> = vec![];
        for (score, s) in std::mem::take(&mut f.tops) {
            if best.len() == CLOSER { break }
            if !best.iter().any(|(_, b)| b.chart == s.chart && b.metres == s.metres && buoy::far(b.x - s.x, b.y - s.y) < G::LOOK.outer as f64 * s.metres / 3.0) { best.push((score, s)); }
        }
        f.tops = best;
        f.tops.append(&mut f.wide);
        for (_, s) in &f.tops { if let Some((cut, _)) = self.cut(s) && !f.tried.contains(&cut) { f.tried.push(cut); } }
        if f.inside { for i in &f.tried { self.plan_cut(*i); } }
        f.on = atlas::Sheets::open(&f.tried.iter().map(|i| format!("cut-{i}.json")).collect::<Vec<_>>()).ok();
        !f.tried.is_empty() && f.on.is_some()
    }
    /// All that was found; after the ground the floors may follow.
    fn fine_ends(&mut self, f: Fine) -> Vec<atlas::Place> {
        let found = f.found.clone();
        self.fine = (!f.inside && self.inside.cuts < self.cuts.len()).then_some(Fine { inside: true, round: 0, tops: vec![], tried: vec![], on: None, wide: vec![], ..f });
        found
    }
    fn goes_inside(&mut self, at: u64) -> bool {
        let Some(f) = self.fine.take() else { return false };
        if self.inside.far.is_empty() {
            let cuts = self.inside.cuts..self.cuts.len();
            for i in cuts.clone() { self.plan_far(i, true); }
            self.inside.far = self.open_far(cuts, true);
        }
        let open = !self.inside.far.is_empty();
        if open { self.goes_on(f, at); }
        open
    }
    fn goes_on(&mut self, f: Fine, at: u64) -> Option<Vec<atlas::Place>> {
        self.fine = Some(f);
        self.busy = Busy::Whole { at, how: How::Fine };
        self.from_afar();
        None
    }
    fn whole(&mut self, now: u64) {
        let Busy::Whole { at, how } = self.busy else { return };
        self.busy = Busy::No;
        if std::mem::take(&mut self.outdated) { self.fine = None; return self.go(now) }
        if matches!(how, How::Back | How::Shown) { return self.beside_found(now, at, how) }
        if how == How::Here { return self.here_found(now, at) }
        if how == How::Below { return self.below_found(now, at) }
        if how == How::Inside { return self.inside_found(now, at) }
        let fine = how == How::Fine;
        if how == How::Printed && !self.pieces.begun() {
            self.changed(at);
            return timer::after("again", SOON as u32);
        }
        if how == How::Printed { return self.printed_found(now, at, Self::answer("whole")) }
        let Some(mut all) = (if fine { self.fine_found(at) } else { Some(Self::answer("whole")) }) else { return };
        if self.only.is_some() { all.retain(|p| self.may(self.seen_on(fine, p, at).chart)); }
        if how == How::All { self.top = all.first().map_or(0.0, |b| b.score); }
        // Where parts lap over each other the same spot is found twice.
        let next = |b: &atlas::Place| {
            let s = self.seen_on(fine, b, at);
            let same = |o: &Seen| (o.chart == s.chart || self.floors(o.chart, s.chart)) && buoy::far(o.x - s.x, o.y - s.y) < G::LOOK.outer as f64 * s.metres / 4.0;
            all.iter().filter(|p| !std::ptr::eq(*p, b)).map(|p| (p, self.seen_on(fine, p, at))).filter(|(_, o)| self.lies(o) >= RIVALS).map(|(p, o)| if same(&o) { p.runner_up } else { p.score }).fold(b.runner_up, f32::max)
        };
        let best = all.iter().find(|b| self.covered(fine, b, at)).filter(|b| b.score >= match how { How::Opened => ENOUGH.max(self.top * ALIKE), How::Fine => G::LEADS.0, _ => ENOUGH });
        let rival = best.map_or(0.0, next);
        let second = all.first().map_or(0.0, next);
        let sure = best.is_some_and(|b| b.score >= rival + if fine { G::LEADS.1 } else { LEAD });
        if how == How::All && self.waits() {
            // The map that he is on may be the one that still comes, and another one that looks like it would be a wrong place.
            self.changed(at);
            return timer::after("again", SOON as u32);
        }
        let along = best.filter(|_| how == How::All).map(|b| {
            let s = self.seen_on(fine, b, at);
            let times = self.maybe[self.others as usize].map_or(0, |(old, times)| {
                let way = buoy::far(s.x - old.x, s.y - old.y);
                if old.chart != s.chart || way > SPEED * (at - old.at) as f64 / 1000.0 + SLACK { 0 } else { times + (way >= MOVED) as u32 }
            });
            // As long as he stands, what is compared stays the same.
            match self.maybe[self.others as usize] { Some((old, before)) if times > 0 && times == before => (old, times), _ => (s, times) }
        });
        if how == How::All { self.maybe[self.others as usize] = along; }
        match best.filter(|_| sure || along.is_some_and(|a| a.1 >= MOVES)) {
            Some(p) => {
                (self.fine, self.coarse) = (None, !fine);
                let mut s = self.seen_on(fine, p, at);
                self.or = all.iter().filter(|o| o.score >= p.score - LEAD).map(|o| self.seen_on(fine, o, at)).filter(|o| self.floors(o.chart, s.chart) && buoy::far(o.x - s.x, o.y - s.y) < G::LOOK.outer as f64 * s.metres / 4.0).map(|o| o.chart).collect();
                // Of floors that look the same he is on the one that was open.
                let open: Vec<usize> = std::iter::once(s.chart).chain(self.or.iter().copied()).filter(|c| self.big.hints(now).iter().any(|h| h.chart == *c)).collect();
                if let [one] = open[..] { s.chart = one; self.or.clear(); }
                self.found(now, s, p.score, self.charts[s.chart].large.is_none());
                // The large map is asked at once, not only when he moves.
                if !self.proven { self.changed(at); }
                timer::after("rest", REST);
            }
            None if how == How::All && !self.hinted(now).is_empty() => return self.seek(now, How::Opened),
            None if !fine && self.worth(how, &all, at) => return self.seek(now, How::Fine),
            None if fine && self.goes_inside(at) => return,
            None => {
                if self.fails == 0 && let Some(b) = all.first() { let s = self.seen_on(fine, b, at); log(&format!("nowhere: at best {:.2} on {} at {:.0} {:.0}, the next {:.2}, {:.0} % ground", b.score, self.charts[s.chart].id, s.x, s.y, second, self.ground * 100.0)); }
                if self.may_inside(now) { self.changed(now); return self.seek(now, How::Inside) }
                self.nowhere(now);
            }
        }
        self.go(now);
    }

    /// Keeps the best places of the small map, where none led, to be looked at from closer. False if that cannot be done.
    fn worth(&mut self, how: How, all: &[atlas::Place], at: u64) -> bool {
        self.wide = if how == How::All { all.iter().filter(|p| p.score >= WORTH && self.covered(false, p, at)).take(AT_ONCE).map(|p| (p.score, self.seen_on(false, p, at))).collect() } else { vec![] };
        let reaches = self.reaches();
        if !reaches { self.wide.clear(); }
        reaches
    }
    fn nowhere(&mut self, now: u64) {
        self.later(now);
        self.watch_open(now, true);
    }

    /// On the large map it is certain at once, if it leads all others there.
    fn beside_found(&mut self, now: u64, at: u64, how: How) {
        let window = if how == How::Back { &self.back } else { &self.shown };
        let first = Self::answer("whole").into_iter().next();
        let best = window.as_ref().and_then(|w| {
            let c = &self.charts[w.chart];
            let p = first.as_ref().filter(|p| p.score >= PROVEN && p.score >= p.runner_up + LEAD)?;
            let s = Self::seen(w.chart, c.large.as_ref()?, (w.x, w.y), p, at);
            (self.lies(&s) >= COVERED).then_some((s, p.score))
        });
        let Some((s, score)) = best else {
            if how == How::Back && self.fails == 0 && let Some(p) = &first { log(&format!("not around the last place: at best {:.2}, the next {:.2}", p.score, p.runner_up)); }
            if how == How::Back { self.up = !self.up; }
            return self.seek(now, if how == How::Back { How::Shown } else { How::All })
        };
        self.window = if how == How::Back { self.back.take() } else { self.shown.take() };
        self.or.clear();
        self.found(now, s, score, true);
        timer::after("rest", REST);
        self.go(now);
    }

    /// Such a search is not for free, and there may be places that no map shows.
    fn later(&mut self, now: u64) {
        // What was taken for the arrow may be something else, and the real one a little further in.
        if !G::PHONE.is_empty() && touch() { self.slide_in(ASIDE); }
        self.reads = true;
        self.unknown();
        self.fails += 1;
        // What has moved along once has to do so again.
        if self.maybe[self.others as usize].is_none_or(|m| m.1 == 0) { self.others = G::IN_TURN && !self.others && G::LOOK.metres.len() > G::LOOK.first; }
        let took = now.saturating_sub(self.began) * if self.fails < 3 { PAUSES.0 } else { PAUSES.1 };
        let wait = (250 << self.fails.min(5)).max(took.min(LONGEST));
        self.wait = now + wait;
        self.soon = now + SOON;
        self.changed(now);
        timer::after("again", if self.backs() { wait.min(SOON) } else { wait } as u32);
    }

    /// What the game prints now. A line that cannot be read, on bright ground, tells nothing, and neither does one that is not there.
    /// Its picture is not kept: nobody can tell what else a game may print there one day.
    fn read(&mut self, now: u64, must: bool) {
        let every = if self.prints.is_none() && touch() { SEEKS } else if must || self.track.waits(now) { EVERY as u64 } else { CHECKS };
        let Some(line) = G::PRINTED.filter(|_| now >= self.tried + every) else { return };
        self.tried = now;
        let shapes = self.shapes.get_or_insert_with(|| line.shapes());
        let known = [self.printed, self.sure.map(|s| (s.x, s.y, s.at))].into_iter().flatten().max_by_key(|p| p.2);
        let near = known.map(|(x, y, at)| (x, y, SPEED * now.saturating_sub(at) as f64 / 1000.0 + SLACK));
        let Some(f) = capture::look(line.area()) else { return };
        let (w, h) = f.size();
        // How far the interface keeps away from the side of a phone the arrow tells to a few pixels; the print itself says it better.
        let lies = self.prints.unwrap_or(if touch() { line.about() } else { line.lies() });
        let gray = f.read(Cut { x: 0, y: 0, w, h }, printed::SIZE, capture::Format::Gray8);
        // Read once each time, alone or together with those before that could not be.
        let gray = self.mean.add(now, &gray).unwrap_or(gray);
        let read = line.read_about(shapes, &gray, near, lies);
        if read.is_some() { self.mean.clear(); }
        match read {
            None => self.tally.unread(shapes.missed),
            Some(((x, y, z), lies)) => {
                if !lies.dated && self.prints.is_none() { self.prints = Some(lies); }
                let than = self.track.at();
                match self.track.check(now, x, y) {
                    Ok(()) => { if let Some(z) = z { self.height.read(now, z); } self.tally.taken(); let before = self.printed.replace((x, y, now)); self.alone = (!self.following).then(|| self.alone.filter(|_| before.is_some_and(|b| now < b.2 + HOLDS)).map_or((now, 1), |(from, n)| (from, n + 1))); }
                    Err(why) => if let Some(l) = self.tally.not(now, Some(why), (x, y), than) { log(&l); }
                }
            }
        }
        if let Some(l) = self.tally.sum(now, false) { log(&l); }
    }
    fn printed_at(&self, at: u64) -> Option<(f64, f64)> { self.printed.filter(|p| p.2 >= at).map(|p| (p.0, p.1)) }
    fn printed_spots(&self, now: u64) -> Vec<Spot> {
        let Some((x, y)) = self.printed_at(now) else { return vec![] };
        (0..self.charts.len()).filter(|c| self.charts[*c].small.covers(x, y, SLACK) > 0.0).map(|chart| Spot { chart, x, y, around: PRINTS }).collect()
    }
    /// Only which chart it is on has to be found out.
    fn printed_found(&mut self, now: u64, at: u64, all: Vec<atlas::Place>) {
        let of = |p: &atlas::Place| self.seen_on(false, p, at);
        let best = all.first().map(|b| (of(b), b.score));
        let rival = best.map_or(0.0, |(s, _)| all.iter().filter(|p| of(p).chart != s.chart).map(|p| p.score).fold(0.0, f32::max));
        if let Some((s, score)) = best.filter(|b| b.1 >= PICTURE && b.1 >= rival + LEAD) {
            self.following = false;
            self.or.clear();
            self.found(now, s, score, true);
            timer::after("rest", REST);
        } else if self.lay_below(now, at) {
            self.changed(at);
            return self.seek(now, How::Below);
        } else if self.printed_alone(now, at) { return }
        self.go(now);
    }
    /// The minimap is like no chart there. True if that is all for now: where only one chart has the place, nothing is looked for everywhere,
    /// which takes longer than a reading holds and finds what looks alike elsewhere. The next readings tell whether the line was read right.
    pub(crate) fn printed_alone(&mut self, now: u64, at: u64) -> bool {
        if self.told_by_print(now, at) { return false }
        if self.only_chart(at).is_some() {
            self.unknown();
            self.reads = true;
            self.changed(at);
            timer::after("again", READS);
            return true
        }
        self.changed(at);
        self.seek(now, if self.backs() { How::Back } else { How::All });
        false
    }
    /// The chart of the ground that has the printed place, if no other has it.
    fn only_chart(&self, at: u64) -> Option<usize> {
        let mut all = self.printed_spots(at).into_iter().filter(|s| s.chart < self.inside.outside && self.may(s.chart));
        all.next().filter(|_| all.next().is_none()).map(|s| s.chart)
    }
    /// Where the minimap tells nothing the chart is the last one, as long as he can have walked there, or the one that was opened there, or
    /// after a while the only one that has the place.
    fn told_by_print(&mut self, now: u64, at: u64) -> bool {
        let Some((x, y)) = self.printed_at(at) else { return false };
        let walked = self.sure.filter(|s| buoy::far(s.x - x, s.y - y) <= (SPEED * at.saturating_sub(s.at) as f64 / 1000.0 + SLACK).min(STAYS)).map(|s| (s.chart, s.metres));
        let opened = || self.big.hints(now).iter().find(|h| buoy::far(h.x - x, h.y - y) <= h.around.min(AROUND)).map(|h| (h.chart, G::LOOK.metres[0]));
        let only = || self.alone.filter(|a| a.1 >= ALONE.0 && at >= a.0 + ALONE.1).and_then(|_| self.only_chart(at)).map(|chart| (chart, G::LOOK.metres[0]));
        let Some((chart, metres)) = walked.or_else(opened).or_else(only) else { return false };
        let (good, score) = (self.good, self.score);
        self.tell(now, Seen { chart, x, y, at, metres }, 1.0, true);
        (self.good, self.score) = (good, score);
        self.reads = true;
        true
    }

    /// Not brighter or darker, but of another colour: on a new picture, close to where he was. On floors brightness was always enough.
    /// Once he is lost it is looked for further around the last place that was certain, or what the opened map showed, and has to lead there.
    fn told_by_tint(&mut self, now: u64) -> bool {
        let Some(tint) = &G::LOOK.tint else { return false };
        let walked = |s: Seen, from: u64| (s, (SPEED * now.saturating_sub(from) as f64 / 1000.0 + SLACK).min(AROUND));
        // As long as no change was heard he has stood still.
        let near = if self.following { self.last.map(|l| walked(l, l.at.max(self.moved.saturating_sub(2 * EVERY as u64)))) } else {
            let hint = || self.big.hints(now).pop().map(|h| (Seen { chart: h.chart, x: h.x, y: h.y, at: now, metres: G::LOOK.metres[0] }, h.around.min(AROUND)));
            self.sure.map(|s| walked(s, s.at)).or_else(hint)
        };
        let Some((l, radius)) = near.filter(|(l, _)| l.chart < self.inside.outside && self.may(l.chart) && (self.following || now >= self.tints)) else { return false };
        if !self.following { self.tints = now + TINTS; }
        let Some((_, frame, turn)) = self.arrow() else { return false };
        let cells = cells(&frame, &G::LOOK);
        let lit = cells.lit.clone();
        let Some(what) = patch(&cells.whole(), &G::LOOK, 0.0) else { return false };
        let shown = tint::Shown::of(&frame, tint, &what.mask);
        if !shown.tells() { return false }
        if !self.tint.as_ref().is_some_and(|t| t.serves(l.chart, l.x, l.y)) && let Some(g) = &self.charts[l.chart].large {
            self.tint = Some(tint::Ground::around(l.chart, g, (l.x, l.y), tint.of, &|f| store::file(f).ok()));
        }
        let Some(p) = self.tint.as_ref().and_then(|t| t.find(&shown, (l.x, l.y), radius, G::LOOK.metres, Self::SIZE as f64, tint.gain)) else { return false };
        let s = Seen { x: p.x, y: p.y, at: now, metres: p.metres, ..l };
        if !self.following {
            let is = |(score, lead): (f32, f32)| p.score >= score && p.score >= p.rival + lead;
            if !is(TINTED[1]) { return false }
            let along = self.tinted.replace(s).is_some_and(|t| { let way = buoy::far(t.x - s.x, t.y - s.y); way >= MOVED && way <= SPEED * now.saturating_sub(t.at) as f64 / 1000.0 + SLACK });
            if !is(TINTED[0]) && !along { return false }
            log(&format!("again by colour: {:.2} on {} at {:.0} {:.0}, the next {:.2}", p.score, self.charts[s.chart].id, s.x, s.y, p.rival));
            self.or.clear();
        }
        self.shot = Some(carry::Shot::of(&frame, lit));
        (self.tinted, self.stale) = (None, false);
        self.turn = turn;
        self.tell(now, s, p.score, true);
        // Brightness, which has just told nothing, has to be as good as `PROVEN` before it counts again, near him and further around.
        (self.good, self.score) = (PROVEN / ALIKE, PROVEN / DROP);
        true
    }

    fn floors(&self, a: usize, b: usize) -> bool { a != b && self.charts[a].world() == self.charts[b].world() }

    fn seen(chart: usize, on: &Grid, from: (u32, u32), p: &atlas::Place, at: u64) -> Seen {
        let (x, y) = on.metres(Point { x: p.at.x + from.0 as f64, y: p.at.y + from.1 as f64 });
        Seen { chart, x, y, at, metres: p.scale * on.per * (SIDE as f32 / Self::SIZE) as f64 }
    }
    fn seen_on(&self, fine: bool, p: &atlas::Place, at: u64) -> Seen {
        let i = if fine { p.sheet as usize } else { self.pieces.there[p.sheet as usize] };
        let part = &if fine { &self.cuts } else { &self.parts }[i];
        let c = &self.charts[part.chart];
        Self::seen(part.chart, c.mid.as_ref().filter(|_| fine).unwrap_or(&c.small), part.from, p, at)
    }

    /// On the small maps.
    fn covered(&self, fine: bool, p: &atlas::Place, at: u64) -> bool {
        let s = self.seen_on(fine, p, at);
        self.charts[s.chart].has(s.x, s.y) && self.lies(&s) >= COVERED
    }
    /// How much of the minimap lies on the map there.
    fn lies(&self, s: &Seen) -> f64 { self.charts[s.chart].small.covers(s.x, s.y, G::LOOK.outer as f64 * s.metres) }
    fn found(&mut self, now: u64, s: Seen, score: f32, mut proven: bool) {
        if let Some((x, y, at)) = self.printed.filter(|p| s.at.abs_diff(p.2) <= HOLDS) {
            let (off, walked) = (buoy::far(x - s.x, y - s.y), SPEED * s.at.abs_diff(at) as f64 / 1000.0);
            if off > OTHER + walked {
                if let Some(l) = self.tally.not(now, None, (x, y), Some((s.x, s.y))) { log(&l); }
                (self.following, self.proven) = (false, false);
                return self.later(now);
            }
            if proven && at == s.at { self.tally.both(off); }
            // What the game prints in the same picture proves a place on the ground as the large map does, which may still be on its way: but
            // where several charts have that place, or for a floor, only the large map tells which it is.
            proven |= s.at.abs_diff(at) <= EVERY as u64 && off <= PRINTS && self.only_chart(at) == Some(s.chart);
        }
        self.reads = false;
        // A place that is no better than that stands against nothing the game prints: on ground that shows little it drifts.
        if proven && score >= PROVEN { self.track.begin(s.at, s.x, s.y); }
        self.tell(now, s, score, proven);
    }
    /// Going up or down changes nothing on the minimap.
    fn rises(&mut self, now: u64) {
        if self.busy != Busy::No || now < self.tried + CHECKS { return }
        let (Some(l), Some(t)) = (self.last.filter(|_| self.following && self.proven), self.told) else { return };
        self.read(now, false);
        if self.height.at(now) != t.2 { self.publish(now, l, if self.carried { UNSURE } else { self.score }); }
    }
    fn tell(&mut self, now: u64, s: Seen, score: f32, proven: bool) {
        self.away = false;
        if !self.following { self.came = now; }
        (self.last, self.following, self.proven, self.maybe, self.good, self.score) = (Some(s), true, proven, [None; 2], if self.following { score.max(self.good - FADES) } else { score }, score);
        self.carried = false;
        if proven { (self.sure, self.carry, self.up) = (Some(s), self.shot.clone().map(|shot| carry::Carry::from(shot, s.x, s.y)), false); }
        self.follow(s);
        if !proven { return }
        // A sign on the arrow moves what is read of it for a moment: it follows slowly.
        self.point = Some(self.point.map_or(self.spot, |p| (p.0 + (self.spot.0 - p.0) / 4.0, p.1 + (self.spot.1 - p.1) / 4.0)));
        if self.sided && self.home != self.aside { self.home = self.aside; keep(SIDES, format!("{:.1}", self.home).as_bytes()); }
        self.lies_here(now, s);
        (self.back, self.shown) = (None, None);
        (self.fails, self.wait) = (0, 0);
        self.watch_open(now, false);
        self.big.over();
        self.publish(now, s, score);
    }
    /// How far the place may be off that is only carried on, in metres.
    fn doubt(&self) -> f64 { self.carry.as_ref().filter(|_| self.carried).map_or(0.0, |c| c.off) }
    /// The map tells nothing: by how much the minimap itself has moved since the last look. That is no certain place, and any that the map
    /// tells takes its place. Not once the minimap was gone, for then he may be elsewhere.
    fn carry_on(&mut self, now: u64, at: u64) -> bool {
        let (Some(l), Some(shot), false) = (self.last.filter(|l| l.chart < self.inside.outside), &self.shot, self.away) else { return false };
        let per = l.metres * (Self::SIZE / SIDE as f32) as f64;
        let most = (SPEED * at.saturating_sub(l.at) as f64 / 1000.0 + SLACK).min(CARRIED);
        let Some((x, y)) = self.carry.as_mut().and_then(|c| c.on(shot, &carry::ground(G::LOOK.inner / G::LOOK.outer), per, most)) else { return false };
        if !std::mem::replace(&mut self.carried, true) { log(&format!("carried on from {:.0} {:.0} on {}", l.x, l.y, self.charts[l.chart].id)); }
        let s = Seen { x, y, at, ..l };
        (self.last, self.good, self.score) = (Some(s), PROVEN / ALIKE, PROVEN / DROP);
        self.follow(s);
        self.publish(now, s, UNSURE);
        true
    }
    fn publish(&mut self, now: u64, s: Seen, score: f32) {
        let high = self.height.at(now);
        let turned = |from: f32| ((from - self.turn + 540.0).rem_euclid(360.0) - 180.0).abs();
        if self.told.is_some_and(|(t, turn, z)| z == high && t.chart == s.chart && buoy::far(t.x - s.x, t.y - s.y) < 0.05 && turned(turn) < 0.5) { return }
        self.told = Some((s, self.turn, high));
        let c = &self.charts[s.chart];
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let mut fact = json::json!({ "chart": c.known(), "floor": c.floor, "or": self.or.iter().map(|o| self.charts[*o].known()).filter(|o| *o != c.known()).collect::<Vec<_>>(), "x": round(s.x), "y": round(s.y), "turn": round(self.turn as f64), "sure": round(score as f64) });
        if !c.known.is_empty() && c.told() { fact["on"] = c.id.as_str().into(); }
        if let Some(z) = high { fact["z"] = z.into(); }
        if self.carried { fact["off"] = round(self.doubt() + SLACK).into(); }
        if let Err(e) = facts::publish("position@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        overlay::view("minimap", c.known(), Self::minimap(self.form), true, Point { x: s.x, y: s.y }, s.metres * 1440.0 / Self::forms()[self.form].2 as f64, 0.0);
        self.walk(true);
    }
    /// Whether the minimap is there, though nobody may know what it shows.
    fn stands(&mut self, minimap: &capture::Frame) {
        if self.told.is_some() || arrow::within(minimap, &G::LOOK) {
            if std::mem::take(&mut self.bare) { timer::cancel("bare"); }
            self.stirs += std::mem::take(&mut self.stirred) as u32;
            if self.stirs >= STIRS { self.walk(true); }
        } else if !std::mem::replace(&mut self.bare, true) { timer::after("bare", BLIND); }
    }
    fn walk(&mut self, on: bool) {
        if !on { (self.stirs, self.bare) = (0, false); timer::cancel("bare"); }
        if on == std::mem::replace(&mut self.walks, on) { return }
        if let Err(e) = facts::publish("walking@1", on.then_some("{}"), false) { log(&format!("publish: {e}")); }
    }
    /// Whether he is looked for around the last certain place before everywhere.
    pub(crate) fn backs(&self) -> bool { self.narrow || G::BACK }
    fn may(&self, chart: usize) -> bool { self.only.as_ref().is_none_or(|o| o.contains(&chart)) }
    fn forget(&mut self, now: u64) {
        (self.following, self.proven, self.last, self.maybe) = (false, false, None, [None; 2]);
        (self.sure, self.back, self.carry) = (None, None, None);
        (self.fails, self.wait) = (0, 0);
        self.outdated = self.busy != Busy::No;
        self.unknown();
        self.changed(now);
        self.go(now);
    }
    fn unknown(&mut self) {
        self.blind = false;
        timer::cancel("blind");
        self.carried = false;
        if self.told.take().is_none() { return }
        if let Err(e) = facts::publish("position@1", None, false) { log(&format!("publish: {e}")); }
        overlay::end_view("minimap");
    }
}

/// The minimap in cells: which of them are signs, how bright they are, and which lie in the sector of light and under the cover.
struct Cells { sign: Vec<bool>, light: Vec<i32>, lit: Option<Vec<bool>>, veiled: Option<Vec<bool>> }
impl Cells {
    /// With the sector and the cover taken for ground.
    fn whole(self) -> Cells { Cells { lit: None, veiled: None, ..self } }
}
fn cells(minimap: &capture::Frame, look: &Look) -> Cells {
    let (w, h) = minimap.size();
    let px = minimap.read(Cut { x: 0, y: 0, w, h }, (SIDE, SIDE), capture::Format::Rgba8);
    let px: Vec<[i32; 3]> = px.chunks_exact(4).map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect();
    let sign: Vec<bool> = px.iter().map(|&p| (look.sign)(p)).collect();
    let light: Vec<i32> = px.iter().map(|&p| (look.light)(p).clamp(0, 255)).collect();
    let lit = look.sector.and_then(|wide| sight::lit(&light, &sign, wide));
    let veiled = look.veil.and_then(|veil| sight::veiled(&px, veil));
    Cells { sign, light, lit, veiled }
}

/// The minimap in grey, without the arrow, the rim and the signs on it, and without what is on no map where that leaves as much of the
/// ground as where the place is printed, or as `left` if that is less, and `SEEN` at least: with less, what is left is soon like some other place. That is the sector and the cover, or the sector
/// alone where the cover would take too much: so much of one dark blue is the sea, which the map has in that colour too.
/// None if the signs leave less of the ground than `left`. Around them it is left out as well, two cells wide or as many as can be.
fn patch(Cells { sign, light, lit, veiled }: &Cells, look: &Look, left: f32) -> Option<atlas::Patch> {
    let n = SIDE as usize;
    let (half, inner) = (SIDE as f32 / 2.0, look.inner / look.outer);
    let ground: Vec<bool> = (0..n * n).map(|i| (inner..0.98).contains(&(((i % n) as f32 + 0.5 - half) / half).hypot(((i / n) as f32 + 0.5 - half) / half))).collect();
    let all = ground.iter().filter(|g| **g).count() as f32;
    let masked = |hidden: &dyn Fn(usize) -> bool, least: f32| [2, 1, 0].into_iter().find_map(|wide: usize| {
        let near = |i: usize| i.saturating_sub(wide)..(i + wide + 1).min(n);
        let mask: Vec<u8> = (0..n * n).map(|i| if ground[i] && !hidden(i) && !near(i / n).any(|y| near(i % n).any(|x| sign[y * n + x])) { 255 } else { 0 }).collect();
        (mask.iter().filter(|m| **m > 0).count() as f32 >= all * least).then_some(mask)
    });
    let (least, sector) = (left.min(LEFT).max(SEEN), |i: usize| lit.as_ref().is_some_and(|l| l[i]));
    let both = veiled.as_ref().and_then(|v| masked(&|i: usize| v[i] || sector(i), least));
    let mask = both.or_else(|| lit.as_ref().and_then(|_| masked(&sector, least))).or_else(|| masked(&|_| false, left))?;
    let mut gray = light.clone();
    if let Some(times) = look.lines {
        gray = (0..n * n).map(|i| {
            let (x, y) = (i % n, i / n);
            let around: Vec<i32> = (y.saturating_sub(3)..(y + 4).min(n)).flat_map(|y| (x.saturating_sub(3)..(x + 4).min(n)).map(move |x| y * n + x)).filter(|j| !sign[*j]).map(|j| gray[j]).collect();
            ((gray[i] - around.iter().sum::<i32>() / around.len().max(1) as i32) * times).clamp(0, 255)
        }).collect();
    }
    let gray = gray.into_iter().map(|g| g as u8).collect();
    Some(atlas::Patch { side: SIDE, gray, mask })
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(171.0, 160.0, 1.0)], outer: 113.0, inner: 34.0, metres: &[1.0], first: 1,
        sign: |[r, g, b]| r.min(g).min(b) >= 200, left: 0.7, light, lines: None, tint: None,
        veil: Some(|[r, _, b]| b - r >= 10 && b <= 64), sector: Some((48.0, 93.0)),
        arrow: Arrow { shapes: &[], reach: 30.0, within: None },
        open: Open { part: [0.0; 4], beside: None, metres: (1.0, 1.0), ground: None },
    };
    /// Ground with so many of its rows under the cover, from the top.
    fn covered(rows: usize) -> Cells {
        let n = SIDE as usize;
        let px: Vec<[i32; 3]> = (0..n * n).map(|i| if i / n < rows { [15, 28, 40] } else { let l = 90 + ((i % n) as i32 * 7 + (i / n) as i32 * 13) % 40; [l, l, l] }).collect();
        Cells { sign: px.iter().map(|p| (LOOK.sign)(*p)).collect(), light: px.iter().map(|p| light(*p)).collect(), lit: None, veiled: LOOK.veil.and_then(|veil| sight::veiled(&px, veil)) }
    }
    fn compared(c: &Cells, left: f32) -> Option<(usize, usize)> {
        let n = SIDE as usize;
        let mask = patch(c, &LOOK, left)?.mask;
        Some((mask[..n * 30].iter().filter(|m| **m > 0).count(), mask[n * 60..].iter().filter(|m| **m > 0).count()))
    }
    #[test]
    fn what_is_on_no_map_is_compared_only_where_it_leaves_too_little() {
        // A third under the cover: the rest is compared. In a search everywhere all of it is.
        let (above, below) = compared(&covered(36), 0.0).unwrap();
        assert!(above == 0 && below > 1500, "{above} {below}");
        assert!(compared(&covered(36).whole(), LOOK.left).is_some_and(|(above, _)| above > 500));
        // A thin strip of the cover takes little, and so does the sector of light.
        assert!(compared(&covered(8), LOOK.left).is_some_and(|(above, below)| above > 300 && below > 1500));
        let mut lit = covered(0);
        lit.lit = Some((0..(SIDE * SIDE) as usize).map(|i| i / SIDE as usize >= 60).collect());
        assert_eq!(compared(&lit, 0.0).unwrap().1, 0);
        // All but a strip under it: what is left is like many places, so all of it is compared as before, and is like none.
        let (above, below) = compared(&covered(86), 0.0).unwrap();
        assert!(above > 500 && below > 1500, "{above} {below}");
        // Where the cover takes too much the sector is still left out, alone.
        let mut both = covered(86);
        both.lit = Some((0..(SIDE * SIDE) as usize).map(|i| i % SIDE as usize >= 70).collect());
        let n = SIDE as usize;
        let mask = patch(&both, &LOOK, 0.0).unwrap().mask;
        assert!(mask[..n * 30].iter().any(|m| *m > 0) && (0..n * n).all(|i| i % n < 70 || mask[i] == 0));
        // A game that has neither compares everything.
        assert!(compared(&Cells { veiled: None, ..covered(36) }, LOOK.left).is_some_and(|(above, _)| above > 500));
    }
}
