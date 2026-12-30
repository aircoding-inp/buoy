//! 《白银之城》: tells the others where the player is and what is still to be collected, both read from the
//! minimap, and where the open map stands.
//!
//! All charts share one frame, metres from the top left of the city's map; the sewers lie in it where they lie below the
//! streets. The map is a player's work: the host fetches it from its author, and what others want to know of it is made here.
mod arrow;
mod known;
mod map;
mod places;
mod rim;
mod signs;

use arrow::Arrow;
use known::Known;
use rim::Rim;
use signs::Signs;
use buoy::{Area, Corner, Cut, Event, Point, Settings, atlas, capture, facts, json, log, overlay, store, timer, touch};

const WALKING: &str = "silver:walking";
const MAP: &str = "silver:map";
/// What the map's scripts come to: made once for each version of them and of this plugin.
const PLACES: &str = "places.json";
const PHOTOS: &str = "photos.txt";
const SCRIPTS: [&str; 3] = ["map/data.js", "map/indoor-data.js", "map/surface-routes.js"];
/// Kept: of which kinds the game is known to show signs.
const SHOWN: &str = "shown";
/// Kept: where there was no sign though there should have been one, and which ground was looked at.
const EMPTY: &str = "empty";
const KNOWN: &str = "known";

/// The minimap with all of its rim, in a picture 1440 high: its top left, and how large it is drawn. All other lengths are those of the
/// PC, where it is as large as here in every size of the picture; the phone has the same one, only larger. Measured on ten places.
#[derive(Clone, Copy)]
struct Minimap { x: f32, y: f32, size: f32 }
const ON_PC: Minimap = Minimap { x: 125.0, y: 60.0, size: 1.0 };
const ON_PHONE: Minimap = Minimap { x: 221.1, y: 74.5, size: 1.25 };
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

/// `x`, `y`: its top left, `per`: metres in a pixel of the sheet, `sight`: metres in a pixel of the minimap there.
struct Chart { file: &'static str, name: &'static str, floor: &'static str, x: f64, y: f64, per: f64, sight: f64 }
const fn sewer(file: &'static str, name: &'static str, floor: &'static str, x: f64, y: f64) -> Chart {
    Chart { file, name, floor, x, y, per: 0.2, sight: 0.107_08 }
}
const CHARTS: [Chart; 8] = [
    Chart { file: "map/city.webp", name: "surface", floor: "", x: 0.0, y: 0.0, per: 0.390_625, sight: 0.401_05 },
    sewer("sheets/11601.json", "tower-b1", "B1", 759.07, 765.65),
    sewer("sheets/11602.json", "tower-b2", "B2", 759.07, 765.65),
    sewer("sheets/11603.json", "tower-b3", "B3", 759.07, 765.65),
    sewer("sheets/11604.json", "tower-b4", "B4", 759.07, 765.65),
    sewer("sheets/11701.json", "church-south-b1", "B1", 1513.07, 843.35),
    sewer("sheets/11801.json", "church-north-b1", "B1", 1757.47, 61.35),
    sewer("sheets/11901.json", "meadow-b1", "B1", 818.68, 192.45),
];
/// The minimap shows the city in one size and all sewers in another: each of these is searched on its own.
const KINDS: [(&str, std::ops::Range<usize>); 2] = [("city", 0..1), ("sewers", 1..CHARTS.len())];
fn kind(chart: usize) -> usize { (chart >= KINDS[1].1.start) as usize }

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
const UNSURE_MS: u64 = 600;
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
    /// The search under way.
    busy: Busy,
    /// The minimap has changed since the last picture, and when that was first heard.
    stale: bool,
    moved: u64,
    /// The last place found, and whether he is still followed from there.
    last: Option<Seen>,
    following: bool,
    /// Where the arrow points on the screen, in degrees clockwise from up.
    facing: f32,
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
    /// Where he was, which way he looked, what pointed up in the minimap, and the other charts it may have been.
    told: Option<(Seen, f32, f32, Vec<usize>)>,
    signs: Signs,
    known: Known,
    /// The minimap in colour as the search under way sees it; and when signs were looked at last.
    colours: Option<Vec<u8>>,
    looked: u64,
    map: map::Map,
}

buoy::plugin!(Silver);

impl buoy::Plugin for Silver {
    fn start(_: u64, _: Settings) -> Silver {
        let mut s = Silver { sheets: vec![], minimap: if touch() { ON_PHONE } else { ON_PC }, arrow: Arrow::new(), rim: Rim::new(), open: false, covered: false, seeing: false, busy: Busy::No, stale: false, moved: 0, last: None, following: false, facing: 0.0, away: false, what: None, fails: 0, again: 0, wait: 0, blind: false, lost: 0, near: 0.0, read: String::new(), tries: (0, 0), told: None, signs: Signs::default(), known: Known::read(store::get(KNOWN)), colours: None, looked: 0, map: map::Map::default() };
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
                ("changed", "minimap", _) => { self.changed(now); self.go(now) }
                ("changed", "map", _) => self.map.moved(),
                ("changed", "map-rests", _) => self.map.rests(&self.sheets),
                ("found", "map", _) => self.map.found(&self.sheets),
                ("timer", "again", _) => self.go(now),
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
        let open = |(_, charts): &(&str, std::ops::Range<usize>)| atlas::Sheets::open(&CHARTS[charts.clone()].iter().map(|c| c.file.to_string()).collect::<Vec<_>>());
        match KINDS.iter().map(open).collect() { Ok(s) => self.sheets = s, Err(e) => log(&format!("sheets: {e}")) }
    }

    fn sight(&mut self, now: u64) {
        match (self.seeing, self.open && !self.covered) {
            (false, true) => {
                self.seeing = true;
                if let Err(e) = capture::watch("minimap", self.minimap.map(), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
                // Under a menu he stood still, or went elsewhere by it.
                (self.stale, self.wait, self.again, self.fails, self.following, self.away, self.lost, self.near, self.tries) = (false, 0, 0, 0, false, false, 0, 0.0, (0, 0));
                self.changed(now);
                self.go(now);
            }
            (true, false) => {
                self.seeing = false;
                capture::unwatch("minimap");
                timer::cancel("again");
                self.busy = Busy::No;
                self.unknown();
            }
            _ => {}
        }
    }

    fn changed(&mut self, now: u64) {
        if !self.stale { self.moved = now }
        self.stale = true;
    }

    /// Starts the next search, unless one is under way or there is nothing new to see.
    fn go(&mut self, now: u64) {
        if !self.seeing || !self.stale || self.busy != Busy::No || now < self.wait || self.sheets.is_empty() { return }
        let Some(frame) = capture::look(self.minimap.around()) else { timer::after("again", 200); return };
        self.stale = false;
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
        let what = patch(&frame, up.turn);
        if self.tries == (0, 0) { self.read = format!("arrow {sure:.2}, rim {:.2}, up {:.0}, {} % of the minimap read", up.sure, up.turn, what.mask.iter().filter(|m| **m > 0).count() * 100 / what.mask.len()); }
        // What looked like the north was something else if he is found nowhere with it.
        let turns: Vec<f32> = (0..if up.clear && self.fails == 0 { 1 } else { 4 }).map(|q| (up.turn + 90.0 * q as f32) % 360.0).collect();
        self.colours = (now >= self.looked + signs::EVERY_MS).then(|| frame.read(inside(&frame), (signs::SIDE, signs::SIDE), capture::Format::Rgba8));
        if let Some(l) = self.last.filter(|_| self.following) {
            // As long as no change was heard he has stood still.
            let since = now.saturating_sub(l.at.max(self.moved.saturating_sub(2 * EVERY as u64))) as f64 / 1000.0;
            let kind = kind(l.chart);
            self.locate("near", kind, &what, &turns, Some((l, SPEED * since + SLACK)));
            self.busy = Busy::Near { at: now, kind };
        } else if let Some(l) = self.last.filter(|_| !self.away) {
            let since = now.saturating_sub(l.at.max(self.lost)).min(FAR_MS) as f64 / 1000.0;
            for (k, (id, _)) in KINDS.iter().enumerate() { self.locate(id, k, &what, &turns, Some((l, HATCH + if k == kind(l.chart) { SPEED * since } else { 0.0 }))); }
            self.busy = Busy::Hatch { at: now, left: KINDS.len() };
        } else {
            self.locate(KINDS[0].0, 0, &what, &turns, None);
            self.what = Some((what, turns));
            self.busy = Busy::Whole { at: now, kind: 0 };
        }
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
            Busy::Hatch { at, .. } => (at, 0..KINDS.len(), false),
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
                if gone >= UNSURE_MS { self.unknown(); }
                if gone >= PATIENT_MS && now >= self.again { self.away = true; } else { self.pause(now, AROUND_MS << self.fails.min(2)); }
                // Once all was searched, the same picture says no more.
                if self.away || self.fails == 0 { self.changed(at); }
            }
            // In the same picture: a newer one would not have been searched for the kinds before.
            None if let (Some((what, turns)), [_, ..]) = (&self.what, &KINDS[then..]) => {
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
        let turn = (up + self.facing) % 360.0;
        let here = Seen { chart, x, y, at };
        if let ((around, everywhere), Some(l)) = (std::mem::take(&mut self.tries), self.last) && around > 0 {
            log(&format!("found again after {:.1} s and {:.0} m, looked {around} times around and {everywhere} times everywhere", at.saturating_sub(l.at.max(self.lost)) as f64 / 1000.0, buoy::far(l.x - x, l.y - y)));
        }
        (self.last, self.following, self.away, self.fails, self.again, self.wait) = (Some(here), true, false, 0, 0, 0);
        if let Some(px) = self.colours.take().filter(|_| chart == 0) { self.looked = at; self.signs(at, (x, y), up, &px); }
        or.sort();
        if self.told.as_ref().is_some_and(|(t, was, top, o)| t.chart == chart && *o == or && buoy::far(t.x - x, t.y - y) < 0.05 && apart(*was, turn) < 0.5 && apart(*top, up) < 0.2) { return }
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let or_charts: Vec<&str> = or.iter().map(|i| CHARTS[*i].name).collect();
        self.told = Some((here, turn, up, or));
        let fact = json::json!({ "chart": c.name, "floor": c.floor, "or": or_charts, "x": round(x), "y": round(y), "turn": round(turn as f64), "sure": round(h.score as f64) });
        if let Err(e) = facts::publish("position@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        let (dx, dy) = c.aside(up);
        overlay::view("minimap", c.name, self.minimap.disc(), true, Point { x: x - dx, y: y - dy }, c.sight * 1440.0 / self.minimap.size as f64, up);
    }

    fn signs(&mut self, now: u64, at: (f64, f64), up: f32, px: &[u8]) {
        let Some(new) = self.signs.look(now, at, (HALF + ASIDE.0, HALF + ASIDE.1), CHARTS[0].sight, up, px) else { return };
        if self.known.look(now, at, CHARTS[0].sight, self.signs.sure()) {
            if let Err(e) = store::set(KNOWN, Some(self.known.bits())) { log(&format!("{KNOWN}: {e}")); }
            self.ground();
        }
        if !new { return }
        let empty = self.signs.empty().to_string();
        if store::get(EMPTY).as_deref() != Some(empty.as_bytes()) && let Err(e) = store::set(EMPTY, Some(empty.as_bytes())) { log(&format!("{EMPTY}: {e}")); }
        let shown = self.signs.shown().to_string();
        if store::get(SHOWN).as_deref() != Some(shown.as_bytes()) && let Err(e) = store::set(SHOWN, Some(shown.as_bytes())) { log(&format!("{SHOWN}: {e}")); }
        if let Err(e) = facts::publish("taken@1", Some(&self.signs.fact().to_string()), false) { log(&format!("publish: {e}")); }
    }

    fn ground(&self) { if let Err(e) = facts::publish("known@1", Some(&self.known.fact(CHARTS[0].name, &self.signs.kinds()).to_string()), false) { log(&format!("publish: {e}")); } }

    /// The list itself is a file; the fact changes with it.
    fn places(&mut self) {
        let scripts: Vec<_> = SCRIPTS.iter().map(|f| store::file(f)).collect();
        let made = scripts.into_iter().collect::<Result<Vec<_>, _>>().and_then(|s| { let s = [&s[0], &s[1], &s[2]].map(|b| String::from_utf8_lossy(b)); places::make(&s[0], &s[1], &s[2], touch()) });
        let made = match made { Ok(m) => m, Err(e) => return log(&format!("{PLACES}: {e}")) };
        for (name, of) in [(PHOTOS, &made.photos), (PLACES, &made.places)] { if let Err(e) = store::set(name, Some(of.as_bytes())) { return log(&format!("{name}: {e}")) } }
        let list = made.places.into_bytes();
        let version = list.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
        let fact = json::json!({ "file": PLACES, "version": format!("{version:016x}") });
        if let Err(e) = facts::publish("photos@1", (!made.photos.is_empty()).then_some("{}"), false) { log(&format!("publish: {e}")); }
        if let Err(e) = facts::publish("places@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        let shown = store::get(SHOWN).and_then(|b| json::from_slice(&b).ok()).unwrap_or_default();
        let empty = store::get(EMPTY).and_then(|b| json::from_slice(&b).ok()).unwrap_or_default();
        match json::from_slice(&list) { Ok(all) => { self.signs = Signs::read(&all, &shown, &empty); self.ground(); } Err(e) => log(&format!("{PLACES}: {e}")) }
    }

    fn unknown(&mut self) {
        self.blind = false;
        timer::cancel("blind");
        if self.told.take().is_none() { return }
        if let Err(e) = facts::publish("position@1", None, false) { log(&format!("publish: {e}")); }
        overlay::end_view("minimap");
    }
}

fn places(id: &str, kind: usize) -> Vec<Hit> {
    let all = atlas::places(id).unwrap_or_else(|e| { log(&format!("{id}: {e}")); vec![] });
    all.iter().map(|p| {
        let chart = KINDS[kind].1.start + p.sheet as usize;
        let (x, y) = CHARTS[chart].in_metres(p.at, p.turn);
        Hit { chart, x, y, turn: p.turn, score: p.score, runner_up: p.runner_up }
    }).collect()
}

/// The square around the disc in a picture of all.
fn inside(around: &capture::Frame) -> Cut {
    let (w, h) = around.size();
    let to = |pixels: f32| (pixels * w as f32 / rim::SIDE as f32).round() as u32;
    let (at, side) = (to(INSIDE), to(MINIMAP_PX));
    Cut { x: at, y: at, w: side.min(w - at), h: side.min(h - at) }
}

/// The minimap in grey, without the arrow, the rim and the signs on it, while that direction points up.
fn patch(around: &capture::Frame, turn: f32) -> atlas::Patch {
    let n = SIDE as usize;
    let px = around.read(inside(around), (SIDE, SIDE), capture::Format::Rgba8);
    let px: Vec<[i32; 3]> = px.chunks_exact(4).map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect();
    // Signs are whiter, bluer or more golden than anything on the map; the walls of the sewers come close to white.
    let sign: Vec<bool> = px.iter().map(|&[r, g, b]| r.min(g).min(b) >= WHITE || (b >= 165 && b - r >= 36) || (r >= 218 && g >= 200 && r - b >= 32)).collect();
    let half = SIDE as f32 / 2.0;
    let mask = (0..n * n).map(|i| {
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
    atlas::Patch { side: SIDE, gray, mask }
}
