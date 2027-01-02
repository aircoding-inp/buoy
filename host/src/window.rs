//! The program's window: a page in the browser that Windows has anyway, and the icon in the tray that stays when the window
//! is closed. Closing it ends the browser with all its processes; a game with a function that is on goes on being guided.
//!
//! The page and all its pictures come from this program. Nothing the page asks for goes to the network.

mod moving;

use crate::home::Home;
use crate::host::Source;
use crate::journal::{self, Journal};
use crate::live::{self, Sight};
use crate::machine;
use crate::manifest;
use crate::page::page;
use crate::files::Net;
use crate::shop;
use crate::program::{Line, Msg, Program, Shelf, World};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*};
use windows::Win32::UI::{HiDpi::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

pub use moving::while_moving;

const TRAY: PCWSTR = w!("BuoyTray");
const WINDOW: PCWSTR = w!("BuoyWindow");
const ORIGIN: &str = "https://buoy.invalid/";
/// Messages of our own: show the window, the page's JSON is new, something happened to the icon, ask for a file.
const SHOW: u32 = WM_APP + 1;
const NEWS: u32 = WM_APP + 2;
const ICON: u32 = WM_APP + 3;
const ASK: u32 = WM_APP + 4;
/// The program has begun anew, and this one is to go.
const LEAVE: u32 = WM_APP + 5;
/// He has pressed the key for what is said where he is: the page has to be there, and says whether the window is to lie on the game.
const CALL: u32 = WM_APP + 6;
/// On the game the window takes so much of its width and height, and lies so far from its right and its upper edge; it is never narrower
/// than this, in units of 1/96 inch, as long as that is less than half of the game.
const ON_GAME: (f64, f64, f64, f64) = (0.28, 0.58, 0.03, 0.14);
const NARROWEST: i32 = 400;
/// Clocks: each minute, and once when the page should have been there for long.
const MINUTE: usize = 1;
const EMPTY: usize = 2;
/// In units of 1/96 inch.
const SIZE: (i32, i32) = (1180, 760);
const LEAST: (i32, i32) = (980, 640);
/// Behind the page until it is there.
const GROUND: (u8, u8, u8) = (0xee, 0xf0, 0xfa);

/// The point from which a panel grows, as the hub says it: in shares of the game's picture, or on the `screen` in its pixels; and how much of
/// the panel lies to the left of it and above it.
#[derive(Clone, Copy)]
struct Hang { at: (f64, f64), screen: bool, side: f64, down: f64 }
impl Hang {
    fn read(v: &serde_json::Value) -> Option<Hang> {
        let (n, s) = (|k: &str| v[k].as_f64().filter(|n| n.is_finite()), &v["screen"]);
        let (at, screen) = match (s[0].as_f64(), s[1].as_f64()) { (Some(x), Some(y)) => ((x, y), true), _ => ((n("x")?, n("y")?), false) };
        Some(Hang { at, screen, side: n("side")?.clamp(0.0, 1.0), down: n("down")?.clamp(0.0, 1.0) })
    }
    /// Where something of this `size` lies that grows from the point as the panel does, and stays within the `game`: left, top, width, height.
    fn grown(&self, game: (i32, i32, i32, i32), size: (i32, i32)) -> (i32, i32) {
        let (px, py) = if self.screen { (self.at.0 as i32, self.at.1 as i32) } else { (game.0 + (game.2 as f64 * self.at.0) as i32, game.1 + (game.3 as f64 * self.at.1) as i32) };
        ((px - (size.0 as f64 * self.side) as i32).clamp(game.0, (game.0 + game.2 - size.0).max(game.0)), (py - (size.1 as f64 * self.down) as i32).clamp(game.1, (game.1 + game.3 - size.1).max(game.1)))
    }
}
/// What the program behind the window writes for it.
#[derive(Clone)]
struct Desk { news: Arc<Mutex<String>>, shelf: Shelf, guides: Arc<AtomicBool>, tray: Arc<Mutex<isize>> }
impl Desk {
    fn new() -> Desk { Desk { news: Default::default(), shelf: Default::default(), guides: Default::default(), tray: Default::default() } }
    /// The page is to get this.
    fn post(&self, news: String) {
        *lock(&self.news) = news;
        let tray = HWND(*lock(&self.tray) as _);
        // SAFETY: a plain call; without a window it fails.
        if !tray.is_invalid() { let _ = unsafe { PostMessageW(Some(tray), NEWS, WPARAM(0), LPARAM(0)) }; }
    }
    /// He has pressed a key for the window in the game: all of it comes before the game, or only the page is to be there.
    fn show(&self, whole: bool) {
        let tray = HWND(*lock(&self.tray) as _);
        // SAFETY: a plain call; without a window it fails.
        if !tray.is_invalid() { let _ = unsafe { PostMessageW(Some(tray), if whole { SHOW } else { CALL }, WPARAM(0), LPARAM(0)) }; }
    }
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// How the window was before it lay on the game: not there, put away, or there, with where.
enum Before { Absent, Away(WINDOWPLACEMENT), There(WINDOWPLACEMENT) }
/// The window as a small one on the game, with what is said at one place. `on`: it lies there; before that the page is only asked whether
/// there is such a place.
struct OnGame { before: Before, on: bool }

struct App {
    line: Line,
    journal: Journal,
    desk: Desk,
    data: PathBuf,
    tray: HWND,
    icon: HICON,
    /// What Windows tells all windows when the bar with the icons is made anew.
    bar: u32,
    window: Cell<HWND>,
    /// It can be seen, as the program was told.
    seen: Cell<bool>,
    view: RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>>,
    on_game: RefCell<Option<OnGame>>,
    said_at: Cell<Option<Hang>>,
    asked: RefCell<Option<Value>>,
    failed: Cell<Option<Instant>>,
    /// Minutes since it began, and how busy the program and each process of its page had been when that was written down last.
    minutes: Cell<u32>,
    worked: RefCell<(Option<Instant>, u64, BTreeMap<u32, u64>)>,
}
thread_local!(static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) });
fn app() -> Option<Rc<App>> { APP.with(|a| a.try_borrow().ok()?.clone()) }

/// Before there is a window, or without one.
pub fn say(text: &str) {
    // SAFETY: a plain call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Buoy"), MB_ICONERROR); }
}

/// Another program that runs on the same folder shows its window instead. Whether there is one.
pub fn other(data: &Path) -> bool {
    let Ok(data) = std::path::absolute(data) else { return false };
    // SAFETY: plain calls.
    unsafe {
        let Ok(h) = FindWindowW(TRAY, &HSTRING::from(data.as_path())) else { return false };
        let mut id = 0;
        GetWindowThreadProcessId(h, Some(&mut id));
        let _ = AllowSetForegroundWindow(id);
        PostMessageW(Some(h), SHOW, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// Where the program is started from anew, it waits until the one before has gone, whichever of these folders that worked on. Its icon goes
/// first, and only then does it write down the last of what it knows.
pub fn wait_for_the_old(homes: &[PathBuf]) {
    let all: Vec<PathBuf> = homes.iter().filter_map(|h| std::path::absolute(h.join("data")).ok()).collect();
    // SAFETY: a plain call.
    let there = |d: &PathBuf| unsafe { FindWindowW(TRAY, &HSTRING::from(d.as_path())) }.is_ok() || journal::busy(d);
    for _ in 0..150 { if !all.iter().any(there) { return; } std::thread::sleep(Duration::from_millis(100)); }
}

/// Runs the program with its window on this folder. `source`: where pictures of a game come from; `there`: which games have a
/// window now, and `front`: which of them is in front; `program`: the folder with its own files, if it may renew them; `shop`: where the list is, if not where ours is; `community`: where the list of plugins by others is.
pub fn start(home: impl Into<Home>, program: Option<PathBuf>, shop: Option<shop::Address>, community: Option<shop::Address>, net: impl Fn() -> std::result::Result<Box<dyn Net>, String> + Send + 'static, source: impl Fn(&manifest::Window, Arc<Sight>) -> Box<dyn Source> + Send + 'static, there: impl Fn(&[&manifest::Window]) -> Vec<bool> + Send + 'static, front: impl Fn(&[&manifest::Window]) -> Option<usize> + Send + 'static, overlay: bool) -> std::result::Result<(), String> {
    // Whole until the end: it keeps others out of the folder.
    let kept: Home = home.into();
    let home = std::path::absolute(&kept.folder).map_err(|e| e.to_string())?;
    let (plugins, data) = (home.join("plugins"), home.join("data"));
    live::real_pixels();
    if other(&data) { return Ok(()); }
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    // Without a log the program does all else.
    let journal = Journal::begin_with(&data, &home, program.as_deref()).unwrap_or_default();
    journal.guard();
    for t in &kept.told { journal.say(|| t.clone()); }
    let desk = Desk::new();
    let (send, line) = std::sync::mpsc::channel();
    let (d, at) = (desk.clone(), (plugins, data.clone()));
    let (exe, tray) = (program.as_ref().map(|p| p.join("buoy.exe")), desk.tray.clone());
    let named = kept.named.then_some(home);
    let again = move || {
        let exe = exe.as_ref().ok_or("no program")?;
        std::process::Command::new(exe).arg("--anew").args(named.iter().flat_map(|h| [std::ffi::OsStr::new("--home"), h.as_os_str()])).spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
        // SAFETY: a plain call.
        unsafe { PostMessageW(Some(HWND(*lock(&tray) as _)), LEAVE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())
    };
    // The painter for the previews belongs to one thread, so the program is made in the one where it runs.
    let log = journal.clone();
    let program = std::thread::spawn(move || {
        let (shelf, guides, shown) = (d.shelf.clone(), d.guides.clone(), d.clone());
        let (p, line) = Program::new(World { plugins: at.0, data: at.1, shelf, guides, overlay, source: Box::new(source), there: Box::new(there), front: Box::new(front), pad: Box::new(live::pad::there), net: Box::new(net), shop: shop.unwrap_or_else(shop::ours), community, journal: log, reveal: Box::new(reveal), program, phone: false, again: Box::new(again), out: Box::new(move |t| d.post(t)), show: Box::new(move |whole| shown.show(whole)) });
        let _ = send.send(line);
        p.run();
    });
    let line = line.recv().map_err(|e| e.to_string())?;
    let done = run(line.clone(), journal.clone(), desk, data).map_err(|e| e.message());
    if let Err(e) = &done { journal.say(|| format!("! the window: {e}")); }
    line.tell(Msg::Quit);
    let ended = program.join().map_err(|_| "Buoy 意外退出，重新打开就行".to_string());
    // One that fell did not end as it should.
    if ended.is_ok() { journal.end(); } else { journal.flush(); }
    done.and(ended)
}
/// As build.rs has put it in, in the size that is asked for: a small one is another picture than a large one.
fn icon(side: SYSTEM_METRICS_INDEX) -> Result<HICON> {
    // SAFETY: plain calls.
    unsafe { LoadImageW(Some(HINSTANCE(GetModuleHandleW(None)?.0)), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(side), GetSystemMetrics(side), LR_DEFAULTCOLOR).map(|h| HICON(h.0)) }
}
/// When it is only tried out no window comes up.
fn reveal(file: &Path) { if std::env::var_os("BUOY_ASIDE").is_none() { machine::reveal(file); } }

/// Shows the window and serves it until the program is to end.
fn run(line: Line, journal: Journal, desk: Desk, data: PathBuf) -> Result<()> {
    // SAFETY: plain calls; all windows belong to this thread, and what they use lives in `APP` until the loop has ended.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let (large, icon) = (icon(SM_CXICON)?, icon(SM_CXSMICON)?);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray), hInstance: inst, lpszClassName: TRAY, ..Default::default() });
        let (r, g, b) = GROUND;
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(window), hInstance: inst, lpszClassName: WINDOW, hIcon: large, hIconSm: icon, hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: CreateSolidBrush(COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, TRAY, &HSTRING::from(data.as_path()), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        *lock(&desk.tray) = h.0 as isize;
        let a = App { line, journal, desk, data, tray: h, icon, bar: RegisterWindowMessageW(w!("TaskbarCreated")), window: Cell::new(HWND::default()), seen: Cell::new(true), view: RefCell::new(None), on_game: RefCell::new(None), said_at: Cell::new(None), asked: RefCell::new(None), failed: Cell::new(None), minutes: Cell::new(0), worked: RefCell::default() };
        SetTimer(Some(h), MINUTE, 60_000, None);
        APP.with(|s| *s.borrow_mut() = Some(Rc::new(a)));
        if let Some(a) = app() { a.show_icon(NIM_ADD); a.open()?; }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        if let Some(a) = app() { a.close(); a.show_icon(NIM_DELETE); *lock(&a.desk.tray) = 0; }
        APP.with(|s| *s.borrow_mut() = None);
        let _ = DestroyWindow(h);
    }
    Ok(())
}

/// A folder in `all` that no browser holds. One that was closed just now takes about ten seconds to end, and a new one on its folder waits
/// for that or is refused. The page keeps nothing there, so any will do, and those left over go.
fn free(all: &Path) -> PathBuf {
    // It lets others read its lock, but not write.
    let held = |d: &Path| std::fs::File::options().write(true).open(d.join("EBWebView/lockfile")).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
    let own = (0..).map(|n: u32| all.join(n.to_string())).find(|d| !held(d)).expect("numbers do not run out");
    for d in std::fs::read_dir(all).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| *d != own) {
        // Up to 0.3.6 the browser lay in `all` itself.
        if !held(if d.ends_with("EBWebView") { all } else { &d }) { let _ = std::fs::remove_dir_all(&d); }
    }
    own
}

/// The browser also makes everything as much larger as the player has set texts to be in Windows, in percent.
fn texts() -> i32 {
    let (mut v, mut n) = (0u32, 4);
    // SAFETY: `v` has the four bytes that are asked for.
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    if r.is_ok() { v.clamp(100, 225) as i32 } else { 100 }
}
fn scaled((w, h): (i32, i32), dpi: u32) -> (i32, i32) { let of = |v: i32| v * dpi as i32 / 96 * texts() / 100; (of(w), of(h)) }
fn text(p: PWSTR) -> String { take_pwstr(p) }

impl App {
    // ---- the icon

    fn show_icon(&self, what: NOTIFY_ICON_MESSAGE) {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.tray, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: ICON, hIcon: self.icon, ..Default::default() };
        for (to, c) in n.szTip.iter_mut().zip("Buoy".encode_utf16()) { *to = c; }
        // SAFETY: a plain call.
        let _ = unsafe { Shell_NotifyIconW(what, &n) };
    }
    fn menu(self: &Rc<Self>) {
        // SAFETY: plain calls; the menu is gone before this ends. Without the window in front it would not close by itself.
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(m, MF_STRING, 1, w!("打开"));
            let _ = AppendMenuW(m, MF_STRING, 2, w!("退出"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.tray);
            let did = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, self.tray, None);
            let _ = DestroyMenu(m);
            match did.0 { 1 => { let _ = self.open(); } 2 => { self.journal.say(|| "ends: he has chosen so at the icon".into()); PostQuitMessage(0) } _ => {} }
        }
    }

    // ---- the window

    fn open(self: &Rc<Self>) -> Result<()> {
        let h = self.window.get();
        // He wants all of it: what lay on the game is the whole window again.
        if self.on_game.borrow().is_some() { self.lift(true); self.tell_page(r#"{"zone":false}"#); return Ok(()); }
        // SAFETY: plain calls.
        unsafe {
            if !h.is_invalid() {
                if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
                let _ = SetForegroundWindow(h);
                return Ok(());
            }
        }
        self.make(true)
    }
    /// The window and its browser. Not `seen`: nobody sees it until the page has said that it is to lie on the game.
    fn make(self: &Rc<Self>, seen: bool) -> Result<()> {
        // SAFETY: plain calls.
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            // Where the mouse is: the player has just started it there.
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let on = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(on, &mut i);
            let (mut dpi, mut other) = (96, 96);
            let _ = GetDpiForMonitor(on, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
            let (r, (w, hi)) = (i.rcWork, scaled(SIZE, dpi));
            let (w, hi) = (w.min(r.right - r.left), hi.min(r.bottom - r.top));
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, WINDOW, w!("Buoy"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, (r.left + r.right - w) / 2, (r.top + r.bottom - hi) / 2, w, hi, None, None, Some(inst), None)?;
            self.window.set(h);
            let dark = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            // Only when it is tried out: beside the screen, and nothing loses its focus.
            if std::env::var_os("BUOY_ASIDE").is_some() { let _ = SetWindowPos(h, None, -20000, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); if seen { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); } }
            else if seen { let _ = ShowWindow(h, SW_SHOWNORMAL); let _ = SetForegroundWindow(h); }
        }
        self.seen.set(true);
        self.journal.say(|| if seen { "the window opens" } else { "the page is made, for what is said where he is" }.into());
        self.line.tell(Msg::Window(true));
        self.browse()
    }
    // ---- on the game

    /// He has pressed the key for what is said where he is. The page hears of it from the program and answers; pressed again while the
    /// window lies there, the page takes it away.
    fn call(self: &Rc<Self>) -> Result<()> {
        if self.on_game.borrow().is_some() { return Ok(()); }
        let before = self.before();
        let (absent, away) = (matches!(before, Before::Absent), matches!(before, Before::Away(_)));
        *self.on_game.borrow_mut() = Some(OnGame { before, on: false });
        if absent { return self.make(false); }
        // For a window that is put away the program makes nothing.
        if away { self.line.tell(Msg::Window(true)); }
        Ok(())
    }
    fn before(&self) -> Before {
        let h = self.window.get();
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: plain calls.
        unsafe { if h.is_invalid() { Before::Absent } else { let _ = GetWindowPlacement(h, &mut p); if IsIconic(h).as_bool() { Before::Away(p) } else { Before::There(p) } } }
    }
    /// Where it lies on the game; without one, on the screen where the mouse is. It grows from the point where the panel stands that shows
    /// some of what is said, to the same sides, and stays within the game; while no such panel was shown, at the right.
    fn beside_game(&self) -> RECT {
        let g = live::game_at().map(|g| RECT { left: g.x, top: g.y, right: g.x + g.w as i32, bottom: g.y + g.h as i32 }).unwrap_or_else(|| {
            let (mut p, mut i) = (POINT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
            // SAFETY: plain calls with places to write to.
            unsafe { let _ = GetCursorPos(&mut p); let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut i); }
            i.rcWork
        });
        let (gw, gh, (wide, high, right, top)) = (g.right - g.left, g.bottom - g.top, ON_GAME);
        // SAFETY: a plain call.
        let least = scaled((NARROWEST, 0), unsafe { GetDpiForWindow(self.window.get()) }).0.min(gw / 2);
        let (w, h) = (((gw as f64 * wide) as i32).max(least), (gh as f64 * high) as i32);
        let (x, y) = match self.said_at.get() { Some(hang) => hang.grown((g.left, g.top, gw, gh), (w, h)), None => (g.right - (gw as f64 * right) as i32 - w, g.top + (gh as f64 * top) as i32) };
        RECT { left: x, top: y, right: x + w, bottom: y + h }
    }
    fn dress(&self, on_game: bool) {
        let h = self.window.get();
        let (style, more, ground) = if on_game { (WS_POPUP | WS_CLIPCHILDREN, WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, 0) } else { (WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, WS_EX_NOREDIRECTIONBITMAP, 255) };
        // SAFETY: plain calls.
        unsafe {
            SetWindowLongPtrW(h, GWL_STYLE, style.0 as isize);
            SetWindowLongPtrW(h, GWL_EXSTYLE, more.0 as isize);
            // On the game only the plate of the page is seen, and the game around its corners and through it.
            let (r, g, b) = GROUND;
            if let Some(c) = self.view.borrow().as_ref().and_then(|v| v.0.cast::<ICoreWebView2Controller2>().ok()) { let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: ground, R: r, G: g, B: b }); }
        }
    }
    /// Nobody sees the window while it changes its shape.
    fn cloak(&self, on: bool) { let on = BOOL(on as i32); let _ = unsafe { DwmSetWindowAttribute(self.window.get(), DWMWA_CLOAK, &on as *const _ as _, 4) }; }
    /// The page has found a place: the window lies on the game and takes what he types, and the game goes on being read.
    fn lay(&self) {
        let h = self.window.get();
        if h.is_invalid() { return; }
        // The page may also come here by itself, with the window open.
        let before = self.before();
        if std::mem::replace(&mut self.on_game.borrow_mut().get_or_insert(OnGame { before, on: false }).on, true) { return; }
        let (r, aside) = (self.beside_game(), std::env::var_os("BUOY_ASIDE").is_some());
        self.cloak(true);
        // SAFETY: plain calls.
        unsafe {
            if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
            self.dress(true);
            let x = if aside { -20000 } else { r.left };
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE);
            self.cloak(false);
            live::lie_on_game(Some(h.0 as isize));
            if !aside { let _ = SetForegroundWindow(h); }
        }
        self.journal.say(|| format!("the window lies on the game at {}, {}, {} x {}", r.left, r.top, r.right - r.left, r.bottom - r.top));
    }
    /// It leaves the game and is as it was before, or with `whole` there as a window in front.
    fn lift(&self, whole: bool) {
        let Some(z) = self.on_game.borrow_mut().take() else { return };
        let h = self.window.get();
        if h.is_invalid() { return; }
        live::lie_on_game(None);
        self.journal.say(|| if whole { "the window leaves the game and is whole" } else { "the window leaves the game" }.into());
        // SAFETY: plain calls.
        unsafe {
            let seen = IsWindowVisible(h).as_bool();
            if matches!(z.before, Before::Absent) && !whole { return PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap_or(()); }
            // It never lay there, and is put away as before.
            if !z.on { if !whole && matches!(z.before, Before::Away(_)) { self.line.tell(Msg::Window(false)); } if !whole { return; } }
            self.cloak(true);
            // The game is in front again before the window is back where it was.
            if z.on && !whole { let _ = ShowWindow(h, SW_HIDE); }
            self.dress(false);
            let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            match z.before {
                Before::Absent => {
                    let (mut r, mut dpi, mut other) = (RECT::default(), 96, 96);
                    let on = MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY);
                    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    let _ = GetMonitorInfoW(on, &mut i);
                    let _ = GetDpiForMonitor(on, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
                    std::mem::swap(&mut r, &mut i.rcWork);
                    let (w, hi) = scaled(SIZE, dpi);
                    let (w, hi) = (w.min(r.right - r.left), hi.min(r.bottom - r.top));
                    let _ = SetWindowPos(h, None, (r.left + r.right - w) / 2, (r.top + r.bottom - hi) / 2, w, hi, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                Before::Away(mut p) | Before::There(mut p) => {
                    let away = p.showCmd == SW_SHOWMINIMIZED.0 as u32;
                    p.showCmd = (if whole { if away { SW_RESTORE } else { SW_SHOWNORMAL } } else if away { SW_SHOWMINNOACTIVE } else if seen || z.on { SW_SHOWNOACTIVATE } else { SW_HIDE }).0 as u32;
                    let _ = SetWindowPlacement(h, &p);
                    // Windows brings back to a screen what was beside all of them.
                    if std::env::var_os("BUOY_ASIDE").is_some() { let _ = SetWindowPos(h, None, -20000, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                    // Below the game, as it was while he played.
                    let front = GetForegroundWindow();
                    if !whole && !away && !front.is_invalid() && front != h { let _ = SetWindowPos(h, Some(front), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                }
            }
            self.cloak(false);
            if whole { let _ = ShowWindow(h, SW_SHOWNORMAL); let _ = SetForegroundWindow(h); }
        }
    }
    fn tell_page(&self, json: &str) {
        let Some((_, v)) = self.view.borrow().clone() else { return };
        // SAFETY: a plain call.
        let _ = unsafe { v.PostWebMessageAsJson(&HSTRING::from(json)) };
    }

    /// Now and then: what the program and its page take of the PC.
    fn load(&self) {
        let pages = || -> Result<Vec<u32>> {
            let Some((_, v)) = self.view.borrow().clone() else { return Ok(vec![]) };
            // SAFETY: plain calls with places to write to.
            unsafe {
                let all = v.cast::<ICoreWebView2_2>()?.Environment()?.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
                let (mut n, mut ids) = (0, vec![]);
                all.Count(&mut n)?;
                for i in 0..n { let mut id = 0; all.GetValueAtIndex(i)?.ProcessId(&mut id)?; ids.push(id as u32); }
                Ok(ids)
            }
        };
        let (now, (busy, memory)) = (Instant::now(), machine::load());
        let pages: BTreeMap<u32, (u64, u64)> = pages().unwrap_or_default().into_iter().filter_map(|id| Some((id, machine::load_of_page(id)?))).collect();
        let (since, before, each) = self.worked.replace((Some(now), busy, pages.iter().map(|p| (*p.0, p.1.0)).collect()));
        let worked: u64 = pages.iter().map(|(id, l)| l.0.saturating_sub(each.get(id).copied().unwrap_or(0))).sum();
        let (ms, mb) = (since.map_or(self.journal.age(), |t| t.elapsed().as_millis() as u64).max(1), |b: u64| b >> 20);
        self.journal.say(|| format!("load: the program {:.1} % of a core, {} MB; its page {:.1} %, {} MB in {} processes; the PC's memory {} % full{}", (busy - before) as f64 * 100.0 / ms as f64, mb(memory), worked as f64 * 100.0 / ms as f64, mb(pages.values().map(|l| l.1).sum()), pages.len(), machine::memory_used(), machine::free(&self.data).map_or(String::new(), |n| format!(", {} GB free on the disk", n >> 30))));
    }
    /// Begins the browser for the window.
    fn browse(self: &Rc<Self>) -> Result<()> {
        let options = CoreWebView2EnvironmentOptions::default();
        // SAFETY: called before anybody else has them. All handlers run on this thread, while it waits for messages.
        unsafe {
            options.set_language("zh-CN".into());
            options.set_additional_browser_arguments("--disable-background-networking --disable-component-update".into());
            let options: ICoreWebView2EnvironmentOptions = options.into();
            let me = self.clone();
            let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, env| {
                let done = r.and_then(|()| env.ok_or_else(|| E_POINTER.into())).and_then(|env: ICoreWebView2Environment| {
                    let (h, own) = (me.window.get(), env.clone());
                    if h.is_invalid() { return Ok(()); }
                    let mut version = PWSTR::null();
                    if env.BrowserVersionString(&mut version).is_ok() { let v = text(version); me.journal.say(|| format!("the browser is there, WebView2 {v}, {} ms after the log began", me.journal.age())); }
                    let app = me.clone();
                    env.CreateCoreWebView2Controller(h, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| {
                        let done = r.and_then(|()| c.ok_or_else(|| E_POINTER.into())).and_then(|c: ICoreWebView2Controller| {
                            // Closed before the browser was there.
                            if app.window.get() != h { return c.Close(); }
                            app.fill(&own, c)
                        });
                        if let Err(e) = &done { app.complain(e); }
                        Ok(())
                    })))
                });
                if let Err(e) = &done { me.complain(e); }
                Ok(())
            }));
            SetTimer(Some(self.tray), EMPTY, 15_000, None);
            CreateCoreWebView2EnvironmentWithOptions(None, &HSTRING::from(free(&self.data.join("browser")).as_path()), &options, &made)
        }
    }
    fn complain(&self, e: &windows::core::Error) {
        // Closing the window while it is being made is no fault.
        if self.window.get().is_invalid() { return; }
        self.journal.say(|| format!("! the page: {}", e.message()));
        if std::env::var_os("BUOY_ASIDE").is_some() { return; }
        // SAFETY: a plain call.
        unsafe { MessageBoxW(Some(self.window.get()), &HSTRING::from(format!("窗口打不开：{}", e.message())), w!("Buoy"), MB_ICONERROR); }
    }
    fn fill(self: &Rc<Self>, env: &ICoreWebView2Environment, c: ICoreWebView2Controller) -> Result<()> {
        // SAFETY: plain calls; as above for the handlers.
        unsafe {
            let v = c.CoreWebView2()?;
            let s = v.Settings()?;
            s.SetAreDefaultContextMenusEnabled(false)?;
            s.SetIsStatusBarEnabled(false)?;
            s.SetIsZoomControlEnabled(false)?;
            s.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
            s.SetAreDefaultScriptDialogsEnabled(false)?;
            if let Ok(s) = s.cast::<ICoreWebView2Settings3>() { s.SetAreBrowserAcceleratorKeysEnabled(false)?; }
            if let Ok(s) = s.cast::<ICoreWebView2Settings4>() { s.SetIsPasswordAutosaveEnabled(false)?; s.SetIsGeneralAutofillEnabled(false)?; }
            if let Ok(s) = s.cast::<ICoreWebView2Settings5>() { s.SetIsPinchZoomEnabled(false)?; }
            if let Ok(s) = s.cast::<ICoreWebView2Settings6>() { s.SetIsSwipeNavigationEnabled(false)?; }
            if let Ok(s) = s.cast::<ICoreWebView2Settings8>() { s.SetIsReputationCheckingRequired(false)?; }
            // The page says itself where the window can be dragged.
            if let Ok(s) = s.cast::<ICoreWebView2Settings9>() { s.SetIsNonClientRegionSupportEnabled(true)?; }
            let (r, g, b) = GROUND;
            if let Ok(c) = c.cast::<ICoreWebView2Controller2>() { c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: r, G: g, B: b })?; }
            if let Ok(c) = c.cast::<ICoreWebView2Controller4>() { c.SetAllowExternalDrop(false)?; }

            let mut token = 0;
            v.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            let (shelf, env, log) = (self.desk.shelf.clone(), env.clone(), self.journal.clone());
            v.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let uri = text(uri);
                let found = uri.strip_prefix(ORIGIN).and_then(|p| page(p.split(['?', '#']).next().unwrap_or(""), &shelf));
                // A picture may have gone while it was asked for; a file of the page's own is always there.
                if found.is_none() { let p = uri.strip_prefix(ORIGIN).unwrap_or("elsewhere"); log.say(|| format!("{}the page asked for {}, which is not there", if p.starts_with("shelf/") || p == "favicon.ico" { "" } else { "! " }, journal::id(p))); }
                let (code, kind, bytes) = found.map_or((404, "text/plain", vec![]), |(k, b)| (200, k, b));
                let head = format!("Content-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; font-src 'self'");
                args.SetResponse(&env.CreateWebResourceResponse(SHCreateMemStream(Some(&bytes)).as_ref(), code, w!("OK"), &HSTRING::from(head))?)
            })), &mut token)?;
            v.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                if !text(uri).starts_with(ORIGIN) { args.SetCancel(true)?; }
                Ok(())
            })), &mut token)?;
            let log = self.journal.clone();
            v.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let (Some(args), mut good, mut why) = (args, BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS::default()) else { return Ok(()) };
                args.IsSuccess(&mut good)?;
                args.WebErrorStatus(&mut why)?;
                if !good.as_bool() { log.say(|| format!("! the page did not load, reason {}", why.0)); }
                Ok(())
            })), &mut token)?;
            v.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |a| a.SetHandled(true)))), &mut token)?;
            let me = self.clone();
            v.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut m = PWSTR::null();
                args.WebMessageAsJson(&mut m)?;
                if let Ok(v) = serde_json::from_str(&text(m)) { me.heard(v); }
                Ok(())
            })), &mut token)?;
            let me = self.clone();
            v.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let (mut kind, mut why, mut code) = (COREWEBVIEW2_PROCESS_FAILED_KIND::default(), COREWEBVIEW2_PROCESS_FAILED_REASON::default(), 0);
                if let Some(a) = args {
                    a.ProcessFailedKind(&mut kind)?;
                    if let Ok(a) = a.cast::<ICoreWebView2ProcessFailedEventArgs2>() { a.Reason(&mut why)?; a.ExitCode(&mut code)?; }
                }
                me.journal.say(|| format!("! the browser: a process of kind {} fell, reason {}, code {code:#x}", kind.0, why.0));
                // Others are begun anew by the browser itself.
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED { let _ = PostMessageW(Some(me.window.get()), SHOW, WPARAM(0), LPARAM(0)); }
                Ok(())
            })), &mut token)?;
            *self.view.borrow_mut() = Some((c.clone(), v.clone()));
            self.fit();
            c.SetIsVisible(true)?;
            v.Navigate(&HSTRING::from(ORIGIN))?;
            if GetForegroundWindow() == self.window.get() { let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC); }
        }
        Ok(())
    }
    /// As large as the window.
    fn fit(&self) {
        // SAFETY: a plain call.
        let hidden = unsafe { IsIconic(self.window.get()) }.as_bool();
        let changed = self.seen.replace(!hidden) == hidden;
        if changed {
            self.journal.say(|| if hidden { "the window is put away" } else { "the window is back" }.into());
            self.line.tell(Msg::Window(!hidden));
        }
        let Some((c, v)) = self.view.borrow().clone() else { return };
        let mut r = RECT::default();
        // SAFETY: plain calls.
        unsafe {
            let _ = c.SetIsVisible(!hidden);
            // Put away, it needs its memory least of all: the browser gives back what it can while he plays, and takes it again when the
            // window is back. An older browser does not know this and keeps it.
            if changed && let Ok(v) = v.cast::<ICoreWebView2_19>() { let _ = v.SetMemoryUsageTargetLevel(if hidden { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL }); }
            if !hidden && GetClientRect(self.window.get(), &mut r).is_ok() { let _ = c.SetBounds(r); }
        }
    }
    fn news(&self) {
        let Some((_, v)) = self.view.borrow().clone() else { return };
        let t = HSTRING::from(lock(&self.desk.news).as_str());
        // SAFETY: a plain call.
        if !t.is_empty() { let _ = unsafe { v.PostWebMessageAsJson(&t) }; }
    }
    /// The browser and the window go; the program goes on if there is a game to guide.
    fn close(&self) {
        let view = self.view.borrow_mut().take();
        // SAFETY: plain calls.
        if let Some((c, _)) = view { let _ = unsafe { c.Close() }; }
        let h = self.window.replace(HWND::default());
        if h.is_invalid() { return; }
        let _ = unsafe { DestroyWindow(h) };
        self.line.tell(Msg::Window(false));
    }

    // ---- what the page wants

    fn heard(&self, v: Value) {
        let h = self.window.get();
        // SAFETY: plain calls.
        unsafe {
            match v["do"].as_str().unwrap_or_default() {
                "shown" => {
                    let _ = KillTimer(Some(self.tray), EMPTY);
                    // A page that has begun anew knows nothing of what lay on the game.
                    if self.on_game.borrow().as_ref().is_some_and(|z| z.on) { self.lift(false); }
                    self.line.tell(Msg::Do(v));
                }
                "close" => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                "minimize" => { let _ = ShowWindow(h, SW_MINIMIZE); }
                // With what is said at one place it lies on the game, or no longer; the program hears of it too.
                "zone" => { if v["on"] == true { self.said_at.set(Hang::read(&v["at"])); self.lay(); } else { self.lift(v["whole"] == true); } self.line.tell(Msg::Do(v)); }
                // In the player's own browser, and nowhere but there.
                "visit" => if let Some(to) = v["to"].as_str().filter(|t| crate::page::known(t)) { ShellExecuteW(Some(h), w!("open"), &HSTRING::from(to), None, None, SW_SHOWNORMAL); }
                // A dialog waits for messages itself, and the browser allows that only outside of its own.
                "import" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                "export" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                "add" if v["how"] == "file" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                "ground" if v["how"] == "own" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                _ => self.line.tell(Msg::Do(v)),
            }
        }
    }
    fn ask(&self) {
        let Some(mut v) = self.asked.borrow_mut().take() else { return };
        let import = v["do"] == "import";
        let as_name = (v["do"] == "export").then(|| v["name"].as_str().unwrap_or_default().replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], ""));
        let kinds = if import || as_name.is_some() { if v["to"] == "route" { (w!("路线"), w!("*.json")) } else if v["to"] == "map" { (w!("地图"), w!("*.json")) } else { (w!("进度"), w!("*.json")) } } else if v["do"] == "add" { (w!("插件包"), w!("*.zip")) } else { (w!("图片"), w!("*.png;*.jpg;*.jpeg;*.webp")) };
        let Some(file) = self.pick(kinds, as_name.as_deref()) else { return };
        if import {
            // The page would only pass it on.
            let text = std::fs::metadata(&file).and_then(|m| if m.len() > 4 << 20 { Ok(None) } else { std::fs::read(&file).map(|b| Some(written(b))) });
            match text { Ok(Some(t)) => v = imported(&v, t), Ok(None) => v = json!({ "do": "say", "text": "文件太大" }), Err(e) => { self.journal.say(|| format!("! a file to import not read: {e}")); v = json!({ "do": "say", "text": "这个文件打不开" }) } }
        } else { v[if as_name.is_some() { "to" } else { "file" }] = json!(file); }
        self.line.tell(Msg::Do(v));
    }
    /// A file of the player's, or with `as_name` where to save one that is called so at first.
    fn pick(&self, (name, what): (PCWSTR, PCWSTR), as_name: Option<&str>) -> Option<PathBuf> {
        // SAFETY: plain calls; the list of kinds outlives the dialog.
        unsafe {
            let d: IFileDialog = CoCreateInstance(if as_name.is_some() { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Some(n) = as_name { d.SetFileName(&HSTRING::from(n)).ok()?; d.SetDefaultExtension(w!("json")).ok()?; }
            let kinds = [COMDLG_FILTERSPEC { pszName: name, pszSpec: what }];
            d.SetFileTypes(&kinds).ok()?;
            d.Show(Some(self.window.get())).ok()?;
            let p = d.GetResult().and_then(|i| i.GetDisplayName(SIGDN_FILESYSPATH)).ok()?;
            Some(PathBuf::from(text(p)))
        }
    }
}

/// What the page's order to import becomes once the file is read: it still says which plugin it is for.
fn imported(v: &Value, text: String) -> Value {
    if v["to"] == "route" { json!({ "do": "map", "in": v["in"], "what": "route", "value": text }) } else { json!({ "do": "page", "in": v["in"], "plugin": v["plugin"], "id": "import", "value": text }) }
}

/// A text file as it was written: a spreadsheet in Chinese saves its tables in the old way of this Windows.
fn written(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap_or_else(|e| {
        let b = e.into_bytes();
        // SAFETY: the buffer is as long as the first call says.
        unsafe {
            let mut to = vec![0; MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &b, None).max(0) as usize];
            MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &b, Some(&mut to));
            String::from_utf16_lossy(&to)
        }
    })
}

unsafe extern "system" fn tray(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return unsafe { DefWindowProcW(h, m, w, l) } };
    match m {
        SHOW => { let _ = a.open(); }
        CALL => { let _ = a.call(); }
        NEWS => a.news(),
        LEAVE => { a.journal.say(|| "ends: it has begun anew".into()); unsafe { PostQuitMessage(0) } }
        WM_TIMER if w.0 == MINUTE => { let n = a.minutes.get(); a.minutes.set(n + 1); if n % 10 == 0 { a.load(); } }
        WM_TIMER if w.0 == EMPTY => { let _ = unsafe { KillTimer(Some(h), EMPTY) }; if !a.window.get().is_invalid() { a.journal.say(|| "! the window is still empty after 15 s".into()); } }
        ICON => match l.0 as u32 & 0xffff { WM_LBUTTONUP => { let _ = a.open(); } WM_RBUTTONUP => a.menu(), _ => {} },
        // Windows is about to end: what is not written yet has to be.
        WM_ENDSESSION if w.0 != 0 => { a.journal.say(|| "ends: Windows ends".into()); a.line.tell(Msg::Quit); a.journal.end(); }
        m if m == a.bar => a.show_icon(NIM_ADD),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: what `l` points to is as Windows describes it for each message.
    unsafe {
        let normal = || DefWindowProcW(h, m, w, l);
        let Some(a) = app().filter(|a| a.window.get() == h || m == WM_NCCALCSIZE || m == WM_GETMINMAXINFO) else { return normal() };
        match m {
            // No title: the page goes up to the edge. The other edges stay as they are, so that the window can be sized there.
            WM_NCCALCSIZE if w.0 != 0 => {
                let r = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                let top = r.top;
                normal();
                let dpi = GetDpiForWindow(h);
                let beyond = if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) } else { 0 };
                r.top = top + beyond;
            }
            WM_GETMINMAXINFO if a.on_game.borrow().is_some() => {}
            WM_GETMINMAXINFO => { let (x, y) = scaled(LEAST, GetDpiForWindow(h)); let i = &mut *(l.0 as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: x.min(i.ptMaxSize.x), y: y.min(i.ptMaxSize.y) }; }
            WM_SIZE => a.fit(),
            WM_MOVE | WM_MOVING => { if let Some((c, _)) = &*a.view.borrow() { let _ = c.NotifyParentWindowPositionChanged(); } }
            WM_SETFOCUS => { if let Some((c, _)) = a.view.borrow().clone() { let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC); } }
            WM_DPICHANGED => { let r = *(l.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
            // What lies on the game only leaves it.
            WM_CLOSE if a.on_game.borrow().as_ref().is_some_and(|z| z.on) => { a.lift(false); a.tell_page(r#"{"zone":false}"#); }
            WM_CLOSE => {
                *a.on_game.borrow_mut() = None;
                a.close();
                let goes_on = a.desk.guides.load(Relaxed);
                a.journal.say(|| if goes_on { "the window is closed, the program goes on" } else { "ends: the window is closed" }.into());
                if !goes_on { PostQuitMessage(0); }
            }
            // The browser is gone; begun anew, but not over and over.
            SHOW => {
                let old = a.view.borrow_mut().take();
                if let Some((c, _)) = old { let _ = c.Close(); }
                if a.failed.replace(Some(Instant::now())).is_none_or(|t| t.elapsed() > Duration::from_secs(30)) { let _ = a.browse(); } else { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
            }
            ASK => a.ask(),
            _ => return normal(),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
    use std::os::windows::fs::OpenOptionsExt;

    /// All that is said opens where the panel stands that shows some of it: at the right where that is at the right, at the left once he
    /// has dragged it there, and never out of the game.
    #[test]
    fn what_is_said_opens_where_its_panel_stands() {
        let (game, size) = ((100, 50, 2560, 1440), (716, 835));
        let hang = |v: serde_json::Value| Hang::read(&v).unwrap().grown(game, size);
        // As the plugin has it: from the top right corner, 0.053 of the height from the right edge and 0.14 from the top.
        assert_eq!(hang(serde_json::json!({ "x": 0.97, "y": 0.14, "side": 1.0, "down": 0.0 })), (100 + 2483 - 716, 50 + 201));
        // Dragged to the left: it grows to the left of the point as far as the game goes, then it stays in it.
        assert_eq!(hang(serde_json::json!({ "x": 0.2, "y": 0.5, "side": 1.0, "down": 0.0 })), (100, 50 + 720 - 115));
        // Not with the game: where it stands on the screen.
        assert_eq!(hang(serde_json::json!({ "screen": [900, 300], "side": 0.0, "down": 0.0 })), (900, 300));
        assert!(Hang::read(&serde_json::json!(null)).is_none() && Hang::read(&serde_json::json!({ "x": 0.5 })).is_none());
    }

    /// Without `in` the program knows no plugin that it could give the file to.
    #[test]
    fn what_is_imported_goes_to_the_plugin_that_asked() {
        assert_eq!(imported(&json!({ "do": "import", "in": "genshin", "plugin": "collect" }), "{}".into()), json!({ "do": "page", "in": "genshin", "plugin": "collect", "id": "import", "value": "{}" }));
        assert_eq!(imported(&json!({ "do": "import", "in": "genshin", "to": "route" }), "{}".into()), json!({ "do": "map", "in": "genshin", "what": "route", "value": "{}" }));
    }

    /// The window is there at once, also when the browser of the one before is still ending.
    #[test]
    fn a_browser_never_waits_for_the_one_before() {
        let all = std::env::temp_dir().join(format!("buoy-browser-{}", std::process::id()));
        let hold = |d: &str| { let d = all.join(d).join("EBWebView"); std::fs::create_dir_all(&d).unwrap(); std::fs::File::options().write(true).create(true).truncate(true).share_mode(FILE_SHARE_READ.0).open(d.join("lockfile")).unwrap() };
        assert_eq!(free(&all), all.join("0"));
        let (before, first) = (hold(""), hold("0"));
        assert_eq!(free(&all), all.join("1"));
        assert!(all.join("EBWebView").is_dir(), "it is still in use");
        std::fs::create_dir_all(all.join("1/EBWebView")).unwrap();
        // A lock that was left behind when the power went holds nothing.
        drop((before, first));
        assert_eq!(free(&all), all.join("0"));
        assert!(!all.join("EBWebView").exists() && !all.join("1").exists() && all.join("0").is_dir());
        std::fs::remove_dir_all(&all).unwrap();
    }
}
