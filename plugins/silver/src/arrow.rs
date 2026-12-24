//! Which way the player's arrow in the middle of the minimap points, and whether it is there at all.
use crate::MINIMAP_PX;
use buoy::{Cut, capture::{Format, Frame}};

/// The arrow is compared with drawings of itself, this many degrees apart; the top between two gives the rest.
const STEP: f32 = 4.0;
/// The part of the minimap around it, in pixels of a picture 1440 high, and in it the point that it turns around.
const PART: (f32, f32, u32) = (81.0, 82.0, 48);
const PIVOT: (f32, f32) = (23.74, 24.48);
/// Head and tail, pale with a dark rim; measured from the pivot while it points north.
const HEAD: [(f32, f32); 6] = [(1.75, -20.25), (16.3, 11.1), (10.5, 10.25), (1.75, -7.6), (-7.4, 10.25), (-13.25, 10.9)];
const TAIL: [(f32, f32); 6] = [(1.6, -2.4), (8.2, 10.25), (4.4, 14.1), (1.3, 21.0), (-1.5, 14.1), (-5.25, 10.25)];
const RIM: f32 = 2.0;

/// Its cells and how pale each is; what lies beside the arrow is not compared.
struct Drawing { cells: Vec<(u16, f32)>, sum: f32, spread: f32 }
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
            let sum = cells.iter().map(|c| c.1).sum::<f32>();
            let spread = cells.iter().map(|c| c.1 * c.1).sum::<f32>() - sum * sum / cells.len() as f32;
            Drawing { cells, sum, spread }
        }).collect())
    }

    /// Degrees clockwise from north, and how much it looks like the arrow: 1 is the same.
    pub fn read(&self, minimap: &Frame) -> (f32, f32) {
        let k = minimap.size().0 as f32 / MINIMAP_PX;
        let [x, y, side] = [PART.0, PART.1, PART.2 as f32].map(|v| (v * k).round() as u32);
        let px = minimap.read(Cut { x, y, w: side, h: side }, (PART.2, PART.2), Format::Gray8);
        let score: Vec<f32> = self.0.iter().map(|d| {
            let (mut b, mut bb, mut ab) = (0.0, 0.0, 0.0);
            for &(i, a) in &d.cells { let v = px[i as usize] as f32; b += v; bb += v * v; ab += a * v; }
            let n = d.cells.len() as f32;
            (ab - d.sum * b / n) / (d.spread * (bb - b * b / n) + 1.0).sqrt()
        }).collect();
        let n = score.len();
        let best = (0..n).fold(0, |b, i| if score[i] > score[b] { i } else { b });
        let (l, m, r) = (score[(best + n - 1) % n], score[best], score[(best + 1) % n]);
        let bend = l - 2.0 * m + r;
        let between = if bend < 0.0 { (l - r) / (2.0 * bend) } else { 0.0 };
        (((best as f32 + between) * STEP).rem_euclid(360.0), m)
    }
}

/// How far a point lies outside a shape; negative inside.
fn outside(shape: &[(f32, f32)], x: f32, y: f32) -> f32 {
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
