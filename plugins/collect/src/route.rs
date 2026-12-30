//! Leads from place to place: finishes one district before the next, in a short order that is made anew as the player moves,
//! and does not jump to and fro between two places. Nothing here draws or stores.
use crate::data::{Data, LEVEL, Spot};
use crate::plan;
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
const PHOTO_MS: u64 = 8000;
const NOTICE_MS: u64 = 3000;
/// So long after another place was collected by mistake and taken back the key means the target.
const MEANT_MS: u64 = 10_000;
/// So long after the game itself has shown a place as collected the key may still be about that one; and so long before that he may have stood there.
const LATE_MS: u64 = 8000;
const BEEN_MS: u64 = 20_000;
/// Who has done so many of a kind knows how.
const LEARNED: usize = 2;
/// How often a new order, and one that only follows the player, is disturbed to find a better one.
const KICKS: [usize; 2] = [150, 15];
/// So many of the nearest are put in order; of thousands the last would never matter.
const MOST: usize = 120;

/// What the player has collected, put off and switched off, for each place.
#[derive(Default)]
pub struct Marked { pub got: Vec<bool>, pub later: Vec<bool>, pub off: Vec<bool> }
impl Marked {
    pub fn left(&self, i: usize) -> bool { !self.got[i] && !self.off[i] }
    fn open(&self, i: usize) -> bool { self.left(i) && !self.later[i] }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Photo { Brief, Near, Key }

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
    pub target: usize,
    pub arrived: bool,
    /// An entrance to pass first.
    pub gate: Option<usize>,
    /// Floors further down, within the same place.
    pub floors: i32,
    /// In another world: neither way nor distance says anything.
    pub apart: bool,
    pub metres: f64,
    /// It has fled, and nobody knows where it is.
    pub fled: bool,
    /// The player holds on to it.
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
    pub photo: Option<String>,
    pub notice: Option<String>,
}

pub struct Route {
    d: Rc<Data>,
    pub area: Option<usize>,
    pub order: Vec<usize>,
    /// Those further off, which are not in the order yet.
    later: usize,
    history: Vec<Step>,
    pub here: Option<Spot>,
    here_ms: u64,
    turn: f64,
    fresh: bool,
    pub arrived: bool,
    /// The target flees, and he is after it: since when, and from where.
    chase: Option<(u64, Spot)>,
    /// It stays the target also when he walks away from it.
    pub locked: bool,
    /// The player has locked it himself: nothing else takes its place, not even what lies before him.
    own: bool,
    /// Every target is locked from the start.
    always: bool,
    /// He is on the way to the target; before that a better one may still take its place.
    begun: bool,
    /// The way leads through an entrance; then `near` and `photo` are about that.
    through: bool,
    near: Option<u64>,
    photo_until: u64,
    /// What the player wants of the photo.
    photo: Option<bool>,
    notice: Option<(u64, String)>,
    meant: Option<(u64, Spot)>,
    /// Where he has stood lately, and when.
    been: Vec<(u64, usize)>,
    /// The place that he was about when it was marked without him, and until when the key means it.
    ahead: Option<(u64, usize)>,
    from: Option<usize>,
    closest: f64,
    planned: Option<(u64, Spot)>,
}

impl Route {
    pub fn new(d: Rc<Data>) -> Route {
        Route { d, area: None, order: vec![], later: 0, history: vec![], here: None, here_ms: 0, turn: 0.0, fresh: false, arrived: false, chase: None, locked: false, own: false, always: false, begun: false, through: false, near: None, photo_until: 0, photo: None, notice: None, meant: None, been: vec![], ahead: None, from: None, closest: f64::INFINITY, planned: None }
    }
    fn at(&self, i: usize) -> &Spot { &self.d.places[i].at }
    /// So near to a place he has arrived; if it may lie anywhere around that spot, as soon as he can be beside it.
    fn reach(&self, i: usize) -> f64 { ARRIVE.max(self.d.places[i].within) }
    pub fn target(&self) -> Option<usize> { self.order.first().copied() }
    pub fn near(&self) -> bool { self.near.is_some() }
    fn gate(&self) -> Option<usize> { self.d.gate_to(self.here.as_ref()?, self.target()?) }

    fn begin_leg(&mut self) {
        (self.arrived, self.through, self.near, self.photo, self.meant, self.closest, self.planned) = (false, false, None, None, None, f64::INFINITY, None);
        (self.chase, self.locked, self.own, self.begun) = (None, false, false, false);
    }
    /// Nothing but the player changes the target.
    fn held(&self) -> bool { self.locked || self.chase.is_some() }
    pub fn turn_lock(&mut self) { self.locked = !self.locked && self.target().is_some(); self.own = self.locked; }
    /// Whether every target is locked from the start, also the present one.
    pub fn always_lock(&mut self, on: bool) { (self.always, self.locked) = (on, self.own || on && self.target().is_some()); }
    /// The player has chosen anew what he collects: something else may be better now. Only what he has locked himself stays.
    pub fn chosen(&mut self) { (self.begun, self.locked, self.planned) = (false, self.own, None); }

    /// Takes in where the player is, if that is known, and what is open; plans anew if that changes the best order.
    pub fn tick(&mut self, now: u64, pose: Option<(Spot, f64)>, m: &Marked) {
        let d = self.d.clone();
        self.fresh = pose.is_some();
        if let Some((spot, turn)) = pose {
            // Up in the street it can be a long way round to another entrance. That is not walking off.
            if self.came_up(&spot, now) { self.closest = f64::INFINITY; }
            (self.here, self.here_ms, self.turn) = (Some(spot), now, turn);
        }
        let Some(here) = self.here else { return };
        self.meant = self.meant.filter(|(until, at)| now < *until && d.away(&here, at) <= ARRIVE);
        self.notice = self.notice.take().filter(|n| now < n.0);

        // What a puzzle unlocks is no stop of its own until the puzzle is done.
        let open: Vec<bool> = (0..d.places.len()).map(|i| m.open(i) && !d.places[i].opened_by.is_some_and(|p| m.left(p))).collect();
        let stands: Vec<usize> = (0..open.len()).filter(|&i| self.fresh && open[i] && here.flat(self.at(i)) <= self.reach(i) && d.away(&here, self.at(i)) <= self.reach(i)).collect();
        self.been.retain(|b| now < b.0 + BEEN_MS && !stands.contains(&b.1));
        self.been.extend(stands.into_iter().map(|i| (now, i)));
        let before = self.target();
        self.order.retain(|&i| open[i]);
        if self.target() != before { self.begin_leg(); }

        let was = self.area;
        self.arrive(&here, now);
        if let Some(i) = self.before_him(&here, &open) {
            self.area = Some(d.places[i].area);
            self.order.retain(|&o| o != i && Some(d.places[o].area) == self.area);
            self.order.insert(0, i);
            self.begin_leg();
            (self.begun, self.locked) = (true, self.always);
        }
        let area = self.choose_area(&here, &open);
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
            self.plan(&here, &near, KICKS[!new as usize]);
            self.planned = Some((now, here));
            self.arrive(&here, now);
        }
        if let Some(t) = self.target() {
            self.closest = self.closest.min(d.walk_to(&here, t));
            if !self.begun { (self.begun, self.locked) = (true, self.locked || self.always); }
        }
    }

    /// The nearest place, if it lies before him and the target far off; of another district only once he has walked off to there.
    /// Not where he has just taken back what he marked.
    fn before_him(&self, here: &Spot, open: &[bool]) -> Option<usize> {
        let (d, t) = (&self.d, self.target()?);
        if self.arrived || self.own || self.chase.is_some() || self.meant.is_some() { return None; }
        let way = d.walk_to(here, t);
        // At an entrance he is nearly there, however deep it goes down behind it.
        let goal = d.gate_to(here, t).map_or(way, |g| d.away(here, &d.entrances[g].at));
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
        self.d.group(&before) == below && self.d.group(spot) != below && before.flat(spot) <= on_foot
    }

    fn choose_area(&self, here: &Spot, open: &[bool]) -> Option<usize> {
        let d = &self.d;
        let has = |a: &usize| (0..open.len()).any(|i| open[i] && d.places[i].area == *a);
        let nearest = || (0..open.len()).filter(|&i| open[i]).map(|i| (d.walk_to(here, i), d.places[i].area)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1);
        // The way to every place there is: only when it matters where he is.
        let around = || d.area_at(here).filter(has).or_else(|| if d.has_shapes() { None } else { nearest() });
        if let Some(now) = self.area.filter(has) {
            let Some(t) = self.target().filter(|_| !self.held()) else { return Some(now) };
            let apart = d.apart(here, self.at(t));
            if !apart && d.walk_to(here, t) <= self.closest + WALKED_OFF { return Some(now); }
            let new = around();
            if apart && new.or_else(nearest).is_some_and(|a| a != now) || new.is_some_and(|a| a != now) && d.walk_to(here, t) > self.closest + WALKED_OFF { return new.or_else(nearest); }
            return Some(now);
        }
        around().or_else(nearest)
    }

    fn short(&self, from: &Spot, stops: &[usize], kicks: usize) -> Vec<usize> {
        let n = stops.len() + 1;
        let mut cost = vec![0.0; n * n];
        for a in 0..n {
            for b in a + 1..n {
                let c = self.d.walk_to(if a == 0 { from } else { self.at(stops[a - 1]) }, stops[b - 1]);
                (cost[a * n + b], cost[b * n + a]) = (c, c);
            }
        }
        plan::order(&cost, n, kicks).into_iter().map(|i| stops[i - 1]).collect()
    }
    pub fn long(&self, from: &Spot, order: &[usize]) -> f64 {
        let mut at = *from;
        order.iter().map(|&i| { let c = self.d.walk_to(&at, i); at = *self.at(i); c }).sum()
    }

    /// The target stays while he is on the way to it. The orders of so many places are only nearly the best: where these lie far apart, what
    /// one seems to save over the other comes and goes with every step.
    fn may_change(&self, here: &Spot, t: usize) -> bool {
        !self.arrived && !self.held() && (!self.begun || self.d.walk_to(here, t) > self.closest + TURNED.0.max(self.closest * TURNED.1))
    }
    fn plan(&mut self, here: &Spot, pool: &[usize], kicks: usize) {
        let new = self.short(here, pool, kicks);
        let Some(t) = self.target() else { self.order = new; return };
        if new.first() == Some(&t) { self.order = new; return; }
        // The best order that still begins with the present target.
        let others: Vec<usize> = pool.iter().copied().filter(|&i| i != t).collect();
        let mut keep = vec![t];
        keep.extend(self.short(self.at(t), &others, kicks));
        if self.may_change(here, t) && self.long(here, &keep) - self.long(here, &new) > SAVES { self.order = new; self.begin_leg(); } else { self.order = keep; }
    }

    fn arrive(&mut self, here: &Spot, now: u64) {
        let Some(t) = self.target() else { return };
        self.chase = self.chase.filter(|(since, from)| now < since + CHASE_MS && !self.d.apart(here, from) && here.flat(from) <= GIVEN_UP);
        if self.chase.is_some() { return }
        let gate = self.d.gate_to(here, t);
        if self.through != gate.is_some() { (self.through, self.near, self.photo) = (gate.is_some(), None, None); }
        // An entrance is near only from outside: from inside it looks different.
        let away = self.d.away(here, gate.map_or(self.at(t), |g| &self.d.entrances[g].at));
        let more = if gate.is_none() { self.reach(t) - ARRIVE } else { 0.0 };
        self.arrived = gate.is_none() && away <= more + if self.arrived { LEAVE } else { ARRIVE };
        let near = away <= more + if self.near.is_some() { NO_LONGER_NEAR } else { NEAR };
        if near && self.near.is_none() { self.photo_until = now + PHOTO_MS; }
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

    /// The places that are collected now: the one that is meant, and what it unlocks if that is part of the same stop.
    pub fn collect(&mut self, now: u64, m: &Marked) -> Vec<usize> {
        let Some(place) = self.meant(now, m) else { return vec![] };
        let d = self.d.clone();
        if m.got[place] { self.notice = Some((now + NOTICE_MS, format!("已标记「{}」", d.places[place].name))); return vec![]; }
        let here = self.here.filter(|_| self.fresh);
        let beside = |i: usize| [Some(*self.at(place)), here].iter().flatten().any(|s| d.away(s, self.at(i)) <= ARRIVE);
        let mut places = vec![place];
        places.extend(d.places[place].opens.iter().copied().filter(|&i| beside(i)));
        places.retain(|&i| !m.got[i]);
        let later = places.iter().copied().filter(|&i| m.later[i]).collect();
        let target = self.target();
        // Told if he may not have meant it: another place, or a target that is still far off.
        if target != Some(place) || self.chase.is_none() && !self.here.is_some_and(|h| d.away(&h, self.at(place)) <= self.reach(place) - ARRIVE + LEAVE) { self.notice = Some((now + NOTICE_MS, format!("已标记「{}」", d.places[place].name))); }
        if target == Some(place) { self.begin_leg(); } else { self.planned = None; }
        self.order.retain(|&i| i != place);
        self.history.push(Step { place, target, here: self.here, undone: Undone::Collected { places: places.clone(), later } });
        self.from = Some(place);
        places
    }

    pub fn put_off(&mut self) -> Option<usize> {
        let place = self.target()?;
        self.order.remove(0);
        self.begin_leg();
        self.history.push(Step { place, target: Some(place), here: self.here, undone: Undone::PutOff(place) });
        Some(place)
    }

    /// Takes back the last of both. If the route led to that place, it does so again.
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
        } else {
            let leads = self.target();
            // What it had unlocked is shut again, and the route leads where it did before.
            self.order.retain(|&i| d.places[i].opened_by != Some(place));
            if !self.held() && let Some(at) = self.order.iter().position(|&i| Some(i) == target) { self.order[..=at].rotate_right(1); }
            if self.target() != leads { self.begin_leg(); }
            if self.area == Some(d.places[place].area) { self.order.push(place); }
            self.meant = then.filter(|t| self.here.is_some_and(|h| d.away(&h, t) <= ARRIVE)).map(|t| (now + MEANT_MS, t)).or(meant);
        }
        // Counts as planned just now, or the target might change at once.
        self.planned = self.here.map(|h| (0, h));
        Some(undone)
    }

    fn photo_open(&self, now: u64, mode: Photo) -> bool {
        self.photo.unwrap_or(match mode { Photo::Brief => self.near.is_some() && now < self.photo_until, Photo::Near => self.near.is_some(), Photo::Key => false })
    }
    /// Of an entrance ahead, or of the target.
    fn photo_of(&self, target: usize, gate: Option<usize>) -> &str { gate.map_or(&self.d.places[target].photo, |g| &self.d.entrances[g].photo) }
    pub fn turn_photo(&mut self, now: u64, mode: Photo) {
        let Some(t) = self.target() else { return };
        if !self.photo_of(t, self.gate()).is_empty() { self.photo = Some(!self.photo_open(now, mode)); return }
        self.photo = Some(true);
        self.notice = Some((now + NOTICE_MS, "这里没有照片".into()));
    }
    /// The picture has only just come: its time begins now.
    pub fn photo_came(&mut self, now: u64) { if now < self.photo_until { self.photo_until = now + PHOTO_MS; } }
    /// Pictures that may be needed soon: of the entrance ahead and of the next places.
    pub fn files(&self, count: usize) -> Vec<String> {
        let gate = self.gate().map(|g| &self.d.entrances[g].photo);
        gate.into_iter().chain(self.order.iter().take(count).flat_map(|&i| [&self.d.places[i].photo, &self.d.places[i].told])).filter(|p| !p.is_empty()).cloned().collect()
    }

    /// The next moment at which something changes by itself.
    pub fn next_change(&self, now: u64) -> Option<u64> {
        [self.near.map(|_| self.photo_until), self.notice.as_ref().map(|n| n.0)].into_iter().flatten().filter(|t| *t > now).min()
    }

    pub fn view(&self, now: u64, mode: Photo, m: &Marked) -> Option<View> {
        let d = &self.d;
        let (here, target) = (self.here?, self.target()?);
        let p = &d.places[target];
        let fled = self.chase.is_some();
        let gate = d.gate_to(&here, target).filter(|_| !fled);
        let photo = self.photo_of(target, gate);
        let goal = gate.map_or(&p.at, |g| &d.entrances[g].at);
        let (mut tips, mut told) = (vec![], None);
        // Who asks for the photo also asks how it is done.
        let asked = self.photo == Some(true);
        match gate {
            None => {
                tips.push(&p.way);
                if self.near.is_some() || asked {
                    tips.push(&p.tip);
                    told = Some(p.told.clone()).filter(|t| !t.is_empty());
                    let done = (0..d.places.len()).filter(|&i| m.got[i] && d.places[i].skill == p.skill).count();
                    if asked || done < LEARNED { tips.extend(d.skills.get(&p.skill)); }
                }
            }
            Some(g) => {
                let e = &d.entrances[g];
                // From inside he sees the exit.
                if d.group(&here) == d.group(&e.at) { tips.push(&e.way); if self.near.is_some() { tips.push(&e.tip); } }
            }
        }
        Some(View {
            target, arrived: self.arrived, fled, locked: self.locked, gate, floors: if fled { 0 } else { d.floors(&here, &p.at).unwrap_or(0) }, metres: here.flat(goal),
            turn: ((goal.x - here.x).atan2(here.y - goal.y).to_degrees() - self.turn).rem_euclid(360.0),
            above: p.at.z.zip(here.z).map(|(a, b)| (a - b).round() as i32).filter(|c| gate.is_none() && c.abs() as f64 >= LEVEL),
            climb: self.from.filter(|_| here.z.is_none()).and_then(|f| Some((p.at.z? - self.at(f).z?).round() as i32)).filter(|c| c.abs() as f64 >= LEVEL),
            left: self.order.len() + self.later, apart: !fled && d.apart(&here, &p.at),
            told, tips: tips.into_iter().filter(|t| !t.is_empty()).cloned().collect(),
            photo: (self.photo_open(now, mode) && !photo.is_empty() && (!fled || asked)).then(|| photo.to_string()),
            notice: self.notice.as_ref().filter(|n| now < n.0).map(|n| n.1.clone()),
        })
    }

    /// The next stops and the entrances on the way, for each chart, in the order in which he comes by.
    pub fn marks(&self, most: usize) -> Vec<Vec<Mark>> {
        let d = &self.d;
        let mut all: Vec<Vec<Mark>> = d.charts.iter().map(|_| vec![]).collect();
        // Behind what has fled no way leads on to the next.
        let Some(here) = self.here.filter(|_| self.chase.is_none()) else { return all };
        let mut put = |on: &Spot, at: &Spot, what: What| for c in on.charts() {
            let m = Mark { x: at.x, y: at.y, what };
            if all[c].last() != Some(&m) { all[c].push(m); }
        };
        let mut at = here;
        for (n, &i) in self.order.iter().take(most).enumerate() {
            let p = self.at(i);
            // Out of one and into another: no way passes more than two.
            for _ in 0..2 {
                let Some(g) = d.gate_to(&at, i) else { break };
                let out = d.behind(g, &at, p);
                let e = &d.entrances[g].at;
                put(&at, e, What::Way);
                put(&out, e, What::Way);
                at = out;
            }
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
        let d = Rc::new(d);
        Player { r: Route::new(d.clone()), m: Marked { got: vec![false; n], later: vec![false; n], off: vec![false; n] }, d, now: 0 }
    }
    fn at(id: &str, x: f64, y: f64) -> Value { json!({ "id": id, "x": x, "y": y }) }
    fn with(mut p: Value, more: Value) -> Value { for (k, v) in more.as_object().unwrap() { p[k] = v.clone(); } p }
    fn below(id: &str, x: f64, y: f64, floor: &str) -> Value { with(at(id, x, y), json!({ "chart": floor, "area": "S" })) }

    struct Player { r: Route, m: Marked, d: Rc<Data>, now: u64 }
    impl Player {
        fn go(&mut self, chart: &str, x: f64, y: f64) -> &mut Self {
            self.now += 2000;
            let here = Spot { x, y, z: None, chart: self.d.chart(chart).unwrap(), or: Default::default() };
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
        fn view(&self) -> View { self.r.view(self.now, Photo::Near, &self.m).unwrap() }
        fn marks(&self, chart: &str) -> Vec<(f64, f64, bool)> { self.r.marks(9)[self.d.chart(chart).unwrap()].iter().map(|m| (m.x, m.y, m.what == What::Way)).collect() }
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
        for _ in 0..2 { assert_eq!((p.collect().len(), p.target(), p.view().notice), (0, &*next, Some("已标记「箱」".into()))); }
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

    #[test]
    fn down_into_a_sewer_and_up_again() {
        let mut p = town(&[below("s", 80.0, 60.0, "b2"), below("t", 120.0, 60.0, "b1")]);
        p.at(200.0, 40.0);
        let v = p.view();
        assert_eq!((v.gate, v.metres, v.turn, v.photo), (Some(0), 160.0, 270.0, None));
        assert_eq!(v.tips, ["院子里"]);
        p.at(50.0, 40.0);
        assert_eq!((p.view().photo.as_deref(), p.view().tips.len(), p.view().arrived), (Some("E1.jpg"), 2, false));
        assert_eq!(p.marks("street"), [(40.0, 40.0, true)]);
        assert!(p.marks("b1").contains(&(120.0, 60.0, false)));
        // Below, one floor too high.
        p.go("b1", 78.0, 60.0);
        p.r.order = vec![0, 1];
        let v = p.view();
        assert_eq!((v.gate, v.floors, v.arrived, v.photo), (None, 1, false, None), "the photo is of the floor below");
        assert!(p.marks("b1").contains(&(80.0, 60.0, false)), "he sees below him what he looks for");
        p.go("b2", 78.0, 60.0);
        assert!(p.view().arrived);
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
            assert!(v.fled && v.arrived && v.gate.is_none() && v.photo.is_none() && p.marks("street").is_empty(), "nothing points at where it was");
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

    #[test]
    fn a_locked_target_stays() {
        let town = || town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), with(at("n", 600.0, 200.0), json!({ "area": "B" }))]);
        let mut p = town();
        p.at(90.0, 200.0);
        p.r.turn_lock();
        for (x, y) in [(199.0, 200.0), (380.0, 20.0), (599.0, 200.0), (799.0, 399.0)] {
            p.at(x, y);
            assert_eq!((p.target(), p.view().locked, p.view().left), ("a", true, 2), "at {x}, {y}");
        }
        // What he takes on the way changes nothing.
        p.at(200.0, 200.0);
        assert_eq!(p.collect(), ["b"]);
        assert!(p.target() == "a" && p.view().locked);
        assert!(p.undo() && p.target() == "a" && p.view().locked);
        p.at(100.0, 200.0);
        assert_eq!(p.collect(), ["a"]);
        assert!(p.target() == "b" && !p.view().locked);
        p.r.turn_lock();
        p.put_off();
        assert!(p.target() == "n" && !p.view().locked);
        // And let go again he is led on.
        let mut p = town();
        p.at(90.0, 200.0);
        p.r.turn_lock();
        p.at(599.0, 200.0);
        p.r.turn_lock();
        p.at(598.0, 200.0);
        assert_eq!((p.target(), p.view().locked), ("n", false));
    }

    #[test]
    fn every_target_locked() {
        let mut p = town(&[at("a", 100.0, 200.0), at("b", 200.0, 200.0), at("c", 380.0, 200.0)]);
        p.at(90.0, 200.0);
        assert!(!p.view().locked);
        p.r.always_lock(true);
        assert!(p.view().locked, "the present one too");
        p.at(380.0, 20.0);
        assert_eq!(p.target(), "a");
        p.at(100.0, 200.0);
        assert_eq!(p.collect(), ["a"]);
        assert!(p.target() == "b" && p.view().locked);
        p.put_off();
        assert!(p.target() == "c" && p.view().locked);
        assert!(p.undo() && p.target() == "b" && p.view().locked);
        // This one is let go, the next is held again.
        p.r.turn_lock();
        p.at(372.0, 200.0);
        assert!(p.target() == "c" && p.view().locked);
        p.r.always_lock(false);
        assert!(!p.view().locked);
    }

    /// He stands before a chest and is led to one far off: that is the first thing a player complained of.
    #[test]
    fn what_lies_before_him_comes_first() {
        for always in [false, true] {
            let begin = || {
                let mut p = town(&[at("a", 380.0, 200.0), at("b", 60.0, 212.0), at("c", 90.0, 200.0)]);
                p.r.always_lock(always);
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
            assert_eq!((p.target(), p.view().locked), ("b", always));
            // Between two that are near it does not go to and fro.
            p.m.off[2] = false;
            for x in [70.0, 76.0, 70.0, 76.0] { p.at(x, 200.0); assert_eq!(p.target(), "b"); }
            p.at(60.0, 210.0);
            assert_eq!(p.collect(), ["b"]);
            assert_eq!(p.target(), "c");
            // What he has locked himself stays, and what he has put off does not come back.
            let mut p = begin();
            if p.view().locked { p.r.turn_lock(); }
            p.r.turn_lock();
            p.at(55.0, 210.0);
            assert_eq!((p.target(), p.view().locked), ("a", true));
            let mut p = begin();
            p.at(35.0, 200.0);
            p.put_off();
            p.at(55.0, 210.0);
            assert_eq!(p.target(), "a");
        }
    }

    /// The same after he has gone to another district, or was carried there. Only at its border nothing changes.
    #[test]
    fn what_lies_before_him_elsewhere() {
        for always in [false, true] {
            let mut p = town(&[at("a", 100.0, 200.0), at("b", 300.0, 200.0), with(at("m", 410.0, 200.0), json!({ "area": "B" })), with(at("n", 700.0, 200.0), json!({ "area": "B" }))]);
            p.r.always_lock(always);
            p.at(370.0, 200.0);
            assert_eq!(p.target(), "b");
            p.at(385.0, 200.0);
            assert_eq!(p.target(), "b", "it lies across the border");
            p.at(690.0, 220.0);
            assert_eq!((p.target(), p.view().locked, p.view().left), ("n", always, 2));
        }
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
        // Also where every target is locked, but not if he has locked this one.
        for (always, then) in [(true, "b"), (false, "a")] {
            let mut p = town(&[at("a", 390.0, 200.0), at("b", 40.0, 200.0)]);
            p.m.off[1] = true;
            p.r.always_lock(always);
            p.at(30.0, 200.0);
            if !always { p.r.turn_lock(); }
            p.m.off[1] = false;
            p.r.chosen();
            p.stay();
            assert_eq!((p.target(), p.view().locked), (then, true));
        }
    }

    #[test]
    fn a_place_without_a_photo() {
        let mut p = town(&[with(at("a", 100.0, 200.0), json!({ "photo": "" }))]);
        p.at(60.0, 200.0);
        for _ in 0..2 { p.r.turn_photo(p.now, Photo::Brief); assert_eq!((p.view().photo, p.view().notice.as_deref()), (None, Some("这里没有照片"))); }
        p.now += NOTICE_MS;
        assert_eq!(p.view().notice, None);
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

    #[test]
    fn the_photo_and_how_it_is_done() {
        let same = json!({ "skill": "lock", "way": "上楼" });
        let mut p = town(&[with(at("a", 100.0, 200.0), same.clone()), with(at("b", 200.0, 200.0), same.clone()), with(at("c", 300.0, 200.0), same)]);
        p.at(60.0, 200.0);
        assert_eq!((p.view().tips, p.view().photo), (vec!["上楼".to_string()], None));
        p.at(85.0, 200.0);
        let photo = |p: &Player, more: u64, mode| p.r.view(p.now + more, mode, &p.m).unwrap().photo.is_some();
        assert!(photo(&p, 7000, Photo::Brief) && !photo(&p, 9000, Photo::Brief) && photo(&p, 9000, Photo::Near) && !photo(&p, 0, Photo::Key));
        assert_eq!(p.view().tips, ["上楼", "撬"]);
        p.r.turn_photo(p.now, Photo::Near);
        assert!(!photo(&p, 0, Photo::Near));
        p.at(75.0, 200.0);
        assert!(!photo(&p, 0, Photo::Near), "a step back changes nothing");
        p.at(99.0, 200.0).collect();
        p.at(199.0, 200.0).collect();
        p.at(290.0, 200.0);
        assert_eq!(p.view().tips, ["上楼"], "learned");
        p.r.turn_photo(p.now, Photo::Key);
        assert_eq!(p.view().tips, ["上楼", "撬"], "who asks is told again");
    }

    #[test]
    fn what_lies_in_another_world_comes_after_all_of_this_one() {
        let mut d = json!({ "rough": true, "charts": [{ "id": "a", "world": "A", "area": "A" }, { "id": "b", "world": "B", "area": "B" }], "kinds": [{ "id": "k", "name": "k" }], "areas": [{ "id": "A" }, { "id": "B" }],
            "places": [{ "id": "near", "kind": "k", "area": "B", "chart": "b", "x": 1, "y": 0 }, { "id": "far", "kind": "k", "area": "A", "chart": "a", "x": 900, "y": 0 }] });
        let new = |d: &Value| { let d = Rc::new(Data::read(d.to_string().as_bytes()).unwrap()); let n = d.places.len(); Player { r: Route::new(d.clone()), d, m: Marked { got: vec![false; n], later: vec![false; n], off: vec![false; n] }, now: 0 } };
        let mut p = new(&d);
        p.go("a", 0.0, 0.0);
        assert_eq!((p.target(), p.view().apart, p.d.rough), ("far", false, true));
        p.go("a", 900.0, 0.0).collect();
        assert_eq!((p.target(), p.view().apart), ("near", true));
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
