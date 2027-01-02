//! What a game shows of its places besides the map: a line for what was just picked up, a sign on the opened map. Only the game's own
//! plugin can read that; here it is asked at the right moment, and what it has found out is told to all as `taken@1`.
//! All of it is about the account that plays. Who that is the host knows some seconds after the world was entered; what is read until then is kept apart.
use crate::{Busy, Game, Reader};
use buoy::{Area, facts, json, log, store, timer};
use who::WAITS;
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
    pub turn: f32,
    /// Looks whether his arrow is on the minimap now: which of `Look::at`, or on a phone of `PHONE`, the minimap has then.
    pub arrow: &'a dyn Fn() -> Option<(f32, f32, f32)> }
/// What the opened map shows: this part of the screen, its middle on the chart, and how many metres a pixel of a picture 1440 high has.
pub struct Shown<'a> { pub chart: &'a str, pub area: Area, pub x: f64, pub y: f64, pub metres: f64 }

/// Ids of places. `left`: the game shows them; until the opened map moves or is closed, or, by a clue, until the same clue says something else. `taken`: they are
/// collected, as is certain. `above`, `below`: the game's sign of them says that they are higher or lower than he is; as long as `left`. `again`: ask once more after so many milliseconds.
#[derive(Default)]
pub struct Told { pub taken: Vec<String>, pub left: Vec<String>, pub above: Vec<String>, pub below: Vec<String>, pub counts: Vec<Count>, pub again: Option<u32>,
    /// Only what the game has shown beyond doubt: it becomes a place on his map, and for others one that may be there.
    pub found: Option<Found>,
    /// The ids of the charts he can be on, if the game says so, empty if it no longer does. None: nothing was read.
    pub charts: Option<Vec<String>>,
    /// He was brought elsewhere since this was asked last: where he was says nothing any more.
    pub elsewhere: bool,
    /// By what the game says on it the opened map is another one than it was taken for: then nothing is said of it, and nothing drawn.
    pub another: bool }
/// Something taken where the map has nothing: `kind` as the map calls it, where he was, and how far from there it was at most.
#[derive(Clone, PartialEq, Debug)]
pub struct Found { pub kind: String, pub chart: String, pub x: f64, pub y: f64, pub z: Option<f64>, pub within: f64 }
/// How many the game itself says are collected, of all it has: of these kinds, in this area and those within it.
#[derive(Clone, PartialEq, Debug)]
pub struct Count { pub area: String, pub kinds: Vec<String>, pub got: u32, pub all: u32 }
/// Who plays: from now on it may be another, or it is the one before after all, or another one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Plays { Unsure, Same, Other }
/// The counts are kept, for each account: they hold until the game shows them again.
const COUNTS: &str = "counts.json";
type Counts = BTreeMap<(String, Vec<String>), (u32, u32)>;
fn written(all: &Counts) -> String { json::json!({ "counts": all.iter().map(|((area, kinds), (got, all))| json::json!({ "area": area, "kinds": kinds, "got": got, "all": all })).collect::<Vec<_>>() }).to_string() }
fn kept(b: &[u8]) -> Counts {
    let v: json::Value = json::from_slice(b).unwrap_or_default();
    let n = |v: &json::Value| v.as_u64().map(|n| n as u32);
    v["counts"].as_array().into_iter().flatten().filter_map(|c| Some(((c["area"].as_str()?.into(), c["kinds"].as_array()?.iter().filter_map(|k| k.as_str().map(str::to_string)).collect()), (n(&c["got"])?, n(&c["all"])?)))).collect()
}

const NOTHING: &str = r#"{"left":[],"taken":[]}"#;

#[derive(Default)]
pub(crate) struct Known { /// Whose the rest is, but for `since`.
    account: String, since: Option<Since>, taken: BTreeSet<String>, /// What each clue shows now: the places, those of them that are higher, and those that are lower.
    signs: BTreeMap<String, [Vec<String>; 3]>, told: String, counts: Counts, /// Some are said now.
    counts_told: bool, found: Vec<json::Value> }

/// What the game has shown since nobody knows who plays: it belongs to him who turns out to. `clues`: those that have said something, `found`: how much was found before.
#[derive(Default)]
struct Since { taken: BTreeSet<String>, left: BTreeSet<String>, clues: BTreeSet<String>, counts: Counts, found: usize }

impl Known {
    /// From now on another may play. What there was already since that was open is nobody's.
    fn hold(&mut self) {
        if let Some(s) = &self.since { self.found.truncate(s.found); }
        self.since = Some(Since { found: self.found.len(), ..Since::default() });
    }
    /// It is known who plays. `counts`: what was kept of him, if he is another one than before; then nothing else that was shown before is about him.
    fn settle(&mut self, counts: Option<Counts>) {
        let s = self.since.take().unwrap_or_else(|| Since { found: self.found.len(), ..Since::default() });
        if let Some(counts) = counts {
            self.counts = counts;
            self.taken.clear();
            self.signs.retain(|clue, _| s.clues.contains(clue));
            self.found.drain(..s.found);
        }
        // An old sign of what was taken since says nothing any more.
        for (_, old) in self.signs.iter_mut().filter(|o| !s.clues.contains(o.0)) { old[0].retain(|l| !s.taken.contains(l)); }
        for l in &s.left { self.taken.remove(l); }
        self.taken.extend(s.taken);
        self.counts.extend(s.counts);
    }
    /// His number is another one than it was. If it was open already who plays, what was shown since is about him as well. Whether it was not.
    fn doubt(&mut self) -> bool { let new = self.since.is_none(); if new { self.hold(); } new }
    /// The counts that are the last one's if he is read again. `other`: another number was read since, so those from then on are not.
    fn waits(&self, other: bool) -> Counts { if other { self.counts.clone() } else { self.counted() } }
    /// Whether that is new.
    fn count(&mut self, all: Vec<Count>) -> bool {
        let to = match &mut self.since { Some(s) => &mut s.counts, None => &mut self.counts };
        let before = to.clone();
        to.extend(all.into_iter().map(|c| ((c.area, c.kinds), (c.got, c.all))));
        *to != before
    }
    fn counted(&self) -> Counts {
        let mut all = self.counts.clone();
        if let Some(s) = &self.since { all.extend(s.counts.clone()); }
        all
    }
    fn begin(&mut self) -> String { self.told = self.say(); self.told.clone() }
    /// None if that is nothing new.
    fn learn(&mut self, clue: &str, t: Told) -> Option<String> {
        match &mut self.since {
            Some(s) => { s.clues.insert(clue.into()); for l in &t.left { s.taken.remove(l); s.left.insert(l.clone()); } }
            None => for l in &t.left { self.taken.remove(l); }
        }
        self.signs.insert(clue.into(), [t.left, t.above, t.below]);
        // A sign from before may be that of another.
        let shown = |i: &String| self.signs.iter().any(|(clue, s)| s[0].contains(i) && self.since.as_ref().is_none_or(|n| n.clues.contains(clue)));
        let taken: Vec<String> = t.taken.into_iter().filter(|i| !shown(i)).collect();
        match &mut self.since { Some(s) => s.taken.extend(taken), None => self.taken.extend(taken) }
        if let Some(f) = t.found {
            let mut v = json::json!({ "kind": f.kind, "chart": f.chart, "x": f.x, "y": f.y, "within": f.within });
            if let Some(z) = f.z { v["z"] = json::json!(z); }
            self.found.push(v);
        }
        self.news()
    }
    /// None if that was said already.
    fn unsaid(&self) -> Option<String> { Some(self.say()).filter(|new| *new != self.told && !(self.told.is_empty() && new == NOTHING)) }
    fn news(&mut self) -> Option<String> { let new = self.unsaid()?; self.told.clone_from(&new); Some(new) }
    fn say(&self) -> String {
        let of = |n: usize| self.signs.values().flat_map(|s| s[n].iter().cloned()).collect::<BTreeSet<String>>();
        let [mut left, above, below] = [of(0), of(1), of(2)];
        let mut taken = self.taken.clone();
        if let Some(s) = &self.since {
            for l in &s.left { taken.remove(l); }
            taken.extend(s.taken.iter().cloned());
            left.retain(|l| !s.taken.contains(l));
        }
        let mut new = json::json!({ "left": left, "taken": taken });
        if !self.found.is_empty() { new["found"] = json::json!(self.found); }
        for (key, of) in [("above", above), ("below", below)] { if !of.is_empty() { new[key] = json::json!(of); } }
        new.to_string()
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
    /// False: it is another one.
    pub(crate) fn map_clue(&mut self, now: u64, at: Option<(usize, Area, f64, f64, f64)>) -> bool {
        let chart = at.map(|a| self.charts[a.0].id.clone()).unwrap_or_default();
        let told = self.ask(now, |g, see| g.opened(at.map(|(_, area, x, y, metres)| Shown { chart: &chart, area, x, y, metres }).as_ref(), see));
        if told.another { log(&format!("not {chart} after all, by what the map says")); return false }
        self.learn(MAP, told);
        true
    }
    fn ask(&mut self, now: u64, f: impl FnOnce(&mut G, &See) -> Told) -> Told {
        let chart = self.sure.map(|s| self.charts[s.chart].known().to_string());
        let s = self.sure;
        let still = self.following && !self.carried && self.fails == 0 && !self.stale && !self.blind && self.busy == Busy::No;
        let see = See { now, chart: chart.as_deref(), x: s.map_or(0.0, |s| s.x), y: s.map_or(0.0, |s| s.y), z: self.height.at(now), ago: s.map_or(u64::MAX, |s| if still { 0 } else { now.saturating_sub(s.at) }), metres: s.map_or(0.0, |s| s.metres), turn: self.turn, arrow: &|| Self::now(&self.drawn, self.form, self.sided, self.point).map(|n| Self::forms()[n.0]) };
        f(&mut self.game, &see)
    }
    /// He is on one of these charts, or no longer where he was: then he is looked for everywhere, at once.
    fn brought(&mut self, now: u64, told: &Told) {
        // Just found among all charts, before the game had said twice that he was brought elsewhere: that is where.
        let mut new = told.elsewhere && !(self.following && self.only.is_none() && now < self.came + JUST);
        if let Some(c) = &told.charts {
            let only = (!c.is_empty()).then(|| (0..self.charts.len()).filter(|&i| c.contains(&self.charts[i].id)).collect::<Vec<_>>());
            if only != self.only { self.only = only; new |= self.last.is_none_or(|l| !self.may(l.chart)); }
        }
        if new && self.seeing { self.forget(now); }
    }
    /// What the game said when it was last seen; of what is taken nothing yet, where it can say that.
    pub(crate) fn recall(&mut self) {
        let (account, sure) = buoy::playing();
        self.known.counts = of(&account);
        // What waited when the program ended is his as well once he is read, unless there are others.
        if who::alone(&account) { self.known.counts.extend(of(WAITS)); }
        self.known.account = account;
        if sure { self.is_his(); } else { self.known.hold(); self.game.plays(Plays::Unsure); self.put_by(); }
        if G::takes() { let nothing = self.known.begin(); say("taken@1", Some(&nothing)); }
        self.say_counts();
    }
    /// The world was entered. Where no number was ever read there is only one who can play.
    pub(crate) fn unsure(&mut self) {
        if buoy::playing().1 { return }
        let before = self.known.counted();
        // Nobody was read since the last time: he may be another one than now, but not where there was never another. Even then it is kept as
        // that one's only once he is read.
        if self.known.since.is_some() && who::alone(&self.known.account) && !self.who.other() { self.take_as(None); }
        self.known.hold();
        self.game.plays(Plays::Unsure);
        self.put_by();
        // No news about him who plays now.
        if self.known.counted() != before || self.known.unsaid().is_some() { self.say_anew(); }
    }
    /// The number is another one than before: from now on another may play, or he has since the world was entered.
    pub(crate) fn other_number(&mut self) {
        if buoy::playing().1 { return }
        if self.known.doubt() { self.game.plays(Plays::Unsure); }
        self.put_by();
    }
    /// His number was read, or he has changed something in the window.
    pub(crate) fn whose(&mut self) {
        let (account, sure) = buoy::playing();
        if account == self.known.account { if sure && self.known.since.is_some() { self.settle(None); } return }
        who::several();
        let counts = of(&account);
        self.known.account = account;
        self.settle(Some(counts));
        // Entered again before this was heard.
        if !sure { self.unsure(); }
    }
    fn settle(&mut self, counts: Option<Counts>) {
        let other = counts.is_some();
        self.take_as(counts);
        self.is_his();
        if other { self.say_anew() } else if let Some(new) = self.known.news() { say("taken@1", Some(&new)); }
    }
    fn take_as(&mut self, counts: Option<Counts>) {
        let more = self.game.plays(if counts.is_some() { Plays::Other } else { Plays::Same });
        if let Some(s) = &mut self.known.since { s.taken.extend(more); }
        self.known.settle(counts);
    }
    /// The counts are certainly his.
    fn is_his(&self) {
        if !self.known.counts.is_empty() { keep(&self.known.account, Some(&self.known.counts)); }
        keep(WAITS, None);
    }
    fn put_by(&self) {
        let all = self.known.waits(self.who.other());
        keep(WAITS, Some(&all).filter(|a| !a.is_empty()));
    }
    /// What was said is about somebody else: it is taken back first, so that whoever goes by it hears that.
    fn say_anew(&mut self) {
        if std::mem::take(&mut self.known.counts_told) { say("count@1", None); }
        self.say_counts();
        if !self.known.told.is_empty() {
            say("taken@1", None);
            let all = self.known.begin();
            say("taken@1", Some(&all));
        } else if let Some(new) = self.known.news() { say("taken@1", Some(&new)); }
    }
    fn say_counts(&mut self) {
        let all = self.known.counted();
        if all.is_empty() { return }
        say("count@1", Some(&written(&all)));
        self.known.counts_told = true;
    }
    fn learn(&mut self, clue: &str, mut told: Told) {
        if self.known.count(std::mem::take(&mut told.counts)) {
            if self.known.since.is_some() { self.put_by(); } else { self.is_his(); }
            self.say_counts();
        }
        if let Some(new) = self.known.learn(clue, told) { say("taken@1", Some(&new)); }
    }
}
fn say(name: &str, fact: Option<&str>) { if let Err(e) = facts::publish(name, fact, false) { log(&format!("publish: {e}")); } }
/// The counts that are kept of this account.
fn of(account: &str) -> Counts { store::get(&who::own(COUNTS, account)).map(|b| kept(&b)).unwrap_or_default() }
fn keep(account: &str, all: Option<&Counts>) {
    let name = who::own(COUNTS, account);
    if let Err(e) = store::set(&name, all.map(written).as_deref().map(str::as_bytes)) { log(&format!("{name}: {e}")); }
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
    fn count(area: &str, got: u32) -> Count { Count { area: area.into(), kinds: vec!["k".into()], got, all: 9 } }
    fn counts(all: &[(&str, u32)]) -> Counts { all.iter().map(|(a, n)| ((a.to_string(), vec!["k".to_string()]), (*n, 9))).collect() }
    /// Else the ids and the numbers of the one before would mark places for him who plays now.
    #[test]
    fn nothing_of_one_account_is_told_of_another() {
        let mut k = Known::default();
        k.begin();
        k.learn("a", told(&["his"], &["sign"]));
        assert!(k.count(vec![count("north", 9)]));
        // Another enters, and before anybody knows that he takes one and is shown a number.
        k.hold();
        assert_eq!(k.learn("b", told(&["new"], &[])).as_deref(), Some(r#"{"left":["sign"],"taken":["his","new"]}"#));
        assert!(k.count(vec![count("south", 2)]));
        let first = k.counts.clone();
        assert_eq!((&first, k.counted()), (&counts(&[("north", 9)]), counts(&[("north", 9), ("south", 2)])));
        k.settle(Some(Counts::new()));
        assert_eq!((k.say().as_str(), &k.counts), (r#"{"left":[],"taken":["new"]}"#, &counts(&[("south", 2)])));
        // And back: what was kept of the first holds again.
        k.hold();
        k.settle(Some(first));
        assert_eq!((k.say().as_str(), k.counted()), (NOTHING, counts(&[("north", 9)])));
    }
    /// Who has only one account loses nothing by it, neither while he is not read yet nor after.
    #[test]
    fn what_was_read_in_between_is_his_who_plays() {
        let mut k = Known::default();
        k.begin();
        k.learn("a", told(&["one", "two"], &[]));
        k.count(vec![count("north", 3)]);
        k.hold();
        k.learn("a", told(&["three"], &["two"]));
        assert!(k.count(vec![count("north", 4)]));
        assert!(!k.count(vec![count("north", 4)]), "that was said");
        let said = k.say();
        assert_eq!(said, r#"{"left":["two"],"taken":["one","three"]}"#);
        k.settle(None);
        assert_eq!((k.say(), k.counted()), (said, counts(&[("north", 4)])));
        assert_eq!(k.news(), None);
    }
    /// The sign of the one before may still stand there, by a clue that has not changed since.
    #[test]
    fn an_old_sign_hides_nothing_that_is_taken_since() {
        let mut k = Known::default();
        k.learn("a", told(&[], &["x"]));
        k.hold();
        assert_eq!(k.learn("b", told(&["x"], &[])).as_deref(), Some(r#"{"left":[],"taken":["x"]}"#));
        // Entered again, and still nobody was read: whose that was nobody can say.
        k.hold();
        assert_eq!(k.say(), r#"{"left":["x"],"taken":[]}"#);
        k.settle(Some(Counts::new()));
        assert_eq!(k.say(), NOTHING);
    }
    /// The one before was read last, and what somebody else is shown until his number is there was filed under him, for the next time that he plays.
    #[test]
    fn what_another_one_was_shown_before_he_was_read_is_his() {
        let mut k = Known::default();
        k.count(vec![count("north", 9)]);
        k.hold();
        k.learn("a", told(&["new"], &[]));
        k.count(vec![count("south", 2)]);
        // His number is read for the first time.
        assert!(!k.doubt());
        assert_eq!((k.waits(true), k.waits(false)), (counts(&[("north", 9)]), counts(&[("north", 9), ("south", 2)])));
        k.settle(Some(Counts::new()));
        assert_eq!((k.say().as_str(), &k.counts), (r#"{"left":[],"taken":["new"]}"#, &counts(&[("south", 2)])));
        assert!(k.doubt(), "from here on nobody knows");
    }
    #[test]
    fn a_sign_from_before_does_not_come_back() {
        let mut k = Known::default();
        k.learn("a", told(&[], &["x"]));
        k.hold();
        k.learn("b", told(&["x"], &[]));
        k.settle(None);
        assert_eq!(k.news(), None);
        assert_eq!(k.say(), r#"{"left":[],"taken":["x"]}"#);
    }
    #[test]
    fn what_was_found_stays_too() {
        let mut k = Known::default();
        let f = Found { kind: "k".into(), chart: "c".into(), x: 1.5, y: 2.0, z: None, within: 7.0 };
        assert_eq!(k.learn("a", Told { found: Some(f), ..Told::default() }).as_deref(), Some(r#"{"found":[{"chart":"c","kind":"k","within":7.0,"x":1.5,"y":2.0}],"left":[],"taken":[]}"#));
        assert_eq!(k.learn("b", told(&["a"], &[])).as_deref(), Some(r#"{"found":[{"chart":"c","kind":"k","within":7.0,"x":1.5,"y":2.0}],"left":[],"taken":["a"]}"#));
    }
    #[test]
    fn who_can_tell_begins_with_nothing() {
        let mut k = Known::default();
        assert_eq!(k.begin(), r#"{"left":[],"taken":[]}"#);
        assert_eq!(k.learn("a", told(&[], &[])), None, "said already");
        assert_eq!(k.learn("a", told(&["a"], &[])).as_deref(), Some(r#"{"left":[],"taken":["a"]}"#));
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
