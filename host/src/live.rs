//! The real screen: the game's picture is read from it, and the overlay is shown on it. Nothing here touches the game
//! itself: Windows says where its window is, and the overlay is made of windows of our own.

pub mod panes;
pub mod screen;
pub mod show;
pub mod stage;

use crate::picture::Rect;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};

/// A window's number: `HWND` itself may not go from thread to thread.
pub type Number = isize;
pub fn hwnd(n: Number) -> HWND { HWND(n as _) }

/// Where the game is and what our own windows cover. Places are those of the whole screen.
#[derive(Default)]
pub struct Sight { game: Mutex<Option<(Number, Rect)>>, covers: Mutex<Vec<Cover>> }

/// `clear`: from when on a picture taken of the screen is free of it.
struct Cover { of: Number, at: Rect, clear: Option<Instant> }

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
    fn covers(&self) -> MutexGuard<'_, Vec<Cover>> { self.covers.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn game(&self) -> Option<(Number, Rect)> { *self.game.lock().unwrap_or_else(|e| e.into_inner()) }
    /// None: it cannot be seen now.
    pub fn set_game(&self, to: Option<(Number, Rect)>) { *self.game.lock().unwrap_or_else(|e| e.into_inner()) = to; }

    /// One of our windows is about to draw here, or, with None, no longer anywhere.
    pub fn cover(&self, of: Number, at: Option<Rect>) {
        let mut all = self.covers();
        let now = Instant::now();
        all.retain(|c| c.of != 0 || c.clear.is_some_and(|t| now < t));
        let old = all.iter().position(|c| c.of == of).map(|i| all.remove(i));
        if let Some(o) = &old && at.as_ref() == Some(&o.at) { all.extend(old); return; }
        // Where it was, it may be seen for a moment longer.
        if let Some(o) = &old && o.clear.is_none_or(|t| now < t) { all.push(Cover { of: 0, at: o.at, clear: Some(now + ANEW) }); }
        if let Some(at) = at { all.push(Cover { of, at, clear: old.and_then(|o| o.clear) }); }
    }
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
                    if unsafe { SetWindowDisplayAffinity(hwnd(c.of), WDA_EXCLUDEFROMCAPTURE) }.is_ok() { c.clear = Some(now + ANEW); }
                }
            }
        }
        if free { take() } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
