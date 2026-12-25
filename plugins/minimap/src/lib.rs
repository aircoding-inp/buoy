//! What the plugins of most games have in common: they find the player by laying the minimap upon the game's map, and tell what
//! is to be collected there. What differs is a `Game`: how its minimap looks, and how its map and places are read.
//!
//! The map comes in two sizes. The small one shows all of it and is there first: on it the player is looked for everywhere. Of the
//! large one only a window around him is fetched and kept.
mod arrow;
mod big;
pub mod map;

pub use buoy;
pub use big::Open;
pub use map::{Chart, Grid, Made, Tile};
use buoy::{Area, Corner, Cut, Event, Point, Settings, atlas, capture, facts, json, log, overlay, store, timer};

/// How the minimap looks. Lengths in pixels of a picture 1440 high; the game draws it alike in every size.
pub struct Look {
    /// Its middle, from this corner; several if the game's interface comes in more than one form.
    pub corner: Corner, pub at: &'static [(f32, f32)],
    /// How far it shows nothing but the map, and from where on, with the arrow and what surrounds it in the middle.
    pub outer: f32, pub inner: f32,
    /// Metres in a pixel; several if the game changes that.
    pub metres: &'static [f64],
    /// How many of these, the first ones, he is looked for with everywhere: looking with all of them takes longer.
    pub first: usize,
    /// Signs drawn on the map, which are not compared.
    pub sign: fn([i32; 3]) -> bool,
    /// How bright a pixel is that is compared: `light`, unless what lies under the map shines through it.
    pub light: fn([i32; 3]) -> i32,
    /// Only thin bright lines are compared: by how much, times this, a pixel is brighter than those around it.
    pub lines: Option<i32>,
    pub arrow: Arrow,
    pub open: Open,
}
/// The player's arrow: what colour it has, how far from the middle it reaches, and how large it is, least and most.
pub struct Arrow { pub is: fn([i32; 3]) -> bool, pub reach: f32, pub size: (f32, f32) }

pub fn light([r, g, b]: [i32; 3]) -> i32 { (r * 77 + g * 151 + b * 28) >> 8 }

pub type Lists = &'static [(&'static str, &'static str)];
pub trait Game: 'static {
    const LOOK: Look;
    /// The lists of the pictures of the kinds, and how the addresses on each begin: its source.
    const ICONS: Lists;
    /// The same for the pictures of the small map, which the host fetches as a whole, and of the large one, fetched when needed.
    const SMALL: Lists = &[("small.txt", "")];
    const LARGE: Lists = &[("large.txt", "")];
    /// What the files of its data sources come to.
    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, settings: &Settings) -> Result<Made, String>;
}

const PLACES: &str = "places.json";
const WINDOW: &str = "window.json";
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
const DROP: f32 = 0.6;
const ALIKE: f32 = 0.85;
/// The small map alone convinces nobody: on a part of it with hardly anything drawn some spot is always a little alike. A place found
/// there counts once the large map shows it as well as this.
const PROVEN: f32 = 0.6;
const AROUND: f64 = 150.0;
/// How much of the minimap has to lie on what is drawn of a map, for him to be found there at first. Where a map ends only a part is
/// compared, and a part is soon like something.
const COVERED: f64 = 0.75;
/// One that leads less counts once it has moved along with him so many times in a row, by so many metres each time: a wrong one would
/// jump about.
const MOVES: u32 = 2;
const MOVED: f64 = 3.0;
/// Milliseconds.
const REST: u32 = 10_000;

#[derive(Clone, Copy)]
struct Seen { chart: usize, x: f64, y: f64, at: u64, /// Metres in a pixel of a picture 1440 high.
    metres: f64 }
#[derive(Clone, Copy, PartialEq)]
enum Busy { No, Near { at: u64, window: bool, wide: bool }, Whole { at: u64, how: How } }
/// Where he is looked for. `Wide`: further around than he can have walked. Everywhere, and if that does not tell, where the `Opened` map
/// was, and then `Fine`, where the minimap shows less.
#[derive(Clone, Copy, PartialEq)]
enum How { Near, Wide, Opened, Fine }
struct Window { chart: usize, x: u32, y: u32, sheets: Option<atlas::Sheets> }

/// Of a chart, of its small map or of its large one: from where and how large.
struct Part { chart: usize, from: (u32, u32), size: (u32, u32) }

pub struct Reader<G: Game> {
    charts: Vec<Chart>,
    parts: Vec<Part>,
    small: Option<atlas::Sheets>,
    /// The spots where the minimap shows less, on the large map: on the small one it would be too small.
    spots: Vec<Part>,
    fine: Option<atlas::Sheets>,
    /// Those two are of use only while it is not known where he is, and they are most of what this plugin takes.
    resting: bool,
    window: Option<Window>,
    /// Which of the places it can have on the screen the minimap was last seen at.
    form: usize,
    seeing: bool,
    covered: bool,
    busy: Busy,
    /// The minimap has changed since the last picture, and when that was first heard.
    stale: bool,
    moved: u64,
    last: Option<Seen>,
    following: bool,
    proven: bool,
    score: f32,
    turn: f32,
    /// The best place that did not count yet, and how often it has moved along.
    maybe: Option<(Seen, u32)>,
    fails: u32,
    wait: u64,
    blind: bool,
    told: Option<(Seen, f32)>,
    /// Other floors that look the same where he is.
    or: Vec<usize>,
    /// The best score anywhere, while it is looked closer.
    top: f32,
    big: big::Big,
    of: std::marker::PhantomData<G>,
}

/// Makes this game's reader the plugin.
#[macro_export]
macro_rules! game { ($game:ty) => { type ThisReader = $crate::Reader<$game>; $crate::buoy::plugin!(ThisReader); }; }

fn version(b: &[u8]) -> String { format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))) }
fn keep(name: &str, b: &[u8]) { if store::get(name).is_none_or(|old| old != b) && let Err(e) = store::set(name, Some(b)) { log(&format!("{name}: {e}")); } }

impl<G: Game> buoy::Plugin for Reader<G> {
    fn start(_: u64, settings: Settings) -> Self {
        let mut s = Reader { charts: vec![], parts: vec![], small: None, spots: vec![], fine: None, resting: false, window: None, form: 0, seeing: false, covered: false, busy: Busy::No, stale: false, moved: 0, last: None, following: false, proven: false, score: 0.0, turn: 0.0, maybe: None, fails: 0, wait: 0, blind: false, told: None, or: vec![], top: 0.0, big: Default::default(), of: std::marker::PhantomData };
        match G::read(&|f| store::file(f).map_err(|e| format!("{f}: {e}")), &settings) { Ok(m) => s.know(m), Err(e) => log(&e) }
        s
    }
    fn handle(&mut self, now: u64, events: Vec<Event>) {
        for e in events {
            match e.parts() {
                ("game", _, "covered" | "gone") => { self.covered = true; self.sight(now, false) }
                ("game", _, "front") => { self.covered = false; self.sight(now, true) }
                ("changed", "minimap", _) => { self.changed(now); self.go(now) }
                ("timer", "again", _) => self.go(now),
                ("timer", "rest", _) => self.rest(),
                ("timer", "blind", _) => { self.unknown(); (self.fails, self.wait) = (0, 0); self.watch_open(now, true) }
                ("changed", "open", _) => self.open_moved(),
                ("changed", "open-rests", _) | ("timer", "open-again", _) => self.open_rests(now),
                ("found", id, _) if id.starts_with("open") => self.open_found(now, id),
                ("timer", "open-files", _) => self.drop_open(),
                ("timer", "files", _) => { self.open(); self.changed(now); self.go(now) }
                ("found", "near", _) => self.near(now),
                ("found", "whole", _) => self.whole(now),
                // They come one after the other. What failed the host will have tried again after a minute.
                ("file", _, how) => timer::after("files", if how == "failed" { 61_000 } else { 300 }),
                _ => {}
            }
        }
    }
}

impl<G: Game> Reader<G> {
    const SIZE: f32 = G::LOOK.outer * 2.0;
    fn minimap(form: usize) -> Area {
        let (x, y) = G::LOOK.at[form];
        Area { origin: G::LOOK.corner, x: (x - G::LOOK.outer) / 1440.0, y: (y - G::LOOK.outer) / 1440.0, w: Self::SIZE / 1440.0, h: Self::SIZE / 1440.0 }
    }

    fn know(&mut self, m: Made) {
        let places = m.places.into_bytes();
        keep(PLACES, &places);
        let lists = |all: Lists, files: &[(&str, &str)]| for (list, from) in all { keep(list, files.iter().filter_map(|(n, a)| Some(format!("{n}\t{}\n", a.strip_prefix(from)?))).collect::<String>().as_bytes()); };
        fn named(t: &Tile) -> (&str, &str) { (&t.name, &t.address) }
        lists(G::ICONS, &m.icons.iter().map(|(n, a)| (n.as_str(), a.as_str())).collect::<Vec<_>>());
        lists(G::LARGE, &m.charts.iter().filter_map(|c| c.large.as_ref()).flat_map(|g| &g.tiles).map(named).collect::<Vec<_>>());
        self.charts = m.charts;
        self.parts = self.charts.iter().enumerate().flat_map(|(chart, c)| c.small.parts(PART, LAP).into_iter().map(move |(from, size)| Part { chart, from, size })).collect();
        for (i, p) in self.parts.iter().enumerate() { keep(&format!("part-{i}.json"), self.charts[p.chart].small.plan(p.from, p.size).as_bytes()); }
        self.spots = self.charts.iter().enumerate().filter_map(|(chart, c)| Some((chart, c, c.large.as_ref()?))).flat_map(|(chart, c, g)| c.spots.iter().filter_map(move |[x0, y0, x1, y1]| {
            let ((a, b), (c, d)) = (g.inside(*x0, *y0), g.inside(*x1, *y1));
            (c > a && d > b).then_some(Part { chart, from: (a, b), size: (c - a, d - b) })
        })).collect();
        let mut all: Vec<&Tile> = self.charts.iter().flat_map(|c| &c.small.tiles).collect();
        for (i, p) in self.spots.iter().enumerate() {
            let Some(g) = &self.charts[p.chart].large else { continue };
            keep(&format!("spot-{i}.json"), g.plan(p.from, p.size).as_bytes());
            for t in g.within(p.from, p.size) { if !all.iter().any(|a| a.name == t.name) { all.push(t); } }
        }
        lists(G::SMALL, &all.into_iter().map(named).collect::<Vec<_>>());
        if let Err(e) = facts::publish("places@1", Some(&json::json!({ "file": PLACES, "version": version(&places) }).to_string()), false) { log(&format!("publish: {e}")); }
        self.plan_open();
        self.open();
    }
    /// The sheets that are not open yet. What is missing for one is on its way then, and a `file` event tells of it.
    fn open(&mut self) {
        if self.small.is_none() && !self.resting && !self.charts.is_empty() {
            let files: Vec<String> = (0..self.parts.len()).map(|i| format!("part-{i}.json")).collect();
            self.small = atlas::Sheets::open(&files).ok();
        }
        if self.fine.is_none() && !self.resting && !self.spots.is_empty() {
            let files: Vec<String> = (0..self.spots.len()).map(|i| format!("spot-{i}.json")).collect();
            self.fine = atlas::Sheets::open(&files).ok();
        }
        if let Some(w) = self.window.as_mut().filter(|w| w.sheets.is_none()) { w.sheets = atlas::Sheets::open(&[WINDOW.into()]).ok(); }
    }
    /// Once he has been followed for a while on the large map alone.
    fn rest(&mut self) {
        if !self.following { return }
        if !self.proven || self.window.as_ref().is_none_or(|w| w.sheets.is_none()) { return timer::after("rest", REST) }
        (self.small, self.fine, self.resting) = (None, None, true);
    }
    /// The part of the large map he is on.
    fn follow(&mut self, s: Seen) {
        let Some(g) = &self.charts[s.chart].large else { return };
        let at = g.pixel(s.x, s.y);
        let size = [g.size.0.min(WIDE), g.size.1.min(WIDE)];
        if let Some(w) = &self.window && w.chart == s.chart {
            let inside = |p: f64, from: u32, size: u32, all: u32| { let edge = size as f64 / 6.0; (p - from as f64 > edge || from == 0) && ((from + size) as f64 - p > edge || from + size >= all) };
            if inside(at.x, w.x, size[0], g.size.0) && inside(at.y, w.y, size[1], g.size.1) { return }
        }
        let start = |p: f64, size: u32, all: u32| (p - size as f64 / 2.0).clamp(0.0, (all - size) as f64) as u32;
        let (x, y) = (start(at.x, size[0], g.size.0), start(at.y, size[1], g.size.1));
        keep(WINDOW, g.plan((x, y), (size[0], size[1])).as_bytes());
        self.window = Some(Window { chart: s.chart, x, y, sheets: None });
        self.open();
    }

    fn sight(&mut self, now: u64, on: bool) {
        if on == std::mem::replace(&mut self.seeing, on) { return }
        if on {
            if let Err(e) = capture::watch("minimap", Self::minimap(self.form), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
            (self.fails, self.wait) = (0, 0);
            self.changed(now);
            self.go(now);
        } else {
            capture::unwatch("minimap");
            timer::cancel("again");
            self.busy = Busy::No;
            self.unknown();
            self.watch_open(now, false);
        }
    }
    fn changed(&mut self, now: u64) { if !std::mem::replace(&mut self.stale, true) { self.moved = now } }

    /// Starts the next search, unless one is under way or there is nothing new to see.
    fn go(&mut self, now: u64) {
        if !self.seeing || self.covered || !self.stale || self.busy != Busy::No || now < self.wait { return }
        self.seek(now, How::Near);
    }
    fn seek(&mut self, now: u64, how: How) {
        let alone = self.following && self.last.is_some_and(|l| self.window.as_ref().is_some_and(|w| w.chart == l.chart && w.sheets.is_some()));
        if self.resting && !alone { self.resting = false; self.open(); timer::after("rest", REST); }
        if self.small.is_none() && !alone { return }
        // Without its arrow the minimap is covered, or this is another screen.
        let forms = G::LOOK.at.len();
        let mut found = None;
        for form in (self.form..self.form + forms).map(|f| f % forms) {
            let Some(frame) = capture::look(Self::minimap(form)) else { timer::after("again", 200); return };
            if let Some(turn) = arrow::read(&frame, &G::LOOK) { found = Some((form, frame, turn)); break }
        }
        self.stale = false;
        let Some((form, frame, turn)) = found else {
            if !std::mem::replace(&mut self.blind, true) { timer::after("blind", 600); }
            return;
        };
        if std::mem::take(&mut self.blind) { timer::cancel("blind"); }
        // What is on no map may be a sign on the opened one that looks like the arrow.
        if self.fails == 0 { self.watch_open(now, false); }
        self.turn = turn;
        capture::keep(&frame);
        if std::mem::replace(&mut self.form, form) != form && let Err(e) = capture::watch("minimap", Self::minimap(form), EVERY, 0.002, 0) { log(&format!("watch: {e}")); }
        let what = patch(&frame, &G::LOOK);
        let cell = (Self::SIZE / SIDE as f32) as f64;
        let search = |per: f64, near: Vec<atlas::Place>, radius: f64| atlas::Search { turns: vec![0.0], scales: G::LOOK.metres.iter().map(|m| (m * cell / per) as f32).collect(), near, radius: (radius / per) as f32 };
        let place = |sheet: usize, at: Point, from: (u32, u32)| atlas::Place { sheet: sheet as u32, at: Point { x: at.x - from.0 as f64, y: at.y - from.1 as f64 }, scale: 0.0, turn: 0.0, score: 0.0, runner_up: 0.0 };
        if let Some(l) = self.last.filter(|_| self.following) {
            // As long as no change was heard he has stood still.
            let since = now.saturating_sub(l.at.max(self.moved.saturating_sub(2 * EVERY as u64))) as f64 / 1000.0;
            let wide = how == How::Wide;
            let radius = if wide { AROUND } else { SPEED * since + SLACK };
            let c = &self.charts[l.chart];
            let window = self.window.as_ref().filter(|w| w.chart == l.chart).and_then(|w| Some((w, w.sheets.as_ref()?, c.large.as_ref()?)));
            match window {
                Some((w, on, g)) => atlas::locate("near", on, &what, &search(g.per, vec![place(0, g.pixel(l.x, l.y), (w.x, w.y))], radius)),
                None => if let Some(small) = &self.small { atlas::locate("near", small, &what, &search(c.small.per, self.parts.iter().enumerate().filter(|(_, p)| p.chart == l.chart).map(|(i, p)| (p, place(i, c.small.pixel(l.x, l.y), p.from))).filter(|(p, at)| (0.0..p.size.0 as f64).contains(&at.at.x) && (0.0..p.size.1 as f64).contains(&at.at.y)).map(|(_, at)| at).collect(), radius)) },
            }
            self.busy = Busy::Near { at: now, window: window.is_some(), wide };
        } else {
            // Every chart has as many metres in a pixel of its small map, and of its large one.
            let wide = |scale: f32, per: f64| scale as f64 * SIDE as f64 >= LEAST && per > 0.0;
            let mut search_all = search(self.charts[0].small.per, vec![], 0.0);
            search_all.scales.truncate(G::LOOK.first);
            if how == How::Fine && let Some(on) = &self.fine && let Some(g) = &self.charts[self.spots[0].chart].large {
                // Those that were too small before.
                let small = search_all.scales;
                search_all = search(g.per, vec![], 0.0);
                search_all.scales.truncate(G::LOOK.first);
                search_all.scales = search_all.scales.iter().zip(small).filter(|(_, s)| !wide(*s, 1.0)).map(|(s, _)| *s).collect();
                atlas::locate("whole", on, &what, &search_all);
            } else if let Some(small) = &self.small {
                search_all.scales.retain(|s| wide(*s, 1.0));
                if how == How::Opened {
                    let hints = self.hinted(now);
                    search_all.radius = hints.iter().map(|(_, h)| h.around / self.charts[0].small.per).fold(0.0, f64::max) as f32;
                    search_all.near = hints.iter().map(|(i, h)| { let p = &self.parts[*i]; place(*i, self.charts[p.chart].small.pixel(h.x, h.y), p.from) }).collect();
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
        let chart = self.last.map_or(0, |l| l.chart);
        let best = Self::answer("near").into_iter().next().filter(|p| p.score >= if window && !self.proven { PROVEN } else if wide { ENOUGH.max(self.score * ALIKE).max(p.runner_up + LEAD) } else { FOLLOWS.max(self.score * DROP) }).filter(|p| !wide || self.covered(p, at));
        match (best, &self.window) {
            (Some(p), Some(w)) if window => {
                let Some(g) = &self.charts[chart].large else { return };
                let s = Self::seen(chart, g, (w.x, w.y), &p, at);
                self.found(now, s, p.score, true);
            }
            (Some(p), _) => { let s = self.seen_on(false, &p, at); self.found(now, s, p.score, self.proven) }
            (None, _) if !self.proven => { self.following = false; self.later(now) }
            (None, _) if !wide => { self.changed(at); return self.seek(now, How::Wide) }
            // Then everywhere, on a new picture.
            (None, _) => { (self.following, self.proven) = (false, false); self.unknown(); self.changed(at) }
        }
        self.go(now);
    }
    fn whole(&mut self, now: u64) {
        let Busy::Whole { at, how } = self.busy else { return };
        self.busy = Busy::No;
        let fine = how == How::Fine;
        let all = Self::answer("whole");
        if how == How::Near { self.top = all.first().map_or(0.0, |b| b.score); }
        // Where parts lap over each other the same spot is found twice.
        let next = |b: &atlas::Place| {
            let s = self.seen_on(fine, b, at);
            let same = |p: &atlas::Place| { let o = self.seen_on(fine, p, at); (o.chart == s.chart || self.floors(o.chart, s.chart)) && buoy::far(o.x - s.x, o.y - s.y) < G::LOOK.outer as f64 * s.metres / 4.0 };
            all.iter().filter(|p| !std::ptr::eq(*p, b)).map(|p| if same(p) { p.runner_up } else { p.score }).fold(b.runner_up, f32::max)
        };
        let whole = |b: &atlas::Place| if !fine { self.covered(b, at) } else {
            let (part, half) = (&self.spots[b.sheet as usize], SIDE as f64 * b.scale / 2.0 * 0.8);
            let inside = |p: f64, size: u32| (half..size as f64 - half).contains(&p);
            inside(b.at.x, part.size.0) && inside(b.at.y, part.size.1)
        };
        let best = all.iter().find(|b| whole(b)).filter(|b| b.score >= if how == How::Opened { ENOUGH.max(self.top * ALIKE) } else { ENOUGH });
        let rival = best.map_or(0.0, next);
        let second = all.first().map_or(0.0, next);
        let sure = best.is_some_and(|b| b.score >= rival + LEAD);
        let along = best.filter(|_| how == How::Near).map(|b| {
            let s = self.seen_on(fine, b, at);
            let times = self.maybe.map_or(0, |(old, times)| {
                let way = buoy::far(s.x - old.x, s.y - old.y);
                if old.chart != s.chart || way > SPEED * (at - old.at) as f64 / 1000.0 + SLACK { 0 } else { times + (way >= MOVED) as u32 }
            });
            // As long as he stands, what is compared stays the same.
            match self.maybe { Some((old, before)) if times > 0 && times == before => (old, times), _ => (s, times) }
        });
        if how == How::Near { self.maybe = along; }
        match best.filter(|_| sure || along.is_some_and(|a| a.1 >= MOVES)) {
            Some(p) => {
                let mut s = self.seen_on(fine, p, at);
                self.or = all.iter().filter(|o| o.score >= p.score - LEAD).map(|o| self.seen_on(fine, o, at)).filter(|o| self.floors(o.chart, s.chart) && buoy::far(o.x - s.x, o.y - s.y) < G::LOOK.outer as f64 * s.metres / 4.0).map(|o| o.chart).collect();
                // Of floors that look the same he is on the one that was open.
                let open: Vec<usize> = std::iter::once(s.chart).chain(self.or.iter().copied()).filter(|c| self.big.hints(now).iter().any(|h| h.chart == *c)).collect();
                if let [one] = open[..] { s.chart = one; self.or.clear(); }
                self.found(now, s, p.score, fine || self.charts[s.chart].large.is_none());
                // The large map is asked at once, not only when he moves.
                if !self.proven { self.changed(at); }
                timer::after("rest", REST);
            }
            None if how == How::Near && !self.hinted(now).is_empty() => return self.seek(now, How::Opened),
            None if !fine && self.fine.is_some() => return self.seek(now, How::Fine),
            None => {
                if self.fails == 0 && let Some(b) = all.first() { let s = self.seen_on(fine, b, at); log(&format!("nowhere: at best {:.2} on {} at {:.0} {:.0}, the next {:.2}", b.score, self.charts[s.chart].id, s.x, s.y, second)); }
                self.later(now);
                self.watch_open(now, true);
            }
        }
        self.go(now);
    }

    /// Such a search is not for free, and there may be places that no map shows.
    fn later(&mut self, now: u64) {
        self.unknown();
        self.fails += 1;
        let wait = 250 << self.fails.min(5);
        self.wait = now + wait;
        self.changed(now);
        timer::after("again", wait as u32);
    }

    fn floors(&self, a: usize, b: usize) -> bool { a != b && self.charts[a].world() == self.charts[b].world() }

    fn seen(chart: usize, on: &Grid, from: (u32, u32), p: &atlas::Place, at: u64) -> Seen {
        let (x, y) = on.metres(Point { x: p.at.x + from.0 as f64, y: p.at.y + from.1 as f64 });
        Seen { chart, x, y, at, metres: p.scale * on.per * (SIDE as f32 / Self::SIZE) as f64 }
    }
    fn seen_on(&self, fine: bool, p: &atlas::Place, at: u64) -> Seen {
        let part = &if fine { &self.spots } else { &self.parts }[p.sheet as usize];
        let c = &self.charts[part.chart];
        Self::seen(part.chart, c.large.as_ref().filter(|_| fine).unwrap_or(&c.small), part.from, p, at)
    }

    /// On the small maps.
    fn covered(&self, p: &atlas::Place, at: u64) -> bool {
        let s = self.seen_on(false, p, at);
        self.charts[s.chart].small.covers(s.x, s.y, G::LOOK.outer as f64 * s.metres) >= COVERED
    }
    fn found(&mut self, now: u64, s: Seen, score: f32, proven: bool) {
        (self.last, self.following, self.proven, self.maybe, self.score) = (Some(s), true, proven, None, score);
        self.follow(s);
        if !proven { return }
        (self.fails, self.wait) = (0, 0);
        self.watch_open(now, false);
        self.big.over();
        let turned = |from: f32| ((from - self.turn + 540.0).rem_euclid(360.0) - 180.0).abs();
        if self.told.is_some_and(|(t, turn)| t.chart == s.chart && buoy::far(t.x - s.x, t.y - s.y) < 0.05 && turned(turn) < 0.5) { return }
        self.told = Some((s, self.turn));
        let c = &self.charts[s.chart];
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let fact = json::json!({ "chart": c.id, "floor": c.floor, "or": self.or.iter().map(|o| self.charts[*o].id.as_str()).collect::<Vec<_>>(), "x": round(s.x), "y": round(s.y), "turn": round(self.turn as f64), "sure": round(score as f64) });
        if let Err(e) = facts::publish("position@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
        overlay::view("minimap", &c.id, Self::minimap(self.form), true, Point { x: s.x, y: s.y }, s.metres * 1440.0, 0.0);
    }
    fn unknown(&mut self) {
        self.blind = false;
        timer::cancel("blind");
        if self.told.take().is_none() { return }
        if let Err(e) = facts::publish("position@1", None, false) { log(&format!("publish: {e}")); }
        overlay::end_view("minimap");
    }
}

/// The minimap in grey, without the arrow, the rim and the signs on it.
fn patch(minimap: &capture::Frame, look: &Look) -> atlas::Patch {
    let (w, h) = minimap.size();
    let n = SIDE as usize;
    let px = minimap.read(Cut { x: 0, y: 0, w, h }, (SIDE, SIDE), capture::Format::Rgba8);
    let px: Vec<[i32; 3]> = px.chunks_exact(4).map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect();
    let sign: Vec<bool> = px.iter().map(|&p| (look.sign)(p)).collect();
    let (half, inner) = (SIDE as f32 / 2.0, look.inner / look.outer);
    let mask = (0..n * n).map(|i| {
        let (x, y) = (i % n, i / n);
        let far = ((x as f32 + 0.5 - half) / half).hypot((y as f32 + 0.5 - half) / half);
        let signs = (y.saturating_sub(2)..(y + 3).min(n)).any(|y| (x.saturating_sub(2)..(x + 3).min(n)).any(|x| sign[y * n + x]));
        if (inner..0.98).contains(&far) && !signs { 255 } else { 0 }
    }).collect();
    let mut gray: Vec<i32> = px.iter().map(|&p| (look.light)(p).clamp(0, 255)).collect();
    if let Some(times) = look.lines {
        gray = (0..n * n).map(|i| {
            let (x, y) = (i % n, i / n);
            let around: Vec<i32> = (y.saturating_sub(3)..(y + 4).min(n)).flat_map(|y| (x.saturating_sub(3)..(x + 4).min(n)).map(move |x| y * n + x)).filter(|j| !sign[*j]).map(|j| gray[j]).collect();
            ((gray[i] - around.iter().sum::<i32>() / around.len().max(1) as i32) * times).clamp(0, 255)
        }).collect();
    }
    let gray = gray.into_iter().map(|g| g as u8).collect();
    atlas::Patch { side: SIDE, gray, mask }
}
