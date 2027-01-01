//! The regions of each country. The official map has their names and a middle of each, no borders, and the nearest middle is wrong for every fifth place.
//! Here are points instead, 40 metres apart at the least, and a place belongs to the region of the nearest one. They come from which region the game itself
//! says of 160000 things that stand in it (version 4.0, as players have written its tables down), and only those are left without which a border would lie
//! elsewhere. Of the places of the official map 99.3 % on the open world get the region that the game gives what stands around them, and 99.5 % and all on the others.
use std::collections::BTreeMap;

/// A line for each: its map, its country, its number in the game, its name, and its points in steps of 40 metres. In the order of the official map.
const REGIONS: &str = include_str!("regions.txt");
const STEP: f64 = 40.0;
/// No place that the game knows is farther from a point than 1600 metres: whatever is lies in land that came later.
const FAR: f64 = 1700.0;

pub struct Region { pub id: String, pub map: &'static str, pub name: &'static str, pub country: &'static str }
/// The points of one map from west to east, each with its region.
pub struct Regions { pub all: Vec<Region>, points: BTreeMap<&'static str, Vec<(f64, f64, usize)>> }

impl Regions {
    pub fn new() -> Regions {
        let mut r = Regions { all: vec![], points: BTreeMap::new() };
        for l in REGIONS.lines() {
            let mut w = l.split(' ');
            let (Some(map), Some(country), Some(number), Some(name)) = (w.next(), w.next(), w.next(), w.next()) else { continue };
            r.points.entry(map).or_default().extend(w.filter_map(|p| { let (x, y) = p.split_once(',')?; Some((x.parse::<f64>().ok()? * STEP, y.parse::<f64>().ok()? * STEP, r.all.len())) }));
            r.all.push(Region { id: format!("region-{number}"), map, name, country });
        }
        for p in r.points.values_mut() { p.sort_by(|a, b| a.0.total_cmp(&b.0)); }
        r
    }
    pub fn has(&self, map: &str) -> bool { self.points.contains_key(map) }
    pub fn at(&self, map: &str, x: f64, y: f64) -> Option<&Region> {
        let all = self.points.get(map)?;
        let from = all.partition_point(|p| p.0 < x);
        let mut best = (FAR * FAR, None);
        // To both sides only as far as something nearer could still lie.
        let mut look = |p: &(f64, f64, usize)| {
            let across = (p.0 - x).powi(2);
            if across >= best.0 { return false }
            let d = across + (p.1 - y).powi(2);
            if d < best.0 { best = (d, Some(p.2)); }
            true
        };
        for p in &all[from..] { if !look(p) { break } }
        for p in all[..from].iter().rev() { if !look(p) { break } }
        best.1.map(|i| &self.all[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_in_the_region_that_the_game_says() {
        let r = Regions::new();
        // Middles of quarters, as the official map names them, some of them nearer to the middle of another region than to that of their own.
        for (map, x, y, name) in [
            ("8", -6766.6, -831.7, "玄方城"), ("8", -7413.2, -756.3, "玄方城"), ("8", -6738.8, -15.0, "落渊南丘"), ("8", -6385.8, 277.0, "玄幽东岳"), ("8", -8664.8, -188.1, "方擎西峰"),
            ("8", -441.0, 1056.9, "今州城"), ("8", 6973.5, 5768.9, "拉古那城"), ("8", 9148.4, 6324.9, "埃弗拉德金库"), ("8", -205.0, -5670.0, "冰原运输港"),
            ("906", -3862.9, -6571.9, "浮光林"), ("906", 881.9, -4843.7, "巨目远野"), ("909", 1646.7, 583.3, "落日堤屿"),
        ] { assert_eq!(r.at(map, x, y).map(|r| r.name), Some(name), "{map} {x} {y}"); }
        // What came after this was written lies in its country alone, and a map with one region has none here.
        assert!(r.at("8", 40000.0, 40000.0).is_none() && r.at("903", 0.0, 0.0).is_none());
        // No two have one number, and each lies in a country of the official map.
        let ids: std::collections::BTreeSet<_> = r.all.iter().map(|r| &r.id).collect();
        assert!(ids.len() == r.all.len() && r.all.iter().all(|r| ["1", "3", "4", "5", "900"].contains(&r.country)));
    }
}
