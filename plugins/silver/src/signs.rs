//! What the minimap says of the places on the list. The game shows a sign on it at each that is still to be collected or
//! solved, and none where that is done. Measured on the recording: at a place with a sign a tenth of the pixels around it and
//! more are blue or white, at one without none are.
//!
//! No sign can have other reasons. It counts where the place itself had one until the player was there, and else only for what
//! the game is known to show: `SHOWN`, and kinds of which this player has seen two others with a sign. One that goes though he was never there, or
//! together with another, has not been taken: the player has switched the signs off, and until one is seen nothing is new. A puzzle's sign gives way to a yellow disc when the player comes close, until he is well away again; and
//! what a puzzle opens has none before it is solved.
use crate::{MINIMAP_PX, turned};
use buoy::json::{self, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Places in houses that the map does not name.
const INSIDE: &str = include_str!("tables/inside.json");

/// Pixels of the minimap that are read, and those around a place that are looked at.
pub const SIDE: u32 = MINIMAP_PX as u32;
const ROUND: i32 = 10;
/// A sign is judged to lie on its place by a little more, or one beside it would look cut off and not aside.
const WIDE: i32 = 14;
/// The minimap is darker at times, by a sixth. How bright its arrow is then tells by how much: green, one in thirty is more.
const ARROW: (i32, i32) = (239, 180);
/// Pixels from the player: his arrow covers what is nearer, the rim what is further.
const NEAR: f64 = 22.0;
/// From here on no sign counts at the latest; from nearer, where this player has seen one nearer. `SURE`: outside the houses for `SHOWN`, which were
/// seen as near as 36, but for roof chests and medium ones: there it follows from marks that began at 24 and 22 and were right.
const USUAL: f64 = 55.0;
const SURE: f64 = 30.0;
/// Who has been so near to a puzzle has to be that far away before its sign is back. Seen: gone at 42, back at 75.
const PUZZLE: (f64, f64) = (60.0, 82.0);
const FAR: f64 = 88.0;
/// A sign seen so near stays there for whoever comes a little nearer too.
const MARGIN: f64 = 6.0;
/// Metres: nothing is taken from further away. A puzzle is solved from where its sign has given way.
const THERE: f64 = 15.0;
/// Signs that go within so long go together; and one that was seen so shortly before went before his eyes.
const TOGETHER_MS: u64 = 1000;
/// So close to another one, in metres, nobody can say whose sign it is.
const CROWDED: f64 = 4.0;
/// How often a place has to look alike, and for how long.
const LEFT: u32 = 3;
const TAKEN: (u32, u64) = (6, 1200);
/// Quick-skip: 3-frame / 400ms confirmation with no fixed minimum distance gate.
const QUICK_TAKEN: (u32, u64) = (3, 400);
/// Pixels from the player within which his golden arrow (radius ~19px) can touch the ±ROUND sampling box.
const UNDER_ARROW: f64 = 30.0;
pub const EVERY_MS: u64 = 200;
/// Seen with a sign at two places or more, in our recordings and in what players have sent. What the game shows is the same for everybody:
/// who has taken nearly all of a kind would never see two of them. Of each of these players have also seen a sign go once it was taken: in 82
/// logs none of 229 was wrong, nor any of 9 puzzles on walls. That signs were seen on another day says nothing: he can switch them off in between.
const SHOWN: [&str; 12] = ["chest_white", "chest_white inside", "Chest_Medium", "chest_sky", "chest_gold", "chest_safe inside", "MailBox", "explore_LostPackage", "explore_grid", "explore_scene", "explore_repair", "explore_wallgame"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Sign, Disc, Free, Unclear }
#[derive(Clone, Copy, PartialEq)]
enum Sign { Badge, Card, Red, Grid }

#[derive(Clone)]
struct Place { id: String, kind: String, sign: Sign, x: f64, y: f64, crowded: bool, opened_by: Option<String>, opened_by_idx: Option<usize> }
#[derive(Clone, Copy, Default, PartialEq)]
enum Is { #[default] Unknown, Left, Free }
#[derive(Clone, Copy, Default)]
/// `here`: its sign has been seen since he last came near, last at `sign`. `there`: since then he was at the place; and `done`: then the
/// sign was gone.
struct State { is: Is, look: u32, free: bool, since: u64, close: bool, here: bool, sign: u64, there: bool, done: bool, visit: Visit }
/// Since he last came near: whether he was at the place; how many looks showed a sign, none, none from too near to count, or something else;
/// and which of the first three was the last.
#[derive(Clone, Copy, Default)]
struct Visit { there: bool, looks: [u32; 4], last: Option<usize> }

/// Of a kind: two places at most that were seen with a sign, and how near one was.
#[derive(Clone, Default)]
struct Shown { ids: BTreeSet<String>, near: f64 }

#[derive(Clone, Default)]
pub struct Signs {
    places: Vec<Place>, states: Vec<State>, shown: BTreeMap<String, Shown>,
    /// One was seen since the start; and they have been switched off since, as the sign of this place told.
    any: bool, off: Option<usize>,
    /// Seen without a sign while others had one, now or on another day: it counts as soon as the game is known to show its kind.
    pub empty: BTreeSet<String>,
    /// For the log: why places that he was at and has left are not taken. `why`: what was said of each last.
    pub held: Vec<String>, why: BTreeMap<usize, String>,
    /// Opt-in aggressive minimap auto-skip mode: removes cold-start and distance gates, tracks explore_grid yellow discs,
    /// and tolerates blue water, far sunlit pavement, and adjacent black-and-white shop icons.
    quick_skip: bool,
}

/// The game shows nothing for paintings, papers, plants, dangers, rumours, suspicious areas and locked doors, and nobody has seen any for tasks and talks; what stands at a pin stays once he
/// has unlocked it. Inside a house or a cellar it may do otherwise than outside: that is a kind of its own.
fn sign(kind: &str) -> Option<Sign> {
    match kind {
        "explore_LostPackage" => Some(Sign::Card),
        "explore_boss" => Some(Sign::Red),
        "explore_grid" => Some(Sign::Grid),
        k if ["explore_danger", "explore_rumor", "explore_suspect", "explore_doorlock", "explore_pin"].contains(&k) => None,
        k if ["chest", "Chest", "MailBox", "explore"].iter().any(|s| k.starts_with(s)) => Some(Sign::Badge),
        _ => None,
    }
}

impl Signs {
    pub fn read(places: &Value, shown: &Value, empty: &Value) -> Signs {
        let t = |p: &Value, k: &str| p[k].as_str().unwrap_or_default().to_string();
        let all = || places["places"].as_array().into_iter().flatten();
        let opened: BTreeMap<&str, String> = all().flat_map(|p| p["opens"].as_array().into_iter().flatten().filter_map(move |o| Some((o.as_str()?, t(p, "id"))))).collect();
        // What lies in another area is a building: the sewers have charts of their own.
        let rooms: BTreeSet<String> = places["areas"].as_array().into_iter().flatten().filter(|a| a["in"].is_string()).map(|a| t(a, "id")).collect();
        let indoors: BTreeSet<String> = json::from_str(INSIDE).unwrap_or_default();
        let mut s = Signs::default();
        for p in all().filter(|p| p["chart"] == "surface") {
            let (Some(sign), Some(x), Some(y)) = (sign(&t(p, "kind")), p["x"].as_f64(), p["y"].as_f64()) else { continue };
            let inside = p["by"].is_string() || rooms.contains(&t(p, "area")) || indoors.contains(&t(p, "id"));
            let id = t(p, "id");
            s.places.push(Place { kind: t(p, "kind") + if inside { " inside" } else { "" }, sign, x, y, crowded: false, opened_by: opened.get(id.as_str()).cloned(), opened_by_idx: None, id });
        }
        let by_id: BTreeMap<String, usize> = s.places.iter().enumerate().map(|(i, p)| (p.id.clone(), i)).collect();
        for i in 0..s.places.len() {
            let (x, y) = (s.places[i].x, s.places[i].y);
            s.places[i].crowded = s.places.iter().enumerate().any(|(j, o)| i != j && buoy::far(o.x - x, o.y - y) < CROWDED);
            s.places[i].opened_by_idx = s.places[i].opened_by.as_deref().and_then(|id| by_id.get(id).copied());
        }
        s.empty = empty.as_array().into_iter().flatten().filter_map(|i| Some(i.as_str()?.to_string())).collect();
        s.states = vec![State::default(); s.places.len()];
        for (k, v) in shown.as_object().into_iter().flatten() {
            s.shown.insert(k.clone(), Shown { ids: v["ids"].as_array().into_iter().flatten().filter_map(|i| Some(i.as_str()?.to_string())).collect(), near: v["near"].as_f64().unwrap_or(FAR) });
        }
        s
    }

    pub fn set_quick_skip(&mut self, on: bool) { self.quick_skip = on; }

    /// The same places, and nothing seen of them; but which kinds the game shows is the same for everybody.
    pub fn blank(&self) -> Signs { Signs { places: self.places.clone(), states: vec![State::default(); self.places.len()], shown: self.shown.clone(), quick_skip: self.quick_skip, ..Signs::default() } }
    /// These had no sign on another day.
    pub fn add(&mut self, mut empty: BTreeSet<String>) {
        for (p, _) in self.places.iter().zip(&self.states).filter(|(_, s)| s.is == Is::Left) { empty.remove(&p.id); }
        self.empty.extend(empty);
    }

    /// The player stood at (x, y) when this picture was taken; `middle`: his pixel, `sight`: metres in a pixel, `turn`: the
    /// direction that points up in it, in degrees; signs stay upright. Whether anything is known now that was not before; none if it is too dark.
    pub fn look(&mut self, now: u64, (x, y): (f64, f64), middle: (f64, f64), sight: f64, turn: f32, px: &[u8]) -> Option<bool> {
        let (mut new, mut gone) = (false, vec![]);
        let light = light(px, middle)?;
        for i in 0..self.places.len() {
            let p = &self.places[i];
            let (dx, dy) = turned(((p.x - x) / sight, (p.y - y) / sight), -turn);
            let away = buoy::far(dx, dy);
            let puzzle = p.kind.starts_with("explore") && matches!(p.sign, Sign::Badge | Sign::Grid);
            if away < PUZZLE.0 { self.states[i].close = true; } else if away > PUZZLE.1 { self.states[i].close = false; }
            let s = &mut self.states[i];
            let there = if puzzle { away < PUZZLE.0 } else { away * sight <= THERE };
            s.there |= s.here && there;
            s.visit.there |= there;
            if away > FAR {
                let visit = std::mem::take(&mut s.visit);
                if visit.there { gone.push((i, visit)); }
                if !s.free { s.look = 0; }
                new |= std::mem::take(&mut s.here);
                continue;
            }
            let look = look(px, light, ((middle.0 + dx).round() as i32, (middle.1 + dy).round() as i32), p.sign, away, self.quick_skip);
            let shown = self.shown.get(&p.kind);
            // Close to a puzzle its sign is gone; in quick_skip mode, remove the distance lock so finished puzzles
            // advance immediately (while explore_grid's yellow disc holds Sign::Grid as Look::Disc until solved).
            let most = if SHOWN.contains(&p.kind.as_str()) && !p.kind.ends_with(" inside") { SURE } else { USUAL };
            let least = if self.quick_skip { 0.0 } else if !puzzle { shown.map_or(most, |s| s.near - MARGIN).clamp(NEAR, most) } else if self.states[i].close { PUZZLE.1 } else { PUZZLE.0 };
            let n = match look { Look::Sign | Look::Disc => 0, Look::Free if away >= least => 1, Look::Free => 2, Look::Unclear => 3 };
            let s = &mut self.states[i];
            if away >= NEAR { s.visit.looks[n] += 1; if n < 3 { s.visit.last = Some(n); } }
            let free = match look { Look::Disc => false, Look::Sign if !p.crowded => false, Look::Free if away >= least => true, _ => continue };
            // While a parent puzzle is still active/unsolved, any reward chest it opens has not spawned yet; do not pre-mark it free.
            if self.quick_skip && free && p.opened_by_idx.is_some_and(|j| self.states[j].is == Is::Left) {
                self.states[i].look = 0;
                continue;
            }
            let just_opened = p.opened_by_idx.is_some_and(|j| self.states[j].done);
            let s = &mut self.states[i];
            if s.look == 0 || s.free != free { (s.look, s.free, s.since) = (0, free, now); }
            s.look = (s.look + 1).min(1000);
            if !free { s.sign = now; }
            let (taken_n, taken_ms) = if self.quick_skip && !just_opened { QUICK_TAKEN } else { TAKEN };
            let is = match free { true if s.look >= taken_n && now >= s.since + taken_ms => Is::Free, false if s.look >= LEFT => Is::Left, _ => continue };
            let s = *s;
            if s.is == is && s.here == (is == Is::Left) { if !free { self.off = None; } } else {
                let min_other = if self.quick_skip { QUICK_TAKEN.0 - 1 } else { LEFT };
                let together = |o: &State| o.here && o.free && o.look >= min_other && o.since.abs_diff(s.since) <= TOGETHER_MS;
                let single_far_vanish = !self.quick_skip && !s.there && s.since <= s.sign + TOGETHER_MS;
                let went = || s.here && (single_far_vanish || self.states.iter().enumerate().any(|(j, o)| i != j && together(o)));
                self.off = if is == Is::Left { None } else { self.off.or_else(|| went().then_some(i)) };
                let known = self.off.is_none();
                if !known && s.is == Is::Unknown { continue; }
                let of = &mut self.states[i];
                // He may be there already when the sign is seen for the first time, but where he was before that says nothing.
                if is == Is::Left && !s.here { of.there = away * sight <= THERE; }
                (of.is, of.here, of.done) = (if known { is } else { Is::Unknown }, is == Is::Left, known && is == Is::Free && s.is == Is::Left && s.there);
                new = true;
            }
            if is == Is::Left {
                (self.any, self.off) = (true, None);
                self.empty.remove(&p.id);
                let k = self.shown.entry(p.kind.clone()).or_insert(Shown { near: FAR, ..Shown::default() });
                if k.ids.len() < 2 { new |= k.ids.insert(p.id.clone()); }
                if away < k.near - 1.0 { k.near = away; }
            }
        }
        if self.quick_skip {
            for i in 0..self.places.len() {
                if self.places[i].opened_by_idx.is_some_and(|j| self.states[j].is == Is::Left) {
                    if self.states[i].is == Is::Free {
                        self.states[i].is = Is::Unknown;
                        self.states[i].look = 0;
                        new = true;
                    }
                    if self.empty.remove(&self.places[i].id) { new = true; }
                }
            }
        }
        if self.sure() || (self.quick_skip && self.off.is_none()) {
            for (p, s) in self.places.iter().zip(&self.states) {
                if s.is == Is::Free && !self.empty.contains(&p.id) { self.empty.insert(p.id.clone()); new = true; }
            }
        }
        self.tell(gone);
        Some(new)
    }
    /// Of those that he was at and has left now: what holds back each that is not taken, unless that was the same the last time.
    fn tell(&mut self, gone: Vec<(usize, Visit)>) {
        if gone.is_empty() { return }
        let taken: BTreeSet<String> = self.taken().into_iter().map(String::from).collect();
        for (i, Visit { looks: [sign, free, near, unclear], last, .. }) in gone {
            let (p, s) = (&self.places[i], &self.states[i]);
            if taken.contains(&p.id) { self.why.remove(&i); continue; }
            let empty = s.is == Is::Free || self.empty.contains(&p.id);
            let why = match (last, self.off) {
                (Some(0), _) if p.crowded => "a sign, but another place is too close to say whose".into(),
                (Some(0), _) => "its sign stands".into(),
                _ if s.is == Is::Free && !self.any => "no sign, but none was seen anywhere since the start".into(),
                _ if empty && !self.shows(&p.kind) => format!("no sign, but {} is not known to have any", p.kind),
                _ if empty => format!("no sign, but {} that opens it is not taken", p.opened_by.as_deref().unwrap_or_default()),
                (Some(1), Some(o)) => format!("no sign, but they count as switched off since that of {} went", self.places[o].id),
                (Some(1), _) => "no sign, but not for long enough".into(),
                (Some(_), _) => "no sign, but only from too near to count".into(),
                _ => "never seen clearly".into(),
            };
            if self.why.get(&i) == Some(&why) { continue; }
            self.held.push(format!("{} not taken: {why}; looks: {sign} sign, {free} none, {near} none from too near, {unclear} unclear", p.id));
            self.why.insert(i, why);
        }
    }
    /// The game shows its signs: one was seen since the start, and they have not been switched off since.
    pub fn sure(&self) -> bool { self.any && self.off.is_none() }
    /// The kinds of which it has been seen that the game shows what is left.
    pub fn kinds(&self) -> BTreeSet<&str> { SHOWN.into_iter().chain(self.shown.iter().filter(|s| s.1.ids.len() > 1).map(|s| s.0.as_str())).filter(|k| !k.ends_with(" inside")).collect() }
    fn shows(&self, kind: &str) -> bool { SHOWN.contains(&kind) || self.shown.get(kind).is_some_and(|s| s.ids.len() > 1) }
    /// For the log: how many places had no sign, and of how many of them that says nothing, as the game is not known to show their kind.
    pub fn told(&self) -> String {
        let free: Vec<&Place> = self.places.iter().zip(&self.states).filter(|(_, s)| s.is == Is::Free).map(|(p, _)| p).collect();
        format!("signs {}; {} places without one, {} of them of a kind not known to have any", if self.sure() { "are shown" } else if self.any { "are switched off" } else { "not seen yet" }, free.len(), free.iter().filter(|p| !self.shows(&p.kind)).count())
    }

    /// The ids of what is seen to be left, as long as he is near, and of what is taken.
    pub fn fact(&self) -> Value {
        let of = |is: Is| (0..self.places.len()).filter(move |&i| self.states[i].is == is);
        let left: Vec<&str> = of(Is::Left).filter(|&i| self.states[i].here).map(|i| self.places[i].id.as_str()).collect();
        json!({ "left": left, "taken": self.taken() })
    }
    pub fn taken(&self) -> BTreeSet<&str> {
        // They may have been off from the start: while none was seen, none missing says nothing unless quick_skip is enabled.
        let empty = |i: &usize| {
            let is = self.states[*i].is;
            let free_ok = if self.quick_skip { self.off.is_none() } else { self.any };
            is == Is::Free && free_ok || is != Is::Left && self.empty.contains(&self.places[*i].id)
        };
        let mut taken: BTreeMap<&str, Option<&str>> = (0..self.places.len()).filter(empty).map(|i| (&self.places[i], self.states[i].done))
            .filter(|(p, done)| self.quick_skip || *done || self.shows(&p.kind)).map(|(p, done)| (p.id.as_str(), p.opened_by.as_deref().filter(|_| !done))).collect();
        let done: BTreeSet<&str> = taken.keys().copied().collect();
        taken.retain(|_, by| by.is_none_or(|b| done.contains(b)));
        taken.into_keys().collect()
    }
    pub fn shown(&self) -> Value {
        Value::Object(self.shown.iter().map(|(k, s)| (k.clone(), json!({ "ids": s.ids, "near": s.near.round() }))).collect::<json::Map<_, _>>())
    }
}

/// What brings the picture to its usual brightness, in 256ths; none if it is too dark to say anything.
fn light(px: &[u8], (x, y): (f64, f64)) -> Option<i32> {
    let (x, y, side) = (x as i32, y as i32, SIDE as i32);
    let mut all: Vec<u8> = (-WIDE..WIDE).flat_map(|dy| (-WIDE..WIDE).map(move |dx| px[(((y + dy) * side + x + dx) * 4 + 1) as usize])).collect();
    let n = all.len() * 97 / 100;
    let bright = *all.select_nth_unstable(n).1 as i32;
    (bright >= ARROW.1).then(|| (ARROW.0 * 256 / bright).max(256))
}

fn look(px: &[u8], light: i32, (x, y): (i32, i32), sign: Sign, away: f64, quick_skip: bool) -> Look {
    let side = SIDE as i32;
    if x < WIDE || y < WIDE || x + WIDE >= side || y + WIDE >= side { return Look::Unclear; }
    let (mut blue, mut white, mut cyan, mut gold, mut dark_red, mut amber, mut at, mut n) = (0, 0, 0, 0, 0, 0, (0, 0), 0);
    for (dx, dy) in (-WIDE..=WIDE).flat_map(|dy| (-WIDE..=WIDE).map(move |dx| (dx, dy))) {
        let i = (((y + dy) * side + x + dx) * 4) as usize;
        let [r, g, b] = [0, 1, 2].map(|c| (px[i + c] as i32 * light >> 8).min(255));
        let is_blue = b - r >= 30 && (95..=215).contains(&b) && b >= g + 12 && r <= 130;
        let is_white = r.min(g).min(b) >= 205;
        let is_dark_red = r >= 55 && r - g >= 15 && r - b >= 15;
        let belongs = match sign { Sign::Red => is_white || is_dark_red, _ => is_blue || is_white };
        if belongs { (at, n) = ((at.0 + dx, at.1 + dy), n + 1); }
        if dx.abs().max(dy.abs()) > ROUND { continue; }
        blue += is_blue as i32;
        white += is_white as i32;
        cyan += (b >= 170 && b - r >= 50) as i32;
        gold += (r >= 190 && g >= 165 && r - b >= 32) as i32;
        dark_red += is_dark_red as i32;
        // Translucent amber/yellow disc shown when entering an explore_grid area (brightness-scaled so dark shadowed discs also match).
        amber += ((6..=35).contains(&(r - g)) && r - b >= 30 && g - b >= 20 && (r - b) * 100 >= 31 * r.max(1) && (g - b) * 100 >= 22 * g.max(1)) as i32;
    }
    let part = |n: i32| n as f32 / ((2 * ROUND + 1) * (2 * ROUND + 1)) as f32;
    // White-and-red combat/boss icons (wolf head, demon skull) carry both white diamond and crimson/burgundy pixels.
    let red_white_icon = part(white) >= 0.06 && part(dark_red) >= 0.08;
    let yellow_disc = part(amber) >= 0.65;
    let gold_ok = !quick_skip || away >= UNDER_ARROW || part(gold) < 0.05;
    let blue_ok = part(blue) < 0.02 || (part(white) < 0.01 && part(blue) < 0.12);
    let is_free = if quick_skip {
        match sign {
            // Blue badges cannot exist without blue; allow adjacent black-and-white shop/vortex icons (<45% white, 0% blue) and pure blue water without white, while blocking red-and-white combat icons.
            Sign::Badge => part(white) < 0.45 && blue_ok && part(cyan) < 0.02 && gold_ok && !red_white_icon,
            // Power grid switches from blue lightbulb to an amber yellow disc on entry; only free once both icon and yellow disc are gone.
            Sign::Grid => !yellow_disc && part(white) < 0.45 && blue_ok && part(cyan) < 0.02 && gold_ok && !red_white_icon,
            // LostPackage is a pure white square card (zero blue); allow blue fountain water when white is absent.
            Sign::Card => part(white) < 0.08 && part(blue) < 0.12 && part(cyan) < 0.02 && gold_ok,
            // Red-and-white boss diamond always has a white diamond background; without white (<4%) it is gone.
            Sign::Red => part(white) < 0.04 && blue_ok && part(cyan) < 0.02 && gold_ok && !red_white_icon,
        }
    } else {
        part(white) < 0.01 && part(blue) < 0.03 && part(cyan) < 0.01 && part(gold) < 0.05 && !red_white_icon
    };
    if is_free { return Look::Free; }
    if quick_skip && sign == Sign::Grid && yellow_disc && part(cyan) < 0.09 { return Look::Disc; }
    // A sign lies right on its place; one of something else that reaches in does not. Signs of tasks are cyan and white.
    let right = at.0.abs().max(at.1.abs()) <= 3 * n;
    let like = match sign {
        Sign::Badge | Sign::Grid => part(blue) >= 0.08 && part(white) >= 0.08,
        Sign::Card => part(white) >= 0.15 && part(blue) < 0.05,
        Sign::Red => part(white) >= 0.08 && part(dark_red) >= 0.10 && part(blue) < 0.05,
    };
    if right && like && part(cyan) < 0.09 { Look::Sign } else { Look::Unclear }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::his::His;
    use crate::known::Known;

    const PER: f64 = 0.4;
    struct Walk { s: Signs, now: u64, signs: Vec<(f64, f64, bool)>, dim: f32, turn: f32 }
    impl Walk {
        fn new(places: Value, shown: Value) -> Walk { Walk { s: Signs::read(&json!({ "places": places }), &shown, &Value::Null), now: 0, signs: vec![], dim: 1.0, turn: 0.0 } }
        /// What he sees there; signs are at these places in metres, a badge or a card.
        fn picture(&self, x: f64) -> Vec<u8> {
            let mut px = [90, 80, 70, 255].repeat((SIDE * SIDE) as usize);
            for (x, y) in (100..112).flat_map(|y| (100..112).map(move |x| (x, y))) { px[(y * SIDE as usize + x) * 4..][..3].copy_from_slice(&[247, 239, 190]); }
            for &(sx, sy, badge) in &self.signs {
                let (dx, dy) = turned(((sx - x) / PER, sy / PER), -self.turn);
                let (cx, cy) = (106 + dx.round() as i32, 106 + dy.round() as i32);
                for (dx, dy) in (-11..=11).flat_map(|dy| (-11..=11).map(move |dx| (dx, dy))) {
                    let (px_x, px_y) = (cx + dx, cy + dy);
                    if !(0..SIDE as i32).contains(&px_x) || !(0..SIDE as i32).contains(&px_y) { continue; }
                    let white = if badge { (dx as i32).abs() < 4 && (dy as i32).abs() < 7 } else { true };
                    let i = ((px_y * SIDE as i32 + px_x) * 4) as usize;
                    px[i..i + 3].copy_from_slice(if white { &[240, 240, 240] } else { &[60, 85, 150] });
                }
            }
            for p in px.iter_mut() { *p = (*p as f32 * self.dim) as u8; }
            px
        }
        /// He stands there for so many looks.
        fn at(&mut self, x: f64, looks: u32) {
            let px = self.picture(x);
            for _ in 0..looks { self.now += EVERY_MS; self.s.look(self.now, (x, 0.0), (106.0, 106.0), PER, self.turn, &px); }
        }
        fn told(&self) -> (Vec<String>, Vec<String>) {
            let f = self.s.fact();
            let of = |k: &str| f[k].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            (of("left"), of("taken"))
        }
    }
    fn chest(id: &str, x: f64) -> Value { json!({ "id": id, "kind": "chest_a", "chart": "surface", "x": x, "y": 0.0 }) }
    fn texts(all: &[&str]) -> Vec<String> { all.iter().map(|t| t.to_string()).collect() }

    #[test]
    fn a_missing_sign_counts_once_others_were_seen() {
        let mut w = Walk::new(json!([chest("A", 30.0), chest("B", 100.0), chest("C", 170.0)]), json!({}));
        w.at(0.0, 20);
        assert_eq!(w.told(), (vec![], vec![]));
        w.signs = vec![(100.0, 0.0, true), (170.0, 0.0, true)];
        w.at(70.0, 3);
        assert_eq!(w.told(), (texts(&["B"]), vec![]));
        w.at(140.0, 2);
        assert_eq!(w.told().0, texts(&[]), "B is out of sight");
        w.at(140.0, 1);
        assert_eq!(w.told(), (texts(&["C"]), texts(&["A"])));
        // Kept for the next time, but one sign has to be seen again.
        let shown = w.s.shown();
        let mut w = Walk::new(json!([chest("A", 30.0), chest("B", 100.0), chest("C", 170.0)]), shown);
        w.at(0.0, 20);
        assert_eq!(w.told(), (vec![], vec![]));
        w.signs = vec![(100.0, 0.0, true)];
        w.at(70.0, 3);
        assert_eq!(w.told(), (texts(&["B"]), texts(&["A"])));
        // Opened: its sign is gone. Not while he stands on it, nor at once.
        w.signs.clear();
        w.at(100.0, 20);
        w.at(75.0, 5);
        assert_eq!(w.told().0, texts(&["B"]));
    }
    fn whites() -> Value { json!([("A", 30.0), ("B", 100.0), ("C", 160.0)].map(|(id, x)| json!({ "id": id, "kind": "chest_white", "chart": "surface", "x": x, "y": 0.0 }))) }
    /// What had no sign for the first account was marked for the second one too, and for good.
    #[test]
    fn what_one_account_has_taken_is_nothing_to_another() {
        let read = |empty: &BTreeSet<String>| Signs::read(&json!({ "places": whites() }), &json!({}), &json!(empty));
        let mut w = Walk::new(whites(), json!({}));
        let mut his = His::new(["A".to_string()].into(), Known::read(None));
        let look = |w: &mut Walk, his: &mut His, x: f64| { let px = w.picture(x); for _ in 0..20 { w.now += EVERY_MS; his.look(w.now, (x, 0.0), (106.0, 106.0), PER, 0.0, &px); } };
        // The list of places may come only later: that takes nothing away.
        assert_eq!(his.kept(false).0, json!(["A"]));
        his.places(read);
        assert_eq!(his.fact(), json!({ "left": [], "taken": ["A"] }));
        // Another enters. He sees the sign of B and none at C, before his number is read.
        his.hold();
        w.signs = vec![(100.0, 0.0, true)];
        look(&mut w, &mut his, 130.0);
        assert_eq!(his.fact(), json!({ "left": ["B"], "taken": ["A", "C"] }));
        // Once his number is there, only that is kept for the first one which was his before.
        assert_eq!([true, false].map(|other| his.kept(other).0), [json!(["A"]), json!(["A", "C"])]);
        his.settle(Some((BTreeSet::new(), Known::read(None))));
        assert_eq!((his.fact(), his.kept(false).0), (json!({ "left": ["B"], "taken": ["C"] }), json!(["C"])));
        // Also when the list comes anew.
        his.places(read);
        assert_eq!(his.fact()["taken"], json!(["C"]));
    }
    /// Who has only one account loses nothing; but what follows only if he is the one before has to wait until that is known.
    #[test]
    fn what_was_seen_before_he_was_read_counts_for_him() {
        let mut w = Walk::new(whites(), json!({}));
        let mut his = His::new(BTreeSet::new(), Known::read(None));
        his.places(|_| w.s.clone());
        let look = |w: &mut Walk, his: &mut His, x: f64| { let px = w.picture(x); for _ in 0..20 { w.now += EVERY_MS; his.look(w.now, (x, 0.0), (106.0, 106.0), PER, 0.0, &px); } };
        w.signs = vec![(100.0, 0.0, true)];
        look(&mut w, &mut his, 70.0);
        his.hold();
        look(&mut w, &mut his, 190.0);
        assert_eq!(his.fact()["taken"], json!([]), "he may be another one, with the signs switched off");
        his.settle(None);
        assert_eq!((his.fact()["taken"].clone(), his.kept(false).0), (json!(["C"]), json!(["C"])));
        // Entered once more and never read: that is his if there was never another, else nobody's.
        his.hold();
        w.signs.clear();
        look(&mut w, &mut his, 0.0);
        his.enters(true);
        assert_eq!((his.fact()["taken"].clone(), his.kept(false).0), (json!(["A", "C"]), json!(["A", "C"])));
        his.settle(None);
        his.hold();
        w.signs = vec![(30.0, 0.0, true)];
        look(&mut w, &mut his, 0.0);
        assert_eq!(his.fact()["taken"], json!(["C"]));
        his.enters(false);
        assert_eq!(his.fact()["taken"], json!(["A", "C"]));
    }
    /// Reports 24 and wish 20: he has taken nearly all there is, so of no kind he ever sees two signs.
    #[test]
    fn who_has_taken_nearly_all() {
        let town = || json!([{ "id": "W", "kind": "chest_white", "chart": "surface", "x": 30.0, "y": 0.0 }, { "id": "M", "kind": "MailBox", "chart": "surface", "x": 100.0, "y": 0.0 }, chest("A", 30.0)]);
        let mut w = Walk::new(town(), json!({}));
        w.at(5.0, 20);
        assert_eq!(w.told().1, texts(&[]), "they may be switched off");
        w.signs = vec![(100.0, 0.0, true)];
        w.at(70.0, 3);
        assert_eq!(w.told(), (texts(&["M"]), texts(&["W"])), "of A's kind it is not known");
    }
    /// On one day he sees an empty place, on another one that the game shows its kind.
    #[test]
    fn what_was_empty_is_remembered() {
        let town = || json!([chest("A", 30.0), chest("B", 100.0), chest("C", 170.0), { "id": "G", "kind": "chest_b", "chart": "surface", "x": 30.0, "y": 20.0 }, { "id": "H", "kind": "chest_b", "chart": "surface", "x": 100.0, "y": 20.0 }]);
        let mut w = Walk::new(town(), json!({}));
        w.signs = vec![(100.0, 20.0, true)];
        w.at(75.0, 10);
        w.at(5.0, 20);
        assert_eq!(w.told().1, texts(&[]));
        let (shown, empty) = (w.s.shown(), json!(w.s.empty));
        let mut w = Walk::new(town(), shown);
        w.s = Signs::read(&json!({ "places": town() }), &w.s.shown(), &empty);
        assert_eq!(w.told().1, texts(&[]));
        w.signs = vec![(170.0, 0.0, true), (100.0, 0.0, true)];
        w.at(140.0, 3);
        assert_eq!(w.told(), (texts(&["C"]), vec![]), "one is not enough");
        w.at(75.0, 3);
        assert_eq!(w.told().1, texts(&["A"]), "B had none then, and has one now");
    }
    #[test]
    fn opened_and_walked_away() {
        let known = json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 } });
        let mut w = Walk::new(json!([chest("A", 30.0), chest("B", 60.0)]), known);
        w.signs = vec![(30.0, 0.0, true), (60.0, 0.0, true)];
        w.at(15.0, 3);
        w.at(35.0, 3);
        assert_eq!(w.told(), (texts(&["A", "B"]), vec![]));
        w.signs.remove(0);
        w.at(31.0, 30);
        assert_eq!(w.told().1, texts(&[]));
        w.at(40.0, 7);
        assert_eq!(w.told(), (texts(&["B"]), texts(&["A"])));
        // It was not so after all; and in the dark signs are signs too.
        w.dim = 0.8;
        w.signs.push((30.0, 0.0, true));
        w.at(40.0, 3);
        assert_eq!(w.told(), (texts(&["A", "B"]), vec![]));
    }
    #[test]
    fn whoever_comes_back_sees_it_anew() {
        let mut w = Walk::new(json!([chest("A", 30.0), chest("B", 60.0)]), json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 } }));
        w.signs = vec![(30.0, 0.0, true), (60.0, 0.0, true)];
        w.at(40.0, 3);
        assert_eq!(w.told().0, texts(&["A", "B"]));
        // Out of sight it is no longer told, and what was told as taken still is.
        w.signs.pop();
        w.at(50.0, 3);
        w.at(40.0, 7);
        assert_eq!(w.told(), (texts(&["A"]), texts(&["B"])));
        w.at(140.0, 1);
        assert_eq!(w.told(), (vec![], texts(&["B"])));
        // Back again it takes as many looks as the first time; and without a sign nothing is told, until that is sure.
        w.at(40.0, 2);
        assert_eq!(w.told().0, texts(&[]));
        w.at(40.0, 1);
        assert_eq!(w.told().0, texts(&["A"]));
        w.at(140.0, 1);
        w.signs.clear();
        w.at(40.0, 5);
        assert_eq!(w.told().0, texts(&[]));
    }
    /// Fault 20: the only chest of its kind far and wide.
    #[test]
    fn its_own_sign_is_enough() {
        let town = || json!([chest("A", 30.0), { "id": "G", "kind": "chest_b", "chart": "surface", "x": 60.0, "y": 0.0 }, { "id": "P", "kind": "explore_a", "chart": "surface", "x": 0.0, "y": 0.0 }]);
        let mut w = Walk::new(town(), json!({}));
        w.signs = vec![(60.0, 0.0, true)];
        w.at(45.0, 5);
        w.at(58.0, 5);
        w.signs.clear();
        w.at(58.0, 10);
        assert_eq!(w.told(), (texts(&["G"]), vec![]), "too near to tell");
        w.at(84.0, 7);
        assert_eq!(w.told(), (vec![], texts(&["G"])), "of the others nothing is known");
        // It has a sign after all, and then it is taken again.
        w.signs = vec![(60.0, 0.0, true)];
        w.at(84.0, 3);
        assert_eq!(w.told(), (texts(&["G"]), vec![]));
        // A puzzle, solved, from where its sign can be told to be gone.
        let mut w = Walk::new(town(), json!({}));
        w.signs = vec![(0.0, 0.0, true)];
        w.at(28.0, 5);
        w.signs.clear();
        w.at(5.0, 10);
        w.at(28.0, 10);
        assert_eq!(w.told(), (texts(&["P"]), vec![]));
        w.at(34.0, 7);
        assert_eq!(w.told(), (vec![], texts(&["P"])));
    }
    /// Reports 91 and 92: what was opened long ago counts from 12 m on, also for who has yet to see how near its sign would stay.
    #[test]
    fn what_was_opened_long_ago() {
        let town = json!([{ "id": "W", "kind": "chest_white", "chart": "surface", "x": 0.0, "y": 0.0 }, { "id": "G", "kind": "explore_wallgame", "chart": "surface", "x": -14.0, "y": 0.0 }, { "id": "BC0003", "kind": "chest_white", "chart": "surface", "x": 0.0, "y": 5.0 }, chest("A", 0.0), { "id": "M", "kind": "MailBox", "chart": "surface", "x": 40.0, "y": 0.0 }]);
        let mut w = Walk::new(town, json!({}));
        for p in &mut w.s.places { p.crowded = false; }
        w.signs = vec![(40.0, 0.0, true)];
        w.at(11.0, 8);
        assert_eq!(w.told(), (texts(&["M"]), texts(&["G"])), "too near to the chests");
        w.at(16.2, 7);
        assert_eq!(w.told(), (texts(&["M"]), texts(&["G", "W"])), "neither in a house nor of a kind that is not known");
    }
    /// What was known from another day is said from the start and all along, so that it is never news in the middle of a round.
    #[test]
    fn what_was_kept_is_said_at_the_start() {
        let known = json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 } });
        let all = json!([chest("A", 30.0), chest("B", -30.0), chest("C", 170.0)]);
        assert_eq!(Walk::new(all.clone(), json!({})).s.fact(), json!({ "left": [], "taken": [] }), "a new player");
        let mut w = Walk::new(all.clone(), known.clone());
        w.s = Signs::read(&json!({ "places": all }), &known, &json!(["A"]));
        assert_eq!(w.told(), (vec![], texts(&["A"])));
        w.at(0.0, 20);
        assert_eq!(w.told(), (vec![], texts(&["A"])), "no sign was seen yet, and B may have one");
        w.signs = vec![(-30.0, 0.0, true)];
        w.at(0.0, 20);
        assert_eq!(w.told(), (texts(&["B"]), texts(&["A"])));
        w.signs.push((30.0, 0.0, true));
        w.at(0.0, 20);
        assert_eq!(w.told(), (texts(&["A", "B"]), vec![]), "there after all");
    }
    /// What the log says of a place that he was at and has left.
    #[test]
    fn why_it_is_not_taken() {
        let place = |id: &str, kind: &str, x: f64| json!({ "id": id, "kind": kind, "chart": "surface", "x": x, "y": 0.0 });
        let held = |places: Value, signs: &[(f64, f64, bool)], way: &[(f64, u32)]| {
            let mut w = Walk::new(places, json!({}));
            w.signs = signs.to_vec();
            for &(x, looks) in way { if x < 0.0 { w.signs.clear(); } w.at(x.abs(), looks); }
            w.s.held
        };
        let one = |kind: &str| json!([place("P", kind, 10.0), { "id": "M", "kind": "MailBox", "chart": "surface", "x": 30.0, "y": 20.0 }]);
        let mail = (30.0, 20.0, true);
        // Left with its sign; the second time that says nothing new.
        assert_eq!(held(one("chest_a"), &[(10.0, 0.0, true), mail], &[(24.0, 5), (46.0, 1), (24.0, 9), (46.0, 1)]), ["P not taken: its sign stands; looks: 5 sign, 0 none, 0 none from too near, 0 unclear"]);
        assert_eq!(held(one("chest_a"), &[], &[(24.0, 5), (40.0, 9), (46.0, 1)]), ["P not taken: no sign, but none was seen anywhere since the start; looks: 0 sign, 9 none, 5 none from too near, 0 unclear"]);
        assert_eq!(held(one("chest_a"), &[mail], &[(24.0, 5), (40.0, 9), (46.0, 1)]), ["P not taken: no sign, but chest_a is not known to have any; looks: 0 sign, 9 none, 5 none from too near, 0 unclear"]);
        assert_eq!(held(one("chest_white"), &[mail], &[(24.0, 3), (46.0, 1)]), ["P not taken: no sign, but not for long enough; looks: 0 sign, 3 none, 0 none from too near, 0 unclear"]);
        assert_eq!(held(one("chest_white"), &[mail], &[(24.0, 7), (46.0, 1)]), texts(&[]), "taken");
        // A puzzle solved, and away through the ring from which it counts between two looks.
        assert_eq!(held(one("explore_wallgame"), &[(10.0, 0.0, true)], &[(40.0, 5), (-22.0, 9), (-70.0, 1)]), ["P not taken: no sign, but only from too near to count; looks: 5 sign, 0 none, 9 none from too near, 0 unclear"]);
        // Both signs go at once.
        assert_eq!(held(json!([place("P", "chest_white", 10.0), place("Q", "chest_white", 30.0)]), &[(10.0, 0.0, true), (30.0, 0.0, true)], &[(20.0, 5), (-20.0, 9), (-68.0, 1)])[0], "P not taken: no sign, but they count as switched off since that of P went; looks: 5 sign, 9 none, 0 none from too near, 0 unclear");
        assert_eq!(held(json!([place("P", "chest_a", 10.0), place("Q", "chest_a", 12.0)]), &[(10.0, 0.0, true)], &[(24.0, 5), (46.0, 1)])[0], "P not taken: a sign, but another place is too close to say whose; looks: 5 sign, 0 none, 0 none from too near, 0 unclear");
    }
    #[test]
    fn signs_that_are_switched_off() {
        let known = json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 } });
        let all = || json!([chest("A", 30.0), chest("B", 60.0), chest("C", 170.0), chest("D", 12.0)]);
        // He stands at A, and B goes with it; or he is at none.
        for (from, at) in [(25.0, 41.0), (45.0, 45.0)] {
            let mut w = Walk::new(all(), known.clone());
            w.signs = vec![(30.0, 0.0, true), (60.0, 0.0, true)];
            w.at(from, 5);
            w.at(at, 5);
            assert_eq!(w.told().0, texts(&["A", "B"]));
            w.signs.clear();
            let before = w.told().1;
            w.at(at, 30);
            w.at(150.0, 30);
            assert_eq!(w.told(), (vec![], before), "{at}");
            // On again: what is missing now has been taken.
            w.signs = vec![(60.0, 0.0, true)];
            w.at(40.0, 20);
            assert_eq!(w.told(), (texts(&["B"]), texts(&["A", "D"])), "{at}");
        }
    }
    #[test]
    fn the_minimap_turns_with_him() {
        let known = json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 } });
        let mut w = Walk::new(json!([chest("A", -30.0), chest("B", 30.0)]), known);
        w.signs = vec![(30.0, 0.0, true)];
        for turn in [90.0, 180.0, 202.0] { w.turn = turn; w.at(0.0, 8); assert_eq!(w.told(), (texts(&["B"]), texts(&["A"])), "{turn}"); }
        // East is up: the sign of B is drawn above him.
        let px = |(x, y): (f64, f64)| (x.round(), y.round());
        assert_eq!(px(turned((75.0, 0.0), -90.0)), (0.0, -75.0));
    }
    #[test]
    fn what_a_puzzle_opens() {
        let shown = json!({ "chest_a": { "ids": ["X", "Y"], "near": 25 }, "explore_a": { "ids": ["X", "Y"], "near": 30 } });
        let places = json!([{ "id": "P", "kind": "explore_a", "chart": "surface", "x": 30.0, "y": 0.0, "opens": ["A"] }, { "id": "A", "kind": "chest_a", "chart": "surface", "x": 24.0, "y": 20.0 }, chest("B", -30.0)]);
        let mut w = Walk::new(places, shown);
        w.signs = vec![(30.0, 0.0, true), (-30.0, 0.0, true)];
        w.at(0.0, 20);
        assert_eq!(w.told(), (texts(&["P", "B"]), vec![]));
        // Close to it the sign gives way, and stays away for a while; that is not solved.
        w.signs.remove(0);
        for (x, left) in [(15.0, &["P"][..]), (0.0, &["P", "B"])] { w.at(x, 20); assert_eq!(w.told().0, texts(left)); }
        // Solved: now its chest shows. Whoever comes back sees it. Later that is taken too.
        w.signs.push((24.0, 20.0, true));
        w.at(-10.0, 1);
        w.at(2.0, 8);
        assert_eq!(w.told(), (texts(&["A", "B"]), texts(&["P"])));
        w.signs.pop();
        w.at(2.0, 8);
        assert_eq!(w.told(), (texts(&["B"]), texts(&["A", "P"])));
    }
    #[test]
    fn signs_of_other_things() {
        let shown = json!({ "explore_LostPackage": { "ids": ["X", "Y"], "near": 25 } });
        let mut w = Walk::new(json!([{ "id": "L", "kind": "explore_LostPackage", "chart": "surface", "x": 30.0, "y": 0.0 }, { "id": "G", "kind": "gather_paper", "chart": "surface", "x": -30.0, "y": 0.0 }, chest("C", 60.0), chest("D", 62.0)]), shown);
        // A badge on a package's place, one beside it, one on two chests that stand together.
        w.signs = vec![(30.0, 0.0, true), (-30.0, 0.0, true), (61.0, 0.0, true)];
        w.at(0.0, 20);
        w.at(30.0, 20);
        assert_eq!(w.told(), (vec![], vec![]));
        w.signs[0] = (30.0, 2.6, false);
        w.at(0.0, 20);
        assert_eq!(w.told(), (vec![], vec![]));
        w.signs[0] = (30.0, 0.0, false);
        w.at(0.0, 20);
        assert_eq!(w.told(), (texts(&["L"]), vec![]));
    }

    #[test]
    fn quick_skip_marks_close_non_puzzle_without_cold_start_and_arrow_protects_underfoot() {
        let places = json!([
            chest("UNDER", 0.0),
            chest("CLOSE", 6.4),
            { "id": "IN", "kind": "chest_white", "chart": "surface", "by": "door", "x": 16.0, "y": 0.0 }
        ]);
        let mut w = Walk::new(places, json!({}));
        w.s.set_quick_skip(true);
        w.at(0.0, 2);
        assert_eq!(w.told().1, texts(&[]), "needs 3 frames / 400ms");
        w.at(0.0, 1);
        assert_eq!(w.told().1, texts(&["CLOSE", "IN"]));
    }

    #[test]
    fn quick_skip_marks_already_solved_puzzle_and_chest_close_up() {
        let places = json!([
            { "id": "P", "kind": "explore_grid", "chart": "surface", "x": 18.0, "y": 0.0, "opens": ["A"] },
            { "id": "A", "kind": "Chest_Medium", "chart": "surface", "x": 18.3, "y": 0.0 }
        ]);
        let mut w = Walk::new(places, json!({}));
        w.s.set_quick_skip(true);
        w.at(0.0, 2);
        assert_eq!(w.told().1, texts(&[]));
        w.at(0.0, 1);
        assert_eq!(w.told().1, texts(&["A", "P"]));
    }

    #[test]
    fn quick_skip_marks_finished_puzzle_close_up_without_distance_lock() {
        let places = json!([
            { "id": "P", "kind": "explore_scene", "chart": "surface", "x": 30.0, "y": 0.0, "opens": ["A"] },
            { "id": "A", "kind": "chest_white", "chart": "surface", "x": 24.0, "y": 20.0 }
        ]);
        let mut w = Walk::new(places, json!({}));
        w.s.set_quick_skip(true);
        w.signs = vec![(30.0, 0.0, true)];
        w.at(0.0, 5);
        assert_eq!(w.told().0, texts(&["P"]));
        w.signs.clear();
        w.at(12.0, 2);
        assert_eq!(w.told().1, texts(&[]));
        // P finishes immediately in 3 frames; A waits for its own confirmation after P finishes so a spawning reward chest is not skipped.
        w.at(12.0, 1);
        assert_eq!(w.told().1, texts(&["P"]));
        w.at(12.0, 7);
        assert_eq!(w.told().1, texts(&["A", "P"]));
        w.signs = vec![(30.0, 0.0, true)];
        w.at(0.0, 3);
        assert_eq!(w.told().0, texts(&["P"]));
    }

    #[test]
    fn red_boss_icon_is_recognized_and_protected() {
        let mut px = [90u8, 80, 70, 255].repeat((SIDE * SIDE) as usize);
        let (cx, cy) = (150i32, 106i32);
        for dy in -10i32..=-6 {
            for dx in -4i32..=4 {
                let i = (((cy + dy) * SIDE as i32 + (cx + dx)) * 4) as usize;
                px[i..i + 3].copy_from_slice(&[240, 240, 240]);
            }
        }
        assert_eq!(look(&px, 256, (cx, cy), Sign::Badge, 44.0, false), Look::Unclear);
        assert_eq!(look(&px, 256, (cx, cy), Sign::Badge, 44.0, true), Look::Free);
        assert_eq!(look(&px, 256, (cx, cy), Sign::Card, 44.0, true), Look::Unclear);

        let mut boss_px = [90u8, 80, 70, 255].repeat((SIDE * SIDE) as usize);
        for dy in -9i32..=9 {
            for dx in -9i32..=9 {
                let i = (((cy + dy) * SIDE as i32 + (cx + dx)) * 4) as usize;
                let red_wolf = dx.abs() <= 5 && dy.abs() <= 5;
                boss_px[i..i + 3].copy_from_slice(if red_wolf { &[145, 55, 55] } else { &[235, 235, 235] });
            }
        }
        assert_eq!(look(&boss_px, 256, (cx, cy), Sign::Red, 44.0, false), Look::Sign);
        assert_eq!(look(&boss_px, 256, (cx, cy), Sign::Red, 44.0, true), Look::Sign);
        assert_eq!(look(&boss_px, 256, (cx, cy), Sign::Badge, 44.0, true), Look::Unclear);
    }

    #[test]
    fn quick_skip_grid_stays_left_on_yellow_disc_and_finishes_when_disc_clears() {
        let (cx, cy) = (150i32, 106i32);
        let bare = [147u8, 138, 113, 255].repeat((SIDE * SIDE) as usize);
        assert_eq!(look(&bare, 256, (cx, cy), Sign::Grid, 44.0, true), Look::Free);

        let disc = [138u8, 118, 78, 255].repeat((SIDE * SIDE) as usize);
        assert_eq!(look(&disc, 256, (cx, cy), Sign::Grid, 44.0, true), Look::Disc);
        assert_eq!(look(&disc, 256, (cx, cy), Sign::Badge, 44.0, true), Look::Free);

        let dark_disc = [105u8, 92, 67, 255].repeat((SIDE * SIDE) as usize);
        assert_eq!(look(&dark_disc, 256, (cx, cy), Sign::Grid, 44.0, true), Look::Disc);

        let places = json!([
            { "id": "PG", "kind": "explore_grid", "chart": "surface", "x": 16.0, "y": 0.0, "opens": ["FC"] },
            { "id": "FC", "kind": "Chest_Medium", "chart": "surface", "x": 18.0, "y": 0.0 }
        ]);
        let mut s = Signs::read(&json!({ "places": places }), &Value::Null, &Value::Null);
        s.set_quick_skip(true);
        let mut px_disc = [138u8, 118, 78, 255].repeat((SIDE * SIDE) as usize);
        let mut px_bare = [147u8, 138, 113, 255].repeat((SIDE * SIDE) as usize);
        for img in [&mut px_disc, &mut px_bare] {
            for (x, y) in (100..112).flat_map(|y| (100..112).map(move |x| (x, y))) {
                img[(y * SIDE as usize + x) * 4..][..3].copy_from_slice(&[247, 239, 190]);
            }
        }
        let mut now = 0u64;
        for _ in 0..8 {
            now += EVERY_MS;
            s.look(now, (0.0, 0.0), (106.0, 106.0), PER, 0.0, &px_disc);
        }
        let f = s.fact();
        assert_eq!(f["left"], json!(["PG"]));
        assert_eq!(f["taken"], json!([]));
        for _ in 0..3 {
            now += EVERY_MS;
            s.look(now, (0.0, 0.0), (106.0, 106.0), PER, 0.0, &px_bare);
        }
        assert_eq!(s.fact()["taken"], json!(["PG"]));
        for _ in 0..7 {
            now += EVERY_MS;
            s.look(now, (0.0, 0.0), (106.0, 106.0), PER, 0.0, &px_bare);
        }
        assert_eq!(s.fact()["taken"], json!(["FC", "PG"]));
    }

    #[test]
    fn quick_skip_card_ignores_blue_water_and_far_sunlit_gold() {
        let (cx, cy) = (150i32, 106i32);
        let mut water = [95u8, 102, 112, 255].repeat((SIDE * SIDE) as usize);
        for dy in -3i32..=3 {
            for dx in -2i32..=2 {
                let i = (((cy + dy) * SIDE as i32 + (cx + dx)) * 4) as usize;
                water[i..i + 3].copy_from_slice(&[90, 115, 145]);
            }
        }
        assert_eq!(look(&water, 256, (cx, cy), Sign::Card, 38.0, true), Look::Free);

        let sunlit = [205u8, 185, 150, 255].repeat((SIDE * SIDE) as usize);
        assert_eq!(look(&sunlit, 256, (cx, cy), Sign::Card, 35.0, true), Look::Free);
        assert_eq!(look(&sunlit, 256, (cx, cy), Sign::Card, 15.0, true), Look::Unclear);
        assert_eq!(look(&sunlit, 256, (cx, cy), Sign::Badge, 35.0, true), Look::Free);
        assert_eq!(look(&sunlit, 256, (cx, cy), Sign::Badge, 15.0, true), Look::Unclear);

        // Adjacent black-and-white shop/vortex icon (~34% white, 0% blue) must not block Sign::Badge.
        let mut vortex = [90u8, 90, 95, 255].repeat((SIDE * SIDE) as usize);
        for dy in -6i32..=6 {
            for dx in -6i32..=6 {
                if dx.abs().max(dy.abs()) >= 3 {
                    let i = (((cy + dy) * SIDE as i32 + (cx + dx)) * 4) as usize;
                    vortex[i..i + 3].copy_from_slice(&[240, 240, 240]);
                }
            }
        }
        assert_eq!(look(&vortex, 256, (cx, cy), Sign::Badge, 44.0, true), Look::Free);
    }

    #[test]
    fn quick_skip_switched_off_requires_two_and_preserves_across_his_blank() {
        // Single chest vanishing from >15m must not freeze quick_skip.
        let mut w = Walk::new(json!([chest("FC", 16.8)]), json!({}));
        w.s.set_quick_skip(true);
        w.signs = vec![(16.8, 0.0, true)];
        w.at(0.0, 4);
        assert_eq!(w.told().0, texts(&["FC"]));
        w.signs.clear();
        w.at(0.0, 3);
        assert!(w.s.off.is_none(), "single far vanish in quick_skip must not freeze auto-skip");
        assert_eq!(w.told().1, texts(&["FC"]));

        // Two chests vanishing simultaneously still trips self.off until a sign reappears.
        let mut w = Walk::new(json!([chest("A", 12.0), chest("B", 24.0)]), json!({}));
        w.s.set_quick_skip(true);
        assert!(w.s.blank().quick_skip, "blank() must preserve quick_skip for His");
        w.signs = vec![(12.0, 0.0, true), (24.0, 0.0, true)];
        w.at(0.0, 5);
        assert_eq!(w.told().0, texts(&["A", "B"]));
        w.signs.clear();
        w.at(0.0, 10);
        assert_eq!(w.told().1, texts(&[]), "must pause when signs are switched off");
        w.signs = vec![(24.0, 0.0, true)];
        w.at(0.0, 10);
        assert_eq!(w.told(), (texts(&["B"]), texts(&["A"])));
    }
}
