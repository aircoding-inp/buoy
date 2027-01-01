//! What to do next on a way that somebody has walked, as one says it to a driver: 「前面右转」, 「马上右转，然后穿过门」, 「现在右转」. When
//! that is said follows from how many seconds he still needs, not from metres: who runs hears it further away than who walks.

use crate::data::Spot;

/// Metres on both sides of a point over which it is seen where the way goes: a corner that somebody walks is round, and a position trembles
/// by less than a metre, which must not make a turn.
const AROUND: f64 = 5.0;
/// Degrees that are still straight on, and those from which on one goes back.
const STRAIGHT: f64 = 35.0;
const BACK: f64 = 150.0;
/// Metres: two bends that are so near are one.
const ONE: f64 = 8.0;
/// Seconds before it, and how it is said then. Half a second more than three, so that the last one can come at the point itself and still leave the gap.
const AHEAD: [(f64, &str); 3] = [(10.0, "前面"), (3.5, "马上"), (0.5, "现在")];
/// Between two sentences.
const GAP_MS: u64 = 3000;
/// What follows within so many seconds would come too late with a sentence of its own.
const THEN: f64 = 6.0;
/// Metres a second: who stands before a turn is told of it too.
const SLOWEST: f64 = 1.5;
/// Metres past a point, or a part of a second, during which it still stands there; and those from which on nothing new is said of it.
const PAST: (f64, f64) = (2.0, 0.5);
const LATE: f64 = 1.0;

/// A point of a way: where, if anybody knows, how one comes to it in the words of `route@1`, and what somebody has written there.
#[derive(Clone, Default)]
pub struct Point { pub at: Option<Spot>, pub how: String, pub words: String }

/// Something to do at a point, so many metres along the way. `own`: in the words of whoever has put a sign there.
#[derive(Clone, PartialEq, Debug)]
pub struct Step { pub point: usize, pub along: f64, pub word: String, pub own: bool }

/// Metres from the first point to each.
pub fn lengths(points: &[Point]) -> Vec<f64> {
    let mut sum = 0.0;
    points.iter().enumerate().map(|(i, p)| { if i > 0 && let (Some(a), Some(b)) = (points[i - 1].at, p.at) && a.chart == b.chart { sum += a.flat(&b); } sum }).collect()
}

/// Through a door he may go in or out.
fn word(how: &str) -> &'static str { match how { "up" => "上去", "door" => "穿过门", _ => crate::how(how) } }

/// What has to be done along the way, in this order.
pub fn cut(points: &[Point]) -> Vec<Step> {
    let along = lengths(points);
    let mut all: Vec<Step> = vec![];
    for (i, p) in points.iter().enumerate() {
        if !p.words.is_empty() { all.push(Step { point: i, along: along[i], word: p.words.clone(), own: true }); }
        // How one comes to the next point has to be known at this one. The words of a sign at a door mostly say that already.
        let Some(next) = points.get(i + 1) else { break };
        if !word(&next.how).is_empty() && (p.words.is_empty() || next.how != "door") { all.push(Step { point: i, along: along[i], word: word(&next.how).into(), own: false }); }
    }
    let on = |i: usize, chart: usize| points[i].at.filter(|a| a.chart == chart);
    let mut bends: Vec<(usize, f64)> = vec![];
    for i in 1..points.len().saturating_sub(1) {
        let Some(p) = points[i].at else { continue };
        let Some(a) = (0..i).rev().map_while(|j| Some((j, on(j, p.chart)?))).find(|a| along[i] - along[a.0] >= AROUND) else { continue };
        let Some(b) = (i + 1..points.len()).map_while(|j| Some((j, on(j, p.chart)?))).find(|b| along[b.0] - along[i] >= AROUND) else { continue };
        // Clockwise from north, as everywhere: y grows to the south.
        let to = |a: &Spot, b: &Spot| (b.x - a.x).atan2(a.y - b.y).to_degrees();
        let turn = (to(&p, &b.1) - to(&a.1, &p) + 180.0).rem_euclid(360.0) - 180.0;
        if turn.abs() <= STRAIGHT { continue }
        match bends.last_mut() {
            Some(l) if along[i] - along[l.0] <= ONE && l.1.signum() == turn.signum() => if turn.abs() > l.1.abs() { *l = (i, turn) },
            _ => bends.push((i, turn)),
        }
    }
    all.extend(bends.into_iter().map(|(i, turn)| Step { point: i, along: along[i], word: if turn.abs() >= BACK { "掉头" } else if turn > 0.0 { "右转" } else { "左转" }.into(), own: false }));
    all.sort_by(|a, b| a.along.total_cmp(&b.along).then(a.point.cmp(&b.point)));
    all
}

/// What is said of which step: where that is, how near it was when it was said, and from how far away it was said first.
struct Said { at: Option<Spot>, word: String, near: usize, far: f64, text: String }

/// Says each thing when it is time for it, one at a time.
#[derive(Default)]
pub struct Says { now: Option<Said>, last: Option<u64>, /// When the next one may come that waits already.
    waits: Option<u64>, /// What the last sentence told him to do at once, by point and word.
    told: Vec<(Option<Spot>, String)> }

impl Says {
    pub fn text(&self) -> Option<&str> { self.now.as_ref().map(|s| s.text.as_str()) }
    pub fn waits(&self) -> Option<u64> { self.waits }
    /// Whether he has just been told to do this.
    pub fn told(&self, at: Option<Spot>, word: &str) -> bool { self.told.iter().any(|t| t.0 == at && t.1 == word) }
    pub fn hush(&mut self) { (self.now, self.waits) = (None, None); }
    /// He is so many metres along the way, and so fast.
    pub fn hear(&mut self, now: u64, points: &[Point], at: f64, speed: f64) {
        self.waits = None;
        let (all, speed) = (cut(points), speed.max(SLOWEST));
        let mut ahead = all.iter().skip_while(|s| s.along < at - PAST.0.max(PAST.1 * speed));
        let Some(s) = ahead.next() else { return self.hush() };
        let far = (s.along - at).max(0.0);
        let mut near = AHEAD.iter().filter(|a| far <= a.0 * speed).count();
        // Those of a sign are said once.
        if s.own { near = near.min(1); }
        // Once said it stays, however slowly he goes on, until he is past it or well back. Another way may lead over the same point.
        let old = self.now.take().filter(|o| o.at == points[s.point].at && o.word == s.word && far <= o.far * 1.5 + 10.0);
        // Said late, the first one would only keep the second from coming in time.
        if near == 1 && !s.own && old.is_none() && far < AHEAD[1].0 * speed + GAP_MS as f64 / 1000.0 * speed { near = 0; }
        if near <= old.as_ref().map_or(0, |o| o.near) || at > s.along + LATE { self.now = old; return }
        if let Some(free) = self.last.map(|l| l + GAP_MS).filter(|f| now < *f) { (self.now, self.waits) = (old, Some(free)); return }
        let next = ahead.next().filter(|n| n.along - s.along <= THEN * speed);
        let then = next.map_or(String::new(), |n| format!("，然后{}", n.word));
        self.told = [Some(s), next].into_iter().flatten().filter(|_| near > 1 || s.own).map(|s| (points[s.point].at, s.word.clone())).collect();
        let text = format!("{}{}{then}", if s.own { "" } else { AHEAD[near - 1].1 }, s.word);
        self.now = Some(Said { at: points[s.point].at, word: s.word.clone(), near, far: old.map_or(far, |o| o.far), text });
        self.last = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way in compass words: so many metres each, with a point every two metres and a metre's tremble across it.
    fn way(legs: &[(&str, f64)]) -> Vec<Point> {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0);
        let mut all = vec![Point { at: Some(Spot::default()), ..Point::default() }];
        for (to, far) in legs {
            let (dx, dy) = match *to { "north" => (0.0, -1.0), "east" => (1.0, 0.0), "south" => (0.0, 1.0), _ => (-1.0, 0.0) };
            for _ in 0..(far / 2.0) as usize { (x, y, n) = (x + 2.0 * dx, y + 2.0 * dy, n + 1); let t = [0.4, -0.3, 0.0, -0.4, 0.3][n % 5]; all.push(Point { at: Some(Spot { x: x + t * dy, y: y + t * dx, ..Spot::default() }), ..Point::default() }); }
        }
        all
    }
    /// All that is said to somebody who goes along it so fast, five times a second: how many metres along the way he was, when, and what.
    fn walk(way: &[Point], speed: f64) -> Vec<(f64, u64, String)> {
        let (mut says, mut all, end) = (Says::default(), Vec::<(f64, u64, String)>::new(), *lengths(way).last().unwrap());
        let mut before = None;
        for i in 0u64.. {
            let (now, at) = (i * 200, speed * i as f64 / 5.0);
            if at > end { break }
            says.hear(now, way, at, speed);
            let new = says.text().map(String::from);
            if new != before && let Some(t) = &new { all.push((at, now, t.clone())); }
            before = new;
        }
        assert!(all.windows(2).all(|w| w[1].1 - w[0].1 >= GAP_MS), "{speed} m/s: two at once: {all:?}");
        all
    }

    #[test]
    fn who_runs_hears_it_further_away_and_as_long_before() {
        for speed in [2.0, 5.0, 9.0] {
            let w = way(&[("north", 160.0), ("east", 200.0)]);
            let (all, turn) = (walk(&w, speed), cut(&w)[0].along);
            assert_eq!(all.iter().map(|a| a.2.as_str()).collect::<Vec<_>>(), ["前面右转", "马上右转", "现在右转"], "{speed} m/s");
            let left: Vec<f64> = all.iter().map(|a| (turn - a.0) / speed).collect();
            assert!((9.7..=10.0).contains(&left[0]) && (3.0..=3.5).contains(&left[1]) && (0.0..=0.5).contains(&left[2]), "{speed} m/s: {left:?}");
        }
    }
    #[test]
    fn left_and_right_are_those_of_the_player() {
        for (a, b, word) in [("north", "east", "右转"), ("north", "west", "左转"), ("east", "south", "右转"), ("south", "east", "左转"), ("west", "north", "右转"), ("east", "north", "左转")] {
            assert_eq!(cut(&way(&[(a, 40.0), (b, 40.0)])).iter().map(|s| s.word.as_str()).collect::<Vec<_>>(), [word], "{a}, then {b}");
        }
    }
    #[test]
    fn a_trembling_straight_way_says_nothing() { assert!(walk(&way(&[("east", 100.0)]), 4.0).is_empty()); }
    #[test]
    fn what_follows_at_once_is_said_with_it() {
        let mut w = way(&[("north", 80.0), ("east", 60.0)]);
        // A door ten metres behind the turn, and a sign with words well after that.
        w[46].how = "door".into();
        w[66].words = "从东门进".into();
        let all: Vec<String> = walk(&w, 5.0).into_iter().map(|a| a.2).collect();
        assert_eq!(all, ["前面右转，然后穿过门", "马上右转，然后穿过门", "现在右转，然后穿过门", "从东门进"]);
        // Who walks has time for both.
        let all: Vec<String> = walk(&w, 1.6).into_iter().map(|a| a.2).collect();
        assert_eq!(all[..5], ["前面右转", "马上右转", "现在右转", "马上穿过门", "现在穿过门"]);
    }
    #[test]
    fn who_stops_before_a_turn_is_not_told_again() {
        let (w, mut says) = (way(&[("north", 100.0), ("east", 40.0)]), Says::default());
        says.hear(0, &w, 60.0, 5.0);
        assert_eq!(says.text(), Some("前面右转"));
        for i in 1..50 { says.hear(i * 200, &w, 62.0, if i % 3 == 0 { 1.0 } else { 0.0 }); assert_eq!(says.text(), Some("前面右转")); }
        // He goes back: what he has heard is no longer true, and holds again when he comes once more.
        says.hear(11_000, &w, 0.0, 5.0);
        assert_eq!(says.text(), None);
    }
}
