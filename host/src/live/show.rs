//! The overlay's own thread: it shows what there is to see, and hears the keys.

use super::{Sight, pad::{Reader, new}, panes::Panes, watch::Watch};
use crate::host::{Common, Shared};
use crate::hub::Game;
use crate::keys::Press;
use crate::overlay::{Own, Scene};
use crate::picture::Rect;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `keys`: what the player has given a key is heard while the game is in front.
pub struct Options { pub keys: bool }

/// How often the game may have moved, or put itself above the overlay, without anybody saying so.
const SIGHT_MS: u32 = 250;
/// After something in Windows has failed.
const AGAIN: Duration = Duration::from_secs(2);

/// Whose a key is: which host's, which plugin's, or without one the host's own, and which key.
type Whose = (String, String, String);
type Wanted = BTreeMap<Press, Vec<Whose>>;
/// The hot keys held now.
#[derive(Default)]
struct Keys { held: BTreeMap<Press, (i32, Vec<Whose>)>, asked: Wanted, next: i32 }

impl Keys {
    /// Holds these and no others. Which of them could not be had.
    fn hold(&mut self, wanted: Wanted) -> Option<BTreeSet<Whose>> {
        if wanted == self.asked { return None; }
        // SAFETY: plain calls; hot keys belong to this thread.
        unsafe {
            for (id, _) in self.held.extract_if(.., |p, h| wanted.get(p) != Some(&h.1)).map(|h| h.1).collect::<Vec<_>>() { let _ = UnregisterHotKey(None, id); }
            let mut taken = BTreeSet::new();
            for (press, whose) in &wanted {
                if self.held.contains_key(press) { continue; }
                self.next = self.next % 0xbfff + 1;
                match RegisterHotKey(None, self.next, HOT_KEY_MODIFIERS(press.held) | MOD_NOREPEAT, press.key as u32) {
                    Ok(()) => { self.held.insert(*press, (self.next, whose.clone())); }
                    Err(_) => taken.extend(whose.iter().cloned()),
                }
            }
            self.asked = wanted;
            Some(taken)
        }
    }
    fn whose(&self, id: i32) -> &[Whose] { self.held.values().find(|h| h.0 == id).map_or(&[], |h| &h.1) }
}
impl Drop for Keys {
    // SAFETY: as above.
    fn drop(&mut self) { for h in self.held.values() { unsafe { let _ = UnregisterHotKey(None, h.0); } } }
}

/// Which buttons of a controller together are which key.
type Pad = Vec<(u16, Whose)>;
/// What one host shows.
#[derive(Default)]
struct Layer { panes: Option<Panes>, scene: Option<Scene>, shown: Option<(u64, Rect)>, failed: Option<Instant>, /// Where something of it could be seen when that was written down last.
    seen: Option<Rect> }
impl Layer {
    fn shows(&self) -> bool { self.scene.as_ref().is_some_and(|s| !s.panels.is_empty() || !s.views.is_empty()) }
    fn update(&mut self, s: &Shared, sight: &Arc<Sight>) {
        // Where he has put one with the mouse is kept like what he does with it on the page, which hears of it.
        for (plugin, id, to) in self.panes.as_mut().map(Panes::moved).unwrap_or_default() {
            let mut h = s.hub();
            let own = h.own(&plugin, &id);
            if let Err(e) = h.put(&plugin, &id, Some(Own { screen: Some(to), ..own })) { h.report("", &e); }
            s.bell.ring();
        }
        { let h = s.hub(); if self.scene.as_ref().is_none_or(|s| s.serial != h.drawn) { self.scene = Some(h.scene()); } }
        let (Some(scene), Some((window, at))) = (&self.scene, sight.game()) else { self.panes = None; self.shown = None; return };
        if self.failed.is_some_and(|t| t.elapsed() < AGAIN) { return; }
        if self.shown != Some((scene.serial, at)) {
            let t = Instant::now();
            let panes = &mut self.panes;
            let done = match panes {
                // Nothing to show yet, nothing made for it.
                None if scene.panels.is_empty() && scene.marks.is_empty() => Ok(false),
                p => (|| {
                    let p = match p { Some(p) => p, None => p.insert(Panes::new(sight.clone())?) };
                    p.update(scene, &at)
                })(),
            };
            match done {
                Ok(worked) => { if worked { s.painted(t.elapsed().as_secs_f64() * 1000.0); } self.failed = None; self.shown = Some((scene.serial, at)); }
                // Windows has thrown it all away, as it does when the graphics driver is updated: begun anew.
                Err(e) => { s.hub().report("", &format!("the overlay: {e}")); (self.panes, self.shown, self.failed) = (None, None, Some(Instant::now())); }
            }
        }
        if let Some(p) = &self.panes && !p.is_empty() && !p.above(window) { p.raise(); }
    }
    /// For the log: whether he can see something of it, and where.
    fn note(&mut self, s: &Shared) {
        let now = self.shown.map(|s| s.1).filter(|_| self.panes.as_ref().is_some_and(|p| !p.is_empty()));
        if std::mem::replace(&mut self.seen, now) == now { return; }
        s.hub().note(&s.whose, || match (now, &self.scene) { (Some(r), Some(c)) => format!("the overlay is shown at {}, {}, {} x {}: {} panels, {} on the map", r.x, r.y, r.w, r.h, c.panels.len(), c.views.len()), _ => "the overlay is hidden".into() });
    }
}

pub fn run(common: &Common, over: &AtomicBool, sight: &Arc<Sight>, how: Options) {
    let mut held = Keys::default();
    let mut layers: BTreeMap<String, Layer> = BTreeMap::new();
    let (mut reader, mut pad, mut game) = (Reader::default(), Pad::new(), Game::Gone);
    let (mut watch, mut watched) = (Watch::default(), Wanted::new());
    while !over.load(Relaxed) {
        let most = if layers.values().any(Layer::shows) { SIGHT_MS } else { u32::MAX };
        reader.listen(!pad.is_empty() && game != Game::Gone);
        let (pressed, looked, buttons) = wait(common, most, &mut reader, &pad, game, &mut watch);
        let all = common.all();
        for (whose, plugin, key) in pressed.iter().flat_map(|id| held.whose(*id)).chain(looked.iter().filter_map(|p| watched.get(p)).flatten()).cloned().chain(buttons).collect::<Vec<_>>() {
            let Some(s) = all.iter().find(|s| s.whose == whose) else { continue };
            if plugin.is_empty() { s.hub().own_key(&key); } else {
                let r = s.hub().key(&plugin, &key);
                if let Err(e) = r { s.hub().report(&plugin, &e); }
            }
            s.bell.ring();
        }
        let (mut wanted, mut front) = (Wanted::new(), false);
        (pad, game) = (vec![], Game::Gone);
        for s in &all {
            let h = s.hub();
            // The same for all of them.
            (front, game) = (h.game == Game::Front, h.game);
            if !how.keys { continue; }
            pad.extend(h.pad().into_iter().map(|(b, p, k)| (b, (s.whose.clone(), p, k))));
            // As they stand in the ring: the plugins' before our own.
            if front { for (press, plugin, key) in h.keys().into_iter().chain(h.host_keys().into_iter().map(|(p, k)| (p, String::new(), k))) { wanted.entry(press).or_default().push((s.whose.clone(), plugin, key)); } }
        }
        let (look, take): (Wanted, Wanted) = wanted.into_iter().partition(|w| w.0.watched());
        if look != watched { watch.of = look.keys().copied().collect(); watched = look; }
        let taken = held.hold(take).filter(|_| front);
        for s in &all {
            let mut h = s.hub();
            if let Some(t) = &taken { h.taken(t.iter().filter(|t| t.0 == s.whose).map(|t| (t.1.clone(), t.2.clone())).collect()); }
            h.plays_with(reader.in_use());
        }
        // Only now: a key that is not ours is not shown.
        layers.retain(|w, _| all.iter().any(|s| s.whose == *w));
        for s in &all { let l = layers.entry(s.whose.clone()).or_default(); l.update(s, sight); l.note(s); }
    }
}

/// Until something happens. The numbers of the hot keys that were pressed, what was pressed of that which is only looked at, and the keys that
/// were pressed on a controller.
fn wait(common: &Common, most: u32, reader: &mut Reader, pad: &Pad, game: Game, watch: &mut Watch) -> (Vec<i32>, Vec<Press>, Vec<Whose>) {
    let (mut pressed, begun) = (vec![], Instant::now());
    let here = game == Game::Front;
    loop {
        let rest = if most == u32::MAX { most } else { most.saturating_sub(begun.elapsed().as_millis() as u32) };
        let mut other = false;
        // SAFETY: plain calls; the bell lives as long as `common`.
        unsafe {
            let first = MsgWaitForMultipleObjectsEx(Some(&[common.show().handle()]), rest.min(reader.rest(here)).min(watch.rest(game == Game::Front && !super::writes_on_game())), QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            other |= first == WAIT_OBJECT_0;
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                match m.message {
                    WM_HOTKEY if m.hwnd.is_invalid() => { pressed.push(m.wParam.0 as i32); continue; }
                    WM_INPUT => reader.hears(m.lParam),
                    WM_INPUT_DEVICE_CHANGE => reader.look_again(),
                    _ => other = true,
                }
                DispatchMessageW(&m);
            }
        }
        let mut buttons = vec![];
        // In our own window the controller moves about on the page.
        if !pad.is_empty() {
            let (before, now) = reader.pressed(here);
            buttons.extend(pad.iter().filter(|k| new(before, now, k.0)).map(|k| k.1.clone()));
        }
        // What he types into our window on the game is no key.
        let looked = watch.pressed(game == Game::Front && !super::writes_on_game());
        // A controller says hundreds of times a second how it is: nothing else is done for that.
        if other || !pressed.is_empty() || !buttons.is_empty() || !looked.is_empty() || most != u32::MAX && begun.elapsed().as_millis() as u32 >= most { return (pressed, looked, buttons); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a key that no keyboard has.
    #[test]
    fn keys_that_others_hold() {
        let press = crate::keys::read("Ctrl+Alt+Shift+F24").unwrap();
        let own = |p: &str| Wanted::from([(press, vec![(String::new(), p.to_string(), "k".to_string()), ("other".into(), "".into(), "both".into())])]);
        let mut a = Keys::default();
        assert_eq!(a.hold(own("a")), Some(BTreeSet::new()));
        assert_eq!(a.hold(own("a")), None);
        assert_eq!(a.held.values().next().map(|h| a.whose(h.0)), Some(&own("a")[&press][..]));
        let other = || std::thread::spawn({ let own = own("b"); move || Keys::default().hold(own) }).join().unwrap().unwrap();
        assert_eq!(other().len(), 2);
        a.hold(BTreeMap::new());
        assert_eq!(other().len(), 0);
    }
}
