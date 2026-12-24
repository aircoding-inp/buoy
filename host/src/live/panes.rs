//! The overlay itself: one window for each panel and each view with marks, put together by Windows from pieces that the
//! processor has painted. Every window lets clicks through and never takes the focus. Painted is only what has changed;
//! arrows turn and maps slide by themselves in between.

use super::{Number, Sight};
use crate::draw::layout::{Item, Spot};
use crate::draw::paint::{Context, Painter};
use crate::overlay::{Mark, Marks, Own, Panel, Piece, Scene, View, same};
use crate::picture::{self, Rect};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct2D::Common::*, Direct2D::D2D1_ANTIALIAS_MODE_ALIASED, DirectComposition::*, Dxgi::Common::*};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};
use windows_numerics::Matrix3x2;

/// Views first: they lie below the panels.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key { panel: bool, pub plugin: String, pub id: String }

/// What the player does with a panel while panels can be moved; places are those of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouse { Down(i32, i32), Move(i32, i32), Up, /// In steps of the wheel.
    Size(f32), Shade(f32), Back }

thread_local! { static MOUSE: RefCell<Vec<(Number, Mouse)>> = const { RefCell::new(vec![]) }; }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let tell = |what| MOUSE.with(|q| if let Ok(mut q) = q.try_borrow_mut() { q.push((h.0 as Number, what)); });
    // SAFETY: plain calls, with what Windows has just given.
    unsafe {
        let point = || { let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 }; let _ = windows::Win32::Graphics::Gdi::ClientToScreen(h, &mut p); p };
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN => { SetCapture(h); let p = point(); tell(Mouse::Down(p.x, p.y)); }
            WM_MOUSEMOVE => { let p = point(); tell(Mouse::Move(p.x, p.y)); }
            WM_LBUTTONUP => { let _ = ReleaseCapture(); tell(Mouse::Up); }
            WM_MOUSEWHEEL => { let n = (w.0 >> 16) as i16 as f32 / WHEEL_DELTA as f32; tell(if w.0 & 4 != 0 { Mouse::Shade(n) } else { Mouse::Size(n) }); }
            WM_RBUTTONUP => tell(Mouse::Back),
            WM_SETCURSOR => { SetCursor(LoadCursorW(None, IDC_SIZEALL).ok()); return LRESULT(1); }
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

/// How long a slide may take, in seconds: as long as the last one was ago, so that it ends when the next begins.
fn pace(last: Instant, now: Instant) -> f64 { (now - last).as_secs_f64().clamp(0.03, 0.3) }

/// Numbers on their way to others.
struct Glide<const N: usize> { from: [f64; N], to: [f64; N], begun: Instant, secs: f64 }

impl<const N: usize> Glide<N> {
    fn rest(at: [f64; N], now: Instant) -> Self { Glide { from: at, to: at, begun: now, secs: 0.0 } }
    fn at(&self, now: Instant) -> [f64; N] {
        let part = if self.secs > 0.0 { ((now - self.begun).as_secs_f64() / self.secs).min(1.0) } else { 1.0 };
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * part)
    }
    /// How many seconds it still takes.
    fn left(&self, now: Instant) -> f64 { (self.secs - (now - self.begun).as_secs_f64()).max(0.0) }
}
/// The same direction as `to`, the short way from `from`.
fn short(from: f64, to: f64) -> f64 { from + (to - from + 180.0).rem_euclid(360.0) - 180.0 }

/// On which what is painted depends, apart from the scene.
#[derive(Clone, PartialEq)]
struct Under { skin: usize, size: (u32, u32), moving: bool }

struct Pane {
    sight: Arc<Sight>,
    hwnd: HWND,
    _target: IDCompositionTarget,
    root: IDCompositionVisual2,
    /// What is painted lies on this one.
    visual: IDCompositionVisual2,
    /// Of the window on the screen.
    at: Rect,
    /// Of the window, and of what can be seen in it, in the game's picture.
    room: Rect,
    drawn: Rect,
    under: Option<Under>,
    what: What,
}
enum What { Panel(PanelPane), View(ViewPane) }

struct PanelPane { seen: Arc<Panel>, own: Own, /// As in `Laid`.
    pushed: (f32, f32), surface: Option<(IDCompositionSurface, (u32, u32))>, needles: Vec<Needle> }
struct Needle { visual: IDCompositionVisual2, rotate: IDCompositionRotateTransform, side: u32, turn: Glide<1> }

/// `part`: what of the surface is painted; `shown`: the view's origin and turn on their way.
struct ViewPane { seen: Seen, rotate: IDCompositionRotateTransform, surface: Option<(IDCompositionVirtualSurface, (u32, u32))>, part: Option<RECT>, shown: Glide<3>, rim: Rim }
/// The marks held at the view's rim. They turn with the map, but do not slide with it.
struct Rim { visual: IDCompositionVisual2, rotate: IDCompositionRotateTransform, surface: Option<(IDCompositionSurface, (u32, u32))>, seen: Vec<(String, Mark, f32, f32)> }
#[derive(Clone)]
struct Seen { view: View, marks: Vec<(String, Arc<Marks>)>, player: Option<(f64, f64)> }

/// The panel the player is moving: its window, where the mouse took it, and how it was then.
struct Held { of: Number, from: (i32, i32), own: Own, drawn: Rect }

pub struct Panes { painter: Painter, device: IDCompositionDesktopDevice, sight: Arc<Sight>, all: BTreeMap<Key, Pane>, moving: bool, held: Option<Held>, /// Something was painted in this update.
    worked: bool }

impl Drop for Pane {
    fn drop(&mut self) {
        // SAFETY: our own window, of this thread.
        unsafe { let _ = DestroyWindow(self.hwnd); }
        self.sight.cover(number(self.hwnd), None);
    }
}

fn number(h: HWND) -> Number { h.0 as Number }
fn wide(s: &Spot) -> Rect { let (x, y) = (s.x.floor(), s.y.floor()); Rect { x: x as i32, y: y as i32, w: (s.right().ceil() - x) as u32, h: (s.bottom().ceil() - y) as u32 } }

/// Whether one of these pictures of a plugin is among those that have become others.
fn other<'a>(of: &BTreeSet<(String, String)>, plugin: &str, mut images: impl Iterator<Item = &'a str>) -> bool { !of.is_empty() && images.any(|i| of.contains(&(plugin.to_string(), i.to_string()))) }

fn union(a: RECT, b: RECT) -> RECT { RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) } }

impl Seen {
    fn same(&self, o: &Seen) -> bool {
        let (a, b) = (&self.view, &o.view);
        a.chart == b.chart && same(&a.on, &b.on) && a.round == b.round && (a.origin.x, a.origin.y, a.scale, a.turn) == (b.origin.x, b.origin.y, b.scale, b.turn) && self.player == o.player
            && self.marks.len() == o.marks.len() && self.marks.iter().zip(&o.marks).all(|(a, b)| a.0 == b.0 && (Arc::ptr_eq(&a.1, &b.1) || a.1 == b.1))
    }
}

/// How what is shown at `then` (origin and turn of a view) differs from what is painted for `now`: moved by so many pixels, then turned
/// by so many degrees around the middle. `per`: chart units for a pixel.
fn before(then: [f64; 3], now: [f64; 3], per: f64) -> [f64; 3] {
    let ((x, y), (sin, cos)) = (((now[0] - then[0]) / per, (now[1] - then[1]) / per), then[2].to_radians().sin_cos());
    [x * cos + y * sin, y * cos - x * sin, now[2] - then[2]]
}

/// The same, but that arrows may point elsewhere.
fn alike(a: &Panel, b: &Panel) -> bool {
    same(&a.at, &b.at) && a.movable == b.movable && a.pieces.len() == b.pieces.len()
        && a.pieces.iter().zip(&b.pieces).all(|(a, b)| match (a, b) { (Piece::Arrow(_, a), Piece::Arrow(_, b)) => a == b, _ => a == b })
}

// Every call below is a plain one, on objects that live as long as the panes and only on their thread.
impl Panes {
    pub fn new(sight: Arc<Sight>) -> Result<Panes> {
        let painter = Painter::new()?;
        // SAFETY: see above.
        let device = unsafe { DCompositionCreateDevice2(&painter.device)? };
        Ok(Panes { painter, device, sight, all: BTreeMap::new(), moving: false, held: None, worked: false })
    }
    pub fn is_empty(&self) -> bool { self.all.is_empty() }

    fn window(&self) -> Result<HWND> {
        // SAFETY: see above; registering a class twice fails and changes nothing.
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("BuoyOverlay"), ..Default::default() });
            let h = CreateWindowExW(style(false), w!("BuoyOverlay"), w!("Buoy"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)?;
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA).inspect_err(|_| { let _ = DestroyWindow(h); })?;
            Ok(h)
        }
    }
    /// A window with nothing in it yet, not shown.
    fn pane(&self, what: impl FnOnce(&IDCompositionDesktopDevice, &IDCompositionVisual2, &IDCompositionVisual2) -> Result<What>) -> Result<Pane> {
        // SAFETY: see above.
        unsafe {
            let h = self.window()?;
            let none = Rect { x: 0, y: 0, w: 1, h: 1 };
            let made = (|| {
                let d = &self.device;
                let (target, root, visual) = (d.CreateTargetForHwnd(h, true)?, d.CreateVisual()?, d.CreateVisual()?);
                target.SetRoot(&root)?;
                root.AddVisual(&visual, true, None)?;
                Ok(Pane { sight: self.sight.clone(), hwnd: h, _target: target, what: what(d, &root, &visual)?, root, visual, at: none, room: none, drawn: none, under: None })
            })();
            if made.is_err() { let _ = DestroyWindow(h); }
            made
        }
    }
    /// Shows this scene over the game's picture, and nothing else. `game`: where that is on the screen. Whether something had to be painted.
    pub fn update(&mut self, scene: &Scene, game: &Rect) -> Result<bool> {
        self.worked = false;
        let new = self.painter.take(scene, (game.w, game.h));
        let under = Under { skin: Arc::as_ptr(&scene.skin) as usize, size: (game.w, game.h), moving: false };
        let mut keep = BTreeSet::new();
        for (plugin, id, v) in &scene.views {
            let key = Key { panel: false, plugin: plugin.clone(), id: id.clone() };
            if self.view(&key, scene, v, &under, &new)? { keep.insert(key); }
        }
        for (plugin, p) in &scene.panels {
            let key = Key { panel: true, plugin: plugin.clone(), id: p.id.clone() };
            if self.panel(&key, scene, p, &Under { moving: self.moving && p.movable && p.outline().is_none(), ..under.clone() }, &new)? { keep.insert(key); }
        }
        for p in self.all.values_mut() { p.place(game)?; }
        // SAFETY: see above.
        unsafe { self.device.Commit()?; }
        self.all.retain(|k, _| keep.contains(k));
        self.held.take_if(|h| !self.all.values().any(|p| number(p.hwnd) == h.of));
        // Only now, when there is something in them.
        if self.all.values().any(|p| !unsafe { IsWindowVisible(p.hwnd) }.as_bool()) { self.raise(); }
        Ok(self.worked)
    }
    /// All of them, above everything else, in their order.
    pub fn raise(&self) {
        // SAFETY: see above.
        for p in self.all.values() { unsafe { let _ = SetWindowPos(p.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); } }
    }
    /// Whether all of them lie above this window: a game may have put itself on top since.
    pub fn above(&self, game: Number) -> bool {
        let mut left = self.all.len();
        // SAFETY: see above.
        unsafe {
            let mut h = GetTopWindow(None);
            while left > 0 && let Ok(w) = h {
                if number(w) == game { return false; }
                if self.all.values().any(|p| p.hwnd == w) { left -= 1; }
                h = GetWindow(w, GW_HWNDNEXT);
            }
        }
        true
    }

    /// False: there is nothing to see.
    fn panel(&mut self, key: &Key, scene: &Scene, p: &Arc<Panel>, under: &Under, new: &BTreeSet<(String, String)>) -> Result<bool> {
        let (now, own) = (Instant::now(), scene.own(&key.plugin, p));
        if !other(new, &key.plugin, p.images()) && let Some(pane) = self.all.get_mut(key) && pane.under.as_ref() == Some(under) && let What::Panel(w) = &mut pane.what && w.own == own && alike(&w.seen, p) {
            if !Arc::ptr_eq(&w.seen, p) {
                let turns = p.pieces.iter().filter_map(|p| match p { Piece::Arrow(t, _) => Some(*t as f64), _ => None });
                for (n, t) in w.needles.iter_mut().zip(turns) { n.turn(&self.device, t, now)?; }
                w.seen = p.clone();
            }
            return Ok(true);
        }
        let laid = self.painter.lay(&key.plugin, p, under.size, &own)?;
        let drawn = wide(&laid.all());
        if drawn.w == 0 || drawn.h == 0 { return Ok(false); }
        if !self.all.contains_key(key) {
            let new = self.pane(|_, _, _| Ok(What::Panel(PanelPane { seen: p.clone(), own, pushed: laid.pushed, surface: None, needles: vec![] })))?;
            self.all.insert(key.clone(), new);
        }
        let Panes { painter, device, all, .. } = self;
        let Some(pane) = all.get_mut(key) else { return Ok(false) };
        let What::Panel(w) = &mut pane.what else { return Ok(false) };
        // SAFETY: see above.
        unsafe {
            if w.surface.as_ref().is_none_or(|s| s.1 != (drawn.w, drawn.h)) {
                let s = device.CreateSurface(drawn.w, drawn.h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                pane.visual.SetContent(&s)?;
                w.surface = Some((s, (drawn.w, drawn.h)));
            }
            if let Some((s, _)) = &w.surface {
                paint(s, None, (drawn.x, drawn.y), |dc| {
                    painter.panel(dc, &key.plugin, &laid, own.shade, false)?;
                    if under.moving { painter.hold(dc, &laid.all(), laid.k) } else { Ok(()) }
                })?;
            }
            let arrows: Vec<(Spot, f32)> = laid.items.iter().filter_map(|i| match i { Item::Arrow { at, turn } => Some((*at, *turn)), _ => None }).collect();
            let old = pane.under.as_ref().is_none_or(|u| u.skin != under.skin);
            for n in w.needles.split_off(if old { 0 } else { arrows.len().min(w.needles.len()) }) { pane.visual.RemoveVisual(&n.visual)?; }
            for (i, (at, turn)) in arrows.into_iter().enumerate() {
                if w.needles.len() == i { w.needles.push(Needle::new(device, &pane.visual, turn as f64)?); }
                let n = &mut w.needles[i];
                let side = at.w.ceil().max(1.0) as u32;
                if n.side != side { n.paint(device, painter, side)?; }
                n.visual.SetOffsetX2(at.x - drawn.x as f32)?;
                n.visual.SetOffsetY2(at.y - drawn.y as f32)?;
                n.turn(device, turn as f64, now)?;
            }
            let was = pane.under.as_ref().is_some_and(|u| u.moving);
            // As large as it may get, or it would tremble while it grows and shrinks; but the mouse is to meet only what is seen.
            let room = wide(&laid.room);
            pane.room = if under.moving { drawn } else { join(room.inside(under.size).unwrap_or(drawn), drawn) };
            pane.drawn = drawn;
            pane.visual.SetOffsetX2((drawn.x - pane.room.x) as f32)?;
            pane.visual.SetOffsetY2((drawn.y - pane.room.y) as f32)?;
            if was != under.moving { SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, style(under.moving).0 as isize); }
            (w.seen, w.own, w.pushed, pane.under) = (p.clone(), own, laid.pushed, Some(under.clone()));
        }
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
        if !new && let Some(pane) = self.all.get(key) && pane.under.as_ref() == Some(under) && let What::View(w) = &pane.what && w.seen.same(&seen) { return Ok(true); }
        let on = picture::place(&v.on, under.size);
        let Some(room) = on.inside(under.size) else { return Ok(false) };
        // So much more than can be seen is painted that nothing is missing while the map slides.
        let over = (on.w.min(on.h) as f32 * 0.15).min(64.0).round();
        let chart = self.painter.chart(scene, v, under.size);
        let (reach, held) = (self.painter.reach(&chart, over), self.painter.reach_held(&chart));
        if reach.is_none() && held.is_none() { return Ok(false); }
        let to = [v.origin.x, v.origin.y, v.turn as f64];
        if !self.all.contains_key(key) {
            // SAFETY: see above.
            let new = self.pane(|d, root, visual| unsafe {
                let turned = |v: &IDCompositionVisual2| { let r = d.CreateRotateTransform()?; v.SetTransform(&r)?; v.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?; Ok::<_, windows::core::Error>(r) };
                let rim = d.CreateVisual()?;
                root.AddVisual(&rim, true, visual)?;
                let rim = Rim { rotate: turned(&rim)?, visual: rim, surface: None, seen: vec![] };
                Ok(What::View(ViewPane { seen: seen.clone(), rotate: turned(visual)?, surface: None, part: None, shown: Glide::rest(to, now), rim }))
            })?;
            self.all.insert(key.clone(), new);
        }
        let Panes { painter, device, all, .. } = self;
        let Some(pane) = all.get_mut(key) else { return Ok(false) };
        let What::View(w) = &mut pane.what else { return Ok(false) };
        let whole = Rect { x: on.x - over as i32, y: on.y - over as i32, w: on.w + 2 * over as u32, h: on.h + 2 * over as u32 };
        let part = reach.map(|r| wide(&r)).map(|r| RECT { left: r.x - whole.x, top: r.y - whole.y, right: r.right() - whole.x, bottom: r.bottom() - whole.y });
        // SAFETY: see above.
        unsafe {
            if w.surface.as_ref().is_none_or(|s| s.1 != (whole.w, whole.h)) {
                let s = device.CreateVirtualSurface(whole.w, whole.h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                pane.visual.SetContent(&s)?;
                (w.surface, w.part) = (Some((s, (whole.w, whole.h))), None);
            }
            if let Some((s, _)) = &w.surface {
                // Also what was there before is wiped; memory is needed only for what is there now.
                if let Some(part) = part {
                    let all = w.part.map_or(part, |p| union(p, part));
                    paint(s, Some(all), (whole.x, whole.y), |dc| painter.view(dc, &chart, false))?;
                }
                if w.part.is_some() && w.part != part { s.Trim(Some(part.as_slice()))?; }
                w.part = part;
            }
            let rim = held.map_or(Rect { x: 0, y: 0, w: 0, h: 0 }, |r| wide(&r));
            let there: Vec<(String, Mark, f32, f32)> = chart.held.iter().map(|m| (m.0.into(), m.1.clone(), m.2.X, m.2.Y)).collect();
            if new || pane.under.as_ref() != Some(under) || w.rim.seen != there {
                if rim.w == 0 { w.rim.visual.SetContent(None)?; w.rim.surface = None; }
                else if w.rim.surface.as_ref().is_none_or(|s| s.1 != (rim.w, rim.h)) {
                    let s = device.CreateSurface(rim.w, rim.h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                    w.rim.visual.SetContent(&s)?;
                    w.rim.surface = Some((s, (rim.w, rim.h)));
                }
                if let Some((s, _)) = &w.rim.surface { paint(s, None, (rim.x, rim.y), |dc| painter.held(dc, &chart))?; }
                w.rim.seen = there;
            }
            // The same map, somewhat further: it slides there. Else it is simply there.
            let (per, old) = (v.scale / picture::unit(under.size) as f64, &w.seen.view);
            let from = w.shown.at(now);
            let [x, y, turn] = before([from[0], from[1], short(to[2], from[2])], to, per);
            let slides = pane.under.as_ref() == Some(under) && old.chart == v.chart && old.scale == v.scale && same(&old.on, &v.on) && x.hypot(y) <= over as f64 && turn.abs() <= 45.0;
            if !slides { w.shown = Glide::rest(to, now); }
            // Painted anew for another reason, it goes on as it was.
            else if w.shown.to != to { w.shown = Glide { from: [from[0], from[1], short(to[2], from[2])], to, begun: now, secs: pace(w.shown.begun, now) }; }
            let secs = w.shown.left(now);
            let (x, y, turn) = if slides { (x, y, turn) } else { (0.0, 0.0, 0.0) };
            let base = ((whole.x - room.x) as f64, (whole.y - room.y) as f64);
            slide(device, base.0 + x, base.0, secs, |a| pane.visual.SetOffsetX(a), |n| pane.visual.SetOffsetX2(n))?;
            slide(device, base.1 + y, base.1, secs, |a| pane.visual.SetOffsetY(a), |n| pane.visual.SetOffsetY2(n))?;
            w.rotate.SetCenterX2(whole.w as f32 / 2.0)?;
            w.rotate.SetCenterY2(whole.h as f32 / 2.0)?;
            w.rim.visual.SetOffsetX2((rim.x - room.x) as f32)?;
            w.rim.visual.SetOffsetY2((rim.y - room.y) as f32)?;
            w.rim.rotate.SetCenterX2(on.x as f32 + on.w as f32 / 2.0 - rim.x as f32)?;
            w.rim.rotate.SetCenterY2(on.y as f32 + on.h as f32 / 2.0 - rim.y as f32)?;
            for r in [&w.rotate, &w.rim.rotate] { slide(device, turn, 0.0, secs, |a| r.SetAngle(a), |n| r.SetAngle2(n))?; }
            if pane.under.as_ref() != Some(under) || !same(&old.on, &v.on) || old.round != v.round || pane.room != room {
                let clip = device.CreateRectangleClip()?;
                let (l, t) = ((on.x - room.x) as f32, (on.y - room.y) as f32);
                clip.SetLeft2(l)?; clip.SetTop2(t)?; clip.SetRight2(l + on.w as f32)?; clip.SetBottom2(t + on.h as f32)?;
                let (rx, ry) = if v.round { (on.w as f32 / 2.0, on.h as f32 / 2.0) } else { (0.0, 0.0) };
                clip.SetTopLeftRadiusX2(rx)?; clip.SetTopRightRadiusX2(rx)?; clip.SetBottomLeftRadiusX2(rx)?; clip.SetBottomRightRadiusX2(rx)?;
                clip.SetTopLeftRadiusY2(ry)?; clip.SetTopRightRadiusY2(ry)?; clip.SetBottomLeftRadiusY2(ry)?; clip.SetBottomRightRadiusY2(ry)?;
                pane.root.SetClip(&clip)?;
            }
            (w.seen, pane.under, pane.room, pane.drawn) = (seen, Some(under.clone()), room, room);
        }
        self.worked = true;
        Ok(true)
    }

    // ---- the player moves panels

    /// While this is on, the mouse takes the movable panels instead of going through them.
    pub fn set_moving(&mut self, on: bool) { self.moving = on; self.held = None; MOUSE.with(|q| q.borrow_mut().clear()); }
    pub fn moving(&self) -> bool { self.moving }
    /// What the mouse has done since the last time: which panels, and how the player wants them now. None: as at first.
    pub fn moved(&mut self) -> Vec<(Key, Option<Own>)> {
        let mut all: Vec<(Key, Option<Own>)> = vec![];
        for (n, m) in MOUSE.with(|q| std::mem::take(&mut *q.borrow_mut())) {
            let Some((key, pane)) = self.all.iter().find(|p| number(p.1.hwnd) == n) else { continue };
            let (What::Panel(w), Some(under), true) = (&pane.what, &pane.under, self.moving) else { continue };
            let own = all.iter().rev().find(|a| a.0 == *key).map_or(w.own, |a| a.1.unwrap_or_default());
            let next = match (m, &self.held) {
                (Mouse::Down(x, y), _) => {
                    // From where it is seen, not from where it would be if there were room.
                    let u = picture::unit(under.size);
                    self.held = Some(Held { of: n, from: (x, y), own: Own { x: own.x + w.pushed.0 / u, y: own.y + w.pushed.1 / u, ..own }, drawn: pane.drawn });
                    continue;
                }
                (Mouse::Up, _) => { self.held = None; continue; }
                (Mouse::Move(x, y), Some(h)) if h.of == n => {
                    let u = picture::unit(under.size);
                    // It stops at the edge, not behind it.
                    let stop = |by: i32, at: i32, long: u32, most: u32| by.clamp(-at.max(0), (most as i32 - at - long as i32).max(0)) as f32 / u;
                    Some(Own { x: h.own.x + stop(x - h.from.0, h.drawn.x, h.drawn.w, under.size.0), y: h.own.y + stop(y - h.from.1, h.drawn.y, h.drawn.h, under.size.1), ..own })
                }
                (Mouse::Move(..), _) => continue,
                (Mouse::Size(n), _) => Some(Own { size: own.size * 1.08f32.powf(n), ..own }.sane()),
                (Mouse::Shade(n), _) => Some(Own { shade: own.shade + 0.1 * n, ..own }.sane()),
                (Mouse::Back, _) => None,
            };
            all.retain(|a| a.0 != *key);
            all.push((key.clone(), next));
        }
        all
    }
}

fn style(takes_mouse: bool) -> WINDOW_EX_STYLE {
    let s = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP;
    if takes_mouse { s } else { s | WS_EX_TRANSPARENT }
}
fn join(a: Rect, b: Rect) -> Rect { let (x, y) = (a.x.min(b.x), a.y.min(b.y)); Rect { x, y, w: (a.right().max(b.right()) - x) as u32, h: (a.bottom().max(b.bottom()) - y) as u32 } }

impl Pane {
    /// Where the game's picture is now, the window goes too.
    fn place(&mut self, game: &Rect) -> Result<()> {
        let on = |r: Rect| Rect { x: r.x + game.x, y: r.y + game.y, ..r };
        self.sight.cover(number(self.hwnd), Some(on(self.drawn)));
        let at = on(self.room);
        if self.at != at {
            // SAFETY: our own window.
            unsafe { SetWindowPos(self.hwnd, None, at.x, at.y, at.w as i32, at.h as i32, SWP_NOZORDER | SWP_NOACTIVATE)?; }
            self.at = at;
        }
        Ok(())
    }
}

impl Needle {
    fn new(d: &IDCompositionDesktopDevice, on: &IDCompositionVisual2, turn: f64) -> Result<Needle> {
        // SAFETY: plain calls.
        unsafe {
            let (visual, rotate) = (d.CreateVisual()?, d.CreateRotateTransform()?);
            rotate.SetAngle2(turn as f32)?;
            visual.SetTransform(&rotate)?;
            visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            on.AddVisual(&visual, true, None)?;
            Ok(Needle { visual, rotate, side: 0, turn: Glide::rest([turn], Instant::now()) })
        }
    }
    fn paint(&mut self, d: &IDCompositionDesktopDevice, painter: &Painter, side: u32) -> Result<()> {
        // SAFETY: plain calls.
        unsafe {
            let s = d.CreateSurface(side, side, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            paint(&s, None, (0, 0), |dc| painter.arrow(dc, &Spot { x: 0.0, y: 0.0, w: side as f32, h: side as f32 }, 0.0))?;
            self.visual.SetContent(&s)?;
            self.rotate.SetCenterX2(side as f32 / 2.0)?;
            self.rotate.SetCenterY2(side as f32 / 2.0)?;
        }
        self.side = side;
        Ok(())
    }
    fn turn(&mut self, d: &IDCompositionDesktopDevice, to: f64, now: Instant) -> Result<()> {
        let from = self.turn.at(now)[0].rem_euclid(360.0);
        let to = short(from, to);
        if (short(self.turn.to[0], to) - self.turn.to[0]).abs() < 0.05 { return Ok(()); }
        let secs = pace(self.turn.begun, now);
        self.turn = Glide { from: [from], to: [to], begun: now, secs };
        // SAFETY: a plain call.
        unsafe { slide(d, from, to, secs, |a| self.rotate.SetAngle(a), |n| self.rotate.SetAngle2(n)) }
    }
}

/// From one number to another at an even pace, begun when it is first shown; or simply there, if no time is left.
fn slide(d: &IDCompositionDesktopDevice, from: f64, to: f64, secs: f64, go: impl FnOnce(&IDCompositionAnimation) -> Result<()>, set: impl FnOnce(f32) -> Result<()>) -> Result<()> {
    if secs <= 0.0 { return set(to as f32); }
    // One that is over before the next frame never happens, not even its end.
    let secs = secs.max(0.03);
    // SAFETY: plain calls.
    unsafe {
        let a = d.CreateAnimation()?;
        a.AddCubic(0.0, from as f32, ((to - from) / secs) as f32, 0.0, 0.0)?;
        a.End(secs, to as f32)?;
        go(&a)
    }
}

/// Wipes a surface, or this part of it, and draws on it. `corner`: where its top left corner lies in the game's picture, whose places `draw` uses.
fn paint(s: &IDCompositionSurface, part: Option<RECT>, corner: (i32, i32), draw: impl FnOnce(&Context) -> Result<()>) -> Result<()> {
    let mut o = POINT::default();
    let p = part.unwrap_or_default();
    // SAFETY: `part` and `o` outlive the calls; what is begun is ended whatever happens in between.
    unsafe {
        let dc: Context = s.BeginDraw(part.as_ref().map(|p| p as *const RECT), &mut o)?;
        dc.SetTransform(&Matrix3x2::translation((o.x - p.left - corner.0) as f32, (o.y - p.top - corner.1) as f32));
        // Next to it lies what belongs to others.
        let at = |l: i32, t: i32| D2D_RECT_F { left: (l + corner.0) as f32, top: (t + corner.1) as f32, right: (p.right + corner.0) as f32, bottom: (p.bottom + corner.1) as f32 };
        if part.is_some() { dc.PushAxisAlignedClip(&at(p.left, p.top), D2D1_ANTIALIAS_MODE_ALIASED); }
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        let drawn = draw(&dc);
        if part.is_some() { dc.PopAxisAlignedClip(); }
        s.EndDraw()?;
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_short_way_round() {
        assert_eq!((short(350.0, 10.0), short(10.0, 350.0), short(0.0, 720.0), short(30.0, 45.0)), (370.0, -10.0, 0.0, 45.0));
    }
    #[test]
    fn on_the_way() {
        let t = Instant::now();
        let g = Glide { from: [0.0], to: [10.0], begun: t, secs: 0.2 };
        assert_eq!((g.at(t)[0], g.at(t + Duration::from_millis(100))[0].round(), g.at(t + Duration::from_secs(9))[0]), (0.0, 5.0, 10.0));
        assert_eq!((g.left(t), (g.left(t + Duration::from_millis(150)) * 100.0).round(), g.left(t + Duration::from_secs(9))), (0.2, 5.0, 0.0));
        assert_eq!((pace(t, t), pace(t, t + Duration::from_millis(100)), pace(t, t + Duration::from_secs(9))), (0.03, 0.1, 0.3));
    }
    /// What is painted for the new place, moved and turned by this, lies where the old place has it.
    #[test]
    fn a_map_slides_from_where_it_was() {
        let (then, now, per) = ([100.0, 50.0, 20.0], [103.0, 48.0, 32.0], 0.4);
        let at = |v: [f64; 3], x: f64, y: f64| { let ((x, y), (s, c)) = (((x - v[0]) / per, (y - v[1]) / per), v[2].to_radians().sin_cos()); (x * c + y * s, y * c - x * s) };
        let [dx, dy, turn] = before(then, now, per);
        for (x, y) in [(100.0, 50.0), (130.0, 20.0), (90.0, 77.0)] {
            let ((px, py), (s, c)) = (at(now, x, y), turn.to_radians().sin_cos());
            let (sx, sy) = (px * c - py * s + dx, px * s + py * c + dy);
            let old = at(then, x, y);
            assert!((sx - old.0).abs() < 1e-9 && (sy - old.1).abs() < 1e-9, "{sx} {sy} {old:?}");
        }
    }
}
