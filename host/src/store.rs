//! What a plugin keeps: names and bytes. Also used for facts that outlast a restart.
//!
//! The small values lie together in one file. A large one lies in a file of its own, in the folder `.apart` beside it: a list of some megabytes
//! is not written again whenever a small thing changes.
//!
//! A damaged file is never taken for an empty one: the last good copy is used and the damaged one is set aside.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"BUOYKV1\n";
/// All values of one plugin together. Photos belong into a data source.
const MOST: usize = 32 << 20;
/// A value of this length lies in a file of its own.
const APART: usize = 4096;

pub struct Store {
    path: PathBuf, all: BTreeMap<String, Vec<u8>>, size: usize,
    /// The file of the small ones is to be written, and whether it is there at all: it is, wherever something is kept.
    changed: bool, there: bool,
    /// Large values may lie apart. Not where one file is taken for the whole of it.
    wide: bool,
    /// Which lie apart; of those, which are to be written; and the files of those that are no more.
    apart: BTreeSet<String>, put: BTreeSet<String>, gone: BTreeMap<String, PathBuf>,
}

type All = BTreeMap<String, Vec<u8>>;
/// One file with the copy before it. Also tells what was wrong with it, for the log. An error if it is there and cannot be read: going on
/// without it would soon write over it.
fn whole(path: &Path) -> Result<(All, Option<String>), String> {
    let old = path.with_extension("old");
    // A virus scanner or a backup may have it open for a moment.
    let read = |p: &Path| {
        for _ in 0..10 { match load(p) { Err(Bad::Busy(_)) => std::thread::sleep(std::time::Duration::from_millis(100)), r => return r } }
        load(p)
    };
    Ok(match (read(path), read(&old)) {
        (Ok(Some(a)), _) => (a, None),
        (Err(Bad::Busy(e)), _) => return Err(format!("{}: {e}", path.display())),
        (_, Err(Bad::Busy(e))) => return Err(format!("{}: {e}", old.display())),
        (Ok(None), Ok(None)) => (BTreeMap::new(), None),
        // Missing, but its last copy is there: the computer stopped between the two renames of `save`.
        (Ok(None), Ok(Some(a))) => (a, None),
        (bad, copy) => {
            let aside = path.with_extension("damaged");
            let kept = std::fs::rename(path, &aside).is_ok();
            let why = match (&bad, &copy) { (Err(Bad::Damaged(e)), _) | (_, Err(Bad::Damaged(e))) => *e, _ => "" };
            let used = if let Ok(Some(_)) = copy { "went back to the copy before it" } else { "there is no good copy, beginning empty" };
            (copy.ok().flatten().unwrap_or_default(), Some(format!("{}: {why}; {used}{}", path.display(), if kept { ", kept it as .damaged" } else { "" })))
        }
    })
}
/// The folder of those that lie apart, with a name that nothing else has, and the file of one: named after its name, which may be anything.
fn folder(path: &Path) -> PathBuf { path.with_extension("apart") }
fn file(path: &Path, key: &str) -> PathBuf { folder(path).join(format!("{:016x}.bin", sum(key.as_bytes()))) }
fn written<'a>(all: impl Iterator<Item = (&'a String, &'a Vec<u8>)>) -> Vec<u8> {
    let mut b = MAGIC.to_vec();
    for (k, v) in all { for part in [k.as_bytes(), v] { b.extend((part.len() as u32).to_le_bytes()); b.extend(part); } }
    b.extend(sum(&b).to_le_bytes());
    b
}
/// All files of the store at `path` that are there, for whoever copies one.
pub fn files(path: &Path) -> Vec<PathBuf> {
    let mut apart: Vec<PathBuf> = std::fs::read_dir(folder(path)).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "bin" || e == "old") && f.file_stem().is_some_and(|s| s.len() == 16)).collect();
    apart.sort();
    [path.to_path_buf(), path.with_extension("old")].into_iter().chain(apart).filter(|f| f.is_file()).collect()
}

impl Store {
    /// Also tells what was wrong with the files, for the log.
    pub fn open(path: PathBuf) -> Result<(Store, Option<String>), String> {
        let (mut all, told) = whole(&path)?;
        let (mut apart, mut told) = (BTreeSet::new(), Vec::from_iter(told));
        let names: BTreeSet<PathBuf> = files(&path).into_iter().skip_while(|f| f.parent() == path.parent()).map(|f| f.with_extension("bin")).collect();
        for f in names {
            let (one, bad) = whole(&f)?;
            told.extend(bad);
            // It is the newer one where both have it: a value that grew was written here first, and then taken out there.
            for (k, v) in one { if file(&path, &k) == f { apart.insert(k.clone()); all.insert(k, v); } }
        }
        let size = all.iter().map(|(k, v)| k.len() + v.len()).sum();
        let there = path.is_file();
        Ok((Store { path, all, size, changed: false, there, wide: false, apart, put: BTreeSet::new(), gone: BTreeMap::new() }, (!told.is_empty()).then(|| told.join("; "))))
    }
    /// From now on large values lie apart, also those that it has already.
    pub fn wide(mut self) -> Store {
        self.wide = true;
        let large: Vec<String> = self.all.iter().filter(|(k, v)| v.len() >= APART && !self.apart.contains(*k)).map(|(k, _)| k.clone()).collect();
        for k in large { if self.alone(&k) { self.apart.insert(k.clone()); self.put.insert(k); self.changed = true; } }
        self
    }
    /// No other name has the same file.
    fn alone(&self, key: &str) -> bool { let f = file(&self.path, key); !self.apart.iter().any(|k| k != key && file(&self.path, k) == f) }
    pub fn get(&self, key: &str) -> Option<&Vec<u8>> { self.all.get(key) }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> { self.all.iter() }
    pub fn set(&mut self, key: &str, value: Option<&[u8]>) -> Result<(), String> {
        if self.all.get(key).map(|v| v.as_slice()) == value { return Ok(()); }
        let had = self.all.get(key).map_or(0, |v| key.len() + v.len());
        let size = self.size - had + value.map_or(0, |v| key.len() + v.len());
        if size > MOST { return Err(format!("the store would hold {} MB, {} are allowed", size >> 20, MOST >> 20)); }
        let own = self.apart.contains(key);
        match value {
            // Once apart it stays so, however short it becomes: nothing is ever moved back.
            Some(v) if own || self.wide && v.len() >= APART && self.alone(key) => {
                // It lay among the small ones.
                if !own && had > 0 { self.changed = true; }
                self.apart.insert(key.into());
                self.put.insert(key.into());
                self.gone.remove(key);
                self.all.insert(key.into(), v.to_vec());
            }
            Some(v) => { self.changed = true; self.all.insert(key.into(), v.to_vec()); }
            None if own => { self.apart.remove(key); self.put.remove(key); self.gone.insert(key.into(), file(&self.path, key)); self.all.remove(key); }
            None => { self.changed = true; self.all.remove(key); }
        }
        self.size = size;
        Ok(())
    }
    pub fn changed(&self) -> bool { self.changed || !self.put.is_empty() || !self.gone.is_empty() }
    /// What is to be written, so that the writing itself can happen elsewhere: only what has changed.
    pub fn take(&mut self) -> Option<Page> {
        if !self.changed() { return None; }
        let put = std::mem::take(&mut self.put).into_iter().map(|k| Part { file: file(&self.path, &k), bytes: Some(written(self.all.get_key_value(&k).into_iter())), key: k });
        let parts: Vec<Part> = put.chain(std::mem::take(&mut self.gone).into_iter().map(|(key, file)| Part { file, bytes: None, key })).collect();
        let small = (std::mem::take(&mut self.changed) || !self.there).then(|| written(self.all.iter().filter(|(k, _)| !self.apart.contains(*k))));
        self.there = true;
        Some(Page { path: self.path.clone(), whole: small.is_some(), bytes: small.unwrap_or_default(), parts, rev: None })
    }
    pub fn has(&self, p: &Page) -> bool { p.path == self.path }
    /// The writing failed: try again later, if this is whose page it was. All of it: some of it may be on the disk.
    pub fn again(&mut self, p: &Page) {
        if !self.has(p) { return }
        self.changed = true;
        for part in &p.parts {
            match (part.bytes.is_some(), self.apart.contains(&part.key)) {
                (true, true) => { self.put.insert(part.key.clone()); }
                (false, false) => { self.gone.insert(part.key.clone(), part.file.clone()); }
                // It has been taken away or set again since, and that is to be written anyway.
                _ => {}
            }
        }
    }
}

/// A value in a file of its own, or the end of one.
struct Part { file: PathBuf, key: String, bytes: Option<Vec<u8>> }
/// One file as it is to be. `rev`: how often it has changed, where that is counted. Of a store, those of its files that have changed.
pub struct Page { path: PathBuf, bytes: Vec<u8>, whole: bool, parts: Vec<Part>, rev: Option<u64> }

/// At every moment there is a whole file: the new one, or the one before.
fn lay(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    let new = path.with_extension("new");
    // Half a file is of no use, and on a full disk it would hold the last room there is.
    std::fs::File::create(&new).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all())).inspect_err(|_| { let _ = std::fs::remove_file(&new); })?;
    if path.exists() { std::fs::rename(path, path.with_extension("old"))?; }
    std::fs::rename(&new, path)
}
/// The copy first: if the computer stops between the two, the value is still there, as it was before.
fn end(path: &Path) -> std::io::Result<()> {
    for f in [path.with_extension("old"), path.to_path_buf()] { match std::fs::remove_file(&f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} } }
    Ok(())
}

impl Page {
    pub fn new(path: PathBuf, bytes: Vec<u8>) -> Page { Page { path, bytes, whole: true, parts: vec![], rev: None } }
    pub fn change(self, rev: u64) -> Page { Page { rev: Some(rev), ..self } }
    pub fn is(&self, path: &Path) -> bool { self.path == path }
    /// For the log, once it is on the disk.
    pub fn said(&self, ms: f64) -> String {
        let all: Vec<_> = self.path.components().rev().take(3).map(|c| c.as_os_str().to_string_lossy()).collect();
        let bytes = self.bytes.len() + self.parts.iter().filter_map(|p| p.bytes.as_ref()).map(|b| b.len()).sum::<usize>();
        format!("stored {}, {bytes} bytes in {ms:.0} ms{}", all.into_iter().rev().collect::<Vec<_>>().join("/"), self.rev.map_or(String::new(), |n| format!(", change {n}")))
    }
    /// Those apart first: a value that grew is in its own file before it leaves the one of the small ones.
    pub fn write(&self) -> Result<(), String> {
        for p in &self.parts { match &p.bytes { Some(b) => lay(&p.file, b), None => end(&p.file) }.map_err(|e| format!("{}: {e}", p.file.display()))?; }
        if self.whole { lay(&self.path, &self.bytes).map_err(|e| format!("{}: {e}", self.path.display()))?; }
        Ok(())
    }
}

enum Bad { Busy(String), Damaged(&'static str) }

fn load(path: &Path) -> Result<Option<BTreeMap<String, Vec<u8>>>, Bad> {
    let b = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Bad::Busy(e.to_string())),
    };
    parse(&b).map(Some)
}
/// Whether these are the bytes of a whole one.
pub fn good(b: &[u8]) -> bool { parse(b).is_ok() }
fn parse(b: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, Bad> {
    let body = b.len().checked_sub(8).filter(|_| b.starts_with(MAGIC)).ok_or(Bad::Damaged("not a store"))?;
    if sum(&b[..body]).to_le_bytes() != b[body..] { return Err(Bad::Damaged("damaged")); }
    let (mut at, mut all) = (MAGIC.len(), BTreeMap::new());
    let mut part = || {
        let n = u32::from_le_bytes(b[..body].get(at..at + 4)?.try_into().ok()?) as usize;
        at += 4 + n;
        b[..body].get(at - n..at)
    };
    while let Some(k) = part() {
        let v = part().ok_or(Bad::Damaged("ends too early"))?;
        all.insert(String::from_utf8(k.to_vec()).map_err(|_| Bad::Damaged("a name that is not text"))?, v.to_vec());
    }
    Ok(all)
}

/// FNV-1a: finds damage, not malice.
pub fn sum(b: &[u8]) -> u64 { b.iter().fold(0xcbf2_9ce4_8422_2325, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3)) }

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("buoy-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn keeps_and_forgets() {
        let p = folder("keeps").join("store.bin");
        let (mut s, told) = Store::open(p.clone()).unwrap();
        assert!(told.is_none() && s.take().is_none());
        s.set("a", Some(b"one")).unwrap();
        s.set("空", Some(&[0, 1, 2])).unwrap();
        s.set("b", Some(b"")).unwrap();
        s.take().unwrap().write().unwrap();
        s.set("a", None).unwrap();
        s.set("b", Some(b"")).unwrap();
        s.take().unwrap().write().unwrap();
        assert!(!s.changed());
        let (s, told) = Store::open(p).unwrap();
        assert!(told.is_none());
        assert_eq!(s.iter().map(|(k, v)| (k.as_str(), v.len())).collect::<Vec<_>>(), [("b", 0), ("空", 3)]);
        assert!(Store::open(folder("big").join("x")).unwrap().0.set("big", Some(&vec![0; MOST + 1])).is_err());
    }

    #[test]
    fn a_damaged_file_does_not_cost_what_was_kept() {
        let p = folder("damaged").join("store.bin");
        let (mut s, _) = Store::open(p.clone()).unwrap();
        for v in [b"1", b"2"] { s.set("n", Some(v)).unwrap(); s.take().unwrap().write().unwrap(); }
        for broken in [&b""[..], b"BUOYKV1\n", &std::fs::read(&p).unwrap()[..20]] {
            std::fs::write(&p, broken).unwrap();
            let (s, told) = Store::open(p.clone()).unwrap();
            assert_eq!(s.get("n").unwrap(), b"1");
            assert!(told.unwrap().contains("copy before"));
            assert!(p.with_extension("damaged").exists() && !p.exists());
        }
        // The next start, before anything was written again.
        assert_eq!(Store::open(p).unwrap().0.get("n").unwrap(), b"1");
    }

    fn wide(p: &Path) -> Store { Store::open(p.to_path_buf()).unwrap().0.wide() }
    fn bytes(p: &Page) -> usize { p.bytes.len() + p.parts.iter().filter_map(|p| p.bytes.as_ref()).map(|b| b.len()).sum::<usize>() }

    /// A plugin keeps its list of places, megabytes of it, beside where the player has been, which changes every few seconds: each of
    /// those changes wrote the list again.
    #[test]
    fn a_small_change_writes_little() {
        let p = folder("little").join("store.bin");
        let list = vec![7u8; 1 << 20];
        // As every player has it from the versions before: all in one file.
        let (mut s, _) = Store::open(p.clone()).unwrap();
        for (k, v) in [("places.json", &list[..]), ("known", b"1"), ("got", b"[1]")] { s.set(k, Some(v)).unwrap(); }
        s.take().unwrap().write().unwrap();
        let mut s = wide(&p);
        let first = s.take().expect("the list moves out at once");
        assert!(bytes(&first) > list.len());
        // The computer stops in the middle of that: the list is in both, and nothing is lost.
        for part in &first.parts { lay(&part.file, part.bytes.as_ref().unwrap()).unwrap(); }
        assert_eq!(wide(&p).get("places.json").unwrap(), &list);
        first.write().unwrap();
        assert!(std::fs::metadata(&p).unwrap().len() < 100, "the list has left the file of the small ones");
        for n in 2..5u8 {
            s.set("known", Some(&[n])).unwrap();
            let page = s.take().unwrap();
            assert!(bytes(&page) < 100, "{} bytes for one that changed", bytes(&page));
            page.write().unwrap();
        }
        let mut s = wide(&p);
        assert_eq!((s.get("places.json").unwrap(), s.get("known").unwrap().as_slice(), s.get("got").unwrap().as_slice()), (&list, &[4u8][..], &b"[1]"[..]));
        assert!(s.take().is_none(), "nothing is written that has not changed");
        // Whoever copies it takes all of it, and one that opens it without knowing of files apart reads all of it.
        let copy = folder("little-copy");
        for f in files(&p) { let to = copy.join(f.strip_prefix(p.parent().unwrap()).unwrap()); std::fs::create_dir_all(to.parent().unwrap()).unwrap(); std::fs::copy(f, to).unwrap(); }
        assert_eq!(Store::open(copy.join("store.bin")).unwrap().0.get("places.json").unwrap(), &list);
    }

    #[test]
    fn what_lies_apart_changes_ends_and_comes_again() {
        let p = folder("apart").join("store.bin");
        let (one, two) = (vec![1u8; APART], vec![2u8; APART * 2]);
        let mut s = wide(&p);
        s.set("list", Some(&one)).unwrap();
        s.take().unwrap().write().unwrap();
        assert!(p.is_file(), "the file of the small ones is there wherever something is kept: by it the program knows a store");
        // It becomes short: it stays where it is, and the small ones are not written for it.
        s.set("list", Some(b"short")).unwrap();
        let page = s.take().unwrap();
        assert!(!page.whole && page.parts.len() == 1);
        page.write().unwrap();
        assert_eq!(wide(&p).get("list").unwrap(), b"short");
        // Taken away and set again before anything is written: the writing fails once, and is tried again.
        s.set("list", None).unwrap();
        let failed = s.take().unwrap();
        s.set("list", Some(&two)).unwrap();
        s.again(&failed);
        s.take().unwrap().write().unwrap();
        assert_eq!(wide(&p).get("list").unwrap(), &two);
        // Gone for good, with its copy: it does not come back at the next start.
        s.set("list", None).unwrap();
        s.take().unwrap().write().unwrap();
        assert!(wide(&p).get("list").is_none() && files(&p).iter().all(|f| f.parent() == p.parent()));
        // A damaged one costs only what was changed last, and says so.
        for v in [&one, &two] { s.set("list", Some(v)).unwrap(); s.take().unwrap().write().unwrap(); }
        std::fs::write(file(&p, "list"), b"half").unwrap();
        let (s, told) = Store::open(p.clone()).unwrap();
        assert_eq!(s.get("list").unwrap(), &one);
        assert!(told.unwrap().contains("copy before"));
    }
}
