//! One run of the player's walk, kept as JSON lines so a torn tail loses only itself.

use serde_json::{Map, Value, json};
use std::fmt::Write as _;
use std::path::Path;

const STEP: f64 = 0.5;
const TAKEN: f64 = 80.0;
const TAKEN_SPEED: f64 = 40.0;
const FAST: f64 = 60.0;
const LOST_MS: u64 = 30_000;
/// So many positions that he could not have got to, near each other for so long, are where he is; fewer were read wrong.
const AGREE: usize = 3;
const AGREE_MS: u64 = 1000;
const LAST_METRES: f64 = 150.0;
const SURE: f64 = 0.6;
const MAX_SENT: usize = 8_000;
/// Metres. A way of his own begins at the place that he took before, if that is so far behind; so near a spot he was at he has gone round for
/// nothing, if he walked so much further in between; and further than that from a place he has only marked it.
const BEFORE: f64 = 20.0;
const BACK: (f64, f64) = (2.5, 8.0);
const AT_IT: f64 = 30.0;
/// So much longer than straight, the arrow would have led him wrong.
const WINDS: f64 = 1.3;
/// Nobody saw him for so many tenths of a second, and he went on so many metres.
const UNSEEN: (u64, f64) = (30, 5.0);
/// Metres of height from which on one goes up or down, as on a route that he walks.
const STEEP: f64 = 4.0;
/// How the numbers of his own ways begin. They stay on this PC.
const OWN: &str = "own-";

pub struct Track {
    id: String,
    head: Head,
    begun: u64,
    pending: String,
    open: bool,
    leg: Option<Vec<Point>>,
    seen: Option<Seen>,
    /// Where he would be if what was read last is right, and why that would be another leg.
    away: Vec<(Seen, &'static str)>,
    /// Where he is now is not on the track.
    unsure: bool,
    kept: Option<Point>,
    floor: String,
    floor_sure: Option<f64>,
    act: String,
    /// What he does now, which the track says from the next point on.
    doing: String,
    to: Option<String>,
    led: Option<String>,
    own_way: bool,
    share: Option<String>,
    /// The charts on which he may be as well, and whether it was said that nobody knows where he is.
    or: Vec<String>,
    gone: bool,
    /// The next point is written though he has not moved.
    again: bool,
}

/// `map`: the version of the game's own map, also while he uses one of his. `guest`: who tells the position is not one of our plugins.
#[derive(Clone)]
pub struct Head { pub game: String, pub plugin: String, pub guest: bool, pub map: String, pub by: &'static str }

#[derive(Clone)]
struct Seen { at: u64, chart: String, grid: u32, x: f64, y: f64, z: Option<f64>, sure: Option<f64>, floor: Option<String>, floor_sure: Option<f64> }

impl Track {
    pub fn new(id: String, head: &Head, now: u64) -> Track {
        Track { id, head: head.clone(), begun: now,
            pending: String::new(), open: false, leg: None, seen: None, away: vec![], unsure: false, kept: None, floor: String::new(), floor_sure: None, act: String::new(), doing: String::new(), to: None, led: None, own_way: false, share: None, or: vec![], gone: false, again: false }
    }

    pub fn at(&mut self, now: u64, v: &Value, grid: u32) {
        let (Some(chart), Some(x), Some(y)) = (v["chart"].as_str(), v["x"].as_f64(), v["y"].as_f64()) else { return };
        // It may as well be on another chart: nobody is led along that.
        let or: Vec<String> = v["or"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect();
        if or != self.or {
            if self.open { self.add(json!({ "or": or })); }
            self.again = or.is_empty();
            self.or = or;
        }
        if !self.or.is_empty() { self.unsure = true; return; }
        let new = Seen { at: now.saturating_sub(v["ago"].as_u64().unwrap_or(0)), chart: chart.into(), grid, x, y, z: v["z"].as_f64(), sure: v["sure"].as_f64(), floor: v["floor"].as_str().map(String::from), floor_sure: v["floor-sure"].as_f64().map(|s| round(s, 2)) };
        let why = apart(self.seen.as_ref(), &new);
        // What goes with the last one that was away is away too, unless it lies nearer to where he was before.
        let far = |s: &Seen| distance(s.x, s.y, s.z, x, y, new.z);
        let with = self.away.last().is_some_and(|a| apart(Some(&a.0), &new).is_none() && (why.is_some() || self.seen.as_ref().is_none_or(|s| far(&a.0) < far(s))));
        let held = !with && (matches!(why, Some("taken" | "fast")) || why == Some("chart") && self.seen.as_ref().is_some_and(|s| s.chart != new.chart));
        if !with { self.away.clear(); }
        if !with && !held { return self.go(now, &new, why); }
        let (from, at) = (self.away.first().map_or(new.at, |a| a.0.at), new.at);
        self.away.push((new, why.unwrap_or("fast")));
        self.unsure = true;
        if self.away.len() >= AGREE && at >= from + AGREE_MS { self.follow(now); }
    }
    /// The game's plugin no longer knows where he is. The leg goes on if he is found again soon.
    pub fn gone(&mut self, now: u64) {
        self.away.clear();
        if self.open && !std::mem::replace(&mut self.gone, true) { self.add(json!({ "gone": self.t(now) })); }
    }
    /// He is where he could not have got to: that is another leg.
    fn follow(&mut self, now: u64) {
        for (i, (p, why)) in std::mem::take(&mut self.away).into_iter().enumerate() { self.go(now, &p, (i == 0).then_some(why)); }
    }
    /// Before an end is written. A position comes only when it changes, so one that has stood for a while is right.
    fn settle(&mut self, now: u64) { if self.away.first().is_some_and(|a| now >= a.0.at + AGREE_MS) { self.follow(now); } }

    fn go(&mut self, now: u64, p: &Seen, reason: Option<&str>) {
        self.unsure = false;
        let (at, x, y, z, chart) = (p.at, p.x, p.y, p.z, p.chart.as_str());
        let t = self.t(at);
        if !self.open {
            self.header();
            if let Some(s) = &self.share { self.add(json!({ "share": s, "t": self.t(now) })); }
            if let Some(id) = &self.to { self.add(json!({ "to": id, "t": self.t(now) })); }
            if let Some(led) = &self.led { self.add(json!({ "led": led, "t": self.t(now) })); }
            self.open = true;
        }
        let new_leg = reason.is_some();
        if let Some(reason) = reason { self.start_leg(reason, chart, p.grid, t); }
        let floor_changed = p.floor.as_ref().is_some_and(|f| *f != self.floor || doubted(p.floor_sure) != doubted(self.floor_sure));
        if let Some(f) = &p.floor && floor_changed {
            (self.floor, self.floor_sure) = (f.clone(), p.floor_sure);
            let mut said = json!({ "floor": self.floor });
            if let Some(s) = p.floor_sure { said["sure"] = json!(s); }
            self.add(said);
        }
        let act_changed = self.act != self.doing;
        if act_changed {
            self.act = self.doing.clone();
            self.add(json!({ "act": self.act }));
        }
        let found = std::mem::take(&mut self.gone) | std::mem::take(&mut self.again);
        let moved = self.kept.as_ref().is_none_or(|k| distance(k.x, k.y, k.z, x, y, z) >= STEP);
        if new_leg || moved || floor_changed || act_changed || found {
            let p = Point { t, x, y, z, sure: p.sure, floor: self.floor.clone(), floor_sure: self.floor_sure, act: self.act.clone() };
            self.add_point(&p);
            self.kept = Some(p);
        }
        self.seen = Some(p.clone());
    }

    /// Empty while nobody knows.
    pub fn act(&mut self, what: &str) { self.doing = what.into(); }

    pub fn to(&mut self, now: u64, id: Option<&str>) {
        let id = id.map(str::to_owned);
        if self.to == id { return; }
        self.to = id.clone();
        if self.open { self.add(json!({ "to": id, "t": self.t(now) })); }
    }

    /// He shares what he walks from now on, under this mark, or he does not. It stands in the track itself, so that nobody has to remember it.
    pub fn share(&mut self, now: u64, mark: Option<String>) {
        if self.share == mark { return; }
        self.share = mark;
        if self.open { self.add(json!({ "share": self.share, "t": self.t(now) })); }
    }

    /// `own`: by a way that he has laid himself.
    pub fn led(&mut self, now: u64, led: Option<&str>, own: bool) {
        let led = led.map(str::to_owned);
        self.own_way = own;
        if self.led == led { return; }
        self.led = led.clone();
        if self.open { self.add(json!({ "led": led, "t": self.t(now) })); }
    }

    pub fn took(&mut self, now: u64, end: &Value) {
        if !self.open { return; }
        self.settle(now);
        self.trim(now);
        let mut out = Map::new();
        out.insert("end".into(), json!("took"));
        if self.unsure { out.insert("or".into(), json!(true)); }
        out.insert("t".into(), json!(self.t(now)));
        let id = end["id"].as_str().filter(|s| !s.is_empty());
        if let Some(id) = id { out.insert("id".into(), json!(id)); }
        let own = end["own"] == true;
        if own { out.insert("own".into(), json!(true)); }
        if (own || id.is_none()) && let Some(kind) = end["kind"].as_str() { out.insert("kind".into(), json!(kind)); }
        let ago = end["ago"].as_u64();
        if let Some(ago) = ago { out.insert("ago".into(), json!(ago / 100)); }
        if let Some(sure) = end["sure"].as_f64() { out.insert("sure".into(), json!(sure)); }
        if let Some(place) = place(&end["place"]) { out.insert("place".into(), place); }
        if let Some(n) = end["count"].as_u64().filter(|n| *n > 1) { out.insert("count".into(), json!(n)); }
        out.insert("led".into(), self.led.clone().map_or(Value::Null, Value::String));
        if self.own_way { out.insert("own_way".into(), json!(true)); }
        if let Some(at) = place(&end["stood"]) { out.insert("stood".into(), json!([at["x"], at["y"], at["z"]])); }
        else if let Some(ago) = ago && let Some(leg) = &self.leg {
            let cutoff = self.t(now.saturating_sub(ago));
            if let Some(p) = leg.iter().rev().find(|p| p.t <= cutoff) {
                out.insert("stood".into(), json!([round(p.x, 2), round(p.y, 2), p.z.map(|z| round(z, 2))]));
            }
        }
        self.add(Value::Object(out));
    }

    pub fn later(&mut self, now: u64, id: &str, own: bool) {
        if !self.open || self.led.is_none() { return; }
        self.settle(now);
        self.trim(now);
        let mut out = Map::new();
        out.insert("end".into(), json!("later"));
        if self.unsure { out.insert("or".into(), json!(true)); }
        out.insert("t".into(), json!(self.t(now)));
        out.insert("id".into(), json!(id));
        if own { out.insert("own".into(), json!(true)); }
        out.insert("led".into(), self.led.clone().map_or(Value::Null, Value::String));
        if self.own_way { out.insert("own_way".into(), json!(true)); }
        self.add(Value::Object(out));
    }

    pub fn due(&mut self) -> Option<String> {
        (!self.pending.is_empty()).then(|| std::mem::take(&mut self.pending))
    }

    pub(crate) fn retry(&mut self, text: String) { self.pending = text + &self.pending; }

    pub fn id(&self) -> &str { &self.id }
    pub fn is_open(&self) -> bool { self.open }
    pub fn head(&mut self, head: &Head) {
        if !self.open { self.head = head.clone(); }
    }

    fn t(&self, at: u64) -> u64 { at.saturating_sub(self.begun) / 100 }
    fn add(&mut self, v: Value) { let _ = writeln!(self.pending, "{}", v); }
    fn header(&mut self) {
        let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
        let _ = writeln!(self.pending, "{{\"buoy\":\"track\",\"form\":1,\"by\":{},\"id\":{},\"game\":{},\"plugin\":{},\"map\":{}{},\"at\":{}}}", q(self.head.by), q(&self.id), q(&self.head.game), q(&self.head.plugin), q(&self.head.map), if self.head.guest { ",\"guest\":true" } else { "" }, self.begun);
    }
    fn start_leg(&mut self, why: &str, chart: &str, grid: u32, t: u64) {
        self.add(json!({ "leg": why, "t": t, "chart": chart, "grid": grid }));
        self.leg = Some(vec![]);
        self.kept = None;
        self.floor.clear();
        self.floor_sure = None;
        self.act.clear();
    }
    fn add_point(&mut self, p: &Point) {
        let z = p.z.map_or_else(|| "null".into(), |z| format_number(z, 2));
        let sure = p.sure.map_or_else(|| "null".into(), |s| format_number(s, 2));
        let _ = writeln!(self.pending, "[{}, {}, {}, {}, {}]", p.t, format_number(p.x, 2), format_number(p.y, 2), z, sure);
        if let Some(leg) = &mut self.leg {
            leg.push(p.clone());
            let cutoff = p.t.saturating_sub(600);
            leg.retain(|old| old.t >= cutoff);
        }
    }
    fn trim(&mut self, now: u64) {
        let cutoff = self.t(now).saturating_sub(600);
        if let Some(leg) = &mut self.leg { leg.retain(|p| p.t >= cutoff); }
    }
}

/// Why this one does not go on from that one; None: it does.
fn apart(old: Option<&Seen>, new: &Seen) -> Option<&'static str> {
    let Some(old) = old else { return Some("start") };
    if old.chart != new.chart || old.grid != new.grid { return Some("chart"); }
    let far = distance(old.x, old.y, old.z, new.x, new.y, new.z);
    let gone = new.at.saturating_sub(old.at);
    let speed = far / (gone.max(1) as f64 / 1000.0);
    if gone > LOST_MS { Some("lost") } else if far > TAKEN && speed > TAKEN_SPEED { Some("taken") } else if far > 5.0 && speed > FAST { Some("fast") } else { None }
}

#[derive(Clone,Debug,PartialEq)]
pub struct Point { pub t: u64, pub x: f64, pub y: f64, pub z: Option<f64>, pub sure: Option<f64>, pub floor: String, pub floor_sure: Option<f64>, pub act: String }

/// Too unsure of the floor for a way that others may be led along.
fn doubted(sure: Option<f64>) -> bool { sure.is_some_and(|s| s < SURE) }

pub struct Read { pub head: Value, pub ends: Vec<End>, pub legs: Vec<Leg> }
/// `share`: the mark under which he shared it when he walked it, or nothing. `of`: which of the legs it is on.
#[derive(Clone)]
pub struct End { pub n: usize, pub share: String, pub end: Value, pub leg: Vec<Point>, pub chart: String, pub grid: u32, pub of: usize }
#[derive(Clone)]
pub struct Leg { pub why: String, pub chart: String, pub grid: u32, pub points: Vec<Point> }

pub fn read(text: &str) -> Result<Read, String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if !text.ends_with('\n') { lines.pop(); }
    if lines.last() == Some(&"") { lines.pop(); }
    let first = lines.first().ok_or("no head")?.trim_end_matches('\r');
    let head: Value = serde_json::from_str(first).map_err(|e| e.to_string())?;
    if head["buoy"].as_str() != Some("track") { return Err("not a track".into()); }
    let form = head["form"].as_u64().ok_or("no form")?;
    if form > 1 { return Err("newer form".into()); }
    let mut legs: Vec<Leg> = vec![];
    let (mut floor, mut floor_sure) = (String::new(), None);
    let mut act = String::new();
    let mut ends = vec![];
    // One stretch belongs to one end: two that share it, spot by spot, would tell that they are by the same player.
    let mut from = 0;
    let mut share = String::new();
    for raw in lines.into_iter().skip(1) {
        let raw = raw.trim_end_matches('\r');
        if raw.is_empty() { continue; }
        let v: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        if let Some(leg) = v["leg"].as_str() {
            if !matches!(leg, "start" | "taken" | "chart" | "lost" | "fast") { continue; }
            let (Some(chart), Some(grid)) = (v["chart"].as_str(), v["grid"].as_u64().and_then(|g| u32::try_from(g).ok())) else { continue };
            legs.push(Leg { why: leg.into(), chart: chart.into(), grid, points: vec![] });
            from = 0;
            floor.clear();
            floor_sure = None;
            act.clear();
        } else if v.is_array() {
            let Some(a) = v.as_array() else { continue };
            let (Some(t), Some(x), Some(y)) = (a.first().and_then(Value::as_u64), a.get(1).and_then(Value::as_f64), a.get(2).and_then(Value::as_f64)) else { continue };
            let z = a.get(3).and_then(|z| (!z.is_null()).then(|| z.as_f64()).flatten());
            let sure = a.get(4).and_then(|s| (!s.is_null()).then(|| s.as_f64()).flatten());
            if let Some(live) = legs.last_mut() { live.points.push(Point { t, x, y, z, sure, floor: floor.clone(), floor_sure, act: act.clone() }); }
        } else if v.get("floor").is_some() {
            if let Some(f) = v["floor"].as_str() { (floor, floor_sure) = (f.into(), v["sure"].as_f64()); }
        } else if v.get("share").is_some() {
            share = v["share"].as_str().unwrap_or_default().into();
            // What he walked before that is no part of what comes after it.
            from = from.max(v["t"].as_u64().unwrap_or(0) + 1);
        } else if v.get("act").is_some() {
            if let Some(a) = v["act"].as_str() { act = a.into(); }
        } else if v["end"].as_str().is_some() {
            let Some(live) = legs.last() else { continue };
            let Some(t) = v["t"].as_u64() else { continue };
            let cutoff = v["ago"].as_u64().map_or(t, |ago| t.saturating_sub(ago));
            // Where he was then nobody knows, so this is the end of no way.
            let sure = v["or"] != true;
            let leg = if sure { live.points.iter().filter(|p| p.t >= from && p.t <= cutoff).cloned().collect() } else { vec![] };
            ends.push(End { n: ends.len(), share: share.clone(), end: v, leg, chart: live.chart.clone(), grid: live.grid, of: legs.len() - 1 });
            if sure { from = from.max(cutoff + 1); }
        }
    }
    Ok(Read { head, ends, legs })
}

/// A way to a place that he has walked himself, for the next time.
#[derive(Clone, Debug, PartialEq)]
pub struct Own { pub id: String, pub place: String, /// Milliseconds since 1970.
    pub at: u64, /// By which way he was led there, if it was one of the others'.
    pub led: Option<String>, /// How far back it goes; none of two beats one that is 10 m longer.
    far: f64, /// Which grid each of its charts had.
    pub grids: Vec<(String, u32)>, /// Nothing where the arrow alone would have led him well.
    pub spots: Vec<Value> }
impl Own {
    /// Whether this one says more of the way there: it comes from further away, or is newer.
    pub fn beats(&self, o: &Own) -> bool { let tens = |w: &Own| (w.far.min(LAST_METRES) / 10.0) as u32; (tens(self), self.at) > (tens(o), o.at) }
}

/// His ways to what he took on that walk. `name`: that of the file.
pub fn own(name: &str, r: &Read) -> Vec<Own> { r.ends.iter().filter_map(|e| own_way(name, r, e)).collect() }

fn own_way(name: &str, r: &Read, e: &End) -> Option<Own> {
    let place = e.end["id"].as_str().filter(|_| e.end["end"] == "took")?;
    // The whole leg, also what belongs to an earlier end: this stays here.
    let until = e.end["t"].as_u64()?.saturating_sub(e.end["ago"].as_u64().unwrap_or(0));
    let mut points: Vec<Point> = r.legs[e.of].points.iter().filter(|p| p.t <= until && e.end["or"] != true).cloned().collect();
    let last = &points.last()?.clone();
    let (at, on) = (&e.end["place"], |k: &str| e.end["place"][k].as_f64());
    if at["chart"] == json!(e.chart) && let (Some(x), Some(y)) = (on("x"), on("y")) && (last.x - x).hypot(last.y - y) > AT_IT { return None; }
    // Back over the doors, and over where nobody saw him, but not to before he was taken somewhere.
    let before = r.ends[..e.n].iter().rev().filter(|b| b.end["end"] == "took").filter_map(|b| b.leg.last()).map(|p| p.t).find(|t| *t < last.t);
    let (mut parts, mut far, mut hidden): (Vec<(usize, Vec<Point>)>, f64, bool) = (vec![], 0.0, false);
    let mut n = e.of;
    'back: loop {
        let mut part: Vec<Point> = vec![];
        for p in points.into_iter().rev().filter(|p| p.sure.is_none_or(|s| s >= 0.6)) {
            let next = part.last().or_else(|| parts.last().filter(|l| r.legs[l.0].chart == r.legs[n].chart && r.legs[l.0].grid == r.legs[n].grid).and_then(|l| l.1.first()));
            if let Some(next) = next {
                let on = distance_point(&p, next);
                // Nobody saw how he came from there.
                if on > LAST_METRES { if !part.is_empty() { part.reverse(); parts.push((n, part)); } break 'back; }
                hidden |= unseen(&p, next);
                far += on;
            }
            let enough = far >= LAST_METRES || far >= BEFORE && before.is_some_and(|b| p.t <= b);
            part.push(p);
            if enough { part.reverse(); parts.push((n, part)); break 'back; }
        }
        if !part.is_empty() { part.reverse(); parts.push((n, part)); }
        if n == 0 || !matches!(r.legs[n].why.as_str(), "chart" | "lost") { break; }
        n -= 1;
        points = r.legs[n].points.clone();
    }
    parts.reverse();
    for p in &mut parts { p.1 = straightened(&p.1); }
    let first = &parts.first()?.1[0];
    let all: Vec<&Point> = parts.iter().flat_map(|p| &p.1).collect();
    let one = parts.iter().all(|p| (&r.legs[p.0].chart, r.legs[p.0].grid) == (&r.legs[e.of].chart, r.legs[e.of].grid));
    let walked: f64 = all.windows(2).map(|p| distance_point(p[0], p[1])).sum();
    let deceives = !one || hidden || all.windows(2).any(|p| p[0].floor != p[1].floor) || walked >= BACK.1 && walked >= WINDS * distance_point(first, last);
    // A short one that is straight says nothing of how he comes there from further away.
    if all.len() < 2 || !deceives && far < LAST_METRES { return None; }
    let mut spots: Vec<Value> = vec![];
    for (leg, points) in parts.iter().filter(|_| deceives) {
        let l = &r.legs[*leg];
        // Where he was seen last and where again is a part of the way.
        for p in points.chunk_by(|a, b| !unseen(a, b)).flat_map(simplify) {
            let mut s = json!({ "chart": l.chart, "grid": l.grid, "x": round(p.x, 1), "y": round(p.y, 1) });
            if let Some(z) = p.z { s["z"] = json!(round(z, 1)); }
            spots.push(s);
        }
    }
    // How he comes to a spot is said only where it was seen: it is on another map, or that much higher.
    for i in 1..spots.len() {
        let (a, b) = (&spots[i - 1], &spots[i]);
        let by = |k: &str| Some(b[k].as_f64()? - a[k].as_f64()?);
        let (door, high) = (a["chart"] != b["chart"], by("z").filter(|h| h.abs() >= STEEP));
        let steep = high.filter(|h| door || by("x").zip(by("y")).is_some_and(|(x, y)| h.abs() > x.hypot(y)));
        let how = match steep { Some(h) if h > 0.0 => "up", Some(_) => "down", None if door => "door", None => continue };
        spots[i]["how"] = json!(how);
    }
    let mut grids: Vec<(String, u32)> = parts.iter().map(|p| (r.legs[p.0].chart.clone(), r.legs[p.0].grid)).collect();
    grids.sort();
    grids.dedup();
    let led = e.end["led"].as_str().filter(|l| *l != "straight" && !l.starts_with(OWN)).map(String::from);
    Some(Own { id: format!("{OWN}{name}-{}", e.n), place: place.into(), at: r.head["at"].as_u64().unwrap_or(0) + last.t * 100, led, far, grids, spots })
}

/// Whether nobody saw him on the way from one to the next.
fn unseen(a: &Point, b: &Point) -> bool { b.t.saturating_sub(a.t) > UNSEEN.0 && distance_point(a, b) >= UNSEEN.1 }

/// Without the rounds that brought him back to where he had been.
fn straightened(all: &[Point]) -> Vec<Point> {
    let mut on = vec![0.0];
    for p in all.windows(2) { on.push(on[on.len() - 1] + distance_point(&p[0], &p[1])); }
    let (mut out, mut i) = (vec![], 0);
    while i < all.len() {
        out.push(all[i].clone());
        i = (i + 1..all.len()).rev().take_while(|&j| on[j] - on[i] >= BACK.1).find(|&j| all[j].floor == all[i].floor && distance_point(&all[i], &all[j]) <= BACK.0).unwrap_or(i + 1);
    }
    out
}

/// Whether that names a map which many have: what a player has made himself is named otherwise.
pub fn common(map: &str) -> bool { map.len() <= 20 && map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') }
/// What goes there of one end, or nothing. Nothing in it may tell who he is, or that two are by the same player: what only he has, be it a map,
/// a place, a kind or a way, stays here, and so does a plugin that few have.
pub fn sent(head: &Value, end: &End) -> Option<Value> {
    if head["guest"] == true || !head["map"].as_str().is_some_and(common) { return None; }
    let mut spots = last_150(&end.leg);
    spots.retain(|p| p.sure.is_none_or(|s| s >= SURE) && !doubted(p.floor_sure));
    let took = end.end["end"] == "took";
    if took && spots.len() < 2 { return None; }
    if spots.len() >= 2 { spots = simplify(&spots); }
    if took && spots.len() < 2 { return None; }
    if !took && spots.len() < 2 { spots.clear(); }
    loop {
        let value = sent_value(head, end, &spots)?;
        if serde_json::to_vec(&value).ok()?.len() <= MAX_SENT { return Some(value); }
        if spots.len() <= 2 { return None; }
        spots.remove(0);
    }
}

fn sent_value(head: &Value, end: &End, spots: &[Point]) -> Option<Value> {
    let game = head["game"].as_str()?;
    let plugin = head["plugin"].as_str()?;
    let map = head["map"].as_str()?;
    let what = end.end["end"].as_str()?;
    let mut out = Map::new();
    out.insert("game".into(), json!(game));
    out.insert("what".into(), json!(what));
    out.insert("chart".into(), json!(end.chart));
    out.insert("grid".into(), json!(end.grid));
    out.insert("plugin".into(), json!(plugin));
    out.insert("map".into(), json!(map));
    let (own, own_way) = (end.end["own"] == true, end.end["own_way"] == true || end.end["led"].as_str().is_some_and(|l| l.starts_with(OWN)));
    if what == "later" && (own || own_way) { return None; }
    if let Some(led) = end.end["led"].as_str().filter(|_| !own_way) { out.insert("led".into(), json!(led)); }
    if let Some(id) = end.end["id"].as_str().filter(|_| !own) { out.insert("place".into(), json!(id)); }
    // Of what the game showed without a known place nobody has said that the map has none there.
    else { out.insert("kind".into(), json!(end.end["kind"].as_str().filter(|_| own)?)); }
    // The empty one, outdoors or what nobody saw, has its number like the others: the service takes no spot without one.
    let (floors, acts) = (distinct(spots.iter().map(|p| p.floor.as_str())), distinct(spots.iter().map(|p| p.act.as_str())));
    let (has_floor, has_act) = (floors.iter().any(|f| !f.is_empty()), acts.iter().any(|a| !a.is_empty()));
    out.insert("floors".into(), json!(if has_floor { floors.as_slice() } else { &[] }));
    out.insert("acts".into(), json!(if has_act { acts.as_slice() } else { &[] }));
    let start = spots.first().map_or(0, |p| p.t);
    let all = spots.iter().map(|p| {
        let mut a = vec![json!(p.t.saturating_sub(start)), json!(round(p.x, 1)), json!(round(p.y, 1)), p.z.map_or(Value::Null, |z| json!(round(z, 1)))];
        if has_floor || has_act { a.push(floors.iter().position(|s| s == &p.floor).map_or(Value::Null, |i| json!(i))); }
        if has_act { a.push(acts.iter().position(|s| s == &p.act).map_or(Value::Null, |i| json!(i))); }
        Value::Array(a)
    }).collect::<Vec<_>>();
    out.insert("spots".into(), Value::Array(all));
    Some(Value::Object(out))
}

fn distinct<'a>(all: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = vec![];
    for s in all { if !out.iter().any(|old| old == s) { out.push(s.into()); } }
    out
}

pub fn tidy(dir: &Path, most: u64, now: &str) -> usize {
    let entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|entry| {
        let kind = entry.file_type().ok()?;
        if !kind.is_file() || entry.path().extension().is_none_or(|e| e != "jsonl") { return None; }
        let len = entry.metadata().map_or(0, |m| m.len());
        Some((entry.file_name().to_string_lossy().into_owned(), entry.path(), len))
    }).collect();
    let mut size = entries.iter().map(|e| e.2).sum::<u64>();
    if size <= most { return 0; }
    let mut all = vec![];
    for (name, path, len) in entries {
        if name == now { continue; }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let first = text.lines().next().and_then(|l| serde_json::from_str::<Value>(l).ok());
        let at = first.as_ref().and_then(|v| v["at"].as_u64()).unwrap_or(0);
        // Nearly all lines are points, and they say nothing of that.
        let ended = text.lines().any(|l| l.starts_with('{') && serde_json::from_str::<Value>(l).ok().is_some_and(|v| v["end"].is_string()));
        all.push((ended, at, name, path, len));
    }
    all.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    let mut went = 0;
    for (_, _, _, path, len) in all {
        if size <= most { break; }
        if std::fs::remove_file(path).is_ok() { size = size.saturating_sub(len); went += 1; }
    }
    went
}

fn place(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let mut p = Map::new();
    for k in ["chart", "grid", "x", "y", "z"] { if let Some(v) = o.get(k) { p.insert(k.into(), v.clone()); } }
    (!p.is_empty()).then_some(Value::Object(p))
}

fn last_150(all: &[Point]) -> Vec<Point> {
    let Some(last) = all.last() else { return vec![] };
    let mut out = vec![last.clone()];
    let mut metres = 0.0;
    for pair in all.windows(2).rev() {
        metres += distance_point(&pair[0], &pair[1]);
        out.push(pair[0].clone());
        if metres >= LAST_METRES { break; }
    }
    out.reverse();
    out
}

fn simplify(all: &[Point]) -> Vec<Point> {
    if all.len() < 3 { return all.to_vec(); }
    let mut keep = vec![false; all.len()];
    keep[0] = true;
    keep[all.len() - 1] = true;
    // The last one is where the place is.
    for i in 1..all.len() - 1 { keep[i] = all[i].floor != all[i - 1].floor || all[i].act != all[i - 1].act; }
    let mut anchors = vec![0];
    anchors.extend((1..all.len() - 1).filter(|&i| keep[i]));
    anchors.push(all.len() - 1);
    for pair in anchors.windows(2) { douglas(all, &mut keep, pair[0], pair[1]); }
    all.iter().zip(keep).filter_map(|(p, yes)| yes.then_some(p.clone())).collect()
}

fn douglas(all: &[Point], keep: &mut [bool], from: usize, to: usize) {
    if to <= from + 1 { return; }
    let Some((distance, at)) = (from + 1..to).map(|i| (line_distance(&all[i], &all[from], &all[to]), i)).max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
    if distance > STEP { keep[at] = true; douglas(all, keep, from, at); douglas(all, keep, at, to); }
}

fn line_distance(p: &Point, a: &Point, b: &Point) -> f64 {
    let p = [p.x, p.y, p.z.unwrap_or(0.0)];
    let a = [a.x, a.y, a.z.unwrap_or(0.0)];
    let b = [b.x, b.y, b.z.unwrap_or(0.0)];
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let long = d.iter().map(|n| n * n).sum::<f64>();
    let t = if long > 0.0 { d.iter().zip(e).map(|(d, e)| d * e).sum::<f64>() / long } else { 0.0 };
    let t = t.clamp(0.0, 1.0);
    ((0..3).map(|i| (e[i] - d[i] * t).powi(2)).sum::<f64>()).sqrt()
}

fn distance_point(a: &Point, b: &Point) -> f64 { distance(a.x, a.y, a.z, b.x, b.y, b.z) }
fn distance(ax: f64, ay: f64, az: Option<f64>, bx: f64, by: f64, bz: Option<f64>) -> f64 {
    let xy = (ax - bx).hypot(ay - by);
    az.zip(bz).map_or(xy, |(a, b)| xy.hypot(a - b))
}
fn round(v: f64, places: i32) -> f64 { let p = 10f64.powi(places); (v * p).round() / p }
fn format_number(v: f64, places: usize) -> String { format!("{:.*}", places, v) }

#[cfg(test)]
mod tests {
    use super::*;

    fn head() -> Head { Head { game: "g".into(), plugin: "p".into(), guest: false, map: "m".into(), by: "b" } }
    fn pos(chart: &str, x: f64, y: f64) -> Value { json!({ "chart": chart, "x": x, "y": y }) }
    fn lines(t: &mut Track) -> Vec<Value> { t.due().unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect() }

    fn reasons(t: &mut Track) -> Vec<String> { lines(t).into_iter().filter_map(|v| v["leg"].as_str().map(str::to_owned)).collect() }
    #[test]
    fn each_reason_starts_a_leg() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.at(0, &pos("a", 0.0, 0.0), 1);
        for i in 0..4 { t.at(100 + i * 400, &pos("b", 0.0, 0.0), 1); }
        t.at(40_000, &pos("b", 0.0, 0.0), 1);
        for i in 0..4 { t.at(40_100 + i * 400, &pos("b", 100.0, i as f64), 1); }
        for i in 0..4 { t.at(41_400 + i * 400, &pos("b", 120.0, i as f64), 1); }
        t.at(43_000, &pos("b", 120.0, 3.0), 2);
        assert_eq!(reasons(&mut t), ["start", "chart", "lost", "taken", "fast", "chart"]);
    }

    /// He walks ten metres; on the way he is read elsewhere twice, once on another chart, and somewhere it may be another floor.
    #[test]
    fn a_position_read_wrong_does_not_cut_a_way() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        for i in 0..20u64 {
            t.at(i * 200, &pos("a", i as f64 * 0.6, 0.0), 1);
            if i == 5 { for n in 1..3 { t.at(i * 200 + n * 50, &pos("a", 300.0, 0.0), 1); } }
            if i == 9 { t.at(i * 200 + 50, &pos("b", 5.0, 0.0), 1); }
            if i == 12 { let mut v = pos("b", 7.0, 0.0); v["or"] = json!(["a"]); t.at(i * 200 + 50, &v, 1); }
        }
        t.took(4_000, &json!({ "id": "x", "ago": 0 }));
        let r = read(&t.due().unwrap()).unwrap();
        assert!(r.ends[0].leg.len() == 20 && r.ends[0].leg.iter().all(|p| p.x < 12.0 && p.t <= 40), "{:?}", r.ends[0].leg);
    }

    /// Taken to a place he stands there and picks up what lies at his feet: that is not the end of the way that he walked before.
    #[test]
    fn what_he_takes_elsewhere_ends_no_way() {
        let walked = |after: u64, or: bool| {
            let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
            for i in 0..20u64 { t.at(i * 200, &pos("a", i as f64 * 0.6, 0.0), 1); }
            let mut v = pos("a", 500.0, 0.0);
            if or { v["or"] = json!(["b"]); }
            t.at(4_000, &v, 1);
            t.took(4_000 + after, &json!({ "id": "x", "ago": 0 }));
            read(&t.due().unwrap()).unwrap().ends.remove(0).leg.iter().map(|p| p.x).collect::<Vec<_>>()
        };
        assert_eq!([walked(5_000, false), walked(100, false), walked(5_000, true)], [vec![500.0], vec![], vec![]]);
    }

    #[test]
    fn what_is_sent_ends_where_it_was_taken() {
        let p = |t: u64, x: f64, y: f64| Point { t, x, y, z: None, sure: None, floor: String::new(), floor_sure: None, act: String::new() };
        let leg: Vec<Point> = (0..60).map(|i| if i < 30 { p(i * 5, i as f64 * 2.0, 0.0) } else { p(i * 5, 60.0, (i - 30) as f64 * 2.0) }).collect();
        let v = sent(&json!({ "game": "g", "plugin": "1", "map": "1" }), &End { n: 0, share: String::new(), end: json!({ "end": "took", "id": "p" }), leg, chart: "c".into(), grid: 1, of: 0 }).unwrap();
        assert_eq!(v["spots"], json!([[0, 0.0, 0.0, null], [150, 60.0, 0.0, null], [295, 60.0, 58.0, null]]));
    }

    /// The service refuses a way for good if one spot of it does not say on which floor it is.
    #[test]
    fn a_floor_that_only_some_spots_have_is_said_of_all() {
        let sent = |floors: [&str; 3], acts: [&str; 3]| {
            let leg = (0..3).map(|i| Point { t: i as u64 * 20, x: i as f64 * 9.0, y: 0.0, z: None, sure: None, floor: floors[i].into(), floor_sure: None, act: acts[i].into() }).collect();
            let v = sent(&json!({ "game": "g", "plugin": "1", "map": "1" }), &End { n: 0, share: String::new(), end: json!({ "end": "took", "id": "p" }), leg, chart: "c".into(), grid: 1, of: 0 }).unwrap();
            json!([v["floors"], v["acts"], v["spots"].as_array().unwrap().iter().map(|s| s.as_array().unwrap()[4..].to_vec()).collect::<Vec<_>>()])
        };
        assert_eq!(sent(["", "B1", "B1"], [""; 3]), json!([["", "B1"], [], [[0], [1], [1]]]));
        assert_eq!(sent([""; 3], ["run", "", "run"]), json!([[], ["run", ""], [[0, 0], [0, 1], [0, 0]]]));
    }

    #[test]
    fn ends_in_one_leg_have_their_own_numbers_and_stood() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.at(0, &pos("a", 1.0, 2.0), 1);
        t.at(1_000, &pos("a", 2.0, 2.0), 1);
        t.took(2_000, &json!({ "id": "x", "ago": 1_000 }));
        t.later(3_000, "y", false);
        let r = read(&t.due().unwrap()).unwrap();
        assert_eq!(r.ends.len(), 1);
        assert_eq!(r.ends[0].leg.last().unwrap().x, 2.0, "where he was when he took it, a second before it was told");
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.at(0, &pos("a", 1.0, 2.0), 1);
        t.took(1_000, &json!({ "kind": "k" }));
        t.took(2_000, &json!({ "kind": "k" }));
        let r = read(&t.due().unwrap()).unwrap();
        assert_eq!(r.ends.iter().map(|e| e.n).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn torn_tail_is_left_out() {
        let text = "{\"buoy\":\"track\",\"form\":1,\"at\":0}\n{\"leg\":\"start\",\"t\":0,\"chart\":\"a\",\"grid\":1}\n[0,1.00,2.00,null,null]";
        assert!(read(text).unwrap().ends.is_empty());
    }

    #[test]
    fn later_without_led_is_not_written() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.at(0, &pos("a", 0.0, 0.0), 1);
        t.later(1_000, "x", false);
        assert!(!t.due().unwrap().contains("later"));
    }

    #[test]
    fn sent_is_private_compact_and_keeps_a_corner() {
        let mut leg = vec![];
        for i in 0..301 { let (x, y) = if i <= 150 { (i as f64 * 0.5, 0.0) } else { (75.0, (i - 150) as f64 * 0.5) }; leg.push(Point { t: i, x, y, z: None, sure: Some(0.9), floor: String::new(), floor_sure: None, act: String::new() }); }
        let end = End { n: 0, share: String::new(), end: json!({ "end": "took", "id": "place", "led": null }), leg, chart: "a".into(), grid: 1, of: 0 };
        let h = json!({ "game": "g", "plugin": "p", "map": "m", "at": 1, "id": "track-private" });
        let s = sent(&h, &end).unwrap();
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.len() <= 8_000 && !text.contains("track-private") && !text.contains("sure") && !s.as_object().unwrap().contains_key("at"));
        let spots = s["spots"].as_array().unwrap();
        assert!(spots.iter().any(|p| p[1].as_f64() == Some(75.0) && p[2].as_f64() == Some(0.0)));
        let last = spots.last().unwrap();
        assert_eq!((last[1].as_f64(), last[2].as_f64()), (Some(75.0), Some(75.0)), "the way ends where he took it");
    }

    /// The version of his own map, a place, a kind or a way that only he has would join all that he sends.
    #[test]
    fn what_only_he_has_is_not_sent() {
        let p = |t: u64| Point { t, x: t as f64, y: 0.0, z: None, sure: None, floor: String::new(), floor_sure: None, act: String::new() };
        let go = |map: &str, end: Value| sent(&json!({ "game": "g", "plugin": "1", "map": map }), &End { n: 0, share: String::new(), end, leg: vec![p(0), p(9)], chart: "c".into(), grid: 1, of: 0 });
        let took = json!({ "end": "took", "id": "p" });
        assert_eq!(go("5f5c9871d034bbab", took.clone()).unwrap()["map"], "5f5c9871d034bbab");
        for map in ["0a1b2c3d4e5f6071 5f5c9871d034bbab 17", " 5f5c9871d034bbab 3", "x/y"] { assert_eq!(go(map, took.clone()), None, "{map}"); }
        let v = go("1", json!({ "end": "took", "id": "his", "own": true, "kind": "chest" })).unwrap();
        assert_eq!((&v["place"], &v["kind"]), (&Value::Null, &json!("chest")));
        assert_eq!(go("1", json!({ "end": "took", "id": "his", "own": true })), None);
        assert_eq!(go("1", json!({ "end": "later", "id": "his", "own": true, "led": "straight" })), None);
        let v = go("1", json!({ "end": "took", "id": "p", "led": "his", "own_way": true })).unwrap();
        assert_eq!((&v["place"], &v["led"]), (&json!("p"), &Value::Null));
        assert_eq!(go("1", json!({ "end": "later", "id": "p", "led": "his", "own_way": true })), None);
        assert_eq!(sent(&json!({ "game": "g", "plugin": "1", "map": "1", "guest": true }), &End { n: 0, share: String::new(), end: took, leg: vec![p(0), p(9)], chart: "c".into(), grid: 1, of: 0 }), None, "a plugin that few have");
    }

    /// Two ways that share a stretch, spot by spot, are by the same player.
    #[test]
    fn a_stretch_goes_once() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        for i in 0..100u64 {
            t.at(i * 500, &pos("a", i as f64, (i % 7) as f64), 1);
            if i == 40 || i == 80 { t.took(i * 500, &json!({ "id": format!("p{i}"), "ago": 0 })); }
        }
        let ends = read(&t.due().unwrap()).unwrap().ends;
        let of = |e: &End| e.leg.iter().map(|p| (p.t, p.x as u64)).collect::<Vec<_>>();
        assert_eq!((of(&ends[0]).last(), of(&ends[1]).first(), of(&ends[1]).last()), (Some(&(200, 40)), Some(&(205, 41)), Some(&(400, 80))));
    }

    /// Also not the first part of a way that ends after he has turned it on again.
    #[test]
    fn what_he_walks_while_it_is_off_has_no_mark() {
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.share(0, Some("one".into()));
        for i in 0..100u64 {
            match i { 30 => t.share(i * 500, None), 60 => t.share(i * 500, Some("two".into())), _ => {} }
            t.at(i * 500, &pos("a", i as f64, 0.0), 1);
            if [20, 40, 80].contains(&i) { t.took(i * 500, &json!({ "id": format!("p{i}"), "ago": 0 })); }
        }
        let ends = read(&t.due().unwrap()).unwrap().ends;
        let of = |e: &End| (e.share.clone(), e.leg.first().unwrap().x, e.leg.last().unwrap().x);
        assert_eq!(ends.iter().map(of).collect::<Vec<_>>(), [("one".into(), 0.0, 20.0), (String::new(), 31.0, 40.0), ("two".into(), 61.0, 80.0)]);
        // A new leg does not bring it back, and a track cut short says no more than it had.
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        t.at(0, &pos("a", 0.0, 0.0), 1);
        t.took(1_000, &json!({ "id": "p" }));
        t.share(1_500, Some("one".into()));
        t.at(2_000, &pos("b", 0.0, 0.0), 1);
        t.took(3_000, &json!({ "id": "q" }));
        assert_eq!(read(&t.due().unwrap()).unwrap().ends.iter().map(|e| e.share.as_str()).collect::<Vec<_>>(), ["", "one"]);
    }

    /// Where the arrow would have led him wrong he has a way of his own the next time, and only there.
    #[test]
    fn his_own_ways() {
        // Five metres a second along these, each with its chart, and at the end he takes something.
        let walk = |legs: &[(&str, &[(f64, f64)])], id: &str, led: Option<&str>, unseen: std::ops::Range<u64>| {
            let mut t = Track::new("0123456789abcdef".into(), &head(), 1_000);
            t.led(1_000, led, false);
            let mut now = 1_000;
            for (chart, corners) in legs {
                for c in corners.windows(2) {
                    let far = (c[1].0 - c[0].0).hypot(c[1].1 - c[0].1);
                    for i in 0..=far as usize { now += 200; let on = i as f64 / far; if !unseen.contains(&now) { t.at(now, &pos(chart, c[0].0 + (c[1].0 - c[0].0) * on, c[0].1 + (c[1].1 - c[0].1) * on), 1); } }
                }
            }
            t.took(now, &json!({ "id": id, "ago": 0 }));
            let r = read(&t.due().unwrap()).unwrap();
            let sent = sent(&r.head, &r.ends[0]).unwrap();
            (own("walk", &r), sent)
        };
        let spots = |o: &Own| o.spots.iter().map(|s| format!("{}{},{}{}", s["chart"].as_str().unwrap(), s["x"].as_f64().unwrap().round(), s["y"].as_f64().unwrap().round(), s["how"].as_str().map_or(String::new(), |h| format!(" {h}")))).collect::<Vec<_>>();
        // Round a corner.
        let (o, sent) = walk(&[("a", &[(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)])], "p", Some("own-old-0"), 0..0);
        assert_eq!(spots(&o[0]), ["a0,0", "a60,0", "a60,60"]);
        assert_eq!((o[0].id.as_str(), o[0].place.as_str(), o[0].led.as_deref()), ("own-walk-0", "p", None));
        assert!(!sent.to_string().contains("own-"), "that stays here: {sent}");
        // There and back into a dead end on the way: nobody has to do that again.
        let (o, _) = walk(&[("a", &[(0.0, 0.0), (60.0, 0.0), (90.0, 0.0), (60.0, 1.0), (60.0, 40.0)])], "p", Some("w"), 0..0);
        assert!(o[0].spots.iter().all(|s| s["x"].as_f64().unwrap() < 64.0) && o[0].led.as_deref() == Some("w"), "{:?}", spots(&o[0]));
        // Straight, by the way: the arrow does that. From far away it is known that it does.
        assert!(walk(&[("a", &[(0.0, 0.0), (60.0, 0.0)])], "p", None, 0..0).0.is_empty());
        let (far, _) = walk(&[("a", &[(0.0, 0.0), (200.0, 0.0)])], "p", None, 0..0);
        assert!(far[0].spots.is_empty() && far[0].beats(&o[0]) && !o[0].beats(&far[0]));
        // Straight too, but over a door, and where nobody saw him.
        let (o, _) = walk(&[("a", &[(0.0, 0.0), (30.0, 0.0)]), ("b", &[(30.0, 0.0), (50.0, 0.0)])], "p", None, 0..0);
        assert_eq!(spots(&o[0]), ["a0,0", "a30,0", "b30,0 door", "b50,0"]);
        let (o, _) = walk(&[("a", &[(0.0, 0.0), (80.0, 0.0)])], "p", None, 8_000..12_000);
        assert_eq!(spots(&o[0]), ["a0,0", "a33,0", "a54,0", "a80,0"]);
        // Marked from afar he has not been there.
        let mut t = Track::new("0123456789abcdef".into(), &head(), 0);
        for i in 0..120u64 { t.at(i * 200, &if i < 60 { pos("a", i as f64, 0.0) } else { pos("a", 60.0, i as f64 - 60.0) }, 1); }
        t.took(24_000, &json!({ "id": "p", "ago": 0, "place": { "chart": "a", "x": 500, "y": 0 } }));
        assert!(own("walk", &read(&t.due().unwrap()).unwrap()).is_empty());
    }

    #[test]
    fn tidy_drops_unended_oldest_first() {
        let d = std::env::temp_dir().join(format!("buoy-track-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for (name, at, end) in [("a.jsonl", 1, false), ("b.jsonl", 2, true), ("c.jsonl", 3, false)] {
            let mut s = format!("{{\"at\":{at}}}\n");
            if end { s.push_str("{\"end\":\"later\"}\n"); }
            s.push_str("xxxxxxxxxxxxxxxx\n");
            std::fs::write(d.join(name), s).unwrap();
        }
        assert_eq!(tidy(&d, 75, "c.jsonl"), 1);
        assert!(!d.join("a.jsonl").exists() && d.join("b.jsonl").exists() && d.join("c.jsonl").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
