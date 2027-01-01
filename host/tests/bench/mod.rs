//! What the scenarios share: a made-up game to look at, folders that go away again, and the example plugins.
#![allow(dead_code)]

use buoy::files::Net;
use buoy::host::{Host, Source};
use buoy::hub::{Game, Options};
use buoy::picture::{Picture, Rect};
use buoy::words::For;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const BEGIN: u64 = 1_766_480_000_000;

/// The game: a function from a pixel to its colour (red, green, blue).
pub type Paint = Box<dyn Fn(u32, u32) -> [u8; 3] + Send>;
pub struct World { pub game: Game, pub size: (u32, u32), pub paint: Paint, pub taken: Vec<(u64, Vec<Rect>)>, /// Nothing else is to be seen in it.
    pub alone: bool }
#[derive(Clone)]
pub struct Screen(pub Arc<Mutex<World>>);

impl Screen {
    pub fn new(size: (u32, u32), paint: Paint) -> Screen { Screen(Arc::new(Mutex::new(World { game: Game::Front, size, paint, taken: vec![], alone: false }))) }
    pub fn game(&self, g: Game) { self.0.lock().unwrap().game = g; }
}
impl Source for Screen {
    fn game(&mut self, _: u64) -> (Game, (u32, u32)) { let w = self.0.lock().unwrap(); (w.game, w.size) }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let mut w = self.0.lock().unwrap();
        w.taken.push((now, parts.to_vec()));
        Some(parts.iter().map(|r| {
            let px = (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).flat_map(|(x, y)| { let c = (w.paint)(x as u32, y as u32); [c[2], c[1], c[0], 0] }).collect();
            Picture { at: *r, px }
        }).collect())
    }
    fn alone(&self, _: &Rect) -> bool { self.0.lock().unwrap().alone }
}

/// A network that has everything below example.org, and remembers what was asked for.
#[derive(Clone, Default)]
pub struct Web(pub Arc<Mutex<Vec<String>>>, /// Whether what is missing has come back.
    pub Arc<std::sync::atomic::AtomicBool>, /// What is in the address of files that the network does not reach just now.
    pub Arc<Mutex<Option<&'static str>>>);
impl Net for Web {
    fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        self.0.lock().unwrap().push(url.into());
        if url.contains("missing") && !self.1.load(Relaxed) { return Err("404".into()); }
        if self.2.lock().unwrap().is_some_and(|lost| url.contains(lost)) { return Err("no network".into()); }
        if url.ends_with("files.txt") { return Ok((1..=40).map(|i| format!("photos/{i:03}.jpg\tp/{i}.jpg\n")).chain(["missing.bin\tp/missing.bin\n".to_string()]).collect::<String>().into_bytes()); }
        if url.ends_with(".jpg") { return Ok(include_bytes!("grey.png").to_vec()); }
        Ok(vec![1])
    }
}

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new(name: &str) -> Folder {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("buoy-{name}-{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    pub fn put(&self, name: &str, bytes: &[u8]) { let p = self.0.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, bytes).unwrap(); }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// A plugin of this repository, an example or a real one, built if needed, in a folder of its own.
pub fn plugin(name: &str) -> Folder {
    static ONE: Mutex<()> = Mutex::new(()); // cargo would wait for itself anyway
    let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
    let from = [all.join(name), all.join("examples").join(name)].into_iter().find(|f| f.is_dir()).expect(name);
    let to = Folder::new(name);
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let wasm = buoy::make::build(&from).unwrap_or_else(|e| panic!("{name}: {e}"));
    std::fs::copy(wasm, to.0.join("plugin.wasm")).unwrap();
    std::fs::copy(from.join("plugin.toml"), to.0.join("plugin.toml")).unwrap();
    // Its own pictures too: one that is missing is reported.
    for f in std::fs::read_dir(&from).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "png")) { std::fs::copy(f.path(), to.0.join(f.file_name())).unwrap(); }
    to
}

pub struct Bench { pub host: Host, pub screen: Screen, pub web: Web, pub trace: Arc<Mutex<Vec<String>>>, heard: usize }

impl Bench {
    /// `state`: what outlasts the host.
    pub fn new(state: &Folder, screen: Screen, who: For, start: Option<u64>) -> Bench {
        let options = Options { who, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::from(["silver".to_string()]), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
        let web = Web::default();
        let host = Host::new(options, Box::new(screen.clone()), Box::new(web.clone()), start).unwrap();
        let trace = Arc::new(Mutex::new(vec![]));
        let (t, show) = (trace.clone(), std::env::var("TRACE").is_ok());
        host.hub().trace = Some(Box::new(move |l| { if show { println!("{l}"); } t.lock().unwrap().push(l); }));
        Bench { host, screen, web, trace, heard: 0 }
    }
    pub fn now(&self) -> u64 { self.host.hub().now - BEGIN }
    /// Calls of a plugin so far, all together or of one name.
    pub fn calls(&self, id: &str, name: &str) -> u64 { self.host.hub().slots[id].stats.calls.iter().filter(|c| name.is_empty() || *c.0 == name).map(|c| c.1).sum() }
    /// What the plugin was told since the last time this was asked.
    pub fn told(&mut self, id: &str) -> Vec<String> {
        let all = self.trace.lock().unwrap();
        let new = &all[std::mem::replace(&mut self.heard, all.len())..];
        new.iter().filter_map(|l| { let (who, what) = l[10..].split_once(' ')?; (who == id).then(|| what.trim().strip_prefix("> ").map(|t| t.trim().to_string())).flatten() }).collect()
    }
    pub fn stopped(&self, id: &str) -> Option<String> { match &self.host.hub().slots.get(id)?.stage { buoy::hub::Stage::Stopped(w) => Some(w.clone()), _ => None } }
}

pub fn png(w: u32, h: u32, gray: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    let mut e = png::Encoder::new(&mut b, w, h);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(gray).unwrap();
    b
}

/// A number from 0 to 1 that looks random but is always the same.
pub fn mix(x: i64, y: i64, seed: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 29; h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9); h ^= h >> 32;
    (h & 0xffff) as f64 / 65535.0
}

// ------------------------------------------------------------------------------------- what the scenarios do and look at

impl Bench {
    pub fn fact(&self, by: &str, name: &str, payload: Option<serde_json::Value>) { self.host.hub().publish(by, name, payload.map(|p| p.to_string()), false).unwrap(); }
    pub fn read(&self, name: &str) -> Option<serde_json::Value> { self.host.hub().facts.get(name).map(|f| serde_json::from_str(&f.payload).unwrap()) }
    pub fn open(&self, screen: &str, open: bool) { self.host.hub().set_screen(screen, open); }
    pub fn key(&mut self, plugin: &str, id: &str) { self.host.hub().key(plugin, id).unwrap(); self.host.step(400); }
    pub fn page(&self, plugin: &str, form: &str) -> serde_json::Value { serde_json::from_str(&self.host.hub().slots[plugin].pages[form]).unwrap() }
    pub fn panels(&self) -> Vec<Arc<buoy::overlay::Panel>> { self.host.hub().scene().panels.into_iter().map(|p| p.1).collect() }
    pub fn marks_on(&self, chart: &str) -> Vec<buoy::overlay::Mark> { self.host.hub().scene().marks.iter().filter(|m| m.2.chart == chart).flat_map(|m| m.2.items.clone()).collect() }
    /// How often the plugin calls the host in a second, over the time `during` takes.
    pub fn rate(&mut self, id: &str, during: impl FnOnce(&mut Bench)) -> f64 {
        let (from, n) = (self.now(), self.calls(id, ""));
        during(self);
        (self.calls(id, "") - n) as f64 * 1000.0 / (self.now() - from) as f64
    }
}

/// As if the program itself had installed them there, also those from before 0.4.0, some of which belong to no game.
#[allow(dead_code)]
pub fn installed(home: &std::path::Path, ids: &[&str]) {
    use buoy::{manifest::Manifest, origins::{Origin, Origins, Via}, package::Whole, words::For};
    let mut o = Origins::read(&home.join("data"));
    for id in ids {
        let at = home.join("plugins").join(id);
        let w = Whole::at(&at, For::Player).unwrap_or_else(|_| { let m = Manifest::read(&std::fs::read_to_string(at.join("plugin.toml")).unwrap(), For::Player).unwrap(); Whole { is: m.clone(), parts: vec![(String::new(), m)] } });
        let print = o.print(&at, &w).unwrap();
        o.put(id, Origin { from: Via::Ours, print, ..Origin::default() }).unwrap();
    }
}
