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
pub struct Far { pub url: String, pub to: PathBuf }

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
    pub fn find(&mut self, name: &str) -> Found {
        if !plain(name) { return Found::No; }
        let own = self.folder.join(name);
        if own.is_file() { return Found::Here(own); }
        let mut list = None;
        for s in &mut self.sources {
            if s.list.is_none() {
                // Whatever is there is the list, if perhaps an empty one: fetching it again and again would not make it better.
                let text = [&self.folder, &s.dir].iter().find_map(|d| std::fs::read(d.join(&s.data.list)).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
                s.list = text.map(|t| t.lines().filter_map(|l| l.split_once('\t')).filter(|(n, a)| plain(n) && plain(a)).map(|(n, a)| (n.to_string(), a.trim().to_string())).collect());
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
}

impl Source {
    fn far(&self, address: &str, name: &str) -> Far { Far { url: format!("{}/{address}", self.data.from.trim_end_matches('/')), to: self.dir.join(name) } }
}

/// A name below a folder, not a way out of it.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains([':', '\\']) && !name.split('/').any(|p| p == ".." || p == "." || p.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_folder_then_lists_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("buoy-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own/looks")).unwrap();
        std::fs::write(d.join("own/looks/a.png"), "x").unwrap();
        std::fs::write(d.join("secret"), "x").unwrap();
        let data = Data { id: "map".into(), name: String::new(), from: "https://example.org/x/".into(), list: "files.txt".into() };
        let mut f = Files::new(d.join("own"), &[data], d.join("data"));
        assert!(matches!(f.find("looks/a.png"), Found::Here(_)));
        for bad in ["../secret", "looks/../../secret", "C:/secret", "/secret", "..\\secret", "", "looks//a.png"] { assert!(matches!(f.find(bad), Found::No), "{bad}"); }
        // The list itself comes first.
        let Found::List(l) = f.find("photos/1.jpg") else { panic!() };
        assert_eq!(l.url, "https://example.org/x/files.txt");
        std::fs::create_dir_all(l.to.parent().unwrap()).unwrap();
        std::fs::write(&l.to, "photos/1.jpg\tp/one.jpg\r\nphotos/2.jpg\t../../evil\r\n").unwrap();
        let Found::Far(p) = f.find("photos/1.jpg") else { panic!() };
        assert_eq!(p.url, "https://example.org/x/p/one.jpg");
        assert!(matches!(f.find("photos/2.jpg"), Found::No) && matches!(f.find("made/up.jpg"), Found::No));
        std::fs::create_dir_all(p.to.parent().unwrap()).unwrap();
        std::fs::write(&p.to, "jpg").unwrap();
        assert!(matches!(f.find("photos/1.jpg"), Found::Here(_)));
    }
}
