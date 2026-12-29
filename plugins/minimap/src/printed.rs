//! Some games print where the player is into a corner of the picture: "x,y,height  yyyy-mm-dd hh:mm:ss+8", faint and over whatever is
//! behind it. All digits are equally wide, so a line has few forms, and the date tells where the numbers end.
use buoy::{Area, Corner};

/// `corner`, `x`, `y`: where it is cut out, in pixels of a picture 1080 high; `from`: where its text begins in there.
/// `signs`: how the ten digits, "-", "," and ":" are written, drawn by us and not cut from any game. The rest is how far the next sign is from each.
pub struct Line { pub corner: Corner, pub x: f32, pub y: f32, pub from: f32, pub top: usize, pub signs: [&'static [Stroke]; 13], pub digit: f32, pub minus: f32, pub comma: f32, pub colon: f32, pub space: f32, pub gap: f32 }

/// Half as wide as it is, and its points; or the middle of an ellipse, half its width and height, and from which degree to which, clockwise
/// from the right. All from the top left of the sign, in pixels of a picture 1080 high.
pub enum Stroke { Line(f32, &'static [[f32; 2]]), Arc(f32, [f32; 6]) }

pub const SIZE: (u32, u32) = (484, 30);
const W: usize = SIZE.0 as usize;
const H: usize = SIZE.1 as usize;
const HIGH: usize = 16;
const WIDE: [usize; 4] = [12, 8, 6, 6];
const MINUS: usize = 10;
const COMMA: usize = 11;
const COLON: usize = 12;

/// From so alike on it is a line at all, and each sign of the two numbers is one; and so much more alike than the next digit.
const LINE: f32 = 0.75;
const SIGN: f32 = 0.6;
const LEAD: f32 = 0.1;
/// Where it is known about where he is, the numbers around there are compared as a whole.
const NEAR_LINE: f32 = 0.65;
const NEAR_SIGN: f32 = 0.5;
const NEAR_LEAD: f32 = 0.2;
/// None of its digits may be further behind the one that is most alike there.
const BEHIND: f32 = 0.1;
/// In metres: how large that may be, and how much of a difference there is none.
const FAR: f64 = 60.0;
const CLOSE: f64 = 4.0;

impl Line {
    pub fn area(&self) -> Area { Area { origin: self.corner, x: self.x / 1080.0, y: self.y / 1080.0, w: SIZE.0 as f32 / 1080.0, h: SIZE.1 as f32 / 1080.0 } }

    /// The place, from a picture of SIZE in grey. `near`: where he can be and how far around, if that is known.
    pub fn read(&self, shapes: &Shapes, gray: &[u8], near: Option<(f64, f64, f64)>) -> Option<(f64, f64)> {
        let flat = flatten(&gray.iter().map(|g| *g as f32).collect::<Vec<_>>(), W);
        let mut l = Look { line: self, shapes, flat: &flat, digits: vec![None; W * 2], signs: vec![[None; 3]; W * 2], dates: vec![None; W * 2] };
        let f = [-1.0, -0.5, 0.0, 0.5, 1.0].into_iter().map(|shift| l.best(self.from + shift)).max_by(|a, b| a.score.total_cmp(&b.score))?;
        if f.numbers >= LINE && f.worst >= SIGN && f.lead >= LEAD { return Some((f.x, f.y)) }
        let (x, y, far) = near.filter(|n| n.2 <= FAR)?;
        let span = |v: f64| (v - far).ceil() as i64..=(v + far).floor() as i64;
        let mut all = vec![];
        for i in span(x) { for j in span(y) { let (sum, n, worst, behind) = l.written(f.from, i, j); all.push((sum / n, n, worst, i as f64, j as f64, behind)); } }
        let best = all.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        // Which of two spots close to each other it is matters little.
        let next = all.iter().filter(|o| (o.3 - best.3).hypot(o.4 - best.4) > CLOSE).map(|o| o.0).fold(-1.0, f32::max);
        // One digit that differs is a small part of all.
        (best.0 >= NEAR_LINE && best.2 >= NEAR_SIGN && best.5 <= BEHIND && (best.0 - next) * best.1 >= NEAR_LEAD).then_some((best.3, best.4))
    }
}

/// Where he was by what is printed. Now and then one digit is taken for another, on some ground every time. So a place that he
/// cannot have walked to is taken only once the next one agrees with it, and never as long as one digit alone has changed by a leap.
#[derive(Default)]
pub struct Track { at: Option<Spot>, before: Vec<Spot> }
type Spot = (u64, f64, f64);

/// How fast he walks, and how fast anything brings him, in metres a second; what a place may be off, and a few steps, in metres.
const WALKS: f64 = 16.0;
const RIDES: f64 = 45.0;
const OFF: f64 = 2.5;
const STEPS: f64 = 8.0;
/// So long after the last place one alone will do, and so long one is remembered that did not, in milliseconds.
const SOON: u64 = 600;
const LASTS: u64 = 1500;

fn far(a: Spot, b: Spot) -> f64 { (a.1 - b.1).hypot(a.2 - b.2) }
fn walked(a: Spot, b: Spot) -> bool { far(a, b) <= WALKS * b.0.abs_diff(a.0) as f64 / 1000.0 + OFF }
/// Whether one number is as it was, but for a few steps, and the other as if one of its digits were another, or it had one more or less, or
/// the "-" were missing. Who is really brought to such a place is believed as soon as he walks away from there.
fn leapt(a: Spot, b: Spot) -> bool {
    let of = |v: f64, w: f64, other: f64| {
        let d = (v - w).abs();
        let tens = |p: f64, off: f64| { let n = (d / p).round(); (1.0..10.0).contains(&n) && (d - n * p).abs() <= off };
        other <= OFF && tens(10.0, 0.0) || other <= STEPS && d > 2.0 * STEPS && (tens(100.0, STEPS) || tens(1000.0, STEPS) || [v / 10.0 - w, w / 10.0 - v, v + w].into_iter().any(|m| m.abs() <= STEPS))
    };
    let (x, y) = ((a.1 - b.1).abs(), (a.2 - b.2).abs());
    of(a.1, b.1, y) || of(a.2, b.2, x)
}

/// Why a place does not count.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum No { Alone, Digit, Far }

impl Track {
    /// Whether he is there. In any case it counts for those that follow.
    pub fn check(&mut self, now: u64, x: f64, y: f64) -> Result<(), No> {
        let s = (now, x, y);
        self.before.retain(|b| b.0 != now && now < b.0 + LASTS);
        let again = match self.before[..] {
            [.., a, b] if walked(b, s) || { let t = (now - b.0) as f64 / (b.0 - a.0) as f64; far((now, b.1 + (b.1 - a.1) * t, b.2 + (b.2 - a.2) * t), s) <= OFF && far(a, b) <= RIDES * (b.0 - a.0) as f64 / 1000.0 } => true,
            [.., b] => walked(b, s),
            _ => false,
        };
        let is = match self.at {
            Some(a) if leapt(a, s) => Err(No::Digit),
            Some(a) if !again && !(now < a.0 + SOON && walked(a, s)) => Err(No::Far),
            None if !again => Err(No::Alone),
            _ => Ok(()),
        };
        if is.is_ok() { self.at = Some(s); }
        self.before.push(s);
        is
    }
    /// The next one may tell whether that is true.
    pub fn waits(&self, now: u64) -> bool { self.before.iter().filter(|b| now < b.0 + LASTS && self.at.is_none_or(|a| a.0 < b.0)).count() == 1 }
    pub fn at(&self) -> Option<(f64, f64)> { self.at.map(|a| (a.1, a.2)) }
    /// From here on, whatever was before.
    pub fn begin(&mut self, now: u64, x: f64, y: f64) { *self = Track { at: Some((now, x, y)), before: vec![] }; }
}

/// What became of what was printed, for the log: how else could be seen how well that works in a game? Numbers only.
#[derive(Default)]
pub struct Tally { taken: u32, unread: u32, not: [(u32, u64); 4], sum: f64, most: f64, both: u32, since: u64 }
const WHY: [&str; 4] = ["nothing to compare it with yet", "one digit changed", "too far away", "the minimap is elsewhere"];
/// In milliseconds: how often it is summed up, and how often the same reason is given.
const SUMS: u64 = 60_000;
const GIVES: u64 = 10_000;

impl Tally {
    pub fn unread(&mut self) { self.unread += 1; }
    pub fn taken(&mut self) { self.taken += 1; }
    /// The minimap told the place too, so far from there.
    pub fn both(&mut self, off: f64) { (self.sum, self.most, self.both) = (self.sum + off, self.most.max(off), self.both + 1); }
    /// `why`: None if the minimap says otherwise. `than`: where he was, or where the minimap says he is.
    pub fn not(&mut self, now: u64, why: Option<No>, (x, y): (f64, f64), than: Option<(f64, f64)>) -> Option<String> {
        let i = why.map_or(3, |w| w as usize);
        let (n, last) = &mut self.not[i];
        *n += 1;
        if i == 0 || *last > 0 && now < *last + GIVES { return None }
        *last = now.max(1);
        Some(format!("printed {x:.0} {y:.0} not taken, {}{}", WHY[i], than.map_or(String::new(), |t| format!(": {:.0} {:.0}", t.0, t.1))))
    }
    /// Once in a while, or at the end.
    pub fn sum(&mut self, now: u64, end: bool) -> Option<String> {
        if self.since == 0 { self.since = now.max(1); }
        if !end && now < self.since + SUMS { return None }
        let old = std::mem::replace(self, Tally { since: now.max(1), not: self.not.map(|n| (0, n.1)), ..Tally::default() });
        let not: Vec<String> = old.not.iter().zip(WHY).filter(|(n, _)| n.0 > 0).map(|(n, w)| format!("{} {w}", n.0)).collect();
        if old.taken + old.unread == 0 && not.is_empty() { return None }
        let both = if old.both > 0 { format!("; {} times with the minimap, {:.1} m apart, {:.0} at most", old.both, old.sum / old.both as f64, old.most) } else { String::new() };
        Some(format!("printed for {} s: {} taken, {} unreadable, not taken: {}{both}", now.saturating_sub(old.since) / 1000, old.taken, old.unread, if not.is_empty() { "0".into() } else { not.join(", ") }))
    }
}

struct Found { score: f32, numbers: f32, worst: f32, lead: f32, x: f64, y: f64, from: f32 }
/// `flat`: as `flatten` makes it. What was compared once is kept, for every half pixel.
struct Look<'a> { line: &'a Line, shapes: &'a Shapes, flat: &'a [f32], digits: Vec<Option<[f32; 10]>>, signs: Vec<[Option<f32>; 3]>, dates: Vec<Option<f32>> }

impl Look<'_> {
    fn alike(&self, x: f32, shape: usize) -> f32 {
        let (w, shape) = (wide(shape), &self.shapes[shape]);
        let (i, f) = (x.floor() as usize, x.fract());
        if x < 0.0 || i + w + 1 > W { return 0.0 }
        let n = (w * HIGH) as f32;
        let (mut sums, mut squares, mut both, mut shapes) = (0.0, 0.0, 0.0, 0.0);
        for r in 0..HIGH { for c in 0..w {
            let at = (self.line.top + r) * W + i + c;
            let v = self.flat[at] * (1.0 - f) + self.flat[at + 1] * f;
            let s = shape[r * w + c];
            (sums, squares, both, shapes) = (sums + v, squares + v * v, both + v * s, shapes + s * s);
        } }
        both / shapes.sqrt() / (squares - sums * sums / n).max(0.0).sqrt().max(2.5)
    }
    fn digits(&mut self, x: f32) -> [f32; 10] {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.digits.len() { return [0.0; 10] }
        if self.digits[q].is_none() { self.digits[q] = Some(std::array::from_fn(|d| self.alike(q as f32 / 2.0, d))); }
        self.digits[q].unwrap_or_default()
    }
    /// The digit there, how alike it is, and how much more than the next.
    fn digit(&mut self, x: f32) -> (i64, f32, f32) {
        let all = self.digits(x);
        let best = (1..10).fold(0, |b, i| if all[i] > all[b] { i } else { b });
        (best as i64, all[best], all[best] - (0..10).filter(|i| *i != best).map(|i| all[i]).fold(-1.0, f32::max))
    }
    fn sign(&mut self, x: f32, sign: usize) -> f32 {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.signs.len() { return 0.0 }
        if self.signs[q][sign - MINUS].is_none() { self.signs[q][sign - MINUS] = Some(self.alike(q as f32 / 2.0, sign)); }
        self.signs[q][sign - MINUS].unwrap_or_default()
    }
    fn date(&mut self, x: f32) -> f32 {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.dates.len() { return 0.0 }
        if let Some(d) = self.dates[q] { return d }
        let l = self.line;
        let (mut x, mut sum, mut n, mut year) = (q as f32 / 2.0, 0.0, 0.0, 0);
        for (i, c) in "dddd-dd-dd dd:dd:dd".chars().enumerate() {
            match c {
                'd' => { let (d, s, _) = self.digit(x); if i < 2 { year = year * 10 + d; } sum += s; x += l.digit; }
                ' ' => { x += l.space; continue }
                '-' => { sum += self.sign(x, MINUS); x += l.minus; }
                _ => { sum += self.sign(x, COLON); x += l.colon; }
            }
            n += 1.0;
        }
        let score = if year == 20 { sum / n } else { sum / n - 0.1 };
        self.dates[q] = Some(score);
        score
    }
    fn best(&mut self, from: f32) -> Found {
        let l = self.line;
        let mut best = Found { score: -9.0, numbers: 0.0, worst: 0.0, lead: 0.0, x: 0.0, y: 0.0, from };
        // Whether each number has a "-", and how many digits.
        for form in 0..8 * 5 * 5 * 4 {
            let forms = [(form & 1, form / 8 % 5 + 1), (form >> 1 & 1, form / 40 % 5 + 1), (form >> 2 & 1, form / 200 + 1)];
            let (mut x, mut sum, mut n, mut worst, mut lead, mut values) = (from, 0.0, 0, 1.0f32, 1.0f32, [0i64; 3]);
            for (k, (minus, count)) in forms.into_iter().enumerate() {
                let mut one = |s: f32| { sum += s; n += 1; if k < 2 { worst = worst.min(s); } };
                if minus == 1 { one(self.sign(x, MINUS)); x += l.minus; }
                for i in 0..count {
                    let (d, s, ahead) = self.digit(x);
                    one(s);
                    if i == 0 && count > 1 && d == 0 { one(-1.0); }
                    if k < 2 { lead = lead.min(ahead); }
                    values[k] = values[k] * 10 + d;
                    x += l.digit;
                }
                if minus == 1 { values[k] = -values[k]; }
                if k < 2 { one(self.sign(x, COMMA)); x += l.comma; }
            }
            let numbers = sum / n as f32;
            let score = numbers + self.date(x + l.gap);
            if score > best.score { best = Found { score, numbers, worst, lead, x: values[0] as f64, y: values[1] as f64, from }; }
        }
        best
    }
    /// How alike the signs of these two numbers are to the line, all together, how many there are, the least alike, and how far
    /// one is behind the digit that is most alike there.
    fn written(&mut self, from: f32, a: i64, b: i64) -> (f32, f32, f32, f32) {
        let l = self.line;
        let (mut x, mut sum, mut n, mut worst, mut behind) = (from, 0.0, 0.0, 1.0f32, 0.0f32);
        for c in format!("{a},{b},").bytes() {
            let (s, step) = match c {
                b'-' => (self.sign(x, MINUS), l.minus),
                b',' => (self.sign(x, COMMA), l.comma),
                d => { let all = self.digits(x); let s = all[(d - b'0') as usize]; behind = behind.max(all.into_iter().fold(0.0, f32::max) - s); (s, l.digit) }
            };
            (sum, n, worst, x) = (sum + s, n + 1.0, worst.min(s), x + step);
        }
        (sum, n, worst, behind)
    }
}

/// The signs as they look after `flatten`, each around zero: HIGH rows of so many pixels as `wide` says.
pub type Shapes = [Vec<f32>; 13];
fn wide(sign: usize) -> usize { WIDE[sign.saturating_sub(9).min(3)] }

/// So much is drawn around a sign, for what stands beside it changes how bright its ground is; as a line has them, on dark ground.
const TILE: usize = 44;
const LEFT: usize = 16;
const EDGE: f32 = 1.3;
const BESIDE: [(usize, usize); 6] = [(0, 1), (2, 3), (3, 7), (5, 8), (6, 9), (8, 4)];

impl Line {
    pub fn shapes(&self) -> Shapes {
        let left = BESIDE.map(|b| self.ink(b.0, -self.digit));
        std::array::from_fn(|sign| {
            let (me, w) = (self.ink(sign, 0.0), wide(sign));
            let step = match sign { MINUS => self.minus, COMMA => self.comma, COLON => self.colon, _ => self.digit };
            let mut all = vec![0.0; w * HIGH];
            for (b, l) in BESIDE.iter().zip(&left) {
                let right = self.ink(b.1, step);
                let flat = flatten(&(0..TILE * H).map(|i| 60.0 + 45.0 * me[i].max(l[i]).max(right[i])).collect::<Vec<_>>(), TILE);
                for (i, v) in all.iter_mut().enumerate() { *v += flat[(7 + i / w) * TILE + LEFT + i % w]; }
            }
            let middle = all.iter().sum::<f32>() / all.len() as f32;
            all.iter().map(|v| v - middle).collect()
        })
    }
    /// How much of each pixel is covered.
    fn ink(&self, sign: usize, x: f32) -> Vec<f32> {
        let mut all = vec![0f32; TILE * H];
        for s in self.signs[sign] {
            let (half, points) = match s {
                Stroke::Line(half, p) => (half, p.to_vec()),
                Stroke::Arc(half, [cx, cy, rx, ry, a, b]) => (half, (0..=24).map(|i| { let t = (a + (b - a) * i as f32 / 24.0).to_radians(); [cx + rx * t.cos(), cy + ry * t.sin()] }).collect()),
            };
            let span = |k: usize| points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k] - half - EDGE), b.max(p[k] + half + EDGE)));
            let (across, down) = (span(0), span(1));
            for (i, v) in all.iter_mut().enumerate() {
                let (px, py) = ((i % TILE) as f32 + 0.5 - LEFT as f32 - x, (i / TILE) as f32 + 0.5 - 7.0);
                if px < across.0 || px > across.1 || py < down.0 || py > down.1 { continue }
                let far = points.windows(2).map(|p| {
                    let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
                    let t = (((px - p[0][0]) * dx + (py - p[0][1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                    (px - p[0][0] - dx * t).hypot(py - p[0][1] - dy * t)
                }).fold(f32::MAX, f32::min);
                *v = v.max(((half + EDGE - far) / (2.0 * EDGE)).clamp(0.0, 1.0));
            }
        }
        all
    }
}

/// How much brighter each pixel is than those around it, as a share of how much that differs there. `w`: pixels in a row.
fn flatten(g: &[f32], w: usize) -> Vec<f32> {
    let v: Vec<f32> = g.iter().zip(mean(&mean(g, w, 4), w, 4)).map(|(g, m)| g - m).collect();
    let s = mean(&v.iter().map(|v| (v * v).min(2000.0)).collect::<Vec<_>>(), w, 7);
    v.iter().zip(s).map(|(v, s)| (v / (s + 4.0).sqrt()).clamp(-2.5, 2.5)).collect()
}
/// The mean of so many pixels to each side; the edge goes on outside.
fn mean(a: &[f32], w: usize, r: usize) -> Vec<f32> {
    let (r, h, all) = (r as i32, a.len() / w, (2 * r + 1) as f32);
    let along = |a: &[f32], n: usize, at: &dyn Fn(usize, usize) -> usize, lines: usize| {
        let mut out = vec![0.0; a.len()];
        for l in 0..lines {
            let px = |i: i32| a[at(l, i.clamp(0, n as i32 - 1) as usize)];
            let mut sum: f32 = (-r..=r).map(px).sum();
            for i in 0..n as i32 { out[at(l, i as usize)] = sum / all; sum += px(i + r + 1) - px(i - r); }
        }
        out
    };
    let rows = along(a, w, &|l, i| l * w + i, h);
    along(&rows, h, &|l, i| i * w + l, w)
}

#[cfg(test)]
mod tests {
    use super::*;
    mod signs {
        include!("../../wuwa/src/signs.rs");
    }
    fn line() -> Line { Line { corner: Corner::BottomLeft, x: 0.0, y: -35.0, from: 40.5, top: 11, signs: signs::SIGNS, digit: 12.9, minus: 8.2, comma: 6.4, colon: 6.2, space: 4.0, gap: 15.5 } }
    /// A picture with that text in it, `scale` times as wide as the game prints it.
    fn printed(numbers: &str, scale: f32) -> Vec<u8> {
        let l = line();
        let mut g = vec![60u8; W * H];
        let mut x = l.from;
        for c in format!("{numbers}|2026-05-14 15:35:08").bytes() {
            let (sign, step) = match c {
                b'-' => (MINUS, l.minus), b',' => (COMMA, l.comma), b':' => (COLON, l.colon),
                b'|' => { x += l.gap * scale; continue }
                b' ' => { x += l.space * scale; continue }
                d => ((d - b'0') as usize, l.digit),
            };
            let ink = l.ink(sign, x.fract());
            for r in 7..H { for i in 0..TILE {
                let Some(p) = (x as usize + i).checked_sub(LEFT).and_then(|c| g.get_mut((l.top + r - 7) * W + c)) else { continue };
                *p = (*p).max(60 + (ink[r * TILE + i] * 45.0) as u8);
            } }
            x += step * scale;
        }
        g
    }
    #[test]
    fn it_reads_what_is_printed_and_nothing_else() {
        let (l, shapes) = (line(), line().shapes());
        let (mut alone, mut near) = (0, 0);
        for i in 0..40i64 {
            let (x, y) = (i * 7919 % 6001 - 3000, i * 104729 % 5003 - 2500);
            let (text, at) = (format!("{x},{y},{}", i * 13 % 300 - 60), (x as f64, y as f64));
            let g = printed(&text, 1.0);
            // It may refuse: a 0 is much like a 9.
            for (n, r) in [(&mut alone, l.read(&shapes, &g, None)), (&mut near, l.read(&shapes, &g, Some((at.0 + 9.0, at.1 - 7.0, 20.0))))] {
                assert!(r.is_none_or(|r| r == at), "{text} is read as {r:?}");
                *n += r.is_some() as i32;
            }
            assert_eq!(l.read(&shapes, &printed(&text, 1.25), Some((at.0, at.1, 20.0))), None, "{text}, larger");
        }
        assert!(alone >= 20 && near >= alone, "{alone} and {near} of 40 are read");
        assert_eq!(l.read(&shapes, &vec![60; W * H], Some((-1246.0, 656.0, 20.0))), None);
        // Known to be far from there: what is printed counts, not what was expected.
        assert_eq!(l.read(&shapes, &printed("-1246,656,108", 1.0), Some((-1200.0, 600.0, 20.0))), Some((-1246.0, 656.0)));
    }
    #[test]
    fn one_wrong_digit_moves_nobody() {
        let mut t = Track::default();
        assert!(t.check(1000, 100.0, 100.0).is_err(), "nothing to compare it with");
        t.begin(1000, 100.0, 100.0);
        assert!(t.check(1250, 102.0, 101.0).is_ok());
        assert_eq!(t.check(1500, 302.0, 101.0), Err(No::Digit));
        assert!(t.check(1750, 106.0, 102.0).is_ok());
        // A digit before the last one alone, however often.
        for i in 0..8 { assert!(t.check(2000 + i * 250, 116.0, 102.0).is_err()); }
        assert!(t.check(4000, 110.0, 104.0).is_ok());
        // Nor one that is lost, while he walks on.
        t.begin(5000, -1728.0, -440.0);
        for (i, y) in [-43.0, -43.0, -42.0].into_iter().enumerate() { assert!(t.check(5250 + i as u64 * 250, -1731.0, y).is_err()); }
        assert_eq!(t.check(6000, -1737.0, -430.0), Err(No::Far));
        assert!(t.check(6250, -1734.0, -426.0).is_ok());
    }
    #[test]
    fn who_is_brought_elsewhere_is_there_with_the_second_place() {
        let mut t = Track::default();
        t.begin(1000, 100.0, 100.0);
        assert_eq!(t.check(5000, 731.0, -240.0), Err(No::Far));
        assert!(t.waits(5000));
        assert!(t.check(5250, 733.0, -241.0).is_ok());
        assert!(!t.waits(5250));
    }
    #[test]
    fn the_log_says_why_and_how_often() {
        let mut t = Tally::default();
        assert_eq!(t.sum(1000, false), None);
        assert_eq!(t.not(1000, Some(No::Far), (731.0, -240.0), Some((100.0, 100.0))).as_deref(), Some("printed 731 -240 not taken, too far away: 100 100"));
        assert_eq!(t.not(1250, Some(No::Far), (733.0, -241.0), None), None, "again so soon");
        t.taken();
        t.unread();
        t.both(3.0);
        assert_eq!(t.sum(61_000, false).as_deref(), Some("printed for 60 s: 1 taken, 1 unreadable, not taken: 2 too far away; 1 times with the minimap, 3.0 m apart, 3 at most"));
        assert_eq!(t.sum(62_000, true), None, "nothing new");
    }
}
