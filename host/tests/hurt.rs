//! What a careless or broken plugin, file or disk must not do to the host, the other plugins and the player's progress.
mod bench;
use bench::*;
use buoy::contract::{Cut, Format};
use buoy::files::Net;
use buoy::host::{Host, Source};
use buoy::hub::{Game, Options};
use buoy::picture::{Image, Picture, Rect, Shot};
use buoy::store::Store;
use buoy::words::For;
use std::collections::{BTreeMap, BTreeSet};
use std::os::windows::fs::OpenOptionsExt;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A copy of the misbehaving plugin under this name, with what it is to do.
fn kit(id: &str, act: &str, more: &str) -> Folder {
    static F: OnceLock<Folder> = OnceLock::new();
    let f = Folder::new(id);
    f.put("plugin.wasm", &std::fs::read(F.get_or_init(|| plugin("unruly")).0.join("plugin.wasm")).unwrap());
    f.put("plugin.toml", format!("id = \"{id}\"\nname = \"x\"\nversion = \"0\"\ninterface = \"0.3\"\n{}{more}\n[[key]]\nid = \"act\"\nname = \"act\"\ndefault = \"F9\"\n[[setting]]\nid = \"act\"\nname = \"act\"\ndefault = \"{act}\"\n", if more.contains("gives") { "" } else { "gives = [\"items@1\"]\n" }).as_bytes());
    f
}
const SOURCE: &str = "[[data]]\nid = \"d\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"\n";

fn options(state: &Folder) -> Options { Options { who: For::Player, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::from(["bad".to_string()]), ours: None, chosen: BTreeMap::new(), game: None, phone: false } }
fn grey() -> Screen { Screen::new((1920, 1080), Box::new(|_, _| [90; 3])) }

/// It does one thing in a replay: the bench, and why it was stopped.
fn once(act: &str, more: &str) -> (Bench, Option<String>, Folder) {
    let state = Folder::new("hurt");
    let mut b = Bench::new(&state, grey(), For::Player, Some(BEGIN));
    b.host.hub().options.agreed.insert("bad".into());
    b.host.add(&kit("bad", act, more).0).unwrap();
    b.host.step(10);
    b.key("bad", "act");
    b.host.step(1000);
    let s = b.stopped("bad");
    (b, s, state)
}
fn logged(b: &Bench, what: &str) -> bool { b.trace.lock().unwrap().iter().any(|l| l.contains(&format!("log {what}"))) }

// ------------------------------------------------------------------------------------------- the memory and time of the host

#[test]
fn everything_has_a_bound() {
    for (act, wants) in [
        ("text:1001", "1000 pieces"), ("long text:5000", "a text of more than 4 KB"), ("panels:65", "more than 64 panels"), ("timers many:257", "more than 256 timers"), ("watches many:65", "more than 64 watches"),
    ] {
        let (_b, s, _f) = once(act, "");
        assert!(s.as_ref().is_some_and(|s| s.contains(wants)), "{act}: {s:?}");
    }
    for act in ["text:1000", "long text:4000", "panels:64", "timers many:256", "watches many:64"] { assert_eq!(once(act, "").1, None, "{act}"); }
    let (b, s, _f) = once("fact:1100000", "");
    assert!(s.is_none() && logged(&b, "Err(") && b.read("items@1").is_none());
    let (b, s, _f) = once("looks:20", "");
    assert!(s.is_none() && logged(&b, "got 8"), "captures disturb the game");
}

/// The host's work is free for the plugin, but not without end; and the plugin is not charged for it.
#[test]
fn the_hosts_work() {
    let (b, s, _f) = once("read:20", "");
    assert!(s.is_none() && logged(&b, "done"), "{s:?}");
    let own = b.host.hub().slots["bad"].stats.all_ms;
    assert!(own < 100.0, "{own} ms of its own, for calls only");
    let (_b, s, _f) = once("read:100000", "");
    assert!(s.as_ref().is_some_and(|s| s.contains("kept the host busy")), "{s:?}");
}

/// Never too long at once, but all the time.
#[test]
fn a_core_of_its_own() {
    let state = Folder::new("core");
    let mut h = Host::new(options(&state), Box::new(grey()), Box::new(Web::default()), None).unwrap();
    h.add(&kit("bad", "work:30000", "").0).unwrap();
    let t = Instant::now();
    let mut pressed = false;
    h.run(|h| { if !pressed { let mut hub = h.hub(); pressed = hub.game == Game::Front && hub.key("bad", "act").is_ok(); } t.elapsed() > Duration::from_secs(25) || h.summary().contains("STOPPED") });
    assert!(h.summary().contains("used more than 25 % of a core"), "{}", h.summary());
}

/// Taken away while it loops in its start: it must not go on without anybody.
#[test]
fn removed_while_it_starts() {
    let state = Folder::new("removed");
    let mut h = Host::new(options(&state), Box::new(grey()), Box::new(Web::default()), None).unwrap();
    let f = kit("bad", "loop at start", "");
    for _ in 0..10 { h.add(&f.0).unwrap(); h.remove("bad"); }
    let t = Instant::now();
    h.run(|_| t.elapsed() > Duration::from_millis(1500));
    assert_eq!(h.alive(), 0, "threads of plugins that are gone");
}

// ------------------------------------------------------------------------------------------------------ mistakes of the host

/// A camera that fails once.
struct Broken(Arc<AtomicU32>);
impl Source for Broken {
    fn game(&mut self, _: u64) -> (Game, (u32, u32)) { (Game::Front, (1920, 1080)) }
    fn take(&mut self, _: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        if self.0.swap(0, Relaxed) == 1 { panic!("the camera broke (this is part of the test)"); }
        Some(parts.iter().map(|r| Picture { at: *r, px: vec![9; r.w as usize * r.h as usize * 4] }).collect())
    }
}

#[test]
fn a_mistake_in_the_host_stops_one_plugin() {
    let (state, broken) = (Folder::new("broken"), Arc::new(AtomicU32::new(0)));
    let mut h = Host::new(options(&state), Box::new(Broken(broken.clone())), Box::new(Web::default()), Some(BEGIN)).unwrap();
    h.add(&kit("bad", "looks:1", "").0).unwrap();
    let good = h.add(&kit("good", "looks:1", "gives = []\n").0).unwrap();
    h.step(500);
    broken.store(1, Relaxed);
    h.hub().key("bad", "act").unwrap();
    h.step(500);
    assert!(h.summary().contains("STOPPED: the host failed"), "{}", h.summary());
    h.hub().ask(&good, "x", "", true, Box::new(|| panic!("a search that fails (this is part of the test)")));
    h.hub().ask(&good, "y", "", true, Box::new(|| Ok(vec![])));
    h.step(500);
    assert!(h.hub().answer(&good, "x").is_err_and(|e| e.contains("mistake of the host")) && h.hub().answer(&good, "y").is_ok());
}

/// Any number of pixels under a cell: exactly their mean.
#[test]
fn shrinking_far() {
    for w in [1920u32, 2560, 3440, 3840, 7680, 10000] {
        let at = Rect { x: 0, y: 0, w, h: 1 };
        let s = Shot { of: Arc::new(Picture { at, px: vec![90; w as usize * 4] }), at };
        for to in 1..=64 { assert_eq!(s.read(Cut { x: 0, y: 0, w, h: 1 }, (to, 1), Format::Gray8), vec![90; to as usize], "{w} to {to}"); }
    }
    let at = Rect { x: 0, y: 0, w: 1920, h: 1 };
    let mut px = vec![0; 1920 * 4];
    px[159 * 4..159 * 4 + 3].fill(255); // the last of the first 160
    let s = Shot { of: Arc::new(Picture { at, px }), at };
    assert_eq!(s.read(s.whole(), (12, 1), Format::Gray8)[..2], [2, 0]);
}

// ------------------------------------------------------------------------------------------------------------------- files

/// 67 bytes that say they are a picture of 1 000 000 x 1 000 000.
#[test]
fn a_picture_that_lies_about_its_size() {
    let mut b = png(1, 1, &[9]);
    for at in [16, 20] { b[at..at + 4].copy_from_slice(&1_000_000u32.to_be_bytes()); }
    let crc = b[12..29].iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    b[29..33].copy_from_slice(&(!crc).to_be_bytes());
    assert!(Image::decode(&b).err().unwrap().contains("at most 64 million"));
}

/// Something else, a virus scanner for example, has the file open while the program starts.
#[test]
fn a_locked_store_is_not_an_empty_one() {
    let d = Folder::new("locked");
    let p = d.0.join("store.bin");
    let mut s = Store::open(p.clone()).unwrap().0;
    s.set("done", Some(b"1056 places")).unwrap();
    s.take().unwrap().write().unwrap();
    let hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
    assert!(Store::open(p.clone()).is_err());
    // A moment is waited for.
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); drop(hold); });
    let (s, told) = Store::open(p).unwrap();
    assert!(told.is_none() && s.get("done").is_some());
}

#[test]
fn two_programs_on_one_folder() {
    let state = Folder::new("two");
    let make = || Host::new(options(&state), Box::new(grey()), Box::new(Web::default()), Some(BEGIN));
    let a = make().unwrap();
    assert!(make().err().unwrap().contains("another program uses this folder"));
    drop(a);
    make().unwrap();
}

/// A server that sends the list in another encoding.
#[derive(Clone, Default)]
struct Gbk(Arc<Mutex<Vec<String>>>);
impl Net for Gbk { fn get(&self, u: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.0.lock().unwrap().push(u.into()); Ok(b"photos/001.jpg\tp/\xd5\xd5\xc6\xac.jpg\n".to_vec()) } }

#[test]
fn a_list_in_another_encoding_is_fetched_once() {
    let (state, net) = (Folder::new("gbk"), Gbk::default());
    let mut h = Host::new(options(&state), Box::new(grey()), Box::new(net.clone()), Some(BEGIN)).unwrap();
    h.puppet(&std::fs::read_to_string(kit("bad", "", SOURCE).0.join("plugin.toml")).unwrap(), &state.0).unwrap();
    assert!(h.hub().ask_file("bad", "photos/001.jpg").is_err());
    h.step(600_000);
    let all = net.0.lock().unwrap();
    assert_eq!(all.iter().filter(|u| u.ends_with("files.txt")).count(), 1, "{all:?}");
}

#[test]
fn downloads_end_with_their_plugin() {
    let state = Folder::new("gone");
    let mut b = Bench::new(&state, grey(), For::Player, Some(BEGIN));
    b.host.hub().options.agreed.insert("bad".into());
    let f = kit("bad", "", SOURCE);
    f.put("files.txt", (0..300).map(|i| format!("{i}.jpg\tp/{i}.jpg\n")).collect::<String>().as_bytes());
    let toml = std::fs::read_to_string(f.0.join("plugin.toml")).unwrap();
    b.host.puppet(&toml, &f.0).unwrap();
    for i in 0..300 { assert!(b.host.hub().ask_file("bad", &format!("{i}.jpg")).is_err()); }
    b.host.step(5000);
    b.host.remove("bad");
    b.host.step(600_000);
    let n = b.web.0.lock().unwrap().len();
    // Eight at a time.
    assert!((24..=40).contains(&n), "{n}");
    // Asked for again, they still come.
    b.host.puppet(&toml, &f.0).unwrap();
    assert!(b.host.hub().ask_file("bad", "299.jpg").is_err());
    b.host.step(5000);
    assert!(b.host.hub().ask_file("bad", "299.jpg").is_ok());
}

#[test]
fn a_store_has_a_bound() {
    let d = Folder::new("big");
    let mut s = Store::open(d.0.join("store.bin")).unwrap().0;
    assert!(s.set("n", Some(&vec![0; 20 << 20])).is_ok() && s.set("m", Some(&vec![0; 13 << 20])).is_err());
}

/// What was compiled is kept, and neither another plugin nor a damaged file is taken for it.
#[test]
fn compiled_once() {
    let engine = buoy::plugin::engine().unwrap();
    let f = kit("bad", "", "");
    let (wasm, kept) = (std::fs::read(f.0.join("plugin.wasm")).unwrap(), f.0.join("compiled.bin"));
    let time = |w: &[u8]| { let t = Instant::now(); let r = buoy::plugin::compiled(&engine, w, &kept); (r.is_ok(), t.elapsed()) };
    let (first, again) = (time(&wasm), time(&wasm));
    assert!(first.0 && again.0 && again.1 * 4 < first.1, "{first:?}, then {again:?}");
    let good = std::fs::read(&kept).unwrap();
    for at in [5, 40, good.len() / 2] {
        let mut b = good.clone();
        b[at] ^= 1;
        std::fs::write(&kept, b).unwrap();
        assert!(time(&wasm).0 && std::fs::read(&kept).unwrap() == good, "made again");
    }
    assert!(!time(&wasm[..wasm.len() - 9]).0);
}

/// The old version goes on when the new one has a mistake.
#[test]
fn a_failed_reload_changes_nothing() {
    let state = Folder::new("reload");
    let mut b = Bench::new(&state, grey(), For::Player, Some(BEGIN));
    b.host.add(&kit("bad", "looks:1", "").0).unwrap();
    b.host.step(10);
    let f = kit("bad", "looks:1", "[[screen]]\ngame = \"g\"\nid = \"s\"\nlooks = [{ at = [\"top\", 0.0, 0.0, 0.1, 0.1], file = \"missing.png\", score = 0.8 }]\n");
    assert!(b.host.add(&f.0).unwrap_err().contains("missing.png"));
    b.key("bad", "act");
    b.host.step(100);
    assert!(logged(&b, "got 1"));
}
