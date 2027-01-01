//! What came of the questions to servers, for the log: summed up for each server, never with an address, which may say what the player
//! looks at or hold his key.

use crate::files::{Answer, Net, Part};
use crate::journal::{self, Journal};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// From the first question on until it is told what came of it and of all that followed.
const EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Sum { came: BTreeMap<String, u32>, good: bool, bytes: u64, ms: u64, most: u64 }
#[derive(Default)]
struct Sums { since: Option<Instant>, of: BTreeMap<String, Sum>, /// Where others send on to, and who does: how that is called is part of an answer.
    led: BTreeMap<String, String> }
#[derive(Clone, Default)]
pub struct Traffic(Arc<Mutex<Sums>>);

/// The server in an address.
pub fn server(url: &str) -> &str { url.split_once("://").map_or(url, |u| u.1).split(['/', '?', '#']).next().unwrap_or_default() }

impl Traffic {
    pub fn counted(&self, of: Box<dyn Net>) -> Box<dyn Net> { Box::new(Counted { of, sums: self.clone() }) }
    fn sums(&self) -> MutexGuard<'_, Sums> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    fn add(&self, url: &str, begun: Instant, came: Result<String, &String>, bytes: u64) {
        if came.as_ref().is_err_and(|e| *e == "stopped") { return; }
        let ms = begun.elapsed().as_millis() as u64;
        let mut all = self.sums();
        all.since.get_or_insert(begun);
        let at = server(url);
        let at = all.led.get(at).map_or_else(|| at.to_string(), |by| format!("{by} elsewhere"));
        let s = all.of.entry(at).or_default();
        s.good |= came.as_ref().is_ok_and(|c| !c.starts_with(['4', '5']));
        // A mistake may quote the address.
        let came = came.unwrap_or_else(|e| journal::unquoted(e).split_whitespace().filter(|w| !w.contains(['/', '?', '='])).collect::<Vec<_>>().join(" ").chars().take(80).collect());
        *s.came.entry(came).or_default() += 1;
        (s.bytes, s.ms, s.most) = (s.bytes + bytes, s.ms + ms, s.most.max(ms));
    }
    fn leads(&self, by: &str, to: Option<&String>) {
        if let Some(to) = to && server(to) != server(by) { let mut all = self.sums(); let by = all.led.get(server(by)).cloned().unwrap_or_else(|| server(by).into()); all.led.insert(server(to).into(), by); }
    }
    /// `over`: also what came of it just now.
    pub fn tell(&self, j: &Journal, over: bool) {
        let mut all = self.sums();
        if all.since.is_none_or(|t| !over && t.elapsed() < EVERY) { return; }
        all.since = None;
        for (at, s) in std::mem::take(&mut all.of) {
            let n: u32 = s.came.values().sum();
            let came: Vec<String> = s.came.iter().map(|(what, n)| if *n == 1 { what.clone() } else { format!("{what} x {n}") }).collect();
            j.say(|| format!("{}net {at}: {}; {:.1} MB, {} ms each, {} ms at most", if s.good { "" } else { "! " }, came.join(", "), s.bytes as f64 / (1u64 << 20) as f64, s.ms / n as u64, s.most));
        }
    }
}

struct Counted { of: Box<dyn Net>, sums: Traffic }
impl Counted {
    fn whole(&self, url: &str, ask: impl FnOnce(&dyn Net) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
        let begun = Instant::now();
        let r = ask(&*self.of);
        self.sums.add(url, begun, r.as_ref().map(|_| "good".into()), r.as_ref().map_or(0, |b| b.len() as u64));
        r
    }
    fn answer(&self, url: &str, ask: impl FnOnce(&dyn Net) -> Result<Answer, String>) -> Result<Answer, String> {
        let begun = Instant::now();
        let r = ask(&*self.of);
        self.sums.add(url, begun, r.as_ref().map(|a| a.status.to_string()), r.as_ref().map_or(0, |a| a.body.len() as u64));
        if let Ok(a) = &r { self.sums.leads(url, a.to.as_ref()); }
        r
    }
}
impl Net for Counted {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.whole(url, |n| n.get(url, so_far)) }
    fn rest(&self, url: &str, have: &mut Part, patient: bool, goes: &mut dyn FnMut(&Part) -> bool) -> Result<(), String> {
        let (begun, before) = (Instant::now(), have.bytes.len());
        let r = self.of.rest(url, have, patient, goes);
        self.sums.add(url, begun, r.as_ref().map(|_| "good".into()), have.bytes.len().saturating_sub(before) as u64);
        r
    }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.whole(url, |n| n.post(url, body)) }
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { self.whole(url, |n| n.named(url, body)) }
    fn costly(&self) -> bool { self.of.costly() }
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> {
        let begun = Instant::now();
        let r = self.of.lead(url);
        self.sums.add(url, begun, r.as_ref().map(|a| a.0.to_string()), 0);
        if let Ok(a) = &r { self.sums.leads(url, a.1.as_ref()); }
        r
    }
    fn any(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Answer, String> { self.answer(url, |n| n.any(url, so_far)) }
    fn tell(&self, url: &str, body: &str) -> Result<Answer, String> { self.answer(url, |n| n.tell(url, body)) }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> {
        let begun = Instant::now();
        let r = self.of.send(url, zip, ticket, so_far);
        self.sums.add(url, begun, r.as_ref().map(|a| a.0.to_string()), if r.is_ok() { zip.len() as u64 } else { 0 });
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Says;
    impl Net for Says {
        fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { if url.contains("lacks") { Err(format!("{url}: the server answers 404")) } else if url.contains("gone") { Err("the server does not answer".into()) } else { Ok(vec![0; 1 << 20]) } }
        fn any(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Answer, String> { Ok(Answer { status: 302, to: Some("https://cdn.test/file?sig=KEY".into()), body: vec![] }) }
    }

    /// Which server failed and how often has to be seen, and nothing of what it was asked for.
    #[test]
    fn only_servers_are_named() {
        let f = std::env::temp_dir().join(format!("buoy-traffic-{}", std::process::id()));
        let j = Journal::begin(&f, std::path::Path::new("D:\\Buoy")).unwrap();
        let t = Traffic::default();
        let n = t.counted(Box::new(Says));
        for u in ["https://a.test/KEY/1", "https://a.test/KEY/2", "https://a.test/gone", "https://b.test/lacks?cdk=KEY", "https://b.test/lacks?cdk=KEY"] { let _ = n.get(u, &mut |_| ()); }
        let to = n.any("https://c.test/?cdk=KEY", &mut |_| ()).unwrap().to.unwrap();
        n.get(&to, &mut |_| ()).unwrap();
        t.tell(&j, false);
        j.flush();
        let log = || std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
        assert!(!log().contains("net a.test"), "not with every question");
        t.tell(&j, true);
        j.flush();
        let log = log();
        for has in [" net a.test: good x 2, the server does not answer; 2.0 MB, ", " ! net b.test: the server answers 404 x 2; 0.0 MB, ", " net c.test: 302; ", " net c.test elsewhere: good; 1.0 MB, "] { assert!(log.contains(has), "{has}: {log}"); }
        assert!(!log.contains("KEY") && !log.contains("cdn.test"), "{log}");
        j.end();
        let _ = std::fs::remove_dir_all(f);
    }
}
