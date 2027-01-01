//! A small window that stands in for a game: it shows a recording, takes neither focus nor clicks, and the overlay lies on it.

use super::{Sight, screen::client};
use crate::picture::Picture;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

pub const CLASS: &str = "BuoyStage";

pub struct Stage { over: Arc<AtomicBool>, thread: Option<std::thread::JoinHandle<()>> }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: passed on as it came.
    if m == WM_MOUSEACTIVATE { LRESULT(MA_NOACTIVATE as isize) } else { unsafe { DefWindowProcW(h, m, w, l) } }
}

impl Stage {
    /// In the lower right corner of the screen, so wide, 16 to 9. `picture` is asked ten times a second, with the milliseconds since the
    /// beginning; None: nothing new. In between it draws a pixel anew all the time, as a game draws its picture. Says where it is.
    pub fn open(title: &str, width: u32, sight: Arc<Sight>, mut picture: impl FnMut(u64) -> Option<Picture> + Send + 'static) -> Stage {
        let over = Arc::new(AtomicBool::new(false));
        let (o, title) = (over.clone(), HSTRING::from(title));
        let thread = std::thread::spawn(move || {
            // SAFETY: plain calls; the window belongs to this thread, and a picture outlives the call that shows it.
            unsafe {
                let Ok(inst) = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)) else { return };
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("BuoyStage"), ..Default::default() });
                let mut work = RECT::default();
                let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as _), Default::default());
                let (wide, high) = (width as i32, width as i32 * 9 / 16);
                let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, w!("BuoyStage"), &title, WS_POPUP, work.right - wide - 20, work.bottom - high - 20, wide, high, None, None, Some(inst), None) else { return };
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                sight.set_game(client(h).map(|at| (h.0 as _, at)));
                let begun = Instant::now();
                let mut asked = None;
                while !o.load(Relaxed) {
                    let now = begun.elapsed().as_millis() as u64;
                    let new = if asked.is_none_or(|a| now >= a + 100) { asked = Some(now); picture(now) } else { None };
                    let dc = GetDC(Some(h));
                    if let Some(p) = new {
                        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.at.w as i32, biHeight: -(p.at.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
                        SetStretchBltMode(dc, HALFTONE);
                        StretchDIBits(dc, 0, 0, wide, high, 0, 0, p.at.w as i32, p.at.h as i32, Some(p.px.as_ptr() as _), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, SRCCOPY);
                    } else { let _ = SetPixelV(dc, 0, 0, GetPixel(dc, 0, 0)); }
                    ReleaseDC(Some(h), dc);
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                    std::thread::sleep(Duration::from_millis(10));
                }
                sight.set_game(None);
                let _ = DestroyWindow(h);
            }
        });
        Stage { over, thread: Some(thread) }
    }
}
impl Drop for Stage {
    fn drop(&mut self) { self.over.store(true, Relaxed); if let Some(t) = self.thread.take() { let _ = t.join(); } }
}
