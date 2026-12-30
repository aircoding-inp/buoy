//! Where all that is the player's lies: `plugins` and `data` in one folder of his in Windows, wherever the program itself was unpacked to.
//!
//! Up to 0.3.5 both lay beside the program, so that one unpacked elsewhere knew of nothing. What is found there is taken over, and
//! stays there as it is: it is only read. What this folder lacks is copied. Of a plugin that has a record in both, the record goes on as it
//! is, and what the other one has more waits in `joined.json` beside it until the plugin runs and takes it in: program/joins.rs.
//!
//! Every step is whole or not there at all, and the next start goes on from it. Nothing is brought twice: what the player has taken
//! back since would come again.

use crate::files;
use crate::machine;
use crate::manifest::Manifest;
use crate::origins::Origins;
use crate::shop::patient;
use crate::store::{Store, sum};
use crate::words::For;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// `named`: by whoever started the program. `told`: for the log, which begins only when the folder is known.
pub struct Home { pub folder: PathBuf, pub named: bool, pub told: Vec<String>, /// Held as long as the program runs.
    _lock: Option<File> }
impl From<PathBuf> for Home { fn from(folder: PathBuf) -> Home { Home { folder, named: true, told: vec![], _lock: None } } }

/// `BUOY_HOME` is for trying out a program that begins as it does for a player.
pub fn fixed() -> Option<PathBuf> {
    let of = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    of("BUOY_HOME").or_else(|| Some(of("LOCALAPPDATA")?.join("Buoy")))
}
pub fn same(a: &Path, b: &Path) -> bool { a == b || a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b)) }

/// How long one that is on its way out, or just beginning, is waited for.
const LONG: Duration = Duration::from_secs(180);
/// Windows says so while another program holds a file.
const HELD: i32 = 32;

/// The folder for a program in `own`, with all that lies beside it. None: `shown` has found one that runs on the same `data`, which has come
/// to the front. `moves` is told before anything is taken over. Where the fixed place cannot be used, the program goes on beside itself.
pub fn settle(own: &Path, fixed: Option<PathBuf>, shown: impl Fn(&Path) -> bool, moves: impl Fn()) -> Result<Option<Home>, String> {
    let beside = |why: String| Ok(Some(Home { folder: own.into(), named: false, told: vec![format!("! everything stays beside the program for now: {why}")], _lock: None }));
    if shown(&own.join("data")) { return Ok(None); }
    let Some(fixed) = fixed else { return beside("Windows names no folder".into()) };
    let begun = Instant::now();
    let lock = loop {
        if shown(&fixed.join("data")) { return Ok(None); }
        match std::fs::create_dir_all(&fixed).and_then(|()| machine::alone(&fixed.join("lock"))) {
            Ok(f) => break f,
            Err(e) if e.raw_os_error() != Some(HELD) => return beside(e.to_string()),
            Err(_) if begun.elapsed() > LONG => return Err("Buoy 已经在运行".into()),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let mut told = vec![];
    if !same(own, &fixed) && ["data", "plugins"].iter().any(|d| own.join(d).is_dir()) {
        let first = !fixed.join("data").exists();
        moves();
        match take(own, &fixed) {
            Ok(t) => told = t,
            // There is nothing here yet: without the old records the player would see an empty program.
            // What has come so far goes again: it may be that the disk is full.
            Err(e) if first => { for d in ["data.part", "taking"] { let _ = gone(&fixed.join(d)); } return beside(e); }
            Err(e) => told.push(format!("! not all from beside the program is here yet: {e}")),
        }
    }
    Ok(Some(Home { folder: fixed, named: false, told, _lock: Some(lock) }))
}

/// The name of the file in which our collecting plugin offers what is collected, as `export` in `choice@1`.
pub const EXPORT: &str = "progress.json";
/// Beside a plugin's record: what came from other folders.
const JOINED: &str = "joined.json";
/// In `data`: which folders and records were taken over.
const TAKEN: &str = "taken.json";
/// Made again by itself, or of a moment only.
const NOT: [&str; 3] = ["browser", "new", TAKEN];

/// `was`: all that ever came, `add`: what of it the plugin has not taken in yet; both as the plugin writes it into such a file.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Joined { was: Map<String, Value>, add: Map<String, Value> }
impl Joined {
    pub fn read(plugin: &Path) -> Result<Joined, String> { read(&plugin.join(JOINED)) }
    fn keep(&self, plugin: &Path) -> Result<(), String> { put(&plugin.join(JOINED), self) }
    pub fn waits(&self) -> bool { !self.add.is_empty() }
    /// The file for the plugin. What came before stands in it as not collected, which changes nothing: a plugin may tell by how many it knows
    /// whether a file is of this game, and a few new ones that have left the map would speak against all.
    pub fn file(&self) -> Value { let mut all: Map<String, Value> = self.was.keys().map(|k| (k.clone(), false.into())).collect(); all.extend(self.add.clone()); all.into() }
    /// Whether the plugin has taken any of it, going by the file that it offers now.
    pub fn taken(&self, export: Option<&Vec<u8>>) -> bool { export.and_then(|b| serde_json::from_slice::<Map<String, Value>>(b).ok()).is_some_and(|now| self.add.iter().any(|(k, v)| v == true && now.get(k) == Some(v))) }
    pub fn done(mut self, plugin: &Path) -> Result<(), String> { self.add.clear(); self.keep(plugin) }
}
/// By what tells one from another: a folder by where it lies and by its settings, for it may be moved; a record by its bytes.
#[derive(Default, PartialEq, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Taken { folders: BTreeSet<String>, records: BTreeSet<String> }

/// Nothing if there is no such file. One that is held by another program for longer than a moment is an error, never an empty one.
fn bytes(file: &Path) -> Result<Option<Vec<u8>>, String> {
    let mut left = 20;
    loop {
        match std::fs::read(file) {
            Ok(b) => return Ok(Some(b)),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) if left == 0 => return Err(format!("{}: {e}", file.file_name().unwrap_or_default().to_string_lossy())),
            Err(_) => { left -= 1; std::thread::sleep(Duration::from_millis(100)); }
        }
    }
}
fn read<T: Default + DeserializeOwned>(file: &Path) -> Result<T, String> { Ok(bytes(file)?.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()) }
fn put(file: &Path, v: &impl Serialize) -> Result<(), String> { may(1)?; files::put(file, &serde_json::to_vec(v).map_err(|e| e.to_string())?) }
/// Into its place, in one step.
fn stand(from: &Path, to: &Path) -> Result<(), String> { may(1)?; to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| patient(|| std::fs::rename(from, to))).map_err(|e| format!("{}: {e}", to.display())) }
/// Before something is written; a test breaks off here.
#[cfg(not(test))]
fn may(_: usize) -> Result<(), String> { Ok(()) }
#[cfg(test)]
use tests::may;
fn inside(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).collect();
    all.sort();
    all
}
fn gone(folder: &Path) -> Result<(), String> { match std::fs::remove_dir_all(folder) { Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("{}: {e}", folder.display())), _ => Ok(()) } }

/// Into `fixed` what lies in `own`. If there is no `data` yet it comes to be with all in it.
fn take(own: &Path, fixed: &Path) -> Result<Vec<String>, String> {
    let (old, data, half) = (own.join("data"), fixed.join("data"), fixed.join("data.part"));
    let first = !data.exists();
    if first { gone(&half)?; }
    let t = Take { old, to: if first { half.clone() } else { data.clone() }, stage: fixed.join("taking") };
    gone(&t.stage)?;
    let mut said = vec![];
    t.all(own, fixed, first, &mut said)?;
    if first { std::fs::create_dir_all(&half).map_err(|e| format!("{}: {e}", half.display()))?; stand(&half, &data)?; }
    let _ = gone(&t.stage);
    Ok(said)
}

struct Take { old: PathBuf, to: PathBuf, /// Where a folder is put together before it goes to its place.
    stage: PathBuf }
impl Take {
    fn all(&self, own: &Path, fixed: &Path, first: bool, said: &mut Vec<String>) -> Result<(), String> {
        let was: Taken = read(&self.to.join(TAKEN))?;
        let mut taken = was.clone();
        let settings = bytes(&self.old.join("program.json"))?;
        let names: Vec<String> = [Some(own.to_string_lossy().to_lowercase().into_bytes()), settings].into_iter().flatten().map(|b| format!("{:016x}", sum(&b))).collect();
        let new = !names.iter().any(|n| was.folders.contains(n));
        let (theirs, ours) = (Origins::read(&self.old), Origins::read(&self.to));
        for (game, from) in inside(&self.old.join("games")) {
            for (id, from) in inside(&from).into_iter().filter(|f| f.1.is_dir()) {
                let name = format!("{game}/{id} {:016x}", sum(&bytes(&from.join("store.bin"))?.unwrap_or_default()));
                if was.records.contains(&name) { continue; }
                // Of the same name, but by somebody else: neither may have what the other kept.
                if let (Some(a), Some(b)) = (theirs.get(&id), ours.get(&id)) && a.line() != b.line() { if new { said.push(format!("! {id} in {game} is another's: its record stays beside the program")); } continue; }
                if let Some(t) = self.record(&from, &self.to.join("games").join(&game).join(&id), || before_export(&own.join("plugins").join(&id)))? {
                    said.push(format!("{id} in {game}: {t}"));
                    if t.starts_with('!') { continue; }
                }
                taken.records.insert(name);
            }
            if new { self.lacking(&from, &self.to.join("games").join(&game), &["lock"])?; }
        }
        if new {
            let there: BTreeSet<String> = inside(&fixed.join("plugins")).into_iter().flat_map(|(n, f)| [Some(n), id_of(&f)]).flatten().collect();
            for (name, from) in inside(&own.join("plugins")).into_iter().filter(|f| f.1.is_dir()) {
                let id = id_of(&from);
                // Beside others one of which nobody knows where it came from would count as a stranger's; ours can be had from the plaza.
                let known = there.contains(&name) || id.as_ref().is_some_and(|i| there.contains(i));
                if !first && (known || id.as_ref().is_none_or(|i| theirs.get(i).is_none())) { continue; }
                // Without a `data` it is from a beginning that broke off, and may have been renewed over there since.
                if first { gone(&fixed.join("plugins").join(&name))?; }
                self.folder(&from, &fixed.join("plugins").join(&name), |_| Ok(()))?;
            }
            self.merge("origins.json", |own, more| lacks(own, more))?;
            self.merge("program.json", |own, mut more| {
                let Some(games) = more.get_mut("games").and_then(Value::as_object_mut).map(std::mem::take) else { return };
                let Some(own) = own.entry("games").or_insert_with(|| Map::new().into()).as_object_mut() else { return };
                for (g, mut of) in games.into_iter().filter(|g| g.1.is_object()) {
                    let agreed = of.get_mut("fetch").and_then(Value::as_object_mut).map(std::mem::take).unwrap_or_default();
                    match own.get_mut(&g).and_then(|o| o.as_object_mut()) {
                        Some(o) => if let Some(o) = o.entry("fetch").or_insert_with(|| Map::new().into()).as_object_mut() { lacks(o, agreed); },
                        None => { of["fetch"] = agreed.into(); own.insert(g, of); }
                    }
                }
            })?;
            self.lacking(&self.old, &self.to, &NOT)?;
            for (name, from) in inside(&self.old).into_iter().filter(|(n, f)| f.is_dir() && n != "games" && !NOT.contains(&n.as_str())) {
                if !self.to.join(&name).exists() { self.folder(&from, &self.to.join(&name), |_| Ok(()))?; }
            }
            said.push("taken over what lay beside the program".into());
        }
        // Also of one that is known: it may lie elsewhere now, or have been used again.
        taken.folders.extend(names);
        if taken != was { put(&self.to.join(TAKEN), &taken)?; }
        Ok(())
    }

    /// What one plugin has kept for one game. Says what is worth a line in the log; with a "!" it is to be tried again at the next start.
    fn record(&self, from: &Path, to: &Path, before_export: impl Fn() -> bool) -> Result<Option<String>, String> {
        // Read from a copy: a damaged one is put aside by reading it.
        let look = |at: &Path| -> Result<Option<Map<String, Value>>, String> { Ok(Store::open(at.join("store.bin"))?.0.get(EXPORT).and_then(|b| serde_json::from_slice(b).ok())) };
        let came = |more: Option<&Map<String, Value>>, j: &mut Joined| -> usize {
            let new: Map<String, Value> = more.into_iter().flatten().filter(|(k, v)| **v == true && !j.was.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
            j.was.extend(new.clone());
            // What else stands in it says whose file it is.
            if !new.is_empty() { j.add.extend(more.into_iter().flatten().filter(|(_, v)| !v.is_boolean()).map(|(k, v)| (k.clone(), v.clone()))); }
            let n = new.len();
            j.add.extend(new);
            n
        };
        if !to.exists() {
            self.folder(from, to, |at| {
                let mut j = Joined::read(at)?;
                if came(look(at)?.as_ref(), &mut j) == 0 { return Ok(()); }
                j.add.clear();
                j.keep(at)
            })?;
            return Ok(None);
        }
        let stores: Vec<(PathBuf, PathBuf)> = ["store.bin", "store.old"].iter().map(|n| (from.join(n), self.stage.join(n))).filter(|f| f.0.is_file()).collect();
        if stores.is_empty() { return self.lacking(from, to, &[]).map(|()| None); }
        gone(&self.stage)?;
        copy(stores)?;
        let more = look(&self.stage)?;
        let mut j = Joined::read(to)?;
        let n = came(more.as_ref(), &mut j);
        let has = ["store.bin", "store.old"].iter().any(|n| to.join(n).is_file());
        let r = if has {
            // It has not been written with such a file yet, though ours has one or the plugin would need it: it may come with one some day.
            if more.is_none() && (before_export() || look(to)?.is_some()) { return Ok(Some("! nothing in its record says what is collected: it stays beside the program".into())); }
            if n > 0 { j.keep(to)?; }
            (n > 0).then(|| format!("{n} of another record wait to be taken in"))
        } else {
            j.add.clear();
            if n > 0 { j.keep(to)?; }
            None
        };
        self.lacking(from, to, if has { &["store.bin", "store.old", JOINED] } else { &[JOINED] })?;
        Ok(r)
    }

    /// The files of a folder that the other one does not have, without those in folders below.
    fn lacking(&self, from: &Path, to: &Path, not: &[&str]) -> Result<(), String> {
        copy(inside(from).into_iter().filter(|(n, f)| f.is_file() && !half(n) && !not.contains(&n.as_str())).map(|(n, f)| (f, to.join(n))).filter(|f| !f.1.exists()).collect())
    }
    /// A folder with all below it, which is not there before all of it is; `last` changes it before that.
    fn folder(&self, from: &Path, to: &Path, last: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
        gone(&self.stage)?;
        std::fs::create_dir_all(&self.stage).map_err(|e| format!("{}: {e}", self.stage.display()))?;
        let (mut all, mut folders) = (vec![], vec![(from.to_path_buf(), self.stage.clone())]);
        while let Some((f, t)) = folders.pop() {
            for (n, f) in inside(&f) { if f.is_dir() { folders.push((f, t.join(n))); } else if !half(&n) && n != "lock" { all.push((f, t.join(n))); } }
        }
        copy(all)?;
        last(&self.stage)?;
        stand(&self.stage, to)
    }
    /// A file of settings: what this one says holds, and `how` adds what only the other one has.
    fn merge(&self, name: &str, how: impl Fn(&mut Map<String, Value>, Map<String, Value>)) -> Result<(), String> {
        let (from, to) = (self.old.join(name), self.to.join(name));
        if !to.exists() { return if from.is_file() { copy(vec![(from, to)]) } else { Ok(()) }; }
        // One that cannot be read is for whoever reads it next to deal with.
        let Some(mut own) = bytes(&to)?.and_then(|b| serde_json::from_slice(&b).ok()) else { return Ok(()) };
        how(&mut own, read(&from)?);
        put(&to, &own)
    }
}

/// A file that was being written.
fn half(name: &str) -> bool { name.ends_with(".part") || name.ends_with(".new") }
fn lacks(own: &mut Map<String, Value>, more: Map<String, Value>) { for (k, v) in more { own.entry(k).or_insert(v); } }
fn manifest(plugin: &Path) -> Option<Manifest> { Manifest::read(&std::fs::read_to_string(plugin.join("plugin.toml")).ok()?, For::Player).ok() }
fn id_of(plugin: &Path) -> Option<String> { manifest(plugin).map(|m| m.id) }
/// Whether this plugin keeps a record from which nobody can tell what is collected: a file for that came with interface 0.3.5.
fn before_export(plugin: &Path) -> bool { manifest(plugin).is_some_and(|m| m.game.is_none() && crate::contract::parts(&m.interface).is_some_and(|i| i < (0, 3, 5))) }

/// Several at a time, because a virus scanner looks at each. They are on the disk when this returns, and as old as those they are from.
fn copy(all: Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    #[cfg(test)]
    if let n = tests::left() && n < all.len() { copy(all[..n].to_vec())?; return may(all.len()); }
    may(all.len())?;
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(None));
    let one = |from: &Path, to: &Path| -> std::io::Result<()> {
        let (b, when) = (std::fs::read(from)?, from.metadata()?.modified()?);
        if let Some(p) = to.parent() { std::fs::create_dir_all(p)?; }
        let part = to.with_added_extension("part");
        let mut f = File::create(&part)?;
        f.write_all(&b)?;
        f.set_modified(when)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(part, to)
    };
    let again = |e: &Error| e.kind() == ErrorKind::PermissionDenied || e.raw_os_error() == Some(HELD);
    std::thread::scope(|s| for _ in 0..all.len().min(8) { s.spawn(|| while let Some((from, to)) = all.get(next.fetch_add(1, Relaxed)) {
        let mut r = one(from, to);
        for _ in 0..20 { if !r.as_ref().is_err_and(again) { break; } std::thread::sleep(Duration::from_millis(100)); r = one(from, to); }
        // Where the old folder lies is nobody's business.
        if let Err(e) = r { *bad.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{}: {e}", to.display())); next.store(all.len(), Relaxed); }
    }); });
    bad.into_inner().unwrap_or_else(|e| e.into_inner()).map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;
