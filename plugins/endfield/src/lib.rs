//! 《明日方舟：终末地》: the official map, whose places and pictures are in the game's own units: a metre each, x to the east, z to
//! the north.
use minimap::buoy::{Corner, Settings, json::{self, Value}};
use minimap::map::Places;
use minimap::{Arrow, Chart, Grid, Look, Made, Open};
use std::collections::HashMap;

struct Endfield;
minimap::game!(Endfield);

/// The pictures there are: map, version, zoom, then the places of the tiles, 256 pixels each. At zoom 2 a pixel is a metre.
const TILES: &str = include_str!("tiles.txt");
const TILE: u32 = 256;
/// What the player collects, by name, for the game has several of one name; the group, and whether it grows again.
const KINDS: &[(&str, &[&str], bool)] = &[
    ("宝箱", &["储藏箱I", "储藏箱II", "储藏箱III", "储藏箱IV", "锁闭储藏箱", "装备模板箱"], false),
    ("收集物", &["醚质", "塔晶", "维修灵感点", "协议采录桩", "Delta型机器人"], false),
    ("档案", &["见闻辑录", "音像存档"], false),
    ("采集物", &["赤铜矿", "燎石", "武陵石", "轻黯石", "中黯石", "重黯石", "纯晶多齿叶", "至晶多齿叶", "晶化多齿叶", "受蚀玉化叶", "红柱状菌", "轻红柱状菌", "中红柱状菌", "重红柱状菌", "血菌", "星门菌", "琼叶参", "岩天使叶", "萤壳虫", "灼壳虫"], true),
];

impl minimap::Game for Endfield {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(216.0, 222.0)], outer: 90.0, inner: 24.0,
        metres: &[2.0 / 3.0], first: 1,
        sign: |[r, g, b]| r.min(g).min(b) >= 235 || r.max(g).max(b) - r.min(g).min(b) >= 90,
        left: 0.0, light: minimap::light, lines: None,
        // Two yellow rings; the opened map has a white bar with writing there.
        arrow: Arrow { is: |[r, g, b]| r.min(g).min(b) >= 215, reach: 24.0, size: (90.0, 700.0), within: Some(|[r, g, b]| r >= 120 && g >= 105 && r.min(g) - b >= 50) },
        open: Open { part: [-900.0, -560.0, 1840.0, 1080.0], beside: None, metres: (0.085, 0.72), ground: None },
    };

    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "https://bbs.hycdn.cn/")];

    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let read = |f: &str| json::from_slice::<Value>(&file(f)?).map_err(|e| format!("{f}: {e}"));
        let mut all = Places::default();
        let tree = read("tree.json")?;
        // Of each level its name, of each region below or above ground too.
        let mut regions = HashMap::new();
        let list = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
        for m in list(&tree["data"], "maps") { for l in list(&m, "levels") {
            let (Some(id), Some(name)) = (l["id"].as_str(), l["name"].as_str()) else { continue };
            all.area(id, name);
            for s in list(&l, "regionSets") { for r in list(&s, "regions") { if let (Some(i), Some(n)) = (r["id"].as_i64(), r["name"].as_str()) { regions.insert(i, n.to_string()); } } }
        } }
        let charts = charts();
        for map in ["map01", "map02"] {
            let v = read(&format!("{map}.json"))?;
            let kinds: HashMap<&str, &Value> = v["data"]["markTemplates"].as_array().into_iter().flatten().filter_map(|t| Some((t["id"].as_str()?, t))).collect();
            // In the order of the table, not as the marks come.
            for (group, names, again) in KINDS { for n in *names { if let Some(t) = kinds.values().filter(|t| t["name"] == *n).min_by_key(|t| t["id"].as_str()) { all.kind(n, n, group, t["pic"].as_str().unwrap_or(""), *again); } } }
            for m in v["data"]["marks"].as_array().into_iter().flatten() {
                let Some(t) = m["templateId"].as_str().and_then(|t| kinds.get(t)) else { continue };
                let name = t["name"].as_str().unwrap_or("").trim();
                if !KINDS.iter().any(|k| k.1.contains(&name)) { continue }
                let (level, p) = (m["levelId"].as_str().unwrap_or(""), &m["pos"]);
                // Some small places have pictures and coordinates of their own.
                let chart = charts.iter().map(|c| c.id.as_str()).find(|c| *c == level).unwrap_or(map);
                let (Some(id), Some(x), Some(z)) = (m["id"].as_str(), p["x"].as_f64(), p["z"].as_f64()) else { continue };
                let at = m["regionId"].as_i64().and_then(|r| regions.get(&r)).map_or("", String::as_str);
                all.place(id, name, "", level, chart, x, -z, p["y"].as_f64(), at, "");
            }
        }
        Ok(all.made(charts))
    }
}

fn charts() -> Vec<Chart> {
    let mut grids: Vec<(&str, u32, Grid)> = TILES.lines().filter_map(|l| {
        let mut w = l.split(' ');
        let (map, version, zoom) = (w.next()?, w.next()?.trim_start_matches('-'), w.next()?.parse::<u32>().ok()?);
        let tiles: Vec<_> = w.filter_map(|t| { let (x, y) = t.split_once(',')?; Some((x.parse().ok()?, y.parse().ok()?, format!("{map}{version}-{zoom}-{x}_{y}.png"), format!("tile{version}/{map}/{zoom}/{x}_{y}.png"))) }).collect();
        Some((map, zoom, Grid::of(&tiles, TILE, 4.0 / (1 << zoom) as f64, 0.0, 0.0, 1.0)?))
    }).collect();
    let mut all = vec![];
    while let Some(i) = grids.iter().position(|g| g.1 == 1) {
        let (map, _, small) = grids.remove(i);
        let large = grids.iter().position(|g| g.0 == map && g.1 == 2).map(|i| grids.remove(i).2);
        all.push(Chart { id: map.into(), floor: String::new(), small, large, ..Chart::default() });
    }
    all
}
