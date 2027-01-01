//! Above the minimap stands where he is. Three regions are there twice, once for each time of day, with the same map: only the name tells
//! which one it is. And when another name stands there, whatever it is and in whatever language, he was brought elsewhere: much on the
//! minimap of one region is like something in another, and only the name says that he is not where he was.
use crate::StarRail;
use minimap::buoy::{Area, Corner, Cut, capture, touch};
use minimap::{See, Told};

/// The part with the name's first four signs and nine pixels around it, on a picture 1080 high.
const SIZE: (usize, usize) = (102, 46);
pub const AREA: Area = Area { origin: Corner::TopLeft, x: 65.0 / 1080.0, y: 5.0 / 1080.0, w: SIZE.0 as f32 / 1080.0, h: SIZE.1 as f32 / 1080.0 };
pub const PHONE: Area = crate::on_phone(AREA);
/// How bright each pixel of the six names is over what is around it, from 0 to f.
const NAMES: &str = include_str!("names.txt");
const NAME: (usize, usize) = (84, 28);
/// It may lie so many pixels off, and what is around a pixel reaches so far.
const OFF: usize = 3;
const AROUND: usize = 6;
/// The right one has 0.86 and more on pictures of the screen, another one and other regions 0.68 at most.
const LEAST: f32 = 0.78;

/// Two looks at one name have more than SAME in common, but for a few with bright sky behind it, and those have more than OTHER. Of 8516 at
/// two names that begin otherwise 95 in 100 have less than 0.59, and none as much as SAME.
const SAME: f32 = 0.73;
const OTHER: f32 = 0.6;
/// After so long out of sight, in milliseconds, one look at another name is enough: only then is anybody brought elsewhere, and what is
/// behind the name has not just moved.
const GONE: u64 = 1500;
const AGAIN: u32 = 200;
const LATER: u32 = 1000;
/// With less there no name can be read: how far apart bright and dark are.
const INK: f32 = 8.0;

/// The name that stood there last, and another one seen once.
#[derive(Default)]
pub struct Last { name: Option<Vec<f32>>, new: Option<Vec<f32>> }
#[derive(PartialEq, Debug)]
pub enum Now { Same, Perhaps, Other, Nothing }

impl Last {
    pub fn see(&mut self, over: Vec<f32>, gone: bool) -> Now {
        let mean = over.iter().sum::<f32>() / over.len() as f32;
        if (over.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / over.len() as f32).sqrt() < INK { return Now::Nothing }
        let Some(name) = &self.name else { self.name = Some(over); return Now::Same };
        let like = like(name, &over);
        if like >= SAME { self.new = None; return Now::Same }
        if like > OTHER { return Now::Nothing }
        // Both looks have to be at the same new name.
        if !gone && !self.new.as_ref().is_some_and(|n| self::like(n, &over) >= SAME) { self.new = Some(over); return Now::Perhaps }
        *self = Last { name: Some(over), new: None };
        Now::Other
    }
}

pub fn look(game: &mut StarRail, see: &See) -> Told {
    // On a phone the name is where the arrow says how far the interface keeps away from the side: before that something else is there.
    if touch() && (see.arrow)().is_none() { return Told { again: Some(LATER), ..Told::default() } }
    let Some(frame) = capture::look(if touch() { PHONE } else { AREA }) else { return Told::default() };
    let (w, h) = frame.size();
    let gray = frame.read(Cut { x: 0, y: 0, w, h }, (SIZE.0 as u32, SIZE.1 as u32), capture::Format::Gray8);
    let Some(over) = over(&gray) else { return Told::default() };
    let named = which(&over);
    let now = game.name.see(over, see.ago >= GONE);
    if now == Now::Perhaps { return Told { again: Some(AGAIN), ..Told::default() } }
    let charts = match named {
        Some(n) => { game.named = named; Some(game.charts.iter().filter(|c| c.1.contains(n)).map(|c| c.0.clone()).collect()) }
        None if now == Now::Other => { game.named = None; Some(vec![]) }
        None => None,
    };
    Told { charts, elsewhere: now == Now::Other, ..Told::default() }
}

const WIDE: usize = SIZE.0 - 2 * AROUND;

/// How much brighter each pixel is than what is around it, but for those at the edge.
pub fn over(gray: &[u8]) -> Option<Vec<f32>> {
    let (w, h) = SIZE;
    if gray.len() < w * h { return None }
    // Sums of all that lies above and to the left.
    let mut sums = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h { for x in 0..w { sums[(y + 1) * (w + 1) + x + 1] = gray[y * w + x] as u32 + sums[y * (w + 1) + x + 1] + sums[(y + 1) * (w + 1) + x] - sums[y * (w + 1) + x]; } }
    let side = 2 * AROUND + 1;
    let (iw, ih) = (WIDE, h - 2 * AROUND);
    Some((0..iw * ih).map(|i| {
        let (x, y) = (i % iw, i / iw);
        let sum = sums[(y + side) * (w + 1) + x + side] + sums[y * (w + 1) + x] - sums[y * (w + 1) + x + side] - sums[(y + side) * (w + 1) + x];
        (gray[(y + AROUND) * w + x + AROUND] as f32 - sum as f32 / (side * side) as f32).clamp(0.0, 90.0)
    }).collect())
}

/// The best that a name comes to anywhere in the picture.
fn found(name: impl Fn(usize) -> f32, over: &[f32]) -> f32 {
    (0..(2 * OFF + 1) * (2 * OFF + 1)).map(|i| {
        let (dx, dy) = (i % (2 * OFF + 1), i / (2 * OFF + 1));
        alike(&name, |j| over[(dy + j / NAME.0) * WIDE + dx + j % NAME.0])
    }).fold(0.0, f32::max)
}
fn like(a: &[f32], b: &[f32]) -> f32 { found(|j| a[(OFF + j / NAME.0) * WIDE + OFF + j % NAME.0], b) }

/// Which of the six it is, if one of them.
pub fn which(over: &[f32]) -> Option<&'static str> {
    NAMES.lines().filter_map(|l| {
        let (name, signs) = l.split_once(' ')?;
        let signs: Vec<f32> = signs.chars().filter_map(|c| c.to_digit(16)).map(|v| v as f32).collect();
        let best = found(|j| signs[j], over);
        (best >= LEAST).then_some((best, name))
    }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
}

/// How two pictures go together, 1 if they are the same.
fn alike(a: impl Fn(usize) -> f32, b: impl Fn(usize) -> f32) -> f32 {
    let n = NAME.0 * NAME.1;
    let (mut sa, mut sb, mut aa, mut bb, mut ab) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n { let (a, b) = (a(i), b(i)); sa += a; sb += b; aa += a * a; bb += b * b; ab += a * b; }
    let n = n as f32;
    (ab - sa * sb / n) / ((aa - sa * sa / n) * (bb - sb * sb / n)).max(1.0).sqrt()
}
