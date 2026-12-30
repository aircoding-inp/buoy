//! Hands a plugin what was collected with a program in another folder; home.rs has put that beside its record. To the plugin it is a file
//! that the player brings in: only what is new in it is added.

use super::*;
use crate::contract;
use crate::home::{EXPORT, Joined};

/// How many were collected before it was handed over; none yet if it was not.
pub(super) type Joins = BTreeMap<String, Option<u64>>;

/// Of `choice@1`: how many are collected, once it is known what there is to collect.
fn collected(page: Option<&String>) -> Option<u64> { let v: Value = serde_json::from_str(page?).ok()?; v["number"][0].as_u64().filter(|_| v["number"][1].as_u64() > Some(0)) }

impl Program {
    pub(super) fn joins(&self, game: &str) -> Joins {
        std::fs::read_dir(self.state(game)).into_iter().flatten().flatten().filter(|f| Joined::read(&f.path()).is_ok_and(|j| j.waits())).map(|f| (f.file_name().to_string_lossy().into_owned(), None)).collect()
    }
    pub(super) fn join(&mut self, h: &Host, o: &mut Open) {
        let (state, mut says) = (self.state(&o.game), vec![]);
        o.joins.retain(|id, before| {
            let mut hub = h.hub();
            let Some(s) = hub.slots.get_mut(id).filter(|s| matches!(s.stage, Stage::Runs) && contract::parts(&s.manifest.interface).is_some_and(|i| i >= (0, 3, 5))) else { *before = None; return true };
            let at = state.join(id);
            let Some(had) = *before else {
                let Some(n) = collected(s.pages.get("choice@1")) else { return true };
                *before = Joined::read(&at).and_then(|j| hub.page(id, "import", &j.file().to_string())).is_ok().then_some(n);
                return true;
            };
            let Some(said) = s.pages.remove("said@1") else { return true };
            let n = collected(s.pages.get("choice@1")).unwrap_or(had).saturating_sub(had);
            let took = n > 0 || Joined::read(&at).is_ok_and(|j| j.taken(s.store.get(EXPORT)));
            self.world.journal.say(|| format!("{}another record of {id} was handed over: {n} more, {said}", if took { "" } else { "! " }));
            // What it does not know what to do with waits for a newer one.
            if !took { return false; }
            // It waits no longer only when the record is on the disk.
            let page = s.store.take();
            let mut done = page.as_ref().map_or(Ok(()), |p| p.write());
            if let (Err(_), Some(p)) = (&done, &page) { hub.write_again(p); }
            if done.is_ok() { done = Joined::read(&at).and_then(|j| j.done(&at)); }
            if let Err(e) = done { hub.report(id, &e); }
            if n > 0 { says.push(format!("并入了原来的 {n} 处收集记录")); }
            false
        });
        for t in says { self.say(t); }
    }
}
