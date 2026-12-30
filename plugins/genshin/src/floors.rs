//! The halls and caves of the official map that have a picture of their own: a chart each, and those that belong together are the floors of
//! one area.
use crate::{Chart, Grid, Tile};
use minimap::map::{Places, WHOLE};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Floors { pub list: Vec<Below> }
/// `underground_…`: where one gets in, if nothing else is known.
#[derive(Deserialize)]
pub struct Below { pub id: i64, pub floors: Vec<Floor>, #[serde(default)] underground_entrance_x_pos: f64, #[serde(default)] underground_entrance_y_pos: f64 }
#[derive(Deserialize)]
pub struct Floor { pub id: i64, pub floor_name: String, overlay: Overlay, #[serde(default)] entrance_ids: Option<Vec<i64>> }
#[derive(Deserialize)]
struct Overlay { url: String, l_x: f64, l_y: f64, r_x: f64, r_y: f64 }
/// Where one goes in or down, and what is said there.
pub struct Way { pub x: f64, pub y: f64, pub kind: i64, pub said: String }

/// The kinds of a way in: a cave's mouth, one under water; the others join floors.
const MOUTHS: [i64; 2] = [410, 521];
/// So much around a floor is seen on the minimap with it, in metres, and how bright it is there: on 60 photos 70 on the average, from 27 to 120.
const AROUND: f64 = 100.0;
/// He may stand so far beyond the edge of its picture, in metres.
const EDGE: f64 = 12.0;
const DARK: u8 = 60;

pub fn chart(map: i64, floor: i64) -> String { format!("{map}-{floor}") }
fn area(below: &Below) -> String { format!("below-{}", below.id) }

impl Below {
    /// What all its floors have in common in their names, and what is left of each. With nothing in common they keep their names.
    fn names(&self) -> (String, Vec<String>) {
        let names: Vec<&str> = self.floors.iter().map(|f| f.floor_name.trim()).collect();
        let Some(first) = names.first() else { return Default::default() };
        if names.len() == 1 { return (first.to_string(), vec![String::new()]) }
        let end = first.char_indices().map(|(i, c)| i + c.len_utf8()).take_while(|i| names.iter().all(|n| n.starts_with(&first[..*i]))).last().unwrap_or(0);
        let edge = |c: char| "·-的 ".contains(c);
        let both = first[..end].trim_end_matches(edge);
        if both.chars().count() < 2 { return (String::new(), names.iter().map(|n| n.to_string()).collect()) }
        (both.into(), names.iter().map(|n| n[both.len()..].trim_start_matches(edge).to_string()).collect())
    }
    fn drawn(&self) -> impl Iterator<Item = &Floor> { self.floors.iter().filter(|f| f.drawn()) }
}
impl Floor { pub fn drawn(&self) -> bool { !self.overlay.url.is_empty() && self.overlay.r_x > self.overlay.l_x && self.overlay.r_y > self.overlay.l_y } }

/// The charts of all floors of a map, in the same sizes as its own, and the ways into them. `region`: which area is there.
pub fn all(map: i64, below: &[Below], ground: &Chart, ways: &HashMap<i64, Way>, region: impl Fn(f64, f64) -> (String, String), places: &mut Places, metres: f64) -> Vec<Chart> {
    let mut charts = vec![];
    // Which areas a way joins, and by which floor.
    let mut joins: HashMap<i64, Vec<(usize, i64)>> = HashMap::new();
    for (i, b) in below.iter().enumerate() {
        let (common, names) = b.names();
        for (f, name) in b.floors.iter().zip(names).filter(|(f, _)| f.drawn()) {
            let o = &f.overlay;
            let picture = |g: &Grid| alone(g, o, f.id, metres);
            let [l, t, r, d] = [o.l_x, o.l_y, o.r_x, o.r_y].map(|v| v * metres);
            // On the large map its thin lines are less alike than on the one between: of 63 halls half came to 0.5 there and to 0.73 here.
            let mid = ground.mid.as_ref().map(picture);
            charts.push(Chart { inside: true, within: Some([l - EDGE, t - EDGE, r + EDGE, d + EDGE]), id: chart(map, f.id), floor: name, area: area(b), world: map.to_string(), small: picture(&ground.small), large: mid.clone(), mid, fine: ground.large.as_ref().map(picture), ..Chart::default() });
            for w in f.entrance_ids.iter().flatten() { let j = joins.entry(*w).or_default(); if !j.iter().any(|j| j.0 == i) { j.push((i, f.id)); } }
        }
        if let Some(o) = b.drawn().next().map(|f| &f.overlay) {
            let (within, name) = region((o.l_x + o.r_x) / 2.0, (o.l_y + o.r_y) / 2.0);
            places.area_in(&area(b), if common.is_empty() { &name } else { &common }, &within);
        }
    }
    let mut led = vec![false; below.len()];
    let mut joins: Vec<_> = joins.into_iter().collect();
    joins.sort();
    for (id, to) in joins {
        let Some(w) = ways.get(&id) else { continue };
        let tip = w.said.split_once("解锁方法：").map_or("", |(_, how)| how.trim());
        let mut enter = |from: &str, to: usize| { led[to] = true; places.entrance(&format!("{id}-{}", below[to].id), from, w.x * metres, w.y * metres, &area(&below[to]), "", &crate::said::tip(tip)) };
        if MOUTHS.contains(&w.kind) { for (i, _) in &to { enter(&map.to_string(), *i); } }
        else { for pair in to.windows(2) { enter(&chart(map, pair[0].1), pair[1].0); } }
    }
    for (b, _) in below.iter().zip(led).filter(|(b, led)| !led && b.drawn().next().is_some() && b.underground_entrance_x_pos != 0.0) {
        places.entrance(&format!("in-{}", b.id), &map.to_string(), b.underground_entrance_x_pos * metres, b.underground_entrance_y_pos * metres, &area(b), "", "");
    }
    charts
}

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

    #[test]
    fn floors_share_the_beginning_of_their_names() {
        let below = |names: &[&str]| Below { id: 1, floors: names.iter().map(|n| Floor { id: 1, floor_name: n.to_string(), overlay: Overlay { url: String::new(), l_x: 0.0, l_y: 0.0, r_x: 0.0, r_y: 0.0 }, entrance_ids: None }).collect(), underground_entrance_x_pos: 0.0, underground_entrance_y_pos: 0.0 }.names();
        assert_eq!(below(&["沙虫隧道·上层", "沙虫隧道·下层"]), ("沙虫隧道".into(), vec!["上层".into(), "下层".into()]));
        assert_eq!(below(&["镜面外的弃墟", "镜面外的廊道"]), ("镜面外".into(), vec!["弃墟".into(), "廊道".into()]));
        assert_eq!(below(&["晶树溶洞", "流向瀑布的河道"]), (String::new(), vec!["晶树溶洞".into(), "流向瀑布的河道".into()]));
        assert_eq!(below(&["茸茸洞"]), ("茸茸洞".into(), vec![String::new()]));
        assert_eq!(below(&["刺梨岩内部洞穴", "刺梨岩内部洞穴·北区"]), ("刺梨岩内部洞穴".into(), vec![String::new(), "北区".into()]));
    }
}
