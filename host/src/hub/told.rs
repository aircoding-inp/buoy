//! What the plugin that leads is told, written down beside the log line by line, so that `buoy-dev replay` can lead the same way again.
//! Each line begins with the time in Unix milliseconds and a word; replay.rs reads them.

use super::Hub;
use crate::{journal, machine};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Where the player is stands in his track. Where he looks on the opened map, and what ground he has seen, leads him nowhere, and both change
/// all the time.
const ASIDE: [&str; 3] = ["position@1", "map@1", "known@1"];
/// Under these names stands what somebody has written.
const WRITTEN: [&str; 4] = ["name", "words", "text", "tip"];
/// A larger value of the plugin's store is not what the player has chosen.
const STORED: usize = 16 << 10;

/// Which plugin it is, and of each fact what was written down last.
#[derive(Default)]
pub(super) struct Told { who: String, facts: BTreeMap<String, Value> }

/// Without the player's words: ids are as everywhere in the log, and of a text only that there was one.
fn shut(v: Value) -> Value {
    fn hidden(v: Value) -> Value {
        match v {
            Value::Array(l) => l.into_iter().map(hidden).collect(),
            Value::Object(o) => o.into_iter().map(|(k, v)| { let v = match v { Value::String(_) if WRITTEN.contains(&k.as_str()) => journal::HIDDEN.into(), v => hidden(v) }; (k, v) }).collect(),
            v => v,
        }
    }
    hidden(journal::owned(v))
}
fn words(v: &Value) -> Option<Vec<&str>> { v.as_array()?.iter().map(Value::as_str).collect() }
/// Only what is new: of a list of words those that came and went. A fact may name hundreds of places and change with each.
fn change(old: &Value, new: &Value) -> Value {
    let (Some(o), Some(n)) = (old.as_object(), new.as_object()) else { return json!({ "all": new }) };
    let mut out = Map::new();
    for k in o.keys().filter(|k| !n.contains_key(*k)) { out.insert(k.clone(), json!({ "all": null })); }
    for (k, v) in n.iter().filter(|(k, v)| o.get(*k) != Some(v)) {
        out.insert(k.clone(), match (o.get(k).and_then(words), words(v)) {
            (Some(o), Some(n)) => json!({ "more": n.iter().filter(|w| !o.contains(w)).collect::<Vec<_>>(), "less": o.iter().filter(|w| !n.contains(w)).collect::<Vec<_>>() }),
            _ => json!({ "all": v }),
        });
    }
    json!({ "of": out })
}
/// The fact as it was after such a change.
pub fn changed(old: &Value, change: &Value) -> Value {
    let Some(of) = change["of"].as_object() else { return change["all"].clone() };
    let mut new = old.as_object().cloned().unwrap_or_default();
    for (k, c) in of {
        if let Some(v) = c.get("all") { if v.is_null() { new.remove(k); } else { new.insert(k.clone(), v.clone()); } continue; }
        let less = words(&c["less"]).unwrap_or_default();
        let kept = new.get(k).and_then(words).unwrap_or_default().into_iter().filter(|w| !less.contains(w)).chain(words(&c["more"]).unwrap_or_default());
        let kept: Value = kept.collect();
        new.insert(k.clone(), kept);
    }
    new.into()
}

impl Hub {
    /// Something that this plugin has just been told, if it is the one that leads.
    pub(super) fn told(&self, plugin: &str, word: &str, what: impl FnOnce() -> Value) {
        if !self.told.who.is_empty() && self.told.who == plugin { self.journal.told(|| json!([self.now, word, what()]).to_string()); }
    }
    pub(super) fn told_all(&self, word: &str, what: impl FnOnce() -> Value) { self.told(&self.told.who, word, what); }

    pub(super) fn told_page(&self, plugin: &str, id: &str, v: Value) { self.told(plugin, "page", || json!([id, shut(v)])); }

    /// It starts, or the log does: all that it knows at this moment.
    pub(super) fn told_start(&mut self, id: &str) {
        if !self.logs() || self.giver("led@1") != Some(id) { return }
        let Some(s) = self.slots.get(id) else { return };
        let store: Map<String, Value> = s.store.iter().filter(|v| v.1.len() <= STORED).filter_map(|(k, v)| Some((k.clone(), shut(serde_json::from_slice(v).ok()?)))).collect();
        let settings: Map<String, Value> = s.settings.iter().filter(|(k, _)| s.manifest.setting.iter().any(|d| d.id == **k && !d.written())).map(|(k, v)| (k.clone(), v.clone().into())).collect();
        let facts: BTreeMap<String, Value> = s.manifest.reads().filter(|n| !ASIDE.contains(&n.as_str())).filter_map(|n| Some((n.clone(), self.told_of(n)?))).collect();
        let all = json!({ "plugin": id, "version": s.manifest.version, "game": self.options.state.file_name().map(|n| n.to_string_lossy()), "ahead": machine::ahead_of_utc_ms(), "state": self.game.word(),
            "open": self.open, "settings": settings, "store": store, "record": self.told_records(), "facts": facts });
        self.told.who = id.into();
        self.told.facts = facts;
        self.told(id, "begin", || all);
    }
    /// Another record holds: another account plays, or he has brought one in a file.
    pub fn told_record(&self) { self.told_all("record", || self.told_records()); }
    /// By what became of them, each place with the second in which it did.
    fn told_records(&self) -> Value {
        let mut all: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
        for (id, steps) in self.records.all()["places"].as_object().into_iter().flatten() {
            let Some(l) = steps.as_array().and_then(|s| s.last()) else { continue };
            all.entry(l[0].as_str().unwrap_or_default().into()).or_default().push((journal::own(id), l[1].as_u64().unwrap_or(0) / 1000));
        }
        json!(all)
    }
    fn told_of(&self, name: &str) -> Option<Value> {
        let f = self.facts.get(name)?;
        let mut v = shut(serde_json::from_str(&f.payload).ok()?);
        // Whoever leads again by the places of another day has to know it.
        if name == "places@1" && let Some(o) = v.as_object_mut() { o.insert("by".into(), f.by.clone().into()); o.insert("sum".into(), self.places_sum().into()); }
        Some(v)
    }
    pub(super) fn told_fact(&mut self, name: &str) {
        if !self.logs() || ASIDE.contains(&name) || !self.slots.get(&self.told.who).is_some_and(|s| s.manifest.reads().any(|r| r == name)) { return }
        let new = self.told_of(name).unwrap_or_default();
        let old = self.told.facts.get(name).unwrap_or(&Value::Null);
        if *old == new { return }
        let line = json!([name, change(old, &new)]);
        self.told_all("fact", || line);
        self.told.facts.insert(name.into(), new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_leads_to_what_there_is_now() {
        let all = [Value::Null, json!({ "left": ["a", "b"], "taken": [] }), json!({ "left": ["b"], "taken": ["a"], "above": ["b"] }), json!({ "left": ["b"], "taken": ["a", "c"] }), json!({ "counts": [{ "got": 1 }] }), Value::Null];
        for two in all.windows(2) { assert_eq!(changed(&two[0], &change(&two[0], &two[1])), two[1]); }
        assert_eq!(change(&all[2], &all[3])["of"]["taken"], json!({ "more": ["c"], "less": [] }), "the rest is not said again");
    }
}
