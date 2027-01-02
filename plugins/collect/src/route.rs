//! Leads from place to place: finishes one district before the next, in a short order that is made anew as the player moves,
//! and does not jump to and fro between two places. Nothing here draws or stores.
use crate::data::{Known, LEVEL, Spot, called};
use crate::laid::{Laid, Stop};
use crate::plan;
use crate::steps::{self, Point, Says, lengths};
use crate::ways::{APART, AT, Goal, Way, Ways};
use std::collections::BTreeSet;
use std::rc::Rc;

// Metres.
const ARRIVE: f64 = 8.0;
const LEAVE: f64 = 13.0;
const NEAR: f64 = 20.0;
const NO_LONGER_NEAR: f64 = 28.0;
/// Who is so much further away from the target than he has been, and by such a part of that, has turned away from it.
const TURNED: (f64, f64) = (30.0, 0.25);
/// Then a new order takes the place of the one that leads to it if it saves so much.
const SAVES: f64 = 15.6;
const MOVED: f64 = 4.7;
/// What lies so near comes first, if the target is so many times as far: he has it before his eyes.
const BEFORE_HIM: (f64, f64) = (40.0, 3.0);
const PLAN_MS: u64 = 1000;
/// Who walks so much further away from the target, in another district, goes on in that one.
const WALKED_OFF: f64 = 98.0;
/// What he covers in a second, generously.
const SPEED: f64 = 10.0;
/// Away from the target the key means another place only if that is so much nearer.
const CLEARLY: f64 = 4.7;
/// Whoever has come so far away from where something fled, or has not caught it in so long, has given it up.
const GIVEN_UP: f64 = 400.0;
const CHASE_MS: u64 = 120_000;
const NOTICE_MS: u64 = 3000;
/// So long after another place was collected by mistake and taken back the key means the target.
const MEANT_MS: u64 = 10_000;
/// So long after the game itself has shown a place as collected the key may still be about that one; and so long before that he may have stood there.
const LATE_MS: u64 = 8000;
const BEEN_MS: u64 = 20_000;
/// Who has done so many of a kind knows how.
const LEARNED: usize = 2;
/// Another way takes the place of the one he is on only if it saves so much, and such a part of what is left.
const OTHER: (f64, f64) = (30.0, 0.25);
/// So near he has been at a lamp: in the open, and inside, where the next one may be a few steps on.
const CIRCLE: [f64; 2] = [6.0, 3.0];
/// How fast he is follows from where he was so long ago; from what is older than that nothing follows, nor from a jump.
const PACE_MS: [u64; 2] = [1000, 3000];
const JUMP: f64 = 40.0;
/// So long without a position he goes on as he went last. After that nobody knows where he is.
pub const LOST_MS: u64 = 3000;
/// Who walks is somewhere else at least this often.
const STOOD_MS: u64 = 1000;
/// He is not on a way that somebody has walked.
const NOWHERE: [f64; 2] = [f64::NEG_INFINITY; 2];
/// Metres: so near a way he is on it when he is seen again.
const BACK_ON: f64 = 10.0;
/// So far off the links where he was last he is somewhere else. So far beside a floor he has left it.
const OFF: f64 = 30.0;
/// Why one is the target after the one before it is done or put off.
const NEXT: &str = "next in the order";
/// How often a new order, and one that only follows the player, is disturbed to find a better one.
const KICKS: [usize; 2] = [150, 15];
/// So many of the nearest are put in order; of thousands the last would never matter.
const MOST: usize = 120;
/// So many of what is left the page shows in a line.
const LINE: usize = 600;
/// Who wants to begin high and only go down: so much more a metre up counts for him.
const UPHILL: f64 = 20.0;

/// What the player has collected, put off and switched off, for each place.
#[derive(Default)]
pub struct Marked { pub got: Vec<bool>, pub later: Vec<bool>, pub off: Vec<bool> }
impl Marked {
    pub fn left(&self, i: usize) -> bool { !self.got[i] && !self.off[i] }
    fn open(&self, i: usize) -> bool { self.left(i) && !self.later[i] }
}


#[derive(Clone, PartialEq, Debug)]
pub enum Undone { Collected { places: Vec<usize>, later: Vec<usize> }, PutOff(usize) }
struct Step { place: usize, target: Option<usize>, here: Option<Spot>, undone: Undone }

/// A mark on a chart.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark { pub x: f64, pub y: f64, pub what: What }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Next(usize), Stop(usize), Way }

#[derive(Clone, PartialEq, Debug)]
pub struct View {
    /// None: the player's own way has only points to pass.
    pub target: Option<usize>,
    /// He is led to a point of his own way that is only to be passed. The metres are those to the target
    /// along the way, or to its end.
    pub pass: bool,
    /// How he comes to where he is led, in the words of `route@1`.
    pub how: String,
    pub arrived: bool,
    /// A lamp to pass first, or another place: the node of it.
    pub gate: Option<usize>,
    /// Nobody knows where he is, and he says himself what is done: the step that he is at, or nothing if there is none left.
    pub by_hand: Option<String>,
    /// The lamp that he wants to go to himself; then there is no target.
    pub lamp: Option<usize>,
    /// What lies there, if this map does not have it; then there is no target either.
    pub lacks: Option<String>,
    /// Nobody knows where the next one is: no arrow, no metres.
    pub blind: bool,
    /// Floors further down, within the same place.
    pub floors: i32,
    /// In another world: neither way nor distance says anything.
    pub apart: bool,
    pub metres: f64,
    /// It has fled, and nobody knows where it is.
    pub fled: bool,
    /// The player holds on to the order that was made here.
    pub locked: bool,
    /// Clockwise from where the player looks.
    pub turn: f64,
    /// Higher than he is, if that is known.
    pub above: Option<i32>,
    /// Else: higher than the last place that was collected.
    pub climb: Option<i32>,
    pub left: usize,
    pub tips: Vec<String>,
    /// A file with one more of them.
    pub told: Option<String>,
    /// He is where the tips are of use.
    pub close: bool,
    pub notice: Option<String>,
}

/// The way that he is on: to where, over what, and how much of that is behind him.
struct Led { goal: Goal, way: Way, done: usize, /// He is at the next one, and still has to go on from there.
    there: bool }

pub struct Route {
    d: Rc<Ways>,
    led: Option<Led>,
    /// The node that he was at last, and where he stood then.
    node: Option<(u32, Spot)>,
    /// He has just gone in somewhere, or come out.
    crossed: bool,
    /// The places of which `position@1` has told that he is on a floor of them: there it tells when he is not. By their `group`.
    told: BTreeSet<usize>,
    /// The floor that he has gone to, where nobody tells it.
    deep: Option<u16>,
    /// The lamp that he wants to go to, before all else.
    lamp: Option<usize>,
    /// The player's own way; without one the way is made here.
    pub laid: Option<Laid>,
    /// He goes to a place off his way first.
    aside: bool,
    pub area: Option<usize>,
    pub order: Vec<usize>,
    /// Those further off, which are not in the order yet.
    later: usize,
    history: Vec<Step>,
    pub here: Option<Spot>,
    here_ms: u64,
    /// Where he was in the last seconds, and what he is told of the way that somebody has walked.
    trail: Vec<(u64, Spot)>,
    says: Says,
    /// How many metres of that way were behind him when he was seen last, and are now if he went on like that.
    along: [f64; 2],
    /// Without a position: what was still to be done on it, and how much of that he has done.
    hand: Option<(Vec<steps::Step>, usize)>,
    turn: f64,
    fresh: bool,
    pub arrived: bool,
    /// The target flees, and he is after it: since when, and from where.
    chase: Option<(u64, Spot)>,
    /// The player wants to go there himself: nothing else takes its place, not even what lies before him.
    own: bool,
    /// The order that he holds on to, over all areas: also those of it that are collected or put off, which keep their place in it. Empty: it
    /// is made as soon as it is known where he is.
    pub fixed: Option<Vec<usize>>,
    /// That is another one than was stored last.
    pub froze: bool,
    /// He is on the way to the target; before that a better one may still take its place.
    begun: bool,
    /// What he has to pass first; then `near` is about that.
    through: Option<usize>,
    near: Option<u64>,
    notice: Option<(u64, String)>,
    meant: Option<(u64, Spot)>,
    /// Where he has stood lately, and when.
    been: Vec<(u64, usize)>,
    /// The place that he was about when it was marked without him, and until when the key means it.
    ahead: Option<(u64, usize)>,
    from: Option<usize>,
    closest: f64,
    planned: Option<(u64, Spot)>,
    /// Why he is led to the target and to no other, for the log.
    why: String,
}

impl Led {
    /// Past all that he has been at and left again.
    /// `told`: as in `Route`.
    fn go_on(&mut self, d: &Ways, here: &Spot, end: &Spot, told: &BTreeSet<usize>) {
        let steps = &self.way.steps;
        let circle = |n: usize| CIRCLE[d.inside(n) as usize];
        let dark = |s: &Spot| s.floor.is_some() && !told.contains(&d.group(s));
        // One further on that he has come to counts for all before it, and so does the end, unless he is seen to stand above it.
        if self.done < steps.len() && d.near(here, end) <= AT && (end.floor.is_none() || dark(end) || d.group(here) == d.group(end)) { (self.done, self.there) = (steps.len(), false); return }
        if let Some(j) = (self.done + 1..steps.len()).rev().find(|&j| d.at(steps[j].node).is_some_and(|s| d.near(here, &s) <= circle(steps[j].node))) { (self.done, self.there) = (j, true); }
        while let Some(s) = steps.get(self.done) && let Some(at) = d.at(s.node) {
            let far = d.near(here, &at);
            self.there |= far <= circle(s.node);
            let next = steps.get(self.done + 1).map_or(Some(*end), |s| d.at(s.node));
            let passed = match next {
                // Behind a door that nobody has a map of: he was there, and is gone.
                None => self.there && far > circle(s.node),
                Some(n) if dark(&n) || dark(&at) => self.there && far > circle(s.node),
                Some(n) if d.group(&n) != d.group(&at) => d.group(here) == d.group(&n),
                Some(n) if !d.beside(&n, &at) => d.beside(here, &n) && !d.beside(here, &at),
                Some(n) => self.there && match (at.z, n.z, here.z) {
                    (Some(a), Some(b), Some(h)) if (a - b).abs() >= LEVEL => (h - b).abs() < (h - a).abs(),
                    _ => far > circle(s.node) || d.near(here, &n) < far,
                },
            };
            if !passed { break }
            (self.done, self.there) = (self.done + 1, false);
        }
    }
}

impl Route {
    pub fn new(d: Rc<Ways>) -> Route {
        Route { d, led: None, node: None, crossed: false, told: BTreeSet::new(), deep: None, lamp: None, laid: None, aside: false, area: None, order: vec![], later: 0, history: vec![], here: None, here_ms: 0, trail: vec![], says: Says::default(), along: NOWHERE, hand: None, turn: 0.0, fresh: false, arrived: false, chase: None, own: false, fixed: None, froze: false, begun: false, through: None, near: None, notice: None, meant: None, been: vec![], ahead: None, from: None, closest: f64::INFINITY, planned: None, why: String::new() }
    }
    fn at(&self, i: usize) -> &Spot { &self.d.places[i].at }
    /// So near to a place he has arrived; if it may lie anywhere around that spot, as soon as he can be beside it.
    fn reach(&self, i: usize) -> f64 { ARRIVE.max(self.d.places[i].within) }
    pub fn target(&self) -> Option<usize> { self.order.first().copied() }
    pub fn near(&self) -> bool { self.near.is_some() }
    /// Other lamps or links: he goes on with them from where he is.
    pub fn know(&mut self, d: Rc<Ways>) {
        let old = std::mem::replace(&mut self.d, d);
        let new = |n: usize| self.d.find(old.id(n));
        self.node = self.node.and_then(|(n, at)| Some((new(n as usize)? as u32, at)));
        self.lamp = self.lamp.and_then(new).filter(|n| self.d.lamp(*n).is_some());
        self.through = self.through.and_then(new);
        (self.led, self.hand, self.along) = (None, None, NOWHERE);
        if let Some(h) = &mut self.here { h.node = self.node.map(|n| n.0); }
        if let Some(l) = &mut self.laid { l.join(&self.d); }
    }
    /// Where he goes now, unless that is only a point of his own way.
    fn heads(&self) -> Option<Goal> { self.lamp.map(Goal::Lamp).or_else(|| self.target().filter(|_| self.pass().is_none() && self.chase.is_none()).map(Goal::Place)) }
    /// What he has to pass next.
    fn gate(&self) -> Option<usize> { let l = self.led.as_ref().filter(|l| Some(l.goal) == self.heads())?; Some(l.way.steps.get(l.done)?.node) }
    /// All that he still has to pass, for whoever wants to know.
    pub fn ahead(&self) -> impl Iterator<Item = usize> + '_ { self.led.iter().filter(|l| Some(l.goal) == self.heads()).flat_map(|l| l.way.steps[l.done..].iter().map(|s| s.node)) }
    /// The id of what he is led to.
    pub fn heads_to(&self) -> Option<&str> { match self.heads()? { Goal::Place(i) => Some(&self.d.places[i].id), Goal::Lamp(l) => Some(self.d.id(l)) } }
    /// What is left of the way to the target.
    fn rest(&self, here: &Spot, t: usize) -> f64 {
        let Some(l) = self.led.as_ref().filter(|l| l.goal == Goal::Place(t)) else { return self.d.walk_to(here, t) };
        self.left(here, l, &self.d.spot(t))
    }
    fn left(&self, here: &Spot, l: &Led, end: &Spot) -> f64 {
        let here = Spot { node: None, ..*here };
        match l.way.steps.get(l.done) { Some(s) => self.d.at(s.node).map_or(0.0, |a| self.d.straight(&here, &a)) + s.rest, None => self.d.straight(&here, end) }
    }
    fn at_node(&mut self, node: usize, here: &Spot) { self.node = Some((node as u32, *here)); if let Some(h) = &mut self.here { h.node = Some(node as u32); } }
    /// He goes on along the way that he is on, past what he has been at, or takes another one if that is much shorter.
    fn hold(&mut self, here: &Spot) {
        let d = self.d.clone();
        let crossed = std::mem::take(&mut self.crossed);
        let Some(goal) = self.heads() else { self.led = None; return };
        let Some(end) = (match goal { Goal::Place(i) => Some(d.spot(i)), Goal::Lamp(l) => d.at(l) }) else { self.led = None; return };
        let mut led = self.led.take().filter(|l| l.goal == goal);
        if let Some(l) = &mut led {
            let before = l.done;
            l.go_on(&d, here, &end, &self.told);
            if l.done > before { self.at_node(l.way.steps[l.done - 1].node, here); }
            // Through a door: now he is where it leads.
            if l.way.steps[before..l.done].iter().any(|s| d.leads(s.node).is_some()) { self.goes_to(l.way.steps.get(l.done).map_or(Some(end), |s| d.at(s.node)).and_then(|s| s.floor)); }
            if self.node.is_some_and(|n| self.behind_him(n.0 as usize, here)) { self.node = None; }
        }
        let new = d.way(&Spot { node: self.node.map(|n| n.0), ..*here }, goal);
        self.led = Some(match led {
            Some(l) if !crossed && { let left = self.left(here, &l, &end); new.cost + OTHER.0.max(left * OTHER.1) >= left } => l,
            _ => Led { goal, way: new, done: 0, there: false },
        });
        // He is at the lamp that he wanted to see.
        if let Some(l) = self.lamp && self.gate().is_none() && d.near(here, &end) <= CIRCLE[d.inside(l) as usize] { self.at_node(l, here); (self.lamp, self.led) = (None, None); }
    }

    fn goes_to(&mut self, floor: Option<u16>) { self.deep = floor.filter(|f| !self.told.contains(&self.d.charts[usize::from(*f)].group)); }
    /// On which floor he is, where `position@1` does not say it: somewhere in the place that he has gone into, until he has left that.
    fn floor(&mut self, spot: &mut Spot) {
        if spot.floor.is_some() { self.told.insert(self.d.group(spot)); self.deep = None; }
        self.deep = self.deep.filter(|&f| { let c = &self.d.charts[usize::from(f)]; c.under == Some(spot.chart) && c.bounds.is_none_or(|[l, t, r, b]| (l - OFF..=r + OFF).contains(&spot.x) && (t - OFF..=b + OFF).contains(&spot.y)) });
        if let Some(f) = self.deep { (spot.floor, spot.known) = (Some(f), Known::One); }
    }

    fn begin_leg(&mut self) {
        (self.arrived, self.through, self.near, self.meant, self.closest, self.planned) = (false, None, None, None, f64::INFINITY, None);
        (self.chase, self.own, self.begun, self.led) = (None, false, false, None);
        (self.hand, self.along) = (None, NOWHERE);
    }
    /// Along this way from now on, or as before.
    pub fn follow(&mut self, laid: Option<Laid>) { (self.laid, self.aside, self.later) = (laid, false, 0); self.order.clear(); self.begin_leg(); }
    /// The stop of the player's own way that he is led to.
    fn goal(&self) -> Option<&Stop> { self.laid.as_ref().filter(|_| !self.aside && self.lamp.is_none()).and_then(Laid::goal) }
    fn pass(&self) -> Option<&Stop> { self.goal().filter(|s| s.place.is_none()) }
    fn along(&mut self, here: &Spot, now: u64, m: &Marked) {
        let d = self.d.clone();
        let Some(l) = &mut self.laid else { return };
        l.tick(here, &d, m);
        let rest = l.rest(&d, m);
        let before = self.target();
        // The one that he wants to go to himself, or that has fled, comes first, whether it is on the way or not.
        let own = before.filter(|&t| (self.own || self.chase.is_some()) && m.open(t));
        self.aside = own.is_some_and(|t| rest.first() != Some(&t));
        self.order = own.into_iter().chain(rest.into_iter().filter(|i| Some(*i) != own)).collect();
        self.later = 0;
        if self.target() != before { self.begin_leg(); self.why = "next on his own way".into(); }
        self.area = self.target().map(|t| d.places[t].area);
        self.arrive(here, now);
        if let Some(t) = self.target() {
            self.closest = self.closest.min(self.rest(here, t));
            self.begun = true;
        }
    }
    /// Nothing but the player changes the target.
    fn held(&self) -> bool { self.own || self.chase.is_some() || self.locked() }
    /// Nothing but the player changes the order. A way that somebody has laid has its maker's.
    pub fn locked(&self) -> bool { self.fixed.is_some() || self.laid.is_some() }
    /// What the lock says: that the order stays, and of a way that somebody has laid that he goes to every stop of it.
    pub fn shut(&self) -> bool { self.laid.as_ref().map_or(self.fixed.is_some(), |l| l.whole) }
    /// On to this order, or if there is none to the one that is made here.
    pub fn lock(&mut self, order: Vec<usize>) {
        let mut had = BTreeSet::new();
        (self.fixed, self.froze) = (Some(order.into_iter().filter(|i| had.insert(*i)).collect()), true);
    }
    /// From here on it is made anew as he walks, one area after the other.
    pub fn unlock(&mut self) {
        if self.fixed.take().is_none() { return }
        self.froze = true;
        if self.laid.is_some() { return }
        let d = self.d.clone();
        self.order.retain(|&i| Some(d.places[i].area) == self.area);
        self.later += self.order.len().saturating_sub(MOST);
        self.order.truncate(MOST);
        // While it was locked he may have gone anywhere: once it is asked as of somebody who has turned away.
        (self.planned, self.closest) = (None, f64::NEG_INFINITY);
    }
    pub fn turn_lock(&mut self) {
        if self.laid.is_some() { return }
        if self.fixed.is_some() { self.unlock() } else if self.target().is_some() { self.lock(vec![]) }
    }
    /// What he collects is something else now: the order that he holds on to is made anew, from where he is.
    pub fn anew(&mut self) {
        let Some(f) = &mut self.fixed else { return };
        f.clear();
        self.froze = true;
        if self.laid.is_none() { self.order.truncate((self.own || self.chase.is_some()) as usize); self.area = None; }
    }
    /// These have grown again. They come after all others, or he would be led back in the middle of it.
    pub fn grown(&mut self, places: &[usize]) {
        let Some(f) = &mut self.fixed else { return };
        let (again, mut rest): (Vec<usize>, Vec<usize>) = f.iter().partition(|i| places.contains(i));
        if again.is_empty() { return }
        rest.extend(again);
        (*f, self.froze) = (rest, true);
    }
    /// What is left of the fixed order. What a puzzle has opened comes right after it, unless it has a place of its own.
    fn frozen(&self, open: &[bool]) -> Vec<usize> {
        let (d, fixed) = (&self.d, self.fixed.as_deref().unwrap_or_default());
        let (mut all, mut had) = (vec![], vec![false; open.len()]);
        for &i in fixed { had[i] = true; }
        for &i in fixed {
            if open[i] { all.push(i); }
            let mut more: Vec<usize> = d.places[i].opens.iter().rev().copied().collect();
            while let Some(k) = more.pop() {
                if std::mem::replace(&mut had[k], true) { continue }
                if open[k] { all.push(k); }
                more.extend(d.places[k].opens.iter().rev());
            }
        }
        all
    }
    /// Along the order that he holds on to, wherever he goes.
    fn hold_on(&mut self, here: &Spot, now: u64, open: &[bool], m: &Marked) {
        let d = self.d.clone();
        let before = self.target();
        // The one that he wants to go to himself, or that has fled, comes first.
        let own = before.filter(|&t| (self.own || self.chase.is_some()) && open[t]);
        let mut rest = self.frozen(open);
        if rest.is_empty() && open.contains(&true) {
            // It is used up, or not made yet: on with what is left in this world, or if that is nothing in the nearest other one.
            let mut more = self.tour(here.chart, None, None, false, m);
            if more.is_empty() && let Some((_, i)) = (0..open.len()).filter(|&i| open[i]).map(|i| (d.walk_to(here, i), i)).min_by(|a, b| a.0.total_cmp(&b.0)) { more = self.tour(self.at(i).chart, None, None, false, m); }
            let fixed = self.fixed.get_or_insert_default();
            more.retain(|i| !fixed.contains(i));
            fixed.extend(more);
            self.froze = true;
            rest = self.frozen(open);
        }
        self.order = own.into_iter().chain(rest.into_iter().filter(|i| Some(*i) != own)).collect();
        if self.target() != before { self.begin_leg(); self.why = "next in the order that he holds on to".into(); }
        self.area = self.target().map(|t| d.places[t].area);
        let mut has = vec![false; open.len()];
        for &i in &self.order { has[i] = true; }
        self.later = (0..open.len()).filter(|&i| open[i] && !has[i] && Some(d.places[i].area) == self.area).count();
        self.arrive(here, now);
        if let Some(t) = self.target() { self.closest = self.closest.min(self.rest(here, t)); self.begun = true; }
    }
    /// How many are left on his own way, or in the area that he is in: the order may go on after that.
    fn still(&self) -> usize { if self.laid.is_some() { self.order.len() } else { self.order.iter().filter(|&&i| Some(self.d.places[i].area) == self.area).count() + self.later } }
    /// To this one next, and nothing but the player changes that; without one the way goes on as it would.
    pub fn lead_to(&mut self, place: Option<usize>) {
        self.lamp = None;
        let Some(i) = place else { return self.chosen_himself() };
        if self.target() == Some(i) && self.own { return }
        self.area = Some(self.d.places[i].area);
        self.order.retain(|&o| o != i && Some(self.d.places[o].area) == self.area);
        self.order.insert(0, i);
        self.begin_leg();
        (self.begun, self.own) = (true, true);
        self.why = "he wants to go there".into();
    }
    /// To a lamp, and then on as before.
    pub fn lead_to_lamp(&mut self, lamp: usize) { (self.lamp, self.led, self.through, self.near) = (Some(lamp), None, None, None); (self.hand, self.along) = (None, NOWHERE); }
    /// The points of the way that he is on, with its end.
    fn points(&self) -> Option<(&Led, Vec<Point>)> {
        let (d, l) = (&self.d, self.led.as_ref().filter(|l| Some(l.goal) == self.heads())?);
        let end = match l.goal { Goal::Place(i) => Some(d.spot(i)), Goal::Lamp(n) => d.at(n) };
        let of = |s: &crate::ways::Step| Point { at: d.at(s.node), how: s.how.to_string(), words: d.lamp(s.node).map_or_else(|| d.place(s.node).map_or(String::new(), |p| format!("先到{}", d.places[p].name)), |l| l.words.clone()) };
        Some((l, l.way.steps.iter().map(of).chain([Point { at: end, how: l.way.how.to_string(), words: String::new() }]).collect()))
    }
    /// Somebody has walked it, so that its points say where one has to turn; of others only the signs are known.
    fn walked(&self, l: &Led) -> bool { l.way.steps.get(l.done).or(l.way.steps.last()).is_some_and(|s| self.d.id(s.node).contains('#')) }
    /// How many metres along it he is.
    fn along_it(&self, l: &Led, points: &[Point], here: &Spot) -> f64 {
        let along = lengths(points);
        let next = points[l.done].at.filter(|n| n.chart == here.chart).map_or(0.0, |n| here.flat(&n));
        (along[l.done] - next).max(if l.done == 0 { f64::NEG_INFINITY } else { along[l.done - 1] })
    }
    /// Metres a second, east and south, as he went last.
    fn pace(&self) -> (f64, f64) {
        let Some((b, to)) = self.trail.last() else { return (0.0, 0.0) };
        let Some((a, from)) = self.trail.iter().rev().skip(1).find(|t| t.0 + PACE_MS[0] <= *b).or(self.trail.first()).filter(|t| t.0 < *b) else { return (0.0, 0.0) };
        let s = (b - a) as f64 / 1000.0;
        ((to.x - from.x) / s, (to.y - from.y) / s)
    }
    /// What he hears of it now; for a moment also without a position.
    fn speak(&mut self, now: u64) {
        let gone = if self.fresh { 0 } else { now.saturating_sub(self.here_ms) };
        if gone >= LOST_MS { return self.says.hush() }
        let Some((points, at)) = self.here.and_then(|h| { let (l, p) = self.points().filter(|(l, _)| self.walked(l))?; let at = self.along_it(l, &p, &h); Some((p, at)) }) else { self.along = NOWHERE; return self.says.hush() };
        let (x, y) = self.pace();
        let fast = x.hypot(y);
        self.along = [at, at + fast * gone as f64 / 1000.0];
        self.says.hear(now, &points, self.along[1], fast);
    }
    /// Where he is; in the first moment without a position, where his last steps would have brought him, but not past what he goes to. Only what
    /// is shown goes by that.
    fn about(&self, now: u64) -> Option<Spot> {
        let here = self.here?;
        let gone = now.saturating_sub(self.here_ms);
        let (x, y) = self.pace();
        let fast = x.hypot(y);
        if self.fresh || gone >= LOST_MS || fast == 0.0 { return Some(here) }
        let to = match (self.gate(), self.lamp) { (Some(n), _) | (None, Some(n)) => self.d.at(n), _ => self.pass().map(|s| s.at).or_else(|| self.target().map(|t| *self.at(t))) };
        let left = to.filter(|t| !self.d.apart(t, &here)).map(|t| ((t.x - here.x) * x + (t.y - here.y) * y) / fast).filter(|l| *l > 0.0);
        let far = (fast * gone as f64 / 1000.0).min(left.map_or(f64::INFINITY, |l| (l - CIRCLE[1]).max(0.0))) / fast;
        Some(Spot { x: here.x + x * far, y: here.y + y * far, ..here })
    }
    /// Nobody knows where he is, and for longer than a moment. On a way that somebody has walked, or on over signs that have no position, he is
    /// told what is still to be done, step by step, and says himself when he has done it: no position is made up for that.
    pub fn lost(&mut self, now: u64) {
        if self.hand.is_some() || self.arrived { return }
        let Some((l, mut points)) = self.points() else { return };
        let (done, walked) = (l.done, self.walked(l));
        if !walked && l.way.steps[done..].iter().all(|s| self.d.at(s.node).is_some()) { return }
        // Of signs alone nobody knows where one turns between them.
        if !walked { for p in &mut points { p.at = None; } }
        // How he comes to the next point is said at the one behind him. What he would have passed since he was seen he has done only if he was told to.
        let open = |s: &steps::Step| s.along >= self.along[1] - AT || s.along >= self.along[0] - AT && !self.says.told(points[s.point].at, &s.word);
        let all: Vec<steps::Step> = steps::cut(&points).into_iter().filter(|s| s.point + 1 >= done + s.own as usize && (!walked || open(s))).collect();
        if all.is_empty() { return }
        self.hand = Some((all, 0));
        self.show_step(now);
    }
    /// Nothing new is said of who stands still: he has been where he was until now.
    pub fn stood(&self, now: u64) -> bool { self.fresh && now >= self.here_ms + STOOD_MS }
    pub fn by_hand(&self) -> bool { self.hand.is_some() }
    /// He has done that step. At the place itself it begins again, in case he has pressed once too often; at a sign he has arrived.
    pub fn next_step(&mut self, now: u64) {
        if let Some((all, n)) = &mut self.hand {
            if *n == all.len() && self.lamp.is_some() { (self.lamp, self.led, self.hand) = (None, None, None); return }
            *n = (*n + 1) % (all.len() + 1);
        } else if self.gate().is_some_and(|g| self.d.at(g).is_none()) && let Some(l) = &mut self.led { (l.done, l.there) = (l.done + 1, false); } else { return }
        self.show_step(now);
    }
    fn show_step(&mut self, now: u64) { self.near = Some(now); }
    /// He is seen again: he goes on from the part of the way that he is at now, not before what he has done by his own word.
    fn back_on(&mut self, here: &Spot) {
        let Some((all, n)) = self.hand.take() else { return };
        let d = self.d.clone();
        let Some((l, points)) = self.points() else { return };
        let from = if n == 0 { l.done } else { l.done.max(all.get(n).map_or(l.way.steps.len(), |s| s.point)) };
        let at = |i: usize| points[i].at.filter(|p| d.near(here, p).is_finite());
        let off = |i: usize| {
            let b = at(i)?;
            let Some(a) = i.checked_sub(1).and_then(at) else { return Some(here.flat(&b)) };
            let (x, y) = (b.x - a.x, b.y - a.y);
            let t = if x == 0.0 && y == 0.0 { 0.0 } else { (((here.x - a.x) * x + (here.y - a.y) * y) / (x * x + y * y)).clamp(0.0, 1.0) };
            Some(here.flat(&Spot { x: a.x + x * t, y: a.y + y * t, ..a }))
        };
        let to = (from..points.len()).filter_map(|i| Some((off(i)?, i))).filter(|o| o.0 <= BACK_ON).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(from, |o| o.1);
        if let Some(l) = &mut self.led && to > l.done { (l.done, l.there) = (to, false); let n = l.way.steps[to - 1].node; self.at_node(n, here); }
        self.near = None;
    }
    /// What he has to do next where he is led along a way that somebody has walked; empty while he only goes on, None where there is no such way
    /// or it is behind him.
    pub fn says(&self) -> Option<String> {
        let l = self.led.as_ref().filter(|l| Some(l.goal) == self.heads() && self.walked(l))?;
        self.says.text().map(String::from).or_else(|| (l.done < l.way.steps.len()).then(String::new))
    }
    pub fn to_lamp(&self) -> bool { self.lamp.is_some() }
    fn chosen_himself(&mut self) { (self.own, self.begun, self.planned) = (false, false, None); }
    /// The player has chosen or marked something on the page: something else may be better now. Only where he wants to go himself stays.
    pub fn chosen(&mut self) { (self.begun, self.planned) = (false, None); }

    /// Takes in where the player is, if that is known, and what is open; plans anew if that changes the best order.
    pub fn tick(&mut self, now: u64, pose: Option<(Spot, f64)>, m: &Marked) { self.take_in(now, pose, m); self.speak(now); }
    fn take_in(&mut self, now: u64, pose: Option<(Spot, f64)>, m: &Marked) {
        let d = self.d.clone();
        if pose.is_none() && self.stood(now) && let Some(h) = self.here { self.here_ms = now; self.trail.push((now, h)); }
        self.fresh = pose.is_some();
        // He has come into another world, of himself or through a door.
        let elsewhere = pose.as_ref().zip(self.here).is_some_and(|(p, h)| d.apart(&p.0, &h));
        if let Some((mut spot, turn)) = pose {
            self.floor(&mut spot);
            self.crossed |= self.here.is_none_or(|h| d.group(&h) != d.group(&spot));
            self.node = self.node.filter(|(n, at)| self.still_there(*n as usize, at, &spot));
            spot.node = self.node.map(|n| n.0);
            // Up in the street it can be a long way round to another entrance. That is not walking off.
            if self.came_up(&spot, now) { self.closest = f64::INFINITY; }
            self.trail.retain(|t| t.0 < now && now <= t.0 + PACE_MS[1]);
            if self.trail.last().is_some_and(|(t, at)| at.chart != spot.chart || at.flat(&spot) > JUMP * (now - t) as f64 / 1000.0) { self.trail.clear(); }
            self.trail.push((now, spot));
            (self.here, self.here_ms, self.turn) = (Some(spot), now, turn);
            self.back_on(&spot);
        }
        let Some(here) = self.here else { return };
        if self.lamp.is_some() { self.arrive(&here, now); }
        self.meant = self.meant.filter(|(until, at)| now < *until && d.away(&here, at) <= ARRIVE);
        self.notice = self.notice.take().filter(|n| now < n.0);

        let open = self.opened(m);
        let stands: Vec<usize> = (0..open.len()).filter(|&i| self.fresh && open[i] && here.flat(self.at(i)) <= self.reach(i) && d.away(&here, self.at(i)) <= self.reach(i)).collect();
        self.been.retain(|b| now < b.0 + BEEN_MS && !stands.contains(&b.1));
        self.been.extend(stands.into_iter().map(|i| (now, i)));
        if self.laid.is_some() { return self.along(&here, now, m) }
        if self.fixed.is_some() { return self.hold_on(&here, now, &open, m) }
        let before = self.target();
        self.order.retain(|&i| open[i]);
        if self.target() != before { self.begin_leg(); self.why = NEXT.into(); }

        let was = self.area;
        self.arrive(&here, now);
        if let Some(i) = self.before_him(&here, &open) {
            self.area = Some(d.places[i].area);
            self.order.retain(|&o| o != i && Some(d.places[o].area) == self.area);
            self.order.insert(0, i);
            self.begin_leg();
            self.begun = true;
            self.why = "it lies before him, and the one before is far off".into();
        }
        let area = self.choose_area(&here, &open, elsewhere);
        if area != self.area || area.is_none() { self.order.clear(); self.begin_leg(); }
        self.area = area;
        let new = area != was;
        let Some(area) = area else { return };
        let pool: Vec<usize> = (0..open.len()).filter(|&i| open[i] && d.places[i].area == area).collect();

        self.arrive(&here, now);
        let moved = self.planned.is_none_or(|(at, from)| now.saturating_sub(at) >= PLAN_MS && d.away(&here, &from) >= MOVED);
        if pool.len() != self.order.len() + self.later || moved && !self.arrived {
            let near = self.nearest(&here, &pool);
            self.later = pool.len() - near.len();
            let before = self.target();
            self.plan(&here, &near, KICKS[!new as usize]);
            if before.is_none() { self.why = if new { "first in the shortest order of the district that he is in or nearest to" } else { "first in the shortest order" }.into(); }
            self.planned = Some((now, here));
            self.arrive(&here, now);
        }
        if let Some(t) = self.target() {
            let rest = self.rest(&here, t);
            self.closest = if self.closest < 0.0 { rest } else { self.closest.min(rest) };
            self.begun = true;
        }
    }

    /// What a puzzle unlocks is no stop of its own until the puzzle is done.
    fn opened(&self, m: &Marked) -> Vec<bool> {
        let d = &self.d;
        let mut open: Vec<bool> = d.places.iter().enumerate().map(|(i, p)| m.open(i) && !p.opened_by.is_some_and(|p| m.left(p))).collect();
        // What only may be there waits until nothing certain is left in its area, unless he has chosen it himself.
        let mut certain = vec![false; d.areas.len()];
        for (p, open) in d.places.iter().zip(&open) { certain[p.area] |= *open && !p.maybe; }
        let chosen = self.target().filter(|_| self.own);
        for (i, p) in d.places.iter().enumerate() { open[i] &= !p.maybe || !certain[p.area] || chosen == Some(i); }
        open
    }
    /// What is left in the world of this chart, if `again` is given only of what grows again or only of the rest, in the order in which he will be led there: what is planned
    /// already, and then on as it is planned while he walks, one area after the other. `from`: where he was last, if this plugin has not
    /// seen him. `high`: in each area the highest first and from there down, as far as heights are known.
    pub fn tour(&self, chart: usize, again: Option<bool>, from: Option<Spot>, high: bool, m: &Marked) -> Vec<usize> {
        let d = &self.d;
        let mut open = self.opened(m);
        for (o, p) in open.iter_mut().zip(&d.places) { *o &= d.charts[p.at.chart].world == d.charts[chart].world && again.is_none_or(|a| d.kinds[p.kind].again == a); }
        let mut all: Vec<usize> = if high || self.here.is_none() || self.laid.is_some() { vec![] } else { self.order.iter().copied().filter(|&i| open[i]).collect() };
        for &i in &all { open[i] = false; }
        let mut at = all.last().map(|&i| d.spot(i)).or(self.here.or(from).filter(|h| d.charts[h.chart].world == d.charts[chart].world)).or_else(|| open.iter().position(|o| *o).map(|i| d.spot(i)));
        let mut area = self.area;
        while all.len() < LINE && let Some(here) = at {
            let has = |a: &usize| (0..open.len()).any(|i| open[i] && d.places[i].area == *a);
            let nearest = || (0..open.len()).filter(|&i| open[i]).map(|i| (d.walk_to(&here, i), d.places[i].area)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1);
            area = area.filter(has).or_else(|| d.area_at(&here).filter(has)).or_else(nearest);
            let Some(now) = area else { break };
            let pool: Vec<usize> = (0..open.len()).filter(|&i| open[i] && d.places[i].area == now).collect();
            let next = if high { self.down(pool) } else { self.short(&here, &self.nearest(&here, &pool), KICKS[0]) };
            for &i in &next { open[i] = false; }
            at = next.last().map(|&i| d.spot(i));
            all.extend(next);
        }
        all.truncate(LINE);
        all
    }
    /// The highest of them, and from there down. One of which no height is known is taken for a low one.
    fn down(&self, mut pool: Vec<usize>) -> Vec<usize> {
        let low = pool.iter().filter_map(|&i| self.at(i).z).fold(f64::INFINITY, f64::min);
        let z = |i: usize| self.at(i).z.unwrap_or(low);
        pool.sort_by(|&a, &b| z(b).total_cmp(&z(a)));
        pool.truncate(MOST);
        // Where nothing is known of any, all are as high as each other.
        let up = |a: usize, b: usize| if low.is_finite() { (z(b) - z(a)).max(0.0) * UPHILL } else { 0.0 };
        let cost: Vec<f64> = pool.iter().flat_map(|&a| pool.iter().map(move |&b| (a, b))).map(|(a, b)| self.d.cost(&self.d.spot(a), &self.d.spot(b)) + up(a, b)).collect();
        std::iter::once(0).chain(plan::order(&cost, pool.len(), KICKS[0], false)).map(|i| pool[i]).collect()
    }

    /// The nearest place, if it lies before him and the target far off; of another district only once he has walked off to there.
    /// Not where he has just taken back what he marked.
    fn before_him(&self, here: &Spot, open: &[bool]) -> Option<usize> {
        let (d, t) = (&self.d, self.target()?);
        if self.arrived || self.own || self.lamp.is_some() || self.chase.is_some() || self.meant.is_some() { return None; }
        let way = self.rest(here, t);
        // At an entrance he is nearly there, however deep it goes down behind it.
        let goal = self.gate().and_then(|g| d.at(g)).map_or(way, |g| d.away(here, &g));
        let off = way > self.closest + WALKED_OFF;
        let there = |i: usize| open[i] && here.flat(self.at(i)) <= BEFORE_HIM.0 && (off || d.places[i].area == d.places[t].area) && d.beside(here, self.at(i));
        let (far, i) = (0..open.len()).filter(|&i| there(i)).map(|i| (d.walk_to(here, i), i)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (i != t && far * BEFORE_HIM.1 < goal).then_some(i)
    }

    fn nearest(&self, here: &Spot, pool: &[usize]) -> Vec<usize> {
        if pool.len() <= MOST { return pool.to_vec(); }
        let mut all: Vec<(f64, usize)> = pool.iter().map(|&i| (if self.target() == Some(i) { 0.0 } else { self.d.walk_to(here, i) }, i)).collect();
        all.select_nth_unstable_by(MOST, |a, b| a.0.total_cmp(&b.0));
        all.truncate(MOST);
        all.into_iter().map(|a| a.1).collect()
    }

    /// He has just walked out of the place below ground that the target is in.
    fn came_up(&self, spot: &Spot, now: u64) -> bool {
        let (Some(before), Some(t)) = (self.here, self.target()) else { return false };
        let on_foot = (NO_LONGER_NEAR + SPEED * now.saturating_sub(self.here_ms) as f64 / 1000.0).min(WALKED_OFF);
        let below = self.d.group(self.at(t));
        self.d.group(&before) == below && self.d.group(spot) != below && (self.d.apart(&before, spot) || before.flat(spot) <= on_foot)
    }

    /// That node is in there, and he is not any more.
    fn behind_him(&self, node: usize, here: &Spot) -> bool { self.d.at(node).is_some_and(|s| self.d.on_floor(&s) && self.d.group(&s) != self.d.group(here)) }
    /// Whether he is still where that node is, and goes on from it.
    fn still_there(&self, node: usize, then: &Spot, here: &Spot) -> bool {
        let d = &self.d;
        if d.group(then) != d.group(here) || self.behind_him(node, here) { return false; }
        let next = self.gate().and_then(|g| d.at(g)).map_or(0.0, |g| then.flat(&g));
        then.flat(here) <= OFF + next || self.gate().is_some_and(|g| d.at(g).is_some_and(|g| here.flat(&g) <= OFF))
    }

    /// `elsewhere`: he has just come into another world.
    fn choose_area(&self, here: &Spot, open: &[bool], elsewhere: bool) -> Option<usize> {
        let d = &self.d;
        let has = |a: &usize| (0..open.len()).any(|i| open[i] && d.places[i].area == *a);
        let nearest = || (0..open.len()).filter(|&i| open[i]).map(|i| (d.walk_to(here, i), d.places[i].area)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1);
        // The way to every place there is: only when it matters where he is. Whose end is known he would be seen in.
        let around = || d.area_at(here).filter(has).or_else(|| nearest().filter(|a| !d.ends(*a, here)));
        if let Some(now) = self.area.filter(has) {
            let Some(t) = self.target().filter(|_| !self.held()) else { return Some(now) };
            // On the way to a door into that world he stays with it, but what lies around him where he has just come to is first.
            let apart = d.apart(here, self.at(t)) && (elsewhere || !self.begun || self.rest(here, t) >= APART);
            if !apart && self.rest(here, t) <= self.closest + WALKED_OFF { return Some(now); }
            let new = around();
            if apart && new.or_else(nearest).is_some_and(|a| a != now) || new.is_some_and(|a| a != now) && self.rest(here, t) > self.closest + WALKED_OFF { return new.or_else(nearest); }
            return Some(now);
        }
        around().or_else(nearest)
    }

    fn short(&self, from: &Spot, stops: &[usize], kicks: usize) -> Vec<usize> {
        let n = stops.len() + 1;
        let at: Vec<Spot> = std::iter::once(*from).chain(stops.iter().map(|&i| self.d.spot(i))).collect();
        let mut cost = vec![0.0; n * n];
        for a in 0..n {
            for b in a + 1..n {
                let c = self.d.cost(&at[a], &at[b]);
                (cost[a * n + b], cost[b * n + a]) = (c, c);
            }
        }
        plan::order(&cost, n, kicks, false).into_iter().map(|i| stops[i - 1]).collect()
    }
    /// Where he is below or above the ground, which place that is, by its `group`, and in how many spots of it something is left.
    pub fn left_here(&self, m: &Marked) -> Option<(usize, usize)> {
        let (d, here) = (&self.d, self.here.filter(|h| self.d.on_floor(h))?);
        let group = d.group(&here);
        let (_, own) = d.part(&buoy::json::json!({ "chart": d.charts[group].id }))?;
        Some((group, d.places.iter().enumerate().filter(|(i, p)| own[*i] && m.left(*i) && !p.maybe).count()))
    }
    pub fn long(&self, from: &Spot, order: &[usize]) -> f64 {
        let mut at = *from;
        order.iter().map(|&i| { let c = self.d.walk_to(&at, i); at = self.d.spot(i); c }).sum()
    }

    /// The target stays while he is on the way to it. The orders of so many places are only nearly the best: where these lie far apart, what
    /// one seems to save over the other comes and goes with every step.
    fn may_change(&self, here: &Spot, t: usize) -> bool {
        !self.arrived && !self.held() && (!self.begun || self.rest(here, t) > self.closest + TURNED.0.max(self.closest * TURNED.1))
    }
    fn plan(&mut self, here: &Spot, pool: &[usize], kicks: usize) {
        let new = self.short(here, pool, kicks);
        let Some(t) = self.target() else { self.order = new; return };
        if new.first() == Some(&t) { self.order = new; return; }
        // The best order that still begins with the present target.
        let others: Vec<usize> = pool.iter().copied().filter(|&i| i != t).collect();
        let mut keep = vec![t];
        keep.extend(self.short(&self.d.spot(t), &others, kicks));
        let saves = if self.may_change(here, t) { self.long(here, &keep) - self.long(here, &new) } else { 0.0 };
        if saves > SAVES {
            self.why = format!("{}, and this order is {saves:.0} m shorter than from {}", if self.begun { "he has turned away" } else { "he was not on his way yet" }, called(&self.d.places[t].id));
            self.order = new;
            self.begin_leg();
        } else { self.order = keep; }
    }

    fn arrive(&mut self, here: &Spot, now: u64) {
        self.hold(here);
        let Some(t) = self.target().filter(|_| self.hand.is_none()) else { return };
        self.chase = self.chase.filter(|(since, from)| now < since + CHASE_MS && !self.d.apart(here, from) && here.flat(from) <= GIVEN_UP);
        if self.chase.is_some() { return }
        if self.pass().is_some() || self.lamp.is_some() && self.gate().is_none() { (self.arrived, self.through, self.near) = (false, None, None); return }
        let gate = self.gate();
        if self.through != gate { (self.through, self.near) = (gate, None); }
        // An entrance is near only from outside: from inside it looks different.
        let away = gate.map_or(self.d.away(here, self.at(t)), |g| self.d.at(g).map_or(0.0, |g| if self.d.group(&g) == self.d.group(here) { self.d.away(here, &g) } else { f64::INFINITY }));
        let more = if gate.is_none() { self.reach(t) - ARRIVE } else { 0.0 };
        self.arrived = gate.is_none() && away <= more + if self.arrived { LEAVE } else { ARRIVE };
        let near = away <= more + if self.near.is_some() { NO_LONGER_NEAR } else { NEAR };
        self.near = near.then(|| self.near.unwrap_or(now));
        if self.arrived && self.d.kinds[self.d.places[t].kind].flees { self.chase = Some((now, *here)); }
    }

    /// These are being marked because the game shows them as collected. If he was about one of them, his key may come a moment later.
    pub fn seen_taken(&mut self, now: u64, places: &[usize]) {
        let last = self.been.iter().filter(|b| places.contains(&b.1)).max_by_key(|b| b.0).map(|b| b.1);
        if let Some(i) = self.target().filter(|t| places.contains(t)).or(last) { self.ahead = Some((now + LATE_MS, i)); }
    }
    /// These are not collected after all: the game still shows them.
    pub fn put_back(&mut self, now: u64, places: &[usize]) {
        for s in &mut self.history { if let Undone::Collected { places: all, .. } = &mut s.undone { all.retain(|i| !places.contains(i)); } }
        self.history.retain(|s| !matches!(&s.undone, Undone::Collected { places, .. } if places.is_empty()));
        self.notice = match places { [] => return, [i] => Some((now + NOTICE_MS, format!("「{}」还没收集，已放回", self.d.places[*i].name))), all => Some((now + NOTICE_MS, format!("{} 处还没收集，已放回", all.len()))) };
    }

    /// What the key means: the target or, away from it, the place he stands at. That may be marked already.
    fn meant(&self, now: u64, m: &Marked) -> Option<usize> {
        let (d, target) = (&self.d, self.target());
        let ahead = self.ahead.filter(|a| now < a.0 && m.got[a.1]).map(|a| a.1);
        let Some(here) = self.here.filter(|_| self.fresh) else { return ahead.or(target) };
        let away = |i: usize| d.away(&here, self.at(i));
        if self.meant.is_some() || self.chase.is_some() || target.is_some_and(|t| away(t) <= self.reach(t)) { return target; }
        let reach = target.map_or(ARRIVE, |t| (away(t) - CLEARLY).min(ARRIVE));
        (0..d.places.len()).filter(|&i| m.left(i) && away(i) <= reach).min_by(|&a, &b| away(a).total_cmp(&away(b)))
            // At a chest that has opened, what unlocks it is done too.
            .map(|i| d.places[i].opened_by.filter(|&p| m.left(p)).unwrap_or(i)).or(ahead).or(target)
    }

    /// Through with a stop that this map does not have, or that is collected: there is nothing to mark, and none of the others is meant.
    pub fn leave(&mut self, put_off: bool) -> bool {
        let been = self.laid.as_ref().is_some_and(Laid::been);
        let Some(at) = self.goal().filter(|s| s.lacks.is_some() || been).map(|s| s.at) else { return false };
        if !put_off && !self.here.is_some_and(|h| self.fresh && self.d.away(&h, &at) <= ARRIVE) { return false }
        if let Some(l) = &mut self.laid { l.leave(); }
        true
    }

    /// The places that are collected now: the one that is meant, and what it unlocks if that is part of the same stop.
    pub fn collect(&mut self, now: u64, m: &Marked) -> Vec<usize> {
        let Some(place) = self.meant(now, m) else { return vec![] };
        let d = self.d.clone();
        if m.got[place] { self.notice = Some((now + NOTICE_MS, format!("已收集「{}」", d.places[place].name))); return vec![]; }
        let here = self.here.filter(|_| self.fresh);
        let beside = |i: usize| [Some(*self.at(place)), here].iter().flatten().any(|s| d.away(s, self.at(i)) <= ARRIVE);
        let mut places = vec![place];
        places.extend(d.places[place].opens.iter().copied().filter(|&i| beside(i)));
        places.retain(|&i| !m.got[i]);
        if let (Some(h), Some(n)) = (self.here, d.spot(place).node) { self.at_node(n as usize, &h); }
        if let (Some(h), Some(f)) = (self.here, self.at(place).floor) && self.fresh && d.away(&h, self.at(place)) <= LEAVE { self.goes_to(Some(f)); }
        let later = places.iter().copied().filter(|&i| m.later[i]).collect();
        let target = self.target();
        // Told if he may not have meant it: another place, or a target that is still far off.
        if target != Some(place) || self.chase.is_none() && !self.here.is_some_and(|h| d.away(&h, self.at(place)) <= self.reach(place) - ARRIVE + LEAVE) { self.notice = Some((now + NOTICE_MS, format!("已收集「{}」", d.places[place].name))); }
        if target == Some(place) { self.begin_leg(); self.why = NEXT.into(); } else { self.planned = None; }
        self.order.retain(|&i| i != place);
        self.history.push(Step { place, target, here: self.here, undone: Undone::Collected { places: places.clone(), later } });
        self.from = Some(place);
        places
    }

    /// Why he is led there, in one line: how far it is, the reason, and how much longer all of them would take if the way began with the
    /// nearest of the others.
    pub fn because(&self) -> Option<String> {
        let (d, t, here) = (&self.d, self.target()?, self.here?);
        let line = format!("target {} {}, {:.0} m: {}", called(&d.places[t].id), called(&d.kinds[d.places[t].kind].id), self.rest(&here, t), self.why);
        let Some((far, o)) = self.order[1..].iter().map(|&i| (d.walk_to(&here, i), i)).min_by(|a, b| a.0.total_cmp(&b.0)) else { return Some(line + "; there is no other") };
        if self.locked() { return Some(line) }
        let others: Vec<usize> = self.order.iter().copied().filter(|&i| i != o).collect();
        let mut other = vec![o];
        other.extend(self.short(&d.spot(o), &others, KICKS[1]));
        Some(format!("{line}; {} places in {:.0} m; next best {}, {far:.0} m, all in {:.0} m", self.order.len(), self.long(&here, &self.order), called(&d.places[o].id), self.long(&here, &other)))
    }

    pub fn tell(&mut self, now: u64, text: String) { self.notice = Some((now + NOTICE_MS, text)); }
    pub fn put_off(&mut self) -> Option<usize> {
        let place = self.target()?;
        self.order.remove(0);
        self.begin_leg();
        self.why = NEXT.into();
        self.history.push(Step { place, target: Some(place), here: self.here, undone: Undone::PutOff(place) });
        Some(place)
    }

    /// Takes back the last of both. If the route led to that place, it does so again.
    /// Another plays: what the one before has done is not undone for him.
    pub fn forget(&mut self) { self.history.clear(); }
    pub fn undo(&mut self, now: u64) -> Option<Undone> {
        let Step { place, target, here: then, undone } = self.history.pop()?;
        let d = self.d.clone();
        let meant = self.meant;
        self.from = None;
        self.notice = Some((now + NOTICE_MS, format!("已撤回「{}」", d.places[place].name)));
        if target == Some(place) {
            self.area = Some(d.places[place].area);
            self.order.retain(|&i| i != place && Some(d.places[i].area) == self.area);
            self.order.insert(0, place);
            self.begin_leg();
            self.why = "he has taken back what he did there".into();
            if let Some(l) = &mut self.laid { l.back_to(place); }
        } else {
            let leads = self.target();
            // What it had unlocked is shut again, and the route leads where it did before.
            self.order.retain(|&i| d.places[i].opened_by != Some(place));
            if !self.held() && let Some(at) = self.order.iter().position(|&i| Some(i) == target) { self.order[..=at].rotate_right(1); }
            if self.target() != leads { self.begin_leg(); self.why = "led there before he did what he has taken back".into(); }
            if self.area == Some(d.places[place].area) { self.order.push(place); }
            self.meant = then.filter(|t| self.here.is_some_and(|h| d.away(&h, t) <= ARRIVE)).map(|t| (now + MEANT_MS, t)).or(meant);
        }
        // Counts as planned just now, or the target might change at once.
        self.planned = self.here.map(|h| (0, h));
        Some(undone)
    }

    /// Files that may be needed soon: what is told of the next places.
    pub fn files(&self, count: usize) -> Vec<String> {
        self.ahead().filter_map(|g| self.d.lamp(g)).map(|l| &l.photo).chain(self.order.iter().take(count).flat_map(|&i| { let p = &self.d.places[i]; [&p.photo, &p.told].into_iter().chain(p.more.iter().map(|m| &m.0)) })).filter(|p| !p.is_empty()).cloned().collect()
    }

    /// The map's pictures of what he looks for now, each with what is said of it alone: before a door that is the door.
    pub fn leaves(&self, v: &View) -> Vec<(&str, &str)> {
        let all: Vec<(&str, &str)> = match v.gate {
            Some(g) => self.d.lamp(g).map(|l| (l.photo.as_str(), "")).into_iter().collect(),
            None => v.target.map(|t| &self.d.places[t]).into_iter().flat_map(|p| [(p.photo.as_str(), "")].into_iter().chain(p.more.iter().map(|m| (m.0.as_str(), m.1.as_str())))).collect(),
        };
        all.into_iter().filter(|l| !l.0.is_empty()).collect()
    }

    /// The next moment at which something changes by itself.
    pub fn next_change(&self, now: u64) -> Option<u64> {
        [self.notice.as_ref().map(|n| n.0), self.says.waits()].into_iter().flatten().filter(|t| *t > now).min()
    }

    pub fn view(&self, now: u64, m: &Marked) -> Option<View> {
        let d = &self.d;
        let here = self.about(now)?;
        let turn = |goal: &Spot| ((goal.x - here.x).atan2(here.y - goal.y).to_degrees() - self.turn).rem_euclid(360.0);
        let above = |z: Option<f64>| z.zip(here.z).map(|(a, b)| (a - b).round() as i32).filter(|c| c.abs() as f64 >= LEVEL);
        let notice = self.notice.as_ref().filter(|n| now < n.0).map(|n| n.1.clone());
        let hand = self.hand.as_ref().map(|(all, n)| all.get(*n));
        let step = self.led.as_ref().and_then(|l| l.way.steps.get(match hand { Some(s) => s?.point, None => l.done })).filter(|_| self.gate().is_some());
        let by_hand = hand.map(|s| s.map_or(String::new(), |s| s.word.clone()));
        if let Some(l) = self.lamp {
            let node = step.map_or(l, |s| s.node);
            let at = d.at(node);
            let how = step.map_or_else(|| self.led.as_ref().map_or("", |l| &l.way.how), |s| &s.how);
            return Some(View { by_hand, target: None, lamp: Some(l), lacks: None, pass: true, how: how.into(), arrived: false, gate: step.map(|s| s.node), blind: at.is_none(), floors: at.and_then(|a| d.floors(&here, &a)).unwrap_or(0), apart: at.is_some_and(|a| d.apart(&here, &a)), metres: at.map_or(0.0, |a| here.flat(&a)), fled: false, locked: false,
                turn: at.map_or(0.0, |a| turn(&a)), above: at.and_then(|a| above(a.z)), climb: None, left: self.still(), tips: vec![], told: None, close: false, notice });
        }
        if let Some(s) = self.pass() {
            let (mut at, mut metres) = (here, 0.0);
            for s in self.laid.iter().flat_map(|l| l.ahead(d, m)) { metres += at.flat(&s.at); at = s.at; if s.place.is_some() || s.lacks.is_some() { break } }
            return Some(View { by_hand, target: self.target().filter(|_| s.lacks.is_none()), lamp: None, lacks: s.lacks.clone(), blind: false, pass: true, how: s.how.clone(), arrived: false, gate: None, floors: d.floors(&here, &s.at).unwrap_or(0), apart: d.apart(&here, &s.at), metres, fled: false, locked: false,
                turn: turn(&s.at), above: above(s.at.z), climb: None, left: self.still(), tips: vec![], told: None, close: false, notice });
        }
        let target = self.target()?;
        let p = &d.places[target];
        let fled = self.chase.is_some();
        let gate = step.map(|s| s.node);
        // He may be behind the wall of it, on the wrong side: then he has not arrived, whatever the metres say.
        let at = gate.map_or(Some(p.at), |g| d.at(g));
        let goal = &at.unwrap_or(here);
        let (mut tips, mut told) = (vec![], None);
        match gate {
            None => {
                tips.push(&p.way);
                if self.near.is_some() {
                    tips.push(&p.tip);
                    told = Some(p.told.clone()).filter(|t| !t.is_empty());
                    let done = (0..d.places.len()).filter(|&i| m.got[i] && d.places[i].skill == p.skill).count();
                    if done < LEARNED { tips.extend(d.skills.get(&p.skill)); }
                }
            }
            Some(g) => {
                // From inside he sees the exit.
                if let Some(e) = d.lamp(g).filter(|e| e.at.is_none_or(|a| d.group(&here) == d.group(&a))) {
                    // Of any other lamp that stands in the line below the name.
                    if d.leads_into(g, &p.at) { tips.push(&e.words); }
                    if self.near.is_some() { tips.push(&e.tip); }
                }
            }
        }
        // How he comes to it from the last lamp, or as his own way has it.
        let how = match step { Some(s) => s.how.to_string(), None if self.arrived => String::new(), None => self.led.as_ref().map(|l| l.way.how.to_string()).filter(|h| !h.is_empty()).or_else(|| self.goal().map(|s| s.how.clone())).unwrap_or_default() };
        Some(View {
            arrived: self.arrived || by_hand.as_ref().is_some_and(String::is_empty), by_hand, target: Some(target), lamp: None, lacks: None, blind: at.is_none(), pass: false, how, fled, locked: self.fixed.is_some() && self.laid.is_none(), gate, floors: if fled { 0 } else { d.floors(&here, goal).unwrap_or(0) }, metres: here.flat(goal),
            turn: turn(goal),
            above: above(goal.z),
            climb: self.from.filter(|_| here.z.is_none() && gate.is_none()).and_then(|f| Some((p.at.z? - self.at(f).z?).round() as i32)).filter(|c| c.abs() as f64 >= LEVEL),
            left: self.still(), apart: !fled && d.apart(&here, goal),
            told, tips: tips.into_iter().filter(|t| !t.is_empty()).cloned().collect(),
            close: self.near.is_some(),
            notice,
        })
    }

    /// The next stops and the entrances on the way, for each chart, in the order in which he comes by.
    pub fn marks(&self, most: usize, m: &Marked) -> Vec<Vec<Mark>> {
        let d = &self.d;
        let mut all: Vec<Vec<Mark>> = d.charts.iter().map(|_| vec![]).collect();
        // Behind what has fled no way leads on to the next.
        let Some(here) = self.here.filter(|_| self.chase.is_none()) else { return all };
        // An order over all areas is long, and each of its stops needs the way to it.
        let most = if self.laid.is_none() { most.min(MOST) } else { most };
        // A floor of the ground is seen there as the ground.
        let mut put = |on: &Spot, at: &Spot, what: What| for c in on.charts().filter(|c| d.charts[*c].under.is_none()) {
            let m = Mark { x: at.x, y: at.y, what };
            if all[c].last() != Some(&m) { all[c].push(m); }
        };
        let mut at = here;
        let pass = |put: &mut dyn FnMut(&Spot, &Spot, What), at: &mut Spot, steps: &mut dyn Iterator<Item = usize>, end: &Spot| for g in steps {
            let Some(e) = d.at(g) else { continue };
            // On the chart that he leaves and on the one that he comes to: an entrance is seen from both sides.
            if d.group(at) != d.group(&e) && !d.apart(at, &e) { put(at, &e, What::Way); }
            put(&e, &e, What::Way);
            if d.leads_into(g, end) && d.group(at) != d.group(end) && !d.apart(end, &e) { put(end, &e, What::Way); }
            *at = Spot { node: Some(g as u32), ..e };
        };
        if let Some(l) = self.lamp && let Some(e) = d.at(l) { pass(&mut put, &mut at, &mut self.ahead(), &e); put(&e, &e, What::Way); at = e; }
        // On his own way also what is only to be passed.
        let first = self.target().filter(|_| self.laid.is_none() || self.aside).map(|t| (Some(t), d.spot(t)));
        let rest: Vec<(Option<usize>, Spot)> = match &self.laid { Some(l) => l.ahead(d, m).into_iter().filter(|s| first.is_none() || s.place != first.and_then(|f| f.0)).map(|s| (s.place, s.at)).collect(), None => self.order.iter().skip(1).map(|&i| (Some(i), d.spot(i))).collect() };
        let mut places = 0;
        for (i, p) in first.into_iter().chain(rest) {
            if places == most { break }
            let p = &p;
            let Some(i) = i else { put(p, p, What::Way); at = *p; continue };
            let n = places;
            places += 1;
            // The next one by the way that he is on, and those after it as it would be.
            if n == 0 && self.led.as_ref().is_some_and(|l| l.goal == Goal::Place(i)) { pass(&mut put, &mut at, &mut self.ahead(), p); }
            else { let w = d.way(&at, Goal::Place(i)); pass(&mut put, &mut at, &mut w.steps.iter().map(|s| s.node), p); }
            let what = if n == 0 { What::Next(i) } else { What::Stop(i) };
            put(p, p, what);
            // On another floor he sees the spot below or above it.
            if n == 0 && d.floors(&here, p).is_some_and(|f| f != 0) { put(&here, p, what); }
            at = *p;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Data;

    /// The two settings of the card are called by the distance at which it becomes the other one.
    #[test]
    fn the_settings_name_the_distance_at_which_the_card_changes() {
        let m = include_str!("../plugin.toml");
        assert!(m.contains(&format!("name = \"{NEAR:.0} 米以外\"")) && m.contains(&format!("name = \"{NEAR:.0} 米以内\"")));
    }
    use buoy::json::{Value, json};

    /// A town of two districts, a sewer with two floors below it, and two ways down: at (40, 40) and (360, 360).
    fn town(places: &[Value]) -> Player {
        let square = |x: f64| json!([[x, 0], [x + 400.0, 0], [x + 400.0, 400], [x, 400]]);
        let all: Vec<Value> = places.iter().map(|p| {
            let mut o = json!({ "kind": "chest", "area": "A", "chart": "street", "photo": format!("{}.jpg", p["id"].as_str().unwrap()) });
            for (k, v) in p.as_object().unwrap() { o[k] = v.clone(); }
            o
        }).collect();
        let d = Data::read(json!({
            "charts": [{ "id": "street" }, { "id": "b1", "floor": "B1", "area": "S" }, { "id": "b2", "floor": "B2", "area": "S" }],
            "kinds": [{ "id": "chest", "name": "箱" }, { "id": "cell", "name": "电胞", "flees": true }], "skills": { "lock": "撬" },
            "areas": [{ "id": "A", "shape": square(0.0) }, { "id": "B", "shape": square(400.0) }, { "id": "S", "in": "A" }],
            "entrances": [{ "id": "E1", "chart": "street", "x": 40, "y": 40, "to": "S", "photo": "E1.jpg", "way": "院子里", "tip": "移开井盖" }, { "id": "E2", "chart": "street", "x": 360, "y": 360, "to": "S" }],
            "places": all,
        }).to_string().as_bytes()).unwrap();
        let n = places.len();
        let d = Rc::new(Ways::new(Rc::new(d), Default::default()));
        Player { r: Route::new(d.clone()), m: Marked { got: vec![false; n], later: vec![false; n], off: vec![false; n] }, d, now: 0 }
    }
    fn at(id: &str, x: f64, y: f64) -> Value { json!({ "id": id, "x": x, "y": y }) }
    fn with(mut p: Value, more: Value) -> Value { for (k, v) in more.as_object().unwrap() { p[k] = v.clone(); } p }
    fn below(id: &str, x: f64, y: f64, floor: &str) -> Value { with(at(id, x, y), json!({ "chart": floor, "area": "S" })) }

    struct Player { r: Route, m: Marked, d: Rc<Ways>, now: u64 }
    impl Player {
        fn go(&mut self, chart: &str, x: f64, y: f64) -> &mut Self {
            self.now += 2000;
            let here = Spot { x, y, z: None, chart: self.d.chart(chart).unwrap(), ..Spot::default() };
            self.r.tick(self.now, Some((here, 0.0)), &self.m);
            self
        }
        fn at(&mut self, x: f64, y: f64) -> &mut Self { self.go("street", x, y) }
        fn up(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
            self.now += 2000;
            self.r.tick(self.now, Some((Spot { x, y, z: Some(z), ..Spot::default() }, 0.0)), &self.m);
            self
        }
        fn stay(&mut self) { let h = self.r.here.unwrap(); let c = self.d.charts[h.chart].id.clone(); self.now -= 1990; self.go(&c, h.x, h.y); }
        fn collect(&mut self) -> Vec<String> {
            let all = self.r.collect(self.now, &self.m);
            for &i in &all { (self.m.got[i], self.m.later[i]) = (true, false); }
            self.stay();
            all.iter().map(|&i| self.d.places[i].id.clone()).collect()
        }
        fn put_off(&mut self) { if let Some(i) = self.r.put_off() { self.m.later[i] = true; } self.stay(); }
        fn undo(&mut self) -> bool {
            let u = self.r.undo(self.now);
            match &u { Some(Undone::Collected { places, later }) => { for &i in places { self.m.got[i] = false; } for &i in later { self.m.later[i] = true; } } Some(Undone::PutOff(i)) => self.m.later[*i] = false, None => {} }
            self.stay();
            u.is_some()
        }
        fn target(&self) -> &str { self.r.target().map_or("", |i| &self.d.places[i].id) }
        fn view(&self) -> View { self.r.view(self.now, &self.m).unwrap() }
        fn marks(&self, chart: &str) -> Vec<(f64, f64, bool)> { self.r.marks(9, &self.m)[self.d.chart(chart).unwrap()].iter().map(|m| (m.x, m.y, m.what == What::Way)).collect() }
    }

    /// A cave with a door at its west end, its floors known as the ground, and another world behind a door in the north.
    fn cave(places: &[Value]) -> Player {
        let mut p = town(&[]);
        let all: Vec<Value> = places.iter().map(|p| with(json!({ "kind": "k", "area": "a", "chart": "g", "y": 50 }), p.clone())).collect();
        let floor = |id: &str, name: &str| json!({ "id": id, "floor": name, "under": "g", "stack": "cave", "name": "叩天关", "world": "1", "within": [0, 0, 400, 100] });
        let d = Data::read(json!({
            "charts": [{ "id": "g", "world": "1" }, floor("up", "上层"), floor("low", "下层"), { "id": "in", "world": "2", "name": "遂明" }],
            "kinds": [{ "id": "k", "name": "箱" }], "areas": [{ "id": "a", "name": "武陵城" }, { "id": "o", "name": "遂明" }],
            "entrances": [], "lamps": [{ "id": "W", "chart": "g", "x": 0, "y": 50 }, { "id": "N", "chart": "g", "x": 200, "y": -300 }],
            "links": [{ "from": "W", "to": "up", "how": "door" }, { "from": "N", "to": "in", "how": "door" }], "places": all,
        }).to_string().as_bytes()).unwrap();
        p.d = Rc::new(Ways::new(Rc::new(d), Default::default()));
        (p.r, p.m) = (Route::new(p.d.clone()), Marked { got: vec![false; places.len()], later: vec![false; places.len()], off: vec![false; places.len()] });
        p
    }
    impl Player {
        fn on(&mut self, chart: &str, x: f64, y: f64) -> &mut Self { self.now += 2000; let s = self.d.locate(&json!({ "chart": chart, "x": x, "y": y })).unwrap(); self.r.tick(self.now, Some((s, 0.0)), &self.m); self }
        fn gate(&self) -> &str { self.view().gate.map_or("", |g| self.d.id(g)) }
        fn take(&mut self) -> String { let h = self.r.here.unwrap(); let all = self.r.collect(self.now, &self.m); for &i in &all { self.m.got[i] = true; } let s = Spot { floor: if h.known == Known::One { None } else { h.floor }, known: Known::All, ..h }; self.now += 10; self.r.tick(self.now, Some((s, 0.0)), &self.m); all.iter().map(|&i| &*self.d.places[i].id).collect() }
    }

    /// Outside he goes to the door first, also right above the chest; inside he does not.
    #[test]
    fn into_a_cave_by_its_door() {
        let two = [json!({ "id": "chest", "floor": "low", "x": 200 }), json!({ "id": "next", "floor": "up", "x": 260 })];
        let mut p = cave(&two);
        p.r.told.insert(1);
        p.on("g", 100.0, 50.0);
        p.r.lead_to(Some(0));
        p.on("g", 200.0, 50.0);
        assert_eq!((p.target(), p.gate(), p.view().arrived), ("chest", "W", false));
        p.on("g", 3.0, 50.0);
        assert_eq!(p.gate(), "W", "before the door he is not through it");
        p.on("up", 12.0, 50.0);
        assert_eq!((p.gate(), p.view().floors, p.view().arrived), ("", 1, false));
        p.on("up", 200.0, 50.0);
        assert_eq!((p.gate(), p.view().floors, p.view().arrived), ("", 1, false), "a floor above it");
        p.on("low", 200.0, 50.0);
        assert_eq!((p.gate(), p.view().floors, p.view().arrived), ("", 0, true));
        assert_eq!((p.r.left_here(&p.m), p.take(), p.target(), p.gate()), (Some((1, 2)), "chest".into(), "next", ""));
        assert_eq!(p.r.left_here(&p.m), Some((1, 1)));
    }
    /// The same where nobody tells on which floor he is: he has gone through the door, so he is in there until he goes out again.
    #[test]
    fn a_cave_that_nobody_sees() {
        let mut p = cave(&[json!({ "id": "chest", "floor": "low", "x": 200 }), json!({ "id": "next", "floor": "up", "x": 260 }), json!({ "id": "far", "x": 300, "y": 900 })]);
        p.on("g", -40.0, 50.0);
        p.r.lead_to(Some(0));
        p.on("g", -30.0, 50.0);
        assert_eq!((p.target(), p.gate()), ("chest", "W"));
        p.on("g", 2.0, 50.0).on("g", 20.0, 50.0);
        assert_eq!((p.gate(), p.view().floors), ("", 0));
        p.on("g", 198.0, 50.0);
        assert_eq!((p.view().arrived, p.take(), p.target(), p.gate()), (true, "chest".into(), "next", ""), "not back to the door");
        p.on("g", 259.0, 50.0);
        assert_eq!((p.take(), p.target(), p.gate()), ("next".into(), "far", "W"));
        p.on("g", 1.0, 50.0).on("g", -20.0, 50.0).on("g", -25.0, 50.0);
        assert_eq!((p.gate(), p.r.here.unwrap().floor), ("", None));
    }
    #[test]
    fn into_another_world_by_its_door() {
        let mut p = cave(&[json!({ "id": "desk", "chart": "in", "area": "o", "x": 9000 }), json!({ "id": "shelf", "chart": "in", "area": "o", "x": 9100 })]);
        p.on("g", 200.0, 0.0);
        assert_eq!((p.gate(), p.view().apart, p.view().metres), ("N", false, 300.0));
        // On the way there is something new: he goes on to the door all the same.
        p.on("g", 200.0, -298.0).on("in", 8990.0, 50.0);
        assert_eq!((p.target(), p.gate(), p.view().metres), ("desk", "", 10.0));
        // What is left outside comes after all in here, and the way out has no metres.
        let mut p = cave(&[json!({ "id": "chest", "x": 100 }), json!({ "id": "desk", "chart": "in", "area": "o", "x": 9000 })]);
        p.on("g", 100.0, 20.0);
        assert_eq!(p.target(), "chest");
        p.on("in", 9001.0, 50.0);
        assert_eq!((p.target(), p.gate()), ("desk", ""), "he has gone in there himself");
        assert_eq!((p.take(), p.target(), p.gate(), p.view().apart, p.view().arrived), ("desk".into(), "chest", "N", true, false));
        p.on("g", 200.0, -290.0);
        assert_eq!((p.target(), p.gate(), p.view().apart), ("chest", "", false));
    }

    /// A place that only others have found comes after all that are certain in its area, unless he goes there himself.
    #[test]
    fn what_may_be_there_comes_last() {
        let all = || town(&[with(at("maybe", 60.0, 50.0), json!({ "maybe": true })), at("a", 100.0, 50.0), at("b", 150.0, 50.0), with(at("other", 500.0, 50.0), json!({ "area": "B" }))]);
        let mut p = all();
        p.at(50.0, 50.0);
        assert_eq!(p.target(), "a");
        p.at(100.0, 50.0); p.collect();
        assert_eq!(p.target(), "b");
        p.at(150.0, 50.0); p.collect();
        assert_eq!(p.target(), "maybe", "before the next area");
        let mut p = all();
        p.at(50.0, 50.0);
        p.r.lead_to(Some(0));
        p.stay();
        assert_eq!((p.target(), p.view().arrived), ("maybe", false));
        p.at(60.0, 50.0);
        assert_eq!(p.collect(), ["maybe"]);
        assert_eq!(p.target(), "a");
    }
    /// To where one stands to take it, not to where the map has it.
    #[test]
    fn he_is_led_to_where_one_stands() {
        let mut p = town(&[with(at("a", 100.0, 50.0), json!({ "stand": [100.0, 62.0] })), with(at("b", 300.0, 50.0), json!({ "stand": [1.0] }))]);
        p.at(50.0, 62.0);
        assert_eq!((p.target(), p.view().metres.round(), p.d.places[0].lies, p.d.places[1].at.x), ("a", 50.0, (100.0, 50.0), 300.0));
    }

    /// Fault 20: he had taken the package, the game showed it, and his key came 0.3 s later.
    #[test]
    fn a_key_after_the_game_itself() {
        let all = || town(&[at("package", 146.5, 168.4), at("tower", 104.7, 146.5), at("letter", 90.2, 165.6)]);
        let took = |p: &mut Player, id: &str| { let i = p.d.places.iter().position(|q| q.id == id).unwrap(); p.r.seen_taken(p.now, &[i]); p.m.got[i] = true; p.stay(); };
        let walk = |p: &mut Player| for (x, y) in [(157.8, 181.6), (146.5, 168.4), (127.9, 156.7)] { p.at(x, y); };
        let mut p = all();
        walk(&mut p);
        assert_eq!(p.target(), "package");
        took(&mut p, "package");
        let next = p.target().to_string();
        for _ in 0..2 { assert_eq!((p.collect().len(), p.target(), p.view().notice), (0, &*next, Some("已收集「箱」".into()))); }
        // At another one the key means that; and later the target again.
        p.at(105.0, 147.0);
        assert_eq!(p.collect(), ["tower"]);
        let mut p = all();
        walk(&mut p);
        took(&mut p, "package");
        p.now += LATE_MS;
        p.at(127.9, 156.7);
        let next = p.target().to_string();
        assert_eq!(p.collect(), [next]);
        // The same for one that he took on the way to the target, but not for one that he never was at.
        for (id, other) in [("package", true), ("letter", false)] {
            let mut p = all();
            p.at(104.7, 175.0);
            p.r.order.sort_by_key(|&i| i != 1);
            p.r.turn_lock();
            assert_eq!(p.target(), "tower");
            for (x, y) in [(146.5, 168.4), (127.9, 156.7)] { p.at(x, y); }
            took(&mut p, id);
            assert_eq!(p.target(), "tower");
            assert_eq!(p.collect(), if other { vec![] } else { vec!["tower".to_string()] });
        }
    }

    /// The player's own way: past what is collected, over what is only to be passed, and to a place beside it only when he wants that.
    #[test]
    fn a_way_he_has_laid() {
        let mut p = town(&[at("a", 40.0, 200.0), at("b", 140.0, 200.0), at("c", 240.0, 200.0), at("beside", 45.0, 200.0)]);
        let stops = json!([{ "id": "a", "chart": "street", "x": 0, "y": 0 }, { "chart": "street", "x": 90, "y": 160, "how": "up" }, { "id": "b", "chart": "street", "x": 0, "y": 0, "how": "hook" }, { "id": "c", "chart": "street", "x": 0, "y": 0 }]);
        p.r.follow(Laid::read(&json!({ "id": "r", "name": "一圈", "loop": false, "stops": stops }), &p.d));
        p.at(39.0, 200.0);
        assert_eq!((p.target(), p.view().left, p.view().arrived), ("a", 3, true));
        assert_eq!(p.marks("street"), [(40.0, 200.0, false), (90.0, 160.0, true), (140.0, 200.0, false), (240.0, 200.0, false)]);
        assert_eq!(p.collect(), ["a"]);
        // To the point first; how far it is is said of the place.
        let v = p.view();
        assert_eq!((p.target(), v.pass, &*v.how, v.arrived, v.metres.round()), ("b", true, "up", false, 129.0));
        assert_eq!(v.turn.round(), 52.0);
        p.at(88.0, 162.0);
        assert_eq!((p.target(), p.view().pass, &*p.view().how), ("b", false, "hook"));
        // Back to what he took back.
        p.undo();
        assert_eq!((p.target(), p.view().pass), ("a", false));
        p.at(40.0, 200.0);
        p.collect();
        // He wants to go to another one: that comes first, and then the way goes on.
        p.r.lead_to(Some(3));
        p.stay();
        assert_eq!((p.target(), p.view().pass), ("beside", false));
        assert_eq!(p.collect(), ["beside"]);
        assert_eq!(p.target(), "b");
        p.put_off();
        assert_eq!(p.target(), "c");
        p.at(240.0, 200.0);
        p.collect();
        p.m.later[1] = false;
        p.stay();
        assert_eq!(p.target(), "b", "what he has left out, at the end");
        p.r.follow(None);
        p.stay();
        assert_eq!((p.target(), p.view().pass), ("b", false));
    }

    /// Only points: there is no place, and still a way.
    #[test]
    fn a_way_without_a_place() {
        let mut p = town(&[at("a", 40.0, 200.0)]);
        let stops: Vec<Value> = (0..3).map(|i| json!({ "chart": "street", "x": 100 + i * 50, "y": 100 })).collect();
        p.r.follow(Laid::read(&json!({ "id": "r", "name": "散步", "loop": false, "stops": stops }), &p.d));
        p.at(100.0, 100.0);
        assert_eq!((p.r.target(), p.view().target, p.view().pass, p.view().metres), (None, None, true, 100.0));
        assert_eq!(p.marks("street").len(), 2);
        assert!(p.collect().is_empty());
        p.at(150.0, 100.0).at(200.0, 100.0);
        assert!(p.r.view(p.now, &p.m).is_none());
    }

    /// A stop that only the route has: the bar says what it is, and the key there is not about the place after it, which is far off.
    #[test]
    fn a_stop_that_is_on_no_map() {
        let mut p = town(&[at("a", 40.0, 200.0)]);
        let stops = json!([{ "id": "gone", "kind": "?", "chart": "street", "x": 100, "y": 100 }, { "id": "a", "chart": "street", "x": 40, "y": 200 }]);
        p.r.follow(Laid::read(&json!({ "id": "r", "name": "", "loop": false, "stops": stops }), &p.d));
        p.at(100.0, 70.0);
        assert_eq!((p.view().target, p.view().lacks.is_some(), p.view().metres), (None, true, 30.0));
        assert!(!p.r.leave(false), "not from here");
        p.at(100.0, 98.0);
        assert!(p.r.leave(false));
        p.stay();
        assert_eq!((p.target(), p.view().lacks.is_some(), p.m.got[0]), ("a", false, false));
    }

    #[test]
    fn put_back() {
        let mut p = town(&[at("a", 40.0, 200.0), at("b", 80.0, 200.0), at("c", 120.0, 200.0)]);
        p.at(39.0, 200.0);
        assert_eq!((p.collect(), p.target()), (vec!["a".to_string()], "b"));
        p.at(79.0, 200.0);
        assert_eq!(p.collect(), ["b"]);
        p.m.got[1] = false;
        p.r.put_back(p.now, &[1]);
        p.stay();
        assert_eq!(p.view().notice, Some("「箱」还没收集，已放回".into()));
        assert_eq!(p.view().left, 2);
        // What is taken back then is the one before.
        assert!(p.undo());
        assert_eq!(p.m.got, [false; 3]);
        assert!(!p.undo());
    }

    #[test]
    fn the_arrow_turns_with_the_player() {
        let mut p = town(&[at("a", 200.0, 100.0)]);
        p.at(100.0, 100.0);
        assert_eq!((p.view().turn, p.view().metres), (90.0, 100.0));
        p.r.tick(p.now, Some((Spot { x: 200.0, y: 200.0, ..Spot::default() }, 90.0)), &p.m);
        assert_eq!(p.view().turn, 270.0);
    }

    #[test]
    fn collecting_putting_off_and_taking_back() {
        let mut p = town(&[at("a", 40.0, 200.0), at("b", 80.0, 200.0), at("c", 120.0, 200.0)]);
        p.at(39.0, 200.0);
        assert_eq!(p.collect(), ["a"]);
        assert_eq!(p.target(), "b");
        p.put_off();
        assert_eq!(p.target(), "c");
        assert!(p.undo());
        assert_eq!(p.target(), "b");
        assert!(p.undo());
        assert_eq!(p.target(), "a");
        assert!(!p.undo());
        for id in ["a", "b", "c"] { let i = p.r.target().unwrap(); assert_eq!(p.target(), id); let s = p.d.places[i].at; p.at(s.x, s.y); p.collect(); }
        assert!(p.r.target().is_none() && p.r.area.is_none());
        assert!(p.undo() && p.target() == "c", "also when all was done");
    }

    #[test]
    fn the_key_takes_what_lies_at_his_feet() {
        let mut p = town(&[at("a", 40.0, 200.0), at("b", 140.0, 200.0)]);
        p.at(40.0, 160.0);
        assert_eq!(p.target(), "a");
        p.at(136.0, 200.0);
        // He has only passed by; the route may still lead to the other.
        p.r.order = vec![0, 1];
        assert_eq!(p.collect(), ["b"]);
        assert!(p.view().notice.unwrap().contains('箱') && p.target() == "a");
        // He meant the target after all.
        assert!(p.undo());
        p.r.order = vec![0, 1];
        p.r.meant = Some((p.now + 5000, p.r.here.unwrap()));
        assert_eq!(p.collect(), ["a"]);
    }

    #[test]
    fn a_puzzle_and_its_chest() {
        let lock = |far: f64| town(&[with(at("p", 40.0, 200.0), json!({ "opens": ["c"] })), at("c", 40.0 + far, 200.0), at("z", 300.0, 200.0)]);
        let mut p = lock(4.0);
        p.at(39.0, 200.0);
        assert_eq!((p.target(), p.view().left), ("p", 2), "the chest is no stop of its own");
        assert_eq!(p.collect(), ["p", "c"], "side by side they are one stop");
        let mut p = lock(30.0);
        p.at(39.0, 200.0);
        assert_eq!(p.collect(), ["p"]);
        assert_eq!(p.target(), "c", "further off it is the next one");
        assert!(p.undo());
        assert_eq!((p.target(), p.view().left), ("p", 2), "and is shut again");
        // Standing at the open chest the key means both.
        let mut p = lock(30.0);
        p.at(69.0, 200.0);
        assert_eq!(p.collect(), ["p", "c"]);
    }

    #[test]
    fn it_does_not_waver_but_follows_a_real_detour() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0)]);
        p.at(148.0, 200.0);
        let first = p.target().to_string();
        for i in 0..10 { p.at(if i % 2 == 0 { 153.0 } else { 147.0 }, 200.0); assert_eq!(p.target(), first); }
        let other = if first == "a" { ("b", 190.0) } else { ("a", 110.0) };
        p.at(other.1, 200.0);
        assert_eq!(p.target(), other.0);
    }

    /// Far apart, as in the open lands of a large game: he walks to the target, straight or around hills, and it is the same all the way.
    /// With these two it once changed though he walked straight.
    #[test]
    fn it_stays_until_he_is_there() {
        for seed in [3, 5u64] { for bends in [0.0, 60.0f64] {
            let mut s = seed * 7919;
            let mut any = || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) as f64 / (1u64 << 31) as f64 * 3000.0 };
            let mut p = town(&(0..40).map(|i| at(&format!("p{i}"), any(), any())).collect::<Vec<_>>());
            p.at(1500.0, 1500.0);
            for _ in 0..3 {
                let (mut first, mut t) = (p.target().to_string(), 0.0f64);
                while !p.view().arrived {
                    let (h, to) = (p.r.here.unwrap(), *p.r.at(p.r.target().unwrap()));
                    let a = (to.y - h.y).atan2(to.x - h.x) + if h.flat(&to) > 30.0 { (t / 3.0).sin() * bends.to_radians() } else { 0.0 };
                    p.at(h.x + a.cos() * 15.0, h.y + a.sin() * 15.0);
                    t += 1.0;
                    // Only what lies before him comes first; and as he goes to that, nothing else does.
                    if p.target() != first && p.view().metres <= BEFORE_HIM.0 { first = p.target().to_string(); }
                    assert_eq!(p.target(), first, "seed {seed}, {bends} degrees, after {t} steps");
                }
                assert_eq!(p.collect(), [first]);
            }
        } }
    }

    #[test]
    fn one_district_after_the_other() {
        let mut p = town(&[at("a", 380.0, 200.0), at("b", 40.0, 200.0), with(at("n", 410.0, 200.0), json!({ "area": "B" }))]);
        p.at(370.0, 200.0);
        p.at(379.0, 200.0).collect();
        assert_eq!(p.target(), "b", "though the other district is nearer");
        p.at(405.0, 200.0);
        assert_eq!(p.target(), "b", "a few steps across do not count");
        p.at(700.0, 200.0);
        assert_eq!(p.target(), "n", "going far away does");
    }

    /// The page shows what he is then led along: the order there and the one in the game are the same, from district to district.
    #[test]
    fn the_page_and_the_game_say_the_same() {
        let all: Vec<Value> = (0..16).map(|i| { let p = at(&format!("p{i}"), (i * 137 % 800) as f64, (i * 211 % 400) as f64); if i * 137 % 800 >= 400 { with(p, json!({ "area": "B" })) } else { p } }).collect();
        let mut p = town(&all);
        p.at(10.0, 10.0);
        let line: Vec<String> = p.r.tour(0, Some(false), None, false, &p.m).into_iter().map(|i| p.d.places[i].id.clone()).collect();
        assert_eq!(line.len(), 16);
        let a = line.iter().take_while(|id| p.d.places[p.d.places.iter().position(|q| q.id == **id).unwrap()].area == 0).count();
        assert_eq!(p.r.order.iter().map(|&i| p.d.places[i].id.clone()).collect::<Vec<_>>(), line[..a]);
        let mut went = vec![];
        while went.len() < a { let to = p.d.places.iter().find(|q| q.id == p.target()).unwrap().at; went.extend(p.at(to.x, to.y).collect()); }
        assert_eq!((went, p.target()), (line[..a].to_vec(), line[a].as_str()));
        // Before the game is there it begins where he was last.
        let last = Spot { x: 700.0, y: 320.0, ..Spot::default() };
        assert_eq!(p.d.places[Route::new(p.d.clone()).tour(0, Some(false), Some(last), false, &p.m)[0]].id, "p11");
        assert!(p.r.tour(0, Some(true), None, false, &p.m).is_empty(), "nothing here grows again");
    }

    /// From the top down, though the low ones are nearer to him and to each other; what is no higher or lower does not matter.
    #[test]
    fn from_the_top_down() {
        let high = |id: &str, x: f64, z: f64| with(at(id, x, 200.0), json!({ "z": z }));
        let mut p = town(&[high("low", 20.0, 0.0), high("roof", 200.0, 60.0), high("step", 40.0, 30.0), high("roof2", 230.0, 58.0), high("low2", 210.0, 1.0), at("?", 25.0, 200.0)]);
        p.up(10.0, 200.0, 0.0);
        assert_eq!(p.r.tour(0, Some(false), None, true, &p.m).into_iter().map(|i| p.d.places[i].id.clone()).collect::<Vec<_>>(), ["roof", "roof2", "step", "?", "low", "low2"]);
    }

    #[test]
    fn down_into_a_sewer_and_up_again() {
        let mut p = town(&[with(below("s", 80.0, 60.0, "b2"), json!({ "photos": [{ "file": "s-2.jpg", "text": "在红框里" }, { "text": "only words" }] })), below("t", 120.0, 60.0, "b1")]);
        p.at(200.0, 40.0);
        let v = p.view();
        assert_eq!((v.gate, v.metres, v.turn), (Some(0), 160.0, 270.0));
        assert_eq!(v.tips, ["院子里"]);
        p.at(50.0, 40.0);
        assert_eq!((p.view().tips.len(), p.view().arrived), (2, false));
        // Before the way down he is shown the way down, not the thing below.
        assert_eq!(p.r.leaves(&p.view()), [("E1.jpg", "")]);
        assert_eq!(p.marks("street"), [(40.0, 40.0, true)]);
        assert!(p.marks("b1").contains(&(120.0, 60.0, false)));
        // Below, one floor too high.
        p.go("b1", 78.0, 60.0);
        p.r.order = vec![0, 1];
        let v = p.view();
        assert_eq!((v.gate, v.floors, v.arrived), (None, 1, false));
        assert!(p.marks("b1").contains(&(80.0, 60.0, false)), "he sees below him what he looks for");
        p.go("b2", 78.0, 60.0);
        assert!(p.view().arrived);
        assert_eq!(p.r.leaves(&p.view()), [("s.jpg", ""), ("s-2.jpg", "在红框里")], "and beside it the thing itself, with all that the map shows of it");
        assert!(p.r.files(2).contains(&"s-2.jpg".to_string()));
        p.collect();
        assert_eq!((p.target(), p.view().floors), ("t", -1));
        p.go("b1", 119.0, 60.0).collect();
        assert!(p.r.target().is_none());

        // Out again, by the exit that is on the way.
        let mut p = town(&[at("a", 380.0, 380.0)]);
        p.go("b1", 200.0, 200.0);
        assert_eq!((p.view().gate, p.view().tips.len()), (Some(1), 0));
    }

    #[test]
    fn anywhere_around_there() {
        let mut p = town(&[with(at("r", 200.0, 200.0), json!({ "within": 16 })), at("a", 380.0, 200.0)]);
        assert!(!p.at(175.0, 200.0).view().arrived);
        assert_eq!(p.view().metres, 25.0);
        assert!(p.at(185.0, 200.0).view().arrived && p.at(180.0, 200.0).view().arrived);
        assert_eq!(p.collect(), ["r"]);
        assert_eq!((p.view().notice, p.target()), (None, "a"), "he was there, so nothing has to be told");
        assert!(!p.at(368.0, 200.0).view().arrived, "another place is where it is");
    }

    /// A row of chests along the way, and one thing among them that runs.
    fn cells() -> Player {
        let mut all: Vec<Value> = (0..60).map(|i| at(&format!("c{i}"), 30.0 + (i % 10) as f64 * 37.0, 20.0 + (i / 10) as f64 * 61.0)).collect();
        all.push(with(at("cell", 200.0, 200.0), json!({ "kind": "cell" })));
        town(&all)
    }
    #[test]
    fn what_flees_stays_the_target() {
        for speed in [6.0, 12.0] { for way in 0..8 {
            let mut p = cells();
            p.at(200.0, 200.0);
            assert_eq!(p.target(), "cell");
            let mut changes = 0;
            for i in 1..=150 {
                let (t, h) = (i as f64 / 10.0, p.r.here.unwrap());
                // Around corners: it turns to and fro.
                let a = way as f64 * std::f64::consts::FRAC_PI_4 + (t / 3.0).sin() * 0.9;
                p.now += 100;
                p.r.tick(p.now, Some((Spot { x: h.x + a.sin() * speed / 10.0, y: h.y - a.cos() * speed / 10.0, ..h }, 0.0)), &p.m);
                changes += (p.target() != "cell") as u32;
            }
            assert_eq!(changes, 0, "{speed} m/s, {way}");
            let v = p.view();
            assert!(v.fled && v.arrived && v.gate.is_none() && p.marks("street").is_empty(), "nothing points at where it was");
            assert_eq!(p.collect(), ["cell"], "wherever he has caught it");
            assert!(p.view().notice.is_none() && !p.view().fled && p.target() != "cell");
        } }
        // Put off, or left behind, it is over.
        let mut p = cells();
        p.at(200.0, 200.0).put_off();
        assert!(p.target() != "cell" && !p.view().fled);
        let mut p = cells();
        p.at(200.0, 200.0);
        p.now += CHASE_MS;
        assert!(p.at(200.0, 20.0).view().metres < 40.0 && p.target() != "cell", "a chest in front of him again");
        let mut p = cells();
        p.at(200.0, 200.0).at(200.0, 200.0 + GIVEN_UP - 1.0);
        assert_eq!(p.target(), "cell");
        p.at(200.0, 200.0 + GIVEN_UP + 1.0);
        assert!(!p.view().fled);
        // A chest that he walks past is no such thing.
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0)]);
        p.at(100.0, 200.0).at(190.0, 200.0);
        assert_eq!(p.target(), "b");
    }

    /// The order is his: neither walking elsewhere nor what lies before him changes it, and it goes on over all areas.
    #[test]
    fn a_locked_order_stays() {
        let town = || town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0), with(at("n", 600.0, 200.0), json!({ "area": "B" })), with(at("m", 780.0, 200.0), json!({ "area": "B" }))]);
        let rest = |p: &Player| p.r.order.iter().map(|&i| p.d.places[i].id.clone()).collect::<Vec<_>>().join("");
        let mut p = town();
        p.at(90.0, 200.0);
        p.r.turn_lock();
        for (x, y) in [(199.0, 200.0), (380.0, 20.0), (599.0, 200.0), (799.0, 399.0)] {
            p.at(x, y);
            // The bar names the area, so it counts only what is left there.
            assert_eq!((rest(&p).as_str(), p.view().locked, p.view().left), ("abcnm", true, 3), "at {x}, {y}");
        }
        // What he takes on the way drops out, and taken back it is where it was.
        p.at(200.0, 200.0);
        assert_eq!((p.collect(), rest(&p)), (vec!["b".to_string()], "acnm".into()));
        assert!(p.undo());
        assert_eq!(rest(&p), "abcnm");
        // The same with the target itself and with one that is put off, in another area too, and with one marked on the page.
        p.at(100.0, 200.0);
        assert_eq!((p.collect(), rest(&p)), (vec!["a".to_string()], "bcnm".into()));
        p.put_off();
        assert_eq!(rest(&p), "cnm");
        p.at(600.0, 200.0);
        assert!(p.undo());
        assert_eq!((rest(&p), p.view().locked), ("bcnm".into(), true));
        p.m.got[0] = false;
        p.r.chosen();
        p.stay();
        assert_eq!(rest(&p), "abcnm");
        for i in [0, 1, 2] { p.m.got[i] = true; }
        p.stay();
        assert_eq!((rest(&p), p.view().left), ("nm".into(), 2), "on into the next area");
        // He locks it by mistake and lets it go: nothing else has changed.
        let mut p = town();
        p.at(90.0, 200.0).at(95.0, 200.0);
        for _ in 0..2 { p.r.turn_lock(); p.stay(); }
        assert_eq!((rest(&p).as_str(), p.view().locked), ("abc", false));
        // And let go he is led to what is near him, also if he was there from the start.
        let mut p = town();
        p.r.lock(vec![0, 1]);
        p.at(779.0, 200.0);
        p.r.turn_lock();
        p.stay();
        assert_eq!(p.target(), "m");
        let mut p = town();
        p.at(90.0, 200.0);
        p.r.turn_lock();
        p.at(779.0, 200.0);
        assert_eq!(p.target(), "a");
        p.r.turn_lock();
        p.at(778.0, 200.0);
        assert_eq!((p.target(), p.view().locked, p.view().left), ("m", false, 2));
    }

    /// The page gives the order that he sees there. Where he wants to go himself comes before it, and then it goes on.
    #[test]
    fn the_order_that_he_sees() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0)]);
        p.at(90.0, 200.0);
        p.r.lock(vec![2, 0, 2, 1]);
        p.stay();
        assert_eq!(p.r.order, [2, 0, 1]);
        p.wants("b");
        p.stay();
        assert_eq!(p.r.order, [1, 2, 0]);
        p.at(200.0, 200.0);
        assert_eq!(p.collect(), ["b"]);
        assert_eq!((p.r.order.clone(), p.view().locked), (vec![2, 0], true));
        // Also if he does not want to go there any more.
        p.undo();
        p.wants("a");
        p.stay();
        p.r.lead_to(None);
        p.stay();
        assert_eq!(p.r.order, [2, 0, 1]);
        // Used up, it goes on with what is left.
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0)]);
        p.r.lock(vec![0]);
        p.at(100.0, 200.0);
        p.collect();
        assert_eq!((p.r.order.clone(), p.r.fixed.clone()), (vec![1, 2], Some(vec![0, 1, 2])));
    }

    /// What he collects is something else: the order is made again from where he stands, and holds again.
    #[test]
    fn a_locked_order_is_made_anew() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), with(at("n", 600.0, 200.0), json!({ "area": "B" })), with(at("m", 780.0, 200.0), json!({ "area": "B" }))]);
        p.m.off[3] = true;
        p.at(90.0, 200.0);
        p.r.turn_lock();
        p.at(790.0, 200.0);
        assert_eq!(p.r.order, [0, 1, 2]);
        p.m.off[3] = false;
        p.r.anew();
        p.r.chosen();
        p.stay();
        assert_eq!(p.r.order, [3, 2, 1, 0]);
        p.at(90.0, 200.0);
        assert_eq!((p.target(), p.view().locked), ("m", true));
        // Where he wants to go himself stays the next one all the same.
        p.wants("a");
        p.r.anew();
        p.stay();
        assert_eq!((p.target(), p.r.order.len()), ("a", 4));
    }

    /// What a puzzle opens is next after it, and shut again it is gone; what has grown again does not lead him back in the middle of it.
    #[test]
    fn what_comes_into_a_locked_order() {
        let mut p = town(&[with(at("p", 40.0, 200.0), json!({ "opens": ["c"] })), at("z", 90.0, 200.0), at("c", 300.0, 200.0), at("y", 120.0, 200.0)]);
        p.at(39.0, 200.0);
        p.r.turn_lock();
        p.stay();
        assert_eq!(p.r.order, [0, 1, 3]);
        assert_eq!(p.collect(), ["p"]);
        assert_eq!(p.r.order, [2, 1, 3]);
        p.undo();
        assert_eq!(p.r.order, [0, 1, 3]);
        p.m.got[0] = true;
        p.m.got[2] = true;
        p.at(90.0, 200.0);
        p.collect();
        assert_eq!(p.target(), "y");
        p.m.got[1] = false;
        p.r.grown(&[1]);
        p.stay();
        assert_eq!(p.r.order, [3, 1]);
    }

    /// A way that somebody has laid has its maker's order; the one that he had locked goes on after it.
    #[test]
    fn a_laid_way_is_always_locked() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0)]);
        p.at(90.0, 200.0);
        p.r.lock(vec![2, 1, 0]);
        p.stay();
        p.r.follow(Laid::read(&json!({ "id": "r", "name": "", "loop": false, "stops": [{ "id": "b", "chart": "street", "x": 0, "y": 0 }] }), &p.d));
        p.stay();
        p.r.turn_lock();
        p.stay();
        assert_eq!((p.r.order.clone(), p.r.locked(), p.view().locked), (vec![1], true, false));
        p.r.follow(None);
        p.stay();
        assert_eq!((p.r.order.clone(), p.view().locked), (vec![2, 1, 0], true));
    }

    /// The whole of it leads to what is collected too; there he goes on by walking past, or with the key.
    #[test]
    fn a_laid_way_as_a_whole() {
        let stop = |id: &str| json!({ "id": id, "chart": "street", "x": 0, "y": 0 });
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0)]);
        (p.m.got[0], p.m.got[1]) = (true, true);
        p.at(90.0, 200.0);
        let mut l = Laid::read(&json!({ "id": "r", "name": "", "loop": false, "stops": [stop("a"), stop("b"), stop("c")] }), &p.d).unwrap();
        l.turn(true);
        p.r.follow(Some(l));
        p.stay();
        assert_eq!((p.r.order.clone(), p.r.shut(), p.r.leave(false)), (vec![0, 1, 2], true, false), "he is not there yet");
        p.at(100.0, 200.0);
        assert!(p.r.leave(false));
        p.stay();
        assert_eq!(p.r.order, vec![1, 2]);
        p.r.laid.as_mut().unwrap().turn(false);
        p.stay();
        assert_eq!((p.r.order.clone(), p.r.shut(), p.r.locked()), (vec![2], false, true));
    }

    /// He stands before a chest and is led to one far off: that is the first thing a player complained of.
    #[test]
    fn what_lies_before_him_comes_first() {
        let begin = || {
            let mut p = town(&[at("a", 380.0, 200.0), at("b", 60.0, 212.0), at("c", 90.0, 200.0)]);
            (p.m.off[1], p.m.off[2]) = (true, true);
            p.at(5.0, 200.0);
            p.m.off[1] = false;
            p
        };
        let mut p = begin();
        assert_eq!(p.target(), "a");
        p.at(10.0, 200.0);
        assert_eq!(p.target(), "a", "still too far off");
        p.at(35.0, 200.0);
        assert_eq!(p.target(), "b");
        // Between two that are near it does not go to and fro.
        p.m.off[2] = false;
        for x in [70.0, 76.0, 70.0, 76.0] { p.at(x, 200.0); assert_eq!(p.target(), "b"); }
        p.at(60.0, 210.0);
        assert_eq!(p.collect(), ["b"]);
        assert_eq!(p.target(), "c");
        // Not before one that he wants to go to himself, nor in an order that he has locked; and what he has put off does not come back.
        for own in [false, true] {
            let mut p = begin();
            if own { p.wants("a") } else { p.r.lock(vec![0, 1]) }
            p.at(55.0, 210.0);
            assert_eq!((p.target(), p.view().locked), ("a", !own));
        }
        let mut p = begin();
        p.at(35.0, 200.0);
        p.put_off();
        p.at(55.0, 210.0);
        assert_eq!(p.target(), "a");
    }

    /// The same after he has gone to another district, or was carried there. Only at its border nothing changes.
    #[test]
    fn what_lies_before_him_elsewhere() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 300.0, 200.0), with(at("m", 410.0, 200.0), json!({ "area": "B" })), with(at("n", 700.0, 200.0), json!({ "area": "B" }))]);
        p.at(370.0, 200.0);
        assert_eq!(p.target(), "b");
        p.at(385.0, 200.0);
        assert_eq!(p.target(), "b", "it lies across the border");
        p.at(690.0, 220.0);
        assert_eq!((p.target(), p.view().left), ("n", 2));
    }

    /// He switches on what is right in front of him.
    #[test]
    fn what_is_chosen_anew_counts_at_once() {
        let mut p = town(&[at("a", 390.0, 200.0), at("b", 40.0, 200.0)]);
        p.m.off[1] = true;
        p.at(30.0, 200.0);
        assert_eq!(p.target(), "a");
        p.m.off[1] = false;
        p.r.chosen();
        p.stay();
        assert_eq!(p.target(), "b");
    }

    #[test]
    fn floors_that_look_alike_are_one() {
        let mut p = town(&[with(below("s", 80.0, 60.0, "b2"), json!({ "or": ["b1"] }))]);
        p.go("b1", 78.0, 60.0);
        assert!(p.view().arrived && p.view().floors == 0);
        assert_eq!(p.marks("b1"), p.marks("b2"));
        assert_eq!(p.collect(), ["s"]);
    }

    #[test]
    fn the_entrance_that_is_known_to_lead_there() {
        let mut p = town(&[with(below("s", 80.0, 60.0, "b1"), json!({ "by": "E2" })), at("a", 45.0, 60.0)]);
        p.m.off[1] = true;
        p.at(40.0, 60.0);
        assert_eq!(p.view().gate, Some(1));
        // Up in the street it is far to the right entrance; the sewer is still his district.
        p.m.off[1] = false;
        p.go("b1", 45.0, 45.0);
        assert_eq!(p.target(), "s");
        p.at(45.0, 45.0);
        assert_eq!((p.target(), p.view().gate), ("s", Some(1)));
    }

    /// Two doors, two floors and a chest on each, walls that no position knows of, and another chest far outside.
    fn house() -> Player {
        let d = json!({
            "charts": [{ "id": "street" }, { "id": "1", "floor": "1F", "area": "H" }, { "id": "2", "floor": "2F", "area": "H" }], "kinds": [{ "id": "chest", "name": "箱" }],
            "areas": [{ "id": "A" }, { "id": "H", "in": "A" }],
            "lamps": [{ "id": "S", "chart": "street", "x": 0, "y": 20, "words": "从南门进", "photo": "S.jpg" }, { "id": "N", "chart": "street", "x": 0, "y": -20 }, { "id": "hall", "chart": "1", "x": 0, "y": 12 }, { "id": "pass", "chart": "1", "x": 30, "y": -15 }, { "id": "stairs", "chart": "1", "x": 18, "y": 12 }, { "id": "top", "chart": "2", "x": 18, "y": 10 }],
            "links": [{ "from": "S", "to": "hall", "how": "door" }, { "from": "N", "to": "pass", "how": "door" }, { "from": "hall", "to": "stairs" }, { "from": "pass", "to": "stairs" }, { "from": "stairs", "to": "top", "how": "up" }, { "from": "hall", "to": "low" }, { "from": "top", "to": "high" }],
            "places": [{ "id": "low", "kind": "chest", "area": "H", "chart": "1", "x": -10, "y": -10 }, { "id": "high", "kind": "chest", "area": "H", "chart": "2", "x": -5, "y": -15 }, { "id": "out", "kind": "chest", "area": "A", "chart": "street", "x": 0, "y": -300 }] });
        let d = Rc::new(Ways::new(Rc::new(Data::read(d.to_string().as_bytes()).unwrap()), Default::default()));
        Player { r: Route::new(d.clone()), m: Marked { got: vec![false; 3], later: vec![false; 3], off: vec![false; 3] }, d, now: 0 }
    }
    impl Player {
        /// Walks to there, two metres at a time; whatever he was led to on the way, each once.
        fn walks(&mut self, chart: &str, to: &[(f64, f64)]) -> Vec<String> {
            let mut all: Vec<String> = vec![];
            for &(x, y) in to {
                let from = self.r.here.filter(|h| h.chart == self.d.chart(chart).unwrap()).map_or((x, y), |h| (h.x, h.y));
                let n = ((from.0 - x).hypot(from.1 - y) / 2.0).ceil().max(1.0);
                for i in 1..=n as usize {
                    let t = i as f64 / n;
                    self.go(chart, from.0 + (x - from.0) * t, from.1 + (y - from.1) * t);
                    let to = self.led();
                    if all.last() != Some(&to) { all.push(to); }
                }
            }
            all
        }
        fn led(&self) -> String { self.r.view(self.now, &self.m).map_or(String::new(), |v| v.gate.map_or_else(|| self.target().to_string(), |g| self.d.id(g).to_string())) }
        fn wants(&mut self, id: &str) { let i = self.d.places.iter().position(|p| p.id == id); self.r.lead_to(i); }
    }

    #[test]
    fn lamp_by_lamp_to_the_chest_and_out_again() {
        for k in 0..12 {
            let a = (k as f64 * 30.0).to_radians();
            let from = (a.sin() * 90.0, -a.cos() * 90.0);
            let mut p = house();
            p.wants("high");
            p.at(from.0, from.1);
            let south = p.led() == "S";
            assert!(south || p.led() == "N", "{k}");
            let (door, inside) = if south { ((0.0, 20.0), vec![(0.0, 12.0), (18.0, 12.0)]) } else { ((0.0, -20.0), vec![(30.0, -15.0), (18.0, 12.0)]) };
            // Around the corner where the house stands in his way.
            let corner = (if from.0 < 0.0 { -40.0 } else { 40.0 }, door.1);
            let name = if south { "S" } else { "N" };
            assert_eq!(p.walks("street", &[corner, door]), [name], "{k}: always the same door");
            assert_eq!((p.view().how.as_str(), p.view().arrived), ("", false));
            assert_eq!(p.walks("1", &inside), if south { vec!["hall", "stairs"] } else { vec!["pass", "stairs"] }, "{k}");
            let up = p.walks("2", &[(18.0, 11.0), (5.0, 2.0), (-4.0, -14.0)]);
            assert_eq!(up, ["top", "high"], "{k}");
            assert!(p.view().arrived);
            assert_eq!(p.collect(), ["high"]);
            // Out again, by whichever door is nearer to the next one; in the street nothing of it is left.
            p.wants("out");
            p.stay();
            assert_eq!((p.led(), p.r.ahead().map(|n| p.d.id(n).to_string()).collect::<Vec<_>>()), ("top".into(), vec!["top".into(), "stairs".into(), "pass".into(), "N".into()]));
            assert_eq!(p.walks("2", &[(18.0, 10.0)]), ["top"]);
            assert_eq!(p.walks("1", &[(18.0, 12.0), (29.0, -14.0)])[..2], ["stairs", "pass"]);
            assert_eq!(p.walks("street", &[(0.0, -20.0), (0.0, -290.0)]), ["out"], "{k}");
        }
    }

    #[test]
    fn he_leaves_the_way() {
        let mut p = house();
        p.wants("high");
        p.at(0.0, 80.0);
        assert_eq!(p.led(), "S");
        assert_eq!(p.view().tips.len(), 0);
        p.at(0.0, 30.0);
        // Straight beside the chest, but there is a wall: it is not collected from there, and nobody says that he has arrived.
        p.at(-22.0, -15.0);
        assert!(!p.view().arrived && p.led() != "high");
        // By the other door, though that is no shorter: from there on, once he is in.
        assert_eq!(p.walks("street", &[(0.0, -22.0)]).last().unwrap(), "S");
        assert_eq!(p.walks("1", &[(28.0, -14.0), (20.0, 8.0)]), ["pass", "stairs"]);
        // Down there he turns back and goes out: the way begins at a door again.
        assert_eq!(p.walks("street", &[(0.0, 24.0), (0.0, 60.0)]), ["S"]);
        // To a lamp, and then on as before.
        let l = p.d.find("stairs").unwrap();
        p.r.lead_to_lamp(l);
        p.stay();
        assert_eq!((p.led(), p.view().target, p.view().lamp), ("S".into(), None, Some(l)));
        p.at(0.0, 21.0);
        p.walks("1", &[(0.0, 12.0), (17.0, 12.0)]);
        assert_eq!((p.r.lamp, p.led()), (None, "top".into()));
        // Two floors look the same: what the position names may be the other one, and nothing goes to and fro.
        let mut p = house();
        p.wants("low");
        p.at(0.0, 21.0);
        assert_eq!(p.walks("1", &[(0.0, 13.0), (-6.0, 0.0), (-9.0, -9.0)]), ["hall", "low"]);
        assert!(p.view().arrived);
    }

    /// Into a house that no map shows: for three seconds he goes on as he went, then he is told step by step what is still to be done, and where he
    /// is seen again it goes on.
    #[test]
    fn lost_on_a_way_and_found_again() {
        let d = Rc::new(Data::read(json!({ "charts": [{ "id": "street" }], "kinds": [{ "id": "chest", "name": "箱" }], "areas": [{ "id": "A" }], "places": [{ "id": "up", "kind": "chest", "area": "A", "chart": "street", "x": 60, "y": -70, "photo": "up.jpg" }] }).to_string().as_bytes()).unwrap());
        let (at, lamps) = (|x: i32, y: i32| json!({ "chart": "street", "x": x, "y": y }), json!({ "door": { "chart": "street", "x": 0, "y": -40, "sign": "door", "words": "从东门进", "photo": "door.jpg" } }));
        let ways = json!({ "up": { "id": "w", "spots": [at(0, 0), with(at(0, -40), json!({ "lamp": "door" })), with(at(30, -40), json!({ "how": "up" })), at(30, -70)] } });
        let d = Rc::new(Ways::new(d.clone(), d.laid(&lamps, &ways)));
        // North at five metres a second, until the door is eight metres away; then nobody sees him.
        let begin = || {
            let mut p = Player { r: Route::new(d.clone()), m: Marked { got: vec![false], later: vec![false], off: vec![false] }, d: d.clone(), now: 0 };
            for i in 0..=52 { p.now += 200; p.r.tick(p.now, Some((Spot { y: 20.0 - i as f64, ..Spot::default() }, 0.0)), &p.m); }
            assert_eq!((p.led().as_str(), p.r.says().as_deref()), ("door#w/1", Some("从东门进，然后上去")));
            p
        };
        let unseen = |p: &mut Player, ms: u64| for _ in 0..ms / 200 { p.now += 200; p.r.tick(p.now, None, &p.m); };
        let mut p = begin();
        unseen(&mut p, 600);
        let v = p.view();
        assert!((v.metres - 5.0).abs() < 0.1 && v.turn == 0.0 && v.by_hand.is_none() && !v.arrived, "{v:?}");
        unseen(&mut p, 2400);
        p.r.lost(p.now);
        assert_eq!(p.r.here.unwrap().y, -32.0, "no position is made up");
        // What he was told already he has done.
        let mut all = vec![];
        for _ in 0..5 { let v = p.view(); all.push((v.by_hand.unwrap(), v.arrived)); p.r.next_step(p.now); unseen(&mut p, 1000); p.r.lost(p.now); }
        let of = |word: &str, there: bool| (word.to_string(), there);
        assert_eq!(all, [of("右转", false), of("左转", false), of("右转", false), of("", true), of("右转", false)]);
        // He is at the second of them, and seen on the stretch after it.
        p.r.tick(p.now, Some((Spot { x: 30.0, y: -55.0, ..Spot::default() }, 0.0)), &p.m);
        assert_eq!((p.led().as_str(), p.view().by_hand, p.view().arrived), ("#w/3", None, false));
        // Without having said anything, further on.
        let mut p = begin();
        unseen(&mut p, 9000);
        p.r.lost(p.now);
        p.r.tick(p.now, Some((Spot { x: 40.0, y: -70.5, ..Spot::default() }, 0.0)), &p.m);
        assert_eq!((p.led().as_str(), p.view().metres.round()), ("up", 20.0));
        assert_eq!(p.collect(), ["up"], "the key means it as before");
    }

    /// A shorter way is no reason to turn round while it saves little.
    #[test]
    fn one_door_until_the_other_is_much_nearer() {
        let mut p = house();
        p.wants("high");
        // Between both, a few steps to and fro.
        let all: Vec<String> = (0..40).map(|i| { p.at(60.0, if i % 2 == 0 { 14.0 } else { 2.0 }); p.led() }).collect();
        assert!(all.iter().all(|l| *l == all[0]), "{all:?}");
        // And once more far on the other side.
        let mut p = house();
        p.wants("high");
        p.at(0.0, -120.0);
        assert_eq!(p.led(), "N");
        assert_eq!(p.walks("street", &[(60.0, 0.0), (0.0, 100.0)]), ["N", "S"], "once, and not back again");
    }

    #[test]
    fn other_links_while_he_walks() {
        let mut p = house();
        p.wants("low");
        p.at(0.0, 20.0);
        p.walks("1", &[(0.0, 12.0), (-3.0, 5.0)]);
        assert_eq!(p.led(), "low");
        // Somebody has put one more lamp between: what is behind him stays so, and his target too.
        let v = json!({ "l": { "m": { "chart": "1", "x": 8.0, "y": 2.0, "sign": "eye", "words": "绕过柱子" } }, "k": { "1": { "from": "hall", "to": "m" }, "2": { "from": "m", "to": "high", "how": "hook" } } });
        let d = Rc::new(Ways::new(p.d.data(), p.d.joins(&v["l"], &v["k"])));
        p.r.know(d.clone());
        p.d = d;
        p.stay();
        assert_eq!((p.led(), p.r.here.unwrap().node.map(|n| p.d.id(n as usize).to_string())), ("low".into(), Some("hall".into())));
        p.wants("high");
        p.stay();
        assert_eq!((p.led(), p.r.ahead().count()), ("m".into(), 1));
        // Each leg of a way of his own goes by links too, and the points that he has laid inside are not needed.
        let mut p = house();
        let stops = json!([{ "chart": "street", "x": 40, "y": 60 }, { "chart": "street", "x": 2, "y": 24 }, { "chart": "1", "x": 9, "y": 14 }, { "id": "high", "chart": "2", "x": 0, "y": 0 }, { "id": "out", "chart": "street", "x": 0, "y": 0 }]);
        p.r.follow(Laid::read(&json!({ "id": "r", "name": "", "loop": false, "stops": stops }), &p.d));
        p.at(80.0, 80.0);
        assert!(p.view().pass);
        p.walks("street", &[(41.0, 60.0), (3.0, 25.0)]);
        assert_eq!((p.view().pass, p.led()), (false, "S".into()));
        p.at(0.0, 20.0);
        assert_eq!(p.walks("1", &[(0.0, 12.0), (18.0, 12.0)]), ["hall", "stairs"]);
    }

    #[test]
    fn how_it_is_done_is_told_close_by_until_it_is_learned() {
        let same = json!({ "skill": "lock", "way": "上楼" });
        let mut p = town(&[with(at("a", 100.0, 200.0), same.clone()), with(at("b", 200.0, 200.0), same.clone()), with(at("c", 300.0, 200.0), same)]);
        p.at(60.0, 200.0);
        assert_eq!((p.view().tips, p.view().close), (vec!["上楼".to_string()], false));
        p.at(85.0, 200.0);
        assert_eq!((p.view().tips, p.view().close), (vec!["上楼".to_string(), "撬".to_string()], true));
        p.at(99.0, 200.0).collect();
        p.at(199.0, 200.0).collect();
        p.at(290.0, 200.0);
        assert_eq!(p.view().tips, ["上楼"], "learned");
    }

    #[test]
    fn what_lies_in_another_world_comes_after_all_of_this_one() {
        let mut d = json!({ "rough": true, "charts": [{ "id": "a", "world": "A", "area": "A" }, { "id": "b", "world": "B", "area": "B" }], "kinds": [{ "id": "k", "name": "k" }], "areas": [{ "id": "A" }, { "id": "B" }],
            "places": [{ "id": "near", "kind": "k", "area": "B", "chart": "b", "x": 1, "y": 0 }, { "id": "far", "kind": "k", "area": "A", "chart": "a", "x": 900, "y": 0 }] });
        let new = |d: &Value| { let d = Rc::new(Ways::new(Rc::new(Data::read(d.to_string().as_bytes()).unwrap()), Default::default())); let n = d.places.len(); Player { r: Route::new(d.clone()), d, m: Marked { got: vec![false; n], later: vec![false; n], off: vec![false; n] }, now: 0 } };
        let mut p = new(&d);
        p.go("a", 0.0, 0.0);
        assert_eq!((p.target(), p.view().apart, p.d.rough), ("far", false, true));
        p.go("a", 900.0, 0.0).collect();
        assert_eq!((p.target(), p.view().apart), ("near", true));
        // The same in a locked order, which is of one world until that is done.
        let mut p = new(&d);
        p.go("a", 0.0, 0.0).r.turn_lock();
        p.stay();
        p.go("b", 0.0, 0.0);
        assert_eq!((p.target(), p.r.order.len()), ("far", 1));
        p.go("a", 900.0, 0.0).collect();
        assert_eq!((p.target(), p.view().locked), ("near", true));
        // Whoever goes elsewhere is led there at once.
        d["places"][1]["area"] = "B".into();
        d["places"][1]["chart"] = "b".into();
        d["places"].as_array_mut().unwrap().push(json!({ "id": "here", "kind": "k", "area": "A", "chart": "a", "x": 5, "y": 0 }));
        let mut p = new(&d);
        p.go("a", 0.0, 0.0);
        assert_eq!(p.target(), "here");
        p.go("b", 0.0, 0.0);
        assert_eq!((p.target(), p.view().left), ("near", 2));
    }

    /// More places than anyone puts in order: the nearest come first, all are counted.
    #[test]
    fn thousands_of_places() {
        let places: Vec<Value> = (0..4000).map(|i| at(&format!("p{i}"), 2.0 + (i % 80) as f64 * 4.9, 2.0 + (i / 80) as f64 * 7.9)).collect();
        let mut p = town(&places);
        let t = std::time::Instant::now();
        p.at(200.0, 200.0);
        assert_eq!((p.view().left, p.r.order.len()), (4000, MOST));
        assert!(p.view().metres < 15.0);
        assert!(!p.collect().is_empty());
        assert!(p.view().left < 4000 && t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    /// Nothing says where the areas end: 原神 has 13500 places in 90 of them. Prints what one position costs: `cargo test -p collect steps_among -- --nocapture`.
    #[test]
    fn steps_among_all_of_a_game() {
        let mut seed = 7u64;
        let mut next = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
        let places: Vec<Value> = (0..13500).map(|i| { let a = next(90); json!({ "id": format!("p{i}"), "kind": "chest", "area": format!("a{a}"), "chart": if i % 40 == 0 { "other" } else { "street" }, "x": (a % 10 * 900 + next(900)) as f64, "y": (a / 10 * 900 + next(900)) as f64 }) }).collect();
        let areas: Vec<Value> = (0..90).map(|a| json!({ "id": format!("a{a}"), "name": "" })).collect();
        let d = Rc::new(Data::read(json!({ "charts": [{ "id": "street", "world": "1" }, { "id": "other", "world": "2" }], "kinds": [{ "id": "chest", "name": "箱" }], "areas": areas, "places": places }).to_string().as_bytes()).unwrap());
        let d = Rc::new(Ways::new(d, Default::default()));
        let n = d.places.len();
        let mut p = Player { r: Route::new(d.clone()), m: Marked { got: vec![false; n], later: vec![false; n], off: vec![false; n] }, d, now: 0 };
        p.at(100.0, 100.0);
        let t = std::time::Instant::now();
        let areas: Vec<Option<usize>> = (0..300).map(|i| { p.now -= 1900; p.at(100.0 + i as f64 * 9.0, 100.0 + i as f64 * 7.0); if i % 40 == 9 { p.collect(); } p.r.area }).collect();
        println!("{:.2} ms for a position", t.elapsed().as_secs_f64() * 1000.0 / 300.0);
        // One district after the other, and never back.
        let mut by = areas.clone();
        by.dedup();
        assert_eq!(by, [0, 1, 11, 12, 22, 23].map(Some));
    }

    #[test]
    fn height_is_told_from_the_last_place() {
        let mut p = town(&[with(at("a", 100.0, 200.0), json!({ "z": 10 })), with(at("b", 120.0, 200.0), json!({ "z": 22.4 })), with(at("c", 150.0, 200.0), json!({ "z": 23 }))]);
        p.at(99.0, 200.0);
        assert_eq!(p.view().climb, None);
        p.collect();
        assert_eq!(p.view().climb, Some(12));
        p.at(120.0, 200.0).collect();
        assert_eq!(p.view().climb, None, "level with it");
    }

    #[test]
    fn who_knows_how_high_he_is_hears_what_is_above_him() {
        let mut p = town(&[with(at("low", 100.0, 200.0), json!({ "z": 10 })), with(at("high", 103.0, 200.0), json!({ "z": 30 }))]);
        p.up(101.0, 200.0, 11.0);
        assert_eq!((p.view().above, p.view().arrived), (None, true), "level with it");
        p.collect();
        p.up(102.0, 200.0, 11.0);
        assert_eq!((p.view().above, p.view().climb, p.view().arrived), (Some(19), None, false), "it is over his head");
        p.up(102.0, 200.0, 28.0);
        assert!(p.view().arrived);
        let mut p = town(&[with(at("low", 100.0, 200.0), json!({ "z": 10 })), with(at("high", 101.0, 200.0), json!({ "z": 30 }))]);
        p.up(100.0, 200.0, 30.0);
        assert_eq!(p.collect(), ["high"], "the key means the one he stands at");
    }
}
