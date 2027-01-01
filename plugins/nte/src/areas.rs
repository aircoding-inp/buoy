//! The districts of the city: which one a place belongs to, and their edges.

/// By the number the game's own names for its places have, and what the source calls them.
pub const AREAS: [(&str, &str, &[&str]); 7] = [
    ("001", "桥间地", &["桥间地"]), ("002", "未闻浦", &["未闻浦"]), ("003", "绘空町", &["绘空町"]), ("004", "米格尔区", &["米格尔区", "米尔格"]),
    ("005", "新赫兰德区", &["新赫兰德区", "新赫兰德"]), ("006", "泊暮区", &["泊暮区"]), ("009", "向阳岛", &["向阳岛"]),
];

/// Around these there are hills, and a height above the lowest places near says nothing.
pub const HILLS: [&str; 3] = ["002", "006", "009"];

/// The edges are drawn by us, along the streets and waters between the places that the game's own names tell apart. Two far isles lie in none.
pub struct Edges(Vec<(&'static str, Vec<[f64; 2]>)>);
impl Edges {
    pub fn read() -> Edges {
        let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]));
        Edges(include_str!("edges.txt").lines().filter_map(|l| { let (id, edge) = l.split_once('\t')?; Some((id, edge.split(' ').filter_map(point).collect())) }).collect())
    }
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &[[f64; 2]])> { self.0.iter().map(|(id, edge)| (*id, edge.as_slice())) }
    pub fn at(&self, x: f64, y: f64) -> Option<&'static str> { self.0.iter().find(|(_, edge)| inside(edge, x, y)).map(|e| e.0) }
}
fn inside(edge: &[[f64; 2]], x: f64, y: f64) -> bool {
    let last = edge.iter().cycle().skip(edge.len().max(1) - 1);
    edge.iter().zip(last).filter(|(a, b)| (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]).count() % 2 == 1
}

/// The number of the district in the game's own name for a stone or a gift: `OracleStone_009_004`, `Lv3_TreasureBox_009_002`.
pub fn signed(row: &str) -> Option<&'static str> {
    let rest = row.split_once("OracleStone_").or(row.split_once("TreasureBox_"))?.1;
    AREAS.iter().find(|a| rest.starts_with(a.0)).map(|a| a.0)
}
/// In that for what lies about: `HTTargetPoint_PropBox_Item_E06_066`. Of these numbers only this one is told for certain.
pub fn named(row: &str) -> Option<&'static str> { row.contains("_E06_").then_some("006") }
/// As the source calls it.
pub fn said(district: &str) -> Option<&'static str> { AREAS.iter().find(|a| a.2.contains(&district)).map(|a| a.0) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_spot_lies_in_two_districts() {
        let e = Edges::read();
        assert_eq!(e.all().map(|a| a.0).collect::<Vec<_>>(), AREAS.map(|a| a.0));
        for (x, y) in (-350..160).flat_map(|x| (-300..400).map(move |y| (x as f64 * 10.0 + 0.3, y as f64 * 10.0 + 0.3))) {
            assert!(e.all().filter(|(_, edge)| inside(edge, x, y)).count() < 2, "{x} {y}");
        }
        assert_eq!((e.at(-600.0, 300.0), e.at(0.0, 1000.0), e.at(-2300.0, -1000.0), e.at(0.0, 3000.0)), (Some("004"), Some("005"), Some("006"), None));
    }
}
