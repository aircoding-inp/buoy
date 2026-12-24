//! One piece of the screen through GDI: a kept bitmap and BitBlt, as the finished program would do it.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

pub struct Grab { dc: HDC, dib: HBITMAP, old: HGDIOBJ, bits: *const u8, pub w: i32, pub h: i32 }
impl Grab {
    pub fn new(w: i32, h: i32) -> windows_core::Result<Grab> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(dc, dib.into());
            Ok(Grab { dc, dib, old, bits: bits as _, w, h })
        }
    }
    /// BGRA, top row first.
    pub fn take(&self, x: i32, y: i32) -> windows_core::Result<&[u8]> {
        unsafe {
            let s = GetDC(None);
            let r = BitBlt(self.dc, 0, 0, self.w, self.h, Some(s), x, y, SRCCOPY);
            ReleaseDC(None, s);
            r?;
            let _ = GdiFlush();
            Ok(std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize))
        }
    }
}
impl Drop for Grab {
    fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.dib.into()); let _ = DeleteDC(self.dc); } }
}
/// Where the round map sits, with room around it. Lengths follow the game's interface: 1 is the height of a 16:9 picture.
pub fn minimap(c: RECT) -> RECT {
    let u = ((c.bottom - c.top) as f32).min((c.right - c.left) as f32 * 9.0 / 16.0);
    let (x, y, r) = (0.1769 * u, 0.1316 * u, 0.0711 * 1.6 * u);
    RECT { left: c.left + (x - r).max(0.0) as i32, top: c.top + (y - r).max(0.0) as i32, right: c.left + (x + r) as i32, bottom: c.top + (y + r) as i32 }
}
