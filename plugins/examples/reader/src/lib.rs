//! Finds the player on the maps of a made-up game by its minimap and tells the others.
//!
//! One search at a time. Near the last place while he is known; over both sheets when he is not. The wide
//! search is slow, so what it finds is only a hint: a near search on a new picture confirms it.
use buoy::{atlas, capture, facts, json, log, overlay, timer, types, Event, Settings};

const WALKING: &str = "silver:walking";
const MINIMAP: types::Area = types::Area { origin: types::Corner::TopLeft, x: 50.0 / 1080.0, y: 50.0 / 1080.0, w: 200.0 / 1080.0, h: 200.0 / 1080.0 };
/// Metres from the middle of the minimap to its rim, and sheet pixels in a metre.
const REACH: f64 = 60.0;
const PER_METRE: f64 = 2.0;
/// The player's own sign, as a part of the minimap's radius.
const SIGN: f32 = 0.10;
const RIM: f32 = 0.95;
const NEAR_SIDE: u32 = 96;
const WIDE_SIDE: u32 = 32;
const EVERY: u32 = 100;
/// Measured: the right place scores 0.91 and more in the fine search. The sewer looks nearly the same from the
/// opposite side after half a turn, and that wrong place still gets 0.79; a covered minimap gets 0.5.
const SURE: f32 = 0.85;
const HINT: f32 = 0.6;
/// What he can do in a second: sheet pixels, degrees.
const SPEED: f32 = 14.0;
const TURNING: f32 = 80.0;

struct Chart { file: &'static str, name: &'static str, floor: &'static str, x: f64, y: f64 }
const CHARTS: [Chart; 2] = [
    Chart { file: "map.png", name: "surface", floor: "", x: -512.0, y: -512.0 },
    Chart { file: "below.png", name: "sewer", floor: "B1", x: 40.0, y: -120.0 },
];

#[derive(Clone)]
struct Seen { place: atlas::Place, at: u64 }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Search { Near, Wide }

#[derive(Default)]
struct Reader {
    sheets: Option<atlas::Sheets>,
    /// The game shows the screen with the minimap, and nothing lies over the game.
    open: bool,
    covered: bool,
    walking: bool,
    /// The search under way and when its picture was taken.
    busy: Option<(Search, u64)>,
    /// The minimap has changed since that picture, and when that was first heard.
    stale: bool,
    moved: u64,
    last: Option<Seen>,
    misses: u32,
    told: bool,
}

buoy::plugin!(Reader);

impl buoy::Plugin for Reader {
    fn start(_: u64, _: Settings) -> Reader {
        let files: Vec<String> = CHARTS.iter().map(|c| c.file.to_string()).collect();
        let sheets = atlas::Sheets::open(&files).map_err(|e| log(&format!("sheets: {e}"))).ok();
        Reader { sheets, ..Reader::default() }
    }
    fn handle(&mut self, now: u64, events: Vec<Event>) {
        for e in events {
            match e.parts() {
                ("screen", WALKING, v) => { self.open = v == "open"; self.sight(now) }
                ("game", _, "covered" | "gone") => { self.covered = true; self.sight(now) }
                ("game", _, "front") => { self.covered = false; self.sight(now) }
                ("changed", "minimap", _) => { self.changed(now); self.go(now) }
                ("timer", "again", _) => { self.changed(now); self.go(now) }
                ("found", "near", _) => self.near(now),
                ("found", "wide", _) => self.wide(now),
                _ => {}
            }
        }
    }
}

impl Reader {
    /// Is the minimap to be seen?
    fn sight(&mut self, now: u64) {
        match (self.walking, self.open && !self.covered) {
            (false, true) => self.begin(now),
            (true, false) => self.stop(),
            _ => {}
        }
    }

    fn changed(&mut self, now: u64) {
        if !self.stale { self.moved = now }
        self.stale = true;
    }

    fn begin(&mut self, now: u64) {
        self.walking = true;
        if let Err(e) = capture::watch("minimap", MINIMAP, EVERY, 0.02, 0) { log(&format!("watch: {e}")); }
        self.changed(now);
        self.go(now);
    }

    fn stop(&mut self) {
        self.walking = false;
        capture::unwatch("minimap");
        timer::cancel("again");
        self.busy = None;
        self.last = None;
        self.misses = 0;
        self.unknown();
    }

    /// Starts the next search, unless one is under way or there is nothing new to see.
    fn go(&mut self, now: u64) {
        if !self.walking || !self.stale { return }
        if self.busy.is_some_and(|(_, at)| now < at + 3000) { return }
        let Some(frame) = capture::look(MINIMAP) else { timer::after("again", 200); return };
        let moved = self.moved.saturating_sub(2 * EVERY as u64);
        self.stale = false;
        let Some(sheets) = &self.sheets else { return };
        let (kind, how) = match &self.last {
            Some(s) => {
                // As long as no change was heard he has stood still.
                let since = (now - s.at.max(moved)) as f32 / 1000.0;
                (Search::Near, atlas::Search {
                    turns: around(s.place.turn, (TURNING * since + 6.0).min(180.0), 2.0),
                    scales: vec![scale(NEAR_SIDE)],
                    near: vec![atlas::Place { scale: scale(NEAR_SIDE) as f64, ..s.place.clone() }],
                    radius: SPEED * since + 4.0,
                })
            }
            None => (Search::Wide, atlas::Search { turns: around(0.0, 178.0, 4.0), scales: vec![scale(WIDE_SIDE)], near: vec![], radius: 0.0 }),
        };
        let (id, side) = if kind == Search::Near { ("near", NEAR_SIDE) } else { ("wide", WIDE_SIDE) };
        atlas::locate(id, sheets, &patch(&frame, side), &how);
        self.busy = Some((kind, now));
    }

    fn near(&mut self, now: u64) {
        let Some((Search::Near, at)) = self.busy else { return };
        self.busy = None;
        match best("near") {
            Some(p) if p.score >= SURE => {
                self.misses = 0;
                self.tell(&p);
                self.last = Some(Seen { place: p, at });
            }
            _ => {
                // Once more around the last place, then over both sheets. If the place was only a hint, something
                // may lie over the minimap for long: searching the same picture again finds the same.
                self.misses += 1;
                if self.told { self.changed(at) }
                if !self.told || self.misses >= 2 {
                    self.last = None;
                    self.unknown();
                }
            }
        }
        self.go(now);
    }

    fn wide(&mut self, now: u64) {
        let Some((Search::Wide, at)) = self.busy else { return };
        self.busy = None;
        if let Some(p) = best("wide") {
            if p.score >= HINT {
                self.last = Some(Seen { place: p, at });
                self.changed(at);
            }
        }
        self.go(now);
    }

    fn tell(&mut self, p: &atlas::Place) {
        let Some(c) = CHARTS.get(p.sheet as usize) else { return };
        let (x, y) = (c.x + p.at.x / PER_METRE, c.y + p.at.y / PER_METRE);
        let turn = p.turn.rem_euclid(360.0);
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let fact = json::json!({ "chart": c.name, "floor": c.floor, "or": [], "x": round(x), "y": round(y), "turn": round(turn as f64), "sure": round(p.score as f64) });
        if let Err(e) = facts::publish("position@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        overlay::view("minimap", c.name, MINIMAP, true, types::Point { x, y }, REACH * 2.0 / MINIMAP.w as f64, turn);
        self.told = true;
    }

    fn unknown(&mut self) {
        if !std::mem::take(&mut self.told) { return }
        if let Err(e) = facts::publish("position@1", None, false) { log(&format!("publish: {e}")); }
        overlay::end_view("minimap");
    }
}

fn best(id: &str) -> Option<atlas::Place> {
    match atlas::places(id) {
        Ok(p) => p.into_iter().next(),
        Err(e) => { log(&format!("{id}: {e}")); None }
    }
}

/// Sheet pixels for one pixel of a patch of that side.
fn scale(side: u32) -> f32 { (REACH * 2.0 * PER_METRE) as f32 / side as f32 }

fn around(middle: f32, reach: f32, step: f32) -> Vec<f32> {
    let n = (reach / step).ceil() as i32;
    (-n..=n).map(|i| middle + i as f32 * step).collect()
}

fn patch(frame: &capture::Frame, side: u32) -> atlas::Patch {
    let (w, h) = frame.size();
    let gray = frame.read(types::Cut { x: 0, y: 0, w, h }, (side, side), capture::Format::Gray8);
    let half = side as f32 / 2.0;
    let mask = (0..side * side).map(|i| {
        let (x, y) = ((i % side) as f32 + 0.5 - half, (i / side) as f32 + 0.5 - half);
        let r = (x * x + y * y).sqrt() / half;
        if r > SIGN && r < RIM { 255 } else { 0 }
    }).collect();
    atlas::Patch { side, gray, mask }
}
