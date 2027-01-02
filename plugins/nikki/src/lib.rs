//! 《无限暖暖》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; every map begins at 0
//! and is as wide as it says, in 2^zoom pictures. Some have floors, a picture for each, which lie in the coordinates of the open world.
mod counted;
mod known;
mod lump;
mod picked;
mod snappy;

use minimap::buoy::{Corner, Settings, json, log};
use minimap::map::{Lies, Place, Places, Tells};
use minimap::{Arrow, Chart, Clue, Count, Grid, Lists, Look, Made, Open, Plays, See, Shape, Shown, Tile, Told};
use counted::{PAIRS, Total};
use picked::{Picked, Spot};
use serde::Deserialize;
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

#[derive(Default)]
struct Nikki { picked: Picked, totals: Vec<Total> }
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
/// So many in those that are only looked at, where there are any so fine, and how often a map is halved at most: the list names sizes beyond that,
/// but of six maps none had a picture there (2026-12-31).
const FINE: f64 = 0.35;
const DEEPEST: i32 = 6;
/// As many pixels as the pictures of floors have at most; a smaller one comes as it is.
const SHARP: u32 = 3200;
/// So many metres around a place the map is of use.
const AROUND: f64 = 150.0;
/// How bright the paper is that floors are drawn on: the rest of their pictures is empty.
const PAPER: u8 = 180;
const PICTURES: &str = "https://webstatic.papegames.com/";
/// The maps that are fetched from the start; the plugin asks for any other that maps.json names.
const LISTED: &str = include_str!("../places.txt");
const OFFICIAL: &str = "https://myl-api.nuanpaper.com/v1/strategy/map/";
/// What becomes of a kind: it can be had once, it grows again, it is only shown when he wants it, one goes in there, or it is not on the map, and why.
#[derive(Clone, Copy, PartialEq)]
enum Sort { Once, Again, Aside, Door, Not(&'static str) }
/// The groups, by their number. A kind of a group that came later is `Aside`, for nobody knows what it is.
const GROUPS: [(i64, Sort); 14] = [(2, Sort::Once), (14, Sort::Once), (15, Sort::Once), (23, Sort::Once), (32, Sort::Again), (17, Sort::Again), (18, Sort::Again), (19, Sort::Again), (33, Sort::Again), (20, Sort::Again), (1, Sort::Aside), (21, Sort::Door), (16, Sort::Not("enemies")), (22, Sort::Not("people and shops"))];
/// Dews and what stands for them on the small maps: they lie in piles.
const PILED: [i64; 5] = [12, 133, 146, 168, 245];
/// What is inside a cave or a house the map does not show, only where one goes in: by an entrance, or from one of the pillars.
const PILLAR: i64 = 10;
const STAR: i64 = 11;
const CAVE: i64 = 100;
const HOUSE: i64 = 141;
const SCROLL: i64 = 183;
const CELLAR: i64 = 399;
/// The bay is part of 西西亚, though its places say otherwise: with its 4 stars and 10 dews that has the 1138 dews that the game counts there.
const BAY: (&str, &str, &str) = ("Xiermeisi", "珀索德菈湾", "西西亚");
/// So near to a place with a name, in metres, a door without one is called after it.
const BESIDE: f64 = 300.0;
/// Where the game counts what is inside, if that is not the region of the pillar: with it the totals are those on the game's own map, 花愿镇 302
/// dews and 祈愿树林 82 stars.
const COUNTED: [(&str, &str); 1] = [("3010108", "祈愿树林")];
/// The two stars of the first level belong to 纪念山地, which the game counts as 7; the list says nothing of a way there.
const FIRST: (&str, i64, &str) = ("5000003", 3805, "在开场的教学关卡里");
/// 流浪帽仔 sells eight of the stars of 花愿镇, which the game counts there; the official map only shows the shop.
const SHOP: (i64, u32, &str) = (1435, 8, "向流浪帽仔买，每颗 1 万到 300 万噗灵");
/// Words of a star that leads one away from where it is first seen.
const RUNS: [&str; 5] = ["追", "跟随", "跟着", "逃", "引导"];
/// So many titles are listed of the books in a cave.
const TITLES: usize = 6;
/// A name on so many of the places of a region is the region's.
const NAMED: u32 = 20;
/// Nothing to be collected, but a ride or a toy.
const NOT: [&str; 10] = ["浮絮巨鸥", "飘游热气球", "泡泡乐", "欢跃泡泡桥", "悠游泡泡船", "共享蜗蜗小站", "蜗牛漂流点", "驳行船", "花焰筒", "拉姆，乘风而归"];

#[derive(Deserialize)]
struct Reply<T> { code: i64, info: String, data: Option<List<T>> }
/// `lands`: only of the list of maps.
#[derive(Deserialize)]
struct List<T> { list: Vec<T>, #[serde(rename = "dir_config", default)] lands: Vec<Land> }
/// A country of the open world and what its regions are tagged with.
#[derive(Deserialize)]
struct Land { id: i64, world_id: i64, name: String, tags: Vec<String> }
#[derive(Deserialize)]
struct World { id: i64, #[serde(rename = "map_name")] name: String, #[serde(rename = "map_resource_url")] tiles: String, #[serde(rename = "zoom_range")] zooms: String, #[serde(rename = "map_size")] size: f64, #[serde(rename = "layer_lists", default)] layers: String, #[serde(rename = "place_name", default)] names: String }
/// What a small piece of ground is called; `kind`: `subMap` for a sign that leads to another map.
#[derive(Deserialize)]
struct Name { name: Vec<Word>, coordinates: Vec<Word>, #[serde(rename = "areaType", default)] kind: Option<String> }
#[derive(Deserialize)]
struct Group { id: i64, name: String, catalogs: Vec<Kind> }
#[derive(Deserialize)]
struct Kind { id: i64, name: String, icon: String }
#[derive(Deserialize)]
struct Point<'a> { id: i64, x: f64, y: f64, z: f64, catalog: i64, #[serde(borrow, default)] description: Cow<'a, str>, #[serde(borrow, default)] tag: Cow<'a, str>, #[serde(borrow, default)] stage_id: Cow<'a, str> }
/// What is inside, by the number of the cave. Where it lies there is said elsewhere, one by one, and would help nobody without a map.
#[derive(Deserialize)]
struct Stages<'a> { #[serde(borrow)] stages: BTreeMap<String, Vec<Inside<'a>>> }
#[derive(Deserialize)]
struct Inside<'a> { id: i64, catalog: i64, #[serde(borrow, default)] description: Cow<'a, str> }
/// They are looked at one by one: all at once some ten thousand take many times what is kept of them.
struct Each<'f, 'a>(&'f mut dyn FnMut(Point<'a>));
impl<'a> DeserializeSeed<'a> for Each<'_, 'a> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'a>>(self, d: D) -> Result<(), D::Error> { d.deserialize_any(self) }
}
impl<'a> Visitor<'a> for Each<'_, 'a> {
    type Value = ();
    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("the list of places") }
    fn visit_map<A: MapAccess<'a>>(self, mut m: A) -> Result<(), A::Error> {
        while let Some(key) = m.next_key::<Cow<str>>()? { if key == "list" { m.next_value_seed(Each(&mut *self.0))? } else { m.next_value::<IgnoredAny>()?; } }
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'a>>(self, mut s: A) -> Result<(), A::Error> { while let Some(p) = s.next_element()? { (self.0)(p) } Ok(()) }
}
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

/// A place as it is read; `on`: the floor it lies on, `world`: the map whose chart it is on else.
struct Read { id: i64, kind: i64, world: i64, on: Option<usize>, x: f64, y: f64, z: f64, said: String, tag: usize }
/// Where one goes in, and into what: the number of the cave.
struct Door { stage: String, at: Read }
/// Names on a map, and where in metres.
type Names = Vec<(String, f64, f64)>;
fn nearest(names: &Names, x: f64, y: f64) -> Option<(&str, f64)> { names.iter().map(|n| (n.0.as_str(), (n.1 - x).hypot(n.2 - y))).min_by(|a, b| a.1.total_cmp(&b.1)) }
fn middle(mut all: Vec<f64>) -> Option<f64> { all.sort_unstable_by(f64::total_cmp); all.get(all.len() / 2).copied() }

/// How the game counts these: three dews, two books.
fn many(kind: i64, name: &str, n: usize) -> String { format!("{name} {n} {}", match kind { 12 | 133 | 146 | 168 | 245 | 11 => "颗", 20 => "本", 185 => "张", _ => "个" }) }

/// "微风绿野48号，宝箱里含有设计图": the region, and what else it says.
fn numbered(text: &str) -> Option<(&str, &str)> {
    let (head, rest) = text.split_once('号')?;
    let region = head.trim_end_matches(|c: char| c.is_ascii_digit());
    (region.len() < head.len() && !region.is_empty()).then_some((region, rest.trim_start_matches(['，', ',', ' '])))
}

/// A picture of a floor, where it lies in the open world, and from which height to which it goes.
struct Floor { chart: String, area: i64, name: String, image: String, at: [f64; 2], wide: f64, heights: [f64; 2], order: i64 }

impl minimap::Game for Nikki {
    const MAP: &'static str = "官方大地图";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomLeft, x: 0.0, y: 20.0, long: 9 }];
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(243.0, 165.0, 1.0), (237.5, 185.0, 1.0)], outer: 130.0, inner: 22.0,
        // In the open world, and on the small maps.
        metres: &[0.331, 0.270], first: 2,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        left: 0.0, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        arrow: Arrow { shapes: &[
            Shape { parts: &[&[(0.0, -17.0), (14.3, 13.0), (0.0, 5.3), (-14.3, 13.0)]], edge: 2.8, light: |[r, g, b]| (g.min(b) - r).clamp(0, 45), points: true },
            // The pin that is there instead at times, as while she sits or after a fight.
            Shape { parts: &[&[(-11.0, 8.7), (-14.7, 2.5), (-15.3, -4.7), (-12.5, -11.4), (-7.0, -16.1), (0.0, -17.8), (7.0, -16.1), (12.5, -11.4), (15.3, -4.7), (14.7, 2.5), (11.0, 8.7), (0.0, 21.0)]], edge: 2.8, light: |[_, g, b]| g.min(b).clamp(100, 215), points: false },
        ], reach: 28.0, within: None },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: None, metres: (0.28, 1.8), ground: None },
    };
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", PICTURES)];
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", "https://material.papegames.com/")];
    const MORE: Lists = &[("more.txt", OFFICIAL)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<List<T>, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.code, r.info))
        }
        let List { list: mut worlds, lands } = data::<World>("maps.json", file("maps.json")?)?;
        worlds.sort_by_key(|w| w.id);
        let groups: Vec<Group> = data("kinds.json", file("kinds.json")?)?.list;
        let mut all = Places::default();
        all.tells = Tells { address: "v1/strategy/map/spawner/info", body: r#"{"client_id":1106,"id":{}}"#, at: "/data/creator_post/content" };
        // What each kind is called, and what becomes of it; of what is left out only the group.
        let mut kinds: BTreeMap<i64, (String, Sort)> = BTreeMap::new();
        let known = GROUPS.iter().flat_map(|(id, sort)| groups.iter().filter(move |g| g.id == *id).map(move |g| (g, word(&g.name), *sort)));
        for (g, group, sort) in known.chain(groups.iter().filter(|g| !GROUPS.iter().any(|o| o.0 == g.id)).map(|g| (g, "其他".into(), Sort::Aside))) {
            for k in &g.catalogs {
                let name = word(&k.name);
                let sort = if NOT.contains(&name.as_str()) { Sort::Not("a ride or a toy") } else { sort };
                if let Sort::Once | Sort::Again | Sort::Aside = sort { all.kind(&k.id.to_string(), &name, &group, &k.icon, sort == Sort::Again); }
                if sort == Sort::Aside { all.aside(&k.id.to_string()); }
                kinds.insert(k.id, (if let (Sort::Not(_), false) = (sort, NOT.contains(&name.as_str())) { group.clone() } else { name }, sort));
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
        let called = |id: i64| worlds.iter().find(|w| w.id == id).map_or(String::new(), |w| word(&w.name));
        for f in &mut floors { if let Some(rest) = f.name.strip_prefix(&called(f.area)).filter(|r| !r.is_empty()) { f.name = rest.to_string(); } }
        let names: BTreeMap<i64, Names> = worlds.iter().map(|w| (w.id, inner::<Vec<Name>>(&w.names).unwrap_or_default().into_iter().filter(|n| n.kind.as_deref() != Some("subMap")).filter_map(|n| { let [x, y] = numbers(&chinese(n.coordinates))?; Some((chinese(n.name), x / 100.0, y / 100.0)) }).collect())).collect();

        // The places of one map after the other: they are many. The names of the regions stand only in what is said about some.
        let (mut all_read, mut tags, mut doors): (Vec<Read>, Vec<String>, Vec<Door>) = Default::default();
        // Two maps have the roof of 蜗牛城.
        let mut ids = HashSet::new();
        let mut charts = vec![];
        for w in &worlds {
            let f = format!("places-{}", w.id);
            if !LISTED.contains(&format!("{f}\t")) { all.more.push((f.clone(), format!("{OFFICIAL}spawner/list\tpost\t{{\"client_id\":1106,\"world_id\":\"{}\",\"catalog_type_id\":[]}}", w.id))); }
            let Ok(b) = file(&f) else { continue };
            let text = snappy::unpack(&b).ok_or(format!("{f}: cut off"))?;
            drop(b);
            let own = floors.iter().any(|f| f.chart.starts_with(&format!("{}-", w.id)));
            let zoom = |most: f64| { let [from, to] = numbers(&w.zooms).unwrap_or([2.0, 5.0]); (from.max(0.0) as i32..=to as i32).find(|z| wide(w, *z) / PIXELS as f64 <= most) };
            let (small, large) = (zoom(SMALL * BLUR), zoom(LARGE));
            let last = numbers::<2>(&w.zooms).map_or(DEEPEST, |z| DEEPEST.min(z[1] as i32));
            let fine = zoom(FINE).or(Some(last)).map(|z| z.min(last)).filter(|z| large.is_some_and(|l| *z > l));
            // Which pictures are needed, for each of the sizes.
            let sizes: Vec<i32> = [small, large, fine].into_iter().flatten().collect();
            let mut near: Vec<Vec<bool>> = sizes.iter().map(|z| vec![false; 1 << (2 * z)]).collect();
            Each(&mut |p: Point| {
                if !ids.insert(p.id) { return }
                let shop = p.id == SHOP.0;
                let (kind, sort) = match kinds.get(&p.catalog) { _ if shop => (STAR, Sort::Once), Some(k) => (p.catalog, k.1), None => return all.left(&format!("kind {}", p.catalog), 1, "not on the list of kinds") };
                if let Sort::Not(why) = sort { return all.left(&kinds[&kind].0, 1, why) }
                let (x, y) = (p.x / 100.0, p.y / 100.0);
                let on = floors.iter().position(|f| own && (0.0..f.wide).contains(&(x - f.at[0])) && (0.0..f.wide).contains(&(y - f.at[1])) && (f.heights[0]..f.heights[1]).contains(&p.z));
                if own && on.is_none() { return all.left(&kinds[&kind].0, 1, "on none of the floors of its map") }
                let tag = tags.iter().position(|t| *t == p.tag).unwrap_or_else(|| { tags.push(p.tag.to_string()); tags.len() - 1 });
                let new = || Read { id: p.id, kind, world: if own { WORLD } else { w.id }, on, x, y, z: p.z / 100.0, said: if shop { SHOP.2.into() } else { word(&p.description) }, tag };
                let stage = if p.id == FIRST.1 { FIRST.0 } else { &p.stage_id };
                if sort == Sort::Door || kind == PILLAR && !stage.is_empty() { doors.push(Door { stage: stage.to_string(), at: new() }); }
                if sort == Sort::Door { return }
                all_read.push(new());
                for (z, near) in sizes.iter().zip(&mut near).filter(|_| !own) {
                    let (step, side) = (wide(w, *z), 1 << z);
                    let range = |v: f64| (((v - AROUND).max(0.0) / step) as usize).min(side)..(((v + AROUND).max(0.0) / step) as usize + 1).min(side);
                    for j in range(y) { near[j * side + range(x).start..j * side + range(x).end].fill(true); }
                }
            }).deserialize(&mut json::Deserializer::from_slice(&text)).map_err(|e| format!("{f}: {e}"))?;
            let near = |zoom: i32| sizes.iter().position(|z| *z == zoom).into_iter().flat_map(|k| near[k].iter().enumerate()).filter(|n| *n.1).map(move |(n, _)| ((n % (1 << zoom)) as i32, (n >> zoom) as i32));
            let grid = |zoom: i32, per: f64| {
                let step = wide(w, zoom);
                let tiles: Vec<(i32, i32)> = near(zoom).collect();
                fit(&tiles, step, per, |i, j| format!("{}/{zoom}-{i}-{j}.webp", w.tiles))
            };
            if let Some(z) = small && let Some(g) = grid(z, SMALL) {
                let sharp = |z: i32| grid(z, wide(w, z) / PIXELS as f64);
                // The open world is called as its first country is, and has others.
                charts.push(Chart { id: w.id.to_string(), name: if w.id == WORLD { String::new() } else { word(&w.name) }, small: g, large: large.and_then(sharp), fine: fine.and_then(sharp), ..Chart::default() });
                for (name, x, y) in &names[&w.id] { all.text(&w.id.to_string(), *x, *y, name); }
            }
        }
        // A map with the tag of an earlier one is a part of it.
        let mut had: BTreeMap<usize, i64> = BTreeMap::new();
        let mut within: BTreeMap<String, String> = BTreeMap::new();
        for w in worlds.iter().filter(|w| w.id != WORLD && !floors.iter().any(|f| f.area == w.id)) {
            let tag = all_read.iter().find(|p| p.world == w.id).map(|p| p.tag);
            let of = tag.filter(|t| !tags[*t].is_empty()).map(|t| *had.entry(t).or_insert(w.id)).filter(|o| *o != w.id);
            if let Some(o) = of { within.insert(w.id.to_string(), o.to_string()); }
            all.area_in(&w.id.to_string(), &word(&w.name), &of.map_or(String::new(), |o| o.to_string()));
        }
        // Only the open world is sorted into countries.
        let of_land = |tag: usize| lands.iter().find(|l| l.world_id == WORLD && l.tags.contains(&tags[tag])).map_or(String::new(), |l| format!("land-{}", l.id));
        for l in lands.iter().filter(|l| l.world_id == WORLD) { all.area(&format!("land-{}", l.id), &word(&l.name)); }
        all.area(&WORLD.to_string(), &called(WORLD));
        let regions = Regions::of(&all_read, &tags, &names[&WORLD], &of_land, &mut all);
        for f in &floors {
            // It lies where most on it is tagged with: in a region, whose number in the game has what is here too, or only in a country.
            let mut of: BTreeMap<usize, usize> = BTreeMap::new();
            for p in all_read.iter().filter(|p| p.on.is_some_and(|o| floors[o].area == f.area)) { *of.entry(p.tag).or_default() += 1; }
            let Some(tag) = of.into_iter().max_by_key(|t| t.1).map(|t| t.0) else { continue };
            let region = regions.all.iter().find(|r| r.0 == tag).map(|r| r.2.clone());
            if let Some(r) = &region { within.insert(f.area.to_string(), r.clone()); }
            all.area_in(&f.area.to_string(), &called(f.area), &region.unwrap_or_else(|| of_land(tag)));
        }
        let place = |p: &Read| match p.on {
            Some(o) => (floors[o].chart.clone(), floors[o].area.to_string()),
            None if p.world == WORLD => (WORLD.to_string(), regions.at(p)),
            None => (p.world.to_string(), p.world.to_string()),
        };

        // On a floor that says all of how high it is.
        let lies = |p: &Read, id: i64| known::high(id).filter(|_| p.on.is_none()).map(Lies::Metres);
        let mut piles: BTreeMap<(i64, String), Vec<&Read>> = BTreeMap::new();
        self.picked.spots.clear();
        let mut totals: BTreeMap<(String, usize), [u32; 2]> = BTreeMap::new();
        let mut counts = |area: &str, kind: i64, n: usize| {
            let Some((pair, i)) = PAIRS.iter().enumerate().find_map(|(p, k)| Some((p, k.iter().position(|k| *k == kind)?))) else { return };
            for a in std::iter::successors(Some(area), |a| within.get(*a).map(String::as_str)) { totals.entry((a.into(), pair)).or_default()[i] += n as u32; }
        };
        for p in &all_read {
            let (chart, area) = place(p);
            if PILED.contains(&p.kind) { piles.entry((p.kind, chart)).or_default().push(p); continue }
            let kind = &kinds[&p.kind].0;
            let count = if p.id == SHOP.0 { SHOP.1 } else { 1 };
            let (region, tip) = numbered(&p.said).map_or(("", p.said.as_str()), |(r, t)| (r, t));
            // Books and games have names of their own, what the others say is a hint.
            let (name, tip) = if tip.starts_with('《') || tip.chars().count() <= 14 && region.is_empty() && !tip.contains("采集") && !tip.contains("出现") { (tip, "") } else { ("", tip) };
            let tip = tip.strip_prefix("可能在该钓鱼点出现的鱼类：").unwrap_or(tip);
            if picked::MEANT.contains(&p.kind) { self.picked.spots.push(Spot { id: p.id.to_string(), kind: p.kind, chart: chart.clone(), x: p.x, y: p.y, count, runs: p.kind == STAR && (known::runs(p.id) || RUNS.iter().any(|w| tip.contains(w))) }); }
            counts(&area, p.kind, count as usize);
            let several = many(p.kind, kind, count as usize);
            all.place(Place { id: &p.id.to_string(), kind: &p.kind.to_string(), name: if count > 1 { &several } else if name == kind { "" } else { name }, count, area: &area, chart: &chart, x: p.x, y: p.y, z: Some(p.z), lies: lies(p, p.id), tip, told: &if known::told(p.id) { p.id.to_string() } else { String::new() }, photo: &known::photo(p.id).unwrap_or_default(), ..Place::default() });
        }
        for ((kind, chart), dews) in piles {
            for pile in lump::lumps(&dews.iter().map(|d| (d.x, d.y, d.z)).collect::<Vec<_>>()) {
                let of: Vec<&Read> = pile.into_iter().map(|i| dews[i]).collect();
                let n = of.len();
                let least = of.iter().map(|d| d.id).min().unwrap_or(0);
                let middle = |v: &dyn Fn(&Read) -> f64| of.iter().map(|d| v(d)).sum::<f64>() / n as f64;
                // The one of them that has more to say.
                let best = of.iter().map(|d| d.id).filter(|i| known::has(*i)).max_by_key(|i| known::told(*i)).unwrap_or(0);
                let old: Vec<String> = if n > 1 { of.iter().map(|d| d.id.to_string()).collect() } else { vec![] };
                let area = place(of[0]).1;
                counts(&area, kind, n);
                let id = if n > 1 { format!("d{least}") } else { least.to_string() };
                self.picked.spots.push(Spot { id: id.clone(), kind, chart: chart.clone(), x: middle(&|d| d.x), y: middle(&|d| d.y), count: n as u32, runs: false });
                all.place(Place {
                    id: &id, kind: &kind.to_string(), name: &if n > 1 { many(kind, &kinds[&kind].0, n) } else { String::new() }, area: &area, chart: &chart,
                    x: middle(&|d| d.x), y: middle(&|d| d.y), z: Some(middle(&|d| d.z)), lies: lies(of[0], best), told: &if known::told(best) { best.to_string() } else { String::new() }, photo: &known::photo(best).unwrap_or_default(), count: n as u32, of: &old, ..Place::default()
                });
            }
        }
        // Every entrance is a spot on the way.
        let named = |area: &str| regions.name(area).map_or_else(|| called(area.parse().unwrap_or(0)), str::to_string);
        let beside = |p: &Read| match names.get(&p.world).and_then(|n| nearest(n, p.x, p.y)).filter(|n| n.1 < BESIDE) { Some((n, _)) => format!("{n}附近"), None => named(&place(p).1) };
        let mut ways: BTreeMap<&str, Vec<&Read>> = BTreeMap::new();
        for d in &doors {
            ways.entry(&d.stage).or_default().push(&d.at);
            if d.at.kind != PILLAR { all.lamp(&format!("door-{}", d.at.id), &place(&d.at).0, d.at.x, d.at.y, "door", &if d.at.said.is_empty() { format!("{}的{}", beside(&d.at), kinds[&d.at.kind].0) } else { d.at.said.clone() }, ""); }
        }
        for of in ways.values_mut() { of.sort_by_key(|d| (d.kind == PILLAR, d.id)); }
        // What is inside stands at the first entrance, or where there is none at the pillar: each kind of it is one place, for nobody can say more of
        // where it is. Without this list the rest is there.
        if let Ok(b) = file("stages.json") {
            let text = snappy::unpack(&b).ok_or("stages.json: cut off")?;
            let read: Stages = json::from_slice(&text).map_err(|e| format!("stages.json: {e}"))?;
            for (stage, inside) in read.stages {
                let ways = ways.get(stage.as_str()).map_or(&[][..], |w| w);
                let mut of: BTreeMap<i64, Vec<Inside>> = BTreeMap::new();
                for i in inside {
                    if !ids.insert(i.id) { continue }
                    let why = match kinds.get(&i.catalog).map(|k| k.1) { Some(Sort::Once) if ways.is_empty() => "in a cave to which no door is known", Some(Sort::Once) => { of.entry(i.catalog).or_default().push(i); continue } Some(Sort::Not(why)) => why, _ => "in a cave of which there is no map" };
                    all.left(&kinds.get(&i.catalog).map_or_else(|| format!("kind {}", i.catalog), |k| k.0.clone()), 1, why);
                }
                let Some(door) = ways.first().filter(|_| !of.is_empty()) else { continue };
                let (chart, mut area) = place(door);
                if let Some(r) = COUNTED.iter().find(|c| c.0 == stage).and_then(|c| regions.named(c.1)) { area = r.into(); }
                let at = if stage == FIRST.0 { FIRST.2.to_string() } else {
                    match (door.kind, ways.iter().map(|d| &d.said).find(|n| !n.is_empty())) {
                        (PILLAR, Some(n)) => format!("从「{n}」流转之柱进副本"), (PILLAR, None) => format!("从{}的流转之柱进副本", beside(door)),
                        (_, Some(n)) => format!("在「{n}」里"),
                        (kind, None) => format!("{}的{}", beside(door), match kind { CAVE => "洞里", HOUSE => "屋里", SCROLL => "画里", CELLAR => "地下", _ => "里面" }),
                    }
                };
                // With several doors he takes the nearest. No map shows where he is behind them: they meet in a spot that lies nowhere.
                let entrances: Vec<String> = ways.iter().filter(|d| d.kind != PILLAR).map(|d| format!("door-{}", d.id)).collect();
                let meet = format!("in{stage}");
                if entrances.len() > 1 {
                    all.lamp(&meet, "", 0.0, 0.0, "door", &at, "");
                    for e in &entrances { all.link(e, &meet, "door", false); }
                }
                for (kind, l) in of {
                    counts(&area, kind, l.len());
                    let id = format!("{meet}-{kind}");
                    match &entrances[..] { [] => {}, [one] => all.link(one, &id, "door", false), _ => all.link(&meet, &id, "", false) }
                    let names: Vec<String> = l.iter().map(|i| word(&i.description)).map(|d| numbered(&d).map_or(d.clone(), |n| n.1.to_string())).filter(|n| !n.is_empty()).collect();
                    let name = if l.len() > 1 { many(kind, &kinds[&kind].0, l.len()) } else { names.first().filter(|n| n.starts_with('《')).cloned().unwrap_or_default() };
                    let tip = if names.len() == 1 && names[0] == name { String::new() } else if names.len() > TITLES { format!("{} 等", names[..TITLES].join("，")) } else { names.join("，") };
                    all.place(Place { id: &id, kind: &kind.to_string(), name: &name, area: &area, chart: &chart, x: door.x, y: door.y, z: Some(door.z), at: &at, tip: &tip, photo: &known::photo(door.id).unwrap_or_default(), count: l.len() as u32, ..Place::default() });
                }
            }
        }
        self.totals = totals.into_iter().map(|((area, pair), all)| Total { area, pair, all }).collect();
        for (i, f) in floors.iter().enumerate() {
            let Some(address) = f.image.strip_prefix("https://assets.papegames.com/") else { continue };
            let one = |px: u32| Grid { size: (px, px), x: f.at[0], y: f.at[1], per: f.wide / px as f64, tiles: vec![Tile { name: format!("{}-{px}.webp", f.chart), address: format!("{address}?x-oss-process=image/resize,w_{px}/format,webp"), at: (0, 0), wide: px, high: px, light: 1.0, per: 1.0 }], ground: Some(PAPER), levels: None, curve: &[] };
            // Nothing says whether it lies above the ground, but what is on it lies higher than what is there in the open world, or lower.
            let high = |on: &dyn Fn(&Read) -> bool| middle(all_read.iter().filter(|p| on(p)).map(|p| p.z).collect());
            let there = |p: &Read| p.world == WORLD && p.on.is_none() && (0.0..f.wide).contains(&(p.x - f.at[0])) && (0.0..f.wide).contains(&(p.y - f.at[1]));
            let above = high(&|p| p.on == Some(i)).zip(high(&there)).is_some_and(|(own, open)| own > open);
            charts.push(Chart { id: f.chart.clone(), floor: f.name.clone(), area: f.area.to_string(), world: WORLD.to_string(), above, within: Some([f.at[0], f.at[1], f.at[0] + f.wide, f.at[1] + f.wide]), small: one((f.wide / SMALL).round() as u32), large: Some(one((f.wide / LARGE).round() as u32 * 2)), fine: Some(one(SHARP)), ..Chart::default() });
        }
        if charts.is_empty() { return Err("maps.json: no map".into()) }
        // The first says how many metres a pixel of the small ones has.
        charts.sort_by_key(|c| c.id != WORLD.to_string());
        Ok(all.made(charts))
    }
    fn takes() -> bool { true }
    const CLUES: &'static [Clue] = &[picked::CLUE];
    fn opened(&mut self, shown: Option<&Shown>, _: &See) -> Told {
        let Some([stars, dews]) = shown.and_then(|_| counted::look()) else { return Told::default() };
        let mut of = self.totals.iter().filter(|t| t.all == [stars[1], dews[1]]);
        let (Some(t), None) = (of.next(), of.next()) else { log(&format!("the map says {} stars and {} dews: no region of ours", stars[1], dews[1])); return Told::default() };
        let one = |i: usize, n: [u32; 2]| Count { area: t.area.clone(), kinds: vec![PAIRS[t.pair][i].to_string()], got: n[0], all: n[1] };
        Told { counts: vec![one(0, stars), one(1, dews)], ..Told::default() }
    }
    fn clue(&mut self, _: &str, see: &See) -> Told { Told { taken: self.picked.changed(see), ..Told::default() } }
    fn plays(&mut self, who: Plays) -> Vec<String> { self.picked.plays(who) }
}

/// The regions of the open world. Their names stand only in what is said about some places; two of them can have one tag.
struct Regions<'a> { read: &'a [Read], tags: &'a [String], names: &'a Names, /// Tag, name, id; the first of a tag has most of it.
    all: Vec<(usize, String, String)>, /// Of the tags with several: some places with the name that is said there.
    some: Vec<(usize, usize, f64, f64)>, /// The tags of which no place says a name, and where such a place belongs: into its country, or nowhere if there are few of them.
    bare: BTreeMap<usize, Option<String>> }
fn away(p: &Read, x: f64, y: f64) -> f64 { (x - p.x).powi(2) + (y - p.y).powi(2) }
fn open(read: &[Read]) -> impl Iterator<Item = &Read> { read.iter().filter(|p| p.on.is_none() && p.world == WORLD) }
impl<'a> Regions<'a> {
    /// `land`: the id of the country with this tag, or nothing.
    fn of(read: &'a [Read], tags: &'a [String], names: &'a Names, land: &dyn Fn(usize) -> String, areas: &mut Places) -> Regions<'a> {
        let mut said: BTreeMap<&str, BTreeMap<usize, u32>> = BTreeMap::new();
        for p in open(read) { if let Some((name, _)) = numbered(&p.said) { *said.entry(name).or_default().entry(p.tag).or_default() += 1; } }
        let mut found: Vec<(u32, usize, &str)> = said.iter().filter_map(|(name, of)| { let (tag, n) = of.iter().max_by_key(|o| o.1)?; Some((*n, *tag, *name)) }).collect();
        found.sort_unstable_by(|a, b| b.cmp(a));
        // In the order in which they came into the game, and how many places each has.
        let mut first: BTreeMap<usize, (i64, u32)> = BTreeMap::new();
        for p in open(read) { let f = first.entry(p.tag).or_insert((p.id, 0)); *f = (p.id.min(f.0), f.1 + 1); }
        let mut order: Vec<usize> = first.keys().copied().collect();
        order.sort_by_key(|t| first[t]);
        let mut r = Regions { read, tags, names, all: vec![], some: vec![], bare: BTreeMap::new() };
        for tag in order {
            let own: Vec<_> = found.iter().filter(|n| n.1 == tag).enumerate().filter(|(i, n)| *i == 0 || n.0 >= NAMED).map(|n| n.1).collect();
            if own.is_empty() { r.bare.insert(tag, Some(land(tag)).filter(|l| !l.is_empty() && first[&tag].1 >= NAMED)); }
            for (i, (_, _, name)) in own.iter().enumerate() {
                let id = if i == 0 { format!("region-{}", tags[tag]) } else { format!("region-{}-{name}", tags[tag]) };
                areas.area_in(&id, name, &land(tag));
                r.all.push((tag, name.to_string(), id));
            }
        }
        let several: HashSet<usize> = r.all.windows(2).filter(|w| w[0].0 == w[1].0).map(|w| w[0].0).collect();
        r.some = open(read).filter(|p| several.contains(&p.tag)).filter_map(|p| { let name = numbered(&p.said)?.0; Some((p.tag, r.all.iter().position(|o| o.0 == p.tag && o.1 == name)?, p.x, p.y)) }).collect();
        r
    }
    fn named(&self, name: &str) -> Option<&str> { self.all.iter().find(|r| r.1 == name).map(|r| r.2.as_str()) }
    fn name(&self, id: &str) -> Option<&str> { self.all.iter().find(|r| r.2 == id).map(|r| r.1.as_str()) }
    fn at(&self, p: &Read) -> String {
        if self.tags[p.tag] == BAY.0 && nearest(self.names, p.x, p.y).is_some_and(|n| n.0 == BAY.1) && let Some(r) = self.named(BAY.2) { return r.into() }
        if let Some(r) = numbered(&p.said).and_then(|n| self.named(n.0)) { return r.into() }
        if let Some(s) = self.some.iter().filter(|s| s.0 == p.tag).min_by(|a, b| away(p, a.2, a.3).total_cmp(&away(p, b.2, b.3))) { return self.all[s.1].2.clone() }
        if let Some(r) = self.all.iter().find(|r| r.0 == p.tag) { return r.2.clone() }
        if let Some(Some(land)) = self.bare.get(&p.tag) { return land.clone() }
        // Of a few nothing is said: they are of the region around them.
        open(self.read).filter(|o| self.all.iter().any(|r| r.0 == o.tag)).min_by(|a, b| away(p, a.x, a.y).total_cmp(&away(p, b.x, b.y))).map_or_else(|| WORLD.to_string(), |o| self.at(o))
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
        tiles: tiles.iter().map(|&(i, j)| { let name = name(i, j); Tile { address: format!("maps/{name}"), name, at: (to(i) - least.0, to(j) - least.1), wide: (step / per).ceil() as u32, high: (step / per).ceil() as u32, light: 1.0, per: PIXELS as f64 * per / step } }).collect(), ground: None, levels: None, curve: &[],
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

    /// What was picked up in recordings that stay on this PC, and where the player stood: PICKS=<file>, each line a time, the lines of the
    /// game, x and y, how sure that is, and how many seconds old. It says what would be marked.
    #[test]
    fn picked_up_in_a_recording() {
        let Ok(list) = std::env::var("PICKS") else { return };
        use picked::Line;
        let (mut nikki, ..) = made(&official).unwrap();
        for l in std::fs::read_to_string(list).unwrap().lines() {
            let w: Vec<&str> = l.split(' ').collect();
            let [t, lines, x, y, _, ago] = w[..] else { println!("{l}"); continue };
            let lines: Vec<Line> = lines.split('+').map(|l| { let (k, n) = l.trim_end_matches(')').split_once('(').unwrap(); let n: u32 = n.parse().unwrap(); match k { "Kind" => Line::Kind(n as i64), "Diamonds" => Line::Diamonds(n), _ => Line::Experience(n) } }).collect();
            let now = (t.parse::<f64>().unwrap() * 1000.0) as u64 + 10_000;
            let see = |now| See { now, chart: Some("1"), x: x.parse().unwrap(), y: y.parse().unwrap(), z: None, ago: (ago.parse::<f64>().unwrap() * 1000.0) as u64, metres: 0.3, turn: 0.0, arrow: &|| None };
            let told: Vec<String> = [now, now + 200].into_iter().flat_map(|n| nikki.picked.read(&lines, &see(n))).collect();
            println!("{l} => {}", told.join(" "));
        }
    }

    /// What the official map gave on 2026-12-30, if it is here.
    fn official(f: &str) -> Result<Vec<u8>, String> { std::fs::read(std::path::Path::new("../../local/研究/无限暖暖/data/official").join(if f.ends_with(".json") { f.into() } else { format!("{f}.json") })).map_err(|e| e.to_string()) }
    fn made(file: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Option<(Nikki, Made, json::Value)> {
        use minimap::Game;
        official("maps.json").ok()?;
        let mut nikki = Nikki::default();
        let made = nikki.read(file, &Settings(vec![])).unwrap();
        let v = json::from_str(&made.places).unwrap();
        Some((nikki, made, v))
    }
    fn list<'a>(v: &'a json::Value, key: &str) -> &'a [json::Value] { v[key].as_array().unwrap() }
    fn number(p: &json::Value) -> u64 { p["count"].as_u64().unwrap_or(1) }
    /// Of this kind in the region of this name and in what lies in it; a country can be called as one of its regions.
    fn count(v: &json::Value, area: &str, kind: &str) -> u64 {
        let id = &list(v, "areas").iter().rfind(|a| a["name"] == area).unwrap()["id"];
        list(v, "places").iter().filter(|p| p["kind"] == kind && (p["area"] == *id || list(v, "areas").iter().any(|a| a["id"] == p["area"] && a["in"] == *id))).map(number).sum()
    }

    /// Every region has as many as the game itself says on its opened map.
    #[test]
    fn as_many_as_the_game_says() {
        let began = std::time::Instant::now();
        let Some((nikki, made, v)) = made(&official) else { return };
        println!("read in {:?}, {} KB", began.elapsed(), made.places.len() / 1024);
        if let Ok(to) = std::env::var("DUMP") { std::fs::write(to, &made.places).unwrap(); }
        for (area, stars, dews) in [("纪念山地", 7, 31), ("石树田无人区", 96, 513), ("小石树田村", 26, 158), ("磐城", 214, 1196), ("蜗牛城", 39, 285), ("微风绿野", 96, 531), ("祈愿树林", 82, 458), /* The game has 225 stars there: nobody says where eight of them are. */ ("西西亚", 217, 1138), ("茜尔梅斯", 103, 722)] {
            assert_eq!((count(&v, area, "11"), count(&v, area, "12")), (stars, dews), "{area}");
        }
        for t in &nikki.totals {
            println!("{} {:?} {:?}", t.area, PAIRS[t.pair], t.all);
            assert_eq!(nikki.totals.iter().filter(|o| o.all == t.all).count(), 1, "{}: told by its totals", t.area);
            // `collect` believes the game only if it counts as many.
            for (k, all) in PAIRS[t.pair].iter().zip(t.all) { let name = list(&v, "areas").iter().find(|a| a["id"] == t.area.as_str()).unwrap()["name"].as_str().unwrap(); assert_eq!(count(&v, name, &k.to_string()), all as u64, "{name}"); }
        }
        assert_eq!((count(&v, "花愿镇", "12"), count(&v, "巨木之森", "11"), count(&v, "花焰群岛", "132"), count(&v, "花焰群岛", "133"), count(&v, "丹青屿", "167"), count(&v, "丹青屿", "168")), (302, 211, 56, 261, 68, 389));
    }

    /// Everything the source has is on the map, or the log says why not.
    #[test]
    fn nothing_is_lost_without_a_word() {
        let Some((_, made, v)) = made(&official) else { return };
        let maps: List<World> = json::from_slice::<Reply<World>>(&official("maps.json").unwrap()).unwrap().data.unwrap();
        let mut all = HashSet::new();
        for w in &maps.list { Each(&mut |p: Point| { all.insert(p.id); }).deserialize(&mut json::Deserializer::from_slice(&snappy::unpack(&official(&format!("places-{}", w.id)).unwrap()).unwrap())).unwrap(); }
        let on_maps = all.len();
        let text = snappy::unpack(&official("stages.json").unwrap()).unwrap();
        for i in json::from_slice::<Stages>(&text).unwrap().stages.into_values().flatten() { all.insert(i.id); }
        for l in &made.left { println!("{l}"); }
        let left: u64 = made.left.iter().map(|l| l.split(", ").nth(1).unwrap().split(':').next().unwrap().parse::<u64>().unwrap()).sum();
        let things: u64 = list(&v, "places").iter().map(number).sum::<u64>() - SHOP.1 as u64 + 1;
        let doors = list(&v, "lamps").iter().filter(|l| l["chart"].is_string()).count() as u64;
        let inside: u64 = list(&v, "places").iter().filter(|p| p["id"].as_str().unwrap().starts_with("in")).map(number).sum();
        println!("{on_maps} on the maps and {} in caves; {things} on ours, {inside} of them in caves, {doors} entrances, {left} left out", all.len() - on_maps);
        assert_eq!(all.len() as u64, things + doors + left);
        assert_eq!((inside, doors), (1921, 148));
        let aside: Vec<_> = list(&v, "kinds").iter().filter(|k| k["aside"] == true).map(|k| k["name"].as_str().unwrap()).collect();
        assert_eq!(aside, ["流转之柱", "奇境画轴"]);
    }

    #[test]
    fn countries_floors_and_names() {
        let Some((_, made, v)) = made(&official) else { return };
        let area = |id: &str| list(&v, "areas").iter().find(|a| a["id"] == id).unwrap_or_else(|| panic!("{id}"));
        assert!(!list(&v, "areas").iter().any(|a| a["name"] == "其他" || a["name"] == ""));
        for r in list(&v, "areas").iter().filter(|a| a["id"].as_str().unwrap().starts_with("region-")) { println!("{} in {}", r["name"], area(r["in"].as_str().unwrap())["name"]); }
        assert_eq!(["1010202", "12000043", "region-Xiermeisi", "region-GiantsCity", "region-Florawish"].map(|i| area(area(i)["in"].as_str().unwrap())["name"].as_str().unwrap()), ["伊赞之土", "西西亚", "西西亚", "伊赞之土", "心愿原野"]);
        let floors: Vec<_> = made.charts.iter().filter(|c| !c.area.is_empty()).map(|c| (c.floor.as_str(), c.above)).collect();
        assert_eq!(floors, [("壳顶", true), ("三层", true), ("二层", true), ("一层", true), ("", false)]);
        for c in &made.charts { println!("{} {:.3} {:?} {:?}", c.id, c.small.per, c.large.as_ref().map(|g| g.per), c.fine.as_ref().map(|g| (g.per, g.tiles.len()))); }
        assert!(made.charts.iter().all(|c| c.fine.is_none() == (c.id == "1")));
        assert_eq!(list(&v, "names").len(), 145);
        assert!(list(&v, "places").iter().any(|p| p["lies"].is_number()) && !list(&v, "places").iter().any(|p| p["lies"].is_number() && p["chart"].as_str().unwrap().contains('-')), "what is on a floor says nothing of the ground");
        assert!(!list(&v, "places").iter().any(|p| p["at"].as_str().is_some_and(|a| a == "在屋里" || a == "在洞里" || a.contains("这根"))));
        println!("{:?}", list(&v, "places").iter().filter_map(|p| p["at"].as_str()).filter(|a| a.contains('的') && !a.contains('「')).collect::<HashSet<_>>());
        println!("{:?}", list(&v, "lamps").iter().filter_map(|p| p["words"].as_str()).filter(|a| a.contains("入口")).collect::<HashSet<_>>());
    }

    /// Each entrance of a cave leads to all that is in it, whichever of them he comes to first.
    #[test]
    fn every_entrance_leads_in() {
        let Some((_, _, v)) = made(&official) else { return };
        let ids: HashSet<&str> = ["places", "lamps"].iter().flat_map(|k| list(&v, k)).map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), list(&v, "places").len() + list(&v, "lamps").len());
        let mut to: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for l in list(&v, "links") { let [a, b] = ["from", "to"].map(|k| l[k].as_str().unwrap()); assert!(ids.contains(a) && ids.contains(b), "{l}"); to.entry(a).or_default().push(b); }
        let reach = |door: i64| { let mut all: Vec<&str> = to.get(format!("door-{door}").as_str()).cloned().unwrap_or_default(); if let [one] = all[..] && let Some(more) = to.get(one) { all = more.clone(); } all.sort_unstable(); all };
        // 大磐教秘密洞穴 has two, 巨兽堡垒地下排水遗迹 five.
        for doors in [&[59717, 59718][..], &[59727, 59728, 59729, 59730, 59731]] {
            for d in doors { assert_eq!(reach(*d), reach(doors[0])); }
            assert!(reach(doors[0]).len() >= 4, "{:?}", reach(doors[0]));
        }
        let shut = list(&v, "lamps").iter().filter(|l| l["chart"].is_string() && !to.contains_key(l["id"].as_str().unwrap())).count();
        println!("{} links, {} caves with several entrances, {shut} entrances behind which nothing is to be collected", list(&v, "links").len(), list(&v, "lamps").iter().filter(|l| l["chart"].is_null()).count());
        for (door, inside) in [(151396, "in12000055-12"), (36799, "in10000031-20")] { assert!(reach(door).contains(&inside), "{door}"); }
    }

    /// A map, a region and a kind that this plugin has never heard of, as a new version of the game brings them.
    #[test]
    fn a_new_map_comes_by_itself() {
        let zh = |t: &str| json::to_string(&json::json!([{ "lang": "zh-cn", "text": t }]).to_string()).unwrap();
        let packed = |v: json::Value| { let b = v.to_string().into_bytes(); let (mut n, mut out) = (b.len(), vec![]); while n > 127 { out.push(n as u8 & 127 | 128); n >>= 7; } out.push(n as u8); for c in b.chunks(60) { out.push((c.len() as u8 - 1) << 2); out.extend(c); } out };
        let there = std::cell::Cell::new(false);
        let file = |f: &str| -> Result<Vec<u8>, String> {
            let edited = |change: &dyn Fn(&mut Vec<json::Value>)| { let mut v: json::Value = json::from_slice(&official(f)?).unwrap(); change(v["data"]["list"].as_array_mut().unwrap()); Ok(v.to_string().into_bytes()) };
            match f {
                "maps.json" => edited(&|l| { let mut new = l.iter().find(|w| w["id"] == 10000002).unwrap().clone(); (new["id"], new["map_name"], new["map_resource_url"], new["place_name"]) = (99.into(), zh("镜中岛").into(), "tiles-new".into(), "".into()); l.push(new); }),
                "kinds.json" => edited(&|l| l.push(json::json!({ "id": 77, "name": zh("新玩意"), "catalogs": [{ "id": 777, "name": zh("镜片"), "icon": "https://webstatic.papegames.com/x.png" }] }))),
                "places-99" if there.get() => {
                    let all = [(777, 1), (12, 2), (888, 3)].map(|(k, i)| json::json!({ "id": 9_000_000 + i, "x": 50_000.0, "y": 60_000.0 + 2000.0 * i as f64, "z": 0.0, "catalog": k, "description": "", "tag": "EM_99", "stage_id": "" }));
                    Ok(packed(json::json!({ "list": all })))
                }
                "places-99" => Err("not there".into()),
                f => official(f),
            }
        };
        let Some((_, before, old)) = made(&file) else { return };
        assert_eq!(before.more, [("places-99".to_string(), format!("{OFFICIAL}spawner/list\tpost\t{{\"client_id\":1106,\"world_id\":\"99\",\"catalog_type_id\":[]}}"))]);
        assert!(made(&official).unwrap().1.more.is_empty() && !before.charts.iter().any(|c| c.id == "99"));
        there.set(true);
        let (_, now, v) = made(&file).unwrap();
        assert_eq!((now.more.len(), list(&v, "places").len()), (1, list(&old, "places").len() + 2), "the list stays, so that the file does");
        let chart = now.charts.iter().find(|c| c.id == "99").unwrap();
        assert!(chart.name == "镜中岛" && chart.compared() && chart.picture().is_some());
        let kind = list(&v, "kinds").iter().find(|k| k["id"] == "777").unwrap();
        assert_eq!((&kind["name"], &kind["group"], &kind["aside"]), (&"镜片".into(), &"其他".into(), &true.into()));
        assert!(now.left.iter().any(|l| l.contains("kind 888, 1")));
    }
}
