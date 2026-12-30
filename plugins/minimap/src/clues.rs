//! What a game shows of its places besides the map: a line for what was just picked up, a sign on the opened map. Only the game's own
//! plugin can read that; here it is asked at the right moment, and what it has found out is told to all as `taken@1`.
use crate::{Busy, Game, Reader};
use buoy::{Area, facts, json, log, store, timer};
use std::collections::{BTreeMap, BTreeSet};

/// A part of the screen that is watched: how often, how much of it has to change, and how long it has then to rest, in milliseconds.
pub struct Clue { pub id: &'static str, pub at: Area, pub every: u32, pub change: f32, pub still: u32 }
pub(crate) const CLUE: &str = "clue-";
/// How long after he was found that still holds, in milliseconds.
const JUST: u64 = 500;
/// What the opened map shows counts as one more.
const MAP: &str = " map";

/// Where he is, if that is known just now.
pub struct See<'a> { pub now: u64, pub chart: Option<&'a str>, pub x: f64, pub y: f64, pub z: Option<f64>,
    /// How long ago he was last seen there, in milliseconds; 0 as long as the minimap has not changed since.
    pub ago: u64,
    /// How many metres a pixel of the minimap had then, for a picture 1440 high; 0 if he was not found on it yet.
    pub metres: f64,
    /// Where he looked then, in degrees clockwise from north.
    pub turn: f32 }
/// What the opened map shows: this part of the screen, its middle on the chart, and how many metres a pixel of a picture 1440 high has.
pub struct Shown<'a> { pub chart: &'a str, pub area: Area, pub x: f64, pub y: f64, pub metres: f64 }

/// Ids of places. `left`: the game shows them; until the opened map moves or is closed, or, by a clue, until the same clue says something else. `taken`: they are
/// collected, as is certain. `above`, `below`: the game's sign of them says that they are higher or lower than he is; as long as `left`. `again`: ask once more after so many milliseconds.
#[derive(Default)]
pub struct Told { pub taken: Vec<String>, pub left: Vec<String>, pub above: Vec<String>, pub below: Vec<String>, pub counts: Vec<Count>, pub again: Option<u32>,
    /// The ids of the charts he can be on, if the game says so, empty if it no longer does. None: nothing was read.
    pub charts: Option<Vec<String>>,
    /// He was brought elsewhere since this was asked last: where he was says nothing any more.
    pub elsewhere: bool }
/// How many the game itself says are collected, of all it has: of these kinds, in this area and those within it.
#[derive(Clone, PartialEq, Debug)]
pub struct Count { pub area: String, pub kinds: Vec<String>, pub got: u32, pub all: u32 }
/// The counts are kept: they hold until the game shows them again.
const COUNTS: &str = "counts.json";
type Counts = BTreeMap<(String, Vec<String>), (u32, u32)>;
fn written(all: &Counts) -> String { json::json!({ "counts": all.iter().map(|((area, kinds), (got, all))| json::json!({ "area": area, "kinds": kinds, "got": got, "all": all })).collect::<Vec<_>>() }).to_string() }
fn kept(b: &[u8]) -> Counts {
    let v: json::Value = json::from_slice(b).unwrap_or_default();
    let n = |v: &json::Value| v.as_u64().map(|n| n as u32);
    v["counts"].as_array().into_iter().flatten().filter_map(|c| Some(((c["area"].as_str()?.into(), c["kinds"].as_array()?.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()), (n(&c["got"])?, n(&c["all"])?)))).collect()
}

#[derive(Default)]
pub(crate) struct Known { taken: BTreeSet<String>, /// What each clue shows now: the places, those of them that are higher, and those that are lower.
    signs: BTreeMap<String, [Vec<String>; 3]>, told: String, counts: Counts }

impl Known {
    /// None if that is nothing new.
    fn learn(&mut self, clue: &str, t: Told) -> Option<String> {
        for l in &t.left { self.taken.remove(l); }
        self.signs.insert(clue.into(), [t.left, t.above, t.below]);
        let of = |n: usize| self.signs.values().flat_map(|s| s[n].iter().cloned()).collect::<BTreeSet<String>>();
        let [left, above, below] = [of(0), of(1), of(2)];
        self.taken.extend(t.taken.into_iter().filter(|i| !left.contains(i)));
        let mut new = json::json!({ "left": left, "taken": self.taken });
        for (key, of) in [("above", above), ("below", below)] { if !of.is_empty() { new[key] = json::json!(of); } }
        let new = new.to_string();
        (new != self.told && !(self.told.is_empty() && left.is_empty() && self.taken.is_empty())).then(|| { self.told = new.clone(); new })
    }
}

impl<G: Game> Reader<G> {
    pub(crate) fn clue(&mut self, now: u64, id: &str) {
        if !self.seeing || self.covered { return }
        let told = self.ask(now, |g, see| g.clue(id, see));
        if let Some(ms) = told.again { timer::after(&format!("{CLUE}{id}"), ms); }
        self.brought(now, &told);
        self.learn(id, told);
    }
    /// `at`: the chart, the part of the screen, the middle and the metres in a pixel.
    pub(crate) fn map_clue(&mut self, now: u64, at: Option<(usize, Area, f64, f64, f64)>) {
        let chart = at.map(|a| self.charts[a.0].id.clone()).unwrap_or_default();
        let told = self.ask(now, |g, see| g.opened(at.map(|(_, area, x, y, metres)| Shown { chart: &chart, area, x, y, metres }).as_ref(), see));
        self.learn(MAP, told);
    }
    fn ask(&mut self, now: u64, f: impl FnOnce(&mut G, &See) -> Told) -> Told {
        let chart = self.sure.map(|s| self.charts[s.chart].known().to_string());
        let s = self.sure;
        let still = self.following && self.fails == 0 && !self.stale && !self.blind && self.busy == Busy::No;
        let see = See { now, chart: chart.as_deref(), x: s.map_or(0.0, |s| s.x), y: s.map_or(0.0, |s| s.y), z: self.height.at(now), ago: s.map_or(u64::MAX, |s| if still { 0 } else { now.saturating_sub(s.at) }), metres: s.map_or(0.0, |s| s.metres), turn: self.turn };
        f(&mut self.game, &see)
    }
    /// He is on one of these charts, or no longer where he was: then he is looked for everywhere, at once.
    fn brought(&mut self, now: u64, told: &Told) {
        // Just found among all charts, before the game had said twice that he was brought elsewhere: that is where.
        let mut new = told.elsewhere && !(self.following && self.only.is_empty() && now < self.came + JUST);
        if let Some(c) = &told.charts {
            let only: Vec<usize> = (0..self.charts.len()).filter(|&i| c.contains(&self.charts[i].id)).collect();
            if only != self.only { self.only = only; new |= self.last.is_none_or(|l| !self.may(l.chart)); }
        }
        if new && self.seeing { self.forget(now); }
    }
    /// What the game said when it was last seen.
    pub(crate) fn recall(&mut self) {
        self.known.counts = store::get(COUNTS).map(|b| kept(&b)).unwrap_or_default();
        if !self.known.counts.is_empty() && let Err(e) = facts::publish("count@1", Some(&written(&self.known.counts)), false) { log(&format!("publish: {e}")); }
    }
    fn learn(&mut self, clue: &str, mut told: Told) {
        let before = self.known.counts.clone();
        for c in told.counts.drain(..) { self.known.counts.insert((c.area, c.kinds), (c.got, c.all)); }
        if self.known.counts != before {
            let all = written(&self.known.counts);
            if let Err(e) = store::set(COUNTS, Some(all.as_bytes())).and_then(|()| facts::publish("count@1", Some(&all), false).map_err(|e| e.to_string())) { log(&format!("counts: {e}")); }
        }
        if let Some(new) = self.known.learn(clue, told) && let Err(e) = facts::publish("taken@1", Some(&new), false) { log(&format!("publish: {e}")); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn told(taken: &[&str], left: &[&str]) -> Told { let s = |a: &[&str]| a.iter().map(|i| i.to_string()).collect(); Told { taken: s(taken), left: s(left), ..Told::default() } }

    #[test]
    fn counts_are_kept_as_they_are_told() {
        let all: Counts = [(("a".to_string(), vec!["k".to_string(), "l".to_string()]), (3, 7))].into();
        assert_eq!(written(&all), r#"{"counts":[{"all":7,"area":"a","got":3,"kinds":["k","l"]}]}"#);
        assert_eq!(kept(written(&all).as_bytes()), all);
    }
    #[test]
    fn what_is_left_ends_and_what_is_taken_stays() {
        let mut k = Known::default();
        assert_eq!(k.learn("a", told(&[], &[])), None);
        assert_eq!(k.learn("a", told(&["a"], &["b"])).as_deref(), Some(r#"{"left":["b"],"taken":["a"]}"#));
        assert_eq!(k.learn("a", told(&["a"], &["b"])), None, "nothing new");
        assert_eq!(k.learn("a", Told { above: vec!["b".into()], ..told(&["a"], &["b"]) }).as_deref(), Some(r#"{"above":["b"],"left":["b"],"taken":["a"]}"#));
        assert_eq!(k.learn("a", told(&["b"], &[])).as_deref(), Some(r#"{"left":[],"taken":["a","b"]}"#));
        assert_eq!(k.learn("a", told(&[], &["a"])).as_deref(), Some(r#"{"left":["a"],"taken":["b"]}"#), "it is there after all");
        assert_eq!(k.learn("b", told(&[], &["c"])).as_deref(), Some(r#"{"left":["a","c"],"taken":["b"]}"#), "another clue takes nothing away");
        assert_eq!(k.learn("a", told(&[], &[])).as_deref(), Some(r#"{"left":["c"],"taken":["b"]}"#));
    }
}
