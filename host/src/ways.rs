//! The ways of a game, whatever map is in use: each is the whole line to one place, from where it begins to where that place is.
//!
//! No two ways share a part: whoever changes one changes no other. A way may pass marks; it says which, and where they stood.

use crate::maps::{Entries, HOWS, fit};
use crate::me::{Form, id};
use serde::{Deserialize, Serialize};
use serde_json::{Map as Object, Value, json};
use std::collections::BTreeMap;

/// So many ways; and so many spots one way has.
const MOST: usize = 20000;
const SPOTS: usize = 2000;
/// What an entry may say, as in maps.rs. `to` is a place, `kind` what that is and `x`, `y` where it was, for the day when the game's map has
/// another name for it; `how`: how one comes there from the last spot.
const WAY: &str = "to:t! kind:t chart:t grid:n x:n y:n z:n spots:l! how:t at:n by:t";
/// `lamp`: the mark that stands there, by the name that plugins have for it in `ways@1`.
const SPOT: &str = "chart:t! grid:n x:n! y:n! z:n how:t lamp:t";

/// `me/ways.json`.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ways { pub ways: Entries, #[serde(flatten)] rest: Object<String, Value> }
impl Form for Ways { const NAME: &'static str = "ways"; const NOW: u32 = 1; }

impl Ways {
    /// Sets one entry, or with null takes it away.
    pub fn set(&mut self, id: &str, mut entry: Value) -> Result<(), String> {
        if id.is_empty() || id.len() > 160 || id.chars().any(char::is_control) { return Err("ways: no good id".into()); }
        if entry.is_null() { self.ways.remove(id); return Ok(()); }
        check(&mut entry).map_err(|e| format!("ways {}: {e}", crate::journal::id(id)))?;
        self.ways.insert(id.into(), entry);
        if self.ways.len() > MOST { return Err("too many ways".into()); }
        Ok(())
    }
    /// Those that came with a map from a friend. None is lost, and none is there twice, however often they come. `by`: whose they are.
    pub fn take(&mut self, ways: &Entries, by: &str) -> Result<(), String> {
        for (old, e) in ways {
            let mut e = e.clone();
            if e["by"].is_null() { e["by"] = json!(by); }
            let to = match self.ways.get(old) {
                // It came back from a friend: of his own the one here is the newer one.
                Some(o) if o["by"].is_null() => continue,
                Some(o) if o["by"] == e["by"] => old.clone(),
                None if whole(old) => old.clone(),
                _ => id(),
            };
            self.set(&to, e)?;
        }
        Ok(())
    }
    /// What the player has made himself.
    pub fn own(&self) -> Entries { self.ways.iter().filter(|e| e.1["by"].is_null()).map(|(i, e)| (i.clone(), e.clone())).collect() }
    /// What plugins read: to each place no more than one way. His own comes before all others, and of those the newest.
    pub fn given(&self) -> Object<String, Value> {
        let mut to: BTreeMap<&str, (&String, &Value)> = BTreeMap::new();
        let rank = |w: &Value| (w["by"].is_null(), w["at"].as_f64().unwrap_or(0.0));
        for (id, w) in &self.ways {
            let Some(p) = w["to"].as_str() else { continue };
            if to.get(p).is_none_or(|o| rank(w) > rank(o.1)) { to.insert(p, (id, w)); }
        }
        let way = |(p, (id, w)): (&str, (&String, &Value))| {
            let mut e = json!({ "id": id, "spots": w["spots"] });
            if w["how"].is_string() { e["how"] = w["how"].clone(); }
            (p.to_string(), e)
        };
        to.into_iter().map(way).collect()
    }
}

/// Whether it is an id that was made by chance, so that nobody else has it for something else.
pub fn whole(id: &str) -> bool { id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }

/// Leaves of an entry only what it may say.
pub fn check(v: &mut Value) -> Result<(), String> {
    fit(v, WAY)?;
    let l = v["spots"].as_array_mut().ok_or("no `spots`")?;
    if l.is_empty() || l.len() > SPOTS { return Err("no good number of `spots`".into()); }
    let good = |v: &Value| if v["how"].as_str().is_some_and(|h| !HOWS.contains(&h)) { Err(format!("`how` is one of {}", HOWS.join(", "))) } else { Ok(()) };
    for s in l { fit(s, SPOT)?; good(&*s)?; }
    good(&*v)?;
    let there = ["chart", "x", "y"].iter().filter(|k| !v[**k].is_null()).count();
    if there > 0 && there < 3 { return Err("half a spot".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(to: &str, at: u64) -> Value { json!({ "to": to, "at": at, "spots": [{ "chart": "g", "grid": 1, "x": 1, "y": 0, "lamp": "l" }, { "chart": "g", "grid": 1, "x": 2, "y": 0, "how": "up" }] }) }

    #[test]
    fn an_entry_has_to_be_one() {
        let mut w = Ways::default();
        for e in [json!({ "to": "p", "spots": [] }), json!({ "to": "p", "spots": [{ "chart": "g", "x": 1 }] }), json!({ "to": "p", "spots": [{ "chart": "g", "x": 1, "y": 1, "how": "fly" }] }), json!({ "to": "p", "x": 1, "spots": [{ "chart": "g", "x": 1, "y": 1 }] }), json!({})] { assert!(w.set("a", e.clone()).is_err(), "{e}"); }
        assert!(w.ways.is_empty());
    }

    #[test]
    fn one_way_to_each_place_and_his_own_first() {
        let mut w = Ways::default();
        let by = |mut e: Value| { e["by"] = json!("阿离"); e };
        for (id, e) in [("a", way("p", 1)), ("b", way("p", 2)), ("c", by(way("p", 9))), ("d", by(way("q", 3)))] { w.set(id, e).unwrap(); }
        w.set("b", { let mut e = way("p", 2); e["how"] = json!("door"); e }).unwrap();
        let g = w.given();
        assert_eq!((&g["p"]["how"], g["q"].get("how")), (&json!("door"), None), "how he comes to the place itself from the last spot");
        assert_eq!((&g["p"]["id"], &g["q"]["id"], g.len()), (&json!("b"), &json!("d"), 2));
    }

    #[test]
    fn what_comes_twice_is_there_once() {
        let r = id();
        let mut w = Ways::default();
        let from = |at: u64| Entries::from([(r.clone(), way("p", at)), ("online/1".into(), way("q", at))]);
        w.take(&from(1), "阿离").unwrap();
        assert!(w.ways.contains_key(&r) && w.ways.keys().all(|i| whole(i)));
        // Newer from the same one: it takes the place of the old one. From another one it cannot.
        let newer = Entries::from([(r.clone(), way("p", 5))]);
        w.take(&newer, "阿离").unwrap();
        w.take(&newer, "别人").unwrap();
        assert_eq!((w.ways[&r]["at"].as_u64(), w.ways.len()), (Some(5), 3));
        // His own that comes back is not changed.
        w.set("00112233445566aa", way("p", 7)).unwrap();
        w.take(&Entries::from([("00112233445566aa".into(), way("p", 0))]), "阿离").unwrap();
        assert_eq!((w.ways["00112233445566aa"]["at"].as_u64(), w.own().len()), (Some(7), 1));
    }
}
