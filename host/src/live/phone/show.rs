//! The overlay's own thread on a phone. What is shown is painted here into pictures; Android puts them on the screen, turns the arrows
//! and slides the maps by itself in between. In the place of keys there are things to touch.

use super::Sight;
use crate::draw::canvas::Spot;
use crate::draw::layout::Item;
use crate::draw::paint::Painter;
use crate::host::{Common, Shared};
use crate::hub::Game;
use crate::java::{Arg, side};
use crate::motion::{Glide, Key, Seen, Under, alike, before, other, pace, short, wide};
use crate::overlay::{Marks, Own, Panel, Piece, Scene, View, same};
use crate::picture::{self, Rect};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::{Duration, Instant};

pub struct Options { pub keys: bool }

/// What the player has touched.
pub enum Touch { /// A key of a plugin, or with an empty name one of the host.
    Key(String, String), Down(f32, f32), Move(f32, f32), Up }
static TOUCHED: Mutex<Vec<Touch>> = Mutex::new(vec![]);
type Ring = Box<dyn Fn() + Send>;
static RING: Mutex<Option<Ring>> = Mutex::new(None);
/// From Java, on any thread.
pub fn touched(t: Touch) {
    TOUCHED.lock().unwrap_or_else(|e| e.into_inner()).push(t);
    again();
}
/// Something that is no part of the scene has changed: it is looked at anew.
pub fn again() { if let Some(r) = &*RING.lock().unwrap_or_else(|e| e.into_inner()) { r(); } }

/// After something in Android has failed.
const AGAIN: Duration = Duration::from_secs(2);
type Result<T> = std::result::Result<T, String>;

enum What { Panel { seen: Arc<Panel>, own: Own, pushed: (f32, f32), needles: Vec<Glide<1>> }, View { seen: Seen, shown: Glide<3> } }
struct Pane { under: Under, drawn: Rect, /// What can be touched on it.
    keys: Vec<(Rect, String)>, what: What }
struct Held { key: Key, from: (f32, f32), own: Own, drawn: Rect }

struct Panes { /// Whose host shows them.
    whose: String, painter: Painter, all: BTreeMap<Key, Pane>, moving: bool, held: Option<Held>, worked: bool }

fn name(whose: &str, k: &Key) -> String { format!("{whose}/{}/{}/{}", k.panel as u8, k.plugin, k.id) }
/// A plugin as Android knows it and says it again when a key is touched: with its host, whose id has no stroke.
fn full(whose: &str, plugin: &str) -> String { format!("{whose}/{plugin}") }
fn ms(secs: f64) -> Arg<'static> { Arg::I((secs * 1000.0) as i32) }

/// What one host shows.
#[derive(Default)]
struct Layer { panes: Option<Panes>, scene: Option<Scene>, shown: Option<(u64, (u32, u32), bool, Vec<Rect>)>, failed: Option<Instant>, /// How large the game's picture was when something of it could be seen and that was written down last.
    seen: Option<(u32, u32)> }
impl Layer {
    /// For the log: whether he can see something of it.
    fn note(&mut self, s: &Shared) {
        let now = self.shown.as_ref().map(|s| s.1).filter(|_| self.panes.as_ref().is_some_and(|p| !p.all.is_empty()));
        if std::mem::replace(&mut self.seen, now) == now { return; }
        s.hub().note(&s.whose, || match (now, &self.scene) { (Some(g), Some(c)) => format!("the overlay is shown on {} x {}: {} panels, {} on the map", g.0, g.1, c.panels.len(), c.views.len()), _ => "the overlay is hidden".into() });
    }
    fn drawn(&self) -> impl Iterator<Item = Rect> { self.panes.iter().flat_map(|p| p.all.values()).map(|p| p.drawn) }
    fn clear(&mut self) { if let Some(p) = self.panes.take() { for k in p.all.keys() { let _ = side::<()>("drop", &[Arg::S(&name(&p.whose, k))]); } } self.shown = None; }
    /// `reads`: where a plugin of any host reads.
    fn update(&mut self, s: &Shared, game: (u32, u32), moving: bool, reads: &[Rect]) {
        let Some(scene) = &self.scene else { return };
        let is = Some((scene.serial, game, moving, reads.to_vec()));
        if self.shown == is || self.failed.is_some_and(|f| f.elapsed() < AGAIN) { return; }
        let t = Instant::now();
        let panes = &mut self.panes;
        let done = (|| {
            let p = match panes { Some(p) => p, None if scene.panels.is_empty() && scene.marks.is_empty() => return Ok(false), none => none.insert(Panes { whose: s.whose.clone(), painter: Painter::new()?, all: BTreeMap::new(), moving, held: None, worked: false }) };
            p.moving = moving;
            p.update(scene, game, reads)
        })();
        match done {
            Ok(worked) => { if worked { s.painted(t.elapsed().as_secs_f64() * 1000.0); } self.failed = None; self.shown = is; }
            Err(e) => { s.hub().report("", &format!("the overlay: {e}")); self.clear(); self.failed = Some(Instant::now()); }
        }
    }
}

pub fn run(common: &Common, over: &AtomicBool, sight: &Arc<Sight>, how: Options) {
    let again = common.clone();
    *RING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(move || again.show().ring()));
    let mut layers: BTreeMap<String, Layer> = BTreeMap::new();
    let (mut moving, mut buttons, mut spots) = (false, None, String::new());
    while !over.load(Relaxed) {
        common.show().wait(layers.values().any(|l| l.failed.is_some()).then_some(AGAIN));
        let all = common.all();
        for t in std::mem::take(&mut *TOUCHED.lock().unwrap_or_else(|e| e.into_inner())) {
            match t {
                Touch::Key(p, k) if p.is_empty() => if k == "moves" { moving = !moving; } else { for s in &all { s.hub().own_key(&k); s.bell.ring(); } },
                Touch::Key(p, k) => {
                    let Some((s, p)) = p.split_once('/').and_then(|(w, p)| Some((all.iter().find(|s| s.whose == w)?, p))) else { continue };
                    let r = s.hub().key(p, &k);
                    if let Err(e) = r { s.hub().report(p, &e); }
                    s.bell.ring();
                }
                Touch::Down(x, y) => { for l in layers.values_mut().rev() { if l.panes.as_mut().is_some_and(|p| { p.touched(Touch::Down(x, y)); p.held.is_some() }) { break; } } }
                t => {
                    let Some((w, p)) = layers.iter_mut().find_map(|(w, l)| Some((w, l.panes.as_mut().filter(|p| p.held.is_some())?))) else { continue };
                    let (Some((k, own)), Some(s)) = (p.touched(t), all.iter().find(|s| s.whose == *w)) else { continue };
                    let r = s.hub().put(&k.plugin, &k.id, Some(own));
                    if let Err(e) = r { s.hub().report(&k.plugin, &e); }
                }
            }
        }
        // Where plugins read is known only while they are awake; it changes with what is on the screen.
        let (mut front, mut keys, mut reads, mut logs, mut stands, mut walks) = (false, vec![], vec![], false, false, false);
        for w in layers.keys().filter(|w| !all.iter().any(|s| s.whose == **w)).cloned().collect::<Vec<_>>() { if let Some(mut l) = layers.remove(&w) { l.clear(); } }
        for s in &all {
            let mut h = s.hub();
            h.whole = sight.sees_us();
            front = h.game == Game::Front;
            let l = layers.entry(s.whose.clone()).or_default();
            if l.scene.as_ref().is_none_or(|s| s.serial != h.drawn) { l.scene = Some(h.scene()); }
            if how.keys && front { keys.extend(h.touches().into_iter().map(|(p, id, n)| json!({ "plugin": full(&s.whose, &p), "id": id, "name": n }))); }
            if sight.sees_us() { reads.extend(h.reads()); }
            (logs, stands, walks) = (logs || h.logs(), stands || h.follows(), walks || h.walk().is_some());
        }
        moving &= front;
        let now = json!({ "keys": keys, "moving": moving, "notes": logs, "stands": stands, "walks": walks }).to_string();
        if buttons.as_ref() != Some(&(now.clone(), front)) { let _ = side::<()>("buttons", &[Arg::S(&now), Arg::Z(front)]); buttons = Some((now, front)); }
        match sight.game() {
            Some((_, game)) => for s in &all { if let Some(l) = layers.get_mut(&s.whose) { l.update(s, (game.w, game.h), moving, &reads); } },
            None => layers.values_mut().for_each(Layer::clear),
        }
        for s in &all { if let Some(l) = layers.get_mut(&s.whose) { l.note(s); } }
        let new = json!(layers.values().filter_map(|l| l.panes.as_ref()).flat_map(Panes::spots).collect::<Vec<_>>()).to_string();
        if spots != new { let _ = side::<()>("spots", &[Arg::S(&new)]); spots = new; }
        // What any of them has drawn is in the pictures that the others read.
        let drawn: Vec<Rect> = if sight.sees_us() { layers.values().flat_map(Layer::drawn).collect() } else { vec![] };
        for s in &all { s.hub().ours = drawn.clone(); }
    }
    *RING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let _ = side::<()>("clear", &[]);
    let _ = side::<()>("buttons", &[Arg::S(r#"{"keys":[],"moving":false}"#), Arg::Z(false)]);
}

impl Panes {
    /// Shows this scene and nothing else. `reads`: where nothing may be drawn. Whether something had to be painted.
    fn update(&mut self, scene: &Scene, size: (u32, u32), reads: &[Rect]) -> Result<bool> {
        self.worked = false;
        let new = self.painter.take(scene, size);
        let under = Under { skin: Arc::as_ptr(&scene.skin) as usize, size, moving: false };
        let mut keep = BTreeSet::new();
        for (plugin, id, v) in &scene.views {
            let key = Key { panel: false, plugin: plugin.clone(), id: id.clone() };
            if reads.iter().any(|r| r.meets(&picture::place(&v.on, size))) { continue; }
            if self.view(&key, scene, v, &under, &new)? { keep.insert(key); }
        }
        for (plugin, p) in &scene.panels {
            let key = Key { panel: true, plugin: plugin.clone(), id: p.id.clone() };
            if self.panel(&key, scene, p, &Under { moving: self.moving && scene.moves(plugin, p), ..under.clone() }, &new, reads)? { keep.insert(key); }
        }
        for k in self.all.extract_if(.., |k, _| !keep.contains(k)).map(|p| p.0) { side::<()>("drop", &[Arg::S(&name(&self.whose, &k))])?; }
        self.held.take_if(|h| !self.all.contains_key(&h.key));
        Ok(self.worked)
    }
    /// What can be touched, and where.
    fn spots(&self) -> Vec<serde_json::Value> {
        if self.moving { return vec![]; }
        self.all.iter().flat_map(|(k, p)| p.keys.iter().map(|(r, id)| json!({ "plugin": full(&self.whose, &k.plugin), "id": id, "at": [r.x, r.y, r.w, r.h] }))).collect()
    }

    /// False: there is nothing to see, or it would lie where something is read.
    fn panel(&mut self, key: &Key, scene: &Scene, p: &Arc<Panel>, under: &Under, new: &BTreeSet<(String, String)>, reads: &[Rect]) -> Result<bool> {
        let (now, own, called) = (Instant::now(), scene.own(&key.plugin, p), name(&self.whose, key));
        if !other(new, &key.plugin, p.images()) && let Some(pane) = self.all.get_mut(key) && pane.under == *under && let What::Panel { seen, own: o, needles, .. } = &mut pane.what && *o == own && alike(seen, p) {
            if reads.iter().any(|r| r.meets(&pane.drawn)) { return Ok(false); }
            let turns = p.pieces.iter().filter_map(|p| match p { Piece::Arrow(t, _) => Some(*t as f64), _ => None });
            for (i, (n, t)) in needles.iter_mut().zip(turns).enumerate() { turn(&called, i, n, t, now)?; }
            *seen = p.clone();
            return Ok(true);
        }
        let laid = self.painter.lay(&key.plugin, p, under.size, &own)?;
        let drawn = wide(&laid.all());
        if drawn.w == 0 || drawn.h == 0 || reads.iter().any(|r| r.meets(&drawn)) { return Ok(false); }
        let painter = &self.painter;
        let sheet = painter.easel.sheet(drawn.w, drawn.h, (drawn.x, drawn.y), |to| {
            painter.panel(to, &key.plugin, &laid, own.shade, false)?;
            if under.moving { painter.hold(to, &laid.all(), laid.k) } else { Ok(()) }
        })?;
        side::<()>("panel", &[Arg::S(&called), Arg::O(Some(&sheet.0)), Arg::I(drawn.x), Arg::I(drawn.y)])?;
        let arrows = laid.items.iter().filter_map(|i| match i { Item::Arrow { at, turn } => Some((*at, *turn as f64)), _ => None });
        let old = match self.all.get_mut(key).map(|p| &mut p.what) { Some(What::Panel { needles, .. }) => std::mem::take(needles), _ => vec![] };
        let mut old = old.into_iter();
        let mut needles = vec![];
        for (i, (at, to)) in arrows.enumerate() {
            let side_ = at.w.ceil().max(1.0) as u32;
            let sheet = painter.easel.sheet(side_, side_, (0, 0), |c| painter.arrow(c, &Spot { x: 0.0, y: 0.0, w: side_ as f32, h: side_ as f32 }, 0.0, laid.free))?;
            side::<()>("needle", &[Arg::S(&called), Arg::I(i as i32), Arg::O(Some(&sheet.0)), Arg::F(at.x - drawn.x as f32), Arg::F(at.y - drawn.y as f32)])?;
            let mut n = old.next().unwrap_or_else(|| Glide::rest([to], now));
            let from = n.at(now)[0] as f32;
            side::<()>("turn", &[Arg::S(&called), Arg::I(i as i32), Arg::F(from), Arg::F(from), Arg::I(0)])?;
            turn(&called, i, &mut n, to, now)?;
            needles.push(n);
        }
        side::<()>("needles", &[Arg::S(&called), Arg::I(needles.len() as i32)])?;
        // What a key says and the key itself lie on each other; the finger may be a little beside them.
        let ids = p.pieces.iter().filter_map(|p| match p { Piece::Key(id, _) => Some(id.clone()), _ => None });
        let keys = laid.items.iter().filter_map(|i| match i { Item::Key { at } => Some(wide(&at.less(-6.0 * laid.k))), _ => None }).zip(ids).collect();
        self.all.insert(key.clone(), Pane { under: under.clone(), drawn, keys, what: What::Panel { seen: p.clone(), own, pushed: laid.pushed, needles } });
        self.worked = true;
        Ok(true)
    }

    fn view(&mut self, key: &Key, scene: &Scene, v: &View, under: &Under, new: &BTreeSet<(String, String)>) -> Result<bool> {
        let now = Instant::now();
        let marks: Vec<(String, Arc<Marks>)> = scene.marks.iter().filter(|m| m.2.chart == v.chart).map(|m| (m.0.clone(), m.2.clone())).collect();
        if marks.is_empty() { return Ok(false); }
        let player = scene.player.as_ref().filter(|p| p.0 == v.chart && marks.iter().any(|m| m.1.path)).map(|p| (p.1, p.2));
        let new = marks.iter().any(|m| other(new, &m.0, m.1.images()));
        let seen = Seen { view: v.clone(), marks, player };
        if !new && let Some(pane) = self.all.get(key) && pane.under == *under && let What::View { seen: s, .. } = &pane.what && s.same(&seen) { return Ok(true); }
        let on = picture::place(&v.on, under.size);
        if on.inside(under.size).is_none() { return Ok(false); }
        // So much more than can be seen is painted that nothing is missing while the map slides.
        let over = (on.w.min(on.h) as f32 * 0.15).min(64.0).round();
        let painter = &self.painter;
        let chart = painter.chart(scene, v, under.size);
        let (reach, held) = (painter.reach(&chart, over).map(|r| wide(&r)), painter.reach_held(&chart).map(|r| wide(&r)));
        if reach.is_none() && held.is_none() { return Ok(false); }
        let to = [v.origin.x, v.origin.y, v.turn as f64];
        let sheet = |r: Option<Rect>, rim: bool| r.filter(|r| r.w > 0 && r.h > 0).map(|r| painter.easel.sheet(r.w, r.h, (r.x, r.y), |c| if rim { painter.held(c, &chart) } else { painter.view(c, &chart, false) }).map(|b| (r, b))).transpose();
        let (map, rim) = (sheet(reach, false)?, sheet(held, true)?);
        // The same map, somewhat further: it slides there. Else it is simply there.
        let mut shown = Glide::rest(to, now);
        let mut slide = [0.0; 3];
        if let Some(Pane { under: u, what: What::View { seen: old, shown: s }, .. }) = self.all.get(key) {
            let (per, old) = (v.scale / picture::unit(under.size) as f64, &old.view);
            let from = s.at(now);
            let [x, y, turn] = before([from[0], from[1], short(to[2], from[2])], to, per);
            if u == under && old.chart == v.chart && old.scale == v.scale && same(&old.on, &v.on) && x.hypot(y) <= over as f64 && turn.abs() <= 45.0 {
                shown = if s.to == to { Glide { from: s.from, to: s.to, begun: s.begun, secs: s.secs } } else { Glide { from: [from[0], from[1], short(to[2], from[2])], to, begun: now, secs: pace(s.begun, now) } };
                slide = [x, y, turn];
            }
        }
        let at = |s: &Option<(Rect, _)>| s.as_ref().map_or([0, 0], |s| [s.0.x - on.x, s.0.y - on.y]);
        let (m, r) = (at(&map), at(&rim));
        side::<()>("map", &[Arg::S(&name(&self.whose, key)), Arg::Is(&[on.x, on.y, on.w as i32, on.h as i32, m[0], m[1], r[0], r[1]]), Arg::Z(v.round), Arg::O(map.as_ref().map(|m| &m.1.0)), Arg::O(rim.as_ref().map(|m| &m.1.0)), Arg::F(slide[0] as f32), Arg::F(slide[1] as f32), Arg::F(slide[2] as f32), ms(shown.left(now))])?;
        self.all.insert(key.clone(), Pane { under: under.clone(), drawn: on, keys: vec![], what: What::View { seen, shown } });
        self.worked = true;
        Ok(true)
    }

    /// The player moves a panel: which, and how it is to be now.
    fn touched(&mut self, t: Touch) -> Option<(Key, Own)> {
        if !self.moving { return None; }
        match t {
            Touch::Down(x, y) => {
                let (k, p) = self.all.iter().rev().find(|(k, p)| k.panel && p.under.moving && x >= p.drawn.x as f32 && x < p.drawn.right() as f32 && y >= p.drawn.y as f32 && y < p.drawn.bottom() as f32)?;
                let What::Panel { own, pushed, .. } = &p.what else { return None };
                let u = picture::unit(p.under.size);
                // From where it is seen, not from where it would be if there were room.
                self.held = Some(Held { key: k.clone(), from: (x, y), own: Own { x: own.x + pushed.0 / u, y: own.y + pushed.1 / u, ..*own }, drawn: p.drawn });
                None
            }
            Touch::Move(x, y) => {
                let h = self.held.as_ref()?;
                let size = self.all.get(&h.key)?.under.size;
                let u = picture::unit(size);
                // It stops at the edge, not behind it.
                let stop = |by: f32, at: i32, long: u32, most: u32| (by as i32).clamp(-at.max(0), (most as i32 - at - long as i32).max(0)) as f32 / u;
                Some((h.key.clone(), Own { x: h.own.x + stop(x - h.from.0, h.drawn.x, h.drawn.w, size.0), y: h.own.y + stop(y - h.from.1, h.drawn.y, h.drawn.h, size.1), ..h.own }))
            }
            _ => { self.held = None; None }
        }
    }
}

fn turn(called: &str, i: usize, n: &mut Glide<1>, to: f64, now: Instant) -> Result<()> {
    let from = n.at(now)[0].rem_euclid(360.0);
    let to = short(from, to);
    if (short(n.to[0], to) - n.to[0]).abs() < 0.05 { return Ok(()); }
    let secs = pace(n.begun, now);
    *n = Glide { from: [from], to: [to], begun: now, secs };
    side("turn", &[Arg::S(called), Arg::I(i as i32), Arg::F(from as f32), Arg::F(to as f32), ms(secs)])
}
