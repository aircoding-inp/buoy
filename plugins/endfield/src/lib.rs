//! 《明日方舟：终末地》: the official map, whose places and pictures are in the game's own units: a metre each, x to the east, z to
//! the north.
mod counts;
mod floors;
mod valley;
use minimap::buoy::{Corner, Settings, capture, json::{self, Value}, log};
use minimap::map::{Place, Places};
use minimap::heights::Heights;
use minimap::{Arrow, Chart, Count, Grid, Lists, Look, Made, Open, See, Shape, Shown, Tile, Told};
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
/// Metres in a pixel of the small map.
const SMALL_PER: f64 = 2.0;
/// The source, and what of it every player fetches from the start. The places of a map that came later are asked for once its tree names it.
const SOURCE: &str = "https://zonai.skland.com/web/v1/game/endfield/";
const LISTED: &str = include_str!("../places.txt");
/// The ship has stations and nothing to collect: he is found on it, and it is no map to look at.
const SHIP: &str = "base01";
/// What the player collects, by name, for the game has several of one name; the group, and whether it grows again.
const KINDS: &[(&str, &[&str], bool)] = &[
    ("宝箱", &["储藏箱I", "储藏箱II", "储藏箱III", "储藏箱IV", "锁闭储藏箱", "装备模板箱"], false),
    ("收集物", &["醚质", "塔晶", "维修灵感点", "协议采录桩", "Delta型机器人", "健谈的蘑菇", "待回收物品"], false),
    ("档案", &["见闻辑录", "音像存档"], false),
    ("稀有采集物", &["轻红柱状菌", "中红柱状菌", "重红柱状菌", "血菌", "星门菌", "塔罗斯菌", "晶化多齿叶", "纯晶多齿叶", "至晶多齿叶", "受蚀玉化叶", "岩天使叶", "红矛叶"], true),
    ("稀有矿物", &["轻黯石", "中黯石", "重黯石", "燎石", "武陵石", "协议纹石"], true),
    ("一般采集物", &["琼叶参", "萤壳虫", "灼壳虫", "食材箱", "荞花", "映火荞花", "柑实", "黯银柑实", "砂叶", "酮化灌木", "锦草", "蓬茸锦草", "芽针", "荆刺芽针", "灰芦麦", "苦叶椒", "金石稻"], true),
    ("矿点", &["赤铜矿", "源矿矿点", "蓝铁矿矿点", "紫晶矿矿点", "惰气", "息壤气"], true),
    (FIGHTS, &["能量淤积点"], false),
    ("传送", &["协议传送点"], false),
];
const FIGHTS: &str = "首领和挑战";
/// Of these there is one each: they are one kind, as on the source's own page, and each place has its name.
const SINGLE: [(&str, &[&str]); 3] = [
    ("协议空间", &["干员经验", "干员进阶", "武器经验", "武器进阶", "技能提升", "钱币收集", "高阶培养I", "高阶培养II", "高阶培养III", "高阶培养IV", "高阶培养V"]),
    ("危境再现", &["“碾骨之拳”罗丹", "三位一体", "白垩界卫", "阮一", "聂菲斯", "阿莱克琉斯，千夫长", "祀"]),
    ("危境碎片", &["巨山犼兽", "蚀影噪雷", "幽林之怒"]),
];
/// Only who wants them sees them: they grow everywhere and always again, or there is nothing to collect. So it is with a kind nobody has seen before,
/// for that may as well be an enemy.
const ASIDE: [&str; 4] = ["一般采集物", "矿点", FIGHTS, "传送"];
const NEW: &str = "其他";
const FOES: &str = "they fight, and nothing is collected";
/// What else the source has, and why it is left out. The log names the first of these only by what they are: there are too many.
const LEFT: [(&str, &[&str]); 3] = [
    (FOES, &["碾骨劫掠者", "碾骨伏击射手", "碾骨射手", "碾骨撕裂牙兽", "碾骨渗透者", "碾骨焰术师", "碾骨先锋", "碾骨清道夫", "碾骨行刑人", "碾骨破城者", "精锐劫掠者", "精锐伏击射手", "精锐撕裂牙兽", "精锐行刑人", "雾火爪牙", "雾火牙兽", "雾火斧甲兽",
        "碾菇先锋", "碾菇虬兽", "碾菇破城者", "储菌", "莫留财", "莫惜命", "穿林箭", "过堂风", "劫云客", "割云翁", "断云叟", "开天将", "摧山将", "用奇", "存禄", "解燥", "行度", "表象", "天鼓", "虫体树傀", "徘徊树傀",
        "蚀影应龙前锋", "蚀影应龙尖兵", "蚀影应龙队长", "蚀影应龙破阵手", "蚀影牙兽", "蚀影彪兽", "蚀影球刺兽", "原生钳兽", "残暴原生钳兽", "酸液源石虫", "酸液源石虫·α", "火雾源石虫", "焚雾源石虫", "水灯虫", "山犼兽", "潜地虬兽", "斧甲兽", "披甲裂兽", "球刺兽", "充能球刺兽", "百眼彪兽", "怒目彪兽",
        "大角天使", "大角天使α", "钉刺天使", "钉刺天使α", "刚角天使", "刚角天使α", "重刺天使", "重刺天使α", "仿生翅天使", "肖像天使", "浊流天使", "浊流天使δ", "晶锥天使", "晶锥天使δ", "潮行天使", "潮行天使δ", "棱镜天使"]),
    ("a machine, nothing to collect", &["协议核心", "次级核心", "供电终端", "资源回收站", "物资调度终端", "环境监测终端", "袭击预警终端", "仓储节点", "净水节点", "自动农植机", "种植区", "牧场", "缘缘庄客栈"]),
    ("the way into a mode of its own", &["危机合约", "影拓丰碑", "演武平台", "战争回响", "根脉奇境", "炽燃！竞技大会！", "提弗洛斯的靶场"]),
];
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
    const MAP: &'static str = "森空岛地图";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomLeft, x: 95.0, y: 25.0, long: 10 }];
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(216.0, 222.0, 1.0)], outer: 90.0, inner: 24.0,
        metres: &[2.0 / 3.0], first: 1,
        sign: |[r, g, b]| r.min(g).min(b) >= 235 || r.max(g).max(b) - r.min(g).min(b) >= 90,
        left: 0.0, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        // Two yellow rings; the opened map has a white bar with writing there.
        arrow: Arrow { shapes: &[
            Shape { parts: &[&[(0.0, -13.2), (11.1, 14.8), (0.0, 9.8), (-11.1, 14.8)]], edge: 2.6, light: |[r, g, b]| r.min(g).min(b), points: true },
            // While he flies: a round sign with two wings. Which way those point fits the arrow before and after as often as it is the opposite.
            Shape { parts: &[&[(0.0, -8.0), (4.0, -6.9), (6.9, -4.0), (8.0, 0.0), (6.9, 4.0), (4.0, 6.9), (0.0, 8.0), (-4.0, 6.9), (-6.9, 4.0), (-8.0, 0.0), (-6.9, -4.0), (-4.0, -6.9)], &[(21.8, 7.5), (22.3, 1.0), (17.0, -2.5), (10.0, -2.5), (10.0, 1.0), (15.5, 5.5)], &[(-21.8, 7.5), (-22.3, 1.0), (-17.0, -2.5), (-10.0, -2.5), (-10.0, 1.0), (-15.5, 5.5)]], edge: 2.4, light: |[r, g, b]| r.min(g).min(b), points: false },
        ], reach: 24.0, within: Some(|[r, g, b]| r >= 120 && g >= 105 && r.min(g) - b >= 50) },
        open: Open { part: [-900.0, -560.0, 1840.0, 1080.0], beside: None, metres: (0.085, 0.72), ground: None },
    };

    const PHONE: &'static [(f32, f32, f32)] = &[(270.0, 260.0, 1.25)];
    const OPEN_GAPS: bool = true;
    const SMALL: Lists = &[("small.txt", ""), ("valley.txt", valley::FROM)];
    const ICONS: Lists = &[("icons.txt", "https://bbs.hycdn.cn/")];
    const MORE: Lists = &[("more.txt", SOURCE)];

    /// Only by a count of all.
    fn takes() -> bool { true }
    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let read = |f: &str| json::from_slice::<Value>(&file(f)?).map_err(|e| format!("{f}: {e}"));
        let list = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
        let name = |v: &Value| v["name"].as_str().unwrap_or("").trim().to_string();
        let mut all = Places::default();
        let mut charts = charts();
        let mut count: BTreeMap<String, Level> = BTreeMap::new();
        for m in list(&read("tree.json")?["data"], "maps") {
            let Some(map) = m["id"].as_str().filter(|m| *m != SHIP) else { continue };
            let file = format!("{map}.json");
            let v = if LISTED.contains(&format!("{file}\t")) { read(&file)? } else {
                all.more.push((file.clone(), format!("{SOURCE}map/mark/list?mapId={map}")));
                let Ok(v) = read(&file) else { continue };
                v
            };
            let (called, marks) = (name(&m), v["data"]["marks"].as_array().map_or(&[][..], |m| m));
            if marks.is_empty() { all.left(&called, 1, "the source has no places on this map yet"); continue }

            // Halls and caves are worlds of their own, all else lies on the ground of the map. The floors by their number, their sets by theirs, and
            // the names on the map, of each level.
            let (mut grounds, mut regions, mut sets, mut spots) = (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::<String, Vec<(f64, f64, String)>>::new());
            let levels = list(&m, "levels");
            let indoors = |level: &str| levels.iter().any(|l| l["id"] == level && l["type"] == 1);
            for (id, called) in std::iter::once((map, called.clone())).chain(levels.iter().filter_map(|l| Some((l["id"].as_str().filter(|l| indoors(l))?, name(l))))) {
                match charts.iter_mut().find(|c| c.id == id) {
                    Some(c) => c.name = called,
                    None => { all.left(&format!("the picture of {called}"), 1, "tiles.txt has no address of it"); charts.push(Chart { id: id.into(), name: called, small: Grid { per: SMALL_PER, ground: Some(DARK), ..Grid::default() }, ..Chart::default() }) }
                }
            }
            for l in &levels {
                let Some(level) = l["id"].as_str() else { continue };
                let on = if indoors(level) { level } else { map };
                grounds.insert(level, on);
                all.area(level, &name(l));
                if let [edge] = &list(l, "polygons")[..] { all.shape(level, on, &from_the_corner(list(edge, "points").iter().filter_map(|p| Some([p["x"].as_f64()?, -p["y"].as_f64()?])).collect())); }
                for s in list(l, "subLevels") {
                    let (Some(x), Some(y)) = (s["pos"]["x"].as_f64(), s["pos"]["y"].as_f64()) else { continue };
                    all.text(on, x, -y, &name(&s));
                    spots.entry(level.into()).or_default().push((x, -y, name(&s)));
                }
                // Back out one comes the same way.
                for d in list(l, "switchButtons") {
                    let (Some(id), Some(to), Some(x), Some(y)) = (d["id"].as_str(), d["targetLevelId"].as_str().filter(|t| !indoors(level) && indoors(t)), d["position"]["x"].as_f64(), d["position"]["y"].as_f64()) else { continue };
                    all.entrance(id, on, x, -y, to, "", "");
                }
                for s in list(l, "regionSets") {
                    let (Some(set), Some(below)) = (s["id"].as_str(), charts.iter().position(|c| c.id == on)) else { continue };
                    let mut within: Vec<(i64, i64, String)> = list(&s, "regions").iter().filter_map(|r| Some((r["tierIndex"].as_i64()?, r["id"].as_i64()?, name(r)))).collect();
                    within.sort_by_key(|r| -r.0);
                    for r in within.iter_mut().filter(|r| r.2.is_empty()) { r.2 = format!("{}{}", name(l), if floors::above(set, r.0) { "地上" } else { "地下" }); }
                    let area = format!("{level}-{set}");
                    let (called, names) = floors::names(set, &within.iter().map(|r| r.2.as_str()).collect::<Vec<_>>());
                    all.area_in(&area, &called, level);
                    for ((tier, id, own), floor) in within.iter().zip(names) {
                        let c = floors::chart(*id, &charts[below], &area, &floor, floors::above(set, *tier));
                        if !c.compared() { all.left(&format!("the picture of {own}, floor {id}"), 1, "floors.txt has no address of it"); }
                        regions.insert(*id, (c.id.clone(), area.clone()));
                        charts.push(c);
                    }
                    sets.insert(set.to_string(), area);
                }
            }

            let ground = |level: &str| grounds.get(level).copied().unwrap_or(map);
            let kinds: HashMap<&str, (String, &Value)> = v["data"]["markTemplates"].as_array().into_iter().flatten().filter_map(|t| Some((t["id"].as_str()?, (name(t), t)))).collect();
            let picture = |n: &str| kinds.values().filter(|t| t.0 == n).min_by_key(|t| t.1["id"].as_str()).map(|t| t.1["pic"].as_str().unwrap_or(""));
            // In the order of the table, not as the marks come.
            for (group, names, again) in KINDS { for n in *names { if let Some(p) = picture(n) { all.kind(n, n, group, p, *again); if ASIDE.contains(group) { all.aside(n); } } } }
            for (kind, names) in SINGLE { if let Some(p) = names.iter().find_map(|n| picture(n)) { all.kind(kind, kind, FIGHTS, p, false); all.aside(kind); } }
            if map == valley::BESIDE { valley::places(&mut all, picture("储藏箱I").unwrap_or("")); }
            let region = |m: &Value| m["regionId"].as_i64().and_then(|r| regions.get(&r));
            let mut heights = Heights::new(AROUND, HIGH);
            for m in marks {
                let (Some((kind, _)), p) = (m["templateId"].as_str().and_then(|t| kinds.get(t)), &m["pos"]) else { continue };
                if [ENTRANCE, AETHER].contains(&kind.as_str()) { continue }
                if let (Some(x), Some(z), Some(y)) = (p["x"].as_f64(), p["z"].as_f64(), p["y"].as_f64()) { heights.add(region(m).map_or(ground(m["levelId"].as_str().unwrap_or("")), |r| &r.0), x, -z, y); }
            }
            let mut new: BTreeMap<&str, usize> = BTreeMap::new();
            for m in marks {
                let template = m["templateId"].as_str().unwrap_or("");
                let Some((source, t)) = kinds.get(template) else { all.left("a mark", 1, "the source does not say what it is"); continue };
                let p = &m["pos"];
                let (Some(id), Some(x), Some(z)) = (m["id"].as_str(), p["x"].as_f64(), p["z"].as_f64()) else { all.left(source, 1, "no position"); continue };
                let level = m["levelId"].as_str().filter(|l| grounds.contains_key(l)).unwrap_or_else(|| { all.area(map, &called); map });
                let (x, y, on) = (x, -z, ground(level));
                if source == ENTRANCE {
                    match m["targetRegionId"].as_i64().and_then(|s| sets.get(&s.to_string())) { Some(to) => all.entrance(id, on, x, y, to, "", ""), None => all.left(source, 1, "nobody says where it leads") }
                    continue
                }
                if let Some((why, _)) = LEFT.iter().find(|l| l.1.contains(&source.as_str())) { all.left(if *why == FOES { "enemies" } else { source }, 1, why); continue }
                let (kind, own) = SINGLE.iter().find(|k| k.1.contains(&source.as_str())).map_or((source.as_str(), ""), |k| (k.0, source.as_str()));
                if own.is_empty() && !KINDS.iter().any(|k| k.1.contains(&kind)) {
                    all.kind(kind, kind, NEW, t["pic"].as_str().unwrap_or(""), false);
                    all.aside(kind);
                    *new.entry(kind).or_default() += 1;
                }
                let near = || spots.get(level).into_iter().flatten().map(|s| ((s.0 - x).hypot(s.1 - y), &s.2)).filter(|s| s.0 <= NEAR).min_by(|a, b| a.0.total_cmp(&b.0)).map_or("", |s| s.1);
                let (chart, area, at) = region(m).map_or_else(|| (on, level, near()), |r| (r.0.as_str(), r.1.as_str(), ""));
                let tip = TIPS.iter().find(|t| template.starts_with(t.0)).map_or("", |t| t.1);
                let high = p["y"].as_f64().and_then(|h| heights.said(chart, x, y, h));
                let at = [at, high.as_deref().unwrap_or("")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                if !all.place(Place { id, kind, name: own, area, chart, x, y, z: p["y"].as_f64(), at: &at, tip, ..Place::default() }) { all.left(source, 1, "the source has it twice"); continue }
                // Of a floor without a picture this is all that says where it lies.
                if let Some(c) = charts.iter_mut().find(|c| c.id == chart && c.inside && !c.compared()) {
                    let [l, t, r, b] = c.within.unwrap_or([x, y, x, y]);
                    c.within = Some([l.min(x - floors::EDGE), t.min(y - floors::EDGE), r.max(x + floors::EDGE), b.max(y + floors::EDGE)]);
                }
                if let Some(i) = RINGS.iter().position(|r| r.contains(&kind)) {
                    count.entry(level.into()).or_insert_with(|| Level { id: level.into(), chart: on.into(), all: vec![0; RINGS.len()] }).all[i] += 1;
                }
            }
            if cfg!(target_family = "wasm") { for (kind, n) in new { log(&format!("a new kind: {kind}, {n}")); } }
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

/// The source begins an edge at another of its corners each time, and the map would be another one each time.
fn from_the_corner(mut edge: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let first = (0..edge.len()).min_by(|a, b| edge[*a][0].total_cmp(&edge[*b][0]).then(edge[*a][1].total_cmp(&edge[*b][1]))).unwrap_or(0);
    edge.rotate_left(first);
    edge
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

#[cfg(test)]
mod tests {
    use super::*;
    use minimap::{Game, buoy::json::json};

    /// What the source answered on 2026-12-31, where it is kept.
    const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/终末地/data/");
    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> (Made, Value) {
        let m = Endfield::default().read(file, &Settings(vec![])).unwrap();
        let v = json::from_str(&m.places).unwrap();
        (m, v)
    }
    fn all<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> { v[key].as_array().unwrap() }

    #[test]
    fn the_official_map_is_there_and_all_that_is_not_is_said() {
        if !std::path::Path::new(FILES).is_dir() { return }
        let source = |f: &str| json::from_slice::<Value>(&std::fs::read(format!("{FILES}{f}")).unwrap()).unwrap();
        let (m, v) = read(&|f| std::fs::read(format!("{FILES}{f}")).map_err(|e| e.to_string()));
        let marks: Vec<Value> = ["map01.json", "map02.json"].iter().flat_map(|f| all(&source(f)["data"], "marks").clone()).collect();
        let (places, charts, areas) = (all(&v, "places"), all(&v, "charts"), all(&v, "areas"));

        // Every mark is a place, a way in, or stands in the log.
        let ours: std::collections::HashSet<&str> = places.iter().chain(all(&v, "lamps")).filter_map(|p| p["id"].as_str()).collect();
        let without = marks.iter().filter(|m| !ours.contains(m["id"].as_str().unwrap())).count();
        let said: usize = m.left.iter().filter(|l| !l.contains("the picture of")).map(|l| l.split(": ").nth(1).unwrap().rsplit(", ").next().unwrap().parse::<usize>().unwrap()).sum();
        assert_eq!((without, said), (said, without), "{:#?}", m.left);
        let of = |group: &str| { let kinds: Vec<&Value> = all(&v, "kinds").iter().filter(|k| k["group"] == group).map(|k| &k["id"]).collect(); places.iter().filter(|p| kinds.contains(&&p["kind"])).count() };
        assert_eq!((of("矿点"), of("传送"), of(FIGHTS), of(NEW)), (211, 122, 63 + 11 + 7 + 3, 0));

        // The doors: those onto floors, and those into the three halls.
        let doors: Vec<&str> = all(&v, "entrances").iter().filter_map(|e| e["to"].as_str()).collect();
        let hall = |id: &str| doors.iter().filter(|d| **d == id).count();
        assert_eq!((doors.len(), hall("indie_dg005"), hall("indie_dg007"), hall("indie_dg016")), (125 + 3, 1, 1, 1));

        // Every floor of the source is there from the top, and on its side of the ground; a hole has its places below it.
        let mut floors = 0;
        for l in all(&source("tree.json")["data"], "maps").iter().flat_map(|m| all(m, "levels")) { for s in all(l, "regionSets") {
            let mut tiers: Vec<(i64, i64)> = all(s, "regions").iter().map(|r| (r["tierIndex"].as_i64().unwrap(), r["id"].as_i64().unwrap())).collect();
            tiers.sort_by_key(|t| -t.0);
            let area = format!("{}-{}", l["id"].as_str().unwrap(), s["id"].as_str().unwrap());
            let here: Vec<&Value> = charts.iter().filter(|c| c["area"] == area.as_str()).collect();
            assert_eq!(here.iter().map(|c| c["id"].as_str().unwrap().rsplit('/').next().unwrap().parse::<i64>().unwrap()).collect::<Vec<_>>(), tiers.iter().map(|t| t.1).collect::<Vec<_>>());
            assert!(here.is_sorted_by_key(|c| c["above"] != true) && here.iter().zip(&tiers).all(|(c, t)| (c["above"] == true) == (t.0 > 0) || t.1 == 511), "{area}");
            let called = areas.iter().find(|a| a["id"] == area.as_str()).unwrap();
            assert!(called["name"] != l["name"] && called["name"] != "" && here.iter().all(|c| c["within"].is_array()), "{called}");
            floors += here.len();
        } }
        assert_eq!((floors, charts.iter().filter(|c| !c["picture"].is_string()).map(|c| c["id"].as_str().unwrap()).collect::<Vec<_>>()), (88, vec!["map01/281"]));
        assert_eq!(places.iter().filter(|p| p["chart"] == "map01/281").count(), 6);

        // The edges hold what is said to be in them, and an edge that begins elsewhere is the same.
        let edges: HashMap<&str, Vec<[f64; 2]>> = areas.iter().filter(|a| a["shape"].is_array()).map(|a| (a["id"].as_str().unwrap(), json::from_value(a["shape"].clone()).unwrap())).collect();
        let holds = |e: &[[f64; 2]], x: f64, y: f64| (0..e.len()).filter(|&i| { let (a, b) = (e[i], e[(i + 1) % e.len()]); (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] }).count() % 2 == 1;
        let (open, inside) = marks.iter().filter_map(|m| Some((edges.get(m["levelId"].as_str()?)?, m["pos"]["x"].as_f64()?, -m["pos"]["z"].as_f64()?))).fold((0, 0), |n, (e, x, y)| (n.0 + 1, n.1 + holds(e, x, y) as usize));
        assert_eq!((edges.len(), all(&v, "names").len()), (17, 199));
        assert!(inside * 1000 >= open * 998, "{inside} of {open}");
        let turned = |by: usize| { let mut e = edges["map01_lv001"].clone(); e.rotate_left(by); from_the_corner(e) };
        assert_eq!(turned(3), turned(7));
    }

    /// As it will be on the day of a new version: the tree names a map, and nothing of it is known here.
    #[test]
    fn a_new_map_comes_by_itself() {
        let mark = |id: &str, kind: &str, level: &str, region: i64, x: f64| json!({ "id": id, "templateId": kind, "levelId": level, "regionId": region, "targetRegionId": if kind == "in" { 90 } else { 0 }, "pos": { "x": x, "y": 5.0, "z": -20.0 } });
        let floor = |id: i64, tier: i64, name: &str| json!({ "id": id, "tierIndex": tier, "name": name });
        let tree = json!({ "data": { "maps": [
            { "id": "base01", "name": "船", "levels": [{ "id": "base01_lv001", "name": "船", "type": 0, "subLevels": [{ "name": "舱", "pos": { "x": 1.0, "y": 1.0 } }] }] },
            { "id": "map03", "name": "白垩洲", "levels": [
                { "id": "map03_lv001", "name": "裂谷", "type": 0, "polygons": [{ "points": [{ "x": 9.0, "y": 0.0 }, { "x": 0.0, "y": -40.0 }, { "x": 0.0, "y": 0.0 }] }], "subLevels": [{ "name": "断桥", "pos": { "x": 12.0, "y": -22.0 } }],
                  "switchButtons": [{ "id": "door", "position": { "x": 3.0, "y": 4.0 }, "targetLevelId": "indie_dg099" }, { "id": "road", "position": { "x": 3.0, "y": 4.0 }, "targetLevelId": "map03_lv002" }],
                  "regionSets": [{ "id": "90", "regions": [floor(901, -1, ""), floor(902, 1, "钟楼一层"), floor(903, 2, "钟楼二层")] }] },
                { "id": "indie_dg099", "name": "塔冢", "type": 1, "switchButtons": [{ "id": "back", "position": { "x": 0.0, "y": 0.0 }, "targetLevelId": "map03_lv001" }] }] },
            { "id": "map04", "name": "没有点的图", "levels": [] },
            { "id": "map05", "name": "还没到的图", "levels": [] }] } });
        let kinds = json!([{ "id": "box", "name": "储藏箱I", "pic": "" }, { "id": "new", "name": "永生菌", "pic": "https://bbs.hycdn.cn/a.png" }, { "id": "foe", "name": "大角天使", "pic": "" }, { "id": "in", "name": "分层入口", "pic": "" }, { "id": "boss", "name": "三位一体", "pic": "" }]);
        let marks = json!([mark("1", "box", "map03_lv001", 0, 10.0), mark("2", "new", "map03_lv001", 0, 11.0), mark("3", "foe", "map03_lv001", 0, 12.0), mark("4", "box", "map03_lv001", 901, 13.0), mark("5", "in", "map03_lv001", 0, 14.0), mark("6", "box", "indie_dg099", 0, 15.0), mark("7", "boss", "map03_lv001", 902, 16.0)]);
        let (m, v) = read(&|f| match f {
            "tree.json" => Ok(tree.to_string().into_bytes()),
            "map03.json" => Ok(json!({ "data": { "markTemplates": kinds, "marks": marks } }).to_string().into_bytes()),
            "map04.json" => Ok(br#"{"data":{"marks":[]}}"#.to_vec()),
            _ => Err("none".into()),
        });
        assert_eq!(m.more[0], ("map03.json".to_string(), "https://zonai.skland.com/web/v1/game/endfield/map/mark/list?mapId=map03".to_string()));
        assert_eq!(m.more.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["map03.json", "map04.json", "map05.json"]);
        let new: Vec<Value> = all(&v, "charts").iter().filter(|c| c["world"] == "map03" || c["world"] == "indie_dg099").map(|c| json!([c["id"], c["name"], c["floor"], c["above"], c["picture"]])).collect();
        assert_eq!(new, [json!(["map03", "白垩洲", "", null, null]), json!(["indie_dg099", "塔冢", "", null, null]), json!(["map03/903", null, "钟楼二层", true, null]), json!(["map03/902", null, "钟楼一层", true, null]), json!(["map03/901", null, "裂谷地下", null, null])]);
        assert!(!v["charts"].to_string().contains("没有点") && !v["charts"].to_string().contains("还没到") && !v["names"].to_string().contains("舱"));
        let places: Vec<Value> = all(&v, "places").iter().filter(|p| p["chart"] != valley::ID).map(|p| json!([p["id"], p["kind"], p["name"], p["chart"]])).collect();
        assert_eq!(places, [json!(["1", "储藏箱I", null, "map03"]), json!(["2", "永生菌", null, "map03"]), json!(["4", "储藏箱I", null, "map03/901"]), json!(["6", "储藏箱I", null, "indie_dg099"]), json!(["7", "危境再现", "三位一体", "map03/902"])]);
        let kind = all(&v, "kinds").iter().find(|k| k["id"] == "永生菌").unwrap();
        assert_eq!((&kind["group"], &kind["aside"]), (&json!(NEW), &json!(true)));
        assert_eq!(all(&v, "entrances").iter().map(|e| (e["id"].as_str().unwrap(), e["to"].as_str().unwrap())).collect::<Vec<_>>(), [("door", "indie_dg099"), ("5", "map03_lv001-90")]);
        assert_eq!(all(&v, "areas").iter().find(|a| a["id"] == "map03_lv001").unwrap()["shape"], json!([[0.0, 0.0], [9.0, 0.0], [0.0, 40.0]]));
        assert_eq!(v["names"], json!([{ "chart": "map03", "x": 12.0, "y": 22.0, "text": "断桥" }]));
        for l in ["the picture of 白垩洲, 1: tiles.txt has no address of it", "enemies, 1: they fight, and nothing is collected", "没有点的图, 1: the source has no places on this map yet"] { assert!(m.left.iter().any(|m| m.ends_with(l)), "{l}: {:?}", m.left); }
    }
}
