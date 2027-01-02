//! What there is to collect, as `places@1` gives it, and where it lies. All lengths in metres.
use buoy::far;
use buoy::json::{self, Value, json, value::RawValue};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Differences in height below this are not worth telling.
pub const LEVEL: f64 = 3.0;

/// An id for the log: of something on a list that the player has brought the word behind its source may be a name of his, and is left out.
pub fn called(id: &str) -> String {
    match id.split_once('/') {
        Some((of, name)) if of.len() >= 10 && of.bytes().all(|b| b.is_ascii_alphanumeric()) && !name.bytes().all(|b| b.is_ascii_digit()) => format!("{of}/~"),
        _ => id.into(),
    }
}

/// `world`: what is on charts of another one lies nowhere near, whatever its x and y.
/// `under`: a floor of that chart, as which `position@1` and the places name it. `group`: charts that are the floors of one place have the same one, `level`
/// counts them from the top, and `name` is what that place is called. `bounds`: where it lies, left, top, right and bottom. `drawn`: there is a picture
/// of it.
#[derive(Default)]
pub struct Chart { pub id: String, pub name: String, pub floor: String, pub area: Option<usize>, pub under: Option<usize>, pub group: usize, pub level: i32, pub world: String, pub bounds: Option<[f64; 4]>, pub drawn: bool }
impl Chart {
    /// It lies above or below others, or somewhere of its own.
    fn is_floor(&self) -> bool { self.area.is_some() || self.under.is_some() }
}
/// `again`: grows again once it is taken, so it can never be complete; `every`: after so many milliseconds, if anybody knows.
/// `aside`: counts only while the player has it switched on.
/// `flees`: runs from whoever has come to it, so that nobody knows where it is then.
#[derive(Default)]
pub struct Kind { pub id: String, pub name: String, pub group: String, pub image: String, pub again: bool, pub every: Option<u64>, pub aside: bool, pub flees: bool }
/// `was`: ids it once had, or those that it was a part of. `chart`: its edge holds only in the world of that. `used`: some place says that it is in it.
#[derive(Default)]
pub struct Area { pub id: String, pub name: String, pub within: String, pub was: Vec<String>, pub shape: Vec<(f64, f64)>, chart: Option<usize>, used: bool }
/// A spot to pass on the way; one in a house of which nobody has a map has none.
#[derive(Clone, Default)]
pub struct Lamp { pub id: String, pub at: Option<Spot>, pub sign: String, pub words: String, pub tip: String, pub photo: String }
/// One gets from here to there, and unless it is only `one` way back again. `to` may be an area: on which of its floors one comes out,
/// and where, nobody says; or a chart: one comes out on that one.
#[derive(Clone)]
pub struct Link { pub from: String, pub to: String, pub how: String, pub one: bool }
pub struct Place {
    pub id: String, pub kind: usize, pub area: usize, pub name: Rc<str>, pub at: Spot,
    /// The place in words, how to get there, how it is done here, how its like are done.
    pub words: String, pub way: String, pub tip: String, pub skill: String, /// A file with a word on it.
    pub told: String, /// A file with a picture of it, as the map has it.
    pub photo: String, /// Further pictures of it, each with what is said of it.
    pub more: Vec<(String, String)>,
    pub code: Vec<String>,
    /// How many things it is, and ids that single ones of them once had: all of those collected mean this one is.
    pub count: u32, pub of: Vec<String>,
    /// So far from there it may be; 0 if the spot is known.
    pub within: f64,
    /// Only others have found it, and it is not certain yet: it counts nowhere and comes last.
    pub maybe: bool,
    /// Others say that it is not there any more: it is `maybe` too, he is never led to it, and the game's map has no sign for it.
    pub gone: bool,
    /// Where it lies itself; `at` is where one stands to take it, if that is known.
    pub lies: (f64, f64),
    /// So many metres above the ground, or below 0 under it.
    pub high: Option<f32>,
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

/// What is known of the floor that something is on.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Known { /// The one that is named, or none.
    #[default] All, /// One of those above and below that one, nobody says which.
    One, /// Higher than the ground, or lower.
    Above, Below }

/// `or`: other charts that look the same there, so that it may as well be on one of them. `floor`: a chart that lies `under` this one; without it
/// something is on the ground, or nobody has said that it is not.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Spot { pub x: f64, pub y: f64, pub z: Option<f64>, pub chart: usize, pub floor: Option<u16>, pub known: Known, pub or: Few, /// Where the links begin and end that lead there, see `Ways`.
    pub node: Option<u32> }

impl Spot {
    pub fn flat(&self, to: &Spot) -> f64 { far(self.x - to.x, self.y - to.y) }
    pub fn is_on(&self, chart: usize) -> bool { self.charts().any(|c| c == chart) }
    /// The chart that it is seen on.
    pub fn on(&self) -> usize { self.floor.map_or(self.chart, usize::from) }
    pub fn charts(self) -> impl Iterator<Item = usize> { std::iter::once(self.chart).chain(self.or.all().filter(move |c| *c != self.chart)) }
}

#[derive(Default)]
pub struct Data { /// How many metres a length is was only guessed.
    pub rough: bool, /// Where in the file of a place's `told` that stands, as a JSON pointer.
    pub told: String, /// Whose map it is, by its name.
    pub by: String, pub charts: Vec<Chart>, pub kinds: Vec<Kind>, pub areas: Vec<Area>, pub skills: BTreeMap<String, String>, pub lamps: Vec<Lamp>, pub links: Vec<Link>, pub places: Vec<Place>, pub progress: Progress }

/// A file with the player's progress, as the map writes it that the places are from: `{"S7":true,"C3":false}`.
/// `head`: what else has to be in it. `same`: ids of that map that mean one of these places.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Progress { pub head: json::Map<String, Value>, same: BTreeMap<String, String> }

/// The places are looked at one by one: all at once some ten thousand take many times what is kept of them.
#[derive(serde::Deserialize)]
struct Parts<'a> { charts: Value, kinds: Value, areas: Value, #[serde(default)] rough: Value, #[serde(default)] skills: Value, #[serde(default)] entrances: Value, #[serde(default)] lamps: Value, #[serde(default)] links: Value, #[serde(default)] progress: Progress, #[serde(default)] told: String, #[serde(default)] map: Value, #[serde(borrow)] places: Vec<&'a RawValue> }
#[derive(serde::Deserialize)]
struct Named { id: String }

fn text(v: &Value, key: &str) -> String { v[key].as_str().unwrap_or("").to_string() }
fn texts(v: &Value, key: &str) -> Vec<String> { list(v, key).iter().filter_map(|t| t.as_str().map(str::to_string)).collect() }
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map_or(&[], |l| l) }
/// Charts with the same one lie above each other: by their `stack`, or without that by their area.
fn stack(c: &Value) -> Option<(&str, &str)> { ["stack", "area"].into_iter().find_map(|k| Some((k, c[k].as_str().filter(|t| !t.is_empty())?))) }
/// The entries of a list, each with an `id`, or of an object, where that stands before it.
fn entries(v: &Value) -> Vec<(String, &Value)> { match v { Value::Object(o) => o.iter().map(|(i, e)| (i.clone(), e)).collect(), v => v.as_array().into_iter().flatten().map(|e| (text(e, "id"), e)).collect() } }
/// How long what was taken is gone, and what that is called. The day and the week of a game begin at an hour of its server, and nobody says
/// where that stands: after a whole one it is there again wherever it is.
fn every(v: &Value) -> Option<(u64, String)> {
    let (hours, name) = match v.as_str() {
        Some("day") => (24.0, "每天".into()),
        Some("week") => (168.0, "每周".into()),
        _ => v.as_f64().filter(|h| *h > 0.0 && *h < 1e5).map(|h| (h, if h % 24.0 == 0.0 { format!("{} 天", h / 24.0) } else { format!("{h} 小时") }))?,
    };
    Some(((hours * 3_600_000.0) as u64, name))
}

impl Data {
    /// The area of this id, or of one that it had formerly.
    pub fn area(&self, id: &str) -> Option<usize> { self.areas.iter().position(|a| a.id == id).or_else(|| self.areas.iter().position(|a| a.was.iter().any(|w| w == id))) }
    /// Which areas were on by what he had switched, as it was done until 0.2.16. One that he has never switched is as it was under its former id, and else as the one around it: a map
    /// may get smaller ones later.
    pub fn on(&self, switched: &BTreeMap<String, bool>) -> Vec<bool> {
        let on = |mut a: usize| {
            for _ in 0..self.areas.len() {
                let area = &self.areas[a];
                if let Some(on) = std::iter::once(&area.id).chain(&area.was).find_map(|id| switched.get(id)) { return *on }
                match self.areas.iter().position(|o| o.id == area.within) { Some(o) => a = o, None => break }
            }
            true
        };
        (0..self.areas.len()).map(on).collect()
    }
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
    /// All that belongs to what `area`, several `areas` or `chart` name, by place, and what that is called. To an area belongs what says so, or lies on a chart of it;
    /// to a chart what lies on it or on those above and below it, and what belongs to their area. None: there is no such one, or it is all of the ground.
    /// Several are called as the first of them.
    pub fn part(&self, v: &Value) -> Option<(&str, Vec<bool>)> {
        let named: Vec<&str> = v["areas"].as_array().into_iter().flatten().chain([&v["area"]]).filter_map(|a| a.as_str()).collect();
        let (areas, group): (Vec<usize>, _) = if named.is_empty() {
            let c = &self.charts[self.chart(v["chart"].as_str()?).filter(|&c| self.charts[c].is_floor())?];
            (c.area.into_iter().collect(), Some(c.group))
        } else { (named.iter().map(|a| self.areas.iter().position(|o| o.id == *a)).collect::<Option<_>>()?, None) };
        let mut own = vec![false; self.areas.len()];
        for &a in &areas { for (is, in_it) in own.iter_mut().zip(self.under(a)) { *is |= in_it; } }
        let name = group.map(|g| self.name(g)).or(areas.first().map(|&a| self.areas[a].name.as_str()))?;
        Some((name, self.places.iter().map(|p| { let c = &self.charts[p.at.on()]; own[p.area] || c.area.is_some_and(|a| areas.contains(&a)) || group == Some(c.group) }).collect()))
    }
    pub fn read(b: &[u8]) -> Result<Data, String> {
        let e = |e: json::Error| e.to_string();
        let Parts { rough, charts, kinds, areas, skills, entrances, lamps, links, progress, told, map, places: all } = json::from_slice(b).map_err(e)?;
        let v = &json!({ "rough": rough, "charts": charts, "kinds": kinds, "areas": areas, "skills": skills });
        let mut d = Data { progress, told, by: text(&map, "name"), ..Data::default() };
        let ids = |key: &str| -> HashMap<String, usize> { list(v, key).iter().enumerate().map(|(i, o)| (text(o, "id"), i)).collect() };
        let (charts, kinds, areas) = (ids("charts"), ids("kinds"), ids("areas"));
        let places = all.iter().enumerate().map(|(i, p)| Ok((json::from_str::<Named>(p.get()).map_err(e)?.id, i))).collect::<Result<HashMap<_, _>, String>>()?;
        let find = |all: &HashMap<String, usize>, o: &Value, key: &str| all.get(o[key].as_str().unwrap_or("")).copied().ok_or_else(|| format!("{}: `{key}` {} is not on the list", o["id"], o[key]));
        d.rough = v["rough"] == true;
        for (i, c) in list(v, "charts").iter().enumerate() {
            let area = if c["area"].is_string() { Some(find(&areas, c, "area")?) } else { None };
            let under = if c["under"].is_string() { Some(find(&charts, c, "under")?) } else { None };
            let group = list(v, "charts").iter().take(i).position(|o| stack(c).is_some() && stack(o) == stack(c) && o["under"] == c["under"]).unwrap_or(i);
            let level = d.charts.iter().filter(|o| o.group == group).count() as i32;
            let world = Some(text(c, "world")).filter(|w| !w.is_empty()).unwrap_or_else(|| under.map_or(String::new(), |g| text(&list(v, "charts")[g], "world")));
            let bounds = match &list(c, "within").iter().filter_map(Value::as_f64).collect::<Vec<_>>()[..] { [x, y, w, h] => Some([*x, *y, x + w, y + h]), _ => None };
            d.charts.push(Chart { id: text(c, "id"), name: text(c, "name"), floor: text(c, "floor"), area, under, group, level, world, bounds, drawn: c["picture"].is_string() });
        }
        d.kinds = list(v, "kinds").iter().map(|k| {
            let again = k["again"] == true;
            // Those of which that is known stand together by it: he goes for what is there at the same time.
            let (every, group) = every(&k["every"]).filter(|_| again).map_or((None, text(k, "group")), |(ms, name)| (Some(ms), name));
            Kind { id: text(k, "id"), name: text(k, "name"), group, image: text(k, "image"), again, every, aside: k["aside"] == true, flees: k["flees"] == true }
        }).collect();
        d.areas = list(v, "areas").iter().map(|a| Area { id: text(a, "id"), name: text(a, "name"), within: text(a, "in"), was: texts(a, "was"), shape: list(a, "shape").iter().filter_map(|p| Some((p[0].as_f64()?, p[1].as_f64()?))).collect(), chart: a["chart"].as_str().and_then(|c| charts.get(c).copied()), used: false }).collect();
        d.skills = v["skills"].as_object().into_iter().flatten().filter_map(|(k, t)| Some((k.clone(), t.as_str()?.to_string()))).collect();
        d.ways(&lamps, &links);
        // Whoever gives these says it so too, for those who do not know them.
        let old = lamps.is_null() && links.is_null();
        // As it was before 0.3.14: an entrance is a lamp with a link into an area, and `by` of a place a link to that.
        for e in list(&json!({ "l": entrances }), "l").iter().filter(|_| old) {
            find(&areas, e, "to").or_else(|_| find(&charts, e, "to"))?;
            d.lamps.push(Lamp { id: text(e, "id"), at: Some(d.at(e, |c| charts.get(c).copied())?), sign: "door".into(), words: text(e, "way"), tip: text(e, "tip"), photo: text(e, "photo") });
            d.links.push(Link { from: text(e, "id"), to: text(e, "to"), how: "door".into(), one: false });
        }
        // As they grow, a list this long would be there twice; and most are called what their kind is.
        d.places = Vec::with_capacity(all.len());
        let names: Vec<Rc<str>> = d.kinds.iter().map(|k| k.name.as_str().into()).collect();
        for p in all {
            let p = &json::from_str::<Value>(p.get()).map_err(e)?;
            let kind = find(&kinds, p, "kind")?;
            let name = p["name"].as_str().map_or(names[kind].clone(), Rc::from);
            let opens = texts(p, "opens").iter().map(|o| places.get(o).copied().ok_or_else(|| format!("{}: `opens` {o} is not on the list", p["id"]))).collect::<Result<_, _>>()?;
            if let Some(e) = p["by"].as_str().filter(|_| old) { d.links.push(Link { from: e.into(), to: text(p, "id"), how: "door".into(), one: false }); }
            let mut at = d.at(p, |c| charts.get(c).copied())?;
            let high = p["lies"].as_f64().map(|m| m as f32);
            at.known = match (p["lies"].as_str(), high) { (Some("below"), _) => Known::Below, (Some("above"), _) => Known::Above, (_, Some(m)) if m as f64 <= -LEVEL => Known::Below, (_, Some(m)) if m as f64 >= LEVEL => Known::Above, _ => Known::All };
            let lies = (at.x, at.y);
            if let [x, y, z @ ..] = &list(p, "stand").iter().filter_map(Value::as_f64).collect::<Vec<_>>()[..] { (at.x, at.y, at.z) = (*x, *y, z.first().copied().or(at.z)); }
            let area = find(&areas, p, "area")?;
            d.areas[area].used = true;
            d.places.push(Place {
                id: text(p, "id"), kind, area, name, at, words: text(p, "at"), way: text(p, "way"), tip: text(p, "tip"), skill: text(p, "skill"), told: text(p, "told"),
                code: texts(p, "code"), photo: text(p, "photo"), more: list(p, "photos").iter().map(|o| (text(o, "file"), text(o, "text"))).filter(|o| !o.0.is_empty()).collect(), count: p["count"].as_u64().unwrap_or(1).max(1) as u32, of: texts(p, "of"), within: p["within"].as_f64().unwrap_or(0.0).max(0.0), maybe: p["maybe"] == true, gone: p["gone"] == true, lies, high, opened_by: None, opens,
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
    /// `rest`: those that are put off or were not collected after all. One of its parts is enough for a pile that is not collected.
    pub fn renew(&self, got: &mut Vec<String>, when: &mut BTreeMap<String, u64>, rest: [&mut BTreeSet<String>; 3]) -> bool {
        let had: HashSet<String> = got.iter().cloned().collect();
        let places: HashSet<&str> = self.places.iter().map(|p| p.id.as_str()).collect();
        let mut now: HashMap<&str, &str> = self.progress.same.iter().filter(|(old, _)| !places.contains(old.as_str())).map(|(old, new)| (old.as_str(), new.as_str())).collect();
        now.extend(self.places.iter().filter(|p| !p.of.is_empty() && p.of.iter().all(|o| had.contains(o))).flat_map(|p| p.of.iter().map(|o| (o.as_str(), p.id.as_str()))));
        let mut changed = got.iter().any(|g| now.contains_key(g.as_str()));
        for (old, new) in &now { if let Some(t) = when.remove(*old) { let w = when.entry(new.to_string()).or_default(); *w = t.max(*w); } }
        let mut there = HashSet::new();
        *got = std::mem::take(got).into_iter().map(|g| now.get(g.as_str()).map_or(g.clone(), |n| n.to_string())).filter(|g| there.insert(g.clone())).collect();
        now.extend(self.places.iter().flat_map(|p| p.of.iter().map(|o| (o.as_str(), p.id.as_str()))));
        for all in rest {
            for (old, new) in all.iter().filter_map(|o| Some((o.clone(), now.get(o.as_str()).filter(|n| **n != o.as_str())?.to_string()))).collect::<Vec<_>>() {
                all.remove(&old);
                if !there.contains(&new) { all.insert(new); }
                changed = true;
            }
        }
        changed
    }

    /// Where that lies. What the player has made may name a floor as its chart.
    fn at(&self, o: &Value, chart: impl Fn(&str) -> Option<usize>) -> Result<Spot, String> {
        let on = |c: &str| chart(c).ok_or_else(|| format!("{}: the chart {c} is not on the list", text(o, "id")));
        let number = |key: &str| o[key].as_f64().ok_or_else(|| format!("{}: no `{key}`", text(o, "id")));
        let own = on(o["chart"].as_str().unwrap_or(""))?;
        let (chart, floor) = match (self.charts[own].under, o["floor"].as_str()) {
            (Some(ground), _) => (ground, Some(own)),
            (None, Some(f)) => (own, Some(on(f)?)),
            _ => (own, None),
        };
        if let Some(f) = floor.filter(|f| self.charts[*f].under != Some(chart)) { return Err(format!("{}: {} is no floor of {}", text(o, "id"), self.charts[f].id, self.charts[chart].id)); }
        let or = texts(o, "or").iter().map(|c| on(c)).collect::<Result<Vec<_>, _>>()?;
        Ok(Spot { x: number("x")?, y: number("y")?, z: o["z"].as_f64(), chart, floor: floor.map(|f| f as u16), or: Few::of(or.into_iter()), ..Spot::default() })
    }
    /// The same of what the page or a fact says; nothing if this map does not have the chart.
    pub fn locate(&self, o: &Value) -> Option<Spot> { self.at(o, |c| self.chart(c)).ok() }

    /// Lamps and links as they stand in a file. One on a chart that is not here is none.
    pub fn ways(&mut self, lamps: &Value, links: &Value) { let (l, k) = self.joins(lamps, links); self.lamps.extend(l); self.links.extend(k); }
    pub fn joins(&self, lamps: &Value, links: &Value) -> (Vec<Lamp>, Vec<Link>) {
        (entries(lamps).into_iter().filter(|(_, o)| o["chart"].is_null() || self.locate(o).is_some()).map(|(id, o)| Lamp { id, at: self.locate(o), sign: text(o, "sign"), words: text(o, "words"), tip: text(o, "tip"), photo: text(o, "photo") }).collect(),
            entries(links).into_iter().map(|(_, o)| Link { from: text(o, "from"), to: text(o, "to"), how: text(o, "how"), one: o["one"] == true }).collect())
    }

    /// The player's lamps, and the ways that he has: each is a row of spots of its own, so that none leads into another one. A spot that
    /// has a lamp says what that says, and is called after it, `<lamp>#<way>/<number>`; without one there is nothing before the `#`.
    pub fn laid(&self, lamps: &Value, ways: &Value) -> (Vec<Lamp>, Vec<Link>) {
        let (mut l, mut links) = self.joins(lamps, &Value::Null);
        let mut spots = vec![];
        for (to, w) in ways.as_object().into_iter().flatten() {
            let (row, _) = self.joins(&Value::from(w["spots"].as_array().into_iter().flatten().enumerate().map(|(i, s)| {
                let mut s = s.clone();
                let lamp = text(&s, "lamp");
                if let Some(o) = lamps.get(&lamp) { for k in ["sign", "words", "photo"] { s[k] = o[k].clone(); } }
                s["id"] = format!("{lamp}#{}/{i}", text(w, "id")).into();
                s
            }).collect::<Vec<_>>()), &Value::Null);
            let how = |id: &str| id.rsplit_once('/').and_then(|i| i.1.parse::<usize>().ok()).map_or(String::new(), |i| text(&w["spots"][i], "how"));
            for (i, s) in row.iter().enumerate() {
                let (next, how) = row.get(i + 1).map_or((to.clone(), text(w, "how")), |n| (n.id.clone(), how(&n.id)));
                links.push(Link { from: s.id.clone(), to: next, one: matches!(how.as_str(), "jump" | "teleport"), how });
            }
            spots.extend(row);
        }
        l.extend(spots);
        (l, links)
    }

    pub fn chart(&self, id: &str) -> Option<usize> { self.charts.iter().position(|c| c.id == id) }
    /// The charts that lie above each other where it is, by the first of them; of the ground that itself.
    pub fn group(&self, s: &Spot) -> usize { self.charts[s.on()].group }
    pub fn on_floor(&self, s: &Spot) -> bool { self.charts[s.on()].is_floor() }
    /// What those are called together.
    pub fn name(&self, group: usize) -> &str { let c = &self.charts[group]; if c.name.is_empty() { c.area.map_or("", |a| &self.areas[a].name) } else { &c.name } }
    /// That one lies above or below the ground, nobody says on which floor, and it may be where the other is.
    pub fn may_be_at(&self, one: &Spot, other: &Spot) -> bool {
        matches!(one.known, Known::Above | Known::Below) && one.floor.is_none() && !self.apart(one, other) && self.on_floor(other) && self.charts[other.on()].bounds.is_some_and(|[l, t, r, b]| (l..=r).contains(&one.x) && (t..=b).contains(&one.y))
    }

    /// How many floors further down the other spot is; none if one has to pass an entrance to get there. Who is on the ground by all that is known may
    /// be on a floor of it all the same.
    pub fn floors(&self, from: &Spot, to: &Spot) -> Option<i32> {
        if self.group(from) != self.group(to) {
            let same = from.chart == to.chart && (from.floor.is_none() || to.floor.is_none());
            return (same || self.may_be_at(from, to) || self.may_be_at(to, from)).then_some(0);
        }
        if from.known == Known::One || to.known == Known::One { return Some(0); }
        let on = |s: &Spot| { let (one, floor) = (s.on(), s.floor.is_some()); std::iter::once(one).chain(s.or.all().filter(move |c| *c != one && self.charts[*c].under.is_some() == floor)) };
        on(from).flat_map(|a| on(to).map(move |b| self.charts[b].level - self.charts[a].level)).min_by_key(|down| down.abs())
    }
    pub fn beside(&self, from: &Spot, to: &Spot) -> bool { self.floors(from, to) == Some(0) }
    /// The way as the bird flies, on the same floor; else endless.
    /// What is above or below him, if that is known, is so much further away; a little more or less high is nothing.
    pub fn away(&self, from: &Spot, to: &Spot) -> f64 {
        let high = from.z.zip(to.z).map_or(0.0, |(a, b)| ((a - b).abs() - LEVEL).max(0.0));
        if self.beside(from, to) { from.flat(to).hypot(high) } else { f64::INFINITY }
    }

    pub fn apart(&self, a: &Spot, b: &Spot) -> bool { self.charts[a.chart].world != self.charts[b.chart].world }

    /// Whether the edge of this area holds there.
    fn holds(&self, a: &Area, s: &Spot) -> bool { !a.shape.is_empty() && a.chart.is_none_or(|c| self.charts[c].world == self.charts[s.chart].world) }
    /// Whether it would be known if he were in this area: its edge is, or it is that of some charts and all others there have edges.
    pub fn ends(&self, area: usize, s: &Spot) -> bool { self.holds(&self.areas[area], s) || self.charts.iter().any(|c| c.area == Some(area)) && self.areas.iter().any(|a| self.holds(a, s)) }
    /// The area that he is in, if anything says so, and if places say that they are in it: of a cave they may name the ground above.
    pub fn area_at(&self, s: &Spot) -> Option<usize> { self.charts[s.on()].area.filter(|a| self.areas[*a].used).or_else(|| self.areas.iter().position(|a| a.used && self.holds(a, s) && inside(&a.shape, s.x, s.y))) }
}

pub fn inside(shape: &[(f64, f64)], x: f64, y: f64) -> bool {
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
        let example = text.split("```json").find(|t| t.contains("\"lamps\"")).and_then(|t| t.split("```").next()).unwrap();
        let mut v: Value = json::from_str(example).unwrap();
        let d = Data::read(v.to_string().as_bytes()).unwrap();
        let p = &d.places[0];
        assert_eq!((p.at.z, p.code.len(), &p.opens[..], d.places[1].opened_by, d.kinds[1].again), (Some(12.0), 1, &[1][..], Some(0), true));
        // An entrance as it was said before 0.3.14 says the same.
        let of = |d: &Data| (d.lamps.iter().map(|l| (l.id.clone(), l.at, l.words.clone(), l.tip.clone(), l.sign.clone())).collect::<Vec<_>>(), d.links.iter().map(|l| (l.from.clone(), l.to.clone(), l.how.clone())).collect::<Vec<_>>());
        let mut old = v.clone();
        let (l, _) = (old["lamps"].take(), old["links"].take());
        old["entrances"] = json!([{ "id": "E1", "chart": "surface", "x": l[0]["x"], "y": l[0]["y"], "to": "tower-sewer", "photo": l[0]["photo"], "way": l[0]["words"], "tip": l[0]["tip"] }]);
        old["places"][0]["by"] = "E1".into();
        assert_eq!(of(&Data::read(old.to_string().as_bytes()).unwrap()), of(&d));
        assert!(["tower-b1", "tower-b2"].iter().all(|c| p.at.is_on(d.chart(c).unwrap())));
        // On a floor of the ground, and somewhere below it.
        let (up, low) = (&d.places[3], &d.places[2]);
        assert_eq!((up.at.chart, up.at.on(), d.name(d.group(&up.at)), &*d.charts[up.at.on()].floor, low.high, low.at.known), (0, d.chart("hall-2").unwrap(), "天文台", "二层", Some(-6.5), Known::Below));
        assert_eq!(d.floors(&Spot::default(), &up.at), Some(0), "who is not said to be on a floor may be there");
        v["places"][3]["floor"] = "tower-b1".into();
        assert!(Data::read(v.to_string().as_bytes()).err().unwrap().contains("no floor of surface"));
        v["places"][3]["floor"] = "hall-2".into();
        v["places"][0]["kind"] = "hat".into();
        assert!(Data::read(v.to_string().as_bytes()).err().unwrap().contains("hat"));
        assert!(Data::read(b"{\"data\":[]}").err().unwrap().contains("charts"), "another file is not taken for an empty one");
    }

    /// Two worlds with the same metres, a cave below two districts, and a tower that has no area.
    fn worlds() -> Data {
        let square = |x: f64| json!([[x, 0], [x + 100.0, 0], [x + 100.0, 100], [x, 100]]);
        let place = |id: &str, area: &str, chart: &str, floor: Value| json!({ "id": id, "kind": "k", "area": area, "chart": chart, "floor": floor, "x": 50, "y": 50 });
        let up = |id: &str, floor: &str| json!({ "id": id, "floor": floor, "name": "塔", "under": "g", "stack": "t", "within": [0, 0, 60, 60] });
        Data::read(json!({
            "charts": [{ "id": "g", "world": "1" }, { "id": "c1", "world": "1", "area": "cave" }, { "id": "c2", "world": "1", "area": "cave" }, up("t2", "二层"), up("t1", "一层"), { "id": "far", "world": "2" }],
            "kinds": [{ "id": "k", "name": "箱" }],
            "areas": [{ "id": "land", "name": "国" , "chart": "g", "shape": [[0, 0], [900, 0], [900, 900], [0, 900]] }, { "id": "a", "name": "甲", "in": "land", "chart": "g", "shape": square(0.0) }, { "id": "b", "name": "乙", "in": "land", "chart": "g", "shape": square(100.0) }, { "id": "cave", "name": "洞", "in": "a" }, { "id": "o", "name": "外", "chart": "far", "shape": square(0.0) }],
            "places": [place("1", "a", "g", Value::Null), place("2", "a", "c1", Value::Null), place("3", "b", "c2", Value::Null), place("4", "b", "g", json!("t2")), place("5", "a", "g", json!("t1")), place("6", "cave", "c1", Value::Null), place("7", "o", "far", Value::Null)],
        }).to_string().as_bytes()).unwrap()
    }
    /// What lies in a cave belongs to its own district and to the cave too, and to no other district that the cave lies in.
    #[test]
    fn what_belongs_together() {
        let d = worlds();
        let of = |v: Value| d.part(&v).map(|(name, own)| (name.to_string(), d.places.iter().zip(own).filter(|p| p.1).map(|p| &*p.0.id).collect::<String>()));
        for (v, name, all) in [(json!({ "area": "a" }), "甲", "1256"), (json!({ "area": "b" }), "乙", "34"), (json!({ "area": "cave" }), "洞", "236"), (json!({ "chart": "c2" }), "洞", "236"), (json!({ "chart": "t1" }), "塔", "45"), (json!({ "area": "land" }), "国", "123456"), (json!({ "areas": ["b", "cave"] }), "乙", "2346")] {
            assert_eq!(of(v.clone()), Some((name.into(), all.into())), "{v}");
        }
        for v in [json!({ "chart": "g" }), json!({ "area": "nowhere" }), json!({ "areas": ["a", "nowhere"] }), json!({})] { assert_eq!(of(v), None); }
    }
    /// A district that is called otherwise now, and a map that has become several: he had switched them off.
    #[test]
    fn a_switch_stays_with_an_area_that_is_named_anew() {
        let d = Data::read(br#"{"charts":[{"id":"c"}],"kinds":[],"places":[],"areas":[{"id":"land","name":"L"},{"id":"new","name":"N","in":"land","was":["older","old"]},
            {"id":"p1","name":"P","in":"land","was":["map"]},{"id":"p2","name":"Q","in":"land","was":["map"]}]}"#).unwrap();
        let on = |all: &[(&str, bool)]| d.on(&all.iter().map(|(id, on)| (id.to_string(), *on)).collect());
        assert_eq!(on(&[]), [true; 4]);
        assert_eq!(on(&[("old", false)]), [true, false, true, true]);
        assert_eq!(on(&[("map", false)]), [true, true, false, false]);
        assert_eq!(on(&[("map", false), ("p1", true)]), [true, true, true, false], "what he has switched since holds");
        assert_eq!(on(&[("land", false), ("old", true)]), [false, true, false, false], "and the one around it only where there is neither");
    }
    #[test]
    fn an_edge_holds_in_its_world() {
        let d = worlds();
        let at = |chart: &str, x: f64| d.area_at(&d.locate(&json!({ "chart": chart, "x": x, "y": 50 })).unwrap()).map(|a| &*d.areas[a].name);
        assert_eq!((at("g", 50.0), at("g", 150.0), at("far", 50.0), at("far", 150.0), at("t1", 50.0), at("c2", 150.0)), (Some("甲"), Some("乙"), Some("外"), None, Some("甲"), Some("洞")));
        assert_eq!(at("g", 500.0), None, "around the districts there is the land, of which no place says that it is in it");
    }

    /// A pile that takes the place of its parts, and a place whose id has changed.
    #[test]
    fn a_record_follows_places_that_are_named_anew() {
        let d = Data::read(br#"{"charts":[{"id":"c"}],"kinds":[{"id":"k","name":"K"}],"areas":[{"id":"a","name":"A"},{"id":"b","name":"B","in":"a"},{"id":"o","name":"O"}],"progress":{"same":{"old":"new"}},
            "places":[{"id":"p","kind":"k","area":"b","chart":"c","x":0,"y":0,"count":2,"of":["p1","p2"]},{"id":"new","kind":"k","area":"a","chart":"c","x":1,"y":0}]}"#).unwrap();
        let of = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let mut when = BTreeMap::from([("p1".to_string(), 5), ("p2".to_string(), 7), ("x".to_string(), 1)]);
        let mut got = of(&["p1", "x"]);
        let [mut later, mut doubt, mut left] = [&["old"][..], &["p1", "y"], &[]].map(|l| BTreeSet::from_iter(of(l)));
        assert!(!d.renew(&mut got, &mut when, [&mut left, &mut BTreeSet::new(), &mut BTreeSet::new()]), "one of two does not make the pile collected");
        assert!(d.renew(&mut got, &mut when, [&mut later, &mut doubt, &mut left]), "what is put off is so under its new name");
        assert_eq!((&later, &doubt, &left, &got), (&BTreeSet::from(["new".to_string()]), &BTreeSet::from(["p".to_string(), "y".to_string()]), &BTreeSet::new(), &of(&["p1", "x"])));
        let mut got = of(&["p2", "x", "old", "p1"]);
        assert!(d.renew(&mut got, &mut when, [&mut later, &mut doubt, &mut left]));
        assert_eq!((&got, &when), (&of(&["p", "x", "new"]), &BTreeMap::from([("p".to_string(), 7), ("x".to_string(), 1)])));
        assert!(!d.renew(&mut got, &mut when, [&mut later, &mut doubt, &mut left]));
        let file = d.file(&got);
        assert!(["p", "p1", "p2", "old", "new"].iter().all(|i| file[*i] == true), "{file}");
        assert_eq!((d.under(0), d.places[0].count), (vec![true, true, false], 2));
    }
}
