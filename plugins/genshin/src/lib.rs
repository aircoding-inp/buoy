//! 《原神》: the official map. A pixel of its finest pictures is a metre, and so are the coordinates of the places, x to the east and
//! y to the south, from an origin that each map has of its own.
mod floors;
mod photos;
mod picked;
mod rewards;
mod said;
mod star;
use minimap::buoy::capture::{self, Format};
use minimap::buoy::{Area, Corner, Cut, Settings, json, log, store, touch};
use minimap::map::{Place, Places, Tile};
use floors::{Floor, Floors, Way};
use minimap::{Arrow, Chart, Clue, Game, Grid, Look, Made, Open, See, Told};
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
const CHESTS: i64 = 13;
const PRECIOUS: i64 = 4;
/// Of the many puzzles that give a chest these are kinds of their own, all others are one.
const PUZZLES: i64 = 186;
/// Mouths of caves, and the ways from one floor to another.
const WAYS: [i64; 5] = [410, 521, 488, 489, 490];
/// Where one can travel to at once: statues, waypoints, domains and the two camps. Kept as a list of its own for the planning of a route.
const TRAVEL: [i64; 5] = [2, 3, 154, 518, 693];
const TRAVELS: &str = "travel.json";
/// How the names of the boxes with a little money end that lie about everywhere, in every country another kind.
const STASH: &str = "藏物箱";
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
const OWN: [i64; 10] = [18, 64, 77, 70, 79, 75, 69, 71, 72, 148];

#[derive(Deserialize)]
struct Reply<T> { retcode: i64, message: String, data: Option<T> }
#[derive(Deserialize)]
struct Maps { all_map_list: Vec<Map> }
#[derive(Deserialize)]
struct Map { id: i64, name: String, #[serde(default)] children: Vec<Map>, detail_v2: Option<Detail> }
#[derive(Deserialize)]
struct Detail { padding: Vec<i32>, origin: Vec<i32>, map_version: String, min_zoom: i32, original_map_size: Vec<i32> }
#[derive(Deserialize)]
struct Kinds { tree: Vec<Kind> }
#[derive(Deserialize)]
struct Kind { id: i64, name: String, #[serde(default)] icon: String, #[serde(default)] children: Vec<Kind> }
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
/// Of a place's own page: what is said there. It is in one file with all the others, a line for each.
#[derive(Deserialize)]
struct Said { #[serde(default)] content: String }

impl Name {
    fn size(&self) -> f64 { (self.r_x - self.l_x) * (self.r_y - self.l_y) }
    fn has(&self, x: f64, y: f64) -> bool { (self.l_x..self.r_x).contains(&x) && (self.l_y..self.r_y).contains(&y) }
    /// How far outside of it, and how far from its middle for its size: the corners are only roughly those of the place.
    fn off(&self, x: f64, y: f64) -> (f64, f64) {
        let out = |v: f64, from: f64, to: f64| (from - v).max(v - to).max(0.0);
        let mid = |v: f64, from: f64, to: f64| ((v - (from + to) / 2.0) / (to - from).max(1.0)).powi(2);
        (out(x, self.l_x, self.r_x).hypot(out(y, self.l_y, self.r_y)), mid(x, self.l_x, self.r_x) + mid(y, self.l_y, self.r_y))
    }
}

/// What is said of these places.
fn said(mut b: &[u8], of: &std::collections::HashSet<i64>) -> HashMap<i64, String> {
    let mut all = HashMap::new();
    // Most of it is of kinds that are not collected here, and it is long: only the numbers are looked at.
    loop {
        let from = b;
        let Ok(n @ 1..) = b.skip_until(b'\n') else { return all };
        let line = &from[..n];
        let Some(digits) = line.strip_prefix(br#"{"pointId":"#) else { continue };
        let id = digits.iter().take_while(|c| c.is_ascii_digit()).fold(0, |n, c| n * 10 + (c - b'0') as i64);
        if !of.contains(&id) { continue }
        if let Ok(s) = json::from_slice::<Said>(line.trim_ascii_end().strip_suffix(b",").unwrap_or(line)) && !s.content.is_empty() { all.insert(id, s.content); }
    }
}

impl Game for Genshin {
    const LOOK: Look = Look {
        corner: Corner::TopLeft,
        // With keys, and with a controller.
        at: &[(224.0, 167.0, 1.0), (276.7, 182.7, 0.835)],
        outer: 122.0, inner: 28.0,
        metres: &METRES, first: 3,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        left: 0.0, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r < 130 && g >= 170 && b >= 215, reach: 28.0, size: (120.0, 900.0), within: None },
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
        let mut kinds = HashMap::new();
        let tree: Kinds = data("kinds.json", file("kinds.json")?)?;
        for g in &tree.tree { for k in &g.children { kinds.insert(k.id, (g, k)); } }
        for id in [CHESTS, PRECIOUS, PUZZLES] {
            let Some(g) = tree.tree.iter().find(|g| g.id == id) else { continue };
            for k in g.children.iter().filter(|k| id != PUZZLES || OWN.contains(&k.id)) { all.kind(&k.id.to_string(), &k.name, &g.name, &k.icon, false); }
            if id == PUZZLES { all.kind("puzzle", "其他解谜", &g.name, "", false); }
        }
        if let Some((_, k)) = kinds.values().filter(|(_, k)| k.name.ends_with(STASH)).min_by_key(|(_, k)| k.id) { all.kind("stash", STASH, STASH, &k.icon, false); }
        let names: Names = data("names.json", file("names.json")?)?;
        for n in &names.list { all.area_in(&format!("name-{}", n.id), &n.name, &AREAS.iter().find(|a| a.0 == n.area_id).map_or(String::new(), |a| a.0.to_string())); }
        let mut rewards = rewards::rewards();
        let mut travel = vec![];

        let (mut charts, mut halls) = (vec![], vec![]);
        for (map, metres, country) in MAPS {
            let Some((name, d)) = known.get(&map) else { continue };
            let Some(chart) = chart(map, d, metres) else { continue };
            let chart = Chart { name: name.split('·').next().unwrap_or(name).into(), world: map.to_string(), ..chart };
            // Only the first map has countries.
            if map != WORLD { all.area_in(&format!("map-{map}"), name, &country.to_string()); }
            let f = format!("places-{map}.json");
            let points: Points = data(&f, file(&f)?)?;
            let ways: Vec<Point> = points.point_list.iter().filter(|p| WAYS.contains(&p.label_id)).cloned().collect();
            let stops: Vec<Point> = points.point_list.iter().filter(|p| TRAVEL.contains(&p.label_id)).cloned().collect();
            let points: Vec<_> = points.point_list.into_iter().filter_map(|p| {
                let (g, k) = kinds.get(&p.label_id)?;
                let kind = match g.id { CHESTS | PRECIOUS => p.label_id.to_string(), PUZZLES if OWN.contains(&p.label_id) => p.label_id.to_string(), PUZZLES => "puzzle".into(), _ if k.name.ends_with(STASH) => "stash".into(), _ => return None };
                let of = rewards.remove(&p.id).unwrap_or(Some((1, vec![])))?;
                Some((p, kind, &k.name, of))
            }).collect();
            // The work of others, and not there at every start: without it he hears less, and that is all.
            let ids = points.iter().map(|p| p.0.id).chain(ways.iter().map(|w| w.id)).collect();
            let mut said = file(&format!("said-{map}.json")).map(|b| said(&b, &ids)).unwrap_or_default();
            let region = |country: Option<i64>, x: f64, y: f64| names.list.iter().filter(|n| map == WORLD && country.is_none_or(|c| c == n.area_id)).min_by(|a, b| a.off(x, y).partial_cmp(&b.off(x, y)).unwrap_or(std::cmp::Ordering::Equal));

            let f = format!("floors-{map}.json");
            let below: Floors = data(&f, file(&f)?)?;
            let floors: HashMap<i64, &Floor> = below.list.iter().flat_map(|b| &b.floors).map(|f| (f.id, f)).collect();
            let chart_of = |p: &Point| p.point_group.as_ref().and_then(|g| floors.get(&g.floor_id)).filter(|f| f.drawn()).map_or(map.to_string(), |f| floors::chart(map, f.id));
            travel.extend(stops.iter().map(|p| json::json!({ "id": p.id, "kind": p.label_id, "chart": chart_of(p), "x": p.x_pos * metres, "y": p.y_pos * metres })));
            let ways = ways.into_iter().map(|w| (w.id, Way { x: w.x_pos, y: w.y_pos, kind: w.label_id, said: said.remove(&w.id).unwrap_or_default() })).collect();
            let around = |x: f64, y: f64| region(None, x, y).map_or((format!("map-{map}"), name.clone()), |n| (format!("name-{}", n.id), n.name.clone()));
            let on_top = floors::all(map, &below.list, &chart, &ways, around, &mut all, metres);
            charts.push(chart);
            halls.extend(on_top);

            for (p, kind, name, (chests, others)) in points {
                let (x, y) = (p.x_pos, p.y_pos);
                let region = region(Some(p.area_id), x, y);
                let area = match region { Some(n) => format!("name-{}", n.id), None if map != WORLD => format!("map-{map}"), None if AREAS.iter().any(|a| a.0 == p.area_id) => p.area_id.to_string(), None => { all.area("other", "其他"); "other".into() } };
                let floor = p.point_group.as_ref().and_then(|g| floors.get(&g.floor_id));
                let near = region.and_then(|n| n.children.iter().filter(|c| c.has(x, y)).min_by(|a, b| a.size().total_cmp(&b.size()))).map(|n| n.name.as_str());
                let deep = match p.icon_sign { 1 => Some("地下"), 2 => Some("水下"), 3 => Some("地下水中"), _ => None };
                let words = said.get(&p.id).map_or("", String::as_str);
                let at: Vec<&str> = near.into_iter().chain(floor.map(|f| f.floor_name.as_str()).or(deep)).chain(said::before(words)).collect();
                let id = p.id.to_string();
                let chart = chart_of(&p);
                if name.ends_with(OCULUS) { self.oculi.push(Oculus { id: id.clone(), map: map.to_string(), x: x * metres, y: y * metres }); }
                for o in others { all.same.insert(o.to_string(), id.clone()); }
                all.place(Place {
                    id: &id, kind: &kind, name: if ["puzzle", "stash"].contains(&kind.as_str()) { name } else { "" }, area: &area, chart: &chart, x: x * metres, y: y * metres,
                    at: &at.join(" · "), tip: &said::tip(words), photo: &u32::try_from(p.id).ok().and_then(photos::photo).unwrap_or_default(), count: chests, ..Place::default()
                });
            }
        }
        if cfg!(target_family = "wasm") && let Err(e) = store::set(TRAVELS, Some(json::json!({ "travel": travel }).to_string().as_bytes())) { log(&format!("{TRAVELS}: {e}")); }
        charts.extend(halls);
        Ok(all.made(charts))
    }
}

impl Genshin {
    /// Those whose star the minimap shows.
    fn stars(oculi: &[Oculus], see: &See) -> Vec<String> {
        let (area, forms) = if touch() { (PHONE_STARS, <Self as Game>::PHONE) } else { (STARS, <Self as Game>::LOOK.at) };
        let (Some(chart), Some(frame)) = (see.chart, capture::look(part(area, 1440.0))) else { return vec![] };
        let (w, h) = frame.size();
        let own = h as f32 / area[3];
        // So many pixels around this one of a picture 1440 high.
        let spot = |x: f32, y: f32, wide: f32| {
            let (x, y, side) = (((x - wide / 2.0 - area[0]) * own).round(), ((y - wide / 2.0 - area[1]) * own).round(), (wide * own).round() as u32);
            (x >= 0.0 && y >= 0.0 && x as u32 + side <= w && y as u32 + side <= h && side > 0).then(|| frame.read(Cut { x: x as u32, y: y as u32, w: side, h: side }, (star::SIDE as u32, star::SIDE as u32), Format::Rgba8))
        };
        let Arrow { is, size: (least, most), .. } = <Self as Game>::LOOK.arrow;
        let arrow = |x: f32, y: f32, size: f32| spot(x, y, star::WIDE * size).is_some_and(|px| {
            let n = px.chunks_exact(4).filter(|p| is([p[0] as i32, p[1] as i32, p[2] as i32])).count() as f32 * (star::WIDE / star::SIDE as f32).powi(2);
            (least..most).contains(&n)
        });
        let Some(&(x, y, size)) = forms.iter().find(|f| arrow(f.0, f.1, f.2)) else { return vec![] };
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

    /// The files as a player's PC fetches them; not in this repository.
    const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/原神/files/");

    #[test]
    fn the_official_map_is_read() {
        if !std::path::Path::new(FILES).is_dir() { return }
        let file = |f: &str| std::fs::read(format!("{FILES}{f}")).map_err(|e| e.to_string());
        let made = Genshin::default().read(&file, &Settings(vec![])).unwrap();
        let v: json::Value = json::from_str(&made.places).unwrap();
        let places = v["places"].as_array().unwrap();
        let areas: BTreeMap<&str, (&str, &str)> = v["areas"].as_array().unwrap().iter().map(|a| (a["id"].as_str().unwrap(), (a["name"].as_str().unwrap(), a["in"].as_str().unwrap_or("")))).collect();
        let groups: BTreeMap<&str, &str> = v["kinds"].as_array().unwrap().iter().map(|k| (k["id"].as_str().unwrap(), k["group"].as_str().unwrap())).collect();
        let (mut chests, mut regions) = (BTreeMap::new(), BTreeMap::new());
        let mut top = |id: &str| { let mut a = areas[id]; *regions.entry(a.0.to_string()).or_insert(0) += 1; while !a.1.is_empty() { a = areas[a.1]; } a.0.to_string() };
        for p in places {
            let country = top(p["area"].as_str().unwrap());
            if groups[p["kind"].as_str().unwrap()].contains("宝箱") { *chests.entry(country).or_insert(0) += p["count"].as_u64().unwrap_or(1); }
        }
        let with = |key: &str| places.iter().filter(|p| p[key].is_string()).count() * 1000 / places.len();
        println!("{} places, {} bytes; of 1000 a photo {}, a hint {}, words {}\n{chests:?}\n{regions:?}", places.len(), made.places.len(), with("photo"), with("tip"), with("at"));
        assert!(places.len() > 13_000 && with("photo") > 975 && with("tip") > 850);
        // Every country has a name, and what the achievements count lies a little below what is marked.
        assert!(chests.len() >= AREAS.len() && AREAS.iter().all(|a| chests[a.1] > 500));
    }
}
