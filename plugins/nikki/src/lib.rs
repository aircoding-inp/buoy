//! 《无限暖暖》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; every map begins at 0
//! and is as wide as it says, in 2^zoom pictures. Some have floors, a picture for each, which lie in the coordinates of the open world.
mod snappy;

use minimap::buoy::{Corner, Settings, json};
use minimap::map::Places;
use minimap::{Arrow, Chart, Grid, Look, Made, Open, Tile};
use json::value::RawValue;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

struct Nikki;
minimap::game!(Nikki);

/// The open world: its areas are the regions, any other map is one of its own.
const WORLD: i64 = 1;
const PIXELS: u32 = 256;
/// Metres in a pixel of the small maps: so few that the minimap of a small world is still 16 cells wide when they are halved, for the
/// search begins there or, much slower, on the whole. The pictures have about as many: at most `BLUR` times that.
const SMALL: f64 = 1.75;
const BLUR: f64 = 1.4;
/// And at most so many in one of the large ones.
const LARGE: f64 = 1.23;
/// So many metres around a place the map is of use.
const AROUND: f64 = 150.0;
/// How bright the paper is that floors are drawn on: the rest of their pictures is empty.
const PAPER: u8 = 180;
const PICTURES: &str = "https://webstatic.papegames.com/";
/// The groups, by their number, and whether what is in them grows again. The others are shops, ways, and enemies.
const GROUPS: [(i64, bool); 9] = [(2, false), (14, false), (15, false), (32, true), (17, true), (18, true), (19, true), (33, true), (20, true)];
/// Nothing to be collected, but a ride or a toy.
const NOT: [&str; 10] = ["浮絮巨鸥", "飘游热气球", "泡泡乐", "欢跃泡泡桥", "悠游泡泡船", "共享蜗蜗小站", "蜗牛漂流点", "驳行船", "花焰筒", "拉姆，乘风而归"];

#[derive(Deserialize)]
struct Reply<T> { code: i64, info: String, data: Option<List<T>> }
#[derive(Deserialize)]
struct List<T> { list: Vec<T> }
#[derive(Deserialize)]
struct World { id: i64, #[serde(rename = "map_name")] name: String, #[serde(rename = "map_resource_url")] tiles: String, #[serde(rename = "zoom_range")] zooms: String, #[serde(rename = "map_size")] size: f64, #[serde(rename = "layer_lists", default)] layers: String }
#[derive(Deserialize)]
struct Group { id: i64, name: String, catalogs: Vec<Kind> }
#[derive(Deserialize)]
struct Kind { id: i64, name: String, icon: String }
#[derive(Deserialize)]
struct Point<'a> { id: i64, x: f64, y: f64, z: f64, catalog: i64, #[serde(borrow, default)] description: Cow<'a, str>, #[serde(borrow, default)] tag: Cow<'a, str> }
/// They are looked at one by one: all at once some ten thousand take many times what is kept of them.
#[derive(Deserialize)]
struct Points<'a> { #[serde(borrow)] list: Vec<&'a RawValue> }
/// `configs`: from which height to which; `from`, `to`: its corners.
#[derive(Deserialize)]
struct Layer { #[serde(rename = "layer_configs")] heights: String, #[serde(rename = "layer_img")] image: Vec<Word>, #[serde(rename = "layer_name")] name: Vec<Word>, #[serde(rename = "left_top")] from: String, #[serde(rename = "right_bottom")] to: String, #[serde(rename = "sort_order", default)] order: i64 }
#[derive(Deserialize)]
struct Word { lang: String, text: String }

/// Text that is JSON once more, sometimes twice.
fn inner<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    json::from_str(text).ok().or_else(|| json::from_str(&json::from_str::<String>(text).ok()?).ok())
}
fn chinese(words: Vec<Word>) -> String { words.into_iter().find(|w| w.lang == "zh-cn").map_or(String::new(), |w| w.text.trim().to_string()) }
fn word(text: &str) -> String { if text.is_empty() { String::new() } else { inner(text).map_or(String::new(), chinese) } }
fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> { let n: Vec<f64> = text.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?; n.get(..N)?.try_into().ok() }

/// "微风绿野48号，宝箱里含有设计图": the region, and what else it says.
fn numbered(text: &str) -> Option<(&str, &str)> {
    let (head, rest) = text.split_once('号')?;
    let region = head.trim_end_matches(|c: char| c.is_ascii_digit());
    (region.len() < head.len() && !region.is_empty()).then_some((region, rest.trim_start_matches(['，', ',', ' '])))
}

/// A picture of a floor, where it lies in the open world, and from which height to which it goes.
struct Floor { chart: String, area: i64, name: String, image: String, at: [f64; 2], wide: f64, heights: [f64; 2], order: i64 }

impl minimap::Game for Nikki {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(243.0, 165.0), (237.5, 185.0)], outer: 130.0, inner: 22.0,
        // In the open world, and on the small maps.
        metres: &[0.331, 0.270], first: 2,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        left: 0.0, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| g >= 175 && g - r >= 28 && b - r >= 25, reach: 28.0, size: (150.0, 1300.0), within: None },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: None, metres: (0.28, 1.8), ground: None },
    };
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", PICTURES)];

    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<Vec<T>, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.map(|d| d.list).ok_or(format!("{name}: {} {}", r.code, r.info))
        }
        let mut worlds: Vec<World> = data("maps.json", file("maps.json")?)?;
        worlds.sort_by_key(|w| w.id);
        let groups: Vec<Group> = data("kinds.json", file("kinds.json")?)?;
        let mut all = Places::default();
        let mut kinds: BTreeMap<i64, String> = BTreeMap::new();
        for (g, again) in GROUPS {
            for (g, k) in groups.iter().filter(|o| o.id == g).flat_map(|g| g.catalogs.iter().map(move |k| (g, k))) {
                let name = word(&k.name);
                if NOT.contains(&name.as_str()) { continue }
                all.kind(&k.id.to_string(), &name, &word(&g.name), &k.icon, again);
                kinds.insert(k.id, name);
            }
        }

        let mut floors: Vec<Floor> = worlds.iter().filter(|w| !w.layers.is_empty()).flat_map(|w| {
            inner::<Vec<Layer>>(&w.layers).unwrap_or_default().into_iter().filter_map(|l| {
                let ([x, y], [x1, _], heights) = (numbers(&l.from)?, numbers::<2>(&l.to)?, numbers(&l.heights)?);
                let (image, name) = (l.image.into_iter().next()?.text, chinese(l.name));
                (x1 > x).then(|| Floor { chart: format!("{}-{}", w.id, l.order), area: w.id, name, image, at: [x / 100.0, y / 100.0], wide: (x1 - x) / 100.0, heights, order: l.order })
            }).collect::<Vec<_>>()
        }).collect();
        // What lies in the same spot is one area, from the top; a floor that is all there is has no name.
        for i in 0..floors.len() { if let Some(o) = floors[..i].iter().find(|o| o.at == floors[i].at) { floors[i].area = o.area; } }
        floors.sort_by_key(|f| (f.area, -f.order));
        for i in 0..floors.len() { if floors.iter().filter(|f| f.area == floors[i].area).count() == 1 { floors[i].name.clear(); } }

        // The places of one map after the other: they are many. The names of the regions stand only in what is said about some.
        let (mut names, mut regions): (BTreeMap<String, BTreeMap<String, u32>>, BTreeSet<(i64, String)>) = Default::default();
        let mut charts = vec![];
        for w in &worlds {
            let f = format!("places-{}", w.id);
            let Ok(b) = file(&f) else { continue };
            let text = snappy::unpack(&b).ok_or(format!("{f}: cut off"))?;
            drop(b);
            let points: Points = json::from_slice(&text).map_err(|e| format!("{f}: {e}"))?;
            let mut near = BTreeSet::new();
            let own = floors.iter().any(|f| f.chart.starts_with(&format!("{}-", w.id)));
            let zoom = |most: f64| { let [from, to] = numbers(&w.zooms).unwrap_or([2.0, 5.0]); (from.max(0.0) as i32..=to as i32).find(|z| wide(w, *z) / PIXELS as f64 <= most) };
            let (small, large) = (zoom(SMALL * BLUR), zoom(LARGE));
            for p in points.list {
                let p: Point = json::from_str(p.get()).map_err(|e| format!("{f}: {e}"))?;
                let Some(kind) = kinds.get(&p.catalog) else { continue };
                let (x, y) = (p.x / 100.0, p.y / 100.0);
                let said = word(&p.description);
                let on = floors.iter().find(|f| own && (0.0..f.wide).contains(&(x - f.at[0])) && (0.0..f.wide).contains(&(y - f.at[1])) && (f.heights[0]..f.heights[1]).contains(&p.z));
                let world = if own { WORLD } else { w.id };
                let (chart, area) = match on { Some(f) => (f.chart.clone(), f.area.to_string()), None if world == WORLD => (WORLD.to_string(), format!("region-{}", p.tag)), None => (w.id.to_string(), w.id.to_string()) };
                let (region, tip) = numbered(&said).map_or(("", said.as_str()), |(r, t)| (r, t));
                if on.is_none() && world == WORLD {
                    if !region.is_empty() { *names.entry(p.tag.to_string()).or_default().entry(region.into()).or_default() += 1; }
                    regions.insert((p.id, p.tag.to_string()));
                }
                // Books and games have names of their own, what the others say is a hint.
                let (name, tip) = if tip.starts_with('《') || tip.chars().count() <= 14 && region.is_empty() && !tip.contains("采集") && !tip.contains("出现") { (tip, "") } else { ("", tip) };
                all.place(&p.id.to_string(), &p.catalog.to_string(), if name == kind { "" } else { name }, &area, &chart, x, y, Some(p.z / 100.0), "", tip.strip_prefix("可能在该钓鱼点出现的鱼类：").unwrap_or(tip));
                for z in [small, large].into_iter().flatten() {
                    let step = wide(w, z);
                    let range = |v: f64| ((v - AROUND).max(0.0) / step) as i32..=((v + AROUND).min(w.size / 100.0 - 1.0) / step) as i32;
                    if !own { for j in range(y) { for i in range(x) { near.insert((z, i, j)); } } }
                }
            }
            let grid = |zoom: i32, per: f64| {
                let step = wide(w, zoom);
                let tiles: Vec<(i32, i32)> = near.iter().filter(|n| n.0 == zoom).map(|n| (n.1, n.2)).collect();
                fit(&tiles, step, per, |i, j| format!("{}/{zoom}-{i}-{j}.webp", w.tiles))
            };
            if let Some(z) = small && let Some(g) = grid(z, SMALL) {
                charts.push(Chart { id: w.id.to_string(), small: g, large: large.and_then(|z| grid(z, wide(w, z) / PIXELS as f64)), ..Chart::default() });
            }
            if w.id != WORLD { all.area(&w.id.to_string(), &word(&w.name)); }
        }
        // In the order in which they came into the game.
        let mut known = BTreeSet::new();
        for (_, tag) in regions {
            if !known.insert(tag.clone()) { continue }
            let name = names.get(&tag).and_then(|n| n.iter().max_by_key(|n| n.1)).map_or("其他", |n| n.0);
            all.area(&format!("region-{tag}"), name);
        }
        for f in &floors {
            all.area(&f.area.to_string(), &worlds.iter().find(|w| w.id == f.area).map_or(String::new(), |w| word(&w.name)));
            let Some(address) = f.image.strip_prefix("https://assets.papegames.com/") else { continue };
            let one = |px: u32| Grid { size: (px, px), x: f.at[0], y: f.at[1], per: f.wide / px as f64, tiles: vec![Tile { name: format!("{}-{px}.webp", f.chart), address: format!("{address}?x-oss-process=image/resize,w_{px}/format,webp"), at: (0, 0), wide: px, per: 1.0 }], ground: Some(PAPER), levels: None };
            charts.push(Chart { id: f.chart.clone(), floor: f.name.clone(), area: f.area.to_string(), world: WORLD.to_string(), small: one((f.wide / SMALL).round() as u32), large: Some(one((f.wide / LARGE).round() as u32 * 2)), ..Chart::default() });
        }
        if charts.is_empty() { return Err("maps.json: no map".into()) }
        // The first says how many metres a pixel of the small ones has.
        charts.sort_by_key(|c| c.id != WORLD.to_string());
        Ok(all.made(charts))
    }
}

/// How many metres one of its pictures is wide.
fn wide(w: &World, zoom: i32) -> f64 { w.size / 100.0 / (1i64 << zoom) as f64 }

/// These pictures, each `step` metres wide, with `per` metres in a pixel.
fn fit(tiles: &[(i32, i32)], step: f64, per: f64, name: impl Fn(i32, i32) -> String) -> Option<Grid> {
    let to = |i: i32| (i as f64 * step / per).round() as i32;
    let least = (to(tiles.iter().map(|t| t.0).min()?), to(tiles.iter().map(|t| t.1).min()?));
    let most = (to(tiles.iter().map(|t| t.0).max()? + 1), to(tiles.iter().map(|t| t.1).max()? + 1));
    Some(Grid {
        size: ((most.0 - least.0) as u32, (most.1 - least.1) as u32), per, x: least.0 as f64 * per, y: least.1 as f64 * per,
        tiles: tiles.iter().map(|&(i, j)| { let name = name(i, j); Tile { address: format!("maps/{name}"), name, at: (to(i) - least.0, to(j) - least.1), wide: (step / per).ceil() as u32, per: PIXELS as f64 * per / step } }).collect(), ground: None, levels: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_said_about_a_place() {
        assert_eq!(numbered("微风绿野48号"), Some(("微风绿野", "")));
        assert_eq!(numbered("花愿镇11号，宝箱里含有设计图"), Some(("花愿镇", "宝箱里含有设计图")));
        for t in ["《恩泽纪·卷七》", "商号老板", "3号", ""] { assert_eq!(numbered(t), None, "{t}"); }
    }
    #[test]
    fn text_within_text() {
        let once = r#"[{"lang":"en","text":"Wishfield"},{"lang":"zh-cn","text":"心愿原野"}]"#;
        for t in [once.to_string(), json::to_string(once).unwrap()] { assert_eq!(word(&t), "心愿原野"); }
        assert_eq!((word(""), word("\"{}\"")), Default::default());
    }
}
