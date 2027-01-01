//! Which way the arrow points, by its own shape: a pale figure with a dark edge, compared with drawings of itself in all directions.
//!
//! What lies beside it is not compared, so a white floor or a sign that touches it does not matter. The three corners of an arrow are
//! often nearly alike: the notch and the lengths of its sides tell which of them is the tip.

/// Its pale parts, by their corners, in pixels of a picture 1440 high from the point it turns around while it points up; and how wide
/// the dark edge around them is. `light`: what tells one from the other. `points`: one that does not only says that he is there.
pub struct Shape { pub parts: &'static [&'static [(f32, f32)]], pub edge: f32, pub light: fn([i32; 3]) -> i32, pub points: bool }

/// Degrees from one drawing to the next; the top between two gives the rest.
const STEP: usize = 5;
const TURNS: usize = 360 / STEP;
/// So many cells beside the middle it is looked for: windows with a frame, and the game itself, move it by up to 6 of them. At first
/// on every second cell and in every third direction, then from the best `STARTS` by halves of a cell to where it looks most like itself.
const ASIDE: i32 = 7;
const STARTS: usize = 12;
/// It has to look so much like its drawing, 1 is the same, and by so much less like those in other directions, further than that many
/// drawings away. Of 13204 pictures of 终末地 no writing, sign or ground that has the arrow's colour around it came to 0.6; the arrows of 142
/// sharp ones came to 0.63 and more, those of 129 of 异环 to 0.71. A lamp and a fire in 燕云 came to 0.64 without leading.
const ALIKE: f32 = 0.6;
const AHEAD: f32 = 0.1;
const OTHERS: usize = 4;
/// So much is enough if nobody asks for the direction: the pin of 无限暖暖 came to 0.9 and more, everything else there to 0.48.
const SAME: f32 = 0.75;
/// If one of the best four starts comes to this, the others are left out.
const PLAIN: f32 = 0.8;
/// Cells that differ less than this from their mean, squared, show nothing: plain ground does by up to 5.
const FLAT: f32 = 60.0;

/// Its cells, and how pale each is beside the mean of all; the squares of that come to 1.
struct Drawing(Vec<(u16, u16, f32)>);
pub struct Drawn { side: usize, light: fn([i32; 3]) -> i32, pub points: bool, all: Vec<Drawing> }
/// `x`, `y`: how many cells beside the middle, or for a wider picture beside that of its left end.
#[derive(Clone, Copy, Debug)]
pub struct Found { pub turn: Option<f32>, pub x: f32, pub y: f32, pub like: f32, pub ahead: f32 }
impl Found { pub fn sure(&self) -> bool { self.like >= ALIKE && self.ahead >= AHEAD || self.turn.is_none() && self.like >= SAME } }

/// How pale the cells are, with those at the edge again outside of it.
struct Pale { px: Vec<f32>, wide: usize }
impl Pale {
    fn new(px: impl Iterator<Item = f32>, wide: usize, high: usize) -> Pale {
        let px: Vec<f32> = px.collect();
        let edge = ASIDE as usize + 1;
        let to = |i: usize, n: usize| i.saturating_sub(edge).min(n - 1);
        Pale { px: (0..high + 2 * edge).flat_map(|y| { let px = &px; (0..wide + 2 * edge).map(move |x| px[to(y, high) * wide + to(x, wide)]) }).collect(), wide: wide + 2 * edge }
    }
}

impl Drawn {
    /// `side`: how many cells a picture is high, with the point in its middle; `cell`: how large one is.
    pub fn new(shape: &Shape, side: usize, cell: f32) -> Drawn {
        Drawn { side, light: shape.light, points: shape.points, all: (0..TURNS).map(|t| {
            let (s, c) = ((t * STEP) as f32).to_radians().sin_cos();
            let middle = (side as f32 - 1.0) / 2.0;
            let cells: Vec<(u16, u16, f32)> = (0..side * side).filter_map(|i| {
                let (x, y) = (((i % side) as f32 - middle) * cell, ((i / side) as f32 - middle) * cell);
                let off = shape.parts.iter().map(|p| outside(p, x * c + y * s, y * c - x * s)).fold(f32::MAX, f32::min);
                (off < shape.edge).then_some(((i % side) as u16, (i / side) as u16, (0.5 - off / cell).clamp(0.0, 1.0)))
            }).collect();
            let mean = cells.iter().map(|c| c.2).sum::<f32>() / cells.len() as f32;
            let all = cells.iter().map(|c| (c.2 - mean).powi(2)).sum::<f32>().sqrt();
            Drawing(cells.into_iter().map(|(x, y, v)| (x, y, (v - mean) / all)).collect())
        }).collect() }
    }
    /// Where it looks most like itself; the best first. `px`: the colour of each cell, `side` high; a wider picture is looked through along
    /// its whole length, and may have several.
    pub fn find(&self, px: &[[i32; 3]]) -> Vec<Found> {
        let wide = px.len() / self.side;
        let last = (wide - self.side) as i32;
        let px = Pale::new(px.iter().map(|p| (self.light)(*p) as f32), wide, self.side);
        // In halves of a cell.
        let mut starts: Vec<(f32, usize, (i32, i32))> = (1 - ASIDE..=last + ASIDE - 1).step_by(2).flat_map(|x| (1 - ASIDE..ASIDE).step_by(2).map(move |y| (2 * x, 2 * y)))
            .map(|at| { let (like, t) = self.top(&px, at, 3); (like, t, at) }).collect();
        starts.sort_by(|a, b| b.0.total_cmp(&a.0));
        // In a wider one those of other places have their turn too.
        let mut from: Vec<(f32, usize, (i32, i32))> = vec![];
        for s in starts { if from.iter().filter(|f| (f.2.0 - s.2.0).abs() <= 4 * ASIDE).count() < STARTS { from.push(s); } }
        let mut all: Vec<Found> = vec![];
        for (_, t, at) in from {
            all.push(self.climb(&px, last, t, at));
            if last == 0 && all.len() >= 4 && all.iter().any(|f| f.sure() && f.like >= PLAIN) { break }
        }
        all.sort_by(|a, b| b.like.total_cmp(&a.like));
        // A part of one that is sure looks a little like it too.
        let mut found: Vec<Found> = vec![];
        for f in all { if found.iter().all(|o| !o.sure() || (o.x - f.x).hypot(o.y - f.y) > 2.0 * ASIDE as f32) { found.push(f); } }
        found
    }
    fn top(&self, px: &Pale, at: (i32, i32), step: usize) -> (f32, usize) { (0..self.all.len()).step_by(step).map(|t| (self.all[t].like(px, at), t)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap() }
    fn climb(&self, px: &Pale, last: i32, mut best: usize, mut at: (i32, i32)) -> Found {
        let n = self.all.len();
        let mut like = self.all[best].like(px, at);
        loop {
            let was = like;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (0, 0)] {
                let to = (at.0 + dx, at.1 + dy);
                if to.0 < -2 * ASIDE || to.0 > 2 * (last + ASIDE) || to.1.abs() > 2 * ASIDE { continue }
                for t in [(best + n - 1) % n, best, (best + 1) % n] {
                    let l = self.all[t].like(px, to);
                    if l > like { (like, best, at) = (l, t, to); }
                }
            }
            if like > was { continue }
            // There another direction may look better than those beside it.
            let (l, t) = self.top(px, at, 1);
            if l > like { (like, best) = (l, t); } else { break }
        }
        let (x, y) = (at.0 as f32 / 2.0, at.1 as f32 / 2.0);
        // Farther off it may look more like it still.
        let out = at.0 == -2 * ASIDE || at.0 == 2 * (last + ASIDE) || at.1.abs() == 2 * ASIDE;
        let all: Vec<f32> = self.all.iter().map(|d| d.like(px, at)).collect();
        let apart = |t: usize| { let d = t.abs_diff(best); d.min(n - d) };
        let next = (0..n).filter(|t| apart(*t) > OTHERS).map(|t| all[t]).fold(f32::MIN, f32::max);
        let (l, r) = (all[(best + n - 1) % n], all[(best + 1) % n]);
        let bend = l - 2.0 * like + r;
        let between = if bend < 0.0 { (l - r) / (2.0 * bend) } else { 0.0 };
        Found { turn: self.points.then_some(((best as f32 + between) * STEP as f32).rem_euclid(360.0)), x, y, like, ahead: if out { 0.0 } else { like - next } }
    }
}
impl Drawing {
    /// `at`: so many halves of a cell beside the middle.
    fn like(&self, px: &Pale, at: (i32, i32)) -> f32 {
        let from = ((at.1 >> 1) + ASIDE + 1) as usize * px.wide + ((at.0 >> 1) + ASIDE + 1) as usize;
        let (right, down) = ((at.0 & 1) as usize, (at.1 & 1) as usize * px.wide);
        let n = self.0.len() as f32;
        let (mut both, mut sum, mut squares) = (0.0, 0.0, 0.0);
        for &(x, y, v) in &self.0 {
            let i = from + y as usize * px.wide + x as usize;
            let p = if right + down == 0 { px.px[i] } else { (px.px[i] + px.px[i + right] + px.px[i + down] + px.px[i + right + down]) / 4.0 };
            both += p * v; sum += p; squares += p * p;
        }
        // The drawing's own mean is 0.
        both / (squares - sum * sum / n).max(FLAT * n).sqrt()
    }
}

/// How far a point lies outside a figure; negative inside.
fn outside(shape: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for (i, &(ax, ay)) in shape.iter().enumerate() {
        let (bx, by) = shape[(i + 1) % shape.len()];
        let (ex, ey) = (bx - ax, by - ay);
        if (ay > y) != (by > y) && x < ex * (y - ay) / ey + ax { inside = !inside; }
        let t = (((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        d = d.min((x - ax - t * ex).hypot(y - ay - t * ey));
    }
    if inside { -d } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARROW: Shape = Shape { parts: &[&[(0.0, -13.2), (11.1, 14.8), (0.0, 9.8), (-11.1, 14.8)]], edge: 2.6, light: |[r, g, b]| r.min(g).min(b), points: true };
    /// Arrows that point there, so many cells beside the middle of the left end, on this ground.
    fn picture(wide: i32, arrows: &[(f32, (f32, f32))], ground: impl Fn(f32, f32) -> f32) -> Vec<[i32; 3]> {
        (0..48 * wide).map(|i| {
            let (x, y) = ((i % wide) as f32 - 23.5, (i / wide) as f32 - 23.5);
            let off = arrows.iter().map(|(turn, at)| { let ((s, c), x, y) = (turn.to_radians().sin_cos(), x - at.0, y - at.1); outside(ARROW.parts[0], x * c + y * s, y * c - x * s) }).fold(f32::MAX, f32::min);
            [if off < 2.0 { 100.0 + 155.0 * (0.5 - off).clamp(0.0, 1.0) } else { ground(x, y) } as i32; 3]
        }).collect()
    }
    /// Report 34: he stands in a hall whose floor is as white as the arrow, or at its edge, or a white sign touches it.
    #[test]
    fn on_a_white_floor() {
        let arrow = Drawn::new(&ARROW, 48, 1.0);
        for ground in [|_: f32, _: f32| 255.0, |x: f32, _: f32| if x > 3.0 { 250.0 } else { 40.0 }, |x: f32, y: f32| if (x - 9.0).hypot(y - 9.0) < 8.0 { 255.0 } else { 90.0 + 50.0 * (x * 0.31).sin() * (y * 0.23).cos() }] {
            for turn in (0..360).step_by(11).map(|t| t as f32 + 0.6) {
                for aside in [(0.0, 0.0), (-1.0, 0.5), (4.5, 6.0)] {
                    let f = arrow.find(&picture(48, &[(turn, aside)], ground))[0];
                    assert!(f.sure() && ((f.turn.unwrap() - turn + 540.0).rem_euclid(360.0) - 180.0).abs() < 2.5 && (f.x - aside.0).hypot(f.y - aside.1) < 1.0, "{turn} at {aside:?}: {f:?}");
                }
            }
        }
    }
    #[test]
    fn what_is_no_arrow() {
        let arrow = Drawn::new(&ARROW, 48, 1.0);
        let of = |f: fn(f32, f32) -> bool| picture(48, &[], |x, y| if f(x, y) { 250.0 } else { 60.0 });
        for (name, px) in [("nothing", vec![[200; 3]; 48 * 48]), ("a disc", of(|x, y| x.hypot(y) < 9.0)), ("a square", of(|x, y| x.abs().max(y.abs()) < 8.0)), ("a beam", of(|x, _| x.abs() < 5.0)), ("a floor's edge", of(|x, y| x + 0.4 * y > 2.0)), ("a ring", of(|x, y| (6.0..10.0).contains(&x.hypot(y))))] {
            assert!(arrow.find(&px).iter().all(|f| !f.sure()), "{name}");
        }
    }
    /// On a phone nobody knows how far from the side it is.
    #[test]
    fn along_a_strip() {
        let arrow = Drawn::new(&ARROW, 48, 1.0);
        for (at, turn) in [(-4.0, 10.0), (0.0, 0.0), (17.0, 40.0), (63.0, 200.0), (92.0, 300.0)] {
            let sure: Vec<Found> = arrow.find(&picture(140, &[(turn, (at, 0.0))], |x, y| 90.0 + 40.0 * (x * 0.2).sin() * (y * 0.3).cos())).into_iter().filter(Found::sure).collect();
            assert!(!sure.is_empty() && sure.iter().all(|f| (f.x - at).abs() < 1.0), "{at}: {sure:?}");
        }
        let two: Vec<Found> = arrow.find(&picture(140, &[(0.0, (10.0, 0.0)), (90.0, (80.0, 2.0))], |_, _| 60.0)).into_iter().filter(Found::sure).collect();
        assert!([10.0, 80.0].iter().all(|at| two.iter().any(|f| (f.x - at).abs() < 1.0)), "{two:?}");
    }
}
