//! What can be had: the program itself and the plugins for each game, as one sealed list says, and fetching them.
//!
//! The list names every file with its size and SHA-256, so it does not matter which server hands one over. The list itself is
//! sealed with the maker's key: plugins run, and so does the program.
//!
//! A thread of its own fetches, several files at a time. Everything is put together in a folder beside the real one and moved there by
//! `program.rs`, when all of it is there and right. Until then what has come waits in that folder, also over the end of the program.

use crate::contract;
use crate::files::{self, Live, Net};
use crate::manifest;
use crate::mirror::{self, Fault, Key, Kind, fault};
use crate::package;
use crate::picture::Image;
use crate::seal::{self, Public};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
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
    /// The same for what players put down for each other, and who seals the list of it, in hex. Without both nothing is asked for.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub commons: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub commons_key: String,
    /// What is new and what we have to say to all, the newest first.
    pub notes: Vec<Note>,
    /// Plugins by others that are to stop, wherever they came from.
    pub stopped: Vec<crate::community::Stop>,
}
/// `program`: the version of the program that brought this. One that is older has nothing of it yet. `on`: the one kind of program it is
/// for, `PC` or `PHONE`; nothing: both. `new`, `better`, `fixed` (0.4.0): the same in three groups, each line with what it is about; then
/// `text` says it once more for the programs before, which know nothing of groups.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Note { pub program: String, #[serde(skip_serializing_if = "String::is_empty")] pub on: String, pub title: String, pub date: String, pub text: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub new: Vec<Change>, #[serde(skip_serializing_if = "Vec::is_empty")] pub better: Vec<Change>, #[serde(skip_serializing_if = "Vec::is_empty")] pub fixed: Vec<Change> }
/// One thing in a group: `of` which page, game or part of the program, and what is so now.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Change { #[serde(skip_serializing_if = "String::is_empty")] pub of: String, pub text: String }
pub const PC: &str = "pc";
pub const PHONE: &str = "phone";
/// What this program itself brought, for who has no list yet, or one from before it.
static NOTES: std::sync::LazyLock<Vec<Note>> = std::sync::LazyLock::new(|| {
    #[derive(Deserialize)]
    struct All { note: Vec<Note> }
    toml::from_str::<All>(include_str!("../../shop/notes.toml")).expect("a test reads it").note
});
impl Note {
    pub fn is_for(&self, kind: &str) -> bool { self.on.is_empty() || self.on == kind }
    /// The same for as long as only its lines are mended.
    pub fn id(&self) -> String { format!("{} {}", self.date, self.title) }
    /// All that stands in its groups, in the order in which they are read.
    pub fn changes(&self) -> impl Iterator<Item = &Change> { self.new.iter().chain(&self.better).chain(&self.fixed) }
    /// The groups as lines, as a program before 0.4.0 shows them.
    pub fn lines(&self) -> Vec<String> { self.changes().map(|c| if c.of.is_empty() { c.text.clone() } else { format!("{}：{}", c.of, c.text) }).collect() }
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
pub struct Plugin { pub id: String, pub name: String, pub interface: String, /// It knows its game on phones too.
    pub phone: bool, #[serde(flatten)] pub package: Package }
/// `packs`: the plugins for it. `by` and `plugins` say the same to programs up to 0.3.6: there one plugin brought the game and others went on from it. `color` stands for it as long as there is no picture. `art`: pictures by its makers, the
/// first choice first.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Game { pub id: String, pub name: String, pub color: Option<String>, pub by: Option<String>, pub plugins: Vec<Offer>, pub packs: Vec<Offer>, pub art: Vec<Art>, /// What comes with it.
    pub map: Option<Map> }
/// The map that a game is played with at first: whose it is, and about how many bytes it takes before anything can begin. The plugin fetches it from
/// its authors; here it only says so before the player asks for the game.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Map { pub name: String, pub size: u64 }
/// A picture on its makers' server, or on that of a shop they gave it to. It belongs to them: every player's PC fetches it from there,
/// and we pass none on. `eye`: what stays in sight when only a part is shown, as CSS says it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Art { pub url: String, pub eye: String }
impl Art {
    /// What its file is called, after the game's id and a dash: another address is another picture.
    pub fn name(&self) -> String { seal::hex(&Sha256::digest(&self.url)[..4]) }
}
/// `tags`: what it is for, of `words::TAGS`; here and not in its plugin.toml, which older programs read too.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Offer { pub id: String, pub tags: Vec<String> }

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
    /// All there is to tell, the newest first. What the list says holds, for a line may have been mended since.
    pub fn told(&self) -> Vec<&Note> {
        let mut all: Vec<&Note> = NOTES.iter().filter(|n| !self.notes.iter().any(|l| l.id() == n.id())).chain(&self.notes).collect();
        all.sort_by(|a, b| b.date.cmp(&a.date));
        all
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
    /// Mirror 酱 was asked with this key: when it ends, or why not. `renews`: the program was to come from there, and with a fault it does not.
    Mirror { key: Key, got: Result<Option<u64>, Fault>, renews: bool },
    /// Data of this plugin that changes in place, asked for again. The rest is as it was.
    Data { what: String, new: Result<New, String> },
    /// The picture of a game: the name of its file.
    Art { game: String, got: Result<String, String> },
}
pub enum Task {
    Look,
    /// `have`: the folder with what is there now; files that stay the same are not fetched again. `to` may have some from the last time.
    Get { what: String, package: Package, have: PathBuf, to: PathBuf },
    /// The program itself, from Mirror 酱: the same files as the list has them, `phone`: the one for phones.
    Mirror { key: Key, phone: bool, package: Package, have: PathBuf, to: PathBuf },
    Data { what: String, all: Vec<Live>, to: PathBuf },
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
                let got = crate::host::safely(|| get(&*net, &package, &have, &to, PAUSE, &mut |bytes| if told.elapsed() >= TELL { told = Instant::now(); tell(News::Coming { what: what.clone(), bytes }); })).unwrap_or_else(|| Err("a mistake of the program".into()));
                tell(match got { Ok(()) => News::Here { what, version: package.version, folder: to }, Err(why) => News::Failed { what, why } });
            }
            Task::Mirror { key, phone, package, have, to } => {
                let mut told = Instant::now();
                let mut so_far = |bytes| if told.elapsed() >= TELL { told = Instant::now(); tell(News::Coming { what: String::new(), bytes }); };
                let got = crate::host::safely(|| by_mirror(&*net, &key, phone, &package, &have, &to, &mut so_far, &|until| tell(News::Mirror { key: key.clone(), got: Ok(until), renews: true }))).unwrap_or_else(|| Err(fault(Kind::Server, "a mistake of the program")));
                tell(match got { Ok(()) => News::Here { what: String::new(), version: package.version, folder: to }, Err(f) => News::Mirror { key, got: Err(f), renews: true } });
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

/// What is new, in the folder, and where it goes; and why a spare source did not answer.
#[derive(Default)]
pub struct New { pub files: Vec<(PathBuf, PathBuf)>, pub silent: Vec<String> }

/// All or none: half of a new state would not fit the other half. Only a spare source stays as it was by itself.
fn again(net: &dyn Net, all: &[Live], to: &Path) -> Result<New, String> {
    let _ = std::fs::remove_dir_all(to);
    let (mut new, roads) = (New::default(), files::Roads::default());
    for (i, l) in all.iter().enumerate() {
        let of = l.files.iter().enumerate().try_fold(vec![], |mut of, (j, f)| {
            let b = f.get(net, &roads, &|| true, &|_| ())?;
            if std::fs::read(&f.to).is_ok_and(|old| old == b) { return Ok(of); }
            let at = to.join(format!("{i}-{j}"));
            files::put(&at, &b)?;
            of.push((at, f.to.clone()));
            Ok::<_, String>(of)
        });
        match of { Ok(of) => new.files.extend(of), Err(e) if l.spare => new.silent.push(e), Err(e) => return Err(e) }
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

/// How many files come at the same time.
const AT_ONCE: usize = 4;
/// How often every address is asked for a file; before it asks again it waits, the second time twice as long. No round begins after `LONG`:
/// where nobody answers, each address takes its 15 seconds.
const ROUNDS: u32 = 3;
const PAUSE: Duration = Duration::from_secs(1);
const LONG: Duration = Duration::from_secs(30);

/// Takes out of `to` what does not belong there and puts into it what is there already: how much of each file, and which are missing.
fn begun(p: &Package, have: &Path, to: &Path) -> Result<(Vec<u64>, Vec<usize>), Fault> {
    if p.files.is_empty() || p.size() > MOST { return Err(fault(Kind::Server, "the list says nothing sensible")); }
    only(to, Path::new(""), &p.files);
    let (mut there, mut lack) = (vec![0; p.files.len()], vec![]);
    for (i, f) in p.files.iter().enumerate() {
        let old = |d: &Path| std::fs::read(d.join(&f.name)).ok().filter(|b| right(b, f));
        if old(to).is_none() {
            let Some(b) = old(have) else { lack.push(i); continue };
            files::put(&to.join(&f.name), &b).map_err(|e| fault(Kind::Disk, e))?;
        }
        there[i] = f.size;
    }
    Ok((there, lack))
}
/// The same as `get`, from Mirror 酱. They pack it in their own way, so how far it is counts in shares. `good`: they know the key.
#[allow(clippy::too_many_arguments)]
fn by_mirror(net: &dyn Net, key: &Key, phone: bool, p: &Package, have: &Path, to: &Path, so_far: &mut dyn FnMut(u64), good: &dyn Fn(Option<u64>)) -> Result<(), Fault> {
    let (_, lack) = begun(p, have, to)?;
    if lack.is_empty() { return Ok(()); }
    let found = mirror::ask(net, key, phone)?;
    good(found.until);
    if found.version != p.version { return Err(fault(Kind::Missing, format!("they have another version than {}", p.version))); }
    let size = found.size.unwrap_or(p.size()).max(1);
    let b = mirror::fetch(net, &found, &mut |n| so_far((n.min(size) as f64 / size as f64 * p.size() as f64) as u64))?;
    for f in lack.into_iter().map(|i| &p.files[i]) {
        let name = f.name.rsplit('/').next().unwrap_or(&f.name);
        let file = if phone { Some(b.clone()).filter(|b| right(b, f)).ok_or("another package than the list says".into()) } else { package::one(&b, name, MOST as usize, |b| right(b, f)) };
        files::put(&to.join(&f.name), &file.map_err(|e| fault(Kind::Spoilt, e))?).map_err(|e| fault(Kind::Disk, e))?;
    }
    Ok(())
}

/// Fetches into `to` what is missing there. What has come and is right stays there, also if the rest does not come: the next time goes on
/// from it. It is well only when every file of the package is there and right, and nothing else.
fn get(net: &dyn Net, p: &Package, have: &Path, to: &Path, pause: Duration, so_far: &mut dyn FnMut(u64)) -> Result<(), String> {
    let (mut there, lack) = begun(p, have, to).map_err(|f| f.why)?;
    so_far(there.iter().sum());
    enum Step { Bytes(u64), Here, Not(String) }
    let (next, failed, over) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    // How often each address has failed since it last gave something: the one that fails least is asked first.
    let fails = Mutex::new(vec![0u32; p.from.len()]);
    let (tell, told) = channel();
    let (mut left, mut why) = (lack.len(), vec![]);
    let initial = AT_ONCE.min(lack.len());
    let first = Arc::new(std::sync::Barrier::new(initial));
    std::thread::scope(|s| {
        for _ in 0..initial {
            let tell = tell.clone();
            let (lack, next, failed, over, fails, first) = (&lack, &next, &failed, &over, &fails, &first);
            s.spawn(move || loop {
                let task = next.fetch_add(1, Relaxed);
                if task >= initial && over.load(Relaxed) { break; }
                let Some(&i) = lack.get(task) else { break };
                let f = &p.files[i];
                let got = one(net, p, f, fails, over, pause, &mut |n| { let _ = tell.send((i, Step::Bytes(n))); });
                // That nothing can be written is no fault of a server, and would be so for the next file too.
                let put = got.map(|b| files::put(&to.join(&f.name), &b).inspect_err(|_| over.store(true, Relaxed)));
                let step = match put {
                    Ok(Ok(())) => Step::Here,
                    // A missing file must not cancel files that have another usable address. Stop early only when the initial batch
                    // found nothing at all, which avoids spending minutes retrying a package while every source is unavailable.
                    Err(e) => { if task < initial { failed.fetch_add(1, Relaxed); } Step::Not(format!("{}: {e}", f.name)) }
                    Ok(Err(e)) => Step::Not(e),
                };
                let _ = tell.send((i, step));
                if task < initial {
                    first.wait();
                    if failed.load(Relaxed) >= initial || over.load(Relaxed) { over.store(true, Relaxed); break; }
                }
            });
        }
        drop(tell);
        for (i, step) in told {
            match step { Step::Bytes(n) => there[i] = there[i].max(n.min(p.files[i].size)), Step::Here => { there[i] = p.files[i].size; left -= 1; } Step::Not(e) => why.push(e) }
            so_far(there.iter().sum());
        }
    });
    if left == 0 { return Ok(()); }
    Err(format!("{left} of {} files are missing; {}", p.files.len(), why.first().map_or("", |w| w)))
}
/// One file, from the first address that has it as the list says.
fn one(net: &dyn Net, p: &Package, f: &File, fails: &Mutex<Vec<u32>>, over: &AtomicBool, pause: Duration, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
    let begun = Instant::now();
    let fails = || fails.lock().unwrap_or_else(|e| e.into_inner());
    let mut why = vec![String::from("not asked"); p.from.len()];
    for round in 0..ROUNDS {
        if round > 0 { if over.load(Relaxed) || begun.elapsed() > LONG { break; } std::thread::sleep(pause * round); }
        let mut asked = vec![false; p.from.len()];
        while let Some(i) = { let n = fails(); (0..asked.len()).filter(|i| !asked[*i]).min_by_key(|i| (n[*i], *i)) } {
            asked[i] = true;
            let got = net.get(&format!("{}/{}", p.from[i].trim_end_matches('/'), f.at), so_far).and_then(|b| unpacked(b, f)).and_then(|b| if right(&b, f) { Ok(b) } else { Err("it is another file than the list says".into()) });
            match got { Ok(b) => { fails()[i] = 0; return Ok(b); } Err(e) => { fails()[i] += 1; why[i] = e; } }
        }
    }
    Err(p.from.iter().zip(why).map(|(a, w)| format!("{}: {w}", a.split('/').nth(2).unwrap_or(a))).collect::<Vec<_>>().join(", "))
}
/// Takes out of a folder what is none of these files, such as what an earlier list had.
fn only(folder: &Path, below: &Path, files: &[File]) {
    for f in std::fs::read_dir(folder.join(below)).into_iter().flatten().flatten() {
        let (at, name) = (f.path(), below.join(f.file_name()));
        if at.is_dir() { only(folder, &name, files); let _ = std::fs::remove_dir(at); }
        else if !files.iter().any(|f| Path::new(&f.name) == name) { let _ = std::fs::remove_file(at); }
    }
}
fn unpacked(b: Vec<u8>, f: &File) -> Result<Vec<u8>, String> {
    if !f.at.ends_with(".z") { return Ok(b); }
    let mut all = vec![];
    flate2::read::ZlibDecoder::new(&b[..]).take(MOST).read_to_end(&mut all).map_err(|e| e.to_string())?;
    Ok(all)
}

// ---- putting it in place, so that a name is all that changes. Plugins lie on the disk of what is fetched; the program may lie on another.

/// What has only just been written is often still held open by a virus scanner, for less than this.
pub(crate) fn patient(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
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
const NEAR: &str = "new";
/// Single files into a folder with others. Windows lets a running program be renamed, not written over; `clean` takes the old ones away
/// when it no longer runs.
pub fn put_files(new: &Path, names: &[String], into: &Path) -> Result<(), String> { place(new, names, into, |from, to| std::fs::rename(from, to)) }
/// `rename` brings a file to the folder. Windows refuses that from one disk to another, and then the file is written there anew: all of
/// them stand beside their places before one of those that are there is touched.
fn place(new: &Path, names: &[String], into: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>) -> Result<(), String> {
    let near = |n: &String| into.join(n).with_added_extension(NEAR);
    let come = names.iter().try_for_each(|n| {
        let (from, to) = (new.join(n), near(n));
        match patient(|| rename(&from, &to)) {
            Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => std::fs::copy(&from, &to).and_then(|_| std::fs::OpenOptions::new().write(true).open(&to)?.sync_all()).map(|()| { let _ = std::fs::remove_file(&from); }),
            r => r,
        }.map_err(|e| format!("{}: {e}", into.join(n).display()))
    });
    if come.is_err() { for n in names { let _ = std::fs::remove_file(near(n)); } return come; }
    let mut moved: Vec<(PathBuf, PathBuf, bool)> = vec![];
    let done = names.iter().try_for_each(|n| {
        let (to, old) = (into.join(n), into.join(n).with_added_extension(OLD));
        let say = |e: std::io::Error| format!("{}: {e}", to.display());
        let _ = std::fs::remove_file(&old);
        let had = to.exists();
        if had { patient(|| std::fs::rename(&to, &old)).map_err(say)?; }
        moved.push((to.clone(), old, had));
        patient(|| std::fs::rename(near(n), &to)).map_err(say)
    });
    if done.is_err() {
        for (to, old, had) in moved.iter().rev() { let _ = std::fs::remove_file(to); if *had { let _ = std::fs::rename(old, to); } }
        for n in names { let _ = std::fs::remove_file(near(n)); }
    }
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

    /// A list from before there were groups is read as ever, and one with groups by a program that knows none: neither stops at what it does not know.
    #[test]
    fn notes_with_and_without_groups() {
        let key = seal::new().unwrap();
        let read = |notes: Value| Index::read(&Index::sealed(&json!({ "serial": 1, "notes": notes }), &key).unwrap(), &key[..64].try_into().unwrap()).unwrap().notes;
        let old = json!([{ "program": "0.3.6", "on": "pc", "title": "Buoy 0.3.6", "date": "2026-12-30", "text": ["a", "b"] }]);
        let n = read(old.clone());
        assert_eq!((n[0].id().as_str(), n[0].text.len(), n[0].changes().count()), ("2026-12-30 Buoy 0.3.6", 2, 0));
        assert_eq!(json!(n), old, "and goes out as it came: no word of groups where there are none");
        let new = json!([{ "program": "0.4.0", "title": "Buoy 0.4.0", "date": "2026-12-31", "text": ["地图：点一处就能去", "接着下"], "new": [{ "of": "地图", "text": "点一处就能去" }], "fixed": [{ "text": "接着下" }], "later": "a word of a later list" }]);
        let n = read(new);
        assert_eq!((n[0].new[0].of.as_str(), n[0].better.len(), n[0].fixed[0].text.as_str()), ("地图", 0, "接着下"));
        assert_eq!((n[0].lines(), n[0].id().as_str()), (n[0].text.clone(), "2026-12-31 Buoy 0.4.0"), "the groups and the lines say the same, and what it is known by is as before");
        // What the programs before 0.4.0 are: this form, with nothing that refuses a word.
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Before { program: String, title: String, date: String, text: Vec<String> }
        let b: Before = serde_json::from_value(json!(n[0])).unwrap();
        assert_eq!((b.program.as_str(), format!("{} {}", b.date, b.title).as_str(), &b.text), ("0.4.0", "2026-12-31 Buoy 0.4.0", &n[0].text));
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
        get(&web, &p, &d.join("have"), &d.join("to"), Duration::ZERO, &mut |n| last = n).unwrap();
        assert_eq!((last, std::fs::read(d.join("to/looks/new")).unwrap(), std::fs::read(d.join("to/exe")).unwrap()), (p.size(), b"new".to_vec(), b"program".to_vec()));
        assert!(!web.1.lock().unwrap().iter().any(|u| u.ends_with("same")));
        put_folder(&d.join("to"), &d.join("have")).unwrap();
        assert!(d.join("have/exe").is_file() && !d.join("have/gone").exists() && !d.join("to").exists());
        p.files[1].sha256 = sha(b"another");
        assert!(get(&web, &p, &d.join("have"), &d.join("to"), Duration::ZERO, &mut |_| ()).unwrap_err().contains("another file"));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Many small files at these addresses, each of which answers as `how` says: the address, the file, and how often it was asked for it.
    struct Line<F> { how: F, asked: Mutex<BTreeMap<String, u32>>, now: AtomicUsize, most: AtomicUsize }
    impl<F: Fn(&str, usize, u32) -> Result<(), &'static str> + Send + Sync> Net for Line<F> {
        fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
            let n = { let mut a = self.asked.lock().unwrap(); let n = a.entry(url.into()).or_insert(0); *n += 1; *n };
            self.most.fetch_max(self.now.fetch_add(1, Relaxed) + 1, Relaxed);
            std::thread::sleep(Duration::from_millis(3));
            self.now.fetch_sub(1, Relaxed);
            let (at, file) = url.strip_prefix("https://").unwrap().split_once('/').unwrap();
            let i = file[1..].parse().unwrap();
            so_far(1);
            (self.how)(at, i, n).map(|()| content(i)).or_else(|e| if e == "another" { Ok(b"another".to_vec()) } else { Err(e.into()) })
        }
    }
    fn line<F: Fn(&str, usize, u32) -> Result<(), &'static str>>(how: F) -> Line<F> { Line { how, asked: Mutex::default(), now: AtomicUsize::new(0), most: AtomicUsize::new(0) } }
    impl<F> Line<F> { fn asked(&self) -> u32 { self.asked.lock().unwrap().values().sum() } fn of(&self, at: &str) -> u32 { self.asked.lock().unwrap().iter().filter(|(u, _)| u.contains(at)).map(|(_, n)| n).sum() } }
    fn content(i: usize) -> Vec<u8> { format!("file {i}").into_bytes() }
    fn many(n: usize) -> Package {
        let files = (0..n).map(|i| File { name: format!("looks/{i}"), at: format!("f{i}"), size: content(i).len() as u64, sha256: sha(&content(i)) }).collect();
        Package { version: "2".into(), from: ["https://a", "https://b", "https://c"].map(String::from).into(), files }
    }
    fn whole(to: &Path, n: usize) -> bool { (0..n).all(|i| std::fs::read(to.join(format!("looks/{i}"))).is_ok_and(|b| b == content(i))) && std::fs::read_dir(to.join("looks")).unwrap().count() == n && std::fs::read_dir(to).unwrap().count() == 1 }

    #[test]
    fn what_breaks_off_is_asked_for_again() {
        let (d, p) = (folder("again"), many(28));
        let get = |net: &dyn Net, to: &str| get(net, &p, &d.join("none"), &d.join(to), Duration::from_millis(5), &mut |_| ());
        // Three files break off everywhere, the first time.
        let net = line(|_, i, n| if n == 1 && [3, 9, 20].contains(&i) { Err("the connection broke off") } else { Ok(()) });
        get(&net, "1").unwrap();
        assert!(whole(&d.join("1"), 28) && (2..=4).contains(&net.most.load(Relaxed)), "{} at once", net.most.load(Relaxed));
        // One address is dead, and one gives other files: only the third is right. It is soon asked first.
        let net = line(|at, _, _| match at { "a" => Err("the server does not answer"), "b" => Err("another"), _ => Ok(()) });
        get(&net, "2").unwrap();
        assert!(whole(&d.join("2"), 28) && net.of("//a/") <= 8 && net.of("//b/") <= 8, "{:?}", net.asked.lock().unwrap());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn one_missing_file_does_not_stop_the_others() {
        let (d, p) = (folder("one-missing"), many(28));
        let net = line(|_, i, _| if i == 3 { Err("the file is gone") } else { Ok(()) });
        let mut progress = vec![];
        let why = get(&net, &p, &d.join("none"), &d.join("to"), Duration::ZERO, &mut |n| progress.push(n)).unwrap_err();
        assert!(why.contains("looks/3"));
        assert!((0..28).filter(|i| d.join(format!("to/looks/{i}")).is_file()).count() == 27);
        assert!(progress.windows(2).all(|p| p[0] <= p[1]), "progress went backwards: {progress:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn initial_failures_use_missing_task_order() {
        let (d, p) = (folder("initial-failures"), many(12));
        let to = d.join("to");
        for i in 0..4 { files::put(&to.join(format!("looks/{i}")), &content(i)).unwrap(); }
        let net = line(|_, i, _| if i < 8 { Err("the first files are unavailable") } else { Ok(()) });
        let why = get(&net, &p, &d.join("none"), &to, Duration::ZERO, &mut |_| ()).unwrap_err();
        assert!(why.starts_with("8 of 12"), "{why}");
        assert_eq!(net.of("/f8"), 0, "a later task was requested after the initial batch failed");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_next_time_goes_on_where_it_ended() {
        let (d, p) = (folder("goes-on"), many(28));
        let to = d.join("to");
        let get = |net: &dyn Net, p: &Package| { let mut first = None; let r = get(net, p, &d.join("none"), &to, Duration::ZERO, &mut |n| { first.get_or_insert(n); }); (r, first.unwrap()) };
        // One file is nowhere: all others come, and it is not well.
        let net = line(|_, i, _| if i == 5 { Err("the server answers 404") } else { Ok(()) });
        let (r, _) = get(&net, &p);
        let why = r.unwrap_err();
        assert!(why.starts_with("1 of 28") && why.contains("looks/5") && why.contains("a: the server answers 404, b: ") && !to.join("looks/5").exists(), "{why}");
        // The program ended while it wrote, something of an earlier list is still there, and one file is spoilt.
        for (f, t) in [("looks/6.part", "fi"), ("old/x", "x"), ("y", "y"), ("looks/7", "spoilt")] { files::put(&to.join(f), t.as_bytes()).unwrap(); }
        let net = line(|_, _, _| Ok(()));
        let (r, first) = get(&net, &p);
        r.unwrap();
        assert!(whole(&to, 28) && net.asked() == 2, "{:?}", net.asked.lock().unwrap());
        assert_eq!(first, p.size() - p.files[5].size - p.files[7].size, "it begins with what is there");
        // A later version keeps what is the same.
        let mut later = many(28);
        later.files[2] = File { name: "looks/2".into(), at: "f99".into(), size: 7, sha256: sha(&content(99)) };
        later.files.pop();
        let net = line(|_, _, _| Ok(()));
        get(&net, &later).0.unwrap();
        assert!(net.asked() == 1 && std::fs::read(to.join("looks/2")).unwrap() == content(99) && !to.join("looks/27").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn nobody_there_is_soon_known() {
        let (d, p) = (folder("nobody"), many(28));
        for why in ["no such server, or no network", "another"] {
            let net = line(|_, _, _| Err(why));
            assert!(get(&net, &p, &d.join("none"), &d.join("to"), Duration::ZERO, &mut |_| ()).unwrap_err().starts_with("28 of 28"));
            assert!(net.asked() <= AT_ONCE as u32 * ROUNDS * 3 && !d.join("to/looks").exists(), "{}", net.asked());
        }
        // Nothing can be written: that is no reason to ask everybody.
        files::put(&d.join("full"), b"a file, no folder").unwrap();
        let net = line(|_, _, _| Ok(()));
        assert!(get(&net, &p, &d.join("none"), &d.join("full"), Duration::ZERO, &mut |_| ()).is_err() && net.asked() <= 2 * AT_ONCE as u32);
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

    /// A player's program lies on D while what is fetched lies on C: Windows moves no file from one disk to the other.
    #[test]
    fn files_come_from_another_disk() {
        let d = folder("disks");
        for (f, t) in [("home/a", "1"), ("new/a", "2"), ("new/b", "2")] { files::put(&d.join(f), t.as_bytes()).unwrap(); }
        let names: Vec<String> = ["a", "b"].iter().map(|n| n.to_string()).collect();
        let refused = |_: &Path, _: &Path| Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices));
        place(&d.join("new"), &names, &d.join("home"), refused).unwrap();
        assert!(std::fs::read(d.join("home/a")).unwrap() == b"2" && std::fs::read(d.join("home/b")).unwrap() == b"2" && std::fs::read(d.join("home/a.old")).unwrap() == b"1");
        assert!(!d.join("home/a.new").exists() && !d.join("new/a").exists());
        // One that does not arrive: the program stays whole, and nothing half lies beside it.
        files::put(&d.join("new/a"), b"3").unwrap();
        assert!(place(&d.join("new"), &names, &d.join("home"), refused).is_err());
        assert!(std::fs::read(d.join("home/a")).unwrap() == b"2" && !d.join("home/a.new").exists());
        // With Windows itself, where `BUOY_OTHER_DISK` names a folder on another disk than the tests' own.
        if let Some(other) = std::env::var_os("BUOY_OTHER_DISK").map(|o| PathBuf::from(o).join(format!("buoy-disks-{}", std::process::id()))) {
            for n in &names { files::put(&other.join(n), b"4").unwrap(); }
            assert_eq!(std::fs::rename(other.join("a"), d.join("home/x")).unwrap_err().kind(), std::io::ErrorKind::CrossesDevices);
            put_files(&other, &names, &d.join("home")).unwrap();
            assert!(std::fs::read(d.join("home/a")).unwrap() == b"4" && std::fs::read(d.join("home/b")).unwrap() == b"4");
            std::fs::remove_dir_all(other).unwrap();
        }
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
