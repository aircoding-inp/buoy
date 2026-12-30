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
    pub levels: Option<(u8, u8)> }
/// `name`: what the player calls it, if it is not its area.
/// `area`: the area whose floors, from the top, are all the charts that have it; empty where charts do not lie above each other.
/// `world`: charts of the same one share x and y; left empty it is the area, or else the chart alone.
/// `mid`: between the two, all of it fetched at once, for a minimap that in towns or caves shows too little to be found on the small one.
#[derive(Default)]
pub struct Chart { /// The finest grid shows the ground as from the air, so that a part of it stands in for a photo.
    pub aerial: bool, /// A floor or hall whose picture lies upon that of another chart of its world: he is found there first, and this is compared where he is.
    pub inside: bool, /// Players and places know it as this chart: which floor it is can be seen, but nobody has names or an order for them.
    pub known: String, /// Where he can be on this floor, in metres: left, top, right and bottom. Around it its picture shows the ground, as the ground's own does.
    pub within: Option<[f64; 4]>, pub id: String, pub name: String, pub floor: String, pub area: String, pub world: String, pub small: Grid, pub mid: Option<Grid>, pub large: Option<Grid>, /// Finer than anything is compared with: only for the eye.
    pub fine: Option<Grid>,
    /// How bright the opened map shows what is that bright in the pictures, if it draws them otherwise: as `curve` in overlay.wit.
    pub drawn: &'static [(u8, u8)] }

#[derive(Default)]
pub struct Made { pub charts: Vec<Chart>, pub places: String, /// Names of pictures, and their addresses.
    pub icons: Vec<(String, String)>, pub photos: Vec<(String, String)>, /// Files with a word on a place each: name, address and what is sent along.
    pub told: Vec<(String, String)> }

impl Chart {
    /// What it looks like, from coarse to fine, as names.md says of a chart's `picture`.
    pub fn picture(&self) -> String {
        let round = |v: f64| (v * 100.0).round() / 100.0;
        // What is compared on two sizes may have the same for both.
        let mut had = 0.0;
        let levels: Vec<Value> = [Some(&self.small), self.mid.as_ref(), self.large.as_ref(), self.fine.as_ref()].into_iter().flatten().filter(|g| std::mem::replace(&mut had, g.per) != g.per).map(|g| {
            let tiles: Vec<Value> = g.tiles.iter().map(|t| { let (x, y) = g.metres(Point { x: t.at.0 as f64, y: t.at.1 as f64 }); let long = |v: u32| round(v as f64 * g.per); if t.wide < WHOLE { json!([t.name, round(x), round(y), long(t.wide), long(t.high)]) } else { json!([t.name, round(x), round(y)]) } }).collect();
            json!({ "per": g.per, "tiles": tiles })
        }).collect();
        let mut all = json!({ "levels": levels });
        // Its last tiles may go on after the map has ended.
        let s = &self.small;
        if s.tiles.iter().any(|t| t.wide < WHOLE && (t.at.0 as u32 + t.wide > s.size.0 || t.at.1 as u32 + t.wide > s.size.1)) { all["within"] = json!([round(s.x), round(s.y), round(s.size.0 as f64 * s.per), round(s.size.1 as f64 * s.per)]); }
        all.to_string()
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
            tiles: tiles.iter().map(|(i, j, name, address)| Tile { name: name.clone(), address: address.clone(), at: ((i - least.0) * step, (j - least.1) * step), wide, high: wide, per: own, light: 1.0 }).collect(), ground: None, levels: None,
        })
    }
    pub fn pixel(&self, x: f64, y: f64) -> Point { Point { x: (x - self.x) / self.per, y: (y - self.y) / self.per } }
    pub fn metres(&self, p: Point) -> (f64, f64) { (self.x + p.x * self.per, self.y + p.y * self.per) }
    pub fn within(&self, from: (u32, u32), size: (u32, u32)) -> impl Iterator<Item = &Tile> {
        let meets = |at: i32, wide: u32, from: u32, size: u32| at < (from + size) as i32 && at + wide as i32 > from as i32;
        self.tiles.iter().filter(move |t| meets(t.at.0, t.wide, from.0, size.0) && meets(t.at.1, t.high, from.1, size.1))
    }
    /// How much of a circle around this point lies on its tiles, in metres. If it says how bright the rest is, that is part of it.
    pub fn covers(&self, x: f64, y: f64, radius: f64) -> f64 {
        if self.ground.is_some() { return 1.0 }
        let on = |x: f64, y: f64| { let p = self.pixel(x, y); p.x >= 0.0 && p.y >= 0.0 && self.within((p.x as u32, p.y as u32), (1, 1)).next().is_some() };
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
    pub fn plan(&self, from: (u32, u32), size: (u32, u32)) -> String { self.sheet((from.0 as f64, from.1 as f64), size, self.within(from, size), 1.0, self.ground, self.levels, &[]) }
    /// This part of another grid of the same map, laid from the tiles of this one, with so many metres in a pixel.
    pub fn plan_of(&self, other: &Grid, from: (u32, u32), size: (u32, u32), per: f64) -> String {
        let (x, y) = other.metres(Point { x: from.0 as f64, y: from.1 as f64 });
        let at = self.pixel(x, y);
        let in_pixels = |of: f64| move |v: u32| (v as f64 * other.per / of).ceil() as u32;
        let (first, own, new) = (|v: f64| v.max(0.0) as u32, in_pixels(self.per), in_pixels(per));
        let tiles = self.within((first(at.x), first(at.y)), (own(size.0) + 1, own(size.1) + 1));
        self.sheet((at.x, at.y), (new(size.0), new(size.1)), tiles, per / self.per, self.ground, self.levels, &[])
    }
    /// All of it and so much around it, with `by` of its pixels for one of the sheet's. With another ground it is compared as it is drawn; `gaps`: what is not
    /// drawn is left out instead.
    pub fn coarse(&self, by: u32, around: u32, ground: Option<u8>, gaps: bool, drawn: &[(u8, u8)]) -> String {
        let size = (self.size.0 + 2 * around, self.size.1 + 2 * around);
        self.sheet((-(around as f64), -(around as f64)), (size.0.div_ceil(by), size.1.div_ceil(by)), self.within((0, 0), self.size), by as f64, ground.or(self.ground.filter(|_| !gaps)), self.levels.filter(|_| ground.is_none()), drawn)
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
pub struct Places { entrances: Vec<Value>, photos: Vec<(String, String)>, kinds: Vec<Map<String, Value>>, areas: Vec<(String, String, String)>, /// How many metres a length is was only guessed.
    pub rough: bool, /// The part of each photo that is shown, `0,0,1,0.95` in shares of it, if not all: players' names stand at the edge of some.
    pub shown: &'static str, /// Ids by which the source once called a place, and those it has now.
    pub same: BTreeMap<String, String>, /// Where a word on a place is, for those that have `told`.
    pub tells: Tells, told: BTreeSet<String>, /// Already written: there can be many thousands.
    places: String, used: (BTreeSet<String>, BTreeSet<String>), icons: BTreeMap<String, String>, ids: BTreeSet<String> }

/// Where a map has a word on each place in a file of its own, which is fetched when he goes there: its address, what is sent along with the place's
/// `told` for `{}`, and where in the answer it stands, as a JSON pointer.
#[derive(Default)]
pub struct Tells { pub address: &'static str, pub body: &'static str, pub at: &'static str }

/// `name`: if not that of its kind; `at`: where, in a word or two; `way`: how to get there; `tip`: what is special there; `photo`: the whole address.
/// `told`: by what `Places.tells` asks for a word on it; `count`: how many things it is, if more than one; `of`: ids that single ones of them once had.
#[derive(Default)]
pub struct Place<'a> { pub id: &'a str, pub kind: &'a str, pub name: &'a str, pub area: &'a str, pub chart: &'a str, pub x: f64, pub y: f64, pub z: Option<f64>, pub at: &'a str, pub way: &'a str, pub tip: &'a str, pub told: &'a str, pub photo: &'a str, pub count: u32, pub of: &'a [String] }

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
    pub fn area(&mut self, id: &str, name: &str) { self.area_in(id, name, "") }
    pub fn area_in(&mut self, id: &str, name: &str, within: &str) { if !self.areas.iter().any(|a| a.0 == id) { self.areas.push((id.into(), name.into(), within.into())); } }
    /// A way from this chart into the area `to`, whose floors have charts of their own. `way` and `tip` as of a place.
    pub fn entrance(&mut self, id: &str, chart: &str, x: f64, y: f64, to: &str, way: &str, tip: &str) {
        let mut e = json!({ "id": id, "chart": chart, "x": x, "y": y, "to": to });
        for (key, t) in [("way", way), ("tip", tip)] { if !t.is_empty() { e[key] = t.into(); } }
        self.entrances.push(e);
    }
    /// False if there is one of this id already, or it lies nowhere.
    pub fn place(&mut self, new: Place) -> bool {
        let Place { id, kind, name, area, chart, x, y, z, at, way, tip, told, photo, count, of } = new;
        if !(x.is_finite() && y.is_finite()) || !self.ids.insert(id.into()) { return false }
        // Written at once: as values they would take most of the time in which a plugin may start, for some games have 70000.
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let s = &mut self.places;
        s.push_str(if s.is_empty() { "{" } else { ",{" });
        let quoted = |s: &mut String, key: &str, t: &str| { s.push('"'); s.push_str(key); s.push_str("\":"); s.push_str(&buoy::json::to_string(t).unwrap_or_default()); s.push(','); };
        for (key, t) in [("id", id), ("kind", kind), ("area", area), ("chart", chart)] { quoted(s, key, t); }
        for (key, t) in [("name", name), ("at", at), ("way", way), ("tip", tip)] { if !t.is_empty() { quoted(s, key, t); } }
        if !of.is_empty() { s.push_str(&format!("\"of\":{},", Value::from(of))); }
        if !told.is_empty() { quoted(s, "told", &format!("told/{told}.json")); self.told.insert(told.into()); }
        if !photo.is_empty() {
            let file = format!("photos/{id}.{}", if photo.ends_with("webp") { "webp" } else { "jpg" });
            if self.shown.is_empty() { quoted(s, "photo", &file); } else { quoted(s, "photo", &format!("{file}#{}", self.shown)); }
            self.photos.push((file, photo.into()));
        }
        if count > 1 { s.push_str(&format!("\"count\":{count},")); }
        if let Some(z) = z { s.push_str(&format!("\"z\":{:?},", round(z))); }
        s.push_str(&format!("\"x\":{:?},\"y\":{:?}}}", round(x), round(y)));
        if !self.used.0.contains(kind) { self.used.0.insert(kind.into()); }
        if !self.used.1.contains(area) { self.used.1.insert(area.into()); }
        true
    }
    pub fn made(self, mut charts: Vec<Chart>) -> Made {
        charts.sort_by_key(|c| c.inside);
        let kinds: Vec<Value> = self.kinds.into_iter().filter(|k| k["id"].as_str().is_some_and(|i| self.used.0.contains(i))).map(Value::Object).collect();
        let areas: Vec<Value> = {
            let used = |id: &str| self.used.1.contains(id) || charts.iter().any(|c| c.area == id);
            let holds = |id: &str| self.areas.iter().any(|a| a.2 == id && used(&a.0));
            self.areas.iter().filter(|a| used(&a.0) || holds(&a.0)).map(|(i, n, within)| if within.is_empty() { json!({ "id": i, "name": n }) } else { json!({ "id": i, "name": n, "in": within }) }).collect()
        };
        let icons = self.icons.into_iter().filter(|(n, _)| kinds.iter().any(|k| k["image"] == n.as_str())).collect();
        let list: Vec<Value> = charts.iter().enumerate().filter(|(_, c)| c.known.is_empty()).map(|(i, c)| { let mut v = json!({ "id": c.id, "floor": c.floor, "world": c.world(), "picture": format!("chart-{i}.json") }); if c.aerial { v["aerial"] = true.into(); } for (key, t) in [("name", &c.name), ("area", &c.area)] { if !t.is_empty() { v[key] = t.as_str().into(); } } v }).collect();
        let places = format!(r#"{{"rough":{},"charts":{},"kinds":{},"areas":{},"entrances":{},"progress":{},"told":{},"places":[{}]}}"#, self.rough, Value::from(list), Value::from(kinds), Value::from(areas), Value::from(self.entrances), json!({ "same": self.same }), Value::from(self.tells.at), self.places);
        let told = self.told.iter().map(|t| (format!("told/{t}.json"), format!("{}\tpost\t{}", self.tells.address, self.tells.body.replace("{}", t)))).collect();
        Made { places, icons, photos: self.photos, told, charts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
