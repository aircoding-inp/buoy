//! The overlay's own thread: it shows what there is to see, and hears the keys and the mouse.

use super::{Sight, panes::Panes};
use crate::host::Shared;
use crate::hub::Game;
use crate::keys::Press;
use crate::overlay::Scene;
use crate::picture::Rect;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `keys`: hot keys are taken from Windows while the game is in front; `moves`: so is the one that lets the player move panels.
pub struct Options { pub keys: bool, pub moves: bool }

/// How often the game may have moved, or put itself above the overlay, without anybody saying so.
const SIGHT_MS: u32 = 250;
/// After something in Windows has failed.
const AGAIN: Duration = Duration::from_secs(2);

/// The hot keys held now, and which key of which plugin each is; without a plugin it is the host's own.
#[derive(Default)]
struct Keys { held: BTreeMap<Press, (i32, (String, String))>, asked: BTreeMap<Press, (String, String)>, next: i32 }

impl Keys {
    /// Holds these and no others. Which of them could not be had.
    fn hold(&mut self, wanted: BTreeMap<Press, (String, String)>) -> Option<BTreeSet<(String, String)>> {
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
                    Err(_) => { taken.insert(whose.clone()); }
                }
            }
            self.asked = wanted;
            Some(taken)
        }
    }
    fn whose(&self, id: i32) -> Option<&(String, String)> { self.held.values().find(|h| h.0 == id).map(|h| &h.1) }
}
impl Drop for Keys {
    // SAFETY: as above.
    fn drop(&mut self) { for h in self.held.values() { unsafe { let _ = UnregisterHotKey(None, h.0); } } }
}

pub fn run(s: &Shared, sight: &Arc<Sight>, how: Options) {
    let (mut held, mut panes, mut failed) = (Keys::default(), None::<Panes>, None::<Instant>);
    let mut scene: Option<Scene> = None;
    let mut shown: Option<(u64, Rect, bool)> = None;
    let mut moving = false;
    while !s.over() {
        let most = if scene.as_ref().is_some_and(|s| !s.panels.is_empty() || !s.views.is_empty()) { SIGHT_MS } else { u32::MAX };
        for id in wait(s, most) {
            let Some((plugin, key)) = held.whose(id) else { continue };
            match (plugin.as_str(), key.as_str()) {
                ("", "moves") => moving = !moving,
                ("", _) => { s.hub().noted(); s.bell.ring(); }
                _ => {
                    let r = s.hub().key(plugin, key);
                    if let Err(e) = r { s.hub().report(plugin, &e); }
                    s.bell.ring();
                }
            }
        }
        if let Some(p) = &mut panes {
            for (k, own) in p.moved() {
                let r = s.hub().put(&k.plugin, &k.id, own);
                if let Err(e) = r { s.hub().report(&k.plugin, &e); }
            }
        }
        let (front, wanted) = {
            let h = s.hub();
            let front = h.game == Game::Front;
            let mut wanted = BTreeMap::new();
            // Two plugins on the same key: the first has it.
            if how.keys && front {
                for (press, key) in h.host_keys().into_iter().filter(|k| how.moves || k.1 != "moves") { wanted.entry(press).or_insert((String::new(), key)); }
                for (press, plugin, key) in h.keys() { wanted.entry(press).or_insert((plugin, key)); }
            }
            (front, wanted)
        };
        let first: BTreeSet<(String, String)> = wanted.values().cloned().collect();
        if let Some(mut taken) = held.hold(wanted) && front {
            let mut h = s.hub();
            taken.extend(h.keys().into_iter().map(|k| (k.1, k.2)).filter(|k| how.keys && !first.contains(k)));
            h.taken(taken);
        }
        // Only now: a key that is not ours is not shown.
        { let h = s.hub(); if scene.as_ref().is_none_or(|s| s.serial != h.drawn) { scene = Some(h.scene()); } }
        if !front { moving = false; }
        let (Some(scene), Some((window, game))) = (&scene, sight.game()) else { panes = None; shown = None; continue };
        if failed.is_some_and(|t| t.elapsed() < AGAIN) { continue; }
        if shown != Some((scene.serial, game, moving)) {
            let t = Instant::now();
            let done = match &mut panes {
                // Nothing to show yet, nothing made for it.
                None if scene.panels.is_empty() && scene.marks.is_empty() => Ok(false),
                p => (|| {
                    let p = match p { Some(p) => p, None => p.insert(Panes::new(sight.clone())?) };
                    if p.moving() != moving { p.set_moving(moving); }
                    p.update(scene, &game)
                })(),
            };
            match done {
                Ok(worked) => { if worked { s.painted(t.elapsed().as_secs_f64() * 1000.0); } failed = None; shown = Some((scene.serial, game, moving)); }
                // Windows has thrown it all away, as it does when the graphics driver is updated: begun anew.
                Err(e) => { s.hub().report("", &format!("the overlay: {e}")); (panes, shown, failed) = (None, None, Some(Instant::now())); }
            }
        }
        if let Some(p) = &panes && !p.is_empty() && !p.above(window) { p.raise(); }
    }
}

/// Until something happens. The numbers of the hot keys that were pressed.
fn wait(s: &Shared, most: u32) -> Vec<i32> {
    let mut pressed = vec![];
    // SAFETY: plain calls; the bell lives as long as `s`.
    unsafe {
        MsgWaitForMultipleObjectsEx(Some(&[s.show().handle()]), most, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_HOTKEY && m.hwnd.is_invalid() { pressed.push(m.wParam.0 as i32); } else { DispatchMessageW(&m); }
        }
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a key that no keyboard has.
    #[test]
    fn keys_that_others_hold() {
        let press = crate::keys::read("Ctrl+Alt+Shift+F24").unwrap();
        let own = |p: &str| BTreeMap::from([(press, (p.to_string(), "k".to_string()))]);
        let mut a = Keys::default();
        assert_eq!(a.hold(own("a")), Some(BTreeSet::new()));
        assert_eq!(a.hold(own("a")), None);
        assert_eq!(a.held.values().next().and_then(|h| a.whose(h.0)), Some(&("a".into(), "k".into())));
        let other = || std::thread::spawn({ let own = own("b"); move || Keys::default().hold(own) }).join().unwrap().unwrap();
        assert_eq!(other().len(), 1);
        a.hold(BTreeMap::new());
        assert_eq!(other().len(), 0);
    }
}
