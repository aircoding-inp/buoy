//! 《原神》: the official map. A pixel of its finest pictures is a metre, and so are the coordinates of the places, x to the east and
//! y to the south, from an origin that each map has of its own.
use minimap::buoy::{Corner, Settings, json};
use minimap::map::Places;
use minimap::{Arrow, Chart, Grid, Look, Made, Open};
use serde::Deserialize;
use std::collections::HashMap;

struct Genshin;
minimap::game!(Genshin);

const TILE: i32 = 256;
/// The pictures come in halves: how often halved the small map is, and the large one.
const SMALL: i32 = 3;
const LARGE: i32 = 1;
/// Which maps have places, as places.txt fetches them.
const MAPS: [i64; 7] = [2, 7, 9, 34, 36, 37, 40];
/// The countries by the number the places give; the maps besides the first are areas of their own.
const AREAS: [(i64, &str); 8] = [(1, "蒙德"), (2, "璃月"), (3, "稻妻"), (4, "须弥"), (8, "枫丹"), (11, "纳塔"), (13, "挪德卡莱"), (16, "至冬")];
/// Of the many puzzles that give a chest these are kinds of their own, all others are one.
const PUZZLES: i64 = 186;
/// Where the minimap shows a third of what it does elsewhere.
const TOWNS: [&str; 13] = ["蒙德城", "璃月港", "稻妻城", "须弥城", "奥摩斯港", "枫丹廷", "白淞镇", "圣火竞技场", "那夏镇", "「大枢纽」", "贝洛沃迪港", "至冬堡", "至冬宫"];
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
#[derive(Deserialize)]
struct Floors { list: Vec<Below> }
#[derive(Deserialize)]
struct Below { floors: Vec<Floor> }
#[derive(Deserialize)]
struct Floor { id: i64, floor_name: String }
/// Names on the map, each with the corners of what it is the name of.
#[derive(Deserialize)]
struct Names { list: Vec<Name> }
#[derive(Deserialize)]
struct Name { name: String, #[serde(default)] children: Vec<Name>, l_x: f64, l_y: f64, r_x: f64, r_y: f64 }
#[derive(Deserialize)]
struct Points { point_list: Vec<Point> }
#[derive(Deserialize)]
struct Point { id: i64, label_id: i64, x_pos: f64, y_pos: f64, #[serde(default)] area_id: i64, point_group: Option<On> }
#[derive(Deserialize)]
struct On { floor_id: i64 }

impl minimap::Game for Genshin {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(224.0, 167.0)], outer: 122.0, inner: 28.0,
        // In the open, in a town, below ground.
        metres: &[1.26, 0.41, 0.67], first: 3,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r < 130 && g >= 170 && b >= 215, reach: 28.0, size: (120.0, 900.0) },
        open: Open { part: [-1060.0, -560.0, 2240.0, 1120.0], metres: (0.29, 2.1), ground: None },
    };
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "https://uploadstatic.mihoyo.com/"), ("icons-new.txt", "https://act-upload.mihoyo.com/")];

    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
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
        for id in [13, 4, PUZZLES] {
            let Some(g) = tree.tree.iter().find(|g| g.id == id) else { continue };
            for k in g.children.iter().filter(|k| id != PUZZLES || OWN.contains(&k.id)) { all.kind(&k.id.to_string(), &k.name, &g.name, &k.icon, false); }
            if id == PUZZLES { all.kind("puzzle", "其他解谜", &g.name, "", false); }
        }
        let floors: Floors = data("floors.json", file("floors.json")?)?;
        let floors: HashMap<i64, String> = floors.list.into_iter().flat_map(|b| b.floors).map(|f| (f.id, f.floor_name)).collect();

        let names: Names = data("names.json", file("names.json")?)?;
        let names: Vec<Name> = names.list.into_iter().flat_map(|n| n.children).collect();
        let size = |n: &Name| (n.r_x - n.l_x) * (n.r_y - n.l_y);

        let mut charts = vec![];
        for map in MAPS {
            let Some((name, d)) = known.get(&map) else { continue };
            let Some(mut chart) = chart(map, d) else { continue };
            // The corners are those of the name, and the streets go a little further.
            if map == 2 { chart.spots = names.iter().filter(|n| TOWNS.contains(&n.name.as_str())).map(|n| [n.l_x - 100.0, n.l_y - 100.0, n.r_x + 100.0, n.r_y + 100.0]).collect(); }
            charts.push(chart);
            let (map, name) = (map.to_string(), name.split('·').next().unwrap_or(name));
            // Only the first map has countries.
            if map != "2" { all.area(&format!("map-{map}"), name); }
            let f = format!("places-{map}.json");
            let points: Points = data(&f, file(&f)?)?;
            for p in points.point_list {
                let Some((g, k)) = kinds.get(&p.label_id) else { continue };
                let area = if map != "2" { format!("map-{map}") } else if AREAS.iter().any(|a| a.0 == p.area_id) { p.area_id.to_string() } else { all.area("other", "其他"); "other".into() };
                let floor = p.point_group.as_ref().and_then(|g| floors.get(&g.floor_id)).map_or("", String::as_str);
                let near = names.iter().filter(|n| map == "2" && (n.l_x..n.r_x).contains(&p.x_pos) && (n.l_y..n.r_y).contains(&p.y_pos)).min_by(|a, b| size(a).total_cmp(&size(b)));
                let at = if floor.is_empty() { near.map_or("", |n| &n.name) } else { floor };
                let own = g.id != PUZZLES || OWN.contains(&p.label_id);
                all.place(&p.id.to_string(), &if own { p.label_id.to_string() } else { "puzzle".into() }, if own { "" } else { &k.name }, &area, &map, p.x_pos, p.y_pos, None, at, "");
            }
        }
        Ok(all.made(charts))
    }
}

fn chart(map: i64, d: &Detail) -> Option<Chart> {
    let (&[left, top], &[x, y], &[w, h]) = (&d.padding[..], &d.origin[..], &d.original_map_size[..]) else { return None };
    let grid = |halved: i32| {
        // A map may not have been halved so often; then its pictures are laid smaller.
        let has = halved.min(-d.min_zoom);
        let (wide, zoom) = (TILE << has, if has == 0 { "P0".into() } else { format!("N{has}") });
        let range = |from: i32, size: i32| from / wide..(from + size + wide - 1) / wide;
        let tiles: Vec<_> = range(top, h).flat_map(|j| range(left, w).map(move |i| (i, j))).map(|(i, j)| (i, j, format!("{map}-{}-{zoom}-{i}_{j}.webp", &d.map_version[..8.min(d.map_version.len())]), format!("{map}/{}/{i}_{j}_{zoom}.webp", d.map_version))).collect();
        let own = (1 << (halved - has)) as f64;
        Grid::of(&tiles, (TILE >> (halved - has)) as u32, (1 << halved) as f64, -x as f64, -y as f64, own)
    };
    Some(Chart { id: map.to_string(), floor: String::new(), small: grid(SMALL)?, large: Some(grid(LARGE)?), ..Chart::default() })
}
