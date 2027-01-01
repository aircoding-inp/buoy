//! The halls and caves of the official map that have a picture of their own: a chart each, and those that belong together are the floors of
//! one area. And how one gets into them and from one to another.
use crate::kinds::MOUTHS;
use crate::{Chart, Grid, Tile, said};
use minimap::map::{Places, WHOLE};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Floors { pub list: Vec<Below> }
/// Its floors from the top. `underground_…`: where one gets in, if nothing else is known.
#[derive(Deserialize)]
pub struct Below { pub id: i64, pub floors: Vec<Floor>, #[serde(default)] underground_entrance_x_pos: f64, #[serde(default)] underground_entrance_y_pos: f64 }
/// `floor_name_short`: `B2` or `L1`, or nothing; `vertical_space`: 1 if it lies above the ground; `entrance_ids`: the points by which one comes onto it.
#[derive(Deserialize)]
pub struct Floor { pub id: i64, floor_name: String, overlay: Overlay, #[serde(default)] entrance_ids: Option<Vec<i64>>, #[serde(default)] floor_name_short: String, #[serde(default)] vertical_space: i64 }
#[derive(Deserialize)]
struct Overlay { url: String, l_x: f64, l_y: f64, r_x: f64, r_y: f64 }
/// Where one goes in or on, in metres, and what is said there.
pub struct Way { pub x: f64, pub y: f64, pub kind: i64, pub said: String }
/// A map, and what lies below and above its ground.
pub struct Site { pub map: i64, pub below: Vec<Below>, pub metres: f64 }

/// So much around a floor is seen on the minimap with it, in metres, and how bright it is there: on 60 photos 70 on the average, from 27 to 120.
const AROUND: f64 = 100.0;
/// He may stand so far beyond the edge of its picture, in metres.
const EDGE: f64 = 12.0;
const DARK: u8 = 60;

pub fn chart(map: i64, floor: i64) -> String { format!("{map}-{floor}") }
fn area(below: &Below) -> String { format!("below-{}", below.id) }

const EDGES: [char; 3] = ['·', '-', ' '];
impl Below {
    /// What all of it is called, and each of its floors. A name is cut only where it has a sign for that, or before a word for a floor, and what is left
    /// has to say something by itself. With nothing in common all of it is called like the first floor that does not have the name of the `region`.
    fn names(&self, region: &str) -> (String, Vec<String>) {
        let names: Vec<&str> = self.drawn().map(|f| f.floor_name.trim()).collect();
        let Some(first) = names.first() else { return Default::default() };
        if names.len() == 1 { return (first.to_string(), vec![String::new()]) }
        let ends = || first.char_indices().map(|(i, c)| i + c.len_utf8()).take_while(|i| names.iter().all(|n| n.starts_with(&first[..*i])));
        let sign = |i: usize| names.iter().all(|n| n.len() == i || n[i..].starts_with(EDGES) || n[..i].ends_with(EDGES));
        let word = |i: usize| i >= 6 && names.iter().all(|n| n[i..].chars().count() > 1 && n.ends_with(['层', '口']));
        let cut = ends().filter(|i| sign(*i)).last().or_else(|| ends().last().filter(|i| word(*i)));
        let (mut all, mut each) = match cut {
            Some(i) => (first[..i].trim_end_matches(EDGES).to_string(), names.iter().map(|n| n[i..].trim_start_matches(EDGES).to_string()).collect()),
            None => (names.iter().find(|n| **n != region).unwrap_or(first).to_string(), names.iter().map(|n| n.to_string()).collect::<Vec<_>>()),
        };
        // A bracket around the whole name goes on around what they have in common.
        if cut.is_some() && all.starts_with('「') && !all.contains('」') && each.iter().all(|n| n.ends_with('」')) { all.push('」'); for n in &mut each { n.pop(); } }
        for (n, whole) in each.iter_mut().zip(&names) { if n.chars().count() < 2 { *n = whole.to_string(); } }
        let twice: Vec<bool> = each.iter().map(|n| each.iter().filter(|o| *o == n).count() > 1).collect();
        for ((n, f), _) in each.iter_mut().zip(self.drawn()).zip(twice).filter(|((_, f), twice)| *twice && !f.floor_name_short.is_empty()) { *n = format!("{n} {}", f.floor_name_short); }
        (all, each)
    }
    fn drawn(&self) -> impl Iterator<Item = &Floor> { self.floors.iter().filter(|f| f.drawn()) }
}
impl Floor {
    pub fn drawn(&self) -> bool { !self.overlay.url.is_empty() && self.overlay.r_x > self.overlay.l_x && self.overlay.r_y > self.overlay.l_y }
    /// Of the halls of 空之神殿 only the short name says it.
    fn above(&self) -> bool { self.vertical_space == 1 || self.floor_name_short.starts_with('L') }
}

/// The charts of all floors of a map, in the same sizes as its own. `region`: which area is there.
pub fn all(site: &Site, ground: &Chart, region: impl Fn(f64, f64) -> (String, String), places: &mut Places) -> Vec<Chart> {
    let mut charts = vec![];
    let Site { map, below, metres } = site;
    for b in below {
        let Some(o) = b.drawn().next().map(|f| &f.overlay) else { continue };
        let (within, name) = region((o.l_x + o.r_x) / 2.0, (o.l_y + o.r_y) / 2.0);
        let (common, names) = b.names(&name);
        places.area_in(&area(b), &common, &within);
        for (f, floor) in b.drawn().zip(names) {
            let o = &f.overlay;
            let picture = |g: &Grid| alone(g, o, f.id, *metres);
            let [l, t, r, d] = [o.l_x, o.l_y, o.r_x, o.r_y].map(|v| v * metres);
            // On the large map its thin lines are less alike than on the one between: of 63 halls half came to 0.5 there and to 0.73 here.
            let mid = ground.mid.as_ref().map(picture);
            charts.push(Chart { inside: true, above: f.above(), within: Some([l - EDGE, t - EDGE, r + EDGE, d + EDGE]), id: chart(*map, f.id), floor, area: area(b), world: map.to_string(), small: picture(&ground.small), large: mid.clone(), mid, fine: ground.large.as_ref().map(picture), ..Chart::default() });
        }
    }
    charts
}

/// Where a way begins or ends: on the ground of this map, on one of the floors of the same cave, or on one of another.
#[derive(Clone, PartialEq, Debug)]
enum End { Ground, Floor(usize), Away(i64, String) }

/// The two ends that are named where a way is, and whether it is only from the first to the second.
fn ends(said: &str) -> Option<(String, String, bool)> {
    let (at, arrow) = said.char_indices().find(|(_, c)| ['⇌', '→'].contains(c))?;
    let (from, to) = (&said[..at], &said[at + arrow.len_utf8()..]);
    let from = from.rsplit(['【', '\n']).next().unwrap_or(from);
    let to = to.split(['】', '\n']).next().unwrap_or(to);
    Some((plain(from), plain(to), arrow == '→'))
}
/// A name without what is written now so and now otherwise, and without a remark behind it.
fn plain(name: &str) -> String { name.split(['（', '(']).next().unwrap_or(name).chars().filter(|c| !c.is_whitespace() && !['「', '」'].contains(c)).collect() }

/// The ways into all floors, and between them, each as a door where one stands before it. `grounds`: what the ground is called, plain.
pub fn doors(sites: &[Site], ways: &HashMap<i64, Way>, grounds: &[String], places: &mut Places) {
    let named: Vec<(String, i64, i64, i64)> = sites.iter().flat_map(|s| s.below.iter().flat_map(move |b| b.drawn().map(move |f| (plain(&f.floor_name), s.map, b.id, f.id)))).collect();
    for s in sites {
        for b in &s.below {
            let floors: Vec<(i64, String)> = b.drawn().map(|f| (f.id, plain(&f.floor_name))).collect();
            if floors.is_empty() { continue }
            let last = |n: &str| n.rsplit('·').next().unwrap_or(n).to_string();
            let mut open = false;
            for (own, f) in b.drawn().enumerate() {
                for id in f.entrance_ids.iter().flatten() {
                    let Some(w) = ways.get(id) else { continue };
                    // Of two floors with one name it is the nearer.
                    let end = |n: &str| {
                        let near = |fits: &dyn Fn(&str) -> bool| (0..floors.len()).filter(|i| fits(&floors[*i].1)).min_by_key(|i| i.abs_diff(own)).map(End::Floor);
                        near(&|f| f == n).or_else(|| named.iter().filter(|o| o.0 == n).min_by_key(|o| o.1 != s.map).map(|o| End::Away(o.1, chart(o.1, o.3))))
                            .or_else(|| near(&|f| last(f) == last(n)))
                            .or_else(|| grounds.iter().any(|g| n.starts_with(g.as_str())).then_some(End::Ground))
                    };
                    // Which floor beside this one it is where the names do not tell.
                    let beside = || (floors.len() > 1).then(|| End::Floor(if own > 0 { own - 1 } else { 1 }));
                    let (from, to, one) = if MOUTHS.contains(&w.kind) || w.said.contains("通往区域") { (Some(End::Ground), Some(End::Floor(own)), false) } else {
                        match ends(&w.said) {
                            Some((a, z, one)) => { let (from, to) = (end(&a), end(&z)); if from == to && (from.is_some() || a == z) { (beside(), Some(End::Floor(own)), one) } else { (from, to, one) } }
                            None if floors.len() == 2 => (beside(), Some(End::Floor(own)), false),
                            None => continue,
                        }
                    };
                    let (Some(mut from), Some(mut to)) = (from, to) else { continue };
                    // Whoever comes to it stands on the other side; a place of another map is not where this one lies.
                    let far = |e: &End| matches!(e, End::Away(m, _) if *m != s.map);
                    if !one && (from == End::Floor(own) && !far(&to) || far(&from)) { std::mem::swap(&mut from, &mut to); }
                    if far(&from) { continue }
                    let of = |e: &End| match e { End::Ground => s.map.to_string(), End::Floor(i) => chart(s.map, floors[*i].0), End::Away(_, c) => c.clone() };
                    let how = match (&from, &to) { (End::Floor(a), End::Floor(z)) => if z > a { "down" } else { "up" }, _ => "door" };
                    open |= from == End::Ground;
                    let id = format!("{id}-{}", b.id);
                    places.lamp(&id, &of(&from), w.x, w.y, how, "", &said::tip(&said::title(&w.said, "", true).1));
                    places.link(&id, &of(&to), how, one);
                }
            }
            if !open && b.underground_entrance_x_pos != 0.0 {
                places.entrance(&format!("in-{}", b.id), &s.map.to_string(), b.underground_entrance_x_pos * s.metres, b.underground_entrance_y_pos * s.metres, &chart(s.map, floors[0].0), "", "");
            }
        }
    }
}
pub fn grounds<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> { names.map(plain).filter(|n| !n.is_empty()).chain(["地表".into()]).collect() }

/// A picture of the floor alone, made as small as this size of the map is, on the dark that the minimap shows around it: what lies above is hardly seen.
fn alone(ground: &Grid, o: &Overlay, id: i64, metres: f64) -> Grid {
    let [l, t, r, b] = [o.l_x, o.l_y, o.r_x, o.r_y].map(|v| v * metres);
    let long = |v: f64| (v / ground.per).ceil() as u32;
    let edge = long(AROUND);
    let (w, h) = (((r - l) / ground.per).round().max(1.0), ((b - t) / ground.per).round().max(1.0));
    let picture = Tile { name: format!("floor-{id}-{}.webp", ground.per), address: format!("{}?x-oss-process=image/resize,m_fixed,w_{w},h_{h}/format,webp", o.url), at: (edge as i32, edge as i32), wide: WHOLE, high: WHOLE, light: 1.0, per: 1.0 };
    Grid { size: (long(r - l) + 2 * edge, long(b - t) + 2 * edge), x: l - edge as f64 * ground.per, y: t - edge as f64 * ground.per, tiles: vec![picture], ground: Some(DARK), ..ground.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn below(id: i64, names: &[(&str, &str)]) -> Below {
        let floor = |(i, (n, short)): (usize, &(&str, &str))| Floor { id: id * 10 + i as i64, floor_name: n.to_string(), floor_name_short: short.to_string(), vertical_space: 0, overlay: Overlay { url: "u".into(), l_x: 0.0, l_y: 0.0, r_x: 9.0, r_y: 9.0 }, entrance_ids: None };
        Below { id, floors: names.iter().enumerate().map(floor).collect(), underground_entrance_x_pos: 0.0, underground_entrance_y_pos: 0.0 }
    }

    #[test]
    fn a_cave_and_its_floors_have_whole_names() {
        let of = |names: &[&str]| { let (all, each) = below(1, &names.iter().map(|n| (*n, "")).collect::<Vec<_>>()).names("新基捷城"); [all].into_iter().chain(each).collect::<Vec<_>>().join("|") };
        for (names, are) in [
            (&["沙虫隧道·上方通路", "沙虫隧道·上层"][..], "沙虫隧道|上方通路|上层"),
            (&["已遭废弃的列车站-B1", "已遭废弃的列车站-B2"], "已遭废弃的列车站|B1|B2"),
            (&["古鳞者空窟-L2", "古鳞者空窟-L1"], "古鳞者空窟|L2|L1"),
            (&["西风骑士团遗迹·地下一层", "西风骑士团遗迹·地下二层"], "西风骑士团遗迹|地下一层|地下二层"),
            (&["传说壁画的洞窟-1", "传说壁画的洞窟-2"], "传说壁画的洞窟|传说壁画的洞窟-1|传说壁画的洞窟-2"),
            (&["「蟹之主的宫殿·上层」", "「蟹之主的宫殿·下层」"], "「蟹之主的宫殿」|上层|下层"),
            (&["融雪引流道出入口", "融雪引流道上层"], "融雪引流道|出入口|上层"),
            (&["刺梨岩内部洞穴", "刺梨岩内部洞穴·北区"], "刺梨岩内部洞穴|刺梨岩内部洞穴|北区"),
            (&["水与土之眼·上部", "水与土的洞窟·外围渠道"], "水与土之眼·上部|水与土之眼·上部|水与土的洞窟·外围渠道"),
            (&["镜面外的弃墟", "镜面外的廊道"], "镜面外的弃墟|镜面外的弃墟|镜面外的廊道"),
            (&["新基捷城", "地底的列车站"], "地底的列车站|新基捷城|地底的列车站"),
            (&["茸茸洞"], "茸茸洞|"),
        ] { assert_eq!(of(names), are); }
        assert_eq!(below(1, &[("荒野的洞窟", ""), ("荒野的洞窟", "B2"), ("记忆之象限", "B3")]).names("").1, ["荒野的洞窟", "荒野的洞窟 B2", "记忆之象限"]);
    }

    /// Each as the official map has it at one of its ways.
    #[test]
    fn a_way_joins_what_it_names() {
        let mut caves = vec![below(1, &[("沙虫隧道·上层", ""), ("沙虫隧道·下层", "B2")]), below(2, &[("晶树溶洞", "")]), below(3, &[("荒野的洞窟", ""), ("荒野的洞窟", "B2"), ("记忆之象限", "B3")])];
        let ways = [
            (100, 0, 0, 410, "洞口名称：沙虫洞(B)\n所属区域：须弥 列柱沙原"), (101, 0, 1, 490, "2号通路【沙虫隧道·上层⇌沙虫隧道·下层】完成解密后即可双向通行"), (102, 0, 1, 490, ""),
            (103, 0, 0, 490, "【沙虫隧道·上层⇌ 晶树溶洞】"), (104, 1, 0, 490, "【安饶之野⇌晶树溶洞】"), (105, 1, 0, 490, "【无人知道的地方⇌晶树溶洞】"),
            (106, 2, 1, 490, "【荒野的洞窟 ⇌荒野的洞窟】"), (107, 2, 2, 489, "【荒野的洞窟→记忆之象限】"), (108, 2, 0, 490, "【荒野的洞窟⇌海底的门】"),
        ];
        for w in &ways { caves[w.1].floors[w.2].entrance_ids.get_or_insert_default().push(w.0); }
        let sites = [Site { map: 2, below: caves, metres: 1.0 }, Site { map: 34, below: vec![below(9, &[("海底的门", "")])], metres: 1.0 }];
        let ways = ways.iter().map(|w| (w.0, Way { x: 1.0, y: 2.0, kind: w.3, said: w.4.into() })).collect();
        let mut all = Places::default();
        doors(&sites, &ways, &grounds(["安饶之野"].into_iter()), &mut all);
        let v: minimap::buoy::json::Value = minimap::buoy::json::from_str(&all.made(vec![]).places).unwrap();
        let on = |id: &str| v["lamps"].as_array().unwrap().iter().find(|l| l["id"] == id).unwrap()["chart"].as_str().unwrap().to_string();
        let joins: Vec<String> = v["links"].as_array().unwrap().iter().map(|l| { let id = l["from"].as_str().unwrap(); format!("{id}: {} {} {}{}", on(id), l["how"].as_str().unwrap(), l["to"].as_str().unwrap(), if l["one"] == true { " only" } else { "" }) }).collect();
        assert_eq!(joins, ["100-1: 2 door 2-10", "103-1: 2-20 door 2-10", "101-1: 2-10 down 2-11", "102-1: 2-10 down 2-11", "104-2: 2 door 2-20", "108-3: 2-30 door 34-90", "106-3: 2-30 down 2-31", "107-3: 2-31 down 2-32 only"]);
        assert_eq!(v["lamps"][2]["tip"], "完成解密后即可双向通行");
    }
}
