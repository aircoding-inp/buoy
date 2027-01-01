//! 像差, the depths of the valley. The official map does not have it; these pictures are from Endfield-Map-CLS, whose author has cut them from the
//! game's own map and put them together. Their pixels are the only measure there is: a metre is what the minimap shows everywhere else.
//! Its floors have neither names nor an order, so they help to find him and are told as one chart.
use crate::floors::{DARK, EDGE};
use minimap::map::{Place, Places};
use minimap::{Chart, Grid, Tile};

pub const FROM: &str = "https://cdn.jsdelivr.net/gh/Lemon-miaow/Endfield-Map-CLS@62d4e9019b3c92bc8f115f06343a0ee8cd83b239/source_images/";
pub const ID: &str = "valley";
/// The map in whose game world it is, whose pictures of chests it has too.
pub const BESIDE: &str = "map01";
/// Pixels for a metre, and how large the ground is.
const FINE: f64 = 0.75;
const SIZE: (u32, u32) = (768, 960);
const AROUND: i32 = 48;
/// The floors: number, where they begin on the ground, and how large they are.
const FLOORS: [(u32, i32, i32, u32, u32); 8] = [(52, 256, 352, 256, 352), (54, 256, 352, 256, 256), (56, 160, 352, 256, 256), (62, 352, 448, 160, 256), (63, 256, 448, 256, 256), (66, 448, 160, 160, 256), (186, 352, 448, 256, 256), (187, 352, 352, 256, 256)];

/// Chests and keys, measured by us in public videos: where the player stands on the minimap when he takes them, and the pins on his opened map.
/// A line each: chest or key, area, number, metres to the east and to the south, how many lie there.
const PLACES: &str = include_str!("valley.txt");
const CHEST: &str = "valley-chest";
const KEY: &str = "valley-key";

/// `chest`: the picture of a chest.
pub fn places(all: &mut Places, chest: &str) {
    all.kind(CHEST, "像差宝箱", "谷地像差", chest, false);
    all.kind(KEY, "像差钥匙", "谷地像差", "", false);
    all.area(ID, "谷地像差");
    for l in PLACES.lines() {
        let mut w = l.split(' ');
        let (Some(what), Some(area), Some(number)) = (w.next(), w.next(), w.next()) else { continue };
        let mut n = w.filter_map(|w| w.parse::<f64>().ok());
        let (Some(x), Some(y), Some(count)) = (n.next(), n.next(), n.next()) else { continue };
        let within = format!("{ID}-{area}");
        all.area_in(&within, &format!("像差区域{area}"), ID);
        // Keys are counted anew in each area.
        let id = if what == "c" { format!("{ID}-c{number}") } else { format!("{ID}-k{area}-{number}") };
        all.place(Place { id: &id, kind: if what == "c" { CHEST } else { KEY }, area: &within, chart: ID, x, y, count: count as u32, ..Place::default() });
    }
}

/// None of them is needed for the rest of the game: they are looked at when he is nowhere else.
pub fn charts(per: f64, ground: Option<u8>) -> impl Iterator<Item = Chart> {
    let tile = move |file: String, per: f64, at: (i32, i32), size: (u32, u32), light: f64| {
        let of = |v: f64| (v / FINE / per).round();
        Tile { address: format!("{FROM}{file}"), name: file, at: (of(at.0 as f64) as i32, of(at.1 as f64) as i32), wide: of(size.0 as f64) as u32, high: of(size.1 as f64) as u32, per: FINE * per, light }
    };
    let grid = move |per: f64, floor: Option<(u32, i32, i32, u32, u32)>| {
        // Of the ground around a floor as much as the minimap shows with it.
        let (x, y, w, h) = floor.map_or((0, 0, SIZE.0, SIZE.1), |(_, x, y, w, h)| (x - AROUND, y - AROUND, w + 2 * AROUND as u32, h + 2 * AROUND as u32));
        let base = tile("Dung01Base.png".into(), per, (-x, -y), SIZE, if floor.is_some() { DARK } else { 1.0 });
        let own = floor.map(|(n, _, _, w, h)| tile(format!("Dung01Tier{n}.png"), per, (AROUND, AROUND), (w, h), 1.0));
        let of = |v: u32| (v as f64 / FINE / per) as u32;
        Grid { size: (of(w), of(h)), x: x as f64 / FINE, y: y as f64 / FINE, per, tiles: std::iter::once(base).chain(own).collect(), ground, levels: None, curve: &[] }
    };
    std::iter::once(None).chain(FLOORS.map(Some)).map(move |f| {
        let id = f.map_or(ID.into(), |f| format!("{ID}/{}", f.0));
        let known = if f.is_some() { ID.into() } else { String::new() };
        let within = f.map(|(_, x, y, w, h)| [x as f64 / FINE - EDGE, y as f64 / FINE - EDGE, (x + w as i32) as f64 / FINE + EDGE, (y + h as i32) as f64 / FINE + EDGE]);
        Chart { inside: true, known, within, id, name: "像差".into(), world: ID.into(), small: grid(per, f), large: Some(grid(per / 2.0, f)), ..Chart::default() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_place_lies_on_the_ground_and_has_an_id_of_its_own() {
        let mut ids = std::collections::HashSet::new();
        for l in PLACES.lines() {
            let w: Vec<&str> = l.split(' ').collect();
            let n: Vec<f64> = w[1..].iter().map(|w| w.parse().unwrap()).collect();
            assert!(matches!(w[0], "c" | "k") && (1.0..=6.0).contains(&n[0]) && n[4] >= 1.0, "{l}");
            assert!(n[2] > 0.0 && n[2] < SIZE.0 as f64 / FINE && n[3] > 0.0 && n[3] < SIZE.1 as f64 / FINE, "{l}");
            assert!(ids.insert(if w[0] == "c" { format!("c{}", w[2]) } else { format!("k{}-{}", w[1], w[2]) }), "{l}");
        }
    }
}
