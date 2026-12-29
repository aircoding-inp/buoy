//! The list of plugins by others that somebody has looked through, from the repository buoy-plugins. Its key is another than the shop's, and
//! it can say nothing but which packages there are and which are to stop: no program, no address of ours, no plugin of ours.

use crate::contract;
use crate::files;
use crate::manifest;
use crate::package::{self, Deeds};
use crate::seal::{self, Public, Secret};
use crate::shop::{Address, List};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

/// None until there is a key: then nobody is asked, and nothing of it is seen.
pub fn ours() -> Option<Address> { at(include_str!("community.key").trim()) }
/// `key`: the public half in hexadecimal digits.
pub fn at(key: &str) -> Option<Address> {
    let key: Public = seal::unhex(key)?.try_into().ok()?;
    let at = |s: &str| format!("https://{s}{{}}/index.json");
    Some(Address { urls: ["cdn.jsdelivr.net/gh/aircoding-inp/buoy-plugins@", "fastly.jsdelivr.net/gh/aircoding-inp/buoy-plugins@", "raw.githubusercontent.com/aircoding-inp/buoy-plugins/"].map(at).to_vec(), branch: "main", key })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Community { /// Counts up with every list.
    pub serial: u64, pub plugins: Vec<Entry>, pub stopped: Vec<Stop> }
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Entry {
    pub id: String, pub name: String, pub author: String, pub about: String, pub tags: Vec<String>, pub version: String, pub interface: String,
    /// "owner/name" on GitHub.
    pub repo: String,
    /// The package: where it is below the list, its size and its SHA-256.
    pub at: String, pub size: u64, pub sha256: String,
    /// Its picture, beside the package, for whoever has not fetched that.
    pub cover: Option<Cover>,
    /// The facts without which it does not begin.
    pub needs: Vec<String>, pub deeds: Deeds,
    /// Tried on a phone, or without anything that a phone has otherwise.
    pub phone: bool,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Cover { pub at: String, pub sha256: String }
/// A plugin that is to stop on every PC, and why, in Chinese: the player reads it. `prints`: these states of it (see origins.rs); none: all.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Stop { pub id: String, pub prints: Vec<String>, pub why: String }
impl Stop {
    pub fn meets(all: &[Stop], id: &str, print: &str) -> Option<String> { all.iter().find(|s| s.id == id && (s.prints.is_empty() || s.prints.iter().any(|p| p == print))).map(|s| s.why.clone()) }
}

impl List for Community {
    fn read(text: &[u8], key: &Public) -> Result<Community, String> {
        let c: Community = serde_json::from_slice(seal::opened(text, key)?).map_err(|e| e.to_string())?;
        for p in &c.plugins {
            if let Some(e) = manifest::wrong("list", &p.id) { return Err(e); }
            for at in [Some(&p.at), p.cover.as_ref().map(|c| &c.at)].into_iter().flatten() { if !files::plain(at) { return Err(format!("no name for a file: {at}")); } }
            // It becomes the name of a file.
            if p.cover.as_ref().is_some_and(|c| c.sha256.len() != 64 || !c.sha256.bytes().all(|b| b.is_ascii_hexdigit())) { return Err(format!("{}: the picture has no SHA-256", p.id)); }
        }
        Ok(c)
    }
    fn serial(&self) -> u64 { self.serial }
}
impl Community {
    pub fn plugin(&self, id: &str) -> Option<&Entry> { self.plugins.iter().find(|p| p.id == id) }
    /// Where a file of it is, on each server.
    pub fn from(&self, at: &Address, file: &str) -> Vec<String> { at.urls.iter().map(|u| u.replace("{}", &format!("s{}", self.serial)).replace("index.json", file)).collect() }
    pub fn sealed(list: &Value, key: &Secret) -> Result<Vec<u8>, String> { crate::shop::Index::sealed(list, key) }
}
impl Entry { /// Whether this program can run it.
    pub fn fits(&self) -> bool { contract::parts(&self.interface).is_some_and(manifest::offered) } }

// ---- for the maintainer, by way of `buoy-dev community`

/// What a person has said yes to, one file for each plugin: `plugins/<id>.json`. All else that the list says is read from the package.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Taken { repo: String, #[serde(default)] phone: bool, /// The newest first.
    versions: Vec<Version> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Version { version: String, sha256: String }

/// Makes `index.json` and the pictures beside the packages of what lies in the repository buoy-plugins, with the next number, and seals it.
pub fn fill(folder: &Path, taken: &package::Taken, secret: &Path) -> Result<u64, String> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let secret: Secret = seal::unhex(String::from_utf8_lossy(&read(secret)?).trim()).and_then(|k| k.try_into().ok()).ok_or("the secret is 192 hex digits")?;
    let public: Public = secret[..64].try_into().map_err(|_| "")?;
    let to = folder.join("index.json");
    let old = if to.exists() { Community::read(&read(&to)?, &public)? } else { Community::default() };
    let mut files: Vec<_> = std::fs::read_dir(folder.join("plugins")).map_err(|e| format!("plugins: {e}"))?.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let mut plugins = vec![];
    for f in files {
        let say = |e: String| format!("{}: {e}", f.display());
        let id = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let t: Taken = serde_json::from_slice(&read(&f)?).map_err(|e| say(e.to_string()))?;
        let v = t.versions.first().ok_or_else(|| say("no version".into()))?;
        let beside = |name: &str| format!("packages/{id}/{}/{name}", v.version);
        let at = beside(package::FILE);
        let zip = read(&folder.join(&at))?;
        if package::print(&zip) != v.sha256 { return Err(say(format!("{at} is another file than the one that was looked through"))); }
        let (m, _) = package::examine(&zip, taken).map_err(&say)?;
        if m.id != id || m.version != v.version { return Err(say(format!("the package is {} {}", m.id, m.version))); }
        let all = package::open(&zip).map_err(|b| say(b.why))?;
        let cover = package::cover(|n| all.contains_key(n)).map(|n| (beside(n), &all[n]));
        if let Some((at, b)) = &cover { files::put(&folder.join(at), b)?; }
        let cover = cover.map(|(at, b)| Cover { at, sha256: package::print(b) });
        plugins.push(json!({ "id": id, "name": m.name, "author": m.author, "about": m.about, "tags": m.tags, "cover": cover, "version": m.version, "interface": m.interface, "repo": t.repo, "at": at, "size": zip.len(), "sha256": v.sha256, "needs": m.needs, "deeds": Deeds::of(&m), "phone": t.phone }));
    }
    let stopped: Vec<Stop> = serde_json::from_slice(&read(&folder.join("stopped.json"))?).map_err(|e| format!("stopped.json: {e}"))?;
    if stopped.iter().any(|s| s.id.is_empty() || s.why.trim().is_empty()) { return Err("stopped.json: an id and the reason, which the player reads".into()); }
    let sealed = Community::sealed(&json!({ "serial": old.serial + 1, "plugins": plugins, "stopped": stopped }), &secret)?;
    let new = Community::read(&sealed, &public)?;
    files::put(&to, &sealed)?;
    Ok(new.serial)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slip in the file would make the community vanish without a word.
    #[test]
    fn its_key_is_one_of_its_own() { assert!(ours().is_some_and(|a| a.key != crate::shop::ours().key)); }

    #[test]
    fn it_can_only_name_packages() {
        let key = seal::new().unwrap();
        let public: Public = key[..64].try_into().unwrap();
        let list = json!({ "serial": 4, "program": { "version": "9" }, "plugins": [{ "id": "a", "version": "1.0", "interface": "0.3.9", "at": "packages/a/1.0/buoy-plugin.zip", "cover": { "at": "packages/a/1.0/cover.png", "sha256": "0".repeat(64) }, "deeds": { "keys": [["Go", "Alt+G"]] } }], "stopped": [{ "id": "b", "why": "w" }, { "id": "c", "prints": ["1"], "why": "v" }] });
        let c = Community::read(&Community::sealed(&list, &key).unwrap(), &public).unwrap();
        let p = c.plugin("a").unwrap();
        assert!(c.serial() == 4 && p.fits() && p.deeds.keys.len() == 1);
        assert_eq!(c.from(&Address { urls: vec!["https://x/p@{}/index.json".into()], branch: "main", key: public }, &p.at), ["https://x/p@s4/packages/a/1.0/buoy-plugin.zip"]);
        let stops = |id: &str, print: &str| Stop::meets(&c.stopped, id, print);
        assert_eq!((stops("b", "x"), stops("c", "1"), stops("c", "2"), stops("a", "1")), (Some("w".into()), Some("v".into()), None, None));
        for (from, to) in [("packages/", "../"), ("packages/a/1.0/cover", "../cover"), ("0000", "../0"), ("\"a\"", "\"../a\"")] { assert!(Community::read(&Community::sealed(&serde_json::from_str(&list.to_string().replace(from, to)).unwrap(), &key).unwrap(), &public).is_err()); }
        assert!(Community::read(&Community::sealed(&list, &seal::new().unwrap()).unwrap(), &public).is_err(), "another's seal");
    }
}
