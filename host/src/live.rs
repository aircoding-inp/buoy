//! The real screen: the game's picture is read from it, and the overlay is shown on it. Nothing here touches the game
//! itself: Windows says where its window is, and the overlay is made of windows of our own.

mod lens;
pub mod pad;
pub mod panes;
pub mod screen;
pub mod show;
pub mod stage;
mod watch;

use crate::journal::Journal;
use crate::picture::Rect;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowDisplayAffinity, SetWindowPos, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

/// A window's number: `HWND` itself may not go from thread to thread.
pub type Number = isize;
pub fn hwnd(n: Number) -> HWND { HWND(n as _) }

/// The window of ours that lies on the game and takes what he types there, and where the game is on the screen, for that window to find it.
static ON_GAME: AtomicIsize = AtomicIsize::new(0);
static GAME_AT: Mutex<Option<Rect>> = Mutex::new(None);
/// Our window lies on the game from now on, or with None no longer. It is left out of every picture.
pub fn lie_on_game(window: Option<Number>) {
    let old = ON_GAME.swap(window.unwrap_or(0), Relaxed);
    // SAFETY: windows of this process; for one that is gone the call fails and changes nothing.
    unsafe {
        if old != 0 { let _ = SetWindowDisplayAffinity(hwnd(old), WDA_NONE); }
        if let Some(w) = window { let _ = SetWindowDisplayAffinity(hwnd(w), WDA_EXCLUDEFROMCAPTURE); }
    }
}
/// Whether he writes into our window on the game: what he types there is no key of a plugin.
/// The window that lies on the game goes above all else again.
fn keep_on_game() {
    let ours = ON_GAME.load(Relaxed);
    // SAFETY: a plain call; a window that is gone is refused.
    if ours != 0 { unsafe { let _ = SetWindowPos(hwnd(ours), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
}
pub fn writes_on_game() -> bool { let ours = ON_GAME.load(Relaxed); ours != 0 && unsafe { GetForegroundWindow() } == hwnd(ours) }
/// Whether he is at this game: it is in front, or our window on it is.
pub fn at_game(game: HWND) -> bool { let front = unsafe { GetForegroundWindow() }; front == game || writes_on_game() }
/// Where the game is seen now, if it is.
pub fn game_at() -> Option<Rect> { *GAME_AT.lock().unwrap_or_else(|e| e.into_inner()) }

/// Where the game is and what our own windows cover. Places are those of the whole screen.
#[derive(Default)]
pub struct Sight { game: Mutex<Option<(Number, Rect)>>, covers: Mutex<Vec<Cover>>, journal: Journal }

/// `clear`: from when on a picture taken of the screen is free of it. `fails`: Windows does not leave it out, and that is written down.
struct Cover { of: Number, at: Rect, clear: Option<Instant>, fails: bool }

/// Sizes and places are those of real pixels, also where Windows enlarges programs. Before the first window.
pub fn real_pixels() {
    use windows::Win32::UI::HiDpi::*;
    // SAFETY: a plain call; the second time it fails and changes nothing.
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
}

/// Until then Windows has certainly put the screen together anew.
const ANEW: Duration = Duration::from_millis(60);

fn meet(a: &Rect, b: &Rect) -> bool { a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom() }

impl Sight {
    pub fn new(journal: Journal) -> Sight { Sight { journal, ..Default::default() } }
    fn covers(&self) -> MutexGuard<'_, Vec<Cover>> { self.covers.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn game(&self) -> Option<(Number, Rect)> { *self.game.lock().unwrap_or_else(|e| e.into_inner()) }
    /// None: it cannot be seen now.
    pub fn set_game(&self, to: Option<(Number, Rect)>) { *self.game.lock().unwrap_or_else(|e| e.into_inner()) = to; *GAME_AT.lock().unwrap_or_else(|e| e.into_inner()) = to.map(|t| t.1); }

    /// One of our windows is about to draw here, or, with None, no longer anywhere.
    pub fn cover(&self, of: Number, at: Option<Rect>) {
        let mut all = self.covers();
        let now = Instant::now();
        all.retain(|c| c.of != 0 || c.clear.is_some_and(|t| now < t));
        let old = all.iter().position(|c| c.of == of).map(|i| all.remove(i));
        if let Some(o) = &old && at.as_ref() == Some(&o.at) { all.extend(old); return; }
        // Where it was, it may be seen for a moment longer.
        if let Some(o) = &old && o.clear.is_none_or(|t| now < t) { all.push(Cover { of: 0, at: o.at, clear: Some(now + ANEW), fails: false }); }
        if let Some(at) = at { all.push(Cover { of, at, clear: old.as_ref().and_then(|o| o.clear), fails: old.is_some_and(|o| o.fails) }); }
    }
    /// Whether a picture of this part needs none of our windows to be left out that is not already.
    pub fn is_free(&self, at: &Rect) -> bool { let now = Instant::now(); !self.covers().iter().any(|c| meet(at, &c.at) && c.clear.is_none_or(|t| now < t)) }
    /// Takes a picture of these parts, if nothing of our own is on it. A window that is in the way is left out of all pictures from now on.
    fn free<T>(&self, parts: &[Rect], take: impl FnOnce() -> Option<T>) -> Option<T> {
        // Held until the picture is there: no window comes in between.
        let mut all = self.covers();
        let now = Instant::now();
        let mut free = true;
        for c in all.iter_mut().filter(|c| parts.iter().any(|p| meet(p, &c.at))) {
            match c.clear {
                Some(t) => free &= now >= t,
                None => {
                    free = false;
                    // SAFETY: a window of this process; if it is gone by now, the call fails and changes nothing.
                    match unsafe { SetWindowDisplayAffinity(hwnd(c.of), WDA_EXCLUDEFROMCAPTURE) } {
                        Ok(()) => { c.clear = Some(now + ANEW); self.journal.say(|| format!("window {:x} is left out of pictures from now on", c.of)); }
                        // Tried again with every picture, but said once.
                        Err(e) => if !std::mem::replace(&mut c.fails, true) { self.journal.say(|| format!("! window {:x} cannot be left out of pictures: {e}", c.of)); }
                    }
                }
            }
        }
        if free { take() } else { None }
    }
    /// None of them has to be left out any more.
    fn show_again(&self) {
        // SAFETY: as above.
        for c in self.covers().iter_mut().filter(|c| c.of != 0 && c.clear.is_some()) { if unsafe { SetWindowDisplayAffinity(hwnd(c.of), WDA_NONE) }.is_ok() { c.clear = None; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_stays_in_pictures_is_written_down_once() {
        let home = std::env::temp_dir().join(format!("buoy-sight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let j = Journal::begin(&home, &home).unwrap();
        let s = Sight::new(j.clone());
        // No such window. It moves, and still nothing new is to be said.
        for x in 0..5 { let at = Rect { x, y: 0, w: 10, h: 10 }; s.cover(1, Some(at)); assert!(s.free(&[at], || Some(())).is_none()); }
        j.flush();
        let t = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
        assert_eq!(t.matches("! window 1 cannot be left out of pictures").count(), 1, "{t}");
        j.end();
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn no_picture_with_our_own_windows_on_it() {
        let s = Sight::default();
        let at = |x| Rect { x, y: 0, w: 10, h: 10 };
        let free = |x| s.free(&[at(x)], || Some(())).is_some();
        assert!(free(0));
        // No such window, so it cannot be left out either.
        s.cover(1, Some(at(0)));
        assert!(!free(5) && !free(5) && free(10) && free(-10));
        // It moves away, and a moment later the place is free.
        s.cover(1, Some(at(100)));
        assert!(!free(5) && !free(100));
        std::thread::sleep(ANEW);
        assert!(free(5) && !free(100));
        s.cover(1, None);
        assert!(!free(100));
        std::thread::sleep(ANEW);
        s.cover(2, None);
        assert!(free(100) && s.covers().is_empty());
    }
}
