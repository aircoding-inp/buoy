//! Some games print where the player is into a corner of the picture: "x,y,height  yyyy-mm-dd hh:mm:ss+8", faint and over whatever is
//! behind it. All digits are equally wide, so a line has few forms, and the date tells where the numbers end. On a phone there is no
//! date, and the line lies a few pixels elsewhere on each.
use buoy::{Area, Corner};

/// `corner`, `x`, `y`: where it is cut out, in pixels of a picture 1080 high; `from`: where its text begins in there.
/// `signs`: how the ten digits, "-", "," and ":" are written, drawn by us and not cut from any game. The rest is how far the next sign is from each.
pub struct Line { pub corner: Corner, pub x: f32, pub y: f32, pub from: f32, pub top: usize, /// `from` and `top` on a phone, about.
    pub phone: (f32, usize), pub signs: [&'static [Stroke]; 13], pub digit: f32, pub minus: f32, pub comma: f32, pub colon: f32, pub space: f32, pub gap: f32,
    /// How much brighter than black ground a sign is, and so much less for each step from 0 to 255 that the ground is brighter: on bright ground
    /// nothing is seen of it, and on brighter it is dark. And how wide its dark edge is, and how much darker than the ground, as a share of that.
    pub fill: (f32, f32), pub edge: (f32, f32) }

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
/// Or so much if the date behind them is there and says that it is a line: over a picture full of detail no sign is much like itself, but
/// still more than any other is. Of 938 photos with a line laid over them 579 were read that way instead of 218, one wrong with and without this; without
/// one the date is 0.28 at most. The numbers, the least of their signs, the lead, the date.
const DATED: [f32; 4] = [0.5, 0.15, 0.12, 0.4];
/// Where it is known about where he is, the numbers around there are compared as a whole.
const NEAR_LINE: f32 = 0.65;
const NEAR_SIGN: f32 = 0.5;
const NEAR_LEAD: f32 = 0.2;
/// None of its digits may be further behind the one that is most alike there.
const BEHIND: f32 = 0.1;
/// In metres: how large that may be, and how much of a difference there is none.
const FAR: f64 = 60.0;
const CLOSE: f64 = 4.0;

/// Where the text lies in what is cut out: where it begins, so many pixels to either side, and its first row, or so many higher or lower,
/// both in halves: a phone's picture is seldom a whole number of times as high.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lies { pub from: f32, pub off: f32, pub top: usize, pub up: usize, pub dated: bool }
/// Without a date a line is as long as its signs are more alike than this.
const NOTHING: f32 = 0.55;

impl Line {
    pub fn lies(&self) -> Lies { Lies { from: self.from, off: 1.0, top: 2 * self.top, up: 0, dated: true } }
    /// On a phone, as long as it was not read once.
    pub fn about(&self) -> Lies { Lies { from: self.phone.0, off: 5.0, top: 2 * self.phone.1, up: 6, dated: false, ..self.lies() } }
    pub fn area(&self) -> Area { Area { origin: self.corner, x: self.x / 1080.0, y: self.y / 1080.0, w: SIZE.0 as f32 / 1080.0, h: SIZE.1 as f32 / 1080.0 } }

    /// The place and, if that can be read too, how high it is, from a picture of SIZE in grey. `near`: where he can be and how far around, if that is known.
    #[cfg(test)]
    fn read(&self, shapes: &mut Shapes, gray: &[u8], near: Option<(f64, f64, f64)>) -> Option<(f64, f64, Option<f64>)> { self.read_about(shapes, gray, near, self.lies()).map(|r| r.0) }
    /// Where it really lies comes with it.
    pub fn read_about(&self, shapes: &mut Shapes, gray: &[u8], near: Option<(f64, f64, f64)>, at: Lies) -> Option<((f64, f64, Option<f64>), Lies)> {
        let gray: Vec<f32> = gray.iter().map(|g| *g as f32).collect();
        let flat = flatten(&gray, W);
        let ground = mean(&gray, W, 7);
        let most = 2 * (H - HIGH) - 1;
        let row = |top: usize| &ground[(top / 2 + HIGH / 2) * W..][..W];
        for top in ((at.top - at.up) / 2..=(at.top + at.up).min(most) / 2).map(|t| 2 * t) { for g in row(top) { shapes.make(self, on(*g)); } }
        let Shapes { on: made, missed, .. } = shapes;
        let made = &*made;
        let half: Vec<f32> = if at.dated { vec![] } else { flat.iter().zip(flat[W..].iter().chain(&flat[W * (H - 1)..])).map(|(a, b)| (a + b) / 2.0).collect() };
        let good = |f: &Found| f.numbers >= LINE && f.worst >= SIGN && f.lead >= LEAD || at.dated && [f.numbers, f.worst, f.lead, f.score - f.numbers].iter().zip(DATED).all(|(v, least)| *v >= least);
        let mut look = |top: usize| {
            let mut l = Look { line: self, shapes: made, flat: if top % 2 == 0 { &flat } else { &half }, ground: row(top), top: top / 2, dated: at.dated, digits: vec![None; W * 2], best: vec![None; W * 2], signs: vec![[None; 3]; W * 2], dates: vec![None; W * 2] };
            let f = (0..=(4.0 * at.off) as u32).map(|i| l.best((at.from - at.off + i as f32 / 2.0).max(0.0))).max_by(|a, b| good(a).cmp(&good(b)).then(a.score.total_cmp(&b.score)))?;
            Some((top, l, f))
        };
        let better = |a: &(usize, Look, Found), b: &(usize, Look, Found)| good(&a.2).cmp(&good(&b.2)).then(a.2.score.total_cmp(&b.2.score));
        // Whole rows, then the halves beside the best one.
        let mut best = (at.top - at.up..=(at.top + at.up).min(most)).step_by(if at.up > 1 { 2 } else { 1 }).filter_map(&mut look).max_by(better)?;
        if at.up > 1 { let top = best.0; for t in [top - 1, (top + 1).min(most)] { if let Some(o) = look(t) && better(&o, &best).is_gt() { best = o; } } }
        let (top, mut l, f) = best;
        let lies = Lies { from: f.from, off: 1.0, top, up: at.up.min(1), ..at };
        if good(&f) { return Some(((f.x, f.y, f.z), lies)) }
        *missed = Missed { ground: row(top).iter().sum::<f32>() / W as f32, numbers: f.numbers, worst: f.worst, date: f.score - f.numbers };
        let (x, y, far) = near.filter(|n| n.2 <= FAR)?;
        let span = |v: f64| (v - far).ceil() as i64..=(v + far).floor() as i64;
        let mut all = vec![];
        for i in span(x) { for j in span(y) { let (sum, n, worst, behind) = l.written(f.from, i, j); all.push((sum / n, n, worst, i as f64, j as f64, behind)); } }
        let best = all.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        // Which of two spots close to each other it is matters little.
        let next = all.iter().filter(|o| (o.3 - best.3).hypot(o.4 - best.4) > CLOSE).map(|o| o.0).fold(-1.0, f32::max);
        // One digit that differs is a small part of all.
        (best.0 >= NEAR_LINE && best.2 >= NEAR_SIGN && best.5 <= BEHIND && (best.0 - next) * best.1 >= NEAR_LEAD).then_some(((best.3, best.4, f.z.filter(|_| (f.x, f.y) == (best.3, best.4))), lies))
    }
}

/// The mean of the last pictures of a line that could not be read: while he looks around, what is printed stays and the ground behind it moves. Of 98 photos
/// brighter than 150 with a line laid over them 28 were read alone, 46 as the mean of four and 60 of eight, none wrong. While he walks the numbers change,
/// and it seldom helps.
#[derive(Default)]
pub struct Mean { sum: Vec<u16>, n: u16, at: u64 }
/// After so many it is tried, and after so many it begins anew, for what is read twice shall come from other pictures. So long may be between two, in milliseconds.
const TRIED: u16 = 4;
const ANEW: u16 = 8;
const APART: u64 = 1000;
impl Mean {
    pub fn clear(&mut self) { self.sum.clear(); self.n = 0; }
    pub fn add(&mut self, now: u64, gray: &[u8]) -> Option<Vec<u8>> {
        if now > self.at + APART || self.n == ANEW || self.sum.len() != gray.len() { self.clear(); self.sum.resize(gray.len(), 0); }
        self.at = now;
        for (s, g) in self.sum.iter_mut().zip(gray) { *s += *g as u16; }
        self.n += 1;
        (self.n % TRIED == 0).then(|| self.sum.iter().map(|s| ((s + self.n / 2) / self.n) as u8).collect())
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

/// How high he is by what is printed. One reading alone may have a wrong digit, so it counts once the next one agrees with it.
#[derive(Default)]
pub struct Height { at: Option<(u64, f64)>, before: Option<(u64, f64)> }
/// How fast anything goes up or down, in metres a second, and what that may be off; and so long the last one holds, in milliseconds.
const FALLS: f64 = 40.0;
const HIGHER: f64 = 2.0;
const KEEPS: u64 = 5000;
impl Height {
    pub fn read(&mut self, now: u64, z: f64) {
        let agrees = |b: (u64, f64)| now > b.0 && now < b.0 + KEEPS && (z - b.1).abs() <= FALLS * (now - b.0) as f64 / 1000.0 + HIGHER;
        // The longer ago, the more would agree.
        let near = |b: (u64, f64)| now < b.0 + LASTS && agrees(b);
        if self.before.is_some_and(near) || self.at.is_some_and(|a| near(a) && (z - a.1).abs() <= HIGHER) { self.at = Some((now, z)); }
        self.before = Some((now, z));
    }
    pub fn at(&self, now: u64) -> Option<f64> { self.at.filter(|a| now < a.0 + KEEPS).map(|a| a.1) }
}

/// What became of what was printed, for the log: how else could be seen how well that works in a game? Numbers only.
#[derive(Default)]
pub struct Tally { taken: u32, unread: u32, missed: Missed, not: [(u32, u64); 4], sum: f64, most: f64, both: u32, since: u64 }
const WHY: [&str; 4] = ["nothing to compare it with yet", "one digit changed", "too far away", "the minimap is elsewhere"];
/// In milliseconds: how often it is summed up, and how often the same reason is given.
const SUMS: u64 = 60_000;
const GIVES: u64 = 10_000;

impl Tally {
    pub fn unread(&mut self, missed: Missed) { (self.unread, self.missed) = (self.unread + 1, missed); }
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
        let m = old.missed;
        let last = if old.unread > 0 { format!("; the last unreadable: ground {:.0}, numbers {:.2}, least {:.2}, date {:.2}", m.ground, m.numbers, m.worst, m.date) } else { String::new() };
        Some(format!("printed for {} s: {} taken, {} unreadable, not taken: {}{both}{last}", now.saturating_sub(old.since) / 1000, old.taken, old.unread, if not.is_empty() { "0".into() } else { not.join(", ") }))
    }
}

/// The line up to here: where it goes on, how alike its signs are, all together, how many there are, the least alike, and the least lead; and the last number.
#[derive(Clone, Copy)]
struct Part { x: f32, sum: f32, n: u32, worst: f32, lead: f32, value: i64 }
impl Part { fn add(&mut self, s: f32, step: f32) { (self.sum, self.n, self.worst, self.x) = (self.sum + s, self.n + 1, self.worst.min(s), self.x + step); } }
struct Found { score: f32, numbers: f32, worst: f32, lead: f32, x: f64, y: f64, z: Option<f64>, from: f32 }
/// `flat`: as `flatten` makes it; `ground`: how bright it is along the line. What was compared once is kept, for every half pixel.
struct Look<'a> { line: &'a Line, shapes: &'a [Option<[Vec<f32>; 13]>; GROUNDS.len()], flat: &'a [f32], ground: &'a [f32], top: usize, dated: bool, digits: Vec<Option<[f32; 10]>>, best: Vec<Option<(i64, f32, f32)>>, signs: Vec<[Option<f32>; 3]>, dates: Vec<Option<f32>> }

impl Look<'_> {
    /// How alike what is there is to each of these signs, which are equally wide. What is cut out for one is so for all.
    fn alike<const N: usize>(&self, x: f32, first: usize) -> [f32; N] {
        let w = wide(first);
        let (i, f) = (x.floor() as usize, x.fract());
        if x < 0.0 || i + w + 1 > W { return [0.0; N] }
        let Some(shapes) = &self.shapes[on(self.ground[i + w / 2])] else { return [0.0; N] };
        let mut there = [0f32; WIDE[0] * HIGH];
        let there = &mut there[..w * HIGH];
        for (r, to) in there.chunks_exact_mut(w).enumerate() {
            let from = &self.flat[(self.top + r) * W + i..][..w + 1];
            for (c, to) in to.iter_mut().enumerate() { *to = from[c] * (1.0 - f) + from[c + 1] * f; }
        }
        let (sums, squares) = there.iter().fold((0.0, 0.0), |s, v| (s.0 + v, s.1 + v * v));
        let much = (squares - sums * sums / there.len() as f32).max(0.0).sqrt().max(2.5);
        std::array::from_fn(|k| there.iter().zip(&shapes[first + k]).map(|(v, s)| v * s).sum::<f32>() / much)
    }
    fn digits(&mut self, x: f32) -> [f32; 10] {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.digits.len() { return [0.0; 10] }
        if self.digits[q].is_none() { self.digits[q] = Some(self.alike(q as f32 / 2.0, 0)); }
        self.digits[q].unwrap_or_default()
    }
    /// The digit there, how alike it is, and how much more than the next.
    fn digit(&mut self, x: f32) -> (i64, f32, f32) {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.best.len() { return (0, 0.0, 0.0) }
        if let Some(b) = self.best[q] { return b }
        let all = self.digits(x);
        let best = (1..10).fold(0, |b, i| if all[i] > all[b] { i } else { b });
        let b = (best as i64, all[best], all[best] - (0..10).filter(|i| *i != best).map(|i| all[i]).fold(-1.0, f32::max));
        self.best[q] = Some(b);
        b
    }
    fn sign(&mut self, x: f32, sign: usize) -> f32 {
        let q = (x * 2.0).round().max(0.0) as usize;
        if q >= self.signs.len() { return 0.0 }
        if self.signs[q][sign - MINUS].is_none() { self.signs[q][sign - MINUS] = Some(self.alike::<1>(q as f32 / 2.0, sign)[0]); }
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
        let mut best = Found { score: -9.0, numbers: 0.0, worst: 0.0, lead: 0.0, x: 0.0, y: 0.0, z: None, from };
        let begin = Part { x: from, sum: 0.0, n: 0, worst: 1.0, lead: 1.0, value: 0 };
        for (a, b) in self.numbers(begin, 5, true).into_iter().flat_map(|a| self.numbers(a, 5, true).into_iter().map(move |b| (a, b))).collect::<Vec<_>>() {
            // The third number is judged by itself.
            for c in self.numbers(Part { worst: 1.0, lead: 1.0, ..b }, 4, false) {
                let numbers = c.sum / c.n as f32;
                let score = if self.dated { numbers + self.date(c.x + l.gap) } else { c.sum - NOTHING * c.n as f32 };
                if score > best.score { best = Found { score, numbers, worst: b.worst, lead: b.lead, x: a.value as f64, y: b.value as f64, z: (c.worst >= SIGN && c.lead >= LEAD).then_some(c.value as f64), from }; }
            }
        }
        best
    }
    /// What the next number may be: with a "-" or without, and of one digit up to so many; behind it a "," or not.
    fn numbers(&mut self, before: Part, most: usize, comma: bool) -> Vec<Part> {
        let l = self.line;
        let mut all = vec![];
        for minus in [false, true] {
            let mut p = Part { value: 0, ..before };
            if minus { p.add(self.sign(p.x, MINUS), l.minus); }
            let mut first = 1;
            for i in 0..most {
                let (d, s, ahead) = self.digit(p.x);
                p.add(s, l.digit);
                p.lead = p.lead.min(ahead);
                p.value = p.value * 10 + d;
                if i == 0 { first = d; }
                let mut q = p;
                // No number begins with a 0.
                if i > 0 && first == 0 { q.add(-1.0, 0.0); }
                if comma { q.add(self.sign(q.x, COMMA), l.comma); }
                if minus { q.value = -q.value; }
                all.push(q);
            }
        }
        all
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

/// The signs as they look after `flatten`, each around zero and of length one: HIGH rows of so many pixels as `wide` says; on each of `GROUNDS`
/// once one is met, for they take long to make. `ink`: each sign with others beside it, and the same with their edge.
pub struct Shapes { ink: [Vec<[Vec<f32>; 2]>; 13], on: [Option<[Vec<f32>; 13]>; GROUNDS.len()], /// Of the last line that could not be read, for the log.
    pub missed: Missed }
/// How bright the ground was, how alike the numbers were, the least of their signs, and the date.
#[derive(Clone, Copy, Default)]
pub struct Missed { ground: f32, numbers: f32, worst: f32, date: f32 }
const GROUNDS: [f32; 6] = [60.0, 125.0, 155.0, 180.0, 205.0, 235.0];
fn on(ground: f32) -> usize { GROUNDS.windows(2).take_while(|g| ground > (g[0] + g[1]) / 2.0).count() }
fn wide(sign: usize) -> usize { WIDE[sign.saturating_sub(9).min(3)] }

/// So much is drawn around a sign, for what stands beside it changes how bright its ground is; as a line has them.
const TILE: usize = 44;
const LEFT: usize = 16;
const EDGE: f32 = 1.3;
const BESIDE: [(usize, usize); 6] = [(0, 1), (2, 3), (3, 7), (5, 8), (6, 9), (8, 4)];

impl Line {
    pub fn shapes(&self) -> Shapes {
        // The sign, and the sign with its edge.
        let both = |sign: usize, x: f32| [0.0, self.edge.0].map(|wider| self.ink(sign, x, wider));
        let left = BESIDE.map(|b| both(b.0, -self.digit));
        // What follows is drawn once for each width there is.
        let right = [self.digit, self.minus, self.comma, self.colon].map(|step| BESIDE.map(|b| both(b.1, step)));
        let ink = std::array::from_fn(|sign| {
            let me = both(sign, 0.0);
            let right = &right[sign.saturating_sub(MINUS - 1)];
            left.iter().zip(right).map(|(l, r)| std::array::from_fn(|k| (0..TILE * H).map(|i| me[k][i].max(l[k][i]).max(r[k][i])).collect())).collect()
        });
        Shapes { ink, on: Default::default(), missed: Missed::default() }
    }
    /// How bright that ground is with so much of the sign and of the sign with its edge on it.
    fn over(&self, ground: f32, ink: f32, wider: f32) -> f32 { ground + (self.fill.0 - self.fill.1 * ground) * ink - self.edge.1 * ground * (wider - ink) }
    /// How much of each pixel is covered, by strokes so much wider.
    fn ink(&self, sign: usize, x: f32, wider: f32) -> Vec<f32> {
        let mut all = vec![0f32; TILE * H];
        for s in self.signs[sign] {
            let (half, points) = match s {
                Stroke::Line(half, p) => (half + wider, p.to_vec()),
                Stroke::Arc(half, [cx, cy, rx, ry, a, b]) => (half + wider, (0..=24).map(|i| { let t = (a + (b - a) * i as f32 / 24.0).to_radians(); [cx + rx * t.cos(), cy + ry * t.sin()] }).collect()),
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

impl Shapes {
    fn make(&mut self, line: &Line, on: usize) {
        let ink = &self.ink;
        self.on[on].get_or_insert_with(|| std::array::from_fn(|sign| {
            let w = wide(sign);
            let mut all = vec![0.0; w * HIGH];
            for [ink, wider] in &ink[sign] {
                let flat = flatten(&ink.iter().zip(wider).map(|(i, w)| line.over(GROUNDS[on], *i, *w)).collect::<Vec<_>>(), TILE);
                for (i, v) in all.iter_mut().enumerate() { *v += flat[(7 + i / w) * TILE + LEFT + i % w]; }
            }
            let middle = all.iter().sum::<f32>() / all.len() as f32;
            let long = all.iter().map(|v| (v - middle) * (v - middle)).sum::<f32>().sqrt();
            all.iter().map(|v| (v - middle) / long).collect()
        }));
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
    fn line() -> Line { Line { corner: Corner::BottomLeft, x: 0.0, y: -35.0, from: 40.5, top: 11, phone: (37.5, 5), signs: signs::SIGNS, digit: 12.9, minus: 8.2, comma: 6.4, colon: 6.2, space: 4.0, gap: 15.5, fill: (55.0, 0.29), edge: (1.0, 0.095) } }
    /// A picture with that text in it, `scale` times as wide as the game prints it.
    fn printed(numbers: &str, scale: f32) -> Vec<u8> { printed_on(60.0, numbers, scale) }
    fn printed_on(ground: f32, numbers: &str, scale: f32) -> Vec<u8> {
        let l = line();
        let mut all = vec![(0f32, 0f32); W * H];
        let mut x = l.from;
        for c in format!("{numbers}|2026-05-14 15:35:08").bytes() {
            let (sign, step) = match c {
                b'-' => (MINUS, l.minus), b',' => (COMMA, l.comma), b':' => (COLON, l.colon),
                b'|' => { x += l.gap * scale; continue }
                b' ' => { x += l.space * scale; continue }
                d => ((d - b'0') as usize, l.digit),
            };
            let (ink, wider) = (l.ink(sign, x.fract(), 0.0), l.ink(sign, x.fract(), l.edge.0));
            for r in 7..H { for i in 0..TILE {
                let Some(p) = (x as usize + i).checked_sub(LEFT).and_then(|c| all.get_mut((l.top + r - 7) * W + c)) else { continue };
                *p = (p.0.max(ink[r * TILE + i]), p.1.max(wider[r * TILE + i]));
            } }
            x += step * scale;
        }
        all.into_iter().map(|(i, w)| l.over(ground, i, w).clamp(0.0, 255.0) as u8).collect()
    }
    /// For playing pictures of a minimap alone to a plugin, as players' examples are: `LINES="11631,-3960,108;…" OUT=<folder>` writes each line as the game
    /// prints it, SIZE in grey, as 0.gray, 1.gray, …
    #[test]
    #[ignore]
    fn lines_for_pictures_without_one() {
        let (Ok(lines), Ok(out)) = (std::env::var("LINES"), std::env::var("OUT")) else { return };
        for (i, l) in lines.split(';').enumerate() { std::fs::write(format!("{out}/{i}.gray"), printed(l, 1.0)).unwrap(); }
    }
    #[test]
    fn it_reads_what_is_printed_and_nothing_else() {
        let (l, mut shapes) = (line(), line().shapes());
        let (mut alone, mut near, mut heights) = (0, 0, 0);
        for i in 0..40i64 {
            let (x, y) = (i * 7919 % 6001 - 3000, i * 104729 % 5003 - 2500);
            let high = i * 13 % 300 - 60;
            let (text, at) = (format!("{x},{y},{high}"), (x as f64, y as f64));
            let g = printed(&text, 1.0);
            // It may refuse: a 0 is much like a 9.
            for (n, r) in [(&mut alone, l.read(&mut shapes, &g, None)), (&mut near, l.read(&mut shapes, &g, Some((at.0 + 9.0, at.1 - 7.0, 20.0))))] {
                assert!(r.is_none_or(|r| (r.0, r.1) == at && r.2.is_none_or(|z| z == high as f64)), "{text} is read as {r:?}");
                heights += r.is_some_and(|r| r.2.is_some()) as i32;
                *n += r.is_some() as i32;
            }
            assert_eq!(l.read(&mut shapes, &printed(&text, 1.25), Some((at.0, at.1, 20.0))), None, "{text}, larger");
        }
        assert!(alone >= 20 && near >= alone, "{alone} and {near} of 40 are read");
        assert!(heights * 3 >= (alone + near) * 2, "{heights} heights with {} places", alone + near);
        assert_eq!(l.read(&mut shapes, &vec![60; W * H], Some((-1246.0, 656.0, 20.0))), None);
        // Known to be far from there: what is printed counts, not what was expected.
        assert_eq!(l.read(&mut shapes, &printed("-1246,656,108", 1.0), Some((-1200.0, 600.0, 20.0))), Some((-1246.0, 656.0, Some(108.0))));
    }
    /// The ground moves on by a few pixels with each picture, and is as rough as the print is strong.
    #[test]
    fn the_mean_of_several_shows_what_one_does_not() {
        let (l, mut shapes) = (line(), line().shapes());
        let (mut alone, mut together) = (0, 0);
        for i in 0..12i64 {
            let (x, y) = (i * 7919 % 6001 - 3000, i * 104729 % 5003 - 2500);
            let clean = printed_on(170.0, &format!("{x},{y},{}", i * 13 % 300 - 60), 1.0);
            let mut m = Mean::default();
            for k in 0..8u64 {
                let one: Vec<u8> = clean.iter().enumerate().map(|(j, g)| { let (c, r) = ((j % W) as u64 + 37 * k, (j / W) as u64); let rough = ((c / 3 * 2654435761 ^ (r / 3 + 11) * 40503 ^ i as u64 * 97) % 27) as i32 - 13; (*g as i32 + rough).clamp(0, 255) as u8 }).collect();
                let right = |r: Option<(f64, f64, Option<f64>)>| { assert!(r.is_none_or(|r| (r.0, r.1) == (x as f64, y as f64)), "{x},{y} is read as {r:?}"); r.is_some() as i32 };
                if k == 0 { alone += right(l.read(&mut shapes, &one, None)); }
                if let Some(g) = m.add(k * 250, &one) && k == 7 { together += right(l.read(&mut shapes, &g, None)); }
            }
        }
        assert!(together >= alone + 4, "{alone} alone, {together} together");
        // What is older than a moment has no part in it.
        let mut m = Mean::default();
        assert!((0..8).all(|k| m.add(k * 2000, &[9; 4]).is_none()));
    }
    /// Where nothing is left of the signs but their edge, and where they are darker than the ground.
    #[test]
    fn it_reads_on_bright_ground_too() {
        let (l, mut shapes) = (line(), line().shapes());
        for ground in [20.0, 90.0, 140.0, 165.0, 190.0, 215.0, 250.0] {
            let mut n = 0;
            for i in 0..12i64 {
                let (x, y) = (i * 7919 % 6001 - 3000, i * 104729 % 5003 - 2500);
                let r = l.read(&mut shapes, &printed_on(ground, &format!("{x},{y},{}", i * 13 % 300 - 60), 1.0), None);
                assert!(r.is_none_or(|r| (r.0, r.1) == (x as f64, y as f64)), "{x},{y} on {ground} is read as {r:?}");
                n += r.is_some() as i32;
            }
            assert!(n >= 6, "{n} of 12 on {ground}");
            assert_eq!(l.read(&mut shapes, &vec![ground as u8; W * H], None), None);
        }
    }
    #[test]
    fn a_phone_has_no_date_and_the_line_lies_elsewhere() {
        let (l, mut shapes) = (line(), line().shapes());
        let mut n = 0;
        for i in 0..40i64 {
            let (x, y, high) = (i * 7919 % 6001 - 3000, i * 104729 % 5003 - 2500, i * 13 % 300 - 60);
            let text = format!("{x},{y},{high}");
            let mut g = printed(&text, 1.0);
            // Neither the date nor anything of it, and all of it 3 pixels nearer and 4 higher.
            let end = l.from + text.bytes().map(|c| match c { b'-' => l.minus, b',' => l.comma, _ => l.digit }).sum::<f32>() + 4.0;
            for r in g.chunks_mut(W) { r[end as usize..].fill(60); r.rotate_left(3); }
            g.rotate_left(4 * W);
            let r = l.read_about(&mut shapes, &g, None, l.about());
            assert!(r.is_none_or(|r| (r.0.0, r.0.1) == (x as f64, y as f64) && r.0.2.is_none_or(|z| z == high as f64) && (r.1.from - l.from + 3.0).abs() <= 1.0 && r.1.top.abs_diff(2 * (l.top - 4)) <= 1), "{text} is read as {r:?}");
            n += r.is_some() as i32;
        }
        assert!(n >= 20, "{n} of 40 are read");
        assert_eq!(l.read_about(&mut shapes, &vec![60; W * H], None, l.about()), None);
    }
    #[test]
    fn a_height_counts_with_the_second_that_agrees() {
        let mut h = Height::default();
        h.read(1000, 108.0);
        assert_eq!(h.at(1000), None);
        h.read(2000, 109.0);
        assert_eq!(h.at(2000), Some(109.0));
        h.read(3000, 189.0);
        assert_eq!(h.at(3000), Some(109.0), "a digit is wrong");
        h.read(4000, 110.0);
        h.read(5000, 111.0);
        assert_eq!((h.at(5000), h.at(11_000)), (Some(111.0), None));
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
        t.unread(Missed { ground: 173.0, numbers: 0.62, worst: 0.3, date: 0.1 });
        t.both(3.0);
        assert_eq!(t.sum(61_000, false).as_deref(), Some("printed for 60 s: 1 taken, 1 unreadable, not taken: 2 too far away; 1 times with the minimap, 3.0 m apart, 3 at most; the last unreadable: ground 173, numbers 0.62, least 0.30, date 0.10"));
        assert_eq!(t.sum(62_000, true), None, "nothing new");
    }
}
