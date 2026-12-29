//! With Android's own canvas, on a picture in memory that the processor computes.

use super::{At, BASE, Figure, LINE, Spot, Step};
use crate::draw::skin::{Color, Text};
use crate::java::{Arg, Thing, side};

pub type Error = String;
pub type Result<T> = std::result::Result<T, String>;
#[derive(Debug)]
pub struct Bitmap(pub Thing);

fn made(name: &str, args: &[Arg]) -> Result<Thing> { side::<Option<Thing>>(name, args)?.ok_or_else(|| format!("no {name}")) }
fn argb(c: &Color, a: f32) -> i32 { let n = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32; (n(c.0[3] * a) << 24 | n(c.0[0]) << 16 | n(c.0[1]) << 8 | n(c.0[2])) as i32 }
/// A figure as `Side.path` reads it: its kind and its numbers.
fn told(f: &Figure) -> Vec<f32> {
    match f {
        Figure::Round(s, r) => vec![0.0, s.x, s.y, s.right(), s.bottom(), r.min(s.w / 2.0).min(s.h / 2.0)],
        Figure::Disc(s) => vec![1.0, s.x, s.y, s.right(), s.bottom()],
        Figure::Shape(from, steps) => {
            let mut all = vec![2.0, from.x, from.y];
            let mut last = *from;
            for s in steps {
                match s {
                    Step::Line(p) => { all.extend([0.0, p.x, p.y]); last = *p; }
                    // A quarter against the clock has its middle at one of the two other corners.
                    Step::Arc(p, r) => {
                        // The one from which the way there goes against the clock on the screen.
                        let against = |cx: f32, cy: f32| (last.x - cx) * (p.y - cy) - (last.y - cy) * (p.x - cx) < 0.0;
                        let (cx, cy) = if against(last.x, p.y) { (last.x, p.y) } else { (p.x, last.y) };
                        all.extend([1.0, cx, cy, *r, (last.y - cy).atan2(last.x - cx).to_degrees()]);
                        last = *p;
                    }
                }
            }
            all
        }
    }
}

pub struct Easel;
impl Easel {
    pub fn new() -> Result<Easel> { Ok(Easel) }
    /// `px`: red, green, blue, already multiplied by the opacity, and that.
    pub fn bitmap(&self, (w, h): (u32, u32), px: Vec<u8>) -> Result<Bitmap> { Ok(Bitmap(made("bitmap", &[Arg::I(w as i32), Arg::I(h as i32), Arg::B(&px)])?)) }
    /// A new picture; `corner`: the place that lies at its top left.
    pub fn sheet(&self, w: u32, h: u32, corner: (i32, i32), draw: impl FnOnce(&Canvas) -> Result<()>) -> Result<Bitmap> {
        let b = Bitmap(made("bitmap", &[Arg::I(w as i32), Arg::I(h as i32), Arg::B(&[])])?);
        let c = Canvas(made("canvas", &[Arg::O(Some(&b.0))])?);
        c.begin_at(super::at(corner.0 as f32, corner.1 as f32));
        draw(&c)?;
        Ok(b)
    }
    /// Draws over pixels, blue first and with the colours multiplied by the opacity.
    pub fn over(&self, px: &mut [u8], w: u32, h: u32, draw: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> {
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
        let b = self.bitmap((w, h), px.to_vec())?;
        draw(&Canvas(made("canvas", &[Arg::O(Some(&b.0))])?))?;
        let all: Vec<u8> = side("pixels", &[Arg::O(Some(&b.0))])?;
        if all.len() != px.len() { return Err("a picture of another size".into()); }
        for (to, from) in px.chunks_exact_mut(4).zip(all.chunks_exact(4)) { to.copy_from_slice(&[from[2], from[1], from[0], from[3]]); }
        Ok(())
    }
}

pub struct Canvas(Thing);
impl Canvas {
    fn on(&self) -> Arg<'_> { Arg::O(Some(&self.0)) }
    /// This place comes to the top left corner.
    pub fn begin_at(&self, p: At) { let _ = side::<()>("begin_at", &[self.on(), Arg::F(p.x), Arg::F(p.y)]); }
    pub fn fill(&self, f: &Figure, c: &Color, a: f32) -> Result<()> { side("ink", &[self.on(), Arg::Fs(&told(f)), Arg::I(argb(c, a)), Arg::F(0.0), Arg::Z(true)]) }
    /// Without softening its edges.
    pub fn fill_rect(&self, s: &Spot, c: &Color) -> Result<()> { side("ink", &[self.on(), Arg::Fs(&told(&Figure::Round(*s, 0.0))), Arg::I(argb(c, 1.0)), Arg::F(0.0), Arg::Z(false)]) }
    /// Its edge, so wide.
    pub fn draw(&self, f: &Figure, c: &Color, a: f32, width: f32) -> Result<()> { side("ink", &[self.on(), Arg::Fs(&told(f)), Arg::I(argb(c, a)), Arg::F(width), Arg::Z(true)]) }
    /// From point to point, with round ends and bends.
    pub fn line(&self, all: &[At], c: &Color, a: f32, width: f32) -> Result<()> {
        let to: Vec<f32> = std::iter::once(3.0).chain(all.iter().flat_map(|p| [p.x, p.y])).collect();
        side("ink", &[self.on(), Arg::Fs(&to), Arg::I(argb(c, a)), Arg::F(width), Arg::Z(true)])
    }
    /// `cut`: nothing of it lies outside of its own width and height.
    pub fn text(&self, t: &Words, p: At, c: &Color, cut: bool) -> Result<()> { side("write", &[self.on(), Arg::O(Some(&t.of)), Arg::F(p.x), Arg::F(p.y), Arg::I(argb(c, 1.0)), Arg::F(t.side), Arg::Z(cut)]) }
    /// All of it, or the part `from`.
    pub fn bitmap(&self, b: &Bitmap, to: &Spot, from: Option<&Spot>, a: f32) -> Result<()> {
        let mut all = vec![to.x, to.y, to.right(), to.bottom()];
        if let Some(f) = from { all.extend([f.x, f.y, f.right(), f.bottom()]); }
        side("lay", &[self.on(), Arg::O(Some(&b.0)), Arg::Fs(&all), Arg::F(a)])
    }
    /// Only what is inside shows of what `draw` draws.
    pub fn inside(&self, s: &Spot, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        side::<()>("push", &[self.on(), Arg::Fs(&[s.x, s.y, s.right(), s.bottom()]), Arg::Z(false)])?;
        let done = draw();
        side::<()>("pop", &[self.on(), Arg::Fs(&[])])?;
        done
    }
    /// The same, with any figure and soft edges. `around`: all of it lies in here.
    pub fn within(&self, f: &Figure, s: &Spot, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        side::<()>("push", &[self.on(), Arg::Fs(&[s.x, s.y, s.right(), s.bottom()]), Arg::Z(true)])?;
        let done = draw();
        side::<()>("pop", &[self.on(), Arg::Fs(&told(f))])?;
        done
    }
}

/// A text as it will be drawn.
#[derive(Debug)]
pub struct Words { of: Thing, side: f32, cut: bool }
impl Words {
    /// Whether a line ends in "…" because it was too long.
    pub fn cut(&self) -> bool { self.cut }
    /// Its lines among each other: 0 is left, 1 is right.
    pub fn lean(&mut self, side: f32) -> Result<()> { self.side = side; Ok(()) }
}

pub struct Fonts;
impl Fonts {
    pub fn new() -> Result<Fonts> { Ok(Fonts) }
    /// The text in at most this width, and how much of it it takes.
    pub fn text(&self, t: &Text, text: &str, k: f32, most: f32, wraps: bool) -> Result<(Words, f32, f32)> {
        let (most, size) = (most.clamp(1.0, 16384.0), t.size * k);
        // Android has one font with serifs and one without; which of the two is meant the first name says.
        let serif = t.font.first().is_some_and(|f| ["Serif", "Song", "SimSun", "Constantia", "Georgia"].iter().any(|s| f.contains(s)));
        let of = made("words", &[Arg::S(text), Arg::Z(serif), Arg::I(t.weight), Arg::F(size), Arg::F(most), Arg::Z(wraps), Arg::F(size * LINE), Arg::F(size * BASE)])?;
        let m: Vec<f32> = side("measure", &[Arg::O(Some(&of))])?;
        let [width, lines, cut] = m[..] else { return Err("a text without a size".into()) };
        Ok((Words { of, side: 0.0, cut: cut > 0.0 }, width.min(most).ceil(), (lines.max(1.0) * size * LINE).ceil()))
    }
}
