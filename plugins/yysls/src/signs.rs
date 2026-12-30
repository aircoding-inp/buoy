//! What the minimap itself shows of the places: a black butterfly where an oddity is still to be picked. Of 41 read in pictures whose place
//! was found, 31 lay within 12 metres of an oddity on the list, and the next one was at least 23 away. There is a black chest too, but of 22
//! only one lay at a chest of the list: it is not read. A golden chevron beside a sign says that it is higher or lower. Butterflies have it too,
//! but seldom: of the three read at 97 of them all were wrong, so it is not read either.
//! Everything here in pixels of a picture 1080 high, from the middle of the minimap.
//!
//! The shape is drawn after the look of it, no part of the game's pictures. It is as good as black, with a thin bright edge around it
//! wherever the ground is dark. So it is compared only within and just outside of that edge.

/// Across the part of the picture that is read, with the arrow in the middle.
pub const SIDE: usize = 208;
/// As far out as signs lie on their places: further out are only those that point the way.
const OUT: f32 = 94.0;
/// The arrow covers what is here.
const ARROW: f32 = 11.0;
const LIKE: f32 = 0.72;
/// How bright the heart of a sign may be, and how much brighter what lies around it is at least.
const BLACK: f32 = 95.0;
const APART: f32 = 25.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sign { pub x: f32, pub y: f32, pub like: f32 }

type Line = &'static [(f32, f32)];
/// A wing up, one to the side, and the body with another below; around the middle of the sign.
const BUTTERFLY: [Line; 2] = [
    &[(3.0, -9.5), (4.7, -7.0), (5.2, -4.3), (3.6, -2.2), (1.2, -0.6), (-1.2, 1.4), (-1.4, -0.6), (0.2, -3.6), (1.7, -6.6)],
    &[(-3.7, -1.3), (-1.8, -0.7), (-0.4, 1.0), (3.0, 0.7), (6.2, 1.2), (5.0, 2.6), (1.6, 2.8), (3.0, 4.4), (3.1, 6.4), (2.6, 8.4), (0.4, 6.8), (-1.6, 3.9), (-3.4, 3.2), (-3.2, 0.8)],
];
/// This spot of it is black in any case.
const HEART: (i32, i32) = (0, 4);
const R: i32 = 12;

/// One cell of a shape: where, and how much it is outside: from 0 to 1.
struct Cell { x: i32, y: i32, out: f32 }
pub struct Signs { cells: Vec<Cell> }

impl Default for Signs { fn default() -> Signs { Signs { cells: cells(&BUTTERFLY) } } }

fn inside(line: &[(f32, f32)], x: f32, y: f32) -> bool {
    line.iter().skip(line.len() - 1).chain(line).zip(line).filter(|((a, b), (c, d))| (*b > y) != (*d > y) && x < (a - c) * (y - d) / (b - d) + c).count() % 2 == 1
}
fn cells(lines: &[Line]) -> Vec<Cell> {
    const FINE: i32 = 4;
    let filled = |x: i32, y: i32| (0..FINE * FINE).filter(|i| { let at = |n: i32| (n as f32 + 0.5) / FINE as f32 - 0.5; lines.iter().any(|l| inside(l, x as f32 + at(i % FINE), y as f32 + at(i / FINE))) }).count() as f32 / (FINE * FINE) as f32;
    let near = |x: i32, y: i32| (-2..=2).any(|j: i32| (-2..=2).any(|i: i32| i * i + j * j <= 5 && filled(x + i, y + j) > 0.4));
    (-R..=R).flat_map(|y| (-R..=R).map(move |x| (x, y))).filter(|(x, y)| near(*x, *y)).map(|(x, y)| Cell { x, y, out: 1.0 - filled(x, y) }).collect()
}

impl Signs {
    /// `px`: red, green, blue and one more for each of `SIDE` by `SIDE` pixels.
    pub fn read(&self, px: &[u8]) -> Vec<Sign> {
        if px.len() != SIDE * SIDE * 4 { return vec![] }
        let light: Vec<f32> = px.chunks_exact(4).map(|p| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11).collect();
        let middle = SIDE as i32 / 2;
        let mut all: Vec<Sign> = vec![];
        for y in R - middle..middle - R { for x in R - middle..middle - R {
            let far = (x as f32).hypot(y as f32);
            if !(ARROW..OUT).contains(&far) || light[index(x + HEART.0, y + HEART.1)] > BLACK { continue }
            let like = like(&light, &self.cells, x, y);
            if like >= LIKE { all.push(Sign { x: x as f32, y: y as f32, like }); }
        } }
        all.sort_by(|a, b| b.like.total_cmp(&a.like));
        let mut out: Vec<Sign> = vec![];
        for s in all { if out.iter().all(|o| (o.x - s.x).hypot(o.y - s.y) > 7.0) { out.push(s); } }
        out
    }
}
fn index(x: i32, y: i32) -> usize { let m = SIDE as i32 / 2; ((y + m) * SIDE as i32 + x + m) as usize }

fn like(light: &[f32], cells: &[Cell], x: i32, y: i32) -> f32 {
    let (mut n, mut a, mut aa, mut b, mut bb, mut ab, mut dark, mut inner) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for c in cells {
        let p = light[index(x + c.x, y + c.y)];
        (n, a, aa, b, bb, ab) = (n + 1.0, a + c.out, aa + c.out * c.out, b + p, bb + p * p, ab + c.out * p);
        dark += p * (1.0 - c.out);
        inner += 1.0 - c.out;
    }
    let (within, around) = (dark / inner, (b - dark) / (n - inner));
    if within > BLACK || around - within < APART { return 0.0 }
    let spread: f32 = (aa - a * a / n) * (bb - b * b / n);
    if spread <= 0.0 { 0.0 } else { (ab - a * b / n) / spread.sqrt() }
}

/// Whether the player's arrow is in the middle of what is read, so that the minimap lies where it was looked for.
pub fn centred(px: &[u8], arrow: impl Fn([i32; 3]) -> bool) -> bool {
    let half = SIDE as f32 / 2.0;
    let near: Vec<(f32, f32)> = px.chunks_exact(4).enumerate()
        .map(|(i, p)| ((i % SIDE) as f32 + 0.5 - half, (i / SIDE) as f32 + 0.5 - half, [p[0] as i32, p[1] as i32, p[2] as i32]))
        .filter(|(x, y, p)| x.hypot(*y) < 14.0 && arrow(*p)).map(|(x, y, _)| (x, y)).collect();
    let n = near.len() as f32;
    let (x, y) = near.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
    n >= 30.0 && x.hypot(y) < 6.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_has_to_be_in_the_middle() {
        let dot = |x: i32, y: i32| -> Vec<u8> {
            let half = SIDE as i32 / 2;
            (0..(SIDE * SIDE) as i32).flat_map(|i| if (i % SIDE as i32 - half - x).abs() < 4 && (i / SIDE as i32 - half - y).abs() < 4 { [230, 200, 120, 255] } else { [120, 120, 120, 255] }).collect()
        };
        let gold = |[r, _, b]: [i32; 3]| r - b > 45;
        assert!(centred(&dot(0, 0), gold) && centred(&dot(3, -2), gold));
        assert!(!centred(&dot(-12, -12), gold) && !centred(&dot(60, 0), gold));
    }
}
