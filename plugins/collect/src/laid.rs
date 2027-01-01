//! A way that the player has laid himself, as `route@1` gives it: he is led along all of it, or past what he has collected and has not chosen. Who leaves it is led to
//! the nearest stop that is still to come, never back.
use crate::data::{LEVEL, Spot};
use crate::route::Marked;
use crate::ways::Ways;
use buoy::json::Value;

// Metres.
/// So near to a point that is only to be passed he has passed it.
const PASS: f64 = 6.0;
/// So much further away from the next stop than he has been, he has left the way.
const OFF: f64 = 60.0;
/// Who stands at the place itself does not go back for the points before it.
const AT: f64 = 8.0;
/// So near he has to be to a place that grows again to have been there, and so far away again to have left it.
const THERE: (f64, f64) = (8.0, 13.0);
/// So near a point is to where the links begin that lead to the place after it: from there on they lead.
const JOINS: f64 = 30.0;
/// Going on beside a point, no further from the way than this, he has passed it too.
const BESIDE: f64 = 25.0;

/// `place`: nothing for one that is only to be passed. `how` he comes there from the one before. `lacks`: a place that this map does not
/// have or that is gone, by what it is; he is led to where it lies all the same, as somebody has put it into the route.
#[derive(Clone, PartialEq, Debug)]
pub struct Stop { pub place: Option<usize>, pub at: Spot, pub how: String, pub lacks: Option<String> }
impl Stop {
    /// Only a point on the way to what comes after it.
    fn via(&self) -> bool { self.place.is_none() && self.lacks.is_none() }
}

pub struct Laid {
    pub name: String,
    pub id: String,
    /// To every stop, also to what he has collected already. Only `turn` changes it.
    pub whole: bool,
    /// What he had collected when he came to this round: there he is led all the same if it is `whole`. Empty until it is looked at.
    had: Vec<bool>,
    round: bool,
    pub stops: Vec<Stop>,
    /// Points that links make needless.
    skip: Vec<bool>,
    /// Behind him, in this round.
    done: Vec<bool>,
    next: usize,
    /// Not the first round: what grows again, nobody knows when, may be there again though it is marked.
    again: bool,
    begun: bool,
    /// He is at the next stop.
    there: bool,
    closest: f64,
}

impl Laid {
    /// None: there is nothing on it that this map has.
    pub fn read(v: &Value, d: &Ways) -> Option<Laid> {
        let stops: Vec<Stop> = v["stops"].as_array()?.iter().filter_map(|s| {
            let place = s["id"].as_str().and_then(|id| d.places.iter().position(|p| p.id == id && !p.gone));
            let at = match place { Some(p) => d.places[p].at, None => d.locate(s)? };
            let lacks = s["id"].as_str().filter(|_| place.is_none()).map(|_| d.kinds.iter().find(|k| Some(k.id.as_str()) == s["kind"].as_str()).map_or("路线上的一处", |k| &k.name).to_string());
            Some(Stop { place, at, lacks, how: s["how"].as_str().unwrap_or("").into() })
        }).collect();
        if stops.is_empty() { return None }
        let mut l = Laid { name: v["name"].as_str().unwrap_or("").into(), id: v["id"].as_str().unwrap_or("").into(), whole: false, had: vec![], round: v["loop"] == true, skip: vec![false; stops.len()], done: vec![false; stops.len()], stops, next: 0, again: false, begun: false, there: false, closest: f64::INFINITY };
        l.join(d);
        Some(l)
    }
    /// Each leg to a place goes by the links that lead there. Points that he has laid on the way go up to where these begin.
    pub fn join(&mut self, d: &Ways) {
        for i in 0..self.stops.len() {
            let Some(p) = self.stops[i].place else { continue };
            self.stops[i].at = d.spot(p);
            let before = self.from(i)..i;
            self.skip[before.clone()].fill(false);
            if !d.known(p) { continue }
            let far = |k: usize| d.beginnings(p).filter(|b| d.beside(b, &self.stops[k].at)).map(|b| b.flat(&self.stops[k].at)).fold(f64::INFINITY, f64::min);
            if let Some(k) = before.clone().filter(|&k| far(k) <= JOINS).min_by(|&a, &b| far(a).total_cmp(&far(b))) { self.skip[k + 1..i].fill(true); }
        }
    }
    pub fn places(&self) -> impl Iterator<Item = usize> { self.stops.iter().filter_map(|s| s.place) }
    fn open(&self, i: usize, d: &Ways, m: &Marked) -> bool {
        !self.done[i] && !self.skip[i] && self.stops[i].place.is_none_or(|p| !m.later[p] && (self.whole || !m.off[p]) && (!m.got[p] || self.had(i) || self.again && { let k = &d.kinds[d.places[p].kind]; k.again && k.every.is_none() }))
    }
    /// He is led there though it is collected.
    fn had(&self, i: usize) -> bool { self.whole && self.had.get(i) == Some(&true) }
    fn look(&mut self, m: &Marked) { self.had = self.stops.iter().map(|s| s.place.is_some_and(|p| m.got[p])).collect(); }
    /// Nobody goes back for what was collected long ago.
    fn past(&mut self, to: usize) { if !self.round { self.had.iter_mut().take(to).for_each(|h| *h = false); } }
    pub fn turn(&mut self, whole: bool) { self.whole = whole; self.had.clear(); }
    /// Whether the stop he is led to is collected already.
    pub fn been(&self) -> bool { self.had(self.next) }
    fn passes_only(&self) -> bool { self.stops.iter().all(Stop::via) }
    /// Where it can go on: at what is to be collected, or where there is none of that, at any point.
    fn aims<'a>(&'a self, d: &'a Ways, m: &'a Marked) -> impl Iterator<Item = usize> + 'a { let any = self.passes_only(); (0..self.stops.len()).filter(move |&i| self.open(i, d, m) && (any || !self.stops[i].via())) }
    fn first(&self, from: usize, d: &Ways, m: &Marked) -> Option<usize> { self.aims(d, m).find(|&i| i >= from) }
    /// The points to pass on the way to this one, if there are any.
    fn from(&self, i: usize) -> usize { (0..i).rev().take_while(|&k| self.stops[k].via()).last().unwrap_or(i) }

    pub fn tick(&mut self, here: &Spot, d: &Ways, m: &Marked) {
        let nearest = |l: &Laid, from: usize| l.aims(d, m).filter(|&i| i >= from).map(|i| (d.cost(here, &l.stops[i].at), i)).min_by(|a, b| a.0.total_cmp(&b.0));
        if self.had.is_empty() { self.look(m); self.past(self.next); }
        if !self.begun {
            self.begun = true;
            // In the middle of it he goes on from there; from afar an open way begins at its beginning.
            if let Some((_, i)) = nearest(self, 0).filter(|n| self.round || n.0 <= OFF) { self.lead(i); }
            else if let Some(i) = self.first(0, d, m) { self.next = self.from(i); }
        }
        self.settle(d, m);
        if let Some(i) = self.first(self.next, d, m).filter(|&i| !self.stops[i].via() && d.away(here, &self.stops[i].at) <= AT) { self.lead(i); }
        while self.next < self.stops.len() && self.passed(here, d) { self.done[self.next] = true; self.settle(d, m); }
        let Some(s) = self.stops.get(self.next) else { return };
        let way = d.cost(here, &s.at);
        self.closest = self.closest.min(way);
        if way <= self.closest + OFF { return }
        self.closest = way;
        let from = if self.round { 0 } else { self.next };
        if let Some((far, i)) = nearest(self, from) && far < way { self.lead(i); }
    }
    fn lead(&mut self, i: usize) { self.past(i); if i != self.next { (self.next, self.closest, self.there) = (i, f64::INFINITY, false); } }
    /// The next stop there is anything to do at, with the points to pass before it.
    fn settle(&mut self, d: &Ways, m: &Marked) {
        for _ in 0..2 {
            let ahead = if self.passes_only() { (self.next..self.stops.len()).find(|&i| self.open(i, d, m)) } else { self.first(self.next, d, m) };
            if let Some(i) = ahead {
                // What leads to a place behind which he is already is not walked for its own sake.
                let first = self.from(i).max(self.next);
                return self.lead((first..=i).find(|&k| self.open(k, d, m)).unwrap_or(i));
            }
            // At the end: what he has left out before, and then another round.
            self.past(self.stops.len());
            if let Some(i) = self.first(0, d, m) { return self.lead(i) }
            if !self.round { break }
            (self.again, self.done) = (true, vec![false; self.stops.len()]);
            self.look(m);
            if let Some(i) = self.first(0, d, m) { return self.lead(self.from(i)) }
        }
        self.next = self.stops.len();
    }
    fn passed(&mut self, here: &Spot, d: &Ways) -> bool {
        let s = &self.stops[self.next];
        let far = |to: &Spot| if d.beside(here, to) { here.flat(to) } else { f64::INFINITY };
        let away = far(&s.at);
        if !s.via() {
            // It is marked already, or on no map of his, so nobody says that he has it: he was there.
            if s.place.is_some() && !self.again && !self.had(self.next) { return false }
            let left = self.there && away > THERE.1;
            self.there |= away <= THERE.0;
            return left;
        }
        let level = here.z.zip(s.at.z).is_none_or(|(a, b)| (a - b).abs() <= LEVEL + 1.0);
        if away <= PASS && level { return true }
        // Beside the way and nearer to what comes after it.
        let Some(next) = self.stops.get(self.next + 1).filter(|n| d.beside(&s.at, &n.at)) else { return false };
        away <= BESIDE && level && far(&next.at) + PASS < s.at.flat(&next.at)
    }

    /// The stop he is led to, unless he is through.
    pub fn goal(&self) -> Option<&Stop> { self.stops.get(self.next) }
    /// He says himself that he is through with the one he is led to.
    pub fn leave(&mut self) { if let Some(d) = self.done.get_mut(self.next) { *d = true; } }
    /// Back to this place, which he has not collected after all.
    pub fn back_to(&mut self, place: usize) { if let Some(i) = self.stops.iter().position(|s| s.place == Some(place)) { self.done[i] = false; self.lead(i); if let Some(h) = self.had.get_mut(i) { *h = false; } } }
    /// All that is still to come, in the order in which he comes by: the places that are left, and the points on the way to each.
    pub fn ahead(&self, d: &Ways, m: &Marked) -> Vec<&Stop> {
        let end = self.stops.len();
        if self.next >= end { return vec![] }
        let aims: Vec<usize> = self.aims(d, m).collect();
        let mut all = vec![];
        for &i in aims.iter().filter(|i| **i >= self.next).chain(aims.iter().filter(|i| **i < self.next)) {
            if !self.stops[i].via() { let from = self.from(i); all.extend((if i >= self.next { from.max(self.next) } else { from }..i).filter(|&k| !self.done[k] && !self.skip[k]).map(|k| &self.stops[k])); }
            all.push(&self.stops[i]);
        }
        all
    }
    /// The places that are left, in the order in which he comes by.
    pub fn rest(&self, d: &Ways, m: &Marked) -> Vec<usize> {
        let mut had = vec![false; d.places.len()];
        self.ahead(d, m).into_iter().filter_map(|s| s.place).filter(|&p| !std::mem::replace(&mut had[p], true)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Data;
    use buoy::json::json;
    use std::rc::Rc;

    fn town() -> Ways {
        let places: Vec<Value> = (0..6).map(|i| json!({ "id": format!("p{i}"), "kind": if i == 5 { "herb" } else { "box" }, "area": "a", "chart": "g", "x": i * 100, "y": 0 })).collect();
        Ways::new(Rc::new(Data::read(json!({ "charts": [{ "id": "g" }, { "id": "b", "floor": "B1", "area": "s" }], "kinds": [{ "id": "box", "name": "箱" }, { "id": "herb", "name": "草", "again": true }], "areas": [{ "id": "a", "name": "甲" }, { "id": "s", "name": "乙" }], "places": places }).to_string().as_bytes()).unwrap()), Default::default())
    }
    fn stop(i: usize) -> Value { json!({ "id": format!("p{i}"), "chart": "g", "x": i * 100, "y": 0 }) }
    fn point(x: f64, y: f64) -> Value { json!({ "chart": "g", "x": x, "y": y, "how": "up" }) }
    struct Walk { l: Laid, d: Ways, m: Marked }
    fn walk(stops: Vec<Value>, round: bool) -> Walk {
        let d = town();
        Walk { l: Laid::read(&json!({ "id": "r", "name": "一圈", "loop": round, "stops": stops }), &d).unwrap(), m: Marked { got: vec![false; 6], later: vec![false; 6], off: vec![false; 6] }, d }
    }
    impl Walk {
        /// Where he is led from here: a place, or 100 + the number of a stop that is only passed.
        fn at(&mut self, x: f64, y: f64) -> Option<usize> { self.l.tick(&Spot { x, y, ..Spot::default() }, &self.d, &self.m); self.l.goal().map(|g| g.place.unwrap_or(100 + self.l.next)) }
        fn got(&mut self, i: usize) -> &mut Walk { self.m.got[i] = true; self }
    }

    /// Somebody made it to be walked as it is: what is collected is passed like the rest, each once, and nobody goes back for it.
    #[test]
    fn all_of_it_whatever_is_collected() {
        let mut w = walk(vec![stop(0), stop(1), stop(2), stop(3)], false);
        w.got(0).got(1);
        w.l.turn(true);
        assert_eq!((w.at(0.0, 0.0), w.at(50.0, 0.0), w.at(99.0, 0.0), w.l.been(), w.at(130.0, 0.0), w.l.been()), (Some(0), Some(1), Some(1), true, Some(2), false));
        // What he collects now is done at once.
        assert_eq!((w.got(2).at(200.0, 0.0), w.got(3).at(300.0, 0.0)), (Some(3), None));
        // Who begins in the middle does not go back for what he had.
        let mut w = walk(vec![stop(0), stop(1), stop(2)], false);
        w.got(0);
        w.l.turn(true);
        assert_eq!((w.at(200.0, 0.0), w.got(2).at(200.0, 0.0), w.got(1).at(100.0, 0.0)), (Some(2), Some(1), None));
    }
    /// Or only to what he has chosen and has not collected yet, and he may change that on the way.
    #[test]
    fn only_what_he_wants_of_it() {
        let mut w = walk(vec![stop(0), stop(1), stop(2), stop(3)], false);
        w.got(1).m.off[2] = true;
        assert_eq!((w.at(0.0, 0.0), w.got(0).at(0.0, 0.0)), (Some(0), Some(3)));
        w.l.turn(true);
        assert_eq!(w.at(0.0, 0.0), Some(3), "what lies behind him stays behind him");
        let mut w = walk(vec![stop(0), stop(1), stop(2)], false);
        w.got(1);
        w.l.turn(true);
        assert_eq!((w.at(0.0, 0.0), w.got(0).at(0.0, 0.0)), (Some(0), Some(1)));
        w.l.turn(false);
        assert_eq!(w.at(0.0, 0.0), Some(2));
    }
    #[test]
    fn along_the_way_past_what_is_collected() {
        let mut w = walk(vec![stop(3), stop(0), point(50.0, 40.0), stop(1), stop(2)], false);
        w.got(3);
        assert_eq!(w.at(-500.0, 0.0), Some(0));
        assert_eq!(w.at(0.0, 0.0), Some(0));
        assert_eq!(w.got(0).at(0.0, 0.0), Some(102));
        assert_eq!((w.l.goal().unwrap().how.as_str(), w.l.rest(&w.d, &w.m)), ("up", vec![1, 2]));
        assert_eq!(w.at(50.0, 37.0), Some(1));
        // The one after it is collected on the way: only the last is left, and then nothing.
        assert_eq!(w.got(2).at(60.0, 37.0), Some(1));
        assert_eq!(w.got(1).at(100.0, 0.0), None);
        assert!(w.l.rest(&w.d, &w.m).is_empty());
        w.m.got[1] = false;
        assert_eq!(w.at(100.0, 0.0), Some(1), "taken back it is a stop again");
    }

    #[test]
    fn who_leaves_it_is_led_on_and_not_back() {
        let mut w = walk((0..5).map(stop).collect(), false);
        assert_eq!(w.at(0.0, 0.0), Some(0));
        assert_eq!(w.at(40.0, 0.0), Some(0));
        assert_eq!(w.at(180.0, 0.0), Some(2), "nearest of those to come");
        // The one behind him is nearer, and is not offered.
        assert_eq!(w.got(2).at(200.0, 0.0), Some(3));
        assert_eq!(w.at(130.0, 100.0), Some(3));
        // Through, he is led to what he has left out.
        w.got(3).got(4);
        assert_eq!(w.at(400.0, 0.0), Some(0));
    }

    #[test]
    fn he_begins_where_he_stands() {
        let mut w = walk((0..5).map(stop).collect(), false);
        assert_eq!(w.at(310.0, 10.0), Some(3));
        let mut w = walk(vec![point(-50.0, 0.0), stop(0), stop(1)], false);
        assert_eq!(w.at(-900.0, 0.0), Some(100));
        // He goes by beside the point.
        assert_eq!(w.at(-30.0, 15.0), Some(0));
    }

    #[test]
    fn round_and_round() {
        let mut w = walk(vec![stop(0), point(50.0, 0.0), stop(5), stop(1)], true);
        assert_eq!(w.at(100.0, 0.0), Some(1));
        assert_eq!(w.got(1).at(100.0, 0.0), Some(0));
        w.got(0);
        assert_eq!((w.at(0.0, 0.0), w.at(50.0, 0.0)), (Some(101), Some(5)));
        assert_eq!(w.got(5).at(500.0, 0.0), Some(5), "a new round, for what has grown again");
        assert_eq!((w.at(520.0, 0.0), w.at(50.0, 0.0)), (Some(101), Some(5)), "he has been there and comes by again");
        // Nothing grows again: once is enough.
        let mut w = walk(vec![stop(0), stop(1)], true);
        w.got(0).got(1);
        assert_eq!(w.at(0.0, 0.0), None);
    }

    #[test]
    fn what_is_still_to_come() {
        let mut w = walk(vec![stop(0), point(50.0, 40.0), stop(1), point(150.0, 40.0), point(170.0, 40.0), stop(2)], false);
        let ahead = |w: &Walk| w.l.ahead(&w.d, &w.m).iter().map(|s| s.place.map_or(s.at.x, |p| p as f64)).collect::<Vec<_>>();
        w.at(0.0, 0.0);
        assert_eq!(ahead(&w), [0.0, 50.0, 1.0, 150.0, 170.0, 2.0]);
        w.got(1).got(0).at(0.0, 0.0);
        assert_eq!(ahead(&w), [150.0, 170.0, 2.0], "what only leads to one that is collected is left out");
        w.at(150.0, 38.0);
        assert_eq!(ahead(&w), [170.0, 2.0]);
        // Taken back it comes first again; and at the place itself nobody goes back for the points before it.
        w.m.got[1] = false;
        w.l.back_to(1);
        assert_eq!(ahead(&w), [1.0, 150.0, 170.0, 2.0][..1].iter().copied().chain([170.0, 2.0]).collect::<Vec<_>>());
        assert_eq!(w.got(1).at(200.0, 3.0), Some(2));
    }

    #[test]
    fn a_way_without_places() {
        let mut w = walk((0..4).map(|i| point(i as f64 * 50.0, 0.0)).collect(), false);
        assert_eq!((w.at(0.0, 0.0), w.at(47.0, 0.0), w.at(98.0, 0.0)), (Some(101), Some(102), Some(103)));
        assert_eq!(w.at(151.0, 0.0), None);
    }

    #[test]
    fn what_the_map_does_not_have() {
        let d = town();
        // Where nobody has a map of there is nothing to lead to.
        let v = json!({ "id": "r", "name": "x", "loop": false, "stops": [{ "id": "gone", "chart": "nowhere", "x": 1, "y": 1 }, { "chart": "nowhere", "x": 1, "y": 1 }] });
        assert!(Laid::read(&v, &d).is_none());
    }

    /// A route by another player, whose map has a place more: it was left out without a word.
    #[test]
    fn a_place_that_only_the_route_has() {
        let gone = |kind: &str| json!({ "id": "gone", "kind": kind, "chart": "g", "x": 50, "y": 40 });
        let mut w = walk(vec![stop(0), point(20.0, 40.0), gone("box"), stop(1)], false);
        assert_eq!(w.l.places().collect::<Vec<_>>(), [0, 1]);
        assert_eq!((w.at(0.0, 0.0), w.got(0).at(0.0, 0.0), w.at(20.0, 38.0)), (Some(0), Some(101), Some(102)));
        assert_eq!(w.l.goal().unwrap().lacks.as_deref(), Some("箱"));
        // As long as he looks for it it is the next one; who goes on has it behind him.
        assert_eq!((w.at(50.0, 40.0), w.at(56.0, 36.0), w.at(66.0, 28.0)), (Some(102), Some(102), Some(1)));
        // The same by his own word, from afar; and in the next round it is there again.
        let mut w = walk(vec![gone("?"), stop(5)], true);
        assert_eq!(w.at(50.0, 0.0), Some(100));
        w.l.leave();
        assert_eq!((w.at(50.0, 0.0), w.got(5).at(500.0, 0.0)), (Some(5), Some(100)));
    }
}
