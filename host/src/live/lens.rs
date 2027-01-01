//! The picture of one window alone, as Windows gives it to recorders. What lies over that window is not on it, so none of ours has to be left
//! out of anybody's pictures. Asked of Windows, not of the game: nothing of the game's process is touched.

use super::{Number, hwnd};
use crate::picture::Rect;
use std::time::{Duration, Instant};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat};
use windows::Graphics::SizeInt32;
use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Dxgi::{Common::*, *};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop};
use windows::core::{Error, Interface, Result, factory};

/// A game that shows nothing new for so long is loading, or its window stands still; the first picture comes in any case, but later.
const NEXT: Duration = Duration::from_millis(100);
const FIRST: Duration = Duration::from_millis(400);

/// The graphics card that the window's monitor hangs on: from another one every picture would first be carried over.
pub struct Card { device: ID3D11Device, context: ID3D11DeviceContext, of: IDirect3DDevice }
// SAFETY: the device is made free-threaded, and its context is only used by whoever holds the `Screen`, one at a time.
unsafe impl Send for Card {}

impl Card {
    pub fn of(window: Number) -> Result<Card> {
        // SAFETY: plain calls; what they give is counted.
        unsafe {
            let monitor = MonitorFromWindow(hwnd(window), MONITOR_DEFAULTTONEAREST);
            let all: IDXGIFactory1 = CreateDXGIFactory1()?;
            let hangs = |a: &IDXGIAdapter1| (0..).map_while(|i| a.EnumOutputs(i).ok()).any(|o| o.GetDesc().is_ok_and(|d| d.Monitor == monitor));
            let card = (0..).map_while(|i| all.EnumAdapters1(i).ok()).find(hangs).map_or_else(|| all.EnumAdapters1(0), Ok)?;
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(&card, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (Some(device), Some(context)) = (device, context) else { return Err(E_FAIL.into()) };
            let of = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            Ok(Card { device, context, of })
        }
    }
}

/// `at`: where the game's picture begins in that of the window, which has its frame too.
pub struct Lens { of: Number, at: (i32, i32), game: (u32, u32), size: SizeInt32, pool: Direct3D11CaptureFramePool, session: GraphicsCaptureSession, /// Until the next one is wanted: as long as it is held, Windows makes no other.
    held: Option<Direct3D11CaptureFrame>, first: bool, copy: Option<(ID3D11Texture2D, u32, u32)> }
// SAFETY: as for `Card`; all else in it may go from thread to thread.
unsafe impl Send for Lens {}

impl Lens {
    /// `game`: where the game's picture is on the screen.
    pub fn new(card: &Card, of: Number, game: Rect) -> Result<Lens> {
        // Without this right Windows would draw a yellow frame around the game. Windows 10 always does.
        if GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)?.join()? != AppCapabilityAccessStatus::Allowed { return Err(E_ACCESSDENIED.into()); }
        // SAFETY: plain calls; `frame` has the size that is said.
        unsafe {
            let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(hwnd(of))?;
            let size = item.Size()?;
            let mut frame = RECT::default();
            DwmGetWindowAttribute(hwnd(of), DWMWA_EXTENDED_FRAME_BOUNDS, &mut frame as *mut _ as _, size_of::<RECT>() as u32)?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&card.of, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let lens = Lens { of, at: (game.x - frame.left, game.y - frame.top), game: (game.w, game.h), size, pool, session, held: None, first: true, copy: None };
            lens.session.SetIsBorderRequired(false)?;
            lens.session.SetIsCursorCaptureEnabled(false)?;
            lens.session.StartCapture()?;
            Ok(lens)
        }
    }
    /// Whether it still looks at this; where on the screen that is does not matter.
    pub fn fits(&self, of: Number, game: &Rect) -> bool { self.of == of && self.game == (game.w, game.h) }
    /// These parts of the game's picture, all of one moment that was not yet when they were asked for. None: nothing new came.
    pub fn take(&mut self, card: &Card, parts: &[Rect]) -> Result<Option<Vec<Vec<u8>>>> {
        if let Some(f) = self.held.take() { f.Close()?; }
        let (begun, most) = (Instant::now(), if self.first { FIRST } else { NEXT });
        let frame = loop {
            if let Ok(f) = self.pool.TryGetNextFrame() { break f; }
            if begun.elapsed() > most { return Ok(None); }
            std::thread::sleep(Duration::from_millis(1));
        };
        self.first = false;
        let frame = self.held.insert(frame);
        if frame.ContentSize()? != self.size { return Err(Error::new(E_BOUNDS, "the window has another size now")); }
        // One below the other.
        let (w, h) = (parts.iter().map(|p| p.w).max().unwrap_or(1), parts.iter().map(|p| p.h).sum::<u32>().max(1));
        // SAFETY: the copy is as large as what is laid into it, and mapped while it is read.
        unsafe {
            let of: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            if self.copy.as_ref().is_none_or(|c| c.1 < w || c.2 < h) {
                let desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
                let mut t = None;
                card.device.CreateTexture2D(&desc, None, Some(&mut t))?;
                self.copy = t.map(|t| (t, w, h));
            }
            let Some((copy, ..)) = &self.copy else { return Err(E_FAIL.into()) };
            // What of each part the window has: from where, how much, and where in the part that lies.
            let mut line = 0;
            let there: Vec<_> = parts.iter().map(|p| {
                let (x, y) = (p.x + self.at.0, p.y + self.at.1);
                let (l, t, r, b) = (x.max(0), y.max(0), (x + p.w as i32).min(self.size.Width), (y + p.h as i32).min(self.size.Height));
                let at = line;
                line += p.h;
                (at, (l < r && t < b).then(|| D3D11_BOX { left: l as u32, top: t as u32, front: 0, right: r as u32, bottom: b as u32, back: 1 }), ((l - x) as usize, (t - y) as usize))
            }).collect();
            for (at, from, (dx, dy)) in &there { if let Some(from) = from { card.context.CopySubresourceRegion(copy, 0, *dx as u32, at + *dy as u32, 0, &of, 0, Some(from)); } }
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            card.context.Map(copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let all = parts.iter().zip(&there).map(|(p, (at, from, (dx, dy)))| {
                let mut px = vec![0; p.w as usize * p.h as usize * 4];
                let Some(b) = from else { return px };
                let n = (b.right - b.left) as usize * 4;
                for y in *dy..*dy + (b.bottom - b.top) as usize {
                    let to = (y * p.w as usize + dx) * 4;
                    px[to..to + n].copy_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((*at as usize + y) * m.RowPitch as usize + dx * 4), n));
                }
                px
            }).collect();
            card.context.Unmap(copy, 0);
            Ok(Some(all))
        }
    }
}
impl Drop for Lens {
    fn drop(&mut self) { if let Some(f) = self.held.take() { let _ = f.Close(); } let _ = (self.session.Close(), self.pool.Close()); }
}
