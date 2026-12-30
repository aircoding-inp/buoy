//! 《明日方舟：终末地》: the official map, whose places and pictures are in the game's own units: a metre each, x to the east, z to
//! the north.
mod counts;
mod floors;
mod valley;
use minimap::buoy::{Corner, Settings, capture, json::{self, Value}};
use minimap::map::{Place, Places};
use minimap::heights::Heights;
use minimap::{Arrow, Chart, Count, Grid, Look, Made, Open, See, Shown, Tile, Told};
use std::collections::{BTreeMap, HashMap};

/// How many there are in each level of the kinds that the opened map counts, and on which chart the level lies.
#[derive(Default)]
struct Endfield { levels: Vec<Level> }
struct Level { id: String, chart: String, all: Vec<u32> }
minimap::game!(Endfield);

/// The pictures there are: map, version, zoom, then the places of the tiles, 256 pixels each. At zoom 2 a pixel is a metre.
const TILES: &str = include_str!("tiles.txt");
const TILE: u32 = 256;
/// How bright the minimap is where nothing is drawn.
const DARK: u8 = 8;
const MAPS: [&str; 2] = ["map01", "map02"];
/// What the player collects, by name, for the game has several of one name; the group, and whether it grows again.
const KINDS: &[(&str, &[&str], bool)] = &[
    ("宝箱", &["储藏箱I", "储藏箱II", "储藏箱III", "储藏箱IV", "锁闭储藏箱", "装备模板箱"], false),
    ("收集物", &["醚质", "塔晶", "维修灵感点", "协议采录桩", "Delta型机器人", "健谈的蘑菇", "待回收物品"], false),
    ("档案", &["见闻辑录", "音像存档"], false),
    ("稀有采集物", &["轻红柱状菌", "中红柱状菌", "重红柱状菌", "血菌", "星门菌", "塔罗斯菌", "晶化多齿叶", "纯晶多齿叶", "至晶多齿叶", "受蚀玉化叶", "岩天使叶", "红矛叶"], true),
    ("稀有矿物", &["轻黯石", "中黯石", "重黯石", "燎石", "武陵石", "协议纹石"], true),
    ("一般采集物", &["琼叶参", "萤壳虫", "灼壳虫", "食材箱", "荞花", "映火荞花", "柑实", "黯银柑实", "砂叶", "酮化灌木", "锦草", "蓬茸锦草", "芽针", "荆刺芽针", "灰芦麦", "苦叶椒", "金石稻"], true),
    ("矿点", &["赤铜矿", "源矿矿点", "蓝铁矿矿点", "紫晶矿矿点"], true),
];
/// They grow everywhere and always again: only who wants them sees them.
const ASIDE: [&str; 2] = ["一般采集物", "矿点"];
/// The rings of the opened map, in their order, and what each counts.
const RINGS: [&[&str]; 6] = [&["醚质"], &["储藏箱I", "储藏箱II", "储藏箱III", "储藏箱IV", "锁闭储藏箱"], &["维修灵感点"], &["协议采录桩"], &["装备模板箱"], &["塔晶"]];
/// Of some kinds the official map has several sorts, by the number of their template; what is special about all of that sort.
const TIPS: &[(&str, &str)] = &[
    ("3df8c83ae1232628efc1c0a0da814b3c", "会移动或隐形，先扫描"),
    ("9c7252a186b833b68b74ab8ddd8a6e61", "会移动或隐形，先扫描"),
    ("b54d5060cf4e0ebe015494c943eb0acc", "会移动或隐形，先扫描"),
    ("6de64a17", "先触碰附近的三个棱柱"),
];
const ENTRANCE: &str = "分层入口";
/// It floats, so it says nothing of the ground. So far around a place the ground is looked at, and by so much it has to lie higher or lower, in metres.
const AETHER: &str = "醚质";
const AROUND: f64 = 25.0;
const HIGH: f64 = 6.0;
/// The nearest name on the map says where something is, if it is no further than this, in metres.
const NEAR: f64 = 120.0;

impl minimap::Game for Endfield {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(216.0, 222.0, 1.0)], outer: 90.0, inner: 24.0,
        metres: &[2.0 / 3.0], first: 1,
        sign: |[r, g, b]| r.min(g).min(b) >= 235 || r.max(g).max(b) - r.min(g).min(b) >= 90,
        left: 0.0, light: minimap::light, lines: None,
        // Two yellow rings; the opened map has a white bar with writing there.
        arrow: Arrow { is: |[r, g, b]| r.min(g).min(b) >= 215, reach: 24.0, size: (90.0, 700.0), within: Some(|[r, g, b]| r >= 120 && g >= 105 && r.min(g) - b >= 50) },
        open: Open { part: [-900.0, -560.0, 1840.0, 1080.0], beside: None, metres: (0.085, 0.72), ground: None },
    };

    const PHONE: &'static [(f32, f32, f32)] = &[(270.0, 260.0, 1.25)];
    const OPEN_GAPS: bool = true;
    /// Measured over 198 pictures of a phone: the patch lies towards the tail.
    const LEANS: f32 = -2.8;
    const SMALL: &'static [(&'static str, &'static str)] = &[("small.txt", ""), ("valley.txt", valley::FROM)];
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "https://bbs.hycdn.cn/")];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let read = |f: &str| json::from_slice::<Value>(&file(f)?).map_err(|e| format!("{f}: {e}"));
        let list = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
        let name = |v: &Value| v["name"].as_str().unwrap_or("").trim().to_string();
        let mut all = Places::default();
        let mut charts = charts();
        let grounds: Vec<String> = charts.iter().map(|c| c.id.clone()).collect();
        let ground = |map: &str, level: &str| grounds.iter().find(|g| *g == level).cloned().unwrap_or(map.into());
        // The floors by their number, those that lie above each other by that of their set; and the names on the map, of each level.
        let (mut regions, mut sets, mut spots) = (HashMap::new(), HashMap::new(), HashMap::<String, Vec<(f64, f64, String)>>::new());
        for m in list(&read("tree.json")?["data"], "maps") {
            let map = m["id"].as_str().unwrap_or("");
            for c in charts.iter_mut().filter(|c| c.id == map) { c.name = name(&m); }
            for l in list(&m, "levels") {
                let Some(level) = l["id"].as_str() else { continue };
                for c in charts.iter_mut().filter(|c| c.id == level && map != level) { c.name = name(&l); }
                all.area(level, &name(&l));
                spots.insert(level.into(), list(&l, "subLevels").iter().filter_map(|s| Some((s["pos"]["x"].as_f64()?, -s["pos"]["y"].as_f64()?, name(s)))).collect());
                for s in list(&l, "regionSets") {
                    let Some(set) = s["id"].as_str() else { continue };
                    let mut within: Vec<(i64, i64, String)> = list(&s, "regions").iter().filter_map(|r| Some((r["tierIndex"].as_i64()?, r["id"].as_i64()?, name(r)))).collect();
                    within.sort_by_key(|r| -r.0);
                    let on = ground(map, level);
                    let below = charts.iter().position(|c| c.id == on);
                    let area = format!("{level}-{set}");
                    let (called, names) = floors::names(set, &name(&l), &within.iter().map(|r| r.2.as_str()).collect::<Vec<_>>());
                    let mut drawn = false;
                    for ((_, id, own), floor) in within.iter().zip(names) {
                        let made = below.and_then(|b| floors::chart(*id, &charts[b], &area, &floor));
                        regions.insert(*id, made.as_ref().map(|c| (c.id.clone(), area.clone())).ok_or(own.clone()));
                        drawn |= made.is_some();
                        charts.extend(made);
                    }
                    if drawn { all.area_in(&area, &called, level); sets.insert(set.to_string(), area); }
                }
            }
        }
        let mut count: BTreeMap<String, Level> = BTreeMap::new();
        for map in MAPS {
            let v = read(&format!("{map}.json"))?;
            let kinds: HashMap<&str, (String, &Value)> = v["data"]["markTemplates"].as_array().into_iter().flatten().filter_map(|t| Some((t["id"].as_str()?, (name(t), t)))).collect();
            // In the order of the table, not as the marks come.
            for (group, names, again) in KINDS { for n in *names { if let Some((_, t)) = kinds.values().filter(|t| t.0 == *n).min_by_key(|t| t.1["id"].as_str()) { all.kind(n, n, group, t["pic"].as_str().unwrap_or(""), *again); if ASIDE.contains(group) { all.aside(n); } } } }
            if map == MAPS[0] { valley::places(&mut all, kinds.values().find(|t| t.0 == "储藏箱I").and_then(|t| t.1["pic"].as_str()).unwrap_or("")); }
            let on_floor = |m: &Value, level: &str| match m["regionId"].as_i64().and_then(|r| regions.get(&r)) { Some(Ok((chart, _))) => chart.clone(), _ => ground(map, level) };
            let mut heights = Heights::new(AROUND, HIGH);
            for m in v["data"]["marks"].as_array().into_iter().flatten() {
                let (Some((kind, _)), p) = (m["templateId"].as_str().and_then(|t| kinds.get(t)), &m["pos"]) else { continue };
                if [ENTRANCE, AETHER].contains(&kind.as_str()) { continue }
                if let (Some(x), Some(z), Some(y)) = (p["x"].as_f64(), p["z"].as_f64(), p["y"].as_f64()) { heights.add(&on_floor(m, m["levelId"].as_str().unwrap_or("")), x, -z, y); }
            }
            for m in v["data"]["marks"].as_array().into_iter().flatten() {
                let Some(template) = m["templateId"].as_str() else { continue };
                let Some((kind, _)) = kinds.get(template) else { continue };
                let (level, p) = (m["levelId"].as_str().unwrap_or(""), &m["pos"]);
                let (Some(id), Some(x), Some(z)) = (m["id"].as_str(), p["x"].as_f64(), p["z"].as_f64()) else { continue };
                let (x, y, on) = (x, -z, ground(map, level));
                if kind == ENTRANCE {
                    if let Some(to) = m["targetRegionId"].as_i64().and_then(|s| sets.get(&s.to_string())) { all.entrance(id, &on, x, y, to, "", ""); }
                    continue
                }
                if !KINDS.iter().any(|k| k.1.contains(&kind.as_str())) { continue }
                let near = || spots.get(level).into_iter().flatten().map(|s| ((s.0 - x).hypot(s.1 - y), &s.2)).filter(|s| s.0 <= NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map_or("", |s| s.1);
                let (chart, area, at) = match m["regionId"].as_i64().and_then(|r| regions.get(&r)) {
                    Some(Ok((chart, area))) => (chart.as_str(), area.as_str(), ""),
                    Some(Err(name)) if !name.is_empty() => (on.as_str(), level, name.as_str()),
                    _ => (on.as_str(), level, near()),
                };
                let tip = TIPS.iter().find(|t| template.starts_with(t.0)).map_or("", |t| t.1);
                let high = p["y"].as_f64().and_then(|h| heights.said(chart, x, y, h));
                let at = [at, high.as_deref().unwrap_or("")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                if all.place(Place { id, kind, area, chart, x, y, z: p["y"].as_f64(), at: &at, tip, ..Place::default() }) && let Some(i) = RINGS.iter().position(|r| r.contains(&kind.as_str())) {
                    count.entry(level.into()).or_insert_with(|| Level { id: level.into(), chart: on.clone(), all: vec![0; RINGS.len()] }).all[i] += 1;
                }
            }
        }
        self.levels = count.into_values().collect();
        charts.extend(valley::charts(charts[0].small.per, charts[0].small.ground).collect::<Vec<_>>());
        Ok(all.made(charts))
    }

    fn opened(&mut self, shown: Option<&Shown>, _: &See) -> Told {
        let Some(shown) = shown else { return Told::default() };
        let here: Vec<&Level> = self.levels.iter().filter(|l| l.chart == shown.chart || floors::below(shown.chart) == Some(&l.chart)).collect();
        let counted = capture::look(counts::AREA).and_then(|f| counts::read(&f, &here.iter().map(|l| l.all.clone()).collect::<Vec<_>>()));
        let Some((i, got)) = counted else { return Told::default() };
        let level = here[i];
        let rings = RINGS.iter().zip(&level.all).filter(|r| *r.1 > 0);
        Told { counts: rings.zip(got).map(|((kinds, all), got)| Count { area: level.id.clone(), kinds: kinds.iter().map(|k| k.to_string()).collect(), got, all: *all }).collect(), ..Told::default() }
    }
}

fn charts() -> Vec<Chart> {
    let mut grids: Vec<(&str, u32, Grid)> = TILES.lines().filter_map(|l| {
        let mut w = l.split(' ');
        let (map, version, zoom) = (w.next()?, w.next()?.trim_start_matches('-'), w.next()?.parse::<u32>().ok()?);
        let tiles: Vec<_> = w.filter_map(|t| { let (x, y) = t.split_once(',')?; Some((x.parse().ok()?, y.parse().ok()?, format!("{map}{version}-{zoom}-{x}_{y}.png"), format!("tile{version}/{map}/{zoom}/{x}_{y}.png"))) }).collect();
        Some((map, zoom, Grid { ground: Some(DARK), ..Grid::of(&tiles, TILE, 4.0 / (1 << zoom) as f64, 0.0, 0.0, 1.0)? }))
    }).collect();
    let mut all = vec![];
    while let Some(i) = grids.iter().position(|g| g.1 == 1) {
        let (map, _, small) = grids.remove(i);
        let large = grids.iter().position(|g| g.0 == map && g.1 == 2).map(|i| grids.remove(i).2);
        let fine = large.as_ref().map(finer);
        all.push(Chart { aerial: true, id: map.into(), small, large, fine, ..Chart::default() });
    }
    all
}

/// The same map four times as fine, as fine as there is: 4 by 4 tiles for each of these.
fn finer(g: &Grid) -> Grid {
    let tiles = g.tiles.iter().flat_map(|t| (0..16).filter_map(|n| {
        // tile/map01/2/-1_3.png
        let (path, place) = t.address.strip_suffix(".png")?.rsplit_once('/')?;
        let (map, (x, y)) = (path.strip_suffix("/2")?, place.split_once('_')?);
        let of = |v: &str, more: i32| v.parse::<i32>().ok().map(|v| v * 4 + more);
        let (x, y) = (of(x, n % 4)?, of(y, n / 4)?);
        let start = t.name.split_once("-2-")?.0;
        let wide = t.wide as i32;
        Some(Tile { name: format!("{start}-4-{x}_{y}.png"), address: format!("{map}/4/{x}_{y}.png"), at: (t.at.0 * 4 + n % 4 * wide, t.at.1 * 4 + n / 4 * wide), ..t.clone() })
    }).collect::<Vec<_>>()).collect();
    Grid { size: (g.size.0 * 4, g.size.1 * 4), per: g.per / 4.0, tiles, ..g.clone() }
}
