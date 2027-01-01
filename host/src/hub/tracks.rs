//! The player's private walk, drained by the host's writing thread.

use super::Hub;
use crate::journal::Journal;
use crate::maps::SAME;
use crate::me;
use crate::commons::mark;
use crate::track::{Head, Track};
use crate::words;
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;

const WRITE_MS: u64 = 5000;

/// `own`: only on a map of his; then `kind` is one that the game's map has too, or nothing.
struct Place { kind: String, place: Value, own: bool }
/// Metres: who marks a place of his own as collected from further away has not taken it now, so where he stands says nothing of it.
const THERE: f64 = 15.0;

impl Place { fn away(&self, x: f64, y: f64) -> f64 { self.place["x"].as_f64().zip(self.place["y"].as_f64()).map_or(f64::INFINITY, |p| (p.0 - x).hypot(p.1 - y)) } }

#[derive(Default)]
pub(super) struct Tracks {
    one: Option<Track>,
    path: Option<PathBuf>,
    retired: VecDeque<(PathBuf, Track)>,
    last: u64,
    seen: BTreeSet<String>,
    /// Which `found` of `taken@1` have been seen to, and the places that they are.
    found: BTreeSet<String>,
    finds: BTreeSet<String>,
    /// The last pick-up of `got@1` that is in the track.
    got: u64,
    observed: Option<u64>,
    begun: u64,
    /// The version of the map in use, which may be one of his own, and that of the game's.
    map: String,
    game: String,
    to: Option<String>,
    led: Option<(String, bool)>,
    /// While he shares what he walks: of what the marks are made.
    share: Option<String>,
    places: HashMap<String, HashMap<String, Place>>,
    /// Of the file that these are from.
    sum: String,
    journal: Option<Journal>,
    tidied: bool,
    failed: bool,
}

impl Hub {
    pub(super) fn begin_track(&mut self, journal: &Journal) {
        if !journal.on() { return; }
        self.tracks.journal = Some(journal.clone());
        self.start_track();
        if let Some(path) = self.tracks.path.clone() { journal.track(path); }
    }

    fn game(&self) -> &str { self.options.game.as_deref().unwrap_or("game") }

    fn start_track(&mut self) {
        if self.tracks.one.is_some() { return; }
        self.tracks.begun = self.now;
        self.new_track(String::new());
    }

    fn head(&self) -> Head {
        let giver = self.giver("position@1");
        let plugin = giver.and_then(|id| self.slots.get(id)).map_or("", |s| s.manifest.version.as_str());
        Head { game: self.game().into(), plugin: plugin.into(), guest: giver.is_none() || !self.options.ours, map: self.tracks.game.clone(), by: env!("CARGO_PKG_VERSION") }
    }

    fn new_track(&mut self, map: String) {
        let id = me::id();
        let path = self.options.state.join("me/tracks").join(format!("{id}.jsonl"));
        let head = self.head();
        self.tracks.map = map;
        self.tracks.path = Some(path.clone());
        let mark = self.tracks.share.as_ref().map(|s| mark(s, &id));
        self.tracks.one = Some(Track::new(id, &head, self.tracks.begun));
        if let Some(t) = &mut self.tracks.one {
            t.share(self.now, mark);
            t.to(self.now, self.tracks.to.as_deref());
            let led = self.tracks.led.as_ref();
            t.led(self.now, led.map(|l| l.0.as_str()), led.is_some_and(|l| l.1));
        }
        if let Some(journal) = &self.tracks.journal { journal.track(path); }
    }

    /// From now on he gives examples of the times in which he is lost, or does not.
    pub fn improves(&mut self, on: bool) { self.gaps.turn(on); }
    /// The place is perhaps wrong, or was.
    pub(super) fn doubted(&mut self, why: &'static str) { let e = self.gaps.doubted(why); self.gap(e); }
    /// None: nobody knows where he is.
    pub(super) fn gap_at(&mut self, v: Option<&Value>, carried: bool) {
        if !self.gaps.is_on() { return }
        let place = v.and_then(|v| Some(crate::lost::Place { chart: v["chart"].as_str()?.into(), x: v["x"].as_f64()?, y: v["y"].as_f64()?, metres: 0.0 }));
        let e = self.gaps.place(self.now, place, carried);
        self.gap(e);
    }
    /// One is whole. What only he has, be it a plugin or a map, would tell that two are of one player.
    pub(super) fn gap(&mut self, e: Option<crate::lost::Example>) {
        let (Some(e), h) = (e, self.head()) else { return };
        if h.guest || h.plugin.is_empty() || !crate::track::common(&h.map) { return }
        let head = serde_json::json!({ "game": h.game, "plugin": h.plugin, "map": h.map, "by": h.by, "size": [self.size.0, self.size.1], "phone": self.options.phone });
        self.gaps.write(e, head, self.options.state.join(crate::lost::FOLDER));
    }

    /// From now on he shares what he walks, or does not. What was walked before stays as it is.
    pub fn shares(&mut self, turn: Option<String>) {
        if self.tracks.share == turn { return; }
        self.tracks.share = turn;
        let now = self.now;
        if let Some(t) = &mut self.tracks.one { let m = self.tracks.share.as_ref().map(|s| mark(s, t.id())); t.share(now, m); }
    }

    fn map_version(&mut self, version: &str) {
        self.start_track();
        if self.tracks.map == version { return; }
        self.tracks.map = version.into();
        if self.tracks.one.as_ref().is_some_and(Track::is_open) {
            if let Some(old) = self.tracks.one.take() {
                if let Some(path) = self.tracks.path.take() { self.tracks.retired.push_back((path, old)); }
            }
            self.new_track(version.into());
        } else {
            let head = self.head();
            if let Some(t) = &mut self.tracks.one { t.head(&head); }
        }
    }

    pub(super) fn track_position(&mut self, v: &Value) {
        let Some(chart) = v["chart"].as_str() else { return };
        self.start_track();
        self.tracks.observed.get_or_insert(self.now.saturating_sub(v["ago"].as_u64().unwrap_or(0)));
        let grid = self.maps.grid(chart);
        let head = self.head();
        if let Some(t) = &mut self.tracks.one { t.head(&head); t.at(self.now, v, grid); }
    }

    pub(super) fn track_gone(&mut self) { if let Some(t) = &mut self.tracks.one { t.gone(self.now); } }
    pub(super) fn places_sum(&self) -> &str { &self.tracks.sum }

    /// None: nobody sees any more what he does.
    pub(super) fn track_doing(&mut self, v: Option<&Value>) {
        self.start_track();
        let what = v.and_then(|v| v["what"].as_str()).map_or("", |w| if words::DOINGS.contains(&w) { w } else { "move" });
        if let Some(t) = &mut self.tracks.one { t.act(what); }
    }

    /// All that came since the last time, the oldest first: two of one kind at one spot are two. None: who gives it is gone, and counts
    /// from 1 when it comes back.
    pub(super) fn track_got(&mut self, v: Option<&Value>) {
        let last = v.and_then(|v| v["last"].as_array()).map(Vec::as_slice).unwrap_or_default();
        let newest = last.iter().filter_map(|g| g["n"].as_u64()).max().unwrap_or(0);
        if newest < self.tracks.got { self.tracks.got = 0; }
        let before = self.tracks.got;
        for got in last.iter().rev().filter(|g| g["n"].as_u64().is_some_and(|n| n > before)) {
            let mut end = json!({ "ago": got["ago"], "sure": got["sure"], "count": got["count"], "kind": got["kind"], "stood": got["stood"] });
            if let Some(id) = got["id"].as_str() { self.know_place(&mut end, id); }
            if let Some(t) = &mut self.tracks.one { t.took(self.now, &end); }
        }
        self.tracks.got = newest;
    }

    pub(super) fn track_led(&mut self, payload: Option<&str>) {
        let v = payload.and_then(|p| serde_json::from_str::<Value>(p).ok()).unwrap_or_default();
        let to = v["to"].as_str();
        let own = v["way"].as_str().is_some_and(|w| !self.maps.by_others(to.unwrap_or_default(), w));
        let led = to.map(|_| (v["way"].as_str().unwrap_or("straight"), own));
        self.start_track();
        self.tracks.to = to.map(str::to_owned);
        self.tracks.led = led.map(|l| (l.0.to_owned(), l.1));
        if let Some(t) = &mut self.tracks.one { t.to(self.now, to); t.led(self.now, led.map(|l| l.0), own); }
    }

    /// The laid file is already being made for the plugin, so index it once here.
    pub(super) fn track_places(&mut self, payload: Option<&str>, by: &str) {
        let Some(payload) = payload.and_then(|p| serde_json::from_str::<Value>(p).ok()) else { return };
        let Some(version) = payload["version"].as_str() else { return };
        let game = self.ground.as_ref().and_then(|g| serde_json::from_str::<Value>(&g.1).ok()).and_then(|v| Some(v["version"].as_str()?.to_string())).unwrap_or_default();
        self.tracks.game = game.clone();
        // With a place more on a map of his own the track goes on: it names the game's map alone.
        self.map_version(if game.is_empty() { version } else { &game });
        if self.tracks.places.contains_key(version) { return; }
        // On the game's own map everything is everybody's.
        if game != version { self.know_game(); }
        let mut all = HashMap::new();
        self.tracks.sum.clear();
        let data = payload["file"].as_str().and_then(|file| self.file(by, file).ok()).and_then(|where_| where_.read().ok());
        if let Some(b) = &data { self.tracks.sum = format!("{:016x}", crate::store::sum(b)); }
        if let Some(data) = data.and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            if let Some(list) = data["places"].as_array() {
                for p in list {
                    let Some(id) = p["id"].as_str() else { continue };
                    let mut place = Map::new();
                    for key in ["chart", "grid", "x", "y", "z"] { if let Some(value) = p.get(key).filter(|v| !v.is_null()) { place.insert(key.into(), value.clone()); } }
                    if place.get("chart").is_some() && place.get("grid").is_none() {
                        if let Some(chart) = place["chart"].as_str() { place.insert("grid".into(), self.maps.grid(chart).into()); }
                    }
                    let own = game != version && !self.maps.game_has(id) && !self.maps.others_have(id);
                    let kind = p["kind"].as_str().filter(|k| !own || self.maps.game_has_kind(k)).unwrap_or_default();
                    all.insert(id.into(), Place { kind: kind.into(), place: Value::Object(place), own });
                }
            }
        }
        self.tracks.places = HashMap::from([(version.into(), all)]);
    }

    pub(super) fn track_collected(&mut self, v: &Value) {
        let Some(observed) = self.tracks.observed else { return };
        let all: Vec<(String, u64)> = v["last"].as_array().into_iter().flatten().filter_map(|e| Some((e["id"].as_str()?.to_string(), e["at"].as_u64()?))).collect();
        let current: BTreeSet<String> = all.iter().map(|e| e.0.clone()).collect();
        // Who sees every pick-up himself has told of these already.
        let told = self.giver("got@1").is_some();
        for (id, at) in all.into_iter().rev().filter(|e| !told || self.tracks.finds.contains(&e.0)).collect::<Vec<_>>() {
            if at < self.tracks.begun || at < observed || self.tracks.seen.contains(&id) { continue; }
            let mut end = json!({ "ago": self.now.saturating_sub(at) });
            self.know_place(&mut end, &id);
            if let Some(t) = &mut self.tracks.one { t.took(self.now, &end); }
        }
        self.tracks.seen = current;
    }

    /// The place of this kind that lies there on the map in use, and whether the map knows the kind.
    pub(super) fn like(&self, kind: &str, chart: &str, x: f64, y: f64, within: f64) -> (Option<String>, bool) {
        let Some(all) = self.tracks.places.values().next() else { return (None, false) };
        let of = || all.iter().filter(|p| p.1.kind == kind);
        let near = of().filter(|p| p.1.place["chart"] == *chart).map(|p| (p.1.away(x, y), p.0)).filter(|p| p.0 <= SAME + within);
        (near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1.clone()), of().next().is_some())
    }
    /// Whether this `found` was not seen to yet.
    pub(super) fn new_find(&mut self, f: &Value) -> bool { self.tracks.found.insert(f.to_string()) }
    pub(super) fn is_find(&mut self, id: &str) { self.tracks.finds.insert(id.into()); }

    fn track_place(&self, id: &str) -> Option<&Place> { self.tracks.places.values().next()?.get(id) }
    /// What it is and where it lies on the map in use.
    fn know_place(&self, end: &mut Value, id: &str) {
        end["id"] = id.into();
        // One that is on no map is as good as his own: nobody else is led there.
        let Some(p) = self.track_place(id) else { end["own"] = true.into(); return };
        let there = self.player.as_ref().is_some_and(|(chart, x, y)| p.place["chart"] == **chart && p.away(*x, *y) <= THERE);
        if !p.kind.is_empty() && (!p.own || there) { end["kind"] = p.kind.as_str().into(); }
        if p.place.as_object().is_some_and(|p| !p.is_empty()) { end["place"] = p.place.clone(); }
        if p.own { end["own"] = true.into(); }
    }

    pub(crate) fn track_later(&mut self, id: &str) { self.put_off(id); let own = self.track_place(id).is_none_or(|p| p.own); if let Some(t) = &mut self.tracks.one { t.later(self.now, id, own); } }

    pub(crate) fn track_tidy(&mut self) -> Option<(PathBuf, String)> {
        if self.tracks.tidied { return None; }
        self.tracks.tidied = true;
        let path = self.tracks.path.clone()?;
        Some((path.parent()?.to_path_buf(), path.file_name()?.to_str()?.into()))
    }

    pub(crate) fn track_due(&mut self, all: bool) -> Option<(PathBuf, String)> {
        if !all && self.now < self.tracks.last + WRITE_MS { return None; }
        loop {
            if let Some((path, track)) = self.tracks.retired.front_mut() {
                if let Some(text) = track.due() { self.tracks.last = self.now; return Some((path.clone(), text)); }
                self.tracks.retired.pop_front();
                continue;
            }
            let text = self.tracks.one.as_mut()?.due()?;
            self.tracks.last = self.now;
            return Some((self.tracks.path.clone()?, text));
        }
    }

    pub(crate) fn track_again(&mut self, path: &PathBuf, text: String) {
        if self.tracks.path.as_ref() == Some(path) { if let Some(t) = &mut self.tracks.one { t.retry(text); } return; }
        if let Some((_, t)) = self.tracks.retired.iter_mut().find(|(p, _)| p == path) { t.retry(text); }
    }

    pub(crate) fn track_failure(&mut self) -> bool { !std::mem::replace(&mut self.tracks.failed, true) }
}
