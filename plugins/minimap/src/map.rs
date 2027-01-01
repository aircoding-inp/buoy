//! A map cut into tiles, and what there is to collect on it.
use buoy::json::{Map, Value, json};
use buoy::Point;
use std::collections::{BTreeMap, BTreeSet};

/// `at`: where its top left lies on the map, in pixels of this size of the map, and `wide` and `high` are in those too; `per`: its own pixels
/// for one of those; `light`: how bright it is laid, 1 as it is.
#[derive(Clone)]
pub struct Tile { pub name: String, pub address: String, pub at: (i32, i32), pub wide: u32, pub high: u32, pub per: f64, pub light: f64 }
/// So wide a tile is that is the picture of a whole chart, and nobody knows how large before it is there.
pub const WHOLE: u32 = 1 << 13;
/// One size of a map. `x`, `y`: its top left in metres; `per`: metres in a pixel.
#[derive(Clone, Default)]
pub struct Grid { pub size: (u32, u32), pub x: f64, pub y: f64, pub per: f64, pub tiles: Vec<Tile>, /// How bright what is not drawn is, if the minimap shows that so.
    pub ground: Option<u8>, /// From how dark to how bright it is compared, if not all of it.
    pub levels: Option<(u8, u8)>, /// How bright the minimap shows what is that bright in the pictures, if they are drawn otherwise: as `curve` in overlay.wit.
    pub curve: &'static [(u8, u8)] }
/// `name`: what the player calls it, if it is not its area.
/// `area`: the area whose floors, from the top, are all the charts that have it; empty where charts do not lie above each other.
/// `world`: charts of the same one share x and y; left empty it is the area, or else the chart alone.
/// `mid`: between the two, all of it fetched at once, for a minimap that in towns or caves shows too little to be found on the small one.
/// They stand in the order in which they are given: the ground of a world before its floors, and those that lie above each other from the top.
/// One whose `small` has no tiles is only for the eye: nobody is looked for on it, as while it is not known how the minimap shows it. Without any
/// tiles it is a floor of which there is no picture; places can lie on it all the same.
#[derive(Default)]
pub struct Chart { /// The finest grid shows the ground as from the air, so that a part of it stands in for a photo.
    pub aerial: bool, /// A floor or hall whose picture lies upon that of another chart of its world: he is found there first, and this is compared where he is.
    pub inside: bool, /// Its picture is one that nobody has seen when the plugin was made: it may never come, and he is found on the others without it.
    pub late: bool, /// What x and y once meant here: from there to now, as `was` in names.md says of the grid before this one.
    pub was: Option<[f64; 4]>, /// Players and places know it as this chart, for nobody can say how one gets from floor to floor. With a `floor` or a `stack` the page
    /// shows it as one that lies there, with the places that say they are on it. Those that lie above each other have the same `stack` and `name`,
    /// and `floor` is only what tells them apart.
    pub known: String, pub stack: String, /// It lies above the ground and not below it.
    pub above: bool, /// Where he can be on this floor, in metres: left, top, right and bottom. Around it its picture shows the ground, as the ground's own does.
    pub within: Option<[f64; 4]>, pub id: String, pub name: String, pub floor: String, pub area: String, pub world: String, pub small: Grid, pub mid: Option<Grid>, pub large: Option<Grid>, /// Finer than anything is compared with: only for the eye.
    pub fine: Option<Grid>,
    /// How bright the opened map shows what is that bright in the pictures, if it draws them otherwise: as `curve` in overlay.wit.
    pub drawn: &'static [(u8, u8)] }

#[derive(Default)]
pub struct Made { pub charts: Vec<Chart>, pub places: String, /// Names of pictures, and their addresses.
    pub icons: Vec<(String, String)>, pub photos: Vec<(String, String)>, /// Files with a word on a place each: name, address and what is sent along.
    pub told: Vec<(String, String)>, /// What `Places.more` says.
    pub more: Vec<(String, String)>, /// What `Places::left` and `Places.lost` were told, a line for the log each.
    pub left: Vec<String> }

impl Chart {
    fn grids(&self) -> impl Iterator<Item = &Grid> { [Some(&self.small), self.mid.as_ref(), self.large.as_ref(), self.fine.as_ref()].into_iter().flatten().filter(|g| !g.tiles.is_empty()) }
    /// The page lays the ground below such a one by itself.
    fn draws(&self, t: &Tile) -> bool { self.known.is_empty() || t.light == 1.0 }
    fn pictured(&self) -> bool { self.grids().any(|g| g.tiles.iter().any(|t| self.draws(t))) }
    /// Whether he is looked for on it.
    pub fn compared(&self) -> bool { !self.small.tiles.is_empty() }
    /// Whether `places@1` names it.
    pub fn told(&self) -> bool { self.known.is_empty() || !self.floor.is_empty() || !self.stack.is_empty() }
    /// What it looks like, from coarse to fine, as names.md says of a chart's `picture`; nothing if there is none.
    pub fn picture(&self) -> Option<String> {
        if !self.pictured() { return None }
        let round = |v: f64| (v * 100.0).round() / 100.0;
        // What is compared on two sizes may have the same for both.
        let mut had = 0.0;
        // One picture of all is as large as its file, which may have more pixels than are compared.
        let per = |g: &Grid| match &g.tiles[..] { [t] if t.wide >= WHOLE => g.per / t.per, _ => g.per };
        let levels: Vec<Value> = self.grids().filter(|g| std::mem::replace(&mut had, per(g)) != per(g)).map(|g| {
            let tiles: Vec<Value> = g.tiles.iter().filter(|t| self.draws(t)).map(|t| { let (x, y) = g.metres(Point { x: t.at.0 as f64, y: t.at.1 as f64 }); let long = |v: u32| round(v as f64 * g.per); if t.wide < WHOLE { json!([t.name, round(x), round(y), long(t.wide), long(t.high)]) } else { json!([t.name, round(x), round(y)]) } }).collect();
            json!({ "per": per(g), "tiles": tiles })
        }).collect();
        let mut all = json!({ "levels": levels });
        // Its first tiles may begin before the map does, and its last ones go on after it has ended.
        if let Some(s) = self.grids().next() && s.tiles.iter().any(|t| t.wide < WHOLE && (t.at.0 < 0 || t.at.1 < 0 || t.at.0 + t.wide as i32 > s.size.0 as i32 || t.at.1 + t.wide as i32 > s.size.1 as i32)) { all["within"] = json!([round(s.x), round(s.y), round(s.size.0 as f64 * s.per), round(s.size.1 as f64 * s.per)]); }
        Some(all.to_string())
    }
    /// As it stands in `places@1`. `n`: the how manieth it is, by which the file with its picture is called.
    fn said(&self, n: usize) -> Value {
        let mut v = json!({ "id": self.id, "floor": self.floor, "world": self.world() });
        if self.pictured() { v["picture"] = format!("chart-{n}.json").into(); }
        for (key, on) in [("aerial", self.aerial), ("above", self.above)] { if on { v[key] = true.into(); } }
        if let Some(was) = self.was { (v["grid"], v["was"]) = (2.into(), json!({ "1": was })); }
        if let Some([l, t, r, b]) = self.within { v["within"] = json!([tenth(l), tenth(t), tenth(r - l), tenth(b - t)]); }
        for (key, t) in [("name", &self.name), ("area", &self.area), ("under", &self.known), ("stack", &self.stack)] { if !t.is_empty() { v[key] = t.as_str().into(); } }
        v
    }
    pub fn has(&self, x: f64, y: f64) -> bool { self.within.is_none_or(|[left, top, right, bottom]| (left..right).contains(&x) && (top..bottom).contains(&y)) }
    pub fn known(&self) -> &str { if self.known.is_empty() { &self.id } else { &self.known } }
    pub fn world(&self) -> &str { [&self.world, &self.area, &self.id].into_iter().find(|w| !w.is_empty()).map_or("", |w| w) }
}

impl Grid {
    /// From these tiles: `wide` pixels each, `at` counted in tiles, made half as large and so on by `shrink`.
    /// (`x`, `y`): where the tile at (0, 0) begins, in metres.
    pub fn of(tiles: &[(i32, i32, String, String)], wide: u32, per: f64, x: f64, y: f64, own: f64) -> Option<Grid> {
        let least = (tiles.iter().map(|t| t.0).min()?, tiles.iter().map(|t| t.1).min()?);
        let most = (tiles.iter().map(|t| t.0).max()?, tiles.iter().map(|t| t.1).max()?);
        let step = wide as i32;
        Some(Grid {
            size: ((most.0 - least.0 + 1) as u32 * wide, (most.1 - least.1 + 1) as u32 * wide), per,
            x: x + (least.0 * step) as f64 * per, y: y + (least.1 * step) as f64 * per,
            tiles: tiles.iter().map(|(i, j, name, address)| Tile { name: name.clone(), address: address.clone(), at: ((i - least.0) * step, (j - least.1) * step), wide, high: wide, per: own, light: 1.0 }).collect(), ground: None, curve: &[], levels: None,
        })
    }
    pub fn pixel(&self, x: f64, y: f64) -> Point { Point { x: (x - self.x) / self.per, y: (y - self.y) / self.per } }
    pub fn metres(&self, p: Point) -> (f64, f64) { (self.x + p.x * self.per, self.y + p.y * self.per) }
    pub fn within(&self, from: (u32, u32), size: (u32, u32)) -> impl Iterator<Item = &Tile> {
        let meets = |at: i32, wide: u32, from: u32, size: u32| at < (from + size) as i32 && at + wide as i32 > from as i32;
        self.tiles.iter().filter(move |t| meets(t.at.0, t.wide, from.0, size.0) && meets(t.at.1, t.high, from.1, size.1))
    }
    /// How much of a circle around this point lies on its tiles, in metres; what of a tile is beyond its size is cut away. If it says how bright the rest is, that is part of it.
    pub fn covers(&self, x: f64, y: f64, radius: f64) -> f64 {
        if self.ground.is_some() { return 1.0 }
        let on = |x: f64, y: f64| { let p = self.pixel(x, y); p.x >= 0.0 && p.y >= 0.0 && p.x < self.size.0 as f64 && p.y < self.size.1 as f64 && self.within((p.x as u32, p.y as u32), (1, 1)).next().is_some() };
        let spots = (0..64).map(|i| { let (far, turn) = (((i as f64 + 0.5) / 64.0).sqrt() * radius, i as f64 * 2.399_963); (x + far * turn.cos(), y + far * turn.sin()) });
        spots.filter(|s| on(s.0, s.1)).count() as f64 / 64.0
    }
    /// In parts of at most this size, each no larger than what is drawn there; the rest too, if it says how bright that is.
    pub fn parts(&self, most: u32, lap: u32) -> Vec<((u32, u32), (u32, u32))> {
        let steps = |all: u32| (0..).map(move |i| i * (most - lap)).take_while(move |from| *from == 0 || from + lap < all);
        steps(self.size.1).flat_map(|y| steps(self.size.0).map(move |x| (x, y))).filter_map(|(x, y)| {
            let ends = |at: i32, wide: u32, from: u32, all: u32| (at.max(from as i32) as u32, (at + wide as i32).min((from + most).min(all) as i32) as u32);
            let (mut a, mut b) = ((u32::MAX, u32::MAX), (0, 0));
            for t in self.within((x, y), (most, most)) {
                let (h, v) = (ends(t.at.0, t.wide, x, self.size.0), ends(t.at.1, t.high, y, self.size.1));
                (a, b) = ((a.0.min(h.0), a.1.min(v.0)), (b.0.max(h.1), b.1.max(v.1)));
            }
            if b.0 <= a.0 || b.1 <= a.1 { return None }
            if self.ground.is_some() { return Some(((x, y), (most.min(self.size.0 - x), most.min(self.size.1 - y)))) }
            Some((a, (b.0 - a.0, b.1 - a.1)))
        }).collect()
    }
    /// A sheet of this part, as overlay.wit says.
    pub fn plan(&self, from: (u32, u32), size: (u32, u32)) -> String { self.sheet((from.0 as f64, from.1 as f64), size, self.within(from, size), 1.0, self.ground, self.levels, self.curve) }
    /// This part of another grid of the same map, laid from the tiles of this one, with so many metres in a pixel.
    pub fn plan_of(&self, other: &Grid, from: (u32, u32), size: (u32, u32), per: f64) -> String {
        let (x, y) = other.metres(Point { x: from.0 as f64, y: from.1 as f64 });
        let at = self.pixel(x, y);
        let in_pixels = |of: f64| move |v: u32| (v as f64 * other.per / of).ceil() as u32;
        let (first, own, new) = (|v: f64| v.max(0.0) as u32, in_pixels(self.per), in_pixels(per));
        let tiles = self.within((first(at.x), first(at.y)), (own(size.0) + 1, own(size.1) + 1));
        self.sheet((at.x, at.y), (new(size.0), new(size.1)), tiles, per / self.per, self.ground, self.levels, self.curve)
    }
    /// All of it and so much around it, with `by` of its pixels for one of the sheet's. With another ground it is compared as it is drawn; `gaps`: what is not
    /// drawn is left out instead.
    pub fn coarse(&self, by: u32, around: u32, ground: Option<u8>, gaps: bool, drawn: &[(u8, u8)]) -> String {
        let size = (self.size.0 + 2 * around, self.size.1 + 2 * around);
        self.sheet((-(around as f64), -(around as f64)), (size.0.div_ceil(by), size.1.div_ceil(by)), self.within((0, 0), self.size), by as f64, ground.or(self.ground.filter(|_| !gaps)), self.levels.filter(|_| ground.is_none()), if ground.is_none() { self.curve } else { drawn })
    }
    fn sheet<'a>(&self, from: (f64, f64), size: (u32, u32), tiles: impl Iterator<Item = &'a Tile>, by: f64, ground: Option<u8>, levels: Option<(u8, u8)>, drawn: &[(u8, u8)]) -> String {
        let layers: Vec<Value> = tiles.map(|t| {
            let mut l = json!({ "file": t.name, "x": (from.0 - t.at.0 as f64) * t.per, "y": (from.1 - t.at.1 as f64) * t.per, "per": t.per * by });
            if t.light != 1.0 { l["light"] = t.light.into(); }
            if !drawn.is_empty() { l["curve"] = json!(drawn); }
            l
        }).collect();
        let mut plan = json!({ "size": [size.0, size.1], "gaps": true, "layers": layers });
        if let Some(g) = ground { plan["ground"] = g.into(); }
        if let Some((from, to)) = levels { plan["levels"] = json!([from, to]); }
        plan.to_string()
    }
}

/// What there is to collect, as it is put together into `places@1`. Only kinds and areas that are used come into it.
#[derive(Default)]
pub struct Places { lamps: Vec<Value>, links: Vec<Value>, names: Vec<Value>, photos: Vec<(String, String)>, kinds: Vec<Map<String, Value>>, areas: Vec<(String, String, String)>, /// By area: its former ids.
    was: BTreeMap<String, Vec<String>>, /// By area: the chart on which its edge lies, and the edge.
    shapes: BTreeMap<String, (String, Vec<[f64; 2]>)>, /// By kind and reason.
    left: BTreeMap<(String, String), usize>, /// How many metres a length is was only guessed.
    pub rough: bool, /// The part of each photo that is shown, `0,0,1,0.95` in shares of it, if not all: players' names stand at the edge of some.
    pub shown: &'static str, /// Ids by which the source once called a place, and those it has now.
    pub same: BTreeMap<String, String>, /// Where a word on a place is, for those that have `told`.
    pub tells: Tells, /// Files that what was read so far asks for, such as those of a region the plugin does not know yet: names and addresses, also of those
    /// that are there already; without an address if a list in the plugin's folder has it. All is read anew once they have come.
    pub more: Vec<(String, String)>, /// What had to be left out and why, for the log: else nobody could tell why a region is missing.
    pub lost: Vec<String>, told: BTreeSet<String>, /// Already written: there can be many thousands.
    places: String, used: (BTreeSet<String>, BTreeSet<String>), icons: BTreeMap<String, String>, ids: BTreeSet<String> }

/// Where a map has a word on each place in a file of its own, which is fetched when he goes there: its address, what is sent along with the place's
/// `told` for `{}`, and where in the answer it stands, as a JSON pointer.
#[derive(Default)]
pub struct Tells { pub address: &'static str, pub body: &'static str, pub at: &'static str }

/// How a place lies to the ground above or below it, where nobody says on which floor it is. `Metres`: below 0 it is lower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lies { Above, Below, Metres(f64) }

/// `name`: if not that of its kind; `lies`: only without a `floor`; `at`: where, in a word or two; `way`: how to get there; `tip`: what is special there; `photo`: the whole address, `photos`: those of further ones.
/// `told`: by what `Places.tells` asks for a word on it; `count`: how many things it is, if more than one; `floor`: the chart that is `known` as `chart`, if it is said to be on that one; `of`: ids that single ones of them once had.
#[derive(Default)]
pub struct Place<'a> { pub id: &'a str, pub kind: &'a str, pub name: &'a str, pub area: &'a str, pub chart: &'a str, pub floor: &'a str, pub x: f64, pub y: f64, pub z: Option<f64>, pub lies: Option<Lies>, pub at: &'a str, pub way: &'a str, pub tip: &'a str, pub told: &'a str, pub photo: &'a str, pub photos: &'a [String], pub count: u32, pub of: &'a [String] }

/// Metres as they are written.
fn tenth(v: f64) -> f64 { (v * 10.0).round() / 10.0 }
/// `entrances` as they were before 0.3.14, out of the lamps with a link into an area or onto a floor of one: said once, they cannot say something else.
fn doors(lamps: &[Value], links: &[Value], areas: &[Value], charts: &[Chart]) -> Vec<Value> {
    let lamps: BTreeMap<&str, &Value> = lamps.iter().filter_map(|l| Some((l["id"].as_str()?, l))).collect();
    let mut had = BTreeSet::new();
    links.iter().filter_map(|l| {
        let (id, to) = (l["from"].as_str()?, l["to"].as_str()?);
        let lamp = lamps.get(id)?;
        let area = |a: &str| areas.iter().any(|o| o["id"] == a);
        let into = if area(to) { to } else { charts.iter().find(|c| c.id == to).map(|c| c.area.as_str()).filter(|a| area(a))? };
        if !had.insert((id, into)) { return None }
        let mut e = json!({ "id": id, "chart": lamp["chart"], "x": lamp["x"], "y": lamp["y"], "to": into });
        for (key, of) in [("way", "words"), ("tip", "tip")] { if !lamp[of].is_null() { e[key] = lamp[of].clone(); } }
        Some(e)
    }).collect()
}

impl Places {
    /// `icon`: the whole address of its picture, or nothing.
    pub fn kind(&mut self, id: &str, name: &str, group: &str, icon: &str, again: bool) {
        if self.kinds.iter().any(|k| k["id"] == id) { return }
        let image = if icon.is_empty() { String::new() } else { format!("icons/{}", icon.rsplit('/').next().unwrap_or(icon)) };
        if !icon.is_empty() { self.icons.insert(image.clone(), icon.to_string()); }
        let mut k = json!({ "id": id, "name": name, "group": group, "image": image });
        if again { k["again"] = true.into(); }
        if let Value::Object(k) = k { self.kinds.push(k); }
    }
    /// This kind stays switched off until the player wants it, and does not count before.
    pub fn aside(&mut self, id: &str) { if let Some(k) = self.kinds.iter_mut().find(|k| k["id"] == id) { k.insert("aside".into(), true.into()); } }
    /// This one is there again so many hours after it was taken.
    pub fn every(&mut self, id: &str, hours: u32) { if let Some(k) = self.kinds.iter_mut().find(|k| k["id"] == id) { k.insert("every".into(), hours.into()); } }
    pub fn area(&mut self, id: &str, name: &str) { self.area_in(id, name, "") }
    pub fn area_in(&mut self, id: &str, name: &str, within: &str) { if !self.areas.iter().any(|a| a.0 == id) { self.areas.push((id.into(), name.into(), within.into())); } }
    /// This area was called so once, or was a part of that one: who has switched that off does not see it either.
    pub fn was(&mut self, area: &str, old: &str) { self.was.entry(area.into()).or_default().push(old.into()); }
    /// The edge of an area: it holds on this chart and on all of its world that have no `area`.
    pub fn shape(&mut self, area: &str, chart: &str, edge: &[[f64; 2]]) { if edge.len() > 2 && edge.iter().flatten().all(|v| v.is_finite()) { self.shapes.insert(area.into(), (chart.into(), edge.iter().map(|p| p.map(tenth)).collect())); } }
    /// What a small piece of ground is called that is no area: a word on the map, and nothing is counted there.
    pub fn text(&mut self, chart: &str, x: f64, y: f64, name: &str) { if x.is_finite() && y.is_finite() && !name.is_empty() { self.names.push(json!({ "chart": chart, "x": tenth(x), "y": tenth(y), "text": name })); } }
    /// A spot to pass on the way, under an id that no place has. `sign`: a word such as `door`, `up` or `down`; `words`: where it is hidden; `tip`: how it opens.
    /// Without a `chart` it lies nowhere: inside of what no map shows.
    pub fn lamp(&mut self, id: &str, chart: &str, x: f64, y: f64, sign: &str, words: &str, tip: &str) {
        if !(x.is_finite() && y.is_finite()) || self.lamps.iter().any(|l| l["id"] == id) { return }
        let mut l = if chart.is_empty() { json!({ "id": id, "sign": sign }) } else { json!({ "id": id, "chart": chart, "x": tenth(x), "y": tenth(y), "sign": sign }) };
        for (key, t) in [("words", words), ("tip", tip)] { if !t.is_empty() { l[key] = t.into(); } }
        self.lamps.push(l);
    }
    /// How one gets from a lamp or a place to another one, into an area, or onto a floor by the id of its chart; back again too, unless it is `one` way.
    /// `how`: as in `route@1`, and nothing if one walks.
    pub fn link(&mut self, from: &str, to: &str, how: &str, one: bool) {
        let mut l = json!({ "from": from, "to": to });
        if !how.is_empty() { l["how"] = how.into(); }
        if one { l["one"] = true.into(); }
        if !self.links.contains(&l) { self.links.push(l); }
    }
    /// A door on this chart, a lamp and its link in one. `to`: as `link` has it. `way` and `tip` as of a place.
    pub fn entrance(&mut self, id: &str, chart: &str, x: f64, y: f64, to: &str, way: &str, tip: &str) {
        self.lamp(id, chart, x, y, "door", way, tip);
        self.link(id, to, "door", false);
    }
    /// So many of this kind the source has and the map does not. All of one kind with the same reason make one line in the log.
    pub fn left(&mut self, kind: &str, number: usize, why: &str) { if number > 0 { *self.left.entry((kind.into(), why.into())).or_default() += number; } }
    /// False if there is one of this id already, or it lies nowhere.
    pub fn place(&mut self, new: Place) -> bool {
        let Place { id, kind, name, area, chart, floor, x, y, z, lies, at, way, tip, told, photo, photos, count, of } = new;
        if !(x.is_finite() && y.is_finite()) || !self.ids.insert(id.into()) { return false }
        // Written at once: as values they would take most of the time in which a plugin may start, for some games have 70000.
        let s = &mut self.places;
        // Grown by a part and not to twice its size: with 70000 of them that would be a quarter of the memory a plugin may have.
        if s.capacity() - s.len() < 1 << 13 { s.reserve_exact((s.len() / 4).max(1 << 16)); }
        s.push_str(if s.is_empty() { "{" } else { ",{" });
        let quoted = |s: &mut String, key: &str, t: &str| { s.push('"'); s.push_str(key); s.push_str("\":"); s.push_str(&buoy::json::to_string(t).unwrap_or_default()); s.push(','); };
        for (key, t) in [("id", id), ("kind", kind), ("area", area), ("chart", chart)] { quoted(s, key, t); }
        for (key, t) in [("floor", floor), ("name", name), ("at", at), ("way", way), ("tip", tip)] { if !t.is_empty() { quoted(s, key, t); } }
        if !of.is_empty() { s.push_str(&format!("\"of\":{},", Value::from(of))); }
        if !told.is_empty() { quoted(s, "told", &format!("told/{told}.json")); self.told.insert(told.into()); }
        let mut file = |photo: &str, n: String| {
            let file = format!("photos/{id}{n}.{}", if photo.ends_with("webp") { "webp" } else { "jpg" });
            self.photos.push((file.clone(), photo.into()));
            if self.shown.is_empty() { file } else { format!("{file}#{}", self.shown) }
        };
        if !photo.is_empty() { quoted(s, "photo", &file(photo, String::new())); }
        if !photos.is_empty() { s.push_str(&format!("\"photos\":{},", Value::from(photos.iter().enumerate().map(|(i, p)| json!({ "file": file(p, format!("-{}", i + 2)) })).collect::<Vec<_>>()))); }
        if count > 1 { s.push_str(&format!("\"count\":{count},")); }
        if let Some(z) = z { s.push_str(&format!("\"z\":{:?},", tenth(z))); }
        match lies.filter(|_| floor.is_empty()) { Some(Lies::Above) => quoted(s, "lies", "above"), Some(Lies::Below) => quoted(s, "lies", "below"), Some(Lies::Metres(m)) if m.is_finite() => s.push_str(&format!("\"lies\":{:?},", tenth(m))), _ => {} }
        s.push_str(&format!("\"x\":{:?},\"y\":{:?}}}", tenth(x), tenth(y)));
        if !self.used.0.contains(kind) { self.used.0.insert(kind.into()); }
        if !self.used.1.contains(area) { self.used.1.insert(area.into()); }
        true
    }
    pub fn made(self, charts: Vec<Chart>) -> Made {
        let kinds: Vec<Value> = self.kinds.into_iter().filter(|k| k["id"].as_str().is_some_and(|i| self.used.0.contains(i))).map(Value::Object).collect();
        // And all areas that these lie in, however many there are one in the other.
        let mut used: BTreeSet<&str> = self.used.1.iter().map(String::as_str).chain(charts.iter().map(|c| c.area.as_str())).collect();
        let mut new: Vec<&str> = used.iter().copied().collect();
        while let Some(i) = new.pop() { if let Some(a) = self.areas.iter().find(|a| a.0 == i) && used.insert(&a.2) { new.push(&a.2); } }
        let areas: Vec<Value> = self.areas.iter().filter(|a| used.contains(a.0.as_str())).map(|(i, n, within)| {
            let mut v = json!({ "id": i, "name": n });
            if !within.is_empty() { v["in"] = within.as_str().into(); }
            if let Some(old) = self.was.get(i) { v["was"] = json!(old); }
            if let Some((chart, edge)) = self.shapes.get(i) { (v["chart"], v["shape"]) = (chart.as_str().into(), json!(edge)); }
            v
        }).collect();
        let entrances = doors(&self.lamps, &self.links, &areas, &charts);
        let icons = self.icons.into_iter().filter(|(n, _)| kinds.iter().any(|k| k["image"] == n.as_str())).collect();
        let list: Vec<Value> = charts.iter().enumerate().filter(|(_, c)| c.told()).map(|(i, c)| c.said(i)).collect();
        let names: Vec<Value> = self.names.into_iter().filter(|n| charts.iter().any(|c| c.told() && n["chart"] == c.id.as_str())).collect();
        let head = format!(r#"{{"rough":{},"charts":{},"kinds":{},"areas":{},"lamps":{},"links":{},"entrances":{},"names":{},"progress":{},"told":{},"places":["#, self.rough, Value::from(list), Value::from(kinds), Value::from(areas), Value::from(self.lamps), Value::from(self.links), Value::from(entrances), Value::from(names), json!({ "same": self.same }), Value::from(self.tells.at));
        // Around what is there, for the same reason.
        let mut places = self.places;
        places.reserve_exact(head.len() + 2);
        places.insert_str(0, &head);
        places.push_str("]}");
        let left = self.lost.into_iter().chain(self.left.iter().map(|((kind, why), n)| format!("not on the map: {kind}, {n}: {why}"))).collect();
        let told = self.told.iter().map(|t| (format!("told/{t}.json"), format!("{}\tpost\t{}", self.tells.address, self.tells.body.replace("{}", t)))).collect();
        Made { places, icons, photos: self.photos, told, more: self.more, left, charts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(m: &Made) -> Value { buoy::json::from_str(&m.places).unwrap() }
    fn one() -> Places {
        let mut all = Places::default();
        all.kind("box", "箱子", "", "", false);
        all.area("a", "甲");
        all
    }
    fn drawn() -> Grid { Grid::of(&[(0, 0, "t".into(), String::new())], 256, 1.0, 0.0, 0.0, 1.0).unwrap() }

    /// A chart that ends within a tile ends there: a black minimap on a boat was once found at such an edge.
    #[test]
    fn beyond_its_size_a_map_covers_nothing() {
        let cut = Grid { size: (100, 200), ..drawn() };
        let half = cut.covers(100.0, 100.0, 40.0);
        assert!((0.4..0.6).contains(&half) && cut.covers(50.0, 100.0, 40.0) == 1.0 && drawn().covers(100.0, 100.0, 40.0) == 1.0, "{half}");
    }

    #[test]
    fn a_floor_without_a_way_in_is_only_for_the_eye() {
        let mut all = one();
        for (id, floor) in [("1", ""), ("2", "g:-1/1")] { all.place(Place { id, kind: "box", area: "a", chart: "g", floor, lies: Some(Lies::Below), ..Place::default() }); }
        let of = |id: &str, known: &str, floor: &str, stack: &str, small: Grid| Chart { id: id.into(), known: known.into(), floor: floor.into(), stack: stack.into(), name: stack.into(), world: "g".into(), within: Some([1.0, 2.0, 5.0, 9.0]), inside: !known.is_empty(), small, ..Chart::default() };
        let m = all.made(vec![of("g", "", "", "", drawn()), of("g:1/1", "g", "上层", "楼", drawn()), of("g:-1/1", "g", "", "洞", Grid::default()), of("g:x", "g", "", "", drawn())]);
        let v = read(&m);
        assert_eq!(v["charts"], json!([{ "id": "g", "floor": "", "world": "g", "within": [1.0, 2.0, 4.0, 7.0], "picture": "chart-0.json" },
            { "id": "g:1/1", "floor": "上层", "world": "g", "name": "楼", "under": "g", "stack": "楼", "within": [1.0, 2.0, 4.0, 7.0], "picture": "chart-1.json" },
            { "id": "g:-1/1", "floor": "", "world": "g", "name": "洞", "under": "g", "stack": "洞", "within": [1.0, 2.0, 4.0, 7.0] }]));
        assert_eq!(m.charts.iter().map(|c| (c.compared(), c.told(), c.picture().is_some())).collect::<Vec<_>>(), [(true, true, true), (true, true, true), (false, true, false), (true, false, true)]);
        // On a floor there is nothing more to say of how low it lies.
        let p = |i: usize, key: &str| v["places"][i][key].clone();
        assert_eq!((p(0, "floor"), p(0, "lies"), p(1, "floor"), p(1, "lies"), p(1, "chart")), (Value::Null, json!("below"), json!("g:-1/1"), Value::Null, json!("g")));
    }

    /// A game may show a map to look at long before its minimap can be laid on it.
    #[test]
    fn a_map_that_is_only_looked_at_has_its_picture() {
        let c = Chart { mid: Some(drawn()), fine: Some(Grid { per: 0.5, ..drawn() }), ..Chart::default() };
        let v: Value = buoy::json::from_str(&c.picture().unwrap()).unwrap();
        assert_eq!((c.compared(), &v["levels"][0]["per"], &v["levels"][1]["per"]), (false, &json!(1.0), &json!(0.5)));
    }

    #[test]
    fn a_door_is_said_in_all_three_ways() {
        let mut all = one();
        (all.area_in("c", "洞", "a"), all.area("away", "没有东西的地方"));
        all.place(Place { id: "1", kind: "box", area: "c", chart: "b1", ..Place::default() });
        all.entrance("e1", "g", 1.04, 2.0, "c", "树后", "先开闸");
        // Onto one of its floors, and twice said is once there.
        for _ in 0..2 { all.entrance("e2", "g", 3.0, 4.0, "b2", "", ""); }
        all.entrance("e3", "g", 5.0, 6.0, "away", "", "");
        all.lamp("up", "b1", 7.0, 8.0, "up", "", "");
        all.lamp("in", "", 0.0, 0.0, "door", "在洞里", "");
        all.link("up", "1", "jump", true);
        let floor = |id: &str| Chart { id: id.into(), area: "c".into(), world: "g".into(), above: id == "b1", ..Chart::default() };
        let v = read(&all.made(vec![Chart { id: "g".into(), ..Chart::default() }, floor("b1"), floor("b2")]));
        assert_eq!(v["lamps"].as_array().unwrap().iter().map(|l| l["id"].as_str().unwrap()).collect::<Vec<_>>(), ["e1", "e2", "e3", "up", "in"]);
        assert_eq!(v["lamps"][4], json!({ "id": "in", "sign": "door", "words": "在洞里" }), "it lies nowhere");
        assert_eq!(v["lamps"][0], json!({ "id": "e1", "chart": "g", "x": 1.0, "y": 2.0, "sign": "door", "words": "树后", "tip": "先开闸" }));
        assert_eq!(v["links"], json!([{ "from": "e1", "to": "c", "how": "door" }, { "from": "e2", "to": "b2", "how": "door" }, { "from": "e3", "to": "away", "how": "door" }, { "from": "up", "to": "1", "how": "jump", "one": true }]));
        assert_eq!(v["entrances"], json!([{ "id": "e1", "chart": "g", "x": 1.0, "y": 2.0, "to": "c", "way": "树后", "tip": "先开闸" }, { "id": "e2", "chart": "g", "x": 3.0, "y": 4.0, "to": "c" }]), "who only knows these must find every area they name");
        assert_eq!((&v["charts"][1]["above"], &v["charts"][2]["above"]), (&json!(true), &Value::Null));
    }

    #[test]
    fn areas_have_edges_and_all_those_around_them() {
        let mut all = one();
        (all.area_in("b", "乙", "a"), all.area_in("c", "丙", "b"), all.area("empty", "空"));
        all.shape("c", "g", &[[0.0, 0.0], [10.04, 0.0], [10.0, 10.0]]);
        all.shape("b", "g", &[[0.0, 0.0], [1.0, 1.0]]);
        all.was("b", "old");
        all.text("g", 3.0, 4.0, "断桥");
        all.text("not here", 3.0, 4.0, "别处");
        all.place(Place { id: "1", kind: "box", area: "c", chart: "g", lies: Some(Lies::Metres(-92.04)), ..Place::default() });
        (all.left("商店", 3, "不收集"), all.left("商店", 4, "不收集"), all.left("门", 0, "没有"));
        let m = all.made(vec![Chart { id: "g".into(), ..Chart::default() }]);
        let v = read(&m);
        assert_eq!(v["areas"], json!([{ "id": "a", "name": "甲" }, { "id": "b", "name": "乙", "in": "a", "was": ["old"] }, { "id": "c", "name": "丙", "in": "b", "chart": "g", "shape": [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]] }]));
        assert_eq!((&v["names"], &v["places"][0]["lies"]), (&json!([{ "chart": "g", "x": 3.0, "y": 4.0, "text": "断桥" }]), &json!(-92.0)));
        assert_eq!(m.left, ["not on the map: 商店, 7: 不收集"]);
    }

    #[test]
    fn a_place_keeps_its_one_photo_and_has_the_others_beside_it() {
        let mut all = Places::default();
        all.kind("box", "箱子", "", "", false);
        all.area("a", "甲");
        for (id, photos) in [("1", vec![]), ("2", vec!["https://x/b.webp".to_string(), "https://x/c.jpg".into()])] { all.place(Place { id, kind: "box", area: "a", chart: "g", photo: "https://x/a.webp", photos: &photos, ..Place::default() }); }
        let made = all.made(vec![]);
        let v: Value = buoy::json::from_str(&made.places).unwrap();
        assert_eq!((&v["places"][0]["photo"], &v["places"][0]["photos"]), (&json!("photos/1.webp"), &Value::Null));
        assert_eq!((&v["places"][1]["photo"], &v["places"][1]["photos"]), (&json!("photos/2.webp"), &json!([{ "file": "photos/2-2.webp" }, { "file": "photos/2-3.jpg" }])));
        assert_eq!(made.photos.last().unwrap(), &("photos/2-3.jpg".to_string(), "https://x/c.jpg".to_string()), "each is fetched from its own address");
    }

    #[test]
    fn a_part_of_one_grid_is_laid_from_another() {
        let grid = |per: f64, own: i32| Grid::of(&(0..4 * own).flat_map(|j| (0..4 * own).map(move |i| (i, j, format!("{i}-{j}"), String::new()))).collect::<Vec<_>>(), 256, per, -100.0, 50.0, 1.0).unwrap();
        let (small, mid) = (grid(8.0, 1), grid(4.0, 2));
        // From 512 on, in pixels of 4 m, that is from 256 on in pixels of 8 m: one tile, and what the next one may add at its edge.
        let v: Value = buoy::json::from_str(&small.plan_of(&mid, (512, 1024), (512, 500), 16.0)).unwrap();
        assert_eq!(v["size"], json!([128, 125]));
        assert_eq!(v["layers"][0], json!({ "file": "1-2", "x": 0.0, "y": 0.0, "per": 2.0 }));
        assert!(v["layers"].as_array().unwrap().len() <= 4);
    }

    #[test]
    fn a_part_has_what_is_drawn_and_all_of_it_if_the_rest_is_known() {
        let g = Grid { size: (1024, 1024), ..Grid::of(&[(1, 1, "a".into(), String::new())], 256, 1.0, 0.0, 0.0, 1.0).unwrap() };
        let drawn = g.parts(2048, 96);
        assert_eq!(drawn.len(), 1);
        assert!(drawn[0].1 != (1024, 1024));
        assert_eq!(Grid { ground: Some(60), ..g }.parts(2048, 96), [((0, 0), (1024, 1024))]);
    }

    #[test]
    fn a_coarse_sheet_has_all_of_it_and_some_ground_around() {
        let tile = |i: i32, j: i32| (i, j, format!("{i}-{j}"), String::new());
        let g = Grid { ground: Some(40), levels: Some((20, 90)), ..Grid::of(&[tile(1, 1), tile(2, 3)], 256, 0.5, 0.0, 0.0, 2.0).unwrap() };
        let v: Value = buoy::json::from_str(&g.coarse(2, 10, None, false, &[])).unwrap();
        assert_eq!((&v["size"], &v["ground"], &v["levels"]), (&json!([(512 + 20) / 2, (768 + 20) / 2]), &json!(40), &json!([20, 90])));
        assert_eq!(v["layers"], json!([{ "file": "1-1", "x": -20.0, "y": -20.0, "per": 4.0 }, { "file": "2-3", "x": -532.0, "y": -1044.0, "per": 4.0 }]));
        let v: Value = buoy::json::from_str(&g.coarse(1, 0, Some(205), false, &[(0, 205), (255, 0)])).unwrap();
        assert_eq!((&v["size"], &v["ground"], &v["levels"]), (&json!([512, 768]), &json!(205), &Value::Null));
        assert_eq!(v["layers"][0]["curve"], json!([[0, 205], [255, 0]]));
    }
}
