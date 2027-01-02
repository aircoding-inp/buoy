//! Carrying the last certain place on where the map tells nothing: on sand, water and snow the minimap is like no part of the map, but still
//! like itself a moment ago, and what stands on it has moved by as much as he has walked. What is found so is only as good as the place it
//! began from, and a little worse with every step.
use crate::SIDE;
use buoy::{Cut, capture};

/// From when on two pictures show the same ground.
const SAME: f32 = 0.9;
/// How much there has to be on it: of a grey one every part is like every other.
const DRAWN: f32 = 4.0;
/// Further off than that, in cells, it has to be worse by so much: along a straight shore nobody knows how far he went.
const APART: i32 = 3;
const WORSE: f32 = 0.02;
/// How many of its cells have to lie on both.
const BOTH: usize = 1500;
/// After so many cells the newer picture is what the next are compared with, and with each such change the place gets worse by so much, in metres.
const ANEW: i32 = 12;
const STEP: f64 = 0.8;
/// So far out, as a share of the whole, there is ground. Beyond lie the shadow of the rim and, in 鸣潮, four large letters: they never move, and
/// with them on it a pale floor looked as if he stood still while he walked.
const RIM: f32 = 0.8;
/// A place as doubtful as that is none.
pub const DOUBT: f64 = 12.0;

/// How bright the minimap is, signs and all: they lie on the ground as well. And which cells lie in the sector of light that shows where
/// he looks, if it has one: that turns with him while the ground stays.
#[derive(Clone)]
pub struct Shot(Vec<f32>, Option<Vec<bool>>);
/// `x`, `y`: where he was when `key` was taken; `by`: how far the last one had moved from it, in cells.
pub struct Carry { key: Shot, x: f64, y: f64, by: (i32, i32), pub off: f64 }

impl Shot {
    pub fn of(minimap: &capture::Frame, lit: Option<Vec<bool>>) -> Shot {
        let (w, h) = minimap.size();
        Shot(minimap.read(Cut { x: 0, y: 0, w, h }, (SIDE, SIDE), capture::Format::Gray8).into_iter().map(f32::from).collect(), lit)
    }
    /// How like the other it is, if what stands on it has moved by so many cells, and how much there is on it.
    fn like(&self, other: &Shot, ground: &[bool], (i, j): (i32, i32)) -> (f32, f32) {
        let n = SIDE as i32;
        let (mut c, mut a, mut aa, mut b, mut bb, mut ab) = (0usize, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for y in j.max(0)..n + j.min(0) {
            for x in i.max(0)..n + i.min(0) {
                let (p, q) = ((y * n + x) as usize, ((y - j) * n + x - i) as usize);
                if !ground[p] || !ground[q] || self.1.as_ref().is_some_and(|l| l[p]) || other.1.as_ref().is_some_and(|l| l[q]) { continue }
                let (v, w) = (self.0[p] as f64, other.0[q] as f64);
                (c, a, aa, b, bb, ab) = (c + 1, a + v, aa + v * v, b + w, bb + w * w, ab + v * w);
            }
        }
        if c < BOTH { return (-1.0, 0.0) }
        let m = c as f64;
        let (va, vb, both) = (aa - a * a / m, bb - b * b / m, ab - a * b / m);
        if va <= m || vb <= m { return (-1.0, 0.0) }
        ((both / (va * vb).sqrt()) as f32, (vb / m).sqrt() as f32)
    }
}

/// All between the arrow and what lies at the rim: `inner` as a share of the whole.
pub fn ground(inner: f32) -> Vec<bool> {
    let (n, half) = (SIDE as usize, SIDE as f32 / 2.0);
    (0..n * n).map(|i| (inner..RIM).contains(&(((i % n) as f32 + 0.5 - half) / half).hypot(((i / n) as f32 + 0.5 - half) / half))).collect()
}

impl Carry {
    pub fn from(key: Shot, x: f64, y: f64) -> Carry { Carry { key, x, y, by: (0, 0), off: 0.0 } }
    /// Where he is now, no more than `most` metres from where he was when last asked. `per`: metres in a cell.
    pub fn on(&mut self, now: &Shot, ground: &[bool], per: f64, most: f64) -> Option<(f64, f64)> {
        let r = (most / per).ceil() as i32 + 1;
        let all: Vec<((i32, i32), (f32, f32))> = (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).map(|(i, j)| (self.by.0 + i, self.by.1 + j)).map(|by| (by, self.key.like(now, ground, by))).collect();
        let (by, (score, drawn)) = *all.iter().max_by(|a, b| a.1.0.total_cmp(&b.1.0))?;
        let near = |i: i32, j: i32| self.key.like(now, ground, (by.0 + i, by.1 + j)).0;
        let around = [(APART, 0), (-APART, 0), (0, APART), (0, -APART), (APART, APART), (-APART, -APART), (APART, -APART), (-APART, APART)].iter().map(|(i, j)| near(*i, *j)).fold(-1.0, f32::max);
        if score < SAME || drawn < DRAWN || around + WORSE > score { return None }
        // Between the cells: where a curve through it and its neighbours is highest.
        let fine = |a: f32, c: f32| { let bend = a + c - 2.0 * score; if bend < 0.0 && a > 0.0 && c > 0.0 { (0.5 * (a - c) / bend) as f64 } else { 0.0 } };
        let (x, y) = (self.x + (by.0 as f64 + fine(near(-1, 0), near(1, 0))) * per, self.y + (by.1 as f64 + fine(near(0, -1), near(0, 1))) * per);
        self.by = by;
        if by.0.abs().max(by.1.abs()) >= ANEW { *self = Carry { key: now.clone(), x, y, by: (0, 0), off: self.off + STEP }; }
        (self.off <= DOUBT).then_some((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sand with some stones on it, seen from there.
    fn seen(x: f64, y: f64, plain: bool) -> Shot {
        let n = SIDE as usize;
        Shot((0..n * n).map(|i| {
            let (u, v) = ((i % n) as f64 + x, (i / n) as f64 + y);
            if plain { 90.0 } else { (90.0 + 9.0 * (u / 7.0).sin() * (v / 9.0).cos() + 6.0 * ((u + 2.0 * v) / 23.0).sin()) as f32 }
        }).collect(), None)
    }
    /// The same with a sector of light on it, 70 degrees wide from there on, which is known or not.
    fn looking(x: f64, y: f64, from: f32, known: bool) -> Shot {
        let (n, mut s) = (SIDE as usize, seen(x, y, false));
        let lit: Vec<bool> = (0..n * n).map(|i| { let (u, v) = ((i % n) as f32 + 0.5 - n as f32 / 2.0, (i / n) as f32 + 0.5 - n as f32 / 2.0); (u.atan2(-v).to_degrees() - from).rem_euclid(360.0) <= 70.0 }).collect();
        for (v, l) in s.0.iter_mut().zip(&lit) { if *l { *v += 40.0; } }
        Shot(s.0, known.then_some(lit))
    }
    #[test]
    fn he_is_followed_over_plain_ground() {
        let g = ground(0.3);
        let mut c = Carry::from(seen(0.0, 0.0, false), 100.0, 200.0);
        for k in 1..=60 {
            let (x, y) = (k as f64 * 0.9, k as f64 * -0.4);
            let (a, b) = c.on(&seen(x, y, false), &g, 1.5, 3.0).unwrap();
            assert!((a - 100.0 - x * 1.5).hypot(b - 200.0 - y * 1.5) < 1.0, "{k}: {a} {b}");
        }
        assert!(c.off > 0.0 && c.off < DOUBT);
        let mut plain = Carry::from(seen(0.0, 0.0, true), 0.0, 0.0);
        assert_eq!(plain.on(&seen(0.0, 0.0, true), &g, 1.5, 3.0), None, "nothing is on it");
    }
    #[test]
    fn he_may_look_around_while_he_walks() {
        let g = ground(0.3);
        let (mut c, mut blind) = (Carry::from(looking(0.0, 0.0, 0.0, true), 100.0, 200.0), Carry::from(looking(0.0, 0.0, 0.0, false), 100.0, 200.0));
        for k in 1..=40 {
            let (x, y, from) = (k as f64 * 0.9, k as f64 * -0.4, k as f32 * 31.0);
            let (a, b) = c.on(&looking(x, y, from, true), &g, 1.5, 3.0).unwrap();
            assert!((a - 100.0 - x * 1.5).hypot(b - 200.0 - y * 1.5) < 1.0, "{k}: {a} {b}");
        }
        // With the sector taken for ground he is lost as soon as it has turned.
        assert_eq!(blind.on(&looking(0.9, -0.4, 90.0, false), &g, 1.5, 3.0), None);
    }
    #[test]
    fn along_a_straight_shore_nobody_knows() {
        let n = SIDE as usize;
        let shore = Shot((0..n * n).map(|i| if i / n > n / 2 { 60.0 } else { 120.0 }).collect(), None);
        assert_eq!(Carry::from(shore.clone(), 0.0, 0.0).on(&shore, &ground(0.3), 1.5, 6.0), None);
    }
}
