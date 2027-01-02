//! The text of a run goes to our service at the next start, so that what went wrong is found without waiting for a report: `log.txt` with
//! what stands beside it, and the way he went. No picture, nothing of what the leading plugin was told, no record. The switch 发送使用记录
//! is on from the beginning; while it is off nothing goes, and nothing is kept for later.
//!
//! Which run may go stands in its folder, see `Journal::goes`: one that was begun, or went on, while the window had been there to be seen and
//! the switch was on, with nothing but our own plugins. So no run of an older version goes, and none with a plugin by others: what that one
//! writes down nobody has looked at, and which one it is may say who he is.

use super::*;
use crate::commons as all;
use crate::host::safely;
use crate::journal::Past;

/// How long after the start the first goes, and the next after one that has gone.
const START: Duration = Duration::from_secs(5);
const SOON: Duration = Duration::from_secs(2);
/// After the game was in front, without a network, and where a byte costs something.
const QUIET: Duration = Duration::from_secs(60);
/// How often one is tried in a run of the program; then at the next start.
const TRIES: u32 = 3;
/// The most of one run, packed and as it is; the service takes no more. And of a day.
const LARGE: usize = 256 << 10;
const WHOLE: usize = 3 << 20;
const A_DAY: u64 = 1 << 20;

/// What of it stands in `program.json`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Kept {
    off: bool,
    /// Of this installation: by chance, and bound to nothing. Another one each time he turns it on.
    number: String,
    /// A day, and how many bytes went on it.
    day: (u64, u64),
}
pub(super) struct Usage { at: Instant, fails: u32, busy: bool, /// Nothing more goes before the next start.
    over: bool, /// This run never goes.
    not_this: bool }
impl Default for Usage { fn default() -> Usage { Usage { at: Instant::now() + START, fails: 0, busy: false, over: false, not_this: false } } }

/// `is`: nothing, if it is too large, or there is none.
pub struct Went { run: Past, number: String, bytes: u64, is: Option<Result<Value, String>> }

/// All of it, or as much of it as may go: first without the older part of a long log, then without the way.
fn packed(mut text: BTreeMap<&'static str, String>) -> Option<Vec<u8>> {
    for less in ["", "log-before.txt", "route.txt"] {
        text.remove(less);
        let b = serde_json::to_vec(&text).ok().filter(|b| b.len() <= WHOLE && text.contains_key("log.txt"));
        let b = b.and_then(|b| { use std::io::Write; let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::best()); e.write_all(&b).ok()?; e.finish().ok() });
        if let Some(b) = b.filter(|b| b.len() <= LARGE) { return Some(b); }
    }
    None
}

impl Program {
    /// What was chosen last time, and whether this run goes. If the file was broken, what is there now may be from before he turned it off.
    pub(super) fn remember_usage(&mut self) {
        if !self.mended.is_empty() || !self.lies(SETTINGS) { self.kept.usage = Kept { off: true, ..Default::default() }; if self.lies(SETTINGS) { self.keep(); } }
        if self.kept.usage.off { self.world.journal.none_goes(); }
        self.mark_usage();
    }
    fn mark_usage(&self) {
        let u = &self.kept.usage;
        self.world.journal.goes(Some(u.number.as_str()).filter(|n| !n.is_empty() && !u.off && !self.usage.not_this));
    }
    /// The window is there, so he can see the switch: from now on there is something to send.
    pub(super) fn usage_seen(&mut self) {
        if self.kept.usage.off || !self.kept.usage.number.is_empty() || !self.lies(SETTINGS) { return; }
        match seal::random() { Ok(r) => self.kept.usage.number = seal::hex(&r[..16]), Err(e) => return self.world.journal.say(|| format!("! usage: no number: {e}")) }
        self.keep();
        self.mark_usage();
    }
    /// A plugin by others comes into this run.
    pub(super) fn usage_not_this(&mut self) { self.usage.not_this = true; self.mark_usage(); }
    pub(super) fn usage_on(&mut self, on: bool) {
        if on != self.kept.usage.off { return; }
        self.kept.usage = Kept { off: !on, day: self.kept.usage.day, ..Default::default() };
        // What happened while it was off, or before, does not go later.
        self.world.journal.none_goes();
        self.usage.not_this = true;
        if on { self.usage_seen(); } else { self.keep(); }
    }
    pub(super) fn usage_state(&self) -> bool { !self.kept.usage.off }

    /// Sends one that has still to go. Never while he plays.
    pub(super) fn usage_tick(&mut self, plays: bool) {
        let now = Instant::now();
        if plays { self.usage.at = now + QUIET; return; }
        let u = &self.kept.usage;
        if self.usage.over || self.usage.busy || now < self.usage.at || self.commons.busy || u.off || u.number.is_empty() { return; }
        self.usage.at = now + QUIET;
        let Some((to, _)) = self.commons_to() else { return };
        let today = all::clock() / 86_400;
        let sent = if u.day.0 == today { u.day.1 } else { 0 };
        let Some(run) = self.world.journal.past(&u.number).filter(|_| sent < A_DAY) else { self.usage.over = true; return };
        let Some(net) = (self.world.net)().ok().filter(|n| !n.costly()) else { return };
        let (line, number) = (self.line.clone(), u.number.clone());
        self.usage.busy = true;
        std::thread::spawn(move || {
            let mut bytes = 0;
            let is = safely(|| match run.text() {
                Ok(t) => packed(t).map(|b| { bytes = b.len() as u64; all::log(&*net, &to, &number, &run.name, &b) }),
                Err(e) => Some(Err(e)),
            }).unwrap_or_else(|| Some(Err("a mistake of the program".into())));
            line.tell(Msg::Usage(Went { run, number, bytes, is }));
        });
    }
    pub(super) fn usage_went(&mut self, w: Went) {
        self.usage.busy = false;
        self.usage.at = Instant::now() + SOON;
        let (run, journal) = (&w.run.name, self.world.journal.clone());
        match w.is {
            None => { w.run.done(); journal.say(|| format!("online: the log of {run} not sent, it is too large")); }
            Some(Ok(d)) if d["ok"] == 1 => {
                w.run.done();
                journal.say(|| format!("online: the log of {run} sent, {} bytes", w.bytes));
                let today = all::clock() / 86_400;
                let day = &mut self.kept.usage.day;
                *day = (today, w.bytes + if day.0 == today { day.1 } else { 0 });
                self.usage.fails = 0;
                self.keep();
            }
            Some(Ok(d)) => {
                let why = d["why"].as_str().unwrap_or("?");
                // There is no room now, or it is not one that the service takes.
                if all::goes_by(why) { self.usage.over = true; } else { w.run.done(); }
                journal.say(|| format!("online: the log of {run} not taken: {}", journal::id(why)));
            }
            Some(Err(e)) => {
                self.usage.fails += 1;
                // A service that does not know this yet, or wants nothing just now.
                self.usage.over = self.usage.fails >= TRIES || e.starts_with("the server answers 4");
                self.usage.at = Instant::now() + commons::after(self.usage.fails);
                journal.say(|| format!("! online: the log of {run} not sent, {} times: {}", self.usage.fails, journal::unquoted(&e)));
            }
        }
        // He has turned it off meanwhile: that one is there, and no other goes.
        if w.number != self.kept.usage.number { self.usage.fails = 0; }
    }
}
