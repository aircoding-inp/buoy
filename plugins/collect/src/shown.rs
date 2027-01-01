//! What the game itself shows of the places, and what of that is news. Only news changes the record: what it had said before, he knew.
use crate::words;
use buoy::json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Shown {
    /// It says so for as long as it runs, also of what has grown again since.
    taken: BTreeSet<String>,
    /// Around him, and since when, if that is marked as collected.
    left: BTreeSet<String>,
    pub signs: BTreeMap<String, u64>,
    /// The areas and kinds of which it counts all as taken.
    full: BTreeSet<String>,
}

pub struct News {
    /// What it says is taken and he is to go to: `new` to mark, `old` said before of what he has had already. `fresh`: what it has not said before,
    /// so that it is about him who plays now.
    pub new: BTreeSet<String>,
    pub fresh: BTreeSet<String>,
    pub old: BTreeSet<String>,
    pub left: BTreeSet<String>,
    /// Signs that stood at what is marked and are gone, and since when they were there.
    pub gone: Vec<(String, u64)>,
}

impl Shown {
    /// Said while nobody listened: before this began, or while he marks all himself.
    pub fn know(&mut self, v: &Value) {
        (self.taken, self.left) = (words(&v["taken"]).collect(), words(&v["left"]).collect());
        self.signs.clear();
    }
    /// So much of it was said while nobody listened. The signs stay, for since when one stands there is known.
    pub fn know_taken(&mut self, v: &Value) { self.taken = words(&v["taken"]).collect(); }
    /// `got`: all that he has had; `goes`: whether he is to go there, for the first time or once more; `signed`: whether a sign there means
    /// that it was marked by mistake.
    pub fn hear(&mut self, now: u64, v: &Value, got: &[String], goes: impl Fn(&str) -> bool, signed: impl Fn(&str) -> bool) -> News {
        let (taken, left): (BTreeSet<String>, BTreeSet<String>) = (words(&v["taken"]).collect(), words(&v["left"]).collect());
        let known: BTreeSet<&String> = got.iter().filter(|i| self.taken.contains(*i)).collect();
        let fresh = taken.difference(&self.taken).cloned().collect();
        let (old, new) = taken.iter().filter(|i| goes(i)).cloned().partition(|i| known.contains(i));
        for id in left.difference(&self.left).filter(|i| signed(i)) { self.signs.insert(id.clone(), now); }
        let gone = self.signs.extract_if(.., |id, _| !left.contains(id)).collect();
        (self.taken, self.left) = (taken, left.clone());
        News { new, fresh, old, left, gone }
    }
    /// Of each count, whether it says only now that all are taken.
    pub fn count(&mut self, v: &Value) -> Vec<bool> {
        let of = |c: &Value| (c["got"].is_u64() && c["got"] == c["all"]).then(|| format!("{} {}", c["area"], c["kinds"]));
        let all: Vec<Option<String>> = v["counts"].as_array().into_iter().flatten().map(of).collect();
        let new = all.iter().map(|c| c.as_ref().is_some_and(|c| !self.full.contains(c))).collect();
        self.full = all.into_iter().flatten().collect();
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use buoy::json::json;

    /// His record, and the places that he goes to though he has had them: in a round, or grown again.
    #[derive(Default)]
    struct His { shown: Shown, got: Vec<String>, again: BTreeSet<String>, off: bool, now: u64 }
    fn ids(all: &[&str]) -> Vec<String> { all.iter().map(|i| i.to_string()).collect() }
    impl His {
        fn with(got: &[&str], again: &[&str]) -> His { His { got: ids(got), again: ids(again).into_iter().collect(), ..His::default() } }
        /// What is marked by it, and what is said to be known.
        fn says(&mut self, taken: &[&str], left: &[&str]) -> (Vec<String>, Vec<String>) {
            let v = json!({ "taken": taken, "left": left });
            self.now += 1000;
            if self.off { self.shown.know(&v); return Default::default() }
            let (got, again) = (self.got.clone(), self.again.clone());
            let n = self.shown.hear(self.now, &v, &got, |i| !got.iter().any(|g| g == i) || again.contains(i), |i| got.iter().any(|g| g == i));
            for i in &n.new { self.again.remove(i); if !self.got.contains(i) { self.got.push(i.clone()); } }
            (n.new.into_iter().collect(), n.old.into_iter().collect())
        }
    }
    const NOTHING: (Vec<String>, Vec<String>) = (vec![], vec![]);

    #[test]
    fn switched_off_and_on_in_a_round() {
        let mut h = His::with(&["A", "B", "C"], &[]);
        h.says(&["A"], &[]);
        h.again = ids(&["A", "B", "C"]).into_iter().collect();
        assert_eq!(h.says(&["A"], &[]), (vec![], ids(&["A"])), "it had shown A before the round");
        h.off = true;
        h.says(&["A"], &[]);
        h.says(&["A", "B", "D"], &[]);
        h.off = false;
        assert_eq!(h.says(&["A", "B", "D"], &[]), (ids(&["D"]), ids(&["A", "B"])), "only what his record lacks is marked");
        assert_eq!(h.says(&["A", "B", "C", "D"], &[]).0, ids(&["C"]), "and what he takes from now on");
    }
    #[test]
    fn switched_off_and_on_after_it_has_grown_again() {
        let mut h = His::with(&[], &[]);
        assert_eq!(h.says(&["F"], &[]).0, ids(&["F"]));
        h.again.insert("F".into());
        h.off = true;
        h.says(&["F"], &[]);
        h.off = false;
        assert_eq!(h.says(&["F"], &[]), (vec![], ids(&["F"])));
        // Its sign stands there, and then he takes it: that is another time.
        h.says(&[], &["F"]);
        assert_eq!(h.says(&["F"], &[]).0, ids(&["F"]));
    }
    #[test]
    fn a_start_with_nothing_said_yet() {
        let mut h = His::with(&["A", "B"], &["B"]);
        h.shown.know(&json!({ "taken": [], "left": [] }));
        assert_eq!(h.says(&[], &[]), NOTHING);
        assert!(h.shown.signs.is_empty() && h.got == ids(&["A", "B"]) && h.again.len() == 1);
        assert_eq!(h.says(&["B"], &[]).0, ids(&["B"]), "the first word after it is news");
        // What was kept from the last time is said at the start, and is none.
        let mut h = His::with(&["A", "B"], &["B"]);
        h.shown.know(&json!({ "taken": ["B", "C"], "left": ["A"] }));
        assert_eq!(h.says(&["B", "C"], &["A"]), (ids(&["C"]), ids(&["B"])));
        assert!(h.shown.signs.is_empty(), "nobody knows since when that sign stands there");
    }
    /// Until his number is read he may be another one, and then A was taken by the one before.
    #[test]
    fn what_was_said_before_is_not_fresh() {
        let mut s = Shown::default();
        s.know(&json!({ "taken": ["A"], "left": [] }));
        let mut hear = || { let n = s.hear(0, &json!({ "taken": ["A", "B"], "left": [] }), &[], |_| true, |_| false); [n.new, n.fresh].map(|all| all.into_iter().collect::<String>()) };
        assert_eq!(hear(), ["AB", "B"]);
        assert_eq!(hear(), ["AB", ""], "and once he is known the rest of it is still to be marked");
    }
    #[test]
    fn a_sign_that_was_seen_while_it_was_off() {
        let mut h = His::with(&["A"], &[]);
        h.off = true;
        h.says(&[], &["A"]);
        h.off = false;
        h.says(&[], &["A"]);
        assert!(h.shown.signs.is_empty());
        h.says(&[], &[]);
        h.says(&[], &["A"]);
        assert_eq!(h.shown.signs, BTreeMap::from([("A".to_string(), 4000)]), "he has come back to it");
    }
    #[test]
    fn a_full_count_is_news_once() {
        let of = |a: u32, b: u32| json!({ "counts": [{ "area": "a", "kinds": ["k"], "got": a, "all": 3 }, { "area": "b", "kinds": ["k"], "got": b, "all": 5 }] });
        let mut s = Shown::default();
        assert_eq!(s.count(&of(3, 4)), [true, false]);
        assert_eq!(s.count(&of(3, 5)), [false, true]);
        assert_eq!(s.count(&of(2, 5)), [false, false]);
        assert_eq!(s.count(&of(3, 5)), [true, false]);
    }
}
