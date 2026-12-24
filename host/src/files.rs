//! Where the file is that a plugin names: in its folder, or on the list of one of its data sources.

use crate::manifest::Data;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Files { folder: PathBuf, sources: Vec<Source> }

struct Source { data: Data, dir: PathBuf, list: Option<HashMap<String, String>> }

pub enum Found {
    Here(PathBuf),
    /// Has to be fetched first.
    Far(Far),
    /// Nobody can say yet: this list has to be fetched first.
    List(Far),
    No,
}

/// Where a file is that can be read now.
#[derive(Clone, Debug, PartialEq)]
pub enum Where { Disk(PathBuf), Bytes(Arc<[u8]>) }
impl Where { pub fn read(&self) -> Result<Vec<u8>, String> { match self { Where::Bytes(b) => Ok(b.to_vec()), Where::Disk(p) => std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())) } } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far { /// Where it can be had, the first choice first.
    pub urls: Vec<String>, pub to: PathBuf }

/// Fetches from the network. The host asks only for what stands on a list.
pub trait Net: Send { fn get(&self, url: &str) -> Result<Vec<u8>, String>; }

/// Whole or not at all, also when the power fails: a file that is there counts as good.
pub fn put(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = to.with_added_extension("part");
    to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create(&part)).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&part, to)).map_err(|e| format!("{}: {e}", to.display()))
}

impl Files {
    /// `data`: the folder for what is fetched.
    pub fn new(folder: PathBuf, sources: &[Data], data: PathBuf) -> Files {
        Files { folder, sources: sources.iter().map(|d| Source { data: d.clone(), dir: data.join(&d.id), list: None }).collect() }
    }
    /// `made`: what the plugin has made itself, which can be a list too.
    pub fn find(&mut self, name: &str, made: impl Fn(&str) -> Option<Vec<u8>>) -> Found {
        if !plain(name) { return Found::No; }
        let own = self.folder.join(name);
        if own.is_file() { return Found::Here(own); }
        let mut list = None;
        for s in &mut self.sources {
            if s.list.is_none() {
                // Whatever is there is the list, if perhaps an empty one: fetching it again and again would not make it better.
                let own = std::fs::read(self.folder.join(&s.data.list)).ok().or_else(|| made(&s.data.list));
                s.list = own.or_else(|| std::fs::read(s.dir.join(&s.data.list)).ok()).map(|b| self::list(&b));
            }
            match &s.list {
                None => list = list.or(Some(s.far(&s.data.list, &s.data.list))),
                Some(l) => if let Some(address) = l.get(name) {
                    let to = s.dir.join(name);
                    return if to.is_file() { Found::Here(to) } else { Found::Far(s.far(address, name)) };
                },
            }
        }
        list.map_or(Found::No, Found::List)
    }
    /// The plugin has made this file anew: if it is a list, what stood on it no longer counts.
    pub fn made(&mut self, name: &str) { for s in &mut self.sources { if s.data.list == name { s.list = None; } } }
    /// Of the sources that are fetched as a whole: how many files there are, and those still missing: the name and where it goes.
    pub fn whole(&self) -> (usize, Vec<(String, PathBuf)>) {
        let mut all = (0, vec![]);
        for s in self.sources.iter().filter(|s| s.data.whole) {
            let names = std::fs::read(self.folder.join(&s.data.list)).map(|b| self::list(&b)).unwrap_or_default();
            all.0 += names.len();
            all.1.extend(names.into_keys().map(|n| { let to = s.dir.join(&n); (n, to) }).filter(|(n, to)| !self.folder.join(n).is_file() && !to.is_file()));
        }
        all.1.sort();
        all
    }
}

impl Source {
    fn far(&self, address: &str, name: &str) -> Far { Far { urls: self.data.from.all().iter().map(|f| format!("{}/{address}", f.trim_end_matches('/'))).collect(), to: self.dir.join(name) } }
}

/// A line for each file: its name, a tab, its address.
fn list(b: &[u8]) -> HashMap<String, String> {
    String::from_utf8_lossy(b).lines().filter_map(|l| l.split_once('\t')).map(|(n, a)| (n, a.trim())).filter(|(n, a)| plain(n) && plain(a)).map(|(n, a)| (n.to_string(), a.to_string())).collect()
}

/// A name below a folder, not a way out of it.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains([':', '\\']) && !name.split('/').any(|p| p == ".." || p == "." || p.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::From;
    fn none(_: &str) -> Option<Vec<u8>> { None }

    #[test]
    fn own_folder_then_lists_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("buoy-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own/looks")).unwrap();
        std::fs::write(d.join("own/looks/a.png"), "x").unwrap();
        std::fs::write(d.join("secret"), "x").unwrap();
        let data = Data { id: "map".into(), name: String::new(), from: From::Any(vec!["https://example.org/x/".into(), "https://example.net".into()]), list: "files.txt".into(), whole: false };
        let mut f = Files::new(d.join("own"), &[data], d.join("data"));
        assert!(matches!(f.find("looks/a.png", none), Found::Here(_)));
        for bad in ["../secret", "looks/../../secret", "C:/secret", "/secret", "..\\secret", "", "looks//a.png"] { assert!(matches!(f.find(bad, none), Found::No), "{bad}"); }
        // The list itself comes first.
        let Found::List(l) = f.find("photos/1.jpg", none) else { panic!() };
        assert_eq!(l.urls, ["https://example.org/x/files.txt", "https://example.net/files.txt"]);
        std::fs::create_dir_all(l.to.parent().unwrap()).unwrap();
        std::fs::write(&l.to, "photos/1.jpg\tp/one.jpg\r\nphotos/2.jpg\t../../evil\r\n").unwrap();
        let Found::Far(p) = f.find("photos/1.jpg", none) else { panic!() };
        assert_eq!(p.urls[0], "https://example.org/x/p/one.jpg");
        assert!(matches!(f.find("photos/2.jpg", none), Found::No) && matches!(f.find("made/up.jpg", none), Found::No));
        std::fs::create_dir_all(p.to.parent().unwrap()).unwrap();
        std::fs::write(&p.to, "jpg").unwrap();
        assert!(matches!(f.find("photos/1.jpg", none), Found::Here(_)));
        // A list that the plugin makes, and makes anew, comes before one from elsewhere.
        f.made("files.txt");
        assert!(matches!(f.find("b.jpg", |n| (n == "files.txt").then(|| b"b.jpg\tb.jpg\n".to_vec())), Found::Far(_)));
        f.made("other.txt");
        assert!(matches!(f.find("b.jpg", none), Found::Far(_)));
        f.made("files.txt");
        assert!(matches!(f.find("b.jpg", none), Found::No));
    }

    #[test]
    fn what_a_whole_source_still_lacks() {
        let d = std::env::temp_dir().join(format!("buoy-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::create_dir_all(d.join("data/map")).unwrap();
        std::fs::write(d.join("own/map.txt"), "a\ta\nb\tx/b\nc\tc\n").unwrap();
        std::fs::write(d.join("own/a"), "").unwrap();
        std::fs::write(d.join("data/map/c"), "").unwrap();
        let data = |id: &str, whole| Data { id: id.into(), name: String::new(), from: From::One("https://example.org".into()), list: "map.txt".into(), whole };
        assert_eq!(Files::new(d.join("own"), &[data("photos", false), data("map", true)], d.join("data")).whole(), (3, vec![("b".to_string(), d.join("data/map/b"))]));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
