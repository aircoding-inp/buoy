//! The floors of the official map: a picture for each, as large as its whole level and mostly empty. The game's minimap lays it upon the ground,
//! which is dark then.
use minimap::{Chart, Grid, Tile};

/// Of each its number, the address of its picture, how large that is in pixels, where its top left lies in metres, and which of its pixels are
/// drawn on: from x and y, to x and y.
const FLOORS: &str = include_str!("floors.txt");
/// Pixels of these pictures for a metre.
const FINE: f64 = 4.6875;
/// So much of the ground around it, in metres, as the minimap shows of it.
const AROUND: f64 = 64.0;
/// So far beyond what is drawn he may still stand on it.
pub const EDGE: f64 = 6.0;
/// How bright the ground is there.
pub const DARK: f64 = 0.25;

/// What several floors in the same spot are called together, by the number of their set, where their names do not begin alike.
const CALLED: [(&str, &str); 8] = [("4", "地下实验室"), ("8", "档案库"), ("28", "首墩"), ("33", "原型研发室"), ("49", "天师桩"), ("56", "旧水坝西侧"), ("57", "旧水坝南侧"), ("58", "旧水坝北侧")];
/// The source counts floors from the ground, up from 1 and down from -1; only those of the old dam and of 首墩内部 it counts from the lowest one on.
/// All of them are above the ground all the same, by the heights of what lies on them and around them, but in this set those up to this number.
const SUNK: (&str, i64) = ("56", 1);
pub fn above(set: &str, tier: i64) -> bool { tier > if set == SUNK.0 { SUNK.1 } else { 0 } }

/// The name of them all, and of each what is left of its own. One that is alone has none.
pub fn names(set: &str, own: &[&str]) -> (String, Vec<String>) {
    let [first, others @ ..] = own else { return Default::default() };
    if others.is_empty() { return (first.to_string(), vec![String::new()]) }
    let alike = first.char_indices().map(|(i, c)| i + c.len_utf8()).take_while(|to| others.iter().all(|o| o.starts_with(&first[..*to]))).last().unwrap_or(0);
    let start = first[..alike].trim_end_matches("地下");
    let called = CALLED.iter().find(|c| c.0 == set).map_or(if start.chars().count() > 1 { start } else { first }, |c| c.1);
    (called.into(), own.iter().map(|o| o.strip_prefix(called).filter(|o| !o.is_empty()).unwrap_or(o).to_string()).collect())
}

/// The chart below that of this id, if it is one of these.
pub fn below(chart: &str) -> Option<&str> { chart.rsplit_once("/").map(|c| c.0) }

/// `below`: the chart it lies upon. A floor that came after the table was written has no picture.
pub fn chart(id: i64, below: &Chart, area: &str, floor: &str, above: bool) -> Chart {
    let on = &below.id;
    let bare = Chart { inside: true, above, id: format!("{on}/{id}"), floor: floor.into(), area: area.into(), world: on.into(), ..Chart::default() };
    let Some((address, [w, h, left, top, x0, y0, x1, y1])) = drawn(id) else { return bare };
    let grid = |ground: &Grid, per: f64| {
        let of = |v: f64| (v / per) as i32;
        let start = |drawn: f64| of(drawn / FINE - AROUND);
        let (i, j) = (start(x0), start(y0));
        let (x, y) = (left + i as f64 * per, top + j as f64 * per);
        let size = (of((x1 - x0) / FINE + 2.0 * AROUND) as u32, of((y1 - y0) / FINE + 2.0 * AROUND) as u32);
        let own = Tile { name: address.replace('/', "-"), address: address.into(), at: (-i, -j), wide: (w / FINE / per).ceil() as u32, high: (h / FINE / per).ceil() as u32, per: FINE * per, light: 1.0 };
        // The ground lies in pixels of its own size.
        let by = ground.per / per;
        let at = |t: i32, from: f64, to: f64| ((from - to) / per + t as f64 * by).round() as i32;
        let long = |v: u32| (v as f64 * by) as u32;
        let mut tiles: Vec<Tile> = ground.tiles.iter().map(|t| Tile { at: (at(t.at.0, ground.x, x), at(t.at.1, ground.y, y)), wide: long(t.wide), high: long(t.high), per: t.per / by, light: DARK, ..t.clone() }).collect();
        tiles.retain(|t| t.at.0 < size.0 as i32 && t.at.1 < size.1 as i32 && t.at.0 + t.wide as i32 > 0 && t.at.1 + t.high as i32 > 0);
        tiles.push(own);
        Grid { size, x, y, per, tiles, ground: ground.ground, levels: None, curve: &[] }
    };
    let within = Some([left + x0 / FINE - EDGE, top + y0 / FINE - EDGE, left + x1 / FINE + EDGE, top + y1 / FINE + EDGE]);
    Chart { within, aerial: true, small: grid(&below.small, below.small.per), large: Some(grid(&below.small, below.small.per / 2.0)), fine: below.fine.as_ref().map(|g| grid(g, 1.0 / FINE)), ..bare }
}
/// The address of its picture, and the numbers after it.
fn drawn(id: i64) -> Option<(&'static str, [f64; 8])> {
    let mut row = FLOORS.lines().map(|l| l.split(' ')).find(|r| r.clone().next().and_then(|n| n.parse().ok()) == Some(id))?;
    let address = row.nth(1)?;
    Some((address, row.filter_map(|v| v.parse().ok()).collect::<Vec<_>>().try_into().ok()?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn floors_in_one_spot_have_a_name_together() {
        let of = |set: &str, own: &[&str]| super::names(set, own);
        assert_eq!(of("18", &["储备站二层", "储备站一层", "储备站地下室"]), ("储备站".into(), vec!["二层".into(), "一层".into(), "地下室".into()]));
        assert_eq!(of("7", &["深层管理区地下一层", "深层管理区地下二层"]), ("深层管理区".into(), vec!["地下一层".into(), "地下二层".into()]));
        assert_eq!(of("30", &["测试区", "测试区深处"]), ("测试区".into(), vec!["测试区".into(), "深处".into()]));
        assert_eq!(of("4", &["实验室通道", "地下实验室"]).1, ["实验室通道", "地下实验室"]);
        assert_eq!(of("6", &["临时避难所"]), ("临时避难所".into(), vec![String::new()]));
        assert_eq!(of("99", &["钟楼", "地窖"]), ("钟楼".into(), vec!["钟楼".into(), "地窖".into()]), "never the name of the ground around it");
    }
}
