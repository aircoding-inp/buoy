//! With Direct2D and DirectWrite: on a picture in memory, or on whatever a window shows. All of it is computed by the processor,
//! so that the game keeps the graphics card.

use super::{At, BASE, Figure, LINE, Spot, Step};
use crate::draw::skin::{Color, Text};
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectWrite::*, Dxgi::{Common::*, *}};
use windows::core::{BOOL, HSTRING, Interface, w};
use windows_numerics::{Matrix3x2, Vector2};

pub use windows::core::{Error, Result};
pub type Context = ID2D1DeviceContext;
pub type Bitmap = ID2D1Bitmap1;

fn v(p: &At) -> Vector2 { Vector2 { X: p.x, Y: p.y } }
fn rect(s: &Spot) -> D2D_RECT_F { D2D_RECT_F { left: s.x, top: s.y, right: s.right(), bottom: s.bottom() } }
fn round(s: &Spot, r: f32) -> D2D1_ROUNDED_RECT { let r = r.min(s.w / 2.0).min(s.h / 2.0); D2D1_ROUNDED_RECT { rect: rect(s), radiusX: r, radiusY: r } }
fn disc(s: &Spot) -> D2D1_ELLIPSE { D2D1_ELLIPSE { point: Vector2 { X: s.x + s.w / 2.0, Y: s.y + s.h / 2.0 }, radiusX: s.w / 2.0, radiusY: s.h / 2.0 } }
fn properties(options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: options, colorContext: ManuallyDrop::new(None) }
}

/// What canvases are made with.
pub struct Easel { factory: ID2D1Factory1, pub device: ID2D1Device, own: Context }

// Every call below is a plain one on objects that live as long as the easel; pointers go only to values on the stack
// that outlive the call.
impl Easel {
    pub fn new() -> Result<Easel> {
        // SAFETY: see above.
        unsafe {
            let mut d = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, None)?;
            let d: ID3D11Device = d.ok_or(E_FAIL)?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&d.cast::<IDXGIDevice>()?)?;
            let own = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok(Easel { factory, device, own })
        }
    }
    /// `px`: red, green, blue, already multiplied by the opacity, and that.
    pub fn bitmap(&self, (w, h): (u32, u32), mut px: Vec<u8>) -> Result<Bitmap> {
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
        // SAFETY: `px` holds as many pixels of 4 bytes, and is copied.
        unsafe { self.own.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &properties(D2D1_BITMAP_OPTIONS_NONE)) }
    }
    pub fn canvas<'a>(&'a self, dc: &'a Context) -> Canvas<'a> {
        // Colours of text at the edges of its letters would show on a see-through plate.
        // SAFETY: see above.
        unsafe { dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); }
        Canvas { dc, factory: &self.factory }
    }
    /// Draws over pixels, blue first and with the colours multiplied by the opacity.
    pub fn over(&self, px: &mut [u8], w: u32, h: u32, draw: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> {
        // SAFETY: `px` holds w x h pixels and is copied; what is mapped is read within its rows and unmapped after.
        unsafe {
            let size = D2D_SIZE_U { width: w, height: h };
            let target = self.own.CreateBitmap(size, Some(px.as_ptr() as _), w * 4, &properties(D2D1_BITMAP_OPTIONS_TARGET))?;
            self.own.SetTarget(&target);
            self.own.BeginDraw();
            let drawn = draw(&self.canvas(&self.own));
            self.own.SetTransform(&Matrix3x2::identity());
            let ended = self.own.EndDraw(None, None);
            self.own.SetTarget(None);
            drawn?;
            ended?;
            let read = self.own.CreateBitmap(size, None, 0, &properties(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            read.CopyFromBitmap(None, &target, None)?;
            let m = read.Map(D2D1_MAP_OPTIONS_READ)?;
            for (y, row) in px.chunks_exact_mut(w as usize * 4).enumerate() { row.copy_from_slice(std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4)); }
            read.Unmap()?;
        }
        Ok(())
    }
}

pub struct Canvas<'a> { dc: &'a Context, factory: &'a ID2D1Factory1 }

impl Canvas<'_> {
    /// This place comes to the top left corner.
    pub fn begin_at(&self, p: At) {
        // SAFETY: see above.
        unsafe { self.dc.SetTransform(&Matrix3x2::translation(-p.x, -p.y)); }
    }
    fn brush(&self, c: &Color, a: f32) -> Result<ID2D1SolidColorBrush> { unsafe { self.dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: c.0[0], g: c.0[1], b: c.0[2], a: c.0[3] * a }, None) } }
    fn path(&self, from: &At, begin: D2D1_FIGURE_BEGIN, end: D2D1_FIGURE_END, steps: impl FnOnce(&ID2D1GeometrySink)) -> Result<ID2D1Geometry> {
        // SAFETY: see above.
        unsafe {
            let g = self.factory.CreatePathGeometry()?;
            let to = g.Open()?;
            to.BeginFigure(v(from), begin);
            steps(&to);
            to.EndFigure(end);
            to.Close()?;
            g.cast()
        }
    }
    fn geometry(&self, f: &Figure) -> Result<ID2D1Geometry> {
        // SAFETY: see above.
        unsafe {
            match f {
                Figure::Round(s, r) => self.factory.CreateRoundedRectangleGeometry(&round(s, *r))?.cast(),
                Figure::Disc(s) => self.factory.CreateEllipseGeometry(&disc(s))?.cast(),
                Figure::Shape(from, steps) => self.path(from, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, |to| for s in steps {
                    match s {
                        Step::Line(p) => to.AddLine(v(p)),
                        Step::Arc(p, r) => to.AddArc(&D2D1_ARC_SEGMENT { point: v(p), size: D2D_SIZE_F { width: *r, height: *r }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL }),
                    }
                }),
            }
        }
    }
    pub fn fill(&self, f: &Figure, c: &Color, a: f32) -> Result<()> {
        let b = self.brush(c, a)?;
        // SAFETY: see above.
        unsafe {
            match f {
                Figure::Round(s, r) => self.dc.FillRoundedRectangle(&round(s, *r), &b),
                Figure::Disc(s) => self.dc.FillEllipse(&disc(s), &b),
                Figure::Shape(..) => self.dc.FillGeometry(&self.geometry(f)?, &b, None),
            }
        }
        Ok(())
    }
    /// Without softening its edges.
    pub fn fill_rect(&self, s: &Spot, c: &Color) -> Result<()> { let b = self.brush(c, 1.0)?; unsafe { self.dc.FillRectangle(&rect(s), &b); } Ok(()) }
    /// Its edge, so wide.
    pub fn draw(&self, f: &Figure, c: &Color, a: f32, width: f32) -> Result<()> {
        let b = self.brush(c, a)?;
        // SAFETY: see above.
        unsafe {
            match f {
                Figure::Round(s, r) => self.dc.DrawRoundedRectangle(&round(s, *r), &b, width, None),
                Figure::Disc(s) => self.dc.DrawEllipse(&disc(s), &b, width, None),
                Figure::Shape(..) => self.dc.DrawGeometry(&self.geometry(f)?, &b, width, None),
            }
        }
        Ok(())
    }
    /// From point to point, with round ends and bends.
    pub fn line(&self, all: &[At], c: &Color, a: f32, width: f32) -> Result<()> {
        let rest: Vec<Vector2> = all[1..].iter().map(v).collect();
        let g = self.path(&all[0], D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, |to| unsafe { to.AddLines(&rest) })?;
        // SAFETY: see above.
        unsafe {
            let round = self.factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None)?;
            self.dc.DrawGeometry(&g, &self.brush(c, a)?, width, &round);
        }
        Ok(())
    }
    /// `cut`: nothing of it lies outside of its own width and height.
    pub fn text(&self, t: &Words, p: At, c: &Color, cut: bool) -> Result<()> {
        // SAFETY: see above.
        unsafe { self.dc.cast::<ID2D1RenderTarget>()?.DrawTextLayout(v(&p), &t.0, &self.brush(c, 1.0)?, if cut { D2D1_DRAW_TEXT_OPTIONS_CLIP } else { D2D1_DRAW_TEXT_OPTIONS_NONE }); }
        Ok(())
    }
    /// All of it, or the part `from`.
    pub fn bitmap(&self, b: &Bitmap, to: &Spot, from: Option<&Spot>, a: f32) -> Result<()> {
        let from = from.map(rect);
        // SAFETY: see above.
        unsafe { self.dc.DrawBitmap(b, Some(&rect(to)), a, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, from.as_ref().map(|r| r as *const _), None); }
        Ok(())
    }
    /// Only what is inside shows of what `draw` draws.
    pub fn inside(&self, s: &Spot, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        // SAFETY: see above.
        unsafe {
            self.dc.PushAxisAlignedClip(&rect(s), D2D1_ANTIALIAS_MODE_ALIASED);
            let done = draw();
            self.dc.PopAxisAlignedClip();
            done
        }
    }
    /// The same, with any figure and soft edges. `around`: all of it lies in here.
    pub fn within(&self, f: &Figure, around: &Spot, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut p = D2D1_LAYER_PARAMETERS1 {
            contentBounds: rect(around), geometricMask: ManuallyDrop::new(Some(self.geometry(f)?)), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: the layer keeps its own hold on the mask; ours is let go once, here.
        unsafe {
            self.dc.PushLayer(&p, None);
            ManuallyDrop::drop(&mut p.geometricMask);
            let done = draw();
            self.dc.PopLayer();
            done
        }
    }
}

/// A text as it will be drawn.
#[derive(Debug)]
pub struct Words(IDWriteTextLayout);

impl Words {
    /// Whether a line ends in "…" because it was too long.
    pub fn cut(&self) -> bool {
        let mut lines = [DWRITE_LINE_METRICS::default(); 16];
        let mut n = 0;
        // SAFETY: a plain call; with more lines than there is room for it gives an error, and those are no single line that was cut.
        unsafe { self.0.GetLineMetrics(Some(&mut lines), &mut n) }.is_ok() && lines[..n as usize].iter().any(|l| l.isTrimmed.as_bool())
    }
    /// Its lines among each other: 0 is left, 1 is right.
    pub fn lean(&mut self, side: f32) -> Result<()> {
        // SAFETY: a plain call.
        unsafe { self.0.SetTextAlignment(if side == 0.0 { DWRITE_TEXT_ALIGNMENT_LEADING } else if side == 1.0 { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_CENTER }) }
    }
}

pub struct Fonts { dw: IDWriteFactory, there: IDWriteFontCollection, formats: RefCell<HashMap<(Vec<String>, i32, u32, bool), IDWriteTextFormat>> }

impl Fonts {
    pub fn new() -> Result<Fonts> {
        // SAFETY: plain calls; what they give is counted by the wrappers.
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut there = None;
            dw.GetSystemFontCollection(&mut there, false)?;
            Ok(Fonts { dw, there: there.ok_or(E_FAIL)?, formats: Default::default() })
        }
    }
    fn format(&self, t: &Text, size: f32, wraps: bool) -> Result<IDWriteTextFormat> {
        let key = (t.font.clone(), t.weight, size.to_bits(), wraps);
        if let Some(f) = self.formats.borrow().get(&key) { return Ok(f.clone()); }
        // SAFETY: as above; the names outlive the calls.
        let f = unsafe {
            let installed = |n: &&String| { let (mut i, mut yes) = (0, BOOL(0)); self.there.FindFamilyName(&HSTRING::from(n.as_str()), &mut i, &mut yes).is_ok() && yes.as_bool() };
            let name = t.font.iter().find(installed).map_or("Microsoft YaHei UI", |n| n.as_str());
            let f = self.dw.CreateTextFormat(&HSTRING::from(name), None, DWRITE_FONT_WEIGHT(t.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("zh-cn"))?;
            // Letters it lacks come from the next one named, and only then from where Windows takes them.
            let others: Vec<HSTRING> = t.font.iter().filter(installed).skip(1).map(|n| HSTRING::from(n.as_str())).collect();
            if !others.is_empty() {
                let more: IDWriteFactory2 = self.dw.cast()?;
                let b = more.CreateFontFallbackBuilder()?;
                b.AddMapping(&[DWRITE_UNICODE_RANGE { first: 0, last: 0x10ffff }], &others.iter().map(|n| n.as_ptr()).collect::<Vec<_>>(), None, None, None, 1.0)?;
                b.AddMappings(&more.GetSystemFontFallback()?)?;
                f.cast::<IDWriteTextFormat1>()?.SetFontFallback(&b.CreateFontFallback()?)?;
            }
            f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, size * LINE, size * BASE)?;
            f.SetWordWrapping(if wraps { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &self.dw.CreateEllipsisTrimmingSign(&f)?)?;
            f
        };
        let mut all = self.formats.borrow_mut();
        // A panel that is dragged larger and smaller passes many sizes.
        if all.len() > 200 { all.clear(); }
        all.insert(key, f.clone());
        Ok(f)
    }
    /// The text in at most this width, and how much of it it takes.
    pub fn text(&self, t: &Text, text: &str, k: f32, most: f32, wraps: bool) -> Result<(Words, f32, f32)> {
        let most = most.clamp(1.0, 16384.0);
        let u: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: as above.
        unsafe {
            let l = self.dw.CreateTextLayout(&u, &self.format(t, t.size * k, wraps)?, most, 16384.0)?;
            // Digits of one width, or a number that counts would tremble; and of one height.
            let figures = self.dw.CreateTypography()?;
            for f in [DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_FEATURE_TAG_LINING_FIGURES] { figures.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: f, parameter: 1 })?; }
            l.SetTypography(&figures, DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 })?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            let width = m.widthIncludingTrailingWhitespace.min(most).ceil();
            l.SetMaxWidth(width.max(1.0))?;
            Ok((Words(l), width, (m.lineCount.max(1) as f32 * t.size * k * LINE).ceil()))
        }
    }
}
