//! A map cut into tiles, and what there is to collect on it.
use buoy::json::{Map, Value, json};
use buoy::Point;
use std::collections::{BTreeMap, BTreeSet};

/// `at`: where its top left lies on the map, in pixels of this size of the map; `per`: its own pixels for one of those.
#[derive(Clone)]
pub struct Tile { pub name: String, pub address: String, pub at: (i32, i32), pub wide: u32, pub per: f64 }
/// One size of a map. `x`, `y`: its top left in metres; `per`: metres in a pixel.
#[derive(Clone, Default)]
pub struct Grid { pub size: (u32, u32), pub x: f64, pub y: f64, pub per: f64, pub tiles: Vec<Tile>, /// How bright what is not drawn is, if the minimap shows that so.
    pub ground: Option<u8>, /// From how dark to how bright it is compared, if not all of it.
    pub levels: Option<(u8, u8)> }
/// `area`: the area whose floors, from the top, are all the charts that have it; empty where charts do not lie above each other.
/// `world`: charts of the same one share x and y; left empty it is the area, or else the chart alone.
/// `mid`: between the two, all of it fetched at once, for a minimap that in towns or caves shows too little to be found on the small one.
#[derive(Default)]
pub struct Chart { pub id: String, pub floor: String, pub area: String, pub world: String, pub small: Grid, pub mid: Option<Grid>, pub large: Option<Grid> }

#[derive(Default)]
pub struct Made { pub charts: Vec<Chart>, pub places: String, /// Names of pictures, and their addresses.
    pub icons: Vec<(String, String)> }

impl Chart {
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
            tiles: tiles.iter().map(|(i, j, name, address)| Tile { name: name.clone(), address: address.clone(), at: ((i - least.0) * step, (j - least.1) * step), wide, per: own }).collect(), ground: None, levels: None,
        })
    }
    pub fn pixel(&self, x: f64, y: f64) -> Point { Point { x: (x - self.x) / self.per, y: (y - self.y) / self.per } }
    pub fn metres(&self, p: Point) -> (f64, f64) { (self.x + p.x * self.per, self.y + p.y * self.per) }
    pub fn within(&self, from: (u32, u32), size: (u32, u32)) -> impl Iterator<Item = &Tile> {
        let meets = |at: i32, wide: u32, from: u32, size: u32| at < (from + size) as i32 && at + wide as i32 > from as i32;
        self.tiles.iter().filter(move |t| meets(t.at.0, t.wide, from.0, size.0) && meets(t.at.1, t.wide, from.1, size.1))
    }
    /// How much of a circle around this point lies on its tiles, in metres. If it says how bright the rest is, that is part of it.
    pub fn covers(&self, x: f64, y: f64, radius: f64) -> f64 {
        if self.ground.is_some() { return 1.0 }
        let on = |x: f64, y: f64| { let p = self.pixel(x, y); p.x >= 0.0 && p.y >= 0.0 && self.within((p.x as u32, p.y as u32), (1, 1)).next().is_some() };
        let spots = (0..64).map(|i| { let (far, turn) = (((i as f64 + 0.5) / 64.0).sqrt() * radius, i as f64 * 2.399_963); (x + far * turn.cos(), y + far * turn.sin()) });
        spots.filter(|s| on(s.0, s.1)).count() as f64 / 64.0
    }
    /// In parts of at most this size, each no larger than what is drawn there.
    pub fn parts(&self, most: u32, lap: u32) -> Vec<((u32, u32), (u32, u32))> {
        let steps = |all: u32| (0..).map(move |i| i * (most - lap)).take_while(move |from| *from == 0 || from + lap < all);
        steps(self.size.1).flat_map(|y| steps(self.size.0).map(move |x| (x, y))).filter_map(|(x, y)| {
            let ends = |at: i32, wide: u32, from: u32, all: u32| (at.max(from as i32) as u32, (at + wide as i32).min((from + most).min(all) as i32) as u32);
            let (mut a, mut b) = ((u32::MAX, u32::MAX), (0, 0));
            for t in self.within((x, y), (most, most)) {
                let (h, v) = (ends(t.at.0, t.wide, x, self.size.0), ends(t.at.1, t.wide, y, self.size.1));
                (a, b) = ((a.0.min(h.0), a.1.min(v.0)), (b.0.max(h.1), b.1.max(v.1)));
            }
            (b.0 > a.0 && b.1 > a.1).then(|| (a, (b.0 - a.0, b.1 - a.1)))
        }).collect()
    }
    /// A sheet of this part, as overlay.wit says.
    pub fn plan(&self, from: (u32, u32), size: (u32, u32)) -> String { self.sheet((from.0 as f64, from.1 as f64), size, self.within(from, size), 1.0, self.ground, self.levels) }
    /// This part of another grid of the same map, laid from the tiles of this one, with so many metres in a pixel.
    pub fn plan_of(&self, other: &Grid, from: (u32, u32), size: (u32, u32), per: f64) -> String {
        let (x, y) = other.metres(Point { x: from.0 as f64, y: from.1 as f64 });
        let at = self.pixel(x, y);
        let in_pixels = |of: f64| move |v: u32| (v as f64 * other.per / of).ceil() as u32;
        let (first, own, new) = (|v: f64| v.max(0.0) as u32, in_pixels(self.per), in_pixels(per));
        let tiles = self.within((first(at.x), first(at.y)), (own(size.0) + 1, own(size.1) + 1));
        self.sheet((at.x, at.y), (new(size.0), new(size.1)), tiles, per / self.per, self.ground, self.levels)
    }
    /// All of it and so much around it, with `by` of its pixels for one of the sheet's. With another ground it is compared as it is drawn.
    pub fn coarse(&self, by: u32, around: u32, ground: Option<u8>) -> String {
        let size = (self.size.0 + 2 * around, self.size.1 + 2 * around);
        self.sheet((-(around as f64), -(around as f64)), (size.0.div_ceil(by), size.1.div_ceil(by)), self.within((0, 0), self.size), by as f64, ground.or(self.ground), self.levels.filter(|_| ground.is_none()))
    }
    fn sheet<'a>(&self, from: (f64, f64), size: (u32, u32), tiles: impl Iterator<Item = &'a Tile>, by: f64, ground: Option<u8>, levels: Option<(u8, u8)>) -> String {
        let layers: Vec<Value> = tiles.map(|t| json!({ "file": t.name, "x": (from.0 - t.at.0 as f64) * t.per, "y": (from.1 - t.at.1 as f64) * t.per, "per": t.per * by })).collect();
        let mut plan = json!({ "size": [size.0, size.1], "gaps": true, "layers": layers });
        if let Some(g) = ground { plan["ground"] = g.into(); }
        if let Some((from, to)) = levels { plan["levels"] = json!([from, to]); }
        plan.to_string()
    }
}

/// What there is to collect, as it is put together into `places@1`. Only kinds and areas that are used come into it.
#[derive(Default)]
pub struct Places { kinds: Vec<Map<String, Value>>, areas: Vec<(String, String, String)>, /// How many metres a length is was only guessed.
    pub rough: bool, /// Already written: there can be many thousands.
    places: String, used: (BTreeSet<String>, BTreeSet<String>), icons: BTreeMap<String, String>, ids: BTreeSet<String> }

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
    pub fn area(&mut self, id: &str, name: &str) { self.area_in(id, name, "") }
    pub fn area_in(&mut self, id: &str, name: &str, within: &str) { if !self.areas.iter().any(|a| a.0 == id) { self.areas.push((id.into(), name.into(), within.into())); } }
    /// False if there is one of this id already. `name`: if not that of its kind; `at`: where, in a word or two.
    pub fn place(&mut self, id: &str, kind: &str, name: &str, area: &str, chart: &str, x: f64, y: f64, z: Option<f64>, at: &str, tip: &str) -> bool {
        if !self.ids.insert(id.into()) { return false }
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let mut p = json!({ "id": id, "kind": kind, "area": area, "chart": chart, "x": round(x), "y": round(y) });
        if let Some(z) = z { p["z"] = round(z).into(); }
        for (key, t) in [("name", name), ("at", at), ("tip", tip)] { if !t.is_empty() { p[key] = t.into(); } }
        self.used.0.insert(kind.into());
        self.used.1.insert(area.into());
        if !self.places.is_empty() { self.places.push(','); }
        self.places.push_str(&p.to_string());
        true
    }
    pub fn made(self, charts: Vec<Chart>) -> Made {
        let kinds: Vec<Value> = self.kinds.into_iter().filter(|k| k["id"].as_str().is_some_and(|i| self.used.0.contains(i))).map(Value::Object).collect();
        let areas: Vec<Value> = {
            let used = |id: &str| self.used.1.contains(id) || charts.iter().any(|c| c.area == id);
            let holds = |id: &str| self.areas.iter().any(|a| a.2 == id && used(&a.0));
            self.areas.iter().filter(|a| used(&a.0) || holds(&a.0)).map(|(i, n, within)| if within.is_empty() { json!({ "id": i, "name": n }) } else { json!({ "id": i, "name": n, "in": within }) }).collect()
        };
        let icons = self.icons.into_iter().filter(|(n, _)| kinds.iter().any(|k| k["image"] == n.as_str())).collect();
        let list: Vec<Value> = charts.iter().map(|c| { let mut v = json!({ "id": c.id, "floor": c.floor, "world": c.world() }); if !c.area.is_empty() { v["area"] = c.area.as_str().into(); } v }).collect();
        let places = format!(r#"{{"rough":{},"charts":{},"kinds":{},"areas":{},"places":[{}]}}"#, self.rough, Value::from(list), Value::from(kinds), Value::from(areas), self.places);
        Made { places, icons, charts }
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
    fn a_coarse_sheet_has_all_of_it_and_some_ground_around() {
        let tile = |i: i32, j: i32| (i, j, format!("{i}-{j}"), String::new());
        let g = Grid { ground: Some(40), levels: Some((20, 90)), ..Grid::of(&[tile(1, 1), tile(2, 3)], 256, 0.5, 0.0, 0.0, 2.0).unwrap() };
        let v: Value = buoy::json::from_str(&g.coarse(2, 10, None)).unwrap();
        assert_eq!((&v["size"], &v["ground"], &v["levels"]), (&json!([(512 + 20) / 2, (768 + 20) / 2]), &json!(40), &json!([20, 90])));
        assert_eq!(v["layers"], json!([{ "file": "1-1", "x": -20.0, "y": -20.0, "per": 4.0 }, { "file": "2-3", "x": -532.0, "y": -1044.0, "per": 4.0 }]));
        let v: Value = buoy::json::from_str(&g.coarse(1, 0, Some(205))).unwrap();
        assert_eq!((&v["size"], &v["ground"], &v["levels"]), (&json!([512, 768]), &json!(205), &Value::Null));
    }
}
