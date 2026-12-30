//! Leads from one collectable place to the next. Knows no game: where the player is and what there is comes as facts.
mod data;
mod ground;
mod plan;
mod route;

use buoy::json::{self, Value, json};
use buoy::overlay::{self, Panel};
use buoy::{Area, Corner, Event, Point, Settings, capture, facts, log, page, store, timer, touch};
use data::{Few, Data, Spot};
use ground::Ground;
use route::{Mark, Marked, Photo, Route, Undone, View, What};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const POSITION: &str = "position@1";
const MAP: &str = "map@1";
/// The opened map is so many marks wide: of more in one spot one is drawn, and the others when he looks closer.
const ACROSS: f64 = 40.0;
const PLACES: &str = "places@1";
const TAKEN: &str = "taken@1";
const KNOWN: &str = "known@1";
const COUNT: &str = "count@1";
/// Kept: whether the ground that is not known yet is covered on the opened map.
const VEIL: &str = "veil";
const BAR: Area = Area { origin: Corner::Top, x: -0.21, y: 0.02, w: 0.42, h: 0.18 };
const PHOTO: Area = Area { origin: Corner::Right, x: -0.36, y: -0.12, w: 0.32, h: 0.24 };
/// On a phone the right side is full of the game's buttons; free is what lies between a minimap at the top left and the middle.
const PHOTO_ON_PHONE: Area = Area { origin: Corner::TopLeft, x: 0.43, y: 0.155, w: 0.32, h: 0.24 };
/// Between two redraws while the arrow is still right.
const TEXT_MS: u64 = 240;
/// Degrees: below this the arrow stays, from here on it does not wait.
const ARROW: [f64; 2] = [2.0, 6.0];
/// Without a position for so long the player is told.
const LOST_MS: u64 = 1500;
const DONE_MS: u64 = 6000;
/// Metres: who has been so far away from a place that he marked and sees its sign when he comes back has not collected it. A sign
/// that is seen for so long is there.
const AWAY: f64 = 60.0;
const STAYS_MS: u64 = 2000;
/// Stops drawn while walking; on the open map all of the district.
const STOPS: usize = 4;
const PHOTOS: usize = 3;
/// So many the page lists, for the player to take back those that he has not collected after all.
const RECENT: usize = 1000;
/// All that is collected, for the player to save.
const PROGRESS: &str = "progress.json";
/// The sign that the player holds on to the target.
const LOCK: &str = "lock.png";

/// The bar over the game, as it was drawn last.
#[derive(Default, PartialEq)]
struct Bar { turn: Option<f64>, metres: String, rest: Vec<String> }

struct Collect {
    payload: String,
    data: Rc<Data>,
    route: Route,
    marked: Marked,
    /// Ids, the last one collected at the end; also some that are not on the map.
    got: Vec<String>,
    /// When the latest of them were collected, in Unix milliseconds.
    when: BTreeMap<String, u64>,
    later: BTreeSet<String>,
    /// What was taken back last on the page: where it stood in `got`, its id, and when it was collected.
    out: Vec<(usize, String, Option<u64>)>,
    /// The player said that they are not collected; that holds against the game until it shows them itself.
    doubt: BTreeSet<String>,
    /// Put back because the game showed them. If they are marked again that holds: the sign may be another's.
    returned: BTreeSet<String>,
    /// Marked since he last was well away from them: their signs may still stand there.
    recent: BTreeSet<String>,
    /// What the game shows around him as left, and since when, if that is marked as collected.
    left: BTreeSet<String>,
    signs: BTreeMap<String, u64>,
    /// What the player has switched on or off, of areas and kinds.
    areas: BTreeMap<String, bool>,
    kinds: BTreeMap<String, bool>,
    mode: Photo,
    /// Every target is held on to.
    always: bool,
    hidden: bool,
    walking: bool,
    on_map: bool,
    /// When the position was last known, or began to be waited for.
    seen: u64,
    done: Option<u64>,
    bar: Option<(Bar, u64)>,
    photo: Option<String>,
    marks: BTreeMap<usize, Vec<Mark>>,
    /// What else is seen on the opened map, and on which chart.
    sight: (usize, Vec<Mark>),
    prepared: BTreeSet<String>,
    /// What the files of `told` say, as far as they were asked for; nothing if they are not here.
    said: BTreeMap<String, String>,
    ground: Option<Ground>,
    /// What the game's own signs say of places: true for higher than he is, false for lower.
    high: BTreeMap<String, bool>,
    /// By area, where the game counts other than this record.
    differs: BTreeMap<usize, Vec<Value>>,
    /// Whether what is not known is to be covered, and whether that is drawn as it is now.
    veil: bool,
    veiled: Option<bool>,
    /// What he chose or marked on the page is not counted yet. Many of these come at once, and some games have 70000 places.
    stale: bool,
    visit: Option<(usize, bool)>,
}

buoy::plugin!(Collect);

fn mode(v: &str) -> Photo { match v { "near" => Photo::Near, "key" => Photo::Key, _ => Photo::Brief } }

fn stored(key: &str) -> Value {
    store::get(key).map_or(Value::Null, |b| json::from_slice(&b).unwrap_or_else(|e| { log(&format!("store {key}: {e}")); Value::Null }))
}
/// So many characters fit beside the game.
const LONGEST: usize = 90;
/// What stands at this place of a JSON file, in one line, and of a long text its first sentences.
fn word(b: &[u8], at: &str) -> Option<String> {
    let v: Value = json::from_slice(b).ok()?;
    let t = v.pointer(at)?.as_str()?.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("，");
    if t.chars().count() <= LONGEST { return Some(t) }
    let part: String = t.chars().take(LONGEST).collect();
    let end = |of: &[char]| part.char_indices().filter(|(_, c)| of.contains(c)).last().map(|(i, _)| i).filter(|i| *i > part.len() / 3);
    Some(match end(&['。', '；', '！', '？']).or_else(|| end(&['，', '、'])) { Some(i) => part[..i].into(), None => format!("{part}…") })
}
fn save(key: &str, v: Value) { if let Err(e) = store::set(key, Some(v.to_string().as_bytes())) { log(&format!("store {key}: {e}")); } }
fn show(form: &str, v: &Value) { if let Err(e) = page::show(form, &v.to_string()) { log(&format!("{form}: {e}")); } }
fn words(v: &Value) -> impl Iterator<Item = String> { v.as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)) }
fn switches(v: Value) -> BTreeMap<String, bool> { v.as_object().into_iter().flatten().filter_map(|(k, on)| Some((k.clone(), on.as_bool()?))).collect() }

impl buoy::Plugin for Collect {
    fn start(now: u64, s: Settings) -> Collect {
        let data = Rc::new(Data::default());
        let mut c = Collect {
            payload: String::new(), route: Route::new(data.clone()), data, marked: Marked::default(), got: words(&stored("got")).collect(), when: json::from_value(stored("when")).unwrap_or_default(), later: words(&stored("later")).collect(), out: vec![], doubt: words(&stored("doubt")).collect(),
            returned: words(&stored("returned")).collect(), recent: BTreeSet::new(), left: BTreeSet::new(), signs: BTreeMap::new(),
            areas: switches(stored("areas")), kinds: switches(stored("kinds")), mode: mode(s.get("photo")), always: s.on("lock"), hidden: false, walking: false, on_map: false, seen: now, done: None, bar: None, photo: None,
            marks: BTreeMap::new(), sight: Default::default(), prepared: BTreeSet::new(), said: BTreeMap::new(), ground: None, high: BTreeMap::new(), differs: BTreeMap::new(), veil: stored(VEIL) != json!(false), veiled: None, stale: false, visit: None,
        };
        c.load();
        c.ground();
        c.shown(now);
        c.counted(now);
        // Since when they are seen, and what was marked meanwhile, nobody knows.
        c.signs.clear();
        c
    }

    fn handle(&mut self, now: u64, events: Vec<Event>) {
        let mut at_once = false;
        for e in events {
            at_once |= e.kind != "fact" || e.value == "gone";
            if e.kind != "page" || !["area", "kind", "mark"].contains(&e.id.as_str()) { self.count(); }
            match e.parts() {
                ("fact", PLACES, _) => { self.load(); self.ground(); self.counted(now); }
                ("fact", KNOWN, _) => self.ground(),
                ("fact", TAKEN, "new") => self.shown(now),
                ("fact", COUNT, "new") => self.counted(now),
                ("file", name, "here") => {
                    if self.data.places.is_empty() { self.load(); self.ground(); }
                    self.said.remove(name);
                    if self.photo.as_deref() == Some(name) { self.route.photo_came(now); }
                }
                ("screen", id, v) => {
                    if id.ends_with(":map") { self.on_map = v == "open"; }
                    if id.ends_with(":walking") { self.walking = v == "open"; self.seen = now; }
                }
                ("setting", "photo", v) => self.mode = mode(v),
                ("setting", "lock", v) => { self.always = v == "true"; self.route.always_lock(self.always); }
                ("page", what @ ("area" | "kind"), v) => self.choose(what, v),
                ("page", "mark", v) => self.set(now, v),
                ("page", "veil", v) => if let Some(on) = json::from_str::<Value>(v).ok().and_then(|v| v["on"].as_bool()) { self.cover_or_not(on) },
                ("page", "import", v) => self.take_over(v),
                ("page", "back", v) => self.back(v),
                ("page", "restore", _) => self.restore(),
                ("key", "guide", _) => self.hidden = !self.hidden,
                ("key", "veil", _) => if self.on_map && !self.hidden { self.cover_or_not(!self.veil) },
                ("key", key, _) if !self.hidden => self.key(now, key),
                _ => {}
            }
        }
        self.count();
        self.go(now, at_once);
    }
}

impl Collect {
    /// The progress in a file: what is new in it is added, and nothing taken away.
    fn take_over(&mut self, text: &str) {
        let read = json::from_str::<Value>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string()).and_then(|v| Ok((self.data.collected(&v)?, v)));
        let said = match read {
            Ok((all, v)) => {
                let (before, mut had) = (self.marked.got.iter().filter(|g| **g).count(), self.got.iter().cloned().collect::<BTreeSet<_>>());
                for id in all { self.later.remove(&id); self.doubt.remove(&id); if had.insert(id.clone()) { self.recent.insert(id.clone()); self.got.push(id); } }
                self.data.clone().renew(&mut self.got);
                self.later.extend(words(&v["laterIds"]).filter(|i| !had.contains(i)));
                self.keep();
                self.marked();
                match self.marked.got.iter().filter(|g| **g).count() - before { 0 => "里面的都已经收集过了".into(), n => format!("加入了 {n} 处") }
            }
            Err(e) => { log(&format!("import: {e}")); "这不是这个游戏的收集进度".into() }
        };
        show("said@1", &json!({ "text": said }));
    }
    /// Those that the player has not collected after all.
    fn back(&mut self, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let ids: BTreeSet<String> = words(&v["ids"]).chain(v["id"].as_str().map(str::to_string)).collect();
        self.out = self.got.iter().enumerate().filter(|g| ids.contains(g.1)).map(|(i, g)| (i, g.clone(), self.when.get(g).copied())).collect();
        if self.out.is_empty() { return log(&format!("page back: {value}")) }
        self.got.retain(|g| !ids.contains(g));
        self.doubt.extend(self.out.iter().map(|o| o.1.clone()));
        self.keep();
        self.marked();
        show("said@1", &json!({ "text": format!("移除了 {} 处", self.out.len()) }));
    }
    /// One that he marks on the map of the page, or not.
    fn set(&mut self, now: u64, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let (Some(id), Some(got)) = (v["id"].as_str().map(str::to_string), v["got"].as_bool()) else { return log(&format!("page mark: {value}")) };
        if !self.data.places.iter().any(|p| p.id == id) || self.got.contains(&id) == got { return }
        if got { if self.visit.as_ref().is_some_and(|v| self.data.places[v.0].id == id) { self.finish_visit("taken"); } self.later.remove(&id); self.doubt.remove(&id); self.recent.insert(id.clone()); self.when.insert(id.clone(), now); self.got.push(id); }
        else { self.got.retain(|g| *g != id); self.doubt.insert(id); }
        self.keep();
        self.stale = true;
    }
    fn cover_or_not(&mut self, on: bool) { self.veil = on; save(VEIL, json!(on)); self.map_page(); }
    fn map_page(&self) {
        let v: Value = json::from_str(&self.payload).unwrap_or_default();
        let (Some(file), Some(version)) = (v["file"].as_str(), v["version"].as_str()) else { return };
        if !self.data.charts.iter().any(|c| c.drawn) { return }
        let mut bits = vec![0u8; self.marked.got.len().div_ceil(8)];
        for i in (0..self.marked.got.len()).filter(|&i| self.marked.got[i]) { bits[i / 8] |= 128 >> (i % 8); }
        let ground = self.ground.as_ref().and_then(|_| json::from_str::<Value>(&facts::read(KNOWN)?.payload).ok());
        show("map@1", &json!({ "file": file, "version": version, "got": buoy::base64(&bits), "ground": ground, "veil": self.veil }));
    }

    /// And they are collected all the same.
    fn restore(&mut self) {
        let had: BTreeSet<String> = self.got.iter().cloned().collect();
        let out: Vec<_> = std::mem::take(&mut self.out).into_iter().filter(|o| !had.contains(&o.1)).collect();
        if out.is_empty() { return }
        show("said@1", &json!({ "text": format!("恢复了 {} 处", out.len()) }));
        for (at, id, when) in out {
            self.doubt.remove(&id);
            self.later.remove(&id);
            if let Some(t) = when { self.when.insert(id.clone(), t); }
            self.recent.insert(id.clone());
            self.got.insert(at.min(self.got.len()), id);
        }
        self.keep();
        self.marked();
    }
    /// What the game itself shows as collected is marked. What it shows as left although it is marked is put back, see `put_back`.
    fn shown(&mut self, now: u64) {
        let Some(v) = facts::read(TAKEN).and_then(|f| json::from_str::<Value>(&f.payload).ok()) else { return };
        let left: BTreeSet<String> = words(&v["left"]).collect();
        let had: BTreeSet<&String> = self.got.iter().collect();
        let known: BTreeSet<&str> = self.data.places.iter().map(|p| p.id.as_str()).collect();
        for id in left.difference(&self.left).filter(|i| had.contains(i) && !self.recent.contains(*i) && !self.returned.contains(*i)) { self.signs.insert(id.clone(), now); }
        self.signs.retain(|id, _| left.contains(id));
        let taken: Vec<String> = words(&v["taken"]).filter(|i| known.contains(i.as_str()) && !had.contains(i) && !self.doubt.contains(i)).collect();
        let doubts = self.doubt.len();
        self.doubt.retain(|d| !left.contains(d));
        self.left = left;
        self.high = [("above", true), ("below", false)].into_iter().flat_map(|(key, up)| words(&v[key]).map(move |i| (i, up))).collect();
        if taken.is_empty() && self.doubt.len() == doubts { return }
        let places: Vec<usize> = (0..self.data.places.len()).filter(|&i| taken.contains(&self.data.places[i].id)).collect();
        self.finish_if_taken(&places);
        self.route.seen_taken(now, &places);
        for id in taken { self.recent.insert(id.clone()); self.later.remove(&id); self.when.insert(id.clone(), now); self.got.push(id); }
        self.keep();
        self.marked();
    }

    /// Where the game says that all of an area are collected, they are. Otherwise only how many are missing is known, not which; the page tells
    /// that. A count of other than as many as are known here means other places, so nothing follows from it.
    fn counted(&mut self, now: u64) {
        let Some(v) = facts::read(COUNT).and_then(|f| json::from_str::<Value>(&f.payload).ok()) else { return };
        let d = self.data.clone();
        let (mut new, mut differs) = (vec![], BTreeMap::<usize, Vec<Value>>::new());
        for c in v["counts"].as_array().into_iter().flatten() {
            let kinds: BTreeSet<String> = words(&c["kinds"]).collect();
            let (Some(area), Some(got), Some(all)) = (d.areas.iter().position(|a| Some(a.id.as_str()) == c["area"].as_str()), c["got"].as_u64(), c["all"].as_u64()) else { continue };
            let within = d.under(area);
            let of: Vec<usize> = (0..d.places.len()).filter(|&i| within[d.places[i].area] && kinds.contains(&d.kinds[d.places[i].kind].id)).collect();
            let number = |of: &mut dyn Iterator<Item = &usize>| of.map(|&i| d.places[i].count as u64).sum::<u64>();
            if number(&mut of.iter()) != all || got > all { continue }
            let here = number(&mut of.iter().filter(|&&i| self.marked.got[i]));
            if got == all { new.extend(of.into_iter().filter(|&i| !self.marked.got[i])); }
            else if got != here {
                let names: Vec<&str> = d.kinds.iter().filter(|k| kinds.contains(&k.id)).map(|k| k.name.as_str()).collect();
                let name = match &names[..] { [one] => one.to_string(), _ => d.kinds.iter().find(|k| kinds.contains(&k.id)).map(|k| k.group.clone()).unwrap_or_default() };
                differs.entry(area).or_default().push(json!({ "name": name, "here": here, "game": got }));
            }
        }
        new.sort_unstable();
        new.dedup();
        let same = differs == self.differs;
        self.differs = differs;
        if new.is_empty() { if !same { self.pages(); } return }
        log(&format!("the game says that these are collected: {}", new.len()));
        self.finish_if_taken(&new);
        self.route.seen_taken(now, &new);
        for id in new.into_iter().map(|i| d.places[i].id.clone()) { self.later.remove(&id); self.doubt.remove(&id); self.recent.insert(id.clone()); self.when.insert(id.clone(), now); self.got.push(id); }
        self.keep();
        self.marked();
    }

    /// He has come back to places that are marked, and there are their signs: they were marked by mistake.
    fn put_back(&mut self, now: u64, here: Option<&Spot>) {
        let d = self.data.clone();
        if let Some(here) = here && !self.recent.is_empty() { self.recent.retain(|r| d.places.iter().any(|p| p.id == *r && d.away(here, &p.at) <= AWAY)); }
        if self.signs.is_empty() { return }
        let places: Vec<usize> = (0..d.places.len()).filter(|&i| self.marked.got[i] && self.signs.get(&d.places[i].id).is_some_and(|since| now >= since + STAYS_MS)).collect();
        if places.is_empty() { return }
        for id in places.iter().map(|&i| &d.places[i].id) { log(&format!("not collected after all: {id}")); self.signs.remove(id); self.got.retain(|g| g != id); self.returned.insert(id.clone()); }
        self.keep();
        self.marked();
        self.route.put_back(now, &places.into_iter().filter(|&i| self.marked.left(i)).collect::<Vec<_>>());
    }

    fn load(&mut self) {
        let Some(fact) = facts::read(PLACES) else { return self.know(String::new(), Data::default()) };
        if fact.payload == self.payload && !self.data.places.is_empty() { return; }
        let read = || -> Result<Data, String> {
            let v: Value = json::from_str(&fact.payload).map_err(|e| e.to_string())?;
            let file = v["file"].as_str().ok_or("no `file`")?;
            let b = store::file(file).map_err(|e| format!("{file}: {e}"))?;
            Data::read(&b).map_err(|e| format!("{file}: {e}"))
        };
        match read() { Ok(d) => self.know(fact.payload.clone(), d), Err(e) => { log(&e); self.know(String::new(), Data::default()) } }
    }
    fn know(&mut self, payload: String, d: Data) {
        self.mark(vec![]);
        (self.payload, self.data) = (payload, Rc::new(d));
        if self.data.renew(&mut self.got) { log("the record names its places anew"); self.keep(); }
        self.route = Route::new(self.data.clone());
        self.route.always_lock(self.always);
        self.marked();
    }

    fn ground(&mut self) {
        let new = facts::read(KNOWN).and_then(|f| json::from_str(&f.payload).ok()).and_then(|v| Ground::read(&v, &self.data));
        if new == self.ground { return }
        if let Some(old) = &self.ground && new.as_ref().is_none_or(|n| n.chart != old.chart) { overlay::veil("unknown", &old.chart, Point { x: 0.0, y: 0.0 }, 1.0, 1, &[]); }
        (self.ground, self.veiled) = (new, None);
        self.map_page();
    }
    /// It is drawn anew only while the map is open: every few steps some more is known.
    fn cover(&mut self) {
        let on = self.veil && !self.hidden;
        let Some(g) = self.ground.as_ref().filter(|_| self.on_map && self.veiled != Some(on)) else { return };
        overlay::veil("unknown", &g.chart, Point { x: g.x, y: g.y }, g.cell, g.wide as u32, &if on { g.veil() } else { vec![] });
        self.veiled = Some(on);
    }

    fn on(&self, kind: usize) -> bool { let k = &self.data.kinds[kind]; *self.kinds.get(&k.id).unwrap_or(&!(k.again || k.aside)) }
    /// What the ids say, for each place; and the pages, which count them.
    fn marked(&mut self) {
        let d = self.data.clone();
        let got: BTreeSet<&str> = self.got.iter().map(String::as_str).collect();
        self.marked.got = d.places.iter().map(|p| got.contains(p.id.as_str())).collect();
        let (kinds, areas) = self.chosen();
        self.marked.off = d.places.iter().map(|p| !kinds[p.kind] || !areas[p.area]).collect();
        self.marked.later = d.places.iter().map(|p| self.later.contains(&p.id)).collect();
        // Nothing else is left: now those that were put off.
        let left: Vec<usize> = (0..d.places.len()).filter(|&i| self.marked.left(i)).collect();
        if !left.is_empty() && left.iter().all(|&i| self.marked.later[i]) {
            for i in left { self.later.remove(&d.places[i].id); self.marked.later[i] = false; }
            self.keep();
        }
        self.pages();
    }
    fn keep(&mut self) {
        let last: BTreeSet<&String> = self.got.iter().rev().take(RECENT).collect();
        self.when.retain(|id, _| last.contains(id));
        save("got", json!(self.got)); save("when", json!(self.when)); save("later", json!(self.later)); save("doubt", json!(self.doubt)); save("returned", json!(self.returned));
    }

    fn choose(&mut self, what: &str, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let (Some(id), Some(on)) = (v["id"].as_str(), v["on"].as_bool()) else { return log(&format!("page {what}: {value}")) };
        let (key, all) = if what == "area" { ("areas", &mut self.areas) } else { ("kinds", &mut self.kinds) };
        all.insert(id.to_string(), on);
        save(key, json!(all));
        self.stale = true;
    }
    fn count(&mut self) { if std::mem::take(&mut self.stale) { self.marked(); self.route.chosen(); } }

    fn finish_visit(&mut self, how: &str) { let Some((i, _)) = self.visit.take() else { return }; capture::visit(&self.data.places[i].id, how); }
    fn finish_if_taken(&mut self, places: &[usize]) { if self.visit.as_ref().is_some_and(|v| places.contains(&v.0)) { self.finish_visit("taken"); } }

    fn trail(&mut self) {
        let target = self.route.target();
        if target != self.visit.as_ref().map(|v| v.0) {
            if self.visit.is_some() { self.finish_visit("missed"); }
            self.visit = target.map(|i| (i, false));
        }
        if let Some((i, near)) = &mut self.visit && !*near && self.route.near() {
            capture::visit(&self.data.places[*i].id, "near");
            *near = true;
        }
    }

    fn key(&mut self, now: u64, key: &str) {
        let d = self.data.clone();
        let id = |i: usize| d.places[i].id.clone();
        match key {
            "collect" => { let target = self.route.target(); let places = self.route.collect(now, &self.marked); if target.is_some_and(|i| places.contains(&i)) { self.finish_visit("taken"); } for i in places { log(&format!("collected {}", id(i))); self.recent.insert(id(i)); self.got.push(id(i)); self.when.insert(id(i), now); self.later.remove(&id(i)); self.doubt.remove(&id(i)); } },
            "later" => if let Some(i) = self.route.put_off() { self.finish_visit("missed"); log(&format!("later {}", id(i))); self.later.insert(id(i)); },
            "undo" => match self.route.undo(now) {
                Some(Undone::Collected { places, later }) => { log(&format!("not collected {}", places.iter().map(|&i| id(i)).collect::<Vec<_>>().join(", "))); self.got.retain(|g| !places.iter().any(|&i| d.places[i].id == *g)); self.doubt.extend(places.into_iter().map(id)); self.later.extend(later.into_iter().map(id)); }
                Some(Undone::PutOff(i)) => { self.later.remove(&id(i)); }
                None => return,
            },
            "photo" => return self.route.turn_photo(now, self.mode),
            "lock" => { self.route.turn_lock(); return log(if self.route.locked { "locked" } else { "unlocked" }) }
            _ => return,
        }
        self.keep();
        self.marked();
    }

    /// Which kinds and which areas are on.
    fn chosen(&self) -> (Vec<bool>, Vec<bool>) { ((0..self.data.kinds.len()).map(|k| self.on(k)).collect(), self.data.areas.iter().map(|a| self.areas.get(&a.id) != Some(&false)).collect()) }

    fn pages(&self) {
        let (d, m) = (&self.data, &self.marked);
        let (on, within) = self.chosen();
        // What grows again is never complete, so it does not count.
        let counts: Vec<bool> = d.kinds.iter().zip(&on).map(|(k, on)| !k.again && (!k.aside || *on)).collect();
        // Of each area those that are collected, all, and what is left of the kinds that are on; of each kind what is left in the areas that are on.
        let (mut of_areas, mut of_kinds) = (vec![[0; 3]; d.areas.len()], vec![0; d.kinds.len()]);
        // A map also names areas in which there is nothing.
        let mut has = vec![false; d.areas.len()];
        for (p, got) in d.places.iter().zip(&m.got) {
            has[p.area] = true;
            if counts[p.kind] { of_areas[p.area][0] += *got as u32 * p.count; of_areas[p.area][1] += p.count; }
            if !got { of_areas[p.area][2] += on[p.kind] as u32 * p.count; of_kinds[p.kind] += within[p.area] as u32 * p.count; }
        }
        let holds: BTreeSet<&str> = d.areas.iter().zip(&has).filter(|a| *a.1).flat_map(|(a, _)| [a.id.as_str(), a.within.as_str()]).collect();
        let areas: Vec<Value> = d.areas.iter().enumerate().filter(|(_, z)| holds.contains(z.id.as_str())).map(|(a, z)| { let [got, all, left] = of_areas[a]; { let mut v = json!({ "id": z.id, "name": z.name, "in": z.within, "on": within[a], "got": got, "all": all, "left": left }); if let Some(x) = self.differs.get(&a) { v["differs"] = json!(x); } v } }).collect();
        let mut groups: Vec<(&str, Vec<Value>)> = vec![];
        for (k, kind) in d.kinds.iter().enumerate() {
            let v = json!({ "id": kind.id, "name": kind.name, "image": kind.image, "left": of_kinds[k], "on": on[k] });
            match groups.iter_mut().find(|g| g.0 == kind.group) { Some(g) => g.1.push(v), None => groups.push((&kind.group, vec![v])) }
        }
        let groups: Vec<Value> = groups.into_iter().map(|(name, kinds)| json!({ "name": name, "kinds": kinds })).collect();
        let of: BTreeMap<&str, usize> = d.places.iter().enumerate().filter(|p| m.got[p.0]).map(|(i, p)| (p.id.as_str(), i)).collect();
        let recent: Vec<Value> = self.got.iter().rev().filter_map(|g| Some((g, *of.get(g.as_str())?))).take(RECENT).map(|(id, i)| {
            let p = &d.places[i];
            json!({ "id": id, "name": &*p.name, "area": d.areas[p.area].name, "image": d.kinds[p.kind].image, "at": self.when.get(id).copied().unwrap_or(0) })
        }).collect();
        let mut choice = json!({ "number": of_areas.iter().fold([0, 0], |n, a| [n[0] + a[0], n[1] + a[1]]), "areas": areas, "groups": groups, "recent": recent });
        if !self.got.is_empty() && !d.places.is_empty() { save(PROGRESS, d.file(&self.got)); choice["export"] = PROGRESS.into(); }
        let home = json!({ "number": (0..d.places.len()).filter(|&i| m.left(i)).map(|i| d.places[i].count).sum::<u32>(), "note": "未收集" });
        show("choice@1", &choice);
        show("home@1", &home);
        self.map_page();
    }

    fn pose(&self) -> Option<(Spot, f64)> {
        let v: Value = json::from_str(&facts::read(POSITION)?.payload).map_err(|e| log(&format!("{POSITION}: {e}"))).ok()?;
        let or = Few::of(words(&v["or"]).filter_map(|c| self.data.chart(&c)));
        Some((Spot { x: v["x"].as_f64()?, y: v["y"].as_f64()?, z: v["z"].as_f64(), chart: self.data.chart(v["chart"].as_str()?)?, or }, v["turn"].as_f64()?))
    }

    fn go(&mut self, now: u64, at_once: bool) {
        let pose = self.pose();
        if pose.is_some() { self.seen = now; }
        self.put_back(now, pose.as_ref().map(|p| &p.0));
        self.route.tick(now, pose, &self.marked);
        self.trail();
        let mut again = self.route.next_change(now);
        let mut wake = |at: u64| again = Some(again.map_or(at, |a| a.min(at)));
        if let Some(since) = self.signs.values().min().filter(|s| *s + STAYS_MS > now) { wake(since + STAYS_MS); }

        // Without a position there is nothing to lead to; a moment without one is no matter.
        let lost = pose.is_none() && now >= self.seen + LOST_MS;
        if pose.is_none() && !lost && self.walking { wake(self.seen + LOST_MS); }
        let view = if self.hidden { None } else { self.route.view(now, self.mode, &self.marked) };
        if let Some(t) = view.as_ref().and_then(|v| v.told.as_ref()) && !self.said.contains_key(t) {
            // Not here yet: a `file` event tells when it is.
            let says = store::file(t).ok().and_then(|b| word(&b, &self.data.told)).unwrap_or_default();
            self.said.insert(t.clone(), says);
        }
        let bar = if self.hidden || self.on_map || !self.walking || self.data.places.is_empty() { None } else {
            match &view {
                Some(v) => { self.done = None; Some(self.lead(v, lost)) }
                None if self.route.here.is_none() => lost.then(|| Bar { rest: vec!["正在定位".into()], ..Bar::default() }),
                None => {
                    let until = *self.done.get_or_insert(now) + DONE_MS;
                    if now < until { wake(until); }
                    (now < until).then(|| Bar { rest: vec![self.nothing()], ..Bar::default() })
                }
            }
        };
        if let Some(at) = self.show(bar, view.as_ref(), now, at_once) { wake(at); }

        let photo = view.as_ref().and_then(|v| v.photo.clone()).filter(|_| self.walking && !self.on_map);
        if photo != self.photo {
            match &photo {
                Some(f) => { let p = Panel::new("photo", if touch() { PHOTO_ON_PHONE } else { PHOTO }, true); p.image(f, "photo"); p.show(); }
                None => overlay::hide("photo"),
            }
            self.photo = photo;
        }
        let new: Vec<String> = self.route.files(PHOTOS).into_iter().filter(|p| self.prepared.insert(p.clone())).collect();
        if !new.is_empty() { store::prepare(&new); }

        let marks = if self.hidden { vec![] } else { self.route.marks(if self.on_map { usize::MAX } else { STOPS }) };
        let sight = if self.hidden || !self.on_map { None } else { self.in_sight(&marks) }.unwrap_or_default();
        if sight != self.sight && let Some(c) = self.data.charts.get(sight.0) {
            overlay::marks("sight", &c.id, false, &self.drawn(&sight.1));
            self.sight = sight;
        }
        self.mark(marks);
        self.cover();
        match again { Some(at) => timer::after("draw", (at.saturating_sub(now) as u32).max(1)), None => timer::cancel("draw") }
    }

    fn nothing(&self) -> String {
        let m = &self.marked;
        let some = |f: &dyn Fn(usize) -> bool| (0..m.got.len()).any(f);
        if some(&|i| m.left(i)) || !some(&|i| !m.off[i]) { "没有选要收集的".into() } else { "选中的都收集完了".into() }
    }

    fn lead(&self, v: &View, lost: bool) -> Bar {
        let d = &self.data;
        let p = &d.places[v.target];
        let c = &d.charts[p.at.chart];
        let here = self.route.here.unwrap_or_default();
        let mut line = vec![];
        match (&v.notice, v.gate) {
            (Some(n), _) => line.push(n.clone()),
            _ if lost => line.push("正在定位".into()),
            _ if v.apart => {
                let a = &d.areas[p.area];
                let within = d.areas.iter().find(|o| o.id == a.within);
                line.push(format!("先去{}", within.map(|w| w.name.as_str()).into_iter().chain([a.name.as_str()]).collect::<Vec<_>>().join(" · ")));
            }
            (_, Some(_)) => match d.charts[here.chart].area {
                Some(a) => line.push(format!("先离开{}", d.areas[a].name)),
                None => line.push(format!("先到入口 · {} {}", c.area.map_or("", |a| &d.areas[a].name), c.floor)),
            },
            _ if v.floors != 0 => line.push(format!("往{}，到 {}", if v.floors > 0 { "下" } else { "上" }, c.floor)),
            _ => {
                if v.arrived && p.within > 0.0 { line.push("就在附近".into()); }
                if !v.fled && d.area_at(&here) != Some(p.area) { line.push(d.areas[p.area].name.clone()); }
                line.extend([&c.floor, &p.words].into_iter().filter(|t| !v.fled && !t.is_empty()).cloned());
                if let Some(h) = v.above.filter(|_| !v.fled) { line.push(format!("{} {} 米", if h > 0 { "上方" } else { "下方" }, h.abs())); }
                else if let Some(up) = self.high.get(&p.id) { line.push(if *up { "在上方" } else { "在下方" }.into()); }
                else if let Some(h) = v.climb.filter(|_| !v.fled) { line.push(format!("比上一处{} {} 米", if h > 0 { "高" } else { "低" }, h.abs())); }
            }
        }
        let mut rest = vec![d.kinds[p.kind].image.clone(), p.name.to_string(), p.code.join(" / "), line.join(" · "), format!("剩 {}", v.left)];
        rest.push(if v.arrived { "here".into() } else { String::new() });
        rest.push(if v.locked { LOCK.into() } else { String::new() });
        rest.extend(v.tips.iter().cloned());
        rest.extend(v.told.as_ref().and_then(|t| self.said.get(t)).filter(|t| !t.is_empty()).cloned());
        // Of an entrance the spot is known.
        let about = v.gate.is_none() && p.within > 0.0;
        Bar { turn: (!lost && !v.apart && !v.fled && !(about && v.arrived)).then_some(v.turn), metres: if v.arrived || lost || v.apart { String::new() } else { format!("{}{:.0} 米", if d.rough || about { "约 " } else { "" }, v.metres) }, rest }
    }

    /// Draws the bar if it differs enough; else tells when to look again.
    fn show(&mut self, bar: Option<Bar>, view: Option<&View>, now: u64, at_once: bool) -> Option<u64> {
        let Some(new) = bar else { if self.bar.take().is_some() { overlay::hide("guide"); } return None };
        if let Some((old, at)) = &self.bar && old.rest == new.rest && old.turn.is_some() == new.turn.is_some() {
            let off = old.turn.zip(new.turn).map_or(0.0, |(a, b)| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs());
            if off < ARROW[0] && old.metres == new.metres { return None; }
            if !at_once && off < ARROW[1] && now < at + TEXT_MS { return Some(at + TEXT_MS); }
        }
        let p = Panel::new("guide", BAR, true);
        match view {
            None => p.text(&new.rest[0], "title"),
            Some(_) if new.rest.len() == 1 => p.text(&new.rest[0], "title"),
            Some(v) => {
                let [image, name, code, line, left, _, lock, tips @ ..] = &new.rest[..] else { return None };
                p.row("apart");
                p.row("plain");
                if let Some(t) = new.turn { p.arrow(t.round() as f32, "arrow"); }
                p.column("plain");
                p.row("plain");
                if !image.is_empty() { p.image(image, "icon"); }
                p.text(name, "title");
                if !lock.is_empty() { p.image(lock, "icon"); }
                if !code.is_empty() { p.text(code, "number"); }
                p.end();
                p.text(&[line.as_str(), left].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "), "note");
                p.end();
                p.end();
                if v.arrived { p.key("collect"); } else if !new.metres.is_empty() { p.text(&new.metres, "number"); }
                p.end();
                for t in tips { p.text(t, "text"); }
            }
        }
        p.show();
        self.bar = Some((new, now));
        None
    }

    /// Sends the charts that differ from what was sent before; an empty list takes marks away.
    fn drawn(&self, all: &[Mark]) -> Vec<overlay::Mark> {
        let d = &self.data;
        all.iter().map(|m| {
            let (image, look) = match m.what { What::Next(i) => (d.kinds[d.places[i].kind].image.clone(), "next"), What::Stop(i) => (d.kinds[d.places[i].kind].image.clone(), "stop"), What::Way => (String::new(), "way") };
            overlay::Mark { at: Point { x: m.x, y: m.y }, image, look: look.into() }
        }).collect()
    }
    /// All that is left on the part of the map he looks at, besides the route.
    fn in_sight(&self, route: &[Vec<Mark>]) -> Option<(usize, Vec<Mark>)> {
        let d = &self.data;
        let v: Value = json::from_str(&facts::read(MAP)?.payload).map_err(|e| log(&format!("{MAP}: {e}"))).ok()?;
        let n = |key: &str| v[key].as_f64();
        let (chart, x, y, wide, high) = (d.chart(v["chart"].as_str()?)?, n("x")?, n("y")?, n("wide")?, n("high")?);
        // In steps, so that a little zoom does not choose others.
        let cell = 2f64.powf((2.0 * (wide / ACROSS).log2()).round() / 2.0);
        let of = |x: f64, y: f64| ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let mut taken: BTreeSet<(i64, i64)> = route.get(chart).into_iter().flatten().map(|m| of(m.x, m.y)).collect();
        let all = d.places.iter().enumerate().filter(|(i, p)| self.marked.left(*i) && !p.opened_by.is_some_and(|o| self.marked.left(o)));
        let seen = all.filter(|(_, p)| (p.at.x - x).abs() <= wide / 2.0 && (p.at.y - y).abs() <= high / 2.0 && p.at.is_on(chart));
        Some((chart, seen.filter(|(_, p)| taken.insert(of(p.at.x, p.at.y))).map(|(i, p)| Mark { x: p.at.x, y: p.at.y, what: What::Stop(i) }).collect()))
    }
    fn mark(&mut self, all: Vec<Vec<Mark>>) {
        let d = &self.data;
        for c in 0..d.charts.len().max(self.marks.keys().next_back().map_or(0, |c| c + 1)) {
            let new = all.get(c).cloned().unwrap_or_default();
            if *self.marks.get(&c).unwrap_or(&vec![]) == new { continue; }
            let Some(chart) = d.charts.get(c) else { continue };
            overlay::marks(&format!("route-{}", chart.id), &chart.id, true, &self.drawn(&new));
            if new.is_empty() { self.marks.remove(&c); } else { self.marks.insert(c, new); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_word_from_a_file_fits_beside_the_game() {
        let of = |t: &str| word(json!({ "data": { "post": { "text": t } } }).to_string().as_bytes(), "/data/post/text");
        assert_eq!(of(" 跳上房顶\r\n\n往左 "), Some("跳上房顶，往左".into()));
        let long = format!("{}。{}，{}", "一".repeat(50), "二".repeat(30), "三".repeat(40));
        assert_eq!(of(&long), Some("一".repeat(50)));
        assert_eq!(of(&"四".repeat(100)).unwrap().chars().count(), LONGEST + 1);
        assert_eq!(word(b"{}", "/data/post/text"), None);
        assert_eq!(word(b"<html>", ""), None);
    }
}
