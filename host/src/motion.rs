//! When something that is shown has to be painted anew, and how it moves in between. The same on every system.

use crate::draw::canvas::Spot;
use crate::overlay::{Marks, Panel, Piece, View, same};
use crate::picture::Rect;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

/// Views first: they lie below the panels.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key { pub panel: bool, pub plugin: String, pub id: String }

/// On which what is painted depends, apart from the scene.
#[derive(Clone, PartialEq)]
pub struct Under { pub skin: usize, pub size: (u32, u32), pub moving: bool }

/// How long a slide may take, in seconds: as long as the last one was ago, so that it ends when the next begins.
pub fn pace(last: Instant, now: Instant) -> f64 { (now - last).as_secs_f64().clamp(0.03, 0.3) }

/// Numbers on their way to others.
pub struct Glide<const N: usize> { pub from: [f64; N], pub to: [f64; N], pub begun: Instant, pub secs: f64 }

impl<const N: usize> Glide<N> {
    pub fn rest(at: [f64; N], now: Instant) -> Self { Glide { from: at, to: at, begun: now, secs: 0.0 } }
    pub fn at(&self, now: Instant) -> [f64; N] {
        let part = if self.secs > 0.0 { ((now - self.begun).as_secs_f64() / self.secs).min(1.0) } else { 1.0 };
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * part)
    }
    /// How many seconds it still takes.
    pub fn left(&self, now: Instant) -> f64 { (self.secs - (now - self.begun).as_secs_f64()).max(0.0) }
}
/// The same direction as `to`, the short way from `from`.
pub fn short(from: f64, to: f64) -> f64 { from + (to - from + 180.0).rem_euclid(360.0) - 180.0 }

/// How what is shown at `then` (origin and turn of a view) differs from what is painted for `now`: moved by so many pixels, then turned
/// by so many degrees around the middle. `per`: chart units for a pixel.
pub fn before(then: [f64; 3], now: [f64; 3], per: f64) -> [f64; 3] {
    let ((x, y), (sin, cos)) = (((now[0] - then[0]) / per, (now[1] - then[1]) / per), then[2].to_radians().sin_cos());
    [x * cos + y * sin, y * cos - x * sin, now[2] - then[2]]
}

#[derive(Clone)]
pub struct Seen { pub view: View, pub marks: Vec<(String, Arc<Marks>)>, pub player: Option<(f64, f64)> }

impl Seen {
    pub fn same(&self, o: &Seen) -> bool {
        let (a, b) = (&self.view, &o.view);
        a.chart == b.chart && same(&a.on, &b.on) && a.round == b.round && (a.origin.x, a.origin.y, a.scale, a.turn) == (b.origin.x, b.origin.y, b.scale, b.turn) && self.player == o.player
            && self.marks.len() == o.marks.len() && self.marks.iter().zip(&o.marks).all(|(a, b)| a.0 == b.0 && (Arc::ptr_eq(&a.1, &b.1) || a.1 == b.1))
    }
}

/// Whether one of these pictures of a plugin is among those that have become others.
pub fn other<'a>(of: &BTreeSet<(String, String)>, plugin: &str, mut images: impl Iterator<Item = &'a str>) -> bool { !of.is_empty() && images.any(|i| of.contains(&(plugin.to_string(), i.to_string()))) }

/// The same, but that arrows may point elsewhere.
pub fn alike(a: &Panel, b: &Panel) -> bool {
    same(&a.at, &b.at) && a.movable == b.movable && a.pieces.len() == b.pieces.len()
        && a.pieces.iter().zip(&b.pieces).all(|(a, b)| match (a, b) { (Piece::Arrow(_, a), Piece::Arrow(_, b)) => a == b, _ => a == b })
}

pub fn wide(s: &Spot) -> Rect { let (x, y) = (s.x.floor(), s.y.floor()); Rect { x: x as i32, y: y as i32, w: (s.right().ceil() - x) as u32, h: (s.bottom().ceil() - y) as u32 } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_short_way_round() {
        assert_eq!((short(350.0, 10.0), short(10.0, 350.0), short(0.0, 720.0), short(30.0, 45.0)), (370.0, -10.0, 0.0, 45.0));
    }
    #[test]
    fn on_the_way() {
        let t = Instant::now();
        let g = Glide { from: [0.0], to: [10.0], begun: t, secs: 0.2 };
        assert_eq!((g.at(t)[0], g.at(t + Duration::from_millis(100))[0].round(), g.at(t + Duration::from_secs(9))[0]), (0.0, 5.0, 10.0));
        assert_eq!((g.left(t), (g.left(t + Duration::from_millis(150)) * 100.0).round(), g.left(t + Duration::from_secs(9))), (0.2, 5.0, 0.0));
        assert_eq!((pace(t, t), pace(t, t + Duration::from_millis(100)), pace(t, t + Duration::from_secs(9))), (0.03, 0.1, 0.3));
    }
    /// What is painted for the new place, moved and turned by this, lies where the old place has it.
    #[test]
    fn a_map_slides_from_where_it_was() {
        let (then, now, per) = ([100.0, 50.0, 20.0], [103.0, 48.0, 32.0], 0.4);
        let at = |v: [f64; 3], x: f64, y: f64| { let ((x, y), (s, c)) = (((x - v[0]) / per, (y - v[1]) / per), v[2].to_radians().sin_cos()); (x * c + y * s, y * c - x * s) };
        let [dx, dy, turn] = before(then, now, per);
        for (x, y) in [(100.0, 50.0), (130.0, 20.0), (90.0, 77.0)] {
            let ((px, py), (s, c)) = (at(now, x, y), turn.to_radians().sin_cos());
            let (sx, sy) = (px * c - py * s + dx, px * s + py * c + dy);
            let old = at(then, x, y);
            assert!((sx - old.0).abs() < 1e-9 && (sy - old.1).abs() < 1e-9, "{sx} {sy} {old:?}");
        }
    }
}
