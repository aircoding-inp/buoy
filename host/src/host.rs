//! Drives the hub: takes the pictures, hands events to the plugins' threads, and lets time pass, for real or in a replay.
//!
//! In a replay time stands still while anything works. Plugins run one after the other in the order of their ids, and
//! answers and files arrive after a fixed time, so that the same recording always gives the same.

use crate::contract::Event;
use crate::files::{self, Far, Net};
use crate::journal::Journal;
use crate::hub::{Copies, Game, Hub, Job, Me, Options, Order, Stage, Want};
use crate::bell::Bell;
use crate::live::{Sight, show};
use crate::manifest::Manifest;
use crate::picture::{Picture, Rect, Shot};
use crate::plugin::{self, Ctx};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, Weak, mpsc::channel};
use std::time::{Duration, Instant};
use wasmtime::component::Linker;
use wasmtime::Engine;

/// Where pictures of the game come from: the screen, a recording, a test.
pub trait Source: Send {
    /// How the game's window is now, and the size of its picture.
    fn game(&mut self, now: u64) -> (Game, (u32, u32));
    /// Parts of the picture, all inside it and all of one moment, in the order asked for. None if it cannot be read now.
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>>;
    /// Whether nothing of our own has to be left out of a picture of this part first: what is left out is so for the player's own
    /// recordings too.
    fn free(&self, _: &Rect) -> bool { true }
    /// Whether it is sure that this part shows the game and nothing else, no other program and no notice, so that others may see a picture of it.
    fn alone(&self, _: &Rect) -> bool { false }
}

/// The source, and what it gave last.
pub struct Eye { source: Box<dyn Source>, size: (u32, u32), last: Vec<(u64, Arc<Picture>)> }

impl Eye {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) {
        let g = self.source.game(now);
        if g.0 != Game::Front || g.1 != self.size { self.last.clear(); self.size = g.1; }
        g
    }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Arc<Picture>>> {
        let all: Vec<Arc<Picture>> = self.source.take(now, parts)?.into_iter().map(Arc::new).collect();
        self.last.retain(|l| l.0 == now);
        self.last.extend(all.iter().map(|p| (now, p.clone())));
        Some(all)
    }
    /// The latest picture that has this part, if it is younger than `most`: every capture disturbs the game.
    pub fn last(&self, now: u64, at: &Rect, most: u64) -> Option<Arc<Picture>> { self.last.iter().rev().find(|l| now < l.0 + most && l.1.at.holds(at)).map(|l| l.1.clone()) }
    pub fn anew(&mut self, now: u64, at: Rect) -> Option<Arc<Picture>> { self.take(now, &[at])?.pop() }
}

/// A panic elsewhere has been reported there; what it left behind is still in order, because nothing here is changed halfway.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// What the hosts of one game have together, because there is one screen, one keyboard and one time: where the pictures come from, the bell
/// of the loop that drives them, and the overlay's. Nothing that a plugin knows or keeps is in here.
#[derive(Clone)]
pub struct Common { eye: Arc<Mutex<Eye>>, bell: Arc<Bell>, show: Arc<Bell>, taken: Arc<Mutex<Painted>>, /// None: simulated time.
    clock: Option<(Instant, u64)>, begun: u64, all: Arc<Mutex<Vec<Weak<Shared>>>> }
impl Common {
    /// `start`: the Unix time in milliseconds at which a replay begins; None runs in real time.
    pub fn new(source: Box<dyn Source>, start: Option<u64>) -> Result<Common, String> {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Ok(Common { eye: Arc::new(Mutex::new(Eye { source, size: (0, 0), last: vec![] })), bell: Arc::new(Bell::new()?), show: Arc::new(Bell::new()?), taken: Default::default(), clock: start.is_none().then(|| (Instant::now(), unix)), begun: start.unwrap_or(unix), all: Default::default() })
    }
    /// The hosts that are there, who came first before the others.
    pub fn all(&self) -> Vec<Arc<Shared>> { lock(&self.all).iter().filter_map(Weak::upgrade).filter(|s| !s.over()).collect() }
    pub fn show(&self) -> &Bell { &self.show }
    /// After something was changed from outside: do not wait for the next look.
    pub fn wake(&self) { self.bell.ring(); }
    /// The same from any thread, also when all of them may be gone.
    pub fn waker(&self) -> impl Fn() + Send + Sync + 'static { let b = Arc::downgrade(&self.bell); move || if let Some(b) = b.upgrade() { b.ring(); } }
}

/// The overlay over the game's window, for all hosts of one game. It is gone when this is.
pub struct Overlay { over: Arc<AtomicBool>, show: Arc<Bell>, thread: Option<std::thread::JoinHandle<()>> }
impl Overlay {
    pub fn new(common: &Common, sight: Arc<Sight>, how: show::Options) -> Overlay {
        let (over, c) = (Arc::new(AtomicBool::new(false)), common.clone());
        Overlay { over: over.clone(), show: common.show.clone(), thread: Some(std::thread::spawn(move || show::run(&c, &over, &sight, how))) }
    }
}
impl Drop for Overlay { fn drop(&mut self) { self.over.store(true, Relaxed); self.show.ring(); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

/// What the plugins' threads and the host's share.
pub struct Shared {
    /// Whose host it is: the plugin's id. Empty where there is only one.
    pub whose: String,
    hub: Mutex<Hub>,
    eye: Arc<Mutex<Eye>>,
    pub engine: Engine,
    pub linker: Linker<Ctx>,
    /// For one search.
    pub threads: usize,
    pub bell: Arc<Bell>,
    pub searches: Bell,
    fetches: Bell,
    roads: files::Roads,
    /// What painting the overlay took, and taking pictures.
    painted: Mutex<Painted>,
    taken: Arc<Mutex<Painted>>,
    /// None: simulated time.
    clock: Option<(Instant, u64)>,
    over: AtomicBool,
}

/// How often something was done, and how many milliseconds that took in all and at most.
#[derive(Clone, Copy, Default, Debug)]
pub struct Painted { pub times: u32, pub ms: f64, pub most: f64 }
impl Painted { fn add(&mut self, ms: f64) { *self = Painted { times: self.times + 1, ms: self.ms + ms, most: self.most.max(ms) }; } }

impl Shared {
    pub fn painted(&self, ms: f64) { lock(&self.painted).add(ms); }
    pub fn over(&self) -> bool { self.over.load(Relaxed) }
    pub fn hub(&self) -> MutexGuard<'_, Hub> {
        let mut h = lock(&self.hub);
        if let Some((at, unix)) = self.clock { h.now = h.now.max(unix + at.elapsed().as_millis() as u64); }
        h
    }
    pub fn eye(&self) -> MutexGuard<'_, Eye> { lock(&self.eye) }
}

/// How long the host's work takes in simulated time.
const NEAR_MS: u64 = 20;
const FAR_MS: u64 = 100;
const FETCH_MS: u64 = 1500;
/// A map can be hundreds of small pictures.
const FETCHERS: usize = 8;
/// How often the game's window is looked for while nothing else happens.
const SIGHT_MS: u64 = 250;
const MINUTE_MS: u64 = 60_000;

/// The plugins of one package: they know each other's facts, and nothing of those in another host.
/// What the overlay was told last of each host.
#[derive(Default)]
pub struct Told(Option<Vec<(String, u64, Game, Vec<Rect>)>>);

pub struct Host {
    shared: Arc<Shared>,
    common: Common,
    overlay: Option<Overlay>,
    net: Arc<dyn Net>,
    handles: BTreeMap<String, plugin::Handle>,
    /// What is needed to begin one again.
    kits: BTreeMap<String, Kit>,
    lives: u64,
    // In a replay: what is being worked on, and when it will be done.
    search: Option<(u64, Job)>,
    fetch: Option<(u64, Vec<Far>)>,
    workers: Vec<std::thread::JoinHandle<()>>,
    helpers: usize,
    /// The threads of real time have begun.
    runs: bool,
    /// Where what happens is written down, and how far everything was at the last summary.
    journal: Journal,
    before: Mutex<Before>,
    /// Two hosts would write over each other's stores.
    _own: std::fs::File,
}

impl Host {
    /// `start`: the Unix time in milliseconds at which a replay begins; None runs in real time.
    pub fn new(options: Options, source: Box<dyn Source>, net: Box<dyn Net>, start: Option<u64>) -> Result<Host, String> { Host::beside("", options, &Common::new(source, start)?, net.into()) }
    /// One more over the same game.
    pub fn beside(whose: &str, options: Options, common: &Common, net: Arc<dyn Net>) -> Result<Host, String> {
        std::fs::create_dir_all(&options.state).map_err(|e| format!("{}: {e}", options.state.display()))?;
        let lock = options.state.join("lock");
        let own = crate::machine::alone(&lock).map_err(|e| format!("{}: another program uses this folder: {e}", lock.display()))?;
        let engine = plugin::engine()?;
        let linker = plugin::linker(&engine)?;
        if options.every_ms == 0 { return Err("the clock of the captures stands still".into()); }
        // Real games need the cores themselves.
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let threads = if common.clock.is_none() { cores.min(16) } else { (cores / 4).clamp(1, 8) };
        let shared = Arc::new(Shared {
            whose: whose.into(), hub: Mutex::new(Hub::new(options, common.begun)?), eye: common.eye.clone(), engine, linker, threads,
            bell: common.bell.clone(), searches: Bell::new()?, fetches: Bell::new()?, roads: Default::default(), painted: Default::default(), taken: common.taken.clone(), clock: common.clock, over: false.into(),
        });
        shared.hub().live = common.clock.is_some();
        { let mut all = common.all.lock().unwrap_or_else(|e| e.into_inner()); all.retain(|s| s.strong_count() > 0); all.push(Arc::downgrade(&shared)); }
        Ok(Host { shared, common: common.clone(), overlay: None, net, handles: BTreeMap::new(), kits: BTreeMap::new(), lives: 0, search: None, fetch: None, workers: vec![], helpers: 0, runs: false, journal: Journal::default(), before: Mutex::default(), _own: own })
    }
    pub fn hub(&self) -> MutexGuard<'_, Hub> { self.shared.hub() }
    pub fn common(&self) -> &Common { &self.common }
    /// Writes down what happens from now on.
    pub fn log(&mut self, j: Journal) { self.journal = j.clone(); *lock(&self.before) = Before { at: self.hub().now, busy: crate::machine::load().0, ..Default::default() }; self.hub().keep_log(j); }
    /// After something was changed from outside: do not wait for the next look.
    pub fn wake(&self) { self.shared.bell.ring(); }

    /// A part of the game's picture as it is now.
    pub fn picture(&self, at: Rect) -> Option<Arc<Picture>> { let now = self.hub().now; self.shared.eye().anew(now, at) }

    /// Shows the overlay over the game's window while `run` runs.
    pub fn show(&mut self, sight: Arc<Sight>, how: show::Options) { self.overlay = Some(Overlay::new(&self.common, sight, how)); }

    /// How many plugins' threads are alive, with those that were told to go.
    pub fn alive(&self) -> usize { Arc::strong_count(&self.shared) - 1 - self.helpers }

    /// Loads the plugin in this folder, or loads it again, and starts it as soon as its facts have a publisher.
    pub fn add(&mut self, folder: &Path) -> Result<Me, String> {
        let text = std::fs::read_to_string(folder.join("plugin.toml")).map_err(|e| format!("{}: {e}", folder.join("plugin.toml").display()))?;
        let manifest = Manifest::read(&text, self.hub().options.who).map_err(|e| format!("plugin.toml: {e}"))?;
        let wasm = std::fs::read(folder.join("plugin.wasm")).map_err(|e| format!("{}: {e}", folder.join("plugin.wasm").display()))?;
        // The fifth byte tells a component from what cargo builds.
        if wasm.get(4..8) == Some(&[1, 0, 0, 0]) { return Err("plugin.wasm is not a component yet: build it with `buoy-dev build`".into()); }
        let kept = self.hub().options.state.join(&manifest.id).join("compiled.bin");
        let component = plugin::compiled(&self.shared.engine, &wasm, &kept)?;
        plugin::check(&self.shared.linker, &component)?;
        if self.hub().options.who == crate::words::For::Developer { plugin::named(&self.shared.engine, &component, &manifest.interface)?; }
        let kit = Kit { manifest, folder: folder.into(), component };
        let me = self.launch(&kit)?;
        self.hub().forgive(&me.id);
        self.kits.insert(me.id.to_string(), kit);
        Ok(me)
    }
    fn launch(&mut self, kit: &Kit) -> Result<Me, String> {
        self.lives += 1;
        let (send, orders) = channel::<Order>();
        let id = kit.manifest.id.clone();
        let me = Me { id: id.as_str().into(), life: self.lives };
        // The thread first: when the hub has the plugin, it may start it at once.
        let handle = plugin::spawn(self.shared.clone(), me, kit.component.clone(), orders)?;
        let me = self.hub().load(kit.manifest.clone(), kit.folder.clone(), self.lives, Some(send))?;
        if self.handles.insert(id, handle).is_some() { self.shared.engine.increment_epoch(); }
        self.shared.bell.ring();
        Ok(me)
    }
    /// What was stopped begins again when its pause is over.
    fn raise(&mut self) {
        let all = self.hub().risen();
        for id in all {
            let Some(kit) = self.kits.remove(&id) else { continue };
            if let Err(e) = self.launch(&kit) { self.hub().stop(&id, &format!("cannot be loaded: {e}")); }
            self.kits.insert(id, kit);
        }
    }
    /// A plugin without a program: a test plays it, by publishing its facts.
    pub fn puppet(&mut self, manifest: &str, folder: &Path) -> Result<Me, String> {
        self.lives += 1;
        let mut h = self.hub();
        let m = Manifest::read(manifest, h.options.who)?;
        h.load(m, folder.into(), self.lives, None)
    }
    pub fn remove(&mut self, id: &str) {
        { let mut h = self.hub(); h.unload(id); h.forgive(id); }
        self.kits.remove(id);
        // It may be in an endless loop: now it looks at the time and sees that it has to go.
        if self.handles.remove(id).is_some() { self.shared.engine.increment_epoch(); }
    }

    // ---- one look at everything

    /// All of them over one game. What they want to see at the same moment is taken at once: every capture disturbs the game.
    fn turn(all: &[&Host]) {
        let Some(first) = all.first() else { return };
        let now = first.hub().now;
        let (game, size) = first.shared.eye().game(now);
        let mut wants = vec![];
        for (i, h) in all.iter().enumerate() { let mut h = h.hub(); h.advance(now); h.set_game(game, size); wants.extend(h.wants().into_iter().map(|w| (i, w))); }
        wants.retain(|(_, w)| !w.is_extra() || first.shared.eye().source.free(&w.at));
        if !wants.is_empty() { Host::look(all, now, size, wants); }
        for h in all { h.after(now); }
    }
    fn after(&self, now: u64) {
        self.keep_photo(now);
        if self.journal.on() { self.keep(now); self.sum_up(now, false); self.hub().follow(); }
        let pages = self.hub().writes(false);
        self.write(pages);
        self.write_track(false);
    }
    fn look(all: &[&Host], now: u64, size: (u32, u32), wants: Vec<(usize, Want)>) {
        let shared = &all[0].shared;
        let parts = whole(wants.iter().filter_map(|(_, w)| w.at.inside(size)).collect());
        let begun = Instant::now();
        let taken = if parts.is_empty() { Some(vec![]) } else { shared.eye().take(now, &parts) };
        lock(&shared.taken).add(begun.elapsed().as_secs_f64() * 1000.0);
        let Some(taken) = taken else { return };
        let mut copies = Copies::default();
        let mut seen: Vec<Vec<_>> = all.iter().map(|_| vec![]).collect();
        for (i, w) in wants {
            let of = w.at.inside(size).and_then(|r| parts.iter().position(|p| p.holds(&r))).and_then(|i| taken.get(i)).cloned();
            let at = w.at;
            let t = of.map(|of| copies.of(&w, Shot { of, at }));
            seen[i].push((w, t));
        }
        for (h, seen) in all.iter().zip(seen) { if !seen.is_empty() { h.hub().looked(seen); } }
    }
    /// The picture that goes with a mark he has just put down.
    fn keep_photo(&self, now: u64) {
        let Some((id, at)) = self.hub().photo() else { return };
        let of = {
            let mut eye = self.shared.eye();
            // Before and after: something may come over it in between.
            if !eye.source.alone(&at) { return; }
            let Some(of) = eye.take(now, &[at]).and_then(|mut l| l.pop()) else { return };
            if !eye.source.alone(&at) { return; }
            of
        };
        let made = crate::photos::made(&Shot { of, at });
        self.hub().photo_taken(&id, made);
    }
    /// A moment that the log is to have.
    fn keep(&self, now: u64) {
        let Some((why, all)) = self.hub().moment() else { return };
        let mut seen = vec![];
        if !all.is_empty() {
            let parts = whole(all.clone());
            // Not while something of our own lies there: at the next turn.
            let Some(taken) = self.shared.eye().take(now, &parts) else { return };
            for at in all { if let Some(of) = taken.iter().find(|p| p.at.holds(&at)) { seen.push(Shot { of: of.clone(), at }); } }
        }
        self.hub().keep_moment(why, seen);
    }
    /// Once a minute in which there was something to do: how much of it, and what it took.
    fn sum_up(&self, now: u64, last: bool) {
        let mut b = lock(&self.before);
        if now < b.at + MINUTE_MS && !last { return; }
        let taken = *lock(&self.shared.taken);
        let (times, ms) = (taken.times - b.taken.times, taken.ms - b.taken.ms);
        let long = (now.saturating_sub(b.at)).max(1) as f64;
        let (busy, memory) = crate::machine::load();
        let share = busy.saturating_sub(b.busy) as f64 / long * 100.0;
        let mut h = self.hub();
        let (known, came) = h.lately();
        if times == 0 && came == 0 { *b = Before { at: now, busy, ..std::mem::take(&mut *b) }; return; }
        let painted = *lock(&self.shared.painted);
        let mut t = format!("{:.0} s: {share:.1} % of a core, {} MB; {times} pictures, {:.1} ms each, {:.0} ms at most so far; painted {} times, {:.1} ms at most so far; known {:.0} %", long / 1000.0, memory >> 20, ms / times.max(1) as f64, taken.most, painted.times - b.painted.times, painted.most, known as f64 / long * 100.0);
        if came > 0 { t += &format!("; {came} files came"); }
        let mut work = BTreeMap::new();
        for s in h.slots.values() {
            let id = s.me.id.to_string();
            let w = s.stats.work.iter().map(|(n, w)| (*n, w.0, w.1, w.2)).chain([("events", s.stats.handled, s.stats.all_ms, s.stats.longest_ms)]);
            for (n, times, ms, most) in w {
                let key = (id.clone(), s.me.life, n);
                let old = b.work.get(&key).copied().unwrap_or_default();
                if times > old.0 { t += &format!("; {id} {n} {} times, {:.1} ms each, {most:.0} ms at most so far", times - old.0, (ms - old.1) / (times - old.0) as f64); }
                work.insert(key, (times, ms));
            }
        }
        h.note("", || t);
        *b = Before { at: now, busy, taken, painted, work };
    }
    fn write(&self, pages: Vec<crate::store::Page>) {
        // What comes after a record that could not be written waits with it, see `writes`.
        let mut waits = false;
        for p in pages {
            if waits { self.hub().write_again(p); continue; }
            let begun = Instant::now();
            let (r, ms) = (p.write(), begun.elapsed().as_secs_f64() * 1000.0);
            let mut h = self.hub();
            match r { Ok(()) => h.note("", || p.said(ms)), Err(e) => { waits = h.records.has(&p); h.report("", &e); h.write_again(p); } }
        }
    }
    fn write_track(&self, all: bool) {
        if let Some((dir, now)) = self.hub().track_tidy() { crate::track::tidy(&dir, 200 << 20, &now); }
        let Some((path, text)) = self.hub().track_due(all) else { return };
        let result = (|| -> Result<(), String> {
            if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
            use std::io::Write as _;
            f.write_all(text.as_bytes()).and_then(|_| f.flush()).and_then(|_| f.sync_data()).map_err(|e| e.to_string())
        })();
        if let Err(e) = result {
            let mut h = self.hub();
            h.track_again(&path, text);
            if h.track_failure() { h.report("", &format!("track: {e}")); }
        }
    }

    // ---- simulated time

    /// Lets time pass.
    pub fn step(&mut self, ms: u64) {
        let end = self.hub().now + ms;
        loop {
            self.work();
            Host::turn(&[&*self]);
            self.raise();
            self.settle();
            self.begin();
            let next = [self.hub().due(), self.search.as_ref().map(|s| s.0), self.fetch.as_ref().map(|f| f.0)].into_iter().flatten().min();
            let mut h = self.hub();
            // The game may come and go while nothing is due.
            let next = next.map_or(h.now + SIGHT_MS, |n| n.min(h.now + SIGHT_MS));
            if next > end { h.now = end; return; }
            h.now = next.max(h.now);
        }
    }
    /// Takes up the next search and the next file.
    fn begin(&mut self) {
        let mut h = self.shared.hub();
        let now = h.now;
        if self.search.is_none() { self.search = h.job().map(|j| (now + if j.near { NEAR_MS } else { FAR_MS }, j)); }
        if self.fetch.is_none() { let f: Vec<Far> = std::iter::from_fn(|| h.fetch()).take(FETCHERS).collect(); self.fetch = (!f.is_empty()).then_some((now + FETCH_MS, f)); }
    }
    /// Finishes what is due.
    fn work(&mut self) {
        let now = self.hub().now;
        if let Some((_, j)) = self.search.take_if(|s| s.0 <= now) { search(&self.shared, j); }
        if let Some((_, all)) = self.fetch.take_if(|f| f.0 <= now) {
            // Together from the network, and told in the order they were asked for, so that every replay is the same.
            let got: Vec<_> = std::thread::scope(|s| { let (net, roads) = (&*self.net, &self.shared.roads); let all: Vec<_> = all.iter().map(|f| s.spawn(move || get(net, roads, f, &|| true, &|_| ()))).collect(); all.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("the network part failed".into()))).collect() });
            for (f, got) in all.iter().zip(got) { self.shared.hub().fetched(f, got); }
        }
        self.begin();
    }
    /// Until no plugin has anything left to do at this moment.
    fn settle(&self) {
        self.quiet();
        for _ in 0..1000 {
            let ids: Vec<String> = self.hub().slots.keys().cloned().collect();
            let mut any = false;
            for id in ids { if self.hub().deliver(&id) { any = true; self.quiet(); } }
            if !any { return; }
        }
        self.hub().report("", "the plugins keep each other busy without end");
    }
    fn quiet(&self) {
        while self.hub().slots.values().any(|s| s.busy.is_some()) {
            self.shared.bell.wait(Some(Duration::from_millis(plugin::WATCH_MS)));
            self.watch();
        }
    }
    /// Makes plugins that have run for a while look at their time.
    fn watch(&self) -> bool {
        let busy: Vec<Instant> = self.hub().slots.values().filter_map(|s| s.busy).collect();
        if busy.iter().any(|b| b.elapsed() >= Duration::from_millis(plugin::WATCH_MS)) { self.shared.engine.increment_epoch(); }
        !busy.is_empty()
    }

    // ---- real time

    /// Runs until `until` says so; it is asked at least four times a second.
    pub fn run(&mut self, mut until: impl FnMut(&Host) -> bool) { let common = self.common.clone(); Host::together(&common, &mut [self], |all| until(all[0])); }
    /// The same for all hosts of one game: each has its turn, and none waits for another.
    pub fn together(common: &Common, all: &mut [&mut Host], mut until: impl FnMut(&[&mut Host]) -> bool) {
        let mut told = Told::default();
        while !until(all) { Host::round(common, all, &mut told); }
    }
    /// Once: takes the pictures that are due, tells the plugins, and waits until something happens or somebody has to be told again.
    pub fn round(common: &Common, all: &mut [&mut Host], told: &mut Told) {
        for h in all.iter_mut() { h.begin_threads(); }
        let begun = Instant::now();
        Host::turn(&all.iter().map(|h| &**h).collect::<Vec<_>>());
        let (mut most, mut is) = (SIGHT_MS, vec![]);
        for host in all.iter_mut() {
            host.raise();
            let mut h = host.hub();
            for id in h.slots.keys().cloned().collect::<Vec<_>>() { h.deliver(&id); }
            let (now, next) = (h.now, h.due());
            if h.to_fetch() { host.shared.fetches.ring(); }
            // A phone records the overlay too: it has to leave where something is read, and comes back after that.
            is.push((host.shared.whose.clone(), h.drawn, h.game, if h.options.phone { h.reads() } else { vec![] }));
            drop(h);
            let busy = host.watch();
            most = next.map_or(most, |n| most.min(n.saturating_sub(now))).min(if busy { plugin::WATCH_MS } else { SIGHT_MS });
        }
        if told.0.as_ref() != Some(&is) { told.0 = Some(is); common.show.ring(); }
        common.bell.wait(Some(Duration::from_millis(most)));
        // However often plugins ring: at most 250 turns a second.
        if let Some(rest) = Duration::from_millis(4).checked_sub(begun.elapsed()) { std::thread::sleep(rest); }
    }
    /// Those of real time, once.
    fn begin_threads(&mut self) {
        if std::mem::replace(&mut self.runs, true) { return; }
        self.helpers += 1 + FETCHERS;
        let s = self.shared.clone();
        self.workers.push(std::thread::spawn(move || while !s.over.load(Relaxed) {
            let j = s.hub().job();
            match j { Some(j) => { search(&s, j); s.bell.ring(); } None => s.searches.wait(None) }
        }));
        // Nobody waits for these at the end: files are written whole or not at all, a server may take its time, and what comes then is not taken.
        for _ in 0..FETCHERS {
            let (s, net) = (self.shared.clone(), self.net.clone());
            drop(std::thread::spawn(move || {
                while !s.over.load(Relaxed) {
                    let f = s.hub().fetch();
                    // Heard ten times a second at most: every plugin waits for the hub.
                    let last = std::cell::Cell::new(None::<Instant>);
                    let so_far = |to: &Path, bytes| if last.get().is_none_or(|l| l.elapsed() >= Duration::from_millis(100)) { last.set(Some(Instant::now())); s.hub().comes(to, bytes); };
                    match f { Some(f) => { let got = get(&*net, &s.roads, &f, &|| !s.over.load(Relaxed), &|n| so_far(&f.to, n)); if s.over.load(Relaxed) { break; } s.hub().fetched(&f, got); s.bell.ring(); } None => s.fetches.wait(None) }
                }
                // A ring wakes one of them: at the end each wakes the next, or the others would wait for ever, and keep all that the host had.
                s.fetches.ring();
            }));
        }
    }

    /// For people: what came of the plugins.
    pub fn summary(&self) -> String {
        let h = self.hub();
        let mut t = String::new();
        for s in h.slots.values() {
            let how = match &s.stage { Stage::Ready => "is about to start".into(), Stage::Waits if s.lacks => "waits for its files: --fetch gets them".into(), Stage::Waits => format!("waits for {}", s.manifest.needs.join(", ")), Stage::Starts => "starts".into(), Stage::Runs => if s.awake { "runs".into() } else { "runs, asleep at the end".into() }, Stage::Stopped(w) => format!("STOPPED: {w}") };
            let work: Vec<String> = s.stats.work.iter().map(|(n, w)| format!("{n} {} times, {:.1} ms on average, {:.1} ms at most", w.0, w.1 / w.0 as f64, w.2)).collect();
            let calls: Vec<String> = s.stats.calls.iter().map(|(n, k)| format!("{n} {k}")).collect();
            t += &format!("{}: {how}\n  start {:.1} ms; {} times events, {:.2} ms on average, {:.1} ms at most, {:.0} of its {:.0} ms in {} s; {:.1} MB\n{}  calls: {}\n", s.me.id, s.stats.start_ms, s.stats.handled, s.stats.all_ms / s.stats.handled.max(1) as f64, s.stats.longest_ms, s.stats.busiest_ms, crate::hub::SHARE * crate::hub::WHILE_MS as f64, crate::hub::WHILE_MS / 1000, s.stats.memory as f64 / 1048576.0, if work.is_empty() { String::new() } else { format!("  the host for it: {}\n", work.join("; ")) }, calls.join(", "));
        }
        for ((n, s), looks) in h.screens().zip(h.looks()) {
            if s.times == 0 { t += &format!("screen {n}: never seen, best score {:.2}\n", s.high); }
            else { t += &format!("screen {n}: opened {} times; lowest score while open {:.2}{}, highest while closed {:.2}\n", s.times, s.low, if looks.is_empty() { looks } else { format!(" ({looks})") }, s.high); }
        }
        let mut times: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (n, from, to) in &h.times { let s = |t: u64| format!("{:.1}", t as f64 / 1000.0 % 100_000.0); times.entry(n).or_default().push(format!("{}-{}", s(*from), to.map_or(String::new(), s))); }
        for (n, all) in times { t += &format!("{}: {}\n", if n == crate::hub::AWAY { "the game was not in front".into() } else { format!("{n} was open") }, all.join(", ")); }
        for s in h.slips() { t += &(s + "\n"); }
        let p = *lock(&self.shared.painted);
        if p.times > 0 { t += &format!("the overlay: painted {} times, {:.1} ms on average, {:.1} ms at most\n", p.times, p.ms / p.times as f64, p.most); }
        for r in &h.reports { t += &format!("{}: {}{}\n", if r.plugin.is_empty() { "host" } else { &r.plugin }, r.text, if r.times > 1 { format!(" ({} times)", r.times) } else { String::new() }); }
        t
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // A virus scanner may hold a file for a moment, and later there is nobody left to try again.
        for n in 0..3 {
            if n > 0 { std::thread::sleep(Duration::from_millis(300)); }
            let pages = self.hub().writes(true);
            self.write(pages);
            if !self.hub().owes() { break; }
        }
        self.write_track(true);
        let now = self.hub().now;
        if self.journal.on() { self.sum_up(now, true); self.hub().leave(); }
        self.shared.over.store(true, Relaxed);
        self.shared.searches.ring();
        self.shared.fetches.ring();
        self.overlay = None;
        self.common.show.ring();
        for id in self.handles.keys().cloned().collect::<Vec<_>>() { self.remove(&id); }
        for w in self.workers.drain(..) { let _ = w.join(); }
    }
}

struct Kit { manifest: Manifest, folder: std::path::PathBuf, component: wasmtime::component::Component }

/// How much was done until then: of each plugin in each of its lives how often, and for how many milliseconds.
#[derive(Default)]
struct Before { at: u64, busy: u64, taken: Painted, painted: Painted, work: BTreeMap<(String, u64, &'static str), (u64, f64)> }

/// Each part once, and none that lies in another.
fn whole(mut all: Vec<Rect>) -> Vec<Rect> {
    let mut parts: Vec<Rect> = vec![];
    all.sort_by_key(|r| std::cmp::Reverse(r.w as u64 * r.h as u64));
    for r in all { if !parts.iter().any(|p| p.holds(&r)) { parts.push(r); } }
    parts
}

/// None after a panic, which has been printed: one bad search or file must not end all that follow.
pub fn safely<T>(what: impl FnOnce() -> T) -> Option<T> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(what)).ok() }

fn search(s: &Shared, j: Job) {
    let t = Instant::now();
    let answer = safely(j.work).unwrap_or_else(|| Err("the search failed; that is a mistake of the host".into()));
    let mut h = s.hub();
    h.worked(&j.me, j.name, t.elapsed().as_secs_f64() * 1000.0);
    h.found(&j.me, &j.id, j.asked, answer);
}

fn get(net: &dyn Net, roads: &files::Roads, f: &Far, wanted: &dyn Fn() -> bool, so_far: &dyn Fn(u64)) -> Result<(), String> { safely(|| f.bring(net, roads, wanted, so_far)).unwrap_or_else(|| Err("the network part failed".into())) }

impl std::fmt::Display for Event { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} {} {}", self.kind, self.id, self.value) } }
