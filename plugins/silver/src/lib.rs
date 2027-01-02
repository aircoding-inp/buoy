//! 《白银之城》: tells the others where the player is and what is still to be collected, both read from the
//! minimap, and where the open map stands.
//!
//! All charts share one frame, metres from the top left of the city's map; the sewers lie in it where they lie below the
//! streets. The map is a player's work: the host fetches it from its author, and what others want to know of it is made here.
mod arrow;
mod his;
mod inside;
mod known;
mod map;
mod places;
mod rim;
mod signs;

use arrow::Arrow;
use who::{WAITS, Who};
use his::His;
use inside::{Inside, UNSURE_MS};
use known::Known;
use rim::Rim;
use signs::Signs;
use buoy::{Area, Corner, Cut, Event, Point, Settings, atlas, capture, facts, json, log, overlay, store, timer, touch};
use std::collections::BTreeSet;

const WALKING: &str = "silver:walking";
const MAP: &str = "silver:map";
/// What the map's scripts come to: made once for each version of them and of this plugin.
const PLACES: &str = "places.json";
const PHOTOS: &str = "photos.txt";
const SCRIPTS: [&str; 3] = ["map/data.js", "map/indoor-data.js", "map/surface-routes.js"];
/// Kept: of which kinds the game is known to show signs.
const SHOWN: &str = "shown";
/// Kept for each account: where there was no sign though there should have been one, and which ground was looked at.
const EMPTY: &str = "empty";
const KNOWN: &str = "known";

/// The minimap with all of its rim, in a picture 1440 high: its top left, and how large it is drawn. All other lengths are those of the
/// PC, where it is as large as here in every size of the picture; the phone has the same one, only larger. Measured on ten places.
#[derive(Clone, Copy)]
struct Minimap { x: f32, y: f32, size: f32 }
const ON_PC: Minimap = Minimap { x: 125.0, y: 60.0, size: 1.0 };
const ON_PHONE: Minimap = Minimap { x: 221.1, y: 74.5, size: 1.25 };
/// Where the player's number stands, on a PC and on a phone.
const WHO: &[Who] = &[Who { corner: Corner::BottomLeft, x: 36.0, y: 20.0, long: 10 }, Who { corner: Corner::BottomLeft, x: 98.0, y: 25.0, long: 10 }];
impl Minimap {
    fn square(&self, inside: f32, side: f32) -> Area {
        let [x, y, w] = [self.x + inside * self.size, self.y + inside * self.size, side * self.size].map(|v| v / 1440.0);
        Area { origin: Corner::TopLeft, x, y, w, h: w }
    }
    fn around(&self) -> Area { self.square(0.0, rim::SIDE as f32) }
    /// A square around the disc.
    fn map(&self) -> Area { self.square(INSIDE, MINIMAP_PX) }
    /// The disc without its rim, around the same middle.
    fn disc(&self) -> Area { self.square(28.0, 204.0) }
}
const MINIMAP_PX: f32 = 212.0;
const INSIDE: f32 = 24.0;
/// From the middle of that square to the point that the arrow turns around, and the minimap too if it turns; in its pixels.
const ASIDE: (f64, f64) = (-1.26, 0.48);
/// Half of that square, for lengths as parts of the way from its middle to its edge.
const HALF: f64 = MINIMAP_PX as f64 / 2.0;
const EVERY: u32 = 100;

/// The picture searched for: cells across, and which of them show the map, as parts of the way from the middle to the edge.
/// Not those either that are close to the four letters on the rim.
const SIDE: u32 = 96;
const SHOWS: std::ops::Range<f32> = 0.21..0.93;
const LETTER: f32 = 0.16;
const WHITE: i32 = 236;

/// `x`, `y`: its top left, `per`: metres in a pixel of the sheet, `sight`: metres in a pixel of the minimap there. `drawn`: from where to
/// where there is anything on it, in metres of the city: left, top, right, bottom.
struct Chart { file: &'static str, name: &'static str, floor: &'static str, x: f64, y: f64, per: f64, sight: f64, drawn: [f64; 4] }
const fn sewer(file: &'static str, name: &'static str, floor: &'static str, x: f64, y: f64, drawn: [f64; 4]) -> Chart {
    Chart { file, name, floor, x, y, per: 0.2, sight: 0.107_08, drawn }
}
const TOWER: [f64; 4] = [788.0, 882.0, 1345.0, 1282.0];
const CHARTS: [Chart; 8] = [
    Chart { file: "map/city.webp", name: "surface", floor: "", x: 0.0, y: 0.0, per: 0.390_625, sight: 0.401_05, drawn: [0.0, 0.0, 2400.0, 1600.0] },
    sewer("sheets/11601.json", "tower-b1", "B1", 759.07, 765.65, TOWER),
    sewer("sheets/11602.json", "tower-b2", "B2", 759.07, 765.65, TOWER),
    sewer("sheets/11603.json", "tower-b3", "B3", 759.07, 765.65, TOWER),
    sewer("sheets/11604.json", "tower-b4", "B4", 759.07, 765.65, TOWER),
    sewer("sheets/11701.json", "church-south-b1", "B1", 1513.07, 843.35, [1527.0, 887.0, 1704.0, 1019.0]),
    sewer("sheets/11801.json", "church-north-b1", "B1", 1757.47, 61.35, [1799.0, 222.0, 1919.0, 528.0]),
    sewer("sheets/11901.json", "meadow-b1", "B1", 818.68, 192.45, [896.0, 239.0, 1354.0, 387.0]),
];
/// The minimap shows the city in one size and all sewers in another: each of these is searched on its own.
const KINDS: [(&str, std::ops::Range<usize>); 2] = [("city", 0..1), ("sewers", 1..CHARTS.len())];
fn kind(chart: usize) -> usize { (chart >= KINDS[1].1.start) as usize }
/// A cell with more than this between its strongest and its weakest colour is coloured. The city is painted: of its minimap 28 % and more
/// is coloured at every one of 6745 places where something lies or close to it, by the sheet, 16 % if that is half as bright; 30 % and
/// more on the pictures of seven players. Plans of single buildings, which no sheet has, are grey: 9 % at most. Most of the sewers are
/// too, but not all, so of what is coloured nothing can be said.
const COLOURED: i32 = 12;
const GREY: f32 = 0.15;
/// The kinds of chart that a picture can be of.
fn kinds(coloured: f32) -> std::ops::Range<usize> { (coloured < GREY) as usize..KINDS.len() }
/// So many places with the north up, one after the other, and the player has the minimap that does not turn.
const FIXED: u32 = 20;
/// The directions that may be up. Without clear wings the north may be any of the four letters; but it is where it always was if the
/// minimap does not turn. What looked like the north was something else if he is found nowhere with it.
fn turns(up: &rim::Turned, fails: u32, fixed: u32) -> Vec<f32> {
    let quarters = |n: usize| (0..n).map(|q| (up.turn + 90.0 * q as f32) % 360.0).collect();
    match (fails, up.clear) {
        (0, true) => quarters(1),
        (0, false) if fixed >= FIXED && ((up.turn + 45.0) % 90.0 - 45.0).abs() < 0.2 => vec![0.0],
        _ => quarters(4),
    }
}

impl Chart {
    /// Sheet pixels for a cell of the picture searched for.
    fn scale(&self) -> f32 { (self.sight / self.per) as f32 * MINIMAP_PX / SIDE as f32 }
    /// The way from the middle of the square to the player, in metres, while that direction points up.
    fn aside(&self, turn: f32) -> (f64, f64) { turned((ASIDE.0 * self.sight, ASIDE.1 * self.sight), turn) }
    /// About there on the sheet lies the middle of the square while the player stands at (x, y).
    fn place(&self, sheet: usize, x: f64, y: f64, turn: f32) -> atlas::Place {
        let (dx, dy) = self.aside(turn);
        let at = Point { x: (x - self.x - dx) / self.per, y: (y - self.y - dy) / self.per };
        atlas::Place { sheet: sheet as u32, at, scale: 0.0, turn, score: 0.0, runner_up: 0.0 }
    }
    /// Where he stands if the middle lies there.
    fn in_metres(&self, p: Point, turn: f32) -> (f64, f64) {
        let (dx, dy) = self.aside(turn);
        (self.x + p.x * self.per + dx, self.y + p.y * self.per + dy)
    }
    /// Nobody stands where nothing is drawn; a dark room looks like that nothing.
    fn has(&self, x: f64, y: f64) -> bool { let [l, t, r, b] = self.drawn; (l..=r).contains(&x) && (t..=b).contains(&y) }
}

/// Clockwise by so many degrees; y grows downwards.
fn turned((x, y): (f64, f64), by: f32) -> (f64, f64) {
    let (s, c) = (by as f64).to_radians().sin_cos();
    (x * c - y * s, x * s + y * c)
}
fn apart(a: f32, b: f32) -> f32 { ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs() }

/// What he can cover in a second, and a little for what the last place was off; in metres.
const SPEED: f64 = 12.0;
const SLACK: f64 = 1.5;
/// Who goes down comes out within so much of the same spot.
const HATCH: f64 = 8.0;
/// Something lies over the minimap now and then for a second or two. For so long he is looked for around the last place alone, every
/// so often: to search everywhere takes a phone up to 5 s, in which it sees nothing new. After so long nothing more is said of him.
const PATIENT_MS: u64 = 2000;
const AROUND_MS: u64 = 200;
/// Nor is it looked for farther than he gets in so long.
const FAR_MS: u64 = 5000;
/// How far he can have got since he was found, in metres. He stood still until the minimap changed, which is heard a little late; under a
/// menu nothing is heard.
fn way(now: u64, found: u64, moved: Option<u64>) -> f64 {
    SPEED * now.saturating_sub(found.max(moved.map_or(0, |m| m.saturating_sub(2 * EVERY as u64)))).min(FAR_MS) as f64 / 1000.0
}
/// Who was seen in the street so close before the plan of a building came up has just walked through its door.
const STEP: f64 = 4.0;
/// A place counts from this score on, in the city and in the sewers. Measured: the right one has 0.63 and more in the city,
/// a wrong one 0.4 at most; in a sewer 0.94 and more, a wrong one up to 0.77, as its corridors look alike.
const ENOUGH: [f32; 2] = [0.5, 0.85];
/// Without having followed him there, a place must also lead all others by so much. Measured: the right one leads by 0.4
/// and more in the city, by 0.2 in a sewer; if it is not on the sheets searched the best leads by 0.1 at most.
const LEAD: f32 = 0.13;
/// Floors that lie above each other look alike there. He is on another one only if that fits clearly better.
const CLEARLY: f32 = 0.03;

#[derive(Clone, Copy)]
struct Hit { chart: usize, x: f64, y: f64, turn: f32, score: f32, runner_up: f32 }
#[derive(Clone, Copy)]
struct Seen { chart: usize, x: f64, y: f64, at: u64 }

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    No,
    /// Where he can have got to.
    Near { at: u64, kind: usize },
    /// Around the last place, also above and below; `left` answers are still to come.
    Hatch { at: u64, left: usize },
    /// Everywhere, one kind of chart after the other.
    Whole { at: u64, kind: usize },
}

struct Silver {
    /// As in KINDS.
    sheets: Vec<atlas::Sheets>,
    minimap: Minimap,
    arrow: Arrow,
    rim: Rim,
    /// The game shows the screen with the minimap, and no window lies over the game.
    open: bool,
    covered: bool,
    seeing: bool,
    who: who::Reader,
    /// The search under way.
    busy: Busy,
    /// The minimap has changed since the last picture, and when that was first heard; and when first since he was found, 0 if it has not.
    stale: bool,
    heard: u64,
    moved: u64,
    /// The last place found, and whether he is still followed from there.
    last: Option<Seen>,
    following: bool,
    /// Where the arrow points on the screen, in degrees clockwise from up.
    facing: f32,
    /// How many places in a row had the north up.
    fixed: u32,
    /// The kinds of chart that the last picture can be of.
    kinds: std::ops::Range<usize>,
    /// He is not around the last place: everything has to be searched, in one picture and with these directions up. How often that was
    /// in vain, and not before when it and any search may be tried again.
    away: bool,
    what: Option<(atlas::Patch, Vec<f32>)>,
    fails: u32,
    again: u64,
    wait: u64,
    blind: bool,
    /// When he was not found any more where he had been followed to; 0 under a menu, for by it he can have gone anywhere.
    lost: u64,
    /// How well he was seen then, for the log; and how often he was looked for since, around and everywhere.
    near: f32,
    read: String,
    tries: (u32, u32),
    /// In a building the city's map does not show: how far he has gone since the door. `fresh`: the minimap has changed since the last step;
    /// `settled`: he did not go down into a sewer either, and is not looked for as long as this goes on.
    inside: Option<Inside>,
    fresh: bool,
    settled: bool,
    /// Where he was last inside, how far he had gone there and since when, until he is found outside: for the log.
    carried: Option<((f64, f64), f64, u64)>,
    /// Where he was, which way he looked, what pointed up in the minimap, and the other charts it may have been.
    told: Option<(Seen, f32, f32, Vec<usize>)>,
    /// Whose record holds, and what the minimap has shown of him; what was said of that last.
    account: String,
    his: His,
    quick_skip: bool,
    said: String,
    /// What the log has about the signs, and when that was looked at last.
    told_signs: (u64, String),
    /// The minimap in colour as the search under way sees it; and when signs were looked at last.
    colours: Option<Vec<u8>>,
    looked: u64,
    map: map::Map,
}

buoy::plugin!(Silver);

impl buoy::Plugin for Silver {
    fn start(_: u64, settings: Settings) -> Silver {
        let quick_skip = settings.on("quick_skip");
        let (account, sure) = buoy::playing();
        let (mut empty, mut known) = (empty(&account), known(&account));
        // What waited when the program ended is his as well once he is read, unless there are others.
        if who::alone(&account) {
            empty.extend(self::empty(WAITS));
            known.add(&self::known(WAITS));
        }
        let mut his = His::new(empty, known);
        his.set_quick_skip(quick_skip);
        let mut s = Silver { sheets: vec![], minimap: if touch() { ON_PHONE } else { ON_PC }, arrow: Arrow::new(), rim: Rim::new(), open: false, covered: false, seeing: false, who: who::Reader::new(WHO), busy: Busy::No, stale: false, heard: 0, moved: 0, last: None, following: false, facing: 0.0, fixed: 0, kinds: 0..KINDS.len(), away: false, what: None, fails: 0, again: 0, wait: 0, blind: false, lost: 0, near: 0.0, read: String::new(), tries: (0, 0), inside: None, fresh: false, settled: false, carried: None, told: None, his, quick_skip, account, said: String::new(), told_signs: (0, String::new()), colours: None, looked: 0, map: map::Map::default() };
        if sure { s.is_his(); } else { s.his.hold(); s.put_by(); }
        // The page waits for the places, and nobody yet for the map.
        s.places();
        s.load();
        s
    }
    fn handle(&mut self, now: u64, events: Vec<Event>) {
        for e in events {
            match e.parts() {
                ("screen", WALKING, v) => { self.open = v == "open"; self.sight(now) }
                ("screen", MAP, v) => self.map.open(v == "open"),
                ("game", _, "covered" | "gone") => { self.covered = true; self.sight(now) }
                ("game", _, "front") => { self.covered = false; self.sight(now) }
                ("setting", "quick_skip", v) => {
                    let on = v == "true";
                    if self.quick_skip != on {
                        self.quick_skip = on;
                        self.his.set_quick_skip(on);
                        self.taken();
                    }
                }
                ("changed", "minimap", _) => { self.changed(now); self.go(now) }
                ("changed", "map", _) => self.map.moved(),
                ("changed", "map-rests", _) => self.map.rests(&self.sheets),
                ("found", "map", _) => self.map.found(&self.sheets),
                ("file", f, "here") => { if SCRIPTS.contains(&f) { self.places(); } self.load() }
                ("timer", "again", _) => self.go(now),
                ("timer", who::TIMER, _) => if self.who.look() { self.other_number() }
                ("record", ..) => self.whose(),
                ("timer", "blind", _) => { if self.told.is_some() { log(&format!("not seen: {}", self.read)); } self.unknown() }
                ("found", "near", _) => self.near(now),
                ("found", ..) => self.wide(now),
                _ => {}
            }
        }
    }
}

impl Silver {
    fn load(&mut self) {
        // The sewers come later, if their plans are not here yet. Until then nobody is looked for there.
        for (_, charts) in &KINDS[self.sheets.len()..] {
            match atlas::Sheets::open(&CHARTS[charts.clone()].iter().map(|c| c.file.to_string()).collect::<Vec<_>>()) {
                Ok(s) => self.sheets.push(s),
                Err(e) => return log(&format!("sheets: {e}")),
            }
        }
    }

    fn sight(&mut self, now: u64) {
        match (self.seeing, self.open && !self.covered) {
            (false, true) => {
                self.seeing = true;
                self.who.on(true);
                self.unsure();
                if let Err(e) = capture::watch("minimap", self.minimap.map(), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
                // Under a menu he stood still, or went elsewhere by it.
                (self.stale, self.wait, self.again, self.fails, self.following, self.away, self.lost, self.near, self.tries) = (false, 0, 0, 0, false, false, 0, 0.0, (0, 0));
                (self.settled, self.carried) = (false, None);
                self.changed(now);
                self.go(now);
            }
            (true, false) => {
                self.seeing = false;
                self.who.on(false);
                capture::unwatch("minimap");
                timer::cancel("again");
                self.busy = Busy::No;
                if let Some(i) = &mut self.inside { i.rests(); }
                self.unknown();
            }
            _ => {}
        }
    }

    fn changed(&mut self, now: u64) {
        if !self.stale { self.heard = now }
        self.stale = true;
        self.fresh = true;
        if let Some(i) = &mut self.inside { i.moved(now); }
    }

    /// Starts the next search, unless one is under way or there is nothing new to see.
    fn go(&mut self, now: u64) {
        if !self.seeing || self.sheets.is_empty() { return }
        let search = self.stale && self.busy == Busy::No && now >= self.wait && !self.settled;
        if !search && !(self.fresh && self.inside.is_some()) { return }
        let Some(frame) = capture::look(self.minimap.around()) else { timer::after("again", 200); return };
        self.fresh = false;
        if search {
            self.stale = false;
            // From now on he may be on his way, whatever comes of this picture.
            if self.moved == 0 { self.moved = self.heard; }
        }
        // Without its arrow the minimap is covered or fading. Measured: 0.87 and more if it is there, 0.47 at most if not; of the
        // rim 0.77 and 0.42.
        let (facing, sure) = self.arrow.read(&frame);
        let up = self.rim.read(&frame);
        if sure < 0.7 || up.sure < 0.7 {
            self.read = format!("arrow {sure:.2}, rim {:.2}", up.sure);
            if !std::mem::replace(&mut self.blind, true) { timer::after("blind", UNSURE_MS as u32); }
            return;
        }
        if std::mem::take(&mut self.blind) { timer::cancel("blind"); }
        self.facing = facing;
        capture::keep(&frame);
        let (what, coloured) = patch(&frame, up.turn);
        let seen = kinds(coloured);
        let left = self.inside.is_some() && !self.walk(now, &what, up.turn, !seen.contains(&0));
        if !search && !left { return }
        (self.kinds, self.stale) = (seen.start..seen.end.min(self.sheets.len()), false);
        if self.kinds.is_empty() { return self.unknown(); }
        if self.tries == (0, 0) { self.read = format!("arrow {sure:.2}, rim {:.2}, up {:.0}, {:.0} % coloured, {} % of the minimap read", up.sure, up.turn, coloured * 100.0, what.mask.iter().filter(|m| **m > 0).count() * 100 / what.mask.len()); }
        let turns = turns(&up, self.fails, self.fixed);
        self.colours = (now >= self.looked + signs::EVERY_MS).then(|| frame.read(inside(&frame), (signs::SIDE, signs::SIDE), capture::Format::Rgba8));
        // Through a door, or down the stairs: around the last place, on the other charts.
        if self.last.is_some_and(|l| self.following && !self.kinds.contains(&kind(l.chart))) { (self.following, self.near, self.lost) = (false, 0.0, now); }
        // Not once more where it has just ended.
        if let Some(l) = self.last.filter(|l| kind(l.chart) == 0 && !self.kinds.contains(&0) && self.lost > 0 && self.inside.is_none() && self.carried.is_none() && way(now, l.at, Some(self.moved)) < STEP) {
            self.inside = Some(Inside::new((l.x, l.y), now, &what, up.turn));
        }
        if let Some(l) = self.last.filter(|_| self.following) {
            let kind = kind(l.chart);
            self.locate("near", kind, &what, &turns, Some((l, way(now, l.at, Some(self.moved)) + SLACK)));
            self.busy = Busy::Near { at: now, kind };
        } else if let Some(l) = self.last.filter(|_| !self.away) {
            let way = way(now, l.at, (self.lost > 0).then_some(self.moved));
            for k in self.kinds.clone() { self.locate(KINDS[k].0, k, &what, &turns, Some((l, HATCH + if k == kind(l.chart) { way } else { 0.0 }))); }
            self.busy = Busy::Hatch { at: now, left: self.kinds.len() };
        } else {
            let kind = self.kinds.start;
            self.locate(KINDS[kind].0, kind, &what, &turns, None);
            self.what = Some((what, turns));
            self.busy = Busy::Whole { at: now, kind };
        }
    }

    /// One step on inside the building. False: he has left it, or nobody knows any more where in it he is, and he can be looked for.
    fn walk(&mut self, now: u64, what: &atlas::Patch, up: f32, grey: bool) -> bool {
        let Some(i) = &mut self.inside else { return false };
        let sure = i.step(now, what, up);
        let ((x, y), long, begun) = (i.place(), i.long(), i.begun);
        match sure {
            Some(sure) => {
                self.last = Some(Seen { chart: 0, x, y, at: now });
                // No menu took him elsewhere.
                if self.lost == 0 { self.lost = now; }
                // Not before it was looked for in the sewers once: their plans are grey too.
                if self.tries.0 > 0 { self.tell(Seen { chart: 0, x, y, at: now }, up, vec![], sure, CHARTS[1].sight); }
                return true;
            }
            // Looked at again even if he stands still from now on: it is either sure soon, or over.
            None if grey && !i.over(now) => { self.fresh = true; timer::after("again", EVERY); return true }
            None => {}
        }
        if grey { log(&format!("no longer known where in the building, after {:.0} s and {long:.0} m", now.saturating_sub(begun) as f64 / 1000.0)); self.unknown(); }
        // In colours again: he is outside, close to where he was last, unless a menu took him there.
        (self.inside, self.settled, self.carried, self.following) = (None, false, Some(((x, y), long, begun)), !grey && self.lost > 0);
        if self.lost > 0 { self.lost = now; }
        (self.wait, self.again, self.moved, self.stale) = (0, 0, now, true);
        self.busy != Busy::No
    }

    /// Only within so many metres of a place, or everywhere.
    fn locate(&self, id: &str, kind: usize, what: &atlas::Patch, turns: &[f32], around: Option<(Seen, f64)>) {
        let charts = KINDS[kind].1.clone();
        let c = &CHARTS[charts.start];
        let near = around.map_or(vec![], |(l, _)| charts.clone().map(|i| CHARTS[i].place(i - charts.start, l.x, l.y, turns[0])).collect());
        let radius = around.map_or(0.0, |(_, metres)| metres / c.per) as f32;
        atlas::locate(id, &self.sheets[kind], what, &atlas::Search { turns: turns.to_vec(), scales: vec![c.scale()], near, radius });
    }

    fn near(&mut self, now: u64) {
        let Busy::Near { at, kind } = self.busy else { return };
        self.busy = Busy::No;
        let all = places("near", kind);
        let best = all.iter().map(|h| h.score).fold(0.0, f32::max);
        match self.floor(all) {
            Some((h, or)) => self.found(&h, or, at),
            // Then farther around, above and below, on a new picture.
            None => { self.following = false; (self.near, self.lost) = (best, at); self.changed(at) }
        }
        self.go(now);
    }

    fn wide(&mut self, now: u64) {
        let (at, kinds, whole) = match self.busy {
            Busy::Hatch { at, left } if left > 1 => { self.busy = Busy::Hatch { at, left: left - 1 }; return }
            Busy::Hatch { at, .. } => (at, self.kinds.clone(), false),
            Busy::Whole { at, kind } => (at, kind..kind + 1, true),
            _ => return,
        };
        self.busy = Busy::No;
        let then = kinds.end;
        let mut all: Vec<Hit> = kinds.flat_map(|kind| places(KINDS[kind].0, kind)).collect();
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        let best = all.first().map_or(0.0, |b| b.score);
        let next = all.first().map_or(0.0, |b| all.iter().filter(|h| buoy::far(h.x - b.x, h.y - b.y) > 5.0).map(|h| h.score).fold(b.runner_up, f32::max));
        all.retain(|h| h.score >= next + LEAD);
        match self.floor(all) {
            Some((h, or)) => self.found(&h, or, at),
            None if !whole => {
                let gone = at.saturating_sub(self.lost);
                if self.tries == (0, 0) { log(&format!("not found: {:.2} close to the last place, {best:.2} around it; {}", self.near, self.read)); }
                self.tries.0 += 1;
                // Then he is in the building, and is told to be there, also while he stands still.
                if self.inside.is_some() { (self.settled, self.fresh) = (gone >= PATIENT_MS, true); self.pause(now, AROUND_MS); return }
                if gone >= UNSURE_MS { self.unknown(); }
                if gone >= PATIENT_MS && now >= self.again { self.away = true; } else { self.pause(now, AROUND_MS << self.fails.min(2)); }
                // Once all was searched, the same picture says no more.
                if self.away || self.fails == 0 { self.changed(at); }
            }
            // In the same picture: a newer one would not have been searched for the kinds before.
            None if then < self.sheets.len() && let Some((what, turns)) = &self.what => {
                self.locate(KINDS[then].0, then, what, turns, None);
                self.busy = Busy::Whole { at, kind: then };
            }
            None => {
                // Such a search is not for free, and there may be places that no sheet shows. Until the next he may turn up where he was.
                self.away = false;
                self.fails += 1;
                self.tries.1 += 1;
                let wait = 250 << self.fails.min(5);
                self.again = now + wait;
                self.pause(now, if self.last.is_some() { AROUND_MS } else { wait });
            }
        }
        self.go(now);
    }

    fn pause(&mut self, now: u64, ms: u64) {
        self.wait = now + ms;
        timer::after("again", ms as u32);
    }

    /// The best place, and the charts that look the same there. Of those he is on the one next to where he was last: he
    /// walks down from the street and from floor to floor.
    fn floor(&self, mut all: Vec<Hit>) -> Option<(Hit, Vec<usize>)> {
        all.retain(|h| h.score >= ENOUGH[kind(h.chart)]);
        let best = *all.iter().max_by(|a, b| a.score.total_cmp(&b.score))?;
        all.retain(|h| h.score > best.score - CLEARLY && buoy::far(h.x - best.x, h.y - best.y) < 5.0);
        let last = self.last.map_or(0, |l| l.chart);
        let i = (0..all.len()).min_by_key(|i| all[*i].chart.abs_diff(last))?;
        let h = all.swap_remove(i);
        Some((h, all.iter().map(|h| h.chart).collect()))
    }

    fn found(&mut self, h: &Hit, mut or: Vec<usize>, at: u64) {
        let (Hit { chart, x, y, turn: up, .. }, c) = (*h, &CHARTS[h.chart]);
        if let ((around, everywhere), Some(l)) = (std::mem::take(&mut self.tries), self.last) && around > 0 {
            log(&format!("found again after {:.1} s and {:.0} m, looked {around} times around and {everywhere} times everywhere", at.saturating_sub(l.at.max(self.lost)) as f64 / 1000.0, buoy::far(l.x - x, l.y - y)));
        }
        if let Some(((a, b), long, begun)) = self.carried.take() { log(&format!("found {:.1} m beside where the way through the building ended, {long:.0} m and {:.0} s from its door", buoy::far(a - x, b - y), at.saturating_sub(begun) as f64 / 1000.0)); }
        (self.inside, self.settled) = (None, false);
        (self.last, self.following, self.away, self.fails, self.again, self.wait, self.moved) = (Some(Seen { chart, x, y, at }), true, false, 0, 0, 0, 0);
        self.fixed = if apart(up, 0.0) < 0.2 { self.fixed + 1 } else { 0 };
        if let Some(px) = self.colours.take().filter(|_| chart == 0) { self.looked = at; self.signs(at, (x, y), up, &px); }
        or.sort();
        self.tell(Seen { chart, x, y, at }, up, or, h.score, c.sight);
    }

    /// Where he is, to all others. `sight`: metres in a pixel of the minimap now.
    fn tell(&mut self, here: Seen, up: f32, or: Vec<usize>, sure: f32, sight: f64) {
        let (Seen { chart, x, y, .. }, c) = (here, &CHARTS[here.chart]);
        let turn = (up + self.facing) % 360.0;
        if self.told.as_ref().is_some_and(|(t, was, top, o)| t.chart == chart && *o == or && buoy::far(t.x - x, t.y - y) < 0.05 && apart(*was, turn) < 0.5 && apart(*top, up) < 0.2) { return }
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let or_charts: Vec<&str> = or.iter().map(|i| CHARTS[*i].name).collect();
        self.told = Some((here, turn, up, or));
        let fact = json::json!({ "chart": c.name, "floor": c.floor, "or": or_charts, "x": round(x), "y": round(y), "turn": round(turn as f64), "sure": round(sure as f64) });
        if let Err(e) = facts::publish("position@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        let (dx, dy) = turned((ASIDE.0 * sight, ASIDE.1 * sight), up);
        overlay::view("minimap", c.name, self.minimap.disc(), true, Point { x: x - dx, y: y - dy }, sight * 1440.0 / self.minimap.size as f64, up);
    }

    fn signs(&mut self, now: u64, at: (f64, f64), up: f32, px: &[u8]) {
        let Some((new, ground)) = self.his.look(now, at, (HALF + ASIDE.0, HALF + ASIDE.1), CHARTS[0].sight, up, px) else { return };
        for l in self.his.signs.held.drain(..) { log(&l); }
        if now >= self.told_signs.0 + 60_000 {
            let text = self.his.signs.told();
            if text != self.told_signs.1 { log(&text); }
            self.told_signs = (now, text);
        }
        if ground { self.ground(); }
        if !new && !ground { return }
        if self.his.open() { self.put_by(); } else { self.is_his(); }
        put(SHOWN, Some(self.his.signs.shown().to_string().as_bytes()));
        self.taken();
    }

    /// The world was entered. Where no number was ever read there is only one who can play.
    fn unsure(&mut self) {
        if buoy::playing().1 { return }
        // Nobody was read since the last time: he may be another one than now, but not where there was never another. Even then it is kept as
        // that one's only once he is read.
        self.his.enters(who::alone(&self.account) && !self.who.other());
        self.put_by();
        // No news about him who plays now.
        if !self.said.is_empty() && self.his.fact().to_string() != self.said { self.take_back(); self.ground(); }
        self.taken();
    }
    /// The number is another one than before: from now on another may play, or he has since the world was entered.
    fn other_number(&mut self) {
        if buoy::playing().1 { return }
        if !self.his.open() { self.his.hold(); }
        self.put_by();
    }
    /// His number was read, or he has changed something in the window.
    fn whose(&mut self) {
        let (account, sure) = buoy::playing();
        if account == self.account { if sure && self.his.open() { self.settle(None); } return }
        who::several();
        let other = (empty(&account), known(&account));
        self.account = account;
        self.settle(Some(other));
        // Entered again before this was heard.
        if !sure { self.unsure(); }
    }
    fn settle(&mut self, other: Option<(BTreeSet<String>, Known)>) {
        let another = other.is_some();
        self.his.settle(other);
        self.is_his();
        if another {
            self.take_back();
            self.ground();
        }
        self.taken();
    }

    /// What was seen is certainly his.
    fn is_his(&self) {
        let (empty, known) = self.his.kept(false);
        keep(&self.account, Some((&empty, known)));
        keep(WAITS, None);
    }
    fn put_by(&self) {
        let (empty, known) = self.his.kept(self.who.other());
        keep(WAITS, Some((&empty, known)));
    }
    /// Whoever goes by it hears that what is said next is about somebody else.
    fn take_back(&mut self) { say("taken@1", None); self.said.clear(); }
    fn taken(&mut self) {
        let new = self.his.fact().to_string();
        if new != self.said { say("taken@1", Some(&new)); self.said = new; }
    }
    fn ground(&self) { say("known@1", Some(&self.his.known.fact(CHARTS[0].name, &self.his.signs.kinds()).to_string())); }

    /// The list itself is a file; the fact changes with it.
    fn places(&mut self) {
        let scripts: Vec<_> = SCRIPTS.iter().map(|f| store::file(f)).collect();
        let made = scripts.into_iter().collect::<Result<Vec<_>, _>>().and_then(|s| {
            let s = [&s[0], &s[1], &s[2]].map(|b| String::from_utf8_lossy(b));
            places::make(&s[0], &s[1], &s[2], touch()).inspect_err(|_| for (f, bad) in SCRIPTS.iter().zip(places::broken(&s[0], &s[1], &s[2])) { if bad { store::spoilt(f); } })
        });
        let made = match made { Ok(m) => m, Err(e) => return log(&format!("{PLACES}: {e}")) };
        for l in &made.left { log(l); }
        for (name, of) in [(PHOTOS, &made.photos), (PLACES, &made.places)] { if let Err(e) = store::set(name, Some(of.as_bytes())) { return log(&format!("{name}: {e}")) } }
        let list = made.places.into_bytes();
        let version = list.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
        let fact = json::json!({ "file": PLACES, "version": format!("{version:016x}") });
        let shown = store::get(SHOWN).and_then(|b| json::from_slice(&b).ok()).unwrap_or_default();
        let quick_skip = self.quick_skip;
        // Before the places, on which others begin: what is said here is what was known before, not what he does now.
        match json::from_slice(&list) {
            Ok(all) => {
                self.his.places(|empty| {
                    let mut s = Signs::read(&all, &shown, &json::json!(empty));
                    s.set_quick_skip(quick_skip);
                    s
                });
                self.taken();
                self.ground();
            }
            Err(e) => log(&format!("{PLACES}: {e}")),
        }
        if let Err(e) = facts::publish("photos@1", (!made.photos.is_empty()).then_some("{}"), false) { log(&format!("publish: {e}")); }
        if let Err(e) = facts::publish("places@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
    }

    fn unknown(&mut self) {
        self.blind = false;
        timer::cancel("blind");
        if self.told.take().is_none() { return }
        if let Err(e) = facts::publish("position@1", None, false) { log(&format!("publish: {e}")); }
        overlay::end_view("minimap");
    }
}

fn say(name: &str, fact: Option<&str>) { if let Err(e) = facts::publish(name, fact, false) { log(&format!("publish: {e}")); } }
fn put(name: &str, v: Option<&[u8]>) { if let Err(e) = store::set(name, v) { log(&format!("{name}: {e}")); } }
/// What is kept of an account: the places without a sign, and the ground.
fn empty(account: &str) -> BTreeSet<String> { store::get(&who::own(EMPTY, account)).and_then(|b| json::from_slice(&b).ok()).unwrap_or_default() }
fn known(account: &str) -> Known { Known::read(store::get(&who::own(KNOWN, account))) }
fn keep(account: &str, of: Option<(&json::Value, &[u8])>) {
    put(&who::own(EMPTY, account), of.map(|o| o.0.to_string()).as_deref().map(str::as_bytes));
    put(&who::own(KNOWN, account), of.map(|o| o.1));
}

fn places(id: &str, kind: usize) -> Vec<Hit> {
    let all = atlas::places(id).unwrap_or_else(|e| { log(&format!("{id}: {e}")); vec![] });
    all.iter().map(|p| {
        let chart = KINDS[kind].1.start + p.sheet as usize;
        let (x, y) = CHARTS[chart].in_metres(p.at, p.turn);
        Hit { chart, x, y, turn: p.turn, score: p.score, runner_up: p.runner_up }
    }).filter(|h| CHARTS[h.chart].has(h.x, h.y)).collect()
}

/// The square around the disc in a picture of all.
fn inside(around: &capture::Frame) -> Cut {
    let (w, h) = around.size();
    let to = |pixels: f32| (pixels * w as f32 / rim::SIDE as f32).round() as u32;
    let (at, side) = (to(INSIDE), to(MINIMAP_PX));
    Cut { x: at, y: at, w: side.min(w - at), h: side.min(h - at) }
}

/// The minimap in grey, without the arrow, the rim and the signs on it, while that direction points up; and how much of it is coloured.
fn patch(around: &capture::Frame, turn: f32) -> (atlas::Patch, f32) {
    let n = SIDE as usize;
    let px = around.read(inside(around), (SIDE, SIDE), capture::Format::Rgba8);
    let px: Vec<[i32; 3]> = px.chunks_exact(4).map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect();
    // Signs are whiter, bluer or more golden than anything on the map; the walls of the sewers come close to white.
    let sign: Vec<bool> = px.iter().map(|&[r, g, b]| r.min(g).min(b) >= WHITE || (b >= 165 && b - r >= 36) || (r >= 218 && g >= 200 && r - b >= 32)).collect();
    let half = SIDE as f32 / 2.0;
    let mask: Vec<u8> = (0..n * n).map(|i| {
        let (x, y) = (i % n, i / n);
        // Where it would lie with the north up: the letters turn along.
        let (px, py) = (ASIDE.0 / HALF, ASIDE.1 / HALF);
        let (a, b) = turned((((x as f32 + 0.5 - half) / half) as f64 - px, ((y as f32 + 0.5 - half) / half) as f64 - py), turn);
        let (a, b) = ((a + px).abs() as f32, (b + py).abs() as f32);
        let letter = (a.max(b) - 1.0).hypot(a.min(b)) < LETTER;
        let signs = (y.saturating_sub(1)..(y + 2).min(n)).any(|y| (x.saturating_sub(1)..(x + 2).min(n)).any(|x| sign[y * n + x]));
        if SHOWS.contains(&a.hypot(b)) && !letter && !signs { 255 } else { 0 }
    }).collect();
    let gray = px.iter().map(|[r, g, b]| ((r * 77 + g * 151 + b * 28) >> 8) as u8).collect();
    let coloured = coloured(&px, &mask);
    (atlas::Patch { side: SIDE, gray, mask }, coloured)
}
/// The coloured part of what the mask leaves; all of it where that is nothing, of which nothing can be said.
fn coloured(px: &[[i32; 3]], mask: &[u8]) -> f32 {
    let (all, some) = px.iter().zip(mask).filter(|(_, m)| **m > 0).fold((0, 0), |(n, c), ([r, g, b], _)| (n + 1, c + (r.max(g).max(b) - r.min(g).min(b) > COLOURED) as u32));
    if all == 0 { 1.0 } else { some as f32 / all as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(turn: f32, clear: bool) -> rim::Turned { rim::Turned { turn, clear, sure: 0.9 } }

    #[test]
    fn a_grey_minimap_is_not_of_the_city() {
        let (grey, painted) = ([90, 92, 97], [120, 104, 80]);
        let of = |n: usize| (0..100).map(|i| if i < n { painted } else { grey }).collect::<Vec<_>>();
        for (n, city) in [(0, false), (7, false), (16, true), (100, true)] { assert_eq!(kinds(coloured(&of(n), &[255; 100])).contains(&0), city, "{n} %"); }
        // The sewers are looked through whatever it is, for some of them have colours.
        for n in 0..=100 { assert!(kinds(n as f32 / 100.0).contains(&1)); }
        // Signs do not count, and where they hide everything it may be the city.
        let half: Vec<u8> = (0..100).map(|i| if i < 50 { 0 } else { 255 }).collect();
        assert_eq!((coloured(&of(50), &half), coloured(&of(50), &[0; 100])), (0.0, 1.0));
    }
    #[test]
    fn nobody_stands_where_nothing_is_drawn() {
        let tower = CHARTS.iter().find(|c| c.name == "tower-b1").unwrap();
        assert!(tower.has(1100.0, 1100.0) && !tower.has(770.0, 800.0) && !tower.has(1100.0, 1290.0));
        // What is drawn lies on its sheet, and the largest is 3072 pixels wide.
        for c in &CHARTS[1..] { let [l, t, r, b] = c.drawn; assert!(c.x <= l && l < r && r <= c.x + 3072.0 * c.per && c.y <= t && t < b && b <= c.y + 3072.0 * c.per, "{}", c.name); }
    }
    #[test]
    fn as_far_as_he_can_have_got() {
        // Found at 10 s. The first change was heard at 12 s, and now it is 14 s: he may be under way for 2 s and a little.
        assert!((way(14_000, 10_000, Some(12_000)) - SPEED * 2.2).abs() < 1e-9);
        // He was found after that change was heard.
        assert!((way(10_300, 10_000, Some(10_100)) - SPEED * 0.3).abs() < 1e-9);
        // Out of a menu, by which he can have gone anywhere; and never farther than it is worth it.
        assert!((way(13_000, 10_000, None) - SPEED * 3.0).abs() < 1e-9);
        assert_eq!(way(90_000, 10_000, Some(10_100)), SPEED * FAR_MS as f64 / 1000.0);
    }
    #[test]
    fn which_way_is_up() {
        assert_eq!(turns(&up(30.0, true), 0, 0), [30.0]);
        assert_eq!(turns(&up(30.0, false), 0, FIXED), [30.0, 120.0, 210.0, 300.0]);
        // The minimap does not turn: a letter is taken for the north, whichever it was.
        for turn in [0.0, 90.1, 179.9, 270.0, 359.9] {
            assert_eq!(turns(&up(turn, false), 0, FIXED), [0.0], "{turn}");
            assert_eq!(turns(&up(turn, false), 0, FIXED - 1).len(), 4);
        }
        // Not found so: then all four, even if the north seemed clear.
        assert_eq!((turns(&up(0.0, false), 1, FIXED).len(), turns(&up(0.0, true), 1, 0).len()), (4, 4));
    }
}
