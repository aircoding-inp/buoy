//! Which ground the game has shown well enough to say of it what is left there, as the fact `known@1` tells it.
use crate::data::Data;
use buoy::json::Value;

/// Metres: half the width of the widest street between two areas.
const STREET: f64 = 32.0;

#[derive(Default, PartialEq)]
pub struct Ground { pub chart: String, pub x: f64, pub y: f64, pub cell: f64, pub wide: usize, /// The area of each cell, and whether it is known.
    cells: Vec<Option<(u16, bool)>> }

impl Ground {
    pub fn read(v: &Value, d: &Data) -> Option<Ground> {
        let n = |key: &str| v[key].as_f64();
        let (chart, x, y, cell, wide) = (v["chart"].as_str()?.to_string(), n("x")?, n("y")?, n("cell").filter(|c| *c > 0.0)?, v["wide"].as_u64().filter(|w| *w > 0)? as usize);
        let bits = buoy::from_base64(v["bits"].as_str()?)?;
        let mut cells = vec![None; bits.len() * 8 / wide * wide];
        let at = d.chart(&chart)?;
        if d.charts[at].area.is_none() {
            // Row by row between the crossings of the edges: asking of each cell whether it is inside would take many times as long.
            for (a, area) in d.areas.iter().enumerate().rev() {
                for (j, row) in cells.chunks_mut(wide).enumerate() {
                    let at = y + (j as f64 + 0.5) * cell;
                    let s = &area.shape;
                    let mut cross: Vec<f64> = (0..s.len()).filter_map(|i| { let (p, q) = (s[i], s[(i + 1) % s.len()]); ((p.1 > at) != (q.1 > at)).then(|| p.0 + (q.0 - p.0) * (at - p.1) / (q.1 - p.1)) }).collect();
                    cross.sort_by(f64::total_cmp);
                    let of = |x0: f64| (((x0 - x) / cell - 0.5).ceil().max(0.0) as usize).min(wide);
                    for c in cross.chunks_exact(2) { let (from, to) = (of(c[0]), of(c[1])); if from < to { row[from..to].fill(Some((a as u16, false))); } }
                }
            }
        }
        // The edges run along the streets, which belong to nobody; and he walks past the last house too.
        for _ in 0..(STREET / cell).round() as usize {
            let was = cells.clone();
            for i in (0..cells.len()).filter(|i| was[*i].is_none()) {
                cells[i] = [(i % wide > 0).then(|| i - 1), (i % wide + 1 < wide).then_some(i + 1), i.checked_sub(wide), Some(i + wide)].into_iter().flatten().find_map(|n| *was.get(n)?);
            }
        }
        for (i, c) in cells.iter_mut().enumerate() { if let Some(c) = c { c.1 = bits[i / 8] & 128 >> (i % 8) != 0; } }
        Some(Ground { chart, x, y, cell, wide, cells })
    }
    /// How strongly each cell is covered: all that belongs to an area and is not known.
    pub fn veil(&self) -> Vec<u8> { self.cells.iter().map(|c| if matches!(c, Some((_, false))) { 255 } else { 0 }).collect() }
    /// Known cells and all of them, of one area or of all.
    #[cfg(test)]
    fn share(&self, area: Option<usize>) -> (usize, usize) {
        self.cells.iter().flatten().filter(|c| area.is_none_or(|a| c.0 as usize == a)).fold((0, 0), |n, c| (n.0 + c.1 as usize, n.1 + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use buoy::json::json;

    #[test]
    fn cells_of_areas() {
        let d = json!({ "charts": [{ "id": "s" }], "kinds": [], "places": [], "areas": [{ "id": "a", "name": "a", "shape": [[0, 0], [40, 0], [40, 30], [0, 30]] }, { "id": "b", "name": "b", "shape": [[40, 0], [80, 40], [40, 40]] }] });
        let d = Data::read(d.to_string().as_bytes()).unwrap();
        // 8 cells of 10 m in a row, 5 rows; the first and the last of the first row are known. Streets are three cells wide.
        let g = Ground::read(&json!({ "chart": "s", "x": 0.0, "y": 0.0, "cell": 10.0, "wide": 8, "bits": "gQAAAAA=" }), &d).unwrap();
        let rows: Vec<String> = g.veil().chunks(8).map(|r| r.iter().map(|c| if *c > 0 { '#' } else { '.' }).collect()).collect();
        assert_eq!(rows, [".######.", "########", "########", "########", "########"].map(String::from));
        assert_eq!((g.share(Some(0)).0, g.share(Some(1)).0, g.share(None)), (1, 0, (1, 39)));
        let far = Ground::read(&json!({ "chart": "s", "x": -50.0, "y": 0.0, "cell": 10.0, "wide": 8, "bits": "gQAAAAA=" }), &d).unwrap();
        assert_eq!(far.share(None).1, 27, "no further than a street");
    }
}
