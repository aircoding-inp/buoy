//! Writes down where the player walks, and makes a route of it: what he collects on the way are its stops, and between them stand only
//! as many points as it takes to walk the same way again.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

// Metres.
/// Who has not moved so far stands.
const STEP: f64 = 2.0;
/// So far a point may lie beside the way that is made without it.
const BESIDE: f64 = 5.0;
/// Who is so much further on at once, and faster than anybody walks or falls, has been taken there.
const TAKEN: f64 = 80.0;
const FAST: f64 = 40.0;
/// A stretch that goes so far up or down, and more so than on, is a climb or a jump.
const STEEP: f64 = 4.0;
/// Whose end is so near its beginning is a round, if it is so long.
const ROUND: (f64, f64) = (30.0, 200.0);
/// So many of what was collected last `collected@1` tells of.
const LAST: usize = 20;
/// Hours of walking are no more than this; what comes after is left out.
const MOST: usize = 40_000;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Spot { t: u64, chart: String, x: f64, y: f64, z: Option<f64> }
impl Spot { fn far(&self, o: &Spot) -> f64 { (self.x - o.x).hypot(self.y - o.y).hypot(self.z.zip(o.z).map_or(0.0, |(a, b)| a - b)) } }

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Walk { began: u64, spots: Vec<Spot>, /// What was collected, and when.
    places: Vec<(u64, String)> }

impl Walk {
    pub fn new(now: u64) -> Walk { Walk { began: now, ..Walk::default() } }
    /// `position@1`.
    pub fn at(&mut self, now: u64, v: &Value) {
        let (Some(chart), Some(x), Some(y)) = (v["chart"].as_str(), v["x"].as_f64(), v["y"].as_f64()) else { return };
        let new = Spot { t: now, chart: chart.into(), x, y, z: v["z"].as_f64() };
        if self.spots.last().is_some_and(|s| s.chart == new.chart && s.far(&new) < STEP) || self.spots.len() >= MOST { return; }
        self.spots.push(new);
    }
    /// `collected@1`. One that is no longer told of, though it is not older than those that are, was taken back.
    pub fn collected(&mut self, v: &Value) {
        let last: Vec<(u64, &str)> = v["last"].as_array().into_iter().flatten().filter_map(|l| Some((l["at"].as_u64()?, l["id"].as_str()?))).collect();
        let since = if last.len() < LAST { 0 } else { last.iter().map(|l| l.0).min().unwrap_or(0) };
        self.places.retain(|(t, p)| *t < since || last.iter().any(|l| l.1 == p));
        for (t, id) in last { if t >= self.began && !self.places.iter().any(|p| p.1 == id) { self.places.push((t, id.into())); } }
        self.places.sort();
    }
    /// Out of what `track.rs` has written of a run, and on which grid each chart was then. A line that was torn is as if it were not there.
    pub fn read(text: &str) -> Option<(Walk, BTreeMap<String, u32>)> {
        let mut lines = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
        let began = lines.next().filter(|h| h["buoy"] == "track" && h["form"] == 1)?["at"].as_u64()?;
        let (mut walk, mut chart, mut grids) = (Walk::new(began), String::new(), BTreeMap::new());
        // Tenths of a second since then.
        let tenths = |v: &Value| v.as_u64().unwrap_or(0) * 100;
        for v in lines {
            if v["leg"].is_string() {
                chart = v["chart"].as_str()?.into();
                grids.insert(chart.clone(), v["grid"].as_u64()? as u32);
            } else if v.is_array() { walk.at(began + tenths(&v[0]), &json!({ "chart": chart, "x": v[1], "y": v[2], "z": v[3] })); }
            else if v["end"] == "took" && let Some(id) = v["id"].as_str() && !walk.places.iter().any(|p| p.1 == id) { walk.places.push(((began + tenths(&v["t"])).saturating_sub(tenths(&v["ago"])), id.into())); }
        }
        walk.places.sort();
        Some((walk, grids))
    }
    /// When he was last seen on it.
    pub fn ended(&self) -> u64 { self.spots.last().map_or(self.began, |s| s.t) }
    /// How far it is so far, and how much was collected.
    pub fn sum(&self) -> (f64, usize) { (self.legs().iter().flat_map(|l| l.windows(2).map(|w| w[0].far(&w[1]))).sum(), self.places.len()) }

    /// The stretches that he has walked, without spots that were found wrong and between which he was taken elsewhere.
    fn legs(&self) -> Vec<Vec<&Spot>> {
        let speed = |a: &Spot, b: &Spot| a.far(b) * 1000.0 / b.t.saturating_sub(a.t).max(1) as f64;
        let jumps = |a: &Spot, b: &Spot| a.chart != b.chart || a.far(b) > TAKEN && speed(a, b) > FAST;
        // One spot alone, far off and back at once.
        let s: Vec<&Spot> = self.spots.iter().enumerate().filter(|(i, s)| {
            let (Some(a), Some(b)) = (i.checked_sub(1).and_then(|i| self.spots.get(i)), self.spots.get(i + 1)) else { return true };
            !(a.chart == b.chart && speed(a, s) > FAST && speed(s, b) > FAST && !jumps(a, b) || s.chart != a.chart && a.chart == b.chart && b.t < a.t + 3000)
        }).map(|s| s.1).collect();
        let mut all: Vec<Vec<&Spot>> = vec![];
        for s in s { match all.last_mut() { Some(l) if !l.last().is_some_and(|a| jumps(a, s)) => l.push(s), _ => all.push(vec![s]) } }
        all
    }
    /// The entry for `routes`. None: he has not been anywhere.
    pub fn route(&self, name: &str, now: u64) -> Option<Value> {
        let (mut stops, mut before): (Vec<Value>, Option<&Spot>) = (vec![], None);
        let mut places = self.places.iter().peekable();
        let legs = self.legs();
        for (n, leg) in legs.iter().enumerate() {
            let from = stops.len();
            // At which of its spots he took what. Between those the way is as short as it can be said.
            let mut cuts: BTreeMap<usize, Vec<&str>> = BTreeMap::from([(0, vec![]), (leg.len() - 1, vec![])]);
            for i in 0..leg.len() {
                let until = leg.get(i + 1).or(legs.get(n + 1).and_then(|l| l.first())).map(|s| s.t);
                while let Some((_, id)) = places.next_if(|p| until.is_none_or(|u| p.0 < u)) { cuts.entry(i).or_default().push(id); }
            }
            let ends: Vec<usize> = cuts.keys().copied().collect();
            for (k, (i, took)) in cuts.iter().enumerate() {
                if took.is_empty() { stops.push(point(leg[*i])); }
                for id in took { let mut p = point(leg[*i]); p["id"] = json!(id); stops.push(p); }
                if let Some(next) = ends.get(k + 1) { let part = few(&leg[*i..=*next]); stops.extend(part[1..part.len() - 1].iter().map(|s| point(s))); }
            }
            // How he came to where this stretch begins.
            if let (Some(b), Some(s)) = (before, leg.first()) && let Some(first) = stops.get_mut(from) {
                let up = b.z.zip(s.z).map(|(a, b)| b - a).filter(|_| b.chart != s.chart);
                first["how"] = json!(match up { Some(h) if h >= STEEP => "up", Some(h) if h <= -STEEP => "down", _ if b.chart != s.chart && b.far(s) <= TAKEN => "door", _ => "teleport" });
            }
            before = leg.last().copied();
        }
        for i in 1..stops.len() {
            let (a, b) = (&stops[i - 1], &stops[i]);
            let n = |v: &Value, k: &str| v[k].as_f64();
            let (Some(za), Some(zb)) = (n(a, "z"), n(b, "z")) else { continue };
            let on = (n(a, "x").unwrap_or(0.0) - n(b, "x").unwrap_or(0.0)).hypot(n(a, "y").unwrap_or(0.0) - n(b, "y").unwrap_or(0.0));
            if b["how"].is_null() && a["chart"] == b["chart"] && (zb - za).abs() >= STEEP && (zb - za).abs() > on { stops[i]["how"] = json!(if zb > za { "up" } else { "down" }); }
        }
        if stops.len() < 2 { return None; }
        let (first, end) = (legs.first()?.first()?, legs.last()?.last()?);
        Some(json!({ "name": name, "at": now, "loop": first.chart == end.chart && first.far(end) <= ROUND.0 && self.sum().0 >= ROUND.1, "stops": stops }))
    }
}

fn point(s: &Spot) -> Value {
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let mut p = json!({ "chart": s.chart, "x": round(s.x), "y": round(s.y) });
    if let Some(z) = s.z { p["z"] = json!(round(z)); }
    p
}
/// Those without which the way would be another one (Douglas and Peucker).
fn few<'a>(all: &[&'a Spot]) -> Vec<&'a Spot> {
    if all.len() < 3 { return all.to_vec(); }
    let mut keep = vec![false; all.len()];
    (keep[0], keep[all.len() - 1]) = (true, true);
    let mut parts = vec![(0, all.len() - 1)];
    while let Some((a, b)) = parts.pop() {
        let far = |s: &Spot| {
            let v = |o: &Spot| [o.x, o.y, o.z.unwrap_or(0.0)];
            let (p, q, r) = (v(all[a]), v(all[b]), v(s));
            let (d, e): (Vec<f64>, Vec<f64>) = ((0..3).map(|i| q[i] - p[i]).collect(), (0..3).map(|i| r[i] - p[i]).collect());
            let long = d.iter().map(|d| d * d).sum::<f64>();
            let t = if long > 0.0 { (d.iter().zip(&e).map(|(d, e)| d * e).sum::<f64>() / long).clamp(0.0, 1.0) } else { 0.0 };
            (0..3).map(|i| (e[i] - d[i] * t).powi(2)).sum::<f64>().sqrt()
        };
        let Some((most, i)) = (a + 1..b).map(|i| (far(all[i]), i)).max_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
        if most > BESIDE { keep[i] = true; parts.extend([(a, i), (i, b)]); }
    }
    all.iter().zip(keep).filter(|k| k.1).map(|k| *k.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// He walks 5 m in a second from corner to corner, a little unsteady.
    fn walk(w: &mut Walk, t: &mut u64, chart: &str, corners: &[(f64, f64)]) {
        for c in corners.windows(2) {
            let n = ((c[1].0 - c[0].0).hypot(c[1].1 - c[0].1) / 0.5).ceil() as usize;
            for i in 0..=n { *t += 100; let f = i as f64 / n as f64; w.at(*t, &json!({ "chart": chart, "x": c[0].0 + (c[1].0 - c[0].0) * f + (i % 3) as f64 * 0.2, "y": c[0].1 + (c[1].1 - c[0].1) * f })); }
        }
    }
    fn said(r: &Value) -> Vec<String> { r["stops"].as_array().unwrap().iter().map(|s| format!("{}{}{:.0},{:.0}", s["id"].as_str().map_or(String::new(), |i| format!("{i} ")), s["how"].as_str().map_or(String::new(), |h| format!("{h} ")), s["x"].as_f64().unwrap(), s["y"].as_f64().unwrap())).collect() }

    #[test]
    fn corners_and_what_was_taken() {
        let (mut w, mut t) = (Walk::new(1000), 1000);
        walk(&mut w, &mut t, "g", &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]);
        w.collected(&json!({ "last": [{ "id": "old", "at": 500 }] }));
        w.collected(&json!({ "last": [{ "id": "p1", "at": t }, { "id": "old", "at": 500 }] }));
        walk(&mut w, &mut t, "g", &[(100.0, 50.0), (200.0, 50.0)]);
        w.collected(&json!({ "last": [{ "id": "wrong", "at": t }, { "id": "p1", "at": 2000 }] }));
        w.collected(&json!({ "last": [{ "id": "p1", "at": 2000 }] }));
        // Once it is found quite elsewhere, for one moment.
        w.at(t + 100, &json!({ "chart": "g", "x": 900, "y": 900 }));
        t += 100;
        walk(&mut w, &mut t, "g", &[(200.0, 50.0), (200.0, 90.0)]);
        let r = w.route("我走的", t).unwrap();
        // The corner is where he was last seen before it: every 2 m a spot is kept.
        assert_eq!(said(&r), ["0,0", "99,0", "p1 100,50", "200,50", "200,90"]);
        assert_eq!((w.sum().0.round() as i64 / 10, w.sum().1, &r["loop"]), (29, 1, &json!(false)));
    }

    #[test]
    fn doors_climbs_and_what_takes_him_elsewhere() {
        let (mut w, mut t) = (Walk::new(0), 0);
        walk(&mut w, &mut t, "g", &[(0.0, 0.0), (50.0, 0.0)]);
        walk(&mut w, &mut t, "b", &[(52.0, 0.0), (80.0, 0.0)]);
        walk(&mut w, &mut t, "g", &[(82.0, 0.0), (90.0, 0.0)]);
        t += 5000;
        walk(&mut w, &mut t, "g", &[(900.0, 0.0), (930.0, 0.0)]);
        for z in 0..10 { t += 500; w.at(t, &json!({ "chart": "g", "x": 933.0, "y": 0.0, "z": z * 3 })); }
        let r = w.route("x", t).unwrap();
        let how: Vec<&str> = r["stops"].as_array().unwrap().iter().map(|s| s["how"].as_str().unwrap_or("")).collect();
        assert_eq!((how, said(&r).len()), (vec!["", "", "door", "", "door", "", "teleport", "", "up"], 9), "{r}");
    }

    #[test]
    fn a_round_and_nothing() {
        let (mut w, mut t) = (Walk::new(0), 0);
        assert!(w.route("x", 0).is_none());
        walk(&mut w, &mut t, "g", &[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0), (0.0, 10.0)]);
        assert_eq!(w.route("x", t).unwrap()["loop"], true);
        for _ in 0..50 { t += 100; w.at(t, &json!({ "chart": "g", "x": 0.5, "y": 10.0 })); }
        assert_eq!(said(&w.route("x", t).unwrap()).len(), 5, "who stands adds nothing");
    }
}
