//! The overlay as the finished program would draw it: one window per item, DirectComposition visuals painted on the
//! CPU (WARP). Every window lets clicks through and never takes the focus.
use crate::win::window;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectComposition::*, DirectWrite::*, Dxgi::{Common::*, *}};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::*;
use windows_numerics::{Matrix3x2, Vector2};

struct Item { hwnd: HWND, surface: IDCompositionSurface, visual: IDCompositionVisual2, _target: IDCompositionTarget }
pub struct Overlay { dcomp: IDCompositionDesktopDevice, dw: IDWriteFactory, factory: ID2D1Factory1, arrow: IDCompositionVisual2, bar: Item, photo: Item, marks: Item, k: f32, _d3d: ID3D11Device }

const BAR: (f32, f32) = (500.0, 84.0);
const PHOTO: (f32, f32) = (360.0, 202.0);
const CELL: f32 = 60.0;

fn at(k: f32, x: f32, y: f32) -> Matrix3x2 { Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y } }
fn ink(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a } }
fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F { D2D_RECT_F { left: l, top: t, right: r, bottom: b } }

impl Overlay {
    /// `client` is the game's picture, `map` its round map: the marks lie over it, as they would later.
    pub fn new(client: RECT, map: RECT) -> Result<Overlay> {
        unsafe {
            let (mut d, mut c) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
            let d3d: ID3D11Device = d.ok_or(E_FAIL)?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dcomp: IDCompositionDesktopDevice = DCompositionCreateDevice2(&factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?)?;
            let (w, h) = ((client.right - client.left) as f32, (client.bottom - client.top) as f32);
            let k = (w / 1920.0).min(h / 1080.0);
            let item = |x: f32, y: f32, w: f32, h: f32, hidden_from_capture: bool| -> Result<Item> {
                let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP;
                let hwnd = window(w!("BuoyFramecheck"), w!("Buoy framecheck"), ex, RECT { left: x as i32, top: y as i32, right: (x + w).ceil() as i32, bottom: (y + h).ceil() as i32 })?;
                SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
                if hidden_from_capture { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)?; }
                let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
                let visual = dcomp.CreateVisual()?;
                let surface = dcomp.CreateSurface(w.ceil() as u32, h.ceil() as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                visual.SetContent(&surface)?;
                target.SetRoot(&visual)?;
                Ok(Item { hwnd, surface, visual, _target: target })
            };
            let (l, t) = (client.left as f32, client.top as f32);
            let bar = item(l + (w - BAR.0 * k) / 2.0, t + 16.0 * k, BAR.0 * k, BAR.1 * k, false)?;
            let photo = item(l + w - (PHOTO.0 + 20.0) * k, t + 16.0 * k, PHOTO.0 * k, PHOTO.1 * k, false)?;
            let marks = item(map.left as f32, map.top as f32, (map.right - map.left) as f32, (map.bottom - map.top) as f32, true)?;
            let arrow = dcomp.CreateVisual()?;
            let o = Overlay { dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, factory, arrow, bar, photo, marks, k, _d3d: d3d, dcomp };
            o.paint_arrow()?;
            o.paint_photo()?;
            o.paint_marks((map.right - map.left) as f32)?;
            o.text("", "")?;
            Ok(o)
        }
    }
    fn paint(&self, s: &IDCompositionSurface, f: impl Fn(&ID2D1DeviceContext, &dyn Fn(f32, f32) -> Matrix3x2) -> Result<()>) -> Result<()> {
        unsafe {
            let mut o = POINT::default();
            let dc: ID2D1DeviceContext = s.BeginDraw(None, &mut o)?;
            dc.Clear(Some(&ink(0, 0, 0, 0.0)));
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let k = self.k;
            let r = f(&dc, &|x, y| at(k, o.x as f32 + x * k, o.y as f32 + y * k));
            s.EndDraw()?;
            r
        }
    }
    pub fn text(&self, title: &str, sub: &str) -> Result<()> {
        self.paint(&self.bar.surface, |dc, at| unsafe {
            dc.SetTransform(&at(0.0, 0.0));
            dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(0.0, 0.0, BAR.0, BAR.1), radiusX: 8.0, radiusY: 8.0 }, &dc.CreateSolidColorBrush(&ink(13, 19, 25, 0.86), None)?);
            for (s, size, y, c, w) in [(title, 24.0, 10.0, ink(244, 239, 228, 1.0), DWRITE_FONT_WEIGHT_SEMI_BOLD), (sub, 15.0, 50.0, ink(240, 205, 132, 1.0), DWRITE_FONT_WEIGHT_NORMAL)] {
                let f = self.dw.CreateTextFormat(w!("Microsoft YaHei UI"), None, w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("zh-cn"))?;
                let u: Vec<u16> = s.encode_utf16().collect();
                dc.DrawTextLayout(Vector2 { X: 80.0, Y: y }, &self.dw.CreateTextLayout(&u, &f, BAR.0 - 90.0, 36.0)?, &dc.CreateSolidColorBrush(&c, None)?, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            }
            Ok(())
        })?;
        unsafe { self.dcomp.Commit() }
    }
    fn paint_arrow(&self) -> Result<()> {
        unsafe {
            let side = (CELL * self.k).ceil();
            let s = self.dcomp.CreateSurface(side as u32, side as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
            self.paint(&s, |dc, at| {
                let g = self.factory.CreatePathGeometry()?;
                let p = g.Open()?;
                p.BeginFigure(Vector2 { X: 30.0, Y: 6.0 }, D2D1_FIGURE_BEGIN_FILLED);
                p.AddLines(&[Vector2 { X: 48.0, Y: 50.0 }, Vector2 { X: 30.0, Y: 40.0 }, Vector2 { X: 12.0, Y: 50.0 }]);
                p.EndFigure(D2D1_FIGURE_END_CLOSED);
                p.Close()?;
                dc.SetTransform(&at(0.0, 0.0));
                dc.FillGeometry(&g, &dc.CreateSolidColorBrush(&ink(255, 255, 255, 1.0), None)?, None);
                Ok(())
            })?;
            self.arrow.SetContent(&s)?;
            self.arrow.SetOffsetX2(10.0 * self.k)?;
            self.arrow.SetOffsetY2(12.0 * self.k)?;
            self.arrow.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            self.arrow.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
            self.bar.visual.AddVisual(&self.arrow, true, None)
        }
    }
    fn paint_photo(&self) -> Result<()> {
        let (w, h) = (PHOTO.0 as u32, PHOTO.1 as u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); [(90 + y / 3) as u8, (110 + (x / 9) % 30) as u8, (120 - y / 4) as u8, 255] }).collect();
        self.paint(&self.photo.surface, |dc, at| unsafe {
            let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
            let b = dc.cast::<ID2D1RenderTarget>()?.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &p)?;
            dc.SetTransform(&at(0.0, 0.0));
            dc.cast::<ID2D1RenderTarget>()?.DrawBitmap(&b, None, 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            Ok(())
        })
    }
    fn paint_marks(&self, side: f32) -> Result<()> {
        let m = side / self.k / 2.0;
        self.paint(&self.marks.surface, |dc, at| unsafe {
            dc.SetTransform(&at(0.0, 0.0));
            let (gold, white) = (dc.CreateSolidColorBrush(&ink(240, 205, 132, 1.0), None)?, dc.CreateSolidColorBrush(&ink(255, 255, 255, 1.0), None)?);
            let spots = [(0.0, 0.0), (26.0, -18.0), (48.0, 10.0), (20.0, 44.0), (-34.0, 36.0)];
            for w in spots.windows(2) { dc.DrawLine(Vector2 { X: m + w[0].0, Y: m + w[0].1 }, Vector2 { X: m + w[1].0, Y: m + w[1].1 }, &gold, 2.5, None); }
            for (i, (x, y)) in spots.iter().enumerate().skip(1) {
                let e = D2D1_ELLIPSE { point: Vector2 { X: m + x, Y: m + y }, radiusX: 7.0, radiusY: 7.0 };
                dc.FillEllipse(&e, if i == 1 { &gold } else { &white });
            }
            Ok(())
        })
    }
    pub fn turn(&self, degrees: f32) -> Result<()> {
        let (s, c) = degrees.to_radians().sin_cos();
        let m = CELL * self.k / 2.0;
        unsafe {
            self.arrow.SetTransform2(&Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: m - m * c + m * s, M32: m - m * s - m * c })?;
            self.dcomp.Commit()
        }
    }
    /// The marks follow the map while the player walks.
    pub fn shift(&self, x: f32, y: f32) -> Result<()> { unsafe { self.marks.visual.SetOffsetX2(x)?; self.marks.visual.SetOffsetY2(y)?; self.dcomp.Commit() } }
    pub fn show(&self, bar: bool, rest: bool) {
        for (i, on) in [(&self.photo, rest), (&self.marks, rest), (&self.bar, bar)] {
            // the game may have put itself on top of all windows since; showing alone would leave these behind it
            unsafe { let _ = SetWindowPos(i.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if on { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW }); }
        }
    }
    /// Do all three windows lie above this one?
    pub fn above(&self, game: HWND) -> bool {
        let mut left = vec![self.bar.hwnd, self.photo.hwnd, self.marks.hwnd];
        let mut h = unsafe { GetTopWindow(None) };
        while let Ok(w) = h {
            if w == game { return left.is_empty(); }
            left.retain(|l| *l != w);
            h = unsafe { GetWindow(w, GW_HWNDNEXT) };
        }
        false
    }
    pub fn owns(&self, h: HWND) -> bool { [&self.bar, &self.photo, &self.marks].iter().any(|i| i.hwnd == h) }
}
impl Drop for Overlay {
    fn drop(&mut self) { for i in [&self.bar, &self.photo, &self.marks] { unsafe { let _ = DestroyWindow(i.hwnd); } } }
}
