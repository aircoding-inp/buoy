//! 谕石水晶 on the opened map: where one was set the map has a violet circle of 237.5 m, and in it a sign, a white eye, for each 谕石 that is
//! still there; near the player there are such signs without one. So a sign says that a stone is left, and bare violet ground inside a
//! circle that it is collected. Everything here in pixels of a picture 1080 high.
//!
//! Measured on 554 opened maps (2026-12-30): the eyes are like the drawn one by 0.65 to 0.86 and lie within 5 pixels of where they belong, one
//! pixel to the right of their places and two above. Of 27 circles the radius was 236.5 to 239.6 m.
use crate::sign::{Sign, rgb};

pub const REACH: f64 = 237.5;
/// With more metres in a pixel nobody has seen yet whether the game still shows all eyes: only what is there counts then.
pub const FINE: f64 = 1.0;
/// Where an eye lies from its place, and by how much that may differ.
const OFF: (i32, i32) = (1, -2);
const MAY: i32 = 4;
const EYE: f32 = 0.62;
/// The same where none belongs, among the signs of shops: those are like it by at most 0.63. And how far from its place that is.
const STRAY: f32 = 0.64;
const NEAR: f32 = 9.0;
/// By how much its brightness varies at least: dark blocks and coloured signs can have its shape too.
const VARIES: f32 = 42.0;
/// An eye belongs to the stone nearest to it, unless another is nearly as near.
const ALONE: f32 = 8.0;
/// So far around a collected stone nothing but ground is seen, and so far from it no other eye.
const BARE: i32 = 14;
const CLEAR: f32 = 30.0;
/// So far from it the player's arrow does not stand either, in metres: it hides an eye.
const HE: f64 = 25.0;
/// So far inside the circle it lies.
const EDGE: f32 = 14.0;

#[derive(Default, Debug, PartialEq)]
pub struct Read { pub left: Vec<usize>, pub taken: Vec<usize>, pub circles: Vec<(f32, f32)> }

/// `px`: red, green, blue and one more of each pixel. `radius`: of a circle, or none if only eyes are looked for. `at`: where stones are.
/// `spots`: whether the circles are wanted even if they tell of no stone.
pub fn read(px: &[u8], (w, h): (usize, usize), radius: Option<f32>, at: &[(f32, f32)], spots: bool) -> Read {
    let mut out = Read::default();
    if px.len() != w * h * 4 || w < 200 || h < 200 { return out }
    let sign = Sign::eye();
    let inside = |s: &(f32, f32)| s.0 >= 40.0 && s.1 >= 40.0 && s.0 < w as f32 - 40.0 && s.1 < h as f32 - 40.0;
    let eyes: Vec<Option<(f32, f32)>> = at.iter().map(|s| {
        let from = (s.0.round() as i32 + OFF.0, s.1.round() as i32 + OFF.1);
        let e = sign.find(px, (w, h), from, MAY).filter(|e| inside(s) && e.score >= EYE && e.varies >= VARIES)?;
        Some(((from.0 + e.off.0) as f32, (from.1 + e.off.1) as f32))
    }).collect();
    let far = |a: &(f32, f32), b: &(f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    for (i, e) in eyes.iter().enumerate() {
        let Some(e) = e else { continue };
        let e = (e.0 - OFF.0 as f32, e.1 - OFF.1 as f32);
        if at.iter().enumerate().all(|(j, o)| j == i || far(o, &e) > far(&at[i], &e) + ALONE) { out.left.push(i); }
    }
    let Some(radius) = radius else { return out };
    let asked: Vec<usize> = (0..at.len()).filter(|&i| inside(&at[i]) && eyes.iter().flatten().all(|e| far(e, &at[i]) > CLEAR) && bare(px, w, at[i]) && !he(px, (w, h), at[i], (HE / REACH) as f32 * radius)).collect();
    if asked.is_empty() && !spots { return out }
    out.circles = circles(px, w, h, radius);
    out.taken = asked.into_iter().filter(|&i| out.circles.iter().any(|c| far(c, &at[i]) <= radius - EDGE)).collect();
    if !out.taken.is_empty() && stray(px, (w, h), &sign, at) { out.taken.clear(); }
    out
}

/// Whether an eye is seen on violet ground where no stone is known: then the map lies otherwise than was thought, or not all stones are known.
fn stray(px: &[u8], (w, h): (usize, usize), sign: &Sign, at: &[(f32, f32)]) -> bool {
    const EDGE: usize = 40;
    let least: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| p[0].min(p[1]).min(p[2])).collect();
    let violet = |i: usize| { let [r, g, b] = rgb(px, i); b - r >= 12 && b - g >= 12 };
    (EDGE..h - EDGE).any(|y| (y * w + EDGE..(y + 1) * w - EDGE).any(|i| {
        if least[i + 6] < 120 { return false }
        // White on all four sides of something dark, and violet around that.
        let white = least[i].saturating_add(50);
        [i + 6, i - 6, i + 6 * w, i - 5 * w].into_iter().all(|i| least[i] >= white.max(120))
            && [i - 13 * w - 13, i - 13 * w + 13, i + 13 * w - 13, i + 13 * w + 13].into_iter().filter(|&i| violet(i)).count() >= 3
            && sign.find(px, (w, h), ((i % w) as i32, y as i32), 1).is_some_and(|e| e.score >= STRAY && e.varies >= VARIES)
            && at.iter().all(|s| (s.0 + OFF.0 as f32 - (i % w) as f32).hypot(s.1 + OFF.1 as f32 - y as f32) > NEAR)
    }))
}

/// Whether the player's arrow is seen so near: its light yellow, as much of it as would show from under a sign.
fn he(px: &[u8], (w, h): (usize, usize), s: (f32, f32), near: f32) -> bool {
    let (x, y, n) = (s.0 as usize, s.1 as usize, near as usize);
    (y.saturating_sub(n)..(y + n).min(h)).flat_map(|y| (x.saturating_sub(n)..(x + n).min(w)).map(move |x| y * w + x))
        .filter(|&i| { let [r, g, b] = rgb(px, i); r >= 200 && r - g <= 60 && b >= 80 && r - b >= 40 }).take(30).count() == 30
}

/// Whether only the map is seen there, dyed violet all over: no sign, no name of a street, no edge of a circle.
fn bare(px: &[u8], w: usize, s: (f32, f32)) -> bool {
    let (x, y) = (s.0.round() as i32 + OFF.0, s.1.round() as i32 + OFF.1);
    (-BARE..=BARE).all(|dy| (-BARE..=BARE).all(|dx| {
        let [r, g, b] = rgb(px, (y + dy) as usize * w + (x + dx) as usize);
        b - r >= 12 && b - g >= 12 && b <= 185 && r <= 135 && (r - g).abs() <= 24
    }))
}

/// The middles of the circles of this radius: from where a whole ring of their light violet edge is seen.
fn circles(px: &[u8], w: usize, h: usize, radius: f32) -> Vec<(f32, f32)> {
    const STEP: usize = 4;
    const LOOKS: usize = 360;
    /// So much of what can be seen of a circle has to be there, and so many looks of it on the picture.
    const LEAST: f32 = 0.8;
    const SEEN: usize = 60;
    let (qw, qh) = (w / STEP, h / STEP);
    let mut edge = vec![0u8; qw * qh];
    for y in 0..qh * STEP { for x in 0..qw * STEP { let [r, g, b] = rgb(px, y * w + x); if b >= 150 && b - r >= 45 && b - g >= 45 && (r - g).abs() <= 24 { edge[y / STEP * qw + x / STEP] = 1; } } }
    let mut found: Vec<(f32, f32, f32)> = vec![];
    for r in [radius * 0.995, radius * 1.005] {
        let r = r / STEP as f32;
        let ring: Vec<(i32, i32)> = (0..LOOKS).map(|a| { let (s, c) = (a as f32 * std::f32::consts::TAU / LOOKS as f32).sin_cos(); ((r * c).round() as i32, (r * s).round() as i32) }).collect();
        // The middle may lie outside of the picture, but not by more than half of the radius.
        let m = (r / 2.0) as i32;
        let (cw, ch) = (qw as i32 + 2 * m, qh as i32 + 2 * m);
        let mut hits = vec![0u16; (cw * ch) as usize];
        for (i, _) in edge.iter().enumerate().filter(|e| *e.1 == 1) {
            let (x, y) = (i as i32 % qw as i32 + m, i as i32 / qw as i32 + m);
            for &(dx, dy) in &ring { if (0..cw).contains(&(x - dx)) && (0..ch).contains(&(y - dy)) { hits[((y - dy) * cw + x - dx) as usize] += 1; } }
        }
        for (i, &h) in hits.iter().enumerate().filter(|h| *h.1 as f32 >= LEAST * SEEN as f32) {
            let (x, y) = (i as i32 % cw - m, i as i32 / cw - m);
            let seen = ring.iter().filter(|r| (0..qw as i32).contains(&(x + r.0)) && (0..qh as i32).contains(&(y + r.1))).count();
            if seen >= SEEN && h as f32 >= LEAST * seen as f32 { found.push((h as f32 / seen as f32, (x as f32 + 0.5) * STEP as f32, (y as f32 + 0.5) * STEP as f32)); }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(f32, f32)> = vec![];
    for (_, x, y) in found { if out.iter().all(|o| (o.0 - x).hypot(o.1 - y) > 30.0) { out.push((x, y)); } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: f32 = 210.0;
    const W: usize = 700;

    /// Blocks and streets, a circle, and eyes; and a white street name.
    fn map(circle: bool, eyes: &[(i32, i32)], name: Option<(usize, usize)>) -> Vec<u8> {
        let mut px: Vec<u8> = (0..W * 600).flat_map(|i| {
            let far = ((i % W) as f32 - 340.0).hypot((i / W) as f32 - 300.0);
            let g = 25 + ((i % W / 50 + i / W / 50) % 2) as u8 * 20;
            if circle && (far - R).abs() < 2.0 { [165, 160, 240, 255] } else if circle && far < R { [g, g, g + 25, 255] } else { [g, g, g, 255] }
        }).collect();
        for &e in eyes { Sign::eye().paint(&mut px, W, e); }
        if let Some((x, y)) = name { for i in 0..12 { let at = (y * W + x + i) * 4; px[at..at + 3].fill(150); } }
        px
    }

    #[test]
    fn bare_ground_in_a_circle_is_a_stone_he_has() {
        let at = [(250.0, 300.0), (420.0, 220.0), (420.0, 380.0), (60.0, 60.0)];
        let r = read(&map(true, &[(252, 297)], None), (W, 600), Some(R), &at, false);
        assert_eq!((&r.left[..], &r.taken[..], r.circles.len()), (&[0][..], &[1, 2][..], 1), "{r:?}");
        let r = read(&map(false, &[(252, 297)], None), (W, 600), Some(R), &at, false);
        assert_eq!((&r.left[..], &r.taken[..]), (&[0][..], &[][..]), "without a circle bare ground says nothing");
        assert_eq!(read(&map(true, &[(252, 297)], None), (W, 600), None, &at, false).taken.len(), 0);
    }
    #[test]
    fn what_something_covers_or_what_lies_at_the_edge_is_not_told() {
        let at = [(420.0, 220.0), (340.0, 505.0)];
        let r = read(&map(true, &[], Some((415, 222))), (W, 600), Some(R), &at, false);
        assert_eq!((r.left.len(), r.taken.len()), (0, 0), "{r:?}");
    }
    #[test]
    fn where_the_player_stands_nothing_is_told() {
        let mut px = map(true, &[], None);
        for y in 0..12 { for x in 0..10 { let at = ((226 + y) * W + 422 + x) * 4; px[at..at + 3].copy_from_slice(&[255, 231, 150]); } }
        assert_eq!(read(&px, (W, 600), Some(R), &[(420.0, 220.0), (420.0, 380.0)], false).taken, [1]);
    }
    #[test]
    fn an_eye_where_no_stone_is_known_makes_all_uncertain() {
        let r = read(&map(true, &[(300, 400)], None), (W, 600), Some(R), &[(420.0, 220.0)], false);
        assert_eq!((r.circles.len(), r.taken.len()), (1, 0));
    }
    #[test]
    fn one_eye_of_two_stones_says_of_neither_which() {
        let r = read(&map(true, &[(251, 298)], None), (W, 600), Some(R), &[(248.0, 300.0), (253.0, 301.0)], false);
        assert_eq!((r.left.len(), r.taken.len()), (0, 0));
    }
}
