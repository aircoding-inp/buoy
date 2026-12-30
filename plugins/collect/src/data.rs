//! What there is to collect, as `places@1` gives it, and how far it is from one spot to another. All lengths in metres.
use buoy::far;
use buoy::json::{self, Value, json, value::RawValue};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// A metre up or down costs as much as this many more on the way.
const CLIMB: f64 = 0.525;
/// Differences in height below this are not worth telling.
pub const LEVEL: f64 = 3.0;
/// What it costs to go to the next floor, or through an entrance.
const FLOOR: f64 = 23.4;
/// Into another world no way leads: it comes after all of this one.
const APART: f64 = 1e6;

/// `world`: what is on charts of another one lies nowhere near, whatever its x and y.
/// `group`: charts that are the floors of one place have the same one, `level` counts them from the top. `drawn`: there is a picture of it. `aerial`: its
/// file, if that shows the ground so well that a part of it stands in for a photo.
#[derive(Default)]
pub struct Chart { pub id: String, pub floor: String, pub area: Option<usize>, pub group: usize, pub level: i32, pub world: String, pub drawn: bool, pub aerial: String }
/// `again`: grows again once it is taken, so it can never be complete. `aside`: counts only while the player has it switched on.
/// `flees`: runs from whoever has come to it, so that nobody knows where it is then.
#[derive(Default)]
pub struct Kind { pub id: String, pub name: String, pub group: String, pub image: String, pub again: bool, pub aside: bool, pub flees: bool }
#[derive(Default)]
pub struct Area { pub id: String, pub name: String, pub within: String, pub shape: Vec<(f64, f64)> }
/// From a chart into the area of others; on which of its floors one comes out is not known.
#[derive(Default)]
pub struct Entrance { pub at: Spot, into: usize, pub photo: String, pub way: String, pub tip: String }
pub struct Place {
    pub id: String, pub kind: usize, pub area: usize, pub name: Rc<str>, pub at: Spot,
    /// The place in words, how to get there, how it is done here, how its like are done.
    pub words: String, pub way: String, pub tip: String, pub skill: String, /// A file with a word on it.
    pub told: String,
    pub code: Vec<String>, pub photo: String,
    /// How many things it is, and ids that single ones of them once had: all of those collected mean this one is.
    pub count: u32, pub of: Vec<String>,
    /// So far from there it may be; 0 if the spot is known.
    pub within: f64,
    /// The only entrance that is known to lead there.
    by: Option<usize>,
    /// What unlocks it, and what it unlocks.
    pub opened_by: Option<usize>, pub opens: Vec<usize>,
}

/// Some charts, of which there are never many.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Few([u16; 7]);
impl Default for Few { fn default() -> Few { Few([u16::MAX; 7]) } }
impl Few {
    /// Those beyond the seventh are left out.
    pub fn of(all: impl Iterator<Item = usize>) -> Few { let mut f = Few::default(); for (to, c) in f.0.iter_mut().zip(all) { *to = c as u16; } f }
    fn all(self) -> impl Iterator<Item = usize> { self.0.into_iter().take_while(|c| *c != u16::MAX).map(usize::from) }
}

/// `or`: other charts that look the same there, so that it may as well be on one of them.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Spot { pub x: f64, pub y: f64, pub z: Option<f64>, pub chart: usize, pub or: Few }

impl Spot {
    pub fn flat(&self, to: &Spot) -> f64 { far(self.x - to.x, self.y - to.y) }
    pub fn is_on(&self, chart: usize) -> bool { self.charts().any(|c| c == chart) }
    pub fn charts(self) -> impl Iterator<Item = usize> { std::iter::once(self.chart).chain(self.or.all().filter(move |c| *c != self.chart)) }
}

#[derive(Default)]
pub struct Data { /// How many metres a length is was only guessed.
    pub rough: bool, /// Where in the file of a place's `told` that stands, as a JSON pointer.
    pub told: String, pub charts: Vec<Chart>, pub kinds: Vec<Kind>, pub areas: Vec<Area>, pub skills: BTreeMap<String, String>, pub entrances: Vec<Entrance>, pub places: Vec<Place>, pub progress: Progress }

/// A file with the player's progress, as the map writes it that the places are from: `{"S7":true,"C3":false}`.
/// `head`: what else has to be in it. `same`: ids of that map that mean one of these places.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Progress { head: json::Map<String, Value>, same: BTreeMap<String, String> }

/// The places are looked at one by one: all at once some ten thousand take many times what is kept of them.
#[derive(serde::Deserialize)]
struct Parts<'a> { charts: Value, kinds: Value, areas: Value, #[serde(default)] rough: Value, #[serde(default)] skills: Value, #[serde(default)] entrances: Value, #[serde(default)] progress: Progress, #[serde(default)] told: String, #[serde(borrow)] places: Vec<&'a RawValue> }
#[derive(serde::Deserialize)]
struct Named { id: String }

fn text(v: &Value, key: &str) -> String { v[key].as_str().unwrap_or("").to_string() }
fn texts(v: &Value, key: &str) -> Vec<String> { list(v, key).iter().filter_map(|t| t.as_str().map(str::to_string)).collect() }
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map_or(&[], |l| l) }
/// What is around a spot, seen from above, with a ring where it is: 80 m wide. `map.js` in host/ui says the same.
fn around(map: &str, at: &Spot) -> String { format!("{map}#{:.1},{:.1},80,45,o", at.x - 40.0, at.y - 22.5) }
fn number(v: &Value, key: &str, of: &str) -> Result<f64, String> { v[key].as_f64().ok_or_else(|| format!("{of}: no `{key}`")) }

impl Data {
    /// For each area whether it is this one or lies within it.
    pub fn under(&self, area: usize) -> Vec<bool> {
        let mut own = vec![false; self.areas.len()];
        own[area] = true;
        loop {
            let more: Vec<usize> = (0..own.len()).filter(|&a| !own[a] && !self.areas[a].within.is_empty() && self.areas.iter().zip(&own).any(|(b, in_it)| *in_it && b.id == self.areas[a].within)).collect();
            if more.is_empty() { return own }
            for a in more { own[a] = true; }
        }
    }
    pub fn read(b: &[u8]) -> Result<Data, String> {
        let e = |e: json::Error| e.to_string();
        let Parts { rough, charts, kinds, areas, skills, entrances, progress, told, places: all } = json::from_slice(b).map_err(e)?;
        let v = &json!({ "rough": rough, "charts": charts, "kinds": kinds, "areas": areas, "skills": skills, "entrances": entrances });
        let mut d = Data { progress, told, ..Data::default() };
        let ids = |key: &str| -> HashMap<String, usize> { list(v, key).iter().enumerate().map(|(i, o)| (text(o, "id"), i)).collect() };
        let (charts, kinds, areas, entrances) = (ids("charts"), ids("kinds"), ids("areas"), ids("entrances"));
        let places = all.iter().enumerate().map(|(i, p)| Ok((json::from_str::<Named>(p.get()).map_err(e)?.id, i))).collect::<Result<HashMap<_, _>, String>>()?;
        let find = |all: &HashMap<String, usize>, o: &Value, key: &str| all.get(o[key].as_str().unwrap_or("")).copied().ok_or_else(|| format!("{}: `{key}` {} is not on the list", o["id"], o[key]));
        d.rough = v["rough"] == true;
        for (i, c) in list(v, "charts").iter().enumerate() {
            let area = if c["area"].is_string() { Some(find(&areas, c, "area")?) } else { None };
            let group = d.charts.iter().position(|o| area.is_some() && o.area == area).unwrap_or(i);
            let level = d.charts.iter().filter(|o| o.group == group).count() as i32;
            d.charts.push(Chart { id: text(c, "id"), floor: text(c, "floor"), area, group, level, world: text(c, "world"), drawn: c["picture"].is_string(), aerial: if c["aerial"] == true { text(c, "picture") } else { String::new() } });
        }
        d.kinds = list(v, "kinds").iter().map(|k| Kind { id: text(k, "id"), name: text(k, "name"), group: text(k, "group"), image: text(k, "image"), again: k["again"] == true, aside: k["aside"] == true, flees: k["flees"] == true }).collect();
        d.areas = list(v, "areas").iter().map(|a| Area { id: text(a, "id"), name: text(a, "name"), within: text(a, "in"), shape: list(a, "shape").iter().filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect() }).collect();
        d.skills = v["skills"].as_object().into_iter().flatten().filter_map(|(k, t)| Some((k.clone(), t.as_str()?.to_string()))).collect();
        let spot = |o: &Value| -> Result<Spot, String> {
            let of = text(o, "id");
            let or = texts(o, "or").iter().map(|c| charts.get(c).copied().ok_or_else(|| format!("{of}: `or` {c} is not on the list"))).collect::<Result<Vec<_>, _>>()?;
            let or = Few::of(or.into_iter());
            Ok(Spot { x: number(o, "x", &of)?, y: number(o, "y", &of)?, z: o["z"].as_f64(), chart: find(&charts, o, "chart")?, or })
        };
        for e in list(v, "entrances") {
            let into = find(&areas, e, "to")?;
            let into = d.charts.iter().find(|c| c.area == Some(into)).ok_or_else(|| format!("{}: no chart is of the area {}", e["id"], e["to"]))?.group;
            d.entrances.push(Entrance { at: spot(e)?, into, photo: text(e, "photo"), way: text(e, "way"), tip: text(e, "tip") });
        }
        // As they grow, a list this long would be there twice; and most are called what their kind is.
        d.places = Vec::with_capacity(all.len());
        let names: Vec<Rc<str>> = d.kinds.iter().map(|k| k.name.as_str().into()).collect();
        for p in all {
            let p = &json::from_str::<Value>(p.get()).map_err(e)?;
            let kind = find(&kinds, p, "kind")?;
            let name = p["name"].as_str().map_or(names[kind].clone(), Rc::from);
            let opens = texts(p, "opens").iter().map(|o| places.get(o).copied().ok_or_else(|| format!("{}: `opens` {o} is not on the list", p["id"]))).collect::<Result<_, _>>()?;
            let by = if p["by"].is_string() { Some(find(&entrances, p, "by")?) } else { None };
            let at = spot(p)?;
            let photo = match (text(p, "photo"), &d.charts[at.chart].aerial) { (none, map) if none.is_empty() && !map.is_empty() => around(map, &at), (photo, _) => photo };
            d.places.push(Place {
                id: text(p, "id"), kind, area: find(&areas, p, "area")?, name, at, words: text(p, "at"), way: text(p, "way"), tip: text(p, "tip"), skill: text(p, "skill"), told: text(p, "told"),
                code: texts(p, "code"), photo, count: p["count"].as_u64().unwrap_or(1).max(1) as u32, of: texts(p, "of"), within: p["within"].as_f64().unwrap_or(0.0).max(0.0), by, opened_by: None, opens,
            });
        }
        if places.len() != d.places.len() { return Err("two places have the same id".into()); }
        for i in 0..d.places.len() { for o in d.places[i].opens.clone() { d.places[o].opened_by = Some(i); } }
        Ok(d)
    }

    /// Those that a file says are collected. The route program that came before this one wrote them as `collectedIds`. Of ids that are
    /// not on the map there may be some: it changes with the game. A file with mostly such is of another game.
    pub fn collected(&self, file: &Value) -> Result<Vec<String>, String> {
        let p = &self.progress;
        let (all, got) = if let Some(l) = file["collectedIds"].as_array() { let l: Vec<&str> = l.iter().filter_map(Value::as_str).collect(); (l.clone(), l) } else {
            if let Some((k, v)) = p.head.iter().find(|(k, v)| file.get(k) != Some(v)) { return Err(format!("`{k}` is not {v}")); }
            let marks = || file.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.as_str(), v.as_bool()?)));
            (marks().map(|m| m.0).collect(), marks().filter(|m| m.1).map(|m| m.0).collect())
        };
        let known: HashSet<&str> = self.places.iter().map(|p| p.id.as_str()).chain(p.same.keys().map(String::as_str)).chain(self.places.iter().flat_map(|p| p.of.iter().map(String::as_str))).collect();
        let on_map = all.iter().filter(|i| known.contains(*i)).count();
        if all.is_empty() || !known.is_empty() && on_map * 2 < all.len() { return Err(format!("{on_map} of its {} ids are on the map", all.len())); }
        Ok(got.into_iter().map(|i| p.same.get(i).map_or(i, String::as_str).to_string()).collect())
    }
    /// The file for these.
    pub fn file(&self, got: &[String]) -> Value {
        let p = &self.progress;
        let there: HashSet<&str> = got.iter().map(String::as_str).collect();
        let same = p.same.iter().filter(|s| there.contains(s.1.as_str())).map(|s| s.0);
        p.head.clone().into_iter().chain(got.iter().chain(same).chain(self.places.iter().filter(|p| !p.of.is_empty() && there.contains(p.id.as_str())).flat_map(|p| &p.of)).map(|i| (i.clone(), true.into()))).collect::<json::Map<_, _>>().into()
    }

    /// Records that name what is one place now by the ids of its parts, or by an id it no longer has: those that are complete are changed.
    pub fn renew(&self, got: &mut Vec<String>) -> bool {
        let had: HashSet<String> = got.iter().cloned().collect();
        let places: HashSet<&str> = self.places.iter().map(|p| p.id.as_str()).collect();
        let mut now: HashMap<&str, &str> = self.progress.same.iter().filter(|(old, _)| !places.contains(old.as_str())).map(|(old, new)| (old.as_str(), new.as_str())).collect();
        now.extend(self.places.iter().filter(|p| !p.of.is_empty() && p.of.iter().all(|o| had.contains(o))).flat_map(|p| p.of.iter().map(|o| (o.as_str(), p.id.as_str()))));
        if !got.iter().any(|g| now.contains_key(g.as_str())) { return false }
        let mut there = HashSet::new();
        *got = std::mem::take(got).into_iter().map(|g| now.get(g.as_str()).map_or(g.clone(), |n| n.to_string())).filter(|g| there.insert(g.clone())).collect();
        true
    }

    pub fn chart(&self, id: &str) -> Option<usize> { self.charts.iter().position(|c| c.id == id) }
    pub fn group(&self, s: &Spot) -> usize { self.charts[s.chart].group }

    /// How many floors further down the other spot is; none if one has to pass an entrance to get there.
    pub fn floors(&self, from: &Spot, to: &Spot) -> Option<i32> {
        if self.group(from) != self.group(to) { return None; }
        from.charts().flat_map(|a| to.charts().map(move |b| self.charts[b].level - self.charts[a].level)).min_by_key(|down| down.abs())
    }
    pub fn beside(&self, from: &Spot, to: &Spot) -> bool { self.floors(from, to) == Some(0) }
    /// The way as the bird flies, on the same floor; else endless.
    /// What is above or below him, if that is known, is so much further away; a little more or less high is nothing.
    pub fn away(&self, from: &Spot, to: &Spot) -> f64 {
        let high = from.z.zip(to.z).map_or(0.0, |(a, b)| ((a - b).abs() - LEVEL).max(0.0));
        if self.beside(from, to) { from.flat(to).hypot(high) } else { f64::INFINITY }
    }

    /// The entrance to pass next, if there is one between them.
    pub fn gate(&self, from: &Spot, to: &Spot, by: Option<usize>) -> Option<usize> {
        let (a, b) = (self.group(from), self.group(to));
        if a == b { return None; }
        let outside = |e: &Entrance| self.group(&e.at);
        if let Some(e) = by.filter(|e| outside(&self.entrances[*e]) == a) { return Some(e); }
        let best = |fits: &dyn Fn(&Entrance) -> bool| {
            let via = |i: usize| from.flat(&self.entrances[i].at) + self.entrances[i].at.flat(to);
            (0..self.entrances.len()).filter(|i| fits(&self.entrances[*i])).min_by(|i, j| via(*i).total_cmp(&via(*j)))
        };
        best(&|e| e.into == b && outside(e) == a).or_else(|| best(&|e| e.into == a))
    }
    /// The same for a place that may be known to be reached by one entrance only.
    pub fn gate_to(&self, from: &Spot, place: usize) -> Option<usize> { self.gate(from, &self.places[place].at, self.places[place].by) }
    /// Where he stands after that entrance: outside, or inside as far as `to` allows to tell.
    pub fn behind(&self, gate: usize, from: &Spot, to: &Spot) -> Spot {
        let e = &self.entrances[gate];
        if self.group(from) == e.into { e.at } else { Spot { chart: to.chart, or: to.or, ..e.at } }
    }
    pub fn apart(&self, a: &Spot, b: &Spot) -> bool { self.charts[a.chart].world != self.charts[b.chart].world }
    pub fn walk(&self, from: &Spot, to: &Spot, by: Option<usize>) -> f64 {
        if self.apart(from, to) { return APART; }
        let leg = |a: &Spot, b: &Spot| a.flat(b) + a.z.zip(b.z).map_or(0.0, |(a, b)| (a - b).abs() * CLIMB);
        match self.gate(from, to, by) {
            Some(g) => leg(from, &self.entrances[g].at) + FLOOR + self.walk(&self.behind(g, from, to), to, by),
            None => leg(from, to) + self.floors(from, to).map_or(FLOOR, |f| f.unsigned_abs() as f64 * FLOOR),
        }
    }
    pub fn walk_to(&self, from: &Spot, place: usize) -> f64 { self.walk(from, &self.places[place].at, self.places[place].by) }

    /// Whether anything says where an area ends.
    pub fn has_shapes(&self) -> bool { self.areas.iter().any(|a| !a.shape.is_empty()) }
    pub fn area_at(&self, s: &Spot) -> Option<usize> { self.charts[s.chart].area.or_else(|| self.areas.iter().position(|a| inside(&a.shape, s.x, s.y))) }
}

fn inside(shape: &[(f64, f64)], x: f64, y: f64) -> bool {
    (0..shape.len()).filter(|&i| {
        let (a, b) = (shape[i], shape[(i + shape.len() - 1) % shape.len()]);
        (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0
    }).count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What authors read has to be what is read here.
    #[test]
    fn the_example_in_names_md() {
        let text = include_str!("../../../interface/names.md");
        let example = text.split("```json").find(|t| t.contains("\"entrances\"")).and_then(|t| t.split("```").next()).unwrap();
        let mut v: Value = json::from_str(example).unwrap();
        let d = Data::read(v.to_string().as_bytes()).unwrap();
        let p = &d.places[0];
        assert_eq!((p.by, p.at.z, p.code.len(), &p.opens[..], d.places[1].opened_by, d.kinds[1].again), (Some(0), Some(12.0), 1, &[1][..], Some(0), true));
        assert!(["tower-b1", "tower-b2"].iter().all(|c| p.at.is_on(d.chart(c).unwrap())));
        v["places"][0]["kind"] = "hat".into();
        assert!(Data::read(v.to_string().as_bytes()).err().unwrap().contains("hat"));
        assert!(Data::read(b"{\"data\":[]}").err().unwrap().contains("charts"), "another file is not taken for an empty one");
    }

    /// A pile that takes the place of its parts, and a place whose id has changed.
    #[test]
    fn a_record_follows_places_that_are_named_anew() {
        let d = Data::read(br#"{"charts":[{"id":"c"}],"kinds":[{"id":"k","name":"K"}],"areas":[{"id":"a","name":"A"},{"id":"b","name":"B","in":"a"},{"id":"o","name":"O"}],"progress":{"same":{"old":"new"}},
            "places":[{"id":"p","kind":"k","area":"b","chart":"c","x":0,"y":0,"count":2,"of":["p1","p2"]},{"id":"new","kind":"k","area":"a","chart":"c","x":1,"y":0}]}"#).unwrap();
        let of = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let mut got = of(&["p1", "x"]);
        assert!(!d.renew(&mut got), "one of two does not make the pile collected");
        let mut got = of(&["p2", "x", "old", "p1"]);
        assert!(d.renew(&mut got));
        assert_eq!(got, of(&["p", "x", "new"]));
        assert!(!d.renew(&mut got));
        let file = d.file(&got);
        assert!(["p", "p1", "p2", "old", "new"].iter().all(|i| file[*i] == true), "{file}");
        assert_eq!((d.under(0), d.places[0].count), (vec![true, true, false], 2));
    }
}
