//! The game's signs of 谕石 and 21的赠礼, as they look in a picture 1080 high, on the minimap and on the opened map: a white eye, and a die
//! drawn in white lines. Both are drawn here anew and compared by how bright they are.

pub const SIDE: usize = 25;
pub const HALF: i32 = SIDE as i32 / 2;

/// Each cell less the mean, all together of length 1.
pub struct Sign(Vec<f32>);
pub struct Found { pub score: f32, /// From where it was looked for.
    pub off: (i32, i32), /// By how much the brightness varies there.
    pub varies: f32 }

impl Sign {
    fn drawn(on: impl Fn(f32, f32) -> bool) -> Sign {
        const FINE: usize = 8;
        let part = |i: usize, f: usize| i as f32 + (f as f32 + 0.5) / FINE as f32 - SIDE as f32 / 2.0;
        let cells: Vec<f32> = (0..SIDE * SIDE).map(|i| (0..FINE * FINE).filter(|f| on(part(i % SIDE, f % FINE), part(i / SIDE, f / FINE))).count() as f32 / (FINE * FINE) as f32).collect();
        let mean = cells.iter().sum::<f32>() / cells.len() as f32;
        let long = cells.iter().map(|c| (c - mean) * (c - mean)).sum::<f32>().sqrt();
        Sign(cells.into_iter().map(|c| (c - mean) / long).collect())
    }
    /// A white lozenge with bulging sides and a black round in it.
    pub fn eye() -> Sign { Sign::drawn(|x, y| (x.abs() / 9.5).powf(1.4) + (y.abs() / 8.5).powf(1.4) <= 1.0 && x.hypot(y - 0.5) >= 3.2) }
    /// A die seen on one of its corners: its outline, and the three edges that meet there.
    pub fn die() -> Sign {
        let corner: Vec<(f32, f32)> = (0..6).map(|i| { let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos(); (s * 9.5, -c * 9.5 * 0.95) }).collect();
        let edges: Vec<_> = (0..6).map(|i| (corner[i], corner[(i + 1) % 6])).chain([1, 3, 5].map(|i| ((0.0, -0.5), corner[i]))).collect();
        Sign::drawn(|x, y| edges.iter().any(|&((ax, ay), (bx, by))| {
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(y - ay - t * dy) < 1.5
        }))
    }
    /// Where within `may` pixels of `at` the picture is most like it. `px`: red, green, blue and one more of each pixel, `w` in a row.
    pub fn find(&self, px: &[u8], (w, h): (usize, usize), at: (i32, i32), may: i32) -> Option<Found> {
        let (x0, y0, n) = (at.0 - may - HALF, at.1 - may - HALF, (2 * (may + HALF) + 1) as usize);
        if x0 < 0 || y0 < 0 || x0 as usize + n > w || y0 as usize + n > h { return None }
        // White is bright in all three colours.
        let part: Vec<f32> = (0..n * n).map(|i| { let c = rgb(px, (y0 as usize + i / n) * w + x0 as usize + i % n); c[0].min(c[1]).min(c[2]) as f32 }).collect();
        let mut best = Found { score: -1.0, off: (0, 0), varies: 0.0 };
        for dy in 0..=2 * may as usize { for dx in 0..=2 * may as usize {
            let (mut one, mut two, mut like) = (0f32, 0f32, 0f32);
            for (row, t) in self.0.chunks_exact(SIDE).enumerate() { for (p, t) in part[(dy + row) * n + dx..][..SIDE].iter().zip(t) { one += p; two += p * p; like += p * t; } }
            let all = (SIDE * SIDE) as f32;
            let spread = (two - one * one / all).max(1.0);
            let score = like / spread.sqrt();
            if score > best.score { best = Found { score, off: (dx as i32 - may, dy as i32 - may), varies: (spread / all).sqrt() }; }
        } }
        Some(best)
    }
    /// It drawn white on black into a picture, for the tests.
    #[cfg(test)]
    pub fn paint(&self, px: &mut [u8], w: usize, (x, y): (i32, i32)) {
        let least = self.0.iter().copied().fold(f32::MAX, f32::min);
        for (i, t) in self.0.iter().enumerate() {
            let at = ((y - HALF) as usize + i / SIDE) * w + (x - HALF) as usize + i % SIDE;
            px[at * 4..at * 4 + 3].fill(if *t > least + 1e-4 { 235 } else { 20 });
        }
    }
}
pub fn rgb(px: &[u8], i: usize) -> [i32; 3] { [px[i * 4] as i32, px[i * 4 + 1] as i32, px[i * 4 + 2] as i32] }
