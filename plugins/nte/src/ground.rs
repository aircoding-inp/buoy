//! The map, from two sources. 7964.618 m are 26112 pixels of its finest pictures; the middle is at (0, 800) m. The older map lies 466 and
//! 3477 of those pixels from the top left of the newer one: seven spots in the city, laid upon each other, all said the same, and where
//! nothing was built since the two are alike by 0.98 and more.
use minimap::map::{Grid, Tile};

pub const TILE: i32 = 512;
/// Metres in a pixel of the finest pictures.
const PER: f64 = 7964.618 / 26112.0;
/// The top left of the newer map, in metres; and of the older one on it, in those pixels.
const CORNER: (f64, f64) = (-7964.618 / 2.0, 800.0 - 7964.618 / 2.0);
const OLD: (i32, i32) = (466, 3477);

/// What the older map does not have, in tiles of the second finest pictures of the newer one: row, first and last column.
const NEW: &[(i32, i32, i32)] = &[
    // 泊暮区
    (0, 6, 6), (1, 4, 7), (2, 4, 7), (3, 3, 7), (4, 3, 7), (5, 2, 9), (6, 2, 9), (7, 2, 9),
    // And as far into the city as its hills go: the road from there is on this one alone, and no lake is cut in two shades.
    (8, 2, 13), (9, 3, 13), (10, 3, 13), (11, 2, 13), (12, 3, 6), (13, 3, 5), (14, 4, 5), (15, 3, 6),
    // 噗卡乐园, the island in the east.
    (14, 12, 16), (15, 12, 16), (16, 14, 17), (17, 14, 17),
    // Two pieces of the road over the sea.
    (22, 10, 10), (25, 9, 9),
];

/// How the addresses begin, for the lists.
pub const CITY: &str = "city:/";
pub const LATER: &str = "later:/";

/// Every step makes the pictures half as large. `wide`: so many pixels of the grid a tile has, whose own are `TILE`.
pub fn grid(steps: u32, name: &str, wide: i32) -> Grid {
    let by = (1 << steps) as f64 * TILE as f64 / wide as f64;
    let level = format!("{}{steps}", if steps == 0 { "" } else { "-" });
    let side = [44, 22, 11, 6, 3, 2, 1][steps as usize];
    let (fewer, own) = ((1 << steps) / 2, TILE as f64 / wide as f64);
    let mut tiles: Vec<Tile> = (0..side * side).map(|n| (n % side, n / side)).map(|(i, j)| Tile { name: format!("{name}/{i}-{j}.jpg"), address: format!("{CITY}public/tiles/{level}/{i}/{j}.jpg"), at: (i * wide, j * wide), wide: wide as u32, high: wide as u32, light: 1.0, per: own }).collect();
    // The newer ones lie on top. Half a pixel is lost there, not in the city.
    let half = |v: i32| (v as f64 / by).round() as i32;
    let mut later: Vec<(i32, i32)> = NEW.iter().flat_map(|(j, from, to)| (*from..=*to).map(move |i| (i / fewer, j / fewer))).collect();
    later.sort();
    later.dedup();
    tiles.extend(later.into_iter().map(|(i, j)| Tile { name: format!("new-{name}/{i}-{j}.jpg"), address: format!("{LATER}{level}/{i}/{j}.jpg"), at: (i * wide - half(OLD.0), j * wide - half(OLD.1)), wide: wide as u32, high: wide as u32, light: 1.0, per: own }));
    let least = |f: fn(&Tile) -> i32| tiles.iter().map(f).min().unwrap_or(0);
    let most = |f: fn(&Tile) -> i32| tiles.iter().map(f).max().unwrap_or(0) + wide;
    let (from, to) = ((least(|t| t.at.0), least(|t| t.at.1)), (most(|t| t.at.0), most(|t| t.at.1)));
    // The older map is 44 tiles wide and high; where that is no whole number of these, the last ones go on in one colour.
    let ends = (44.0 * wide as f64 / (1 << steps) as f64) as i32;
    let to = (to.0.min(ends), to.1.min(ends));
    for t in &mut tiles { t.at = (t.at.0 - from.0, t.at.1 - from.1); }
    let per = PER * by;
    Grid { size: ((to.0 - from.0) as u32, (to.1 - from.1) as u32), x: CORNER.0 + OLD.0 as f64 * PER + from.0 as f64 * per, y: CORNER.1 + OLD.1 as f64 * PER + from.1 as f64 * per, per, tiles, ground: None, levels: None, curve: &[] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_maps_have_the_same_place_for_a_metre() {
        for (steps, wide) in [(1, 512), (3, 512), (3, 620)] {
            let g = grid(steps, "x", wide);
            // The middle of the newer map is a corner of its tiles: 25.5 of the second finest, so half of a tile there.
            let mid = g.pixel(0.0, 800.0);
            let t = g.tiles.iter().find(|t| t.name.starts_with("new-")).unwrap();
            let (i, j) = t.name[6..].trim_end_matches(".jpg").split_once('-').map(|(i, j)| (i.parse::<i32>().unwrap(), j.parse::<i32>().unwrap())).unwrap();
            let own = 13056.0 / (1 << (steps - 1)) as f64 / 2.0 * wide as f64 / 512.0;
            let (x, y) = (t.at.0 as f64 + own - (i * wide) as f64, t.at.1 as f64 + own - (j * wide) as f64);
            assert!((mid.x - x).abs() <= 0.51 && (mid.y - y).abs() <= 0.51, "{steps}: {mid:?} {x} {y}");
        }
    }
    #[test]
    fn no_tile_is_named_twice() {
        let g = grid(1, "l", TILE);
        let names: std::collections::HashSet<&str> = g.tiles.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), g.tiles.len());
        assert!(g.tiles.iter().all(|t| t.at.0 >= 0 && t.at.1 >= 0));
    }
}
