//! Following him by colour, where the ground is all as bright: a shore of dark sand and the water beside it differ in nothing else. The host
//! compares brightness only, so this small search is done here, and only close to where he has just been: of 123000 places where a minimap
//! was not, 151 were as like it in colour as 0.85, and 42 of those as strong in it as the game draws its map.
use crate::{SIDE, map::Grid};
use buoy::{Cut, capture};

/// `of`: what is compared of a pixel, from -255 to 255; `gain`: how strong the minimap shows it, least and most, as a share of what the map has.
pub struct Tint { pub of: fn([i32; 3]) -> i32, pub gain: (f32, f32) }

/// Metres in a cell of the ground that is kept, and how many cells it is wide.
const PER: f64 = 1.66;
const CELLS: usize = 640;
/// How close to its edge he may come, in metres: half a minimap at its widest, and what he covers until the next look.
const EDGE: f64 = 200.0;
/// From when on it is the same place; how much colour there has to be at all; how much of the minimap has to lie on what is there.
const SAME: f32 = 0.8;
const COLOURED: f32 = 8.0;
const LAID: f32 = 0.9;
/// So far off, in metres, it has to be worse by so much in every direction: along a straight shore it is alike everywhere, and nobody knows where he is.
const OFF: f64 = 15.0;
const WORSE: f32 = 0.02;
/// From how far on it is another place, in metres.
const ELSE: f64 = 30.0;
const NONE: i16 = i16::MIN;

/// The colour of the ground around a place. `x`, `y`: its top left in metres.
pub struct Ground { pub chart: usize, x: f64, y: f64, cells: Vec<i16>, whole: bool }
/// The colour of the minimap: from its middle, in shares of its width, and what is there.
pub struct Shown { points: Vec<(f32, f32, f32)>, mean: f32, sum: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Like { pub x: f64, pub y: f64, pub metres: f64, pub score: f32, pub gain: f32, /// The best score further from there than `ELSE`, of all that was looked at.
    pub rival: f32 }

impl Ground {
    /// Of what is there of the map's files. It takes a while: a file of a thousand pixels a side has to be read whole.
    pub fn around(chart: usize, g: &Grid, (x, y): (f64, f64), of: fn([i32; 3]) -> i32, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Ground {
        let half = CELLS as f64 * PER / 2.0;
        let mut s = Ground { chart, x: x - half, y: y - half, cells: vec![NONE; CELLS * CELLS], whole: true };
        let from = g.pixel(s.x, s.y);
        let size = (CELLS as f64 * PER / g.per).ceil() as u32 + 1;
        // Further left or up than the map begins there is nothing.
        let first = |v: f64| v.max(0.0) as u32;
        for t in g.within((first(from.x), first(from.y)), (size, size)) {
            let Some((w, h, px)) = file(&t.name).and_then(|b| decode(&b)) else { s.whole = false; continue };
            let deep = px.len() / (w * h).max(1);
            // How many of its pixels a cell is wide, and the middle of the first cell.
            let step = PER / g.per * t.per;
            let begin = |of: f64, at: i32| (of - at as f64) * t.per;
            let (left, top) = (begin(from.x, t.at.0), begin(from.y, t.at.1));
            let part = |from: f64, i: usize, all: usize| { let a = from + i as f64 * step; let middle = a + step / 2.0; (0.0..all as f64).contains(&middle).then(|| (a.max(0.0) as usize, ((a + step).ceil() as usize).min(all))) };
            for j in 0..CELLS {
                let Some((y0, y1)) = part(top, j, h) else { continue };
                for i in 0..CELLS {
                    let Some((x0, x1)) = part(left, i, w) else { continue };
                    let (mut sum, mut n) = (0, 0);
                    for y in y0..y1 { for p in px[(y * w + x0) * deep..(y * w + x1) * deep].chunks_exact(deep) { if deep == 3 || p[3] > 127 { sum += of([p[0] as i32, p[1] as i32, p[2] as i32]); n += 1; } } }
                    if n > 0 { s.cells[j * CELLS + i] = (sum / n) as i16; }
                }
            }
        }
        s
    }
    /// Whether it still serves there. One that lacked a file is made again once he has gone a little.
    pub fn serves(&self, chart: usize, x: f64, y: f64) -> bool {
        let wide = CELLS as f64 * PER;
        let edge = if self.whole { EDGE } else { wide / 2.0 - EDGE / 4.0 };
        chart == self.chart && [x - self.x, y - self.y].iter().all(|v| (edge..wide - edge).contains(v))
    }
    fn at(&self, x: f64, y: f64) -> Option<f32> {
        let (i, j) = ((x - self.x) / PER, (y - self.y) / PER);
        if i < 0.0 || j < 0.0 || i >= CELLS as f64 || j >= CELLS as f64 { return None }
        Some(self.cells[j as usize * CELLS + i as usize]).filter(|c| *c != NONE).map(|c| c as f32)
    }
    /// How like it is there, and how strong. `wide`: metres across the minimap; `by`: one of so many of its points is enough.
    fn like(&self, m: &Shown, x: f64, y: f64, wide: f64, by: usize) -> (f32, f32) {
        let (mut n, mut a, mut aa, mut b, mut bb, mut ab) = (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (dx, dy, v) in m.points.iter().step_by(by) {
            let Some(g) = self.at(x + *dx as f64 * wide, y + *dy as f64 * wide) else { continue };
            let v = v - m.mean;
            (n, a, aa, b, bb, ab) = (n + 1.0, a + v, aa + v * v, b + g, bb + g * g, ab + v * g);
        }
        if n < (m.points.len() / by) as f32 * LAID { return (0.0, 0.0) }
        let (va, vb, both) = (aa - a * a / n, bb - b * b / n, ab - a * b / n);
        if va <= 0.0 || vb <= n { return (0.0, 0.0) }
        (both / (va * vb).sqrt(), (va / vb).sqrt())
    }
    /// Where he is, no further from there than that, if the colour tells it.
    pub fn find(&self, m: &Shown, near: (f64, f64), radius: f64, metres: &[f64], size: f64, gain: (f32, f32)) -> Option<Like> {
        if !m.tells() { return None }
        let spots = |(x, y): (f64, f64), step: f64, far: f64| { let n = (far / step).ceil() as i32; (-n..=n).flat_map(move |j| (-n..=n).map(move |i| (x + i as f64 * step, y + j as f64 * step))).filter(move |s| buoy::far(s.0 - near.0, s.1 - near.1) <= radius + PER) };
        // First every other cell, by some of the points; then all around the best, by all of them.
        let coarse: Vec<(f32, f64, f64, f64)> = metres.iter().flat_map(|by| spots(near, PER * 2.0, radius).map(move |(x, y)| (self.like(m, x, y, by * size, 3).0, x, y, *by))).collect();
        let first = coarse.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        let mut best = Like { x: first.1, y: first.2, metres: first.3, score: 0.0, gain: 0.0, rival: 0.0 };
        for (x, y) in spots((first.1, first.2), PER / 2.0, PER * 2.0) {
            let (score, gain) = self.like(m, x, y, first.3 * size, 1);
            if score > best.score { best = Like { x, y, score, gain, ..best }; }
        }
        if best.score < SAME || !(gain.0..=gain.1).contains(&best.gain) { return None }
        best.rival = coarse.iter().filter(|s| buoy::far(s.1 - best.x, s.2 - best.y) > ELSE).map(|s| s.0).fold(0.0, f32::max);
        let around = (0..8).map(|i| (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos()).map(|(s, c)| self.like(m, best.x + c * OFF, best.y + s * OFF, best.metres * size, 1).0).fold(0.0, f32::max);
        (around + WORSE <= best.score).then_some(best)
    }
}

impl Shown {
    /// Whether there is enough colour in it to be looked for.
    pub fn tells(&self) -> bool { self.sum >= COLOURED }
    /// `mask`: which of its cells show the ground, as the host is given it.
    pub fn of(minimap: &capture::Frame, tint: &Tint, mask: &[u8]) -> Shown {
        let (w, h) = minimap.size();
        let px = minimap.read(Cut { x: 0, y: 0, w, h }, (SIDE, SIDE), capture::Format::Rgba8);

        Shown::from(&px.chunks_exact(4).map(|p| (tint.of)([p[0] as i32, p[1] as i32, p[2] as i32])).collect::<Vec<_>>(), mask)
    }
    /// Four cells together: the map is not kept finer than that.
    pub fn from(px: &[i32], mask: &[u8]) -> Shown {
        let n = SIDE as usize;
        let points: Vec<(f32, f32, f32)> = (0..n / 2).flat_map(|j| (0..n / 2).map(move |i| (i * 2, j * 2))).filter_map(|(i, j)| {
            let four = [j * n + i, j * n + i + 1, (j + 1) * n + i, (j + 1) * n + i + 1];
            four.iter().all(|c| mask[*c] > 0).then(|| ((i + 1) as f32 / n as f32 - 0.5, (j + 1) as f32 / n as f32 - 0.5, four.iter().map(|c| px[*c]).sum::<i32>() as f32 / 4.0))
        }).collect();
        let count = points.len().max(1) as f32;
        let mean = points.iter().map(|p| p.2).sum::<f32>() / count;
        Shown { mean, sum: if points.len() < 200 { 0.0 } else { (points.iter().map(|p| (p.2 - mean).powi(2)).sum::<f32>() / count).sqrt() }, points }
    }
}

fn decode(b: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).ok()?;
    let (w, h) = d.dimensions();
    let mut px = vec![0; d.output_buffer_size().filter(|s| *s <= 1 << 24)?];
    d.read_image(&mut px).ok()?;
    Some((w as usize, h as usize, px))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Water and sand with a winding shore, and nothing else.
    fn ground(shore: fn(f64) -> f64) -> Ground {
        let cells = (0..CELLS * CELLS).map(|i| { let (x, y) = ((i % CELLS) as f64 * PER, (i / CELLS) as f64 * PER); if y > shore(x) { 40 } else { -20 } }).collect();
        Ground { chart: 0, x: 0.0, y: 0.0, cells, whole: true }
    }
    fn minimap(g: &Ground, (x, y): (f64, f64), gain: f32) -> Shown {
        let n = SIDE as usize;
        let at = |i: usize| (i as f64 + 0.5) / n as f64 - 0.5;
        let px: Vec<i32> = (0..n * n).map(|i| (g.at(x + at(i % n) * 150.0, y + at(i / n) * 150.0).unwrap() * gain) as i32 - 5).collect();
        let mask: Vec<u8> = (0..n * n).map(|i| if (0.15..0.49).contains(&at(i % n).hypot(at(i / n))) { 255 } else { 0 }).collect();
        Shown::from(&px, &mask)
    }
    fn find(g: &Ground, m: &Shown, near: (f64, f64)) -> Option<Like> { g.find(m, near, 30.0, &[150.0, 300.0], 1.0, (0.66, 0.9)) }

    #[test]
    fn a_shore_that_winds_tells_where_he_is() {
        let g = ground(|x| 530.0 + 30.0 * (x / 25.0).sin());
        let l = find(&g, &minimap(&g, (520.0, 540.0), 0.75), (505.0, 550.0)).unwrap();
        assert!(buoy::far(l.x - 520.0, l.y - 540.0) < 3.0 && l.metres == 150.0, "{l:?}");
        // As the map, but much stronger than the game draws it: something else.
        assert_eq!(find(&g, &minimap(&g, (520.0, 540.0), 1.5), (505.0, 550.0)), None);
    }
    #[test]
    fn a_straight_one_or_none_does_not() {
        let g = ground(|_| 530.0);
        assert_eq!(find(&g, &minimap(&g, (520.0, 540.0), 0.75), (505.0, 550.0)), None);
        assert_eq!(find(&g, &minimap(&g, (520.0, 800.0), 0.75), (505.0, 800.0)), None);
    }
}
