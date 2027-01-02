//! What the minimap has shown is true of the account that plays, and who that is the host knows only some seconds after the world was entered.
//! What is seen until then is judged twice: as if he were still the one before, and as if nothing were known of him.
use crate::known::Known;
use crate::signs::Signs;
use buoy::json::{Value, json};
use std::collections::BTreeSet;

pub struct His { pub signs: Signs, pub known: Known, since: Option<Since> }
/// `signs`, `known`: what was seen since then, by itself. `before`: how all of the last one was, and `taken` what was said to be.
struct Since { signs: Signs, known: Known, before: (Signs, Known), taken: BTreeSet<String> }

fn ids(signs: &Signs) -> BTreeSet<String> { signs.taken().into_iter().map(String::from).collect() }

impl His {
    /// `empty`: where he had no sign.
    pub fn new(empty: BTreeSet<String>, known: Known) -> His {
        let mut signs = Signs::default();
        signs.add(empty);
        His { signs, known, since: None }
    }
    /// Nobody knows who plays.
    pub fn open(&self) -> bool { self.since.is_some() }
    /// Toggle quick-skip mode on both active and pending account state.
    pub fn set_quick_skip(&mut self, on: bool) {
        self.signs.set_quick_skip(on);
        if let Some(s) = &mut self.since {
            s.signs.set_quick_skip(on);
            s.before.0.set_quick_skip(on);
        }
    }
    /// The list of places came anew: only where there was no sign is still known.
    pub fn places(&mut self, read: impl Fn(&BTreeSet<String>) -> Signs) {
        self.signs = read(self.since.as_ref().map_or(&self.signs.empty, |s| &s.before.0.empty));
        if let Some(s) = &mut self.since {
            let empty = s.signs.empty.clone();
            (s.taken, s.before.0, s.signs) = (ids(&self.signs), self.signs.clone(), self.signs.blank());
            s.signs.add(empty.clone());
            self.signs.add(empty);
        }
    }
    /// The world was entered. `his`: only the one before can have played until now, so what was seen since it was open is his; else it is nobody's.
    pub fn enters(&mut self, his: bool) {
        if his { self.since = None; }
        self.hold();
    }
    /// From now on another may play. What was seen while that was open already is nobody's.
    pub fn hold(&mut self) {
        if let Some(s) = self.since.take() { (self.signs, self.known) = s.before; }
        self.since = Some(Since { signs: self.signs.blank(), known: Known::read(None), taken: ids(&self.signs), before: (self.signs.clone(), self.known.clone()) });
    }
    /// It is known who plays. `other`: what is kept of him, if he is another one than before: where that one had no sign, and which ground he knows.
    pub fn settle(&mut self, other: Option<(BTreeSet<String>, Known)>) {
        let since = self.since.take();
        let Some((empty, known)) = other else { return };
        (self.signs, self.known) = since.map_or_else(|| (self.signs.blank(), Known::read(None)), |s| (s.signs, s.known));
        self.signs.add(empty);
        self.known.add(&known);
    }
    /// See `Signs::look` and `Known::look`: whether either has something new.
    pub fn look(&mut self, now: u64, at: (f64, f64), middle: (f64, f64), sight: f64, turn: f32, px: &[u8]) -> Option<(bool, bool)> {
        let one = |signs: &mut Signs, known: &mut Known| { let new = signs.look(now, at, middle, sight, turn, px)?; Some((new, known.look(now, at, sight, signs.sure()))) };
        let new = one(&mut self.signs, &mut self.known)?;
        let Some(s) = &mut self.since else { return Some(new) };
        let more = one(&mut s.signs, &mut s.known)?;
        // The log has them from the other.
        s.signs.held.clear();
        Some((new.0 || more.0, new.1 || more.1))
    }
    /// As `taken@1`. While it is open who plays, nothing new is said that only follows from what the one before has seen.
    pub fn fact(&self) -> Value {
        let mut fact = self.signs.fact();
        if let Some(s) = &self.since { fact["taken"] = json!(self.signs.taken().into_iter().filter(|i| s.taken.contains(*i)).chain(s.signs.taken()).collect::<BTreeSet<_>>()); }
        fact
    }
    /// What is to be kept: of him who plays, or, while that is open, of the one before if it is he. `other`: another number was read since, so what
    /// was seen from then on is not his.
    pub fn kept(&self, other: bool) -> (Value, &[u8]) {
        let (signs, known) = self.since.as_ref().filter(|_| other).map_or((&self.signs, &self.known), |s| (&s.before.0, &s.before.1));
        (json!(signs.empty), known.bits())
    }
}
