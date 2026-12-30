//! The white signs on the minimap: a tent for a challenge, a creature for a puzzle and for a 乌咪, a planet for a 星律. The game draws them
//! exactly where the place is. A tent stays and gets a tick when it is done; the others are gone then. A pale mark above or below one says
//! that it is higher or lower than the player. The shapes are drawn here, in the proportions of the game's.
//!
//! Everything in pixels of a PC's picture 1440 high. Measured on 96 pictures (2026-12-30): what stands free is like its shape by 0.70 to 0.92,
//! and where nothing stands by at most 0.29; a tick by 0.39 to 0.79, anything else in its place by at most 0.40; a mark by 0.54 to 0.80, anything
//! else by at most 0.48. All stood within 2 pixels of where they should. 81 signs were read, none of them wrongly.

/// Half as wide as the part of the picture that is read, with the player in its middle.
pub const HALF: usize = 112;
const WIDE: usize = 2 * HALF;
/// Beyond this a sign may be cut off by the round edge.
const REACH: f32 = 84.0;
/// The player walks on between the look that finds him and this one: so far the signs may all have moved together.
const MOVED: i32 = 12;
const THERE: f32 = 0.7;
const TENT: f32 = 0.65;
const TICK: f32 = 0.5;
const MARK: f32 = 0.53;
/// A tent without a tick shows its whole corner.
const CORNER: f32 = 0.7;
/// No sign may be there at all; and what is there must not hide one: so much the brightness may vary.
const NONE: f32 = 0.25;
const CALM: f32 = 20.0;
/// The arrow hides what is nearer; and further away the game may not show it yet, in metres.
const ARROW: f32 = 22.0;
const NEAR: f64 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Tent, Puzzle, Wumi, Planet }
/// `x`, `y`: from the player, in pixels. `area`: the signs of one area begin to show together. `leaves`: nothing else keeps its sign away.
#[derive(Clone, Copy, Debug)]
pub struct Spot { pub kind: Kind, pub x: f32, pub y: f32, pub metres: f64, pub area: u64, pub leaves: bool }
/// Numbers of the spots. `gone`: the sign is missing, as far as one look can tell.
#[derive(Default, Debug, PartialEq)]
pub struct Read { pub left: Vec<usize>, pub ticked: Vec<usize>, pub gone: Vec<usize>, pub above: Vec<usize>, pub below: Vec<usize> }

type Line = &'static [(f32, f32)];
/// Its size as the game has it, how large the minimap shows that, what is white of it, what is dark in that, and white again.
struct Drawn { size: (f32, f32), scale: f32, white: &'static [Line], dark: &'static [Line], again: &'static [Line] }
const DRAWN: [Drawn; 4] = [
    Drawn { size: (38.0, 48.0), scale: 0.69, white: &[
        &[(17.5, 1.5), (20.0, 1.5), (28.0, 4.5), (28.0, 10.5), (21.5, 9.5), (21.5, 12.0), (24.0, 17.0), (31.0, 21.5), (37.0, 24.5), (37.0, 26.5), (33.0, 28.5), (29.0, 28.5), (24.5, 29.5), (20.0, 31.0), (15.0, 29.5), (9.5, 28.5), (4.0, 27.5), (0.8, 25.0), (8.0, 20.5), (15.0, 15.5), (18.0, 12.0)],
        &[(8.0, 31.0), (17.0, 32.0), (15.5, 40.0), (6.0, 38.0)], &[(22.0, 32.0), (31.0, 31.0), (33.0, 38.0), (24.0, 40.0)],
        &[(5.0, 34.5), (2.0, 39.0), (4.0, 43.5), (10.0, 46.5), (19.0, 47.5), (29.0, 46.5), (35.0, 43.5), (37.0, 39.0), (33.5, 34.5), (34.0, 38.5), (28.0, 41.0), (19.0, 42.0), (9.0, 41.0), (4.5, 38.5)],
    ], dark: &[&[(18.5, 15.5), (10.0, 25.0), (15.0, 26.0)], &[(20.5, 15.5), (23.0, 26.0), (29.0, 25.0)]], again: &[] },
    Drawn { size: (33.0, 40.0), scale: 0.69, white: &[
        &[(0.8, 3.5), (5.0, 2.0), (10.0, 1.0), (14.0, 2.5), (18.5, 7.0), (21.5, 3.0), (26.0, 1.3), (31.0, 1.5), (30.0, 6.0), (28.0, 10.0), (23.0, 12.5), (27.5, 16.0), (31.0, 22.0), (32.0, 29.0), (31.5, 33.0), (28.0, 37.0), (23.0, 39.0), (17.0, 39.0), (10.0, 38.0), (5.0, 34.0), (4.0, 29.0), (5.0, 23.0), (7.5, 18.0), (9.5, 14.5), (5.0, 11.5), (3.0, 8.0)],
    ], dark: &[&[(10.0, 26.5), (12.0, 24.0), (14.0, 26.5), (12.0, 29.0)], &[(22.5, 26.5), (24.5, 24.0), (26.5, 26.5), (24.5, 29.0)]], again: &[] },
    Drawn { size: (27.0, 44.0), scale: 0.69, white: &[
        &[(1.0, 2.0), (5.0, 1.5), (6.0, 3.5), (10.0, 8.0), (12.5, 13.0), (13.5, 17.0), (15.0, 12.0), (18.0, 7.0), (21.5, 3.5), (22.0, 1.0), (26.0, 2.5), (25.0, 5.0), (26.0, 12.0), (26.0, 40.0), (23.5, 43.0), (20.5, 40.5), (13.5, 41.5), (6.5, 40.5), (4.0, 43.5), (1.0, 39.0), (1.0, 20.0), (2.0, 6.0)],
    ], dark: &[&[(6.5, 25.5), (9.0, 23.0), (11.5, 25.5), (9.0, 28.0)], &[(15.5, 25.5), (18.0, 23.0), (20.5, 25.5), (18.0, 28.0)]], again: &[] },
    Drawn { size: (56.0, 44.0), scale: 0.82, white: &[
        &[(5.0, 7.0), (8.0, 5.5), (17.0, 7.5), (22.0, 4.0), (28.0, 2.5), (35.0, 3.5), (41.0, 8.0), (44.0, 14.0), (44.0, 23.0), (48.0, 27.0), (50.5, 33.0), (49.0, 36.0), (43.0, 35.5), (34.0, 33.5), (28.0, 34.0), (20.0, 31.5), (15.0, 26.0), (13.0, 19.0), (8.0, 13.0)],
    ], dark: &[&[(8.5, 9.0), (17.0, 13.5), (21.0, 14.0), (22.0, 11.0), (25.0, 8.5), (29.0, 7.8), (33.0, 9.0), (36.5, 12.0), (38.0, 17.0), (37.0, 22.0), (35.0, 26.0), (47.0, 33.0), (40.0, 31.0), (30.0, 28.0), (20.0, 20.5)]],
        again: &[&[(22.5, 17.0), (24.0, 13.0), (28.0, 11.0), (32.0, 12.0), (35.0, 16.0), (34.5, 20.0), (32.0, 24.0), (27.0, 21.5), (22.5, 18.5)]] },
];
/// Around the middle, in the minimap's own pixels: the mark above, and the tick in its dark disc.
const UP: Line = &[(0.0, -4.2), (7.2, 2.2), (5.6, 4.2), (0.0, -0.6), (-5.6, 4.2), (-7.2, 2.2)];
const TICKED: Line = &[(-3.9, -0.2), (-2.6, -1.5), (-1.0, 0.4), (2.9, -3.4), (4.2, -2.1), (-1.0, 3.2)];
const DISC: f32 = 6.3;
/// Where the tick stands, from the middle of the tent; so far around it the tent is hidden.
const AT_TICK: (f32, f32) = (9.0, 9.5);
const HIDDEN: f32 = 8.5;

fn inside(line: Line, x: f32, y: f32) -> bool {
    let mut odd = false;
    for (i, a) in line.iter().enumerate() {
        let b = line[(i + 1) % line.len()];
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { odd = !odd; }
    }
    odd
}

/// A shape to compare with: pixels from its middle, each with how bright it is there against the mean of all.
struct Shape { all: Vec<(i32, i32, f32)>, size: f32 }
impl Shape {
    /// `white`: whether it is there. Compared are its pixels and those next to them, or those that `only` has.
    fn of(half: (i32, i32), white: impl Fn(f32, f32) -> bool, only: impl Fn(f32, f32) -> bool, near: bool) -> Shape {
        const N: i32 = 5;
        let share = |x: i32, y: i32| (0..N * N).filter(|i| white(x as f32 + ((i % N) as f32 + 0.5) / N as f32 - 0.5, y as f32 + ((i / N) as f32 + 0.5) / N as f32 - 0.5)).count() as f32 / (N * N) as f32;
        let (w, h) = (2 * half.0 + 3, 2 * half.1 + 3);
        let lit: Vec<f32> = (0..w * h).map(|i| share(i % w - half.0 - 1, i / w - half.1 - 1)).collect();
        let mut all = vec![];
        for j in 1..h - 1 { for i in 1..w - 1 {
            let (x, y) = (i - half.0 - 1, j - half.1 - 1);
            let by = || (-1..=1).any(|b| (-1..=1).any(|a| lit[((j + b) * w + i + a) as usize] > 0.25));
            if only(x as f32, y as f32) && (!near || by()) { all.push((x, y, lit[(j * w + i) as usize])); }
        } }
        let mean = all.iter().map(|p| p.2).sum::<f32>() / all.len() as f32;
        for p in &mut all { p.2 -= mean; }
        let size = all.iter().map(|p| p.2 * p.2).sum::<f32>().sqrt();
        Shape { all, size }
    }
    /// How like it is at this spot, from -1 to 1; 0 where it does not lie within the picture.
    fn like(&self, px: &[f32], x: i32, y: i32) -> f32 {
        let (mut one, mut two, mut both) = (0.0f32, 0.0f32, 0.0f32);
        for &(i, j, v) in &self.all {
            let (i, j) = (x + i, y + j);
            if i < 0 || j < 0 || i >= WIDE as i32 || j >= WIDE as i32 { return 0.0 }
            let p = px[j as usize * WIDE + i as usize];
            one += p; two += p * p; both += p * v;
        }
        let n = self.all.len() as f32;
        // On ground of one colour any speck would be like anything.
        both / (self.size * (two - one * one / n).max(18.0 * 18.0 * n).sqrt())
    }
    fn best(&self, px: &[f32], x: f32, y: f32, around: i32) -> (f32, i32, i32) {
        let (x, y) = (x.round() as i32, y.round() as i32);
        (-around..=around).flat_map(|j| (-around..=around).map(move |i| (i, j))).map(|(i, j)| (self.like(px, x + i, y + j), i, j)).fold((-1.0, 0, 0), |a, b| if b.0 > a.0 { b } else { a })
    }
}

pub struct Shapes { signs: [Shape; 4], corner: Shape, up: Shape, down: Shape, tick: Shape }
impl Shapes {
    pub fn new() -> Shapes {
        let hidden = |x: f32, y: f32| (x - AT_TICK.0).hypot(y - AT_TICK.1) < HIDDEN;
        let sign = |k: usize, only: &dyn Fn(f32, f32) -> bool| {
            let d = &DRAWN[k];
            let white = move |x: f32, y: f32| { let (x, y) = (x / d.scale + d.size.0 / 2.0, y / d.scale + d.size.1 / 2.0); let any = |l: &[Line]| l.iter().any(|l| inside(l, x, y)); any(d.again) || any(d.white) && !any(d.dark) };
            Shape::of(((d.size.0 * d.scale / 2.0) as i32 + 2, (d.size.1 * d.scale / 2.0) as i32 + 2), white, only, true)
        };
        Shapes {
            signs: [sign(0, &|x, y| !hidden(x, y)), sign(1, &|_, _| true), sign(2, &|_, _| true), sign(3, &|_, _| true)], corner: sign(0, &hidden),
            up: Shape::of((9, 6), |x, y| inside(UP, x, y), |_, _| true, true), down: Shape::of((9, 6), |x, y| inside(UP, x, -y), |_, _| true, true),
            tick: Shape::of((7, 7), |x, y| inside(TICKED, x, y), |x, y| x.hypot(y) < DISC, false),
        }
    }

    /// `px`: red, green, blue and one more of each pixel, `WIDE` in a row.
    pub fn read(&self, px: &[u8], spots: &[Spot]) -> Read {
        let mut out = Read::default();
        if px.len() != WIDE * WIDE * 4 { return out }
        // White is bright in all three; the tick is a green one.
        let white: Vec<f32> = px.chunks_exact(4).map(|p| p[0].min(p[1]).min(p[2]) as f32).collect();
        let seen: Vec<usize> = (0..spots.len()).filter(|&i| spots[i].x.hypot(spots[i].y) <= REACH).collect();
        let at = |i: usize, by: (i32, i32)| (HALF as f32 + spots[i].x + by.0 as f32, HALF as f32 + spots[i].y + by.1 as f32);
        let shape = |i: usize| &self.signs[spots[i].kind as usize];
        let there = |i: usize| if spots[i].kind == Kind::Tent { TENT } else { THERE };
        let Some(by) = self.moved(&white, &seen, &at, &shape, &there) else { return out };

        let found: Vec<(usize, f32, f32, f32)> = seen.iter().map(|&i| { let (x, y) = at(i, by); let b = shape(i).best(&white, x, y, 2); (i, b.0, x.round() + b.1 as f32, y.round() + b.2 as f32) }).collect();
        // Two of one kind that lie so close cannot be told apart.
        let own = |i: usize| seen.iter().all(|&o| o == i || spots[o].kind != spots[i].kind || (spots[o].x - spots[i].x).hypot(spots[o].y - spots[i].y) > 9.0);
        for &(i, _, x, y) in found.iter().filter(|f| f.1 >= there(f.0) && own(f.0)) {
            let kind = spots[i].kind;
            if kind == Kind::Tent {
                let green: Vec<f32> = px.chunks_exact(4).map(|p| p[1] as f32).collect();
                let tick = self.tick.best(&green, x + AT_TICK.0, y + AT_TICK.1, 1).0;
                let corner = self.corner.best(&white, x, y, 1).0;
                if tick >= TICK && corner < CORNER { out.ticked.push(i) } else if corner >= CORNER && tick < TICK { out.left.push(i) } else { continue }
            } else { out.left.push(i); }
            let off = match kind { Kind::Tent | Kind::Puzzle => 15.0, Kind::Wumi => 16.0, Kind::Planet => 27.0 };
            let (up, down) = (self.up.best(&white, x, y - off, 2).0, self.down.best(&white, x, y + off, 2).0);
            if up >= MARK && up > down { out.above.push(i) } else if down >= MARK { out.below.push(i) }
        }
        let read: Vec<&(usize, f32, f32, f32)> = found.iter().filter(|f| out.left.contains(&f.0) || out.ticked.contains(&f.0)).collect();
        for &(i, _, x, y) in &found {
            let s = &spots[i];
            if !s.leaves || matches!(s.kind, Kind::Tent | Kind::Planet) || s.metres > NEAR || s.x.hypot(s.y) < ARROW || !own(i) { continue }
            // That others of the area are shown says that this one would be. A tent never leaves, and a planet may wait for the area's level.
            if !read.iter().any(|r| spots[r.0].area == s.area) || found.iter().any(|o| o.0 != i && o.1 >= 0.3 && (o.2 - x).hypot(o.3 - y) < 26.0) { continue }
            if shape(i).best(&white, x, y, 3).0 <= NONE && calm(px, x as i32, y as i32) { out.gone.push(i); }
        }
        out
    }

    /// How far all signs have moved together since the player was found: only where one stands as it should is it known at all. None if none does,
    /// or if they might as well have moved otherwise.
    fn moved<'a>(&'a self, white: &[f32], seen: &[usize], at: &dyn Fn(usize, (i32, i32)) -> (f32, f32), shape: &dyn Fn(usize) -> &'a Shape, there: &dyn Fn(usize) -> f32) -> Option<(i32, i32)> {
        let mut ways: Vec<(i32, i32)> = vec![];
        for &i in seen {
            for j in (-MOVED..=MOVED).step_by(2) { for k in (-MOVED..=MOVED).step_by(2) {
                let (x, y) = at(i, (k, j));
                if shape(i).like(white, x.round() as i32, y.round() as i32) < there(i) - 0.25 { continue }
                let b = shape(i).best(white, x, y, 1);
                let way = (k + b.1, j + b.2);
                if b.0 >= there(i) + 0.05 && !ways.contains(&way) { ways.push(way); }
            } }
        }
        let sum = |w: (i32, i32)| seen.iter().map(|&i| { let (x, y) = at(i, w); shape(i).best(white, x, y, 1).0 }).filter(|s| *s >= THERE - 0.1).sum::<f32>();
        let all: Vec<(f32, (i32, i32))> = ways.iter().map(|w| (sum(*w), *w)).collect();
        let best = *all.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        all.iter().all(|o| (o.1.0 - best.1.0).abs().max((o.1.1 - best.1.1).abs()) <= 3 || o.0 < best.0 - 0.5).then_some(best.1)
    }
}

/// Ground, and nothing drawn over it: not black, of about one brightness, with nothing in white or gold.
fn calm(px: &[u8], x: i32, y: i32) -> bool {
    let (mut n, mut one, mut two, mut signs) = (0.0f32, 0.0f32, 0.0f32, 0);
    for j in y - 13..=y + 13 { for i in x - 11..=x + 11 {
        if i < 0 || j < 0 || i >= WIDE as i32 || j >= WIDE as i32 { return false }
        let p = &px[(j as usize * WIDE + i as usize) * 4..][..3];
        let v = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
        n += 1.0; one += v; two += v * v;
        if p[0].min(p[1]).min(p[2]) >= 200 || p[0] >= 215 && p[0] as i32 - p[2] as i32 >= 70 { signs += 1; }
    } }
    let mean = one / n;
    mean > 28.0 && (two / n - mean * mean).max(0.0).sqrt() <= CALM && signs == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws them as the game does: white with a dark edge.
    fn draw(px: &mut [u8], s: &Shape, x: i32, y: i32, dark: u8, light: [u8; 3]) {
        let least = s.all.iter().map(|p| p.2).fold(f32::MAX, f32::min);
        let most = s.all.iter().map(|p| p.2).fold(f32::MIN, f32::max);
        for &(i, j, v) in &s.all { let p = &mut px[((y + j) as usize * WIDE + (x + i) as usize) * 4..][..3]; let t = (v - least) / (most - least); for c in 0..3 { p[c] = (dark as f32 * (1.0 - t) + light[c] as f32 * t) as u8; } }
    }
    fn ground() -> Vec<u8> { (0..WIDE * WIDE).flat_map(|i| [50 + (i % 7) as u8, 100 + (i / WIDE % 5) as u8, 60, 255]).collect() }
    fn spot(kind: Kind, x: f32, y: f32) -> Spot { Spot { kind, x, y, metres: x.hypot(y) as f64 * 0.4345, area: 1, leaves: true } }

    #[test]
    fn signs_ticks_and_marks_are_read() {
        let s = Shapes::new();
        let mut px = ground();
        const W: [u8; 3] = [245, 245, 245];
        let mid = HALF as i32;
        // All have moved by (3, -2).
        for (k, x, y) in [(0, -40, 0), (0, 40, 10), (1, 0, 50), (3, 5, -45)] { draw(&mut px, &s.signs[k], mid + x + 3, mid + y - 2, 30, W); }
        draw(&mut px, &s.corner, mid - 40 + 3, mid - 2, 30, W);
        draw(&mut px, &s.tick, mid + 40 + 3 + 9, mid + 10 - 2 + 9, 45, [90, 230, 170]);
        draw(&mut px, &s.up, mid + 3, mid + 50 - 2 - 15, 40, [250, 235, 170]);
        let spots = [spot(Kind::Tent, -40.0, 0.0), spot(Kind::Tent, 40.0, 10.0), spot(Kind::Puzzle, 0.0, 50.0), spot(Kind::Planet, 5.0, -45.0), spot(Kind::Wumi, -40.0, 45.0), Spot { leaves: false, ..spot(Kind::Wumi, 45.0, 45.0) }, Spot { area: 2, ..spot(Kind::Puzzle, -45.0, -40.0) }];
        assert_eq!(s.read(&px, &spots), Read { left: vec![0, 2, 3], ticked: vec![1], gone: vec![4], above: vec![2], below: vec![] });
        assert_eq!(s.read(&ground(), &spots), Read::default(), "where no sign is, nothing is known");
        assert_eq!(s.read(&px, &spots[4..5]), Read::default());
    }

    /// Of the owner's PC: minimaps, as `canon.py` cuts them out, with what is around the player.
    #[test]
    fn real_minimaps() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/蓝色星原/run/signs/");
        let Ok(list) = std::fs::read_to_string(format!("{folder}list.txt")) else { return };
        let s = Shapes::new();
        let mut said = String::new();
        for l in list.lines() {
            let mut parts = l.split('\t');
            let name = parts.next().unwrap();
            let px = std::fs::read(format!("{folder}{name}")).unwrap();
            let (ids, spots): (Vec<&str>, Vec<Spot>) = parts.map(|p| { let f: Vec<&str> = p.split(' ').collect(); let n = |i: usize| f[i].parse::<f64>().unwrap(); (f[0], Spot { kind: [Kind::Tent, Kind::Puzzle, Kind::Wumi, Kind::Planet][n(1) as usize], x: n(2) as f32, y: n(3) as f32, metres: n(4), area: n(5) as u64, leaves: f[6] == "1" }) }).unzip();
            let r = s.read(&px, &spots);
            let of = |v: &[usize]| v.iter().map(|i| ids[*i]).collect::<Vec<_>>().join(",");
            said.push_str(&format!("{name}\t{}\t{}\t{}\t{}\t{}\n", of(&r.left), of(&r.ticked), of(&r.gone), of(&r.above), of(&r.below)));
        }
        std::fs::write(format!("{folder}said.txt"), said).unwrap();
    }
}
