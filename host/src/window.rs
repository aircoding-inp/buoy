//! The program's window: a page in the browser that Windows has anyway, and the icon in the tray that stays when the window
//! is closed. Closing it ends the browser with all its processes; what is guided goes on.
//!
//! The page and all its pictures come from this program. Nothing the page asks for goes to the network.

use crate::host::Source;
use crate::journal::Journal;
use crate::live::{self, Sight};
use crate::machine;
use crate::manifest;
use crate::mark::mark;
use crate::files::Net;
use crate::picture::Image;
use crate::shop;
use crate::program::{Line, Msg, Program, Shelf, World};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*};
use windows::Win32::UI::{HiDpi::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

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
/// In units of 1/96 inch.
const SIZE: (i32, i32) = (1180, 760);
const LEAST: (i32, i32) = (980, 640);
/// Behind the page until it is there.
const GROUND: (u8, u8, u8) = (0x18, 0x20, 0x25);

const PAGE: [(&str, &str, &[u8]); 3] = [
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
];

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
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

struct App {
    line: Line,
    journal: Journal,
    desk: Desk,
    data: PathBuf,
    plugins: PathBuf,
    tray: HWND,
    icon: HICON,
    /// What Windows tells all windows when the bar with the icons is made anew.
    bar: u32,
    window: Cell<HWND>,
    view: RefCell<Option<(ICoreWebView2Controller, ICoreWebView2)>>,
    asked: RefCell<Option<Value>>,
    failed: Cell<Option<Instant>>,
}
thread_local!(static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) });
fn app() -> Option<Rc<App>> { APP.with(|a| a.try_borrow().ok()?.clone()) }

/// Before there is a window, or without one.
pub fn say(text: &str) {
    // SAFETY: a plain call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("浮标"), MB_ICONERROR); }
}

/// Another program that runs on the same folder shows its window instead. Whether there is one.
fn other(data: &Path) -> bool {
    // SAFETY: plain calls.
    unsafe {
        let Ok(h) = FindWindowW(TRAY, &HSTRING::from(data)) else { return false };
        let mut id = 0;
        GetWindowThreadProcessId(h, Some(&mut id));
        let _ = AllowSetForegroundWindow(id);
        PostMessageW(Some(h), SHOW, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// Where the program is started from anew, it waits until the one before has gone.
pub fn wait_for_the_old(home: &Path) {
    let Ok(data) = std::path::absolute(home.join("data")) else { return };
    // SAFETY: a plain call.
    for _ in 0..150 { if unsafe { FindWindowW(TRAY, &HSTRING::from(data.as_path())) }.is_err() { return; } std::thread::sleep(Duration::from_millis(100)); }
}

/// Runs the program with its window on this folder. `source`: where pictures of a game come from; `there`: which games have a
/// window now; `program`: the folder with its own files, if it may renew them.
pub fn start(home: PathBuf, program: Option<PathBuf>, net: impl Fn() -> std::result::Result<Box<dyn Net>, String> + Send + 'static, source: impl Fn(&manifest::Window, Arc<Sight>) -> Box<dyn Source> + Send + 'static, there: impl Fn(&[&manifest::Window]) -> Vec<bool> + Send + 'static, overlay: bool) -> std::result::Result<(), String> {
    let home = std::path::absolute(home).map_err(|e| e.to_string())?;
    let (plugins, data) = (home.join("plugins"), home.join("data"));
    live::real_pixels();
    if other(&data) { return Ok(()); }
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    // Without a log the program does all else.
    let journal = Journal::begin(&data, &home).unwrap_or_default();
    journal.guard();
    let desk = Desk::new();
    let (send, line) = std::sync::mpsc::channel();
    let (d, at) = (desk.clone(), (plugins.clone(), data.clone()));
    let (exe, tray) = (program.as_ref().map(|p| p.join("buoy.exe")), desk.tray.clone());
    let again = move || {
        let exe = exe.as_ref().ok_or("no program")?;
        std::process::Command::new(exe).arg("--home").arg(&home).arg("--after").spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
        // SAFETY: a plain call.
        unsafe { PostMessageW(Some(HWND(*lock(&tray) as _)), LEAVE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())
    };
    // The painter for the previews belongs to one thread, so the program is made in the one where it runs.
    let log = journal.clone();
    let program = std::thread::spawn(move || {
        let (shelf, guides) = (d.shelf.clone(), d.guides.clone());
        let (p, line) = Program::new(World { plugins: at.0, data: at.1, shelf, guides, overlay, source: Box::new(source), there: Box::new(there), net: Box::new(net), shop: shop::ours(), journal: log, reveal: Box::new(reveal), program, again: Box::new(again), out: Box::new(move |t| d.post(t)) });
        let _ = send.send(line);
        p.run();
    });
    let line = line.recv().map_err(|e| e.to_string())?;
    let done = run(line.clone(), journal.clone(), desk, plugins, data).map_err(|e| e.message());
    if let Err(e) = &done { journal.say(|| format!("! the window: {e}")); }
    line.tell(Msg::Quit);
    let ended = program.join().map_err(|_| "程序出错了，已停止".to_string());
    // One that fell did not end as it should.
    if ended.is_ok() { journal.end(); } else { journal.flush(); }
    done.and(ended)
}
/// When it is only tried out no window comes up.
fn reveal(file: &Path) { if std::env::var_os("BUOY_ASIDE").is_none() { machine::reveal(file); } }

/// Shows the window and serves it until the program is to end.
fn run(line: Line, journal: Journal, desk: Desk, plugins: PathBuf, data: PathBuf) -> Result<()> {
    // SAFETY: plain calls; all windows belong to this thread, and what they use lives in `APP` until the loop has ended.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let side = GetSystemMetrics(SM_CXICON).max(32) as u32;
        let png = Image { w: side, h: side, rgba: mark(side) }.png().unwrap_or_default();
        let icon = CreateIconFromResourceEx(&png, true, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray), hInstance: inst, lpszClassName: TRAY, ..Default::default() });
        let (r, g, b) = GROUND;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window), hInstance: inst, lpszClassName: WINDOW, hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: CreateSolidBrush(COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)), ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, TRAY, &HSTRING::from(data.as_path()), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        *lock(&desk.tray) = h.0 as isize;
        let a = App { line, journal, desk, data, plugins, tray: h, icon, bar: RegisterWindowMessageW(w!("TaskbarCreated")), window: Cell::new(HWND::default()), view: RefCell::new(None), asked: RefCell::new(None), failed: Cell::new(None) };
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

/// A file of the page or a picture from the shelf.
fn page(path: &str, shelf: &Shelf) -> Option<(&'static str, Vec<u8>)> {
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some((name, kind, built_in)) = PAGE.iter().find(|p| p.0 == path) {
        // While it is being worked on, as it is on the disk.
        let live = if cfg!(debug_assertions) { std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name)).ok() } else { None };
        return Some((kind, live.unwrap_or_else(|| built_in.to_vec())));
    }
    let at = lock(shelf).get(path.strip_prefix("shelf/")?).cloned()?;
    let b = at.read().ok()?;
    let kind = if b.starts_with(b"\x89PNG") { "image/png" } else if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else if b.get(8..12) == Some(b"WEBP") { "image/webp" } else { return None };
    Some((kind, b))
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
        for (to, c) in n.szTip.iter_mut().zip("浮标".encode_utf16()) { *to = c; }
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
            match did.0 { 1 => { let _ = self.open(); } 2 => PostQuitMessage(0), _ => {} }
        }
    }

    // ---- the window

    fn open(self: &Rc<Self>) -> Result<()> {
        let h = self.window.get();
        // SAFETY: plain calls.
        unsafe {
            if !h.is_invalid() {
                if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
                let _ = SetForegroundWindow(h);
                return Ok(());
            }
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
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, WINDOW, w!("浮标"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, (r.left + r.right - w) / 2, (r.top + r.bottom - hi) / 2, w, hi, None, None, Some(inst), None)?;
            self.window.set(h);
            let dark = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            // Only when it is tried out: beside the screen, and nothing loses its focus.
            if std::env::var_os("BUOY_ASIDE").is_some() { let _ = SetWindowPos(h, None, -20000, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); }
            else { let _ = ShowWindow(h, SW_SHOWNORMAL); let _ = SetForegroundWindow(h); }
        }
        self.line.tell(Msg::Window(true));
        self.browse()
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
            CreateCoreWebView2EnvironmentWithOptions(None, &HSTRING::from(self.data.join("browser").as_path()), &options, &made)
        }
    }
    fn complain(&self, e: &windows::core::Error) {
        // Closing the window while it is being made is no fault.
        if self.window.get().is_invalid() { return; }
        self.journal.say(|| format!("! the page: {}", e.message()));
        // SAFETY: a plain call.
        unsafe { MessageBoxW(Some(self.window.get()), &HSTRING::from(format!("窗口打不开：{}", e.message())), w!("浮标"), MB_ICONERROR); }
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
            let (shelf, env) = (self.desk.shelf.clone(), env.clone());
            v.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let uri = text(uri);
                let found = uri.strip_prefix(ORIGIN).and_then(|p| page(p.split(['?', '#']).next().unwrap_or(""), &shelf));
                let (code, kind, bytes) = found.map_or((404, "text/plain", vec![]), |(k, b)| (200, k, b));
                let head = format!("Content-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:");
                args.SetResponse(&env.CreateWebResourceResponse(SHCreateMemStream(Some(&bytes)).as_ref(), code, w!("OK"), &HSTRING::from(head))?)
            })), &mut token)?;
            v.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                args.Uri(&mut uri)?;
                if !text(uri).starts_with(ORIGIN) { args.SetCancel(true)?; }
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
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(a) = args { a.ProcessFailedKind(&mut kind)?; }
                me.journal.say(|| format!("! the browser: a process of kind {} fell", kind.0));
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
        let Some((c, _)) = self.view.borrow().clone() else { return };
        let mut r = RECT::default();
        // SAFETY: plain calls.
        unsafe {
            let hidden = IsIconic(self.window.get()).as_bool();
            let _ = c.SetIsVisible(!hidden);
            if !hidden && GetClientRect(self.window.get(), &mut r).is_ok() { let _ = c.SetBounds(r); }
        }
    }
    fn news(&self) {
        let Some((_, v)) = self.view.borrow().clone() else { return };
        let t = HSTRING::from(lock(&self.desk.news).as_str());
        // SAFETY: a plain call.
        if !t.is_empty() { let _ = unsafe { v.PostWebMessageAsJson(&t) }; }
    }
    /// The browser and the window go; the program goes on if a game is guided.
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
                "close" => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                "minimize" => { let _ = ShowWindow(h, SW_MINIMIZE); }
                "folder" => { ShellExecuteW(Some(h), w!("open"), &HSTRING::from(self.plugins.as_path()), None, None, SW_SHOWNORMAL); }
                // A dialog waits for messages itself, and the browser allows that only outside of its own.
                "import" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                "export" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                "ground" if v["how"] == "own" => { *self.asked.borrow_mut() = Some(v); let _ = PostMessageW(Some(h), ASK, WPARAM(0), LPARAM(0)); }
                _ => self.line.tell(Msg::Do(v)),
            }
        }
    }
    fn ask(&self) {
        let Some(mut v) = self.asked.borrow_mut().take() else { return };
        let import = v["do"] == "import";
        let as_name = (v["do"] == "export").then(|| v["name"].as_str().unwrap_or_default().replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], ""));
        let kinds = if import || as_name.is_some() { (w!("进度"), w!("*.json")) } else { (w!("图片"), w!("*.png;*.jpg;*.jpeg;*.webp")) };
        let Some(file) = self.pick(kinds, as_name.as_deref()) else { return };
        if import {
            // The page would only pass it on.
            let text = std::fs::metadata(&file).map_err(|e| e.to_string()).and_then(|m| if m.len() > 4 << 20 { Err("文件太大".into()) } else { std::fs::read_to_string(&file).map_err(|e| e.to_string()) });
            match text { Ok(t) => v = json!({ "do": "page", "plugin": v["plugin"], "id": "import", "value": t }), Err(e) => v = json!({ "do": "say", "text": format!("读不出来：{e}") }) }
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

unsafe extern "system" fn tray(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = app() else { return unsafe { DefWindowProcW(h, m, w, l) } };
    match m {
        SHOW => { let _ = a.open(); }
        NEWS => a.news(),
        LEAVE => unsafe { PostQuitMessage(0) },
        ICON => match l.0 as u32 & 0xffff { WM_LBUTTONUP => { let _ = a.open(); } WM_RBUTTONUP => a.menu(), _ => {} },
        // Windows is about to end: what is not written yet has to be.
        WM_ENDSESSION if w.0 != 0 => { a.line.tell(Msg::Quit); a.journal.end(); }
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
            WM_GETMINMAXINFO => { let (x, y) = scaled(LEAST, GetDpiForWindow(h)); let i = &mut *(l.0 as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: x.min(i.ptMaxSize.x), y: y.min(i.ptMaxSize.y) }; }
            WM_SIZE => a.fit(),
            WM_MOVE | WM_MOVING => { if let Some((c, _)) = &*a.view.borrow() { let _ = c.NotifyParentWindowPositionChanged(); } }
            WM_SETFOCUS => { if let Some((c, _)) = a.view.borrow().clone() { let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC); } }
            WM_DPICHANGED => { let r = *(l.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
            WM_CLOSE => { a.close(); if !a.desk.guides.load(Relaxed) { PostQuitMessage(0); } }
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
    use crate::files::Where;

    #[test]
    fn the_page_gets_what_is_its_own() {
        let shelf = Shelf::default();
        shelf.lock().unwrap().insert("p1".into(), Where::Bytes(b"\x89PNG...".as_slice().into()));
        shelf.lock().unwrap().insert("p2".into(), Where::Bytes(b"MZ".as_slice().into()));
        assert_eq!(page("", &shelf).unwrap().0, "text/html; charset=utf-8");
        assert_eq!(page("shelf/p1", &shelf).unwrap().0, "image/png");
        for bad in ["shelf/p2", "shelf/p3", "p1", "../Cargo.toml", "shelf/../p1"] { assert!(page(bad, &shelf).is_none(), "{bad}"); }
    }
}
