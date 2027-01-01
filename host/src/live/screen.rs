//! The game's window and its picture: read from the window alone where Windows can do that, else from the screen as any screenshot is.

use super::{Number, Sight, hwnd, lens::{Card, Lens}};
use crate::host::Source;
use crate::hub::Game;
use crate::manifest::Window;
use crate::picture::{Picture, Rect};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// How often the game's window is looked for while there is none, and looked at whether it still is the game's.
const SEARCH: Duration = Duration::from_secs(1);
/// So often the window alone may look otherwise than the screen, of which the game may have shown another moment, before it is given up.
const TRIES: u32 = 5;

/// Whether the picture of the window alone is what the player sees: not where Windows cannot give it, or gives it black, or in other colours.
#[derive(Clone, Copy, PartialEq)]
enum Alone { Tried(u32), Good, Bad }

pub struct Screen {
    /// The games to look for; the first window that fits is it.
    games: Vec<Window>,
    sight: Arc<Sight>,
    window: Option<Number>,
    searched: Option<Instant>,
    size: (u32, u32),
    grab: Option<Grab>,
    /// Of which window that is known, and what it is read with.
    alone: (Option<Number>, Alone),
    card: Option<Card>,
    lens: Option<Lens>,
    /// Only the screen is read, with all that lies on it but what is left out.
    pub whole: bool,
    /// For trying things out: the game counts as in front as long as its window can be seen.
    pub always: bool,
}

fn text(h: HWND, f: unsafe fn(HWND, &mut [u16]) -> i32) -> String {
    let mut b = [0u16; 256];
    // SAFETY: both functions write at most as much as there is room for.
    let n = unsafe { f(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
/// The whole title, without spaces and in small letters: a page about the game is not the game.
fn plain(t: &str) -> String { t.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect() }

impl Window {
    /// A game whose class is not known goes by its title alone; a folder of that name, or a page, is not the game.
    fn fits(&self, class: &str, title: &str) -> bool { (if self.class.is_empty() { crate::package::private(class, &[]).is_none() } else { self.class == class }) && self.title.iter().any(|t| plain(t) == plain(title)) }
}

/// Where the picture of a window is on the screen; None while there is none.
pub fn client(h: HWND) -> Option<Rect> {
    let (mut r, mut o) = (RECT::default(), POINT::default());
    // SAFETY: plain calls; a window that is gone makes them fail.
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return None; }
        GetClientRect(h, &mut r).ok()?;
        ClientToScreen(h, &mut o).ok().ok()?;
    }
    (r.right > 0 && r.bottom > 0).then_some(Rect { x: o.x, y: o.y, w: r.right as u32, h: r.bottom as u32 })
}

impl Screen {
    pub fn new(games: Vec<Window>, sight: Arc<Sight>) -> Screen { Screen { games, sight, window: None, searched: None, size: (0, 0), grab: None, alone: (None, Alone::Tried(0)), card: None, lens: None, whole: false, always: false } }
    fn is_game(&self, h: HWND) -> bool { let (class, title) = names(h); self.games.iter().any(|g| g.fits(&class, &title)) }
    fn search(&self) -> Option<Number> { seen().into_iter().find(|h| self.is_game(*h)).map(|h| h.0 as Number) }

    /// These parts of the window alone. The outer None: it cannot be read so, or it is not known yet; the inner one: not now.
    fn own(&mut self, of: Number, game: Rect, parts: &[Rect]) -> Option<Option<Vec<Vec<u8>>>> {
        if self.alone.0 != Some(of) { (self.alone, self.lens, self.card) = ((Some(of), Alone::Tried(0)), None, None); }
        if self.whole || self.alone.1 == Alone::Bad { return None; }
        let new = self.card.is_none();
        let got = (|| {
            if new { self.card = Some(Card::of(of)?); }
            let Some(card) = &self.card else { return Ok(None) };
            if self.lens.as_ref().is_none_or(|l| !l.fits(of, &game)) { self.lens = None; self.lens = Some(Lens::new(card, of, game)?); }
            let Some(lens) = &mut self.lens else { return Ok(None) };
            lens.take(card, parts)
        })();
        match got {
            Ok(Some(px)) => Some(Some(px)),
            // One that is begun anew gives a picture also of a window that stands still.
            Ok(None) => { self.lens = None; Some(None) }
            // The graphics card may have begun anew, as after an update of its driver: once more with a new one.
            Err(e) => { (self.lens, self.card) = (None, None); if new { self.give_up(&e.to_string()); None } else { Some(None) } }
        }
    }
    fn give_up(&mut self, why: &str) {
        (self.alone.1, self.lens, self.card) = (Alone::Bad, None, None);
        self.sight.journal.say(|| format!("the game's window is not read alone, but the screen: {why}"));
    }
    /// From the screen, once nothing of ours is on it.
    fn from_screen(&mut self, game: &Rect, parts: &[Rect]) -> Option<Vec<Vec<u8>>> {
        let (w, h) = parts.iter().fold((0, 0), |(w, h), p| (p.w.max(w), p.h.max(h)));
        if self.grab.as_ref().is_none_or(|g| g.w < w || g.h < h) { self.grab = Some(Grab::new(w, h).ok()?); }
        let grab = self.grab.as_ref()?;
        let there: Vec<Rect> = parts.iter().map(|p| Rect { x: p.x + game.x, y: p.y + game.y, ..*p }).collect();
        // One after the other, but within a few milliseconds.
        self.sight.free(&there, || there.iter().map(|at| grab.take(at)).collect())
    }
}

/// Whether two pictures of nearly the same moment show the same, by the mean of each of 8 x 8 fields and colour. None: there is too little
/// on the first to say it.
fn alike(a: &[u8], b: &[u8], size: (u32, u32)) -> Option<bool> {
    let fields = |px: &[u8]| {
        let mut f = [[0u64; 4]; 64];
        for (i, p) in px.chunks_exact(4).enumerate() {
            let (x, y) = (i as u32 % size.0, i as u32 / size.0);
            let f = &mut f[(y * 8 / size.1 * 8 + x * 8 / size.0) as usize];
            for c in 0..3 { f[c] += p[c] as u64; }
            f[3] += 1;
        }
        f.map(|f| [0, 1, 2].map(|c| f[c] as f32 / f[3].max(1) as f32))
    };
    let (a, b) = (fields(a), fields(b));
    let (low, high) = a.as_flattened().iter().fold((f32::MAX, 0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    if high - low < 16.0 { return None; }
    Some(a.as_flattened().iter().zip(b.as_flattened()).map(|(a, b)| (a - b).abs()).sum::<f32>() / 192.0 < 8.0)
}

/// Whether another program's window lies over this part of the screen above the game's. Also one that looks empty counts, such as a layer that
/// shows messages over games: what it shows next nobody knows.
fn covered(game: HWND, at: &Rect) -> bool {
    // SAFETY: plain calls; a window that is gone makes them fail. This walk also meets the notices of Windows, which `EnumWindows` leaves out.
    unsafe {
        let mut next = GetTopWindow(None);
        for _ in 0..10_000 {
            let Ok(h) = next else { return true };
            if h == game { return false; }
            next = GetWindow(h, GW_HWNDNEXT);
            let (mut r, mut whose, mut hidden) = (RECT::default(), 0, 0u32);
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() { continue; }
            // Our own are left out of the picture.
            GetWindowThreadProcessId(h, Some(&mut whose));
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut hidden).cast(), size_of::<u32>() as u32);
            if whose == std::process::id() || hidden != 0 || r.right <= r.left || r.bottom <= r.top { continue; }
            if at.meets(&Rect { x: r.left, y: r.top, w: (r.right - r.left) as u32, h: (r.bottom - r.top) as u32 }) { return true; }
        }
    }
    true
}

/// All windows that can be seen.
fn seen() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, all: LPARAM) -> BOOL {
        // SAFETY: the list below outlives the enumeration.
        unsafe { (*(all.0 as *mut Vec<HWND>)).push(h); }
        TRUE
    }
    let mut all: Vec<HWND> = vec![];
    // SAFETY: see above.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all.retain(|h| unsafe { IsWindowVisible(*h) }.as_bool());
    all
}
fn names(h: HWND) -> (String, String) { (text(h, |h, b| unsafe { GetClassNameW(h, b) }), text(h, |h, b| unsafe { GetWindowTextW(h, b) })) }
/// The windows with this title, for an author who does not know their class yet.
pub fn titled(title: &str) -> Vec<Window> { seen().into_iter().map(names).filter(|n| plain(&n.1) == plain(title)).map(|(class, title)| Window { class, title: vec![title], apps: vec![] }).collect() }
/// Which of these games have a window now.
pub fn there(games: &[&Window]) -> Vec<bool> {
    let all: Vec<_> = seen().into_iter().map(names).collect();
    games.iter().map(|g| all.iter().any(|(class, title)| g.fits(class, title))).collect()
}
/// Which of these games is in front.
pub fn front(games: &[&Window]) -> Option<usize> {
    // SAFETY: a plain call.
    let (class, title) = names(unsafe { GetForegroundWindow() });
    games.iter().position(|g| g.fits(&class, &title))
}

impl Source for Screen {
    fn game(&mut self, _: u64) -> (Game, (u32, u32)) {
        if self.window.is_some_and(|w| !unsafe { IsWindow(Some(hwnd(w))) }.as_bool()) { self.window = None; self.searched = None; }
        if self.searched.is_none_or(|t| t.elapsed() >= SEARCH) {
            self.searched = Some(Instant::now());
            // The number of a window that is gone may have been given to another.
            // A game may show another one of the same name while it starts, and hide it or leave it there: the one in front is played in,
            // and one that is hidden is not, unless there is no other.
            let front = Some(unsafe { GetForegroundWindow() }).filter(|h| self.is_game(*h)).map(|h| h.0 as Number);
            let old = self.window.filter(|w| self.is_game(hwnd(*w)));
            let seen = old.filter(|w| unsafe { IsWindowVisible(hwnd(*w)) }.as_bool());
            self.window = front.or(seen).or_else(|| self.search()).or(old);
        }
        let Some(w) = self.window else { self.sight.set_game(None); return (Game::Gone, self.size) };
        let at = client(hwnd(w));
        self.sight.set_game(at.map(|at| (w, at)));
        let Some(at) = at else { return (Game::Covered, self.size) };
        self.size = (at.w, at.h);
        let front = self.always || unsafe { GetForegroundWindow() } == hwnd(w);
        // Nothing is looked at then.
        if !front { self.lens = None; }
        (if front { Game::Front } else { Game::Covered }, self.size)
    }
    fn free(&self, at: &Rect) -> bool { self.alone.1 == Alone::Good || self.sight.game().is_some_and(|(_, game)| self.sight.is_free(&Rect { x: at.x + game.x, y: at.y + game.y, ..*at })) }
    fn alone(&self, at: &Rect) -> bool {
        let Some((w, game)) = self.sight.game() else { return false };
        // SAFETY: a plain call.
        let front = self.always || unsafe { GetForegroundWindow() } == hwnd(w);
        // Read alone, it has nothing of others on it. Without the card it may have to be read from the screen again.
        let own = !self.whole && self.alone == (Some(w), Alone::Good) && self.card.is_some();
        front && client(hwnd(w)) == Some(game) && (own || !covered(hwnd(w), &Rect { x: at.x + game.x, y: at.y + game.y, ..*at }))
    }
    fn take(&mut self, _: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let (w, game) = self.sight.game()?;
        if (game.w, game.h) != self.size { return None; }
        let own = self.own(w, game, parts);
        let px = match (own, self.alone.1) {
            (Some(own), Alone::Good) => own?,
            (None, _) => self.from_screen(&game, parts)?,
            // The first pictures are taken both ways.
            (Some(own), _) => {
                let screen = self.from_screen(&game, parts)?;
                let same: Vec<bool> = own.iter().flat_map(|own| own.iter().zip(&screen).zip(parts)).filter_map(|((o, s), p)| alike(s, o, (p.w, p.h))).collect();
                match (own.is_some() && same.iter().all(|s| *s), &mut self.alone.1) {
                    _ if own.is_some() && same.is_empty() => {}
                    (true, a) => { *a = Alone::Good; self.sight.show_again(); self.sight.journal.say(|| "the game's window is read alone".into()); }
                    (false, Alone::Tried(n)) if *n + 1 < TRIES => *n += 1,
                    _ => self.give_up("it looks otherwise"),
                }
                screen
            }
        };
        Some(parts.iter().zip(px).map(|(p, px)| Picture { at: *p, px }).collect())
    }
}

/// A picture in memory that Windows can copy the screen to.
struct Grab { dc: HDC, dib: HBITMAP, old: HGDIOBJ, bits: *const u8, w: u32, h: u32 }

// SAFETY: a device context belongs to one thread at a time, and `Screen` is never used by two at once.
unsafe impl Send for Grab {}

impl Grab {
    fn new(w: u32, h: u32) -> windows::core::Result<Grab> {
        // SAFETY: everything made here is let go in `drop`.
        unsafe {
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(None, &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0)?;
            // Made for the screen: one made for nothing ends with the thread that made it.
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            if dc.is_invalid() { let _ = DeleteObject(dib.into()); return Err(E_FAIL.into()); }
            Ok(Grab { dc, dib, old: SelectObject(dc, dib.into()), bits: bits as _, w, h })
        }
    }
    fn take(&self, at: &Rect) -> Option<Vec<u8>> {
        // SAFETY: the picture has `h` rows of `w` pixels, and `at` is no larger. Windows is done with it after GdiFlush.
        unsafe {
            let screen = GetDC(None);
            // Beyond the edge of the screen nothing is copied, and what was taken before would still be there.
            let _ = PatBlt(self.dc, 0, 0, at.w as i32, at.h as i32, BLACKNESS);
            let r = BitBlt(self.dc, 0, 0, at.w as i32, at.h as i32, Some(screen), at.x, at.y, SRCCOPY);
            ReleaseDC(None, screen);
            r.ok()?;
            let _ = GdiFlush();
            let (row, n) = (self.w as usize * 4, at.w as usize * 4);
            let mut px = Vec::with_capacity(n * at.h as usize);
            for y in 0..at.h as usize { px.extend_from_slice(std::slice::from_raw_parts(self.bits.add(y * row), n)); }
            Some(px)
        }
    }
}
impl Drop for Grab {
    // SAFETY: made in `new`, and nobody else has them.
    fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.dib.into()); let _ = DeleteDC(self.dc); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beyond_the_edge_of_the_screen_it_is_dark() {
        let g = Grab::new(8, 8).unwrap();
        // SAFETY: a picture of `g`'s own.
        unsafe { let _ = PatBlt(g.dc, 0, 0, 8, 8, WHITENESS); }
        assert_eq!(g.take(&Rect { x: -30000, y: -30000, w: 8, h: 4 }), Some(vec![0; 8 * 4 * 4]));
    }
    #[test]
    fn a_page_about_the_game_is_not_the_game() {
        let w = Window { class: "UnrealWindow".into(), title: vec!["白银之城".into(), "SilverPalace".into()], apps: vec![] };
        assert!(w.fits("UnrealWindow", "SilverPalace  ") && w.fits("UnrealWindow", "Silver Palace") && w.fits("UnrealWindow", "白银之城"));
        assert!(!w.fits("Chrome_WidgetWin_1", "白银之城") && !w.fits("UnrealWindow", "白银之城 攻略") && !w.fits("UnrealWindow", "SilverPalaceLauncher"));
    }
    /// A picture that others will see must not show what lies over the game, also not for a moment.
    #[test]
    fn another_programs_window_over_the_game_is_seen() {
        let at = Rect { x: -30000, y: -30000, w: 100, h: 50 };
        // SAFETY: a window of this test, far outside of the screen, and plain calls.
        unsafe {
            let game = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, windows::core::w!("STATIC"), windows::core::w!("Buoy tries a game"), WS_POPUP | WS_VISIBLE, at.x, at.y, 100, 50, None, None, None, None).unwrap();
            assert!(!covered(game, &at));
            // Another program: this one says that it is, by a window of the desktop's that is always there, and above the others unless one fills the screen.
            let bar = FindWindowW(windows::core::w!("Shell_TrayWnd"), None).ok().filter(|b| IsWindowVisible(*b).as_bool() && GetWindowLongW(*b, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0);
            let mut r = RECT::default();
            if let Some(b) = bar && GetWindowRect(b, &mut r).is_ok() { assert!(covered(game, &Rect { x: r.left, y: r.top, w: 5, h: 5 }), "the task bar lies above it"); }
            let _ = DestroyWindow(game);
            assert!(covered(game, &at), "a window that is gone says nothing about what is seen");
        }
    }
    #[test]
    fn a_title_alone_does_not_find_a_folder() {
        let w = Window { class: String::new(), title: vec!["燕云十六声".into()], apps: vec![] };
        assert!(w.fits("a7f3c2", "燕云十六声") && w.fits("Another", "燕云 十六声"));
        assert!(!w.fits("CabinetWClass", "燕云十六声") && !w.fits("Chrome_WidgetWin_1", "燕云十六声") && !w.fits("a7f3c2", "燕云十六声 地图"));
    }
    #[test]
    fn the_window_alone_has_to_look_like_the_screen() {
        let size = (64, 40);
        let of = |f: &dyn Fn(u32, u32) -> [u8; 3]| -> Vec<u8> { (0..size.0 * size.1).flat_map(|i| { let [r, g, b] = f(i % size.0, i / size.0); [b, g, r, 0] }).collect() };
        let game = of(&|x, y| [x as u8 * 3, y as u8 * 5, 90]);
        // Another moment: all of it a little aside.
        assert_eq!(alike(&game, &of(&|x, y| [x as u8 * 3 + 6, y as u8 * 5 + 5, 90]), size), Some(true));
        // Black, as of a window that Windows cannot give; pale, as in other colours; and upside down.
        for other in [of(&|_, _| [0; 3]), of(&|x, y| [x as u8 * 2 + 90, y as u8 * 3 + 90, 150]), of(&|x, y| [x as u8 * 3, 200 - y as u8 * 5, 90])] { assert_eq!(alike(&game, &other, size), Some(false)); }
        // A black screen, as while the game loads, says nothing.
        assert_eq!(alike(&of(&|_, _| [0; 3]), &of(&|_, _| [0; 3]), size), None);
    }
    /// As when a game shows a window of the same name while it starts, and then opens the one it plays in.
    #[test]
    fn the_game_goes_on_in_another_window() {
        // Far outside of the screen, and never in front.
        let open = |w: i32| unsafe { CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, windows::core::w!("STATIC"), windows::core::w!("Buoy tries windows"), WS_POPUP | WS_VISIBLE, -30000, -30000, w, 50, None, None, None, None) }.unwrap();
        let look = |s: &mut Screen| { s.searched = None; s.game(0) };
        let mut s = Screen::new(vec![Window { class: "Static".into(), title: vec!["Buoy tries windows".into()], apps: vec![] }], Arc::default());
        assert!(look(&mut s).0 == Game::Gone);
        let first = open(100);
        assert!(look(&mut s) == (Game::Covered, (100, 50)));
        // SAFETY: windows of this test.
        let _ = unsafe { ShowWindow(first, SW_HIDE) };
        let second = open(200);
        assert_eq!(look(&mut s).1, (200, 50));
        unsafe { let _ = (DestroyWindow(first), DestroyWindow(second)); }
    }
}
