//! A run of the log gone through once more: the plugin that leads is put where the player was, by his track, and is told what it was
//! told then, by hub/told.rs. Where it now leads him elsewhere, the log says why it did not then.
//!
//! He walks as he did, whatever he would do if he were led elsewhere: after the first difference the later ones may only follow from it.

use crate::files::Net;
use crate::host::{Host, Source};
use crate::hub::{Game, Options, told::changed};
use crate::journal::{self, own};
use crate::maps;
use crate::picture::{Picture, Rect};
use crate::store::{Store, sum};
use crate::words::{For, OF_THE_HOST};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Another target for a shorter time is the same decision made a moment sooner or later.
const LONG: u64 = 3000;
/// How often it is looked where he is led.
const LOOK: u64 = 200;

/// The game's window without a picture: what is seen in it stands in the facts.
struct Blank(Arc<Mutex<Game>>);
impl Source for Blank {
    fn game(&mut self, _: u64) -> (Game, (u32, u32)) { (*self.0.lock().unwrap_or_else(|e| e.into_inner()), (1920, 1080)) }
    fn take(&mut self, _: u64, parts: &[Rect]) -> Option<Vec<Picture>> { Some(parts.iter().map(|r| Picture { at: *r, px: vec![0; r.w as usize * r.h as usize * 4] }).collect()) }
}
struct Nothing;
impl Net for Nothing { fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err("a replay fetches nothing".into()) } }
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

struct Told { at: u64, word: String, what: Value }
enum Step { Told(Told), At(Value), Gone }

/// A file of a run, packed or not.
fn text(run: &Path, name: &str) -> Option<String> { [name.to_string(), format!("{name}.gz")].iter().find_map(|n| journal::read(&run.join(n)).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()) }
fn told(run: &Path) -> Result<Vec<Told>, String> {
    let all: Vec<Told> = text(run, "told.jsonl").unwrap_or_default().lines().filter_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        if v[0] == "full" { return Some(Told { at: 0, word: "full".into(), what: Value::Null }) }
        Some(Told { at: v[0].as_u64()?, word: v[1].as_str()?.into(), what: v[2].clone() })
    }).collect();
    if all.first().is_none_or(|t| t.word != "begin") { return Err(format!("{}: no told.jsonl that begins with a plugin: nobody was led in this run, or the program is older than 0.4.0", run.display())) }
    Ok(all)
}
/// The plugin that led.
pub fn who(run: &Path) -> Result<String, String> {
    let all = told(run)?;
    all[0].what["plugin"].as_str().filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).map(String::from).ok_or(format!("{}: which plugin led is not said", run.display()))
}

/// Where he was, and where he was led.
fn track(text: &str, steps: &mut Vec<(u64, Step)>, led: &mut Vec<(u64, Option<String>)>) {
    let mut lines = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    let Some(begun) = lines.next().and_then(|h| h["at"].as_u64()) else { return };
    let (mut chart, mut floor, mut or) = (Value::Null, json!(""), json!([]));
    for v in lines {
        let at = |t: &Value| begun + t.as_u64().unwrap_or(0) * 100;
        if v.get("leg").is_some() { (chart, floor) = (v["chart"].clone(), json!("")); }
        else if let Some(f) = v.get("floor") { floor = f.clone(); }
        else if let Some(o) = v.get("or") { or = o.clone(); }
        else if let Some(t) = v.get("gone") { steps.push((at(t), Step::Gone)); }
        else if let Some(to) = v.get("to") { led.push((at(&v["t"]), to.as_str().map(String::from))); }
        else if v.is_array() {
            // Where he looked is not in the track, and no way depends on it.
            let mut p = json!({ "chart": chart, "floor": floor, "or": or, "x": v[1], "y": v[2], "turn": 0, "sure": v[4].as_f64().unwrap_or(1.0) });
            if !v[3].is_null() { p["z"] = v[3].clone(); }
            steps.push((at(&v[0]), Step::At(p)));
        }
    }
}

/// The game's folder, only read, and what of it the run is about.
struct Places { state: PathBuf, own: PathBuf, back: HashMap<String, String>, said: Vec<String> }
impl Places {
    /// The file that a fact names, as it is now.
    fn file(&self, by: &str, name: &str) -> Result<Vec<u8>, String> {
        if let Some(p) = maps::made(&self.state, name) { return std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display())) }
        // The program may be at work on it, and whoever opens a store mends it.
        let (at, copy) = (self.state.join(by), self.own.join("copy"));
        let from = at.join("store.bin");
        let _ = std::fs::remove_dir_all(&copy);
        for f in crate::store::files(&from) {
            let to = copy.join(f.strip_prefix(&at).map_err(|e| e.to_string())?);
            to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(&f, &to)).map_err(|e| format!("{}: {e}", f.display()))?;
        }
        Store::open(copy.join("store.bin"))?.0.get(name).cloned().ok_or_else(|| format!("{}: nothing with the name {name}", from.display()))
    }
    /// The ids as they are, where the log has only what stands for them.
    fn real(&self, v: Value) -> Value {
        let is = |s: String| self.back.get(&s).cloned().unwrap_or(s);
        match v {
            Value::String(s) => is(s).into(),
            Value::Array(l) => l.into_iter().map(|v| self.real(v)).collect(),
            Value::Object(o) => o.into_iter().map(|(k, v)| (is(k), self.real(v))).collect(),
            v => v,
        }
    }
    /// The fact as the plugin that stands for all others can publish it, with the file in that one's store.
    fn publish(&mut self, host: &Host, name: &str, mut v: Value) {
        let mut hub = host.hub();
        if ["places@1", "ways@1"].contains(&name) && let Some(file) = v["file"].as_str().map(String::from) {
            let by = v["by"].as_str().unwrap_or_default().to_string();
            match self.file(&by, &file) {
                Ok(b) => {
                    if name == "places@1" {
                        if let Some(s) = v["sum"].as_str().filter(|s| !s.is_empty()) && *s != format!("{:016x}", sum(&b)) { self.said.push(format!("the places are others than then: version {}", v["version"].as_str().unwrap_or("?"))); }
                        let all: Value = serde_json::from_slice(&b).unwrap_or_default();
                        for id in ["places", "areas", "kinds", "charts"].iter().flat_map(|l| all[*l].as_array().into_iter().flatten()).filter_map(|p| p["id"].as_str()) { let o = own(id); if o != id { self.back.insert(o, id.into()); } }
                    }
                    let to = format!("{}.json", name.trim_end_matches("@1"));
                    if let Some(s) = hub.slots.get_mut(STANDS) && let Err(e) = s.store.set(&to, Some(&b)) { self.said.push(e); }
                    v["file"] = to.into();
                }
                Err(e) => { self.said.push(format!("{name}: {e}")); return }
            }
            if let Some(o) = v.as_object_mut() { o.remove("by"); o.remove("sum"); }
        }
        let v = self.real(v);
        if let Err(e) = hub.publish(STANDS, name, Some(v.to_string()).filter(|_| !v.is_null()), false) { self.said.push(format!("{name}: {e}")); }
    }
}
/// The plugin that gives all facts here.
const STANDS: &str = "play";

/// `state`: the game's folder; `plugin`: with its plugin.wasm. What came of it, for people.
pub fn replay(run: &Path, state: Option<&Path>, plugin: &Path) -> Result<String, String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let told = told(run)?;
    let (id, first) = (who(run)?, &told[0].what);
    let game = first["game"].as_str().filter(|g| !g.is_empty()).unwrap_or("game").to_string();
    let ahead = first["ahead"].as_i64().unwrap_or(0);
    let state = match state { Some(s) => s.to_path_buf(), None => run.join("../../games").join(&game) };
    if !state.is_dir() { return Err(format!("{}: no such folder; --state says where the game's is", state.display())) }
    let begin = told[0].at;

    let (mut steps, mut then) = (vec![], vec![]);
    let mine = journal::tracks(run);
    let sent = (0..).map(|i| run.join(if i == 0 { "track.jsonl".into() } else { format!("track-{i}.jsonl") })).take_while(|p| p.is_file());
    let all: Vec<PathBuf> = if mine.is_empty() { sent.collect() } else { mine };
    for f in all { track(&String::from_utf8_lossy(&std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?), &mut steps, &mut then); }
    if steps.is_empty() { return Err(format!("{}: no track of this run, so nobody knows where he was", run.display())) }
    let full = told.iter().any(|t| t.word == "full");
    let names: BTreeSet<String> = told.iter().filter(|t| t.word == "fact").filter_map(|t| t.what[0].as_str()).chain(told.iter().filter(|t| t.word == "begin").flat_map(|t| t.what["facts"].as_object().into_iter().flatten().map(|f| f.0.as_str()))).chain(["position@1"]).filter(|n| !OF_THE_HOST.contains(n)).map(String::from).collect();
    let last = told.iter().map(|t| t.at).max().unwrap_or(begin);
    let version = first["version"].as_str().unwrap_or("?").to_string();
    steps.extend(told.into_iter().filter(|t| t.word != "full").map(|t| (t.at, Step::Told(t))));
    steps.sort_by_key(|s| s.0);
    then.sort_by_key(|t| t.0);
    let end = if full { last } else { steps.last().map_or(begin, |s| s.0) + LOOK };

    let folder = Folder(std::env::temp_dir().join(format!("buoy-replay-{}-{}", std::process::id(), N.fetch_add(1, Relaxed))));
    let mut places = Places { state, own: folder.0.clone(), back: HashMap::new(), said: vec![] };
    let window = Arc::new(Mutex::new(Game::Front));
    let options = Options { who: For::Developer, state: folder.0.join("games").join(&game), every_ms: 100, agreed: BTreeSet::new(), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
    let mut host = Host::new(options, Box::new(Blank(window.clone())), Box::new(Nothing), Some(begin))?;
    // What the plugin itself puts into its log.
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let (to, mark) = (lines.clone(), format!(" {id:<10}   log "));
    host.hub().trace = Some(Box::new(move |l| if let Some(at) = l.find(&mark) { to.lock().unwrap_or_else(|e| e.into_inner()).push(l[at + mark.len()..].to_string()); }));
    let v = crate::contract::version();
    host.puppet(&format!("id = \"{STANDS}\"\nname = \"{STANDS}\"\nversion = \"0\"\ninterface = \"{}.{}\"\ngives = {:?}", v.0, v.1, names.iter().collect::<Vec<_>>()), Path::new("."))?;

    let (mut now, mut facts): (Vec<(u64, Option<String>)>, BTreeMap<String, Value>) = (vec![], BTreeMap::new());
    let mut why: Vec<(u64, String)> = vec![];
    let mut look = |host: &Host| {
        let hub = host.hub();
        let to = hub.facts.get("led@1").and_then(|f| serde_json::from_str::<Value>(&f.payload).ok()).and_then(|v| Some(v["to"].as_str()?.to_string()));
        if now.last().map_or(&None, |n| &n.1) != &to { now.push((hub.now, to)); }
        let new = std::mem::take(&mut *lines.lock().unwrap_or_else(|e| e.into_inner()));
        why.extend(new.into_iter().map(|l| (hub.now, l)));
    };
    let mut version_now = String::new();
    for (at, step) in steps {
        if at > end { break }
        while host.hub().now < at { let rest = at - host.hub().now; host.step(rest.min(LOOK)); look(&host); }
        let t = match step {
            Step::At(p) => { places.publish(&host, "position@1", p); continue }
            Step::Gone => { places.publish(&host, "position@1", Value::Null); continue }
            Step::Told(t) => t,
        };
        let w = t.what;
        match t.word.as_str() {
            "begin" => {
                host.remove(&id);
                facts = w["facts"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
                // The places first: they say what the ids stand for.
                let mut all: Vec<_> = facts.clone().into_iter().collect();
                all.sort_by_key(|f| f.0 != "places@1");
                for (n, v) in all { places.publish(&host, &n, v); }
                record(&host, &places.real(w["record"].clone()))?;
                set(&window, &w["state"]);
                for s in w["open"].as_array().into_iter().flatten().filter_map(Value::as_str) { host.hub().fix_screen(s, Some(true)); }
                let me = host.add(plugin)?;
                if *me.id != *id { return Err(format!("{}: this is {}, and {id} led then", plugin.display(), me.id)) }
                let mut hub = host.hub();
                version_now = hub.slots.get(&id).map(|s| s.manifest.version.clone()).unwrap_or_default();
                if let Some(s) = hub.slot(&me) { for (k, v) in places.real(w["store"].clone()).as_object().into_iter().flatten() { s.store.set(k, Some(v.to_string().as_bytes()))?; } }
                // One that it no longer has says nothing now.
                for (k, v) in w["settings"].as_object().into_iter().flatten() { let _ = hub.set_setting(&id, k, v.as_str().unwrap_or_default()); }
            }
            "fact" => if let Some(n) = w[0].as_str() {
                let new = changed(facts.get(n).unwrap_or(&Value::Null), &w[1]);
                facts.insert(n.into(), new.clone());
                places.publish(&host, n, new);
            },
            "record" => { record(&host, &places.real(w))?; host.hub().record_changed(); }
            "game" => set(&window, &w),
            "screen" => host.hub().fix_screen(w[0].as_str().unwrap_or_default(), Some(w[1] == true)),
            "key" => { host.step(1); note(&mut places.said, host.hub().key(&id, w.as_str().unwrap_or_default())); }
            "page" => { host.step(1); let v = places.real(w[1].clone()).to_string(); note(&mut places.said, host.hub().page(&id, w[0].as_str().unwrap_or_default(), &v)); }
            "setting" => note(&mut places.said, host.hub().set_setting(&id, w[0].as_str().unwrap_or_default(), w[1].as_str().unwrap_or_default())),
            _ => {}
        }
    }
    while host.hub().now < end { host.step(LOOK); look(&host); }
    if let Some(crate::hub::Stage::Stopped(e)) = host.hub().slots.get(&id).map(|s| &s.stage) { places.said.push(format!("{id} was stopped: {e}")); }
    drop(host);

    // ---- what is another now
    let log = [text(run, "log-before.txt"), text(run, "log.txt")].into_iter().flatten().collect::<String>();
    let before: Vec<(&str, &str)> = log.lines().filter_map(|l| Some((l.get(..18)?, l.get(19..)?.strip_prefix(&format!("{id:<8} "))?))).collect();
    let time = |at: u64| journal::stamp(ahead, at);
    let apart = differ(&then, &now, begin, end);
    let long: u64 = apart.iter().map(|d| d.to - d.from).sum();
    let targets = |all: &[(u64, Option<String>)]| all.iter().filter(|t| t.1.is_some() && t.0 <= end).count();
    let mut out = format!("{game}, {id} {version} then and {version_now} now: {:.0} s, led {} times then and {} now, to the same place for {:.1} % of the time", (end - begin) as f64 / 1000.0, targets(&then), targets(&now), 100.0 - long as f64 * 100.0 / (end - begin).max(1) as f64);
    if full { out += "\nwhat was told is not whole: this is the part of the run that is"; }
    places.said.dedup();
    for s in &places.said { out += &format!("\n! {s}"); }
    let name = |t: &Option<String>| t.as_deref().map_or("nowhere".into(), own);
    for d in &apart {
        out += &format!("\n{} for {:.0} s: then {}, now {}", &time(d.from)[6..14], (d.to - d.from) as f64 / 1000.0, name(&d.then), name(&d.now));
        // A target is told of a moment after it became one.
        let until = time(d.from + 1000);
        if let Some(l) = before.iter().rev().find(|l| l.0 <= until.as_str() && l.1.starts_with("target ")) { out += &format!("\n    then: {}", l.1); }
        if let Some(l) = why.iter().rev().find(|l| l.0 <= d.from + 1000 && l.1.starts_with("target ")) { out += &format!("\n    now:  {}", l.1); }
    }
    let marks = |l: &str| l.starts_with("collected ") || l.starts_with("not collected") || l.starts_with("later ");
    let (a, b): (BTreeSet<&str>, BTreeSet<&str>) = (before.iter().map(|l| l.1).filter(|l| marks(l)).collect(), why.iter().map(|l| l.1.as_str()).filter(|l| marks(l)).collect());
    for (what, all) in [("only then", a.difference(&b)), ("only now", b.difference(&a))] { for l in all { out += &format!("\n{what}: {l}"); } }
    Ok(out)
}
fn note(said: &mut Vec<String>, r: Result<(), String>) { if let Err(e) = r { said.push(e); } }
fn set(window: &Mutex<Game>, word: &Value) { *window.lock().unwrap_or_else(|e| e.into_inner()) = match word.as_str() { Some("covered") => Game::Covered, Some("gone") => Game::Gone, _ => Game::Front }; }

/// Makes this the record: by what became of them, the places with the second in which it did.
fn record(host: &Host, all: &Value) -> Result<(), String> {
    let mut new: BTreeMap<String, (String, u64, String)> = BTreeMap::new();
    for (what, places) in all.as_object().into_iter().flatten() {
        for p in places.as_array().into_iter().flatten() { if let Some(id) = p[0].as_str() { new.insert(id.into(), (what.clone(), p[1].as_u64().unwrap_or(0) * 1000, "before".into())); } }
    }
    let mut hub = host.hub();
    let empty = Map::new();
    let old = hub.records.all();
    let gone = old["places"].as_object().unwrap_or(&empty).keys().filter(|k| !new.contains_key(*k)).map(|k| (k.clone(), ("none".to_string(), 0, "before".to_string()))).collect::<Vec<_>>();
    hub.records.mark(gone.into_iter().chain(new).collect())
}

struct Apart { from: u64, to: u64, then: Option<String>, now: Option<String> }
/// When he is led elsewhere for longer than a moment.
fn differ(then: &[(u64, Option<String>)], now: &[(u64, Option<String>)], begin: u64, end: u64) -> Vec<Apart> {
    let at = |all: &[(u64, Option<String>)], t: u64| all.iter().rev().find(|a| a.0 <= t).and_then(|a| a.1.clone());
    let mut cuts: Vec<u64> = then.iter().chain(now).map(|a| a.0).filter(|t| *t > begin && *t < end).chain([begin, end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut all: Vec<Apart> = vec![];
    for c in cuts.windows(2) {
        let (a, b) = (at(then, c[0]), at(now, c[0]));
        if a == b { continue }
        match all.last_mut() { Some(l) if l.to == c[0] && l.then == a && l.now == b => l.to = c[1], _ => all.push(Apart { from: c[0], to: c[1], then: a, now: b }) }
    }
    all.retain(|d| d.to - d.from >= LONG);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_sooner_is_no_other_way() {
        let to = |t: u64, id: &str| (t, Some(id.to_string()));
        let then = [to(1000, "a"), to(20_000, "b"), (60_000, None)];
        assert!(differ(&then, &[to(1200, "a"), to(21_000, "b"), (59_000, None)], 0, 70_000).is_empty());
        let d = differ(&then, &[to(1200, "a"), to(21_000, "c"), to(30_000, "b"), (59_000, None)], 0, 70_000);
        assert_eq!(d.iter().map(|d| (d.from, d.to, d.then.as_deref(), d.now.as_deref())).collect::<Vec<_>>(), [(21_000, 30_000, Some("b"), Some("c"))]);
    }
}
