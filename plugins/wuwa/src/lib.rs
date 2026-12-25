//! 《鸣潮》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; a tile of 1024 pixels
//! is 850 metres wide. Tiles are counted to the east and to the north, and the one at 0 begins a tile's width west of the middle.
use minimap::buoy::{Corner, Settings, json};
use minimap::map::Places;
use minimap::{Arrow, Chart, Grid, Look, Made, Open};
use serde::Deserialize;
use std::collections::BTreeMap;

struct Wuwa;
minimap::game!(Wuwa);

const TILE: f64 = 850.0;
/// Which maps have places, as places.txt fetches them.
const MAPS: [&str; 9] = ["8", "900", "902", "903", "905", "906", "909", "910", "912"];
/// The first is the open world: its areas are the countries, any other map is one of its own.
const WORLD: &str = "8";
/// The groups, by the number that the address of a kind's picture has. Of the puzzles those with a name for one of them only are left out.
const GROUPS: [(&str, &str, bool); 3] = [("61", "收集物", false), ("52", "探索", false), ("49", "采集物", true)];
const CHESTS: &str = "奇藏箱";
/// Nothing to be collected.
const NOT: [&str; 6] = ["分层入口", "贡多拉站台", "码头", "观景点", "隐秘入口", "静心座"];
/// So many of a kind there must be at least, or it is a task that is met but once.
const FEW: usize = 8;

#[derive(Deserialize)]
struct Reply<T> { code: i64, msg: String, data: Option<T> }
#[derive(Deserialize)]
struct Maps { state: Vec<Named>, country: Vec<Named> }
#[derive(Deserialize)]
struct Named { id: i64, name: String }
#[derive(Deserialize)]
struct Kind { #[serde(default)] icon: String, id: String, name: String, location: Vec<Location> }
#[derive(Deserialize)]
struct Location { id: String, x: f64, y: f64, #[serde(rename = "countryId", default)] country: Option<i64>, #[serde(default)] level: Option<String>, #[serde(default)] description: Option<String> }

impl minimap::Game for Wuwa {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(171.0, 160.0)], outer: 113.0, inner: 34.0,
        metres: &[0.664], first: 1,
        sign: |[r, g, b]| r.min(g).min(b) >= 200 || r - b >= 110 || (b >= 150 && b - r >= 60),
        light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r >= 200 && g >= 165 && r - b >= 60, reach: 30.0, size: (150.0, 1500.0) },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], metres: (0.33, 1.5), ground: None },
    };
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "")];

    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.code, r.msg))
        }
        let pictures: String = data("pictures.json", file("pictures.json")?)?;
        let tiles: BTreeMap<String, Vec<String>> = data("tiles.json", file("tiles.json")?)?;
        let maps: Maps = data("maps.json", file("maps.json")?)?;
        let mut all = Places::default();
        for c in &maps.country { all.area(&format!("country-{}", c.id), &c.name); }
        // A country with a map of its own as well is one area all the same.
        let country = |map: &str| maps.state.iter().find(|m| m.id.to_string() == map).and_then(|m| maps.country.iter().find(|c| c.name == m.name)).map(|c| format!("country-{}", c.id));
        for m in maps.state.iter().filter(|m| m.id.to_string() != WORLD && country(&m.id.to_string()).is_none()) { all.area(&m.id.to_string(), &m.name); }

        let (mut charts, mut kinds) = (vec![], vec![]);
        for map in MAPS {
            let Some(chart) = tiles.get(map).and_then(|t| chart(map, &pictures, t)) else { continue };
            let f = format!("places-{map}.json");
            let read: Vec<Kind> = json::from_slice(&file(&f)?).map_err(|e| format!("{f}: {e}"))?;
            // Much of it is not to be collected; it goes at once, for it is a lot.
            kinds.extend(read.into_iter().filter_map(|k| {
                let n = k.icon.split('/').nth(1).unwrap_or("");
                let g = GROUPS.iter().position(|g| g.0 == n && !NOT.contains(&k.name.as_str()))?;
                Some((g, map, k))
            }));
            charts.push(chart);
        }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for (_, _, k) in &kinds { *count.entry(k.id.clone()).or_default() += k.location.len(); }
        kinds.sort_by_key(|(g, _, k)| (*g, !k.name.contains(CHESTS), usize::MAX - count[&k.id]));
        for (g, map, k) in kinds {
            if count[&k.id] < FEW { continue }
            let (_, group, again) = GROUPS[g];
            all.kind(&k.id, &k.name, if k.name.contains(CHESTS) { "宝箱" } else { group }, &k.icon, again);
            let Some(on) = charts.iter().find(|c| c.id == map).map(|c| &c.small) else { continue };
            for l in k.location {
                let (x, y) = (l.x / 100.0, l.y / 100.0);
                // Some lie far outside of everything.
                let p = on.pixel(x, y);
                if on.within((p.x.max(0.0) as u32, p.y.max(0.0) as u32), (1, 1)).next().is_none() { continue }
                let area = if map == WORLD { format!("country-{}", l.country.unwrap_or(0)) } else { country(map).unwrap_or(map.to_string()) };
                if map == WORLD && !maps.country.iter().any(|c| Some(c.id) == l.country) { all.area(&area, "其他"); }
                let layer = if l.level.is_none_or(|l| l.is_empty() || l == "0") { "" } else { "分层区域" };
                let tip = l.description.unwrap_or_default();
                // What is said about who found it is no hint.
                let tip = if tip.contains("提供") || tip.chars().count() > 80 { "" } else { tip.trim() };
                all.place(&l.id, &k.id, "", &area, map, x, y, None, layer, tip);
            }
        }
        Ok(all.made(charts))
    }
}

fn chart(map: &str, pictures: &str, tiles: &[String]) -> Option<Chart> {
    let of: Vec<(i32, i32)> = tiles.iter().filter_map(|t| { let mut n = t.split('_').skip(1).map(|n| n.parse().ok()); Some((n.next()??, n.next()??)) }).collect();
    let grid = |size: &str, wide: u32, how: &str| {
        let tiles: Vec<_> = of.iter().map(|(i, j)| (*i, -*j, format!("{}-{map}_{i}_{j}-{size}.webp", &pictures[..6.min(pictures.len())]), format!("{pictures}/{map}/{map}_{i}_{j}.png?x-oss-process=image/{how}format,webp"))).collect();
        Grid::of(&tiles, wide, TILE / wide as f64, -TILE, 0.0, 1.0)
    };
    Some(Chart { id: map.into(), floor: String::new(), small: grid("s", 256, "resize,w_256/")?, large: grid("l", 1024, ""), ..Chart::default() })
}
