//! 沃伦大陆, the land of 九百九十九夜, which one enters from the city: six maps, each of them a world of its own. In metres, x to the east and y to
//! the south, as the game counts them there.
//!
//! Nobody is looked for on them yet: it is not known how many metres the minimap shows there. Once it is, they need a `small`.
use crate::kinds::{Kind, k};
use minimap::buoy::json;
use minimap::map::{Chart, Grid, Place, Places, Tile};
use serde::Deserialize;

/// All of it is in the program or none of it: with `false` here a release has neither its maps nor its places, and nothing of it is fetched.
pub const OPEN: bool = true;

/// How its addresses begin, for the lists; and its places, which are asked for once those of the city are read.
pub const FROM: &str = "warren:/";
pub const FILE: (&str, &str) = ("places/warren.json", "warren:/src/data/map-data.json");

/// `layer`: what the source calls it; `x`, `y`: its top left; `wide`: how many metres it is wide and high; `pixels`: as many pixels its finest picture has.
struct Map { id: &'static str, area: &'static str, name: &'static str, layer: &'static str, x: f64, y: f64, wide: f64, pixels: u32 }
/// The source has laid each of them by three points set by hand, and stretches and leans it by them, up to 16 m wrong. All six are even and stand
/// upright, and a free but even fit of the three comes within 1.2 % of these round widths; so only the middle of the three is used, which is right
/// within 1 m. The first is the ground of the area around the others.
const MAPS: [Map; 6] = [
    Map { id: "warren-main", area: "warren", name: "沃伦大陆", layer: "mainland", x: -170.0, y: -134.5, wide: 360.0, pixels: 5120 },
    Map { id: "warren-village", area: "village", name: "绵绵村", layer: "village", x: -398.7, y: 1121.3, wide: 280.0, pixels: 5120 },
    Map { id: "warren-volcano", area: "volcano", name: "巧克力火山", layer: "volcano", x: 692.1, y: 998.4, wide: 800.0, pixels: 5120 },
    Map { id: "warren-snow", area: "snow", name: "牛奶雪冰山", layer: "snow-mountain", x: -3957.6, y: 804.9, wide: 1300.0, pixels: 7680 },
    Map { id: "warren-lake", area: "lake", name: "琥珀湖", layer: "lake", x: 927.0, y: -1753.3, wide: 900.0, pixels: 5120 },
    Map { id: "warren-castle", area: "castle", name: "赤龙古堡", layer: "castle", x: -1821.3, y: -1838.6, wide: 800.0, pixels: 5120 },
];

const GROUP: &str = "沃伦大陆";
const PORTAL: &str = "finaltower-portal";
const GAME: &str = "minigame";
/// By the source's names for them, their pictures, and whether they stay off until they are wanted.
const KINDS: [(Kind, bool); 6] = [
    (k("treasurebox-normal", "普通宝箱", GROUP, "YH_UI_mapicon_baoxiang_1.png", false), false),
    (k("treasurebox-dice", "骰子宝箱", GROUP, "YH_UI_mapicon_baoxiang_2.png", false), false),
    (k(GAME, "小游戏", GROUP, "YH_UI_Mapicon_130_128.png", false), true),
    (k("quest", "任务", GROUP, "sidequest.png", false), true),
    (k("finaltower-campfire", "篝火", GROUP, "YH_UI_Mapicon_126_128.png", false), true),
    (k(PORTAL, "传送法阵", GROUP, "YH_UI_Mapicon_122_128.png", false), true),
];

#[derive(Deserialize)]
struct File { locations: Vec<Entry> }
/// `to`: where a portal leads; `game`: what is played there.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry { source_name: String, layer_id: String, types: Vec<String>, x: f64, y: f64, z: f64, #[serde(rename = "layerNameCn", default)] to: String, #[serde(rename = "gameplayNameCn", default)] game: String }

/// Every step makes the pictures half as large.
fn grid(m: &Map, steps: u32) -> Grid {
    const TILE: u32 = 256;
    let size = m.pixels >> steps;
    let side = size.div_ceil(TILE);
    let tiles = (0..side * side).map(|n| (n % side, n / side)).map(|(i, j)| Tile {
        name: format!("warren-{steps}/{}/{i}-{j}.webp", m.layer), address: format!("{FROM}public/map-tiles/{}/-{steps}/{i}/{j}.webp", m.layer),
        at: ((i * TILE) as i32, (j * TILE) as i32), wide: TILE, high: TILE, per: 1.0, light: 1.0,
    }).collect();
    Grid { size: (size, size), x: m.x, y: m.y, per: m.wide / size as f64, tiles, ground: None, levels: None, curve: &[] }
}

/// Puts its places among the others, and gives its charts.
pub fn read(b: &[u8], all: &mut Places) -> Result<Vec<Chart>, String> {
    let of: File = json::from_slice(b).map_err(|e| e.to_string())?;
    all.area(MAPS[0].area, MAPS[0].name);
    for m in &MAPS[1..] { all.area_in(m.area, m.name, MAPS[0].area); }
    for (kind, aside) in &KINDS {
        all.kind(kind.id, kind.name, kind.group, &format!("{FROM}public/icons/{}", kind.icon), kind.again);
        if *aside { all.aside(kind.id); }
    }
    for e in &of.locations {
        let Some(kind) = e.types.first().and_then(|t| KINDS.iter().find(|k| k.0.id == t)) else { all.left(e.types.first().map_or("", |t| t), 1, "a kind that is not known"); continue };
        let Some(m) = MAPS.iter().find(|m| m.layer == e.layer_id) else { all.left(kind.0.name, 1, "a map that is not known"); continue };
        let (x, y, z) = (e.x / 100.0, e.y / 100.0, e.z / 100.0);
        if !(m.x..m.x + m.wide).contains(&x) || !(m.y..m.y + m.wide).contains(&y) { all.left(kind.0.name, 1, "inside a challenge, which has no map"); continue }
        // Those of the mainland say to which map they lead, those of the others only on which they stand: from there it is back again.
        let there = if kind.0.id != PORTAL { None } else if m.id == MAPS[0].id { MAPS[1..].iter().find(|o| o.name == e.to) } else { Some(&MAPS[0]) };
        let name = there.map_or_else(|| if kind.0.id == GAME { e.game.clone() } else if kind.0.id == PORTAL { e.to.clone() } else { String::new() }, |o| format!("往{}", o.name));
        let id = &e.source_name;
        if !all.place(Place { id, kind: kind.0.id, name: &name, area: m.area, chart: m.id, x, y, z: Some(z), ..Place::default() }) { all.left(kind.0.name, 1, "there twice"); continue }
        if let Some(o) = there { all.link(id, o.id, "teleport", true); }
    }
    let chart = |m: &Map| Chart { id: m.id.into(), name: m.name.into(), mid: Some(grid(m, 3)), large: Some(grid(m, 1)), ..Chart::default() };
    Ok(MAPS.iter().map(chart).collect())
}
