//! Where each plugin on this PC has come from, as the program saw it when it came in: `data/origins.json`.
//!
//! Only what the plaza has fetched is ours or the community's. A plugin cannot say so of itself, and one whose files were changed since
//! is one that somebody has put there, whatever it is called.

use crate::files;
use crate::package::{Deeds, Whole};
use crate::shop::{self, Index};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via { Ours, Community, #[default] Import }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub from: Via,
    /// "owner/name" on GitHub, if it came from there: that is where its next version is.
    pub repo: String,
    /// Of its plugin.toml and plugin.wasm, and those of its parts, as they came.
    pub print: String,
    /// When it came first, in Unix milliseconds: of two strangers that do not go together the later has to give way.
    pub since: u64,
    /// What the player knows that it does.
    pub deeds: Deeds,
}
impl Origin {
    /// Whose what it has kept is. A collection that came over GitHub and through the community's list is the same one.
    pub fn line(&self) -> String { match self.from { Via::Ours => "ours".into(), _ if self.repo.is_empty() => "file".into(), _ => self.repo.to_lowercase() } }
}

/// What tells one state of a plugin from every other.
pub fn print<'a>(files: impl IntoIterator<Item = &'a [u8]>) -> String {
    let mut h = Sha256::new();
    for b in files { h.update((b.len() as u64).to_le_bytes()); h.update(b); }
    crate::seal::hex(&h.finalize())
}

type Stamp = Vec<Option<(u64, SystemTime)>>;

/// By the plugin's id. One that was taken away stays: what it has kept is still there, and is not for another of that name.
pub struct Origins { file: PathBuf, all: BTreeMap<String, Origin>, /// There was no such file: it is the first time that anybody asks.
    pub first: bool, prints: BTreeMap<PathBuf, (Stamp, String)> }

impl Origins {
    pub fn read(data: &Path) -> Origins {
        let file = data.join("origins.json");
        let all = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Origins { file, first: all.is_none(), all: all.unwrap_or_default(), prints: BTreeMap::new() }
    }
    pub fn get(&self, id: &str) -> Option<&Origin> { self.all.get(id) }
    pub fn from(&self, id: &str) -> Via { self.get(id).map_or(Via::Import, |o| o.from) }
    /// Written down before it counts: what cannot be kept would be another's at the next start.
    pub fn put(&mut self, id: &str, o: Origin) -> Result<(), String> {
        if self.all.get(id) == Some(&o) { return Ok(()); }
        let old = self.all.insert(id.into(), o);
        let done = self.write();
        if done.is_err() { match old { Some(o) => self.all.insert(id.into(), o), None => self.all.remove(id) }; }
        done
    }
    fn write(&self) -> Result<(), String> { files::put(&self.file, &serde_json::to_vec_pretty(&self.all).map_err(|e| e.to_string())?) }

    /// Read anew only when one of these files is another: the folders are looked at every few seconds.
    pub fn print(&mut self, folder: &Path, w: &Whole) -> Result<String, String> {
        let names = w.files();
        let stamp: Stamp = names.iter().map(|f| folder.join(f).metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?)))).collect();
        if let Some((s, p)) = self.prints.get(folder) && *s == stamp { return Ok(p.clone()); }
        let all = names.iter().map(|f| std::fs::read(folder.join(f)).map_err(|e| format!("{f}: {e}"))).collect::<Result<Vec<_>, _>>()?;
        let p = print(all.iter().map(Vec::as_slice));
        self.prints.insert(folder.into(), (stamp, p.clone()));
        Ok(p)
    }

    /// Before 0.3.1 nothing was written down, and everything came from our list or was put there by hand. Once, for the plugins that are there then.
    pub fn begin(&mut self, there: &[(PathBuf, Whole)], list: &Index, now: u64) -> Result<(), String> {
        if !std::mem::take(&mut self.first) { return Ok(()); }
        for (folder, w) in there {
            let m = &w.is;
            let Some(p) = list.plugin(&m.id) else { continue };
            // The list is never older than what came from it, and says nothing any more of the files of an older one.
            if shop::later(&p.package.version, &m.version) { let print = self.print(folder, w)?; self.all.entry(m.id.clone()).or_insert(Origin { from: Via::Ours, print, since: now, deeds: Deeds::of(w), ..Origin::default() }); }
        }
        self.write()
    }

    /// One that lies there: ours if every file is as our list has it, whoever put it there; else as it was written down, or put there by somebody.
    pub fn of(&mut self, folder: &Path, w: &Whole, list: &Index, now: u64) -> Result<Origin, String> {
        let (m, print) = (&w.is, self.print(folder, w)?);
        let old = self.get(&m.id);
        if let Some(o) = old && o.print == print && o.from == Via::Ours { return Ok(o.clone()); }
        let same = |f: &shop::File| std::fs::read(folder.join(&f.name)).is_ok_and(|b| crate::seal::hex(&Sha256::digest(b)) == f.sha256);
        if list.plugin(&m.id).is_some_and(|p| p.package.version == m.version && w.files().iter().all(|n| p.package.files.iter().any(|f| f.name == *n)) && p.package.files.iter().all(same)) {
            return Ok(Origin { from: Via::Ours, print, since: now, deeds: Deeds::of(w), ..Origin::default() });
        }
        if let Some(o) = old && o.print == print { return Ok(o.clone()); }
        // Another state of a stranger's put in its place, by its author most likely: it goes on with what was kept.
        let (repo, since) = old.filter(|o| o.from != Via::Ours).map(|o| (o.repo.clone(), o.since)).unwrap_or((String::new(), now));
        Ok(Origin { from: Via::Import, repo, print, since, deeds: Deeds::of(w) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::For;
    use serde_json::json;
    const FILES: [&str; 2] = ["plugin.toml", "plugin.wasm"];

    struct Home(PathBuf);
    impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn home(name: &str) -> Home { let d = std::env::temp_dir().join(format!("buoy-origins-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); Home(d) }
    fn put(h: &Home, id: &str, version: &str, wasm: &[u8]) -> (PathBuf, Whole) {
        let (toml, folder) = (format!("id = \"{id}\"\nname = \"a\"\nversion = \"{version}\"\ninterface = \"0.3\"\n[game]\nid = \"g\"\nwindow = {{ title = [\"G\"] }}\n"), h.0.join("plugins").join(id));
        for (f, b) in [("plugin.toml", toml.as_bytes()), ("plugin.wasm", wasm)] { files::put(&folder.join(f), b).unwrap(); }
        (folder.clone(), Whole::at(&folder, For::Player).unwrap())
    }
    fn list(all: &[(&str, &str, &(PathBuf, Whole))]) -> Index {
        let sha = |p: &Path| crate::seal::hex(&Sha256::digest(std::fs::read(p).unwrap()));
        serde_json::from_value(json!({ "serial": 1, "plugins": all.iter().map(|(id, v, at)| json!({ "id": id, "version": v, "files": FILES.map(|f| json!({ "name": f, "at": f, "size": 1, "sha256": sha(&at.0.join(f)) })) })).collect::<Vec<_>>() })).unwrap()
    }

    #[test]
    fn what_was_there_before() {
        let h = home("before");
        let (same, old, mine) = (put(&h, "same", "1.0", b"a"), put(&h, "old", "1.0", b"b"), put(&h, "mine", "1.0", b"c"));
        let (changed, ahead) = (put(&h, "changed", "1.0", b"d"), put(&h, "ahead", "9.0", b"e"));
        let other = put(&h, "other", "1.0", b"x");
        let l = list(&[("same", "1.0", &same), ("old", "1.1", &other), ("changed", "1.0", &other), ("ahead", "1.0", &ahead)]);
        let all = [same, old, mine, changed, ahead];
        let mut o = Origins::read(&h.0);
        o.begin(&all, &l, 5).unwrap();
        let kinds = |o: &mut Origins| all.iter().map(|(f, m)| o.of(f, m, &l, 6).unwrap().from).collect::<Vec<_>>();
        let right = [Via::Ours, Via::Ours, Via::Import, Via::Import, Via::Import];
        assert_eq!(kinds(&mut o), right);
        // An older one only once: what comes by hand later is nobody's, though the list has one of that name.
        let mut o = Origins::read(&h.0);
        let late = put(&h, "late", "1.0", b"f");
        o.begin(std::slice::from_ref(&late), &list(&[("late", "1.1", &late)]), 7).unwrap();
        assert_eq!((kinds(&mut o), o.of(&late.0, &late.1, &list(&[("late", "1.1", &late)]), 7).unwrap().from), (right.to_vec(), Via::Import));
        // What is ours to the last byte is ours, though it was written down as somebody's before there was a list.
        let (none, there) = (Index::default(), list(&[("late", "1.0", &late)]));
        let first = o.of(&late.0, &late.1, &none, 8).unwrap();
        o.put("late", first.clone()).unwrap();
        assert_eq!((first.from, o.of(&late.0, &late.1, &there, 9).unwrap().from), (Via::Import, Via::Ours));
        files::put(&late.0.join("plugin.wasm"), b"g").unwrap();
        assert_eq!(o.of(&late.0, &late.1, &there, 9).unwrap().from, Via::Import);
    }

    #[test]
    fn files_that_were_changed() {
        let h = home("changed");
        let (folder, m) = put(&h, "a", "1.0", b"a");
        let mut o = Origins::read(&h.0);
        let print = o.print(&folder, &m).unwrap();
        o.put("a", Origin { from: Via::Community, repo: "Some/One".into(), print, since: 3, deeds: Deeds::of(&m) }).unwrap();
        let none = Index::default();
        assert_eq!(o.of(&folder, &m, &none, 9).unwrap().from, Via::Community);
        put(&h, "a", "1.0", b"another");
        let now = o.of(&folder, &m, &none, 9).unwrap();
        assert_eq!((now.from, now.line().as_str(), now.since), (Via::Import, "some/one", 3));
        assert_eq!(Origins::read(&h.0).from("a"), Via::Community, "nothing is written by looking");
        o.put("a", Origin { from: Via::Ours, ..now }).unwrap();
        put(&h, "a", "1.0", b"a third");
        assert_eq!(o.of(&folder, &m, &none, 9).unwrap().line(), "file", "it gets nothing of ours");
    }
}
