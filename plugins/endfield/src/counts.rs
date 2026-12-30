//! What the game writes on its opened map: a ring for each kind that the shown level has, and below it "27/43". Which level that is it does not
//! say in a way that is easy to read, but no two have the same numbers of everything. So each level is tried, and only what the levels are known
//! to have can be read: a total that is not ours tells nothing.
use minimap::buoy::{Area, Corner, Cut, capture::{Format, Frame}};
use std::collections::HashMap;

/// The part of the screen with the rings and the numbers, and how it is looked at, all in half pixels of a picture 1080 high.
pub const AREA: Area = Area { origin: Corner::Bottom, x: -90.0 / 1080.0, y: -140.0 / 1080.0, w: 530.0 / 1080.0, h: 110.0 / 1080.0 };
const W: usize = 1060;
const H: usize = 220;
/// The middle of the row, how far one ring is from the next, and how high up their middle is; the ring itself.
const MIDDLE: f32 = 488.0;
const STEP: f32 = 156.7;
const RINGS: f32 = 74.0;
const RING: std::ops::Range<i32> = 36..45;
/// Where the numbers begin at the top, a little more or less.
const TOP: i32 = 139;
const OFF: i32 = 4;
const ASIDE: i32 = 2;

/// How the ten digits and the "/" look, learnt from pictures of the opened map: how bright each half pixel is, from 0 to 9.
const DIGITS: &str = include_str!("digits.txt");
const HIGH: usize = 30;
const SLASH: usize = 10;
/// So alike a number has to be as a whole and in each of its signs, and so much more than any other that could stand there.
const ALIKE: f32 = 0.78;
const SIGN: f32 = 0.68;
const LEAD: f32 = 0.12;
/// By how much a level has to be more alike than the next one.
const LEVEL: f32 = 0.02;
/// How much of the ring may be brighter or darker than the number says. A full one is often dim in parts.
const AGREES: f32 = 0.1;
const FULL: f32 = 0.6;

struct Sign { wide: usize, next: f32, from: f32, px: Vec<f32>, norm: f32 }
fn signs() -> Vec<Sign> {
    let mut lines = DIGITS.lines();
    let mut all = vec![];
    while let Some(head) = lines.next() {
        let mut n = head.split(' ').skip(1).filter_map(|v| v.parse::<f32>().ok());
        let (Some(next), Some(from)) = (n.next(), n.next()) else { break };
        let rows: Vec<&[u8]> = lines.by_ref().take(HIGH).map(str::as_bytes).collect();
        let wide = rows.first().map_or(0, |r| r.len());
        let px: Vec<f32> = rows.concat().iter().map(|b| (b - b'0') as f32).collect();
        let mean = px.iter().sum::<f32>() / px.len().max(1) as f32;
        let px: Vec<f32> = px.iter().map(|v| v - mean).collect();
        let norm = px.iter().map(|v| v * v).sum::<f32>().sqrt();
        all.push(Sign { wide, next, from, px, norm });
    }
    all
}

/// How many of a kind are collected; how alike that is to what stands there, how alike its worst sign, and by how much of a sign it is ahead of
/// any other number.
struct Number { got: u32, alike: f32, worst: f32, lead: f32 }

struct Look<'a> { px: &'a [u8], signs: Vec<Sign>, known: HashMap<(i32, i32, usize), f32> }
impl Look<'_> {
    fn dim(&self, x: usize, y: usize) -> f32 { let p = &self.px[(y * W + x) * 4..]; p[0].min(p[1]).min(p[2]) as f32 }
    fn alike(&mut self, x: i32, y: i32, sign: usize) -> f32 {
        if let Some(v) = self.known.get(&(x, y, sign)) { return *v }
        let s = &self.signs[sign];
        let v = if x < 0 || y < 0 || x as usize + s.wide > W || y as usize + HIGH > H { 0.0 } else {
            let (x, y) = (x as usize, y as usize);
            let (mut sum, mut squares, mut both) = (0.0, 0.0, 0.0);
            for r in 0..HIGH { for c in 0..s.wide { let v = self.dim(x + c, y + r); sum += v; squares += v * v; both += v * s.px[r * s.wide + c]; } }
            let n = (HIGH * s.wide) as f32;
            both / s.norm / (squares - sum * sum / n).max(0.0).sqrt().max(12.0 * n.sqrt())
        };
        self.known.insert((x, y, sign), v);
        v
    }
    /// How alike "got/all" with its middle at `x` is to what stands there: on the whole, its worst sign, and how many it has.
    fn text(&mut self, x: f32, y: i32, got: u32, all: u32) -> (f32, f32, f32) {
        let mut text = [0usize; 8];
        let mut n = 0;
        let mut put = |v: u32| for p in [100, 10, 1] { if v >= p || p == 1 { text[n] = (v / p % 10) as usize; n += 1; } };
        put(got);
        put(all);
        // The "/" goes between the two.
        let first = 1 + (got >= 10) as usize + (got >= 100) as usize;
        text.copy_within(first..n, first + 1);
        text[first] = SLASH;
        let text = &text[..n + 1];
        let mut at = [0.0f32; 8];
        let mut to = 0.0;
        for (i, s) in text.iter().enumerate() { at[i] = to + self.signs[*s].from; to += self.signs[*s].next; }
        let middle = (at[0] + at[text.len() - 1] + self.signs[text[text.len() - 1]].wide as f32 - 2.0) / 2.0;
        let (mut sum, mut worst) = (0.0, 1.0f32);
        for (i, s) in text.iter().enumerate() { let v = self.alike((x + at[i] - middle).round() as i32 - 1, y, *s); sum += v; worst = worst.min(v); }
        (sum / text.len() as f32, worst, text.len() as f32)
    }
    /// The best number of so many there.
    fn number(&mut self, x: f32, y: i32, all: u32) -> Number {
        let (mut best, mut next) = ((0, -1.0f32, 0.0, 1.0), -1.0f32);
        for got in 0..=all {
            let (v, worst, n) = self.text(x, y, got, all);
            if v > best.1 { next = best.1; best = (got, v, worst, n); } else { next = next.max(v); }
        }
        Number { got: best.0, alike: best.1, worst: best.2, lead: (best.1 - next) * best.3 }
    }
    /// How much of the ring around that is lit.
    fn ring(&self, x: f32) -> f32 {
        const PARTS: usize = 90;
        let lit = (0..PARTS).filter(|i| {
            let (sin, cos) = ((*i as f32 + 0.5) / PARTS as f32 * std::f32::consts::TAU).sin_cos();
            RING.clone().any(|r| {
                let (x, y) = ((x + r as f32 * sin).round() as usize, (RINGS - r as f32 * cos).round() as usize);
                let p = &self.px[(y * W + x) * 4..][..3];
                let (least, most) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
                most > 165 && most - least > 50
            })
        }).count();
        lit as f32 / PARTS as f32
    }
}

/// `levels`: how many there are of each kind of ring, in the order of the rings; 0 where the game shows none. Which level it is, and how many are
/// collected of each kind it has.
pub fn read(frame: &Frame, levels: &[Vec<u32>]) -> Option<(usize, Vec<u32>)> {
    let (w, h) = frame.size();
    let own = (w.min(W as u32), h.min(H as u32));
    find(&larger(&frame.read(Cut { x: 0, y: 0, w, h }, own, Format::Rgba8), (own.0 as usize, own.1 as usize)), levels)
}
/// Between the pixels: the host repeats them, and a digit made of blocks is less like itself.
fn larger(px: &[u8], (w, h): (usize, usize)) -> Vec<u8> {
    if (w, h) == (W, H) || px.len() != w * h * 4 || w < 2 || h < 2 { return px.to_vec() }
    let along = |to: usize, of: usize| -> Vec<(usize, u32)> { (0..to).map(|i| { let at = ((i as f32 + 0.5) * of as f32 / to as f32 - 0.5).clamp(0.0, (of - 1) as f32); let first = (at as usize).min(of - 2); (first, ((at - first as f32) * 256.0) as u32) }).collect() };
    let (cols, rows) = (along(W, w), along(H, h));
    let mut out = Vec::with_capacity(W * H * 4);
    for (j, v) in rows { for (i, u) in &cols { for c in 0..4 {
        let at = |x: usize, y: usize| px[(y * w + x) * 4 + c] as u32;
        out.push((((at(*i, j) * (256 - u) + at(i + 1, j) * u) * (256 - v) + (at(*i, j + 1) * (256 - u) + at(i + 1, j + 1) * u) * v) >> 16) as u8);
    } } }
    out
}
fn find(px: &[u8], levels: &[Vec<u32>]) -> Option<(usize, Vec<u32>)> {
    if px.len() != W * H * 4 { return None }
    let mut look = Look { px, signs: signs(), known: HashMap::new() };
    if look.signs.len() != 11 { return None }
    // The row may stand a little higher or lower. Each level is tried at a few of these places, and then the best two at all around their best.
    let mut tried: Vec<Row> = (0..levels.len()).filter_map(|i| best(&mut look, i, &levels[i], (-OFF..=OFF).step_by(2).map(|y| (0, TOP + y)))).collect();
    tried.sort_by(|a, b| b.alike.total_cmp(&a.alike));
    tried.truncate(2);
    let mut tried: Vec<Row> = tried.into_iter().filter_map(|r| { let (x, y) = r.at; best(&mut look, r.level, &levels[r.level], (-ASIDE..=ASIDE).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j)))) }).collect();
    tried.sort_by(|a, b| b.alike.total_cmp(&a.alike));
    let row = tried.first()?;
    if tried.get(1).is_some_and(|n| n.alike + LEVEL > row.alike) { return None }
    for (i, (n, all)) in row.numbers.iter().zip(shown(&levels[row.level])).enumerate() {
        if n.alike < ALIKE || n.worst < SIGN || n.lead < LEAD { return None }
        let (ring, part) = (look.ring(middle(i, row.numbers.len()) + row.at.0 as f32), n.got as f32 / all as f32);
        if if n.got == all { ring < FULL } else { (ring - part).abs() > AGREES } { return None }
    }
    Some((row.level, row.numbers.iter().map(|n| n.got).collect()))
}

/// What stands there if it is this level: how alike all of it is, how far aside it stands and how low.
struct Row { alike: f32, level: usize, numbers: Vec<Number>, at: (i32, i32) }
fn shown(level: &[u32]) -> impl Iterator<Item = u32> + '_ { level.iter().copied().filter(|n| *n > 0) }
/// Where the middle of this one of so many rings is.
fn middle(i: usize, of: usize) -> f32 { MIDDLE + (i as f32 - (of - 1) as f32 / 2.0) * STEP }
fn best(look: &mut Look, level: usize, all: &[u32], places: impl Iterator<Item = (i32, i32)>) -> Option<Row> {
    let of = shown(all).count();
    if of < 2 { return None }
    let rows = places.filter_map(|at| {
        let numbers = shown(all).enumerate().map(|(i, n)| Some(look.number(middle(i, of) + at.0 as f32, at.1, n)).filter(|n| n.alike >= 0.5)).collect::<Option<Vec<_>>>()?;
        Some(Row { alike: numbers.iter().map(|n| n.alike).sum::<f32>() / of as f32, level, numbers, at })
    });
    rows.max_by(|a, b| a.alike.total_cmp(&b.alike))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row as the game draws it, made of the learnt shapes.
    fn drawn(numbers: &[(u32, u32)]) -> Vec<u8> {
        let mut px = vec![20u8; W * H * 4];
        let mut dot = |x: i32, y: i32, c: [u8; 3]| if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) { px[(y as usize * W + x as usize) * 4..][..3].copy_from_slice(&c); };
        let shapes: Vec<(f32, f32, Vec<&[u8]>)> = { let mut l = DIGITS.lines(); std::iter::from_fn(|| { let h: Vec<f32> = l.next()?.split(' ').skip(1).filter_map(|v| v.parse().ok()).collect(); Some((h[0], h[1], l.by_ref().take(HIGH).map(str::as_bytes).collect())) }).collect() };
        for (i, (got, all)) in numbers.iter().enumerate() {
            let x = middle(i, numbers.len());
            for a in 0..720 {
                let turn = (a as f32 + 0.5) / 720.0;
                let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                let c = if turn * *all as f32 <= *got as f32 { [230, 220, 40] } else { [70, 70, 70] };
                for r in RING { dot((x + r as f32 * sin).round() as i32, (RINGS - r as f32 * cos).round() as i32, c); }
            }
            let text: Vec<usize> = format!("{got}/{all}").chars().map(|c| c.to_digit(10).map_or(SLASH, |d| d as usize)).collect();
            let mut to = 0.0;
            let at: Vec<f32> = text.iter().map(|s| { let a = to + shapes[*s].1; to += shapes[*s].0; a }).collect();
            let half = (at[0] + at[at.len() - 1] + shapes[text[text.len() - 1]].2[0].len() as f32 - 2.0) / 2.0;
            for (s, a) in text.iter().zip(at) {
                for (y, row) in shapes[*s].2.iter().enumerate() { for (n, b) in row.iter().enumerate() { let v = (b - b'0') * 25 + 20; if v > 30 { dot((x + a - half).round() as i32 - 1 + n as i32, TOP + y as i32, [v; 3]); } } }
            }
        }
        px
    }
    const LEVELS: [[u32; 6]; 4] = [[43, 107, 0, 11, 0, 0], [30, 36, 1, 4, 0, 0], [28, 101, 0, 0, 2, 36], [17, 32, 1, 2, 0, 0]];
    fn levels() -> Vec<Vec<u32>> { LEVELS.iter().map(|l| l.to_vec()).collect() }

    #[test]
    fn a_row_tells_its_level_and_what_is_collected() {
        for (level, got) in [(0, vec![31, 67, 11]), (1, vec![30, 8, 0, 3]), (2, vec![28, 101, 1, 0]), (3, vec![9, 17, 1, 2])] {
            let row: Vec<(u32, u32)> = got.iter().copied().zip(shown(&LEVELS[level])).collect();
            assert_eq!(find(&drawn(&row), &levels()), Some((level, got)));
        }
    }
    #[test]
    fn other_totals_than_ours_tell_nothing() {
        for row in [vec![(31, 44), (67, 107), (11, 11)], vec![(30, 30), (8, 37), (0, 1), (3, 4)], vec![(5, 14), (6, 12), (1, 4)]] { assert_eq!(find(&drawn(&row), &levels()), None); }
        assert_eq!(find(&vec![200; W * H * 4], &levels()), None);
    }
}
