//! The open world map: where it stands on the screen, so that all may draw on it.
use crate::{CHARTS, Chart, KINDS};
use buoy::json::json;
use buoy::{Area, Corner, Point, atlas, capture, facts, log, overlay};

/// The part of the screen without the game's own panels, measured in a picture 1440 high.
const PART: Area = Area { origin: Corner::Middle, x: -1152.0 / 1440.0, y: -576.0 / 1440.0, w: 2240.0 / 1440.0, h: 1152.0 / 1440.0 };
/// What lies free of the game's own buttons, seen from the whole picture: from below the bar at the top, and left of the zoom.
const TOP: f32 = 144.0 / 1440.0;
const RIGHT: f32 = 128.0 / 1440.0;
/// What is watched for movement: small, because a few pixels do not change the brightness of large cells.
const MIDDLE: Area = Area { origin: Corner::Middle, x: -0.2, y: -0.2, w: 0.4, h: 0.4 };
const EVERY: u32 = 100;
/// How much of it may differ while the map stands still: signs on it glow.
const GLOW: f32 = 0.05;
/// How long it has to stand still before it is worth a search.
const REST: u32 = 200;
/// Measured: the right sheet scores 0.81 and more, any other 0.6 at most.
const ENOUGH: f32 = 0.7;

#[derive(Default)]
pub struct Map {
    open: bool,
    shown: bool,
    /// Whether others know what it shows.
    told: bool,
    /// The kind of chart being searched on, and what is searched for.
    busy: Option<(usize, capture::Frame)>,
    /// The last answer; the map has seldom been moved far since.
    last: Option<(usize, atlas::Place)>,
}

impl Map {
    pub fn open(&mut self, open: bool) {
        if open == std::mem::replace(&mut self.open, open) { return }
        if open {
            for (id, still) in [("map", 0), ("map-rests", REST)] {
                if let Err(e) = capture::watch(id, MIDDLE, EVERY, GLOW, still) { log(&format!("watch: {e}")); }
            }
        } else {
            for id in ["map", "map-rests"] { capture::unwatch(id); }
            self.moved();
            if std::mem::take(&mut self.told) && let Err(e) = facts::publish("map@1", None, false) { log(&format!("publish: {e}")); }
        }
    }
    /// What is drawn on it would stand in the wrong place.
    pub fn moved(&mut self) {
        self.busy = None;
        if std::mem::take(&mut self.shown) { overlay::end_view("map"); }
    }
    pub fn rests(&mut self, sheets: &[atlas::Sheets]) {
        let Some(frame) = capture::look(PART).filter(|_| self.open) else { return };
        self.seek(frame, self.last.as_ref().map_or(0, |l| l.0), sheets);
    }
    fn seek(&mut self, frame: capture::Frame, kind: usize, sheets: &[atlas::Sheets]) {
        let Some(on) = sheets.get(kind) else { return };
        let near: Vec<atlas::Place> = self.last.iter().filter(|l| l.0 == kind).map(|l| l.1.clone()).collect();
        atlas::align("map", on, &frame, &near);
        self.busy = Some((kind, frame));
    }
    pub fn found(&mut self, sheets: &[atlas::Sheets]) {
        let Some((kind, frame)) = self.busy.take() else { return };
        let best = atlas::places("map").unwrap_or_else(|e| { log(&format!("map: {e}")); vec![] }).into_iter().next().filter(|p| p.score >= ENOUGH);
        match best {
            Some(p) => { self.show(&CHARTS[KINDS[kind].1.start + p.sheet as usize], &p, &frame); self.last = Some((kind, p)); }
            // The city first, then the sewers; a map that was last seen in a sewer the other way round.
            None => {
                let first = self.last.as_ref().map_or(0, |l| l.0);
                if kind == first { self.seek(frame, 1 - kind, sheets) } else { self.last = None }
            }
        }
    }
    fn show(&mut self, c: &Chart, p: &atlas::Place, frame: &capture::Frame) {
        // Metres for 1 of `area`, and the way from the middle of the part searched to that of the part drawn on.
        let scale = p.scale * c.per * (frame.size().1 as f32 / PART.h) as f64;
        let (w, h) = capture::size();
        let aside = |to: f32, start: f32, size: f32| (to / 2.0 - start - size / 2.0) as f64 * scale;
        let origin = Point { x: c.x + p.at.x * c.per + aside(-RIGHT, PART.x, PART.w), y: c.y + p.at.y * c.per + aside(TOP, PART.y, PART.h) };
        let area = Area { origin: Corner::Top, x: -w / 2.0, y: TOP, w: w - RIGHT, h: h - TOP };
        overlay::view("map", c.name, area, false, origin, scale, 0.0);
        (self.shown, self.told) = (true, true);
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let fact = json!({ "chart": c.name, "x": round(origin.x), "y": round(origin.y), "wide": round(scale * area.w as f64), "high": round(scale * area.h as f64) });
        if let Err(e) = facts::publish("map@1", Some(&fact.to_string()), false) { log(&format!("publish: {e}")); }
    }
}
