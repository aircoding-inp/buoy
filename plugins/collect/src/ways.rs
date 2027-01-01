//! How one gets from one spot to another. Where nobody has said anything it is straight, over the floors, and through the entrances of what
//! lies below or in another world; and where links lead to a place, along those. No way is kept: it is reckoned from the links, so ways share what they have
//! in common. All lengths in metres, and what they cost is what `plan` puts places in order by.
use crate::data::{Data, Known, LEVEL, Lamp, Link, Spot};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::ops::Deref;
use std::rc::Rc;

/// A metre up or down costs as much as this many more on the way.
pub const CLIMB: f64 = 0.525;
/// What it costs to go to the next floor, through an entrance, or to be taken elsewhere.
pub const FLOOR: f64 = 23.4;
/// Into another world without a door to it no way leads: it comes after all of this one.
pub const APART: f64 = 1e6;
/// What a step costs of which nobody knows how long it is.
const BLIND: f64 = 20.0;
/// So near he stands at a lamp, and can go on from there, though its way begins elsewhere. Further off there may be a wall between.
pub const AT: f64 = 3.0;
/// Inside, a lamp on the same floor is within reach from so far.
const JOIN: f64 = 30.0;

/// Where he wants to go: a node is a lamp or a place to which links lead, and this one of the places or of the lamps.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal { Place(usize), Lamp(usize) }

/// One to pass on the way: a node, how one comes there, and what it costs from there to the end.
#[derive(Clone, PartialEq, Debug)]
pub struct Step { pub node: usize, pub how: Rc<str>, pub rest: f64 }
/// `how`: how one comes to the end of it from the last of the steps.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Way { pub cost: f64, pub steps: Vec<Step>, pub how: Rc<str> }

/// One side of a door: the lamp there, where one stands before it and where after it, each as far as anybody knows, and into which room one comes. In
/// another world, or where nobody has said more than that one comes in, `known` is false of `x` and `y`.
struct Door { node: usize, before: (Spot, bool), after: (Spot, bool), to: usize }

/// `begin`: where the straight part begins, and if he goes out first, from which node to which. `enter`: the node where the links begin.
struct Best { cost: f64, begin: Option<(Spot, Option<(usize, usize)>)>, enter: Option<usize> }
struct Hop { to: usize, cost: f64, how: Rc<str> }
/// From each node the way to one of them: what it costs, over which it goes next, and how.
type Tree = HashMap<usize, (f64, usize, Rc<str>)>;

pub struct Ways {
    d: Rc<Data>,
    pub lamps: Vec<Lamp>,
    /// The nodes after the lamps are these places.
    places: Vec<usize>,
    of: HashMap<usize, u32>,
    /// Nodes that lead into a place below or above, or into another world, and which one that is: by its `group`.
    gates: Vec<(usize, usize)>,
    /// Of each `group` the first of those between which there is no door: the ground of a world, with all of which nobody knows how one comes in.
    rooms: Vec<usize>,
    /// By the room that one is in.
    doors: HashMap<usize, Vec<Door>>,
    /// Of each room through how many doors one comes from others to it.
    hops: RefCell<HashMap<usize, Rc<HashMap<usize, usize>>>>,
    onto: Vec<Vec<Hop>>,
    from: Vec<Vec<Hop>>,
    /// Where ways begin: no link leads to it.
    first: Vec<bool>,
    /// One gets there from outside without passing a door. From everything else the way out is as long as the way in.
    open: Vec<bool>,
    trees: RefCell<HashMap<(usize, bool), Rc<Tree>>>,
}
impl Deref for Ways { type Target = Data; fn deref(&self) -> &Data { &self.d } }

#[derive(PartialEq)]
struct Far(f64);
impl Eq for Far {}
impl PartialOrd for Far { fn partial_cmp(&self, o: &Far) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Far { fn cmp(&self, o: &Far) -> std::cmp::Ordering { self.0.total_cmp(&o.0) } }

/// Straight to it, and up or down over the floors between.
fn walk(d: &Data, a: &Spot, b: &Spot) -> f64 { a.flat(b) + a.z.zip(b.z).map_or(0.0, |(a, b)| (a - b).abs() * CLIMB) + d.floors(a, b).map_or(FLOOR, |f| f.unsigned_abs() as f64 * FLOOR) }

impl Ways {
    /// The lamps and links of the map, and those that the player has besides.
    pub fn new(d: Rc<Data>, more: (Vec<Lamp>, Vec<Link>)) -> Ways {
        let lamps: Vec<Lamp> = d.lamps.iter().cloned().chain(more.0).collect();
        let links: Vec<&Link> = d.links.iter().chain(&more.1).collect();
        let mut node: HashMap<&str, usize> = lamps.iter().enumerate().map(|(i, l)| (l.id.as_str(), i)).collect();
        // Of tens of thousands of places few are at the end of a link.
        let ends: std::collections::HashSet<&str> = links.iter().flat_map(|l| [l.from.as_str(), l.to.as_str()]).filter(|e| !node.contains_key(e)).collect();
        let (mut places, mut of) = (vec![], HashMap::new());
        for (i, p) in d.places.iter().enumerate().filter(|p| !ends.is_empty() && ends.contains(p.1.id.as_str())) {
            node.insert(&p.id, lamps.len() + places.len());
            of.insert(i, (lamps.len() + places.len()) as u32);
            places.push(i);
        }
        let n = lamps.len() + places.len();
        let mut w = Ways { d: d.clone(), places, of, gates: vec![], rooms: vec![], doors: HashMap::new(), hops: RefCell::default(), onto: (0..n).map(|_| vec![]).collect(), from: (0..n).map(|_| vec![]).collect(), first: vec![true; n], open: vec![false; n], trees: RefCell::default(), lamps: vec![] };
        // Where one comes out by the name of an area, once for each place that it has, or of a chart. A hall may be both, and the area then has no chart.
        let into = |id: &str| -> Vec<Spot> {
            let on = |c: usize, known: Known| match d.charts[c].under { Some(g) => Spot { chart: g, floor: Some(c as u16), known, ..Spot::default() }, None => Spot { chart: c, known, ..Spot::default() } };
            match d.areas.iter().position(|a| a.id == id).filter(|a| d.charts.iter().any(|c| c.area == Some(*a))) {
                Some(a) => { let mut had = std::collections::HashSet::new(); (0..d.charts.len()).filter(|&c| d.charts[c].area == Some(a) && had.insert(d.charts[c].group)).map(|c| on(c, Known::One)).collect() }
                None => d.chart(id).map(|c| on(c, Known::All)).into_iter().collect(),
            }
        };
        // Each door: the node, where one stands before it, where one comes out, whether that is known to the metre, and whether one gets back by it.
        let mut doors: Vec<(usize, Spot, Spot, bool, bool)> = vec![];
        for l in &links {
            let Some(&a) = node.get(l.from.as_str()) else { continue };
            let at = |n: usize| if n < lamps.len() { lamps[n].at } else { Some(d.places[w.places[n - lamps.len()]].at) };
            let Some(&b) = node.get(l.to.as_str()) else {
                if let Some(at) = at(a) { for to in into(&l.to).into_iter().filter(|to| d.group(to) != d.group(&at)) { let near = !d.apart(&at, &to); doors.push((a, at, if near { Spot { x: at.x, y: at.y, z: at.z, ..to } } else { to }, near, !l.one)); } }
                continue
            };
            if a == b { continue }
            // From one world into another it is a door for all that lies behind it, too.
            if let (Some(x), Some(y)) = (at(a), at(b)) && d.apart(&x, &y) { doors.push((a, x, y, true, false)); if !l.one { doors.push((b, y, x, true, false)); } }
            let cost = match (at(a), at(b)) {
                _ if l.how == "teleport" => FLOOR,
                (Some(a), Some(b)) if d.apart(&a, &b) => FLOOR,
                (Some(a), Some(b)) => walk(&d, &a, &b),
                _ => BLIND,
            };
            let how: Rc<str> = l.how.as_str().into();
            // Back again it is a door all the same, but who came down has to go up.
            let back: Rc<str> = match l.how.as_str() { "up" => "down", "down" => "up", h => h }.into();
            w.onto[a].push(Hop { to: b, cost, how: how.clone() });
            w.from[b].push(Hop { to: a, cost, how });
            if !l.one { w.onto[b].push(Hop { to: a, cost, how: back.clone() }); w.from[a].push(Hop { to: b, cost, how: back }); }
            w.first[b] = false;
        }
        w.lamps = lamps;
        w.gates = doors.iter().map(|o| (o.0, d.group(&o.2))).collect();
        let shut: Vec<bool> = d.charts.iter().map(|c| d.charts[c.group].area.or(d.charts[c.group].under).is_some() && doors.iter().any(|o| d.group(&o.2) == c.group && !d.apart(&o.1, &o.2))).collect();
        w.rooms = (0..shut.len()).map(|i| if shut[i] { d.charts[i].group } else { (0..i).find(|&j| !shut[j] && d.charts[j].world == d.charts[i].world).unwrap_or(i) }).collect();
        for (node, at, to, near, back) in doors {
            let (here, there) = (w.room(&at), w.room(&to));
            if here == there { continue }
            // From the other side one stands at the same spot, on the floor there.
            w.doors.entry(here).or_default().push(Door { node, before: (at, true), after: (to, near), to: there });
            if back { w.doors.entry(there).or_default().push(Door { node, before: (to, near), after: (at, true), to: here }); }
        }
        for i in 0..n { if w.lamps.len() <= i { w.first[i] = false; } }
        // Out in the open: from where ways begin on, as long as there is no door and no other floor.
        let outside = |w: &Ways, n: usize| w.at(n).is_some_and(|s| !w.on_floor(&s));
        let mut look: Vec<usize> = (0..n).filter(|&i| w.first[i] && outside(&w, i)).collect();
        for &i in &look { w.open[i] = true; }
        while let Some(i) = look.pop() {
            let on: Vec<usize> = w.onto[i].iter().filter(|h| &*h.how != "door").map(|h| h.to).filter(|&j| !w.open[j] && outside(&w, j) && w.beside_node(i, j)).collect();
            for j in on { w.open[j] = true; look.push(j); }
        }
        w
    }
    fn beside_node(&self, a: usize, b: usize) -> bool { self.at(a).zip(self.at(b)).is_some_and(|(a, b)| self.group(&a) == self.group(&b)) }

    #[cfg(test)]
    pub fn data(&self) -> Rc<Data> { self.d.clone() }

    // ---- what a node is
    pub fn at(&self, node: usize) -> Option<Spot> { match self.lamps.get(node) { Some(l) => l.at, None => Some(self.d.places[self.places[node - self.lamps.len()]].at) } }
    pub fn id(&self, node: usize) -> &str { match self.lamps.get(node) { Some(l) => &l.id, None => &self.d.places[self.places[node - self.lamps.len()]].id } }
    pub fn find(&self, id: &str) -> Option<usize> { (0..self.first.len()).find(|&n| self.id(n) == id) }
    /// How far it is if he can walk there: not to another floor, and not to one well above or below him.
    pub fn near(&self, here: &Spot, to: &Spot) -> f64 { if self.beside(here, to) && here.z.zip(to.z).is_none_or(|(a, b)| (a - b).abs() < LEVEL) { here.flat(to) } else { f64::INFINITY } }
    /// None: it is a place itself.
    pub fn lamp(&self, node: usize) -> Option<&Lamp> { self.lamps.get(node) }
    pub fn place(&self, node: usize) -> Option<usize> { self.places.get(node.checked_sub(self.lamps.len())?).copied() }
    /// The spot of a place, with the node that it is.
    pub fn spot(&self, place: usize) -> Spot { Spot { node: if self.of.is_empty() { None } else { self.of.get(&place).copied() }, ..self.d.places[place].at } }
    /// Whether one gets through it into the place that this spot lies in.
    pub fn leads_into(&self, node: usize, to: &Spot) -> bool { self.gates.iter().any(|g| g.0 == node && self.rooms[g.1] == self.room(to)) }
    /// The first place into which it leads, by its `group`.
    pub fn leads(&self, node: usize) -> Option<usize> { self.gates.iter().find(|g| g.0 == node).map(|g| g.1) }
    /// Whether it stands in a place of its own floors, or behind a door.
    pub fn inside(&self, node: usize) -> bool { !self.open[node] && !self.first[node] || self.at(node).is_some_and(|s| self.on_floor(&s)) }
    /// Somebody has said more of the way there than by which entrance it begins.
    pub fn known(&self, place: usize) -> bool { self.of.get(&place).is_some_and(|n| self.inner(*n as usize)) }
    /// Where the ways to it begin.
    pub fn beginnings(&self, place: usize) -> impl Iterator<Item = Spot> + '_ { self.of.get(&place).into_iter().flat_map(|n| self.tree(*n as usize, false).keys().copied().collect::<Vec<_>>()).filter(|&n| self.first[n]).filter_map(|n| self.at(n)) }
    fn inner(&self, node: usize) -> bool { self.from[node].iter().any(|h| self.at(h.to).is_none() || self.at(node).is_none() || self.beside_node(h.to, node)) }

    // ---- where nobody has said anything
    fn room(&self, s: &Spot) -> usize { self.rooms[self.group(s)] }
    /// No door is between them, as far as anybody knows.
    fn together(&self, a: &Spot, b: &Spot) -> bool { !self.apart(a, b) && (self.room(a) == self.room(b) || self.may_be_at(a, b) || self.may_be_at(b, a)) }
    fn hops(&self, to: usize) -> Rc<HashMap<usize, usize>> {
        if let Some(h) = self.hops.borrow().get(&to) { return h.clone(); }
        let (mut all, mut new) = (HashMap::from([(to, 0)]), vec![to]);
        while !new.is_empty() {
            let far = all[&new[0]] + 1;
            new = self.doors.iter().filter(|(room, doors)| !all.contains_key(room) && doors.iter().any(|o| new.contains(&o.to))).map(|r| *r.0).collect();
            all.extend(new.iter().map(|r| (*r, far)));
        }
        let all = Rc::new(all);
        self.hops.borrow_mut().insert(to, all.clone());
        all
    }
    /// Straight there, and through doors where it has to be.
    pub fn straight(&self, from: &Spot, to: &Spot) -> f64 { self.straight_over(from, to, &mut |_| ()) }
    fn straight_over(&self, from: &Spot, to: &Spot, over: &mut dyn FnMut(usize)) -> f64 {
        // Asked thousands of times for each step he takes, and mostly there is nothing between.
        if self.together(from, to) { return walk(self, from, to); }
        let hops = &*self.hops(self.room(to));
        let (mut at, mut cost) = ((*from, true), 0.0);
        let far = |a: (Spot, bool), b: (Spot, bool)| {
            let flat = if a.1 && b.1 && !self.apart(&a.0, &b.0) { a.0.flat(&b.0) } else { 0.0 };
            flat + self.floors(&a.0, &b.0).map_or(0.0, |f| f.unsigned_abs() as f64 * FLOOR)
        };
        while !self.together(&at.0, to) {
            let room = self.room(&at.0);
            // By as few doors as there are, and of those that by which it is shortest.
            let fits = hops.get(&room).into_iter().flat_map(|h| self.doors.get(&room).into_iter().flatten().filter(move |o| hops.get(&o.to).is_some_and(|n| n + 1 == *h)));
            let Some(o) = fits.min_by(|a, b| { let via = |o: &Door| far(at, o.before) + far(o.after, (*to, true)); via(a).total_cmp(&via(b)) }) else { return if self.apart(&at.0, to) { APART } else { cost + self.leg(at, (*to, true)) } };
            over(o.node);
            cost += self.leg(at, o.before) + FLOOR;
            at = o.after;
        }
        cost + self.leg(at, (*to, true))
    }
    fn leg(&self, a: (Spot, bool), b: (Spot, bool)) -> f64 { if a.1 && b.1 { walk(self, &a.0, &b.0) } else { BLIND } }
    /// From a node to the next spot on the way, if that is not by a link.
    fn from_node(&self, node: usize, to: &Spot) -> f64 {
        let Some(at) = self.at(node) else { return BLIND };
        if self.together(&at, to) { return walk(self, &at, to); }
        self.doors.values().flatten().find(|o| o.node == node && self.together(&o.after.0, to)).map_or(if self.apart(&at, to) { BLIND } else { walk(self, &at, to) }, |o| FLOOR + self.leg(o.after, (*to, true)))
    }

    // ---- along the links
    /// The shortest ways from all nodes to this one, or with `out` from this one to all.
    fn tree(&self, node: usize, out: bool) -> Rc<Tree> {
        if let Some(t) = self.trees.borrow().get(&(node, out)) { return t.clone(); }
        let hops = if out { &self.onto } else { &self.from };
        let mut t: Tree = HashMap::from([(node, (0.0, node, "".into()))]);
        let mut look = BinaryHeap::from([Reverse((Far(0.0), node))]);
        while let Some(Reverse((Far(cost), n))) = look.pop() {
            if t.get(&n).is_some_and(|b| b.0 < cost) { continue }
            for h in &hops[n] {
                let c = cost + h.cost;
                if t.get(&h.to).is_none_or(|b| c < b.0) { t.insert(h.to, (c, n, h.how.clone())); look.push(Reverse((Far(c), h.to))); }
            }
        }
        let t = Rc::new(t);
        self.trees.borrow_mut().insert((node, out), t.clone());
        t
    }
    /// Where the straight part begins: here, or he is behind a door and goes out first. Then from which node, and at which he comes out.
    fn begins(&self, from: &Spot) -> Vec<(Spot, f64, Option<(usize, usize)>)> {
        let shut = |n: &usize| !self.open[*n] && self.inner(*n);
        // Inside, where he has come without the links, from what is nearest.
        let nearest = || (0..self.first.len()).filter(shut).filter_map(|n| Some((from.flat(&self.at(n)?), n))).filter(|&(far, n)| far <= JOIN && self.at(n).is_some_and(|s| self.beside(from, &s))).min_by(|a, b| a.0.total_cmp(&b.0));
        let start = match from.node.map(|n| n as usize).filter(shut) {
            Some(n) => Some((self.at(n).filter(|s| self.group(s) == self.group(from)).map_or(0.0, |s| from.flat(&s)), n)),
            None if self.on_floor(from) => nearest(),
            None => None,
        };
        let out: Vec<_> = start.iter().flat_map(|&(far, n)| self.tree(n, true).iter().filter(|t| self.open[*t.0]).filter_map(|(&o, t)| Some((self.at(o)?, far + t.0, Some((n, o))))).collect::<Vec<_>>()).collect();
        if out.is_empty() { vec![(*from, 0.0, None)] } else { out }
    }
    /// From there straight to the end, or to the node from which links lead there.
    fn enters(&self, from: &Spot, to: &Spot) -> (f64, Option<usize>) {
        let straight = |s: &Spot| self.straight(from, s);
        let Some(n) = to.node.map(|n| n as usize).filter(|&n| !self.from[n].is_empty()) else { return (straight(to), None) };
        let (tree, near) = (self.tree(n, false), self.group(from) == self.group(to));
        if near && !self.inner(n) { return (straight(to), None); }
        let ends = |fits: &dyn Fn(usize, &Spot) -> bool| tree.iter().filter_map(|(&o, t)| Some((o, t.0, self.at(o)?))).filter(|o| fits(o.0, &o.2)).collect::<Vec<_>>();
        // Inside, the nearest that is known: whatever is further off may lie behind more walls.
        if near && self.on_floor(from) {
            let all = ends(&|o, s| self.group(s) == self.group(from) && (o == n || self.beside(from, s) && from.flat(s) <= JOIN));
            let near = all.iter().map(|o| (straight(&o.2), o)).min_by(|a, b| a.0.total_cmp(&b.0));
            return near.map_or((straight(to), None), |(far, o)| (far + o.1, Some(o.0).filter(|o| *o != n)));
        }
        let all = ends(&|o, s| self.first[o] || o != n && self.beside(from, s) && self.away(from, s) <= AT);
        let best = |all: &[(usize, f64, Spot)]| all.iter().map(|o| (straight(&o.2) + o.1, Some(o.0))).min_by(|a, b| a.0.total_cmp(&b.0));
        // One that begins nowhere, because its links go round: at any of its nodes.
        best(&all).or_else(|| best(&ends(&|o, _| o != n))).unwrap_or((straight(to), None))
    }
    fn best(&self, from: &Spot, to: &Spot) -> Best {
        // Along the links all the way, from where he is on them.
        let mut best = Best { cost: f64::INFINITY, begin: None, enter: None };
        if let Some((a, b)) = from.node.zip(to.node) && a != b && let Some(t) = self.tree(b as usize, false).get(&(a as usize)) {
            best = Best { cost: t.0 + self.at(a as usize).filter(|s| self.group(s) == self.group(from)).map_or(0.0, |s| from.flat(&s)), begin: None, enter: Some(a as usize) };
        }
        let mut try_from = |b: (Spot, f64, Option<(usize, usize)>)| {
            let (cost, at) = self.enters(&b.0, to);
            if b.1 + cost < best.cost { best = Best { cost: b.1 + cost, begin: Some((b.0, b.2)), enter: at }; }
        };
        // Within the same walls nobody goes out to come in again, unless no link leads there.
        let within = self.on_floor(from) && self.group(from) == self.group(to);
        if !within { self.begins(from).into_iter().for_each(&mut try_from); }
        // And from where he stands, if that is not behind a door that no map shows.
        if within || from.node.is_some_and(|n| self.open[n as usize]) { try_from((Spot { node: None, ..*from }, 0.0, None)); }
        if best.cost >= APART { Best { cost: APART, begin: None, enter: None } } else { best }
    }
    fn end(&self, to: Goal) -> Option<Spot> { match to { Goal::Place(i) => Some(self.spot(i)), Goal::Lamp(l) => self.lamps[l].at.map(|s| Spot { node: Some(l as u32), ..s }) } }
    pub fn cost(&self, from: &Spot, to: &Spot) -> f64 {
        // Most of all places: nobody has said anything of them.
        if from.node.is_none() && to.node.is_none() { return self.straight(from, to); }
        self.best(from, to).cost
    }
    pub fn walk_to(&self, from: &Spot, place: usize) -> f64 { self.cost(from, &self.spot(place)) }

    /// All that he passes on the way there. `from.node`: what he has just been at on a way; it is not passed again.
    pub fn way(&self, from: &Spot, goal: Goal) -> Way {
        let Some(to) = self.end(goal) else { return Way::default() };
        let Best { cost, begin, enter } = self.best(from, &to);
        if cost == APART { return Way { cost, ..Way::default() }; }
        let mut steps: Vec<Step> = vec![];
        let mut start = *from;
        if let Some((spot, Some((a, o)))) = &begin {
            // Out: from the node where he comes out back to him.
            let (tree, mut n, mut out) = (self.tree(*a, true), *o, vec![]);
            while n != *a && let Some((_, before, how)) = tree.get(&n) { out.push(Step { node: n, how: how.clone(), rest: 0.0 }); n = *before; }
            if from.node != Some(*a as u32) { out.push(Step { node: *a, how: "".into(), rest: 0.0 }); }
            steps.extend(out.into_iter().rev());
            start = *spot;
        }
        if begin.is_some() {
            let next = enter.and_then(|n| self.at(n)).unwrap_or(to);
            self.straight_over(&start, &next, &mut |g| steps.push(Step { node: g, how: "door".into(), rest: 0.0 }));
        }
        let mut last: Rc<str> = "".into();
        if let Some(mut n) = enter {
            if begin.is_some() { steps.push(Step { node: n, how: "".into(), rest: 0.0 }); }
            let end = to.node.unwrap_or(0) as usize;
            let tree = self.tree(end, false);
            while n != end && let Some((_, next, how)) = tree.get(&n) {
                if *next == end { last = how.clone(); } else { steps.push(Step { node: *next, how: how.clone(), rest: 0.0 }); }
                n = *next;
            }
        }
        // The end is none to pass, nor is one twice in a row: a lamp at which he goes in and where the links begin.
        steps.retain(|s| Some(s.node as u32) != to.node);
        steps.dedup_by(|b, a| a.node == b.node);
        let mut rest = 0.0;
        for i in (0..steps.len()).rev() {
            let next = steps.get(i + 1).map_or(Some(to), |s| self.at(s.node));
            rest += next.map_or(BLIND, |b| if &*steps.get(i + 1).map_or(last.clone(), |s| s.how.clone()) == "teleport" { FLOOR } else { self.from_node(steps[i].node, &b) });
            steps[i].rest = rest;
        }
        Way { cost, steps, how: last }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use buoy::json::{Value, json};

    /// How it was before there were links: one entrance at most for each place.
    struct Before<'a> { d: &'a Data, doors: Vec<(String, Spot, usize)>, by: HashMap<usize, usize> }
    fn leg(a: &Spot, b: &Spot) -> f64 { a.flat(b) + a.z.zip(b.z).map_or(0.0, |(a, b)| (a - b).abs() * CLIMB) }
    impl Before<'_> {
        fn gate(&self, from: &Spot, to: &Spot, by: Option<usize>) -> Option<usize> {
            let (a, b) = (self.d.group(from), self.d.group(to));
            if a == b { return None; }
            if let Some(e) = by.filter(|e| self.d.group(&self.doors[*e].1) == a) { return Some(e); }
            let best = |fits: &dyn Fn(usize) -> bool| { let via = |i: usize| from.flat(&self.doors[i].1) + self.doors[i].1.flat(to); (0..self.doors.len()).filter(|&i| fits(i)).min_by(|&i, &j| via(i).total_cmp(&via(j))) };
            best(&|i| self.doors[i].2 == b && self.d.group(&self.doors[i].1) == a).or_else(|| best(&|i| self.doors[i].2 == a))
        }
        fn walk(&self, from: &Spot, to: &Spot, by: Option<usize>) -> f64 {
            match self.gate(from, to, by) {
                Some(g) => { let e = &self.doors[g]; let behind = if self.d.group(from) == e.2 { e.1 } else { Spot { chart: to.chart, or: to.or, ..e.1 } }; leg(from, &e.1) + FLOOR + self.walk(&behind, to, by) }
                None => leg(from, to) + self.d.floors(from, to).map_or(FLOOR, |f| f.unsigned_abs() as f64 * FLOOR),
            }
        }
    }

    /// The real sewers, where they are on this PC: to each of the 122 places from all around, from every other floor, and out again, it is
    /// as it was before or shorter, and by the entrance that is known to lead there.
    #[test]
    fn the_sewers_as_before() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/runs/gucia/places.json");
        let Ok(b) = std::fs::read(std::env::var("BUOY_MAP").map(Into::into).unwrap_or(file)) else { return println!("no map on this PC") };
        let d = Rc::new(Data::read(&b).unwrap());
        let w = Ways::new(d.clone(), Default::default());
        let group = |id: &str| { let a = d.areas.iter().position(|a| a.id == id).unwrap(); d.charts.iter().find(|c| c.area == Some(a)).unwrap().group };
        let doors: Vec<(String, Spot, usize)> = d.links.iter().filter(|l| d.areas.iter().any(|a| a.id == l.to)).map(|l| (l.from.clone(), d.lamps.iter().find(|e| e.id == l.from).unwrap().at.unwrap(), group(&l.to))).collect();
        let by = d.places.iter().enumerate().filter_map(|(i, p)| Some((i, doors.iter().position(|e| d.links.iter().any(|l| l.to == p.id && l.from == e.0))?))).collect();
        let old = Before { d: &d, doors, by };
        let below: Vec<usize> = (0..d.places.len()).filter(|&i| d.charts[d.places[i].at.chart].area.is_some()).collect();
        let (mut n, mut same, mut shorter) = (0, 0, vec![]);
        let mut from: Vec<Spot> = (0..49).map(|i| Spot { x: 300.0 + (i % 7) as f64 * 300.0, y: 100.0 + (i / 7) as f64 * 250.0, ..Spot::default() }).collect();
        from.extend(below.iter().step_by(5).map(|&i| d.places[i].at));
        for &t in &below {
            let to = d.places[t].at;
            for f in &from {
                let (a, b) = (old.walk(f, &to, old.by.get(&t).copied()), w.walk_to(f, t));
                n += 1;
                assert!(b <= a + 1e-6, "{}: {b} instead of {a}", d.places[t].id);
                if b < a - 1e-6 { shorter.push(a - b); }
                let (g, way) = (old.gate(f, &to, old.by.get(&t).copied()), w.way(f, Goal::Place(t)));
                assert!((way.cost - b).abs() < 1e-6);
                if g.map(|g| old.doors[g].0.as_str()) == way.steps.first().map(|s| w.lamps[s.node].id.as_str()) { same += 1; } else { assert!(b < a - 1e-6, "another entrance, and no shorter"); }
                if d.group(f) != d.group(&to) { if let Some(e) = old.by.get(&t) { assert_eq!(w.lamps[way.steps.last().unwrap().node].id, old.doors[*e].0); } }
                // And from there up again, to somewhere in the street.
                if d.charts[f.chart].area.is_none() { let (a, b) = (old.walk(&to, f, None), w.cost(&w.spot(t), f)); assert!((a - b).abs() < 1e-6, "{}: out {b} instead of {a}", d.places[t].id); }
            }
        }
        println!("{} places, {n} ways, {same} begin as before, {} are shorter, by {:.0} m at most", below.len(), shorter.len(), shorter.iter().copied().fold(0.0, f64::max));
        assert_eq!(below.len(), 122);
    }

    /// A house of two floors with a door in the south and one in the north, and a chest on each floor. In the south the stairs are near, in
    /// the north a long passage leads to them. The walls are thin: straight through them everything is near.
    fn house(more: Value) -> Ways {
        let mut v = json!({
            "charts": [{ "id": "g" }, { "id": "1", "floor": "1F", "area": "h" }, { "id": "2", "floor": "2F", "area": "h" }], "kinds": [{ "id": "k", "name": "箱" }], "areas": [{ "id": "a", "name": "街" }, { "id": "h", "name": "楼" }],
            "lamps": [{ "id": "S", "chart": "g", "x": 0, "y": 20, "sign": "door", "words": "从南门进" }, { "id": "N", "chart": "g", "x": 0, "y": -20, "sign": "door", "words": "从北门进" }, { "id": "hall", "chart": "1", "x": 0, "y": 12 }, { "id": "pass", "chart": "1", "x": 30, "y": -15 }, { "id": "stairs", "chart": "1", "x": 18, "y": 12 }, { "id": "top", "chart": "2", "x": 18, "y": 10 }],
            "links": [{ "from": "S", "to": "hall", "how": "door" }, { "from": "N", "to": "pass", "how": "door" }, { "from": "hall", "to": "stairs" }, { "from": "pass", "to": "stairs" }, { "from": "stairs", "to": "top", "how": "up" }, { "from": "hall", "to": "low" }, { "from": "top", "to": "high" }],
            "places": [{ "id": "low", "kind": "k", "area": "h", "chart": "1", "x": -10, "y": -10 }, { "id": "high", "kind": "k", "area": "h", "chart": "2", "x": -5, "y": -15 }, { "id": "out", "kind": "k", "area": "a", "chart": "g", "x": 0, "y": -60 }]
        });
        for k in ["lamps", "links", "places"] { v[k].as_array_mut().unwrap().extend(more[k].as_array().into_iter().flatten().cloned()); }
        Ways::new(Rc::new(Data::read(v.to_string().as_bytes()).unwrap()), Default::default())
    }
    fn names(w: &Ways, way: &Way) -> Vec<String> { way.steps.iter().map(|s| w.lamp(s.node).map_or("?".into(), |l| l.id.clone())).collect() }
    fn on(w: &Ways, chart: &str, x: f64, y: f64) -> Spot { Spot { x, y, chart: w.chart(chart).unwrap(), ..Spot::default() } }

    /// A single point, and from there through the door: whoever draws one in says no more than that.
    #[test]
    fn a_way_of_one_point_says_how_to_go_in() {
        let d = house(json!({})).data();
        let w = Ways::new(d.clone(), d.laid(&json!({}), &json!({ "out": { "id": "w", "spots": [{ "chart": "g", "x": 9, "y": -52 }], "how": "door" } })));
        let way = w.way(&on(&w, "g", 0.0, -30.0), Goal::Place(2));
        assert_eq!((names(&w, &way), &*way.how), (vec!["#w/0".to_string()], "door"));
    }

    #[test]
    fn a_house_from_twelve_sides() {
        let w = house(json!({}));
        let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        let (s, n, hall, pass, stairs, top) = ((0.0, 20.0), (0.0, -20.0), (0.0, 12.0), (30.0, -15.0), (18.0, 12.0), (18.0, 10.0));
        let mut doors = [0, 0];
        for (t, chest, inside) in [("low", (-10.0, -10.0), [far(hall, (-10.0, -10.0)), far(pass, stairs) + far(stairs, hall) + far(hall, (-10.0, -10.0))]), ("high", (-5.0, -15.0), [far(hall, stairs) + far(stairs, top) + FLOOR + far(top, (-5.0, -15.0)), far(pass, stairs) + far(stairs, top) + FLOOR + far(top, (-5.0, -15.0))])] {
            let place = w.places.iter().position(|p| *p == w.d.places.iter().position(|q| q.id == t).unwrap()).unwrap();
            for k in 0..12 {
                let a = (k as f64 * 30.0).to_radians();
                for r in [40.0, 100.0, 300.0] {
                    let here = on(&w, "g", a.sin() * r, -a.cos() * r);
                    // Both ways as they can be walked, reckoned by hand.
                    let by = [far((here.x, here.y), s) + far(s, hall) + FLOOR + inside[0], far((here.x, here.y), n) + far(n, pass) + FLOOR + inside[1]];
                    let way = w.way(&here, Goal::Place(w.places[place]));
                    assert!((way.cost - by[0].min(by[1])).abs() < 1e-9, "{t} from {k} o'clock, {r} m: {} instead of {by:?}", way.cost);
                    let best = (by[1] < by[0]) as usize;
                    doors[best] += 1;
                    let mut steps = vec![["S", "N"][best], ["hall", "pass"][best]];
                    if best == 1 || t == "high" { steps.push("stairs"); }
                    if t == "high" { steps.push("top"); } else if best == 1 { steps.push("hall"); }
                    assert_eq!(names(&w, &way), steps, "{t} from {k} o'clock, {r} m");
                    assert!(way.cost > far((here.x, here.y), chest), "never through the wall");
                }
            }
        }
        assert!(doors[0] > 5 && doors[1] > 5, "both doors have their turn: {doors:?}");
    }

    #[test]
    fn inside_and_out_again() {
        let w = house(json!({}));
        let (low, high, out) = (0, 1, 2);
        // At the wall beside the chest he is still led round by the door.
        assert_eq!(names(&w, &w.way(&on(&w, "g", -12.0, -10.0), Goal::Place(low)))[0], "S");
        // Inside he goes on from what is nearest, and is not sent out.
        assert_eq!(names(&w, &w.way(&on(&w, "1", 25.0, -10.0), Goal::Place(high))), ["pass", "stairs", "top"]);
        assert_eq!(names(&w, &w.way(&on(&w, "1", -8.0, -9.0), Goal::Place(low))), Vec::<String>::new());
        // From one chest to the other, and out by the door that is nearer from there.
        assert_eq!(names(&w, &w.way(&w.spot(low), Goal::Place(high))), ["hall", "stairs", "top"]);
        let way = w.way(&w.spot(high), Goal::Place(out));
        assert_eq!((names(&w, &way), &*way.steps[1].how), (vec!["top".to_string(), "stairs".into(), "pass".into(), "N".into()], "down"));
        assert_eq!(names(&w, &w.way(&w.spot(low), Goal::Place(out)))[..2], ["hall", "S"]);
        assert!((w.walk_to(&w.spot(low), out) - w.way(&w.spot(low), Goal::Place(out)).cost).abs() < 1e-9);
        // Each step says what is left from there.
        assert!(way.steps.windows(2).all(|s| s[0].rest > s[1].rest) && (way.steps[3].rest - 40.0).abs() < 1e-9);
        // A lamp is a place too.
        let stairs = w.lamps.iter().position(|l| l.id == "stairs").unwrap();
        assert_eq!(names(&w, &w.way(&on(&w, "g", 0.0, 90.0), Goal::Lamp(stairs))), ["S", "hall"]);
    }

    #[test]
    fn one_way_only() {
        // Out of the window upstairs he can jump, and not come in there.
        let w = house(json!({ "lamps": [{ "id": "yard", "chart": "g", "x": -5, "y": -22 }], "links": [{ "from": "high", "to": "yard", "how": "jump", "one": true }] }));
        assert_eq!(names(&w, &w.way(&w.spot(1), Goal::Place(2)))[0], "top", "where the jump ends nobody has said that it is outside");
        assert_eq!(names(&w, &w.way(&on(&w, "g", -5.0, -30.0), Goal::Place(1)))[0], "N");
        let w = house(json!({ "links": [{ "from": "N", "to": "hall", "how": "door", "one": true }] }));
        assert_eq!(names(&w, &w.way(&on(&w, "g", 0.0, -30.0), Goal::Place(0))), ["N", "hall"]);
        assert_eq!(names(&w, &w.way(&w.spot(0), Goal::Place(2)))[..2], ["hall", "S"]);
    }

    /// A cave below the ground, its floors known as that: a door in the west to the upper one and one in the east to the lower. In another world a hall with
    /// a gallery, of which nobody knows how one gets up there, and a third world without a door.
    fn caves() -> Ways {
        let floor = |id: &str, floor: &str| json!({ "id": id, "floor": floor, "under": "g", "stack": "cave", "name": "洞", "world": "1", "within": [0, 0, 400, 100] });
        let place = |id: &str, chart: &str, floor: Value, x: f64| json!({ "id": id, "kind": "k", "area": "a", "chart": chart, "floor": floor, "x": x, "y": 50 });
        let mut low = place("below", "g", Value::Null, 200.0);
        low["lies"] = "below".into();
        Ways::new(Rc::new(Data::read(json!({
            "charts": [{ "id": "g", "world": "1" }, floor("up", "上层"), floor("low", "下层"), { "id": "hall", "world": "2", "name": "厅" }, { "id": "gallery", "world": "2", "area": "s", "floor": "楼上" }, { "id": "moon", "world": "3" }],
            "kinds": [{ "id": "k", "name": "箱" }], "areas": [{ "id": "a", "name": "甲" }, { "id": "s", "name": "厅楼" }, { "id": "hall", "name": "厅" }],
            "lamps": [{ "id": "W", "chart": "g", "x": 0, "y": 50 }, { "id": "E", "chart": "g", "x": 400, "y": 50 }, { "id": "H", "chart": "g", "x": 200, "y": 900 }],
            "links": [{ "from": "W", "to": "up", "how": "door" }, { "from": "E", "to": "low", "how": "door" }, { "from": "H", "to": "hall", "how": "door" }],
            "places": [place("high", "g", json!("up"), 210.0), place("deep", "g", json!("low"), 190.0), place("top", "g", Value::Null, 200.0), low, place("seat", "hall", Value::Null, 7000.0), place("box", "gallery", Value::Null, 7000.0), place("crater", "moon", Value::Null, 200.0)],
        }).to_string().as_bytes()).unwrap()), Default::default())
    }
    fn led(w: &Ways, from: &Value, to: &str) -> (Vec<String>, f64) {
        let way = w.way(&w.locate(from).unwrap(), Goal::Place(w.data().places.iter().position(|p| p.id == to).unwrap()));
        assert!((w.walk_to(&w.locate(from).unwrap(), w.data().places.iter().position(|p| p.id == to).unwrap()) - way.cost).abs() < 1e-9);
        (names(w, &way), way.cost)
    }

    #[test]
    fn a_door_leads_onto_a_floor() {
        let w = caves();
        let at = |chart: &str, x: f64| json!({ "chart": chart, "x": x, "y": 50 });
        // Right above both he goes round by the door of each: that is shorter than the stairs.
        assert_eq!(led(&w, &at("g", 200.0), "high"), (vec!["W".into()], 200.0 + FLOOR + 210.0));
        assert_eq!(led(&w, &at("g", 200.0), "deep"), (vec!["E".into()], 200.0 + FLOOR + 210.0));
        // Beside one door it is the stairs, one floor down.
        assert_eq!(led(&w, &at("g", 0.0), "deep"), (vec!["W".into()], FLOOR + 190.0 + FLOOR));
        // In there he is not sent out, not even to the other floor; and to what lies above he is.
        assert_eq!((led(&w, &at("up", 200.0), "high"), led(&w, &at("up", 200.0), "deep")), ((vec![], 10.0), (vec![], 10.0 + FLOOR)));
        assert_eq!(led(&w, &at("low", 200.0), "top"), (vec!["E".into()], 200.0 + FLOOR + 200.0));
        // Of what is only said to lie below he may be right beside it.
        assert_eq!((led(&w, &at("low", 190.0), "below"), led(&w, &at("g", 190.0), "below")), ((vec![], 10.0), (vec![], 10.0)));
    }

    #[test]
    fn a_door_leads_into_another_world() {
        let w = caves();
        let at = |chart: &str, x: f64, y: f64| json!({ "chart": chart, "x": x, "y": y });
        // Where in there he comes out nobody knows, so its metres say nothing.
        assert_eq!(led(&w, &at("g", 200.0, 800.0), "seat"), (vec!["H".into()], 100.0 + FLOOR + BLIND));
        assert_eq!(led(&w, &at("g", 200.0, 800.0), "box").0, ["H"], "the gallery has no door of its own");
        assert_eq!(led(&w, &at("low", 390.0, 50.0), "seat").0, ["E", "H"], "out of the cave first");
        assert_eq!((led(&w, &at("hall", 6990.0, 50.0), "seat"), led(&w, &at("gallery", 6990.0, 50.0), "seat")), ((vec![], 10.0), (vec![], 10.0 + FLOOR)));
        assert_eq!((led(&w, &at("hall", 6990.0, 50.0), "deep").0, led(&w, &at("gallery", 6990.0, 50.0), "top").0), (vec!["H".to_string(), "E".into()], vec!["H".to_string()]));
        for (from, to) in [("g", "crater"), ("hall", "crater"), ("moon", "top"), ("moon", "seat")] { assert_eq!(led(&w, &at(from, 200.0, 50.0), to), (vec![], APART), "{from} {to}"); }
        // Both sides of it are known: then he comes out there, and by the same one back.
        let w = Ways::new(w.data(), w.data().joins(&json!([{ "id": "in", "chart": "hall", "x": 6900, "y": 50 }, { "id": "out", "chart": "g", "x": 200, "y": 700 }]), &json!([{ "from": "out", "to": "in", "how": "door" }])));
        assert_eq!((led(&w, &at("g", 200.0, 700.0), "seat").1, led(&w, &at("hall", 6900.0, 50.0), "top")), (FLOOR + 100.0, (vec!["in".to_string()], FLOOR + 650.0)));
    }

    /// No map shows the inside of this one, and nobody knows there where he is.
    #[test]
    fn a_house_without_a_map() {
        let w = house(json!({ "lamps": [{ "id": "D", "chart": "g", "x": 100, "y": 0, "sign": "door" }, { "id": "x1", "words": "左转" }, { "id": "x2", "words": "上二楼" }, { "id": "P", "chart": "g", "x": 200, "y": 0 }, { "id": "Q", "chart": "g", "x": 200, "y": 30 }],
            "links": [{ "from": "D", "to": "x1", "how": "door" }, { "from": "x1", "to": "x2", "how": "up" }, { "from": "x2", "to": "dark" }, { "from": "P", "to": "Q" }, { "from": "Q", "to": "rock" }],
            "places": [{ "id": "dark", "kind": "k", "area": "a", "chart": "g", "x": 110, "y": 0 }, { "id": "rock", "kind": "k", "area": "a", "chart": "g", "x": 200, "y": 50 }] }));
        let (dark, rock) = (3, 4);
        let way = w.way(&on(&w, "g", 118.0, 0.0), Goal::Place(dark));
        assert_eq!((names(&w, &way), way.cost), (vec!["D".to_string(), "x1".into(), "x2".into()], 18.0 + 3.0 * BLIND));
        assert_eq!(names(&w, &w.way(&w.spot(dark), Goal::Place(2))), ["x2", "x1", "D"]);
        // A path in the open is not needed to come away from where it leads.
        assert_eq!((names(&w, &w.way(&on(&w, "g", 200.0, 90.0), Goal::Place(rock))), names(&w, &w.way(&w.spot(rock), Goal::Place(2)))), (vec!["P".to_string(), "Q".into()], vec![]));
        assert_eq!((w.known(dark), w.known(2), w.inside(w.lamps.iter().position(|l| l.id == "x1").unwrap()), w.inside(w.lamps.iter().position(|l| l.id == "Q").unwrap())), (true, false, true, false));
        // He stands at the second lamp of it: from there on.
        assert_eq!(names(&w, &w.way(&on(&w, "g", 201.0, 31.0), Goal::Place(rock))), ["Q"]);
    }
}
