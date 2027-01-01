//! What the player himself has done and made in one game, in the folder `me`: it has to outlast every version of the program,
//! a crash, and a broken disk. Every file begins with what it is, in which form, by which program, and how often it changed.
//!
//! A file that cannot be read is never taken for an empty one: the copy before it is used, then the last backup that has it,
//! and what was broken is set aside. A file by a later program is read and never written.
//!
//! What is his and lies beside that folder, such as the settings, has no such beginning, but is in the backups and healed in the same way.

use crate::journal::Zip;
use crate::store::Page;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

/// So many days of backups stay.
const DAYS: usize = 7;
pub(crate) const DAY_MS: u64 = 86_400_000;

/// What a file holds. A name that this program does not know has to be kept by it, with `#[serde(flatten)]`.
pub trait Form: Default + Serialize + DeserializeOwned {
    const NAME: &'static str;
    const NOW: u32;
    /// From this form to the next one.
    fn up(_from: u32, _v: &mut Map<String, Value>) -> Result<(), String> { Err("nobody knows how".into()) }
}

/// A file was broken; this is what is used instead.
#[derive(Clone, Debug, PartialEq)]
pub enum Healed { Copy, /// Of this day.
    Backup(String), Nothing }
/// By the name that the player knows it by.
pub type Mended = (&'static str, Healed);
/// What he reads of it, once.
pub fn says(all: &[Mended]) -> String {
    let mut by: Vec<(String, Vec<&str>)> = vec![];
    for (what, how) in all {
        let how = match how { Healed::Copy => "已恢复".into(), Healed::Backup(day) => format!("已恢复到 {day}"), Healed::Nothing => "没能恢复".to_string() };
        match by.iter_mut().find(|b| b.0 == how) { Some(b) => if !b.1.contains(what) { b.1.push(what); }, None => by.push((how, vec![what])) }
    }
    by.iter().map(|(how, what)| format!("{}坏了，{how}", what.join("、"))).collect::<Vec<_>>().join("；")
}

pub struct Kept<T> { path: PathBuf, rev: u64, changed: bool, /// By a later program: what changes is not written.
    pub later: bool, is: T }

impl<T: Form> Kept<T> {
    pub fn change(&mut self) -> &mut T { self.changed = true; &mut self.is }
    pub fn take(&mut self) -> Option<Page> {
        if !std::mem::take(&mut self.changed) || self.later { return None }
        self.rev += 1;
        let mut v = serde_json::to_value(&self.is).unwrap_or_default();
        let o = v.as_object_mut()?;
        for (k, h) in [("buoy", T::NAME.into()), ("form", T::NOW.into()), ("by", env!("CARGO_PKG_VERSION").into()), ("rev", self.rev.into())] { o.insert(k.into(), h); }
        Some(Page::new(self.path.clone(), serde_json::to_vec(&v).ok()?).change(self.rev))
    }
    /// How often it has changed.
    pub fn rev(&self) -> u64 { self.rev }
    pub fn has(&self, p: &Page) -> bool { p.is(&self.path) }
    /// The writing failed: once more, if this is whose page it was.
    pub fn again(&mut self, p: &Page) { self.changed |= self.has(p); }
}
impl<T> std::ops::Deref for Kept<T> { type Target = T; fn deref(&self) -> &T { &self.is } }

/// One game's folder, or what belongs to no game.
#[derive(Clone)]
pub struct Me { dir: PathBuf, /// Where the other files that are his lie, and which: single ones, and one in every folder of a folder.
    root: PathBuf, single: &'static [&'static str], each: (&'static str, &'static str), pub(crate) backups: PathBuf, game: String }
/// Before their names in a backup.
const BESIDE: &str = "beside/";

impl Me {
    /// `state`: the folder of a plugin, `data/plugins/<plugin>`.
    pub fn new(state: &Path) -> Me {
        let game = state.file_name().map_or("game".into(), |n| n.to_string_lossy().into_owned());
        let backups = state.parent().filter(|p| p.ends_with("plugins") || p.ends_with("games")).and_then(Path::parent).unwrap_or(state).join("backup");
        Me { dir: state.join("me"), root: state.into(), single: &["places.bin"], each: ("", "settings.json"), backups, game }
    }
    /// The settings of the program, the keys, and what he has given others. No game can have this name.
    pub fn of_all(data: &Path) -> Me {
        Me { dir: data.join("me"), root: data.into(), single: &["program.json", "keys.json", "commons/me.json"], each: ("commons", "own.json"), backups: data.join("backup"), game: "Buoy".into() }
    }
    fn beside(&self) -> Vec<(String, PathBuf)> {
        let (folder, file) = self.each;
        let mut all: Vec<String> = self.single.iter().map(|n| n.to_string()).collect();
        for d in std::fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten().filter(|d| d.path().is_dir()) {
            all.push(format!("{folder}{}{}/{file}", if folder.is_empty() { "" } else { "/" }, d.file_name().to_string_lossy()));
        }
        all.sort();
        all.into_iter().map(|n| (format!("{BESIDE}{n}"), self.root.join(n))).filter(|f| f.1.exists() || f.1.with_extension("old").exists()).collect()
    }
    pub fn at(&self, name: &str) -> PathBuf { self.dir.join(name) }
    /// The names of the files in one of its folders.
    pub fn names(&self, folder: &str) -> Vec<String> { files(&self.dir.join(folder)).into_iter().map(|f| f.0).collect() }
    /// Also what was wrong with it. An error if it is there and cannot be opened now: beginning empty would write over it.
    pub fn open<T: Form>(&self, name: &str) -> Result<(Kept<T>, Option<Healed>), String> {
        let path = self.at(name);
        let kept = |(is, rev, later): (T, u64, bool)| Kept { path: path.clone(), rev, changed: false, later, is };
        let old = path.with_extension("old");
        let (first, copy) = (bytes(&path)?, bytes(&old)?);
        let main = first.as_deref().map(read::<T>);
        let (a, how) = match (main, copy.as_deref().map(read::<T>)) {
            (Some(Ok(a)), _) => return Ok((kept(a), None)),
            // Nothing takes such a file away, so one that a backup has was lost: an empty one would be written over what he had.
            (None, None) => {
                let Some((a, day)) = self.saved(name) else { return Ok((kept((T::default(), 0, false)), None)) };
                (a, Healed::Backup(day))
            }
            // The computer stopped between the two renames.
            (None, Some(Ok(a))) => return Ok((kept(a), None)),
            (bad, copy) => {
                let (bad, spoilt) = (bad.is_some(), matches!(copy, Some(Err(_))));
                let is = match copy {
                    Some(Ok(a)) => (a, Healed::Copy),
                    _ => self.saved(name).map_or(((T::default(), 0, false), Healed::Nothing), |(a, day)| (a, Healed::Backup(day))),
                };
                // Of nothing he hears once: at the next start there is no trace of it here.
                if spoilt && is.1 == Healed::Nothing { aside(&old)?; }
                if bad { aside(&path)?; }
                is
            }
        };
        let mut k = kept(a);
        // At once, or it would be gone at the next start if the program ends before the first change.
        k.changed = how != Healed::Nothing;
        if let Some(p) = k.take() && p.write().is_err() { k.again(&p); }
        Ok((k, Some(how)))
    }
    /// What the newest backup has of it that can be read, and of which day that is.
    fn saved<T: Form>(&self, name: &str) -> Option<((T, u64, bool), String)> { self.newest(name, |b| read::<T>(b).ok()) }
    fn newest<T>(&self, name: &str, good: impl Fn(&[u8]) -> Option<T>) -> Option<(T, String)> {
        self.backups().into_iter().rev().find_map(|(day, zip)| {
            let b = unzip(&std::fs::read(zip).ok()?).ok()?.into_iter().find(|f| f.0 == name)?.1;
            Some((good(&b)?, day))
        })
    }
    /// One of those beside the folder, whole again on the disk too; `good` reads it. Nothing: there is none, or none that can be read.
    /// `lost`: if it is gone altogether and a backup has it, it was lost. Else somebody took it away.
    pub fn mend<T>(&self, name: &str, lost: bool, good: impl Fn(&[u8]) -> Option<T>) -> Result<(Option<T>, Option<Healed>), String> {
        let path = self.root.join(name);
        let (first, copy) = (bytes(&path)?, bytes(&path.with_extension("old"))?);
        if let Some(a) = first.as_deref().and_then(&good) { return Ok((Some(a), None)) }
        let gone = first.is_none() && copy.is_none();
        if gone && !lost { return Ok((None, None)) }
        // The computer stopped between the two renames, if only the copy is there.
        let how = |h: Healed| Some(h).filter(|h| first.is_some() || *h != Healed::Copy);
        let whole = |b: &[u8]| Some((b.to_vec(), good(b)?));
        let ((b, a), how) = match copy.as_deref().and_then(whole) {
            Some(b) => (b, how(Healed::Copy)),
            None => match self.newest(&format!("{BESIDE}{name}"), whole) { Some((b, day)) => (b, how(Healed::Backup(day))), None if gone => return Ok((None, None)), None => {
                // Both: or he would hear of it at every start.
                for (there, p) in [(copy.is_some(), path.with_extension("old")), (first.is_some(), path)] { if there { aside(&p)?; } }
                return Ok((None, Some(Healed::Nothing)))
            } },
        };
        if first.is_some() { aside(&path)?; }
        // If that does not work it is healed again at the next start.
        let _ = Page::new(path, b).write();
        Ok((Some(a), how))
    }

    /// Every backup, the oldest first.
    fn backups(&self) -> Vec<(String, PathBuf)> {
        let end = format!("{} ", self.game);
        let mut all: Vec<(String, PathBuf)> = files(&self.backups).into_iter().filter_map(|(n, p)| {
            let (day, file) = n.split_once('/')?;
            (file.starts_with(&end) && file.ends_with(".zip")).then(|| (day.to_string(), p))
        }).collect();
        all.sort_by_cached_key(|(d, p)| (d.clone(), std::fs::metadata(p).and_then(|m| m.modified()).ok()));
        all
    }
    /// Once a day, and once more when another program begins: before that one makes anything of the files, so before the
    /// first `open`. What cannot be read does not go in, nor do the tracks, the pictures of signs and what waits to be sent (`lost`). Whether one was made, and what was left out.
    /// `now_ms` is by the player's clock: the day is his.
    pub fn back_up(&self, now_ms: u64) -> Result<(bool, Vec<String>), String> {
        let to = self.backups.join(day(now_ms)).join(format!("{} {}.zip", self.game, env!("CARGO_PKG_VERSION")));
        if to.exists() { return Ok((false, vec![])) }
        let (mut zip, mut out, mut any) = (Zip::default(), vec![], false);
        let mut all = files(&self.dir);
        // One that is being written just now is away between the two renames; the copy before it is there.
        let away: Vec<(String, PathBuf)> = all.iter().filter_map(|(n, p)| Some((format!("{}.json", n.strip_suffix(".old")?), p.with_extension("json")))).filter(|f| all.iter().all(|a| a.0 != f.0)).collect();
        all.extend(away);
        let of_a_sign = |n: &str| n.starts_with("sets/") && n.rsplit('/').next().and_then(|n| n.strip_suffix(".jpg")).is_some_and(crate::ways::whole);
        for (name, p) in all.into_iter().chain(self.beside()) {
            if name.starts_with("tracks/") || name.starts_with("lost/") || of_a_sign(&name) || ["old", "new", "damaged", "part"].iter().any(|e| p.extension().is_some_and(|x| x == *e)) { continue }
            let whole = |p: &Path| std::fs::read(p).ok().filter(|b| match name.rsplit('.').next() { Some("json") => serde_json::from_slice::<serde::de::IgnoredAny>(b).is_ok(), Some("bin") => crate::store::good(b), _ => true });
            match whole(&p).or_else(|| whole(&p.with_extension("old"))) { Some(b) => { zip.add(&name, &b)?; any = true; } None => out.push(name) }
        }
        if !any { return Ok((false, out)) }
        crate::files::put(&to, &zip.end())?;
        self.thin()?;
        Ok((true, out))
    }
    /// Seven days stay. The one with the most in it stays too, if later ones have less than half of that: then something was lost,
    /// and nobody has noticed yet.
    fn thin(&self) -> Result<(), String> {
        let all = self.backups();
        let mut days: Vec<&String> = all.iter().map(|b| &b.0).collect();
        days.dedup();
        let Some(first) = days.len().checked_sub(DAYS).filter(|n| *n > 0).map(|n| days[n].clone()) else { return Ok(()) };
        let sizes: Vec<usize> = all.iter().map(|b| std::fs::read(&b.1).ok().and_then(|b| unzip(&b).ok()).map_or(0, |f| f.iter().filter(|f| f.0.starts_with("record/")).map(|f| places(&f.1)).sum())).collect();
        let most = (0..all.len()).rev().max_by_key(|&i| sizes[i]).filter(|&i| sizes[i] > 2 * sizes[all.len() - 1]);
        for (i, (day, p)) in all.iter().enumerate() {
            if *day >= first || Some(i) == most { continue }
            std::fs::remove_file(p).map_err(|e| format!("{}: {e}", p.display()))?;
            // Only when no other game has one of that day.
            if let Some(d) = p.parent() { let _ = std::fs::remove_dir(d); }
        }
        Ok(())
    }
}

/// How many places a record has.
fn places(b: &[u8]) -> usize { serde_json::from_slice::<Value>(b).ok().and_then(|v| v["places"].as_object().map(Map::len)).unwrap_or(0) }

fn bytes(p: &Path) -> Result<Option<Vec<u8>>, String> {
    // A virus scanner or a backup may have it open for a moment.
    for n in 0.. {
        match std::fs::read(p) {
            Ok(b) => return Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if n == 10 => return Err(format!("{}: {e}", p.display())),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    unreachable!()
}

/// What it holds, how often it changed, and whether a later program wrote it.
fn read<T: Form>(b: &[u8]) -> Result<(T, u64, bool), String> {
    let mut v: Map<String, Value> = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    if v.get("buoy").and_then(Value::as_str) != Some(T::NAME) { return Err(format!("not a \"{}\"", T::NAME)) }
    let form = v.get("form").and_then(Value::as_u64).filter(|f| *f > 0).ok_or("no form")? as u32;
    for f in form..T::NOW { T::up(f, &mut v)?; }
    let rev = v.get("rev").and_then(Value::as_u64).unwrap_or(0);
    for k in ["buoy", "form", "by", "rev"] { v.remove(k); }
    Ok((serde_json::from_value(v.into()).map_err(|e| e.to_string())?, rev, form > T::NOW))
}

/// All files below a folder, with `/` in their names.
fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut all = vec![];
    let mut open = vec![(String::new(), dir.to_path_buf())];
    while let Some((at, d)) = open.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let name = format!("{at}{}", e.file_name().to_string_lossy());
            match e.file_type() { Ok(t) if t.is_dir() => open.push((name + "/", e.path())), Ok(t) if t.is_file() => all.push((name, e.path())), _ => {} }
        }
    }
    all.sort();
    all
}

fn aside(p: &Path) -> Result<(), String> { std::fs::rename(p, p.with_extension("damaged")).map_err(|e| format!("{}: {e}", p.display())) }

/// The day of this time, as 2026-12-31.
pub fn day(ms: u64) -> String {
    let z = (ms / DAY_MS) as i64 + 719_468;
    let (era, of) = (z / 146_097, z % 146_097);
    let year = (of - of / 1460 + of / 36_524 - of / 146_096) / 365;
    let d = of - (365 * year + year / 4 - year / 100);
    let m = (5 * d + 2) / 153;
    format!("{:04}-{:02}-{:02}", year + era * 400 + (m >= 10) as i64, if m < 10 { m + 3 } else { m - 9 }, d - (153 * m + 2) / 5 + 1)
}

/// A new name for one thing, that nothing else has here or on another PC, and that tells nothing of where it comes from.
pub fn id() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}", RandomState::new().hash_one(0u8))
}

/// What is in a zip that `Zip` has made. Every sum is looked at.
pub fn unzip(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, &'static str> {
    const BAD: &str = "not a whole zip";
    let n16 = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize);
    let n32 = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = b.len().checked_sub(22).filter(|&e| b[e..].starts_with(b"PK\x05\x06")).ok_or(BAD)?;
    let (count, mut at) = (n16(end + 10).ok_or(BAD)?, n32(end + 16).ok_or(BAD)?);
    let mut one = || {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") { return None }
        let (how, crc, packed, size, name, from) = (n16(at + 10)?, n32(at + 16)?, n32(at + 20)?, n32(at + 24)?, n16(at + 28)?, n32(at + 42)?);
        let called = String::from_utf8(b.get(at + 46..at + 46 + name)?.to_vec()).ok()?;
        at += 46 + name + n16(at + 30)? + n16(at + 32)?;
        let body = from + 30 + n16(from + 26)? + n16(from + 28)?;
        let body = b.get(body..body + packed)?;
        let mut all = vec![];
        if how == 8 { flate2::read::DeflateDecoder::new(body).take(size as u64 + 1).read_to_end(&mut all).ok()?; } else { all.extend(body); }
        let mut sum = flate2::Crc::new();
        sum.update(&all);
        (all.len() == size && sum.sum() as usize == crc).then_some((called, all))
    };
    (0..count).map(|_| one().ok_or(BAD)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Default, Serialize, Deserialize)]
    struct Note { #[serde(default)] words: Vec<String>, #[serde(flatten)] rest: Map<String, Value> }
    impl Form for Note {
        const NAME: &'static str = "note";
        const NOW: u32 = 3;
        fn up(from: u32, v: &mut Map<String, Value>) -> Result<(), String> {
            match from {
                1 => { let w = v.remove("word").unwrap_or_default(); v.insert("text".into(), w); }
                _ => { let w = v.remove("text").unwrap_or_default(); v.insert("words".into(), Value::Array(vec![w])); }
            }
            Ok(())
        }
    }
    fn game(name: &str) -> Me {
        let d = std::env::temp_dir().join(format!("buoy-me-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Me::new(&d.join("games/silver"))
    }
    fn open(m: &Me) -> (Kept<Note>, Option<Healed>) { m.open("note.json").unwrap() }
    fn say(m: &Me, w: &str) { let mut k = open(m).0; k.change().words.push(w.into()); k.take().unwrap().write().unwrap(); }
    fn raw(m: &Me) -> Value { serde_json::from_slice(&std::fs::read(m.at("note.json")).unwrap()).unwrap() }

    #[test]
    fn older_forms_come_up_step_by_step_and_unknown_names_stay() {
        let m = game("forms");
        crate::files::put(&m.at("note.json"), br#"{"buoy":"note","form":1,"by":"0.4.0","rev":7,"word":"a","colour":"red"}"#).unwrap();
        assert_eq!(open(&m).0.words, ["a"]);
        say(&m, "b");
        assert_eq!(raw(&m), serde_json::json!({ "buoy": "note", "form": 3, "by": env!("CARGO_PKG_VERSION"), "rev": 8, "words": ["a", "b"], "colour": "red" }));
    }

    #[test]
    fn what_a_later_program_wrote_is_read_and_not_touched() {
        let m = game("later");
        let b = br#"{"buoy":"note","form":4,"by":"9.0.0","rev":7,"words":["a"]}"#;
        crate::files::put(&m.at("note.json"), b).unwrap();
        let mut k = open(&m).0;
        k.change().words.push("b".into());
        assert!(k.later && k.words.len() == 2 && k.take().is_none());
        assert_eq!(std::fs::read(m.at("note.json")).unwrap(), b);
    }

    #[test]
    fn a_broken_file_comes_back_from_its_copy_then_from_a_backup() {
        let m = game("broken");
        for w in ["a", "b"] { say(&m, w); }
        assert!(m.back_up(0).unwrap().0 && !m.back_up(DAY_MS - 1).unwrap().0);
        say(&m, "c");
        for broken in [&b""[..], b"{\"buoy\":\"note\"", br#"{"buoy":"other","form":3}"#, &[0; 90]] {
            std::fs::write(m.at("note.json"), broken).unwrap();
            let (mut k, healed) = open(&m);
            assert_eq!((k.words.len(), healed), (2, Some(Healed::Copy)));
            assert_eq!(std::fs::read(m.at("note.damaged")).unwrap(), broken);
            // It is whole again at once, not only after the next change.
            assert!(k.take().is_none());
            assert!(open(&m).1.is_none());
            say(&m, "c");
        }
        for f in ["note.json", "note.old"] { std::fs::write(m.at(f), b"{").unwrap(); }
        let (k, healed) = open(&m);
        assert_eq!((k.words.len(), healed), (2, Some(Healed::Backup("1970-01-01".into()))));
        // Also when both are gone altogether.
        for f in ["note.json", "note.old"] { let _ = std::fs::remove_file(m.at(f)); }
        assert!(matches!(open(&m), (k, Some(Healed::Backup(_))) if k.words.len() == 2));
        let _ = std::fs::remove_dir_all(&m.backups);
        for f in ["note.json", "note.old"] { std::fs::write(m.at(f), b"{").unwrap(); }
        assert_eq!((open(&m).1, open(&m).1), (Some(Healed::Nothing), None));
        // Between the two renames.
        let m = game("between");
        for w in ["a", "b"] { say(&m, w); }
        std::fs::remove_file(m.at("note.json")).unwrap();
        assert!(matches!(open(&m), (k, None) if k.words == ["a"]));
        // A backup is made while the program runs too, and has it all the same.
        assert!(m.back_up(0).unwrap().0);
        std::fs::remove_file(m.at("note.old")).unwrap();
        assert!(matches!(open(&m), (k, Some(Healed::Backup(_))) if k.words == ["a"]));
    }

    /// The settings, the places of the panels and what he has given others were in no backup, and a broken one was read as if there were none.
    #[test]
    fn what_lies_beside_is_healed_too() {
        let m = game("beside");
        let all = Me::of_all(m.root.parent().unwrap().parent().unwrap());
        let text = |b: &[u8]| serde_json::from_slice::<Value>(b).ok().map(|v| v.to_string());
        let write = |m: &Me, n: &str, t: &str| Page::new(m.root.join(n), t.into()).write().unwrap();
        for (m, n) in [(&m, "minimap/settings.json"), (&all, "keys.json"), (&all, "commons/silver/own.json")] {
            write(m, n, "1");
            assert!(m.back_up(DAY_MS).unwrap().0, "{n}");
            let _ = std::fs::remove_dir_all(&m.backups);
            for t in ["2", "3"] { write(m, n, t); }
            let p = m.root.join(n);
            std::fs::write(&p, b"{").unwrap();
            assert_eq!(m.mend(n, true, text).unwrap(), (Some("2".into()), Some(Healed::Copy)), "{n}");
            assert_eq!((m.mend(n, true, text).unwrap(), std::fs::read(p.with_extension("damaged")).unwrap()), ((Some("2".into()), None), b"{".to_vec()), "{n}");
            m.back_up(DAY_MS).unwrap();
            for f in [&p, &p.with_extension("old")] { std::fs::write(f, b"").unwrap(); }
            assert_eq!(m.mend(n, true, text).unwrap(), (Some("2".into()), Some(Healed::Backup("1970-01-02".into()))), "{n}");
            // Gone altogether: lost, or taken away with its plugin.
            for lost in [false, true] {
                for f in [&p, &p.with_extension("old")] { let _ = std::fs::remove_file(f); }
                assert_eq!(m.mend(n, lost, text).unwrap().0, lost.then(|| "2".to_string()), "{n}");
            }
            let _ = std::fs::remove_dir_all(&m.backups);
            for f in [&p, &p.with_extension("old")] { std::fs::write(f, b"").unwrap(); }
            assert_eq!(m.mend(n, true, text).unwrap(), (None, Some(Healed::Nothing)), "{n}");
            std::fs::write(p.with_extension("old"), b"5").unwrap();
            assert_eq!(m.mend(n, true, text).unwrap(), (Some("5".into()), None), "{n}: between the two renames");
        }
        assert_eq!(says(&[("设置", Healed::Copy), ("按键", Healed::Copy), ("设置", Healed::Copy), ("收集记录", Healed::Nothing)]), "设置、按键坏了，已恢复；收集记录坏了，没能恢复");
    }

    #[test]
    fn seven_days_stay_and_the_last_full_one() {
        let m = game("days");
        let record = |n: usize| { let all: Map<String, Value> = (0..n).map(|i| (i.to_string(), Value::Null)).collect(); crate::files::put(&m.at("record/a1.json"), serde_json::json!({ "places": all }).to_string().as_bytes()).unwrap(); };
        let days = || m.backups().into_iter().map(|b| b.0[8..].to_string()).collect::<Vec<_>>().join(" ");
        for d in 0..10 { record(100 + d); for n in ["tracks/x.jsonl", "lost/a.json", "sets/0123456789abcdef/fedcba9876543210.jpg"] { crate::files::put(&m.at(n), b"{}").unwrap(); } assert!(m.back_up(d as u64 * DAY_MS).unwrap().0); }
        assert_eq!(days(), "04 05 06 07 08 09 10");
        assert_eq!(unzip(&std::fs::read(&m.backups()[0].1).unwrap()).unwrap().iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["record/a1.json"]);
        record(20);
        for d in 10..20 { m.back_up(d * DAY_MS).unwrap(); }
        assert_eq!(days(), "10 14 15 16 17 18 19 20");
        // What is broken does not go in; the copy before it does.
        std::fs::write(m.at("record/a1.json"), b"{").unwrap();
        assert_eq!(m.back_up(20 * DAY_MS).unwrap(), (false, vec!["record/a1.json".to_string()]));
        crate::files::put(&m.at("record/a1.old"), br#"{"places":{"1":null}}"#).unwrap();
        assert!(m.back_up(20 * DAY_MS).unwrap().0);
        assert_eq!(places(&unzip(&std::fs::read(&m.backups().last().unwrap().1).unwrap()).unwrap()[0].1), 1);
    }

    #[test]
    fn days_and_names() {
        for (ms, d) in [(0, "1970-01-01"), (951_782_400_000, "2000-02-29"), (1_798_675_200_000, "2026-12-31"), (1_798_761_600_000, "2027-01-01"), (4_107_542_400_000, "2100-03-01")] { assert_eq!(day(ms), d); }
        let all: std::collections::BTreeSet<String> = (0..1000).map(|_| id()).collect();
        assert!(all.len() == 1000 && all.iter().all(|i| i.len() == 16));
        let mut z = Zip::default();
        for (n, b) in [("空/图.png", &[7u8; 3][..]), ("a", &[1; 5000]), ("none", b"")] { z.add(n, b).unwrap(); }
        let mut b = z.end();
        assert_eq!(unzip(&b).unwrap().iter().map(|f| (f.0.as_str(), f.1.len())).collect::<Vec<_>>(), [("空/图.png", 3), ("a", 5000), ("none", 0)]);
        let n = b.len();
        b[42] ^= 1;
        assert!(unzip(&b).is_err() && unzip(&b[..n - 1]).is_err() && unzip(b"").is_err());
    }
}
