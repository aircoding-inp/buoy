//! Another way to read the screen, to compare with GDI: desktop duplication. Windows hands over the whole screen as a texture
//! on the graphics card, of which one piece is copied to memory. While it is open the game's picture is composed all the time.
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}, Gdi::*};
use windows_core::*;

pub struct Dupl { from: IDXGIOutputDuplication, held: bool, d3d: ID3D11Device, ctx: ID3D11DeviceContext, stage: Option<ID3D11Texture2D>, screen: RECT, w: u32, h: u32, out: Vec<u8> }
impl Dupl {
    /// For pieces of w × h of the screen the game is on.
    pub fn new(game: HWND, w: i32, h: i32) -> Result<Dupl> {
        unsafe {
            let monitor = MonitorFromWindow(game, MONITOR_DEFAULTTONEAREST);
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            // the graphics card that drives this screen
            let (adapter, output, screen) = (0..).map_while(|i| f.EnumAdapters1(i).ok()).flat_map(|a| (0..).map_while(move |j| a.EnumOutputs(j).ok().map(|o| (a.clone(), o))))
                .find_map(|(a, o)| { let d = o.GetDesc().ok()?; (d.Monitor == monitor).then_some((a, o, d.DesktopCoordinates)) }).ok_or(E_FAIL)?;
            let (mut d, mut c) = (None, None);
            D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
            let (d3d, ctx) = (d.ok_or(E_FAIL)?, c.ok_or(E_FAIL)?);
            let from = output.cast::<IDXGIOutput5>()?.DuplicateOutput1(&d3d, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM])?;
            Ok(Dupl { from, held: false, d3d, ctx, stage: None, screen, w: w as u32, h: h as u32, out: vec![0; (w * h * 4) as usize] })
        }
    }
    /// BGRA, top row first: the newest picture, or the last one again if nothing on the screen has changed since.
    pub fn take(&mut self, x: i32, y: i32) -> Result<&[u8]> {
        unsafe {
            // held until the next one is wanted; otherwise Windows copies the whole screen at every change
            if std::mem::take(&mut self.held) { self.from.ReleaseFrame()?; }
            let (mut i, mut r) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.from.AcquireNextFrame(16, &mut i, &mut r) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(e) => return Err(e),
                Ok(()) => { self.held = true; self.copy(&r.ok_or(E_FAIL)?.cast()?, (x - self.screen.left) as u32, (y - self.screen.top) as u32)?; }
            }
        }
        Ok(&self.out)
    }
    fn copy(&mut self, from: &ID3D11Texture2D, x: u32, y: u32) -> Result<()> {
        unsafe {
            if self.stage.is_none() {
                let d = D3D11_TEXTURE2D_DESC { Width: self.w, Height: self.h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
                self.d3d.CreateTexture2D(&d, None, Some(&mut self.stage))?;
            }
            let t = self.stage.as_ref().ok_or(E_FAIL)?;
            self.ctx.CopySubresourceRegion(t, 0, 0, 0, 0, from, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + self.w, bottom: y + self.h, back: 1 }));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for (r, line) in self.out.chunks_exact_mut(self.w as usize * 4).enumerate() { line.copy_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(r * m.RowPitch as usize), line.len())); }
            self.ctx.Unmap(t, 0);
            Ok(())
        }
    }
}
