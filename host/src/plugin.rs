//! Runs one plugin: its WebAssembly, its limits, and every function of the interface it may call.

use crate::contract::{self, *};
use crate::draw::{canvas::Fonts, layout};
use crate::host::{Shared, safely};
use crate::machine::cpu;
use crate::hub::{Me, Miss, Order, SHARE};
use crate::overlay::{Mark, Marks, Panel, Piece, Veil, View};
use crate::picture::{self, Rect, Shot};
use crate::sheets;
use crate::words::{self, For};
use crate::{atlas as search, words::look};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Relaxed, SeqCst}};
use std::sync::{Arc, mpsc::Receiver};
use std::time::{Duration, Instant};
use wasmtime::component::{Component, HasSelf, Linker, Resource, ResourceTable};
use wasmtime::{CallHook, Config, Engine, ResourceLimiter, Store, Trap, UpdateDeadline};

/// How long a plugin may work in one call. Only what never ends takes so long: the slowest call seen on a phone was 0.7 s, and that is no
/// fault of the plugin. What a call takes away from the game is bounded by `Meter::rest`, not by this.
const OWN: Duration = Duration::from_secs(5);
/// The same while it begins: then it reads all it has, once, and nobody waits for a place yet.
const BEGINS: Duration = Duration::from_secs(20);
/// For the plugin's own memory, and once more for the pictures it holds on to.
const MEMORY: usize = 64 << 20;
/// For its sheets.
const SHEETS: usize = 1 << 30;
/// How long the host may work for one call of the plugin. To open a map took up to 4 s on phones.
const HOST: Duration = Duration::from_secs(30);
/// How many pictures may be taken for one plugin alone in one tick of the clock.
const ANEW: u32 = 8;
/// The largest fact and the largest page.
const PAYLOAD: usize = 1 << 20;
/// The pieces of one panel, and the longest text of one.
const PIECES: usize = 1000;
const TEXT: usize = 4 << 10;
/// Rows and columns within each other: laying out may take twice as long with every one.
const DEEP: usize = 8;
/// How long a plugin runs before its time is looked at, and between two such looks.
pub const WATCH_MS: u64 = 20;

pub fn engine() -> Result<Engine, String> {
    let mut c = Config::new();
    c.epoch_interruption(true);
    Engine::new(&c).map_err(|e| e.to_string())
}

/// Compiling takes a while, so the result is kept: the sums of what was compiled and of what came out, then the machine code.
pub fn compiled(engine: &Engine, wasm: &[u8], kept: &std::path::Path) -> Result<Component, String> {
    let of = Sha256::digest(wasm);
    if let Ok(b) = std::fs::read(kept) && b.len() > 64 && b[..32] == of[..] && b[32..64] == Sha256::digest(&b[64..])[..] {
        // SAFETY: this is what was written below, whole and unchanged. Another version of wasmtime or another processor is refused.
        if let Ok(c) = unsafe { Component::deserialize(engine, &b[64..]) } { return Ok(c); }
    }
    let c = Component::new(engine, wasm).map_err(|e| format!("plugin.wasm: {e:#}"))?;
    let code = c.serialize().map_err(|e| e.to_string())?;
    crate::files::put(kept, &[&of[..], &Sha256::digest(&code)[..], &code].concat())?;
    Ok(c)
}

/// All functions of the interface, once for all plugins.
pub fn linker(engine: &Engine) -> Result<Linker<Ctx>, String> {
    let mut l = Linker::new(engine);
    contract::Plugin::add_to_linker::<_, HasSelf<_>>(&mut l, |c| c).map_err(|e| e.to_string())?;
    Ok(l)
}

/// Tells before the start whether it fits: whether it asks for functions that this program does not have, for example.
pub fn check(linker: &Linker<Ctx>, component: &Component) -> Result<(), String> {
    let Err(e) = linker.instantiate_pre(component).and_then(contract::PluginPre::new) else { return Ok(()) };
    let own = contract::offers();
    let lacks: Vec<String> = contract::uses(linker.engine(), component).into_iter().filter(|f| !own.contains_key(f)).collect();
    let (a, b, c) = contract::version();
    Err(if lacks.is_empty() { format!("does not fit this program with interface {a}.{b}.{c}; it may have to be built again: {e:#}") } else { format!("needs a newer program: this one, with interface {a}.{b}.{c}, has no {}", lacks.join(", ")) })
}

/// For authors: whether plugin.toml names a version that has all the plugin uses. Otherwise players with an older program get no clear answer.
pub fn named(engine: &Engine, component: &Component, interface: &str) -> Result<(), String> {
    let (own, named) = (contract::offers(), contract::parts(interface).unwrap_or_default());
    let newer: Vec<String> = contract::uses(engine, component).into_iter().filter(|f| own.get(f).is_some_and(|v| *v > named)).collect();
    let Some((a, b, c)) = newer.iter().map(|f| own[f]).max() else { return Ok(()) };
    Err(format!("plugin.toml: write interface = \"{a}.{b}.{c}\" instead of \"{interface}\", because it uses {}", newer.join(", ")))
}

/// A frame, and how much memory it keeps.
pub struct Frame(Shot);
pub struct Sheets(Arc<Vec<search::Sheet>>);

pub struct Ctx {
    shared: Arc<Shared>,
    me: Me,
    table: ResourceTable,
    meter: Arc<Meter>,
    /// The pictures of the `changed` events now being handled, the newest last.
    seen: Vec<Shot>,
    /// Memory of the frames and panels it holds, and of its sheets.
    held: usize,
    sheets: usize,
    /// How many pictures were taken for it alone in this tick of the clock.
    anew: (u64, u32),
    memory: usize,
    refused: bool,
    /// What of which panel its author has been told already.
    told: std::collections::BTreeSet<(String, &'static str)>,
    /// How large pictures are, by their number in the scene.
    sizes: std::collections::BTreeMap<u64, (u32, u32)>,
}

/// An error that ends the plugin, in the host's own words.
#[derive(Debug)]
struct Stop(String);
impl std::fmt::Display for Stop { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.0) } }
impl std::error::Error for Stop {}
type Res<T> = wasmtime::Result<T>;
fn stop<T>(why: String) -> Res<T> { Err(wasmtime::Error::new(Stop(why))) }

// ------------------------------------------------------------------------------------------------------------- limits

/// Time the plugin itself has used in this call, and the host for it, in nanoseconds: `begun`, `entered` and `host` by the clock on the
/// wall, `cpu`, `at` and `hosts` by the thread's own, which stands while the game has the cores. `room`: what it may use before it has to
/// go slowly; `looked`: what it had used at the last look; `most`: what it may use in this call.
#[derive(Default)]
struct Meter { begun: AtomicU64, cpu: AtomicU64, entered: AtomicU64, host: AtomicU64, at: AtomicU64, hosts: AtomicU64, room: AtomicU64, looked: AtomicU64, most: AtomicU64, quit: AtomicBool }

impl Meter {
    fn now(&self) -> u64 { static BASE: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now); BASE.elapsed().as_nanos() as u64 }
    fn begin(&self, room: Option<f64>, most: Duration) {
        self.begun.store(self.now(), Relaxed); self.entered.store(self.now(), Relaxed); self.host.store(0, Relaxed); self.hosts.store(0, Relaxed);
        let c = cpu(); self.cpu.store(c, Relaxed); self.at.store(c, Relaxed);
        self.room.store(room.map_or(u64::MAX, |ms| (ms * 1e6) as u64), Relaxed); self.looked.store(0, Relaxed); self.most.store(most.as_nanos() as u64, Relaxed);
    }
    fn spent(&self) -> u64 { (self.now() - self.begun.load(Relaxed)).saturating_sub(self.host.load(Relaxed)) }
    /// The same by the thread's own clock, which stands while others have the core.
    fn worked(&self) -> u64 { (cpu() - self.cpu.load(Relaxed)).saturating_sub(self.hosts.load(Relaxed)).min(self.spent()) }
    /// One long call takes a core from the game as well as many short ones: what it has worked beyond its room since the last look it now
    /// waits for, so long that both together are its share. The runtime calls this like any function of the host, so the wait is not the plugin's time.
    fn rest(&self) {
        let (own, from) = (self.worked(), self.now());
        let over = own.saturating_sub(self.room.load(Relaxed).max(self.looked.swap(own, Relaxed)));
        let long = (over as f64 * (1.0 / SHARE - 1.0)) as u64;
        while self.now() - from < long && !self.quit.load(SeqCst) { std::thread::sleep(Duration::from_nanos(long.saturating_sub(self.now() - from)).min(Duration::from_millis(20))); }
    }
}

impl ResourceLimiter for Ctx {
    /// All its memories together, however many it has.
    fn memory_growing(&mut self, current: usize, desired: usize, _: Option<usize>) -> Res<bool> {
        let all = self.memory + (desired - current);
        self.refused |= all > MEMORY;
        if all <= MEMORY { self.memory = all; }
        Ok(all <= MEMORY)
    }
    fn table_growing(&mut self, _: usize, desired: usize, _: Option<usize>) -> Res<bool> { Ok(desired <= 100_000) }
    fn tables(&self) -> usize { 100 }
}

// ------------------------------------------------------------------------------------------------------- its own thread

pub struct Handle { meter: Arc<Meter> }
impl Drop for Handle {
    /// Also gets it out of an endless loop, at the next look at its time.
    fn drop(&mut self) { self.meter.quit.store(true, SeqCst); }
}

pub fn spawn(shared: Arc<Shared>, me: Me, component: Component, orders: Receiver<Order>) -> Result<Handle, String> {
    let meter = Arc::new(Meter::default());
    let mut table = ResourceTable::new();
    table.set_max_capacity(1000);
    let ctx = Ctx { shared: shared.clone(), me: me.clone(), table, meter: meter.clone(), seen: vec![], held: 0, sheets: 0, anew: (0, 0), memory: 0, refused: false, told: Default::default(), sizes: Default::default() };
    std::thread::Builder::new().name(me.id.to_string()).spawn(move || live(&shared, &me, ctx, &component, &orders)).map_err(|e| e.to_string())?;
    Ok(Handle { meter })
}

fn live(shared: &Arc<Shared>, me: &Me, ctx: Ctx, component: &Component, orders: &Receiver<Order>) {
    let meter = ctx.meter.clone();
    let mut store = Store::new(&shared.engine, ctx);
    store.limiter(|c| c);
    let m = meter.clone();
    store.call_hook(move |_, hook| {
        // The host's clock runs while no code of the plugin does: a call into the host may call back for memory.
        match hook {
            CallHook::CallingHost | CallHook::ReturningFromWasm => { m.entered.store(m.now(), Relaxed); m.at.store(cpu(), Relaxed); }
            CallHook::ReturningFromHost | CallHook::CallingWasm => {
                let worked = cpu() - m.at.load(Relaxed);
                m.host.fetch_add(m.now() - m.entered.load(Relaxed), Relaxed);
                if m.hosts.fetch_add(worked, Relaxed) + worked > HOST.as_nanos() as u64 { return stop(format!("kept the host busy for more than {} s in one go", HOST.as_secs())); }
            }
        }
        Ok(())
    });
    let m = meter.clone();
    store.epoch_deadline_callback(move |_| {
        if m.quit.load(SeqCst) { return stop("was replaced".into()); }
        let most = m.most.load(Relaxed);
        if m.worked() > most { return stop(format!("worked for more than {} s in one go", most / 1_000_000_000)); }
        m.rest();
        if m.quit.load(SeqCst) { return stop("was replaced".into()); }
        Ok(UpdateDeadline::Continue(1))
    });
    let mut plugin = None;
    while let Ok(order) = orders.recv() {
        let r = safely(|| match order {
            Order::Start { now, settings, room } => {
                meter.begin(room, BEGINS);
                store.set_epoch_deadline(1);
                // Who took it away may have rung just before that deadline was set.
                if meter.quit.load(SeqCst) { return stop("was replaced".into()); }
                let p = plugin.insert(contract::Plugin::instantiate(&mut store, component, &shared.linker)?);
                p.call_start(&mut store, now, &settings)
            }
            Order::Handle { now, events, seen, room } => {
                store.data_mut().seen = seen;
                meter.begin(room, OWN);
                store.set_epoch_deadline(1);
                if meter.quit.load(SeqCst) { return stop("was replaced".into()); }
                let p: &contract::Plugin = plugin.as_ref().ok_or_else(|| wasmtime::Error::msg("not started"))?;
                p.call_handle(&mut store, now, &events)
            }
        }).unwrap_or_else(|| stop("the host failed at one of its calls; that is a mistake of the host".into()));
        let (spent, worked) = (meter.spent() as f64 / 1e6, meter.worked() as f64 / 1e6);
        let r = r.map_err(|e| why(store.data(), &e));
        store.data_mut().seen.clear();
        let (over, memory) = (r.is_err(), store.data().memory);
        shared.hub().done(me, r, (spent, worked), memory);
        shared.bell.ring();
        if over { return; }
    }
}

/// What to tell the author.
fn why(c: &Ctx, e: &wasmtime::Error) -> String {
    if let Some(s) = e.downcast_ref::<Stop>() { return s.0.clone(); }
    if c.refused { return format!("wanted more than {} MB", MEMORY >> 20); }
    match e.downcast_ref::<Trap>() {
        // The plugin library logs the message of a panic; this is where the program then stops.
        Some(Trap::UnreachableCodeReached) => format!("crashed\n{e:?}"),
        // Rust keeps large local variables in the plugin's memory, below everything else: that stack ends outside it.
        Some(Trap::StackOverflow | Trap::MemoryOutOfBounds) => format!("used up its stack: it calls itself without end, or keeps too much in local variables\n{e:?}"),
        _ => format!("{e:?}"),
    }
}

// ------------------------------------------------------------------------------------------------------- the interface

/// Roughly the memory of a piece.
fn weight(p: &Piece) -> usize { 64 + match p { Piece::Text(t, _) | Piece::Image(t, _) => t.len(), _ => 0 } }
fn bytes(all: &[search::Sheet]) -> usize { all.iter().map(|s| s.bytes()).sum() }

impl Ctx {
    /// Every call passes here: counted for all, shown to authors.
    fn call(&self, name: &'static str, what: impl FnOnce() -> String) -> std::sync::MutexGuard<'_, crate::hub::Hub> {
        let mut h = self.shared.hub();
        if let Some(s) = h.slot(&self.me) { *s.stats.calls.entry(name).or_default() += 1; }
        h.trace(&self.me.id, || { let w = what(); let short: String = w.chars().take(240).collect(); format!("  {name} {short}{}", if short.len() < w.len() { " …" } else { "" }) });
        h
    }
    /// An error the plugin gets back: it may ignore it, its author should not.
    fn noted<T>(&self, at: &str, r: Result<T, String>) -> Res<Result<T, String>> {
        if let Err(e) = &r { self.shared.hub().report(&self.me.id, &format!("{at}: {e}")); }
        Ok(r)
    }
    fn who(&self) -> For { self.shared.hub().options.who }
    fn piece(&mut self, p: &Resource<Panel>, piece: Piece) -> Res<()> {
        let n = weight(&piece);
        let own = self.table.get_mut(p)?;
        if matches!(piece, Piece::Row(_) | Piece::Column(_)) && own.open() == DEEP { return stop(format!("rows and columns more than {DEEP} deep: `end` closes one")); }
        let all = &mut own.pieces;
        if all.len() == PIECES || n > TEXT { return stop(format!("a panel of more than {PIECES} pieces, or a text of more than {} KB", TEXT >> 10)); }
        all.push(piece);
        self.hold(n)
    }
    fn hold(&mut self, n: usize) -> Res<()> {
        self.held += n;
        if self.held > MEMORY { stop(format!("holds frames and panels of more than {} MB; drop those it is done with", MEMORY >> 20)) } else { Ok(()) }
    }
    /// Whether one more is allowed.
    fn room(&self, at: &str, what: &'static str, id: &str) -> Res<()> {
        if id.len() > 200 { return stop(format!("{at}: an id of {} letters", id.len())); }
        let r = self.shared.hub().room(&self.me, what, id);
        r.or_else(|e| stop(format!("{at}: {e}")))
    }
    /// A search for a map that fills the picture.
    fn large(&mut self, name: &'static str, call: &'static str, said: String, id: String, on: Resource<Sheets>, view: Resource<Frame>, near: Vec<atlas::Place>, find: impl FnOnce(&[&search::Sheet], (usize, usize, &[u8]), &[search::Place], usize) -> Result<Vec<search::Place>, String> + Send + 'static) -> Res<()> {
        let sheets = self.table.get(&on)?.0.clone();
        let view = self.table.get(&view)?.0.clone();
        self.room(call, "waiting searches", &id)?;
        let mut h = self.call(call, || said);
        let bad = near.len() > 16 || near.iter().any(|p| p.sheet as usize >= sheets.len() || ![p.at.x, p.at.y, p.scale].iter().all(|n| n.is_finite()));
        let near: Vec<search::Place> = near.into_iter().map(Into::into).collect();
        let threads = self.shared.threads;
        h.ask(&self.me, &id, name, name == "align" && !near.is_empty(), Box::new(move || {
            if bad { return Err("`near` has more than 16 places, a sheet that is not there, or a place that cannot be".into()); }
            let gray = view.read(view.whole(), (view.at.w, view.at.h), Format::Gray8);
            find(&sheets.iter().collect::<Vec<_>>(), (view.at.w as usize, view.at.h as usize, &gray), &near, threads)
        }));
        drop(h);
        self.shared.searches.ring();
        Ok(())
    }
    fn look(&self, word: &str, known: &'static [&'static str]) -> Res<&'static str> { look(self.who(), word, known).or_else(stop) }
    fn finite(&self, at: &str, n: &[f64]) -> Res<()> { if n.iter().all(|n| n.is_finite()) { Ok(()) } else { stop(format!("{at}: a number that is infinite or none")) } }
    /// Tells authors of a drawing that nobody sees.
    fn seen_at(&self, what: &str, id: &str, at: &Area) -> bool {
        let mut h = self.shared.hub();
        let (size, r) = (h.size, h.place(at));
        if size.0 == 0 || r.inside(size) == Some(r) { return true; }
        let how = if r.inside(size).is_some() { "reaches out of" } else { "is outside" };
        h.report(&self.me.id, &format!("{what} {id}: its area {} {how} the picture", crate::overlay::area(at)));
        how != "is outside"
    }
    /// Tells authors what does not fit into a panel; once for each piece of it.
    fn fits(&mut self, p: &Panel) {
        const STILL: (u32, u32) = (16, 9);
        thread_local! { static FONTS: Option<Fonts> = Fonts::new().ok(); }
        let (size, scene) = { let h = self.shared.hub(); (h.size, h.scene()) };
        if size.0 == 0 { return; }
        let at = |i: &str| scene.pictures.get(&(self.me.id.to_string(), i.to_string()));
        for i in p.images() {
            let Some((n, file)) = at(i) else { continue };
            if self.sizes.contains_key(n) { continue; }
            let size = file.read().and_then(|b| picture::Image::decode(&b)).map(|i| (i.w, i.h)).unwrap_or_else(|e| { self.shared.hub().report(&self.me.id, &format!("panel {}: {i}: {e}", p.id)); STILL });
            self.sizes.insert(*n, size);
        }
        // One that is still on its way is taken for a photo as most are.
        let sizes = |i: &str| Some(at(i).and_then(|a| self.sizes.get(&a.0)).copied().unwrap_or(STILL));
        let slips = FONTS.with(|f| f.as_ref().and_then(|f| layout::panel(f, &scene.skin, p, size, &sizes, &Default::default()).ok()).map(|l| l.slips())).unwrap_or_default();
        for (what, text) in slips { if self.told.insert((p.id.clone(), what)) { self.shared.hub().report(&self.me.id, &format!("panel {}: {text}", p.id)); } }
    }
    fn area(&self, at: &str, a: &Area) -> Res<()> {
        self.finite(at, &[a.x, a.y, a.w, a.h].map(f64::from))?;
        if picture::sane(a) { Ok(()) } else { stop(format!("{at}: {} is no area", crate::overlay::area(a))) }
    }
}

impl PluginImports for Ctx {
    fn log(&mut self, text: String) -> Res<()> { let h = self.call("log", || text.clone()); h.note(&self.me.id, || text); Ok(()) }
    fn touch(&mut self) -> Res<bool> { Ok(self.call("touch", String::new).options.phone) }
}
impl types::Host for Ctx {}

impl capture::Host for Ctx {
    fn size(&mut self) -> Res<(f32, f32)> {
        let (w, h) = self.call("capture.size", String::new).size;
        let u = picture::unit((w, h)).max(1.0);
        Ok((w as f32 / u, h as f32 / u))
    }
    fn watch(&mut self, id: String, area: Area, every_ms: u32, min_change: f32, still_ms: u32) -> Res<Result<(), String>> {
        self.area("capture.watch", &area)?;
        self.room("capture.watch", "watches", &id)?;
        let mut h = self.call("capture.watch", || format!("{id} {} every {every_ms} ms, change {min_change}, still {still_ms} ms", crate::overlay::area(&area)));
        if !(0.0..=1.0).contains(&min_change) { drop(h); return self.noted("capture.watch", Err("`min-change` is a share from 0 to 1".into())); }
        h.watch(&self.me, &id, area, every_ms, min_change, still_ms);
        Ok(Ok(()))
    }
    fn aside(&mut self, by: f32) -> Res<()> {
        let mut h = self.call("capture.aside", || by.to_string());
        if !(0.0..=0.5).contains(&by) { h.report(&self.me.id, &format!("capture.aside: {by} is not from 0 to 0.5")); } else { h.keep_aside(by); }
        Ok(())
    }
    fn private(&mut self, areas: Vec<Area>) -> Res<()> {
        for a in &areas { self.area("capture.private", a)?; }
        self.call("capture.private", || areas.iter().map(crate::overlay::area).collect::<Vec<_>>().join(", ")).private(&self.me, areas);
        Ok(())
    }
    fn unwatch(&mut self, id: String) -> Res<()> { self.call("capture.unwatch", || id.clone()).unwatch(&self.me, &id); Ok(()) }
    fn look(&mut self, at: Area) -> Res<Option<Resource<Frame>>> {
        self.area("capture.look", &at)?;
        let (at, front, size, now, every) = { let h = self.call("capture.look", || crate::overlay::area(&at)); (h.place(&at), h.game == crate::hub::Game::Front, h.size, h.now, h.options.every_ms as u64) };
        let Some(inside) = at.inside(size).filter(|_| front) else { return Ok(None) };
        self.shared.hub().looked_at(&self.me, inside);
        // A pixel of play, because the edges of the inner area are rounded on their own.
        let near = |s: &Shot| Rect { x: s.at.x - 1, y: s.at.y - 1, w: s.at.w + 2, h: s.at.h + 2 }.holds(&at);
        let of = match self.seen.iter().rev().find(|s| near(s)) {
            Some(s) if s.of.at.holds(&inside) => s.of.clone(),
            _ => {
                let mut eye = self.shared.eye();
                match eye.last(now, &inside, every) {
                    Some(p) => p,
                    None => {
                        if self.anew.0 != now / every { self.anew = (now / every, 0); }
                        self.anew.1 += 1;
                        if self.anew.1 > ANEW {
                            drop(eye);
                            self.shared.hub().report(&self.me.id, &format!("capture.look: more than {ANEW} pictures taken anew within {every} ms; look at one area that holds them all"));
                            return Ok(None);
                        }
                        let Some(p) = eye.anew(now, inside) else { return Ok(None) };
                        p
                    }
                }
            }
        };
        // Only what it asked for: the picture may be large because another plugin looks there too.
        let of = if of.at == inside { of } else { Arc::new(of.cut(inside)) };
        self.hold(of.px.len())?;
        Ok(Some(self.table.push(Frame(Shot { of, at }))?))
    }
    fn keep(&mut self, what: Resource<Frame>) -> Res<()> {
        let shot = self.table.get(&what)?.0.clone();
        let r = self.call("capture.keep", || format!("{} x {}", shot.at.w, shot.at.h)).keep(&self.me, shot);
        self.noted("capture.keep", r).map(|_| ())
    }
    fn visit(&mut self, place: String, how: String) -> Res<()> {
        let mut h = self.call("capture.visit", || format!("{place} {how}"));
        let known = words::VISITS.iter().find(|v| **v == how);
        if known.is_none() && h.options.who == words::For::Developer { drop(h); return stop(words::unknown("visit", &how, words::VISITS)); }
        h.visit(&self.me, &place, known.unwrap_or(&"left"));
        Ok(())
    }
}

impl capture::HostFrame for Ctx {
    fn size(&mut self, f: Resource<Frame>) -> Res<(u32, u32)> { drop(self.call("frame.size", String::new)); let a = self.table.get(&f)?.0.at; Ok((a.w, a.h)) }
    fn read(&mut self, f: Resource<Frame>, part: Cut, to: (u32, u32), format: Format) -> Res<Vec<u8>> {
        drop(self.call("frame.read", || format!("{part:?} to {}x{} {format:?}", to.0, to.1)));
        let s = &self.table.get(&f)?.0;
        let inside = |at: u32, len: u32, all: u32| len > 0 && at.checked_add(len).is_some_and(|e| e <= all);
        if !inside(part.x, part.w, s.at.w) || !inside(part.y, part.h, s.at.h) { return stop(format!("frame.read: {part:?} is empty or reaches out of the frame of {} x {} pixels", s.at.w, s.at.h)); }
        if to.0 == 0 || to.1 == 0 || to.0 as u64 * to.1 as u64 * 4 > MEMORY as u64 { return stop(format!("frame.read: scaled to {} x {}", to.0, to.1)); }
        Ok(s.read(part, to, format))
    }
    fn drop(&mut self, f: Resource<Frame>) -> Res<()> { let f = self.table.delete(f)?; self.held -= f.0.of.px.len(); Ok(()) }
}

impl From<search::Place> for atlas::Place {
    fn from(p: search::Place) -> Self { atlas::Place { sheet: p.sheet, at: Point { x: p.x, y: p.y }, scale: p.scale, turn: p.turn, score: p.score, runner_up: p.runner_up } }
}
impl From<atlas::Place> for search::Place {
    fn from(p: atlas::Place) -> Self { search::Place { sheet: p.sheet, x: p.at.x, y: p.at.y, scale: p.scale, turn: p.turn, score: p.score, runner_up: p.runner_up } }
}

impl atlas::Host for Ctx {
    fn locate(&mut self, id: String, on: Resource<Sheets>, what: atlas::Patch, how: atlas::Search) -> Res<()> {
        let sheets = self.table.get(&on)?.0.clone();
        self.room("atlas.locate", "waiting searches", &id)?;
        let tries = how.turns.len() * how.scales.len();
        let mut h = self.call("atlas.locate", || format!("{id} side {}, turns {:?}, scales {:?}, near {} within {}", what.side, how.turns, how.scales, how.near.len(), how.radius));
        let n = what.side as usize * what.side as usize;
        let odd = how.turns.iter().chain(&how.scales).chain([&how.radius]).any(|n| !n.is_finite()) || how.near.iter().any(|p| !(p.at.x.is_finite() && p.at.y.is_finite())) || how.scales.iter().any(|s| *s <= 0.0) || how.radius < 0.0;
        let bad = if n == 0 || what.gray.len() != n || what.mask.len() != n { Some(format!("a side of {} needs {n} bytes of grey and of mask, there are {} and {}", what.side, what.gray.len(), what.mask.len())) }
            else if how.turns.is_empty() || how.scales.is_empty() { Some("no `turns` or no `scales`: exactly those given are tried".into()) }
            else if what.side > 512 || tries > 1000 || how.near.len() > 16 { Some(format!("a side of {}, {tries} turns and scales, {} `near`: at most 512, 1000 and 16", what.side, how.near.len())) }
            else if odd { Some("a turn, scale, radius or place that cannot be".into()) }
            else if how.near.iter().any(|p| p.sheet as usize >= sheets.len()) { Some("`near` names a sheet that is not there".into()) }
            else { None };
        let near = !how.near.is_empty();
        // Near a place there is little to do, and beside a game that uses all cores a new thread may wait longer than all of it takes.
        let threads = if near { 1 } else { self.shared.threads };
        let what = search::Patch { side: what.side, gray: what.gray, mask: what.mask };
        let how = search::Search { turns: how.turns, scales: how.scales, near: how.near.into_iter().map(Into::into).collect(), radius: how.radius };
        h.ask(&self.me, &id, if near { "locate near" } else { "locate everywhere" }, near, Box::new(move || match bad { Some(b) => Err(b), None => Ok(search::locate(&sheets.iter().collect::<Vec<_>>(), &what, &how, threads)) }));
        drop(h);
        self.shared.searches.ring();
        Ok(())
    }
    fn align(&mut self, id: String, on: Resource<Sheets>, view: Resource<Frame>, near: Vec<atlas::Place>) -> Res<()> {
        let said = format!("{id} near {}", near.len());
        self.large("align", "atlas.align", said, id, on, view, near, |on, view, near, threads| Ok(search::align(on, view, near, threads)))
    }
    fn survey(&mut self, id: String, on: Resource<Sheets>, view: Resource<Frame>, near: Vec<atlas::Place>, least: f64, most: f64) -> Res<()> {
        let said = format!("{id} near {} from {least} to {most}", near.len());
        self.large("survey", "atlas.survey", said, id, on, view, near, move |on, view, near, threads| {
            if !(least > 0.0 && most >= least && most <= least * 100.0) { return Err("`least` is above 0, `most` is no less and at most 100 times that".into()); }
            Ok(search::survey(on, view, near, (least, most), threads))
        })
    }
    fn places(&mut self, id: String) -> Res<Result<Vec<atlas::Place>, String>> {
        let r = self.call("atlas.places", || id.clone()).answer(&self.me, &id);
        self.noted("atlas.places", r.map(|p| p.into_iter().map(Into::into).collect()))
    }
}
impl atlas::HostSheets for Ctx {
    fn open(&mut self, files: Vec<String>) -> Res<Result<Resource<Sheets>, String>> {
        drop(self.call("sheets.open", || files.join(", ")));
        let t = Instant::now();
        // All are asked for before the first is read, so that all that are missing come.
        let read = |all: &[String]| -> Vec<_> { let mut h = self.shared.hub(); all.iter().map(|f| h.ask_file(&self.me.id, f)).collect() };
        let bad = std::sync::Mutex::new(std::collections::BTreeSet::new());
        let all = sheets::open(&files, read, &|f| { bad.lock().unwrap_or_else(|e| e.into_inner()).insert(f.to_string()); });
        {
            let mut h = self.shared.hub();
            h.worked(&self.me, "open sheets", t.elapsed().as_secs_f64() * 1000.0);
            for f in bad.into_inner().unwrap_or_else(|e| e.into_inner()) { h.spoilt(&self.me.id, &f); }
        }
        self.shared.bell.ring();
        let all = match all { Ok(a) => a, Err(e) => return self.noted("sheets.open", Err(e)) };
        self.sheets += bytes(&all);
        if self.sheets > SHEETS { return stop(format!("sheets.open: holds sheets of more than {} MB; drop those not needed now", SHEETS >> 20)); }
        Ok(Ok(self.table.push(Sheets(Arc::new(all)))?))
    }
    fn drop(&mut self, s: Resource<Sheets>) -> Res<()> { let s = self.table.delete(s)?; self.sheets -= bytes(&s.0); Ok(()) }
}

impl facts::Host for Ctx {
    fn publish(&mut self, name: String, payload: Option<String>, keep: bool) -> Res<Result<(), String>> {
        let mut h = self.call("facts.publish", || format!("{name} {}{}", payload.as_deref().unwrap_or("taken back"), if keep { ", kept" } else { "" }));
        let Some(gives) = h.slot(&self.me).map(|s| s.manifest.gives.clone()) else { return stop("was replaced".into()) };
        if !gives.contains(&name) { return stop(format!("facts.publish: \"{name}\" is not under `gives` in plugin.toml")); }
        let r = if payload.as_ref().is_some_and(|p| p.len() > PAYLOAD) { Err(format!("\"{name}\": more than {} KB; large data go into a file", PAYLOAD >> 10)) } else { h.publish(&self.me.id, &name, payload, keep) };
        drop(h);
        self.shared.bell.ring();
        self.noted("facts.publish", r)
    }
    fn read(&mut self, name: String) -> Res<Option<facts::Fact>> {
        let there = self.shared.hub().facts.contains_key(&name);
        let mut h = self.call("facts.read", || format!("{name}{}", if there { "" } else { ": there is none" }));
        let Some(may) = h.slot(&self.me).map(|s| s.manifest.reads().any(|n| *n == name)) else { return stop("was replaced".into()) };
        if !may { return stop(format!("facts.read: \"{name}\" is not under `needs` or `uses` in plugin.toml")); }
        Ok(h.facts.get(&name).map(|f| facts::Fact { payload: f.payload.clone(), at_ms: f.at }))
    }
}

impl drawing::Host for Ctx {
    fn hide(&mut self, id: String) -> Res<()> { self.call("overlay.hide", || id.clone()).hide(&self.me, &id); self.shared.bell.ring(); Ok(()) }
    fn view(&mut self, id: String, chart: String, on: Area, round: bool, origin: Point, scale: f64, turn: f32) -> Res<()> {
        self.area("overlay.view", &on)?;
        self.finite("overlay.view", &[origin.x, origin.y, scale, turn as f64])?;
        if scale <= 0.0 { return stop(format!("overlay.view: a scale of {scale}")); }
        self.room("overlay.view", "views", &id)?;
        self.seen_at("view", &id, &on);
        let on = self.shared.hub().inward(&on);
        let v = View { chart, on, round, origin, scale, turn };
        self.call("overlay.view", || format!("{id} of {} on {}: {:.1} {:.1}, scale {scale:.2}, turn {turn:.1}", v.chart, crate::overlay::area(&v.on), origin.x, origin.y)).view(&self.me, &id, Some(v));
        self.shared.bell.ring();
        Ok(())
    }
    fn end_view(&mut self, id: String) -> Res<()> { self.call("overlay.end-view", || id.clone()).view(&self.me, &id, None); self.shared.bell.ring(); Ok(()) }
    fn marks(&mut self, id: String, chart: String, path: bool, items: Vec<drawing::Mark>) -> Res<()> {
        self.room("overlay.marks", "lists of marks", &id)?;
        if items.len() > 10_000 { return stop(format!("overlay.marks: {} marks in one list", items.len())); }
        let mut all = Vec::with_capacity(items.len());
        for m in items {
            self.finite("overlay.marks", &[m.at.x, m.at.y])?;
            all.push(Mark { x: m.at.x, y: m.at.y, look: self.look(&m.look, words::MARKS)?, image: m.image });
        }
        self.call("overlay.marks", || format!("{id} on {chart}{}: {} marks", if path { " with a path" } else { "" }, all.len())).marks(&self.me, &id, Marks { chart, path, items: all, veil: None });
        self.shared.bell.ring();
        Ok(())
    }
    fn veil(&mut self, id: String, chart: String, at: Point, cell: f64, wide: u32, cells: Vec<u8>) -> Res<()> {
        let id = format!("{}{id}", crate::overlay::VEIL);
        self.room("overlay.veil", "lists of marks", &id)?;
        self.finite("overlay.veil", &[at.x, at.y, cell])?;
        if cells.len() > 1 << 20 { return stop(format!("overlay.veil: {} cells", cells.len())); }
        if !cells.is_empty() && (cell <= 0.0 || wide == 0 || cells.len() % wide as usize != 0) { return stop(format!("overlay.veil: {} cells of {cell} in rows of {wide}", cells.len())); }
        let veil = cells.iter().any(|c| *c > 0).then(|| Veil { x: at.x, y: at.y, cell, wide: wide as usize, cells });
        self.call("overlay.veil", || format!("on {chart}: {}", veil.as_ref().map_or(0, |v| v.cells.len()))).marks(&self.me, &id, Marks { chart, path: false, items: vec![], veil });
        self.shared.bell.ring();
        Ok(())
    }
}
impl drawing::HostPanel for Ctx {
    fn new(&mut self, id: String, at: Area, movable: bool) -> Res<Resource<Panel>> {
        self.area("panel", &at)?;
        drop(self.call("panel", || id.clone()));
        Ok(self.table.push(Panel { id, at, movable, pieces: vec![] })?)
    }
    fn row(&mut self, p: Resource<Panel>, look: String) -> Res<()> { let l = self.look(&look, words::BOXES)?; self.piece(&p, Piece::Row(l)) }
    fn column(&mut self, p: Resource<Panel>, look: String) -> Res<()> { let l = self.look(&look, words::BOXES)?; self.piece(&p, Piece::Column(l)) }
    fn end(&mut self, p: Resource<Panel>) -> Res<()> {
        if self.table.get(&p)?.open() == 0 { return stop("panel.end: no row or column is open".into()); }
        self.piece(&p, Piece::End)
    }
    fn text(&mut self, p: Resource<Panel>, text: String, look: String) -> Res<()> { let l = self.look(&look, words::TEXTS)?; self.piece(&p, Piece::Text(text, l)) }
    fn image(&mut self, p: Resource<Panel>, file: String, look: String) -> Res<()> { let l = self.look(&look, words::IMAGES)?; self.piece(&p, Piece::Image(file, l)) }
    fn arrow(&mut self, p: Resource<Panel>, turn: f32, look: String) -> Res<()> {
        self.finite("panel.arrow", &[turn as f64])?;
        let l = self.look(&look, words::ARROWS)?;
        self.piece(&p, Piece::Arrow(turn, l))
    }
    fn key(&mut self, p: Resource<Panel>, id: String) -> Res<()> {
        let Some(keys) = self.shared.hub().slot(&self.me).map(|s| s.manifest.key.clone()) else { return stop("was replaced".into()) };
        let Some(k) = keys.iter().find(|k| k.id == id) else { return stop(format!("panel.key: {}", words::unknown("key", &id, &keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>()))) };
        self.piece(&p, Piece::Key(id, k.default.clone()))
    }
    fn outline(&mut self, p: Resource<Panel>, look: String) -> Res<()> { let l = self.look(&look, words::OUTLINES)?; self.piece(&p, Piece::Outline(l)) }
    fn said(&mut self, p: Resource<Panel>, place: String, most: u8, more: u8) -> Res<()> { self.piece(&p, Piece::Said(place, most, more)) }
    fn show(&mut self, p: Resource<Panel>) -> Res<()> {
        let own = self.table.get_mut(&p)?;
        let open = own.open();
        for _ in 0..open { own.pieces.push(Piece::End); }
        let panel = own.clone();
        self.hold(open * weight(&Piece::End))?;
        self.room("panel.show", "panels", &panel.id)?;
        let panel = Arc::new(panel);
        self.call("panel.show", || panel.to_string()).show(&self.me.id, panel.clone());
        self.shared.bell.ring();
        if self.who() == For::Developer && self.seen_at("panel", &panel.id, &panel.at) { self.fits(&panel); }
        Ok(())
    }
    fn drop(&mut self, p: Resource<Panel>) -> Res<()> { let p = self.table.delete(p)?; self.held -= p.pieces.iter().map(weight).sum::<usize>(); Ok(()) }
}

impl page::Host for Ctx {
    fn show(&mut self, form: String, payload: String) -> Res<Result<(), String>> {
        let mut h = self.call("page.show", || format!("{form} {payload}"));
        if h.options.who == For::Developer && !words::FORMS.contains(&form.as_str()) { return stop(format!("page.show: {}", words::unknown("page form", &form, words::FORMS))); }
        let r = if payload.len() > PAYLOAD { Err(format!("more than {} KB", PAYLOAD >> 10)) } else { words::page(&form, &payload) };
        if r.is_ok() && let Some(s) = h.slot(&self.me) { s.pages.insert(form, payload); }
        drop(h);
        self.noted("page.show", r)
    }
}

impl store::Host for Ctx {
    fn get(&mut self, key: String) -> Res<Option<Vec<u8>>> { Ok(self.call("store.get", || key.clone()).slot(&self.me).and_then(|s| s.store.get(&key).cloned())) }
    fn set(&mut self, key: String, value: Option<Vec<u8>>) -> Res<Result<(), String>> {
        let mut h = self.call("store.set", || format!("{key} {:?} bytes", value.as_ref().map(|v| v.len())));
        let r = h.slot(&self.me).map_or(Ok(()), |s| s.store.set(&key, value.as_deref()));
        if r.is_ok() { h.note_unwritten(); h.made(&self.me.id, &key); }
        drop(h);
        self.noted("store.set", r)
    }
    fn file(&mut self, name: String) -> Res<Result<Vec<u8>, String>> {
        let at = self.call("store.file", || name.clone()).ask_file(&self.me.id, &name);
        self.shared.bell.ring();
        // Nothing is wrong: it has to be fetched first.
        if let Err(Miss::Coming(why, _)) = at { self.shared.hub().note(&self.me.id, || format!("waits: {why}")); return Ok(Err(why)); }
        self.noted("store.file", at.map_err(Miss::why).and_then(|a| a.read()))
    }
    fn prepare(&mut self, names: Vec<String>) -> Res<()> {
        if names.len() > 2000 { return stop(format!("store.prepare: {} names at a time", names.len())); }
        let mut h = self.call("store.prepare", || names.join(", "));
        for n in &names { match h.ask_file(&self.me.id, n) {
            Err(Miss::Nowhere(e)) => h.report(&self.me.id, &format!("store.prepare: {e}")),
            _ => {}
        } }
        drop(h);
        self.shared.bell.ring();
        Ok(())
    }
    fn spoilt(&mut self, name: String) -> Res<()> {
        self.call("store.spoilt", || name.clone()).spoilt(&self.me.id, &name);
        self.shared.bell.ring();
        Ok(())
    }
}

impl keeping::Host for Ctx {
    fn mark(&mut self, all: Vec<keeping::Step>) -> Res<Result<(), String>> {
        let mut h = self.call("keeping.mark", || all.iter().map(|m| format!("{} {} {}", m.place, m.state, m.grounds)).collect::<Vec<_>>().join(", "));
        let (who, id) = (h.options.who, &self.me.id);
        for m in &all {
            for (what, word, known) in [("state", &m.state, words::STATES), ("grounds", &m.grounds, words::GROUNDS)] {
                if !known.contains(&word.as_str()) { if who == For::Developer { drop(h); return stop(words::unknown(what, word, known)); } return Ok(Err(words::unknown(what, word, known))); }
            }
        }
        if !h.slot(&self.me).is_some_and(|s| s.manifest.gives.iter().any(|g| g == "collected@1")) { drop(h); return self.noted("keeping.mark", Err("only the plugin that gives collected@1 keeps the record".into())); }
        // What becomes of a place is the first that is asked when a record is not as the player knows it.
        for m in all.iter().take(20) { h.note(id, || format!("{} {}, {}", crate::journal::own(&m.place), m.state, m.grounds)); }
        if all.len() > 20 { h.note(id, || format!("and {} more", all.len() - 20)); }
        let r = h.records.mark(all.iter().map(|m| (m.place.clone(), (m.state.clone(), m.at, m.grounds.clone()))).collect());
        if r.is_ok() { for m in &all { if m.state == "later" && m.grounds == "player" { h.track_later(&m.place); } } }
        if r.is_ok() { h.note_unwritten(); }
        // The file itself is his: what came of it is all that can be told.
        if r.is_ok() && all.iter().any(|m| m.grounds == "file") { h.told_record(); }
        drop(h);
        self.noted("keeping.mark", r)
    }
    fn all(&mut self) -> Res<String> { Ok(self.call("keeping.all", String::new).records.all().to_string()) }
    fn account(&mut self, seen: String) -> Res<()> {
        // What it says is nobody's business, so it is not in the trace either.
        self.call("keeping.account", String::new).plays(&seen);
        self.shared.bell.ring();
        Ok(())
    }
}

impl timer::Host for Ctx {
    fn after(&mut self, id: String, ms: u32) -> Res<()> { self.room("timer.after", "timers", &id)?; self.call("timer.after", || format!("{id} {ms} ms")).after(&self.me, &id, ms); self.shared.bell.ring(); Ok(()) }
    fn cancel(&mut self, id: String) -> Res<()> { self.call("timer.cancel", || id.clone()).cancel(&self.me, &id); Ok(()) }
}
