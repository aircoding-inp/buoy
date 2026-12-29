//! What can be had: the program itself and the plugins for each game, as one sealed list says, and fetching them.
//!
//! The list names every file with its size and SHA-256, so it does not matter which server hands one over. The list itself is
//! sealed with the maker's key: plugins run, and so does the program.
//!
//! A thread of its own fetches. Everything is put together in a folder beside the real one and moved there by `program.rs`, when
//! all of it is there and right.

use crate::contract;
use crate::files::{self, Far, Net};
use crate::manifest;
use crate::picture::Image;
use crate::seal::{self, Public};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// Where the list is, the first choice first, with `{}` for the state that is asked for, the branch that has the newest, and whose seal it has.
#[derive(Clone)]
pub struct Address { pub urls: Vec<String>, pub branch: &'static str, pub key: Public }

/// The branch beside the code: the list and our plugins, and nothing else. The program itself is too large for it, see `stock`.
pub const REPO: &str = "aircoding-inp/buoy";
pub const BRANCH: &str = "shop";
/// Where the program comes from first.
pub const SITE: &str = "https://buoy-shop.pages.dev";
/// The name of a file of the shop, if this is the address of one: for trying out a shop that lies in a folder.
pub fn name(url: &str) -> Option<&str> {
    if let Some(t) = url.strip_prefix(SITE) { return t.strip_prefix('/'); }
    if url.starts_with("https://github.com/") { return None; }
    Some(url.split_once(REPO)?.1.strip_prefix(['@', '/'])?.split_once('/')?.1)
}

/// Ours. The secret half is with the maintainer alone.
pub fn ours() -> Address {
    let at = |s: &str| format!("https://{}{{}}/index.json", s.replace("REPO", REPO));
    let key = seal::unhex(include_str!("shop.key").trim()).and_then(|k| k.try_into().ok()).unwrap_or([0; 64]);
    Address { urls: vec![at("cdn.jsdelivr.net/gh/REPO@"), at("fastly.jsdelivr.net/gh/REPO@"), at("raw.githubusercontent.com/REPO/")], branch: BRANCH, key }
}

/// Things that are not known here are passed over: a newer list has to be read by every older program, or that could not be renewed.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Index {
    /// Counts up with every list. A server that still has an old one does not bring it back.
    pub serial: u64,
    pub program: Package,
    /// The program for phones: one file, buoy.apk.
    pub phone: Package,
    pub plugins: Vec<Plugin>,
    pub games: Vec<Game>,
    /// Where what players send goes, if not to where this program would send it.
    pub feedback: String,
    /// What is new and what we have to say to all, the newest first.
    pub notes: Vec<Note>,
    /// Plugins by others that are to stop, wherever they came from.
    pub stopped: Vec<crate::community::Stop>,
}
/// `program`: the version of the program that brought this. One that is older has nothing of it yet. `on`: the one kind of program it is
/// for, `PC` or `PHONE`; nothing: both.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Note { pub program: String, #[serde(skip_serializing_if = "String::is_empty")] pub on: String, pub title: String, pub date: String, pub text: Vec<String> }
pub const PC: &str = "pc";
pub const PHONE: &str = "phone";
impl Note {
    pub fn is_for(&self, kind: &str) -> bool { self.on.is_empty() || self.on == kind }
    /// The same for as long as only its lines are mended.
    pub fn id(&self) -> String { format!("{} {}", self.date, self.title) }
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Package { pub version: String, /// Servers that have the files, the first choice first.
    pub from: Vec<String>, pub files: Vec<File> }
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct File { /// Where it goes, and where it is below `from`. One that ends with .z is packed with zlib.
    pub name: String, pub at: String, /// How many bytes are fetched.
    pub size: u64, /// Of the file as it is used.
    pub sha256: String }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Plugin { pub id: String, pub name: String, pub interface: String, /// It brings a game and knows it on phones too.
    pub phone: bool, #[serde(flatten)] pub package: Package }
/// `by` is the plugin that brings the game, `color` stands for it as long as there is no picture. `art`: pictures by its makers, the
/// first choice first.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Game { pub id: String, pub name: String, pub color: Option<String>, pub by: Option<String>, pub plugins: Vec<Offer>, pub art: Vec<Art> }
/// A picture on its makers' server, or on that of a shop they gave it to. It belongs to them: every player's PC fetches it from there,
/// and we pass none on. `eye`: what stays in sight when only a part is shown, as CSS says it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Art { pub url: String, pub eye: String }
impl Art {
    /// What its file is called, after the game's id and a dash: another address is another picture.
    pub fn name(&self) -> String { seal::hex(&Sha256::digest(&self.url)[..4]) }
}
/// `trial`: not yet tried in the real game. `tags`: what it is for, of `words::TAGS`; here and not in its plugin.toml, which older programs read too.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Offer { pub id: String, pub trial: bool, pub tags: Vec<String> }

impl Index {
    /// The seal in hex, a line break, the list.
    pub fn read(text: &[u8], key: &Public) -> Result<Index, String> {
        let i: Index = serde_json::from_slice(seal::opened(text, key)?).map_err(|e| e.to_string())?;
        // It is ours; still nothing in it may lead out of the folders it is for.
        for p in [&i.program, &i.phone].into_iter().chain(i.plugins.iter().map(|p| &p.package)) {
            if let Some(f) = p.files.iter().find(|f| !files::plain(&f.name) || !files::plain(&f.at)) { return Err(format!("no name for a file: {}", f.name)); }
        }
        for id in i.plugins.iter().map(|p| &p.id).chain(i.games.iter().map(|g| &g.id)) { if let Some(e) = manifest::wrong("list", id) { return Err(e); } }
        Ok(i)
    }
    /// With the seal, as a server has it.
    pub fn sealed(list: &Value, key: &seal::Secret) -> Result<Vec<u8>, String> {
        let text = serde_json::to_vec(list).map_err(|e| e.to_string())?;
        Ok([seal::hex(&seal::sign(key, &text)?).as_bytes(), b"\n", &text].concat())
    }
    pub fn plugin(&self, id: &str) -> Option<&Plugin> { self.plugins.iter().find(|p| p.id == id) }
    pub fn game(&self, id: &str) -> Option<&Game> { self.games.iter().find(|g| g.id == id) }
}
/// A sealed list on servers, of which each state has its number.
pub trait List: Sized { fn read(text: &[u8], key: &Public) -> Result<Self, String>; fn serial(&self) -> u64; }
impl List for Index { fn read(text: &[u8], key: &Public) -> Result<Index, String> { Index::read(text, key) } fn serial(&self) -> u64 { self.serial } }
impl Package { pub fn size(&self) -> u64 { self.files.iter().map(|f| f.size).sum() } }
impl Plugin {
    /// Whether this program can run it.
    pub fn fits(&self) -> bool { contract::parts(&self.interface).is_some_and(|v| manifest::offered(v)) }
}

/// Whether the first version is the later one.
pub fn later(new: &str, old: &str) -> bool {
    match (contract::parts(new), contract::parts(old)) { (Some(n), Some(o)) => n > o, _ => false }
}

/// What the thread tells. `what`: a plugin, or empty for the program itself.
pub enum News {
    List(Result<(Index, Vec<u8>), String>),
    /// So many bytes are there.
    Coming { what: String, bytes: u64 },
    /// All of it lies in this folder.
    Here { what: String, version: String, folder: PathBuf },
    Failed { what: String, why: String },
    /// Data of this plugin that changes in place, asked for again: what is new, in the folder, and where it goes. The rest is as it was.
    Data { what: String, new: Result<Vec<(PathBuf, PathBuf)>, String> },
    /// The picture of a game: the name of its file.
    Art { game: String, got: Result<String, String> },
}
pub enum Task {
    Look,
    /// `have`: the folder with what is there now; files that stay the same are not fetched again.
    Get { what: String, package: Package, have: PathBuf, to: PathBuf },
    Data { what: String, all: Vec<Far>, to: PathBuf },
}

/// How often it says how far it is.
const TELL: Duration = Duration::from_millis(120);
/// None of ours is near that; a list that says so is wrong.
const MOST: u64 = 256 << 20;

/// The thread that fetches, until nobody can give it a task any more.
pub fn worker(at: Address, net: Box<dyn Net>, tell: impl Fn(News) + Send + 'static) -> Sender<Task> {
    let (send, tasks) = channel();
    std::thread::spawn(move || for t in tasks {
        match t {
            Task::Look => tell(News::List(look(&at, &*net))),
            Task::Data { what, all, to } => { let new = crate::host::safely(|| again(&*net, &all, &to)).unwrap_or_else(|| Err("a mistake of the program".into())); tell(News::Data { what, new }); }
            Task::Get { what, package, have, to } => {
                let mut told = Instant::now();
                let got = crate::host::safely(|| get(&*net, &package, &have, &to, &mut |bytes| if told.elapsed() >= TELL { told = Instant::now(); tell(News::Coming { what: what.clone(), bytes }); })).unwrap_or_else(|| Err("a mistake of the program".into()));
                tell(match got { Ok(()) => News::Here { what, version: package.version, folder: to }, Err(why) => { let _ = std::fs::remove_dir_all(&to); News::Failed { what, why } } });
            }
        }
    });
    send
}

/// The first of these pictures that can be had, into the folder.
pub fn art(net: &dyn Net, game: &str, all: &[Art], folder: &Path) -> Result<String, String> {
    let mut why = vec![];
    for a in all {
        let got = net.get(&a.url, &mut |_| ()).and_then(|b| { crate::host::safely(|| Image::decode(&b)).unwrap_or_else(|| Err("not a picture".into()))?; Ok(b) });
        match got { Ok(b) => { let name = format!("{game}-{}", a.name()); return files::put(&folder.join(&name), &b).map(|()| name); } Err(e) => why.push(format!("{}: {e}", a.url)) }
    }
    Err(why.join("; "))
}

/// All or none: half of a new state would not fit the other half.
fn again(net: &dyn Net, all: &[Far], to: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let _ = std::fs::remove_dir_all(to);
    let mut new = vec![];
    for (i, f) in all.iter().enumerate() {
        let b = f.get(net)?;
        if std::fs::read(&f.to).is_ok_and(|old| old == b) { continue; }
        let at = to.join(i.to_string());
        files::put(&at, &b)?;
        new.push((at, f.to.clone()));
    }
    Ok(new)
}

/// Servers keep the newest list they have seen for hours, and each its own. But every list also stands under its number for ever,
/// and that there is none yet they forget within a minute: so whoever has a list is asked for the next one until there is none.
pub fn look<L: List>(at: &Address, net: &dyn Net) -> Result<(L, Vec<u8>), String> {
    let mut why = String::new();
    for url in &at.urls {
        let list = |of: &str| net.get(&url.replace("{}", of), &mut |_| ()).and_then(|b| Ok((L::read(&b, &at.key)?, b)));
        match list(at.branch) {
            Ok(mut last) => {
                while let Ok(next) = list(&format!("s{}", last.0.serial() + 1)) && next.0.serial() > last.0.serial() { last = next; }
                return Ok(last);
            }
            Err(e) => why = format!("{url}: {e}"),
        }
    }
    Err(why)
}

fn right(b: &[u8], f: &File) -> bool { seal::hex(&Sha256::digest(b)) == f.sha256 }

fn get(net: &dyn Net, p: &Package, have: &Path, to: &Path, so_far: &mut dyn FnMut(u64)) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(to);
    if p.files.is_empty() || p.size() > MOST { return Err("the list says nothing sensible".into()); }
    let mut done = 0;
    for f in &p.files {
        let old = std::fs::read(have.join(&f.name)).ok().filter(|b| right(b, f));
        let bytes = match old {
            Some(b) => b,
            None => {
                let mut got = Err("no address".to_string());
                for from in &p.from {
                    got = net.get(&format!("{}/{}", from.trim_end_matches('/'), f.at), &mut |n| so_far(done + n)).and_then(|b| unpacked(b, f)).and_then(|b| if right(&b, f) { Ok(b) } else { Err("it is another file than the list says".into()) }).map_err(|e| format!("{}: {e}", f.name));
                    if got.is_ok() { break; }
                }
                got?
            }
        };
        files::put(&to.join(&f.name), &bytes)?;
        done += f.size;
        so_far(done);
    }
    Ok(())
}
fn unpacked(b: Vec<u8>, f: &File) -> Result<Vec<u8>, String> {
    if !f.at.ends_with(".z") { return Ok(b); }
    let mut all = vec![];
    flate2::read::ZlibDecoder::new(&b[..]).take(MOST).read_to_end(&mut all).map_err(|e| e.to_string())?;
    Ok(all)
}

// ---- putting it in place, on the same disk, so that a name is all that changes

/// What has only just been written is often still held open by a virus scanner, for less than this.
fn patient(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..20 { match f() { Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => std::thread::sleep(std::time::Duration::from_millis(100)), r => return r } }
    f()
}
/// The folder in place of the one that is there. What was there is away only when the new one stands.
pub fn put_folder(new: &Path, to: &Path) -> Result<(), String> {
    let old = new.with_added_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    let say = |e: std::io::Error| format!("{}: {e}", to.display());
    if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(say)?; }
    let had = to.exists();
    if had { patient(|| std::fs::rename(to, &old)).map_err(say)?; }
    if let Err(e) = patient(|| std::fs::rename(new, to)) { if had { let _ = std::fs::rename(&old, to); } return Err(say(e)); }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}
const OLD: &str = "old";
/// Single files into a folder with others. Windows lets a running program be renamed, not written over; `clean` takes the old ones away
/// when it no longer runs.
pub fn put_files(new: &Path, names: &[String], into: &Path) -> Result<(), String> {
    let mut moved: Vec<(PathBuf, PathBuf, bool)> = vec![];
    let done = names.iter().try_for_each(|n| {
        let (to, old) = (into.join(n), into.join(n).with_added_extension(OLD));
        let say = |e: std::io::Error| format!("{}: {e}", to.display());
        let _ = std::fs::remove_file(&old);
        let had = to.exists();
        if had { patient(|| std::fs::rename(&to, &old)).map_err(say)?; }
        moved.push((to.clone(), old, had));
        patient(|| std::fs::rename(new.join(n), &to)).map_err(say)
    });
    if done.is_err() { for (to, old, had) in moved.iter().rev() { let _ = std::fs::remove_file(to); if *had { let _ = std::fs::rename(old, to); } } }
    done
}
pub fn clean(folder: &Path) {
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
        if f.extension().is_some_and(|e| e == OLD) && f.with_extension("").is_file() { let _ = std::fs::remove_file(f); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    struct Web(BTreeMap<String, Vec<u8>>, Mutex<Vec<String>>);
    impl Net for Web {
        fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
            self.1.lock().unwrap().push(url.into());
            let b = self.0.get(url).cloned().ok_or("404")?;
            so_far(b.len() as u64);
            Ok(b)
        }
    }
    fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("buoy-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn sha(b: &[u8]) -> String { seal::hex(&Sha256::digest(b)) }

    #[test]
    fn only_a_sealed_list_counts() {
        let (key, other) = (seal::new().unwrap(), seal::new().unwrap());
        let public: Public = key[..64].try_into().unwrap();
        let list = json!({ "serial": 3, "news": "of a later program", "plugins": [{ "id": "a", "version": "1.0", "files": [{ "name": "x", "at": "a/x", "size": 1, "sha256": "0" }] }] });
        let good = Index::sealed(&list, &key).unwrap();
        let i = Index::read(&good, &public).unwrap();
        assert_eq!((i.serial, i.plugin("a").unwrap().package.size()), (3, 1));
        let mut bad = good.clone();
        *bad.last_mut().unwrap() = b' ';
        for b in [bad, Index::sealed(&list, &other).unwrap(), good[129..].to_vec(), vec![]] { assert!(Index::read(&b, &public).is_err()); }
        for (from, to) in [("\"x\"", "\"../x\""), ("\"a\"", "\"../a\"")] {
            let l: Value = serde_json::from_str(&list.to_string().replace(from, to)).unwrap();
            assert!(Index::read(&Index::sealed(&l, &key).unwrap(), &public).is_err(), "{to}");
        }
        // Another server is asked, and a wrong list is none.
        let web = Web([("https://a/i".to_string(), b"<html>".to_vec()), ("https://b/i".to_string(), good)].into(), Mutex::default());
        let at = |urls: &[&str]| Address { urls: urls.iter().map(|u| u.to_string()).collect(), branch: "main", key: public };
        assert_eq!(look::<Index>(&at(&["https://none/i", "https://a/i", "https://b/i"]), &web).unwrap().0.serial, 3);
        assert!(look::<Index>(&at(&["https://a/i"]), &web).is_err());
        assert!(ours().key != [0; 64], "shop.key is there");
    }

    #[test]
    fn a_server_with_an_old_list_is_asked_for_the_next() {
        let key = seal::new().unwrap();
        let list = |n: u64| Index::sealed(&json!({ "serial": n }), &key).unwrap();
        let at = Address { urls: vec!["https://none/{}/i".into(), "https://a/{}/i".into(), "https://b/{}/i".into()], branch: "main", key: key[..64].try_into().unwrap() };
        let found = |has: &[(&str, Vec<u8>)]| {
            let web = Web(has.iter().map(|(u, b)| (format!("https://a/{u}/i"), b.clone())).collect(), Mutex::default());
            let serial = look::<Index>(&at, &web).unwrap().0.serial;
            (serial, web.1.into_inner().unwrap().iter().skip(1).map(|u| u.trim_start_matches("https://").to_string()).collect::<Vec<_>>())
        };
        assert_eq!(found(&[("main", list(2)), ("s2", list(2)), ("s3", list(3)), ("s4", list(4))]), (4, vec!["a/main/i".into(), "a/s3/i".into(), "a/s4/i".into(), "a/s5/i".into()]));
        assert_eq!(found(&[("main", list(4))]).0, 4, "it is the newest");
        // What stands under the next number has to be a later list of ours.
        assert_eq!(found(&[("main", list(2)), ("s3", b"<html>".to_vec()), ("s4", list(4))]).0, 2);
        assert_eq!(found(&[("main", list(2)), ("s3", list(2))]).0, 2, "and it ends");
    }

    #[test]
    fn what_is_new_is_fetched_and_checked() {
        let d = folder("shop");
        let packed = { use std::io::Write; let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best()); z.write_all(b"program").unwrap(); z.finish().unwrap() };
        std::fs::create_dir_all(d.join("have")).unwrap();
        std::fs::write(d.join("have/same"), "same").unwrap();
        std::fs::write(d.join("have/gone"), "gone").unwrap();
        let f = |name: &str, at: &str, size: usize, b: &[u8]| File { name: name.into(), at: at.into(), size: size as u64, sha256: sha(b) };
        let mut p = Package { version: "2".into(), from: vec!["https://bad".into(), "https://good/".into()], files: vec![f("same", "same", 4, b"same"), f("looks/new", "n", 3, b"new"), f("exe", "exe.z", packed.len(), b"program")] };
        let web = Web([("https://bad/n".to_string(), b"evil".to_vec()), ("https://good/n".to_string(), b"new".to_vec()), ("https://good/exe.z".to_string(), packed)].into(), Mutex::default());
        let mut last = 0;
        get(&web, &p, &d.join("have"), &d.join("to"), &mut |n| last = n).unwrap();
        assert_eq!((last, std::fs::read(d.join("to/looks/new")).unwrap(), std::fs::read(d.join("to/exe")).unwrap()), (p.size(), b"new".to_vec(), b"program".to_vec()));
        assert!(!web.1.lock().unwrap().iter().any(|u| u.ends_with("same")));
        put_folder(&d.join("to"), &d.join("have")).unwrap();
        assert!(d.join("have/exe").is_file() && !d.join("have/gone").exists() && !d.join("to").exists());
        p.files[1].sha256 = sha(b"another");
        assert!(get(&web, &p, &d.join("have"), &d.join("to"), &mut |_| ()).unwrap_err().contains("another file"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn files_change_places_all_or_none() {
        let d = folder("swap");
        for (f, t) in [("home/a", "1"), ("home/keep", "k"), ("new/a", "2"), ("new/b", "2")] { files::put(&d.join(f), t.as_bytes()).unwrap(); }
        let names = |all: &[&str]| all.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(put_files(&d.join("new"), &names(&["a", "missing"]), &d.join("home")).is_err());
        assert_eq!(std::fs::read(d.join("home/a")).unwrap(), b"1");
        files::put(&d.join("new/a"), b"2").unwrap();
        put_files(&d.join("new"), &names(&["a", "b"]), &d.join("home")).unwrap();
        assert!(d.join("home/a.old").is_file() && std::fs::read(d.join("home/a")).unwrap() == b"2" && d.join("home/b").is_file());
        std::fs::write(d.join("home/mine.old"), "not ours").unwrap();
        clean(&d.join("home"));
        assert!(!d.join("home/a.old").exists() && d.join("home/mine.old").exists() && d.join("home/keep").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn where_a_file_of_the_shop_is() {
        for u in ours().urls { assert_eq!(name(&u.replace("{}", BRANCH)), Some("index.json"), "{u}"); }
        assert_eq!((name("https://buoy-shop.pages.dev/buoy/1.0/buoy.exe.z"), name("https://cdn.jsdelivr.net/gh/aircoding-inp/buoy@s3/a/1.0/x")), (Some("buoy/1.0/buoy.exe.z"), Some("a/1.0/x")));
        for u in ["https://cdn.jsdelivr.net/gh/aircoding-inp/buoy-plugins@s1/index.json", "https://github.com/aircoding-inp/buoy/releases/latest", "https://example.org/x"] { assert_eq!(name(u), None, "{u}"); }
    }

    #[test]
    fn versions() {
        assert!(later("0.2.0", "0.1.9") && later("0.10", "0.9.3") && !later("0.2", "0.2.0") && !later("x", "0.1") && !later("0.1", "0.2"));
    }
}
