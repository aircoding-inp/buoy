//! Maps of the player's own: each says in what it differs from the one that the game's plugin brings.
//!
//! A map is a file of entries, and an entry is the whole of what is own about one thing: a place, a kind, an area, a picture of the ground.
//! A mark that he puts down is a place like any other, of a kind that the host itself has (signs.rs): it is there to be read, and nobody
//! collects it, counts it or is led to it. What he puts on one map is on no other.
//! What he changes on the game's own map lies in `changes.json`, his routes and ways, which belong to the game whatever map is in use, in
//! `routes.json` and `ways.json`, and each map of his own in a folder of `sets`; all of them as me.rs keeps files. For a place that the game's map has too it holds only the fields that are other, or `false` if the place is not wanted.
//! So a place that nobody touched follows the game's map when that changes, and to take a step back is to set the entry that was there.
//! From both together `lay` makes one file as `places@1` has it: plugins see no difference, and ids stay, so what is collected stays so
//! on every map. Why it is the host that keeps them is in docs/interface-notes.md, "Maps of the player's own".

use crate::files;
use crate::journal;
use crate::me::{Form, Healed, Kept, Me, id};
use crate::walk::Walk;
use crate::signs;
use crate::ways::{self, Ways};
use serde::{Deserialize, Serialize};
use serde_json::{Map as Object, Value, json, value::RawValue};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Before the name of a file of these maps, as plugins and the page ask for it.
const MY: &str = "my/";
/// What a file of ours says of itself.
const FORM: &str = "map@1";
/// And of one with a single route.
const ROUTE: &str = "route@1";
/// Our map: the places of the game's map without a word or a picture of its author, and on it what all players put there together. What others do is
/// on this one and on no other. It is always there, and in the list like one of his own.
pub const OURS: &str = "ours";
const OURS_NAME: &str = "共创地图";
/// What of the game's map is on it: where everything is, and nothing that somebody has written or taken a picture of.
const BARE: [&str; 11] = ["charts", "kinds", "areas", "names", "rough", "links", "lamps", "entrances", "map", "progress", "places"];
const BARE_PLACE: [&str; 16] = ["id", "kind", "area", "chart", "floor", "lies", "or", "x", "y", "z", "name", "count", "within", "of", "opens", "by"];
const BARE_LAMP: [&str; 9] = ["id", "chart", "or", "x", "y", "z", "sign", "to", "grid"];
/// The name of the game's own map with what he has changed on it, in the names of files.
const OWN: &str = "own";
const CHANGES: &str = "changes.json";
const ROUTES: &str = "routes.json";
const WAYS: &str = "ways.json";
const TRAIL: &str = "trail.json";
/// So many of his last runs are looked through for one on which he took something.
const RUNS: usize = 8;
/// Metres: two of one kind so near to each other are the same one. Within one map half of all lie further than 5 m from the next of their
/// kind, but of what grows in fields only a tenth, so it is also no more than half of what is between that one and the next.
pub const SAME: f64 = 8.0;
/// So many places, and other entries of one part, a map may have.
const MOST: usize = 20000;
const MOST_OTHERS: usize = 2000;
/// Places of a route.
const STOPS: usize = 5000;
/// So many maps one game may have.
const MAPS: usize = 500;
/// A map that was thrown away stays so long, for whoever wants it back.
const GONE_MS: u64 = 30 * 86_400_000;

/// What is on a map besides its name, and what an entry of it may say: text, number, boolean, list or object; `!` it must. `photo` of a place
/// or a note is a picture beside the map, `made` when he put it there. What he writes to a place for himself is a note, and stays with him.
const PARTS: [(&str, &str); 6] = [
    ("places", "kind:t grid:n x:n y:n z:n chart:t or:l area:t name:t at:t way:t tip:t code:l count:n within:n photo:t photos:l was:o made:n by:t spoils:b"),
    ("kinds", "name:t! group:t image:t again:b aside:b"),
    ("areas", "name:t! chart:t! grid:n shape:l! in:t"),
    ("grounds", "chart:t! grid:n file:t! x:n! y:n! w:n! h:n!"),
    ("routes", "name:t loop:b sorts:b stops:l! at:n by:t from:t after:t"),
    ("notes", "to:t! kind:t chart:t grid:n x:n y:n text:t! at:n photo:t more:l"),
];
/// Characters of what a mark says.
pub const WORDS: usize = 40;
/// What one stop of a route may say: `id` if it is a place, and then its `kind`; where it is stands there in any case. `how` one comes there.
const STOP: &str = "id:t kind:t chart:t! grid:n x:n! y:n! z:n how:t";
pub const HOWS: [&str; 6] = ["up", "down", "jump", "hook", "door", "teleport"];
/// Fields that a list by others may give a place.
const SAYS: [&str; 8] = ["name", "at", "way", "tip", "code", "count", "within", "z"];

pub type Entries = BTreeMap<String, Value>;

/// One map, as it lies on the disk.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub map: About,
    /// Only the places with an entry are on it, whatever else the game's map has.
    pub only: bool,
    pub places: Entries,
    pub kinds: Entries,
    pub areas: Entries,
    pub grounds: Entries,
    /// What he has written to places for himself: it goes into no file for others.
    #[serde(skip_serializing_if = "Entries::is_empty")]
    pub notes: Entries,
    /// These only in a file that goes to a friend: here they belong to the game.
    #[serde(skip_serializing_if = "Entries::is_empty")]
    pub routes: Entries,
    #[serde(skip_serializing_if = "Entries::is_empty")]
    pub ways: Entries,
    #[serde(flatten)]
    rest: Object<String, Value>,
}
impl Form for Map { const NAME: &'static str = "map"; const NOW: u32 = 1; }
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About { pub name: String, pub by: String, pub home: String }

impl Map {
    fn part(&mut self, name: &str) -> Option<&mut Entries> {
        Some(match name { "places" => &mut self.places, "kinds" => &mut self.kinds, "areas" => &mut self.areas, "grounds" => &mut self.grounds, "routes" => &mut self.routes, "notes" => &mut self.notes, _ => return None })
    }
    /// Sets one entry, or with null takes it away.
    fn set(&mut self, part: &str, id: &str, entry: Value) -> Result<(), String> { put(self.part(part).ok_or_else(|| format!("no part \"{part}\""))?, part, id, entry) }
    /// Whether nothing on it is other than on the game's, for whoever collects.
    fn is_plain(&self) -> bool { !self.only && self.places.values().all(is_mark) && self.kinds.is_empty() && self.areas.is_empty() && self.grounds.is_empty() }
}
fn put(all: &mut Entries, part: &str, id: &str, mut entry: Value) -> Result<(), String> {
    let names = PARTS.iter().find(|p| p.0 == part).ok_or_else(|| format!("no part \"{part}\""))?.1;
    if id.is_empty() || id.len() > 160 || id.chars().any(char::is_control) { return Err(format!("{part}: no good id")); }
    if entry.is_null() { all.remove(id); return Ok(()); }
    if entry != false {
        fit(&mut entry, names).and_then(|()| check(part, &mut entry)).map_err(|e| format!("{part} {}: {e}", journal::id(id)))?;
    } else if part != "places" { return Err(format!("{part} {}: only a place can be left out", journal::id(id))); }
    all.insert(id.into(), entry);
    if all.len() > if ["places", "notes"].contains(&part) { MOST } else { MOST_OTHERS } { return Err(format!("too many {part}")); }
    Ok(())
}

/// Leaves only what `names` has, each of its kind, and every text short enough. What must be there and is not is an error.
pub fn fit(v: &mut Value, names: &str) -> Result<(), String> {
    let o = v.as_object_mut().ok_or("not an object")?;
    let names: Vec<(&str, &str)> = names.split(' ').filter_map(|n| n.split_once(':')).collect();
    o.retain(|k, _| names.iter().any(|n| n.0 == k));
    for (n, kind) in names {
        let must = kind.ends_with('!');
        let Some(v) = o.get_mut(n) else { if must { return Err(format!("no `{n}`")) } else { continue } };
        // Of a place that the game's map has: this is not said of it any more.
        if v.is_null() && !must { continue; }
        let ok = match &kind[..1] { "t" => v.is_string(), "n" => v.as_f64().is_some_and(|n| n.abs() < 1e13), "b" => v.is_boolean(), "o" => v.is_object(), _ => v.is_array() };
        if !ok { return Err(format!("`{n}` is wrong")); }
        if let Some(t) = v.as_str() { let most = match n { "words" | "name" | "group" | "by" | "after" => 40, _ => 1000 }; if t.chars().count() > most { *v = t.chars().take(most).collect::<String>().into(); } }
    }
    Ok(())
}
fn check(part: &str, v: &mut Value) -> Result<(), String> {
    let list = |v: &Value, key: &str, most: usize| if v[key].as_array().is_some_and(|l| l.len() > most) { Err(format!("`{key}` is too long")) } else { Ok(()) };
    match part {
        "places" => {
            list(v, "code", 20)?; list(v, "or", 20)?; list(v, "photos", 20)?;
            for p in v.get_mut("photos").and_then(Value::as_array_mut).into_iter().flatten() { fit(p, "file:t text:t by:t")?; }
            if v["photo"].as_str().is_some_and(|p| !picture(p)) { return Err("no good `photo`".into()); }
            if !text(v, "kind").starts_with(signs::KIND) { return Ok(()); }
            if signs::of(text(v, "kind")).is_none() { return Err("no such sign".into()); }
            if !v["chart"].is_string() || !v["x"].is_number() || !v["y"].is_number() { return Err("a mark stands somewhere".into()); }
            if text(v, "tip").chars().count() > WORDS { v["tip"] = text(v, "tip").chars().take(WORDS).collect::<String>().into(); }
            Ok(())
        }
        // Up to two pictures beside the first.
        "notes" => if v["photo"].as_str().is_some_and(|p| !picture(p)) || v["more"].as_array().is_some_and(|l| l.len() > MORE || v["photo"].is_null() || l.iter().any(|p| !p.as_str().is_some_and(picture))) { Err("no good `photo`".into()) } else { Ok(()) },
        "areas" => {
            list(v, "shape", MOST_OTHERS)?;
            if v["shape"].as_array().is_none_or(|s| s.len() < 3 || s.iter().any(|p| p[0].as_f64().is_none() || p[1].as_f64().is_none())) { return Err("`shape` is no edge".into()); }
            Ok(())
        }
        // Nothing but a picture beside the map itself.
        "grounds" => if picture(text(v, "file")) && number(v, "w") > 0.0 && number(v, "h") > 0.0 { Ok(()) } else { Err("no good `file`, `w` or `h`".into()) },
        "routes" => {
            list(v, "stops", STOPS)?;
            for s in v["stops"].as_array_mut().into_iter().flatten() {
                fit(s, STOP)?;
                if s["how"].as_str().is_some_and(|h| !HOWS.contains(&h)) { return Err(format!("`how` is one of {}", HOWS.join(", "))); }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
/// Whether this entry is a mark: to be read, and not to be collected.
pub fn is_mark(e: &Value) -> bool { signs::of(text(e, "kind")).is_some() }
/// The name of a picture that lies beside a map.
/// So many pictures a note may have beside the first.
pub const MORE: usize = 2;
pub fn picture(name: &str) -> bool { name.split_once('.').is_some_and(|(n, k)| !n.is_empty() && n.len() < 40 && n.bytes().all(|b| b.is_ascii_alphanumeric()) && ["webp", "png", "jpg"].contains(&k)) }
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
fn number(v: &Value, key: &str) -> f64 { v[key].as_f64().unwrap_or(0.0) }

// ------------------------------------------------------------------------------------- a map and the game's own together

/// What `lay` has to know of a place of the game's map; the rest of it is passed on as it stands.
#[derive(Deserialize)]
struct Known<'a> { #[serde(borrow)] id: Cow<'a, str>, #[serde(borrow)] kind: Cow<'a, str>, #[serde(borrow)] chart: Cow<'a, str>, #[serde(borrow, default)] floor: Cow<'a, str>, #[serde(borrow, default)] area: Cow<'a, str>, x: f64, y: f64, #[serde(default)] z: Option<f64>, #[serde(default)] opens: Vec<String>, #[serde(default)] of: Vec<String> }

impl Known<'_> {
    /// The chart that is seen where it lies: its floor, if it is on one.
    fn on(&self) -> &str { if self.floor.is_empty() { &self.chart } else { &self.floor } }
    fn level(&self) -> (&str, &str) { (&self.chart, &self.floor) }
}

/// The game's map, as far as it is taken apart: some have tens of thousands of places, of which few are touched.
pub struct Base<'a> { all: BTreeMap<String, &'a RawValue>, charts: Vec<Value>, kinds: Vec<Value>, areas: Vec<Area>, places: Vec<(Known<'a>, &'a RawValue)>, /// Of each floor that plugins only know as another chart that one.
    under: BTreeMap<String, String>, /// Of each chart where its places lie, from left to right, and which they are.
    lie: OnceCell<HashMap<String, Vec<(f64, f64, usize)>>> }
struct Area { id: String, name: String, within: String, shape: Vec<(f64, f64)>, bounds: [f64; 4], is: Value }

fn shape(v: &Value) -> Vec<(f64, f64)> { v["shape"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect() }
impl Area {
    fn new(is: Value) -> Area {
        let shape = shape(&is);
        let bounds = shape.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        Area { id: text(&is, "id").into(), name: text(&is, "name").into(), within: text(&is, "in").into(), shape, bounds, is }
    }
    fn has(&self, x: f64, y: f64) -> bool {
        let (b, s) = (&self.bounds, &self.shape);
        x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] && (0..s.len()).filter(|&i| {
            let (a, b) = (s[i], s[(i + s.len() - 1) % s.len()]);
            (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0
        }).count() % 2 == 1
    }
    fn size(&self) -> f64 { (0..self.shape.len()).map(|i| { let (a, b) = (self.shape[i], self.shape[(i + 1) % self.shape.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>().abs() }
}

impl<'a> Base<'a> {
    pub fn read(b: &'a [u8]) -> Result<Base<'a>, String> {
        let e = |e: serde_json::Error| e.to_string();
        let all: BTreeMap<String, &RawValue> = serde_json::from_slice(b).map_err(e)?;
        let list = |key: &str| -> Result<Vec<Value>, String> { all.get(key).map_or(Ok(vec![]), |r| serde_json::from_str(r.get()).map_err(e)) };
        let raw: Vec<&RawValue> = all.get("places").map_or(Ok(vec![]), |r| serde_json::from_str(r.get()).map_err(e))?;
        let places = raw.into_iter().map(|r| Ok((serde_json::from_str(r.get()).map_err(e)?, r))).collect::<Result<_, String>>()?;
        let charts = list("charts")?;
        let under = charts.iter().filter_map(|c| Some((text(c, "id").to_string(), c["under"].as_str()?.to_string()))).collect();
        Ok(Base { charts, under, kinds: list("kinds")?, areas: list("areas")?.into_iter().map(Area::new).collect(), places, all, lie: OnceCell::new() })
    }
    /// What it says of itself, and how many places it has.
    pub fn about(&self) -> (About, usize) { (self.all.get("map").and_then(|r| serde_json::from_str(r.get()).ok()).unwrap_or_default(), self.places.len()) }
    pub fn kinds(&self) -> &[Value] { &self.kinds }
    pub fn some(&self, ids: &BTreeSet<&str>) -> Entries { self.places.iter().filter(|p| ids.contains(&*p.0.id)).map(|(p, _)| (p.id.to_string(), json!({ "kind": p.kind, "chart": p.on(), "x": p.x, "y": p.y, "z": p.z }))).collect() }
    /// How plugins know what lies on this chart: on which one, and on which floor of it, or nothing.
    fn level<'s>(&'s self, chart: &'s str) -> (&'s str, &'s str) { self.under.get(chart).map_or((chart, ""), |g| (g.as_str(), chart)) }
    /// Charts of one world have the same metres.
    fn world<'s>(&'s self, chart: &'s str) -> &'s str { self.charts.iter().find(|c| c["id"] == chart).and_then(|c| ["world", "area"].into_iter().map(|k| text(c, k)).find(|w| !w.is_empty())).unwrap_or(chart) }
    /// Whether the edge of this area holds there.
    fn edged(&self, a: &Area, chart: &str) -> bool { let on = text(&a.is, "chart"); on.is_empty() || on == chart || self.world(on) == self.world(chart) }
    fn chart_area(&self, chart: &str) -> Option<&str> { self.charts.iter().find(|c| c["id"] == chart).and_then(|c| c["area"].as_str()) }
    /// The area that is above all others around this one.
    fn top<'s>(&'s self, mut id: &'s str) -> &'s str {
        // As often as there are areas and no more: a map by others may go in a circle.
        for _ in 0..self.areas.len() { match self.areas.iter().find(|a| a.id == id) { Some(a) if !a.within.is_empty() => id = &a.within, _ => break } }
        id
    }
    /// The place that is nearest. Thousands of his own ask for it on a map of tens of thousands, so not all of them are looked at.
    fn near(&self, chart: &str, x: f64, y: f64) -> Option<&Known<'a>> {
        let all = self.lie.get_or_init(|| {
            let mut all: HashMap<String, Vec<(f64, f64, usize)>> = HashMap::new();
            for (i, (p, _)) in self.places.iter().enumerate() { all.entry(p.chart.to_string()).or_default().push((p.x, p.y, i)); }
            for l in all.values_mut() { l.sort_by(|a, b| a.0.total_cmp(&b.0)); }
            all
        }).get(chart)?;
        let mid = all.partition_point(|p| p.0 < x);
        let mut best = (f64::INFINITY, usize::MAX);
        // To each side only as far as one could still be nearer.
        let mut look = |p: &(f64, f64, usize)| { if (p.0 - x).abs() > best.0 { return false; } let d = (p.0 - x).hypot(p.1 - y); if (d, p.2) < best { best = (d, p.2); } true };
        let (mut left, mut right) = (all[..mid].iter().rev(), all[mid..].iter());
        let (mut l, mut r) = (true, true);
        while l || r { l = l && left.next().is_some_and(&mut look); r = r && right.next().is_some_and(&mut look); }
        self.places.get(best.1).map(|p| &p.0)
    }
    /// Where a place lies that nobody has said it of.
    fn area_at(&self, chart: &str, x: f64, y: f64) -> Option<&str> {
        let chart = self.level(chart).0;
        self.chart_area(chart)
            .or_else(|| self.areas.iter().filter(|a| a.has(x, y) && self.edged(a, chart)).min_by(|a, b| a.size().total_cmp(&b.size())).map(|a| a.id.as_str()))
            .or_else(|| self.near(chart, x, y).map(|p| &*p.area))
            .or_else(|| self.areas.first().map(|a| a.id.as_str()))
    }
}

/// Metres: one stands no further from a place to take it.
const STAND: f64 = 20.0;
/// What others know that the map does not say: places that they have found, by their ids there, and where one stands to take one of the map's,
/// `[chart, x, y, z]`.
#[derive(Clone, Default, PartialEq)]
pub struct Beside { pub finds: BTreeMap<String, Value>, pub stands: BTreeMap<String, Value>, /// What enough players say of a place of the map: where else it is, of which kind, and `gone` if it is not there. What he says himself goes before it.
    pub fixes: BTreeMap<String, Value> }
impl Beside {
    fn is_empty(&self) -> bool { self.finds.is_empty() && self.stands.is_empty() && self.fixes.is_empty() }
    /// Another text for another content, and the same one after a restart.
    fn word(&self) -> String {
        if self.is_empty() { return String::new(); }
        let sum = format!("{:?}", (&self.finds, &self.stands, &self.fixes)).bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        format!("+{sum:016x}")
    }
    /// Says of a place where one stands to take it, if that is there where the place is.
    fn stand(&self, v: &mut Value) {
        let Some(s) = v["id"].as_str().and_then(|i| self.stands.get(i)) else { return };
        let (Some(x), Some(y)) = (s[1].as_f64(), s[2].as_f64()) else { return };
        if s[0] == v["chart"] && (x - number(v, "x")).hypot(y - number(v, "y")) <= STAND { v["stand"] = s.as_array().map(|s| s[1..].to_vec()).into(); }
    }
}

/// The game's map as it is under ours.
fn bare(b: &[u8]) -> Result<Vec<u8>, String> {
    let mut v: Object<String, Value> = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    v.retain(|k, _| BARE.contains(&k.as_str()));
    for (part, stays) in [("places", &BARE_PLACE[..]), ("lamps", &BARE_LAMP), ("entrances", &BARE_LAMP)] {
        for p in v.get_mut(part).and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) { p.retain(|k, _| stays.contains(&k.as_str())); }
    }
    serde_json::to_vec(&v).map_err(|e| e.to_string())
}

pub struct Laid { pub bytes: Vec<u8>, pub number: usize, /// How many of them the game's map has too.
    pub same: usize, /// What the touched ones are there, for the day it no longer has them.
    was: Vec<(String, Value)> }

/// `id`: of the map.
pub fn lay(id: &str, m: &Map, base: &Base, beside: &Beside) -> Result<Laid, String> {
    let mut mine: Vec<Area> = m.areas.iter().map(|(i, a)| { let mut a = a.clone(); a["id"] = json!(i); Area::new(a) }).collect();
    // Who looks for the area of a spot takes the first that has it: the smallest, and those of the player's own before all others.
    mine.sort_by(|a, b| a.size().total_cmp(&b.size()));
    // One that he has drawn on a floor is of that floor alone, and one on the ground of all that lies there.
    let own_area = |(chart, floor): (&str, &str), x: f64, y: f64| mine.iter().find(|a| [chart, floor].contains(&text(&a.is, "chart")) && a.has(x, y)).map(|a| a.id.as_str());
    let charts: HashSet<&str> = base.charts.iter().map(|c| text(c, "id")).collect();
    let areas: HashSet<&str> = base.areas.iter().chain(&mine).map(|a| a.id.as_str()).collect();

    // Which entry goes with which place of the game's map: an entry that was made for one that is part of another by now goes with that.
    let (mut entries, mut used, mut dropped) = (Vec::with_capacity(base.places.len()), HashSet::new(), HashSet::new());
    for (p, _) in &base.places {
        let e = m.places.get_key_value(&*p.id).or_else(|| p.of.iter().find_map(|o| m.places.get_key_value(o).filter(|e| e.1.is_object())));
        used.extend(p.of.iter().chain(e.map(|e| e.0)).map(String::as_str));
        let gone = match e { Some(e) => *e.1 == false, None => m.only };
        // One that others say is gone is still shown, and nothing waits for it.
        if gone || e.is_none() && beside.fixes.get(&*p.id).is_some_and(|f| f["gone"] == true) { dropped.insert(&*p.id); }
        entries.push(if gone { None } else { Some(e) });
    }

    let mut out = String::with_capacity(base.places.iter().map(|p| p.1.get().len() + 1).sum::<usize>() + 4096);
    let (mut number, mut same, mut was, mut kinds) = (0, 0, vec![], HashSet::<String>::new());
    // The game's own that he has taken off: only his editor still shows where they lay.
    let mut cut = vec![];
    // Those that are in the list and no place of the map: what only may be there, and what others say is gone.
    let mut others = 0;
    // Those of the game's places that he has put on another level: the way that is known leads to where they were.
    let mut elsewhere = HashSet::new();
    let mut put = |t: &str, kind: &str| { if number > 0 { out.push(','); } out.push_str(t); number += 1; if !kinds.contains(kind) { kinds.insert(kind.into()); } };
    for ((p, raw), e) in base.places.iter().zip(entries) {
        let Some(e) = e else { if m.places.get(&*p.id).is_some_and(|e| *e == false) { cut.push(raw.get()); } continue };
        same += 1;
        let shut = !dropped.is_empty() && p.opens.iter().any(|o| dropped.contains(o.as_str()));
        let area = if mine.is_empty() { None } else { own_area(p.level(), p.x, p.y) };
        let fix = beside.fixes.get(&*p.id);
        if e.is_none() && fix.is_none() && !shut && area.is_none() && !beside.stands.contains_key(&*p.id) { put(raw.get(), &p.kind); continue; }
        let mut v: Value = serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
        if shut { v["opens"] = p.opens.iter().filter(|o| !dropped.contains(o.as_str())).cloned().collect(); }
        if let Some(k) = fix.and_then(|f| f["kind"].as_str()) && base.kinds.iter().any(|b| b["id"] == k) { v["kind"] = json!(k); }
        if let Some(f) = fix.filter(|f| charts.contains(text(f, "chart"))) {
            let on = base.level(text(f, "chart"));
            if moves(&mut v, on) { elsewhere.insert(&*p.id); }
            join(&mut v, f, &["area", "kind", "gone", "chart"]);
            let (x, y) = (number_or(f, "x", p.x), number_or(f, "y", p.y));
            if let Some(a) = own_area(on, x, y).or_else(|| base.area_at(on.0, x, y)) { v["area"] = json!(a); }
        }
        if let Some((key, e)) = e {
            let now = json!({ "kind": p.kind, "chart": p.on(), "x": p.x, "y": p.y, "area": p.area, "z": p.z });
            if e["was"] != now { was.push((key.clone(), now)); }
            let mut moved = ["x", "y"].iter().any(|k| e.get(k).is_some_and(|n| *n != v[*k]));
            if let Some(c) = e["chart"].as_str().filter(|c| charts.contains(c)) && moves(&mut v, base.level(c)) { moved = true; elsewhere.insert(&*p.id); }
            join(&mut v, e, &["area", "chart"]);
            if e["photo"].is_string() { v["photo"] = json!(format!("{MY}{id}/{}", text(e, "photo"))); }
            let (chart, floor, x, y) = (text(&v, "chart").to_string(), text(&v, "floor").to_string(), number_or(&v, "x", p.x), number_or(&v, "y", p.y));
            let said = e["area"].as_str().filter(|a| areas.contains(a));
            if let Some(a) = said.or_else(|| own_area((chart.as_str(), floor.as_str()), x, y)).or_else(|| if moved { base.area_at(&chart, x, y) } else { None }) { v["area"] = json!(a); }
        } else if let Some(a) = area { v["area"] = json!(a); }
        if e.is_none() && fix.is_some_and(|f| f["gone"] == true) {
            if let Some(o) = v.as_object_mut() { o.remove("opens"); }
            (v["gone"], v["maybe"]) = (json!(true), json!(true));
            others += 1;
        }
        beside.stand(&mut v);
        put(&v.to_string(), text(&v, "kind"));
    }
    // A map that leaves out what it does not name takes nothing in either.
    let beside_it = |v: &mut Value| if let Some(n) = v["photo"].as_str().filter(|n| picture(n)) { v["photo"] = json!(format!("{MY}{id}/{n}")); };
    for (i, f) in beside.finds.iter().filter(|f| !m.only && !base.places.iter().any(|p| p.0.id == f.0.as_str())) {
        let (kind, chart, x, y) = (text(f, "kind"), text(f, "chart"), number_or(f, "x", 0.0), number_or(f, "y", 0.0));
        let e = m.places.get(i);
        let on = base.level(chart);
        let like = |k: &str, c: (&str, &str), a: f64, b: f64| k == kind && together(c, on) && (a - x).hypot(b - y) <= SAME;
        let known = base.places.iter().any(|(p, _)| like(&p.kind, p.level(), p.x, p.y)) || m.places.iter().any(|(o, e)| o != i && like(text(e, "kind"), base.level(text(e, "chart")), number_or(e, "x", 0.0), number_or(e, "y", 0.0)));
        if known || e.is_some_and(|e| *e == false) || !charts.contains(chart) || !base.kinds.iter().any(|k| k["id"] == kind) { continue; }
        used.insert(i.as_str());
        let mut v = f.clone();
        if let Some(e) = e { join(&mut v, e, &["area"]); }
        put_on(&mut v, e.and_then(|e| e["chart"].as_str()).filter(|c| charts.contains(c)).map_or(on, |c| base.level(c)));
        let area = own_area(on, x, y).or_else(|| base.area_at(chart, x, y)).unwrap_or("my");
        (v["id"], v["area"]) = (json!(i), json!(area));
        if v["maybe"] == true { others += 1; }
        put(&v.to_string(), kind);
    }
    // What he found before the map had it, and wrote nothing on, is that place now: his record goes over to it by `same`.
    let finds = if m.only { vec![] } else { m.places.iter().filter(|(i, e)| !used.contains(i.as_str()) && only_found(e)).collect::<Vec<_>>() };
    let ground = if finds.is_empty() { None } else { Some(Ground::new(base)) };
    let became: Vec<(&String, &str)> = finds.into_iter().filter_map(|(i, e)| Some((i, ground.as_ref()?.same(text(e, "kind"), e).filter(|n| !dropped.contains(n))?))).collect();
    used.extend(became.iter().map(|b| b.0.as_str()));
    for (i, e) in m.places.iter().filter(|(i, e)| !used.contains(i.as_str()) && e.is_object() && !is_mark(e)) {
        // Also one of the game's that is gone there: he has touched it, so it is his.
        let mut v = e["was"].clone();
        if !v.is_object() { v = json!({}); }
        join(&mut v, e, &["made"]);
        beside_it(&mut v);
        let (chart, x, y) = (Some(text(&v, "chart")).filter(|c| !c.is_empty()).or(base.charts.first().map(|c| text(c, "id"))).unwrap_or("").to_string(), v["x"].as_f64(), v["y"].as_f64());
        let (Some(x), Some(y), true, true) = (x, y, charts.contains(chart.as_str()), !text(&v, "kind").is_empty()) else { continue };
        let area = Some(text(&v, "area")).filter(|a| areas.contains(a)).or_else(|| own_area(base.level(&chart), x, y)).or_else(|| base.area_at(&chart, x, y)).unwrap_or("my").to_string();
        if let Some(or) = v["or"].as_array_mut() { or.retain(|c| c.as_str().is_some_and(|c| charts.contains(c))); }
        (v["id"], v["area"]) = (json!(i), json!(area));
        put_on(&mut v, base.level(&chart));
        put(&v.to_string(), text(&v, "kind"));
    }

    let mut all_kinds: Vec<Value> = base.kinds.iter().filter(|k| !m.only || kinds.contains(text(k, "id"))).cloned().collect();
    let known: HashSet<String> = base.kinds.iter().map(|k| text(k, "id").to_string()).collect();
    let mut new: Vec<&String> = kinds.iter().filter(|k| !known.contains(*k)).collect();
    new.sort();
    for k in new {
        // A kind that the game's map no longer has: its places are still his.
        let mut v = m.kinds.get(k).cloned().unwrap_or_else(|| json!({ "name": k }));
        v["id"] = json!(k);
        if text(&v, "group").is_empty() { v["group"] = json!(if m.map.name.is_empty() { "我的" } else { &m.map.name }); }
        if v["image"].is_null() { v["image"] = json!(""); }
        all_kinds.push(v);
    }
    let mut all_areas: Vec<Value> = mine.iter().map(|a| {
        let (mut v, chart, middle) = (a.is.clone(), text(&a.is, "chart"), a.shape.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / a.shape.len() as f64, s.1 + p.1 / a.shape.len() as f64)));
        let within = Some(text(&a.is, "in")).filter(|i| base.areas.iter().any(|b| b.id == *i)).or_else(|| base.area_at(chart, middle.0, middle.1).map(|i| base.top(i)));
        if let Some(i) = within { v["in"] = json!(i); }
        // An edge is one of the ground outside; on a floor it would be taken for that.
        if (base.chart_area(chart).is_some() || !base.level(chart).1.is_empty()) && let Some(o) = v.as_object_mut() { for k in ["shape", "chart"] { o.remove(k); } }
        v
    }).chain(base.areas.iter().map(|a| a.is.clone())).collect();
    if all_areas.is_empty() { all_areas.push(json!({ "id": "my", "name": m.map.name })); }
    let mut all_charts = base.charts.clone();
    for c in &mut all_charts {
        let over: Vec<Value> = m.grounds.values().filter(|g| g["chart"] == c["id"]).map(|g| json!([format!("{MY}{id}/{}", text(g, "file")), g["x"], g["y"], g["w"], g["h"]])).collect();
        if !over.is_empty() { c["over"] = over.into(); }
    }

    let mut b = String::with_capacity(out.len() + 65536);
    b.push('{');
    for (key, v) in [("charts", json!(all_charts)), ("kinds", all_kinds.into()), ("areas", all_areas.into()), ("map", json!(m.map))] { b += &format!("{}:{v},", json!(key)); }
    for (key, raw) in base.all.iter().filter(|a| !["charts", "kinds", "areas", "map", "places"].contains(&a.0.as_str())) {
        if key == "links" && !elsewhere.is_empty() {
            let l: Vec<Value> = serde_json::from_str(raw.get()).map_err(|e| e.to_string())?;
            b += &format!("\"links\":{},", Value::from(l.into_iter().filter(|l| ![&l["from"], &l["to"]].iter().any(|e| e.as_str().is_some_and(|e| elsewhere.contains(e)))).collect::<Vec<_>>()));
            continue;
        }
        if key == "progress" && !became.is_empty() { continue }
        b += &format!("{}:{},", json!(key), raw.get());
    }
    if !became.is_empty() {
        let mut p: Value = base.all.iter().find(|a| a.0.as_str() == "progress").map_or(Ok(json!({})), |a| serde_json::from_str(a.1.get())).map_err(|e| e.to_string())?;
        for (old, new) in &became { p["same"][old.as_str()] = json!(new); }
        b += &format!("\"progress\":{p},");
    }
    if !cut.is_empty() { b += &format!("\"cut\":[{}],", cut.join(",")); }
    b += "\"places\":[";
    b += &out;
    b += "]}";
    Ok(Laid { bytes: b.into_bytes(), number: number - others, same, was })
}
/// Puts it on this chart, and on this floor of it or on none.
fn put_on(v: &mut Value, (chart, floor): (&str, &str)) {
    let Some(o) = v.as_object_mut() else { return };
    o.insert("chart".into(), json!(chart));
    if floor.is_empty() { o.remove("floor"); } else { o.insert("floor".into(), json!(floor)); }
}
/// Puts it on this level, and says whether it was on another one: then what the map says of the way to it was said of that.
fn moves(v: &mut Value, on: (&str, &str)) -> bool {
    if (text(v, "chart"), text(v, "floor")) == on { return false; }
    if let Some(o) = v.as_object_mut() { for k in ["or", "by", "z", "lies"] { o.remove(k); } }
    put_on(v, on);
    true
}
/// Whether two levels may be the same: who does not know of floors names only the chart.
fn together(a: (&str, &str), b: (&str, &str)) -> bool { a.0 == b.0 && (a.1 == b.1 || a.1.is_empty() || b.1.is_empty()) }
fn number_or(v: &Value, key: &str, or: f64) -> f64 { v[key].as_f64().unwrap_or(or) }
/// What the entry says instead, or no longer says.
fn join(v: &mut Value, e: &Value, without: &[&str]) {
    let (Some(to), Some(from)) = (v.as_object_mut(), e.as_object()) else { return };
    for (k, n) in from.iter().filter(|(k, _)| *k != "was" && *k != "grid" && !without.contains(&k.as_str())) { if n.is_null() { to.remove(k); } else { to.insert(k.clone(), n.clone()); } }
    // The height that is unknown is none.
    if to.get("z").is_some_and(Value::is_null) { to.remove("z"); }
}

// ------------------------------------------------------------------------------------- maps by others

fn sum(t: &str) -> String { format!("{:08x}", t.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))) }

/// The largest of its pictures.
const PICTURE: usize = 12 << 20;
/// How an error begins if something lies on a grid from which no way leads to ours.
const OTHER: &str = "lies on the grid";
/// What to say of a map or a route by others that cannot be brought here.
pub fn unfit(e: &str) -> Option<&'static str> { e.starts_with(OTHER).then_some("和你的地图对不上，用不了") }
/// Pictures by their names, as a file of ours carries them.
pub type Pictures = Vec<(String, Vec<u8>)>;

/// What a file from elsewhere turned out to be.
pub enum Brought { Map(Map, String, Pictures), /// A table, of which nothing says where its places lie: the names of its columns.
    Ask(Vec<String>) }

/// Any file that may hold places: ours, a list as names.md shows it, or a table. `name`: of the file; `said`: which columns are which,
/// if the player was asked.
pub fn any(t: &str, name: &str, said: &Value, base: &Base) -> Result<Brought, String> {
    let v: Option<Value> = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok();
    if let Some(v) = &v && (v["buoy"] == FORM || v["map"]["name"].is_string() && v["places"].is_array()) {
        let mut pictures = vec![];
        for (n, b) in v["pictures"].as_object().into_iter().flatten() {
            let b = b.as_str().and_then(from_base64).filter(|b| picture(n) && image(b)).ok_or_else(|| format!("no good picture \"{n}\""))?;
            pictures.push((n.clone(), b));
        }
        return read(t, base).map(|(m, s)| Brought::Map(m, s, pictures));
    }
    let table = crate::table::read(t).ok_or("no list of places in it")?;
    let name = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or("导入的地图");
    let Some(mut v) = table.list(name, said) else { return Ok(Brought::Ask(table.columns)) };
    let known: HashSet<String> = base.kinds.iter().flat_map(|k| [text(k, "id").to_string(), text(k, "name").to_string()]).collect();
    let charts: HashSet<&str> = base.charts.iter().flat_map(|c| [text(c, "id"), text(c, "name")]).filter(|n| !n.is_empty()).collect();
    let (mut new, mut ids) = (BTreeSet::new(), HashSet::new());
    // Tables of places often have the south at the top: whichever of both lies on the map is it.
    let box_ = |chart: &str| base.places.iter().map(|p| &p.0).filter(|p| p.chart == chart).fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |b, p| [b[0].min(p.x), b[1].max(p.x), b[2].min(p.y), b[3].max(p.y)]);
    let first = base.charts.first().map_or("", |c| text(c, "id"));
    let (b, mut on) = (box_(first), [0usize; 2]);
    // Some of what is on the ground lies further out than all that the game's map has.
    let more = ((b[1] - b[0]).max(b[3] - b[2]) * 0.1).max(20.0);
    let places = v["places"].as_array_mut().ok_or("no places")?;
    for p in places.iter_mut() {
        if !known.contains(text(p, "kind")) { new.insert(text(p, "kind").to_string()); }
        if !charts.contains(text(p, "chart")) && let Some(o) = p.as_object_mut() { o.remove("chart"); }
        // An id that comes twice is none.
        if !ids.insert(text(p, "id").to_string()) && let Some(o) = p.as_object_mut() { o.remove("id"); }
        let (x, y) = (number(p, "x"), number(p, "y"));
        for (i, y) in [y, -y].into_iter().enumerate() { on[i] += (x >= b[0] - more && x <= b[1] + more && y >= b[2] - more && y <= b[3] + more) as usize; }
    }
    let most = on[0].max(on[1]);
    if !base.places.is_empty() && most * 3 < places.len() { return Err("its places do not lie on this map".into()); }
    if on[1] > on[0] { v["map"]["scale"] = json!([1, -1]); }
    v["kinds"] = new.into_iter().map(|k| json!({ "id": k, "name": k, "group": name })).collect();
    list(&v, base).map(|(m, s)| Brought::Map(m, s, vec![]))
}
/// Whether these are the bytes of a picture that the page can show.
fn image(b: &[u8]) -> bool { b.len() <= PICTURE && (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") || b.starts_with(&[0x89, b'P', b'N', b'G']) || b.starts_with(&[0xff, 0xd8, 0xff])) }
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn base64(b: &[u8]) -> String {
    b.chunks(3).flat_map(|c| { let n = (0..3).fold(0u32, |n, i| n << 8 | *c.get(i).unwrap_or(&0) as u32); (0..4).map(move |i| if i <= c.len() { DIGITS[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' }) }).collect()
}
pub(crate) fn from_base64(t: &str) -> Option<Vec<u8>> {
    let t = t.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(t.len() * 3 / 4);
    let (mut n, mut bits) = (0u32, 0);
    for c in t {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        (n, bits) = (n << 6 | v as u32, bits + 6);
        if bits >= 8 { bits -= 8; out.push((n >> bits) as u8); n &= (1 << bits) - 1; }
    }
    Some(out)
}

/// Reads a map from a file: one of ours, or a list of places as names.md shows it. Also what tells its source from others.
pub fn read(t: &str, base: &Base) -> Result<(Map, String), String> {
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    if v["buoy"] == FORM { ours(v) } else { list(&v, base) }
}
/// Nothing in it is believed: each entry has to be one that the player could have made here.
fn ours(v: Value) -> Result<(Map, String), String> {
    let source = sum(&format!("{}\n{}", v["map"], v["id"]));
    let from: Map = serde_json::from_value(v).map_err(|e| e.to_string())?;
    let mut m = Map { only: from.only, map: about(&from.map.name, &from.map.by, &from.map.home)?, ..Map::default() };
    for (part, all) in [("places", from.places), ("kinds", from.kinds), ("areas", from.areas), ("routes", from.routes), ("grounds", from.grounds)] {
        for (id, e) in all { m.set(part, &id, e)?; }
    }
    for (id, mut e) in from.ways { ways::check(&mut e).map_err(|e| format!("ways {}: {e}", journal::id(&id)))?; m.ways.insert(id, e); }
    Ok((m, source))
}
fn about(name: &str, by: &str, home: &str) -> Result<About, String> {
    let short = |t: &str| t.trim().chars().filter(|c| !c.is_control()).take(40).collect::<String>();
    let home = Some(home.trim()).filter(|h| h.starts_with("https://") && h.len() < 300).unwrap_or_default();
    Ok(About { name: Some(short(name)).filter(|n| !n.is_empty()).ok_or("no name in `map`")?, by: short(by), home: home.into() })
}

/// A list of places by others. One that is the game's map's too, by its kind and where it lies, gets the id that it has there: what is
/// collected stays so, and the photo is of the same spot.
fn list(v: &Value, base: &Base) -> Result<(Map, String), String> {
    let all = v["places"].as_array().filter(|l| !l.is_empty()).ok_or("no `places`")?;
    if all.len() > MOST { return Err("too many places".into()); }
    let m = &v["map"];
    let mut map = Map { only: true, map: about(text(m, "name"), text(m, "by"), text(m, "home"))?, ..Map::default() };
    let source = sum(&format!("{}\n{}", map.map.name, map.map.by));
    let pair = |key: &str, or: f64| (m[key][0].as_f64().unwrap_or(or), m[key][1].as_f64().unwrap_or(or));
    let (by, from) = (pair("scale", 1.0), pair("from", 0.0));
    // Kinds, charts and areas by their ids or by their names, as whoever writes such a file finds them on the page.
    let mut of: HashMap<String, String> = base.kinds.iter().flat_map(|k| [text(k, "name"), text(k, "id")].map(|n| (n.to_string(), text(k, "id").to_string()))).collect();
    for k in v["kinds"].as_array().into_iter().flatten() {
        let (id, name) = (word(k, "id"), word(k, "name"));
        let there = of.get(&id).or(of.get(&name)).cloned().map_or_else(|| {
            let new = format!("{source}/{id}");
            map.set("kinds", &new, json!({ "name": if name.is_empty() { &id } else { &name }, "group": word(k, "group"), "again": k["again"] == true, "aside": k["aside"] == true }))?;
            Ok::<_, String>(new)
        }, Ok)?;
        of.entry(id).or_insert(there.clone());
        of.entry(name).or_insert(there);
    }
    let chart = |t: &str| if t.is_empty() { base.charts.first() } else { base.charts.iter().find(|c| c["id"] == t).or_else(|| base.charts.iter().find(|c| c["name"] == t && c["under"].is_null())) }.map(|c| text(c, "id"));
    let mut near: HashMap<(&str, &str), Vec<&Known>> = HashMap::new();
    for (p, _) in &base.places { near.entry((&*p.kind, &*p.chart)).or_default().push(p); }
    let mut taken = HashSet::new();
    for (n, p) in all.iter().enumerate() {
        let (kind, at) = (word(p, "kind"), word(p, "chart"));
        let (Some(k), Some(c)) = (of.get(&kind), chart(&at)) else { return Err(format!("place {n}: its kind \"{kind}\" or its chart \"{at}\" is not known")) };
        let (Some(x), Some(y)) = (p["x"].as_f64(), p["y"].as_f64()) else { return Err(format!("place {n}: no `x` and `y`")) };
        let (x, y) = (x * by.0 + from.0, y * by.1 + from.1);
        let on = base.level(c);
        let mut close: Vec<(f64, &str)> = near.get(&(k.as_str(), on.0)).into_iter().flatten().filter(|o| together(o.level(), on)).map(|o| ((o.x - x).hypot(o.y - y), &*o.id)).filter(|a| a.0 <= 3.0 * SAME).collect();
        close.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A free one, and clearly nearer than any other.
        let one = close.first().filter(|a| a.0 <= SAME && close.get(1).is_none_or(|b| a.0 * 2.0 <= b.0 || a.0 < 0.5) && !taken.contains(a.1)).map(|a| a.1);
        let mut new = json!({ "kind": k, "x": x, "y": y, "chart": c });
        for w in SAYS { if !p[w].is_null() { new[w] = p[w].clone(); } }
        let area = word(p, "area");
        if let Some(a) = base.areas.iter().find(|a| !area.is_empty() && (a.id == area || a.name == area)) { new["area"] = json!(a.id); }
        let id = one.map_or_else(|| format!("{source}/{}", Some(word(p, "id")).filter(|i| !i.is_empty()).unwrap_or(n.to_string())), |o| { taken.insert(o); o.to_string() });
        if map.places.contains_key(&id) { return Err(format!("two places have the id \"{id}\"")); }
        map.set("places", &id, new)?;
    }
    Ok((map, source))
}
/// Text, or a number that stands for one.
fn word(v: &Value, key: &str) -> String { match &v[key] { Value::String(s) => s.trim().into(), Value::Number(n) => n.to_string(), _ => String::new() } }

// ------------------------------------------------------------------------------------- all maps of a game

/// What is known of a map without reading it.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card { pub name: String, pub by: String, pub home: String, /// What tells where it came from; nothing for one made here.
    pub source: String, /// When it was made and when it was last changed, in Unix milliseconds.
    pub at: u64, pub changed: u64, /// Counts the changes; and for which of them, over which version of the game's map, the file for plugins was made.
    pub rev: u32, laid: String, pub number: usize, pub same: usize, /// When it was thrown away.
    #[serde(skip_serializing_if = "Option::is_none")] gone: Option<u64> }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct List { /// The map in use, nothing for the game's own.
    now: String, /// The game's own map, and that with what he has changed on it.
    base: Card, own: Card, maps: BTreeMap<String, Card>, /// Which grid the positions on each chart are in now.
    grids: BTreeMap<String, u32>, /// And how what lies on its other grids comes onto that, for what others have made: see `Ground`.
    was: BTreeMap<String, Vec<(u32, [f64; 4])>>, /// Of each floor that plugins only know as another chart that one.
    under: Option<BTreeMap<String, String>>, /// Marks and other places and routes that he has thrown away, `place/<id>` and so on, until it is known where others see them.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")] thrown: BTreeSet<String>, #[serde(flatten)] rest: Object<String, Value> }
impl Form for List { const NAME: &'static str = "maps"; const NOW: u32 = 1; }
/// `routes.json`. `now`: the one that he follows.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Routes { now: String, pub routes: Entries, #[serde(flatten)] rest: Object<String, Value> }
impl Form for Routes { const NAME: &'static str = "routes"; const NOW: u32 = 1; }

pub struct Maps { me: Me, /// What is made for plugins; it can be made again at any time, so it is no part of `me`.
    made: PathBuf, list: Kept<List>, routes: Kept<Routes>, ways: Kept<Ways>, /// The one read last.
    open: Option<(String, Kept<Map>)>, /// Counts what was written since the program began, so that the page knows when to read again.
    written: u64, /// From which state of ways and marks what plugins have was made, and what tells that from another.
    given: Option<(String, String)>, /// Of which run and which map `trail.json` is.
    trail: Option<String>, /// The ways of the others, one to a place, and how often they became others. They lie with what is online, not here.
    others: (BTreeMap<String, Value>, u64), /// A file that he brings, while he is asked for its columns: what is in it, its name and they.
    pub asked: Option<(String, String, Vec<String>)>, /// Of what kind each place of the game's map is, once somebody has asked for it.
    kinds: Option<HashMap<String, String>>, beside: Beside, /// What was found broken since the hub looked last.
    pub healed: Vec<String>, /// What was written to the disk since then, for the log.
    pub stored: Vec<String> }

/// To the disk at once: he has done it, and sees it done.
fn write<T: Form>(k: &mut Kept<T>, stored: &mut Vec<String>) -> Result<(), String> {
    if k.later { return Err("made by a newer Buoy, so it stays as it is".into()); }
    let Some(p) = k.take() else { return Ok(()) };
    let begun = std::time::Instant::now();
    p.write().inspect_err(|_| k.again(&p))?;
    stored.push(p.said(begun.elapsed().as_secs_f64() * 1000.0));
    Ok(())
}
fn open<T: Form>(me: &Me, name: &str, told: &mut Vec<String>) -> Result<Kept<T>, String> {
    let (mut k, healed) = me.open::<T>(name)?;
    if let Some(h) = healed {
        told.push(format!("{name} was broken; went back to {}", match h { Healed::Copy => "the copy before it".into(), Healed::Backup(day) => format!("the backup of {day}"), Healed::Nothing => "nothing".into() }));
        if !k.later { write(&mut k, &mut vec![])?; }
    }
    Ok(k)
}
/// Where in a game's folder lies what a fact calls by a name of ours, for whoever looks into it from outside.
pub fn made(state: &Path, name: &str) -> Option<PathBuf> {
    let name = name.strip_prefix(MY)?;
    Some(state.join("made").join(if name == "given.json" { WAYS } else { name })).filter(|_| !name.contains(".."))
}
fn file_of(id: &str) -> String { if id.is_empty() { CHANGES.into() } else { format!("sets/{id}/map.json") } }

impl Maps {
    /// `made`: a folder for what plugins read. Also what was wrong, for the log.
    pub fn open(me: Me, made: PathBuf, now: u64) -> Result<(Maps, Vec<String>), String> {
        let mut told = vec![];
        let mut list = open::<List>(&me, "maps.json", &mut told)?;
        // A map whose name is not in the list is there all the same: the list was lost, or is older than the map.
        let there: BTreeSet<String> = me.names("sets").iter().filter_map(|n| n.split_once('/')).filter(|n| good(n.0) && n.1 == "map.json").map(|n| n.0.to_string()).collect();
        for id in there.iter().filter(|i| !list.maps.contains_key(*i)).cloned().collect::<Vec<_>>() {
            let m = match open::<Map>(&me, &file_of(&id), &mut told) { Ok(m) => m, Err(e) => { told.push(e); continue } };
            let at = std::fs::metadata(me.at(&file_of(&id))).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            list.change().maps.insert(id, Card { name: m.map.name.clone(), by: m.map.by.clone(), home: m.map.home.clone(), at, changed: at, number: m.places.values().filter(|e| !is_mark(e)).count(), ..Card::default() });
        }
        for id in list.maps.iter().filter(|m| m.1.gone.is_some_and(|t| now > t + GONE_MS)).map(|m| m.0.clone()).collect::<Vec<_>>() {
            let dir = me.at("sets").join(&id);
            if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() { let _ = std::fs::remove_dir_all(made.join(&id)); list.change().maps.remove(&id); }
        }
        let (routes, ways) = (open(&me, ROUTES, &mut told)?, open(&me, WAYS, &mut told)?);
        let mut all = Maps { me, made, list, routes, ways, open: None, written: 0, given: None, trail: None, others: Default::default(), asked: None, kinds: None, beside: Beside::default(), healed: vec![], stored: vec![] };
        // Ours is always there, also in a list of before it.
        if !all.list.maps.contains_key(OURS) { all.list.change().maps.insert(OURS.into(), Card { name: OURS_NAME.into(), source: OURS.into(), ..Card::default() }); }
        if !all.is(&all.list.now) { all.list.change().now.clear(); }
        if !all.list.later { write(&mut all.list, &mut all.stored)?; }
        let (healed, told) = told.into_iter().partition(|t| t.contains(" was broken; "));
        all.healed = healed;
        Ok((all, told))
    }
    /// Whether there is such a map; without a name it is the game's.
    fn is(&self, id: &str) -> bool { id.is_empty() || self.list.maps.get(id).is_some_and(|m| m.gone.is_none()) }
    pub fn now(&self) -> &str { &self.list.now }
    /// Unknown charts use the first coordinate grid.
    pub fn grid(&self, chart: &str) -> u32 { self.list.grids.get(chart).copied().unwrap_or(1) }
    /// The chart as which plugins know this one.
    pub fn below<'s>(&'s self, chart: &'s str) -> &'s str { self.list.under.as_ref().and_then(|u| u.get(chart)).map_or(chart, String::as_str) }
    /// What he has made on a floor, as plugins get it.
    fn known_as(&self, e: &mut Value) { each(e, |s| { let c = text(s, "chart").to_string(); let on = self.below(&c); if on != c { put_on(s, (on, c.as_str())); } }); }
    /// How what lies on this grid of a chart comes onto the one of today. None: nobody knows.
    pub fn onto(&self, chart: &str, grid: u32) -> Option<[f64; 4]> {
        if grid == self.grid(chart) { return Some([1.0, 0.0, 1.0, 0.0]); }
        self.list.was.get(chart)?.iter().find(|w| w.0 == grid).map(|w| w.1)
    }
    /// Brings what somebody else has made onto the grids of today, all of it or nothing: a wrong position is worse than none.
    pub fn ours(&self, e: &mut Value) -> Result<(), String> {
        let mut wrong = Ok(());
        each(e, |s| {
            let (Some(chart), Some(had)) = (chart_of(s).map(String::from), s["grid"].as_u64().map(|g| g as u32)) else { return };
            match self.onto(&chart, had) { Some(_) if had == self.grid(&chart) => {} Some(by) => onto(s, self.grid(&chart), by), None => wrong = Err(format!("{OTHER} {had} of the chart {chart}, here it is {}", self.grid(&chart))) }
        });
        wrong
    }
    /// Where its pictures lie.
    fn at(&self, id: &str) -> PathBuf { self.me.at("sets").join(if id.is_empty() { OWN } else { id }) }
    fn card(&mut self, id: &str) -> Option<&mut Card> { let l = self.list.change(); if id.is_empty() { Some(&mut l.own) } else { l.maps.get_mut(id) } }

    /// Reads it, if it is not the one that is open.
    pub fn map(&mut self, id: &str) -> Result<&Map, String> {
        if !self.is(id) { return Err(format!("no map \"{id}\"")); }
        if self.open.as_ref().is_none_or(|o| o.0 != id) {
            let file = file_of(id);
            let m = open::<Map>(&self.me, &file, &mut self.healed)?;
            // One that is not there is not an empty one, unless it is what he has changed on the game's or on ours.
            if !id.is_empty() && id != OURS && !self.me.at(&file).exists() { return Err(format!("the map {id} is not there")); }
            self.open = Some((id.into(), m));
        }
        self.open.as_ref().map(|o| &*o.1).ok_or_else(String::new)
    }
    fn keep(&mut self, id: &str, m: Map) -> Result<(), String> {
        if self.map(id)? == &m { return Ok(()); }
        self.written += 1;
        let Some((_, k)) = &mut self.open else { return Ok(()) };
        *k.change() = m;
        // What is not on the disk is not there: he is told, and does it again.
        write(k, &mut self.stored).inspect_err(|_| self.open = None)
    }
    pub fn ways(&self) -> &Ways { &self.ways }
    pub fn routes(&self) -> &Entries { &self.routes.routes }
    fn keep_ways(&mut self, w: Ways) -> Result<(), String> {
        if *self.ways == w { return Ok(()); }
        self.written += 1;
        let was = self.ways.clone();
        *self.ways.change() = w;
        write(&mut self.ways, &mut self.stored).inspect_err(|_| *self.ways.change() = was)
    }
    fn keep_routes(&mut self, r: Routes) -> Result<(), String> {
        if *self.routes == r { return Ok(()); }
        self.written += 1;
        let was = self.routes.clone();
        *self.routes.change() = r;
        write(&mut self.routes, &mut self.stored).inspect_err(|_| *self.routes.change() = was)
    }

    /// Sets entries, all or none of them: `[part, id, entry]`, where null takes the entry away. Ways and routes are the same on every map.
    pub fn change(&mut self, id: &str, of: &[Value], now: u64) -> Result<(), String> {
        let (mut w, mut r, mut m) = (None, None, None);
        // Whether plugins see something of it: a mark or a note is no reason for them to read the whole map anew.
        let mut seen = false;
        for o in of {
            let (part, key, mut e) = (o[0].as_str().unwrap_or(""), o[1].as_str().unwrap_or(""), o[2].clone());
            self.on_grid(&mut e);
            self.of_kind(&mut e);
            if part == "ways" { w.get_or_insert_with(|| self.ways.clone()).set(key, e)?; }
            else if part == "routes" { put(&mut r.get_or_insert_with(|| self.routes.clone()).routes, part, key, e)?; }
            else {
                if m.is_none() { m = Some(self.map(id)?.clone()); }
                if let Some(m) = &mut m {
                    seen |= part != "notes" && [m.places.get(key), Some(&e)].into_iter().flatten().any(|e| !e.is_null() && !is_mark(e) || part != "places");
                    m.set(part, key, e)?;
                }
            }
        }
        let thrown: Vec<String> = of.iter().filter(|o| o[2].is_null()).filter_map(|o| Some(format!("{}/{}", match o[0].as_str()? { "routes" => "route", "places" => "place", _ => return None }, o[1].as_str()?))).collect();
        if !thrown.is_empty() && !self.list.later { self.list.change().thrown.extend(thrown); write(&mut self.list, &mut self.stored)?; }
        if let Some(m) = m {
            self.keep(id, m)?;
            if let Some(c) = self.card(id) { c.changed = now; if seen { c.rev += 1; } }
            write(&mut self.list, &mut self.stored)?;
        }
        if let Some(mut r) = r { if !r.routes.contains_key(&r.now) { r.now.clear(); } self.keep_routes(r)?; }
        w.map_or(Ok(()), |w| self.keep_ways(w))
    }
    /// Beside every chart stands which grid of it is meant: where nobody has said it, the one of today.
    fn on_grid(&self, e: &mut Value) {
        each(e, |s| if s["grid"].is_null() && let Some(g) = chart_of(s).map(|c| self.grid(c)) { s["grid"] = json!(g); });
    }
    /// And beside every place its kind, by which it is found again when the game's map has another id for it.
    fn of_kind(&self, e: &mut Value) {
        let Some(all) = &self.kinds else { return };
        each(e, |s| if s["kind"].is_null() && let Some(k) = s["to"].as_str().or(s["id"].as_str()).and_then(|i| all.get(i)) { s["kind"] = json!(k); });
    }
    /// Whether `of_kind` has to be told first what there is.
    pub fn asks(&self, of: &[Value]) -> bool { self.kinds.is_none() && of.iter().any(|o| ["routes", "ways", "notes"].iter().any(|p| o[0] == *p)) }
    pub fn know(&mut self, base: &Base) { self.kinds = Some(base.places.iter().map(|(p, _)| (p.id.to_string(), p.kind.to_string())).collect()); }
    pub fn knows(&self) -> bool { self.kinds.is_some() }
    /// Whether the game's own map has this place, or places of this kind. As long as that is not known: no.
    pub fn game_has(&self, place: &str) -> bool { self.kinds.as_ref().is_some_and(|k| k.contains_key(place)) }
    pub fn game_has_kind(&self, kind: &str) -> bool { self.kinds.as_ref().is_some_and(|k| k.values().any(|k| k == kind)) }
    /// Whether others have found it, and he sees that: then everybody knows it by this id.
    pub fn others_have(&self, place: &str) -> bool { self.list.now == OURS && self.beside.finds.contains_key(place) }
    /// Whether they know something else than before.
    pub fn beside(&mut self, new: Beside) -> bool { let other = self.beside != new; self.beside = new; other }
    /// Whether one of his maps has this place of his own. As long as one of them cannot be read: yes.
    pub fn holds(&mut self, place: &str) -> bool {
        let others = self.list.maps.iter().filter(|m| m.1.gone.is_none()).map(|m| m.0.clone());
        let all: Vec<String> = [self.list.now.clone(), String::new()].into_iter().chain(others).collect();
        all.iter().any(|id| self.map(id).map_or(true, |m| m.places.get(place).is_some_and(Value::is_object)))
    }
    /// One more thing of his own; its id. A way or a route is one of the game, all else of this map alone.
    pub fn add_to(&mut self, map: &str, part: &str, entry: Value, now: u64) -> Result<String, String> {
        let new = id();
        self.change(map, &[json!([part, new, entry])], now)?;
        Ok(new)
    }
    /// Its id. `from`: the map it begins as, or nothing for the game's.
    pub fn create(&mut self, name: &str, from: &str, now: u64) -> Result<String, String> {
        let mut m = self.map(from)?.clone();
        // One that he makes out of ours is his: it has nothing of others but what lies in it.
        let (by, home) = if from == OURS { Default::default() } else { (std::mem::take(&mut m.map.by), std::mem::take(&mut m.map.home)) };
        m.map = about(name, &by, &home)?;
        let card = self.list.maps.get(from).unwrap_or(&self.list.base).clone();
        let id = self.add(m, String::new(), now)?;
        // Its pictures go with it.
        for f in std::fs::read_dir(self.at(from)).into_iter().flatten().flatten().filter(|f| picture(&f.file_name().to_string_lossy())) { std::fs::copy(f.path(), self.at(&id).join(f.file_name())).map_err(|e| e.to_string())?; }
        if let Some(c) = self.card(&id) { (c.number, c.same) = (card.number, card.same.max(if from.is_empty() { card.number } else { 0 })); }
        write(&mut self.list, &mut self.stored)?;
        Ok(id)
    }
    /// A map from elsewhere. A newer one takes the place of the one that came from there before, unless he has worked on that.
    pub fn bring(&mut self, mut m: Map, source: String, pictures: Pictures, now: u64) -> Result<String, String> {
        for e in [&mut m.places, &mut m.areas, &mut m.grounds, &mut m.routes, &mut m.ways].into_iter().flat_map(|l| l.values_mut()) { self.ours(e)?; }
        let (whose, mut w, mut r) = (whose(&m.map), self.ways.clone(), self.routes.clone());
        w.take(&std::mem::take(&mut m.ways), &whose)?;
        for (i, mut e) in std::mem::take(&mut m.routes) {
            // His own that comes back to him is the one he has.
            if r.routes.get(&i).is_some_and(|o| o["by"].is_null()) { continue }
            if e["by"].is_null() { e["by"] = json!(whose); }
            put(&mut r.routes, "routes", &i, e)?;
        }
        self.keep_ways(w)?;
        self.keep_routes(r)?;
        let old: Vec<String> = self.list.maps.iter().filter(|(_, c)| c.gone.is_none() && c.source == source && c.changed == c.at).map(|c| c.0.clone()).collect();
        let used = old.contains(&self.list.now);
        let id = self.add(m, source, now)?;
        for (n, b) in pictures { files::put(&self.at(&id).join(n), &b)?; }
        for o in old { self.drop(&o, now)?; }
        if used { self.list.change().now = id.clone(); write(&mut self.list, &mut self.stored)?; }
        Ok(id)
    }
    fn add(&mut self, mut m: Map, source: String, now: u64) -> Result<String, String> {
        if self.list.maps.values().filter(|m| m.gone.is_none()).count() >= MAPS { return Err("too many maps".into()); }
        for e in m.places.values_mut().chain(m.areas.values_mut()).chain(m.grounds.values_mut()) { self.on_grid(e); }
        let new = id();
        let card = Card { name: m.map.name.clone(), by: m.map.by.clone(), home: m.map.home.clone(), source, at: now, changed: now, number: m.places.values().filter(|e| !is_mark(e)).count(), ..Card::default() };
        let (mut k, _) = self.me.open::<Map>(&file_of(&new))?;
        *k.change() = m;
        write(&mut k, &mut self.stored)?;
        self.open = Some((new.clone(), k));
        self.list.change().maps.insert(new.clone(), card);
        write(&mut self.list, &mut self.stored)?;
        Ok(new)
    }
    pub fn name(&mut self, id: &str, name: &str) -> Result<(), String> {
        if id.is_empty() || id == OURS { return Err("this map has its name".into()); }
        let mut m = self.map(id)?.clone();
        m.map = about(name, &m.map.by, &m.map.home)?;
        let name = m.map.name.clone();
        self.keep(id, m)?;
        if let Some(c) = self.card(id) { c.name = name; c.rev += 1; }
        write(&mut self.list, &mut self.stored)
    }
    /// A picture of his own to lie on the ground, beside the map; an entry of `grounds` then says where.
    pub fn picture(&self, id: &str, name: &str, data: &str) -> Result<(), String> {
        if !self.is(id) { return Err(format!("no map \"{id}\" of his own")); }
        let b = from_base64(data).filter(|b| picture(name) && image(b)).ok_or("no good picture")?;
        files::put(&self.at(id).join(name), &b)
    }
    /// All of a map in one file, for friends: what `any` reads, with his marks and their pictures. The routes and ways that he has made himself
    /// go with it, and nothing of what he has written for himself.
    pub fn export(&mut self, id: &str) -> Result<Vec<u8>, String> {
        let own = self.ways.own();
        let routes: Entries = self.routes.routes.iter().filter(|r| r.1["by"].is_null()).map(|(i, r)| (i.clone(), r.clone())).collect();
        let game = self.list.base.name.clone();
        let m = self.map(id)?;
        let names: BTreeSet<String> = m.grounds.values().map(|g| text(g, "file")).chain(m.places.values().map(|p| text(p, "photo"))).filter(|n| picture(n)).map(String::from).collect();
        let mut v = serde_json::to_value(m).map_err(|e| e.to_string())?;
        if let Some(o) = v.as_object_mut() { o.remove("notes"); }
        (v["buoy"], v["id"]) = (json!(FORM), json!(id));
        if m.map.name.is_empty() { v["map"]["name"] = json!(game); }
        for (part, l) in [("ways", own), ("routes", routes)].into_iter().filter(|o| !o.1.is_empty()) { v[part] = json!(l); }
        for n in &names { v["pictures"][n] = json!(base64(&std::fs::read(self.at(id).join(n)).map_err(|e| e.to_string())?)); }
        serde_json::to_vec(&v).map_err(|e| e.to_string())
    }
    /// One route in a file, for a friend. `who`: the name under which this player shows what he has made.
    pub fn export_route(&self, id: &str, game: &str, who: &str) -> Result<Vec<u8>, String> {
        let mut e = self.routes.routes.get(id).ok_or_else(|| format!("no route \"{id}\""))?.clone();
        if e["by"].is_null() { e["by"] = json!(who); }
        if let Some(o) = e.as_object_mut() { for k in ["at", "from", "sorts"] { o.remove(k); } }
        serde_json::to_vec(&json!({ "buoy": ROUTE, "game": game, "route": e })).map_err(|e| e.to_string())
    }
    /// A route out of such a file comes beside those that are here, with an id of its own: what it is called, and how many of its places the
    /// map in use does not have. It stays the one of whoever made it, also if that one does not say who he is.
    pub fn bring_route(&mut self, t: &str, game: &str, base: &Base, now: u64) -> Result<(String, usize), String> {
        let mut v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        if v["buoy"] != ROUTE || v["game"] != game { return Err(format!("no route of {game}")); }
        let mut e = v["route"].take();
        if e["stops"].as_array().is_none_or(|s| s.is_empty()) { return Err("no stops in it".into()); }
        (e["by"], e["at"]) = (json!(text(&e, "by")), json!(now));
        if let Some(o) = e.as_object_mut() { o.remove("from"); }
        let id = self.add_to("", "routes", e, now)?;
        // Its friend may have an older map of the game, or a newer one.
        self.settle(base, &mut vec![])?;
        let map = self.list.now.clone();
        let m = self.map(&map)?;
        let has: HashSet<String> = base.places.iter().map(|p| &*p.0.id).filter(|i| m.places.get(*i).map_or(!m.only, |e| *e != false)).map(String::from).chain(m.places.iter().filter(|e| e.1.is_object()).map(|e| e.0.clone())).collect();
        let r = &self.routes.routes[&id];
        Ok((text(r, "name").into(), r["stops"].as_array().into_iter().flatten().filter(|s| s["id"].as_str().is_some_and(|i| !has.contains(i))).count()))
    }
    /// Throws it away; it stays on the disk for a month.
    pub fn drop(&mut self, id: &str, now: u64) -> Result<(), String> {
        if id == OURS { return Err("our map stays".into()); }
        let l = self.list.change();
        l.maps.get_mut(id).filter(|c| c.gone.is_none()).ok_or_else(|| format!("no map \"{id}\""))?.gone = Some(now);
        if l.now == id { l.now.clear(); }
        write(&mut self.list, &mut self.stored)
    }
    pub fn take(&mut self, id: &str) -> Result<(), String> {
        self.map(id)?;
        let l = self.list.change();
        l.now = id.into();
        write(&mut self.list, &mut self.stored)
    }
    /// The route to follow, or none.
    pub fn follow(&mut self, route: &str) -> Result<(), String> {
        if !route.is_empty() && !self.routes.routes.contains_key(route) { return Err(format!("no route \"{route}\"")); }
        let mut r = self.routes.clone();
        r.now = route.into();
        self.keep_routes(r)
    }
    /// The kinds that he has put on a map of his own, those of which he has most first: what the key over the game puts down after a mark.
    pub fn kinds(&mut self, id: &str) -> Vec<String> {
        let Ok(m) = self.map(id) else { return vec![] };
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for e in m.places.values().filter(|e| e["was"].is_null() && !is_mark(e)) { if let Some(k) = e["kind"].as_str() { *n.entry(k).or_default() += 1; } }
        let mut all: Vec<(&str, usize)> = n.into_iter().collect();
        all.sort_by_key(|k| std::cmp::Reverse(k.1));
        all.into_iter().map(|k| k.0.to_string()).collect()
    }
    /// As the fact `route@1` has it.
    pub fn route(&self) -> Option<Value> {
        let r = self.routes.routes.get(&self.routes.now)?;
        let mut r = json!({ "id": self.routes.now, "name": r["name"], "loop": r["loop"] == true, "stops": r["stops"] });
        self.known_as(&mut r);
        Some(r)
    }
    /// Whose route he follows, if it is by somebody else and one of these places is on it.
    pub fn route_to(&self, ids: &BTreeSet<&str>) -> Option<&str> {
        let r = self.routes.routes.get(&self.routes.now)?;
        r["stops"].as_array()?.iter().any(|s| s["id"].as_str().is_some_and(|i| ids.contains(i))).then(|| r["from"].as_str())?
    }
    /// What he has put on our map himself, and what he has changed there: all of it is his alone until he shares it.
    pub fn on_ours(&mut self) -> Entries { self.map(OURS).map_or_else(|_| Entries::new(), |m| m.places.clone()) }
    /// What he has put down on the map in use to be read.
    pub fn marks(&mut self) -> Vec<(String, Value)> {
        let now = self.list.now.clone();
        self.map(&now).map_or(vec![], |m| m.places.iter().filter(|e| is_mark(e.1)).map(|(i, e)| (i.clone(), e.clone())).collect())
    }
    /// The picture that was made as he put this mark down, from now on beside its map.
    pub fn photo(&mut self, map: &str, mark: &str, b: &[u8], now: u64) -> Result<(), String> {
        let (name, mut e) = (format!("{mark}.jpg"), self.map(map)?.places.get(mark).filter(|e| is_mark(e)).cloned().ok_or("the mark is gone")?);
        if !picture(&name) { return Err("no good name".into()); }
        files::put(&self.at(map).join(&name), b)?;
        e["photo"] = json!(name);
        self.change(map, &[json!(["places", mark, e])], now)
    }
    /// What he saw last in the game, beside this map under a name that an entry of his is about to have; and it again.
    pub fn shot(&self, map: &str, name: &str, b: &[u8]) -> Result<(), String> {
        if !self.is(map) || !name.strip_suffix(".jpg").is_some_and(ways::whole) { return Err("no good name".into()); }
        files::put(&self.at(map).join(name), b)
    }
    pub fn shots_of(&mut self, note: &str) -> Vec<Vec<u8>> {
        let now = self.list.now.clone();
        let Some(e) = self.map(&now).ok().and_then(|m| m.notes.get(note).cloned()) else { return vec![] };
        std::iter::once(text(&e, "photo")).chain(e["more"].as_array().into_iter().flatten().filter_map(Value::as_str)).filter(|n| picture(n)).filter_map(|n| std::fs::read(self.at(&now).join(n)).ok()).collect()
    }
    /// Pictures of marks and notes that are gone from the map in use go too: not at once, for he may take that back.
    pub fn tidy(&mut self) {
        let now = self.list.now.clone();
        let Ok(m) = self.map(&now) else { return };
        let stay: BTreeSet<String> = m.places.values().chain(m.notes.values()).flat_map(|e| std::iter::once(text(e, "photo")).chain(e["more"].as_array().into_iter().flatten().filter_map(Value::as_str))).map(String::from).collect();
        for f in std::fs::read_dir(self.at(&now)).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if n.strip_suffix(".jpg").is_some_and(ways::whole) && !stay.contains(&n) { let _ = std::fs::remove_file(f.path()); }
        }
    }
    /// As the fact `ways@1` has them, with the marks of the map in use; nothing while there are none. The file is made when it is another one
    /// than before.
    pub fn given(&mut self) -> Result<Option<Value>, String> {
        let of = format!("{} {} {} {}", self.ways.rev(), self.others.1, self.written, self.list.now);
        if self.given.as_ref().is_none_or(|g| g.0 != of) {
            let mut marks: Object<String, Value> = self.marks().into_iter().map(|(i, e)| {
                let mut l = json!({ "sign": text(&e, "kind").trim_start_matches(signs::KIND), "words": text(&e, "tip") });
                for k in ["chart", "grid", "x", "y", "z"] { if !e[k].is_null() { l[k] = e[k].clone(); } }
                (i, l)
            }).collect();
            let mut ways = self.ways.given();
            for (to, w) in &self.others.0 { ways.entry(to.clone()).or_insert_with(|| w.clone()); }
            for e in marks.iter_mut().map(|m| m.1).chain(ways.values_mut()) { self.known_as(e); }
            let word = if marks.is_empty() && ways.is_empty() { String::new() } else {
                let t = json!({ "lamps": marks, "ways": ways }).to_string();
                let word = format!("{}{:x}", sum(&t), t.len());
                if self.given.as_ref().is_none_or(|g| g.1 != word) { files::put(&self.made.join(WAYS), t.as_bytes())?; }
                word
            };
            self.given = Some((of, word));
        }
        Ok(self.given.as_ref().filter(|g| !g.1.is_empty()).map(|g| json!({ "file": format!("{MY}given.json"), "version": g.1 })))
    }

    /// Whether this way to that place is one of the others', and not his own.
    pub fn by_others(&self, place: &str, way: &str) -> bool { self.others.0.get(place).is_some_and(|w| w["id"] == way) }
    /// Whether they are others than before. To a place to which he has a way of his own that one leads.
    pub fn led_by(&mut self, ways: BTreeMap<String, Value>) -> bool { let new = self.others.0 != ways; if new { self.others = (ways, self.others.1 + 1); } new }
    /// The payload of `places@1` for this map, laid over the one of the game's plugin, whose file `read` gets. None: that one itself.
    pub fn lay(&mut self, id: &str, version: &str, read: impl FnOnce() -> Result<Vec<u8>, String>, told: &mut Vec<String>) -> Result<Option<Value>, String> {
        let file = self.made.join(if id.is_empty() { OWN } else { id }).join("places.json");
        let word = if id == OURS { self.beside.word() } else { String::new() };
        let said = |c: &Card| format!("{version} {}{word}", c.rev);
        let payload = |c: &Card| json!({ "file": format!("{MY}{}/places.json", if id.is_empty() { OWN } else { id }), "version": format!("{id} {}", said(c)) });
        let first = self.list.base.laid != version || self.list.under.is_none();
        let plain = |m: &mut Maps| Ok::<bool, String>(id.is_empty() && m.map("")?.is_plain());
        if !first {
            if plain(self)? { return Ok(None); }
            if let Some(c) = if id.is_empty() { Some(&self.list.own) } else { self.list.maps.get(id) }.filter(|c| c.laid == said(c) && file.exists()) { return Ok(Some(payload(c))); }
        }
        let bytes = read()?;
        let base = Base::read(&bytes)?;
        if first {
            self.know(&base);
            self.settle(&base, told)?;
            let (a, number) = base.about();
            self.list.change().base = Card { name: a.name, by: a.by, home: a.home, number, same: number, laid: version.into(), ..Card::default() };
            write(&mut self.list, &mut self.stored)?;
        }
        if plain(self)? { return Ok(None); }
        let name = if id.is_empty() { OWN } else { id };
        let whose_places = { let a = base.about().0; (if a.by.is_empty() { a.name } else { a.by }, a.home) };
        let laid = if id == OURS {
            let bytes = bare(&bytes)?;
            let (base, about, others) = (Base::read(&bytes)?, About { name: OURS_NAME.into(), by: whose_places.0.clone(), home: whose_places.1.clone() }, std::mem::take(&mut self.beside));
            // Whose places they are stands on it.
            let laid = self.map(id).cloned().and_then(|mut own| { own.map = about; lay(name, &own, &base, &others) });
            self.beside = others;
            laid?
        } else { lay(name, self.map(id)?, &base, &Beside::default())? };
        if !laid.was.is_empty() {
            let mut m = self.map(id)?.clone();
            for (k, w) in &laid.was { if let Some(e) = m.places.get_mut(k).filter(|e| e.is_object()) { e["was"] = w.clone(); self.on_grid(e); } }
            self.keep(id, m)?;
        }
        files::put(&file, &laid.bytes)?;
        let c = self.card(id).ok_or("no such map")?;
        (c.number, c.same) = (laid.number, laid.same);
        if id == OURS { (c.by, c.home) = whose_places; }
        c.laid = said(c);
        let p = payload(c);
        write(&mut self.list, &mut self.stored)?;
        Ok(Some(p))
    }
    /// Where he went last, as a route: the newest of his runs on which he took something, or else on which he went anywhere. `tracks`: where they lie.
    pub fn trail(&mut self, tracks: &Path, version: &str, base: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<(), String> {
        let mut runs: Vec<_> = std::fs::read_dir(tracks).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jsonl")).filter_map(|f| { let m = f.metadata().ok()?; Some((m.modified().ok()?, m.len(), f.path())) }).collect();
        runs.sort();
        let Some(newest) = runs.last().map(|r| format!("{version} {:?} {}", r.0, r.1)) else { self.trail = None; return Ok(()) };
        if self.trail.as_ref() == Some(&newest) { return Ok(()); }
        let base = base()?;
        let base = Base::read(&base)?;
        let ground = Ground::new(&base);
        let mut best: Option<Value> = None;
        for (_, _, path) in runs.iter().rev().take(RUNS) {
            let Some((walk, grids)) = std::fs::read_to_string(path).ok().and_then(|t| Walk::read(&t)) else { continue };
            let took = walk.sum().1 > 0;
            if best.is_some() && !took { continue; }
            let (Some(mut r), mut told) = (walk.route("", walk.ended()), vec![]) else { continue };
            each(&mut r, |s| {
                let c = text(s, "chart").to_string();
                ground.moved(s, &c, &grids, &mut told);
                if let Some(p) = s["id"].as_str().and_then(|id| ground.known.get(id)) { s["id"] = json!(p.id); }
            });
            // On a grid from which nobody knows the way to today's it would lie somewhere else.
            if !told.is_empty() { continue; }
            best = Some(r);
            if took { break; }
        }
        files::put(&self.made.join(TRAIL), best.unwrap_or_default().to_string().as_bytes())?;
        self.trail = Some(newest);
        Ok(())
    }
    /// Another number whenever something has changed.
    pub fn written(&self) -> u64 { self.written }
    /// Those that he has made himself and not thrown away: when each was made, and when it was changed.
    pub fn made(&self) -> Vec<(String, u64, u64)> { self.list.maps.iter().filter(|m| m.1.gone.is_none() && m.1.source.is_empty()).map(|(i, c)| (i.clone(), c.at, c.changed)).collect() }
    /// Whether he has thrown this place away himself, alone or with the map that it was on. One that is only missing was in a broken file.
    pub fn threw(&mut self, place: &str) -> bool {
        if self.holds(place) { return false; }
        if self.list.thrown.contains(&format!("place/{place}")) { return true; }
        let gone: Vec<String> = self.list.maps.iter().filter(|m| m.1.gone.is_some()).map(|m| m.0.clone()).collect();
        gone.iter().any(|id| open::<Map>(&self.me, &file_of(id), &mut self.healed).is_ok_and(|m| m.places.contains_key(place)))
    }
    /// The places, routes or maps that he has thrown away himself: what is only missing is none of them.
    pub fn thrown(&self, what: &str) -> BTreeSet<String> {
        if what == "map" { return self.list.maps.iter().filter(|m| m.1.gone.is_some()).map(|m| m.0.clone()).collect(); }
        self.list.thrown.iter().filter_map(|t| t.split_once('/')).filter(|t| t.0 == what).map(|t| t.1.to_string()).collect()
    }
    pub fn told_of_thrown(&mut self) -> Result<(), String> {
        if self.list.thrown.is_empty() || self.list.later { return Ok(()); }
        self.list.change().thrown.clear();
        write(&mut self.list, &mut self.stored)
    }
    /// After the game's map became another one: what he has made is brought onto its grids, and what he has said of a place whose id is
    /// gone goes on with the only one of its kind that lies there now. What finds none stays where he has put it.
    pub fn settle(&mut self, base: &Base, told: &mut Vec<String>) -> Result<(), String> {
        let now = Ground::new(base);
        let ids: Vec<String> = std::iter::once(String::new()).chain(self.list.maps.iter().filter(|m| m.1.gone.is_none()).map(|m| m.0.clone())).collect();
        let (mut his, mut noted) = (HashSet::new(), vec![]);
        for id in ids {
            let mut m = match self.map(&id) { Ok(m) => m.clone(), Err(e) => { told.push(e); continue } };
            for (key, e) in &mut m.places {
                // An entry that says where something is, but not on which chart, says it of the chart where the game had it.
                let chart = Some(text(e, "chart")).filter(|c| !c.is_empty()).or(e["was"]["chart"].as_str()).or(now.known.get(key.as_str()).map(|p| &*p.chart)).unwrap_or_default().to_string();
                now.moved(e, &chart, &self.list.grids, told);
            }
            for e in m.areas.values_mut().chain(m.grounds.values_mut()) { let c = text(e, "chart").to_string(); now.moved(e, &c, &self.list.grids, told); }
            for key in m.places.keys().cloned().collect::<Vec<_>>() {
                let e = &m.places[&key];
                if now.known.contains_key(key.as_str()) || !e["was"].is_object() { continue }
                if let Some(new) = now.same(text(&e["was"], "kind"), &e["was"]).filter(|n| !m.places.contains_key(*n)).map(String::from) && let Some(e) = m.places.remove(&key) { told.push(format!("{} is {} now", crate::journal::own(&key), crate::journal::own(&new))); m.places.insert(new, e); }
            }
            his.extend(m.places.iter().filter(|e| e.1.is_object() && !(only_found(e.1) && now.same(text(e.1, "kind"), e.1).is_some())).map(|e| e.0.clone()));
            if !m.notes.is_empty() { noted.push(id.clone()); }
            self.keep(&id, m)?;
        }
        let grids = self.list.grids.clone();
        let place = |e: &mut Value, told: &mut Vec<String>| {
            each(e, |s| {
                let c = text(s, "chart").to_string();
                now.moved(s, &c, &grids, told);
                let key = if s["to"].is_string() { "to" } else { "id" };
                let Some(id) = s[key].as_str().map(String::from) else { return };
                if let Some(p) = now.known.get(id.as_str()) {
                    if s["kind"].is_null() { s["kind"] = json!(p.kind); }
                    // One of those that are a single one by now.
                    if p.id != id.as_str() { s[key] = json!(p.id); }
                    return
                }
                if his.contains(&id) { return }
                if let Some(new) = now.same(text(s, "kind"), s) { told.push(format!("{} is {} now", crate::journal::own(&id), crate::journal::own(new))); s[key] = json!(new); }
            });
        };
        let (mut r, mut w) = (self.routes.clone(), self.ways.clone());
        for e in r.routes.values_mut().chain(w.ways.values_mut()) { place(e, told); }
        for id in noted { let mut m = self.map(&id)?.clone(); for e in m.notes.values_mut() { place(e, told); } self.keep(&id, m)?; }
        self.keep_routes(r)?;
        self.keep_ways(w)?;
        if self.list.under.as_ref() != Some(&base.under) { self.given = None; }
        let l = self.list.change();
        l.under = Some(base.under.clone());
        l.grids.extend(now.grids.iter().map(|(c, g)| (c.clone(), g.0)));
        l.was.extend(now.grids.iter().map(|(c, g)| (c.clone(), g.1.iter().map(|w| (*w.0, *w.1)).collect())));
        write(&mut self.list, &mut self.stored)
    }
    /// The entries of the map in use, the routes, his ways, and the ways that lead him now, and where he went
    /// last, for the page: each its file, and what tells it from what that was before.
    pub fn mine(&self) -> [Option<(String, String)>; 5] {
        let now = &self.list.now;
        [(if now.is_empty() { format!("{MY}{CHANGES}") } else { format!("{MY}{now}/map.json") }, format!("{now} {}", self.written)), (format!("{MY}{ROUTES}"), self.routes.rev().to_string()), (format!("{MY}{WAYS}"), self.ways.rev().to_string()), (format!("{MY}given.json"), self.given.as_ref().map(|g| g.1.clone()).unwrap_or_default()), (format!("{MY}{TRAIL}"), self.trail.clone().unwrap_or_default())].map(|f| self.file(&f.0).map(|_| f))
    }
    /// One of our files, by the name that plugins and the page have for it.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        let name = name.strip_prefix(MY)?;
        let path = match name.split_once('/') {
            None if name == "given.json" => self.made.join(WAYS),
            // One that an earlier start of the program has made may be old.
            None if name == TRAIL && self.trail.is_some() => self.made.join(TRAIL),
            None if [CHANGES, ROUTES, WAYS].contains(&name) => self.me.at(name),
            Some((id, file)) if id == OWN || self.list.maps.contains_key(id) => match file { "places.json" => self.made.join(id).join(file), "map.json" if id != OWN => self.me.at("sets").join(id).join(file), _ if picture(file) => self.me.at("sets").join(id).join(file), _ => return None },
            _ => return None,
        };
        Some(path).filter(|p| p.is_file())
    }
    /// Which there are, for the page: ours and the game's first, then the newest.
    pub fn all(&self) -> Value {
        let mut all: Vec<(&str, &Card)> = self.list.maps.iter().filter(|m| m.1.gone.is_none()).map(|(i, c)| (i.as_str(), c)).collect();
        all.sort_by_key(|m| std::cmp::Reverse((m.0 == OURS, m.1.at, m.0.to_string())));
        all.insert(1, ("", &self.list.base));
        json!({ "now": self.list.now, "ours": OURS, "route": self.routes.now, "ask": self.asked.as_ref().map(|a| &a.2), "maps": all.into_iter().map(|(i, c)| json!({ "id": i, "name": c.name, "by": c.by, "home": c.home, "number": c.number, "same": c.same, "own": c.source.is_empty() && !i.is_empty(), "at": c.at, "changed": c.changed })).collect::<Vec<_>>() })
    }
}

/// Does it to every part of an entry that says where something is: to itself, to its stops and its spots.
fn each(e: &mut Value, mut f: impl FnMut(&mut Value)) {
    if !e.is_object() { return; }
    f(e);
    for k in ["stops", "spots"] { for s in e.get_mut(k).and_then(Value::as_array_mut).into_iter().flatten() { f(s); } }
}
/// The chart that an entry is about: a changed place of the game's map may say it only of where that was.
fn chart_of(e: &Value) -> Option<&str> { [&e["chart"], &e["was"]["chart"]].into_iter().find_map(|c| c.as_str().filter(|c| !c.is_empty())) }
/// Moves one entry onto the grid `now`.
fn onto(e: &mut Value, now: u32, [a, b, c, d]: [f64; 4]) {
    let on = |v: &mut Value, k: f64, m: f64| if let Some(n) = v.as_f64() { *v = json!(((n * k + m) * 100.0).round() / 100.0); };
    fn at(v: &mut Value, key: &str, f: impl Fn(&mut Value)) { if let Some(v) = v.get_mut(key) { f(v); } }
    for v in [true, false] {
        let o = if v { Some(&mut *e) } else { e.get_mut("was") };
        if let Some(o) = o { at(o, "x", |v| on(v, a, b)); at(o, "y", |v| on(v, c, d)); }
    }
    at(e, "w", |v| on(v, a.abs(), 0.0));
    at(e, "h", |v| on(v, c.abs(), 0.0));
    for p in e.get_mut("shape").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_array_mut) { if let [x, y, ..] = &mut p[..] { on(x, a, b); on(y, c, d); } }
    e["grid"] = json!(now);
}
/// Where the places of the game's map lie now. A chart may say `grid`, which is 1 where nothing stands, and in `was` for each grid that it
/// had before the four numbers a, b, c, d with which x becomes a·x + b and y becomes c·y + d.
struct Ground<'a> { base: &'a Base<'a>, grids: BTreeMap<String, (u32, BTreeMap<u32, [f64; 4]>)>, known: HashMap<&'a str, &'a Known<'a>>, kinds: HashMap<(&'a str, &'a str), Vec<&'a Known<'a>>> }
impl<'a> Ground<'a> {
    fn new(base: &'a Base<'a>) -> Ground<'a> {
        // A floor has the metres of the chart below it.
        let below = |c: &'a Value| base.charts.iter().find(|g| g["id"] == c["under"]).unwrap_or(c);
        let grids = base.charts.iter().map(|c| (text(c, "id").to_string(), below(c))).map(|(id, c)| (id, (c["grid"].as_u64().unwrap_or(1) as u32, c["was"].as_object().into_iter().flatten().filter_map(|(g, n)| {
            let n = [0, 1, 2, 3].map(|i| n[i].as_f64().unwrap_or(f64::NAN));
            // One that cannot be taken back is none: what goes to others goes on the grid that they have.
            (n.iter().all(|n| n.is_finite()) && n[0] != 0.0 && n[2] != 0.0).then_some((g.parse().ok()?, n))
        }).collect()))).collect();
        let mut kinds: HashMap<_, Vec<_>> = HashMap::new();
        for (p, _) in &base.places { kinds.entry((&*p.kind, &*p.chart)).or_default().push(p); }
        let mut known: HashMap<&str, &Known> = base.places.iter().flat_map(|(p, _)| p.of.iter().map(move |o| (o.as_str(), p))).collect();
        known.extend(base.places.iter().map(|(p, _)| (&*p.id, p)));
        Ground { base, grids, known, kinds }
    }
    /// Brings one position onto the grid of today.
    fn moved(&self, e: &mut Value, chart: &str, before: &BTreeMap<String, u32>, told: &mut Vec<String>) {
        let Some((now, was)) = self.grids.get(chart) else { return };
        if !e.is_object() || ["x", "y", "shape"].iter().all(|k| e[*k].is_null()) && !e["was"].is_object() { return; }
        let had = e["grid"].as_u64().map(|g| g as u32).or(before.get(chart).copied()).unwrap_or(*now);
        if had == *now { e["grid"] = json!(now); return; }
        let Some(by) = was.get(&had) else { told.push(format!("chart {chart}: nobody knows how grid {had} lies on {now}")); return };
        onto(e, *now, *by);
    }
    /// The only place of this kind that lies where this one was. How near that is depends on how close they stand: no further than half
    /// of what is between the two of them that are nearest to each other.
    fn same(&self, kind: &str, e: &Value) -> Option<&'a str> {
        let (x, y) = (e["x"].as_f64()?, e["y"].as_f64()?);
        let on = self.base.level(text(e, "chart"));
        let all: Vec<_> = self.kinds.get(&(kind, on.0))?.iter().filter(|p| together(p.level(), on)).collect();
        let mut near: Vec<(f64, &str)> = all.iter().map(|p| ((p.x - x).hypot(p.y - y), &*p.id)).filter(|p| p.0 <= SAME).collect();
        if near.len() != 1 { return None; }
        let (far, id) = near.pop()?;
        let mut by_x: Vec<(f64, f64)> = all.iter().map(|p| (p.x, p.y)).collect();
        by_x.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut least = f64::INFINITY;
        for (i, a) in by_x.iter().enumerate() {
            for b in &by_x[i + 1..] {
                if b.0 - a.0 >= least.min(2.0 * SAME) { break }
                let d = (a.0 - b.0).hypot(a.1 - b.1);
                if d > 0.0 { least = least.min(d); }
            }
        }
        (far <= least / 2.0).then_some(id)
    }
}
/// A place that the program has put there because he found it, and on which he has written nothing.
fn only_found(e: &Value) -> bool { e["within"].is_number() && e.as_object().is_some_and(|o| o.keys().all(|k| ["kind", "chart", "x", "y", "z", "within", "area", "grid"].contains(&k.as_str()))) }
/// Who made a map that came from elsewhere.
fn whose(m: &About) -> String { if m.by.is_empty() { m.name.clone() } else { m.by.clone() } }
/// The folder of a map: an id that was made here.
fn good(id: &str) -> bool { id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> Value {
        json!({ "map": { "name": "城的地图", "by": "某人" }, "rough": true, "charts": [{ "id": "g", "picture": "g.json" }, { "id": "b", "floor": "B1", "area": "s", "name": "地下" }],
            "kinds": [{ "id": "box", "name": "宝箱", "group": "箱", "image": "box.png" }, { "id": "cat", "name": "猫", "group": "收藏", "image": "" }],
            "areas": [{ "id": "a", "name": "甲", "shape": [[-50, -50], [150, -50], [150, 50], [-50, 50]] }, { "id": "s", "name": "乙", "in": "a" }],
            "places": [{ "id": "p1", "kind": "box", "area": "a", "chart": "g", "x": 0, "y": 0, "photo": "1.jpg", "opens": ["p2"] }, { "id": "p2", "kind": "box", "area": "a", "chart": "g", "x": 5, "y": 0 }, { "id": "p3", "kind": "box", "area": "a", "chart": "g", "x": 100, "y": 0, "z": 3 }, { "id": "p4", "kind": "cat", "area": "s", "chart": "b", "x": 1, "y": 1 }] })
    }
    fn laid(id: &str, m: &Map, base: &Value) -> (Value, Laid) {
        let b = base.to_string();
        let l = lay(id, m, &Base::read(b.as_bytes()).unwrap(), &Beside::default()).unwrap();
        (serde_json::from_slice(&l.bytes).unwrap(), l)
    }
    fn place<'a>(v: &'a Value, id: &str) -> &'a Value { v["places"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap_or(&Value::Null) }
    struct Folder(PathBuf);
    impl Folder {
        fn open(&self, now: u64) -> (Maps, Vec<String>) { Maps::open(Me::new(&self.0.join("games").join("g")), self.0.join("made"), now).unwrap() }
        fn new(name: &str) -> Folder { let d = std::env::temp_dir().join(format!("buoy-maps-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); Folder(d) }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    #[test]
    fn a_map_without_a_change_is_the_games() {
        let (v, l) = laid("m", &Map::default(), &town());
        for key in ["places", "kinds", "areas", "charts", "rough"] { assert_eq!(v[key], town()[key], "{key}"); }
        assert_eq!((l.number, l.same, l.was.len()), (4, 4, 0));
    }

    #[test]
    fn only_what_is_touched_is_other() {
        let mut m = Map { map: About { name: "我的".into(), ..About::default() }, ..Map::default() };
        for (part, id, e) in [("places", "p1", json!({ "tip": "看背后", "photo": null })), ("places", "p2", json!(false)), ("places", "p3", json!({ "x": 90.5 })), ("places", "m/1", json!({ "kind": "m/2", "x": 10, "y": 10 })), ("places", "m/3", json!({ "kind": "cat", "x": 500, "y": 0, "chart": "b" })), ("places", "m/5", json!({ "kind": "gone", "x": 1, "y": 1, "or": ["b", "?"] })),
            ("kinds", "m/2", json!({ "name": "好风景" })), ("areas", "m/4", json!({ "name": "农场", "chart": "g", "shape": [[8, 8], [12, 8], [12, 12], [8, 12]] })), ("grounds", "m/6", json!({ "chart": "g", "file": "g6.webp", "x": 0, "y": 0, "w": 10, "h": 5 }))] { m.set(part, id, e).unwrap(); }
        let (v, l) = laid("m", &m, &town());
        assert_eq!((place(&v, "p1")["tip"].clone(), place(&v, "p1").get("photo"), place(&v, "p1")["opens"].clone()), (json!("看背后"), None, json!([])), "what is not there is not opened");
        assert_eq!((place(&v, "p2"), &place(&v, "p3")["x"], &place(&v, "p3")["z"], &place(&v, "p3")["area"]), (&Value::Null, &json!(90.5), &json!(3), &json!("a")));
        assert_eq!((&place(&v, "m/1")["area"], &place(&v, "m/3")["area"], &place(&v, "m/5")["or"]), (&json!("m/4"), &json!("s"), &json!(["b"])));
        // His own area comes first and lies in the game's; his kinds are named, also one that nobody knows any more.
        assert_eq!((&v["areas"][0]["id"], &v["areas"][0]["in"], v["areas"].as_array().unwrap().len()), (&json!("m/4"), &json!("a"), 3));
        let kinds: Vec<&str> = v["kinds"].as_array().unwrap().iter().map(|k| k["name"].as_str().unwrap()).collect();
        assert_eq!((kinds, &v["kinds"][3]["group"]), (vec!["宝箱", "猫", "gone", "好风景"], &json!("我的")));
        assert_eq!(v["charts"][0]["over"], json!([["my/m/g6.webp", 0, 0, 10, 5]]));
        assert_eq!((l.number, l.same, l.was.len()), (6, 3, 2));

        // The game's map changes: the untouched follows, the touched keeps what was said of it, and one that is gone there is his.
        for (i, w) in l.was { m.places.get_mut(&i).unwrap()["was"] = w; }
        let mut new = town();
        new["places"][0]["x"] = json!(1);
        new["places"].as_array_mut().unwrap().remove(2);
        new["places"][2] = json!({ "id": "q4", "of": ["p4"], "kind": "cat", "area": "s", "chart": "b", "x": 2, "y": 2 });
        m.set("places", "p4", json!({ "way": "从井口下去" })).unwrap();
        let (v, l) = laid("m", &m, &new);
        assert_eq!((&place(&v, "p1")["x"], &place(&v, "p1")["tip"], &place(&v, "p3")["x"], &place(&v, "p3")["kind"]), (&json!(1), &json!("看背后"), &json!(90.5), &json!("box")));
        assert_eq!((&place(&v, "q4")["way"], place(&v, "p4"), l.number), (&json!("从井口下去"), &Value::Null, 6));
        // Back to nothing, one entry after the other.
        for (part, id) in m.places.keys().map(|k| ("places", k.clone())).chain([("kinds", "m/2".into()), ("areas", "m/4".into()), ("grounds", "m/6".into())]).collect::<Vec<_>>() { m.set(part, &id, Value::Null).unwrap(); }
        assert_eq!(laid("m", &m, &town()).0["places"], town()["places"]);
    }

    #[test]
    fn the_nearest_is_the_nearest() {
        let mut v = town();
        let mut n = 7u64;
        let mut any = |m: u64| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 33) % m };
        v["places"] = (0..600).map(|i| json!({ "id": format!("p{i}"), "kind": "box", "area": "a", "chart": if any(3) == 0 { "b" } else { "g" }, "x": any(90), "y": any(90) })).collect();
        let b = v.to_string();
        let base = Base::read(b.as_bytes()).unwrap();
        for _ in 0..500 {
            let (x, y) = (any(120) as f64 - 15.0, any(120) as f64 - 15.0);
            let slow = base.places.iter().map(|p| &p.0).filter(|p| p.chart == "g").min_by(|a, b| (a.x - x).hypot(a.y - y).total_cmp(&(b.x - x).hypot(b.y - y))).unwrap();
            assert_eq!(base.near("g", x, y).unwrap().id, slow.id);
        }
        assert!(base.near("nowhere", 0.0, 0.0).is_none());
    }

    #[test]
    fn an_entry_has_to_be_one() {
        let mut m = Map::default();
        for (part, id, e) in [("places", "", json!({})), ("places", "a", json!({ "x": "1" })), ("places", "a", json!(3)), ("kinds", "a", json!(false)), ("kinds", "a", json!({})), ("areas", "a", json!({ "name": "a", "chart": "g", "shape": [[0, 0], [1, 1]] })), ("grounds", "a", json!({ "chart": "g", "file": "../../x.png", "x": 0, "y": 0, "w": 1, "h": 1 })),
            ("routes", "a", json!({ "name": "a", "stops": [{ "chart": "g", "x": 1 }] })), ("routes", "a", json!({ "name": "a", "stops": [{ "chart": "g", "x": 1, "y": 1, "how": "fly" }] })), ("songs", "a", json!({}))] { assert!(m.set(part, id, e.clone()).is_err(), "{part} {id} {e}"); }
        assert_eq!(m, Map::default());
        m.set("kinds", "m/1", json!({ "name": "长".repeat(60), "evil": 1 })).unwrap();
        assert_eq!((text(&m.kinds["m/1"], "name").chars().count(), m.kinds["m/1"].get("evil")), (40, None));
    }

    #[test]
    fn a_list_by_others_lies_over_the_games() {
        let b = town().to_string();
        let base = Base::read(b.as_bytes()).unwrap();
        // Twice as large and moved by 10 to the east.
        let v = json!({ "map": { "name": "屋顶", "by": "某人", "scale": [0.5, 0.5], "from": [10, 0] }, "kinds": [{ "id": "7", "name": "宝箱" }, { "id": 8, "name": "花", "again": true }],
            "places": [{ "kind": "7", "x": -19, "y": 2, "tip": "看背后" }, { "kind": "宝箱", "x": 186, "y": 4 }, { "kind": "box", "x": -15, "y": 0 }, { "kind": 8, "x": 0, "y": 0, "chart": "地下" }] });
        let (m, source) = read(&format!("\u{feff}{v}"), &base).unwrap();
        let (all, l) = laid("m", &m, &town());
        // The third lies between two of the kind: nobody can say which of them it is.
        assert_eq!((l.number, l.same, &place(&all, "p1")["photo"], &place(&all, "p1")["tip"], &place(&all, "p1")["x"]), (4, 2, &json!("1.jpg"), &json!("看背后"), &json!(0.5)));
        assert_eq!((&place(&all, &format!("{source}/3"))["area"], all["kinds"].as_array().unwrap().len(), &all["kinds"][1]["again"]), (&json!("s"), 2, &json!(true)));
        for (bad, why) in [(json!({ "places": [{ "x": 1 }] }), "name"), (json!({ "map": { "name": "x" } }), "places"), (json!({ "map": { "name": "x" }, "places": [{ "kind": "狗", "x": 0, "y": 0 }] }), "狗")] { assert!(read(&bad.to_string(), &base).unwrap_err().contains(why)); }
        // One of ours goes out and comes in again as it was.
        let mut out = serde_json::to_value(&m).unwrap();
        out["buoy"] = json!(FORM);
        assert_eq!(read(&out.to_string(), &base).unwrap().0, m);
    }

    /// He has found it before the map had it: with the version that has it, it is one place, and what he has collected goes over to that.
    #[test]
    fn a_find_becomes_the_place_of_a_later_map() {
        let f = Folder::new("later");
        let (mut a, _) = f.open(1);
        let mut out = vec![];
        let mut town = town();
        town["progress"] = json!({ "same": { "old": "p1" } });
        let find = |x: f64| json!({ "kind": "cat", "chart": "g", "x": x, "y": 40, "within": 8 });
        let (first, base) = (a.add_to("", "places", find(200.0), 1).unwrap(), town.to_string());
        let written = a.add_to("", "places", { let mut e = find(300.0); e["tip"] = json!("在树上"); e }, 1).unwrap();
        a.change("", &[json!(["routes", "r", { "name": "一圈", "sorts": true, "stops": [{ "id": first, "chart": "g", "x": 200, "y": 40, "kind": "cat" }] }])], 2).unwrap();
        let there = |a: &Maps, p: &Value| -> Value { serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap() };
        let p = a.lay("", "1", || Ok(base.into_bytes()), &mut out).unwrap().unwrap();
        assert_eq!((place(&there(&a, &p), &first)["x"].clone(), &there(&a, &p)["progress"]), (json!(200.0), &json!({ "same": { "old": "p1" } })));
        for (id, x) in [("new", 203.0), ("other", 303.0)] { town["places"].as_array_mut().unwrap().push(json!({ "id": id, "kind": "cat", "chart": "g", "area": "a", "x": x, "y": 40 })); }
        let base = town.to_string();
        let p = a.lay("", "2", || Ok(base.into_bytes()), &mut out).unwrap().unwrap();
        let v = there(&a, &p);
        assert!(place(&v, &first).is_null() && place(&v, "new")["x"] == 203.0);
        assert_eq!(v["progress"], json!({ "same": { "old": "p1", &first: "new" } }));
        assert_eq!((&a.routes.routes["r"]["stops"][0]["id"], &a.routes.routes["r"]["sorts"]), (&json!("new"), &json!(true)), "whether the program keeps the order goes along");
        assert!(!place(&v, &written).is_null(), "he has written on it: that stays his");
    }
    /// What others have found lies beside what the map has; where the map or he has the same, theirs is not there a second time.
    #[test]
    fn finds_of_others_are_on_the_map() {
        let f = Folder::new("finds");
        let base = town().to_string();
        let read = || Ok(base.clone().into_bytes());
        let (mut a, _) = f.open(1);
        let mut out = vec![];
        let find = |kind: &str, chart: &str, x: f64| json!({ "kind": kind, "chart": chart, "x": x, "y": 40, "within": 8, "maybe": true });
        let new = || Beside { finds: BTreeMap::from([("b.1".into(), find("cat", "g", 100.0)), ("b.2".into(), find("dog", "g", 100.0)), ("b.3".into(), find("cat", "x", 100.0)), ("b.4".into(), json!({ "kind": "box", "chart": "g", "x": 3, "y": 4 }))]), stands: BTreeMap::from([("p1".into(), json!(["g", 2, 1])), ("p2".into(), json!(["b", 5, 0]))]), ..Beside::default() };
        assert!(a.beside(new()) && !a.beside(new()));
        a.take(OURS).unwrap();
        let p = a.lay(OURS, "1", read, &mut out).unwrap().unwrap();
        let there = |a: &Maps, p: &Value| -> Value { serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap() };
        let v = there(&a, &p);
        assert_eq!((&place(&v, "b.1")["maybe"], &place(&v, "b.1")["area"]), (&json!(true), &json!("a")));
        for no in ["b.2", "b.3", "b.4"] { assert!(place(&v, no).is_null(), "{no}: no such kind, no such chart, and one that the map has"); }
        assert_eq!((&place(&v, "p1")["stand"], &place(&v, "p1")["x"], &place(&v, "p2")["stand"]), (&json!([2, 1]), &json!(0), &Value::Null), "the other is on another chart");
        assert_eq!((a.all()["maps"][0]["number"].clone(), a.others_have("b.1"), a.game_has("b.1")), (json!(4), true, false));
        // After a restart the same is the same file, and is not made again.
        drop(a);
        let (mut a, _) = f.open(2);
        a.beside(new());
        assert_eq!(a.lay(OURS, "1", || Err("it is there".into()), &mut out).unwrap().unwrap(), p);
        // He has the same one himself, on a map of the game's and only as long as that is there.
        let own = a.add_to(OURS, "places", json!({ "kind": "cat", "chart": "g", "x": 104, "y": 40 }), 3).unwrap();
        let p = a.lay(OURS, "1", read, &mut out).unwrap().unwrap();
        let v = there(&a, &p);
        assert!(place(&v, "b.1").is_null() && place(&v, &own)["maybe"].is_null() && !place(&v, &own).is_null() && a.holds(&own));
        a.change(OURS, &[json!(["places", own, null]), json!(["places", "b.1", false])], 4).unwrap();
        let p = a.lay(OURS, "1", read, &mut out).unwrap().unwrap();
        let v = there(&a, &p);
        assert!(place(&v, "b.1").is_null() && !a.holds(&own), "he has taken theirs away too");
        assert!(a.beside(Beside::default()));
    }
    /// What enough players say of a place holds on our map, what he says himself goes before it, and neither touches another map.
    #[test]
    fn a_change_that_holds_is_on_our_map_alone() {
        let f = Folder::new("fixes");
        let (mut a, _) = f.open(1);
        let read = || Ok(town().to_string().into_bytes());
        let see = |a: &mut Maps, id: &str| -> Value { match a.lay(id, "1", read, &mut vec![]).unwrap() { Some(p) => serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap(), None => town() } };
        a.change(OURS, &[json!(["places", "p3", { "tip": "我写的" }])], 1).unwrap();
        a.beside(Beside { fixes: BTreeMap::from([("p1".into(), json!({ "chart": "g", "x": 7, "y": 8 })), ("p2".into(), json!({ "gone": true })), ("p3".into(), json!({ "chart": "g", "x": 70, "y": 0, "gone": true }))]), ..Beside::default() });
        let v = see(&mut a, OURS);
        assert_eq!((&place(&v, "p1")["x"], &place(&v, "p3")["x"], &place(&v, "p3")["tip"], &place(&v, "p3")["gone"]), (&json!(7), &json!(70), &json!("我写的"), &Value::Null));
        // One that is gone is shown as that, and nothing leads to it or counts it.
        assert_eq!((&place(&v, "p2")["gone"], &place(&v, "p2")["maybe"], &place(&v, "p1")["opens"], a.card(OURS).unwrap().number), (&json!(true), &json!(true), &json!([]), 3));
        assert_eq!(see(&mut a, ""), town());
        a.change(OURS, &[json!(["places", "p1", { "x": 5 }]), json!(["places", "p2", { "x": 21 }])], 2).unwrap();
        let v = see(&mut a, OURS);
        assert_eq!((&place(&v, "p1")["x"], &place(&v, "p1")["y"], &place(&v, "p2")["x"], &place(&v, "p2")["gone"]), (&json!(5), &json!(8), &json!(21), &Value::Null));
        // What opens another one is gone: that one is shut by nothing any more.
        a.change(OURS, &[json!(["places", "p1", null])], 3).unwrap();
        a.beside(Beside { fixes: BTreeMap::from([("p1".into(), json!({ "gone": true }))]), ..Beside::default() });
        let v = see(&mut a, OURS);
        assert_eq!((&place(&v, "p1")["gone"], place(&v, "p1").get("opens")), (&json!(true), None));
        a.beside(Beside::default());
        assert_eq!(place(&see(&mut a, OURS), "p3")["x"], place(&town(), "p3")["x"]);
    }
    /// Nothing that somebody else has written or taken a picture of is on our map, and every place of theirs is, by the same id.
    #[test]
    fn our_map_has_nobodys_words_or_pictures() {
        let mut town = town();
        for p in town["places"].as_array_mut().unwrap() { for k in ["way", "tip", "at", "told", "skill", "photo", "secret"] { p[k] = json!("他写的"); } p["photos"] = json!([{ "text": "他写的" }]); p["code"] = json!(["他写的"]); }
        (town["skills"], town["lamps"], town["unknown"]) = (json!({ "a": "他写的" }), json!([{ "id": "L", "chart": "g", "x": 1, "y": 2, "sign": "door", "words": "他写的", "photo": "他写的", "tip": "他写的" }]), json!("他写的"));
        town["entrances"] = json!([{ "id": "E", "chart": "g", "x": 1, "y": 2, "to": "a", "way": "他写的", "tip": "他写的" }]);
        let f = Folder::new("bare");
        let (mut a, _) = f.open(1);
        let p = a.lay(OURS, "1", || Ok(town.to_string().into_bytes()), &mut vec![]).unwrap().unwrap();
        let t = std::fs::read_to_string(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap();
        assert!(!t.contains("他写的"), "{t}");
        let v: Value = serde_json::from_str(&t).unwrap();
        let where_ = |v: &Value| -> Vec<Value> { v["places"].as_array().unwrap().iter().map(|p| json!([p["id"], p["kind"], p["chart"], p["x"], p["y"], p["area"]])).collect() };
        assert_eq!((where_(&v), &v["lamps"][0]["sign"], &v["entrances"][0]["to"], &v["map"]["by"], &v["map"]["name"]), (where_(&town), &json!("door"), &json!("a"), &json!("某人"), &json!(OURS_NAME)));
        assert!(a.drop(OURS, 1).is_err() && a.name(OURS, "x").is_err() && a.made().is_empty());
    }
    /// Two floors of a tower that plugins know as the ground: on our map as many places lie on each as on the game's, and what he puts on one of them
    /// comes to plugins as what the game has there.
    #[test]
    fn a_floor_is_one_on_every_map() {
        let mut town = town();
        for f in ["t1", "t2"] { town["charts"].as_array_mut().unwrap().push(json!({ "id": f, "under": "g", "stack": "t", "name": "塔", "floor": f })); }
        for (id, x, more) in [("q1", 60, json!({ "floor": "t1" })), ("q2", 70, json!({ "floor": "t2", "z": 9 })), ("q3", 80, json!({ "lies": -12.5 }))] {
            let mut p = json!({ "id": id, "kind": "box", "area": "a", "chart": "g", "x": x, "y": 0 });
            join(&mut p, &more, &[]);
            town["places"].as_array_mut().unwrap().push(p);
        }
        town["charts"][0]["grid"] = json!(3);
        town["names"] = json!([{ "chart": "g", "x": 1, "y": 2, "text": "断桥" }]);
        let f = Folder::new("floors");
        let (mut a, _) = f.open(1);
        let read = || Ok(town.to_string().into_bytes());
        let see = |a: &mut Maps| -> Value { let p = a.lay(OURS, "1", read, &mut vec![]).unwrap().unwrap(); serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap() };
        a.take(OURS).unwrap();
        let on = |v: &Value| -> Vec<Value> { v["places"].as_array().unwrap().iter().map(|p| json!([p["id"], p["chart"], p["floor"], p["lies"]])).collect() };
        let v = see(&mut a);
        assert_eq!((on(&v), &v["names"]), (on(&town), &town["names"]));
        assert_eq!([a.grid("g"), a.grid("t2"), a.grid("b")], [3, 3, 1], "a floor is measured as the ground is");

        let put = |chart: &str, x: i32| json!({ "kind": "cat", "chart": chart, "x": x, "y": 40 });
        a.change(OURS, &[json!(["places", "n1", put("t2", 5)]), json!(["places", "n2", put("g", 5)]), json!(["places", "00000000000000e1", { "kind": "sign.eye", "chart": "t2", "x": 30, "y": 0, "tip": "a" }]),
            json!(["places", "q1", { "chart": "t2" }]), json!(["places", "q2", { "chart": "t2", "x": 71 }]), json!(["places", "q3", { "chart": "t1" }]), json!(["areas", "00000000000000a1", { "name": "塔里", "chart": "t2", "shape": [[0, 30], [10, 30], [10, 50], [0, 50]] }]),
            json!(["routes", "r", { "name": "", "stops": [{ "chart": "t1", "x": 1, "y": 1 }, { "chart": "g", "x": 2, "y": 2 }] }]), json!(["ways", "w", { "to": "q1", "chart": "g", "x": 0, "y": 0, "spots": [{ "chart": "t1", "x": 20, "y": 4 }] }])], 2).unwrap();
        a.follow("r").unwrap();
        // Others have the same as he has put on the second floor, and one on the first.
        a.beside(Beside { finds: BTreeMap::from([("b.1".into(), put("t2", 6)), ("b.2".into(), put("t1", 5)), ("b.3".into(), put("t1", 200))]), fixes: BTreeMap::from([("p3".into(), json!({ "chart": "t1", "x": 100, "y": 1 }))]), ..Beside::default() });
        let v = see(&mut a);
        let at = |id: &str| (place(&v, id)["chart"].as_str().unwrap_or("-"), place(&v, id)["floor"].as_str().unwrap_or(""));
        assert_eq!([at("n1"), at("n2"), at("q1"), at("q2"), at("q3"), at("p3")], [("g", "t2"), ("g", ""), ("g", "t2"), ("g", "t2"), ("g", "t1"), ("g", "t1")]);
        assert_eq!((&place(&v, "n1")["area"], &place(&v, "n2")["area"]), (&json!("00000000000000a1"), &json!("a")), "drawn on a floor it is not one of the ground");
        assert_eq!((&place(&v, "q2")["z"], place(&v, "q3").get("lies")), (&json!(9), None), "he has said nothing new of the first, and on a floor it needs no height");
        assert_eq!((at("b.1"), at("b.2"), at("b.3")), (("-", ""), ("-", ""), ("g", "t1")), "the second is where one stands that says no floor");
        let r = a.route().unwrap();
        assert_eq!([(&r["stops"][0]["chart"], &r["stops"][0]["floor"]), (&r["stops"][1]["chart"], &r["stops"][1]["floor"])], [(&json!("g"), &json!("t1")), (&json!("g"), &Value::Null)]);
        let g = a.given().unwrap().unwrap();
        let g: Value = serde_json::from_slice(&std::fs::read(a.file(g["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap();
        assert_eq!([&g["lamps"]["00000000000000e1"]["floor"], &g["ways"]["q1"]["spots"][0]["floor"], &g["ways"]["q1"]["spots"][0]["chart"]], [&json!("t2"), &json!("t1"), &json!("g")]);
        // What he has made himself stays where he has put it.
        assert_eq!(a.map(OURS).unwrap().places["n1"]["chart"], "t2");
        assert_eq!((a.below("t2"), a.below("g")), ("g", "g"));
    }
    /// Two maps have the same metres and nothing else in common: an edge on one of them is none on the other.
    #[test]
    fn an_edge_holds_in_its_world() {
        let mut town = town();
        town["charts"].as_array_mut().unwrap().push(json!({ "id": "far", "world": "far" }));
        town["areas"][0]["chart"] = json!("g");
        town["areas"].as_array_mut().unwrap().push(json!({ "id": "f", "name": "远", "chart": "far", "shape": [[-10, -10], [20, -10], [20, 20], [-10, 20]] }));
        let b = town.to_string();
        let base = Base::read(b.as_bytes()).unwrap();
        assert_eq!((base.area_at("g", 1.0, 1.0), base.area_at("far", 1.0, 1.0)), (Some("a"), Some("f")), "the smaller one lies elsewhere");
    }
    /// A mark, a place and a note that he puts on one map are on no other, wherever he goes from there; his route and his way are.
    #[test]
    fn what_is_on_one_map_is_on_no_other() {
        let f = Folder::new("apart");
        let (mut a, _) = f.open(1);
        let see = |a: &mut Maps| -> Value { let now = a.now().to_string(); match a.lay(&now, "1", || Ok(town().to_string().into_bytes()), &mut vec![]).unwrap() { Some(p) => serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap(), None => town() } };
        let given = |a: &mut Maps| -> Value { a.given().unwrap().map_or(Value::Null, |g| serde_json::from_slice(&std::fs::read(a.file(g["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap()) };
        let one = a.create("一", "", 1).unwrap();
        a.change("", &[json!(["ways", "w", { "to": "p1", "spots": [{ "chart": "g", "x": 1, "y": 1 }] }])], 1).unwrap();
        let all = ["".to_string(), OURS.into(), one.clone()];
        for (n, id) in all.iter().enumerate() {
            a.take(id).unwrap();
            let mark = format!("{n:016x}");
            a.change(id, &[json!(["places", mark, { "kind": "sign.eye", "chart": "g", "x": n, "y": 2, "tip": format!("在 {n}"), "made": 1 }]), json!(["places", format!("c{n}"), { "kind": "box", "chart": "g", "x": 50 + 20 * n, "y": 9 }]), json!(["notes", "n", { "to": "p1", "text": format!("记 {n}") }])], 2).unwrap();
            a.photo(id, &mark, b"picture", 3).unwrap();
        }
        for (n, id) in all.iter().enumerate() {
            a.take(id).unwrap();
            let v = see(&mut a);
            assert_eq!((0..3).map(|k| place(&v, &format!("c{k}")).is_object()).collect::<Vec<_>>(), (0..3).map(|k| k == n).collect::<Vec<_>>());
            assert!(!v.to_string().contains("sign.eye"), "a mark is nothing to collect");
            assert_eq!(v["places"].as_array().unwrap().len(), 5);
            let g = given(&mut a);
            assert_eq!((g["lamps"].as_object().unwrap().len(), &g["lamps"][format!("{n:016x}")]["words"], &g["ways"]["p1"]["id"]), (1, &json!(format!("在 {n}")), &json!("w")));
            assert_eq!(a.map(id).unwrap().notes["n"]["text"], json!(format!("记 {n}")));
            for k in 0..3 { assert_eq!(a.file(&format!("my/{}/{k:016x}.jpg", if id.is_empty() { OWN } else { id })).is_some(), k == n); }
        }
        // Thrown away on the one its picture goes with it, and the others keep theirs.
        a.change(&one, &[json!(["places", format!("{:016x}", 2), null])], 4).unwrap();
        a.tidy();
        assert!(a.file(&format!("my/{one}/{:016x}.jpg", 2)).is_none() && a.file(&format!("my/{OURS}/{:016x}.jpg", 1)).is_some());
        // The picture of a note stays as long as the note, on its own map, and goes with it.
        let note = format!("{:016x}", 9);
        a.take(OURS).unwrap();
        a.shot(OURS, &format!("{note}.jpg"), b"seen").unwrap();
        a.change(OURS, &[json!(["notes", note, { "to": "p1", "text": "", "photo": format!("{note}.jpg") }])], 4).unwrap();
        a.tidy();
        assert_eq!((a.shots_of(&note), a.shots_of("n")), (vec![b"seen".to_vec()], vec![]));
        assert!(a.change(OURS, &[json!(["notes", "x", { "to": "p1", "text": "", "photo": "../maps.json" }])], 4).is_err() && a.shot(OURS, "../maps.jpg", b"").is_err());
        a.change(OURS, &[json!(["notes", note, null])], 4).unwrap();
        a.tidy();
        assert!(a.file(&format!("my/{OURS}/{note}.jpg")).is_none());
        // A copy has all of it, and is a map of its own from then on.
        let two = a.create("二", OURS, 5).unwrap();
        a.change(&two, &[json!(["places", format!("{:016x}", 1), null])], 6).unwrap();
        assert!(a.on_ours().contains_key(&format!("{:016x}", 1)) && a.file(&format!("my/{two}/{:016x}.jpg", 1)).is_some());
    }
    #[test]
    fn nothing_is_lost() {
        let f = Folder::new("kept");
        let base = town().to_string();
        let read_base = || Ok(base.clone().into_bytes());
        let (mut a, told) = f.open(1);
        let mut out = vec![];
        assert!(told.is_empty() && a.lay("", "1", read_base, &mut out).unwrap().is_none());
        assert_eq!(a.all()["maps"], json!([{ "id": OURS, "name": OURS_NAME, "by": "", "home": "", "number": 0, "same": 0, "own": false, "at": 0, "changed": 0 }, { "id": "", "name": "城的地图", "by": "某人", "home": "", "number": 4, "same": 4, "own": false, "at": 0, "changed": 0 }]));
        // What he changes on the game's own map lies over it, and taken back nothing does.
        a.change("", &[json!(["places", "p1", { "x": 3 }])], 2).unwrap();
        let p = a.lay("", "1", read_base, &mut out).unwrap().unwrap();
        let there = |a: &Maps, p: &Value| -> Value { serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap() };
        assert_eq!(place(&there(&a, &p), "p1")["x"], 3);
        a.change("", &[json!(["places", "p1", null])], 2).unwrap();
        assert!(a.lay("", "1", read_base, &mut out).unwrap().is_none());
        a.change("", &[json!(["routes", "r", { "name": "一圈", "stops": [{ "id": "p1", "chart": "g", "x": 0, "y": 0 }] }])], 2).unwrap();
        a.follow("r").unwrap();
        let id = a.create("我的", "", 3).unwrap();
        a.take(&id).unwrap();
        for x in [1, 2] { a.change(&id, &[json!(["places", "p1", { "x": x }])], 4).unwrap(); }
        // All or none of them, also of what does not belong to the map.
        assert!(a.change(&id, &[json!(["places", "p2", false]), json!(["places", "p3", 7])], 4).is_err());
        let p = a.lay(&id, "1", read_base, &mut out).unwrap().unwrap();
        assert_eq!(a.lay(&id, "1", || Err("the same again is not made again".into()), &mut out).unwrap().unwrap(), p);
        assert_ne!(a.lay(&id, "2", read_base, &mut out).unwrap().unwrap(), p);
        assert_eq!((&place(&there(&a, &p), "p1")["x"], a.all()["maps"][2]["number"].clone(), a.route().unwrap()["name"].clone()), (&json!(2), json!(4), json!("一圈")), "the route goes on, whatever map is in use");
        for bad in ["my/../maps.json", "my/own/../x", "my/zz/map.json", "my/maps.json", "x"] { assert_eq!(a.file(bad), None); }
        // A damaged file: the one before it, the damaged one is kept, and a list that is gone is made from the maps.
        let me = f.0.join("games/g/me");
        let file = me.join("sets").join(&id).join("map.json");
        std::fs::write(&file, "{\"map\":").unwrap();
        for n in ["maps.json", "maps.old"] { std::fs::remove_file(me.join(n)).unwrap(); }
        let (mut a, told) = f.open(5);
        assert_eq!((told.len() + a.healed.len(), a.all()["maps"][2]["name"].clone(), a.now()), (1, json!("我的"), ""));
        assert!(file.with_extension("damaged").exists() && a.map(&id).unwrap().places.contains_key("p1"));
        // Thrown away it stays on the disk for a month.
        a.take(&id).unwrap();
        a.drop(&id, 10).unwrap();
        assert!(a.now().is_empty() && a.map(&id).is_err());
        f.open(10 + GONE_MS);
        assert!(me.join("sets").join(&id).exists());
        f.open(11 + GONE_MS);
        assert!(!me.join("sets").join(&id).exists());
    }

    /// The game's map comes with another grid, other ids, and without some of its places.
    #[test]
    fn what_he_made_outlasts_the_games_map() {
        let f = Folder::new("moved");
        let (mut a, _) = f.open(1);
        let (old, mut out) = (town().to_string(), vec![]);
        a.lay("", "1", || Ok(old.clone().into_bytes()), &mut out).unwrap();
        let stop = |id: &str, x: f64| json!({ "id": id, "chart": "g", "x": x, "y": 0 });
        // The page says no kind with a stop.
        a.change("", &[json!(["places", "p1", { "tip": "看背后" }]), json!(["places", "p3", { "x": 90 }]), json!(["places", "aa", { "kind": "box", "chart": "g", "x": 50, "y": 10 }]), json!(["routes", "r", { "name": "", "stops": [stop("p1", 0.0), stop("p3", 100.0), stop("aa", 50.0)] }]),
            json!(["ways", "w", { "to": "p1", "chart": "g", "x": 0, "y": 0, "spots": [{ "chart": "g", "x": 20, "y": 4, "how": "up" }] }]), json!(["places", "00000000000000e1", { "kind": "sign.eye", "chart": "g", "x": 30, "y": 0, "tip": "a" }]),
            json!(["notes", "n", { "to": "p1", "kind": "box", "chart": "g", "x": 0, "y": 0, "text": "先看左边" }])], 1).unwrap();
        a.lay("", "1", || Ok(old.clone().into_bytes()), &mut out).unwrap();
        assert!(out.is_empty(), "{out:?}");
        // Twice as fine and moved by 10; the south is above now. p1 has another name, p3 is gone.
        let mut new = town();
        new["charts"][0]["grid"] = json!(2);
        new["charts"][0]["was"] = json!({ "1": [2, 10, -2, 0] });
        new["places"] = json!([{ "id": "n1", "kind": "box", "area": "a", "chart": "g", "x": 10.5, "y": 0 }, { "id": "p2", "kind": "box", "area": "a", "chart": "g", "x": 20, "y": 0 }]);
        let new = new.to_string();
        for _ in 0..2 {
            let p = a.lay("", "2", || Ok(new.clone().into_bytes()), &mut out).unwrap().unwrap();
            let v: Value = serde_json::from_slice(&std::fs::read(a.file(p["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap();
            assert_eq!((&place(&v, "n1")["tip"], &place(&v, "p3")["x"], &place(&v, "aa")["x"], &place(&v, "aa")["y"]), (&json!("看背后"), &json!(190.0), &json!(110.0), &json!(-20.0)));
            let m = a.map("").unwrap().clone();
            let (r, w, l) = (&a.routes()["r"]["stops"], a.ways(), &m.places["00000000000000e1"]);
            assert_eq!((&r[0]["id"], &r[0]["x"], &r[0]["kind"], &r[1]["id"], &r[1]["x"], &r[2]["id"]), (&json!("n1"), &json!(10.0), &json!("box"), &json!("p3"), &json!(210.0), &json!("aa")));
            assert_eq!((&w.ways["w"]["to"], &w.ways["w"]["spots"][0]["x"], &w.ways["w"]["spots"][0]["y"], &l["x"], &l["grid"]), (&json!("n1"), &json!(50.0), &json!(-8.0), &json!(70.0), &json!(2)));
            assert_eq!((m.notes["n"]["to"].as_str(), m.notes["n"]["text"].as_str()), (Some("n1"), Some("先看左边")));
            // Once is enough, also after the program was started again.
            a = f.open(2).0;
        }
    }

    /// What others have made before a chart was measured anew lies right all the same; where nobody knows how it lies here it does not come in.
    #[test]
    fn what_others_made_comes_onto_the_grid_of_today() {
        let f = Folder::new("theirs");
        let mut new = town();
        (new["charts"][0]["grid"], new["charts"][0]["was"]) = (json!(2), json!({ "1": [2, 10, -2, 0] }));
        let (new, mut out) = (new.to_string(), vec![]);
        let base = Base::read(new.as_bytes()).unwrap();
        f.open(1).0.lay("", "1", || Ok(new.clone().into_bytes()), &mut out).unwrap();
        let mut a = f.open(2).0;
        let theirs = |grid: u32| {
            let at = |x: f64| json!({ "chart": "g", "grid": grid, "x": x, "y": 5 });
            let with = |mut e: Value, more: Value| { e.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); e };
            json!({ "buoy": FORM, "id": "x", "map": { "name": "图", "by": "某人" }, "places": { "m/1": with(at(1.0), json!({ "kind": "box" })), "p1": { "x": 3, "grid": grid, "was": { "kind": "box", "chart": "g", "x": 0, "y": 0 } }, "p2": false, "00000000000000e1": with(at(4.0), json!({ "kind": "sign.eye", "tip": "a" })) },
                "areas": { "m/a": { "name": "角", "chart": "g", "grid": grid, "shape": [[0, 0], [9, 0], [9, 9]] } }, "routes": { "r": { "name": "", "by": "某人", "stops": [at(1.0), at(2.0)] } } }).to_string()
        };
        let bring = |a: &mut Maps, grid: u32| { let Brought::Map(m, s, p) = any(&theirs(grid), "", &Value::Null, &base).unwrap() else { panic!() }; a.bring(m, s, p, 3) };
        for (grid, x, y) in [(1, [12.0, 16.0, 14.0, 18.0], -10.0), (2, [1.0, 3.0, 2.0, 4.0], 5.0)] {
            let id = bring(&mut a, grid).unwrap();
            let r = a.routes()["r"]["stops"][1].clone();
            let m = a.map(&id).unwrap();
            let l = &m.places["00000000000000e1"];
            assert_eq!([&m.places["m/1"], &m.places["p1"], &r, l].map(|e| (e["x"].as_f64().unwrap(), e["grid"].as_u64().unwrap())), x.map(|x| (x, 2)), "from grid {grid}");
            assert_eq!((m.places["m/1"]["y"].as_f64(), m.areas["m/a"]["shape"][2][1].as_f64()), (Some(y), Some(if grid == 1 { -18.0 } else { 9.0 })));
        }
        let (had, routes) = (a.all(), a.routes().clone());
        assert!(unfit(&bring(&mut a, 3).unwrap_err()).is_some());
        assert_eq!((a.all(), a.routes()), (had, &routes), "nothing of it is there");
    }

    /// Each of these was a loss: what he had made was read as empty although a backup had it, or came back older and he was not told.
    #[test]
    fn what_he_made_comes_back_and_he_hears_of_it() {
        for how in ["cut", "gone", "both cut", "both gone"] {
            for of in ["changes", "map", "routes", "ways", "maps"] {
                let d = Folder::new("back");
                let (mut m, _) = d.open(1);
                let id = m.create("mine", "", 1).unwrap();
                m.change("", &[json!(["places", "p1", { "tip": "a" }]), json!(["routes", "r1", { "name": "", "stops": [] }]), json!(["ways", "w1", { "to": "p1", "spots": [{ "chart": "g", "x": 1, "y": 1 }] }])], 1).unwrap();
                m.change(&id, &[json!(["places", "q1", { "kind": "box", "chart": "g", "x": 1, "y": 0 }])], 1).unwrap();
                drop(m);
                let me = Me::new(&d.0.join("games").join("g"));
                assert!(me.back_up(1).unwrap().0);
                let main = me.at(&if of == "map" { format!("sets/{id}/map.json") } else { format!("{of}.json") });
                assert!(main.exists(), "{of}");
                for f in [main.clone(), main.with_extension("old")].iter().take(if how.starts_with("both") { 2 } else { 1 }) {
                    if how.ends_with("gone") { let _ = std::fs::remove_file(f); } else { std::fs::write(f, b"{\"buoy\"").unwrap(); }
                }
                let has = |m: &mut Maps| (m.map("").unwrap().places.len(), m.map(&id).map(|m| m.places.len()).ok(), m.routes().len(), m.ways().ways.len(), m.all()["maps"].as_array().unwrap().iter().any(|c| c["id"] == id.as_str()));
                let (mut m, _) = d.open(2);
                let first = has(&mut m);
                // One file alone being gone between two renames is no damage: the copy is what was there last.
                if how != "gone" { assert!(!m.healed.is_empty(), "{of} {how}: not told"); }
                if how.starts_with("both") { assert_eq!(first, (1, Some(1), 1, 1, true), "{of} {how}"); }
                drop(m);
                assert_eq!(has(&mut d.open(3).0), first, "{of} {how}: the next start");
            }
        }
    }

    /// He throws a mark away and closes the program: what others see of it still has to go. One that a broken file has lost is not thrown away.
    #[test]
    fn thrown_away_is_remembered_and_lost_is_not() {
        let f = Folder::new("thrown");
        let (mut a, _) = f.open(1);
        let mark = json!({ "kind": "sign.eye", "chart": "g", "x": 1, "y": 2, "tip": "" });
        a.change("", &[json!(["places", "l1", mark]), json!(["places", "l2", mark])], 1).unwrap();
        a.change("", &[json!(["places", "l1", null])], 2).unwrap();
        drop(a);
        for n in ["changes.json", "changes.old"] { std::fs::write(f.0.join("games/g/me").join(n), b"{").unwrap(); }
        let (mut a, _) = f.open(3);
        assert!(a.map("").unwrap().places.is_empty());
        assert_eq!(a.thrown("place"), ["l1".to_string()].into());
        a.told_of_thrown().unwrap();
        drop(a);
        assert!(f.open(4).0.thrown("place").is_empty());
    }

    #[test]
    fn a_friend_gets_all_of_it_once() {
        let (f, g) = (Folder::new("friend-1"), Folder::new("friend-2"));
        let base = town().to_string();
        let ((mut a, _), (mut b, _)) = (f.open(1), g.open(1));
        let id = a.create("甲的", "", 1).unwrap();
        let (lamp, way, route) = (crate::me::id(), crate::me::id(), crate::me::id());
        a.change(&id, &[json!(["places", "p1", { "tip": "看背后" }]), json!(["places", lamp, { "kind": "sign.eye", "chart": "g", "x": 1, "y": 1, "tip": "a" }]), json!(["ways", way, { "to": "p1", "spots": [{ "chart": "g", "x": 1, "y": 1, "lamp": lamp }] }]), json!(["routes", route, { "name": "一", "stops": [{ "chart": "g", "x": 1, "y": 1 }] }])], 1).unwrap();
        let out = String::from_utf8(a.export(&id).unwrap()).unwrap();
        for n in 1..3 {
            let Ok(Brought::Map(m, s, p)) = any(&out, "", &Value::Null, &Base::read(base.as_bytes()).unwrap()) else { panic!() };
            let id = b.bring(m, s, p, n).unwrap();
            assert!(b.map(&id).unwrap().places.contains_key(&lamp) && b.map(&id).unwrap().routes.is_empty());
        }
        assert_eq!((b.marks().len(), &b.ways().ways[&way]["by"], b.routes().len(), &b.routes()[&route]["by"]), (0, &json!("甲的"), 1, &json!("甲的")));
        // What a mark says is on that map alone.
        let theirs = b.all()["maps"][2]["id"].as_str().unwrap().to_string();
        b.take(&theirs).unwrap();
        let given = b.given().unwrap().unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(b.file(given["file"].as_str().unwrap()).unwrap()).unwrap()).unwrap();
        assert_eq!((&v["ways"]["p1"]["id"], v["lamps"].as_object().unwrap().len()), (&json!(way), 1));
    }

    /// A route in a file: what the friend's map lacks is counted, his own routes are not touched, it is not his, and a file that is
    /// damaged or of another game changes nothing.
    #[test]
    fn a_route_goes_to_a_friend() {
        let (f, g) = (Folder::new("route-1"), Folder::new("route-2"));
        let ((mut a, _), (mut b, _)) = (f.open(1), g.open(1));
        let (base, mut out) = (town().to_string(), vec![]);
        let base = Base::read(base.as_bytes()).unwrap();
        for m in [&mut a, &mut b] { m.settle(&base, &mut out).unwrap(); }
        let stop = |id: &str, x: f64| json!({ "id": id, "chart": "g", "x": x, "y": 0 });
        // Not the order of the map; the last one is a place that only he has.
        let e = json!({ "name": "一圈", "loop": true, "stops": [stop("p3", 100.0), { "chart": "g", "x": 50, "y": 9, "how": "jump" }, stop("p1", 0.0), stop("aa", 50.0)] });
        a.change("", &[json!(["places", "aa", { "kind": "box", "chart": "g", "x": 50, "y": 10 }]), json!(["routes", "r", e])], 1).unwrap();
        b.change("", &[json!(["routes", "r", { "name": "他的", "stops": [stop("p1", 0.0)] }]), json!(["places", "p3", false])], 1).unwrap();
        let file = String::from_utf8(a.export_route("r", "city", "甲").unwrap()).unwrap();
        for wrong in [&file[..file.len() - 9], "", "[]", &file.replace("city", "town"), &file.replace("\"g\"", "7"), r#"{"buoy":"route@1","game":"city","route":{"stops":[]}}"#] { assert!(b.bring_route(wrong, "city", &base, 2).is_err(), "{wrong}"); }
        assert_eq!(b.routes().len(), 1);
        assert_eq!(b.bring_route(&file, "city", &base, 2).unwrap(), ("一圈".to_string(), 2), "one that he has taken off, and one that only the other has");
        assert_eq!(b.bring_route(&file, "city", &base, 3).unwrap().1, 2, "again, it is one more");
        let b = g.open(4).0;
        let (_, r) = b.routes().iter().find(|r| r.1["at"] == 2).unwrap();
        assert_eq!((b.routes().len(), &b.routes()["r"]["name"], &r["by"], &r["loop"]), (3, &json!("他的"), &json!("甲"), &json!(true)));
        assert_eq!(r["stops"].as_array().unwrap().iter().map(|s| s["id"].as_str().or(s["how"].as_str()).unwrap()).collect::<Vec<_>>(), ["p3", "jump", "p1", "aa"], "in the order of whoever made it");
    }

    /// Of his runs the last one on which he took something, on the map as it is today; a torn end of the file and a run that begins now are no harm.
    #[test]
    fn where_he_went_last() {
        let f = Folder::new("trail");
        let (mut m, _) = f.open(1);
        let runs = f.0.join("tracks");
        let run = |name: &str, at: u64, x: i32, took: &str, end: &str| {
            let head = json!({ "buoy": "track", "form": 1, "by": "0.4.0", "id": name, "game": "city", "plugin": "1", "map": "1", "at": at });
            let points: String = (0..=60).map(|i| format!("[{}, {}, 0, null, 0.9]\n", i * 10, x + i)).collect();
            files::put(&runs.join(format!("{name}.jsonl")), format!("{head}\n{}\n{points}{took}{end}", json!({ "leg": "start", "t": 0, "chart": "g", "grid": 1 })).as_bytes()).unwrap();
            // So that which one is the newest does not depend on how fast the disk is.
            std::fs::File::options().write(true).open(runs.join(format!("{name}.jsonl"))).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(at)).unwrap();
        };
        let took = format!("{}\n", json!({ "end": "took", "t": 700, "id": "p1", "ago": 400, "led": null }));
        let base = |grid: Value| { let mut t = town(); if !grid.is_null() { t["charts"][0]["grid"] = json!(2); t["charts"][0]["was"] = grid; } t.to_string().into_bytes() };
        let said = |m: &Maps| m.file("my/trail.json").map(|p| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap());
        m.trail(&runs, "1", || Ok(base(Value::Null))).unwrap();
        assert!(said(&m).is_none() && m.mine()[4].is_none());

        run("b", 1_000_000, 100, &took, "[610, 16");
        run("a", 2_000_000, 0, "", "");
        m.trail(&runs, "1", || Ok(base(Value::Null))).unwrap();
        let r = said(&m).unwrap();
        let stops: Vec<(Option<&str>, f64)> = r["stops"].as_array().unwrap().iter().map(|s| (s["id"].as_str(), s["x"].as_f64().unwrap())).collect();
        assert_eq!((stops, &r["at"]), (vec![(None, 100.0), (Some("p1"), 130.0), (None, 160.0)], &json!(1_060_000)));
        // Nothing is read again while nothing is new, and the map of today has another grid.
        m.trail(&runs, "1", || panic!("it was there")).unwrap();
        m.trail(&runs, "2", || Ok(base(json!({ "1": [2, 10, 1, 0] })))).unwrap();
        assert_eq!(said(&m).unwrap()["stops"][1]["x"], 270.0);
        m.trail(&runs, "3", || Ok(base(json!({})))).unwrap();
        assert_eq!(said(&m), Some(Value::Null), "nobody knows where that lies now");
    }

    #[test]
    fn a_newer_one_from_there_takes_its_place() {
        let f = Folder::new("newer");
        let (mut a, _) = f.open(1);
        let m = |name: &str| Map { map: About { name: name.into(), ..About::default() }, ..Map::default() };
        let one = a.bring(m("一"), "s".into(), vec![], 1).unwrap();
        a.take(&one).unwrap();
        let two = a.bring(m("二"), "s".into(), vec![], 2).unwrap();
        assert_eq!((a.now(), a.all()["maps"].as_array().unwrap().len()), (two.as_str(), 3));
        // He has worked on that one: it stays.
        a.change(&two, &[json!(["places", "p", false])], 3).unwrap();
        a.bring(m("三"), "s".into(), vec![], 4).unwrap();
        assert_eq!((a.now(), a.all()["maps"].as_array().unwrap().len()), (two.as_str(), 4));
    }

    #[test]
    fn a_table_lies_on_the_map() {
        let b = town().to_string();
        let base = Base::read(b.as_bytes()).unwrap();
        let brought = |t: &str, said: Value| any(t, "朋友的表", &said, &base);
        let Ok(Brought::Map(m, source, _)) = brought("名称,类型,x,y,地图\n甲,宝箱,0.5,0,哪里\n乙,蘑菇,40,1,\n", Value::Null) else { panic!() };
        // The first one is the chest that the game's map has there; the other is of a kind of its own.
        let (v, l) = laid("m", &m, &town());
        assert_eq!((l.number, l.same, &place(&v, "p1")["name"], &place(&v, &format!("{source}/1"))["name"], m.map.name.as_str()), (2, 1, &json!("甲"), &json!("乙"), "朋友的表"));
        assert!(m.kinds.values().any(|k| k["name"] == "蘑菇"));
        let Ok(Brought::Ask(c)) = brought("左右,上下\n1,2\n", Value::Null) else { panic!() };
        assert_eq!(c, ["左右", "上下"]);
        assert!(matches!(brought("左右,上下\n1,2\n", json!({ "x": "左右", "y": "上下" })), Ok(Brought::Map(..))));
        assert!(brought("x,y\n90000,1\n90001,1\n", Value::Null).is_err() && brought("word", Value::Null).is_err());
    }

    #[test]
    fn a_map_goes_out_with_its_pictures() {
        let f = Folder::new("out");
        let base = town().to_string();
        let base = Base::read(base.as_bytes()).unwrap();
        let (mut a, _) = f.open(1);
        let id = a.create("我的", "", 1).unwrap();
        let png = [&[0x89, b'P', b'N', b'G'][..], &[1, 2, 3, 4]].concat();
        for n in 0..5 { assert_eq!(from_base64(&base64(&png[..n])).unwrap(), png[..n]); }
        assert!(a.picture(&id, "../x.png", &base64(&png)).is_err() && a.picture(&id, "g.png", &base64(b"<html>")).is_err());
        a.picture(&id, "g.png", &base64(&png)).unwrap();
        a.change(&id, &[json!(["grounds", format!("{id}/1"), { "chart": "g", "file": "g.png", "x": 0, "y": 0, "w": 9, "h": 9 }]), json!(["places", "p2", false])], 2).unwrap();
        let out = String::from_utf8(a.export(&id).unwrap()).unwrap();
        let Ok(Brought::Map(m, s, p)) = any(&out, "", &Value::Null, &base) else { panic!() };
        assert_eq!(p, [("g.png".to_string(), png.clone())]);
        let new = a.bring(m, s, p, 3).unwrap();
        assert_eq!(std::fs::read(a.file(&format!("my/{new}/g.png")).unwrap()).unwrap(), png);
        assert_eq!((a.map(&new).unwrap().places.clone(), a.map(&new).unwrap().grounds.len()), (a.map(&id).unwrap().places.clone(), 1));
        assert!(any(&out.replace("iVBORw", "PGh0bW"), "", &Value::Null, &base).is_err() || !out.contains("iVBORw"));
    }

    /// Not a test but a measurement, for the notes: `cargo test --lib maps::tests::measured -- --ignored --nocapture`, with `BUOY_MAP=<places.json>` on a real one.
    #[test]
    #[ignore]
    fn measured() {
        let f = Folder::new("measured");
        let base = std::env::var("BUOY_MAP").map(|p| std::fs::read(p).unwrap()).unwrap_or_else(|_| {
            let mut v = town();
            v["places"] = (0..14000).map(|i| json!({ "id": format!("p{i}"), "kind": "box", "area": "a", "chart": "g", "x": (i % 140) * 20, "y": (i / 140) * 20, "z": i % 50, "photo": format!("photos/{i}.jpg"), "tip": "先打完战斗，再从东边的梯子下去" })).collect();
            v.to_string().into_bytes()
        });
        let ms = |t: std::time::Instant| format!("{:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        let now = std::time::Instant::now;
        let (mut a, _) = f.open(1);
        a.lay("", "1", || Ok(base.clone()), &mut vec![]).unwrap();
        let few = a.create("我的", "", 1).unwrap();
        a.change(&few, &[json!(["places", format!("{few}/1"), { "kind": "x", "x": 5, "y": 5 }])], 1).unwrap();
        let t = now();
        a.lay(&few, "1", || Ok(base.clone()), &mut vec![]).unwrap();
        println!("lay, {} places, 1 of them his: {}", a.list.maps[&few].number, ms(t));
        let ids: Vec<String> = Base::read(&base).unwrap().places.iter().take(7000).map(|p| p.0.id.to_string()).collect();
        let of: Vec<Value> = ids.iter().map(|i| json!(["places", i, { "x": 3.5, "tip": "看背后" }])).chain((0..7000).map(|i| json!(["places", format!("{few}/{}", i + 2), { "kind": "x", "x": i % 100, "y": i / 100, "tip": "看背后" }]))).chain((0..200).map(|i| json!(["areas", format!("{few}/{}", i + 8000), { "name": "a", "chart": "g", "shape": (0..40).map(|k| json!([i * 10 + k % 20, k * 7 % 90])).collect::<Vec<_>>() }]))).collect();
        let t = now();
        a.change(&few, &of, 2).unwrap();
        println!("change 14000: {}", ms(t));
        let t = now();
        a.lay(&few, "1", || Ok(base.clone()), &mut vec![]).unwrap();
        println!("lay, {} places, 14000 of them touched, 200 areas: {}", a.list.maps[&few].number, ms(t));
        let t = now();
        a.change(&few, &[json!(["places", format!("{few}/2"), { "kind": "x", "x": 6, "y": 5 }])], 3).unwrap();
        println!("one change of it, file of {} KB: {}", std::fs::metadata(f.0.join("games/g/me/sets").join(&few).join("map.json")).unwrap().len() >> 10, ms(t));
        for i in 0..99 { a.create(&format!("{i}"), &few, 4).unwrap(); }
        let t = now();
        let (mut a, _) = f.open(5);
        println!("open with 100 maps: {}, their list for the page: {}", ms(t), { let t = now(); a.all(); ms(t) });
        a.take(&few).unwrap();
        a.lay(&few, "1", || Ok(base.clone()), &mut vec![]).unwrap();
        let t = now();
        a.lay(&few, "1", || Err("it is there".into()), &mut vec![]).unwrap();
        println!("take another one that was in use before: {}", ms(t));
    }
}
