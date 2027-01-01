//! The large map the player has opened: which map it shows and where, so that all may draw on it. Nobody says that it is open:
//! once the minimap is gone, or fits nowhere, and the picture rests, it is compared with all maps. What it showed also tells where
//! to look for the player afterwards: they were on it when they opened it, and are on it when they used it to travel.
use crate::{Game, Reader};
use buoy::{Area, Corner, Point, atlas, capture, facts, json, log, overlay, store, timer};

/// How the opened map looks. Lengths in pixels of a picture 1440 high, from its middle.
pub struct Open {
    /// The part of the screen without the game's own panels, and in its middle, as the map opens, the player: x, y, width and height.
    pub part: [f32; 4],
    /// Up to where the map is seen while a panel of the game lies on its right side, from the middle: that part is tried when all of it
    /// is like no map.
    pub beside: Option<f32>,
    /// Metres in a pixel, at least and at most.
    pub metres: (f64, f64),
    /// How bright it is where nothing is drawn, if that is not as on the minimap, and how many metres of that are seen around a map at
    /// least when he stands at its edge. All of the drawing is then compared as it is.
    pub ground: Option<(u8, f64)>,
}

/// What is watched for movement: small, because a few pixels do not change the brightness of large cells.
const MIDDLE: Area = Area { origin: Corner::Middle, x: -0.2, y: -0.2, w: 0.4, h: 0.4 };
const EVERY: u32 = 100;
/// How much of it may differ while the map stands still: signs on it glow.
const GLOW: f32 = 0.05;
/// How long it has to stand still before it is worth a search, in milliseconds.
const REST: u32 = 200;
/// Score, and how far ahead of any other place. On about 100 pictures of five games the right place mostly had 0.75 and more, and
/// 0.55 to 0.65 where clouds lay on what the player has not explored; wrong ones had up to 0.68, but the next was as good, and one
/// bare square room had 0.62 with 0.21 less for the next. From the first score on, a game may ask for a longer lead: `Game::AHEAD`.
const SURE: [f32; 2] = [0.65, 0.55];
const FAR_AHEAD: f32 = 0.25;
/// Other screens rest too. Each time none of the maps was like it, twice as long passes before the next search; but not where a map was
/// seen since the minimap went: that is the map, whatever lies on it for now.
const WAIT: u64 = 2000;
/// Nor is it looked for again before so many times as long as that took have passed, once it was for so many times since the minimap went:
/// in menus the picture rests and moves on all the time, and on a slow phone one search takes seconds. The first ones are free, for a map
/// that opens slides about at first.
const PAUSES: u64 = 4;
const FREE: u32 = 2;
/// For so long what it showed counts for something after it was closed: to travel takes a while.
const COUNTS: u64 = 60_000;
/// The sheets are needed again soon, or not at all.
const KEPT: u32 = 60_000;
/// Pixels of all sheets together.
const MOST: u64 = 16 << 20;

/// What the screen showed: so many metres around this point.
#[derive(Clone, Copy)]
pub struct Spot { pub chart: usize, pub x: f64, pub y: f64, pub around: f64 }

#[derive(Default)]
pub struct Big {
    /// The minimap is gone.
    watched: bool,
    sheets: Option<atlas::Sheets>,
    /// The chart of each of them.
    on: Vec<usize>,
    /// Pixels of the small map for one of these sheets.
    by: u32,
    /// The size of the picture searched for.
    busy: Option<(u32, u32)>,
    /// Only what lies beside a panel is looked at, and drawn on.
    beside: bool,
    /// When the last search began because something changed.
    since: u64,
    /// And pixels of it around the map.
    around: u32,
    /// How often was asked: each search has a name of its own, or an old one's answer would be taken for a new one's.
    asked: u32,
    /// Chart, middle, and metres in a pixel of the screen.
    last: Option<Spot>,
    zoom: Option<f64>,
    shown: bool,
    told: bool,
    fails: u32,
    wait: u64,
    /// When the last search began, how long one takes, and how many ended without a map since the minimap went.
    began: u64,
    takes: u64,
    vain: u32,
    /// When it was opened, and last; and when it was closed.
    opened: Option<Spot>,
    seen: Option<Spot>,
    closed: u64,
}

impl Big {
    /// No map is shown, and none is looked for.
    pub(crate) fn idle(&self) -> bool { !self.told && self.busy.is_none() }
    fn name(&self) -> String { format!("open-{}", self.asked % 8) }
    /// Where he may be now.
    pub fn hints(&self, now: u64) -> Vec<Spot> { if now > self.closed + COUNTS { vec![] } else { self.opened.into_iter().chain(self.seen).collect() } }
    /// He was found, so all that is known better.
    pub fn over(&mut self) { if !self.watched { (self.opened, self.seen) = (None, None); } }
}

impl<G: Game> Reader<G> {
    const OPEN: Area = { let p = G::LOOK.open.part; Area { origin: Corner::Middle, x: p[0] / 1440.0, y: p[1] / 1440.0, w: p[2] / 1440.0, h: p[3] / 1440.0 } };
    /// Where the panel lies, if there is one.
    const PANEL: Option<Area> = match G::LOOK.open.beside { Some(to) => Some(Area { x: to / 1440.0, w: Self::OPEN.x + Self::OPEN.w - to / 1440.0, ..Self::OPEN }), None => None };
    /// What is looked at, and how far its middle is left of the middle of all, in pixels of a picture 1440 high.
    fn looked(&self) -> (Area, f64) {
        match Self::PANEL.filter(|_| self.big.beside) { Some(p) => (Area { w: Self::OPEN.w - p.w, ..Self::OPEN }, p.w as f64 * 720.0), None => (Self::OPEN, 0.0) }
    }

    /// How the sheets are made: a map each, coarser than the small map if there is much of it.
    pub(crate) fn plan_open(&mut self) {
        let charts = &self.charts[..self.inside.outside];
        let all: u64 = charts.iter().map(|c| c.small.size.0 as u64 * c.small.size.1 as u64).sum();
        let largest = charts.iter().map(|c| c.small.size.0 as u64 * c.small.size.1 as u64).max().unwrap_or(0);
        self.big.by = (0..5).map(|i| 1 << i).find(|by: &u32| { let by = (*by as u64).pow(2); all / by <= MOST && largest / by <= MOST }).unwrap_or(32);
        self.big.around = G::LOOK.open.ground.zip(self.charts.first()).map_or(0, |(g, c)| (g.1 / c.small.per) as u32 / self.big.by * self.big.by);
        for (i, c) in charts.iter().enumerate() { crate::keep(&format!("open-{i}.json"), c.small.coarse(self.big.by, self.big.around, G::LOOK.open.ground.map(|g| g.0), G::OPEN_GAPS, c.drawn).as_bytes()); }
    }

    /// The minimap is gone, or back.
    pub(crate) fn watch_open(&mut self, now: u64, on: bool) {
        if on == std::mem::replace(&mut self.big.watched, on) { return }
        if on {
            timer::cancel("open-files");
            (self.big.last, self.big.fails, self.big.wait, self.big.vain) = (None, 0, 0, 0);
            // While he is still looked for, what it showed before counts on.
            if now > self.big.closed + COUNTS { (self.big.opened, self.big.seen) = (None, None); }
            for (id, at, still) in [("open", Some(MIDDLE), 0), ("open-rests", Some(MIDDLE), REST), ("open-panel", Self::PANEL, REST)] {
                if let Some(at) = at && let Err(e) = capture::watch(id, at, EVERY, GLOW, still) { log(&format!("watch: {e}")); }
            }
        } else {
            for id in ["open", "open-rests", "open-panel"] { capture::unwatch(id); }
            timer::cancel("open-again");
            timer::after("open-files", KEPT);
            self.open_moved(now);
            if std::mem::take(&mut self.big.told) {
                if let Err(e) = facts::publish("map@1", None, false) { log(&format!("publish: {e}")); }
                self.big.closed = now;
                self.map_clue(now, None);
            }
        }
    }
    pub(crate) fn drop_open(&mut self) { self.big.sheets = None; }
    /// What is drawn on it would stand in the wrong place.
    pub(crate) fn open_moved(&mut self, now: u64) {
        if self.big.busy.take().is_some() { self.in_vain(now, self.big.takes.max(now.saturating_sub(self.big.began))); }
        if std::mem::take(&mut self.big.shown) { overlay::end_view("map"); }
    }

    /// A search ended without a map, or what it was for has moved on. Where a map was seen since the minimap went, the next may follow at once.
    fn in_vain(&mut self, now: u64, takes: u64) {
        (self.big.takes, self.big.vain) = (takes, self.big.vain + 1);
        if self.big.opened.is_none() && self.big.vain > FREE { self.big.wait = self.big.wait.max(now + PAUSES * takes); }
    }
    /// Where it was last, or where he was last if it has just been opened; else everywhere.
    pub(crate) fn open_rests(&mut self, now: u64) {
        if !self.big.watched || self.covered || self.charts.is_empty() || self.big.busy.is_some() && self.big.since == now { return }
        let before = self.big.last.or(self.last.filter(|_| self.big.opened.is_none()).map(|l| Spot { chart: l.chart, x: l.x, y: l.y, around: 0.0 }));
        // On a floor: where that is on the ground.
        let before = before.map(|s| Spot { chart: if s.chart < self.inside.outside { s.chart } else { (0..self.inside.outside).find(|c| self.floors(*c, s.chart)).unwrap_or(0) }, ..s });
        (self.big.beside, self.big.since) = (false, now);
        self.open_seek(now, before.zip(self.big.zoom));
    }
    /// A panel came or went, and the map below may not have moved. Often both come at once: one search will do.
    pub(crate) fn open_panel(&mut self, now: u64) {
        if self.big.busy.is_none() || self.big.since != now { self.open_moved(now); }
        self.open_rests(now);
    }
    fn open_seek(&mut self, now: u64, near: Option<(Spot, f64)>) {
        if now < self.big.wait { return timer::after("open-again", (self.big.wait - now) as u32) }
        if self.big.sheets.is_none() {
            // One that may never come is laid with the others once it has.
            self.big.on = (0..self.inside.outside).filter(|&i| { let c = &self.charts[i]; !c.late || c.small.tiles.iter().all(|t| store::file(&t.name).is_ok()) }).collect();
            let files: Vec<String> = self.big.on.iter().map(|i| format!("open-{i}.json")).collect();
            self.big.sheets = atlas::Sheets::open(&files).ok();
        }
        let (Some(on), Some(frame)) = (&self.big.sheets, capture::look(self.looked().0)) else { return };
        let size = frame.size();
        self.big.asked += 1;
        let id = self.big.name();
        // Metres in one of its pixels are so many of the sheet's.
        let (area, left) = self.looked();
        let per = |metres: f64| metres * (area.w * 1440.0 / size.0 as f32) as f64 / (self.charts[0].small.per * self.big.by as f64);
        let near: Vec<atlas::Place> = near.iter().filter_map(|(s, zoom)| {
            let sheet = self.big.on.iter().position(|c| *c == s.chart)? as u32;
            let (by, more, at) = (self.big.by as f64, self.big.around as f64, self.charts[s.chart].small.pixel(s.x - left * zoom, s.y));
            Some(atlas::Place { sheet, at: Point { x: (at.x + more) / by, y: (at.y + more) / by }, scale: per(*zoom), turn: 0.0, score: SURE[0] / 0.8, runner_up: 0.0 })
        }).collect();
        let (least, most) = G::LOOK.open.metres;
        atlas::survey(&id, on, &frame, &near, per(least), per(most));
        (self.big.busy, self.big.began) = (Some(size), now);
    }
    pub(crate) fn open_found(&mut self, now: u64, id: &str) {
        if id != self.big.name() { return }
        let Some(size) = self.big.busy.take() else { return };
        let all = Self::answer(id);
        let takes = now.saturating_sub(self.big.began);
        let (by, more) = (self.big.by as f64, self.big.around as f64);
        let (area, left) = self.looked();
        // The middle of all of the map, whichever part of it was looked at.
        let spot = |p: &atlas::Place| {
            let chart = self.big.on[p.sheet as usize];
            let g = &self.charts[chart].small;
            let (x, y) = g.metres(Point { x: p.at.x * by - more, y: p.at.y * by - more });
            let metres = p.scale * g.per * by * (size.0 as f32 / (area.w * 1440.0)) as f64;
            (Spot { chart, x: x + left * metres, y, around: metres * (Self::OPEN.w.hypot(Self::OPEN.h) * 720.0) as f64 }, metres)
        };
        let best = all.first().and_then(|b| {
            let (s, metres) = spot(b);
            // Another floor in the same spot is no other place, and the floor that is shown is most like itself.
            let same = |o: &atlas::Place| { let (o, _) = spot(o); self.floors(o.chart, s.chart) && buoy::far(o.x - s.x, o.y - s.y) < s.around / 4.0 };
            let next = all.iter().skip(1).filter(|o| !same(o)).map(|o| o.score).fold(b.runner_up, f32::max);
            let (least, most) = G::LOOK.open.metres;
            ([(SURE[0], G::AHEAD), (SURE[1], FAR_AHEAD)].iter().any(|(enough, lead)| b.score >= *enough && b.score >= next + lead) && (least * 0.9..most * 1.1).contains(&metres)).then_some((s, metres))
        });
        let nearest = all.first().map(&spot);
        // Asked before anything is told of it.
        let best = best.filter(|(s, metres)| self.map_clue(now, Some((s.chart, area, s.x - left * metres, s.y, *metres))));
        let Some((s, metres)) = best else {
            // A panel may lie on it.
            if Self::PANEL.is_some() && !std::mem::replace(&mut self.big.beside, true) { return self.open_seek(now, self.big.last.zip(self.big.zoom)); }
            if self.big.fails == 0 && let Some((b, (s, metres))) = all.first().zip(nearest) { log(&format!("no map: at best {:.2} on {} at {:.0} {:.0}, {metres:.3} metres a pixel, the next {:.2}", b.score, self.charts[s.chart].id, s.x, s.y, all.get(1).map_or(0.0, |o| o.score).max(b.runner_up))); }
            self.big.fails += 1;
            self.big.wait = now + (WAIT << if self.big.opened.is_some() { 0 } else { self.big.fails.min(5) });
            self.in_vain(now, takes);
            // The minimap is there and no map any more: it was closed.
            if self.fails > 0 && self.big.told { self.watch_open(now, false); self.wait = 0; self.go(now); }
            return;
        };
        (self.big.last, self.big.zoom, self.big.seen, self.big.fails, self.big.wait) = (Some(s), Some(metres), Some(s), 0, 0);
        self.big.opened.get_or_insert(s);
        let c = &self.charts[s.chart];
        let x = s.x - left * metres;
        overlay::view("map", &c.id, area, false, Point { x, y: s.y }, metres * 1440.0, 0.0);
        (self.big.shown, self.big.told) = (true, true);
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let fact = json::json!({ "chart": c.id, "x": round(x), "y": round(s.y), "wide": round(metres * area.w as f64 * 1440.0), "high": round(metres * area.h as f64 * 1440.0) });
        if let Err(e) = facts::publish("map@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
    }

    /// What the opened map showed, on the parts of the small map.
    pub(crate) fn hinted(&self, now: u64) -> Vec<(usize, Spot)> { self.on_parts(self.big.hints(now)) }
    pub(crate) fn on_parts(&self, spots: Vec<Spot>) -> Vec<(usize, Spot)> {
        spots.into_iter().flat_map(|h| self.parts.iter().enumerate().filter(move |(_, p)| {
            if p.chart != h.chart && !self.floors(p.chart, h.chart) { return false }
            let g = &self.charts[p.chart].small;
            let (at, r) = (g.pixel(h.x, h.y), h.around / g.per);
            let past = |v: f64, from: u32, size: u32| (from as f64 - v).max(v - (from + size) as f64).max(0.0);
            past(at.x, p.from.0, p.size.0).hypot(past(at.y, p.from.1, p.size.1)) < r
        }).map(move |(i, _)| (i, h))).take(16).collect()
    }
}
