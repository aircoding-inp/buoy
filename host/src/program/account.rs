//! His account, and through it what he has collected on all his PCs and phones. Nothing waits for it: every device goes on by itself, and when it reaches
//! the service, what was done last of each place holds.

use super::*;
use crate::account::{self, In, SHORT};
use crate::commons as all;
use crate::record::{Meeting, Met, Records};
use super::commons::land;
use crate::host::safely;

/// How often it is asked whether another device has brought something, while he looks at the window and else.
const AGAIN: [Duration; 2] = [Duration::from_secs(10), Duration::from_secs(30)];
/// So long what he does is gathered before it goes.
const GATHER: Duration = Duration::from_secs(5);
/// How far this device's clock may be from the service's: what was done last is told by it.
const ASTRAY: u64 = 180;

#[derive(Default)]
pub(super) struct Account {
    /// What he has asked for is on its way; why the last was not taken; how many were.
    busy: bool, why: String, done: u32,
    /// The words for who forgets his password, until he has seen them.
    spare: Option<String>,
    /// He was signed out from elsewhere.
    out: bool,
    /// What lies there of each game, as it was read or written last, and whether all of it has been read once.
    have: BTreeMap<String, (u64, Meeting)>, read: bool,
    /// Games to look at: something has come, or changed here.
    due: BTreeSet<String>,
    /// Something is asked of the service just now; how often that failed, and when the next is due.
    asks: bool, fails: u32, at: Option<Instant>, met: Option<Instant>,
    /// A game of which he has to say whether both are the same account, with how many here and there; and what he has said.
    which: Option<(String, usize, usize)>, same: BTreeMap<String, bool>,
    /// The clock here is wrong.
    astray: bool,
    /// By a later program.
    later: bool,
    /// Something of his is on its way there.
    writes: bool,
}
/// What the threads bring back. `me`: who asked.
pub enum Told {
    Signed { what: &'static str, is: Result<(Option<In>, Option<String>), String> },
    Kept { me: String, is: Result<Value, String> },
    Wrote { me: String, game: String, all: Box<Meeting>, is: Result<Value, String> },
}

impl Program {
    /// One thing at a time, where it holds up nobody.
    fn ask_there(&self, f: impl FnOnce(&dyn crate::files::Net, &str) -> Told + Send + 'static, or: Told) {
        let (net, to, line) = ((self.world.net)(), self.commons_to(), self.line.clone());
        std::thread::spawn(move || {
            let told = match (net, to) { (Ok(net), Some((to, _))) => safely(|| f(&*net, &to)).unwrap_or(or), _ => or };
            line.tell(Msg::Account(Box::new(told)));
        });
    }
    /// What he does on the page. Nothing of it is written down but what it was.
    pub(super) fn account_order(&mut self, open: &mut Option<Open>, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let what = match t("what").as_str() { "join" => "join", "enter" => "enter", "spare" => "spare", "lock" => "lock", "name" => "name", "leave" => "leave", "same" => "same", "seen" => "seen", _ => return Err("no such order for an account".into()) };
        self.world.journal.say(|| format!("> sign {what}"));
        let me = self.commons.account();
        let (user, name, word) = (t("user").trim().to_ascii_lowercase(), t("name"), t("word"));
        match what {
            // Both are the same account of the game, or not.
            "same" => { if let Some((g, ..)) = self.account.which.take() { self.account.same.insert(g.clone(), v["on"] == true); self.account.due.insert(g); self.account.met = None; } return Ok(()) }
            "seen" => { (self.account.spare, self.account.out) = (None, false); self.account.why.clear(); return Ok(()) }
            "leave" => {
                let Some(me) = me else { return Ok(()) };
                self.ask_there(move |net, to| { let _ = account::leave(net, to, &me); Told::Signed { what: "leave", is: Ok((None, None)) } }, Told::Signed { what: "leave", is: Ok((None, None)) });
                self.signed_out(land(open).map(|o| o.0), "");
                return Ok(());
            }
            _ => {}
        }
        if self.account.busy { return Ok(()); }
        self.account.why = if ["join", "lock", "spare"].contains(&what) && t(if what == "spare" { "new" } else { "word" }).chars().count() < SHORT { "short".into() } else { String::new() };
        // Until all of his is deleted there his number is still the old one.
        if self.commons.goes() { self.account.why = "goes".into(); }
        if !self.account.why.is_empty() { return Ok(()); }
        // Registered is who has a number: the one that he may have by now.
        if !self.numbered() { return Err("硬盘写不进去，登录不了".into()); }
        let number = self.commons.number();
        self.account.busy = true;
        let new = t("new");
        self.ask_there(move |net, to| Told::Signed { what, is: match (what, me) {
            ("join", None) => account::join(net, to, &number, &user, &name, &word).map(|(i, w)| (Some(i), Some(w))),
            ("enter", None) => account::enter(net, to, &user, &word, false).map(|i| (Some(i), None)),
            // He has forgotten it: with the words he comes in, and gives himself another at once.
            ("spare", None) => account::enter(net, to, &user, &word, true).and_then(|i| { let (key, w) = account::lock(net, to, &i, &new)?; Ok((Some(In { key, ..i }), Some(w))) }),
            ("lock", Some(i)) => account::lock(net, to, &i, &word).map(|(key, w)| (Some(In { key, ..i }), Some(w))),
            ("name", Some(i)) => account::call(net, to, &i, &user, &name).map(|i| (Some(i), None)),
            _ => Err("?".into()),
        } }, Told::Signed { what, is: Err("away".into()) });
        Ok(())
    }
    /// Here he is nobody any more. What he has collected stays.
    pub(super) fn signed_out(&mut self, h: Option<&Host>, why: &str) {
        self.commons.leaves();
        self.keep_me();
        self.unsigned(h);
        self.account.out = !why.is_empty();
        self.world.journal.say(|| format!("signed out{}", if why.is_empty() { "" } else { " from elsewhere" }));
    }
    /// Nothing is laid together with other devices.
    pub(super) fn unsigned(&mut self, h: Option<&Host>) {
        self.account = Account { done: self.account.done + 1, ..Account::default() };
        if let Some(h) = h { h.hub().records.sign(None); self.light(h); }
    }
    pub(super) fn account_told(&mut self, open: &mut Option<Open>, told: Told) {
        let now = Instant::now();
        let same = |me: &str, p: &Program| p.commons.account().is_some_and(|i| i.me == me);
        match told {
            Told::Signed { what: "leave", .. } => {}
            Told::Signed { what, is } => {
                self.account.busy = false;
                match is {
                    Ok((Some(i), spare)) => {
                        let name = what == "name";
                        let other = self.commons.signs(i);
                        self.keep_me();
                        if !name { self.account = Account { done: self.account.done, spare, ..Account::default() }; }
                        self.account.done += 1;
                        if other { self.keep_ledgers(); }
                        if let Some((h, _)) = land(open) { self.light(h); }
                        self.world.journal.say(|| format!("signed: {what}"));
                    }
                    Ok(_) => {}
                    Err(why) => { self.world.journal.say(|| format!("! not signed, {what}: {}", journal::id(&why))); self.account.why = why; }
                }
            }
            Told::Kept { me, is } => {
                self.account.asks = false;
                if !same(&me, self) { return; }
                match is {
                    Ok(v) => {
                        if self.account.fails > 0 { self.world.journal.say(|| "the service for the records answers again".into()); }
                        let off = v["now"].as_u64().unwrap_or(0).abs_diff(all::clock()) > ASTRAY;
                        if off && !self.account.astray { self.world.journal.say(|| "! the clock here is not that of the service, so the records are not laid together".into()); }
                        (self.account.astray, self.account.fails) = (off, 0);
                        let Some(vault) = self.commons.account().map(|i| i.vault) else { return };
                        for (g, r) in v["kept"].as_object().into_iter().flatten() {
                            let m = r["body"].as_str().and_then(|b| account::unpacked(&vault, g, b)).and_then(|m| serde_json::from_value::<Meeting>(m).ok());
                            if m.is_none() { self.world.journal.say(|| format!("! the record of {} from the service cannot be opened", journal::id(g))); }
                            else { self.world.journal.say(|| format!("the record of {} is read from the service, number {}", journal::id(g), r["number"])); }
                            // One that is damaged is written anew from what is here.
                            self.account.have.insert(g.clone(), (r["number"].as_u64().unwrap_or(0), m.unwrap_or_default()));
                            self.account.due.insert(g.clone());
                        }
                        let more = v["more"].as_u64().unwrap_or(0) > 0;
                        if !more && !self.account.read {
                            self.account.read = true;
                            // All of them once: on another device he may open a game first that is not open here.
                            let all: Vec<String> = self.all_games().into_iter().map(|g| g.0).filter(|g| Records::any(&self.me_of(g))).collect();
                            self.account.due.extend(all);
                        }
                        self.account.at = Some(if more { now } else { now + AGAIN[usize::from(!self.window)] });
                    }
                    Err(why) => self.not_there(open, &why),
                }
            }
            Told::Wrote { me, game, all, is } => {
                (self.account.asks, self.account.writes) = (false, false);
                if !same(&me, self) { return; }
                match is {
                    Ok(v) => { self.world.journal.say(|| format!("the record of {game} is sent, number {}", v["number"])); self.account.fails = 0; self.account.have.insert(game, (v["number"].as_u64().unwrap_or(0), *all)); }
                    // Another device was faster: that is read first, and then it is laid together again.
                    Err(why) => { self.account.due.insert(game); if why == "old" { self.account.at = Some(now); } else { self.not_there(open, &why); } }
                }
            }
        }
    }
    fn not_there(&mut self, open: &Option<Open>, why: &str) {
        if ["key", "join"].contains(&why) { return self.signed_out(land(open).map(|o| o.0), why); }
        self.account.fails += 1;
        self.account.at = Some(Instant::now() + GATHER * (1 << self.account.fails.min(6)));
        if self.account.fails == 1 { self.world.journal.say(|| format!("! records not laid together: {}", journal::id(why))); }
    }
    fn me_of(&self, game: &str) -> me::Me { me::Me::new(&self.record_at(game)) }

    /// Looks whether there is something to do.
    pub(super) fn account_tick(&mut self, open: Option<&Open>) {
        // Where the service is, the list says: until it is here nothing has failed.
        let Some(me) = self.commons.account().filter(|_| self.commons_to().is_some()) else { return };
        let now = Instant::now();
        let guided = open.is_some_and(|o| o.state == Game::Front);
        if let Some((h, o)) = open.and_then(Open::land) {
            let mut hub = h.hub();
            hub.records.signs(&me.vault);
            if hub.records.stirred { hub.records.stirred = false; self.account.due.insert(o.game.clone()); }
        }
        if self.account.asks || self.account.fails > 0 && self.account.at.is_some_and(|a| now < a) { return; }
        if self.account.read && !self.account.astray && self.account.at.is_none_or(|a| now < a) && self.account.met.is_none_or(|m| now >= m + GATHER) && let Some(g) = self.next_due(open) { return self.meet(open, &me, g); }
        if !(self.window || guided) || self.account.at.is_some_and(|a| now < a) { return; }
        let have: serde_json::Map<String, Value> = self.account.have.iter().map(|(g, h)| (g.clone(), json!(h.0))).collect();
        let first = open.map(|o| o.game.clone()).unwrap_or_default();
        self.account.asks = true;
        let who = me.me.clone();
        self.ask_there(move |net, to| Told::Kept { is: account::one(net, to, &me.me, &me.key, "kept", json!({ "have": have, "first": first })), me: me.me }, Told::Kept { me: who, is: Err("away".into()) });
    }
    /// The open game before the others, and none of which he has to say something first.
    fn next_due(&mut self, open: Option<&Open>) -> Option<String> {
        let wait = self.account.which.as_ref().map(|w| w.0.clone());
        let g = open.map(|o| &o.game).filter(|g| self.account.due.contains(*g)).or_else(|| self.account.due.iter().find(|g| Some(*g) != wait.as_ref())).filter(|g| Some(*g) != wait.as_ref()).cloned()?;
        self.account.due.remove(&g);
        Some(g)
    }
    /// Lays the record of one game together with what lies there, and sends what is new.
    fn meet(&mut self, open: Option<&Open>, me: &In, game: String) {
        let (number, there) = self.account.have.get(&game).cloned().unwrap_or_default();
        let same = self.account.same.get(&game).copied();
        let here = open.is_some_and(|o| o.game == game);
        let is = match open.and_then(Open::land).filter(|_| here) {
            Some((h, _)) => { let mut hub = h.hub(); let r = hub.records.meet(there.clone(), same); if matches!(r, Ok(Met::Done { new: true, .. })) { hub.record_changed(); } r }
            // Open, and nothing that collects is in it yet: it comes by itself.
            None if here => return,
            None if !Records::any(&self.me_of(&game)) => return,
            None => Records::open(self.me_of(&game)).and_then(|(mut r, _)| { r.signs(&me.vault); r.meet(there.clone(), same) }),
        };
        self.account.met = Some(Instant::now());
        match is {
            Ok(Met::Ask(h, t)) => self.account.which = Some((game, h, t)),
            Ok(Met::Done { new, all }) => {
                if new { self.world.journal.say(|| format!("what another device has collected in {game} is here")); }
                if all == there { return; }
                let body = match account::packed(&me.vault, &game, &json!(all)) { Ok(b) => b, Err(e) => return self.world.journal.say(|| format!("! the record of {game} not closed: {e}")) };
                (self.account.asks, self.account.writes) = (true, true);
                let (me, who, game_, all_) = (me.clone(), me.me.clone(), game.clone(), all.clone());
                self.ask_there(move |net, to| Told::Wrote { is: account::one(net, to, &me.me, &me.key, "keep", json!({ "game": game, "was": number, "body": body })), me: me.me, game, all: Box::new(all) }, Told::Wrote { me: who, game: game_, all: Box::new(all_), is: Err("away".into()) });
            }
            Err(e) => { self.account.later |= e == crate::record::LATER; self.world.journal.say(|| format!("! the record of {game} not laid together: {}", journal::unquoted(&e))); }
        }
    }
    pub(super) fn account_state(&self) -> Value {
        let (a, me) = (&self.account, self.commons.account());
        let games = self.all_games();
        let name = |g: &str| games.iter().find(|x| x.0 == g).map(|x| x.1.clone()).unwrap_or_default();
        json!({ "in": me.is_some(), "user": me.as_ref().map(|m| m.user.clone()), "until": me.map(|m| m.until), "busy": a.busy, "why": a.why, "done": a.done, "spare": a.spare, "out": a.out, "alike": a.fails == 0 && a.read && !a.writes && a.due.is_empty(),
            "astray": a.astray, "later": a.later, "away": a.fails > 1, "which": a.which.as_ref().map(|(g, h, t)| json!({ "game": name(g), "here": h, "there": t })) })
    }
}
