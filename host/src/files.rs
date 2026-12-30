//! Where the file is that a plugin names: in its folder, or on the list of one of its data sources.

use crate::manifest::Data;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Files { folder: PathBuf, sources: Vec<Source> }

struct Source { data: Data, dir: PathBuf, list: Option<List>, /// If it is `live`: what is there was asked for by another list, such as one of an earlier version.
    other: bool }
/// The address of each file, and if it is asked for with a POST, what is sent along.
type List = HashMap<String, (String, Option<String>)>;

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
pub enum Where { Disk(PathBuf), Bytes(Arc<[u8]>), Cut(Arc<crate::cut::Cut>) }
impl Where { pub fn read(&self) -> Result<Vec<u8>, String> { match self { Where::Cut(c) => c.read(), Where::Bytes(b) => Ok(b.to_vec()), Where::Disk(p) => std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())) } } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far { /// Where it can be had, the first choice first.
    pub urls: Vec<String>, /// What to send along, if it takes a POST; mostly nothing.
    pub post: Option<String>, /// Whether the server is told the name of this program.
    pub named: bool, /// What has one of these words in it is left out.
    pub without: Vec<String>, pub to: PathBuf }

/// Fetches from the network. The host asks only for what stands on a list.
pub trait Net: Send + Sync {
    /// `so_far` hears how many bytes are there.
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String>;
    /// The same with a POST, which some servers want for a plain question. `body` is JSON or empty.
    fn post(&self, url: &str, _body: &str) -> Result<Vec<u8>, String> { Err(format!("{url}: no POST here")) }
    /// Either of the two, and the server is told what asks: "Buoy", without a version or anything of the player's.
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { match body { Some(b) => self.post(url, b), None => self.get(url, &mut |_| ()) } }
    /// What the server answers, and where to it sends whoever asks; nothing is followed.
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { Err(format!("{url}: nobody is sent on here")) }
    /// Hands over a zip of the player's, and gives the status and the answer. `ticket` is the same when the same is sent again.
    fn send(&self, url: &str, _zip: &[u8], _ticket: &str, _so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> { Err(format!("{url}: nothing can be sent here")) }
}
impl Far {
    /// From the first that has it.
    pub fn get(&self, net: &dyn Net) -> Result<Vec<u8>, String> {
        let all = self.fetch(net)?;
        if self.without.is_empty() { return Ok(all); }
        // Unread it is not kept either: nobody knows what is in it.
        let mut v = serde_json::from_slice(&all).map_err(|e| format!("cannot be sorted out: {e}"))?;
        if !clean(&mut v, &self.without.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>()) { return Err("nothing of it may be kept".into()); }
        Ok(v.to_string().into_bytes())
    }
    fn fetch(&self, net: &dyn Net) -> Result<Vec<u8>, String> {
        let mut why = vec![];
        for url in &self.urls {
            let got = match &self.post { p if self.named => net.named(url, p.as_deref()), Some(body) => net.post(url, body), None => net.get(url, &mut |_| ()) };
            match got.and_then(|b| match refusal(&b) { Some(says) => Err(format!("the server says: {says}")), None => Ok(b) }) { Ok(b) => return Ok(b), Err(e) => why.push(format!("{url}: {e}")) }
        }
        Err(if why.is_empty() { "no address".into() } else { why.join("; ") })
    }
}

/// What a server says instead of giving the file: many answer 200 also to a question that went wrong, with nothing but a number and words
/// for it, such as {"code":102,"msg":"…","data":null}. An empty answer that calls itself good is one.
fn refusal(b: &[u8]) -> Option<String> {
    const CODE: [&str; 8] = ["code", "errcode", "errno", "error_code", "retcode", "ret", "status", "error"];
    const WORDS: [&str; 7] = ["msg", "message", "errmsg", "error_msg", "error_message", "error_description", "info"];
    // What else may stand there without being of any use.
    const BESIDE: [&str; 11] = ["success", "ok", "timestamp", "time", "ts", "traceid", "trace_id", "requestid", "request_id", "path", "elapsed"];
    if b.len() > 4 << 10 { return None; }
    let v: serde_json::Value = serde_json::from_slice(b).ok()?;
    let all: Vec<(String, &serde_json::Value)> = v.as_object()?.iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
    let empty = |v: &serde_json::Value| match v { serde_json::Value::Null => true, serde_json::Value::String(s) => s.is_empty(), serde_json::Value::Array(a) => a.is_empty(), serde_json::Value::Object(o) => o.is_empty(), _ => false };
    let of = |names: &[&str]| all.iter().find(|(k, v)| names.contains(&k.as_str()) && (v.is_string() || v.is_number())).map(|(_, v)| v.as_str().map_or_else(|| v.to_string(), String::from));
    let (code, words) = (of(&CODE)?, of(&WORDS)?);
    let nothing = all.iter().all(|(k, v)| empty(v) || !v.is_object() && !v.is_array() && [&CODE[..], &WORDS, &BESIDE].iter().any(|n| n.contains(&k.as_str())));
    let good = ["0", "200"].contains(&code.as_str()) || ["ok", "success"].contains(&words.to_lowercase().as_str());
    let words: String = words.chars().filter(|c| !c.is_control()).take(100).collect();
    (nothing && !good).then(|| format!("{code} {words}"))
}

/// Leaves out of every list what has one of the words in it, as little as possible. False if it stands outside of any list.
fn clean(v: &mut serde_json::Value, words: &[String]) -> bool {
    use serde_json::Value::*;
    let has = |s: &str| { let s = s.to_lowercase(); words.iter().any(|w| s.contains(w)) };
    match v {
        Array(a) => { a.retain_mut(|v| clean(v, words)); true }
        Object(o) => o.iter_mut().fold(true, |all, (k, v)| clean(v, words) && !has(k) && all),
        String(s) => !has(s),
        Number(n) => !has(&n.to_string()),
        Null | Bool(_) => true,
    }
}

/// Whole or not at all, also when the power fails: a file that is there counts as good.
pub fn put(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = to.with_added_extension("part");
    to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create(&part)).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&part, to)).map_err(|e| format!("{}: {e}", to.display()))
}

impl Files {
    /// `data`: the folder for what is fetched.
    pub fn new(folder: PathBuf, sources: &[Data], data: PathBuf) -> Files {
        let sources = sources.iter().map(|d| {
            let dir = data.join(&d.id);
            // What came from elsewhere, such as an earlier version, is not what the plugin means now.
            let (note, from) = (data.join(format!("{}.from", d.id)), d.from.all().first().cloned().unwrap_or_default());
            let was = std::fs::read_to_string(&note).ok();
            if was.as_ref().is_some_and(|w| *w != from) { let _ = std::fs::remove_dir_all(&dir); }
            if was.is_none_or(|w| w != from) { let _ = put(&note, from.as_bytes()); }
            let own = if d.live { std::fs::read(folder.join(&d.list)).ok() } else { None };
            let by = data.join(format!("{}.list", d.id));
            if let Some(l) = own.as_ref().filter(|_| !dir.exists()) { let _ = put(&by, l); }
            let other = own.is_some_and(|l| std::fs::read(by).ok() != Some(l));
            Source { data: d.clone(), dir, list: None, other }
        }).collect();
        Files { folder, sources }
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
                Some(l) => if let Some((address, post)) = l.get(name) {
                    let to = s.dir.join(local(name));
                    return if to.is_file() { Found::Here(to) } else { Found::Far(Far { post: post.clone(), ..s.far(address, name) }) };
                },
            }
        }
        list.map_or(Found::No, Found::List)
    }
    /// The plugin has made this file anew: if it is a list, what stood on it no longer counts.
    pub fn made(&mut self, name: &str) { for s in &mut self.sources { if s.data.list == name { s.list = None; } } }
    /// Of the sources that are fetched as a whole: how many files there are, and those still missing: the name, where it goes, and whether the
    /// plugin can do without it.
    /// Those whose list lies in the plugin's folder, or those whose list the plugin has `made`: without the first it cannot even start.
    pub fn whole(&self, made: Option<&dyn Fn(&str) -> Option<Vec<u8>>>) -> (usize, Vec<(String, PathBuf, bool)>) {
        let mut all = (0, vec![]);
        for s in self.sources.iter().filter(|s| s.data.whole) {
            let own = std::fs::read(self.folder.join(&s.data.list)).ok();
            let names = match made { None => own, Some(made) => if own.is_none() { made(&s.data.list) } else { None } }.map(|b| self::list(&b)).unwrap_or_default();
            all.0 += names.len();
            all.1.extend(names.into_keys().map(|n| { let to = s.dir.join(local(&n)); (n, to, s.data.spare) }).filter(|(n, to, _)| !self.folder.join(n).is_file() && !to.is_file()));
        }
        all.1.sort();
        all
    }
    /// Of the sources that change in place: all their files, where each comes from and lies, as far as they were fetched, when that was, and
    /// whether any was asked for by another list than the present one: under the same name it may say something else then.
    pub fn live(&self) -> Option<(Vec<Far>, std::time::SystemTime, bool)> {
        let mut all = vec![];
        for s in self.sources.iter().filter(|s| s.data.live) {
            let l = self::list(&std::fs::read(self.folder.join(&s.data.list)).ok()?);
            all.extend(l.iter().map(|(n, (a, post))| Far { post: post.clone(), ..s.far(a, n) }).filter(|f| f.to.is_file()));
        }
        let when = all.iter().filter_map(|f| f.to.metadata().ok()?.modified().ok()).min()?;
        all.sort_by(|a, b| a.to.cmp(&b.to));
        Some((all, when, self.sources.iter().any(|s| s.other)))
    }
    /// What `live` has told is there as the present lists ask for it.
    pub fn asked(&self) { for s in self.sources.iter().filter(|s| s.other) { if let Ok(l) = std::fs::read(self.folder.join(&s.data.list)) { let _ = put(&s.dir.with_added_extension("list"), &l); } } }
    /// Takes away what is on none of the lists any more, such as the pictures of an earlier map.
    pub fn sweep(&mut self, made: impl Fn(&str) -> Option<Vec<u8>>) {
        for s in self.sources.iter().filter(|s| s.data.whole) {
            let Some(l) = std::fs::read(self.folder.join(&s.data.list)).ok().or_else(|| made(&s.data.list)).map(|b| self::list(&b)).filter(|l| !l.is_empty()) else { continue };
            let known: std::collections::HashSet<PathBuf> = l.keys().map(|n| s.dir.join(local(n))).collect();
            let mut folders = vec![s.dir.clone()];
            while let Some(d) = folders.pop() {
                for f in std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()) {
                    if f.is_dir() { folders.push(f); } else if !known.contains(&f) { let _ = std::fs::remove_file(f); }
                }
            }
        }
    }
}

impl Source {
    fn far(&self, address: &str, name: &str) -> Far { Far { urls: self.data.from.all().iter().map(|f| format!("{}/{address}", f.trim_end_matches('/'))).collect(), post: None, named: self.data.named, without: self.data.without.clone(), to: self.dir.join(local(name)) } }
}

/// A line for each file: its name, a tab, its address; and after more tabs `post` and what is sent along.
fn list(b: &[u8]) -> List {
    String::from_utf8_lossy(b).lines().filter_map(|l| { let mut p = l.split('\t').map(str::trim); Some((p.next()?, p.next()?, (p.next() == Some("post")).then(|| p.next().unwrap_or_default().to_string()))) })
        .filter(|(n, a, _)| plain(n) && plain(a)).map(|(n, a, post)| (n.to_string(), (a.to_string(), post))).collect()
}
/// Names of files that Windows does not take.
fn local(name: &str) -> String { name.replace(['?', '*', '"', '<', '>', '|'], "_") }

/// A name below a folder, not a way out of it.
pub fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains([':', '\\', '\0']) && !name.split('/').any(|p| p == ".." || p == "." || p.is_empty())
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
        let data = Data { id: "map".into(), name: String::new(), from: From::Any(vec!["https://example.org/x/".into(), "https://example.net".into()]), list: "files.txt".into(), whole: false, spare: false, live: false, named: false, without: vec![], when: None };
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
    fn what_somebody_wrote_into_a_list_is_never_kept() {
        struct Says(&'static str);
        impl Net for Says { fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Ok(self.0.into()) } }
        let get = |s| Far { urls: vec!["x".into()], post: None, named: false, without: vec!["<Script".into(), "77".into()], to: PathBuf::new() }.get(&Says(s)).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(get(r#"{"data":[{"id":1,"at":[1.5,2]},{"id":2,"text":"a<sCRIPT>b"},{"id":3,"kind":77},{"id":4,"of":{"x":"\u003cscript"}},{"id":5,"pictures":["a","<script"]}],"n":5}"#).unwrap(),
            r#"{"data":[{"at":[1.5,2],"id":1},{"id":5,"pictures":["a"]}],"n":5}"#);
        assert!(get(r#"{"data":[],"says":"<script"}"#).is_err() && get("<html>").is_err());
    }

    #[test]
    fn an_answer_that_says_no_is_not_the_file() {
        // The first address says no, the second has it.
        struct Two(&'static str);
        impl Net for Two { fn get(&self, u: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Ok(if u == "a" { self.0.into() } else { b"file".to_vec() }) } }
        let get = |says, urls: &[&str]| Far { urls: urls.iter().map(|u| u.to_string()).collect(), post: None, named: false, without: vec![], to: PathBuf::new() }.get(&Two(says));
        for no in [r#"{"code":102,"msg":"服务器外部错误","data":null}"#, r#"{"retcode":-1,"message":"system error","data":{}}"#, r#"{"success":false,"Code":"500","Message":"x","result":"","traceId":"ab"}"#, r#"{"error":"not found","error_description":"no such map"}"#] {
            assert!(get(no, &["a"]).unwrap_err().contains("the server says"), "{no}");
            assert_eq!(get(no, &["a", "b"]).unwrap(), b"file");
        }
        for yes in [r#"{"code":0,"msg":"","data":[]}"#, r#"{"code":1,"msg":"success","data":[]}"#, r#"{"code":200,"msg":"ok","data":[{"id":1}]}"#, r#"{"code":0,"message":"OK","data":{"list":[]}}"#, r#"{"code":0,"msg":"ok","data":"H4sIAAA"}"#, r#"{"name":"a","code":3,"info":"b"}"#, r#"{"data":[]}"#, "[]", "{}", "code: 1, msg: x"] { assert_eq!(get(yes, &["a"]).unwrap(), yes.as_bytes(), "{yes}"); }
    }

    #[test]
    fn what_a_whole_source_still_lacks() {
        let d = std::env::temp_dir().join(format!("buoy-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::create_dir_all(d.join("data/map")).unwrap();
        std::fs::write(d.join("own/map.txt"), "a\ta\nb\tx/b?q=1\tpost\t{\"q\":1}\nc\tc\tpost\n").unwrap();
        std::fs::write(d.join("own/a"), "").unwrap();
        std::fs::write(d.join("data/map/c"), "").unwrap();
        let data = |id: &str, whole| Data { id: id.into(), name: String::new(), from: From::One("https://example.org".into()), list: "map.txt".into(), whole, spare: false, live: whole, named: whole, without: vec![], when: None };
        assert_eq!(Files::new(d.join("own"), &[data("photos", false), data("map", true)], d.join("data")).whole(None), (3, vec![("b".to_string(), d.join("data/map/b"), false)]));
        let all = [data("photos", false), data("map", true)];
        let mut f = Files::new(d.join("own"), &all, d.join("data"));
        let Found::Far(b) = f.find("b", none) else { panic!() };
        assert!(b.post.as_deref() == Some(r#"{"q":1}"#) && b.urls == ["https://example.org/x/b?q=1"] && !b.named && f.live().unwrap().0[0].named);
        assert_eq!(f.live().unwrap().0[0].post.as_deref(), Some(""));
        assert_eq!(f.live().unwrap().0.iter().map(|f| f.to.clone()).collect::<Vec<_>>(), [d.join("data/map/c")]);
        // What is no longer on the list goes; what came from another address goes too.
        std::fs::write(d.join("data/map/old"), "").unwrap();
        f.sweep(none);
        assert!(d.join("data/map/c").is_file() && !d.join("data/map/old").exists());
        Files::new(d.join("own"), &[Data { from: From::One("https://example.net".into()), ..data("map", true) }], d.join("data"));
        assert!(!d.join("data/map").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
