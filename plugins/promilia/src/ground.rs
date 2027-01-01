//! Which places do not lie on the ground. The file says it itself of the kinds that its author has looked at, from 24 metres on; for the others there is
//! only the height of the ground every 32 metres. Compared with 91 of his marks (2026-12-31) that is off by 9 metres in the middle and by 80 at most,
//! and some peaks it does not have at all. So a marked kind close by counts for more, and alone it is believed only from `ALONE` on: from there 87 of
//! 99 were right where that could be seen, between 40 and 60 metres 12 of 37.
use crate::table::File;
use crate::{Map, Spot};
use minimap::buoy::json::Value;
use std::collections::{BTreeSet, HashMap};

/// Nearer to the ground than this, in metres, nothing is said of a kind without marks.
const FAR: f64 = 40.0;
const ALONE: f64 = 60.0;
/// A marked one so far away, and so much higher or lower, stands on the same piece of ground.
const BESIDE: f64 = 60.0;
const LEVEL: f64 = 15.0;

/// Heights by rows from south to north, one row after the other from west to east.
struct Ground { x: f64, z: f64, cell: f64, wide: usize, high: usize, all: Vec<f64> }

impl Ground {
    fn read(v: &Value) -> Option<Ground> {
        let n = |key: &str| v[key].as_f64();
        let (wide, high) = (v["w"].as_u64()? as usize, v["h"].as_u64()? as usize);
        let packed = bytes(v["d"].as_str()?);
        if wide < 2 || high < 2 || wide.checked_mul(high)? != packed.len() { return None }
        // Each says how much it differs from what the three before it let expect.
        let mut all = vec![0u8; packed.len()];
        for i in 0..all.len() {
            let (west, south) = (i >= high, i % high > 0);
            let had = |on: bool, back: usize| if on { all[i - back] } else { 0 };
            let step = (packed[i] >> 1) ^ (packed[i] & 1).wrapping_neg();
            all[i] = step.wrapping_add(had(west, high)).wrapping_add(had(south, 1)).wrapping_sub(had(west && south, high + 1));
        }
        let (least, step) = (n("min")?, n("step")?);
        Some(Ground { x: n("x0")?, z: n("z0")?, cell: n("cell").filter(|c| *c > 0.0)?, wide, high, all: all.into_iter().map(|v| least + v as f64 * step).collect() })
    }
    fn at(&self, x: f64, z: f64) -> Option<f64> {
        let (x, z) = ((x - self.x) / self.cell - 0.5, (z - self.z) / self.cell - 0.5);
        if x < 0.0 || z < 0.0 || x as usize + 1 >= self.wide || z as usize + 1 >= self.high { return None }
        let (i, j, a, b) = (x as usize, z as usize, x.fract(), z.fract());
        let v = |i: usize, j: usize| self.all[i * self.high + j];
        Some((v(i, j) * (1.0 - a) + v(i + 1, j) * a) * (1.0 - b) + (v(i, j + 1) * (1.0 - a) + v(i + 1, j + 1) * a) * b)
    }
}

/// Out of base64; nothing if it is something else.
fn bytes(s: &str) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (vec![], 0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return vec![] };
        (bits, n) = (bits << 6 | v as u32, n + 6);
        if n >= 8 { n -= 8; out.push((bits >> n) as u8); }
    }
    out
}

/// Finds out how far from the ground those lie whose kinds the file does not mark.
pub fn layers(f: &File, maps: &[Map], spots: &mut [Spot]) {
    struct Marked { map: usize, x: f64, z: f64, y: f64, lies: Option<f64> }
    let grounds: HashMap<u64, Ground> = f.terrain.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, Ground::read(v)?))).collect();
    let says: BTreeSet<usize> = spots.iter().filter(|s| s.lies.is_some()).map(|s| s.family).collect();
    let marked: Vec<Marked> = spots.iter().filter(|s| says.contains(&s.family)).filter_map(|s| Some(Marked { map: s.map, x: s.x, z: s.z, y: s.y?, lies: s.lies })).collect();
    for s in spots {
        let Some(y) = s.y else { continue };
        let Some(h) = grounds.get(&(maps[s.map].id / 1000)).and_then(|g| g.at(s.x, s.z)).map(|g| y - g) else { continue };
        if says.contains(&s.family) || h.abs() < FAR { continue }
        let far = |m: &&Marked| (m.x - s.x).hypot(m.z - s.z);
        let beside = marked.iter().filter(|m| m.map == s.map && far(m) <= BESIDE && (m.y - y).abs() <= LEVEL).min_by(|a, b| far(a).total_cmp(&far(b)));
        s.lies = match beside { Some(m) => m.lies.map(|l| l + y - m.y).filter(|l| l * h > 0.0), None => Some(h).filter(|h| h.abs() >= ALONE) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use minimap::buoy::json::json;

    #[test]
    fn heights_are_unpacked() {
        assert_eq!(bytes("eiQcDg=="), [0x7a, 0x24, 0x1c, 0x0e]);
        assert!(bytes("ei!c").is_empty());
        // 10, and north of it 9; then 12, and 13 where 11 was to be expected.
        let g = Ground::read(&json!({ "x0": 0.0, "z0": 100.0, "cell": 10.0, "w": 2, "h": 2, "min": 50.0, "step": 2.0, "d": "FAEEBA==" })).unwrap();
        assert_eq!(g.all, [70.0, 68.0, 74.0, 76.0]);
        assert_eq!((g.at(5.0, 105.0), g.at(10.0, 110.0), g.at(4.0, 105.0), g.at(16.0, 105.0)), (Some(70.0), Some(72.0), None, None));
        assert!(Ground::read(&json!({ "x0": 0.0, "z0": 0.0, "cell": 10.0, "w": 3, "h": 2, "min": 0.0, "step": 1.0, "d": "FAEEBA==" })).is_none());
    }
}
