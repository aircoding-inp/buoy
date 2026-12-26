//! Which way the minimap is turned. The player chooses in the game's settings whether it stays north up or turns with him.
//! All of it turns, but for the arrow and the signs: around the point that the arrow turns around, which is not quite the middle
//! of its rim. The four letters on the rim turn along, and only that of the north has wings.
use crate::arrow::outside;
use buoy::{Cut, capture::{Format, Frame}};

/// The square around the minimap in which the whole rim lies however it is turned, in pixels of a picture 1440 high; in it the
/// point that all turns around, and the letters seen from there while the north is up: that of the north, east, south and west.
pub const SIDE: u32 = 260;
const PIVOT: (f32, f32) = (128.74, 130.48);
const LETTERS: [(f32, f32); 4] = [(1.06, -106.98), (107.06, -0.98), (1.06, 105.02), (-104.94, -0.98)];
/// The rim is unrolled: so many steps around, and these distances from the pivot.
const STEPS: usize = 720;
const NEAR: usize = 91;
const FAR: usize = 129;
/// How many steps a letter reaches to each side.
const WIDE: usize = STEPS / 24;
/// Around the middle of a letter: a dark disc, in it the letter itself, which is not compared, and a pale ring.
const LETTER: f32 = 7.5;
const DISC: f32 = 11.2;
const RING: f32 = 13.5;
/// What sticks out of the ring, while the letter is at the top.
const TIP: [(f32, f32); 3] = [(0.0, -19.3), (5.5, -12.0), (-5.5, -12.0)];
const WINGS: [(f32, f32); 13] = [
    (0.0, -21.7), (8.2, -11.7), (11.5, -7.4), (16.0, -3.0), (20.5, 0.0), (15.0, 2.6), (11.0, 6.5),
    (-11.0, 6.5), (-15.0, 2.6), (-20.5, 0.0), (-16.0, -3.0), (-11.5, -7.4), (-8.2, -11.7),
];

/// How far the wings may differ from the ring, as a part of what ring and disc do. Measured: 0.02 in 99 of 100 pictures, and 0.19 or
/// more where there are none; in a picture made smaller it can be 0.15, and then all four are tried.
const WINGED: f32 = 0.1;

/// The cells of one letter while the north is up: which line of the unrolled rim, which step around, and how pale.
struct Drawing { cells: Vec<(usize, usize, f32)>, sum: f32, spread: f32 }
/// What the rim tells. `turn`: the direction on the map that points up, in degrees clockwise from north. If the wings of the north
/// are not `clear`, because a sign lies on them, it may be off by quarters. `sure`: how much the rim looks like itself, 1 is the same.
pub struct Turned { pub turn: f32, pub clear: bool, pub sure: f32 }

/// The four letters by their rings and tips, which are alike; and for each the cells where the wings of the north would be.
pub struct Rim { letters: [Drawing; 4], wings: [Vec<(usize, usize)>; 4] }

fn around(step: usize) -> (f32, f32) { (step as f32 * std::f32::consts::TAU / STEPS as f32).sin_cos() }

/// The cells around a letter, each with its place seen from the letter's middle, as if it were the one at the top.
fn cells(letter: usize) -> impl Iterator<Item = ((usize, usize), (f32, f32))> {
    let (at, quarter) = (LETTERS[letter], letter * STEPS / 4);
    (0..FAR - NEAR).flat_map(move |line| (0..=2 * WIDE).map(move |n| (line, (quarter + STEPS + n - WIDE) % STEPS))).map(move |(line, step)| {
        let ((s, c), r) = (around(step), (NEAR + line) as f32);
        let (x, y) = (r * s - at.0, -r * c - at.1);
        ((line, step), [(x, y), (y, -x), (-x, -y), (-y, x)][letter])
    })
}

impl Drawing {
    fn new(letter: usize) -> Drawing {
        let cells: Vec<_> = cells(letter).filter_map(|((line, step), (x, y))| {
            let away = x.hypot(y);
            // Nothing shines through a letter, so all of it counts, and nothing beside it.
            (away >= LETTER && (away - RING).min(outside(&TIP, x, y)) < -0.5).then_some((line, step, (away - DISC + 0.5).clamp(0.0, 1.0)))
        }).collect();
        let sum = cells.iter().map(|c| c.2).sum::<f32>();
        let spread = cells.iter().map(|c| c.2 * c.2).sum::<f32>() - sum * sum / cells.len() as f32;
        Drawing { cells, sum, spread }
    }
    /// How much it looks like this letter if all is turned by so many steps.
    fn like(&self, rim: &[f32], by: usize) -> f32 {
        let (mut b, mut bb, mut ab) = (0.0, 0.0, 0.0);
        for &(line, step, a) in &self.cells { let v = rim[line * STEPS + (step + by) % STEPS]; b += v; bb += v * v; ab += a * v; }
        let n = self.cells.len() as f32;
        (ab - self.sum * b / n) / (self.spread * (bb - b * b / n) + 1.0).sqrt()
    }
}

impl Rim {
    pub fn new() -> Rim { 
        let wings = |l| cells(l).filter(|(_, (x, y))| outside(&WINGS, *x, *y) < -1.0 && x.hypot(*y) > RING + 1.0 && outside(&TIP, *x, *y) > 1.0).map(|c| c.0).collect();
        Rim { letters: [0, 1, 2, 3].map(Drawing::new), wings: [0, 1, 2, 3].map(wings) }
    }

    pub fn read(&self, minimap: &Frame) -> Turned {
        let (w, h) = minimap.size();
        self.find(&minimap.read(Cut { x: 0, y: 0, w, h }, (SIDE, SIDE), Format::Gray8))
    }
    fn find(&self, px: &[u8]) -> Turned {
        let v = |x: usize, y: usize| px[y * SIDE as usize + x] as f32;
        let mut rim = vec![0.0; (FAR - NEAR) * STEPS];
        for step in 0..STEPS {
            let (s, c) = around(step);
            for line in 0..FAR - NEAR {
                let r = (NEAR + line) as f32;
                let (x, y) = (PIVOT.0 + r * s - 0.5, PIVOT.1 - r * c - 0.5);
                let (i, j) = (x as usize, y as usize);
                let (fx, fy) = (x - i as f32, y - j as f32);
                rim[line * STEPS + step] = (v(i, j) * (1.0 - fx) + v(i + 1, j) * fx) * (1.0 - fy) + (v(i, j + 1) * (1.0 - fx) + v(i + 1, j + 1) * fx) * fy;
            }
        }
        // A sign may hide one of the four. Which of them is the north does not count yet, so a quarter has them all.
        let like = |by: usize| {
            let four = self.letters.each_ref().map(|d| d.like(&rim, by));
            (four.iter().sum::<f32>() - four.iter().copied().fold(f32::MAX, f32::min)) / 3.0
        };
        let top = |all: &mut dyn Iterator<Item = usize>| all.map(|by| (like(by), by)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let (_, by) = top(&mut (0..STEPS).step_by(2));
        let (m, by) = top(&mut (by + STEPS - 1..by + STEPS + 2));
        let (l, r) = (like(by - 1), like(by + 1));
        let bend = l - 2.0 * m + r;
        let between = if bend < 0.0 { (l - r) / (2.0 * bend) } else { 0.0 };
        // The wings of the north are as pale all over as its ring; where others would have them there is any picture.
        let seen = |line: usize, step: usize| rim[line * STEPS + (step + by) % STEPS];
        let wings = [0, 1, 2, 3].map(|l| {
            let mean = |pale: f32| { let (sum, n) = self.letters[l].cells.iter().filter(|c| c.2 == pale).fold((0.0, 0.0), |(s, n), c| (s + seen(c.0, c.1), n + 1.0)); sum / n };
            let (disc, ring) = (mean(0.0), mean(1.0));
            let off = self.wings[l].iter().map(|c| (seen(c.0, c.1) - ring).abs()).sum::<f32>() / self.wings[l].len() as f32;
            off / (ring - disc).max(1.0)
        });
        let north = (0..4).fold(0, |b, i| if wings[i] < wings[b] { i } else { b });
        let clear = wings[north] < WINGED && (0..4).all(|i| i == north || wings[i] > 1.5 * wings[north]);
        let turn = -(by as f32 + between) * 360.0 / STEPS as f32 - north as f32 * 90.0;
        // Measured on the recording, where the north is up: 0.06 degrees off at most.
        let up = (turn + 540.0).rem_euclid(360.0) - 180.0;
        Turned { turn: if up.abs() < 0.2 { 0.0 } else { turn.rem_euclid(360.0) }, clear, sure: m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rim on a mottled ground with that direction up, and over it white signs of 26 pixels with their middle there, seen from the pivot.
    fn drawn(turn: f32, signs: &[(f32, f32)]) -> Vec<u8> {
        let (s, c) = turn.to_radians().sin_cos();
        (0..SIDE * SIDE).map(|i| {
            let (x, y) = ((i % SIDE) as f32 + 0.5 - PIVOT.0, (i / SIDE) as f32 + 0.5 - PIVOT.1);
            if signs.iter().any(|(a, b)| (x - a).abs().max((y - b).abs()) < 13.0) { return 240; }
            let (x, y) = (x * c - y * s, x * s + y * c);
            for (l, at) in LETTERS.iter().enumerate() {
                let (x, y) = (x - at.0, y - at.1);
                let (x, y) = [(x, y), (y, -x), (-x, -y), (-y, x)][l];
                if x.hypot(y) < DISC { return 30; }
                if x.hypot(y) < RING || outside(if l == 0 { &WINGS } else { &TIP }, x, y) < 0.0 { return 150; }
            }
            (90.0 + 50.0 * (x * 0.31).sin() * (y * 0.23).cos()) as u8
        }).collect()
    }
    fn off(a: f32, b: f32) -> f32 { crate::apart(a, b) }

    #[test]
    fn however_it_is_turned() {
        let rim = Rim::new();
        for turn in (0..360).step_by(7).map(|t| t as f32 + 0.4) {
            let t = rim.find(&drawn(turn, &[]));
            assert!(t.sure > 0.9 && t.clear && off(t.turn, turn) < 0.3, "{turn}: {} {} {}", t.turn, t.clear, t.sure);
        }
        assert_eq!(rim.find(&drawn(0.0, &[])).turn, 0.0);
    }
    #[test]
    fn a_sign_on_a_letter() {
        let rim = Rim::new();
        for (l, at) in LETTERS.iter().enumerate() {
            let t = rim.find(&drawn(0.0, &[*at]));
            // Without its wings the north may be any of the four.
            assert!(t.sure > 0.9 && t.clear == (l != 0) && off(t.turn * 4.0, 0.0) < 1.0, "{l}: {} {} {}", t.turn, t.clear, t.sure);
            if l != 0 { assert_eq!(t.turn, 0.0); }
        }
    }
    #[test]
    fn no_rim() {
        let rim = Rim::new();
        let ground: Vec<u8> = (0..SIDE * SIDE).map(|i| (90.0 + 50.0 * ((i % SIDE) as f32 * 0.31).sin() * ((i / SIDE) as f32 * 0.23).cos()) as u8).collect();
        assert!(rim.find(&ground).sure < 0.6);
        assert!(rim.find(&vec![17; (SIDE * SIDE) as usize]).sure < 0.1);
    }
}
