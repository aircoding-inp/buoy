//! Windows.

use std::fmt::Write as _;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::{Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, *};
use windows::Win32::Storage::FileSystem::WriteFile;
use windows::Win32::System::{Diagnostics::Debug::*, LibraryLoader::*, ProcessStatus::*, Registry::*, SystemInformation::*, Threading::*};
use windows::core::{HSTRING, Interface, PCWSTR, w};

fn word(at: PCWSTR, name: PCWSTR) -> String {
    let (mut b, mut n) = ([0u16; 256], 512);
    // SAFETY: `b` has the `n` bytes that are asked for.
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, at, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    if r.is_err() { return "?".into(); }
    String::from_utf16_lossy(&b[..(n as usize / 2).min(256)]).trim_end_matches('\0').trim().into()
}
fn value(at: PCWSTR, name: PCWSTR) -> u32 {
    let (mut v, mut n) = (0u32, 4);
    // SAFETY: `v` has the four bytes that are asked for.
    let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, at, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    v
}

/// Windows, the processor, the memory, the graphics cards and the screens; a line each.
pub fn about() -> String {
    let now = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: a plain call.
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    let mut t = format!("windows {} {}.{}\nprocessor {}, {} threads\nmemory {:.0} GB", word(now, w!("DisplayVersion")), word(now, w!("CurrentBuildNumber")), value(now, w!("UBR")),
        word(w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString")), std::thread::available_parallelism().map_or(0, |n| n.get()), m.ullTotalPhys as f64 / (1u64 << 30) as f64);
    // SAFETY: plain calls on objects that live as long as they are used.
    unsafe {
        let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() else { return t };
        for a in (0..).map_while(|i| f.EnumAdapters1(i).ok()) {
            let Ok(d) = a.GetDesc1() else { continue };
            // What Windows itself draws with when there is nothing else.
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 { continue; }
            let v = a.CheckInterfaceSupport(&IDXGIDevice::IID).unwrap_or_default();
            let _ = write!(t, "\ngraphics {}, {:.0} GB, driver {}.{}.{}.{}", wide(&d.Description), d.DedicatedVideoMemory as f64 / (1u64 << 30) as f64, v >> 48 & 0xffff, v >> 32 & 0xffff, v >> 16 & 0xffff, v & 0xffff);
            for o in (0..).map_while(|i| a.EnumOutputs(i).ok()) {
                let Ok(d) = o.cast::<IDXGIOutput6>().and_then(|o| o.GetDesc1()) else { continue };
                let r = d.DesktopCoordinates;
                let _ = write!(t, "\nscreen {} x {} at {}, {}{}", r.right - r.left, r.bottom - r.top, r.left, r.top, if d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 { ", HDR" } else { "" });
            }
        }
    }
    t
}
fn wide(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }

pub fn ahead_of_utc_ms() -> i64 {
    // SAFETY: plain calls.
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    // At most a day apart, and the zones lie on quarters of an hour.
    let minutes = |t: &SYSTEMTIME| t.wHour as i64 * 60 + t.wMinute as i64;
    let day = match (l.wDay as i64 - u.wDay as i64, l.wDay > u.wDay) { (0, _) => 0, (1, _) => 1, (-1, _) => -1, (_, later) => if later { -1 } else { 1 } };
    let ahead = day * 1440 + minutes(&l) - minutes(&u);
    (ahead as f64 / 15.0).round() as i64 * 15 * 60_000
}

/// How long this program has kept a core busy in all, in milliseconds, and its memory in bytes.
pub fn load() -> (u64, u64) {
    let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: plain calls about this process itself.
    unsafe {
        let me = GetCurrentProcess();
        let _ = GetProcessTimes(me, &mut a, &mut b, &mut kernel, &mut user);
        let _ = GetProcessMemoryInfo(me, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
    }
    let ms = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) / 10_000;
    (ms(kernel) + ms(user), m.WorkingSetSize as u64)
}

/// The file for the last line, as Windows numbers it; 0: none.
static FILE: std::sync::OnceLock<&'static AtomicIsize> = std::sync::OnceLock::new();

/// Whether a run that did not end as it should fell: here none is ended from outside but by the player.
pub fn fell() -> bool { true }

/// When this process falls by a fault that is not Rust's, such as one in a graphics driver, a line says where. Windows then does what
/// it always does.
pub fn on_crash(file: &'static AtomicIsize) {
    let _ = FILE.set(file);
    // SAFETY: the function below is there as long as the program.
    unsafe { SetUnhandledExceptionFilter(Some(fallen)); }
}
/// A line of its own on the stack: nothing here may ask for memory, for that may be what is broken.
struct Short { b: [u8; 512], n: usize }
impl std::fmt::Write for Short {
    fn write_str(&mut self, s: &str) -> std::fmt::Result { let m = s.len().min(self.b.len() - self.n); self.b[self.n..self.n + m].copy_from_slice(&s.as_bytes()[..m]); self.n += m; Ok(()) }
}
unsafe extern "system" fn fallen(what: *const EXCEPTION_POINTERS) -> i32 {
    // On to whoever else wants to know.
    const ON: i32 = 0;
    let file = FILE.get().map_or(0, |f| f.swap(0, SeqCst));
    if file == 0 { return ON; }
    // SAFETY: Windows hands over what it knows of the fault; the rest are plain calls with room on this stack.
    unsafe {
        let Some(r) = what.as_ref().and_then(|w| w.ExceptionRecord.as_ref()) else { return ON };
        let mut module = HMODULE::default();
        let mut path = [0u16; 260];
        let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(r.ExceptionAddress as _), &mut module);
        let n = if module.is_invalid() { 0 } else { GetModuleFileNameW(Some(module), &mut path) as usize };
        let begin = path[..n].iter().rposition(|c| *c == b'\\' as u16).map_or(0, |i| i + 1);
        let mut t = Short { b: [0; 512], n: 0 };
        let _ = write!(t, "CRASH {:#010x} in ", r.ExceptionCode.0);
        // Names of modules are plain letters.
        for c in &path[begin..n] { let _ = t.write_char(char::from_u32(*c as u32).filter(char::is_ascii).unwrap_or('?')); }
        let _ = writeln!(t, "+{:#x}", r.ExceptionAddress as usize - module.0 as usize);
        let _ = WriteFile(HANDLE(file as _), Some(&t.b[..t.n]), None, None);
    }
    ON
}

/// How the game's window lies on its screen.
pub fn window(of: isize) -> String {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    let h = HWND(of as _);
    let Some(at) = crate::live::screen::client(h) else { return "cannot be seen".into() };
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: plain calls.
    let dpi = unsafe { let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i); GetDpiForWindow(h) };
    let r = i.rcMonitor;
    let whole = (at.x, at.y, at.right(), at.bottom()) == (r.left, r.top, r.right, r.bottom);
    format!("{} x {} at {}, {}, {} of a screen of {} x {}, scaled {} %", at.w, at.h, at.x, at.y, if whole { "all" } else { "a part" }, r.right - r.left, r.bottom - r.top, dpi * 100 / 96)
}

/// Shows a file in its folder.
pub fn reveal(file: &std::path::Path) {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    let at = HSTRING::from(file);
    // SAFETY: plain calls; the list is freed by who made it. COM is begun for this thread, or was before.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l = ILCreateFromPathW(&at);
        if !l.is_null() { let _ = SHOpenFolderAndSelectItems(l, None, 0); ILFree(Some(l)); }
    }
}

/// Nanoseconds this thread has run. `GetThreadTimes` looks only every 16 ms who has the core: a thread that a timer wakes and that is done
/// before the next look is never seen. The cycles are counted whenever a thread gets the core or loses it, by the clock that `_rdtsc` reads.
pub fn cpu() -> u64 {
    // SAFETY: reads a clock that every such processor has.
    let ticks = || unsafe { std::arch::x86_64::_rdtsc() };
    static NS: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    let ns = NS.get_or_init(|| {
        let (from, t) = (ticks(), std::time::Instant::now());
        while t.elapsed().as_millis() < 2 { std::hint::spin_loop(); }
        let gone = t.elapsed().as_nanos() as f64;
        gone / (ticks() - from).max(1) as f64
    });
    let mut n = 0;
    // SAFETY: the own thread and a place to write to.
    match unsafe { windows::Win32::System::WindowsProgramming::QueryThreadCycleTime(GetCurrentThread(), &mut n) } { Ok(()) => (n as f64 * ns) as u64, Err(_) => u64::MAX / 2 }
}

/// A file that nobody else can open as long as this one is open.
pub fn alone(at: &std::path::Path) -> std::io::Result<std::fs::File> { std::fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(at) }
/// A file that is written at its end, and by nobody else as long as it is open.
pub fn append(at: &std::path::Path) -> std::io::Result<std::fs::File> {
    const READ_AND_DELETE: u32 = 5;
    std::fs::OpenOptions::new().append(true).create(true).share_mode(READ_AND_DELETE).open(at)
}
/// Whether it is being written now.
pub fn appended(at: &std::path::Path) -> bool { std::fs::OpenOptions::new().append(true).open(at).is_err() }
/// The system's number for an open file.
pub fn number_of(f: &std::fs::File) -> isize { f.as_raw_handle() as isize }
