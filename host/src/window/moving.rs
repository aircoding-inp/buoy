//! One line in a small window while the player's things are taken over from an old folder. That has no window otherwise, and with many
//! games it takes long enough to look as if the program did not start.

use super::{GROUND, icon, scaled};
use crate::live;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};
use windows::core::{BOOL, PCWSTR, Result, w};

const MOVING: PCWSTR = w!("BuoyMoving");
const SIZE: (i32, i32) = (320, 120);
/// What is over sooner needs no word.
const SOON: Duration = Duration::from_millis(1500);

/// Does this work, which says when it begins to move things. The window is only a word about it: closed or not, the work goes on.
pub fn while_moving<T: Send>(work: impl FnOnce(&dyn Fn()) -> T + Send) -> T {
    let (moves, moved) = channel();
    std::thread::scope(|s| {
        // With `moves` the line ends when the work does.
        let t = s.spawn(move || { let moves = moves; work(&|| { let _ = moves.send(()); }) });
        if moved.recv().is_ok() && moved.recv_timeout(SOON) == Err(RecvTimeoutError::Timeout) { let _ = show(&moved); }
        t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

fn show(moved: &Receiver<()>) -> Result<()> {
    live::real_pixels();
    // SAFETY: plain calls; the window belongs to this thread and is gone before this ends.
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let (r, g, b) = GROUND;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window), hInstance: inst, lpszClassName: MOVING, hIcon: icon().unwrap_or_default(), hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: CreateSolidBrush(COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)), ..Default::default() });
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let on = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(on, &mut i);
        let (mut dpi, mut other) = (96, 96);
        let _ = GetDpiForMonitor(on, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
        let (r, (wide, high)) = (i.rcWork, scaled(SIZE, dpi));
        let (x, y) = if std::env::var_os("BUOY_ASIDE").is_some() { (-20000, 0) } else { ((r.left + r.right - wide) / 2, (r.top + r.bottom - high) / 2) };
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), MOVING, w!("Buoy"), WS_CAPTION | WS_SYSMENU, x, y, wide, high, None, None, Some(inst), None)?;
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        // The player may be in the game by now.
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut m = MSG::default();
        while moved.recv_timeout(Duration::from_millis(20)) == Err(RecvTimeoutError::Timeout) { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        // If he has not closed it.
        let _ = DestroyWindow(h);
    }
    Ok(())
}

unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: plain calls between the beginning and the end of the painting.
    unsafe {
        if m != WM_PAINT { return DefWindowProcW(h, m, w, l); }
        let (mut p, mut r) = (PAINTSTRUCT::default(), RECT::default());
        let to = BeginPaint(h, &mut p);
        let _ = GetClientRect(h, &mut r);
        let font = CreateFontW(-scaled((0, 15), GetDpiForWindow(h)).1, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Microsoft YaHei UI"));
        let had = SelectObject(to, font.into());
        SetBkMode(to, TRANSPARENT);
        SetTextColor(to, COLORREF(0x00ff_ffff));
        let mut t: Vec<u16> = "正在搬收集记录…".encode_utf16().collect();
        DrawTextW(to, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(to, had);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(h, &p);
    }
    LRESULT(0)
}
