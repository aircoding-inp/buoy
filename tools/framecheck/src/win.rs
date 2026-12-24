//! Small helpers over Win32. Nothing here opens the game's process: its window is found by title and class, and Windows
//! itself says which process number a window belongs to.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Performance::*, SystemInformation::GetLocalTime, Threading::*};
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};
use windows_core::*;

pub type Res<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn qpc() -> i64 { let mut v = 0; unsafe { let _ = QueryPerformanceCounter(&mut v); } v }
pub fn qpf() -> i64 { let mut v = 0; unsafe { let _ = QueryPerformanceFrequency(&mut v); } v }
pub fn secs(ticks: i64) -> f64 { ticks as f64 / qpf() as f64 }
pub fn ticks(secs: f64) -> i64 { (secs * qpf() as f64) as i64 }
pub fn dpi_aware() { unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } }
pub fn arg<T: std::str::FromStr>(name: &str, or: T) -> T {
    let k = format!("--{name}=");
    std::env::args().find_map(|a| a.strip_prefix(&k).and_then(|v| v.parse().ok())).unwrap_or(or)
}
pub fn flag(name: &str) -> bool { let k = format!("--{name}"); std::env::args().any(|a| a == k) }
pub fn stamp() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
/// Seconds since anyone touched the keyboard or the mouse, in whatever window.
pub fn untouched() -> f64 {
    use windows::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::*};
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { let _ = GetLastInputInfo(&mut l); GetTickCount().wrapping_sub(l.dwTime) as f64 / 1e3 }
}
/// Nobody touches anything for minutes; the screen must not go dark meanwhile.
pub fn keep_screen_on() { use windows::Win32::System::Power::*; unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED); } }
/// CPU cycles this process has used; the times Windows keeps are too coarse for so little work.
pub fn own_cycles() -> u64 { let mut c = 0; unsafe { let _ = windows::Win32::System::WindowsProgramming::QueryProcessCycleTime(GetCurrentProcess(), &mut c); } c }
/// How many of them make a second of one core: found by being busy for 50 ms.
pub fn cycles_per_second() -> f64 {
    let (a, t) = (own_cycles(), qpc());
    while secs(qpc() - t) < 0.05 { std::hint::spin_loop(); }
    (own_cycles() - a) as f64 / secs(qpc() - t)
}

pub unsafe extern "system" fn quiet_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m { WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize), _ => DefWindowProcW(h, m, w, l) }
}
pub fn window(class: PCWSTR, title: PCWSTR, ex: WINDOW_EX_STYLE, r: RECT) -> Result<HWND> {
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        // registering a class twice fails and changes nothing
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(quiet_proc), hInstance: inst, lpszClassName: class, ..Default::default() });
        CreateWindowExW(ex, class, title, WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst), None)
    }
}
pub fn pump() {
    unsafe {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
    }
}

/// Sleeps to a point in time, precisely, while the windows of this thread stay alive.
pub struct Alarm(HANDLE);
impl Alarm {
    pub fn new() -> Result<Alarm> { unsafe { Ok(Alarm(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?)) } }
    pub fn until(&self, at: i64) -> Result<()> {
        loop {
            pump();
            let left = at - qpc();
            if left <= 0 { return Ok(()); }
            unsafe {
                SetWaitableTimer(self.0, &-((secs(left) * 1e7) as i64).max(1), 0, None, None, false)?;
                MsgWaitForMultipleObjectsEx(Some(&[self.0]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}

fn text(h: HWND, f: unsafe fn(HWND, &mut [u16]) -> i32) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { f(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn title_of(h: HWND) -> String { text(h, |h, b| unsafe { GetWindowTextW(h, b) }) }
pub fn class_of(h: HWND) -> String { text(h, |h, b| unsafe { GetClassNameW(h, b) }) }
pub fn pid_of(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p }
/// The game's picture on the screen.
pub fn client_of(h: HWND) -> Option<RECT> {
    unsafe {
        if !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() { return None; }
        let (mut r, mut o) = (RECT::default(), POINT::default());
        GetClientRect(h, &mut r).ok()?;
        ClientToScreen(h, &mut o).ok().ok()?;
        (r.right > 200 && r.bottom > 200).then_some(RECT { left: o.x, top: o.y, right: o.x + r.right, bottom: o.y + r.bottom })
    }
}
pub fn all_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as _, 4);
        if IsWindowVisible(h).as_bool() && cloaked == 0 { (*(l.0 as *mut Vec<HWND>)).push(h); }
        TRUE
    }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)); }
    v
}
pub fn is_game(title: &str, class: &str) -> bool {
    let t = title.to_lowercase().replace(' ', "");
    class == "UnrealWindow" && (t.contains("白银之城") || t.contains("silverpalace")) && !["launcher", "启动器", "crash", "monitor"].iter().any(|w| t.contains(w))
}
/// Is a program of this name running? Read from the system's list, without opening any process.
pub fn running(part_of_name: &str) -> bool {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut p).is_ok();
        let mut found = false;
        while more && !found {
            found = String::from_utf16_lossy(&p.szExeFile).contains(part_of_name);
            more = Process32NextW(s, &mut p).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

pub struct Screen { pub rect: RECT, pub hz: u32 }
pub fn screen_of(h: HWND) -> Screen {
    unsafe {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i as *mut _ as _);
        let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let _ = EnumDisplaySettingsW(PCWSTR(i.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut d);
        Screen { rect: i.monitorInfo.rcMonitor, hz: d.dmDisplayFrequency }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sees_running_programs() {
        assert!(super::running("framecheck"));
        assert!(!super::running("no such program"));
    }
    #[test]
    fn knows_the_game_from_pages_about_it() {
        assert!(super::is_game("SilverPalace  ", "UnrealWindow"));
        assert!(super::is_game("白银之城", "UnrealWindow"));
        assert!(!super::is_game("白银之城 攻略 - Edge", "Chrome_WidgetWin_1"));
        assert!(!super::is_game("SilverPalaceLauncher", "UnrealWindow"));
    }
}
