//! 《原神》: the official map. A pixel of its finest pictures is a metre, and so are the coordinates of the places, x to the east and
//! y to the south, from an origin that each map has of its own.
mod floors;
mod kinds;
mod photos;
mod picked;
mod rewards;
mod said;
mod star;
use minimap::buoy::capture::{self, Format};
use minimap::buoy::{Area, Corner, Cut, Settings, json, touch};
use minimap::map::{Lies, Place, Places, Tile};
use floors::{Floor, Floors, Site, Way};
use kinds::{Kinds, MOUTHS, PASSAGES};
use minimap::{Who, Arrow, Chart, Clue, Game, Grid, Look, Made, Open, See, Shape, Told};
use star::Oculus;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::BufRead;

#[derive(Default)]
struct Genshin {
    oculi: Vec<Oculus>,
    words: picked::Words,
    /// Those the minimap shows, and whether that was asked for again already.
    shown: Vec<String>,
    asked: bool,
    /// No line for one stood there when it was last looked, and it was looked every time: one that stands there now is new.
    clear: bool,
    /// The last one he has taken, and when.
    taken: Option<(String, u64)>,
}
minimap::game!(Genshin);

const TILE: i32 = 256;
const MAP: &str = "https://act-webstatic.mihoyo.com/ys-map-op/map/";
/// The pictures come in halves: how often halved the small map is, the one between, and the large one.
const SMALL: i32 = 3;
const MID: i32 = 2;
const LARGE: i32 = 1;
/// Which maps have places, as places.txt fetches them; how many metres a pixel of its finest pictures is, as minimaps on photos show it; and
/// the country it belongs to. The first is the world.
const MAPS: [(i64, f64, i64); 7] = [(WORLD, 1.0, 0), (7, 1.0, 3), (9, 1.0, 2), (34, 1.0, 8), (36, 1.0, 11), (37, 1.053, 1), (40, 1.742, 13)];
const WORLD: i64 = 2;
/// The countries by the number the places give; the maps besides the first are areas within them.
const AREAS: [(i64, &str); 8] = [(1, "蒙德"), (2, "璃月"), (3, "稻妻"), (4, "须弥"), (8, "枫丹"), (11, "纳塔"), (13, "挪德卡莱"), (16, "至冬")];
/// Metres in a pixel of the minimap: in the open, in a town, below ground.
const METRES: [f64; 3] = [1.26, 0.41, 0.67];
/// The game marks each that is not collected yet on the minimap once he is near.
const OCULUS: &str = "神瞳";
/// All of the minimap in each of its forms, in pixels of a picture 1440 high: from the left and the top, how wide and how high.
const STARS: [f32; 4] = [100.0, 44.0, 330.0, 316.0];
const PHONE_STARS: [f32; 4] = [120.0, 46.0, 322.0, 322.0];
const fn part([x, y, w, h]: [f32; 4], high: f32) -> Area { Area { origin: Corner::TopLeft, x: x / high, y: y / high, w: w / high, h: h / high } }
const PICKED_AT: Area = part([picked::LEFT as f32, picked::TOP as f32, picked::WIDE as f32, picked::TALL as f32], 720.0);
/// What was found out about where he is holds for so many milliseconds for what the screen shows now.
const NOW: u64 = 500;
/// Where he is may be found out a little later than what the minimap shows is asked for.
const AGAIN: u32 = 250;
/// The star of one he has taken may still be seen for so many milliseconds.
const GOES: u64 = 5000;
#[derive(Deserialize)]
struct Reply<T> { retcode: i64, message: String, data: Option<T> }
#[derive(Deserialize)]
struct Maps { all_map_list: Vec<Map> }
#[derive(Deserialize)]
struct Map { id: i64, name: String, #[serde(default)] children: Vec<Map>, detail_v2: Option<Detail> }
#[derive(Deserialize)]
struct Detail { padding: Vec<i32>, origin: Vec<i32>, map_version: String, min_zoom: i32, original_map_size: Vec<i32> }
/// The countries of the first map, and in each the places it names, with the corners of what a name is for.
#[derive(Deserialize)]
struct Names { list: Vec<Name> }
#[derive(Deserialize)]
struct Name { id: String, name: String, #[serde(default)] area_id: i64, #[serde(default)] children: Vec<Name>, l_x: f64, l_y: f64, r_x: f64, r_y: f64 }
#[derive(Deserialize)]
struct Points { point_list: Vec<Point> }
/// `icon_sign`: 1 is below ground, 2 under water, 3 both.
#[derive(Deserialize, Clone)]
struct Point { id: i64, label_id: i64, x_pos: f64, y_pos: f64, #[serde(default)] area_id: i64, #[serde(default)] icon_sign: i64, point_group: Option<On> }
#[derive(Deserialize, Clone)]
struct On { floor_id: i64 }
/// Of a place's own page: what is said and shown there. It is in one file with all the others, a line for each.
#[derive(Deserialize)]
struct Said { #[serde(default)] content: String, #[serde(default)] img: String }

impl Name {
    fn size(&self) -> f64 { (self.r_x - self.l_x) * (self.r_y - self.l_y) }
    fn has(&self, x: f64, y: f64) -> bool { (self.l_x..self.r_x).contains(&x) && (self.l_y..self.r_y).contains(&y) }
    /// How far outside of it, squared, and how far from its middle for its size: the corners are only roughly those of the place.
    fn off(&self, x: f64, y: f64) -> (f64, f64) {
        let out = |v: f64, from: f64, to: f64| (from - v).max(v - to).max(0.0);
        let mid = |v: f64, from: f64, to: f64| ((v - (from + to) / 2.0) / (to - from).max(1.0)).powi(2);
        (out(x, self.l_x, self.r_x).powi(2) + out(y, self.l_y, self.r_y).powi(2), mid(x, self.l_x, self.r_x) + mid(y, self.l_y, self.r_y))
    }
}

/// What is said of these places.
fn said(mut b: &[u8], of: &std::collections::HashSet<i64>) -> HashMap<i64, Said> {
    let mut all = HashMap::new();
    // Most of it is of kinds that are not collected here, and it is long: only the numbers are looked at.
    loop {
        let from = b;
        let Ok(n @ 1..) = b.skip_until(b'\n') else { return all };
        let line = &from[..n];
        let Some(digits) = line.strip_prefix(br#"{"pointId":"#) else { continue };
        let id = digits.iter().take_while(|c| c.is_ascii_digit()).fold(0, |n, c| n * 10 + (c - b'0') as i64);
        if !of.contains(&id) { continue }
        if let Ok(s) = json::from_slice::<Said>(line.trim_ascii_end().strip_suffix(b",").unwrap_or(line)) { all.insert(id, s); }
    }
}

impl Game for Genshin {
    const MAP: &'static str = "米游社地图";
    const WHO: &'static [Who] = &[Who { corner: Corner::BottomRight, x: 50.0, y: 20.0, long: 9 }, Who { corner: Corner::BottomRight, x: 140.0, y: 20.0, long: 9 }];
    const LOOK: Look = Look {
        corner: Corner::TopLeft,
        // With keys, and with a controller.
        at: &[(224.0, 167.0, 1.0), (276.7, 182.7, 0.835)],
        outer: 122.0, inner: 28.0,
        metres: &METRES, first: 3,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        left: 0.0, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        arrow: Arrow { shapes: &[
            // The median of 72 pictures; the others too are fitted to those of their game.
            Shape { parts: &[&[(0.0, -19.1), (17.5, 11.5), (5.5, 13.6), (0.0, 16.4), (-5.5, 13.6), (-17.5, 11.5)]], edge: 3.0, light: |[r, g, b]| ((g + b) / 2 - r).clamp(0, 120), points: true },
        ], reach: 28.0, within: None },
        open: Open { part: [-1060.0, -560.0, 2240.0, 1120.0], beside: None, metres: (0.29, 2.1), ground: None },
    };
    /// Where nothing keeps it away from the edge.
    const PHONE: &'static [(f32, f32, f32)] = &[(280.7, 207.3, 1.241)];
    /// Of 456 photos, also with the place where they were taken left out, the best wrong place of 0.6 or more led by 0.11 on the ground and by 0.08
    /// among the ground and the floors together.
    const LEADS: (f32, f32) = (0.6, 0.12);
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "https://uploadstatic.mihoyo.com/"), ("icons-new.txt", "https://act-upload.mihoyo.com/")];
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", "https://uploadstatic.mihoyo.com/"), ("photos-new.txt", "https://act-upload.mihoyo.com/"), ("photos-old.txt", "https://webstatic.mihoyo.com/")];

    /// The map itself, and what lies below ground, small.
    const SMALL: &'static [(&'static str, &'static str)] = &[("small.txt", MAP), ("floors.txt", "https://act-upload.mihoyo.com/"), ("floors-old.txt", "https://uploadstatic.mihoyo.com/")];
    const LARGE: &'static [(&'static str, &'static str)] = &[("large.txt", MAP), ("floors-large.txt", "https://act-upload.mihoyo.com/"), ("floors-large-old.txt", "https://uploadstatic.mihoyo.com/")];

    const CLUES: &'static [Clue] = &[Clue { id: "stars", at: part(STARS, 1440.0), every: 1000, change: 0.02, still: 0 }, Clue { id: "picked", at: PICKED_AT, every: 250, change: 0.0, still: 0 }];
    /// Where a phone writes what was collected is not known.
    fn takes() -> bool { !touch() }
    const PHONE_CLUES: &'static [Clue] = &[Clue { at: part(PHONE_STARS, 1440.0), ..Self::CLUES[0] }];
    fn clue(&mut self, id: &str, see: &See) -> Told {
        let mut told = Told::default();
        if id == "picked" { told.taken = self.picked(see).into_iter().collect(); }
        else if see.ago > NOW { if std::mem::replace(&mut self.asked, true) { self.shown.clear(); } else { told.again = Some(AGAIN); } }
        else { (self.asked, self.shown) = (false, Self::stars(&self.oculi, see)); }
        told.left = self.shown.iter().filter(|i| !self.taken.as_ref().is_some_and(|t| t.0 == **i && see.now < t.1 + GOES)).cloned().collect();
        told
    }

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.retcode, r.message))
        }
        let maps: Maps = data("maps.json", file("maps.json")?)?;
        let mut known = HashMap::new();
        let mut list = maps.all_map_list;
        while let Some(m) = list.pop() { list.extend(m.children); if let Some(d) = m.detail_v2.filter(|d| !d.map_version.is_empty()) { known.insert(m.id, (m.name, d)); } }

        let mut all = Places::default();
        for (id, name) in AREAS { all.area(&id.to_string(), name); }
        let tree: Kinds = data("kinds.json", file("kinds.json")?)?;
        let kinds = tree.list(&mut all);
        let names: Names = data("names.json", file("names.json")?)?;
        for n in &names.list {
            all.area_in(&format!("name-{}", n.id), &n.name, &AREAS.iter().find(|a| a.0 == n.area_id).map_or(String::new(), |a| a.0.to_string()));
            for c in &n.children { all.text(&WORLD.to_string(), (c.l_x + c.r_x) / 2.0, (c.l_y + c.r_y) / 2.0, &c.name); }
        }
        let mut sites = vec![];
        for (map, metres, _) in MAPS.into_iter().filter(|m| known.contains_key(&m.0)) {
            let f = format!("floors-{map}.json");
            sites.push(Site { map, metres, below: data::<Floors>(&f, file(&f)?)?.list });
        }
        for (map, (name, _)) in known.iter().filter(|k| MAPS.iter().all(|m| m.0 != *k.0)) { all.left(name, 1, &format!("map {map}: nobody has measured it")); }
        let mut rewards = rewards::rewards();
        // By kind: how many are not on ours, and how many are only steps to another one.
        let (mut left, mut steps) = (HashMap::<i64, usize>::new(), HashMap::<i64, usize>::new());

        let (mut charts, mut halls, mut ways) = (vec![], vec![], HashMap::new());
        for ((map, metres, country), site) in MAPS.into_iter().filter(|m| known.contains_key(&m.0)).zip(&sites) {
            let Some((name, d)) = known.get(&map) else { continue };
            let Some(chart) = chart(map, d, metres) else { continue };
            let chart = Chart { name: name.trim_end_matches("大地图").into(), world: map.to_string(), ..chart };
            // Only the first map has countries.
            if map != WORLD { all.area_in(&format!("map-{map}"), name, &country.to_string()); }
            let region = |country: Option<i64>, x: f64, y: f64| names.list.iter().filter(|n| map == WORLD && country.is_none_or(|c| c == n.area_id)).map(|n| (n.off(x, y), n)).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)).map(|n| n.1);
            halls.extend(floors::all(site, &chart, |x, y| region(None, x, y).map_or((format!("map-{map}"), name.clone()), |n| (format!("name-{}", n.id), n.name.clone())), &mut all));
            charts.push(chart);
            let floors: HashMap<i64, &Floor> = site.below.iter().flat_map(|b| &b.floors).map(|f| (f.id, f)).collect();
            // One file after the other, and the largest, with what is said, before the longer lists: a plugin has no room for all of them at once.
            for part in ["places", "wild", "life"] {
                let f = format!("{part}-{map}.json");
                let points: Points = data(&f, file(&f)?)?;
                // The work of others, and not there at every start: without it he hears less, and that is all.
                let ids = || points.point_list.iter().filter(|p| kinds.get(&p.label_id).is_some_and(|k| k.id().is_some())).map(|p| p.id).collect();
                let said = if part == "places" { file(&format!("said-{map}.json")).map(|b| said(&b, &ids())).unwrap_or_default() } else { HashMap::new() };
                for p in points.point_list {
                    let Some((k, kind)) = kinds.get(&p.label_id).and_then(|k| Some((k, k.id()?))) else { *left.entry(p.label_id).or_default() += 1; continue };
                    let Some((chests, others)) = rewards.remove(&p.id).unwrap_or(Some((1, vec![]))) else { *steps.entry(p.label_id).or_default() += 1; continue };
                    let (x, y) = (p.x_pos, p.y_pos);
                    // One of them is said to be in no country.
                    let country = AREAS.iter().map(|a| a.0).find(|a| *a == p.area_id);
                    let region = region(country, x, y);
                    let area = match region { Some(n) => format!("name-{}", n.id), None if map != WORLD => format!("map-{map}"), None => country.unwrap_or(AREAS[0].0).to_string() };
                    let near = region.and_then(|n| n.children.iter().filter(|c| c.has(x, y)).min_by(|a, b| a.size().total_cmp(&b.size()))).map(|n| n.name.as_str());
                    // The mouth of a cave is where one stands before it.
                    let mouth = MOUTHS.contains(&p.label_id);
                    let floor = p.point_group.as_ref().filter(|_| !mouth).and_then(|g| floors.get(&g.floor_id));
                    let on = floor.filter(|f| f.drawn());
                    let lies = (on.is_none() && !mouth && (floor.is_some() || matches!(p.icon_sign, 1 | 3))).then_some(Lies::Below);
                    let page = said.get(&p.id);
                    let words = page.map_or("", |s| &s.content);
                    let way = mouth || PASSAGES.contains(&p.label_id);
                    let (title, rest) = if k.told() { said::title(words, k.name, way) } else { Default::default() };
                    let at: Vec<&str> = near.into_iter().chain(matches!(p.icon_sign, 2 | 3).then_some("水下")).chain(said::before(words).filter(|_| !k.quest())).collect();
                    let id = p.id.to_string();
                    if k.name.ends_with(OCULUS) { self.oculi.push(Oculus { id: id.clone(), map: map.to_string(), x: x * metres, y: y * metres }); }
                    for o in others { all.same.insert(o.to_string(), id.clone()); }
                    all.place(Place {
                        id: &id, kind, name: if title.is_empty() { k.named() } else { &title }, area: &area, chart: &on.map_or(map.to_string(), |f| floors::chart(map, f.id)), x: x * metres, y: y * metres, lies,
                        at: &at.join(" · "), tip: &said::tip(if k.told() { &rest } else { words }), photo: &u32::try_from(p.id).ok().and_then(photos::photo).or_else(|| photos::small(&page?.img)).unwrap_or_default(), count: chests, ..Place::default()
                    });
                    if way { ways.insert(p.id, Way { x: x * metres, y: y * metres, kind: p.label_id, said: words.to_string() }); }
                }
            }
        }
        let grounds = floors::grounds(names.list.iter().flat_map(|n| std::iter::once(n).chain(&n.children)).map(|n| n.name.as_str()).chain(known.values().map(|k| k.0.as_str())));
        floors::doors(&sites, &ways, &grounds, &mut all);
        for (k, n) in left { let (name, why) = kinds.get(&k).and_then(|k| Some((k.group, k.left()?))).unwrap_or(("a kind that is not on the list", "nobody can say what it is")); all.left(name, n, why); }
        for (k, n) in steps { all.left(kinds.get(&k).map_or("", |k| k.group), n, "only a step to a reward that has a point of its own, or one more point of it"); }
        charts.extend(halls);
        Ok(all.made(charts))
    }
}

impl Genshin {
    /// Those whose star the minimap shows.
    fn stars(oculi: &[Oculus], see: &See) -> Vec<String> {
        let area = if touch() { PHONE_STARS } else { STARS };
        let (Some(chart), Some(frame)) = (see.chart, capture::look(part(area, 1440.0))) else { return vec![] };
        let (w, h) = frame.size();
        let own = h as f32 / area[3];
        // So many pixels around this one of a picture 1440 high.
        let spot = |x: f32, y: f32, wide: f32| {
            let (x, y, side) = (((x - wide / 2.0 - area[0]) * own).round(), ((y - wide / 2.0 - area[1]) * own).round(), (wide * own).round() as u32);
            (x >= 0.0 && y >= 0.0 && x as u32 + side <= w && y as u32 + side <= h && side > 0).then(|| frame.read(Cut { x: x as u32, y: y as u32, w: side, h: side }, (star::SIDE as u32, star::SIDE as u32), Format::Rgba8))
        };
        let Some((x, y, size)) = (see.arrow)() else { return vec![] };
        let star = |dx: f64, dy: f64| spot(x + dx as f32 * size, y + dy as f32 * size, star::WIDE * size).is_some_and(|px| star::is(&px));
        star::shown(oculi, chart.split('-').next().unwrap_or(chart), see.x, see.y, see.metres, star).into_iter().map(str::to_string).collect()
    }
    /// The one he has just collected.
    fn picked(&mut self, see: &See) -> Option<String> {
        let clear = std::mem::take(&mut self.clear);
        let map = see.chart?.split('-').next()?;
        if see.ago > NOW || !self.oculi.iter().any(|o| o.map == map && (o.x - see.x).hypot(o.y - see.y) < picked::FAR) { return None }
        let frame = capture::look(PICKED_AT)?;
        let (w, h) = frame.size();
        self.clear = !self.words.there(&frame.read(Cut { x: 0, y: 0, w, h }, (picked::WIDE as u32, picked::TALL as u32), Format::Rgba8));
        let one = picked::which(&self.oculi, map, see.x, see.y).filter(|_| clear && !self.clear)?.to_string();
        self.taken = Some((one.clone(), see.now));
        Some(one)
    }
}

fn chart(map: i64, d: &Detail, metres: f64) -> Option<Chart> {
    let (&[left, top], &[x, y], &[w, h]) = (&d.padding[..], &d.origin[..], &d.original_map_size[..]) else { return None };
    let grid = |halved: i32| {
        // A map may not have been halved so often; then its pictures are laid smaller.
        let has = halved.min(-d.min_zoom);
        let (wide, zoom) = (TILE << has, if has == 0 { "P0".into() } else { format!("N{has}") });
        let range = |from: i32, size: i32| from / wide..(from + size + wide - 1) / wide;
        let tiles: Vec<_> = range(top, h).flat_map(|j| range(left, w).map(move |i| (i, j))).map(|(i, j)| (i, j, format!("{map}-{}-{zoom}-{i}_{j}.webp", &d.map_version[..8.min(d.map_version.len())]), format!("{MAP}{map}/{}/{i}_{j}_{zoom}.webp", d.map_version))).collect();
        let own = (1 << (halved - has)) as f64;
        Some(larger(Grid::of(&tiles, (TILE >> (halved - has)) as u32, (1 << halved) as f64, -x as f64, -y as f64, own)?, metres))
    };
    Some(Chart { id: map.to_string(), floor: String::new(), small: grid(SMALL)?, mid: Some(grid(MID)?), large: Some(grid(LARGE)?), ..Chart::default() })
}
/// The same map where a pixel of its finest pictures is so many metres: a minimap is looked for with as many metres in a pixel on every map.
fn larger(g: Grid, by: f64) -> Grid {
    if by == 1.0 { return g }
    let long = |v: u32| (v as f64 * by).ceil() as u32;
    let to = |v: i32| (v as f64 * by).round() as i32;
    Grid { size: (long(g.size.0), long(g.size.1)), x: g.x * by, y: g.y * by, tiles: g.tiles.into_iter().map(|t| Tile { at: (to(t.at.0), to(t.at.1)), wide: long(t.wide), high: long(t.high), per: t.per / by, ..t }).collect(), ..g }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The files as a player's PC fetches them; not in this repository. `GENSHIN_FILES`: another folder with them.
    fn files() -> Option<String> { Some(std::env::var("GENSHIN_FILES").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/原神/files").into())).filter(|f| std::path::Path::new(f).is_dir()) }

    #[test]
    fn what_there_is_comes_onto_the_map() {
        let point = |id: i64, kind: i64, more: json::Value| { let mut p = json::json!({ "id": id, "label_id": kind, "x_pos": 10.0, "y_pos": 10.0, "area_id": 4 }); for (k, v) in more.as_object().unwrap() { p[k] = v.clone(); } p };
        let none = || json::json!({});
        let on = |floor: i64| json::json!({ "point_group": { "floor_id": floor }, "icon_sign": 1 });
        let file = |f: &str| {
            let data = match f {
                "maps.json" => json::json!({ "all_map_list": [{ "id": 2, "name": "提瓦特大地图", "detail_v2": { "padding": [0, 0], "origin": [0, 0], "map_version": "12345678", "min_zoom": -3, "original_map_size": [2048, 2048] } }] }),
                "kinds.json" => json::json!({ "tree": [{ "id": 13, "name": "露天宝箱", "children": [{ "id": 17, "name": "普通的宝箱" }] }, { "id": 10, "name": "区域特产", "children": [{ "id": 30, "name": "绝云椒椒" }, { "id": 876, "name": "新的" }] }, { "id": 11, "name": "矿物", "children": [{ "id": 15, "name": "白铁块" }, { "id": 172, "name": "铁块" }] },
                    { "id": 51, "name": "见闻", "children": [{ "id": 52, "name": "世界任务" }, { "id": 171, "name": "商人" }, { "id": 999, "name": "新的见闻" }] }, { "id": 426, "name": "地标", "children": [{ "id": 410, "name": "洞口" }] }, { "id": 777, "name": "新的一组", "children": [{ "id": 778, "name": "新的一种", "point_count": 5 }] }] }),
                "places-2.json" => json::json!({ "point_list": [point(1, 17, on(7)), point(2, 17, on(8)), point(3, 17, json::json!({ "icon_sign": 3, "area_id": 0 })), point(4, 17, none()), point(5, 52, none()), point(6, 171, none()), point(7, 171, none()), point(8, 999, none()), point(9, 410, on(7)), point(10, 4242, none())] }),
                "wild-2.json" => json::json!({ "point_list": ([30, 876, 15, 172].map(|k| point(k + 1000, k, none()))) }),
                "life-2.json" => json::json!({ "point_list": [] }),
                "names.json" => json::json!({ "list": [{ "id": "20", "name": "列柱沙原", "area_id": 4, "l_x": 0, "l_y": 0, "r_x": 100, "r_y": 100, "children": [{ "id": "21", "name": "赤王陵", "l_x": 0, "l_y": 0, "r_x": 40, "r_y": 20 }] }] }),
                "floors-2.json" => { let floor = |id: i64, url: &str, up: i64| json::json!({ "id": id, "floor_name": if url.is_empty() { "" } else { "沙虫隧道" }, "vertical_space": up, "overlay": { "url": url, "l_x": 0, "l_y": 0, "r_x": 50, "r_y": 50 }, "entrance_ids": [9] }); json::json!({ "list": [{ "id": 55, "floors": [floor(7, "u", 1)] }, { "id": 56, "floors": [floor(8, "", 0)] }] }) }
                "said-2.json" => return Ok("[\n{\"pointId\":5,\"content\":\"世界任务：据守的规划\\n触发方式：对话\",\"img\":\"https://act-upload.mihoyo.com/a.png\"},\n{\"pointId\":4}\n]".as_bytes().to_vec()),
                _ => return Err(f.to_string()),
            };
            Ok(json::json!({ "retcode": 0, "message": "OK", "data": data }).to_string().into_bytes())
        };
        let made = Genshin::default().read(&file, &Settings(vec![])).unwrap();
        let v: json::Value = json::from_str(&made.places).unwrap();
        let kinds: Vec<_> = v["kinds"].as_array().unwrap().iter().map(|k| (k["id"].as_str().unwrap(), k["again"] == true, k["aside"] == true, k["every"].as_u64())).collect();
        assert_eq!(kinds, [("17", false, false, None), ("52", false, true, None), ("410", false, true, None), ("30", true, false, Some(48)), ("876", true, false, Some(48)), ("15", true, false, Some(48)), ("172", true, false, None), ("other", false, true, None)]);
        let of = |id: &str| v["places"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap();
        let text = |id: &str, key: &str| of(id)[key].as_str().unwrap_or("").to_string();
        assert_eq!(["1", "2", "3", "4", "9"].map(|i| (text(i, "chart"), text(i, "lies"), text(i, "at"), text(i, "area"))), [("2-7", "", "赤王陵"), ("2", "below", "赤王陵"), ("2", "below", "赤王陵 · 水下"), ("2", "", "赤王陵"), ("2", "", "赤王陵")].map(|(c, l, a)| (c.into(), l.into(), a.into(), "name-20".into())));
        assert_eq!((text("5", "name"), text("5", "tip"), text("5", "at"), text("5", "photo"), text("8", "name")), ("据守的规划".into(), "触发方式：对话".into(), "赤王陵".into(), "photos/5.webp".into(), "新的见闻".into()));
        assert_eq!((&v["links"], &v["entrances"][0]["to"]), (&json::json!([{ "from": "9-55", "to": "2-7", "how": "door" }]), &json::json!("below-55")));
        assert_eq!((&v["charts"][0]["name"], &v["charts"][1]["above"], v["charts"].as_array().unwrap().len(), &v["names"][0]["text"]), (&json::json!("提瓦特"), &json::json!(true), 2, &json::json!("赤王陵")));
        assert_eq!(made.left.len(), 3, "{:?}", made.left);
    }

    /// All of the source against what became of it.
    #[test]
    fn the_official_map_is_read() {
        let Some(files) = files() else { return };
        let of = |f: &str| std::fs::read(format!("{files}/{f}")).map_err(|e| e.to_string());
        // What grows was not among them when they were first fetched.
        let file = |f: &str| if f.starts_with("wild-") || f.starts_with("life-") { Ok(of(f).unwrap_or(br#"{"retcode":0,"message":"","data":{"point_list":[]}}"#.to_vec())) } else { of(f) };
        let made = Genshin::default().read(&file, &Settings(vec![])).unwrap();
        let v: json::Value = json::from_str(&made.places).unwrap();
        let list = |key: &str| v[key].as_array().unwrap();
        let places = list("places");
        let areas: BTreeMap<&str, (&str, &str)> = list("areas").iter().map(|a| (a["id"].as_str().unwrap(), (a["name"].as_str().unwrap(), a["in"].as_str().unwrap_or("")))).collect();
        let kinds: BTreeMap<&str, &json::Value> = list("kinds").iter().map(|k| (k["id"].as_str().unwrap(), k)).collect();
        let counts = |k: &json::Value| k["again"] != true && k["aside"] != true;
        let (mut chests, mut each) = (BTreeMap::new(), BTreeMap::new());
        let top = |id: &str| { let mut a = areas[id]; while !a.1.is_empty() { a = areas[a.1]; } a.0.to_string() };
        for p in places {
            let k = kinds[p["kind"].as_str().unwrap()];
            if k["group"].as_str().unwrap().contains("宝箱") { *chests.entry(top(p["area"].as_str().unwrap())).or_insert(0) += p["count"].as_u64().unwrap_or(1); }
            *each.entry((k["group"].as_str().unwrap(), k["name"].as_str().unwrap())).or_insert(0) += 1;
        }
        let own: Vec<&json::Value> = places.iter().filter(|p| counts(kinds[p["kind"].as_str().unwrap()])).collect();
        let with = |key: &str| own.iter().filter(|p| p[key].is_string()).count() * 1000 / own.len();
        println!("{} places, {} of them count, {} bytes; of 1000 of those a photo {}, a hint {}\n{chests:?}\n{each:?}\n{}", places.len(), own.len(), made.places.len(), with("photo"), with("tip"), made.left.join("\n"));
        assert!(own.len() > 13_000 && with("photo") > 975 && with("tip") > 850);
        // Every country has a name, and what the achievements count lies a little below what is marked.
        assert!(chests.len() == AREAS.len() && AREAS.iter().all(|a| chests[a.1] > 500));

        // Every point of the source is here or has its reason.
        let points: usize = MAPS.iter().flat_map(|m| ["places", "wild", "life"].map(|f| format!("{f}-{}.json", m.0))).map(|f| json::from_slice::<json::Value>(&file(&f).unwrap()).unwrap()["data"]["point_list"].as_array().unwrap().len()).sum();
        let left: usize = made.left.iter().filter(|l| !l.contains("not fetched")).map(|l| l.rsplit(": ").nth(1).unwrap().rsplit(", ").next().unwrap().parse::<usize>().unwrap()).sum();
        assert_eq!(points, places.len() + left);

        // Floors as the source has them, in its order, each on its side of the ground.
        let charts = list("charts");
        let mut floors = 0;
        for (map, ..) in MAPS {
            let all: json::Value = json::from_slice(&file(&format!("floors-{map}.json")).unwrap()).unwrap();
            for b in all["data"]["list"].as_array().unwrap() {
                let drawn: Vec<_> = b["floors"].as_array().unwrap().iter().filter(|f| f["overlay"]["url"] != "").map(|f| (format!("{map}-{}", f["id"]), f["vertical_space"] == 1 || f["floor_name_short"].as_str().unwrap().starts_with('L'))).collect();
                let id = format!("below-{}", b["id"]);
                let here: Vec<_> = charts.iter().filter(|c| c["area"] == id.as_str()).collect();
                assert_eq!(here.iter().map(|c| (c["id"].as_str().unwrap().to_string(), c["above"] == true)).collect::<Vec<_>>(), drawn);
                floors += here.len();
                let Some(a) = areas.get(id.as_str()) else { continue };
                assert!(a.0 != areas[a.1].0, "{} is called like what it lies in", a.0);
                let names: std::collections::BTreeSet<&str> = here.iter().map(|c| c["floor"].as_str().unwrap()).collect();
                assert!(names.len() == here.len() && (here.len() == 1 || names.iter().all(|n| n.chars().count() > 1)), "{names:?}");
            }
        }
        // Each cave with a mouth has a door on the ground, onto one of its floors.
        let (lamps, links) = (list("lamps"), list("links"));
        assert!(lamps.len() == links.len() && links.iter().all(|l| charts.iter().any(|c| c["id"] == l["to"])) && lamps.iter().all(|l| charts.iter().any(|c| c["id"] == l["chart"])));
        println!("{floors} floors, {} above; {} doors, {} of them from the ground; no floor {}", charts.iter().filter(|c| c["above"] == true).count(), lamps.len(), lamps.iter().filter(|l| !l["chart"].as_str().unwrap().contains('-')).count(), places.iter().filter(|p| p["lies"] == "below").count());
    }
}
