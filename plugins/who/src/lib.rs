//! The number of the player, which every game prints into a corner of the picture: whose record holds. Each game has a font of its own and
//! anything may be behind it, so a small net reads it, made of lines set in many fonts over pieces of game pictures; none of the
//! lines came from a game; tools/who makes it. What it is not sure of is not told: a wrong number would show him an empty record.
use buoy::{Area, Corner, Cut, capture, keeping, log, store, timer};

/// `x`: from the corner to the near end of a strip that holds the number and the sign before it and is `WIDE` long; `y`: from the lower edge
/// to the middle of the digits; both in pixels of a picture 1080 high. `long`: how many digits it has.
pub struct Who { pub corner: Corner, pub x: f32, pub y: f32, pub long: usize }

pub const WIDE: usize = 208;
const HIGH: usize = 32;
/// The strip is higher than a line, for on some screens it lies a few pixels off.
pub const SIZE: (u32, u32) = (WIDE as u32, 40);
/// The least that the net has to give each digit. See `SAME` for the rest of the caution.
const SURE: f32 = 0.97;
/// So often in a row the same has to be read, a while apart, with whatever is behind it moving on.
const SAME: u32 = 4;

impl Who {
    pub fn area(&self) -> Area {
        let right = matches!(self.corner, Corner::TopRight | Corner::Right | Corner::BottomRight);
        Area { origin: self.corner, x: if right { -self.x - SIZE.0 as f32 } else { self.x } / 1080.0, y: -(self.y + SIZE.1 as f32 / 2.0).max(SIZE.1 as f32) / 1080.0, w: SIZE.0 as f32 / 1080.0, h: SIZE.1 as f32 / 1080.0 }
    }
}

/// Height and width of the kernel, how far it steps, how much is added around, and how many there are.
struct Layer { k: (usize, usize), step: (usize, usize), pad: (usize, usize), out: usize }
const LAYERS: [Layer; 6] = [
    Layer { k: (5, 5), step: (2, 1), pad: (2, 2), out: 12 }, Layer { k: (3, 3), step: (2, 2), pad: (1, 1), out: 20 }, Layer { k: (3, 3), step: (2, 1), pad: (1, 1), out: 32 },
    Layer { k: (4, 5), step: (1, 1), pad: (0, 2), out: 48 }, Layer { k: (1, 5), step: (1, 1), pad: (0, 2), out: 48 }, Layer { k: (1, 1), step: (1, 1), pad: (0, 0), out: 12 },
];
/// For each layer: for each kernel its scale and its offset as f32, then all weights as i8.
const NET: &[u8] = include_bytes!("who.bin");
/// What the net says of a place: nothing, a digit from 1 on, or another sign.
const OTHER: usize = 11;

/// The digits of a strip of `SIZE`, one byte a pixel, if there are `long` after another sign and each of them is certain.
pub fn read(gray: &[u8], long: usize) -> Option<String> {
    let rows = SIZE.1 as usize - HIGH;
    let best = (0..=rows).step_by(4).filter_map(|y| pick(&run(&gray[y * WIDE..(y + HIGH) * WIDE]), long)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    (best.0 >= SURE).then_some(best.1)
}

fn run(gray: &[u8]) -> Vec<f32> {
    let n = gray.len() as f32;
    let mean = gray.iter().map(|v| *v as f32).sum::<f32>() / n;
    let off = (gray.iter().map(|v| (*v as f32 - mean).powi(2)).sum::<f32>() / (n - 1.0)).sqrt();
    let mut x: Vec<f32> = gray.iter().map(|v| (*v as f32 - mean) / (off + 0.02 * 255.0)).collect();
    let (mut c, mut h, mut w, mut at) = (1, HIGH, WIDE, 0);
    for (i, l) in LAYERS.iter().enumerate() {
        let float = |n: usize| f32::from_le_bytes(NET[at + 4 * n..at + 4 * n + 4].try_into().unwrap());
        let (from, each) = (at + 8 * l.out, c * l.k.0 * l.k.1);
        let (oh, ow) = ((h + 2 * l.pad.0 - l.k.0) / l.step.0 + 1, (w + 2 * l.pad.1 - l.k.1) / l.step.1 + 1);
        let mut o = vec![0f32; l.out * oh * ow];
        for (n, to) in o.chunks_exact_mut(oh * ow).enumerate() {
            let (scale, plus) = (float(2 * n), float(2 * n + 1));
            let weights = &NET[from + n * each..from + (n + 1) * each];
            for (m, v) in weights.iter().enumerate() {
                let (v, ch, ky, kx) = (*v as i8 as f32 * scale, m / (l.k.0 * l.k.1), m / l.k.1 % l.k.0, m % l.k.1);
                if v == 0.0 { continue }
                for y in 0..oh {
                    let Some(sy) = (y * l.step.0 + ky).checked_sub(l.pad.0).filter(|y| *y < h) else { continue };
                    let row = &x[(ch * h + sy) * w..(ch * h + sy + 1) * w];
                    for (t, s) in to[y * ow..(y + 1) * ow].iter_mut().enumerate() {
                        if let Some(p) = (t * l.step.1 + kx).checked_sub(l.pad.1).and_then(|p| row.get(p)) { *s += p * v; }
                    }
                }
            }
            for s in to { *s += plus; if i + 1 < LAYERS.len() { *s = s.max(0.0); } }
        }
        at = from + l.out * each;
        (x, c, h, w) = (o, l.out, oh, ow);
    }
    x
}

/// Along the strip the likeliest sign at each place; one that goes on is one.
fn pick(x: &[f32], long: usize) -> Option<(f32, String)> {
    let w = x.len() / 12;
    let (mut signs, mut last): (Vec<(usize, f32)>, usize) = (vec![], 0);
    for t in 0..w {
        let of = |c: usize| x[c * w + t];
        let c = (0..12).max_by(|a, b| of(*a).total_cmp(&of(*b))).unwrap();
        let p = 1.0 / (0..12).map(|o| (of(o) - of(c)).exp()).sum::<f32>();
        match signs.last_mut() { Some(s) if c == last && c > 0 => s.1 = s.1.max(p), _ if c > 0 => signs.push((c, p)), _ => {} }
        last = c;
    }
    signs.split(|s| s.0 == OTHER).skip(1).filter(|d| d.len() == long)
        .map(|d| (d.iter().fold(1.0, |a: f32, s| a.min(s.1)), d.iter().map(|s| (b'0' + s.0 as u8 - 1) as char).collect())).max_by(|a: &(f32, String), b| a.0.total_cmp(&b.0))
}

/// In the names of what is kept in the store: what was read while nobody knew who plays.
pub const WAITS: &str = "waits";
const FIRST: &str = "a1";
/// There has been another account than the first.
const SEVERAL: &str = "several";
/// Under which name something is kept of this account. What was there before accounts were told apart is that of the first.
pub fn own(key: &str, account: &str) -> String { if account == FIRST { key.into() } else { format!("{account}-{key}") } }
/// Whether nobody else has played here yet, as far as is known.
pub fn alone(account: &str) -> bool { account == FIRST && store::get(SEVERAL).is_none() }
/// Another one plays.
pub fn several() { if let Err(e) = store::set(SEVERAL, Some(b"1")) { log(&format!("{SEVERAL}: {e}")); } }

/// Looks for the number at one of these places while the game is played, and tells the host whose record holds. The plugin that has one calls
/// `on` when it sees the game and no longer does, and `look` when its timer `TIMER` is there.
/// `sure`: the last that was read so often that the host knows him by it; `last`: what was read last.
pub struct Reader { at: &'static [Who], last: String, sure: String, times: u32, next: usize }
pub const TIMER: &str = "who";

impl Reader {
    pub fn new(at: &'static [Who]) -> Reader {
        // Before anybody looks: no picture for the log ever shows the number.
        if !at.is_empty() { capture::private(&at.iter().map(Who::area).collect::<Vec<_>>()); }
        Reader { at, last: String::new(), sure: String::new(), times: 0, next: 0 }
    }
    pub fn on(&mut self, on: bool) {
        if self.at.is_empty() { return }
        // Between two times that he is seen he may have changed the account.
        self.times = 0;
        if on { keeping::account(""); timer::after(TIMER, 1000) } else { timer::cancel(TIMER) }
    }
    /// Whether the number was another one when it was read last than that of the last one who was sure to play.
    pub fn other(&self) -> bool { !self.sure.is_empty() && self.last != self.sure }
    /// Whether it is another number than before: from here on somebody else may play.
    pub fn look(&mut self) -> bool {
        let Some(who) = self.at.get(self.next) else { return false };
        let read = capture::look(who.area()).and_then(|f| { let (w, h) = f.size(); read(&f.read(Cut { x: 0, y: 0, w, h }, SIZE, capture::Format::Gray8), who.long) });
        let other = read.as_ref().is_some_and(|r| !self.last.is_empty() && *r != self.last);
        // Where nobody is sure yet the host knows that already, and told again it would take what was marked since he entered for that of an earlier visit.
        if other && buoy::playing().1 { keeping::account(""); }
        let (tell, ms) = self.add(read);
        if tell { keeping::account(&self.last); }
        timer::after(TIMER, ms);
        other
    }
    /// Whether the host is to be told now, and when to look again.
    fn add(&mut self, read: Option<String>) -> (bool, u32) {
        let Some(read) = read else {
            if self.times == 0 { self.next = (self.next + 1) % self.at.len(); }
            return (false, if self.times > SAME { 20_000 } else { 3000 })
        };
        if read == self.last { self.times += 1 } else { (self.last, self.times) = (read, 1) }
        // The host wants to hear it twice.
        if self.times > SAME { self.sure.clone_from(&self.last); }
        (self.times >= SAME, if self.times > SAME { 20_000 } else { 1500 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wrong_reading_is_never_told() {
        let mut r = Reader { at: &[Who { corner: Corner::BottomLeft, x: 0.0, y: 20.0, long: 9 }], last: String::new(), sure: String::new(), times: 0, next: 0 };
        let mut told = vec![];
        for n in [1, 1, 1, 7, 1, 1, 1, 1, 1, 7, 1, 1, 1, 1] { if r.add(Some(n.to_string())).0 { told.push(r.last.clone()); } }
        assert_eq!(told, ["1", "1", "1"]);
    }
    /// What the game shows of somebody whose number was read once must not go to the one before, even if he is never read again.
    #[test]
    fn another_number_is_another_one_until_he_is_sure() {
        let mut r = Reader { at: &[Who { corner: Corner::BottomLeft, x: 0.0, y: 20.0, long: 9 }], last: String::new(), sure: String::new(), times: 0, next: 0 };
        let mut other = |n: &str| { r.add(Some(n.into())); r.other() };
        assert!((0..6).all(|_| !other("1")));
        assert_eq!([other("7"), other("1")], [true, false], "misread");
        assert_eq!([0; 6].map(|_| other("2")), [true, true, true, true, false, false]);
    }
}
