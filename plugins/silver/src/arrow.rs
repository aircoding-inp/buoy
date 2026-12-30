//! Which way the player's arrow in the middle of the minimap points, and whether it is there at all.
use crate::rim;
use buoy::{Cut, capture::{Format, Frame}};

/// The arrow is compared with drawings of itself, this many degrees apart; the top between two gives the rest.
const STEP: f32 = 4.0;
/// The part of the picture around it, in pixels of one 1440 high, and in it the point that it turns around.
const PART: (f32, f32, u32) = (105.0, 106.0, 48);
const PIVOT: (f32, f32) = (23.74, 24.48);
/// Head and tail, pale with a dark rim; measured from the pivot while it points up.
const HEAD: [(f32, f32); 6] = [(1.75, -20.25), (16.3, 11.1), (10.5, 10.25), (1.75, -7.6), (-7.4, 10.25), (-13.25, 10.9)];
const TAIL: [(f32, f32); 6] = [(1.6, -2.4), (8.2, 10.25), (4.4, 14.1), (1.3, 21.0), (-1.5, 14.1), (-5.25, 10.25)];
const RIM: f32 = 2.0;
/// In halves of a cell.
const ASIDE: i32 = 3;

/// Its cells and how pale each is; what lies beside the arrow is not compared.
struct Drawing { cells: Vec<(u16, f32)>, plain: Plain }
pub struct Arrow(Vec<Drawing>);

impl Arrow {
    pub fn new() -> Arrow {
        Arrow((0..(360.0 / STEP) as u32).map(|n| {
            let (s, c) = (n as f32 * STEP).to_radians().sin_cos();
            let cells: Vec<(u16, f32)> = (0..PART.2 * PART.2).filter_map(|i| {
                let (x, y) = ((i % PART.2) as f32 + 0.5 - PIVOT.0, (i / PART.2) as f32 + 0.5 - PIVOT.1);
                let (x, y) = (x * c + y * s, y * c - x * s);
                let d = outside(&HEAD, x, y).min(outside(&TAIL, x, y));
                (d < RIM).then_some((i as u16, (0.5 - d).clamp(0.0, 1.0)))
            }).collect();
            Drawing { plain: Plain::new(cells.iter().map(|c| c.1)), cells }
        }).collect())
    }

    /// Degrees clockwise from up, and how much it looks like the arrow: 1 is the same.
    pub fn read(&self, minimap: &Frame) -> (f32, f32) {
        let k = minimap.size().0 as f32 / rim::SIDE as f32;
        let [x, y, side] = [PART.0, PART.1, PART.2 as f32].map(|v| (v * k).round() as u32);
        self.find(&minimap.read(Cut { x, y, w: side, h: side }, (PART.2, PART.2), Format::Gray8))
    }
    /// The game does not draw it on whole pixels, and its lines are thin: on phones, and on a PC whose picture is 1080 high, it lies up to a
    /// cell beside the point it turns around, and then looks like itself by 0.68 only instead of 0.92. So it is looked for beside that point too.
    fn find(&self, px: &[u8]) -> (f32, f32) {
        let n = self.0.len();
        let top = |px: &[f32], all: &mut dyn Iterator<Item = usize>| all.map(|i| (self.0[i % n].like(px), i % n)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let mut px: Vec<f32> = px.iter().map(|v| *v as f32).collect();
        let whole = px.clone();
        let (mut m, mut best) = top(&px, &mut (0..n));
        let mut at = (0, 0);
        // By halves of a cell, always to where it looks more like itself.
        for _ in 0..4 {
            let from = at;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let to: (i32, i32) = (from.0 + dx, from.1 + dy);
                if to.0.abs().max(to.1.abs()) > ASIDE { continue; }
                let moved = moved(&whole, to.0 as f32 / 2.0, to.1 as f32 / 2.0);
                let t = top(&moved, &mut (best + n - 1..best + n + 2));
                if t.0 > m { (m, best, at, px) = (t.0, t.1, to, moved); }
            }
            if at == from { break; }
        }
        let (l, r) = (self.0[(best + n - 1) % n].like(&px), self.0[(best + 1) % n].like(&px));
        let bend = l - 2.0 * m + r;
        let between = if bend < 0.0 { (l - r) / (2.0 * bend) } else { 0.0 };
        (((best as f32 + between) * STEP).rem_euclid(360.0), m)
    }
}

impl Drawing {
    fn like(&self, px: &[f32]) -> f32 { self.plain.like(self.cells.iter().map(|&(i, a)| (a, px[i as usize]))) }
}

/// What a drawing's cells come to, whatever they are compared with.
pub struct Plain { n: f64, sum: f64, spread: f64 }
/// Cells that differ less than this from their mean, squared, show nothing, and what is left of them is only rounding.
const FLAT: f64 = 4.0;

impl Plain {
    pub fn new(cells: impl Iterator<Item = f32>) -> Plain {
        let (n, sum, squares) = cells.fold((0.0, 0.0, 0.0), |(n, s, q), a| { let a = a as f64; (n + 1.0, s + a, q + a * a) });
        Plain { n, sum, spread: squares - sum * sum / n }
    }
    /// How much they look like the drawing, 1 is the same: of each cell what is drawn and what is seen.
    pub fn like(&self, cells: impl Iterator<Item = (f32, f32)>) -> f32 {
        let (mut b, mut bb, mut ab) = (0.0, 0.0, 0.0);
        for (a, v) in cells { let (a, v) = (a as f64, v as f64); b += v; bb += v * v; ab += a * v; }
        let seen = bb - b * b / self.n;
        if seen < FLAT * self.n { return 0.0; }
        ((ab - self.sum * b / self.n) / (self.spread * seen).sqrt()) as f32
    }
}

/// The part as it would be read so many cells to the right and farther down; at its edges, where no arrow is, the last cell again.
fn moved(px: &[f32], dx: f32, dy: f32) -> Vec<f32> {
    let n = PART.2 as usize;
    let along = |i: usize, d: f32| { let v = (i as f32 + d).clamp(0.0, (n - 1) as f32); let l = (v as usize).min(n - 2); (l, v - l as f32) };
    (0..n * n).map(|i| {
        let ((x, fx), (y, fy)) = (along(i % n, dx), along(i / n, dy));
        let row = |y: usize| px[y * n + x] * (1.0 - fx) + px[y * n + x + 1] * fx;
        row(y) * (1.0 - fy) + row(y + 1) * fy
    }).collect()
}

/// How far a point lies outside a shape; negative inside.
pub fn outside(shape: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for (i, &(ax, ay)) in shape.iter().enumerate() {
        let (bx, by) = shape[(i + 1) % shape.len()];
        let (ex, ey) = (bx - ax, by - ay);
        if (ay > y) != (by > y) && x < ex * (y - ay) / ey + ax { inside = !inside; }
        let t = (((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        d = d.min((x - ax - t * ex).hypot(y - ay - t * ey));
    }
    if inside { -d } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arrow on a mottled ground, so many cells beside the point that it turns around.
    fn drawn(turn: f32, aside: (f32, f32)) -> Vec<u8> {
        let (s, c) = turn.to_radians().sin_cos();
        (0..PART.2 * PART.2).map(|i| {
            let (x, y) = ((i % PART.2) as f32 + 0.5 - PIVOT.0 - aside.0, (i / PART.2) as f32 + 0.5 - PIVOT.1 - aside.1);
            let d = { let (x, y) = (x * c + y * s, y * c - x * s); outside(&HEAD, x, y).min(outside(&TAIL, x, y)) };
            let ground = 90.0 + 50.0 * (x * 0.31).sin() * (y * 0.23).cos();
            (if d < RIM { 40.0 + 200.0 * (0.5 - d).clamp(0.0, 1.0) } else { ground }) as u8
        }).collect()
    }
    #[test]
    fn beside_its_point() {
        let arrow = Arrow::new();
        for turn in (0..360).step_by(11).map(|t| t as f32 + 0.6) {
            for aside in [(0.0, 0.0), (-1.0, 0.25), (-0.5, -0.5), (0.75, 1.0), (-0.75, -0.75)] {
                let (t, sure) = arrow.find(&drawn(turn, aside));
                assert!(sure > 0.9 && crate::apart(t, turn) < 1.5, "{turn} at {aside:?}: {t}, {sure}");
            }
        }
    }
    #[test]
    fn no_arrow() {
        let ground: Vec<u8> = (0..PART.2 * PART.2).map(|i| (90.0 + 50.0 * ((i % PART.2) as f32 * 0.31).sin() * ((i / PART.2) as f32 * 0.23).cos()) as u8).collect();
        assert!(Arrow::new().find(&ground).1 < 0.6);
    }
    /// A black screen, a white one, and all between, also with one step in it: squares of large numbers must not be told apart by rounding.
    #[test]
    fn nothing_but_one_colour() {
        let arrow = Arrow::new();
        for pale in 0..=255u8 {
            for step in [PART.2, 24, 1] {
                let px: Vec<u8> = (0..PART.2 * PART.2).map(|i| pale.saturating_add((i % PART.2 >= step) as u8)).collect();
                assert_eq!(arrow.find(&px).1, 0.0, "{pale}, {step}");
            }
        }
    }
}
