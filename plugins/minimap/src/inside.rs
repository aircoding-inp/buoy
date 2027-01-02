//! Floors and halls that have a picture of their own, in the same x and y as the ground above them. There can be a hundred, each as large as
//! the ground. So as long as it is known where he is, only those that lie there are compared, and the one that is most like the minimap
//! is where he is. All of them are looked through only when he is not on the ground: from afar and then closer if there is a map between the
//! small and the large one, as `Fine` in lib.rs does, or else a few at a time on the small map. With such a map it also tells the floors he is at.
use crate::{Busy, ENOUGH, Game, Grid, How, LEAD, PICTURE, PRINTS, PROVEN, Reader, SIDE, SLACK, SPEED, STAYS, Seen, Window, keep};
use buoy::{Point, atlas, timer};

/// As many lie in one spot at most: an old dam has fourteen.
const FILES: [&str; 16] = ["here-0.json", "here-1.json", "here-2.json", "here-3.json", "here-4.json", "here-5.json", "here-6.json", "here-7.json", "here-8.json", "here-9.json", "here-10.json", "here-11.json", "here-12.json", "here-13.json", "here-14.json", "here-15.json"];
/// As many are opened at once when all are looked through.
const ROUND: usize = 8;
/// How often they are compared, in milliseconds; and by how much another has to be better, so many times in a row.
const COMPARED: u64 = 500;
const BETTER: f32 = 0.08;
const TIMES: u32 = 2;
/// How far he may be from a floor that is compared, in metres: only what lies there is.
const MOVES_ON: f64 = 24.0;
/// How long nothing is looked for again on all of them, in milliseconds.
const AGAIN: u64 = 15_000;

#[derive(Default)]
pub struct Inside {
    /// How many of the charts are not such: they come first.
    pub outside: usize,
    /// How many of the cuts are of those; and the others from afar, for each length of a pixel.
    pub cuts: usize,
    pub far: Vec<atlas::Sheets>,
    /// They have a map between: that is compared, for the thin lines of a hall are hardly alike on the large one.
    mid: bool,
    here: Vec<Window>,
    on: Option<atlas::Sheets>,
    /// Where he was when that was last seen to.
    spot: Option<(usize, f64, f64)>,
    /// When it was last compared; the searches are counted, so that no old answer counts for a new one.
    asked: u64,
    times: u32,
    busy: Option<u64>,
    maybe: Option<(usize, u32)>,
    /// What looking through all of them came to, until it is looked at closer.
    guess: Option<Seen>,
    /// All of them, on the small map, as they are looked through.
    all: Vec<Option<atlas::Sheets>>,
    through: Option<(atlas::Patch, usize, Vec<(f32, Seen)>)>,
    next: u64,
}

impl Inside {
    /// Of use only while he is looked for.
    pub fn rest(&mut self) { (self.all, self.through) = (vec![], None); self.far.clear(); }
    pub fn ready(&self) -> bool { self.on.is_some() }
    fn name(&self) -> String { format!("inside-{}", self.times % 8) }
}

impl<G: Game> Reader<G> {
    pub(crate) fn plan_inside(&mut self) {
        self.inside.outside = self.charts.iter().take_while(|c| !c.inside).count();
        self.inside.mid = self.charts.iter().any(|c| c.inside && c.mid.is_some());
        if self.inside.mid { return }
        for (i, c) in self.charts.iter().enumerate().skip(self.inside.outside) { keep(&format!("in-{i}.json"), c.small.plan((0, 0), c.small.size).as_bytes()); }
    }
    pub(crate) fn open_inside(&mut self) {
        if self.inside.on.is_none() && !self.inside.here.is_empty() { self.inside.on = atlas::Sheets::open(&self.inside.here.iter().map(|w| w.file.to_string()).collect::<Vec<_>>()).ok(); }
    }
    fn close(&self, chart: usize) -> Option<&Grid> { self.grid(chart, self.inside.mid) }
    /// What lies where he is, if there is more than one.
    pub(crate) fn lies_here(&mut self, now: u64, s: Seen) {
        if self.inside.outside == self.charts.len() || self.inside.spot.is_some_and(|(chart, x, y)| self.charts[chart].world() == self.charts[s.chart].world() && buoy::far(x - s.x, y - s.y) < MOVES_ON) { return }
        let mut here: Vec<usize> = (0..self.charts.len()).filter(|c| *c == s.chart || self.floors(*c, s.chart)).collect();
        here.retain(|c| self.reaches_to(*c, s.x, s.y));
        if here.len() < 2 { here.clear(); }
        self.lay(now, s, here);
    }
    fn reaches_to(&self, chart: usize, x: f64, y: f64) -> bool { self.close(chart).is_some_and(|g| { let p = g.pixel(x, y); (0.0..g.size.0 as f64).contains(&p.x) && (0.0..g.size.1 as f64).contains(&p.y) }) }
    fn lay(&mut self, now: u64, s: Seen, mut here: Vec<usize>) {
        self.inside.spot = Some((s.chart, s.x, s.y));
        here.truncate(FILES.len());
        if here.iter().eq(self.inside.here.iter().map(|w| &w.chart)) && self.inside.here.iter().all(|w| self.holds(w, w.chart, s.x, s.y)) { return }
        self.inside.here = here.into_iter().zip(FILES).filter_map(|(c, file)| self.around(file, c, s.x, s.y, self.inside.mid)).collect();
        (self.inside.on, self.inside.busy, self.inside.maybe) = (None, None, None);
        self.open_inside();
        // He may stand still.
        if self.inside.ready() { self.changed(now); }
    }
    fn compare(&self, id: &str, what: &atlas::Patch, s: Seen, radius: f64) {
        let (Some(on), Some(per)) = (&self.inside.on, self.inside.here.first().and_then(|w| self.close(w.chart)).map(|g| g.per)) else { return };
        let near = self.inside.here.iter().enumerate().filter_map(|(i, w)| { let at = self.close(w.chart)?.pixel(s.x, s.y); Some(atlas::Place { sheet: i as u32, at: Point { x: at.x - w.x as f64, y: at.y - w.y as f64 }, scale: 0.0, turn: 0.0, score: 0.0, runner_up: 0.0 }) }).collect();
        // The large map tells the place to less than a pixel of this one.
        let radius = (radius / per).max(if self.inside.mid { 2.0 } else { 0.0 });
        atlas::locate(id, on, what, &atlas::Search { turns: vec![0.0], scales: Self::scales(per), near, radius: radius as f32 });
    }
    fn scales(per: f64) -> Vec<f32> { G::LOOK.metres.iter().map(|m| (m * (Self::SIZE / SIDE as f32) as f64 / per) as f32).collect() }
    fn answers(&self, id: &str, at: u64) -> Vec<(f32, Seen)> {
        Self::answer(id).iter().filter_map(|p| { let w = self.inside.here.get(p.sheet as usize)?; Some((p.score, Self::seen(w.chart, self.close(w.chart)?, (w.x, w.y), p, at))) }).filter(|(_, s)| self.charts[s.chart].has(s.x, s.y)).collect()
    }
    /// With the picture with which he is followed.
    pub(crate) fn compares(&mut self, now: u64, what: &atlas::Patch, s: Seen, radius: f64) {
        if !self.inside.ready() || self.inside.busy.is_some_and(|b| now < b + 4 * COMPARED) || now < self.inside.asked + COMPARED && self.inside.maybe.is_none() { return }
        self.inside.times += 1;
        (self.inside.asked, self.inside.busy) = (now, Some(now));
        self.compare(&self.inside.name(), what, s, radius);
    }
    pub(crate) fn compared(&mut self, now: u64, id: &str) {
        if id != self.inside.name() { return }
        let Some(at) = self.inside.busy.take() else { return };
        let all = self.answers(id, at);
        let Some(l) = self.last.filter(|_| self.following && self.proven) else { return };
        let was = all.iter().filter(|a| a.1.chart == l.chart).map(|a| a.0).fold(0.0, f32::max);
        if was >= PROVEN && all.iter().all(|o| o.1.chart == l.chart || o.0 + BETTER <= was) { self.or.clear(); }
        // The ground again, if a floor is no better: around it its picture has the same.
        let ground = all.iter().find(|a| a.1.chart < self.inside.outside && l.chart >= self.inside.outside && a.0 >= PROVEN && a.0 + BETTER / 2.0 >= was).copied();
        let best = ground.or(all.first().filter(|b| b.1.chart != l.chart && b.0 >= PROVEN && b.0 >= was + BETTER && all.iter().all(|o| o.1.chart == b.1.chart || o.0 + BETTER <= b.0)).copied());
        let Some((score, s)) = best else { self.inside.maybe = None; return };
        let times = self.inside.maybe.filter(|m| m.0 == s.chart).map_or(1, |m| m.1 + 1);
        self.inside.maybe = Some((s.chart, times));
        if times >= TIMES {
            self.inside.maybe = None;
            self.or.clear();
            self.busy = Busy::No;
            // How good that was before is no measure for another map.
            self.following = false;
            self.found(now, s, score, true);
        }
        // Once more, also if he stands still.
        self.changed(now);
        timer::after("again", 100);
    }

    /// He was here a moment ago: on which of them is he now?
    pub(crate) fn seek_here(&mut self, now: u64, what: &atlas::Patch) -> bool {
        let Some(s) = self.inside.guess.or(self.sure).filter(|_| self.inside.ready()) else { return false };
        // The small maps are coarse.
        let slack = if self.inside.guess.is_some() { 4.0 * SLACK } else { SLACK };
        self.compare("whole", what, s, (SPEED * now.saturating_sub(s.at) as f64 / 1000.0 + slack).min(STAYS));
        self.busy = Busy::Whole { at: now, how: How::Here };
        true
    }
    pub(crate) fn here_found(&mut self, now: u64, at: u64) {
        let guess = self.inside.guess.take();
        let all = self.answers("whole", at);
        let first = all.first().filter(|b| b.0 >= PROVEN);
        let mut like: Vec<_> = first.map_or(vec![], |b| all.iter().filter(|o| o.0 + BETTER > b.0).copied().collect());
        // As good as any other where he was: he is there still. And what the ground shows as well is the ground: around a floor its picture has that too.
        let was = self.sure.filter(|_| guess.is_none()).map(|s| s.chart);
        if let Some(i) = like.iter().position(|l| Some(l.1.chart) == was).or(like.iter().position(|l| l.1.chart < self.inside.outside)) { like = vec![like[i]]; }
        like.dedup_by_key(|l| l.1.chart);
        let best = like.first().copied();
        let Some((score, s)) = best else {
            if guess.is_some() {
                if let Some((score, s)) = all.first() { buoy::log(&format!("not inside: closer only {score:.2} on {} at {:.0} {:.0}", self.charts[s.chart].id, s.x, s.y)); }
                self.nowhere(now);
                return self.go(now)
            }
            self.changed(at);
            return self.seek(now, if self.backs() { How::Back } else { How::All })
        };
        self.or = like.iter().skip(1).map(|l| l.1.chart).collect();
        self.found(now, s, score, true);
        timer::after("rest", crate::REST);
        self.go(now);
    }

    /// What lies where the game says he is, on any map that has a floor there. Whether there is such a one, and it can be compared: then `seek_below` does.
    pub(crate) fn lay_below(&mut self, now: u64, at: u64) -> bool {
        let Some((x, y)) = self.printed_at(at) else { return false };
        let floors: Vec<usize> = (self.inside.outside..self.charts.len()).filter(|c| self.charts[*c].has(x, y) && self.reaches_to(*c, x, y)).collect();
        let Some(first) = floors.first().copied() else { return false };
        let ground = (0..self.inside.outside).filter(|g| floors.iter().any(|f| self.floors(*g, *f)));
        self.lay(now, Seen { chart: first, x, y, at, metres: G::LOOK.metres[0] }, ground.chain(floors.iter().copied()).collect());
        self.inside.ready()
    }
    pub(crate) fn seek_below(&mut self, now: u64, what: &atlas::Patch) -> bool {
        let Some((x, y, at)) = self.printed.filter(|_| self.inside.ready()) else { return false };
        self.compare("whole", what, Seen { chart: 0, x, y, at, metres: 0.0 }, PRINTS + SPEED * (now - at) as f64 / 1000.0);
        self.busy = Busy::Whole { at, how: How::Below };
        true
    }
    /// As on the ground, the picture only tells which it is: on that map he is, and of its floors on the one that is most like it.
    pub(crate) fn below_found(&mut self, now: u64, at: u64) {
        let all = self.answers("whole", at);
        let best = all.first().copied().filter(|b| b.0 >= PICTURE && all.iter().all(|o| o.1.chart == b.1.chart || self.floors(o.1.chart, b.1.chart) || o.0 + LEAD <= b.0));
        match best {
            Some((score, s)) => {
                self.following = false;
                self.or.clear();
                self.found(now, s, score, true);
                timer::after("rest", crate::REST);
            }
            None => if self.printed_alone(now, at) { return },
        }
        self.go(now);
    }

    /// Whether they are looked through now; `what`: the picture that is on no other map.
    pub(crate) fn seek_inside(&mut self, now: u64, what: atlas::Patch) {
        self.inside.next = now + AGAIN;
        self.inside.through = Some((what, 0, vec![]));
        self.busy = Busy::Whole { at: now, how: How::Inside };
        self.through(now, now);
    }
    fn same_spot(&self, a: Seen, b: Seen) -> bool { (a.chart == b.chart || self.floors(a.chart, b.chart)) && buoy::far(a.x - b.x, a.y - b.y) < G::LOOK.outer as f64 * a.metres / 4.0 }
    pub(crate) fn may_inside(&self, now: u64) -> bool { !self.inside.mid && self.inside.outside < self.charts.len() && now >= self.inside.next }
    fn through(&mut self, now: u64, at: u64) {
        let Some((_, round, _)) = &self.inside.through else { return };
        let round = *round;
        let from = self.inside.outside + round * ROUND;
        self.inside.all.resize_with(self.inside.all.len().max(round + 1), || None);
        if self.inside.all[round].is_none() { self.inside.all[round] = atlas::Sheets::open(&(from..(from + ROUND).min(self.charts.len())).map(|i| format!("in-{i}.json")).collect::<Vec<_>>()).ok(); }
        // What is not there yet may be missing for good: the others are looked at all the same.
        let Some((what, ..)) = &self.inside.through else { return };
        let Some(on) = &self.inside.all[round] else { return self.goes_through(now, at) };
        atlas::locate("whole", on, what, &atlas::Search { turns: vec![0.0], scales: Self::scales(self.charts[0].small.per), near: vec![], radius: 0.0 });
        self.busy = Busy::Whole { at, how: How::Inside };
    }
    pub(crate) fn inside_found(&mut self, now: u64, at: u64) {
        let Some((_, round, found)) = &mut self.inside.through else { return };
        let from = self.inside.outside + *round * ROUND;
        for p in Self::answer("whole") {
            let chart = from + p.sheet as usize;
            let s = Self::seen(chart, &self.charts[chart].small, (0, 0), &p, at);
            if self.charts[chart].has(s.x, s.y) { found.push((p.score, s)); }
            // The next best there counts against it like any other.
            found.push((p.runner_up, Seen { x: f64::MAX, ..s }));
        }
        self.goes_through(now, at);
    }
    fn goes_through(&mut self, now: u64, at: u64) {
        self.busy = Busy::No;
        let Some((_, round, _)) = &mut self.inside.through else { return };
        *round += 1;
        if self.inside.outside + *round * ROUND < self.charts.len() { return self.through(now, at) }
        let Some((_, _, mut found)) = self.inside.through.take() else { return };
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Around a floor its picture shows what the ground does, so in one spot several may be as good. Which it is they tell on their large maps.
        let first = found.first().filter(|b| b.0 >= ENOUGH.max(self.top) && b.1.x < f64::MAX && found.iter().find(|o| !self.same_spot(b.1, o.1)).is_none_or(|n| n.0 + LEAD <= b.0)).copied();
        let mut like: Vec<(f32, Seen)> = first.map_or(vec![], |b| found.iter().filter(|o| self.same_spot(b.1, o.1) && o.0 + BETTER > b.0).copied().collect());
        like.sort_by_key(|l| l.1.chart);
        like.dedup_by_key(|l| l.1.chart);
        let best = like.first().copied();
        let Some((score, s)) = best else {
            if let Some((score, s)) = found.iter().find(|f| f.1.x < f64::MAX) { buoy::log(&format!("not inside: at best {score:.2} on {} at {:.0} {:.0}, the next {:.2}", self.charts[s.chart].id, s.x, s.y, found.get(1).map_or(0.0, |n| n.0))); }
            self.nowhere(now);
            return self.go(now)
        };
        self.lies_here(now, s);
        if self.inside.ready() {
            self.inside.guess = Some(s);
            self.changed(at);
            return self.seek(now, How::Here)
        }
        self.or = like.iter().skip(1).map(|l| l.1.chart).collect();
        self.found(now, s, score, false);
        self.changed(at);
        timer::after("rest", crate::REST);
        self.go(now);
    }
}
