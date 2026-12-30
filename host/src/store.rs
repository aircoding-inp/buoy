//! What a plugin keeps: names and bytes, in one file. Also used for facts that outlast a restart.
//!
//! A damaged file is never taken for an empty one: the last good copy is used and the damaged one is set aside.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"BUOYKV1\n";
/// All values of one plugin together: they are written as a whole at every change. Photos belong into a data source.
const MOST: usize = 32 << 20;

pub struct Store { path: PathBuf, all: BTreeMap<String, Vec<u8>>, size: usize, changed: bool }

impl Store {
    /// Also tells what was wrong with the file, for the log. An error if it is there and cannot be read: going on without
    /// it would soon write over it.
    pub fn open(path: PathBuf) -> Result<(Store, Option<String>), String> {
        let old = path.with_extension("old");
        // A virus scanner or a backup may have it open for a moment.
        let read = |p: &Path| {
            for _ in 0..10 { match load(p) { Err(Bad::Busy(_)) => std::thread::sleep(std::time::Duration::from_millis(100)), r => return r } }
            load(p)
        };
        let (all, told) = match (read(&path), read(&old)) {
            (Ok(Some(a)), _) => (a, None),
            (Err(Bad::Busy(e)), _) => return Err(format!("{}: {e}", path.display())),
            (_, Err(Bad::Busy(e))) => return Err(format!("{}: {e}", old.display())),
            (Ok(None), Ok(None)) => (BTreeMap::new(), None),
            // Missing, but its last copy is there: the computer stopped between the two renames of `save`.
            (Ok(None), Ok(Some(a))) => (a, None),
            (bad, copy) => {
                let aside = path.with_extension("damaged");
                let kept = std::fs::rename(&path, &aside).is_ok();
                let why = match (&bad, &copy) { (Err(Bad::Damaged(e)), _) | (_, Err(Bad::Damaged(e))) => *e, _ => "" };
                let used = if let Ok(Some(_)) = copy { "went back to the copy before it" } else { "there is no good copy, beginning empty" };
                (copy.ok().flatten().unwrap_or_default(), Some(format!("{}: {why}; {used}{}", path.display(), if kept { ", kept it as .damaged" } else { "" })))
            }
        };
        let size = all.iter().map(|(k, v)| k.len() + v.len()).sum();
        Ok((Store { path, all, size, changed: false }, told))
    }
    pub fn get(&self, key: &str) -> Option<&Vec<u8>> { self.all.get(key) }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Vec<u8>)> { self.all.iter() }
    pub fn set(&mut self, key: &str, value: Option<&[u8]>) -> Result<(), String> {
        if self.all.get(key).map(|v| v.as_slice()) == value { return Ok(()); }
        let had = self.all.get(key).map_or(0, |v| key.len() + v.len());
        let size = self.size - had + value.map_or(0, |v| key.len() + v.len());
        if size > MOST { return Err(format!("the store would hold {} MB, {} are allowed", size >> 20, MOST >> 20)); }
        match value { Some(v) => { self.all.insert(key.into(), v.to_vec()); } None => { self.all.remove(key); } }
        self.size = size;
        self.changed = true;
        Ok(())
    }
    pub fn changed(&self) -> bool { self.changed }
    /// What is to be written, so that the writing itself can happen elsewhere.
    pub fn take(&mut self) -> Option<Page> {
        if !std::mem::take(&mut self.changed) { return None; }
        let mut b = MAGIC.to_vec();
        for (k, v) in &self.all { for part in [k.as_bytes(), v] { b.extend((part.len() as u32).to_le_bytes()); b.extend(part); } }
        b.extend(sum(&b).to_le_bytes());
        Some(Page { path: self.path.clone(), bytes: b })
    }
    /// The writing failed: try again later, if this is whose page it was.
    pub fn again(&mut self, p: &Page) { self.changed |= p.path == self.path; }
}

pub struct Page { path: PathBuf, bytes: Vec<u8> }

impl Page {
    /// At every moment there is a whole file: the new one, or the one before.
    pub fn write(&self) -> Result<(), String> {
        let go = || -> std::io::Result<()> {
            if let Some(d) = self.path.parent() { std::fs::create_dir_all(d)?; }
            let new = self.path.with_extension("new");
            let mut f = std::fs::File::create(&new)?;
            f.write_all(&self.bytes)?;
            f.sync_all()?;
            drop(f);
            if self.path.exists() { std::fs::rename(&self.path, self.path.with_extension("old"))?; }
            std::fs::rename(&new, &self.path)
        };
        go().map_err(|e| format!("{}: {e}", self.path.display()))
    }
}

enum Bad { Busy(String), Damaged(&'static str) }

fn load(path: &Path) -> Result<Option<BTreeMap<String, Vec<u8>>>, Bad> {
    let b = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Bad::Busy(e.to_string())),
    };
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
    Ok(Some(all))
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
}
