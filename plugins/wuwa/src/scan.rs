//! The game's own chest detector (声匣探测仪): where it was used the opened map has a circle of 350 m, and in it a sign for each chest that is
//! still there. So a sign says that a chest is left, and a bare spot inside a circle that it is collected, unless the detector does not
//! show it at all. Everything here in pixels of a picture 1080 high.
//!
//! Measured on 15 opened maps (2026-12-30): the signs of chests are like the drawn one by 0.59 to 0.85, anything else on them by at most 0.51; they
//! lie on their places within 6 pixels, and the circle's radius is what the map's scale says, within 3. Where a sign is drawn the
//! brightness varies by 56 or more, on bare ground by 25 or less.

pub const REACH: f64 = 350.0;
const W: usize = 45;
const H: usize = 33;
/// How far a sign may lie from its place.
const OFF: i32 = 9;
const SIGN: f32 = 0.6;
const BARE: f32 = 25.0;
/// What is drawn in the middle of a circle, and at its edge, may cover a sign.
const MIDDLE: f32 = 45.0;
const EDGE: f32 = 12.0;

/// A chest at this spot of the picture. `sure`: the detector would show it.
pub struct Chest { pub x: f32, pub y: f32, pub sure: bool }
#[derive(Default, Debug, PartialEq)]
pub struct Read { pub left: Vec<usize>, pub taken: Vec<usize>, pub circles: Vec<(f32, f32)> }

/// `px`: the least of the three colours of each pixel; the signs are white, and so bright in all of them. `radius`: of a circle.
pub fn read(px: &[u8], (w, h): (usize, usize), radius: f32, chests: &[Chest]) -> Read {
    let mut out = Read::default();
    if px.len() != w * h || w < 200 || h < 200 { return out }
    let shape = shape();
    let sum = Sums::of(px, w, h);
    // Nothing is said of what lies at the edge of the picture.
    let inside = |c: &Chest| c.x >= 40.0 && c.y >= 40.0 && c.x < w as f32 - 40.0 && c.y < h as f32 - 40.0;
    let best: Vec<Option<(f32, i32, i32)>> = chests.iter().map(|c| inside(c).then(|| like(px, w, &sum, &shape, c.x.round() as i32 - 22, c.y.round() as i32 - 16))).collect();
    // One sign belongs to the chest nearest to it, and to none if another is about as near: they lie upon each other.
    let away = |c: &Chest, s: (f32, i32, i32)| ((s.1 + 22) as f32 - c.x).hypot((s.2 + 16) as f32 - c.y);
    let signs: Vec<(f32, i32, i32)> = best.iter().flatten().filter(|b| b.0 >= SIGN).copied().collect();
    for (i, c) in chests.iter().enumerate() {
        let Some(s) = best[i].filter(|b| b.0 >= SIGN) else { continue };
        let own = away(c, s);
        if chests.iter().enumerate().all(|(j, o)| j == i || away(o, s) > own + 8.0) { out.left.push(i); }
    }
    let asked: Vec<usize> = (0..chests.len()).filter(|&i| chests[i].sure && best[i].is_some_and(|b| b.0 < SIGN) && sum.varies((chests[i].x.round() as i32 - 22).max(0) as usize, (chests[i].y.round() as i32 - 16).max(0) as usize) <= BARE
        && signs.iter().all(|s| away(&chests[i], *s) > 30.0)).collect();
    if asked.is_empty() { return out }
    out.circles = circles(px, w, h, radius);
    out.taken = asked.into_iter().filter(|&i| {
        let c = &chests[i];
        let from = |o: &(f32, f32)| (o.0 - c.x).hypot(o.1 - c.y);
        out.circles.iter().any(|o| from(o) <= radius - EDGE) && out.circles.iter().all(|o| from(o) >= MIDDLE)
    }).collect();
    out
}

/// Sums of all pixels above and left of one, and of their squares.
struct Sums { w: usize, one: Vec<u32>, two: Vec<u64> }
impl Sums {
    fn of(px: &[u8], w: usize, h: usize) -> Sums {
        let (mut one, mut two) = (vec![0u32; (w + 1) * (h + 1)], vec![0u64; (w + 1) * (h + 1)]);
        for y in 0..h {
            let (mut a, mut b) = (0u32, 0u64);
            for x in 0..w {
                let p = px[y * w + x] as u32;
                a += p;
                b += (p * p) as u64;
                one[(y + 1) * (w + 1) + x + 1] = one[y * (w + 1) + x + 1] + a;
                two[(y + 1) * (w + 1) + x + 1] = two[y * (w + 1) + x + 1] + b;
            }
        }
        Sums { w: w + 1, one, two }
    }
    /// The variation in the box of a sign, times its size.
    fn spread(&self, x: usize, y: usize) -> f32 {
        let (a, b, c, d) = (y * self.w + x, y * self.w + x + W, (y + H) * self.w + x, (y + H) * self.w + x + W);
        let one = (self.one[d] + self.one[a] - self.one[b] - self.one[c]) as f64;
        let two = (self.two[d] + self.two[a] - self.two[b] - self.two[c]) as f64;
        (two - one * one / (W * H) as f64).max(1.0) as f32
    }
    fn varies(&self, x: usize, y: usize) -> f32 { (self.spread(x, y) / (W * H) as f32).sqrt() }
}

/// The sign of a chest: a lid, a box open at the top, and a lozenge between them. Each cell less the mean, all together of length 1.
fn shape() -> Vec<f32> {
    const FINE: usize = 8;
    let boxes: [[f32; 4]; 7] = [[1.0, 1.0, 44.0, 3.8], [1.0, 1.0, 3.8, 10.5], [41.2, 1.0, 44.0, 10.5], [14.5, 3.0, 30.0, 7.0], [2.5, 13.5, 5.0, 30.0], [40.0, 13.5, 42.5, 30.0], [4.0, 28.8, 41.0, 31.5]];
    let on = |x: f32, y: f32| boxes.iter().any(|b| x >= b[0] && y >= b[1] && x < b[2] && y < b[3]) || (x - 22.5).abs() + (y - 16.7).abs() <= 4.2;
    let part = |i: usize| (i as f32 + 0.5) / FINE as f32;
    let cells: Vec<f32> = (0..W * H).map(|i| (0..FINE * FINE).filter(|f| on((i % W) as f32 + part(f % FINE), (i / W) as f32 + part(f / FINE))).count() as f32 / (FINE * FINE) as f32).collect();
    let mean = cells.iter().sum::<f32>() / cells.len() as f32;
    let long = cells.iter().map(|c| (c - mean) * (c - mean)).sum::<f32>().sqrt();
    cells.into_iter().map(|c| (c - mean) / long).collect()
}

/// Where around this corner the picture is most like the sign: every second pixel, then those beside the best.
fn like(px: &[u8], w: usize, sum: &Sums, shape: &[f32], x0: i32, y0: i32) -> (f32, i32, i32) {
    let h = px.len() / w;
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x as usize + W > w || y as usize + H > h { return 0.0 }
        let (x, y) = (x as usize, y as usize);
        let s: f32 = (0..H).map(|j| px[(y + j) * w + x..][..W].iter().zip(&shape[j * W..]).map(|(p, t)| *p as f32 * t).sum::<f32>()).sum();
        s / sum.spread(x, y).sqrt()
    };
    let mut best = (f32::MIN, 0, 0);
    for y in (-OFF..=OFF).step_by(2) { for x in (-OFF..=OFF).step_by(2) { let s = at(x0 + x, y0 + y); if s > best.0 { best = (s, x0 + x, y0 + y); } } }
    let from = best;
    for y in -1..=1 { for x in -1..=1 { let s = at(from.1 + x, from.2 + y); if s > best.0 { best = (s, from.1 + x, from.2 + y); } } }
    best
}

/// The middles of the circles of this radius: thin bright lines are looked for, and from where a whole ring of them is seen.
fn circles(px: &[u8], w: usize, h: usize, radius: f32) -> Vec<(f32, f32)> {
    const STEP: usize = 4;
    const LOOKS: usize = 180;
    /// So much of what can be seen of a circle has to be there, and so many looks of it on the picture.
    const LEAST: f32 = 0.8;
    const SEEN: u16 = 80;
    let soft = |x: usize, y: usize| (px[y * w + x] as i32 + px[y * w + x - 1] as i32 + px[(y - 1) * w + x] as i32 + px[(y - 1) * w + x - 1] as i32) / 4;
    let (qw, qh) = (w / STEP, h / STEP);
    let mut line = vec![false; qw * qh];
    for y in 7..h - 6 { for x in 7..w - 6 {
        let (qx, qy) = (x / STEP, y / STEP);
        if qx >= qw || qy >= qh || line[qy * qw + qx] { continue }
        let p = soft(x, y);
        if p <= 120 { continue }
        line[qy * qw + qx] = [(5, 0), (0, 5), (4, 4), (4, -4i32)].iter().any(|(dx, dy)| p - soft(x + dx, (y as i32 + dy) as usize).max(soft(x - dx, (y as i32 - dy) as usize)) > 14);
    } }
    let mut found: Vec<(f32, f32, f32)> = vec![];
    for r in [radius - 3.0, radius, radius + 3.0] {
        let r = r / STEP as f32;
        let ring: Vec<(i32, i32)> = (0..LOOKS).map(|a| { let (s, c) = (a as f32 * std::f32::consts::TAU / LOOKS as f32).sin_cos(); ((r * c).round() as i32, (r * s).round() as i32) }).collect();
        // The middle may lie outside of the picture, but not by more than half of the radius.
        let m = (r / 2.0) as i32;
        let (cw, ch) = (qw as i32 + 2 * m, qh as i32 + 2 * m);
        let mut hits = vec![0u16; (cw * ch) as usize];
        let mut seen = vec![0u16; (cw * ch) as usize];
        for &(dx, dy) in &ring {
            let (x0, x1) = ((m - dx).max(0), (qw as i32 + m - dx).min(cw));
            for cy in (m - dy).max(0)..(qh as i32 + m - dy).min(ch) {
                let row = ((cy + dy - m) * qw as i32) as usize;
                if x0 >= x1 { continue }
                let from = &line[row + (x0 + dx - m) as usize..][..(x1 - x0) as usize];
                let to = (cy * cw + x0) as usize..(cy * cw + x1) as usize;
                for ((l, h), s) in from.iter().zip(&mut hits[to.clone()]).zip(&mut seen[to]) { *h += *l as u16; *s += 1; }
            }
        }
        found.extend((0..hits.len()).filter(|&i| seen[i] >= SEEN && hits[i] as f32 >= LEAST * seen[i] as f32).map(|i| (hits[i] as f32 / seen[i] as f32, ((i as i32 % cw - m) as f32 + 0.5) * STEP as f32, ((i as i32 / cw - m) as f32 + 0.5) * STEP as f32)));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(f32, f32)> = vec![];
    for (_, x, y) in found { if out.iter().all(|o| (o.0 - x).hypot(o.1 - y) > 30.0) { out.push((x, y)); } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: f32 = 210.0;

    fn map(circle: bool, signs: &[(i32, i32)]) -> Vec<u8> {
        let (w, h) = (700usize, 600usize);
        let mut px: Vec<u8> = (0..w * h).map(|i| 60 + ((i % w / 50 + i / w / 50) % 2) as u8 * 8).collect();
        if circle { for i in 0..w * h { if (((i % w) as f32 - 340.0).hypot((i / w) as f32 - 300.0) - R).abs() < 1.5 { px[i] = 220; } } }
        let least = shape().into_iter().fold(f32::MAX, f32::min);
        for &(x, y) in signs { for (i, t) in shape().iter().enumerate() { if *t > least + 1e-4 { px[(y as usize - 16 + i / W) * w + x as usize - 22 + i % W] = 235; } } }
        px
    }
    fn chest(x: f32, y: f32) -> Chest { Chest { x, y, sure: true } }

    #[test]
    fn a_bare_spot_in_a_circle_is_a_chest_he_has() {
        let chests = [chest(250.0, 300.0), chest(420.0, 220.0), chest(420.0, 380.0), chest(60.0, 60.0), Chest { x: 300.0, y: 400.0, sure: false }];
        let r = read(&map(true, &[(252, 303)]), (700, 600), R, &chests);
        assert_eq!((&r.left[..], &r.taken[..], r.circles.len()), (&[0][..], &[1, 2][..], 1), "{r:?}");
        let r = read(&map(false, &[(252, 303)]), (700, 600), R, &chests);
        assert_eq!((&r.left[..], &r.taken[..]), (&[0][..], &[][..]), "without a circle a bare spot says nothing");
    }
    #[test]
    fn one_sign_of_two_chests_says_of_neither_which() {
        let r = read(&map(true, &[(250, 300)]), (700, 600), R, &[chest(248.0, 300.0), chest(253.0, 301.0)]);
        assert_eq!((r.left.len(), r.taken.len()), (0, 0));
    }
}
