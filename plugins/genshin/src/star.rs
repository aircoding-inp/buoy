//! The white star with which the game marks an oculus on the minimap, and nowhere but where one still is.

/// Cells across the picture of a spot, and how many pixels of a picture 1440 high each is wide.
pub const SIDE: usize = 32;
const CELL: f32 = 1.5;
pub const WIDE: f32 = SIDE as f32 * CELL;
/// How far its tips reach.
const REACH: f32 = 15.5;
/// The star is drawn at least so bright, also in the dark; the ground between its arms has to be so much darker.
const BRIGHT: i32 = 165;
const DARKER: i32 = 22;

/// The cells of it, counted from its middle, and those between each two of its arms.
struct Shape { arms: Vec<(i32, i32)>, gaps: [Vec<(i32, i32)>; 4] }
fn shape() -> Shape {
    let mut s = Shape { arms: vec![], gaps: Default::default() };
    let far = SIDE as i32 / 2;
    for (i, j) in (-far..=far).flat_map(|j| (-far..=far).map(move |i| (i, j))) {
        let (x, y) = (i as f32 * CELL, j as f32 * CELL);
        // 1 on the edge of the star.
        let edge = (x.abs().powf(0.55) + y.abs().powf(0.55)).powf(1.0 / 0.55) / REACH;
        if edge < 0.75 { s.arms.push((i, j)) }
        if edge > 1.35 && x.hypot(y) < 12.5 { s.gaps[(i > 0) as usize * 2 + (j > 0) as usize].push((i, j)) }
    }
    s
}

/// Whether the star is in the middle of this picture or up to 4 pixels beside it; red, green, blue and one more for each cell. On 6288 other spots
/// of minimaps it saw five, each a real one; two in three of the real ones it does not see, under the arrow and on white ground.
pub fn is(px: &[u8]) -> bool {
    let low: Vec<Option<i32>> = px.chunks_exact(4).map(|p| { let [r, g, b] = [p[0], p[1], p[2]].map(i32::from); (!(r < 150 && g > 150 && b > 190)).then_some(r.min(g).min(b)) }).collect();
    if low.len() != SIDE * SIDE { return false }
    let (s, middle) = (shape(), SIDE as i32 / 2);
    (middle - 3..middle + 3).any(|y| (middle - 3..middle + 3).any(|x| at(&low, &s, x, y)))
}
/// `low`: the least of the three colours, where the player's arrow does not lie.
fn at(low: &[Option<i32>], s: &Shape, x: i32, y: i32) -> bool {
    let of = |(i, j): &(i32, i32)| { let (x, y) = (x + i, y + j); ((0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y)).then(|| low[y as usize * SIDE + x as usize]).flatten() };
    let mut arms: Vec<i32> = s.arms.iter().filter_map(of).collect();
    if arms.len() * 10 < s.arms.len() * 7 { return false }
    arms.sort_unstable();
    let dim = arms[arms.len() * 12 / 100];
    // The player's own pins often stand where an oculus is. One is dark in the middle. One has six points: none to the sides, but above and below that.
    if of(&(0, 0)).is_some_and(|l| l <= BRIGHT) { return false }
    let side = |i: i32| { let of = |j: i32| Some((of(&(6 * i, j))? + of(&(7 * i, j))?) / 2); Some(of(0)? > of(4)?.max(of(-4)?) + DARKER) };
    let sides = [side(-1), side(1)];
    sides.contains(&Some(true)) && !sides.contains(&Some(false)) && dim > BRIGHT && s.gaps.iter().all(|g| {
        let (white, all) = g.iter().filter_map(of).fold((0, 0), |n, l| (n.0 + (l > dim - DARKER) as i32, n.1 + 1));
        all > 4 && white * 4 <= all
    })
}

/// An oculus: its number, the map it is on, and where, in metres.
pub struct Oculus { pub id: String, pub map: String, pub x: f64, pub y: f64 }
/// How far from the middle of the minimap a star is looked for, in its pixels: near the rim the letters of the compass lie on it.
const SEEN: f64 = 104.0;
const CLOSE: f64 = 10.0;

/// Those the minimap shows, on which a pixel is so many metres. `star`: whether one is so far from its middle, in pixels. Of two so close to each
/// other that one star could be either it could be the one that is collected.
pub fn shown<'a>(all: &'a [Oculus], map: &str, x: f64, y: f64, metres: f64, star: impl Fn(f64, f64) -> bool) -> Vec<&'a str> {
    let near: Vec<&Oculus> = all.iter().filter(|o| o.map == map && (o.x - x).hypot(o.y - y) < (SEEN + CLOSE) * metres).collect();
    let alone = |o: &Oculus| !near.iter().any(|p| p.id != o.id && (o.x - p.x).hypot(o.y - p.y) < CLOSE * metres);
    near.iter().filter(|o| (o.x - x).hypot(o.y - y) < SEEN * metres && alone(o) && star((o.x - x) / metres, (o.y - y) / metres)).map(|o| o.id.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(ground: u8, reach: f32) -> Vec<u8> {
        let middle = (SIDE as f32 - 1.0) / 2.0;
        (0..SIDE * SIDE).flat_map(|i| {
            let (x, y) = (((i % SIDE) as f32 - middle) * CELL, ((i / SIDE) as f32 - middle) * CELL);
            let v = if (x.abs().powf(0.55) + y.abs().powf(0.55)).powf(1.0 / 0.55) < reach { 250 } else { ground };
            [v, v, v, 255]
        }).collect()
    }
    #[test]
    fn a_star_and_nothing_else() {
        assert!(is(&drawn(120, REACH)));
        assert!(!is(&drawn(240, REACH)), "white on white");
        assert!(!is(&drawn(120, 200.0)) && !is(&drawn(120, 1.0)));
        assert!(!is(&[]));
    }
    /// The pin that players set themselves, often where an oculus is, has six points.
    #[test]
    fn a_pin_is_no_star() {
        let middle = (SIDE as f32 - 1.0) / 2.0;
        for (tenths, dx, dy, ground) in (105..=170).step_by(5).flat_map(|r| (0..4).flat_map(move |i| (0..4).flat_map(move |j| [90u8, 150].map(|g| (r, i as f32 * 0.7, j as f32 * 0.7, g))))) {
            let r = tenths as f32 / 10.0;
            let px: Vec<u8> = (0..SIDE * SIDE).flat_map(|i| {
                let white = (0..9).filter(|k| {
                    let (x, y) = (((i % SIDE) as f32 - middle + (k % 3) as f32 / 3.0 - 0.33) * CELL - dx, ((i / SIDE) as f32 - middle + (k / 3) as f32 / 3.0 - 0.33) * CELL - dy);
                    // Two triangles, one upside down.
                    let up = |y: f32| y <= r / 2.0 && 1.732 * x.abs() - y <= r;
                    up(y) || up(-y)
                }).count() as u32;
                let v = (ground as u32 + (250 - ground as u32) * white / 9) as u8;
                [v, v, v, 255]
            }).collect();
            assert!(!is(&px), "{r} {dx} {dy} {ground}");
        }
    }
    #[test]
    fn only_what_is_certain_is_said() {
        let o = |id: &str, x: f64, y: f64| Oculus { id: id.into(), map: "2".into(), x, y };
        let all = [o("a", 50.0, 0.0), o("b", 0.0, 40.0), o("c", 0.0, 43.0), o("d", 25.0, 0.0), Oculus { map: "9".into(), ..o("e", 0.0, -50.0) }];
        let at = |px: f64, py: f64| move |x: f64, y: f64| (x - px).hypot(y - py) < 4.0;
        assert_eq!(shown(&all, "2", 0.0, 0.0, 1.0, at(50.0, 0.0)), ["a"]);
        assert_eq!(shown(&all, "2", 0.0, 0.0, 0.5, at(50.0, 0.0)), ["d"], "from closer");
        assert!(shown(&all, "2", 0.0, 0.0, 1.0, at(0.0, 41.0)).is_empty(), "b or c");
        assert!(shown(&all, "2", 0.0, 0.0, 1.0, at(0.0, -50.0)).is_empty(), "on another map");
    }
    /// Spots cut from photos on the official map: with an oculus, and beside one. Not in this repository.
    #[test]
    fn on_real_minimaps() {
        let of = |f: &str| std::fs::read(format!("{}/../../local/研究/原神/做/{f}", env!("CARGO_MANIFEST_DIR"))).map(|b| b.chunks_exact(SIDE * SIDE * 4).map(is).filter(|s| *s).count());
        let (Ok(with), Ok(without)) = (of("star-with.rgba"), of("star-without.rgba")) else { return };
        println!("{with} with, {without} without");
        assert!(with >= 20 && without <= 5);
    }
}
