//! Where the file is that a plugin names: in its folder, or on the list of one of its data sources.

use crate::manifest::Data;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Files { folder: PathBuf, sources: Vec<Source>, /// What the player is told of them, until a list or a file of them is another one.
    groups: Option<Vec<Group>> }

/// The sources that the player knows by one name: what their lists name, and what of it is here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group { pub name: String, /// The plugin cannot begin without it: it is fetched as a whole, and nothing of it is taken away.
    pub whole: bool, /// How many files its lists name; nobody knows while one of them has not come.
    pub all: Option<usize>, /// How many of them are here, and how many bytes lie in its folders.
    pub here: usize, pub bytes: u64, /// Where its lists go that are fetched, and each file that is not here, with its name.
    pub lists: Vec<PathBuf>, pub missing: BTreeMap<PathBuf, String> }

struct Source { data: Data, dir: PathBuf, list: Option<List>, /// If it is `live`: what is there was asked for by another list, such as one of an earlier version.
    other: bool }
/// The address of each file; if it is asked for with a POST, what is sent along; and whether the plugin begins without it.
type List = HashMap<String, (String, Option<String>, bool)>;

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

/// The files of a source that changes in place. A `spare` one that does not answer keeps nothing from the others.
pub struct Live { pub spare: bool, pub files: Vec<Far> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far { /// Where it can be had, the first choice first.
    pub urls: Vec<String>, /// What to send along, if it takes a POST; mostly nothing.
    pub post: Option<String>, /// Whether the server is told the name of this program.
    pub named: bool, /// What has one of these words in it is left out.
    pub without: Vec<String>, /// It never changes, wherever it comes from: what has come of it before the connection broke is kept, and the rest fetched later.
    pub still: bool, pub to: PathBuf }

/// What a missing file keeps the plugin from: it begins when it is there, when it was tried, or without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lack { Must, Tried, Later }

/// What has come of a file, and how long all of it is. Without that nobody knows whether another server goes on with the same one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part { pub bytes: Vec<u8>, pub of: Option<u64> }
impl Part {
    fn read(b: &[u8]) -> Part {
        let Some((n, bytes)) = b.split_first_chunk::<8>() else { return Part::default() };
        let of = u64::from_le_bytes(*n);
        if bytes.is_empty() || bytes.len() as u64 >= of { Part::default() } else { Part { bytes: bytes.into(), of: Some(of) } }
    }
    /// Whether the server goes on with this file: it says where it begins, and how long the whole file is.
    pub fn goes_on(&self, range: &str) -> bool {
        let said = range.trim().strip_prefix("bytes ").and_then(|r| { let (from, rest) = r.split_once('-')?; Some((from.parse::<u64>().ok()?, rest.split_once('/')?.1.parse::<u64>().ok()?)) });
        said.is_some_and(|(from, of)| from == self.bytes.len() as u64 && Some(of) == self.of)
    }
}

/// How often each server has failed since it last gave something. The one that works is asked first: each that does not costs seconds, for every file.
#[derive(Default)]
pub struct Roads(std::sync::Mutex<HashMap<String, u32>>);
impl Roads {
    fn server(url: &str) -> &str { url.split_once("//").map_or(url, |u| u.1).split('/').next().unwrap_or("") }
    fn sorted<'a>(&self, urls: &'a [String]) -> Vec<&'a String> {
        let known = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut all: Vec<&String> = urls.iter().collect();
        all.sort_by_key(|u| known.get(Roads::server(u)).copied().unwrap_or(0));
        all
    }
    fn went(&self, url: &str, well: bool) {
        let mut known = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let n = known.entry(Roads::server(url).into()).or_default();
        *n = if well { 0 } else { *n + 1 };
    }
}

/// What stands before the reason if it is this PC that does not take the file, as with a full disk.
const UNWRITTEN: &str = "not written: ";
pub fn unwritten(why: &str) -> bool { why.starts_with(UNWRITTEN) }
/// How often what has come of a file is written down while the rest still comes.
const KEEP: Duration = Duration::from_secs(10);

/// Whether the servers were there and would not give the file: soon after they will not either. `why` is what `Far::get` says.
pub fn refused(why: &str) -> bool { !why.is_empty() && why.split("; ").all(|w| w.contains(": the server answers 4") || w.contains(": the server says")) }

/// Whatever a server answers: the status, where to it sends whoever asks, and what it says.
pub struct Answer { pub status: u16, pub to: Option<String>, pub body: Vec<u8> }

/// Fetches from the network. The host asks only for what stands on a list.
pub trait Net: Send + Sync {
    /// `so_far` hears how many bytes are there.
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String>;
    /// All of a file, or what is lacking of it. If the connection breaks, what has come stays in `have`. `patient`: nobody else has it, so it may
    /// come as slowly as it likes. `goes` hears of all that is there, and says whether to go on.
    fn rest(&self, url: &str, have: &mut Part, _patient: bool, _goes: &mut dyn FnMut(&Part) -> bool) -> Result<(), String> { *have = Part { bytes: self.get(url, &mut |_| ())?, of: None }; Ok(()) }
    /// The same with a POST, which some servers want for a plain question. `body` is JSON or empty.
    fn post(&self, url: &str, _body: &str) -> Result<Vec<u8>, String> { Err(format!("{url}: no POST here")) }
    /// Either of the two, and the server is told what asks: "Buoy", without a version or anything of the player's.
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { match body { Some(b) => self.post(url, b), None => self.get(url, &mut |_| ()) } }
    /// Whether each byte costs something here, or there is an end to them. Where that cannot be asked: no.
    fn costly(&self) -> bool { false }
    /// What the server answers, and where to it sends whoever asks; nothing is followed.
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { Err(format!("{url}: nobody is sent on here")) }
    /// Asks for this and takes any answer, also one that is no file. Nothing is followed.
    fn any(&self, _url: &str, _so_far: &mut dyn FnMut(u64)) -> Result<Answer, String> { Err("nobody can be asked here".into()) }
    /// Says this JSON and takes any answer.
    fn tell(&self, url: &str, _body: &str) -> Result<Answer, String> { Err(format!("{url}: nothing can be said here")) }
    /// Hands over a zip of the player's, and gives the status and the answer. `ticket` is the same when the same is sent again.
    fn send(&self, url: &str, _zip: &[u8], _ticket: &str, _so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> { Err(format!("{url}: nothing can be sent here")) }
}
impl Far {
    /// Fetches it and lays it where it belongs. Once it is not `wanted` any more nothing is written: somebody else may be at the same file by then.
    /// `so_far` hears of all that is there of it, whenever more has come, if this one `tells`.
    pub fn bring(&self, net: &dyn Net, roads: &Roads, wanted: &dyn Fn() -> bool, so_far: &dyn Fn(u64)) -> Result<(), String> {
        let b = self.get(net, roads, wanted, so_far)?;
        if !wanted() { return Err("stopped".into()); }
        put(&self.to, &b).map_err(|e| format!("{UNWRITTEN}{e}"))?;
        let _ = std::fs::remove_file(self.some());
        Ok(())
    }
    /// Whether it is heard how it comes along: what is asked with words of its own is a short answer that comes at once.
    pub fn tells(&self) -> bool { self.post.is_none() && !self.named }
    /// Where what has come of it so far lies.
    fn some(&self) -> PathBuf { self.to.with_added_extension("some") }
    /// From the first that has it.
    pub fn get(&self, net: &dyn Net, roads: &Roads, wanted: &dyn Fn() -> bool, so_far: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
        let all = self.fetch(net, roads, wanted, so_far)?;
        if self.without.is_empty() { return Ok(all); }
        // Unread it is not kept either: nobody knows what is in it.
        let mut v = serde_json::from_slice(&all).map_err(|e| format!("cannot be sorted out: {e}"))?;
        if !clean(&mut v, &self.without.iter().map(|w| w.to_lowercase()).collect::<Vec<_>>()) { return Err("nothing of it may be kept".into()); }
        Ok(v.to_string().into_bytes())
    }
    fn fetch(&self, net: &dyn Net, roads: &Roads, wanted: &dyn Fn() -> bool, so_far: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
        let some = self.some();
        let mut have = if self.still { std::fs::read(&some).map_or_else(|_| Part::default(), |b| Part::read(&b)) } else { Part::default() };
        let (mut kept, mut why) = (have.bytes.len(), vec![]);
        for (n, url) in roads.sorted(&self.urls).into_iter().enumerate() {
            let mut ask = |url: &str| match &self.post {
                p if self.named => net.named(url, p.as_deref()),
                Some(body) => net.post(url, body),
                None => {
                    if !self.still || have.of.is_none() { have = Part::default(); }
                    self.rest(net, url, &mut have, &mut kept, n + 1 == self.urls.len(), wanted, so_far).map(|()| std::mem::take(&mut have.bytes))
                }
            };
            let got = match ask(url) { Err(e) if e == PACKED && self.post.is_none() && wanted() => ask(&today(url)), r => r };
            if !wanted() { return Err("stopped".into()); }
            match got.and_then(|b| match refusal(&b) { Some(says) => Err(format!("the server says: {says}")), None => Ok(b) }) {
                Ok(b) => { roads.went(url, true); return Ok(b) }
                Err(e) => { let e = format!("{url}: {e}"); if !refused(&e) { roads.went(url, false); } why.push(e); }
            }
        }
        if have.bytes.len() != kept { self.keep(&have); }
        Err(if why.is_empty() { "no address".into() } else { why.join("; ") })
    }
    /// What has come so far, for the next time.
    fn keep(&self, p: &Part) { if let Some(of) = p.of.filter(|_| self.still && !p.bytes.is_empty()) { let _ = put(&self.some(), &[&of.to_le_bytes()[..], &p.bytes].concat()); } }
    /// All that is lacking of it, from one server. One that does not go on with what is here is asked once more for all of it.
    #[allow(clippy::too_many_arguments)]
    fn rest(&self, net: &dyn Net, url: &str, have: &mut Part, kept: &mut usize, patient: bool, wanted: &dyn Fn() -> bool, so_far: &dyn Fn(u64)) -> Result<(), String> {
        let mut last = Instant::now();
        // `than`: only what is longer is worth more than what is written down already.
        let mut ask = |p: &mut Part, than: usize| {
            net.rest(url, p, patient, &mut |p| {
                if last.elapsed() > KEEP && p.bytes.len() > than { last = Instant::now(); self.keep(p); *kept = p.bytes.len(); }
                so_far(p.bytes.len() as u64);
                wanted()
            })?;
            if p.of.is_some_and(|of| of != p.bytes.len() as u64) { Err("the connection broke off".to_string()) } else { Ok(()) }
        };
        let had = have.bytes.len();
        let r = ask(have, had);
        if had == 0 || have.bytes.len() != had || !r.as_ref().is_err_and(|e| e == OTHER || e.starts_with("the server answers 4")) { return r; }
        let mut new = Part::default();
        let r = ask(&mut new, had);
        // Where nobody else has the file, nobody goes on with what was here.
        if r.is_ok() || new.bytes.len() > had || self.urls.len() == 1 && !new.bytes.is_empty() { *have = new; }
        r
    }
}
/// What `Net::rest` says of a server that does not go on with the file that is here.
pub const OTHER: &str = "another file";
/// What it says of a file that came packed in a way that was not asked for. A store between us and the server keeps a file as the first who asked
/// for it took it, and gives everybody that.
pub const PACKED: &str = "packed as nobody here unpacks it";
/// The same file by a name that nobody has asked for before today, with the number of the day behind it.
fn today(url: &str) -> String {
    let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400);
    format!("{url}{}{day}", if url.contains('?') { '&' } else { '?' })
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

/// What the player reads when a file was not written. Why goes into the log.
pub const FULL: &str = "硬盘写不进去，看看还有没有空间";

/// Whole or not at all, also when the power fails: a file that is there counts as good.
pub fn put(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = to.with_added_extension("part");
    to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create(&part)).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        // Half a file is of no use, and on a full disk it would hold the last room there is.
        .and_then(|()| std::fs::rename(&part, to)).map_err(|e| { let _ = std::fs::remove_file(&part); format!("{}: {e}", to.display()) })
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
        Files { folder, sources, groups: None }
    }
    /// `made`: what the plugin has made itself, which can be a list too.
    pub fn find(&mut self, name: &str, made: impl Fn(&str) -> Option<Vec<u8>>) -> Found {
        if !plain(name) { return Found::No; }
        let own = self.folder.join(name);
        if own.is_file() { return Found::Here(own); }
        let mut list = None;
        for s in &mut self.sources {
            s.read(&self.folder, &made);
            match &s.list {
                None => list = list.or(Some(s.far(&s.data.list, &s.data.list))),
                Some(l) => if let Some((address, post, _)) = l.get(name) {
                    let to = s.dir.join(local(name));
                    return if to.is_file() { Found::Here(to) } else { Found::Far(Far { post: post.clone(), ..s.far(address, name) }) };
                },
            }
        }
        list.map_or(Found::No, Found::List)
    }
    /// The plugin has made this file anew: if it is a list, what stood on it no longer counts.
    pub fn made(&mut self, name: &str) { for s in &mut self.sources { if s.data.list == name { s.list = None; self.groups = None; } } }
    /// Of the sources that are fetched as a whole: how many files there are, and those still missing, what is needed most
    /// first: the name, where it goes, and what it keeps the plugin from.
    /// Those whose list lies in the plugin's folder, or those whose list the plugin has `made`: without the first it cannot even start.
    pub fn whole(&self, made: Option<&dyn Fn(&str) -> Option<Vec<u8>>>) -> (usize, Vec<(String, PathBuf, Lack)>) {
        let mut all = (0, vec![]);
        for s in self.sources.iter().filter(|s| s.data.whole) {
            let own = std::fs::read(self.folder.join(&s.data.list)).ok();
            let names = match made { None => own, Some(made) => if own.is_none() { made(&s.data.list) } else { None } }.map(|b| self::list(&b)).unwrap_or_default();
            all.0 += names.len();
            all.1.extend(names.into_iter().map(|(n, (_, _, later))| { let to = s.dir.join(local(&n)); (n, to, if later { Lack::Later } else if s.data.spare { Lack::Tried } else { Lack::Must }) }).filter(|(n, to, _)| !self.folder.join(n).is_file() && !to.is_file()));
        }
        all.1.sort_by(|a, b| (a.2, &a.0).cmp(&(b.2, &b.0)));
        all
    }
    /// Of the sources that change in place: the files of each, where they come from and lie, as far as they were fetched, when that was, and
    /// whether any was asked for by another list than the present one: under the same name it may say something else then.
    pub fn live(&self) -> Option<(Vec<Live>, std::time::SystemTime, bool)> {
        let mut all = vec![];
        for s in self.sources.iter().filter(|s| s.data.live) {
            let l = self::list(&std::fs::read(self.folder.join(&s.data.list)).ok()?);
            let files = l.iter().map(|(n, (a, post, _))| Far { post: post.clone(), ..s.far(a, n) }).filter(|f| f.to.is_file()).collect();
            all.push(Live { spare: s.data.spare, files });
        }
        let when = all.iter().flat_map(|l| &l.files).filter_map(|f| f.to.metadata().ok()?.modified().ok()).min()?;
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
        self.groups = None;
    }
    /// What the player is told of the sources, those of one name together, in the order of the manifest. The folders are looked through once;
    /// after that `came` and `changed` keep it right.
    pub fn groups(&mut self, made: impl Fn(&str) -> Option<Vec<u8>>) -> &[Group] {
        if self.groups.is_none() {
            // A file that two lists name is had from the first.
            let (mut all, mut named): (Vec<Group>, HashSet<&str>) = (vec![], HashSet::new());
            for s in &mut self.sources {
                s.read(&self.folder, &made);
                let at = all.iter().position(|g| g.name == s.data.name).unwrap_or_else(|| { all.push(Group { name: s.data.name.clone(), all: Some(0), ..Group::default() }); all.len() - 1 });
                let (g, (lies, bytes)) = (&mut all[at], below(&s.dir));
                (g.whole, g.bytes) = (g.whole || s.data.whole, g.bytes + bytes);
                g.lists.push(s.dir.join(local(&s.data.list)));
                let Some(l) = &s.list else { g.all = None; continue };
                for n in l.keys().filter(|n| named.insert(n.as_str())) {
                    g.all = g.all.map(|n| n + 1);
                    let to = s.dir.join(local(n));
                    if lies.contains(&to) || self.folder.join(n).is_file() { g.here += 1; } else { g.missing.insert(to, n.clone()); }
                }
            }
            self.groups = Some(all);
        }
        self.groups.as_deref().unwrap_or_default()
    }
    /// This file has come.
    pub fn came(&mut self, to: &Path) {
        if let Some(g) = self.groups.iter_mut().flatten().find(|g| g.missing.contains_key(to)) { g.missing.remove(to); g.here += 1; g.bytes += to.metadata().map_or(0, |m| m.len()); }
        // A list, of which only now is known what it names, or a file that was here and is another one now.
        else if self.sources.iter().any(|s| to.starts_with(&s.dir)) { self.groups = None; }
    }
    /// A file of the sources is gone, or somebody else has laid one there.
    pub fn changed(&mut self) { self.groups = None; }
    /// Of the sources with this name: each file that is not here, as it is fetched, and the lists that nobody has yet; in the order of their names.
    pub fn lacking(&mut self, name: &str, made: impl Fn(&str) -> Option<Vec<u8>>) -> Result<(Vec<Far>, Vec<Far>), String> {
        self.groups(made);
        let Some(g) = self.groups.iter().flatten().find(|g| g.name == name) else { return Err(format!("no data source is called \"{name}\"")) };
        let (mut files, mut lists) = (vec![], vec![]);
        for s in self.sources.iter().filter(|s| s.data.name == name) {
            let Some(l) = &s.list else { lists.push(s.far(&s.data.list, &s.data.list)); continue };
            files.extend(l.iter().map(|(n, (address, post, _))| Far { post: post.clone(), ..s.far(address, n) }).filter(|f| g.missing.contains_key(&f.to)));
        }
        files.sort_by(|a, b| a.to.cmp(&b.to));
        Ok((files, lists))
    }
    /// Takes away what has come of the sources with this name, and says how many files and bytes that were, and in which folders. A list
    /// that was fetched stays: it says what there is. Nothing goes of sources without which the plugin cannot begin, and nothing outside
    /// their own folders.
    pub fn drop_group(&mut self, name: &str) -> Result<(usize, u64, Vec<PathBuf>), String> {
        let of: Vec<&Source> = self.sources.iter().filter(|s| s.data.name == name).collect();
        if of.is_empty() { return Err(format!("no data source is called \"{name}\"")); }
        if of.iter().any(|s| s.data.whole) { return Err(format!("\"{name}\" is fetched as a whole: the plugin cannot begin without it")); }
        let mut gone = (0, 0);
        for s in &of { empty(&s.dir, &s.dir.join(local(&s.data.list)), &mut gone); }
        let dirs = of.into_iter().map(|s| s.dir.clone()).collect();
        self.groups = None;
        Ok((gone.0, gone.1, dirs))
    }
}

/// All files below a folder, and how many bytes they have. What is being written and what lies half here does not count.
fn below(at: &Path) -> (HashSet<PathBuf>, u64) {
    let (mut all, mut bytes, mut folders) = (HashSet::new(), 0, vec![at.to_path_buf()]);
    while let Some(d) = folders.pop() {
        for (p, m) in std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| Some((f.path(), f.metadata().ok()?))) {
            if m.is_dir() { folders.push(p); continue }
            if !p.extension().is_some_and(|e| e == "part" || e == "some") { bytes += m.len(); }
            all.insert(p);
        }
    }
    (all, bytes)
}
/// Takes every file below a folder away but `keep` and what is being written this moment, and the folders in it that are empty then.
/// A link is taken away itself: what it leads to is somebody else's.
fn empty(at: &Path, keep: &Path, gone: &mut (usize, u64)) {
    for f in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let (p, Ok(kind)) = (f.path(), f.file_type()) else { continue };
        if kind.is_dir() { empty(&p, keep, gone); let _ = std::fs::remove_dir(&p); continue }
        if p == keep || p.extension().is_some_and(|e| e == "part") { continue }
        let bytes = f.metadata().map_or(0, |m| m.len());
        if std::fs::remove_file(&p).or_else(|_| std::fs::remove_dir(&p)).is_ok() && !kind.is_symlink() { *gone = (gone.0 + 1, gone.1 + bytes); }
    }
}

impl Source {
    /// Its list, if nobody has read it yet. Whatever is there is the list, if perhaps an empty one: fetching it again and again would not make it better.
    fn read(&mut self, folder: &Path, made: &impl Fn(&str) -> Option<Vec<u8>>) {
        if self.list.is_some() { return; }
        let own = std::fs::read(folder.join(&self.data.list)).ok().or_else(|| made(&self.data.list));
        self.list = own.or_else(|| std::fs::read(self.dir.join(&self.data.list)).ok()).map(|b| self::list(&b));
    }
    fn far(&self, address: &str, name: &str) -> Far { Far { urls: self.data.from.all().iter().map(|f| format!("{}/{address}", f.trim_end_matches('/'))).collect(), post: None, named: self.data.named, without: self.data.without.clone(), still: !self.data.live, to: self.dir.join(local(name)) } }
}

/// A line for each file: its name, a tab, its address; and after more tabs `post` and what is sent along, or `later`.
fn list(b: &[u8]) -> List {
    String::from_utf8_lossy(b).lines().filter_map(|l| { let mut p = l.split('\t').map(str::trim); let (n, a, how) = (p.next()?, p.next()?, p.next()); Some((n, a, (how == Some("post")).then(|| p.next().unwrap_or_default().to_string()), how == Some("later"))) })
        .filter(|(n, a, ..)| plain(n) && plain(a)).map(|(n, a, post, later)| (n.to_string(), (a.to_string(), post, later))).collect()
}
/// Names of files that Windows does not take.
fn local(name: &str) -> String { name.replace(['?', '*', '"', '<', '>', '|'], "_") }

/// Of all files in a folder, with as much as has come of those on their way.
pub fn weight(at: PathBuf, coming: &BTreeMap<PathBuf, u64>) -> u64 {
    let (mut sum, mut left, mut folders) = (0, coming.clone(), vec![at]);
    while let Some(d) = folders.pop() {
        for (p, m) in std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| Some((f.path(), f.metadata().ok()?))) {
            if m.is_dir() { folders.push(p); continue }
            // What is being written, and what lies half here of one that is counted as it comes.
            let kind = p.extension().unwrap_or_default();
            if kind == "part" || kind == "some" && coming.contains_key(&p.with_extension("")) { continue }
            left.remove(&p);
            sum += m.len();
        }
    }
    sum + left.values().sum::<u64>()
}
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
        let get = |s| Far { urls: vec!["x".into()], post: None, named: false, without: vec!["<Script".into(), "77".into()], still: false, to: PathBuf::new() }.get(&Says(s), &Roads::default(), &|| true, &|_| ()).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(get(r#"{"data":[{"id":1,"at":[1.5,2]},{"id":2,"text":"a<sCRIPT>b"},{"id":3,"kind":77},{"id":4,"of":{"x":"\u003cscript"}},{"id":5,"pictures":["a","<script"]}],"n":5}"#).unwrap(),
            r#"{"data":[{"at":[1.5,2],"id":1},{"id":5,"pictures":["a"]}],"n":5}"#);
        assert!(get(r#"{"data":[],"says":"<script"}"#).is_err() && get("<html>").is_err());
    }

    #[test]
    fn an_answer_that_says_no_is_not_the_file() {
        // The first address says no, the second has it.
        struct Two(&'static str);
        impl Net for Two { fn get(&self, u: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Ok(if u == "a" { self.0.into() } else { b"file".to_vec() }) } }
        let get = |says, urls: &[&str]| Far { urls: urls.iter().map(|u| u.to_string()).collect(), post: None, named: false, without: vec![], still: false, to: PathBuf::new() }.get(&Two(says), &Roads::default(), &|| true, &|_| ());
        for no in [r#"{"code":102,"msg":"服务器外部错误","data":null}"#, r#"{"retcode":-1,"message":"system error","data":{}}"#, r#"{"success":false,"Code":"500","Message":"x","result":"","traceId":"ab"}"#, r#"{"error":"not found","error_description":"no such map"}"#] {
            assert!(get(no, &["a"]).unwrap_err().contains("the server says"), "{no}");
            assert_eq!(get(no, &["a", "b"]).unwrap(), b"file");
        }
        for yes in [r#"{"code":0,"msg":"","data":[]}"#, r#"{"code":1,"msg":"success","data":[]}"#, r#"{"code":200,"msg":"ok","data":[{"id":1}]}"#, r#"{"code":0,"message":"OK","data":{"list":[]}}"#, r#"{"code":0,"msg":"ok","data":"H4sIAAA"}"#, r#"{"name":"a","code":3,"info":"b"}"#, r#"{"data":[]}"#, "[]", "{}", "code: 1, msg: x"] { assert_eq!(get(yes, &["a"]).unwrap(), yes.as_bytes(), "{yes}"); }
    }

    /// Whoever comes second gets it as the first has asked for it, whatever he asks for himself.
    #[test]
    fn a_file_that_came_packed_is_asked_for_by_another_name() {
        struct Store { always: bool, asked: std::sync::Mutex<Vec<String>> }
        impl Net for Store {
            fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
                self.asked.lock().unwrap().push(url.into());
                if self.always || url.ends_with("/a") || url.ends_with("=1") { Err(PACKED.into()) } else { Ok(b"file".to_vec()) }
            }
        }
        let get = |net: &Store, url: &str| Far { urls: vec![url.into()], post: None, named: false, without: vec![], still: true, to: PathBuf::from("nowhere") }.get(net, &Roads::default(), &|| true, &|_| ());
        let (net, never) = (Store { always: false, asked: Default::default() }, Store { always: true, asked: Default::default() });
        for (url, sign) in [("https://x/a", '?'), ("https://x/a?buoy=1", '&')] {
            assert_eq!(get(&net, url).unwrap(), b"file");
            let asked = std::mem::take(&mut *net.asked.lock().unwrap());
            assert!(asked.len() == 2 && asked[0] == url && asked[1].strip_prefix(url).and_then(|r| r.strip_prefix(sign)).is_some_and(|d| d.parse::<u64>().is_ok_and(|d| d > 20_000)), "{asked:?}");
        }
        let why = get(&never, "https://x/a").unwrap_err();
        assert!(why.contains(PACKED) && !refused(&why) && never.asked.lock().unwrap().len() == 2, "{why}");
    }

    /// Servers with a file of 1000 bytes: each gives at most `breaks` of it at a time. `other` has another file under that name, `whole` gives
    /// no rest of a file, `short` takes less for the whole, and `gone` is not there.
    struct Weak { file: Vec<u8>, breaks: std::sync::Mutex<usize>, asked: std::sync::Mutex<Vec<(String, usize, bool)>> }
    impl Net for Weak {
        fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { unreachable!() }
        fn rest(&self, url: &str, have: &mut Part, patient: bool, goes: &mut dyn FnMut(&Part) -> bool) -> Result<(), String> {
            let n = have.bytes.len();
            self.asked.lock().unwrap().push((url[8..].split('/').next().unwrap().into(), n, patient));
            if url.contains("gone") { return Err("no connection to the server".into()); }
            if url.contains("whole") && n > 0 { return Err("the server answers 416".into()); }
            let file = if url.contains("other") { vec![9; 700] } else { self.file.clone() };
            if have.of.is_some() { if !have.goes_on(&format!("bytes {n}-{}/{}", file.len() - 1, file.len())) { return Err(OTHER.into()); } } else { have.of = Some(file.len() as u64); }
            let to = (n + *self.breaks.lock().unwrap()).min(file.len());
            for b in file[n..to].chunks(100) { have.bytes.extend_from_slice(b); if !goes(have) { return Err("stopped".into()); } }
            if to < file.len() && !url.contains("short") { Err("the connection broke off".into()) } else { Ok(()) }
        }
    }
    impl Weak {
        fn new(breaks: usize) -> Weak { Weak { file: (0..1000u32).map(|i| i as u8).collect(), breaks: breaks.into(), asked: Default::default() } }
        fn gives(&self, n: usize) { *self.breaks.lock().unwrap() = n; }
        fn asked(&self) -> Vec<(String, usize, bool)> { std::mem::take(&mut self.asked.lock().unwrap()) }
    }
    /// A file of that name, in a folder of its own.
    fn far(d: &Path, urls: &[&str], still: bool) -> Far { Far { urls: urls.iter().map(|u| format!("https://{u}/a")).collect(), post: None, named: false, without: vec![], still, to: d.join("a.webp") } }
    /// A player takes the photos away to have room: the ground of the map stays, and so does all that is not in the folders of those
    /// sources, also what a link in them leads to.
    #[test]
    fn what_is_here_is_counted_and_only_what_can_be_spared_goes() {
        let d = folder("groups");
        let data = |id: &str, name: &str, whole: bool| Data { id: id.into(), name: name.into(), from: From::Any(vec!["https://example.org".into()]), list: format!("{id}.txt"), whole, spare: false, live: false, named: false, without: vec![], when: None };
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::write(d.join("own/map.txt"), "ground.json\tg\n").unwrap();
        std::fs::write(d.join("own/a.txt"), "a/1.jpg\tp1\na/2.jpg\tp2\nown.jpg\tp3\n").unwrap();
        std::fs::write(d.join("own/own.jpg"), "it came with the plugin").unwrap();
        let mut f = Files::new(d.join("own"), &[data("map", "地图", true), data("a", "照片", false), data("b", "照片", false)], d.join("data"));
        put(&d.join("data/map/ground.json"), b"12345").unwrap();
        put(&d.join("data/a/a/1.jpg"), b"123").unwrap();
        // Half a file is not here.
        put(&d.join("data/a/a/2.jpg.some"), b"12").unwrap();
        let of = |f: &mut Files| f.groups(none).iter().map(|g| (g.name.clone(), g.whole, g.all, g.here, g.bytes, g.missing.len())).collect::<Vec<_>>();
        assert_eq!(of(&mut f), [("地图".into(), true, Some(1), 1, 5, 0), ("照片".into(), false, None, 2, 3, 1)], "nobody knows how many there are before the second list has come");
        let list = "b/1.jpg\tq1\nb/2.jpg\tq2\na/1.jpg\tq3\n";
        put(&d.join("data/b/b.txt"), list.as_bytes()).unwrap();
        f.came(&d.join("data/b/b.txt"));
        assert_eq!(of(&mut f)[1], ("照片".into(), false, Some(5), 2, 3 + list.len() as u64, 3), "a file that both lists name is one file");
        put(&d.join("data/b/b/2.jpg"), b"1234").unwrap();
        f.came(&d.join("data/b/b/2.jpg"));
        assert_eq!(of(&mut f)[1], ("照片".into(), false, Some(5), 3, 7 + list.len() as u64, 2));
        let (files, lists) = f.lacking("照片", none).unwrap();
        assert_eq!((files.iter().map(|f| f.to.clone()).collect::<Vec<_>>(), lists.len()), (vec![d.join("data/a").join(local("a/2.jpg")), d.join("data/b").join(local("b/1.jpg"))], 0));

        std::fs::write(d.join("data/beside.txt"), "x").unwrap();
        std::fs::create_dir_all(d.join("his")).unwrap();
        std::fs::write(d.join("his/own.txt"), "x").unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("data").join("a").join("out")).arg(d.join("his")).output().unwrap().status.success());
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.join("his"), d.join("data/a/out")).unwrap();
        assert!(f.drop_group("地图").is_err() && f.drop_group("没有").is_err());
        let (files, bytes, _) = f.drop_group("照片").unwrap();
        assert_eq!((files, bytes), (3, 9));
        for stays in ["data/map/ground.json", "data/b/b.txt", "data/beside.txt", "his/own.txt", "own/own.jpg", "own/a.txt"] { assert!(d.join(stays).is_file(), "{stays}"); }
        assert!(!d.join("data/a/a").exists() && !d.join("data/a/out").exists() && !d.join("data/b/b").exists());
        assert_eq!(of(&mut f), [("地图".into(), true, Some(1), 1, 5, 0), ("照片".into(), false, Some(5), 1, list.len() as u64, 4)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("buoy-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }

    /// What has come is never fetched twice, and never joined to another file.
    #[test]
    fn a_file_goes_on_where_it_broke_off() {
        let (d, net, roads, both) = (folder("some"), Weak::new(400), Roads::default(), ["gone", "weak"]);
        let (there, some) = (d.join("a.webp"), d.join("a.webp.some"));
        let bring = |urls: &[&str], still| far(&d, urls, still).bring(&net, &roads, &|| true, &|_| ());
        assert!(bring(&both, true).unwrap_err().contains("broke off"));
        assert_eq!(net.asked(), [("gone".into(), 0, false), ("weak".into(), 0, true)]);
        // As after a new start: both have failed once. Then the one that gave the file goes first.
        assert!(bring(&both, true).is_err());
        assert_eq!(net.asked(), [("gone".into(), 400, false), ("weak".into(), 400, true)]);
        bring(&both, true).unwrap();
        assert!(std::fs::read(&there).unwrap() == net.file && !some.exists() && net.asked().last() == Some(&("weak".into(), 800, true)));
        net.gives(1000);
        bring(&both, true).unwrap();
        assert_eq!(net.asked(), [("weak".into(), 0, false)]);
        // How much is there is told as it comes, with what was there before.
        let heard = std::cell::RefCell::new(vec![]);
        net.gives(300);
        for _ in 0..2 { let _ = far(&d, &["weak"], true).bring(&net, &roads, &|| true, &|n| heard.borrow_mut().push(n)); }
        assert_eq!(heard.take(), [100, 200, 300, 400, 500, 600]);
        std::fs::remove_file(&some).unwrap();
        // What changes in place is never put together from two times.
        net.gives(400);
        net.asked();
        assert!(bring(&["weak"], false).is_err() && bring(&["weak"], false).is_err() && net.asked().iter().all(|a| a.1 == 0) && !some.exists());
        assert!(refused("https://a/x: the server answers 404; https://b/x: the server says: 102 no") && !refused("https://a/x: the server answers 404; https://b/x: no connection to the server"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// A server that will not go on with what is here gives all of it, and what is here is not lost before something better has come.
    #[test]
    fn what_has_come_never_blocks_a_file() {
        let (d, net, roads) = (folder("blocks"), Weak::new(400), Roads::default());
        let some = || std::fs::read(d.join("a.webp.some")).map_or(0, |b| b.len() - 8);
        let bring = |urls: &[&str]| far(&d, urls, true).bring(&net, &roads, &|| true, &|_| ()).map(|()| std::fs::read(d.join("a.webp")).unwrap());
        for (server, whole) in [("whole", net.file.clone()), ("other", vec![9; 700])] {
            net.gives(400);
            assert!(bring(&["weak"]).is_err() && some() == 400);
            net.gives(300);
            assert!(bring(&["gone", server]).is_err() && some() == 400, "{server}: less than what is here");
            net.gives(1000);
            net.asked();
            assert_eq!(bring(&["gone", server]).unwrap(), whole);
            assert_eq!(net.asked().iter().filter(|a| a.0 == server).map(|a| a.1).collect::<Vec<_>>(), [400, 0]);
        }
        // Nobody else has it: what was here is of no use any more.
        net.gives(400);
        assert!(bring(&["weak"]).is_err());
        net.gives(300);
        assert!(bring(&["other"]).is_err() && some() == 300);
        net.gives(400);
        assert_eq!(bring(&["other"]).unwrap(), [9; 700]);
        // One that ends early and says that this was all.
        assert!(bring(&["short"]).unwrap_err().contains("broke off") && some() == 400);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// The program ends, or the disk is full: nothing half lies where a file belongs, and what has come is still there.
    #[test]
    fn a_file_that_cannot_be_laid_down() {
        let (d, net, roads) = (folder("down"), Weak::new(400), Roads::default());
        assert!(far(&d, &["weak"], true).bring(&net, &roads, &|| true, &|_| ()).is_err());
        net.gives(1000);
        let turns = std::cell::Cell::new(0);
        assert_eq!(far(&d, &["weak"], true).bring(&net, &roads, &|| { turns.set(turns.get() + 1); turns.get() < 3 }, &|_| ()).unwrap_err(), "stopped");
        assert!(!d.join("a.webp").exists() && d.join("a.webp.some").exists());
        // A folder of that name stands for whatever keeps the file from being written.
        std::fs::create_dir_all(d.join("a.webp/x")).unwrap();
        let why = far(&d, &["weak"], true).bring(&net, &roads, &|| true, &|_| ()).unwrap_err();
        assert!(unwritten(&why) && !refused(&why) && d.join("a.webp.some").exists(), "{why}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_a_whole_source_still_lacks() {
        let d = std::env::temp_dir().join(format!("buoy-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own")).unwrap();
        std::fs::create_dir_all(d.join("data/map")).unwrap();
        std::fs::write(d.join("own/map.txt"), "a\ta\nb\tx/b?q=1\tpost\t{\"q\":1}\nc\tc\tpost\ne\te\tlater\n").unwrap();
        std::fs::write(d.join("own/a"), "").unwrap();
        std::fs::write(d.join("data/map/c"), "").unwrap();
        let data = |id: &str, whole| Data { id: id.into(), name: String::new(), from: From::One("https://example.org".into()), list: "map.txt".into(), whole, spare: false, live: whole, named: whole, without: vec![], when: None };
        assert_eq!(Files::new(d.join("own"), &[data("photos", false), data("map", true)], d.join("data")).whole(None), (4, vec![("b".to_string(), d.join("data/map/b"), Lack::Must), ("e".to_string(), d.join("data/map/e"), Lack::Later)]));
        let all = [data("photos", false), data("map", true)];
        let mut f = Files::new(d.join("own"), &all, d.join("data"));
        let Found::Far(b) = f.find("b", none) else { panic!() };
        assert!(b.post.as_deref() == Some(r#"{"q":1}"#) && b.urls == ["https://example.org/x/b?q=1"] && !b.named && f.live().unwrap().0[0].files[0].named);
        assert_eq!(f.live().unwrap().0[0].files[0].post.as_deref(), Some(""));
        assert_eq!(f.live().unwrap().0.iter().flat_map(|l| &l.files).map(|f| f.to.clone()).collect::<Vec<_>>(), [d.join("data/map/c")]);
        // What is no longer on the list goes; what came from another address goes too.
        std::fs::write(d.join("data/map/old"), "").unwrap();
        f.sweep(none);
        assert!(d.join("data/map/c").is_file() && !d.join("data/map/old").exists());
        Files::new(d.join("own"), &[Data { from: From::One("https://example.net".into()), ..data("map", true) }], d.join("data"));
        assert!(!d.join("data/map").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
