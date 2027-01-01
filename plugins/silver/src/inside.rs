//! The way on inside a building. No sheet shows its plan, so he cannot be looked for there; but he walked in from a place that was known,
//! and each minimap shows most of what the last one did. Laid over each other they tell how far he has gone since the door.
use crate::{ASIDE, CHARTS, HALF, MINIMAP_PX, SIDE, SPEED, turned};
use buoy::atlas::Patch;

const N: usize = SIDE as usize;
/// Metres in a cell. Plans of buildings are drawn as large as the sewers: taken from one player's pictures, on which the plan fits the walls
/// around it on the city's map so and not in the city's size.
const CELL: f64 = CHARTS[1].sight * MINIMAP_PX as f64 / SIDE as f64;
/// After so long without a sure step he can be anywhere, and it ends. Not longer than a place may be told without being seen again.
pub const UNSURE_MS: u64 = 600;
/// What he gets in that time, in cells; and from so far away the present picture is the one the next are laid over.
const FAR: i32 = (SPEED * UNSURE_MS as f64 / 1000.0 / CELL) as i32 + 2;
const ANEW: f64 = 20.0;
/// Around the picture there is so much that nobody has seen, so that one can lie anywhere over the other.
const WIDE: usize = N + 2 * (ANEW as usize + FAR as usize + 4);
/// How much two pictures have to be alike where both show something. Measured on 14 pictures of a building: 0.91 and more even from one to
/// the next 3 s later.
const ALIKE: f64 = 0.85;
/// Three cells away it has to be so much worse, or the plan is the same all along, as in a long corridor, and says nothing of how far he went.
/// Measured on the same: 0.2 and more.
const CLEARLY: f64 = 0.05;
/// So much of what a picture shows has to be on the other one, and so much has to be drawn there: the spread of its greys.
const LEAST: f64 = 0.25;
const DRAWN: f64 = 4.0;
/// Each new picture to lay the others over adds a little. By those of the building 0.3 m in 45 m; after so many metres it is too much.
const LONG: f64 = 300.0;

/// What the minimap shows with the north up, cell by cell; -1 where that is hidden.
fn plan(what: &Patch, up: f32) -> Vec<i32> {
    let half = N as f64 / 2.0;
    let (px, py) = (ASIDE.0 / HALF * half, ASIDE.1 / HALF * half);
    // One step to the east and one to the south, on the minimap as it is turned.
    let ((ax, ay), (bx, by)) = (turned((1.0, 0.0), -up), turned((0.0, 1.0), -up));
    (0..N * N).map(|i| {
        let (x, y) = ((i % N) as f64 + 0.5 - half - px, (i / N) as f64 + 0.5 - half - py);
        let (x, y) = (x * ax + y * bx + half + px - 0.5, x * ay + y * by + half + py - 0.5);
        let (a, b) = (x.floor(), y.floor());
        if a < 0.0 || b < 0.0 || a as usize + 1 >= N || b as usize + 1 >= N { return -1; }
        let (u, v, at) = (x - a, y - b, b as usize * N + a as usize);
        let four = [(at, (1.0 - u) * (1.0 - v)), (at + 1, u * (1.0 - v)), (at + N, (1.0 - u) * v), (at + N + 1, u * v)];
        if four.iter().any(|(i, part)| *part > 0.01 && what.mask[*i] == 0) { return -1; }
        four.iter().map(|(i, part)| what.gray[*i] as f64 * part).sum::<f64>().round() as i32
    }).collect()
}

/// `key`: the picture that the others are laid over, taken at `from`; `by`: how far he is from there, in cells.
pub struct Inside { key: Vec<i32>, from: (f64, f64), by: (f64, f64), at: u64, moved: Option<u64>, long: f64, pub begun: u64 }

impl Inside {
    /// He stands there, in the city's metres, on the first picture of the plan.
    pub fn new(from: (f64, f64), now: u64, what: &Patch, up: f32) -> Inside {
        let mut i = Inside { key: vec![], from, by: (0.0, 0.0), at: now, moved: None, long: 0.0, begun: now };
        i.lay(&plan(what, up));
        i
    }
    fn lay(&mut self, plan: &[i32]) {
        self.key = vec![-1; WIDE * WIDE];
        let edge = (WIDE - N) / 2;
        for (y, line) in plan.chunks_exact(N).enumerate() { self.key[(y + edge) * WIDE + edge..][..N].copy_from_slice(line); }
    }
    pub fn place(&self) -> (f64, f64) { (self.from.0 + self.by.0 * CELL, self.from.1 + self.by.1 * CELL) }
    /// How far he has gone inside.
    pub fn long(&self) -> f64 { self.long + self.by.0.hypot(self.by.1) * CELL }
    /// The minimap has changed; until then he stood still.
    pub fn moved(&mut self, now: u64) { self.moved.get_or_insert(now); }
    /// A menu is open: he stands still, or it takes him elsewhere, and then the plan is another one.
    pub fn rests(&mut self) { self.moved = None; }
    /// Since when he may be on his way from the last place that was sure. The change is heard a little late.
    fn since(&self, now: u64) -> u64 { self.moved.map_or(0, |m| now.saturating_sub(self.at.max(m.saturating_sub(200)))) }
    pub fn over(&self, now: u64) -> bool { self.since(now) > UNSURE_MS || self.long() > LONG }

    /// How sure it is that he is at `place` now; None: it cannot be said by this picture.
    pub fn step(&mut self, now: u64, what: &Patch, up: f32) -> Option<f32> {
        if self.over(now) { return None; }
        let plan = plan(what, up);
        let far = ((SPEED * self.since(now) as f64 / 1000.0 / CELL) as i32 + 4).min(FAR);
        let ((x, y), score) = self.find(&plan, far)?;
        (self.by, self.at, self.moved) = ((x, y), now, None);
        if x.hypot(y) > ANEW {
            self.long = self.long();
            (self.from, self.by) = (self.place(), (0.0, 0.0));
            // Laid down where it lies, not on whole cells: the rest of a cell stays in `from`.
            self.lay(&plan);
        }
        Some(score as f32)
    }

    /// Where the plan lies over the key best, no farther from the last place than that.
    fn find(&self, plan: &[i32], far: i32) -> Option<((f64, f64), f64)> {
        let edge = ((WIDE - N) / 2) as i32;
        let (cx, cy) = (self.by.0.round() as i32, self.by.1.round() as i32);
        let cells: Vec<(usize, u32)> = plan.iter().enumerate().filter(|(_, v)| **v >= 0).map(|(i, v)| (i / N * WIDE + i % N, *v as u32)).collect();
        // One cell of four is enough to say where about: a phone has little time for a picture.
        let some: Vec<(usize, u32)> = cells.iter().filter(|(i, _)| i % 2 == 0 && i / WIDE % 2 == 0).copied().collect();
        let like = |cells: &[(usize, u32)], dx: i32, dy: i32| {
            let to = (cy + dy + edge) as usize * WIDE + (cx + dx + edge) as usize;
            let [mut n, mut a, mut b, mut aa, mut bb, mut ab] = [0u32; 6];
            for (i, p) in cells {
                let k = self.key[to + i];
                if k < 0 { continue; }
                let k = k as u32;
                (n, a, b, aa, bb, ab) = (n + 1, a + k, b + p, aa + k * k, bb + p * p, ab + k * p);
            }
            let m = (n as f64).max(1.0);
            let [a, b, aa, bb, ab] = [a, b, aa, bb, ab].map(|v| v as f64 / m);
            let (va, vb) = (aa - a * a, bb - b * b);
            if (n as f64) < LEAST * cells.len() as f64 || va.min(vb) < DRAWN * DRAWN { -1.0 } else { (ab - a * b) / (va * vb).sqrt() }
        };
        // First every second place, which is never farther from the best one than its slope reaches.
        let (far, side) = (far / 2 + 1, 2 * (far / 2 + 1) + 1);
        let place = |i: i32| ((i % side - far) * 2, (i / side - far) * 2);
        let all: Vec<f64> = (0..side * side).map(|i| { let (x, y) = place(i); like(&some, x, y) }).collect();
        let i = (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b]))? as i32;
        // At the edge the best one may lie beyond it.
        if [i % side, i / side].iter().any(|v| *v == 0 || *v == side - 1) { return None; }
        // Then by all cells, there and beside it.
        let (x, y) = place(i);
        let near: Vec<f64> = (0..25).map(|n| like(&cells, x + n % 5 - 2, y + n / 5 - 2)).collect();
        let i = [6, 7, 8, 11, 12, 13, 16, 17, 18].into_iter().max_by(|a, b| near[*a].total_cmp(&near[*b]))?;
        let (x, y, score) = (x + i as i32 % 5 - 2, y + i as i32 / 5 - 2, near[i]);
        let other = (0..side * side).filter(|j| { let (a, b) = place(*j); (a - x).pow(2) + (b - y).pow(2) >= 9 }).map(|j| all[j as usize]).fold(-1.0, f64::max);
        if score < ALIKE || score - other < CLEARLY { return None; }
        // Between the cells: the top of a parabola through three of them.
        let top = |a: f64, c: f64| { let bend = a + c - 2.0 * score; if bend < -1e-9 { ((a - c) / (2.0 * bend)).clamp(-0.5, 0.5) } else { 0.0 } };
        let (u, v) = (top(near[i - 1], near[i + 1]), top(near[i - 5], near[i + 5]));
        Some((((cx + x) as f64 + u, (cy + y) as f64 + v), score))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A building as the game draws one: grey walls around rooms of all sizes, and what stands in them. In metres.
    fn rooms(x: f64, y: f64) -> f64 {
        let wall = |v: f64, all: &[f64]| all.iter().any(|w| (v - w).abs() < 0.35);
        if wall(x, &[-12.0, -3.5, 4.0, 15.0, 21.0]) && (y * 0.37).sin() < 0.8 || wall(y, &[-9.0, 2.5, 8.0, 19.0]) && (x * 0.29).sin() < 0.85 { return 200.0; }
        let thing = ((x / 1.7).floor() * 12.9898 + (y / 1.3).floor() * 78.233).sin() * 43758.5453;
        if thing.rem_euclid(1.0) > 0.85 { 120.0 } else { 70.0 }
    }
    fn corridor(_: f64, y: f64) -> f64 { if (y.abs() - 2.0).abs() < 0.4 { 200.0 } else { 70.0 } }
    /// The minimap of who stands there, while that direction points up.
    fn seen(of: fn(f64, f64) -> f64, at: (f64, f64), up: f32) -> Patch {
        let half = N as f64 / 2.0;
        let (mut gray, mut mask) = (vec![], vec![]);
        for i in 0..N * N {
            let (x, y) = ((i % N) as f64 + 0.5 - half, (i / N) as f64 + 0.5 - half);
            let r = x.hypot(y) / half;
            mask.push(if (0.21..0.93).contains(&r) { 255 } else { 0 });
            // Four points in each cell, as the game smooths its picture.
            let sum: f64 = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)].iter().map(|(u, v)| {
                let (a, b) = turned(((x + u - ASIDE.0 / HALF * half) * CELL, (y + v - ASIDE.1 / HALF * half) * CELL), up);
                of(at.0 + a, at.1 + b)
            }).sum();
            gray.push((sum / 4.0) as u8);
        }
        Patch { side: SIDE, gray, mask }
    }
    fn way(t: f64) -> (f64, f64) { ((t * 0.5).sin() * 9.0, (t * 0.31).sin() * 7.0 + t * 0.3) }

    #[test]
    fn he_is_followed_through_the_rooms() { followed(0.0) }
    #[test]
    fn he_is_followed_while_the_minimap_turns() { followed(50.0) }
    fn followed(spin: f64) {
        let up = |t: f64| (t * spin).rem_euclid(360.0) as f32;
        let mut i = Inside::new(way(0.0), 0, &seen(rooms, way(0.0), up(0.0)), up(0.0));
        let mut most = 0f64;
        for n in 1..=200u64 {
            let t = n as f64 / 10.0;
            i.moved(n * 100);
            assert!(i.step(n * 100, &seen(rooms, way(t), up(t)), up(t)).is_some(), "lost at {t} s");
            let ((x, y), (a, b)) = (i.place(), way(t));
            most = most.max((x - a).hypot(y - b));
        }
        println!("{:.0} m, {most:.2} m off at most", i.long());
        assert!(most < 1.0 && i.long() > 30.0, "{most}");
    }
    /// Another floor, or a door into somewhere else: nothing is said any more, and soon it is over.
    #[test]
    fn another_plan_ends_it() {
        let mut i = Inside::new((0.0, 0.0), 0, &seen(rooms, (0.0, 0.0), 0.0), 0.0);
        for n in 1..=8u64 {
            i.moved(n * 100);
            assert!(i.step(n * 100, &seen(rooms, (300.0 + n as f64 * 0.5, 170.0), 0.0), 0.0).is_none());
        }
        assert!(i.over(800) && i.place() == (0.0, 0.0));
        // Once over, it does not begin again by itself.
        assert!(i.step(900, &seen(rooms, (0.0, 0.0), 0.0), 0.0).is_none());
    }
    /// Along a corridor without doors the picture stays the same however far he goes; and an empty hall shows nothing at all.
    #[test]
    fn a_plan_that_says_nothing_is_not_believed() {
        for of in [corridor, (|_, _| 70.0) as fn(f64, f64) -> f64] {
            let mut i = Inside::new((0.0, 0.0), 0, &seen(of, (0.0, 0.0), 0.0), 0.0);
            i.moved(100);
            assert!(i.step(100, &seen(of, (0.6, 0.0), 0.0), 0.0).is_none());
        }
    }
    /// Under a menu, or standing still, any time may go by.
    #[test]
    fn who_stands_still_stays_there() {
        let mut i = Inside::new((5.0, 1.0), 0, &seen(rooms, (5.0, 1.0), 0.0), 0.0);
        i.moved(100);
        i.rests();
        assert!(!i.over(60_000));
        i.moved(60_000);
        assert!(i.step(60_000, &seen(rooms, (5.0, 1.0), 0.0), 0.0).is_some());
        assert!((i.place().0 - 5.0).hypot(i.place().1 - 1.0) < 0.1);
    }
}
