//! A chest is opened. For some four seconds the list at the left edge then holds "联觉经验 × 10" and next to it "星声 × 5", and these two
//! numbers are others for each of the four kinds of chests and for nothing else that was seen. With where the player is that tells which
//! chest it was. What he picked up before may stand above it.
//!
//! What a chest is called beside the player says no more, and whoever is quick sees it for less than a tenth of a second.
//!
//! Lengths in pixels of a picture 1080 high, from FROM on. How well it reads, and on what that was measured: local/研究/鸣潮/开箱.
use minimap::Plays;
use minimap::Stroke::{self, Arc, Line};
use minimap::buoy::{Area, Corner};
use std::collections::HashSet;

/// Around the first four lines of the list, so much is cut out.
pub const SIZE: (u32, u32) = (150 + 2 * PAD as u32, 144 + 2 * PAD as u32);
const W: usize = SIZE.0 as usize;
const H: usize = SIZE.1 as usize;
const PAD: usize = 6;
const FROM: (f32, f32) = (90.0, 645.0);
/// So much larger is it on a phone.
const PHONE: f32 = 1.24;
const fn area(size: f32, x: f32, y: f32) -> Area { Area { origin: Corner::TopLeft, x: (x - PAD as f32 * size) / 1080.0, y: (y - PAD as f32 * size) / 1080.0, w: W as f32 * size / 1080.0, h: H as f32 * size / 1080.0 } }
/// What is watched: on a phone the most of it is there too.
pub const AREA: Area = area(1.0, FROM.0, FROM.1);
/// `minimap`: how far from the side its middle is, in pixels of a picture 1080 high. On two phones the list begins 88 and 91 before that.
pub const fn on_phone(minimap: f32) -> Area { area(PHONE, minimap - 89.3, 640.0) }

/// The numbers of 朴素, 基准, 精密 and 辉光奇藏箱.
const PAIRS: [(&[usize], &[usize]); 4] = [(&[1, 0], &[5]), (&[2, 0], &[1, 0]), (&[3, 0], &[2, 0]), (&[5, 0], &[4, 0])];
pub const KINDS: [&str; 4] = ["朴素", "基准", "精密", "辉光"];

/// "联觉经验", "星声" and the ten digits, drawn by hand after the look of them: no part of the game's pictures and of no font.
const FIRST: &[Stroke] = &[
    Line(1.05, &[[15.3, 15.4], [22.2, 15.4]]), Line(1.05, &[[17.0, 15.4], [17.0, 28.0]]), Line(1.05, &[[21.0, 15.4], [21.0, 30.6]]), Line(0.8, &[[17.0, 19.3], [21.0, 19.3]]),
    Line(0.8, &[[17.0, 23.0], [21.0, 23.0]]), Line(1.05, &[[14.5, 28.2], [22.3, 27.0]]), Line(1.05, &[[25.0, 14.3], [26.2, 17.0]]), Line(1.05, &[[31.0, 14.3], [29.6, 17.0]]),
    Line(1.05, &[[24.5, 18.0], [31.5, 18.0]]), Line(1.05, &[[24.0, 22.3], [32.8, 22.3]]), Line(1.05, &[[27.8, 18.0], [27.8, 22.5], [27.0, 26.0], [24.2, 30.0]]), Line(1.05, &[[28.0, 23.0], [29.3, 26.6], [32.6, 30.2]]),
    Line(1.05, &[[36.4, 14.0], [37.6, 17.0]]), Line(1.05, &[[41.7, 13.8], [42.5, 17.0]]), Line(1.05, &[[47.8, 14.0], [46.4, 17.0]]), Line(1.05, &[[35.0, 20.8], [35.0, 18.0], [49.3, 18.0], [48.9, 20.8]]),
    Line(1.05, &[[37.0, 27.0], [37.0, 21.9], [47.3, 21.9], [47.3, 27.0]]), Line(1.05, &[[42.0, 23.8], [41.6, 26.4], [39.6, 29.0], [35.0, 30.6]]), Line(1.05, &[[43.7, 26.5], [43.7, 30.0], [49.4, 30.0], [50.4, 27.6]]),
    Line(1.05, &[[56.2, 14.0], [53.2, 19.4], [56.5, 19.6]]), Line(1.05, &[[59.3, 16.2], [54.0, 23.8], [59.0, 23.2]]), Line(1.05, &[[53.0, 29.0], [59.0, 27.4]]), Line(1.05, &[[60.8, 15.2], [67.6, 15.2], [64.0, 19.0], [59.4, 22.2]]),
    Line(1.05, &[[64.5, 18.8], [69.4, 22.2]]), Line(1.05, &[[60.6, 24.0], [69.0, 24.0]]), Line(1.05, &[[64.4, 24.0], [64.4, 29.6]]), Line(1.05, &[[59.8, 29.8], [69.8, 29.8]]),
    Line(1.05, &[[71.0, 15.2], [76.6, 15.2], [76.1, 21.6]]), Line(1.05, &[[73.0, 17.6], [72.5, 21.9], [77.3, 21.9], [76.9, 28.3], [76.0, 30.3], [73.4, 30.3]]), Line(0.8, &[[71.0, 26.7], [75.0, 26.0]]),
    Line(1.05, &[[83.0, 14.0], [79.0, 19.0]]), Line(1.05, &[[83.0, 14.0], [88.2, 18.8]]), Line(0.8, &[[81.0, 20.2], [85.6, 20.2]]), Line(0.8, &[[79.7, 23.0], [80.5, 27.0]]), Line(0.8, &[[82.9, 22.5], [83.5, 26.5]]),
    Line(0.8, &[[87.0, 22.3], [85.6, 27.6]]), Line(1.05, &[[78.5, 29.6], [88.6, 29.6]]),
    Line(0.85, &[[94.6, 19.6], [103.0, 28.0]]), Line(0.85, &[[103.0, 19.6], [94.6, 28.0]]),
];
const SECOND: &[Stroke] = &[
    Line(1.05, &[[18.3, 50.2], [29.2, 50.2], [29.2, 56.0], [18.3, 56.0], [18.3, 50.2]]), Line(0.8, &[[18.3, 53.1], [29.2, 53.1]]), Line(1.05, &[[24.0, 56.0], [24.0, 65.7]]), Line(1.05, &[[18.8, 57.0], [16.3, 61.5]]),
    Line(1.05, &[[18.3, 59.0], [31.0, 59.0]]), Line(1.05, &[[18.0, 62.3], [30.6, 62.3]]), Line(1.05, &[[14.8, 65.8], [32.6, 65.8]]),
    Line(1.05, &[[34.5, 51.8], [51.0, 51.8]]), Line(1.05, &[[42.7, 49.0], [42.7, 55.0]]), Line(0.9, &[[36.0, 54.9], [49.4, 54.9]]), Line(1.05, &[[48.8, 63.6], [48.8, 57.7], [36.6, 57.7], [36.3, 62.0], [34.8, 67.0]]),
    Line(0.9, &[[42.7, 57.7], [42.7, 62.4]]), Line(0.9, &[[36.6, 62.4], [48.8, 62.4]]),
    Line(0.85, &[[57.4, 55.4], [65.8, 63.8]]), Line(0.85, &[[65.8, 55.4], [57.4, 63.8]]),
];
/// From the middle of the top.
const DIGITS: [&[Stroke]; 10] = [
    &[Arc(1.4, [0.0, 7.3, 4.2, 6.4, 130.0, 230.0]), Arc(1.4, [0.0, 7.3, 4.2, 6.4, -50.0, 50.0]), Arc(0.9, [0.0, 7.3, 4.2, 6.4, 50.0, 130.0]), Arc(0.9, [0.0, 7.3, 4.2, 6.4, 230.0, 310.0])],
    &[Line(1.4, &[[0.4, 0.8], [0.4, 14.0]]), Line(0.9, &[[0.2, 0.9], [-3.2, 3.0]])],
    &[Arc(1.1, [-0.3, 4.3, 3.6, 3.5, 190.0, 300.0]), Arc(1.4, [-0.3, 4.3, 3.6, 3.5, 300.0, 380.0]), Line(1.2, &[[2.9, 5.7], [1.0, 9.0], [-3.6, 13.4]]), Line(1.1, &[[-3.8, 13.4], [4.2, 13.4]])],
    &[Arc(1.0, [-0.4, 3.8, 3.2, 3.0, 210.0, 300.0]), Arc(1.3, [-0.4, 3.8, 3.2, 3.0, 300.0, 430.0]), Line(0.9, &[[-1.6, 6.7], [0.6, 6.7]]), Arc(1.3, [-0.6, 10.2, 3.9, 3.6, -75.0, 60.0]), Arc(1.0, [-0.6, 10.2, 3.9, 3.6, 60.0, 150.0])],
    &[Line(1.4, &[[2.0, 0.8], [2.0, 14.0]]), Line(0.9, &[[1.6, 1.0], [-4.4, 9.8]]), Line(1.1, &[[-4.6, 10.2], [4.8, 10.2]])],
    &[Line(1.1, &[[-2.4, 1.0], [3.4, 1.0]]), Line(1.1, &[[-2.6, 1.0], [-2.8, 6.2]]), Arc(1.1, [-0.7, 9.7, 4.1, 4.1, 240.0, 300.0]), Arc(1.4, [-0.7, 9.7, 4.1, 4.1, 300.0, 430.0]), Arc(1.0, [-0.7, 9.7, 4.1, 4.1, 70.0, 145.0])],
    &[Line(1.1, &[[3.0, 0.8], [-0.6, 3.0], [-3.0, 6.6]]), Arc(1.4, [0.0, 9.6, 3.9, 4.2, 120.0, 240.0]), Arc(1.0, [0.0, 9.6, 3.9, 4.2, 240.0, 300.0]), Arc(1.4, [0.0, 9.6, 3.9, 4.2, -60.0, 60.0]), Arc(1.0, [0.0, 9.6, 3.9, 4.2, 60.0, 120.0])],
    &[Line(1.1, &[[-4.0, 1.0], [4.0, 1.0]]), Line(1.3, &[[3.8, 1.4], [-1.2, 14.0]])],
    &[Arc(1.2, [0.0, 3.8, 3.0, 3.0, 0.0, 360.0]), Arc(1.2, [0.0, 10.3, 3.8, 3.6, 0.0, 360.0])],
    &[Line(1.1, &[[-3.0, 13.8], [0.6, 11.6], [3.0, 8.0]]), Arc(1.4, [0.0, 5.0, 3.9, 4.2, -60.0, 60.0]), Arc(1.0, [0.0, 5.0, 3.9, 4.2, 60.0, 120.0]), Arc(1.4, [0.0, 5.0, 3.9, 4.2, 120.0, 240.0]), Arc(1.0, [0.0, 5.0, 3.9, 4.2, 240.0, 300.0])],
];
/// From one line to the next.
const ROW: i32 = 36;
/// Of the first line and the second: the box of its word with the "×", the middle of its first digit, and the top of its digits.
const LINES: [([usize; 4], f32, f32); 2] = [([13, 11, 92, 22], 115.0, 15.0), ([13, 47, 55, 22], 77.8, 50.8)];
/// How far one digit is from the next, and the box of one.
const DIGIT: f32 = 11.5;
const CELL: (usize, usize) = (12, 19);

/// How alike a word has to be, and a digit; what is less alike to all of them is none. And how much more than to the next one: hardly, for
/// one digit taken for another makes a pair that nothing gives.
const WORD: f32 = 0.5;
/// The same at half the distance from its place and by a quarter of its pixels.
const ROUGH: f32 = 0.25;
const SIGN: f32 = 0.5;
const LEAD: f32 = 0.03;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Read {
    Nothing,
    /// The first word is there, but the rest is something else, or cannot be read.
    Other,
    /// What a chest of this kind gives.
    Chest(usize),
}

/// A drawn sign as it looks after `flatten`, around zero and of length 1: where its box begins, how wide it is, and its pixels.
struct Shape { x: usize, y: usize, w: usize, px: Vec<f32> }
pub struct Shapes { words: [Shape; 2], digits: Vec<Shape> }

impl Shapes {
    pub fn new() -> Shapes {
        let word = |i: usize, s: &[Stroke]| { let ink = lines(&[(s, 0.0, 0.0)]); Shape::cut(&ink, LINES[i].0) };
        // In the middle of the cut, far from all edges.
        let digits = DIGITS.iter().map(|d| Shape::cut(&lines(&[(d, 60.0, 20.0)]), [54, 18, CELL.0, CELL.1])).collect();
        Shapes { words: [word(0, FIRST), word(1, SECOND)], digits }
    }
    /// `gray`: of SIZE.
    pub fn read(&self, gray: &[u8]) -> Read {
        if gray.len() != W * H { return Read::Nothing }
        let Found { words: [first, second], digits } = self.find(gray);
        if first < WORD { return Read::Nothing }
        if second < WORD { return Read::Other }
        let mut numbers = [vec![], vec![]];
        for (number, digits) in numbers.iter_mut().zip(digits) { for all in digits {
            let best = (0..10).fold(0, |b, d| if all[d] > all[b] { d } else { b });
            if all[best] < SIGN { break }
            let next = (0..10).filter(|d| *d != best).map(|d| all[d]).fold(-1.0, f32::max);
            if all[best] < next + LEAD { return Read::Other }
            number.push(best);
        } }
        PAIRS.iter().position(|p| p.0 == numbers[0] && p.1 == numbers[1]).map_or(Read::Other, Read::Chest)
    }
    fn find(&self, gray: &[u8]) -> Found {
        let flat = flatten(&gray.iter().map(|g| *g as f32).collect::<Vec<_>>());
        let around = |s: &Shape, (x, y): (i32, i32), far: i32| {
            let mut best = (-1.0f32, 0, 0);
            for dy in -far..=far { for dx in -far..=far { let a = s.alike(&flat, x + dx, y + dy, 1); if a > best.0 { best = (a, x + dx, y + dy); } } }
            best
        };
        // Every other place and pixel first: nearly always there is no list at all.
        let mut rough = (-1.0f32, 0, 0);
        for row in 0..4 { for dy in [-4, -2, 0, 2, 4] { for x in [-4, -2, 0, 2, 4] { let y = row * ROW + dy; let a = self.words[0].alike(&flat, x, y, 2); if a > rough.0 { rough = (a, x, y); } } } }
        if rough.0 < ROUGH { return Found { words: [rough.0, -1.0], ..Found::default() } }
        let first = around(&self.words[0], (rough.1, rough.2), 1);
        if first.0 < WORD { return Found { words: [first.0, -1.0], ..Found::default() } }
        // Mostly below it, sometimes above.
        let second = [0, -2 * ROW].map(|row| around(&self.words[1], (first.1, first.2 + row), 1));
        let second = if second[1].0 > second[0].0 { second[1] } else { second[0] };
        let digits = [(0, first), (1, second)].map(|(i, (_, x, y))| [0, 1, 2].map(|n| {
            let at = ((LINES[i].1 + DIGIT * n as f32).round() as i32 - 60 + x, LINES[i].2.round() as i32 - 20 + y);
            std::array::from_fn(|d| around(&self.digits[d], at, 1).0)
        }));
        Found { words: [first.0, second.0], digits }
    }
}
/// How alike the two words are, and in each of the three places after them all the digits.
#[derive(Default)]
struct Found { words: [f32; 2], digits: [[[f32; 10]; 3]; 2] }

impl Shape {
    fn cut(ink: &[f32], [x, y, w, h]: [usize; 4]) -> Shape {
        let flat = flatten(ink);
        let px: Vec<f32> = (0..w * h).map(|i| flat[(y + PAD + i / w) * W + x + PAD + i % w]).collect();
        let mean = px.iter().sum::<f32>() / px.len() as f32;
        let long = px.iter().map(|p| (p - mean) * (p - mean)).sum::<f32>().sqrt();
        Shape { x, y, w, px: px.into_iter().map(|p| (p - mean) / long).collect() }
    }
    /// So far from its place; by every so manieth pixel each way.
    fn alike(&self, flat: &[f32], dx: i32, dy: i32, step: usize) -> f32 {
        let (x, y, h) = ((self.x + PAD) as i32 + dx, (self.y + PAD) as i32 + dy, self.px.len() / self.w);
        if x < 0 || y < 0 || x as usize + self.w > W || y as usize + h > H { return -1.0 }
        let (mut one, mut two, mut both, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (r, line) in self.px.chunks_exact(self.w).enumerate().step_by(step) {
            for (p, s) in flat[(y as usize + r) * W + x as usize..].iter().zip(line).step_by(step) { one += p; two += p * p; both += p * s; n += 1.0; }
        }
        // Where hardly anything differs nothing is alike.
        both * step as f32 / (two - one * one / n).max(0.09 * n).sqrt()
    }
}

/// A picture of SIZE with these signs, each so far to the right and down, on grey ground, with the shadow that the game gives them.
fn lines(all: &[(&[Stroke], f32, f32)]) -> Vec<f32> {
    let (mut ink, mut shade) = (vec![0f32; W * H], vec![0f32; W * H]);
    for (strokes, x, y) in all { for s in strokes.iter() {
        let (half, points) = match s {
            Line(half, p) => (*half, p.to_vec()),
            Arc(half, [cx, cy, rx, ry, a, b]) => (*half, (0..=24).map(|i| { let t = (a + (b - a) * i as f32 / 24.0).to_radians(); [cx + rx * t.cos(), cy + ry * t.sin()] }).collect()),
        };
        for (into, soft, off) in [(&mut ink, 0.9, 0.0), (&mut shade, 1.3, 1.4)] { for p in points.windows(2) {
            let (ax, ay) = (p[0][0] + x + off + PAD as f32, p[0][1] + y + off + PAD as f32);
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let reach = half + soft;
            let span = |a: f32, d: f32, all: usize| ((a.min(a + d) - reach - 1.0).max(0.0) as usize, ((a.max(a + d) + reach + 1.0).max(0.0) as usize).min(all));
            let ((x0, x1), (y0, y1)) = (span(ax, dx, W), span(ay, dy, H));
            for j in y0..y1 { for i in x0..x1 {
                let (px, py) = (i as f32 + 0.5 - ax, j as f32 + 0.5 - ay);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                let v = &mut into[j * W + i];
                *v = v.max(((reach - (px - dx * t).hypot(py - dy * t)) / (2.0 * soft)).clamp(0.0, 1.0));
            } }
        } }
    } }
    ink.iter().zip(shade).map(|(i, s)| 90.0 + 110.0 * i - 40.0 * (s - i).max(0.0)).collect()
}

/// How much brighter each pixel of a picture of SIZE is than those around it, as a share of how much that differs there.
fn flatten(g: &[f32]) -> Vec<f32> {
    let v: Vec<f32> = g.iter().zip(mean(g, 4)).map(|(g, m)| g - m).collect();
    let s = mean(&v.iter().map(|v| (v * v).min(2000.0)).collect::<Vec<_>>(), 7);
    v.iter().zip(s).map(|(v, s)| (v / (s + 4.0).sqrt()).clamp(-2.5, 2.5)).collect()
}
/// The mean of so many pixels to each side; the edge goes on outside.
fn mean(a: &[f32], r: usize) -> Vec<f32> {
    let (mut out, mut sums, n) = (vec![0.0; a.len()], [0f32; W], ((2 * r + 1) * (2 * r + 1)) as f32);
    let line = |y: usize| &a[y * W..][..W];
    for y in 0..=2 * r { for (s, p) in sums.iter_mut().zip(line(y.saturating_sub(r))) { *s += p; } }
    for (y, to) in out.chunks_exact_mut(W).enumerate() {
        let mut sum: f32 = (0..=2 * r).map(|x| sums[x.saturating_sub(r)]).sum();
        for x in 0..W { to[x] = sum / n; sum += sums[(x + r + 1).min(W - 1)] - sums[x.saturating_sub(r)]; }
        for ((s, new), old) in sums.iter_mut().zip(line((y + r + 1).min(H - 1))).zip(line(y.saturating_sub(r))) { *s += new - old; }
    }
    out
}

/// Where the player was, and when. `z`: in metres, if the game's print could be read. `turn`: where he looked, clockwise from north.
#[derive(Clone, PartialEq, Debug)]
pub struct At { pub t: u64, pub chart: String, pub x: f64, pub y: f64, pub z: Option<f64>, pub turn: f32 }
/// `kind`: as in KINDS; None for what this cannot tell.
pub struct Chest<'a> { pub id: &'a str, pub kind: Option<usize>, pub chart: &'a str, pub x: f64, pub y: f64, pub z: Option<f64> }

/// In milliseconds: how long the list may be unreadable and still be the same; within which the same once more is no other chest; how long
/// before the list the player stood at the chest, at most; and when to look again to make sure.
const GONE: u64 = 1200;
const SAME: u64 = 6000;
const COMES: u64 = 2000;
const AGAIN: u32 = 250;
/// What he picks up shortly before may keep the list waiting, and he walks on: for so long there must have been no other chest near him.
const BEFORE: u64 = 6000;
/// If nobody saw him for longer than this meanwhile, he may have been anywhere around.
const GAP: u64 = 2500;
/// In metres: how far from him the chest is at most, on the ground and in height: by hand he opens it from 1 to 6 metres away as the map
/// has it, with the shots of a 隧铠 from up to 19. And how much further away any other of its kind has to be, if he was seen all the time, and if not.
const NEAR: f64 = 20.0;
/// Further than by hand it counts only if he looks towards it, by so many degrees: the shots go where he looks. Six on recordings, 2 to 10.
pub const HAND: f64 = 7.0;
const TOWARDS: f64 = 30.0;
const HIGH: f64 = 12.0;
const ROOM: f64 = 14.0;
const WALKED: f64 = 45.0;

/// Why a chest that was opened is not told. `New`: the map has none near where he stood then, of whatever kind; the kind is as in KINDS.
#[derive(Clone, PartialEq, Debug)]
pub enum No { Place, Chest, Two, New(usize, At) }

#[derive(Default)]
pub struct Opening { path: Vec<At>, list: Option<List>, told: Option<(usize, u64)>, had: HashSet<String>, since: Option<Since> }
/// Opened since nobody knows who plays: by the one before, who has opened `had` as well, and by another one, of whom nothing is known.
#[derive(Default)]
struct Since { same: HashSet<String>, other: HashSet<String> }
/// The list that is there: since when, when it was last seen, and what it was read as, how often.
struct List { first: u64, last: u64, kind: Option<usize>, times: u32, done: bool }

impl Opening {
    /// One look at the list, and where he is now, if that is known. The chest that was opened, once that is certain, or why it is not;
    /// and when to look again.
    pub fn look<'a>(&mut self, now: u64, read: Read, at: Option<At>, chests: &[Chest<'a>]) -> (Option<Result<&'a str, No>>, Option<u32>) {
        if let Some(a) = at && self.path.last().is_none_or(|l| l.t < a.t) { self.path.push(a); }
        self.path.retain(|a| now.saturating_sub(a.t) <= BEFORE + GAP + GONE);
        self.list.take_if(|l| now.saturating_sub(l.last) > GONE);
        let kind = match read {
            Read::Nothing => return (None, self.list.as_ref().map(|_| AGAIN)),
            Read::Other => None,
            Read::Chest(k) => Some(k),
        };
        let l = self.list.get_or_insert(List { first: now, last: now, kind, times: 0, done: false });
        l.last = now;
        if let Some(k) = kind {
            // Another chest, while the list of the last one was still there.
            if l.kind.is_some_and(|b| b != k) { *l = List { first: now, last: now, kind, times: 0, done: false }; }
            l.kind = kind;
            l.times += 1;
        }
        // One look alone may be wrong.
        let Some(k) = l.kind.filter(|_| l.times >= 2 && !l.done) else { return (None, Some(AGAIN)) };
        l.done = true;
        let first = l.first;
        if self.told.replace((k, now)).is_some_and(|t| t.0 == k && now.saturating_sub(t.1) < SAME) { return (None, Some(AGAIN)) }
        let told = self.which(k, first, chests, &|id| self.had.contains(id) || self.since.as_ref().is_some_and(|s| s.same.contains(id)));
        let Some(s) = &self.since else {
            if let Ok(id) = &told { self.had.insert(id.to_string()); }
            return (Some(told), Some(AGAIN))
        };
        let other = self.which(k, first, chests, &|id| s.other.contains(id));
        let certain = told == other;
        if let Some(s) = &mut self.since { for (all, id) in [(&mut s.same, &told), (&mut s.other, &other)] { if let Ok(id) = id { all.insert(id.to_string()); } } }
        // Which one it was hangs on who plays, so it is told once that is known.
        (certain.then_some(told), Some(AGAIN))
    }
    /// Returns what is certain only now.
    pub fn plays(&mut self, who: Plays) -> Vec<String> {
        let Since { same, other } = self.since.take().unwrap_or_default();
        let (his, not) = match who {
            Plays::Unsure => { self.since = Some(Since::default()); return vec![] }
            Plays::Same => (same, other),
            Plays::Other => { self.had.clear(); (other, same) }
        };
        let new = his.difference(&not).cloned().collect();
        self.had.extend(his);
        new
    }
    /// `had`: whether he has opened that one before.
    fn which<'a>(&self, kind: usize, first: u64, chests: &[Chest<'a>], had: &dyn Fn(&str) -> bool) -> Result<&'a str, No> {
        let since = |ms: u64| self.path.iter().filter(move |a| a.t + ms >= first && a.t <= first);
        if since(COMES).next().is_none() { return Err(No::Place) }
        // How close he was, where the heights do not say that he was above or below.
        let off = |a: &At, c: &Chest| (a.x - c.x).hypot(a.y - c.y);
        let near = |c: &Chest, ms: u64, high: f64, can: &dyn Fn(&At) -> bool| since(ms).filter(|a| a.chart == c.chart && a.z.zip(c.z).is_none_or(|(a, c)| (a - c).abs() <= high) && can(a)).map(|a| off(a, c)).fold(f64::MAX, f64::min);
        let far = |c: &Chest, ms: u64, high: f64| near(c, ms, high, &|_| true);
        // Metres go to the right and down, degrees clockwise from up.
        let opens = |a: &At, c: &Chest| off(a, c) <= HAND || (((c.x - a.x).atan2(a.y - c.y).to_degrees() - a.turn as f64 + 540.0).rem_euclid(360.0) - 180.0).abs() <= TOWARDS;
        let of = || chests.iter().filter(|c| c.kind == Some(kind) && !had(c.id));
        let (mut last, mut gap) = (first.saturating_sub(BEFORE), 0);
        for t in since(BEFORE).map(|a| a.t).chain([first]) { gap = gap.max(t - last); last = t; }
        let Some((off, best)) = of().map(|c| (near(c, COMES, HIGH, &|a| opens(a, c)), c)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|b| b.0 <= NEAR) else {
            // The map leaves out some. Four that were not told on recordings had one that it has 2 to 30 metres away, which was read wrong or
            // opened before; so only where it has none for further than that, above and below too, and he was seen all the time.
            let alone = gap <= GAP && chests.iter().all(|c| far(c, BEFORE + COMES, f64::MAX) > WALKED);
            return Err(match since(COMES).last() { Some(a) if alone => No::New(kind, a.clone()), _ => No::Chest })
        };
        let room = if gap > GAP { WALKED } else { ROOM } + off;
        if of().any(|c| c.id != best.id && far(c, BEFORE, 2.0 * HIGH) <= room) { return Err(No::Two) }
        Ok(best.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of the list on uneven ground, each on its row: the first word or the second, and its number; without a word something else.
    fn list(rows: &[(i32, Option<usize>, &str)]) -> Vec<u8> {
        let mut all = vec![];
        for (row, word, number) in rows {
            let i = word.unwrap_or(0);
            let y = *row as f32 * ROW as f32 - if i == 1 { ROW as f32 } else { 0.0 };
            if word.is_some() { all.push(([FIRST, SECOND][i], 0.0, y)); }
            for (n, d) in number.bytes().enumerate() { all.push((DIGITS[(d - b'0') as usize], LINES[i].1 + DIGIT * n as f32, LINES[i].2 + y)); }
        }
        lines(&all).iter().enumerate().map(|(i, v)| { let (x, y) = ((i % W) as f32, (i / W) as f32); (v + 25.0 * (x / 17.0).sin() * (y / 13.0).cos() + (i * 7919 % 13) as f32).clamp(0.0, 255.0) as u8 }).collect()
    }
    fn pair(row: i32, a: &str, b: &str) -> Read { Shapes::new().read(&list(&[(row, Some(0), a), (row + 1, Some(1), b)])) }

    #[test]
    fn the_two_numbers_say_which_kind_it_was() {
        for (k, (a, b)) in [("10", "5"), ("20", "10"), ("30", "20"), ("50", "40")].into_iter().enumerate() { for row in 0..3 { assert_eq!(pair(row, a, b), Read::Chest(k), "{a} {b} in row {row}"); } }
        assert_eq!(Shapes::new().read(&list(&[(1, Some(1), "10"), (2, Some(0), "20")])), Read::Chest(1), "the other way round");
    }
    #[test]
    fn other_rewards_are_no_chest() {
        for (a, b) in [("100", "10"), ("10", "10"), ("50", "5"), ("30", "5"), ("20", "1"), ("10", "50"), ("60", "40")] { assert_eq!(pair(0, a, b), Read::Other, "{a} {b}"); }
        let s = Shapes::new();
        assert_eq!(s.read(&list(&[(0, Some(0), "10")])), Read::Other, "only half of it");
        assert_eq!(s.read(&list(&[(0, Some(0), "10"), (2, Some(1), "5")])), Read::Other, "not one below the other");
        assert_eq!(s.read(&list(&[(0, Some(1), "5"), (1, None, "10")])), Read::Nothing);
        assert_eq!(s.read(&list(&[])), Read::Nothing);
        assert_eq!(s.read(&vec![0; W * H]), Read::Nothing);
    }

    fn chest(id: &str, kind: usize, x: f64, y: f64, z: f64) -> Chest<'_> { Chest { id, kind: Some(kind), chart: "8", x, y, z: Some(z) } }
    fn at(t: u64, x: f64, y: f64, z: Option<f64>) -> Option<At> { Some(At { t, chart: "8".into(), x, y, z, turn: 90.0 }) }
    /// He stands there for ten seconds, and the list comes at the ninth.
    fn stand(o: &mut Opening, from: u64, kind: usize, (x, y, z): (f64, f64, Option<f64>), chests: &[Chest<'static>]) -> Vec<Result<&'static str, No>> {
        (0..50).filter_map(|i| { let t = from + i * 200; o.look(t, if i < 40 { Read::Nothing } else { Read::Chest(kind) }, at(t, x, y, z), chests).0 }).collect()
    }

    #[test]
    fn the_only_one_near_him_is_told_once() {
        let all = [chest("a", 0, 3.0, 0.0, 10.0), chest("b", 1, 1.0, 0.0, 10.0), chest("c", 0, 40.0, 0.0, 10.0)];
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, Some(11.0)), &all), [Ok("a")]);
        assert_eq!(stand(&mut Opening::default(), 10_000, 1, (0.0, 0.0, None), &all), [Ok("b")]);
        assert_eq!(stand(&mut Opening::default(), 10_000, 3, (0.0, 0.0, None), &all), [Err(No::Chest)]);
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (-20.0, 0.0, None), &all), [Err(No::Chest)], "too far");
    }
    /// A wrong place is worse than none: any chest near him, also one that he had opened, or a moment in which nobody saw him, and it is not told.
    #[test]
    fn what_the_map_leaves_out_is_new_only_far_from_all_others() {
        let all = [chest("a", 1, 46.0, 0.0, 10.0), chest("b", 0, -46.0, 0.0, 200.0)];
        let told = stand(&mut Opening::default(), 10_000, 1, (0.0, 0.0, Some(10.0)), &all);
        assert!(matches!(&told[..], [Err(No::New(1, a))] if a.x == 0.0 && a.y == 0.0 && a.z == Some(10.0)), "{told:?}");
        assert_eq!(stand(&mut Opening::default(), 10_000, 1, (2.0, 0.0, Some(10.0)), &all), [Err(No::Chest)], "44 metres");
        assert_eq!(stand(&mut Opening::default(), 10_000, 1, (-2.0, 0.0, Some(10.0)), &all), [Err(No::Chest)], "another kind, high above");
        assert_eq!(stand(&mut Opening::default(), 10_000, 1, (0.0, 0.0, None), &[Chest { kind: None, ..chest("c", 0, 30.0, 0.0, 10.0) }]), [Err(No::Chest)], "of no kind that is known here");
        let mut o = Opening { had: ["a".to_string()].into(), ..Opening::default() };
        assert_eq!(stand(&mut o, 10_000, 1, (44.0, 0.0, Some(10.0)), &all), [Err(No::Chest)], "opened before");
        let mut o = Opening::default();
        let told: Vec<_> = (0..10).filter_map(|i| o.look(20_000 + i * 200, Read::Chest(1), at(19_900, 0.0, 0.0, None), &all).0).collect();
        assert_eq!(told, [Err(No::Chest)], "where he was before nobody knows");
    }
    #[test]
    fn from_afar_only_what_he_looks_at() {
        // He looks to the right.
        let (right, left, up) = ([chest("a", 0, 16.0, 3.0, 10.0)], [chest("a", 0, -16.0, 0.0, 10.0)], [chest("a", 0, 0.0, -9.0, 10.0)]);
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, None), &right), [Ok("a")]);
        for c in [&left, &up] { assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, None), c), [Err(No::Chest)]); }
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (-13.0, 0.0, None), &left), [Ok("a")], "within reach");
        // The one behind him is nearer, and he may have turned round: neither.
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, None), &[chest("a", 0, 12.0, 0.0, 10.0), chest("b", 0, -8.0, 0.0, 10.0)]), [Err(No::Two)]);
    }
    #[test]
    fn of_two_neither_is_told_unless_the_height_or_the_first_says_which() {
        let two = [chest("a", 0, 3.0, 0.0, 10.0), chest("b", 0, -8.0, 0.0, 10.0)];
        let mut o = Opening::default();
        assert_eq!(stand(&mut o, 10_000, 0, (0.0, 0.0, Some(10.0)), &two), [Err(No::Two)]);
        o.had.insert("a".into());
        assert_eq!(stand(&mut o, 40_000, 0, (-6.0, 0.0, Some(10.0)), &two), [Ok("b")]);
        let above = [chest("a", 0, 3.0, 0.0, 10.0), chest("b", 0, 1.0, 0.0, 50.0)];
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, Some(10.0)), &above), [Ok("a")]);
        assert_eq!(stand(&mut Opening::default(), 10_000, 0, (0.0, 0.0, None), &above), [Err(No::Two)]);
    }
    /// The one before has opened a, so the other one's a was taken for b, which he has not opened.
    #[test]
    fn what_one_player_has_opened_is_closed_for_another() {
        let two = [chest("a", 0, 3.0, 0.0, 10.0), chest("b", 0, -5.0, 0.0, 10.0)];
        let begin = || { let mut o = Opening { had: ["a".to_string()].into(), ..Opening::default() }; o.plays(Plays::Unsure); o };
        let mut o = begin();
        assert!(stand(&mut o, 10_000, 0, (0.0, 0.0, Some(10.0)), &two).is_empty());
        assert_eq!(o.plays(Plays::Other), [""; 0]);
        assert_eq!(stand(&mut o, 40_000, 0, (0.0, 0.0, Some(10.0)), &two), [Err(No::Two)]);
        // Who has only one account hears of b, only later.
        let mut o = begin();
        assert!(stand(&mut o, 10_000, 0, (0.0, 0.0, Some(10.0)), &two).is_empty());
        assert_eq!(o.plays(Plays::Same), ["b"]);
        assert_eq!(stand(&mut o, 40_000, 0, (0.0, 0.0, Some(10.0)), &two), [Err(No::Chest)]);
        // What is the same for both is told at once, and is no news then.
        let mut o = begin();
        assert_eq!(stand(&mut o, 10_000, 0, (0.0, 0.0, Some(10.0)), &two[1..]), [Ok("b")]);
        assert_eq!(o.plays(Plays::Same), [""; 0]);
    }
    #[test]
    fn who_was_not_seen_there_just_now_opened_nothing_that_is_known() {
        let all = [chest("a", 0, 3.0, 0.0, 10.0), chest("c", 0, 40.0, 0.0, 10.0)];
        let mut o = Opening::default();
        // Seen once, a while ago.
        let told: Vec<_> = (0..10).filter_map(|i| o.look(10_000 + i * 200, Read::Chest(0), at(7_000, 0.0, 0.0, None), &all).0).collect();
        assert_eq!(told, [Err(No::Place)]);
        // Just now, but where he was before nobody knows.
        let mut o = Opening::default();
        let told: Vec<_> = (0..10).filter_map(|i| o.look(20_000 + i * 200, Read::Chest(0), at(19_900, 0.0, 0.0, None), &all).0).collect();
        assert_eq!(told, [Err(No::Two)]);
    }
    #[test]
    fn one_look_is_not_enough_and_a_flicker_is_no_other_chest() {
        let all = [chest("a", 0, 3.0, 0.0, 10.0), chest("b", 0, -5.0, 0.0, 10.0)];
        let mut o = Opening { had: ["b".to_string()].into(), ..Opening::default() };
        let mut told = vec![];
        for i in 0..100u64 {
            let read = match i { 40 | 45..55 | 65..75 => Read::Chest(0), 60 => Read::Other, _ => Read::Nothing };
            if let Some(t) = o.look(10_000 + i * 200, read, at(10_000 + i * 200, 0.0, 0.0, None), &all).0 { told.push((i, t)); }
        }
        assert_eq!(told, [(45, Ok("a"))]);
    }
    /// Pictures of SIZE, one after the other in a file: what local/研究/鸣潮/开箱/read.py measures with.
    #[test]
    fn pictures_from_outside() {
        let Ok(name) = std::env::var("LISTS") else { return };
        let (s, b) = (Shapes::new(), std::fs::read(name).unwrap());
        let from = std::time::Instant::now();
        for (i, p) in b.chunks_exact(W * H).enumerate() { println!("list {i} {:?} {:?}", s.read(p), s.find(p).words[0]); if std::env::var("ALL").is_ok() { let f = s.find(p); println!("found {i} {:?} {:?}", f.words, f.digits); } }
        println!("{:.2} ms each", from.elapsed().as_secs_f64() * 1000.0 / (b.len() / W / H).max(1) as f64);
    }
}
