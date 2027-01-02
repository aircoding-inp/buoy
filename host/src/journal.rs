//! What happened while the program ran, for whoever has to find out later what went wrong on somebody else's PC. Its text goes to our
//! service once the run is over, if the player has not turned that off: program/usage.rs, `Past`. All else stays on his PC until he
//! sends it, see program/feedback.rs; `runs` says what there is to send.
//!
//! Each run has a folder of its own in `data/logs`, named after its beginning, with `log.txt` and a folder for each moment that was
//! kept: small pictures of what the plugins read, `kept.csv` that says when and where each was, and `play.txt`, so that
//! `buoy-dev run <moment> <plugin> --play <moment>/play.txt` shows a plugin the same again. `told.jsonl` has what the plugin that leads
//! was told, all but where the player was, which is in his track; `tracks.txt` says which that is: `buoy-dev replay <run>` leads him again.
//!
//! Beside it, in `data/routes`, each run has the way that the player went, with pictures of its own: route.rs.
//!
//! Never in it: a picture of the whole screen, the name of the player's account in Windows, where the program lies, what he has written
//! himself, such as the name of a route, not even how long it is, where the online service is, where a file of his lies, and an address
//! in a network.
//! A run that is over is packed, and old ones go away by themselves.

use crate::machine;
use crate::picture::{Image, Rect, Shot};
use crate::route::{self, Route};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, atomic::{AtomicIsize, Ordering::SeqCst}};
use std::time::{Duration, Instant};

/// How much of earlier runs stays: the newest, as many and as large in all as this.
const RUNS: usize = 12;
const BEFORE: u64 = 10 << 20;
/// Of this run: the pictures; the text, of which the end is kept, in two files as large as this, and of what was before it the beginning
/// and the mistakes; and what the plugin that leads was told, of which the beginning is. All text together stays below 2 MB, and everything
/// below 20.
const PICTURES: u64 = 8 << 20;
const TEXT: u64 = 640 << 10;
const KEPT: usize = 96 << 10;
const BEGINNING: usize = 32 << 10;
const TOLD: u64 = 640 << 10;
/// Lines a minute of one plugin, and as many mistakes beside them; and the length of one.
const LINES: u32 = 200;
const LONG: usize = 600;
/// How old the oldest picture may be that is kept with a moment.
const MINUTE: u64 = 60_000;
/// A line that comes again while one like it is among the last so many is counted and not written.
const SAME: usize = 8;
const LOG: &str = "log.txt";
const BEFORE_IT: &str = "log-before.txt";
const KEPT_FILE: &str = "log-kept.txt";
const TOLD_FILE: &str = "told.jsonl";
const TRACKS: &str = "tracks.txt";
/// In a run whose text may go to our service, until it has: the number of this installation. One of an older version has none.
const GOES: &str = "goes";
/// The end of a file's name that is packed.
const PACKED: &str = ".gz";
/// The last line of a run that has ended as it should.
const END: &str = "end";
/// Who says what no plugin says.
const ME: &str = "buoy";
/// What the player has written himself, or where a file of his lies.
pub const HIDDEN: &str = "<hidden>";

pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// Something worth keeping pictures of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why { /// The player said so.
    Noted, /// He walks, and is not found.
    Lost, /// He is found far away from one moment to the next, or on one chart and then on another.
    Jump, /// The opened map showed him elsewhere.
    Differs, /// Something was seen to be taken.
    Taken }
impl Why {
    pub fn word(self) -> &'static str { match self { Why::Noted => "noted", Why::Lost => "lost", Why::Jump => "jump", Why::Differs => "differs", Why::Taken => "taken" } }
    /// From how long before the moment on there are pictures.
    fn back(self) -> u64 { match self { Why::Noted | Why::Lost => MINUTE, Why::Jump | Why::Differs => 20_000, Why::Taken => 6_000 } }
}

/// `text`: how everything stood; `open`: the screens that were open; `now`: pictures of this very moment.
pub struct Moment { pub why: Why, pub text: String, pub open: Vec<String>, pub size: (u32, u32), pub now: Vec<Shot> }

enum Line { Head(String), Hide(String, &'static str), Note { at: u64, who: String, text: String }, Piece { at: u64, size: (u32, u32), shot: Shot }, Moment(u64, Moment), Way { at: u64, text: String }, Stray { at: u64, shot: Shot }, Scene { at: u64, shot: Shot }, Told(String), Track(PathBuf), Visit { at: u64, place: String, how: &'static str }, Flush(Sender<()>), End(Sender<()>) }

/// The way there, from any thread; the default leads nowhere. Nothing here waits for the disk.
#[derive(Clone, Default)]
pub struct Journal(Option<Arc<Desk>>);
struct Desk { send: Mutex<Sender<Line>>, all: PathBuf, own: PathBuf, routes: PathBuf, clean: Clean, crashed: bool, begun: Instant }

impl Journal {
    /// Begins the log of this run in `<data>/logs`. `home`: the folder that `data` is in.
    pub fn begin(data: &Path, home: &Path) -> Result<Journal, String> { Journal::begin_with(data, home, None) }
    /// `program`: where the program's own files are, if that is another folder.
    pub fn begin_with(data: &Path, home: &Path, program: Option<&Path>) -> Result<Journal, String> {
        let all = data.join("logs");
        std::fs::create_dir_all(&all).map_err(|e| format!("{}: {e}", all.display()))?;
        let old = runs(&all).pop();
        let broken = old.as_ref().is_some_and(|r| broke_off(r));
        let crashed = broken && machine::fell();
        let before = old.map(|r| if crashed { "the run before this one ended by itself" } else if broken { "the run before this one was ended from outside" } else if machine::appended(&r.join(LOG)) { "the run before this one is not over yet" } else { "the run before this one ended as it should" });
        sweep(&all);
        let clock = Clock::new();
        let begun = now_ms();
        let name = clock.name(begun);
        let own = (0..100).map(|i| all.join(if i == 0 { name.clone() } else { format!("{name}-{i}") })).find(|p| std::fs::create_dir(p).is_ok()).ok_or(format!("{}: no folder for this run", all.display()))?;
        let clean = Clean::new(home, program);
        let routes = data.join("routes");
        let w = Writer { route: Route::new(routes.join(self::name(&own)), begun, clock.0), own: own.clone(), clean: clean.clone(), clock, head: head(""), file: None, before, written: 0, last: String::new(), lines: BTreeMap::new(), minute: 0, same: VecDeque::new(), told: 0, recent: VecDeque::new(), kept: vec![] };
        let (send, inbox) = channel();
        let (old, logs) = (routes.clone(), all.clone());
        std::thread::Builder::new().name(WRITER.into()).spawn(move || { route::sweep(&runs(&old)); for r in runs(&logs) { if r != w.own { pack(&r); } } w.run(inbox) }).map_err(|e| e.to_string())?;
        Ok(Journal(Some(Arc::new(Desk { send: Mutex::new(send), all, own, routes, clean, crashed, begun: Instant::now() }))))
    }
    pub fn on(&self) -> bool { self.0.is_some() }
    /// Whether the run before this one ended by itself.
    pub fn crashed(&self) -> bool { self.0.as_ref().is_some_and(|d| d.crashed) }
    /// How long this run has been going on, in milliseconds.
    pub fn age(&self) -> u64 { self.0.as_ref().map_or(0, |d| d.begun.elapsed().as_millis() as u64) }
    /// From now on `is` stands for this text wherever it comes.
    pub fn hide(&self, what: &str, is: &'static str) { self.send(Line::Hide(what.into(), is)); }
    /// Where the log of this run is.
    pub fn folder(&self) -> Option<&Path> { self.0.as_ref().map(|d| d.own.as_path()) }
    /// The player's way in this run is written down there. That stands in the run's folder: after a crash nobody else knows it.
    pub fn track(&self, path: PathBuf) { self.send(Line::Track(path)); }
    /// What the plugin that leads was told, as one line of JSON.
    pub fn told(&self, line: impl FnOnce() -> String) { if self.on() { self.send(Line::Told(line())); } }
    /// The plugins and their versions, for the beginning of the files that come after this one: here each says it when it is loaded.
    pub fn head(&self, plugins: String) { self.send(Line::Head(plugins)); }
    fn send(&self, l: Line) { if let Some(d) = &self.0 { let _ = d.send.lock().unwrap_or_else(|e| e.into_inner()).send(l); } }
    /// `who`: a plugin, or "" for the program.
    pub fn note(&self, at: u64, who: &str, text: impl FnOnce() -> String) { if self.on() { self.send(Line::Note { at, who: who.into(), text: text() }); } }
    /// The same now.
    pub fn say(&self, text: impl FnOnce() -> String) { self.note(now_ms(), "", text); }
    pub fn say_if(&self, text: impl FnOnce() -> Option<String>) { if self.on() && let Some(t) = text() { self.say(|| t); } }
    /// What a plugin has read just now. It goes to the disk only with a moment.
    pub fn piece(&self, at: u64, size: (u32, u32), shot: Shot) { self.send(Line::Piece { at, size, shot }); }
    pub fn moment(&self, at: u64, m: Moment) { self.send(Line::Moment(at, m)); }
    /// A line of the player's way, see route.rs; the minimap while he is not found; what he sees near a place, and which place that is.
    pub fn way(&self, at: u64, text: String) { self.send(Line::Way { at, text }); }
    pub fn stray(&self, at: u64, shot: Shot) { self.send(Line::Stray { at, shot }); }
    pub fn scene(&self, at: u64, shot: Shot) { self.send(Line::Scene { at, shot }); }
    pub fn visit(&self, at: u64, place: &str, how: &'static str) { self.send(Line::Visit { at, place: id(place), how }); }
    fn wait(&self, l: impl FnOnce(Sender<()>) -> Line) { if self.on() { let (done, heard) = channel(); self.send(l(done)); let _ = heard.recv_timeout(Duration::from_secs(2)); } }
    /// All that was said until now is on the disk when this returns.
    pub fn flush(&self) { self.wait(Line::Flush); }
    /// The run ends as it should. Nothing after this is written.
    pub fn end(&self) { self.wait(Line::End); }

    /// The runs of which there is a log, this one first, as many as are not larger than this in all; this one in any case. Of the pictures
    /// from their ways the newest, as many as are not larger than that together.
    pub fn runs(&self, most: u64) -> Vec<Run> {
        let Some(d) = &self.0 else { return vec![] };
        self.flush();
        let (mut sum, mut seen) = (0, 0);
        runs(&d.all).into_iter().rev().map(|r| {
            let mut files: Vec<(String, PathBuf)> = vec![];
            for f in std::fs::read_dir(&r).into_iter().flatten().flatten().map(|f| f.path()) {
                if f.is_dir() { files.extend(std::fs::read_dir(&f).into_iter().flatten().flatten().map(|g| (format!("{}/{}", name(&f), g.file_name().to_string_lossy()), g.path()))); } else { files.push((name(&f), f)); }
            }
            let way = d.routes.join(name(&r));
            files.extend(Some(way.join(route::FILE)).filter(|f| f.is_file()).map(|f| (name(&f), f)));
            files.extend(tracks(&r).into_iter().enumerate().map(|(i, f)| (if i == 0 { "track.jsonl".into() } else { format!("track-{i}.jsonl") }, f)));
            // What he was told and has collected is for whoever looks here, and goes nowhere.
            files.retain(|f| f.0 != TRACKS && f.0 != GOES && !f.0.starts_with(TOLD_FILE));
            for f in &mut files { if let Some(n) = f.0.strip_suffix(PACKED) { f.0 = n.into(); } }
            let mut scenes: Vec<_> = route::pictures(&way).into_iter().rev().take_while(|p| { seen += p.metadata().map_or(0, |m| m.len()); seen <= most }).map(|p| (name(&p), p)).collect();
            scenes.reverse();
            files.sort();
            Run { size: files.iter().map(|f| f.1.metadata().map_or(0, |m| m.len())).sum(), name: name(&r), files, scenes }
        }).enumerate().take_while(|(i, r)| { sum += r.size; *i == 0 || sum <= most }).map(|r| r.1).collect()
    }

    /// The text of this run goes to our service once it is over, under this number; or it does not.
    pub fn goes(&self, number: Option<&str>) {
        let Some(at) = self.folder().map(|f| f.join(GOES)) else { return };
        let _ = match number { Some(n) => std::fs::write(at, n), None => std::fs::remove_file(at) };
    }
    /// No run there is goes any more.
    pub fn none_goes(&self) { for r in self.0.iter().flat_map(|d| runs(&d.all)) { let _ = std::fs::remove_file(r.join(GOES)); } }
    /// The newest run that is over and has still to go, of this installation.
    pub fn past(&self, number: &str) -> Option<Past> {
        let d = self.0.as_ref()?;
        let run = runs(&d.all).into_iter().rev().find(|r| *r != d.own && std::fs::read_to_string(r.join(GOES)).is_ok_and(|n| n == number) && !(r.join(LOG).is_file() && machine::appended(&r.join(LOG))))?;
        Some(Past { name: name(&run), way: d.routes.join(name(&run)), run })
    }

    /// From now on what makes the program end by itself is written down too.
    pub fn guard(&self) {
        let (me, before) = (self.clone(), std::panic::take_hook());
        std::panic::set_hook(Box::new(move |i| {
            let what = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| i.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            me.say(|| format!("PANIC in {}: {what}, at {}", std::thread::current().name().unwrap_or("a thread"), i.location().map(|l| source(&l.to_string()).to_string()).unwrap_or_default()));
            // The thread that writes cannot wait for itself.
            if std::thread::current().name() != Some(WRITER) { me.flush(); }
            before(i);
        }));
        machine::on_crash(&CRASH);
    }
    /// For a line that comes from the player's PC: without his name and folders.
    pub fn clean(&self, text: &str) -> String { self.0.as_ref().map_or_else(|| text.into(), |d| d.clean.of(text)) }
}

/// Its name is its beginning; each log file, and the route pictures apart, the oldest first.
pub struct Run { pub name: String, pub files: Vec<(String, PathBuf)>, pub size: u64, pub scenes: Vec<(String, PathBuf)> }
/// A run that is over, and the folder with the player's way in it.
pub struct Past { pub name: String, run: PathBuf, way: PathBuf }
impl Past {
    /// What goes: its text. What he shares stands on the lists under the id that it has in the log, so here each such id is another
    /// word, the same in the whole run, made with a number that nobody keeps.
    pub fn text(&self) -> Result<BTreeMap<&'static str, String>, String> {
        let salt = crate::seal::random()?;
        let mut all = BTreeMap::new();
        for (n, at) in [(LOG, &self.run), (BEFORE_IT, &self.run), (KEPT_FILE, &self.run), (route::FILE, &self.way)] {
            let Some(b) = [at.join(n), at.join(format!("{n}{PACKED}"))].iter().find_map(|f| read(f).ok()) else { continue };
            // Which places the map had is no id of his.
            all.insert(n, String::from_utf8_lossy(&b).split_inclusive('\n').map(|l| if n == route::FILE && l.split(' ').nth(1) == Some("places") { l.into() } else { nameless(l, &salt) }).collect());
        }
        Ok(all)
    }
    /// It has gone, or never will.
    pub fn done(&self) { let _ = std::fs::remove_file(self.run.join(GOES)); }
}
/// This moment as it stands before a line of a log, by a clock so many milliseconds ahead of Greenwich.
pub fn stamp(ahead: i64, at: u64) -> String { Clock(ahead).line(at) }
/// This moment, as folders and files are named.
pub fn name_now() -> String { Clock::new().name(now_ms()) }

/// The open file of the log, for the one line that is written while the program falls.
static CRASH: AtomicIsize = AtomicIsize::new(0);
const WRITER: &str = "the log";

fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }
/// The folders of all runs, the oldest first. No other folder is touched.
fn runs(all: &Path) -> Vec<PathBuf> {
    let is_run = |n: &str| { let b = n.as_bytes(); b.len() >= 15 && b[8] == b'-' && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit) };
    let mut runs: Vec<PathBuf> = std::fs::read_dir(all).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir() && is_run(&name(p))).collect();
    runs.sort();
    runs
}
/// Whether a program is still at work on this `data`: the log is the last thing that it lets go of.
pub fn busy(data: &Path) -> bool { runs(&data.join("logs")).last().map(|r| r.join(LOG)).is_some_and(|l| l.is_file() && machine::appended(&l)) }
/// Whether that run is over and never said so. While it lasts nobody else can write to its log: after an update the old program may
/// still be on its way out when the new one looks.
fn broke_off(run: &Path) -> bool {
    let log = run.join(LOG);
    !machine::appended(&log) && std::fs::read_to_string(log).is_ok_and(|t| t.lines().last().is_some_and(|l| l.get(19..) != Some(&format!("{ME:<8} {END}"))))
}
/// Where the player's way in this run was written down, as far as it is still there. In a run's folder a path begins where `data` lies.
pub fn tracks(run: &Path) -> Vec<PathBuf> {
    let (mut all, data): (Vec<PathBuf>, _) = (vec![], run.parent().and_then(Path::parent).unwrap_or(run));
    for l in std::fs::read_to_string(run.join(TRACKS)).unwrap_or_default().lines() { let p = data.join(l); if p.is_file() && !all.contains(&p) { all.push(p); } }
    all
}
/// A file of a run, unpacked.
pub fn read(file: &Path) -> std::io::Result<Vec<u8>> {
    let b = std::fs::read(file)?;
    if !name(file).ends_with(PACKED) { return Ok(b) }
    let mut all = vec![];
    flate2::read::GzDecoder::new(&b[..]).take(8 * (TEXT + TOLD)).read_to_end(&mut all)?;
    Ok(all)
}
/// The text of a run that is over; one that is still on its way out is packed by the next start.
fn pack(run: &Path) {
    if machine::appended(&run.join(LOG)) { return }
    for n in [LOG, BEFORE_IT, KEPT_FILE, TOLD_FILE] {
        let from = run.join(n);
        let Ok(b) = std::fs::read(&from) else { continue };
        let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        let done = e.write_all(&b).and_then(|()| e.finish()).map_err(|e| e.to_string()).and_then(|b| crate::files::put(&run.join(format!("{n}{PACKED}")), &b));
        if done.is_ok() { let _ = std::fs::remove_file(from); }
    }
}
fn size(p: &Path) -> u64 { std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| if f.path().is_dir() { size(&f.path()) } else { f.metadata().map_or(0, |m| m.len()) }).sum() }
fn sweep(all: &Path) {
    let mut sum = 0;
    for (i, r) in runs(all).iter().rev().enumerate() { sum += size(r); if i + 1 >= RUNS || sum > BEFORE { let _ = std::fs::remove_dir_all(r); } }
}

fn first(plugins: &str) -> String { format!("buoy {} interface {} me accounts@1 maps@1 routes@1 ways@1 record@1 tracks@1 plugins {}", env!("CARGO_PKG_VERSION"), crate::contract::version_text(), plugins) }
fn head(plugins: &str) -> String { format!("{}\n{}", first(plugins), machine::about()) }

// ------------------------------------------------------------------------------------------------ what must not be in it

/// Whether this is a word, an id or a number of the program's or a plugin's.
pub fn plain(t: &str) -> bool { t.len() <= 60 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./:@+*~".contains(&b)) }
/// The text of a mistake: what a reader of files puts there in quotation marks stood in the file, and the file may be the player's.
pub fn unquoted(t: &str) -> String {
    let (mut out, mut rest) = (String::new(), t);
    while let Some((at, open)) = rest.char_indices().find(|c| "\"`「“".contains(c.1)) {
        let (from, shut) = (at + open.len_utf8(), match open { '「' => '」', '“' => '”', o => o });
        let Some(long) = rest[from..].find(shut) else { break };
        out.push_str(&rest[..from]);
        out.push_str(HIDDEN);
        out.push(shut);
        rest = &rest[from + long + shut.len_utf8()..];
    }
    out + rest
}
/// The id of something on a map that the player has brought: behind its source stands what the list calls it, which may be a name. The
/// same one looks the same everywhere.
pub fn own(id: &str) -> String {
    match id.split_once('/') {
        Some((of, name)) if of.len() >= 8 && of.bytes().all(|b| b.is_ascii_alphanumeric()) && !name.bytes().all(|b| b.is_ascii_digit()) => format!("{of}/~{}", crate::seal::hex(&Sha256::digest(name)[..4])),
        _ => id.into(),
    }
}
/// An id that may be a word out of a file of his.
pub fn id(id: &str) -> String { let id = own(id); if plain(&id) { id } else { HIDDEN.into() } }
/// `own` for all ids in it.
pub fn owned(v: Value) -> Value {
    match v {
        Value::String(s) => own(&s).into(),
        Value::Array(l) => l.into_iter().map(owned).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (own(&k), owned(v))).collect(),
        v => v,
    }
}

/// The same for a page's or a plugin's JSON: what is no id or number stands there as `HIDDEN`.
pub fn ids(v: Value) -> Value {
    match v {
        Value::String(s) => id(&s).into(),
        Value::Array(l) => l.into_iter().map(ids).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (id(&k), ids(v))).collect(),
        v => v,
    }
}
/// Its beginning; half an id at the end would no longer be known as one.
pub fn cut(t: &str, letters: usize) -> &str {
    let Some((at, next)) = t.char_indices().nth(letters) else { return t };
    if next.is_ascii_hexdigit() { t[..at].trim_end_matches(|c: char| c.is_ascii_hexdigit()) } else { &t[..at] }
}
/// Each id by which something of his is known, as another word.
fn nameless(t: &str, salt: &[u8]) -> String {
    let b = t.as_bytes();
    let (mut out, mut from, mut i) = (String::new(), 0, 0);
    while i < b.len() {
        let long = b[i..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        // Behind a point it is the rest of a number.
        if (16..=32).contains(&long) && b[i..i + long].iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) && (i == 0 || b[i - 1] != b'.') {
            out.push_str(&t[from..i]);
            out.push('~');
            out.push_str(&crate::seal::hex(&Sha256::new().chain_update(salt).chain_update(&b[i..i + long]).finalize()[..4]));
            from = i + long;
        }
        i += long.max(1);
    }
    out + &t[from..]
}
/// Without addresses in a network: the system's words for what went wrong may tell his own.
pub fn unaddressed(t: &str) -> String {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    let of = |c: char| c.is_ascii_hexdigit() || c == ':' || c == '.';
    // `126.0.0.0` is how a browser writes its version.
    let v4 = |a: Ipv4Addr| a.octets()[1..] != [0; 3];
    let is = |w: &str| w.parse::<Ipv4Addr>().is_ok_and(v4) || w.parse::<SocketAddr>().is_ok_and(|a| match a.ip() { IpAddr::V4(a) => v4(a), _ => true }) || w.bytes().any(|b| b.is_ascii_hexdigit()) && w.parse::<Ipv6Addr>().is_ok()
        || w.len() == 17 && w.split(':').count() == 6 && w.split(':').all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()));
    let (mut out, mut rest) = (String::new(), t);
    while let Some(at) = rest.find(of) {
        let long = rest[at..].find(|c: char| !of(c)).unwrap_or(rest.len() - at);
        let (word, after) = (&rest[at..at + long], &rest[at + long..]);
        out.push_str(&rest[..at]);
        // What belongs to the sentence around it stays.
        let short = word.trim_end_matches('.');
        let found = [short, short.trim_end_matches(':'), short.trim_start_matches(':')].into_iter().find(|w| is(w));
        let alone = !out.ends_with(|c: char| c.is_ascii_alphanumeric()) && !after.starts_with(|c: char| c.is_ascii_alphanumeric());
        rest = after;
        match found.filter(|_| alone) {
            Some(w) => {
                out.push_str(&word.replacen(w, "<address>", 1));
                // By which of his cards.
                if let Some(r) = after.strip_prefix('%') { rest = r.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-'); }
            }
            None => out.push_str(word),
        }
    }
    out + rest
}
/// Without places on his disk or on another PC: each folder there may be a name. A path ends where none can go on, so more may go with it.
/// What lies with the program stands behind `<buoy>` or `<program>` by now, and stays.
fn unplaced(t: &str) -> String {
    const ROOTS: [&str; 9] = ["/storage/", "/sdcard", "/data/", "/mnt/", "/home/", "/Users/", "/media/", "content://", "file://"];
    const USER: &str = "<user>";
    let t = t.replace(r"\\?\UNC\", r"\\").replace(r"\\?\", "");
    let (b, mut out, mut at) = (t.as_bytes(), String::new(), 0);
    while let Some(c) = t[at..].chars().next() {
        let rest = &t[at..];
        let before = out.chars().next_back();
        let behind = |more: &str| before.is_some_and(|c| c.is_ascii_alphanumeric() || more.contains(c));
        let slash = |i: usize| b.get(at + i).is_some_and(|c| b"\\/".contains(c));
        let drive = c.is_ascii_alphabetic() && b.get(at + 1) == Some(&b':') && slash(2) && !behind("");
        let other = rest.starts_with(r"\\") && rest.trim_start_matches('\\').starts_with(|c: char| c.is_alphanumeric()) && !behind(">:\\/");
        let root = ROOTS.iter().any(|r| rest.starts_with(r)) && !behind(">._-~/");
        let user = rest.starts_with(USER) && slash(USER.len());
        if !(drive || other || root || user) { out.push(c); at += c.len_utf8(); continue; }
        out.push_str(if user { USER } else { "<path>" });
        at += if user { USER.len() } else { 2 };
        // A colon is the end of it, unless another path begins there.
        while let Some(c) = t[at..].chars().next().filter(|c| !"*?\"<>|\r\n".contains(*c) && (*c != ':' || b.get(at + 1).is_some_and(|c| b"\\/".contains(c)))) { at += c.len_utf8(); }
    }
    out
}
/// Where in a source a mistake was: of a library only its own folder, not where it lay on the PC that built this.
fn source(at: &str) -> &str { at.split_once("index.crates.io-").and_then(|r| r.1.split_once(['/', '\\'])).map_or(at, |r| r.1) }

/// Each with what stands for it, the longest first.
#[derive(Clone)]
struct Clean(Vec<(String, &'static str)>);
impl Clean {
    fn new(home: &Path, program: Option<&Path>) -> Clean {
        let env = |n: &str| std::env::var(n).unwrap_or_default();
        let folder = |p: String, is: &'static str| { let p = p.trim_end_matches(['\\', '/']).to_string(); [p.replace('\\', "/"), p.replace('/', "\\"), p.replace('/', "\\").replace('\\', "\\\\")].map(|p| (p, is)) };
        let mut all: Vec<(String, &str)> = folder(home.display().to_string(), "<buoy>").into_iter().chain(program.into_iter().flat_map(|p| folder(p.display().to_string(), "<program>"))).chain(folder(env("USERPROFILE"), "<user>")).collect();
        all.extend([(env("USERNAME"), "<name>"), (env("COMPUTERNAME"), "<pc>")]);
        let mut c = Clean(vec![]);
        for (what, is) in all { c.add(what, is); }
        c
    }
    fn add(&mut self, what: String, is: &'static str) {
        if what.chars().count() < 3 || self.0.iter().any(|a| a.0 == what) { return; }
        self.0.push((what, is));
        self.0.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    }
    /// Folders first: what lies in another one goes as a whole, and a name in it with it.
    fn of(&self, text: &str) -> String {
        let folder = |is: &str| ["<buoy>", "<program>", "<user>"].contains(&is);
        self.put(unaddressed(&unplaced(&self.put(text.into(), folder))), |is| !folder(is))
    }
    fn put(&self, mut t: String, which: impl Fn(&str) -> bool) -> String {
        for (what, is) in self.0.iter().filter(|a| which(a.1)) {
            // As long as before, so that places in it stay the same.
            let (small, what) = (t.to_ascii_lowercase(), what.to_ascii_lowercase());
            if !small.contains(&what) { continue; }
            let mut out = String::new();
            let mut from = 0;
            for (at, w) in small.match_indices(&what) { out.push_str(&t[from..at]); out.push_str(is); from = at + w.len(); }
            out.push_str(&t[from..]);
            t = out;
        }
        t
    }
}

// ---------------------------------------------------------------------------------------------------------- the clock

/// The time on the player's clock, as it was set when this was made.
#[derive(Clone, Copy)]
struct Clock(i64);
impl Clock {
    fn new() -> Clock { Clock(machine::ahead_of_utc_ms()) }
    /// Year, month, day, and the milliseconds of that day.
    fn parts(self, at: u64) -> (i64, u32, u32, u64) {
        let ms = at as i64 + self.0;
        let (day, ms) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000) as u64);
        // Years that begin in March, in eras of 400: the usual way to count days.
        let z = day + 719_468;
        let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, (if mp < 10 { mp + 3 } else { mp - 9 }) as u32);
        (yoe + era * 400 + (m <= 2) as i64, m, d, ms)
    }
    /// For folders and files.
    fn name(self, at: u64) -> String { let (y, m, d, ms) = self.parts(at); let s = ms / 1000; format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60) }
    fn line(self, at: u64) -> String { let (_, m, d, ms) = self.parts(at); let s = ms / 1000; format!("{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, ms % 1000) }
}

// --------------------------------------------------------------------------------------------------- the thread that writes

struct Same { who: String, text: String, from: u64, to: u64, times: u32 }
struct Held { at: u64, on: Rect, size: (u32, u32), png: Arc<[u8]> }
struct Writer {
    route: Route,
    own: PathBuf, clean: Clean, clock: Clock,
    /// The first lines of every file of the log.
    head: String,
    /// How the run before this one ended, until that is written.
    before: Option<&'static str>,
    file: Option<File>, written: u64, last: String,
    /// How many lines each has written in this minute.
    lines: BTreeMap<String, u32>, minute: u64,
    /// The last lines, and how often each came again since it was written; and how large the file is with what the leading plugin was told.
    same: VecDeque<Same>, told: u64,
    /// Small pictures of the last minute.
    recent: VecDeque<Held>,
    /// The folders of the moments that were kept, and how large they are.
    kept: Vec<(PathBuf, Why, u64)>,
}

impl Writer {
    fn run(mut self, inbox: Receiver<Line>) {
        loop {
            // What waits to be written of the way goes to the disk also when nothing more is said.
            let l = match self.route.rests() { Some(t) => inbox.recv_timeout(t), None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let l = match l { Ok(l) => l, Err(RecvTimeoutError::Timeout) => { self.route.write(); continue; } Err(RecvTimeoutError::Disconnected) => return };
            match l {
                Line::Head(plugins) => self.head = format!("{}{}", first(&plugins), self.head.find('\n').map_or("", |i| &self.head[i..])),
                Line::Hide(what, is) => self.clean.add(what, is),
                Line::Note { at, who, text } => { let _ = self.open(); self.note(at, &who, &text) },
                Line::Piece { at, size, shot } => { let _ = self.open(); self.piece(at, size, &shot) },
                Line::Moment(at, m) => { let _ = self.open(); let word = m.why.word(); if let Err(e) = self.moment(at, m) { self.line(at, "", &format!("{word}: the pictures could not be kept: {e}")); } }
                Line::Way { at, text } => { let _ = self.open(); self.route.line(at, &text) },
                Line::Stray { at, shot } => { let _ = self.open(); self.route.stray(at, &shot) },
                Line::Scene { at, shot } => { let _ = self.open(); self.route.scene(at, &shot) },
                Line::Visit { at, place, how } => { let _ = self.open(); self.route.visit(at, &place, how) },
                Line::Told(line) => self.told(&line),
                Line::Track(path) => { let _ = self.add(TRACKS, &format!("{}\n", self.data().and_then(|d| path.strip_prefix(d).ok()).unwrap_or(&path).display())); }
                Line::Flush(done) => { let _ = self.open(); self.again(u64::MAX); self.route.write(); let _ = done.send(()); }
                Line::End(done) => { let _ = self.open(); self.again(u64::MAX); self.line(now_ms(), "", END); CRASH.store(0, SeqCst); drop(self); let _ = done.send(()); return; }
            }
        }
    }
    fn open(&mut self) -> Result<(), String> {
        if self.file.is_some() { return Ok(()) }
        let path = self.own.join(LOG);
        let f = machine::append(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        CRASH.store(machine::number_of(&f), SeqCst);
        self.file = Some(f);
        self.written = 0;
        let head = self.clean.of(&self.head);
        self.write(&format!("{head}\n"));
        if let Some(b) = self.before.take() { self.line(now_ms(), "", b); }
        Ok(())
    }
    fn write(&mut self, t: &str) { if let Some(f) = &mut self.file { let _ = f.write_all(t.as_bytes()); self.written += t.len() as u64; } }
    fn note(&mut self, at: u64, who: &str, text: &str) {
        if at / MINUTE != self.minute { self.minute = at / MINUTE; let over: Vec<(String, u32)> = std::mem::take(&mut self.lines).into_iter().filter(|l| l.1 > LINES).collect(); for (w, n) in over { self.line(at, w.trim_end_matches('!'), &format!("{} more lines left out", n - LINES)); } }
        self.again(at);
        if let Some(s) = self.same.iter_mut().find(|s| s.who == who && s.text == text) { (s.to, s.times) = (at, s.times + 1); return; }
        if self.same.len() == SAME && let Some(s) = self.same.pop_front() { self.more(s); }
        self.same.push_back(Same { who: who.into(), text: text.into(), from: at, to: at, times: 0 });
        let n = self.lines.entry(format!("{who}{}", if text.starts_with('!') { "!" } else { "" })).or_default();
        *n += 1;
        if *n > LINES { return; }
        self.line(at, who, text);
    }
    /// Says of the lines that stand there for a minute how often they came again, and forgets them.
    fn again(&mut self, now: u64) {
        for s in std::mem::take(&mut self.same) {
            if now < s.from + MINUTE { self.same.push_back(s); continue; }
            self.more(s);
        }
    }
    fn more(&mut self, s: Same) {
        if s.times == 0 { return; }
        let text = self.clean.of(s.text.lines().next().unwrap_or_default());
        self.line(s.to, &s.who, &format!("{} times more in {:.0} s: {}", s.times, s.to.saturating_sub(s.from) as f64 / 1000.0, cut(&text, 60)));
    }
    fn data(&self) -> Option<&Path> { self.own.parent()?.parent() }
    fn add(&self, file: &str, text: &str) -> std::io::Result<()> { File::options().create(true).append(true).open(self.own.join(file))?.write_all(text.as_bytes()) }
    /// It is whole up to somewhere: what comes later is of no use without what came before.
    fn told(&mut self, line: &str) {
        if self.told > TOLD { return; }
        self.told += line.len() as u64 + 1;
        let _ = self.add(TOLD_FILE, &if self.told > TOLD { "[\"full\"]\n".into() } else { self.clean.of(line) + "\n" });
    }
    fn line(&mut self, at: u64, who: &str, text: &str) {
        let text = self.clean.of(text);
        let short = cut(&text, LONG);
        let more = if short.len() < text.len() { format!(" … ({} letters)", text.chars().count()) } else { String::new() };
        // A second line is part of the first.
        let short = short.trim_end().replace('\r', "").replace('\n', "\n    ");
        let who = if who.is_empty() { ME } else { who };
        if self.written > TEXT { self.turn(); }
        let l = format!("{} {who:<8} {short}{more}\n", self.clock.line(at));
        self.last.clone_from(&l);
        self.write(&l);
    }
    /// The file is full: it stays beside a new one, and the one before it goes, but for its beginning and its mistakes.
    fn turn(&mut self) {
        self.file = None;
        self.keep();
        let _ = std::fs::rename(self.own.join(LOG), self.own.join(BEFORE_IT));
        let _ = self.open();
    }
    fn keep(&self) {
        let Ok(old) = std::fs::read_to_string(self.own.join(BEFORE_IT)) else { return };
        let held = self.own.join(KEPT_FILE).metadata().map_or(0, |m| m.len() as usize);
        let (mut out, mut wanted) = (String::new(), false);
        for l in old.split_inclusive('\n') {
            // A line that is moved in belongs to the one above it.
            if !l.starts_with("    ") { wanted = l.get(19..).and_then(|l| l.split_once(' ')).is_some_and(|l| l.1.trim_start().starts_with('!')) || l.contains(" PANIC in "); }
            if (wanted || held == 0 && out.len() + l.len() <= BEGINNING) && held + out.len() + l.len() <= KEPT { out.push_str(l); }
        }
        let _ = self.add(KEPT_FILE, &out);
    }

    fn piece(&mut self, at: u64, size: (u32, u32), shot: &Shot) {
        while self.recent.front().is_some_and(|h| h.at + MINUTE < at) || self.recent.len() >= 40 { self.recent.pop_front(); }
        if let Ok(png) = png(shot) { self.recent.push_back(Held { at, on: shot.at, size, png: png.into() }); }
    }
    fn moment(&mut self, at: u64, m: Moment) -> Result<(), String> {
        let word = m.why.word();
        let name = format!("{}-{word}", &self.clock.name(at)[9..]);
        self.line(at, "", &format!("{}: {name}\n{}", word.to_uppercase(), m.text));
        let folder = self.own.join(&name);
        if self.kept.iter().any(|k| k.0 == folder) { return Ok(()); }
        for s in &m.now { self.piece(at, m.size, s); }
        let all: Vec<&Held> = self.recent.iter().filter(|h| h.at + m.why.back() >= at && h.size == m.size).collect();
        // Of what was taken the last one is enough.
        let all = if m.why == Why::Taken { &all[all.len().saturating_sub(1)..] } else { &all[..] };
        let Some(first) = all.first().map(|h| h.at) else { return Ok(()) };
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut index = String::from("ms,file,x,y,w,h,width,height\n");
        let mut sum = 0;
        for (i, h) in all.iter().enumerate() {
            let file = format!("{i:02}.png");
            crate::files::put(&folder.join(&file), &h.png)?;
            sum += h.png.len() as u64;
            let _ = writeln!(index, "{},{file},{},{},{},{},{},{}", h.at - first, h.on.x, h.on.y, h.on.w, h.on.h, h.size.0, h.size.1);
        }
        crate::files::put(&folder.join(crate::recording::KEPT), index.as_bytes())?;
        crate::files::put(&folder.join("play.txt"), m.open.iter().map(|o| format!("0 screen {o} open\n")).collect::<String>().as_bytes())?;
        self.kept.push((folder, m.why, sum));
        self.spare();
        Ok(())
    }
    /// The oldest goes when there are too many; of those that were seen to be taken only the last ten stay, and what the player has
    /// noted goes last.
    fn spare(&mut self) {
        loop {
            let taken = self.kept.iter().filter(|k| k.1 == Why::Taken).count();
            let full = self.kept.iter().map(|k| k.2).sum::<u64>() > PICTURES;
            let old = if taken > 10 { self.kept.iter().position(|k| k.1 == Why::Taken) } else if full { self.kept.iter().position(|k| k.1 != Why::Noted).or(Some(0)) } else { None };
            let Some(i) = old.filter(|_| self.kept.len() > 1) else { return };
            let _ = std::fs::remove_dir_all(self.kept.remove(i).0);
        }
    }
}

fn png(s: &Shot) -> Result<Vec<u8>, String> {
    let p = s.of.cut(s.at);
    Image { w: p.at.w, h: p.at.h, rgba: p.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() }.png()
}

// ------------------------------------------------------------------------------------------------------ one file of many

/// The plainest kind of zip: names in UTF-8, each file packed by itself.
#[derive(Default)]
pub struct Zip { out: Vec<u8>, list: Vec<u8>, count: u16 }
impl Zip {
    pub fn size(&self) -> usize { self.out.len() + self.list.len() }
    pub fn add(&mut self, name: &str, b: &[u8]) -> Result<(), String> {
        let mut crc = flate2::Crc::new();
        crc.update(b);
        let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        let packed = e.write_all(b).and_then(|()| e.finish()).map_err(|e| e.to_string())?;
        let (how, body): (u16, &[u8]) = if packed.len() < b.len() { (8, &packed) } else { (0, b) };
        let at = self.out.len() as u32;
        // Version 2.0, names in UTF-8, how it is packed, no time (the first of January 1980).
        let mut head = vec![];
        for n in [20u16, 1 << 11, how, 0, 0x21] { head.extend(n.to_le_bytes()); }
        for n in [crc.sum(), body.len() as u32, b.len() as u32] { head.extend(n.to_le_bytes()); }
        for n in [name.len() as u16, 0] { head.extend(n.to_le_bytes()); }
        self.out.extend(b"PK\x03\x04");
        self.out.extend(&head);
        self.out.extend(name.as_bytes());
        self.out.extend(body);
        self.list.extend(b"PK\x01\x02\x14\x00");
        self.list.extend(&head);
        self.list.extend([0u8; 10]);
        self.list.extend(at.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;
        Ok(())
    }
    pub fn end(mut self) -> Vec<u8> {
        let (at, long) = (self.out.len() as u32, self.list.len() as u32);
        self.out.append(&mut self.list);
        self.out.extend(b"PK\x05\x06\0\0\0\0");
        for n in [self.count, self.count] { self.out.extend(n.to_le_bytes()); }
        for n in [long, at] { self.out.extend(n.to_le_bytes()); }
        self.out.extend([0, 0]);
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Game;
    use crate::picture::Picture;

    fn folder(name: &str) -> PathBuf { let f = std::env::temp_dir().join(format!("buoy-journal-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&f); f }
    fn shot(red: u8) -> Shot { let at = Rect { x: 10, y: 20, w: 8, h: 6 }; Shot { of: Arc::new(Picture { at, px: [0, 0, red, 0].repeat(48) }), at } }
    fn text(j: &Journal) -> String { j.flush(); std::fs::read_to_string(j.folder().unwrap().join(LOG)).unwrap() }

    #[test]
    fn a_run_that_broke_off_is_noticed_once() {
        let f = folder("runs");
        let a = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(!a.crashed(), "the first of all");
        a.end();
        let b = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(!b.crashed(), "the one before ended as it should");
        b.say(|| "the end".into());
        b.flush();
        let c = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(!c.crashed(), "the one before is still there");
        c.say(|| "the end".into());
        // It packs the logs of those before it at first, and would take that of `b` away as soon as it is let go of.
        c.flush();
        let gone = |j: Journal| { let log = j.folder().unwrap().join(LOG); drop(j); while File::options().append(true).open(&log).is_err() { std::thread::sleep(Duration::from_millis(5)); } };
        gone(b);
        gone(c);
        let c = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(c.crashed(), "the one before is gone and did not end");
        c.end();
        c.say(|| "after the end".into());
        let d = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(!d.crashed());
        d.flush();
        gone(d);
        std::fs::remove_dir_all(f).unwrap();
    }

    /// Falls for real, in a process of its own that is this same program.
    #[test]
    fn what_made_it_fall_is_the_last_line() {
        const HOW: &str = "BUOY_TEST_FALLS";
        if let Some((how, f)) = std::env::var(HOW).ok().as_deref().and_then(|v| v.split_once(' ')) {
            let j = Journal::begin(Path::new(f), Path::new("D:\\Buoy")).unwrap();
            j.guard();
            j.say(|| "still well".into());
            j.flush();
            // SAFETY: none, that is the point.
            if how == "fault" { unsafe { std::ptr::null_mut::<u32>().write_volatile(1); } }
            panic!("on purpose");
        }
        for (how, last) in [("fault", "CRASH 0xc0000005 in buoy-"), ("panic", "PANIC in ")] {
            let f = folder(how);
            let me = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "journal::tests::what_made_it_fall_is_the_last_line"]).env(HOW, format!("{how} {}", f.display())).output().unwrap();
            assert!(!me.status.success());
            let t = std::fs::read_to_string(runs(&f.join("logs"))[0].join("log.txt")).unwrap();
            let end = t.lines().last().unwrap();
            println!("{end}");
            assert!(t.contains("still well") && end.contains(last), "{t}");
            let next = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
            assert!(next.crashed());
            next.end();
            std::fs::remove_dir_all(f).unwrap();
        }
    }

    #[test]
    fn nothing_says_whose_pc_it_is() {
        let f = folder("clean");
        let j = Journal::begin(&f, Path::new("D:\\Games\\Buoy")).unwrap();
        let (user, name) = (std::env::var("USERPROFILE").unwrap(), std::env::var("USERNAME").unwrap());
        j.say(|| format!("d:/games/buoy/data/x, D:\\\\Games\\\\Buoy\\\\y, {user}\\Desktop\\图.png, {}/z", user.to_uppercase().replace('\\', "/")));
        j.say(|| format!("by {}", name.to_uppercase()));
        let t = text(&j);
        assert!(t.contains("<buoy>/data/x, <buoy>\\\\y, <user><user>\n"), "{t}");
        assert!(t.contains("by <name>\n") && !t.to_lowercase().contains(&name.to_lowercase()) && t.starts_with(&format!("buoy {} interface ", env!("CARGO_PKG_VERSION"))), "{t}");
        j.end();
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn no_address_and_no_place_of_his_stands_in_a_line() {
        let c = Clean::new(Path::new("D:\\Games\\Buoy"), None);
        for (said, is) in [
            ("failed to connect to shop.test/203.0.113.7 (port 443) from /192.168.31.20 (port 40112) after 8000ms", "failed to connect to shop.test/<address> (port 443) from /<address> (port 40112) after 8000ms"),
            ("from /fe80:0:0:0:1a2b:3cff:fe4d:5e6f%wlan0 (port 1), [2001:db8::1]:443, 10.0.0.5:8080.", "from /<address> (port 1), [<address>]:443, <address>."),
            ("card aa:bb:cc:dd:ee:0f", "card <address>"),
            ("open D:\\照片\\老王 家\\a.png: not found", "open <path>: not found"), ("到 \\\\?\\C:\\x y, E:/z", "到 <path>"), (r"\\LAOWANG-PC\share\a", "<path>"),
            ("\"content://media/external/images/12\" and /storage/emulated/0/Pictures/a.jpg: EACCES", "\"<path>\" and <path>: EACCES"),
        ] { assert_eq!(c.of(said), is); }
        // And what only looks like one stays.
        for t in ["windows 10.0.26300, driver 32.0.15.7283, browser 126.0.0.0", "at src\\hub.rs:12:5, std::fs::read, 12:00:01.250", "<buoy>/data/me.json, games/data/x", "net https://a.test/data/b", "a: /b, 1.5: 2"] { assert_eq!(c.of(t), t); }
        assert_eq!(source(r"D:\x\registry\src\index.crates.io-1949cf8c6b5b557f\wry-0.1.0\src\a.rs:3:4"), r"wry-0.1.0\src\a.rs:3:4");
    }

    /// Whatever a player is known by, said in a run, is not in what goes to the service.
    #[test]
    fn what_goes_tells_nobody_who_he_is() {
        let f = folder("goes");
        let number = "5".repeat(32);
        let older = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        older.end();
        let j = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        assert!(j.past(&number).is_none(), "one that an older version has written");
        j.goes(Some(&number));
        let (mark, pc) = ("0123456789abcdef", std::env::var("COMPUTERNAME").unwrap());
        let long = format!("{}{mark}", "-".repeat(LONG - 9));
        j.say(|| format!("map set marks/{mark}, 0.9876543210987654, on {pc}, from /192.168.1.7, at C:\\老王\\x.png"));
        j.say(|| long.clone());
        j.say(|| long.clone());
        j.note(now_ms() + MINUTE, "p", || "later".into());
        j.say(|| ids(serde_json::json!({ "set": "老王家", "老王": [mark, 7, "S7"] })).to_string());
        j.visit(now_ms(), mark, "near");
        j.visit(now_ms(), "0123456789abcdef/老王家", "left");
        j.way(now_ms(), "places aaaaaaaaaaaaaaaa".into());
        assert!(j.past(&number).is_none(), "it still goes on");
        j.end();
        let next = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        next.flush();
        assert!(next.past(&"6".repeat(32)).is_none(), "the number is another by now");
        let run = next.past(&number).unwrap();
        let t = run.text().unwrap();
        assert_eq!(t.keys().copied().collect::<Vec<_>>(), [LOG, route::FILE]);
        let all = t.values().cloned().collect::<String>();
        for no in [mark, "0123456", "老王", "192.168", &pc] { assert!(!all.contains(no), "{no}: {all}"); }
        assert!(all.contains("marks/~") && all.contains("0.9876543210987654") && all.contains("places aaaaaaaaaaaaaaaa") && all.contains(",7,\"S7\"]") && all.contains("visit near - ~"), "{all}");
        assert!(!next.runs(1 << 20)[1].files.iter().any(|f| f.0 == GOES), "nor does a report say that number");
        run.done();
        assert!(next.past(&number).is_none());
        next.end();
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn a_mistake_does_not_say_what_stood_in_his_file() {
        assert_eq!(unquoted("invalid type: string \"老王家\", expected u64; 「甲」 and `b` and \"open"), "invalid type: string \"<hidden>\", expected u64; 「<hidden>」 and `<hidden>` and \"open");
        let (a, b) = (own("0123456789abcdef/老王家"), own("0123456789abcdef/别处"));
        assert!(a.starts_with("0123456789abcdef/~") && a != b && !a.contains('王'));
        assert_eq!((own("0123456789abcdef/12"), own("tower/S7")), ("0123456789abcdef/12".into(), "tower/S7".into()));
    }

    #[test]
    fn one_that_talks_too_much_is_cut_short() {
        let f = folder("much");
        let j = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        for i in 0..LINES + 50 { j.note(60_000, "p", || format!("line {i}")); }
        j.note(60_000, "q", || "x".repeat(LONG + 1));
        j.note(120_000, "p", || "later".into());
        let t = text(&j);
        assert!(t.contains(&format!("line {}\n", LINES - 1)) && !t.contains(&format!("line {LINES}\n")) && t.contains(" 50 more lines left out") && t.contains("later") && t.contains("x … (601 letters)"), "{t}");
        // The same line again is only counted, also between others.
        for i in 0..30u64 { j.note(180_000 + i * 1000, "r", || if i % 2 == 0 { "tick" } else { "tock" }.into()); }
        let t = text(&j);
        // And of one that has to make room for others, how long that was.
        for i in 0..2u64 { j.note(300_000 + i * 2000, "s", || "first".into()); }
        for i in 0..SAME { j.note(303_000, "s", || format!("other {i}")); }
        assert!(text(&j).contains("1 times more in 2 s: first"));
        assert!(t.matches("tick").count() == 2 && t.contains("14 times more in 28 s: tick") && t.contains("14 times more in 28 s: tock"), "{t}");
        // A full file goes on in a new one, with the same beginning. What happened before the oldest of them is gone, but not how the
        // run began and what went wrong, also when it is said in a minute in which the same one has talked too much.
        for m in 4..40 {
            for i in 0..LINES + 1 { j.note(m * 60_000, "p", || format!("{i} {}", "y".repeat(LONG))); }
            j.note(m * 60_000, "p", || format!("! mistake {m}\nand why"));
        }
        assert!(text(&j).starts_with("buoy ") && size(j.folder().unwrap()) < 2 * TEXT + KEPT as u64 + 10_000);
        let kept = std::fs::read_to_string(j.folder().unwrap().join(KEPT_FILE)).unwrap();
        assert!(kept.starts_with("buoy ") && kept.contains("p        line 0\n") && !kept.contains(" 150 yy"), "{kept}");
        let all = kept + &std::fs::read_to_string(j.folder().unwrap().join(BEFORE_IT)).unwrap() + &text(&j);
        for m in 4..40 { assert!(all.contains(&format!("! mistake {m}\n    and why\n")), "{m}"); }
        j.end();
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn a_moment_can_be_played_again() {
        use crate::host::Source;
        let f = folder("moment");
        let j = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        for i in 0..30u64 { j.piece(100_000 + i * 3000, (320, 180), shot(i as u8)); }
        j.moment(187_500, Moment { why: Why::Noted, text: "how it was".into(), open: vec!["city:walking".into()], size: (320, 180), now: vec![shot(200)] });
        for i in 0..14 { j.moment(190_000 + i * 1000, Moment { why: Why::Taken, text: String::new(), open: vec![], size: (320, 180), now: vec![shot(100)] }); }
        let t = text(&j);
        assert!(t.contains("-noted\n    how it was"), "{t}");
        let all: Vec<PathBuf> = std::fs::read_dir(j.folder().unwrap()).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect();
        let noted: Vec<&PathBuf> = all.iter().filter(|p| name(p).ends_with("-noted")).collect();
        assert_eq!((noted.len(), all.len()), (1, 11));
        assert_eq!(std::fs::read_to_string(noted[0].join("play.txt")).unwrap(), "0 screen city:walking open\n");
        let mut r = crate::recording::Recording::open(noted[0]).unwrap();
        // The minute before it, and the moment itself. In between the game was in front all the time.
        let red = |r: &mut crate::recording::Recording, ms| { assert_eq!(r.game(ms), (Game::Front, (320, 180))); r.take(ms, &[Rect { x: 10, y: 20, w: 1, h: 1 }, Rect { x: 0, y: 0, w: 1, h: 1 }]).unwrap().iter().map(|p| p.px[2]).collect::<Vec<_>>() };
        assert_eq!((red(&mut r, 0), red(&mut r, 5000), red(&mut r, 58_500), red(&mut r, 90_000)), (vec![10, 0], vec![11, 0], vec![200, 0], vec![200, 0]));

        let all = j.runs(0);
        let run = name(j.folder().unwrap());
        assert!(all.len() == 1 && all[0].name == run && all[0].size > 0, "this run in any case");
        let mut z = Zip::default();
        for (n, p) in &all[0].files { z.add(&format!("{run}/{n}"), &std::fs::read(p).unwrap()).unwrap(); }
        let b = z.end();
        let z = f.join("all.zip");
        std::fs::write(&z, &b).unwrap();
        let has = |w: &[u8]| b.windows(w.len()).filter(|x| *x == w).count();
        // Each file twice: where it is, and in the list at the end.
        assert_eq!((has(format!("{run}/log.txt").as_bytes()), has(b"-noted/kept.csv"), has(b"PK\x05\x06")), (2, 2, 1));
        // Tools that everybody has can open it.
        let out = std::process::Command::new("tar").arg("-tf").arg(&z).output().unwrap();
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.contains("-taken/")).count() == 30, "{out:?}");
        j.end();
        let next = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        let names = |most: u64| next.runs(most).into_iter().map(|r| r.name).collect::<Vec<_>>();
        assert!(names(100 << 20).len() == 2 && names(100 << 20)[1] == run && names(1).len() == 1, "the newest first, as many as fit");
        let way = f.join("routes").join(&run);
        std::fs::create_dir_all(&way).unwrap();
        for n in ["near-1.jpg", "lost-2.jpg", "near-10.jpg"] { File::create(way.join(n)).unwrap().set_len(40 << 20).unwrap(); }
        let scenes = next.runs(100 << 20).into_iter().flat_map(|r| r.scenes).map(|s| s.0).collect::<Vec<_>>();
        assert_eq!(scenes, ["lost-2.jpg", "near-10.jpg"], "of the pictures too the newest that fit, and no run is left out for them");
        next.end();
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn old_runs_go_away() {
        let f = folder("old");
        for i in 0..20 { std::fs::create_dir_all(f.join(format!("logs/202501{:02}-000000", i + 1))).unwrap(); }
        std::fs::create_dir_all(f.join("logs/mine")).unwrap();
        std::fs::write(f.join("logs/20250118-000000/log.txt"), vec![b'x'; BEFORE as usize]).unwrap();
        std::fs::write(f.join("logs/20250117-000000/log.txt"), b"x").unwrap();
        let j = Journal::begin(&f, Path::new("D:\\Buoy")).unwrap();
        let left: Vec<String> = std::fs::read_dir(f.join("logs")).unwrap().flatten().map(|f| name(&f.path())).collect();
        assert!(left.len() == 5 && left.contains(&"mine".into()) && left.contains(&"20250118-000000".into()) && !left.contains(&"20250117-000000".into()), "{left:?}");
        j.end();
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn the_time_on_the_clock() {
        let c = Clock(8 * 3_600_000);
        assert_eq!((c.name(1_766_500_000_000), c.line(1_766_500_000_123)), ("20251223-222640".into(), "12-23 22:26:40.123".into()));
        assert_eq!(Clock(0).name(951_782_400_000), "20000229-000000");
    }
}
