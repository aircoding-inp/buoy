//! What is special at single places, by the game's own names for them; and how one lies to the street.
use minimap::map::Lies;

/// 21的赠礼 that are there only after midnight in the game.
const NIGHT: [&str; 7] = ["Lv3_TreasureBox_004_002", "Lv3_TreasureBox_004_004", "Lv3_TreasureBox_004_006", "Lv3_TreasureBox_004_007", "Lv3_TreasureBox_005_001", "Lv3_TreasureBox_005_002", "Lv3_TreasureBox_005_003"];
/// Those that a paper plane brings, which has to be let fly from a mailbox in the streets around.
const PLANE: [&str; 11] = ["Lv2_TreasureBox_002_023", "Lv2_TreasureBox_002_024", "Lv2_TreasureBox_003_008", "Lv2_TreasureBox_003_009", "Lv2_TreasureBox_004_024", "Lv2_TreasureBox_004_025", "Lv2_TreasureBox_004_026", "Lv2_TreasureBox_004_027", "Lv2_TreasureBox_005_016", "Lv2_TreasureBox_005_017", "Lv2_TreasureBox_005_018"];
/// What holds one, where it does not lie about.
const HOLDS: [(&str, &[&str]); 5] = [
    ("鲤鱼旗", &["Lv2_TreasureBox_001_012", "Lv2_TreasureBox_001_013", "Lv2_TreasureBox_002_014", "Lv2_TreasureBox_002_020", "Lv2_TreasureBox_002_021", "Lv2_TreasureBox_003_012", "Lv2_TreasureBox_003_017", "Lv2_TreasureBox_003_018", "Lv2_TreasureBox_003_019", "Lv2_TreasureBox_005_003", "Lv2_TreasureBox_005_004", "Lv2_TreasureBox_005_005", "Lv2_TreasureBox_005_006"]),
    ("储物柜", &["Lv2_TreasureBox_001_001", "Lv2_TreasureBox_001_002", "Lv2_TreasureBox_002_001", "Lv2_TreasureBox_003_001", "Lv2_TreasureBox_003_002", "Lv2_TreasureBox_003_007", "Lv2_TreasureBox_004_029", "Lv2_TreasureBox_004_031", "Lv2_TreasureBox_005_001", "Lv2_TreasureBox_005_002", "Lv2_TreasureBox_005_010"]),
    ("涂鸦墙", &["Lv3_TreasureBox_001_001", "Lv3_TreasureBox_003_002", "Lv3_TreasureBox_003_003", "Lv3_TreasureBox_003_004", "Lv3_TreasureBox_003_005"]),
    ("黑伞", &["Lv2_TreasureBox_003_006", "Lv2_TreasureBox_003_014", "Lv2_TreasureBox_005_007"]),
    ("玩具熊", &["Lv2_TreasureBox_005_011", "Lv2_TreasureBox_005_013", "Lv2_TreasureBox_005_015"]),
];

pub fn holds(id: &str) -> &'static str { HOLDS.iter().find(|h| h.1.contains(&id)).map_or("", |h| h.0) }
pub fn tip(id: &str) -> &'static str {
    if NIGHT.contains(&id) { "游戏里零点以后才出现" }
    else if PLANE.contains(&id) { "先在附近的信箱放出纸飞机" }
    else if id == "Lv2_TreasureBox_002_011" { "先完成支线「不言不知秋」" }
    else if holds(id) == "黑伞" { "靠近后会被拉进异象空间" }
    else { "" }
}

/// No ground of the city is lower than its shores, at 22.4 m: what is lies below it.
const SHORE: f64 = 22.0;
/// How far around a place others tell where the street is, and from how much on it is said, in metres.
const AROUND: f64 = 45.0;
const HIGH: f64 = 8.0;
/// The street is the lowest level on which two of those around lie, within so much.
const LEVEL: f64 = 3.0;

/// Where the street is, if enough of the others lie around: (x, y, z) each. Checked against 63 places that lie high above it by this and are
/// described elsewhere in words: 62 of them are on roofs, balconies, signs or bridges.
fn street(at: (f64, f64, f64), all: &[(f64, f64, f64)]) -> Option<f64> {
    let mut near: Vec<f64> = all.iter().filter(|o| { let far = (o.0 - at.0).powi(2) + (o.1 - at.1).powi(2); far > 0.25 && far < AROUND * AROUND }).map(|o| o.2).collect();
    if near.len() < 3 { return None }
    near.sort_by(f64::total_cmp);
    let level = near.iter().map(|low| near.iter().copied().filter(|z| (0.0..LEVEL).contains(&(z - low))).collect::<Vec<_>>()).find(|l| l.len() >= 2)?;
    Some((level[(level.len() - 1) / 2] + level[level.len() / 2]) / 2.0)
}
/// How this place lies to it, if that is far. `roofs`: whether what is high here stands on something, and not on a hill.
pub fn lies(at: (f64, f64, f64), roofs: bool, all: &[(f64, f64, f64)]) -> Option<Lies> {
    if at.2 >= SHORE && !roofs { return None }
    let far = street(at, all).map(|s| at.2 - s);
    let metres = |f: f64| Lies::Metres(f.round());
    if at.2 < SHORE { return Some(far.filter(|f| *f <= -HIGH).map_or(Lies::Below, metres)) }
    far.filter(|f| *f >= HIGH).map(metres)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_is_high_and_a_lone_cellar_is_not_the_street() {
        let street = [(10.0, 0.0, 30.0), (0.0, 20.0, 30.5), (-15.0, 5.0, 31.0), (5.0, 5.0, 8.0), (300.0, 0.0, 0.0)];
        let of = |x: f64, z: f64, roofs: bool| lies((x, 0.0, z), roofs, &street);
        assert_eq!((of(0.0, 55.5, true), of(0.0, 55.5, false), of(0.0, 34.0, true)), (Some(Lies::Metres(25.0)), None, None));
        assert_eq!((of(0.0, -10.5, false), of(900.0, -10.5, false)), (Some(Lies::Metres(-41.0)), Some(Lies::Below)), "how deep only the street can tell");
        assert_eq!(of(900.0, 55.0, true), None, "nothing around");
    }
    #[test]
    fn nothing_is_said_twice_of_one() {
        let all: Vec<&str> = NIGHT.iter().chain(&PLANE).copied().collect();
        assert!(all.iter().enumerate().all(|(i, a)| !all[i + 1..].contains(a)));
        assert!(HOLDS.iter().flat_map(|h| h.1).all(|i| !PLANE.contains(i)));
    }
}
