//! The player's key for Mirror 酱 and the line he has chosen for the program. The key never goes to the page or into the log: what both
//! learn is whether it is good and when it ends.

use super::*;
use crate::mirror::{self, Fault, Key, Kind};
use crate::shop::Task;

/// `mirror.json`. `key`: locked, in hex.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Written { on: bool, key: String, good: bool, until: Option<u64>, bad: Option<Kind> }

#[derive(Default)]
pub(super) struct Mirror {
    /// He has chosen it.
    on: bool,
    key: Option<Key>,
    /// What they have said of the key: that it is good and when it ends, or what is wrong with it. Neither: nobody could be asked yet.
    good: bool,
    until: Option<u64>,
    bad: Option<Kind>,
    checks: bool,
    /// Why it could not be looked at the last time.
    not: Option<Kind>,
    /// The program comes over this line, or came over it when it failed; and why it failed.
    pub(super) brings: bool,
    pub(super) fault: Option<Kind>,
}
impl Mirror {
    fn is(&self) -> &'static str {
        match (&self.key, self.bad) { (None, _) => "none", (_, Some(Kind::Expired)) => "expired", (_, Some(_)) => "wrong", _ if self.until.is_some_and(|u| u <= now_ms()) => "expired", _ if self.good => "good", _ => "kept" }
    }
    /// The key, if the program is to come over this line.
    pub(super) fn takes(&self) -> Option<&Key> { self.key.as_ref().filter(|_| self.on && matches!(self.is(), "good" | "kept")) }
    /// What they have said of this key; of one that was given up meanwhile it is of no use.
    pub(super) fn hears(&mut self, key: &Key, got: Result<Option<u64>, Kind>) -> bool {
        if self.key.as_ref() != Some(key) { return false; }
        self.not = None;
        match got {
            Ok(until) => (self.good, self.until, self.bad) = (true, until, None),
            Err(k) if k.of_key() => (self.good, self.until, self.bad) = (false, None, Some(k)),
            Err(k) => self.not = Some(k),
        }
        true
    }
}

impl Program {
    fn mirror_file(&self) -> PathBuf { self.world.data.join("mirror.json") }
    pub(super) fn remember_mirror(&mut self) {
        let Some(w) = std::fs::read(self.mirror_file()).ok().and_then(|b| serde_json::from_slice::<Written>(&b).ok()) else { return };
        // Locked on another PC or by another player it is none.
        let key = seal::unhex(&w.key).filter(|k| !k.is_empty()).and_then(|k| crate::machine::unlock(&k)).and_then(|k| Key::read(std::str::from_utf8(&k).ok()?));
        self.mirror = Mirror { on: w.on, good: key.is_some() && w.good, until: w.until.filter(|_| key.is_some()), bad: w.bad.filter(|_| key.is_some()), key, ..Default::default() };
    }
    fn keep_mirror(&mut self) -> Result<(), String> {
        let m = &self.mirror;
        let key = m.key.as_ref().map(|k| crate::machine::lock(k.bare().as_bytes())).transpose().map_err(|e| self.unkept("the key of Mirror, which could not be locked,", e))?;
        let w = Written { on: m.on, key: seal::hex(&key.unwrap_or_default()), good: m.good, until: m.until, bad: m.bad };
        serde_json::to_vec(&w).map_err(|e| e.to_string()).and_then(|b| files::put(&self.mirror_file(), &b)).map_err(|e| self.unsaved("mirror.json", e))
    }
    pub(super) fn mirror_order(&mut self, v: &Value) -> Result<(), String> {
        match v["do"].as_str() {
            Some("line") => self.mirror.on = v["how"] == "mirror",
            Some("cdk") => {
                let text = v["cdk"].as_str().unwrap_or_default();
                let key = if text.trim().is_empty() { None } else { Some(Key::read(text).ok_or("CDK 格式不对")?) };
                self.mirror = Mirror { on: self.mirror.on, brings: self.mirror.brings, key, ..Default::default() };
            }
            _ => return self.check_key(),
        }
        self.forget_failure();
        self.keep_mirror()?;
        if v["do"] == "cdk" { self.check_key() } else { Ok(()) }
    }
    fn check_key(&mut self) -> Result<(), String> {
        let Some(key) = self.mirror.key.clone().filter(|_| !self.mirror.checks) else { return Ok(()) };
        let (net, line, phone) = ((self.world.net)()?, self.line.clone(), self.world.phone);
        self.mirror.checks = true;
        std::thread::spawn(move || {
            let got = crate::host::safely(|| mirror::ask(&*net, &key, phone)).unwrap_or_else(|| Err(mirror::fault(Kind::Server, "a mistake of the program"))).map(|f| f.until);
            line.tell(Msg::Shop(News::Mirror { key, got, renews: false }));
        });
        Ok(())
    }
    /// From the thread that looks at the key, or from the one that fetches.
    pub(super) fn mirror_said(&mut self, key: &Key, got: Result<Option<u64>, Fault>, renews: bool) -> Result<(), String> {
        let got = got.map_err(|f| f.kind);
        if renews && let Err(k) = got { self.mirror.fault = Some(k); self.failed_program(k.say()); }
        // That this file did not come says nothing of the key.
        if renews && got.is_err_and(|k| !k.of_key()) || !self.mirror.hears(key, got) { return Ok(()); }
        if !renews { self.mirror.checks = false; }
        self.keep_mirror()
    }
    /// What fetches the program over the line that was chosen for this once.
    pub(super) fn bring(&self, package: crate::shop::Package, have: PathBuf, to: PathBuf) -> Task {
        match self.mirror.takes().filter(|_| self.mirror.brings) { Some(key) => Task::Mirror { key: key.clone(), phone: self.world.phone, package, have, to }, None => Task::Get { what: String::new(), package, have, to } }
    }
    pub(super) fn mirror_state(&self) -> Value {
        let m = &self.mirror;
        let is = m.is();
        json!({ "on": m.on, "cdk": is, "until": m.until, "checks": m.checks, "why": m.bad.or(m.not).or((is == "expired").then_some(Kind::Expired)).map(Kind::say), "buy": mirror::BUY })
    }
}
