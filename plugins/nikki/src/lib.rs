//! 《无限暖暖》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; every map begins at 0
//! and is as wide as it says, in 2^zoom pictures. Some have floors, a picture for each, which lie in the coordinates of the open world.
mod counted;
mod known;
mod lump;
mod picked;
mod snappy;

use minimap::buoy::{Corner, Settings, json, log};
use minimap::map::{Place, Places, Tells};
use minimap::{Arrow, Chart, Clue, Count, Grid, Look, Made, Open, See, Shown, Tile, Told};
use counted::{PAIRS, Total};
use picked::{Picked, Spot};
use serde::Deserialize;
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};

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
/// So many metres around a place the map is of use.
const AROUND: f64 = 150.0;
/// How bright the paper is that floors are drawn on: the rest of their pictures is empty.
const PAPER: u8 = 180;
const PICTURES: &str = "https://webstatic.papegames.com/";
/// The groups, by their number, and whether what is in them grows again. The others are shops, ways, and enemies.
const GROUPS: [(i64, bool); 10] = [(2, false), (14, false), (15, false), (23, false), (32, true), (17, true), (18, true), (19, true), (33, true), (20, true)];
/// Dews and what stands for them on the small maps: they lie in piles.
const PILED: [i64; 5] = [12, 133, 146, 168, 245];
/// What is inside a cave or a house the map does not show, only where one goes in: by an entrance, or from one of the pillars.
const DOORS: [i64; 3] = [100, 141, PILLAR];
const PILLAR: i64 = 10;
const STAR: i64 = 11;
const HOUSE: i64 = 141;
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
const LISTED: usize = 6;
/// A name on so many of the places of a region is the region's.
const NAMED: u32 = 20;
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
/// Where one goes into a cave.
struct Door { kind: i64, id: i64, at: Read }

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
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(243.0, 165.0, 1.0), (237.5, 185.0, 1.0)], outer: 130.0, inner: 22.0,
        // In the open world, and on the small maps.
        metres: &[0.331, 0.270], first: 2,
        sign: |[r, g, b]| r.min(g).min(b) >= 235,
        left: 0.0, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| g >= 175 && g - r >= 28 && b - r >= 25, reach: 28.0, size: (150.0, 1300.0), within: None },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: None, metres: (0.28, 1.8), ground: None },
    };
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", PICTURES)];
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", "https://material.papegames.com/")];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<Vec<T>, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.map(|d| d.list).ok_or(format!("{name}: {} {}", r.code, r.info))
        }
        let mut worlds: Vec<World> = data("maps.json", file("maps.json")?)?;
        worlds.sort_by_key(|w| w.id);
        let groups: Vec<Group> = data("kinds.json", file("kinds.json")?)?;
        let mut all = Places::default();
        all.tells = Tells { address: "v1/strategy/map/spawner/info", body: r#"{"client_id":1106,"id":{}}"#, at: "/data/creator_post/content" };
        let (mut kinds, mut again): (BTreeMap<i64, String>, HashSet<i64>) = Default::default();
        for (g, grows) in GROUPS {
            for (g, k) in groups.iter().filter(|o| o.id == g).flat_map(|g| g.catalogs.iter().map(move |k| (g, k))) {
                let name = word(&k.name);
                if NOT.contains(&name.as_str()) { continue }
                all.kind(&k.id.to_string(), &name, &word(&g.name), &k.icon, grows);
                if grows { again.insert(k.id); }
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
        let (mut all_read, mut tags, mut doors): (Vec<Read>, Vec<String>, HashMap<String, Door>) = Default::default();
        let mut charts = vec![];
        for w in &worlds {
            let f = format!("places-{}", w.id);
            let Ok(b) = file(&f) else { continue };
            let text = snappy::unpack(&b).ok_or(format!("{f}: cut off"))?;
            drop(b);
            let own = floors.iter().any(|f| f.chart.starts_with(&format!("{}-", w.id)));
            let zoom = |most: f64| { let [from, to] = numbers(&w.zooms).unwrap_or([2.0, 5.0]); (from.max(0.0) as i32..=to as i32).find(|z| wide(w, *z) / PIXELS as f64 <= most) };
            let (small, large) = (zoom(SMALL * BLUR), zoom(LARGE));
            // Which pictures are needed, for each of the two sizes.
            let sizes: Vec<i32> = [small, large].into_iter().flatten().collect();
            let mut near: Vec<Vec<bool>> = sizes.iter().map(|z| vec![false; 1 << (2 * z)]).collect();
            Each(&mut |p: Point| {
                let door = DOORS.contains(&p.catalog) && (!p.stage_id.is_empty() || p.id == FIRST.1);
                let shop = p.id == SHOP.0;
                if !door && !shop && !kinds.contains_key(&p.catalog) { return }
                let (x, y) = (p.x / 100.0, p.y / 100.0);
                let on = floors.iter().position(|f| own && (0.0..f.wide).contains(&(x - f.at[0])) && (0.0..f.wide).contains(&(y - f.at[1])) && (f.heights[0]..f.heights[1]).contains(&p.z));
                let tag = tags.iter().position(|t| *t == p.tag).unwrap_or_else(|| { tags.push(p.tag.to_string()); tags.len() - 1 });
                let new = Read { id: p.id, kind: if shop { STAR } else { p.catalog }, world: if own { WORLD } else { w.id }, on, x, y, z: p.z / 100.0, said: if shop { SHOP.2.into() } else { word(&p.description) }, tag };
                if door {
                    let stage = if p.id == FIRST.1 { FIRST.0.to_string() } else { p.stage_id.to_string() };
                    // An entrance rather than a pillar, and of several the first.
                    let rank = |kind: i64, id: i64| (kind == PILLAR, id);
                    if doors.get(&stage).is_none_or(|d| rank(d.kind, d.id) > rank(p.catalog, p.id)) { doors.insert(stage, Door { kind: p.catalog, id: p.id, at: new }); }
                    return
                }
                all_read.push(new);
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
                charts.push(Chart { id: w.id.to_string(), name: word(&w.name), small: g, large: large.and_then(|z| grid(z, wide(w, z) / PIXELS as f64)), ..Chart::default() });
            }
        }
        // A map with the tag of an earlier one is a part of it.
        let mut had: BTreeMap<usize, i64> = BTreeMap::new();
        let mut within: BTreeMap<String, String> = BTreeMap::new();
        for w in worlds.iter().filter(|w| w.id != WORLD) {
            let tag = all_read.iter().find(|p| p.world == w.id).map(|p| p.tag);
            let of = tag.filter(|t| !tags[*t].is_empty()).map(|t| *had.entry(t).or_insert(w.id)).filter(|o| *o != w.id);
            if let Some(o) = of { within.insert(w.id.to_string(), o.to_string()); }
            all.area_in(&w.id.to_string(), &word(&w.name), &of.map_or(String::new(), |o| o.to_string()));
        }
        let regions = Regions::of(&all_read, &tags, &mut all);
        for f in &floors {
            // What lies under a region of the open world is part of it.
            let under = all_read.iter().find(|p| p.on.is_some_and(|o| floors[o].area == f.area)).and_then(|p| regions.first(p.tag)).unwrap_or("");
            if !under.is_empty() { within.insert(f.area.to_string(), under.into()); }
            all.area_in(&f.area.to_string(), &worlds.iter().find(|w| w.id == f.area).map_or(String::new(), |w| word(&w.name)), under);
        }
        let place = |p: &Read| match p.on {
            Some(o) => (floors[o].chart.clone(), floors[o].area.to_string()),
            None if p.world == WORLD => (WORLD.to_string(), regions.at(p)),
            None => (p.world.to_string(), p.world.to_string()),
        };

        let mut piles: BTreeMap<(i64, String), Vec<&Read>> = BTreeMap::new();
        let mut ids = HashSet::new();
        self.picked.spots.clear();
        let mut totals: BTreeMap<(String, usize), [u32; 2]> = BTreeMap::new();
        let mut counts = |area: &str, kind: i64, n: usize| {
            let Some((pair, i)) = PAIRS.iter().enumerate().find_map(|(p, k)| Some((p, k.iter().position(|k| *k == kind)?))) else { return };
            for a in std::iter::successors(Some(area), |a| within.get(*a).map(String::as_str)) { totals.entry((a.into(), pair)).or_default()[i] += n as u32; }
        };
        for p in &all_read {
            // Two maps have the roof of 蜗牛城.
            if !ids.insert(p.id) { continue }
            let (chart, area) = place(p);
            if PILED.contains(&p.kind) { piles.entry((p.kind, chart)).or_default().push(p); continue }
            let kind = &kinds[&p.kind];
            let count = if p.id == SHOP.0 { SHOP.1 } else { 1 };
            let (region, tip) = numbered(&p.said).map_or(("", p.said.as_str()), |(r, t)| (r, t));
            // Books and games have names of their own, what the others say is a hint.
            let (name, tip) = if tip.starts_with('《') || tip.chars().count() <= 14 && region.is_empty() && !tip.contains("采集") && !tip.contains("出现") { (tip, "") } else { ("", tip) };
            let tip = tip.strip_prefix("可能在该钓鱼点出现的鱼类：").unwrap_or(tip);
            let (high, photo) = if known::has(p.id) { (known::high(p.id), known::photo(p.id)) } else { (None, None) };
            if picked::MEANT.contains(&p.kind) { self.picked.spots.push(Spot { id: p.id.to_string(), kind: p.kind, chart: chart.clone(), x: p.x, y: p.y, count, runs: p.kind == STAR && (known::runs(p.id) || RUNS.iter().any(|w| tip.contains(w))) }); }
            counts(&area, p.kind, count as usize);
            let several = many(p.kind, kind, count as usize);
            all.place(Place { id: &p.id.to_string(), kind: &p.kind.to_string(), name: if count > 1 { &several } else if name == kind { "" } else { name }, count, area: &area, chart: &chart, x: p.x, y: p.y, z: Some(p.z), at: &high.unwrap_or_default(), tip, told: &if known::told(p.id) { p.id.to_string() } else { String::new() }, photo: &photo.unwrap_or_default(), ..Place::default() });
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
                    id: &id, kind: &kind.to_string(), name: &if n > 1 { many(kind, &kinds[&kind], n) } else { String::new() }, area: &area, chart: &chart,
                    x: middle(&|d| d.x), y: middle(&|d| d.y), z: Some(middle(&|d| d.z)), at: &known::high(best).unwrap_or_default(), told: &if known::told(best) { best.to_string() } else { String::new() }, photo: &known::photo(best).unwrap_or_default(), count: n as u32, of: &old, ..Place::default()
                });
            }
        }
        // What is inside stands where one goes in: each kind of it is one place, for nobody can say more of where it is. Without this list the rest is there.
        if let Ok(b) = file("stages.json") {
            let text = snappy::unpack(&b).ok_or("stages.json: cut off")?;
            let read: Stages = json::from_slice(&text).map_err(|e| format!("stages.json: {e}"))?;
            for (stage, inside) in read.stages {
                let Some(door) = doors.get(&stage) else { continue };
                let mut of: BTreeMap<i64, Vec<&Inside>> = BTreeMap::new();
                for i in inside.iter().filter(|i| kinds.contains_key(&i.catalog) && !again.contains(&i.catalog) && !ids.contains(&i.id)) { of.entry(i.catalog).or_default().push(i); }
                let (chart, mut area) = place(&door.at);
                if let Some(r) = COUNTED.iter().find(|c| c.0 == stage).and_then(|c| regions.named(c.1)) { area = r.into(); }
                let at = if stage == FIRST.0 { FIRST.2.to_string() } else {
                    match (door.kind, door.at.said.as_str()) {
                        (PILLAR, "") => "从这根流转之柱进副本".into(), (PILLAR, n) => format!("从「{n}」流转之柱进副本"),
                        (HOUSE, "") => "在屋里".into(), (_, "") => "在洞里".into(), (_, n) => format!("在「{n}」里"),
                    }
                };
                for (kind, l) in of {
                    counts(&area, kind, l.len());
                    let names: Vec<String> = l.iter().map(|i| word(&i.description)).map(|d| numbered(&d).map_or(d.clone(), |n| n.1.to_string())).filter(|n| !n.is_empty()).collect();
                    let name = if l.len() > 1 { many(kind, &kinds[&kind], l.len()) } else { names.first().filter(|n| n.starts_with('《')).cloned().unwrap_or_default() };
                    let tip = if names.len() == 1 && names[0] == name { String::new() } else if names.len() > LISTED { format!("{} 等", names[..LISTED].join("，")) } else { names.join("，") };
                    all.place(Place { id: &format!("in{stage}-{kind}"), kind: &kind.to_string(), name: &name, area: &area, chart: &chart, x: door.at.x, y: door.at.y, z: Some(door.at.z), at: &at, tip: &tip, photo: &known::photo(door.id).unwrap_or_default(), count: l.len() as u32, ..Place::default() });
                }
            }
        }
        self.totals = totals.into_iter().map(|((area, pair), all)| Total { area, pair, all }).collect();
        for f in &floors {
            let Some(address) = f.image.strip_prefix("https://assets.papegames.com/") else { continue };
            let one = |px: u32| Grid { size: (px, px), x: f.at[0], y: f.at[1], per: f.wide / px as f64, tiles: vec![Tile { name: format!("{}-{px}.webp", f.chart), address: format!("{address}?x-oss-process=image/resize,w_{px}/format,webp"), at: (0, 0), wide: px, high: px, light: 1.0, per: 1.0 }], ground: Some(PAPER), levels: None };
            charts.push(Chart { id: f.chart.clone(), floor: f.name.clone(), area: f.area.to_string(), world: WORLD.to_string(), small: one((f.wide / SMALL).round() as u32), large: Some(one((f.wide / LARGE).round() as u32 * 2)), ..Chart::default() });
        }
        if charts.is_empty() { return Err("maps.json: no map".into()) }
        // The first says how many metres a pixel of the small ones has.
        charts.sort_by_key(|c| c.id != WORLD.to_string());
        Ok(all.made(charts))
    }
    const CLUES: &'static [Clue] = &[picked::CLUE];
    fn opened(&mut self, shown: Option<&Shown>, _: &See) -> Told {
        let Some([stars, dews]) = shown.and_then(|_| counted::look()) else { return Told::default() };
        let mut of = self.totals.iter().filter(|t| t.all == [stars[1], dews[1]]);
        let (Some(t), None) = (of.next(), of.next()) else { log(&format!("the map says {} stars and {} dews: no region of ours", stars[1], dews[1])); return Told::default() };
        let one = |i: usize, n: [u32; 2]| Count { area: t.area.clone(), kinds: vec![PAIRS[t.pair][i].to_string()], got: n[0], all: n[1] };
        Told { counts: vec![one(0, stars), one(1, dews)], ..Told::default() }
    }
    fn clue(&mut self, _: &str, see: &See) -> Told { Told { taken: self.picked.changed(see), ..Told::default() } }
}

/// The regions of the open world. Their names stand only in what is said about some places; two of them can have one tag.
#[derive(Default)]
struct Regions { /// Tag, name, id; the first of a tag has most of it.
    all: Vec<(usize, String, String)>, /// Of the tags with several: some places with the name that is said there.
    some: Vec<(usize, usize, f64, f64)>, tags: Vec<String> }
impl Regions {
    fn of(read: &[Read], tags: &[String], areas: &mut Places) -> Regions {
        let open = || read.iter().filter(|p| p.on.is_none() && p.world == WORLD);
        let mut said: BTreeMap<&str, BTreeMap<usize, u32>> = BTreeMap::new();
        for p in open() { if let Some((name, _)) = numbered(&p.said) { *said.entry(name).or_default().entry(p.tag).or_default() += 1; } }
        let mut names: Vec<(u32, usize, &str)> = said.iter().filter_map(|(name, of)| { let (tag, n) = of.iter().max_by_key(|o| o.1)?; Some((*n, *tag, *name)) }).collect();
        names.sort_unstable_by(|a, b| b.cmp(a));
        // In the order in which they came into the game.
        let mut first: BTreeMap<usize, i64> = BTreeMap::new();
        for p in open() { let f = first.entry(p.tag).or_insert(p.id); *f = p.id.min(*f); }
        let mut order: Vec<usize> = first.keys().copied().collect();
        order.sort_by_key(|t| first[t]);
        let mut r = Regions { tags: tags.to_vec(), ..Regions::default() };
        for tag in order {
            let own: Vec<_> = names.iter().filter(|n| n.1 == tag).enumerate().filter(|(i, n)| *i == 0 || n.0 >= NAMED).map(|n| n.1).collect();
            if own.is_empty() { r.all.push((tag, "其他".into(), format!("region-{}", tags[tag]))); }
            for (i, (_, _, name)) in own.iter().enumerate() { r.all.push((tag, name.to_string(), if i == 0 { format!("region-{}", tags[tag]) } else { format!("region-{}-{name}", tags[tag]) })); }
        }
        for (_, name, id) in &r.all { areas.area(id, name); }
        let several: HashSet<usize> = r.all.windows(2).filter(|w| w[0].0 == w[1].0).map(|w| w[0].0).collect();
        r.some = open().filter(|p| several.contains(&p.tag)).filter_map(|p| { let name = numbered(&p.said)?.0; Some((p.tag, r.all.iter().position(|o| o.0 == p.tag && o.1 == name)?, p.x, p.y)) }).collect();
        r
    }
    fn first(&self, tag: usize) -> Option<&str> { self.all.iter().find(|r| r.0 == tag).map(|r| r.2.as_str()) }
    fn named(&self, name: &str) -> Option<&str> { self.all.iter().find(|r| r.1 == name).map(|r| r.2.as_str()) }
    fn at(&self, p: &Read) -> String {
        if let Some(r) = numbered(&p.said).and_then(|n| self.named(n.0)) { return r.into() }
        let away = |s: &&(usize, usize, f64, f64)| (s.2 - p.x).powi(2) + (s.3 - p.y).powi(2);
        if let Some(s) = self.some.iter().filter(|s| s.0 == p.tag).min_by(|a, b| away(a).total_cmp(&away(b))) { return self.all[s.1].2.clone() }
        self.first(p.tag).map_or_else(|| format!("region-{}", self.tags[p.tag]), str::to_string)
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
        tiles: tiles.iter().map(|&(i, j)| { let name = name(i, j); Tile { address: format!("maps/{name}"), name, at: (to(i) - least.0, to(j) - least.1), wide: (step / per).ceil() as u32, high: (step / per).ceil() as u32, light: 1.0, per: PIXELS as f64 * per / step } }).collect(), ground: None, levels: None,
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
        use minimap::Game;
        use picked::Line;
        let folder = std::path::Path::new("../../local/研究/无限暖暖/data/official");
        let mut nikki = Nikki::default();
        nikki.read(&|f| std::fs::read(folder.join(if f.ends_with(".json") { f.into() } else { format!("{f}.json") })).map_err(|e| e.to_string()), &Settings(vec![])).unwrap();
        for l in std::fs::read_to_string(list).unwrap().lines() {
            let w: Vec<&str> = l.split(' ').collect();
            let [t, lines, x, y, _, ago] = w[..] else { println!("{l}"); continue };
            let lines: Vec<Line> = lines.split('+').map(|l| { let (k, n) = l.trim_end_matches(')').split_once('(').unwrap(); let n: u32 = n.parse().unwrap(); match k { "Kind" => Line::Kind(n as i64), "Diamonds" => Line::Diamonds(n), _ => Line::Experience(n) } }).collect();
            let now = (t.parse::<f64>().unwrap() * 1000.0) as u64 + 10_000;
            let see = |now| See { now, chart: Some("1"), x: x.parse().unwrap(), y: y.parse().unwrap(), z: None, ago: (ago.parse::<f64>().unwrap() * 1000.0) as u64, metres: 0.3, turn: 0.0 };
            let told: Vec<String> = [now, now + 200].into_iter().flat_map(|n| nikki.picked.read(&lines, &see(n))).collect();
            println!("{l} => {}", told.join(" "));
        }
    }

    /// What the official map gave on 2026-12-30, if it is here: every region has as many as the game itself says on its opened map.
    #[test]
    fn as_many_as_the_game_says() {
        let folder = std::path::Path::new("../../local/研究/无限暖暖/data/official");
        if !folder.exists() { return }
        let file = |f: &str| std::fs::read(folder.join(if f.ends_with(".json") { f.into() } else { format!("{f}.json") })).map_err(|e| e.to_string());
        use minimap::Game;
        let began = std::time::Instant::now();
        let mut nikki = Nikki::default();
        let made = nikki.read(&file, &Settings(vec![])).unwrap();
        println!("read in {:?}, {} KB", began.elapsed(), made.places.len() / 1024);
        if let Ok(to) = std::env::var("DUMP") { std::fs::write(to, &made.places).unwrap(); }
        let v: json::Value = json::from_str(&made.places).unwrap();
        let count = |area: &str, kind: &str| {
            let of = |a: &str| v["areas"].as_array().unwrap().iter().any(|o| o["id"] == a && (o["name"] == area || v["areas"].as_array().unwrap().iter().any(|u| u["id"] == o["in"] && u["name"] == area)));
            v["places"].as_array().unwrap().iter().filter(|p| p["kind"] == kind && of(p["area"].as_str().unwrap())).map(|p| p["count"].as_u64().unwrap_or(1)).sum::<u64>()
        };
        for (area, stars, dews) in [("纪念山地", 7, 31), ("石树田无人区", 96, 513), ("小石树田村", 26, 158), ("磐城", 214, 1196), ("蜗牛城", 39, 285), ("微风绿野", 96, 531), ("祈愿树林", 82, 458)] {
            assert_eq!((count(area, "11"), count(area, "12")), (stars, dews), "{area}");
        }
        for t in &nikki.totals {
            println!("{} {:?} {:?}", t.area, PAIRS[t.pair], t.all);
            assert_eq!(nikki.totals.iter().filter(|o| o.all == t.all).count(), 1, "{}: told by its totals", t.area);
        }
        assert_eq!((count("花愿镇", "12"), count("巨木之森", "11"), count("花焰群岛", "132"), count("花焰群岛", "133"), count("丹青屿", "167"), count("丹青屿", "168")), (302, 211, 56, 261, 68, 389));
    }
}
