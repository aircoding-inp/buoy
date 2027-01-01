//! Which ground the minimap has shown well enough to say of it what is left there. Kept from one time to the next.
use crate::signs::SIDE;
use buoy::json::{Value, json};
use std::collections::BTreeMap;

/// Metres, and cells to the east and to the south: all of the city.
pub const CELL: f64 = 8.0;
pub const WIDE: usize = 300;
pub const HIGH: usize = 200;
/// Pixels of the minimap from the player between which a cell is seen: nearer his arrow lies over it, further the rim.
const SEEN: (f64, f64) = (22.0, 80.0);
/// So often, and for so long: what is needed to call a place empty.
const ENOUGH: (u32, u64) = (6, 1200);

#[derive(Clone)]
pub struct Known { bits: Vec<u8>, looks: BTreeMap<usize, (u32, u64)> }

impl Known {
    pub fn read(bits: Option<Vec<u8>>) -> Known { Known { bits: bits.filter(|b| b.len() == WIDE * HIGH / 8).unwrap_or_else(|| vec![0; WIDE * HIGH / 8]), looks: BTreeMap::new() } }
    pub fn bits(&self) -> &[u8] { &self.bits }
    pub fn add(&mut self, other: &Known) { for (a, b) in self.bits.iter_mut().zip(&other.bits) { *a |= b; } }
    fn has(&self, cell: usize) -> bool { self.bits[cell / 8] & 128 >> (cell % 8) != 0 }

    /// The player stood at (x, y), `sight`: metres in a pixel. `sure`: the game shows its signs. Whether more is known now.
    pub fn look(&mut self, now: u64, (x, y): (f64, f64), sight: f64, sure: bool) -> bool {
        let reach = SEEN.1 * sight;
        let range = |at: f64, most: usize| ((at - reach) / CELL).floor().max(0.0) as usize..(((at + reach) / CELL).ceil().max(0.0) as usize).min(most);
        let far = |cell: usize| buoy::far(((cell % WIDE) as f64 + 0.5) * CELL - x, ((cell / WIDE) as f64 + 0.5) * CELL - y) / sight;
        // Who goes away and comes back begins anew.
        self.looks.retain(|cell, _| far(*cell) <= SIDE as f64);
        for cell in range(y, HIGH).flat_map(|j| range(x, WIDE).map(move |i| j * WIDE + i)) {
            if !self.has(cell) && (SEEN.0..=SEEN.1).contains(&far(cell)) { self.looks.entry(cell).or_insert((0, now)).0 += 1; }
        }
        if !sure { return false; }
        let new: Vec<usize> = self.looks.extract_if(.., |_, (n, since)| *n >= ENOUGH.0 && now >= *since + ENOUGH.1).map(|l| l.0).collect();
        for cell in &new { self.bits[cell / 8] |= 128 >> (cell % 8); }
        !new.is_empty()
    }
    /// As `known@1`. `kinds`: those of which the game shows what is left.
    pub fn fact(&self, chart: &str, kinds: &std::collections::BTreeSet<&str>) -> Value { json!({ "chart": chart, "x": 0.0, "y": 0.0, "cell": CELL, "wide": WIDE, "bits": buoy::base64(&self.bits), "kinds": kinds }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_he_walks_past_becomes_known() {
        let mut k = Known::read(None);
        let at = |x: f64, y: f64| (y / CELL) as usize * WIDE + (x / CELL) as usize;
        for i in 0..6 { assert!(!k.look(i * 200, (1000.0, 800.0), 0.4, true)); }
        assert!(k.look(1200, (1000.0, 800.0), 0.4, true));
        assert!(k.has(at(1020.0, 800.0)) && k.has(at(1000.0, 776.0)) && !k.has(at(1000.0, 800.0)) && !k.has(at(1040.0, 800.0)), "neither under his arrow nor too far");
        for i in 0..10 { k.look(2000 + i * 200, (1016.0, 800.0), 0.4, true); }
        assert!(k.has(at(1000.0, 800.0)));
        // As long as nothing says that signs are shown it waits; and a corner of the city is no harm.
        for i in 0..20 { assert!(!k.look(9000 + i * 200, (0.0, 0.0), 0.4, false)); }
        assert!(!k.has(at(20.0, 4.0)) && k.look(13_000, (0.0, 0.0), 0.4, true) && k.has(at(20.0, 4.0)));
        let again = Known::read(Some(k.bits().to_vec()));
        assert!(again.has(at(20.0, 4.0)) && !Known::read(Some(vec![1, 2])).has(at(20.0, 4.0)));
    }
}
