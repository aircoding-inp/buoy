//! Where is this small picture on that large one?
//!
//! Both are compared by brightness and, above all, by the direction and strength of their edges. Edges tell places
//! apart that are equally bright, and a picture that is darker or paler than the sheet has the same ones.
//! The search starts where the picture is only some 16 cells wide and follows the best spots to finer levels.
#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A large picture, kept in half its resolution or less: places come out finer than a pixel all the same.
#[derive(Debug)]
pub struct Sheet { levels: Vec<Gray>, holes: bool }

/// Square and grey; mask 0 leaves a pixel out.
#[derive(Debug, Clone, Default)]
pub struct Patch { pub side: u32, pub gray: Vec<u8>, pub mask: Vec<u8> }

/// `x`, `y`: the sheet's point under the middle of the picture. `scale`: sheet pixels per picture pixel.
/// `turn`: degrees clockwise, the direction on the sheet that points up in the picture. `score`: 1 is identical.
/// `runner_up`: the best score at another spot of that sheet, an eighth of the picture or more away; 0 if there is none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place { pub sheet: u32, pub x: f64, pub y: f64, pub scale: f64, pub turn: f32, pub score: f32, pub runner_up: f32 }

/// Exactly these turns and scales; only within `radius` sheet pixels of `near`, on their sheets, or everywhere if it is empty.
#[derive(Debug, Clone, Default)]
pub struct Search { pub turns: Vec<f32>, pub scales: Vec<f32>, pub near: Vec<Place>, pub radius: f32 }

/// How much the edges count, against brightness.
const EDGES: f64 = 0.8;
/// The picture's width in cells where the search begins. With 10 one real minimap in a hundred was lost, with 20 none of 700.
const FIRST: f64 = 16.0;
/// The share of the picture that must lie on the sheet. A sewer fills only a sixth of a round minimap.
const SHARE: f64 = 0.14;
/// The most cells across; more would only take time. Also keeps the sums far from overflowing.
const MOST: f64 = 256.0;
/// Below this nothing is like the picture.
const NOTHING: f32 = 0.1;

pub fn locate(on: &[&Sheet], what: &Patch, how: &Search, threads: usize) -> Vec<Place> {
    let side = what.side as usize;
    if side == 0 || Some(what.gray.len()) != side.checked_mul(side) || what.mask.len() != what.gray.len() { return vec![]; }
    let pic = Picture::new(side, side, what.gray.iter().zip(&what.mask).map(|(&g, &m)| if m == 0 { 0 } else { g.max(1) }).collect());
    let turns = || how.turns.iter().copied().filter(|t| t.is_finite());
    let tries: Vec<Try> = how.scales.iter().filter(|s| s.is_finite() && **s > 0.0).flat_map(|&s| turns().map(move |turn| Try { scale: s as f64, turn })).collect();
    let circles = |sheet: usize| -> Vec<Circle> {
        how.near.iter().filter(|n| n.sheet as usize == sheet && n.x.is_finite() && n.y.is_finite()).map(|n| Circle { x: n.x, y: n.y, r: how.radius.max(0.0) as f64 }).collect()
    };
    let sheets = on.iter().enumerate().filter_map(|(i, s)| {
        let near = if how.near.is_empty() { None } else { Some(circles(i)) };
        Hunt { on: s, pic: &pic, near, free: false, threads }.best(&tries, i as u32)
    });
    best_first(sheets.collect())
}

/// For a map that fills the frame (width, height, grey pixels), at any scale, not turned. Signs and names drawn over it do little harm;
/// leave out broad panels. `near`, the last answer, is tried first and makes it faster; the map may since have been moved by
/// half a frame and zoomed by a third.
pub fn align(on: &[&Sheet], view: (usize, usize, &[u8]), near: &[Place], threads: usize) -> Vec<Place> {
    let (w, h, gray) = view;
    if w == 0 || h == 0 || Some(gray.len()) != w.checked_mul(h) { return vec![]; }
    let pic = Picture::new(w, h, gray.iter().map(|&g| g.max(1)).collect());
    let known = around(on, &pic, near, threads);
    if !known.is_empty() { return known; }
    let sheets = on.iter().enumerate().filter_map(|(i, s)| {
        // From the whole sheet in the frame, with something around it, to a sheet pixel four frame pixels wide.
        let (sw, sh) = s.size();
        let most = 1.5 * (sw / w as f64).max(sh / h as f64);
        let least = (most / 16.0).min(0.25);
        let n = ((most / least).ln() / STEP.ln()).ceil() as i32;
        let tries: Vec<Try> = (0..=n).map(|i| Try { scale: least * STEP.powi(i), turn: 0.0 }).collect();
        Hunt { on: s, pic: &pic, near: None, free: true, threads }.best(&tries, i as u32)
    });
    best_first(sheets.collect())
}
/// Where the map was, or not far from there.
fn around(on: &[&Sheet], pic: &Picture, near: &[Place], threads: usize) -> Vec<Place> {
    let mut known: Vec<Place> = vec![];
    for n in near.iter().filter(|n| n.x.is_finite() && n.y.is_finite() && n.scale.is_finite() && n.scale > 0.0) {
        let Some(s) = on.get(n.sheet as usize) else { continue };
        if known.iter().any(|k| k.sheet == n.sheet) { continue; }
        let tries: Vec<Try> = (-6..=6).map(|i| Try { scale: n.scale * STEP.powi(i), turn: 0.0 }).collect();
        let circle = Circle { x: n.x, y: n.y, r: pic.w.max(pic.h) * n.scale * 0.6 };
        known.extend(Hunt { on: s, pic, near: Some(vec![circle]), free: true, threads }.best(&tries, n.sheet).filter(|p| p.score >= n.score * 0.8));
    }
    best_first(known)
}
/// The least width of a large map in cells where the search over all sheets begins: there is much to see on it, more than on a minimap.
const WIDE: f64 = 9.0;
/// So bright the picture of an opened map counts at most: signs and names on it are white, and where the map itself is dark they would
/// outweigh all of it. No limit where the game draws the map brighter than the sheets are, which so much of the picture above it tells.
fn lightest(on: &[&Sheet], gray: &[u8]) -> u8 {
    const RARE: usize = 200;
    const MANY: usize = 4;
    let mut all = [0usize; 256];
    for s in on { for &v in &s.levels[s.levels.len().saturating_sub(5)].px { all[v as usize] += (v > 0) as usize; } }
    let (n, mut above) = (all.iter().sum::<usize>(), 0);
    let top = (1..256).rev().find(|&v| { above += all[v]; above * RARE > n }).unwrap_or(255);
    let most = (top + top / 4 + 8).min(255) as u8;
    if gray.iter().filter(|g| **g > most).count() * MANY > gray.len() { 255 } else { most }
}
/// A picture has to have so many cells with edges, of this many across, or it is no map. A score is the same however little there is to be
/// alike: the rim of one dark box on an empty screen came to 0.95 on a shore, 0.2 ahead of all else. It had 14 of them; of 240 pictures of
/// opened maps, of eight games, none had less than 110.
const TELLING: f64 = 60.0;
const SEEN: f64 = 72.0;
/// How many spots of all sheets together are followed to each finer level.
const FOLLOWED: [usize; 4] = [160, 48, 16, 6];
/// How many steps of the scale a spot may go on for at each of them.
const WALKS: usize = 3;

/// As `align`, for a map that may be any of many: all sheets are searched together, between these scales, and only what looks best on
/// any of them is looked at closely. So a sheet may be left out of the answer. Half of the picture must lie on what is there.
/// Empty for a screen with hardly anything on it.
pub fn survey(on: &[&Sheet], view: (usize, usize, &[u8]), near: &[Place], scales: (f64, f64), threads: usize) -> Vec<Place> {
    let (w, h, gray) = view;
    let (least, most) = scales;
    if w == 0 || h == 0 || Some(gray.len()) != w.checked_mul(h) || !(least > 0.0 && most >= least && most / least < 1000.0) { return vec![]; }
    let most_light = lightest(on, gray);
    let pic = Picture::new(w, h, gray.iter().map(|&g| g.clamp(1, most_light)).collect());
    if pic.telling() < TELLING { return vec![]; }
    let known = around(on, &pic, near, threads);
    if !known.is_empty() { return known; }
    let pic = Picture { share: 0.5, ..pic };
    let step = STEP * STEP.sqrt();
    let tries: Vec<Try> = (0..=((most / least).ln() / step.ln()).ceil() as i32).map(|i| Try { scale: least * step.powi(i), turn: 0.0 }).collect();
    let apart = |t: Try| w.min(h) as f64 * t.scale / 8.0;
    let hunts: Vec<Hunt> = on.iter().map(|s| Hunt { on: s, pic: &pic, near: None, free: true, threads }).collect();
    let level = |sheet: usize, wide: f64| { let l = &on[sheet].levels; move |t: Try| (0..l.len()).rev().find(|&i| (w as f64 * h as f64).sqrt() * t.scale / l[i].cell >= wide).unwrap_or(0) };
    let best = |mut all: Vec<(usize, Hit)>, spots: usize| { all.sort_by(|a, b| b.1.score.total_cmp(&a.1.score).then(a.0.cmp(&b.0)).then(a.1.id.cmp(&b.1.id))); all.truncate(spots); all };
    // A large sheet is shared among the threads, small ones are handed out to them.
    let size = |n: usize| on[n].levels[0].w * on[n].levels[0].h;
    let large = (0..on.len()).map(size).sum::<usize>() / threads.max(1);
    let coarse = |n: usize, threads: usize| {
        let (hunt, first) = (Hunt { on: on[n], pic: &pic, near: None, free: true, threads }, level(n, WIDE));
        let own = (0..on[n].levels.len()).flat_map(|l| {
            let here: Vec<(usize, Try)> = tries.iter().copied().enumerate().filter(|(_, t)| first(*t) == l).collect();
            if here.is_empty() { vec![] } else { hunt.sweep(&here, &on[n].levels[l]) }
        }).collect();
        thin(own, apart, FOLLOWED[0] / 2, 2).into_iter().map(|h| (n, h)).collect::<Vec<_>>()
    };
    let (big, small): (Vec<usize>, Vec<usize>) = (0..on.len()).partition(|n| size(*n) > large);
    let hits: Vec<(usize, Hit)> = big.iter().map(|n| coarse(*n, threads)).chain(spread(threads, small.len(), |i| coarse(small[i], 1))).flatten().collect();
    let mut hits = best(hits, FOLLOWED[0]);
    // The coarse look may be off by more than one step, so each finer one goes on in the direction in which it gets better.
    let mut by = step;
    let within = |t: Try| (least / STEP..=most * STEP).contains(&t.scale);
    for (round, spots) in FOLLOWED.iter().enumerate().skip(1) {
        let finer = spread(threads, hits.len(), |i| {
            let (n, h) = hits[i];
            let at = level(n, WIDE)(tries[h.id]);
            if at < round { return within(h.t).then_some((n, h)); }
            let look = |h: Hit| hunts[n].closer(h, &on[n].levels[at - round], if round == 1 { 2 } else { 1 }, by);
            let mut b = look(h)?;
            for _ in 0..WALKS {
                if b.t == h.t { break; }
                match look(b) { Some(c) if c.score > b.score && c.t != b.t => b = c, _ => break }
            }
            within(b.t).then_some((n, b))
        });
        let mut next: Vec<(usize, Hit)> = vec![];
        for n in 0..on.len() { next.extend(thin(finer.iter().flatten().filter(|f| f.0 == n).map(|f| f.1).collect(), apart, *spots, 1).into_iter().map(|h| (n, h))); }
        hits = best(next, *spots);
        by = by.sqrt();
    }
    let done = spread(threads, hits.len(), |i| {
        let (n, h) = hits[i];
        Some((n, hunts[n].settle(h, &on[n].levels[level(n, WIDE)(tries[h.id]).saturating_sub(FOLLOWED.len() - 1)], by)?))
    });
    best_first((0..on.len()).filter_map(|n| {
        let own = thin(done.iter().flatten().filter(|d| d.0 == n).map(|d| d.1).collect(), apart, 2, 1);
        let b = own.first().filter(|b| b.score >= NOTHING)?;
        Some(Place { sheet: n as u32, x: b.x, y: b.y, scale: b.t.scale, turn: 0.0, score: b.score, runner_up: own.get(1).map_or(0.0, |h| h.score.max(0.0)) })
    }).collect())
}
/// From one scale to the next when the scale is not known: the picture's edge then moves by half a cell at the first level.
const STEP: f64 = 1.05;

fn best_first(mut all: Vec<Place>) -> Vec<Place> {
    all.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.sheet.cmp(&b.sheet)));
    all
}

/// Up to so many pixels a sheet stays as it is; of a larger one at most KEPT are kept, and a third more for its coarser levels.
/// On a city of 6144 x 4096 half the resolution moved a place by 0.04 pixels, at most 0.16; a quarter by 0.08, at most 0.7.
const SMALL: usize = 1 << 20;
const KEPT: usize = 8 << 20;

impl Sheet {
    #[cfg(test)]
    pub fn finest(&self) -> &[u8] { &self.levels[0].px }
    /// Grey pixels and, if parts are transparent, a mask as large: below 128 is not there. None if the sizes do not fit.
    pub fn new(w: usize, h: usize, gray: Vec<u8>, mask: Option<&[u8]>) -> Option<Sheet> {
        let mut halvings = (w.saturating_mul(h) > SMALL) as u32;
        while (w >> halvings).saturating_mul(h >> halvings) > KEPT { halvings += 1; }
        Sheet::halved(w, h, gray, mask, halvings)
    }
    pub fn halved(w: usize, h: usize, mut gray: Vec<u8>, mask: Option<&[u8]>, halvings: u32) -> Option<Sheet> {
        let n = w.checked_mul(h).filter(|&n| n > 0)?;
        if gray.len() != n || mask.is_some_and(|m| m.len() != n) { return None; }
        gray.iter_mut().for_each(|g| *g = (*g).max(1));
        if let Some(m) = mask { for (g, &a) in gray.iter_mut().zip(m) { if a < 128 { *g = 0; } } }
        let holes = gray.contains(&0);
        let mut g = Gray { w, h, cell: 1.0, px: gray };
        for _ in 0..halvings { g = g.half(); }
        let mut levels = vec![g];
        while let Some(l) = levels.last().filter(|l| l.w.max(l.h) > 16) { let l = l.half(); levels.push(l); }
        Some(Sheet { levels, holes })
    }
    /// In memory.
    pub fn bytes(&self) -> usize { self.levels.iter().map(|l| l.px.capacity()).sum() }
    pub fn size(&self) -> (f64, f64) { let l = &self.levels[0]; (l.w as f64 * l.cell, l.h as f64 * l.cell) }
}

/// 0 is a hole, so a mask costs no memory. `cell`: how many pixels of the original one is wide.
#[derive(Debug)]
struct Gray { w: usize, h: usize, cell: f64, px: Vec<u8> }
impl Gray {
    /// Averages of four, of those that are there.
    fn half(&self) -> Gray {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let row = |j: usize| self.px.get(j * self.w..(j + 1) * self.w).unwrap_or(&[]);
            let (a, b) = (row(2 * y), row(2 * y + 1));
            for x in 0..w {
                let four = [a.get(2 * x), a.get(2 * x + 1), b.get(2 * x), b.get(2 * x + 1)].map(|v| v.map_or(0, |&v| v as u32));
                let n: u32 = four.iter().map(|&v| (v > 0) as u32).sum();
                px.push(if n < 2 { 0 } else { ((four.iter().sum::<u32>() + n / 2) / n) as u8 });
            }
        }
        Gray { w, h, cell: self.cell * 2.0, px }
    }
}

/// Cells made ready to be compared: brightness and the two directions of the edge there, small enough that sums of products
/// fit. `there` is 1 where the cell and all around it are known, and all else is 0 elsewhere.
struct Cells { w: usize, h: usize, there: Vec<i16>, planes: [Vec<i16>; 3] }
impl Cells {
    fn new(w: usize, h: usize, px: &[u8]) -> Cells {
        let mut c = Cells { w, h, there: vec![0; w * h], planes: [vec![0; w * h], vec![0; w * h], vec![0; w * h]] };
        if w < 3 { return c; }
        let [light, east, south] = &mut c.planes;
        for y in 1..h.saturating_sub(1) {
            let row = |j: usize| &px[j * w..][..w];
            let (a, b, d) = (row(y - 1), row(y), row(y + 1));
            let at = y * w..(y + 1) * w;
            let (there, light, east, south) = (&mut c.there[at.clone()], &mut light[at.clone()], &mut east[at.clone()], &mut south[at]);
            // Written without branches, so that the compiler makes vector code of it.
            for x in 1..w - 1 {
                let v = |r: &[u8], x: usize| r[x] as i16;
                let known = |r: &[u8]| (r[x - 1] != 0) & (r[x] != 0) & (r[x + 1] != 0);
                let on = (known(a) & known(b) & known(d)) as i16;
                let gx = v(a, x + 1) - v(a, x - 1) + 2 * (v(b, x + 1) - v(b, x - 1)) + v(d, x + 1) - v(d, x - 1);
                let gy = v(d, x - 1) - v(a, x - 1) + 2 * (v(d, x) - v(a, x)) + v(d, x + 1) - v(a, x + 1);
                there[x] = on;
                light[x] = on * (v(b, x) - 128);
                east[x] = on * (gx >> 2).clamp(-127, 127);
                south[x] = on * (gy >> 2).clamp(-127, 127);
            }
        }
        c
    }
    /// The part of a level from (x, y) on. What lies outside the sheet is a hole.
    fn cut(g: &Gray, x: i64, y: i64, w: usize, h: usize) -> Cells {
        let mut px = vec![0u8; w * h];
        let (from, to) = (x.max(0), (x + w as i64).min(g.w as i64));
        if from < to {
            for j in y.max(0)..(y + h as i64).min(g.h as i64) {
                let n = (to - from) as usize;
                px[(j - y) as usize * w + (from - x) as usize..][..n].copy_from_slice(&g.px[j as usize * g.w + from as usize..][..n]);
            }
        }
        Cells::new(w, h, &px)
    }
}

/// For every pixel its brightness and 1, or twice 0 where it is left out; with one row and column of nothing around.
struct Layer { w: usize, h: usize, cell: f64, px: Vec<[f32; 2]> }
struct Picture { levels: Vec<Layer>, w: f64, h: f64, filled: f64, share: f64 }
/// The picture laid onto a grid of cells, turned and scaled. Its middle lies in cell (rx, ry).
struct Stamp { c: Cells, rx: i64, ry: i64, n: f64, enough: f64, light: [f64; 2], edges: f64, glance: f64, squares: [Vec<i16>; 3] }
impl Picture {
    fn new(w: usize, h: usize, px: Vec<u8>) -> Picture {
        let filled = px.iter().filter(|&&v| v > 0).count() as f64;
        let mut g = Gray { w, h, cell: 1.0, px };
        let mut levels = vec![];
        loop {
            // No stamp has so many cells that it would need the finest layers of a whole frame, and those would take 40 MB.
            if (g.w.max(g.h) as f64) < 4.0 * MOST {
                let mut px = vec![[0f32; 2]; (g.w + 2) * (g.h + 2)];
                for (row, from) in px.chunks_exact_mut(g.w + 2).skip(1).zip(g.px.chunks_exact(g.w)) {
                    for (to, &v) in row[1..].iter_mut().zip(from) { if v > 0 { *to = [v as f32, 1.0]; } }
                }
                levels.push(Layer { w: g.w, h: g.h, cell: g.cell, px });
            }
            if g.w.max(g.h) <= 4 { break; }
            g = g.half();
        }
        Picture { levels, w: w as f64, h: h as f64, filled, share: SHARE }
    }
    /// How many cells of equally strong edges would tell as much as all of its cells do.
    fn telling(&self) -> f64 {
        let Some(s) = self.stamp(Try { scale: 1.0, turn: 0.0 }, self.w.max(self.h) / SEEN, (0.0, 0.0), 1.0) else { return 0.0 };
        let (all, squares) = s.c.planes[1].iter().zip(&s.c.planes[2]).map(|(&e, &s)| (e as f64).powi(2) + (s as f64).powi(2)).fold((0.0, 0.0), |(a, b), v| (a + v, b + v * v));
        if squares > 0.0 { all * all / squares } else { 0.0 }
    }
    /// `off`: how far the picture's middle lies from the middle of its cell, in cells. `like`: shrunk beforehand as for this scale;
    /// scales that are compared with each other must have it in common, or one would look better for its smoother pixels.
    fn stamp(&self, t: Try, cell: f64, off: (f64, f64), like: f64) -> Option<Stamp> {
        let (sin, cos) = (t.turn as f64).to_radians().sin_cos();
        let (hw, hh) = (self.w * t.scale / cell / 2.0, self.h * t.scale / cell / 2.0);
        let (rx, ry) = ((hw * cos.abs() + hh * sin.abs()).ceil() + 1.0, (hw * sin.abs() + hh * cos.abs()).ceil() + 1.0);
        if !(rx * ry * 4.0 <= MOST * MOST * 2.2) { return None; }
        let (w, h) = ((2 * rx as usize + 1).next_multiple_of(LANES), 2 * ry as usize + 1);
        // Shrunk to about the size of a cell first, or fine detail would turn into noise.
        let g = self.levels.iter().rev().find(|l| l.cell <= cell / like * 1.0001).unwrap_or(&self.levels[0]);
        let per = cell / t.scale / g.cell;
        // The first cell's place in the layer, counted from the middle of the pixel in its corner, and the way from cell to cell.
        let (dx, dy) = ((-rx - off.0) * per, (-ry - off.1) * per);
        let (x0, y0) = (self.w / g.cell / 2.0 + 0.5 + dx * cos + dy * sin, self.h / g.cell / 2.0 + 0.5 - dx * sin + dy * cos);
        let (sx, sy) = (per * cos, per * sin);
        let (ex, ey) = ((g.w + 1) as f64, (g.h + 1) as f64);
        let mut px = vec![0u8; w * h];
        for (j, row) in px.chunks_exact_mut(w).enumerate() {
            let (x1, y1) = (x0 + j as f64 * sy, y0 + j as f64 * sx);
            for (i, to) in row.iter_mut().enumerate() {
                let (x, y) = (x1 + i as f64 * sx, y1 - i as f64 * sy);
                if !(x >= 0.0 && y >= 0.0 && x < ex && y < ey) { continue; }
                let (ix, iy) = (x as i32, y as i32);
                let (fx, fy) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
                let at = iy as usize * (g.w + 2) + ix as usize;
                let ([a, b], [c, d]) = ([g.px[at], g.px[at + 1]], [g.px[at + g.w + 2], g.px[at + g.w + 3]]);
                let mix = |k: usize| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
                let known = mix(1);
                if known > 0.7 { *to = (mix(0) / known + 0.5) as u8; }
            }
        }
        let c = Cells::new(w, h, &px);
        let n = c.there.iter().map(|&t| t as i64).sum::<i64>() as f64;
        let sum = |p: &Vec<i16>, f: fn(i64) -> i64| p.iter().map(|&v| f(v as i64)).sum::<i64>() as f64;
        let square = c.planes.each_ref().map(|p| sum(p, |v| v * v));
        let (light, edges) = ([sum(&c.planes[0], |v| v), square[0]], square[1] + square[2]);
        let squares = c.planes.each_ref().map(|p| p.iter().map(|&v| v * v).collect());
        let glance = (0..h).step_by(GLANCE).map(|j| c.planes[1][j * w..][..w].iter().chain(&c.planes[2][j * w..][..w]).map(|&v| v as i64 * v as i64).sum::<i64>()).sum::<i64>() as f64;
        (n >= FEWEST).then_some(Stamp { c, rx: rx as i64, ry: ry as i64, n, enough: n * self.share, light, edges, glance, squares })
    }
}
/// Fewer cells are alike by chance.
const FEWEST: f64 = 24.0;

/// Rows of a stamp are padded to this many cells, so that they can be compared in whole registers.
const LANES: usize = 8;
/// Eight numbers at once: by itself the compiler did not make good vector code of these sums.
/// SAFETY, of all: every x86-64 processor has SSE2 and every aarch64 one NEON, and the arrays are as long as a register.
#[derive(Clone, Copy)]
struct Eight(#[cfg(target_arch = "x86_64")] __m128i, #[cfg(target_arch = "aarch64")] int16x8_t);
#[cfg(target_arch = "x86_64")]
impl Eight {
    #[inline(always)] fn zero() -> Eight { Eight(unsafe { _mm_setzero_si128() }) }
    #[inline(always)] fn load(s: &[i16; LANES]) -> Eight { Eight(unsafe { _mm_loadu_si128(s.as_ptr() as *const __m128i) }) }
    #[inline(always)] fn times(self, o: Eight) -> Eight { Eight(unsafe { _mm_mullo_epi16(self.0, o.0) }) }
    /// Products, added up in pairs to four i32.
    #[inline(always)] fn dot(self, o: Eight) -> Eight { Eight(unsafe { _mm_madd_epi16(self.0, o.0) }) }
    #[inline(always)] fn plus(self, o: Eight) -> Eight { Eight(unsafe { _mm_add_epi32(self.0, o.0) }) }
    #[inline(always)] fn total(self) -> f64 { let mut o = [0i32; 4]; unsafe { _mm_storeu_si128(o.as_mut_ptr() as *mut __m128i, self.0) }; o.iter().map(|&v| v as f64).sum() }
}
#[cfg(target_arch = "aarch64")]
impl Eight {
    #[inline(always)] fn four(v: int32x4_t) -> Eight { Eight(unsafe { vreinterpretq_s16_s32(v) }) }
    #[inline(always)] fn zero() -> Eight { Eight(unsafe { vdupq_n_s16(0) }) }
    #[inline(always)] fn load(s: &[i16; LANES]) -> Eight { Eight(unsafe { vld1q_s16(s.as_ptr()) }) }
    #[inline(always)] fn times(self, o: Eight) -> Eight { Eight(unsafe { vmulq_s16(self.0, o.0) }) }
    #[inline(always)] fn dot(self, o: Eight) -> Eight { Eight::four(unsafe { vpaddq_s32(vmull_s16(vget_low_s16(self.0), vget_low_s16(o.0)), vmull_high_s16(self.0, o.0)) }) }
    #[inline(always)] fn plus(self, o: Eight) -> Eight { Eight::four(unsafe { vaddq_s32(vreinterpretq_s32_s16(self.0), vreinterpretq_s32_s16(o.0)) }) }
    #[inline(always)] fn total(self) -> f64 { let mut o = [0i32; 4]; unsafe { vst1q_s32(o.as_mut_ptr(), vreinterpretq_s32_s16(self.0)) }; o.iter().map(|&v| v as f64).sum() }
}

/// Sums of `f` over the cells of a stamp that lies at `from` in a wider field: over all rows or every so many.
#[inline(always)]
fn sums<const S: usize, const F: usize, const N: usize>(s: &Stamp, every: usize, stamp: [&[i16]; S], field: [&[i16]; F], from: usize, wide: usize, f: impl Fn([Eight; S], [Eight; F]) -> [Eight; N]) -> [f64; N] {
    let w = s.c.w;
    let mut all = [Eight::zero(); N];
    for j in (0..s.c.h).step_by(every) {
        let a = stamp.map(|p| p[j * w..][..w].as_chunks::<LANES>().0);
        let b = field.map(|p| p[from + j * wide..][..w].as_chunks::<LANES>().0);
        for i in 0..w / LANES {
            let add = f(a.map(|p| Eight::load(&p[i])), b.map(|p| Eight::load(&p[i])));
            for k in 0..N { all[k] = all[k].plus(add[k]); }
        }
    }
    all.map(Eight::total)
}

/// Edges alone tell which spots are worth a closer look, and most of a whole sheet is ruled out at a glance: by every fourth row.
/// Of 713 real minimaps the right place came to 0.63 at the least there, and 93 % of all others stay below 0.2.
#[derive(Clone, Copy, PartialEq)]
enum Look { Glance, Edges, Full }
const GLANCE: usize = 4;
const FAINT: f64 = 0.2;

/// How alike stamp and field are, the stamp's top left at (x, y), over the cells known in both: the correlation of brightness, and
/// that of edges, whose mean counts, as an edge is a difference already. `solid`: the field has no holes there, which saves a third
/// of the work.
fn alike(s: &Stamp, f: &Cells, x: usize, y: usize, solid: bool, look: Look) -> f32 {
    let from = y * f.w + x;
    let there = &f.there;
    let mut n = s.n;
    if !solid {
        [n] = sums(s, 1, [&s.c.there], [there], from, f.w, |[a], [b]| [a.dot(b)]);
        if n < s.enough || n < FEWEST { return -1.0; }
    }
    // Where one is all but flat there is nothing to be alike.
    let part = |ab: f64, aa: f64, bb: f64, flat: f64| if aa < n * flat || bb < n * flat { 0.0 } else { ab / (aa * bb).sqrt() };
    let [light, east, south] = &s.c.planes;
    let [_, e, d] = &f.planes;
    let edges = |every| sums(s, every, [east, south, &s.c.there], [e, d], from, f.w, |[a, c, on], [b, d]| [a.dot(b).plus(c.dot(d)), on.times(b).dot(b).plus(on.times(d).dot(d))]);
    // Provided that the picture shows enough in those rows.
    if look == Look::Glance && solid && s.glance > s.edges / GLANCE as f64 / 2.0 {
        let [ab, bb] = edges(GLANCE);
        if ab < FAINT * (s.glance * bb).sqrt() { return -1.0; }
    }
    let [ab, bb] = edges(1);
    let aa = if solid { s.edges } else { sums(s, 1, [&s.squares[1], &s.squares[2]], [there], from, f.w, |[a, c], [on]| [a.dot(on).plus(c.dot(on))])[0] };
    let edges = part(ab, aa, bb, 1.0);
    if look != Look::Full { return edges as f32; }
    let [ab, b, bb] = sums(s, 1, [light, &s.c.there], [&f.planes[0]], from, f.w, |[a, on], [b]| [a.dot(b), on.dot(b), on.times(b).dot(b)]);
    let [a, aa] = if solid { s.light } else { sums(s, 1, [light, &s.squares[0]], [there], from, f.w, |[a, aa], [on]| [a.dot(on), aa.dot(on)]) };
    let light = part(ab - a * b / n, aa - a * a / n, bb - b * b / n, 4.0);
    (light * (1.0 - EDGES) + edges * EDGES) as f32
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Try { scale: f64, turn: f32 }
struct Circle { x: f64, y: f64, r: f64 }
#[derive(Clone, Copy, Debug)]
struct Hit { score: f32, x: f64, y: f64, t: Try, id: usize }

/// From the middle of a cell to its corner, in cells.
const CORNER: f64 = 0.71;

/// One picture on one sheet.
struct Hunt<'a> { on: &'a Sheet, pic: &'a Picture, near: Option<Vec<Circle>>, /** The scale may leave those tried. */ free: bool, threads: usize }
impl Hunt<'_> {
    fn best(&self, tries: &[Try], sheet: u32) -> Option<Place> {
        let levels = &self.on.levels;
        let wide = |t: Try, l: usize| self.pic.filled.sqrt() * t.scale / levels[l].cell;
        let whole = |t: Try, l: usize| self.pic.w.max(self.pic.h) * t.scale / levels[l].cell;
        // Every scale starts where the picture is wide enough. The end is where a cell is as large as a pixel of the picture;
        // for a large picture earlier, as more cells add nothing.
        let last = |t: Try| (0..levels.len()).rev().find(|&l| levels[l].cell <= t.scale * 1.42 || whole(t, l) >= MOST / 2.0).unwrap_or(0);
        let first = |t: Try| (0..levels.len()).rev().find(|&l| wide(t, l) >= FIRST).unwrap_or(0).max(last(t));
        let apart = |t: Try| self.pic.w.min(self.pic.h) * t.scale / 8.0;
        let mut hits = vec![];
        for l in 0..levels.len() {
            let here: Vec<(usize, Try)> = tries.iter().copied().enumerate().filter(|(_, t)| first(*t) == l).collect();
            if !here.is_empty() { hits.extend(self.sweep(&here, &levels[l])); }
        }
        // Many at first: a sheet of long corridors has dozens of spots that look the same from afar.
        let mut hits = thin(hits, apart, 40, 3);
        let mut step = if self.free { STEP.sqrt() } else { 1.0 };
        let mut round = 0;
        // All follow one level a round; who has arrived waits.
        while hits.iter().any(|h| first(tries[h.id]) > last(tries[h.id]) + round) {
            round += 1;
            let finer = spread(if hits.len() > 6 { self.threads } else { 1 }, hits.len(), |i| {
                let h = hits[i];
                let from = first(tries[h.id]);
                if from < last(tries[h.id]) + round { return Some(h); }
                self.closer(h, &levels[from - round], if round == 1 { 2 } else { 1 }, step)
            });
            hits = thin(finer.into_iter().flatten().collect(), apart, if round == 1 { 12 } else { 6 }, 2);
            step = step.sqrt();
        }
        let hits = thin(hits, apart, 4, 1);
        let done: Vec<Hit> = hits.into_iter().filter_map(|h| {
            let g = &levels[last(tries[h.id])];
            // Again with the picture shifted by the part of a cell that it is off: exact, and the score no longer suffers from it.
            self.settle(h, g, step)
        }).collect();
        let done = thin(done, apart, 2, 1);
        let b = done.first().filter(|b| b.score >= NOTHING)?;
        let runner_up = done.get(1).map_or(0.0, |h| h.score.max(0.0));
        Some(Place { sheet, x: b.x, y: b.y, scale: b.t.scale, turn: b.t.turn, score: b.score, runner_up })
    }

    /// Whether a cell may touch a circle.
    fn allowed(&self, g: &Gray, cx: i64, cy: i64) -> bool {
        let (x, y) = ((cx as f64 + 0.5) * g.cell, (cy as f64 + 0.5) * g.cell);
        self.near.as_ref().is_none_or(|n| n.iter().any(|c| (c.x - x).hypot(c.y - y) <= c.r + g.cell * CORNER))
    }
    /// The point itself, or the one next to it that is in a circle.
    fn held(&self, x: f64, y: f64) -> (f64, f64) {
        let past = |c: &Circle| (x - c.x).hypot(y - c.y) - c.r;
        match self.near.iter().flatten().min_by(|a, b| past(a).total_cmp(&past(b))) {
            Some(c) if past(c) > 0.0 => { let by = c.r / (past(c) + c.r); (c.x + (x - c.x) * by, c.y + (y - c.y) * by) }
            _ => (x, y),
        }
    }
    fn solid(&self, g: &Gray, s: &Stamp, cx: i64, cy: i64) -> bool {
        !self.on.holes && cx - s.rx >= 1 && cy - s.ry >= 1 && cx + s.rx < g.w as i64 - 1 && cy + s.ry < g.h as i64 - 1
    }

    /// Every cell of a level, or of the parts of it that are near.
    fn sweep(&self, tries: &[(usize, Try)], g: &Gray) -> Vec<Hit> {
        let stamps: Vec<(usize, Try, Stamp)> = spread(if tries.len() > 9 { self.threads } else { 1 }, tries.len(), |i| {
            let (id, t) = tries[i];
            Some((id, t, self.pic.stamp(t, g.cell, (0.0, 0.0), t.scale)?))
        }).into_iter().flatten().collect();
        let cell = |v: f64, n: usize| (v / g.cell).floor().clamp(0.0, n as f64 - 1.0) as i64;
        let parts: Vec<[i64; 4]> = match &self.near {
            None => vec![[0, 0, g.w as i64 - 1, g.h as i64 - 1]],
            // All cells that are allowed: one left out could be the best, and its neighbour then would not count as a top.
            Some(n) => n.iter().map(|c| { let r = c.r + g.cell * CORNER; [cell(c.x - r, g.w), cell(c.y - r, g.h), cell(c.x + r, g.w), cell(c.y + r, g.h)] }).collect(),
        };
        // Who asks about one place wants its score, however low.
        let look = if self.near.is_none() { Look::Glance } else { Look::Edges };
        // Bands, so that threads share the work and a field stays small.
        let bands: Vec<[i64; 4]> = parts.iter().flat_map(|&[x0, y0, x1, y1]| (y0..=y1).step_by(24).map(move |y| [x0, y, x1, (y + 23).min(y1)])).collect();
        let Some(rx) = stamps.iter().map(|s| s.2.rx).max() else { return vec![] };
        let ry = stamps.iter().map(|s| s.2.ry).max().unwrap_or(0);
        let places: i64 = bands.iter().map(|b| (b[2] - b[0] + 1) * (b[3] - b[1] + 1)).sum();
        let work = places as usize * stamps.iter().map(|s| s.2.c.there.len()).sum::<usize>();
        spread(self.threads.min(1 + work / 2_000_000), bands.len(), |b| {
            // One cell more on every side, to tell whether a score is the best around.
            let [x0, y0, x1, y1] = bands[b];
            let (x0, y0, w, h) = (x0 - 1, y0 - 1, (x1 - x0 + 3) as usize, (y1 - y0 + 3) as usize);
            let field = Cells::cut(g, x0 - rx, y0 - ry, w + 2 * rx as usize + LANES, h + 2 * ry as usize);
            let mut found = vec![];
            let mut v = vec![0f32; w * h];
            for (id, t, s) in &stamps {
                for (i, v) in v.iter_mut().enumerate() {
                    let (x, y) = (i % w, i / w);
                    let (cx, cy) = (x0 + x as i64, y0 + y as i64);
                    let inside = cx >= 0 && cy >= 0 && cx < g.w as i64 && cy < g.h as i64 && self.allowed(g, cx, cy);
                    *v = if inside { alike(s, &field, x + (rx - s.rx) as usize, y + (ry - s.ry) as usize, self.solid(g, s, cx, cy), look) } else { -1.0 };
                }
                let mut tops = vec![];
                for y in 1..h - 1 { for x in 1..w - 1 {
                    let i = y * w + x;
                    let score = v[i];
                    if score < NOTHING { continue; }
                    let before = [i - w - 1, i - w, i - w + 1, i - 1];
                    let after = [i + 1, i + w - 1, i + w, i + w + 1];
                    if before.iter().all(|&j| score > v[j]) && after.iter().all(|&j| score >= v[j]) {
                        tops.push(Hit { score, x: ((x0 + x as i64) as f64 + 0.5) * g.cell, y: ((y0 + y as i64) as f64 + 0.5) * g.cell, t: *t, id: *id });
                    }
                } }
                sort(&mut tops);
                found.extend(tops.into_iter().take(16));
            }
            found
        }).into_iter().flatten().collect()
    }

    /// The best cell of a finer level, up to `reach` cells from a hit, and the best scale: this one or one `step` up or down.
    fn closer(&self, h: Hit, g: &Gray, reach: i64, step: f64) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        // The top may lie outside the circle, where no cell is looked at.
        let (x, y) = self.held(h.x, h.y);
        let (cx, cy) = ((x / g.cell).floor() as i64, (y / g.cell).floor() as i64);
        for by in if step > 1.0 { &[-1, 0, 1][..] } else { &[0] } {
            let t = Try { scale: h.t.scale * step.powi(*by), ..h.t };
            let Some(s) = self.pic.stamp(t, g.cell, (0.0, 0.0), h.t.scale) else { continue };
            let n = (2 * reach + 1) as usize;
            let field = Cells::cut(g, cx - reach - s.rx, cy - reach - s.ry, s.c.w + n - 1, s.c.h + n - 1);
            let place = |i: usize| (cx - reach + (i % n) as i64, cy - reach + (i / n) as i64);
            let v: Vec<f32> = (0..n * n).map(|i| {
                let (px, py) = place(i);
                if !self.allowed(g, px, py) { return -1.0; }
                alike(&s, &field, i % n, i / n, self.solid(g, &s, px, py), Look::Full)
            }).collect();
            let i = (0..n * n).fold(0, |b, i| if v[i] > v[b] { i } else { b });
            if v[i] <= -1.0 || best.is_some_and(|b| v[i] <= b.score) { continue; }
            let around = |d: usize, inside: bool| if inside { top(v[i - d] as f64, v[i] as f64, v[i + d] as f64).0 } else { 0.0 };
            let (dx, dy) = (around(1, (1..n - 1).contains(&(i % n))), around(n, (1..n - 1).contains(&(i / n))));
            best = Some(Hit { score: v[i], x: (place(i).0 as f64 + 0.5 + dx) * g.cell, y: (place(i).1 as f64 + 0.5 + dy) * g.cell, t, ..h });
        }
        best
    }

    /// The top between the cells: the scores around are taken for a parabola in each direction.
    fn settle(&self, h: Hit, g: &Gray, step: f64) -> Option<Hit> {
        let (cx, cy) = ((h.x / g.cell).floor(), (h.y / g.cell).floor());
        let mut h = h;
        let like = h.t.scale;
        // Scores of the picture at `h`, and of it moved by whole cells: (1, 1) stands for not at all.
        let look = |h: &Hit, t: Try, around: &[(usize, usize)]| -> Option<Vec<f64>> {
            let s = self.pic.stamp(t, g.cell, (h.x / g.cell - cx - 0.5, h.y / g.cell - cy - 0.5), like)?;
            let field = Cells::cut(g, cx as i64 - 1 - s.rx, cy as i64 - 1 - s.ry, s.c.w + 2, s.c.h + 2);
            Some(around.iter().map(|&(i, j)| alike(&s, &field, i, j, self.solid(g, &s, cx as i64 + i as i64 - 1, cy as i64 + j as i64 - 1), Look::Full) as f64).collect())
        };
        for _ in 0..if step > 1.0 { 3 } else { 2 } {
            let v = look(&h, h.t, &[(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)])?;
            let (dx, more_x) = top(v[1], v[0], v[2]);
            let (dy, more_y) = top(v[3], v[0], v[4]);
            let mut score = v[0] + more_x + more_y;
            let mut t = h.t;
            if step > 1.0 {
                let side = |by: i32| look(&h, Try { scale: h.t.scale * step.powi(by), ..h.t }, &[(1, 1)]).map_or(-1.0, |v| v[0]);
                let (d, more) = top(side(-1), v[0], side(1));
                t.scale *= step.powf(d);
                score += more;
            }
            h = Hit { score: score.min(1.0) as f32, x: h.x + dx * g.cell, y: h.y + dy * g.cell, t, ..h };
        }
        let (x, y) = self.held(h.x, h.y);
        if (x, y) != (h.x, h.y) {
            h = Hit { x, y, ..h };
            h.score = look(&h, h.t, &[(1, 1)])?[0].min(1.0) as f32;
        }
        Some(h)
    }
}

/// How far from the middle the top of a parabola through three scores lies, in steps, and how much higher it is.
fn top(a: f64, b: f64, c: f64) -> (f64, f64) {
    let bend = a - 2.0 * b + c;
    if a <= -1.0 || c <= -1.0 || bend > -1e-9 { return (0.0, 0.0); }
    let d = ((a - c) / (2.0 * bend)).clamp(-1.0, 1.0);
    (d, (c - a) / 2.0 * d + bend / 2.0 * d * d)
}

/// Best first, and in one order whatever order they came in.
fn sort(all: &mut [Hit]) {
    all.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)).then(a.y.total_cmp(&b.y)).then(a.x.total_cmp(&b.x)));
}
/// The best hits: at most `spots` spots and at each the `tries` best turns or scales.
fn thin(mut all: Vec<Hit>, apart: impl Fn(Try) -> f64, spots: usize, tries: usize) -> Vec<Hit> {
    sort(&mut all);
    let mut kept: Vec<Vec<Hit>> = vec![];
    for h in all {
        match kept.iter_mut().find(|k| (k[0].x - h.x).hypot(k[0].y - h.y) < apart(k[0].t)) {
            Some(k) => if k.len() < tries && k.iter().all(|o| o.id != h.id) { k.push(h) },
            None => if kept.len() < spots { kept.push(vec![h]) },
        }
    }
    kept.into_iter().flatten().collect()
}

/// `f` of 0 to n, shared among threads. The order stays, so their number changes nothing.
fn spread<T: Send>(threads: usize, n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = threads.min(n);
    if threads <= 1 { return (0..n).map(f).collect(); }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = vec![];
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= n { return out; }
            out.push((i, f(i)));
        }
    };
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for o in others { all.extend(o.join().expect("a search thread stopped")); }
        all
    });
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}

#[cfg(test)]
mod tests;
