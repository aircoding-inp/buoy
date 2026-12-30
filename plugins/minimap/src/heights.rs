//! What lies much higher or lower than everything around it, for games that never tell how high the player is.
use std::collections::HashMap;

/// How high everything lies, by chart and in squares as wide as is looked around: `around` metres. `high`: what counts as much.
pub struct Heights { around: f64, high: f64, all: HashMap<(String, i32, i32), Vec<(f64, f64, f64)>> }

impl Heights {
    pub fn new(around: f64, high: f64) -> Heights { Heights { around, high, all: HashMap::new() } }
    fn square(&self, v: f64) -> i32 { (v / self.around).floor() as i32 }
    pub fn add(&mut self, chart: &str, x: f64, y: f64, z: f64) { let k = (chart.to_string(), self.square(x), self.square(y)); self.all.entry(k).or_default().push((x, y, z)); }
    /// By how much it lies above the middle one of those around it, if that is much and at least three are known.
    pub fn above(&self, chart: &str, x: f64, y: f64, z: f64) -> Option<f64> {
        let (i, j) = (self.square(x), self.square(y));
        let mut near: Vec<f64> = (i - 1..=i + 1).flat_map(|i| (j - 1..=j + 1).map(move |j| (chart.to_string(), i, j))).filter_map(|k| self.all.get(&k)).flatten()
            .filter(|p| **p != (x, y, z) && buoy::far(p.0 - x, p.1 - y) <= self.around).map(|p| p.2).collect();
        if near.len() < 3 { return None }
        near.sort_by(f64::total_cmp);
        Some(z - near[near.len() / 2]).filter(|h| h.abs() >= self.high)
    }
    /// The same in words.
    pub fn said(&self, chart: &str, x: f64, y: f64, z: f64) -> Option<String> { self.above(chart, x, y, z).map(|h| format!("比四周{} {:.0} 米", if h > 0.0 { "高" } else { "低" }, h.abs())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_much_higher_is_told() {
        let mut h = Heights::new(30.0, 8.0);
        for (x, z) in [(0.0, 10.0), (-20.0, 11.0), (20.0, 9.0), (5.0, 30.0), (100.0, 90.0)] { h.add("a", x, 0.0, z); }
        assert_eq!(h.said("a", 5.0, 0.0, 30.0).as_deref(), Some("比四周高 20 米"));
        assert_eq!(h.said("a", 0.0, 0.0, 10.0), None);
        assert_eq!(h.said("a", 1.0, 1.0, -4.0).as_deref(), Some("比四周低 15 米"), "the middle one of four is 11");
        assert_eq!((h.said("a", 100.0, 0.0, 90.0), h.said("b", 5.0, 0.0, 30.0)), (None, None), "nothing is known around it");
    }
}
