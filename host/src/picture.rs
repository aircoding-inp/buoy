//! Pieces of the game's picture, and what is read from them.

use crate::contract::{Area, Corner, Cut, Format};
use std::sync::Arc;

/// Pixels of the game's picture, from its top left; may reach over the edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: u32, pub h: u32 }

impl Rect {
    pub fn right(&self) -> i32 { self.x + self.w as i32 }
    pub fn bottom(&self) -> i32 { self.y + self.h as i32 }
    pub fn holds(&self, o: &Rect) -> bool { o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom() }
    pub fn meets(&self, o: &Rect) -> bool { self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom() }
    /// The part inside a picture of this size; None if there is none.
    pub fn inside(&self, size: (u32, u32)) -> Option<Rect> {
        let (x, y) = (self.x.max(0), self.y.max(0));
        let (r, b) = (self.right().min(size.0 as i32), self.bottom().min(size.1 as i32));
        (r > x && b > y).then(|| Rect { x, y, w: (r - x) as u32, h: (b - y) as u32 })
    }
}

/// How many pixels 1 is in an `area`.
pub fn unit(size: (u32, u32)) -> f32 { (size.1 as f32).min(size.0 as f32 * 9.0 / 16.0) }

/// Where an area lies in a picture of this size.
pub fn place(a: &Area, size: (u32, u32)) -> Rect {
    use Corner::*;
    let (w, h, u) = (size.0 as f32, size.1 as f32, unit(size));
    let x = a.x * u + match a.origin { TopLeft | Left | BottomLeft => 0.0, Top | Middle | Bottom => w / 2.0, TopRight | Right | BottomRight => w };
    let y = a.y * u + match a.origin { TopLeft | Top | TopRight => 0.0, Left | Middle | Right => h / 2.0, BottomLeft | Bottom | BottomRight => h };
    // Edges are rounded, not the size: neighbouring areas stay neighbours.
    let (l, t) = (x.round() as i32, y.round() as i32);
    let (r, b) = ((x + a.w * u).round() as i32, (y + a.h * u).round() as i32);
    Rect { x: l, y: t, w: r.saturating_sub(l).max(1) as u32, h: b.saturating_sub(t).max(1) as u32 }
}

/// The same area where a phone's game keeps so far away from the left and right edge.
pub fn inward(a: &Area, by: f32) -> Area {
    use Corner::*;
    let x = match a.origin { TopLeft | Left | BottomLeft => a.x + by, Top | Middle | Bottom => a.x, TopRight | Right | BottomRight => a.x - by };
    Area { x, ..*a }
}

/// One moment of a part of the game's picture: blue, green, red and an unused byte for each pixel.
pub struct Picture { pub at: Rect, pub px: Vec<u8> }

impl Picture {
    /// The part under a rectangle; black where this picture has nothing.
    pub fn cut(&self, at: Rect) -> Picture {
        let mut p = Picture { at, px: vec![0; at.w as usize * at.h as usize * 4] };
        p.paste(self);
        p
    }
    /// As large as that: made smaller by averaging, larger by blending neighbours.
    pub fn resized(self, to: (u32, u32)) -> Picture {
        let (w, h) = (self.at.w, self.at.h);
        let small = (w.min(to.0), h.min(to.1));
        let px = if small == (w, h) { self.px } else {
            let at = Rect { x: 0, y: 0, w, h };
            let s = Shot { of: Arc::new(Picture { at, px: self.px }), at };
            let mut px = s.read(s.whole(), small, Format::Rgba8);
            for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
            px
        };
        let at = Rect { x: 0, y: 0, w: to.0, h: to.1 };
        if small == to { return Picture { at, px }; }
        // For each pixel: the two that it lies between, and how near it is to the second, of 256.
        let between = |to: u32, of: u32| (0..to).map(|i| { let x = ((i as f32 + 0.5) * of as f32 / to as f32 - 0.5).clamp(0.0, (of - 1) as f32); (x as usize, (x as usize + 1).min(of as usize - 1), (x.fract() * 256.0) as u32) }).collect::<Vec<_>>();
        let (cols, row) = (between(to.0, small.0), small.0 as usize * 4);
        let mut out = Vec::with_capacity(to.0 as usize * to.1 as usize * 4);
        for (a, b, y) in between(to.1, small.1) {
            let (a, b) = (&px[a * row..][..row], &px[b * row..][..row]);
            for (l, r, x) in &cols { for c in 0..4 {
                let mix = |p: &[u8]| p[l * 4 + c] as u32 * (256 - x) + p[r * 4 + c] as u32 * x;
                out.push(((mix(a) * (256 - y) + mix(b) * y + (1 << 15)) >> 16) as u8);
            } }
        }
        Picture { at, px: out }
    }
    /// Nothing is to be seen there any more.
    pub fn blacken(&mut self, at: Rect) {
        let at = Rect { x: at.x - self.at.x, y: at.y - self.at.y, ..at };
        let Some(r) = at.inside((self.at.w, self.at.h)) else { return };
        for row in self.px.chunks_exact_mut(self.at.w as usize * 4).skip(r.y as usize).take(r.h as usize) { row[r.x as usize * 4..r.right() as usize * 4].fill(0); }
    }
    /// Lays another moment of the same game's picture over this one.
    pub fn paste(&mut self, o: &Picture) {
        let (x0, x1) = (self.at.x.max(o.at.x), self.at.right().min(o.at.right()));
        if x0 >= x1 { return; }
        let n = (x1 - x0) as usize * 4;
        for y in self.at.y.max(o.at.y)..self.at.bottom().min(o.at.bottom()) {
            let from = ((y - o.at.y) as usize * o.at.w as usize + (x0 - o.at.x) as usize) * 4;
            let to = ((y - self.at.y) as usize * self.at.w as usize + (x0 - self.at.x) as usize) * 4;
            self.px[to..to + n].copy_from_slice(&o.px[from..from + n]);
        }
    }
}

/// What a plugin holds as a `frame`: an area, cut from a picture that others may use too.
#[derive(Clone)]
pub struct Shot { pub of: Arc<Picture>, pub at: Rect }

impl Shot {
    /// Shrinks by averaging. `part` must lie inside. What the picture does not have is black.
    pub fn read(&self, part: Cut, to: (u32, u32), format: Format) -> Vec<u8> {
        let n = match format { Format::Gray8 => 1, Format::Rgba8 => 3 };
        let (w, tw, th) = (part.w as usize, to.0 as usize, to.1 as usize);
        let (left, top) = (self.at.x + part.x as i32 - self.of.at.x, self.at.y + part.y as i32 - self.of.at.y);
        let (cols, rows) = (Shares::new(part.w, to.0), Shares::new(part.h, to.1));
        let mut out = Vec::with_capacity(tw * th * if n == 1 { 1 } else { 4 });
        // Grey, or red, then green, then blue. Rows first: that loop does many pixels at once.
        let (mut row, mut sum, mut line) = (vec![0u32; w * n], vec![0u32; w * n], vec![0u8; tw * n]);
        let mut known = usize::MAX; // the source row that `row` holds: neighbouring target rows share one
        for (from, weights) in rows.cells() {
            sum.fill(0);
            for (k, share) in weights.iter().enumerate() {
                if from + k != known { known = from + k; self.row(top + known as i32, left, n, &mut row); }
                for (s, v) in sum.iter_mut().zip(&row) { *s += v * share; }
            }
            if n == 1 { for s in &mut sum { *s = (*s + 128) >> 8; } }
            let round = |s: u32| ((s + (1 << 23)) >> 24) as u8;
            for (l, s) in line.chunks_exact_mut(tw).zip(sum.chunks_exact(w)) {
                if tw == w { for (l, s) in l.iter_mut().zip(s) { *l = round(s * 4096); } }
                else { for (l, (from, weights)) in l.iter_mut().zip(cols.cells()) { *l = round(s[from..from + weights.len()].iter().zip(weights).map(|(s, w)| s * w).sum()); } }
            }
            if n == 1 { out.extend_from_slice(&line); }
            else { for i in 0..tw { out.extend([line[i], line[i + tw], line[i + 2 * tw], 255]); } }
        }
        out
    }

    /// One row of the picture from `left` on, black where it has nothing; grey is 256 times the brightness.
    fn row(&self, y: i32, left: i32, n: usize, row: &mut [u32]) {
        row.fill(0);
        let (pw, w) = (self.of.at.w as i32, (row.len() / n) as i32);
        let (a, b) = ((-left).clamp(0, w) as usize, (pw - left).clamp(0, w) as usize);
        if y < 0 || y >= self.of.at.h as i32 || a >= b { return; }
        let at = (y as usize * pw as usize + (left + a as i32) as usize) * 4;
        let px = self.of.px[at..at + (b - a) * 4].as_chunks::<4>().0;
        let of = |p: &[u8; 4], shift: usize| u32::from_le_bytes(*p) >> shift & 255;
        if n == 1 { for (g, p) in row[a..b].iter_mut().zip(px) { *g = of(p, 16) * 77 + of(p, 8) * 151 + of(p, 0) * 28; } }
        else { for (c, l) in row.chunks_exact_mut(w as usize).enumerate() { for (g, p) in l[a..b].iter_mut().zip(px) { *g = of(p, 16 - 8 * c); } } }
    }

    pub fn whole(&self) -> Cut { Cut { x: 0, y: 0, w: self.at.w, h: self.at.h } }
}

/// For each of `to` cells: the first of the `len` pixels under it, and how much each counts, 4096 in all.
/// Exact shares matter: with whole pixels a cell's middle would be off by up to half a pixel, and so would every position.
struct Shares { first: Vec<(usize, usize)>, all: Vec<u32> }

impl Shares {
    fn new(len: u32, to: u32) -> Shares {
        let step = len as f64 / to as f64;
        let mut s = Shares { first: Vec::with_capacity(to as usize), all: Vec::with_capacity(len as usize + to as usize) };
        for i in 0..to {
            let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
            let first = a as usize;
            let last = ((b - 1e-9).ceil() as usize).clamp(first + 1, len as usize);
            // Rounded at the borders, not each share: so they are 4096 in all, however many there are.
            let upto = |p: usize| (((p as f64).clamp(a, b) - a) / (b - a) * 4096.0).round() as u32;
            s.all.extend((first..last).map(|p| upto(p + 1) - upto(p)));
            s.first.push((first, last - first));
        }
        s
    }
    fn cells(&self) -> impl Iterator<Item = (usize, &[u32])> {
        let mut at = 0;
        self.first.iter().map(move |(f, n)| { at += n; (*f, &self.all[at - n..at]) })
    }
}

/// Which share of the cells differs by more than 10 of 255.
pub fn differs(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() { return 1.0; }
    a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 10).count() as f32 / a.len().max(1) as f32
}

/// How alike two grey pictures of one size are, brightness and contrast aside: 1 is the same.
pub fn alike(a: &[u8], b: &[u8]) -> f32 {
    let n = a.len() as f64;
    let mean = |v: &[u8]| v.iter().map(|x| *x as f64).sum::<f64>() / n;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) { let (x, y) = (*x as f64 - ma, *y as f64 - mb); ab += x * y; aa += x * x; bb += y * y; }
    // A plain area is like nothing: noise would decide.
    if aa < n || bb < n { return 0.0; }
    (ab / (aa * bb).sqrt()) as f32
}

/// Whether this can be meant as a part of the screen. Beyond it pixels would not even fit their type.
pub fn sane(a: &Area) -> bool { a.w > 0.0 && a.h > 0.0 && [a.x, a.y].iter().all(|n| n.abs() < 100.0) && [a.w, a.h].iter().all(|n| *n <= 4.0) }

/// Pixels of the largest picture that is read. A file of a few bytes can claim any size, and memory that cannot be had ends the program.
const LARGEST: u64 = 64 << 20;
fn fits(w: u32, h: u32) -> Result<(), String> {
    if w as u64 * h as u64 <= LARGEST { Ok(()) } else { Err(format!("a picture of {w} x {h}; at most {} million pixels are read", LARGEST >> 20)) }
}

/// A file's picture: PNG, JPEG or WebP.
pub struct Image { pub w: u32, pub h: u32, pub rgba: Vec<u8> }

impl Image {
    pub fn decode(b: &[u8]) -> Result<Image, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        if b.starts_with(b"\x89PNG") {
            let mut d = png::Decoder::new(std::io::Cursor::new(b));
            d.set_transformations(png::Transformations::normalize_to_color8());
            let mut r = d.read_info().map_err(|e| text(&e))?;
            fits(r.info().width, r.info().height)?;
            let mut px = vec![0; r.output_buffer_size().ok_or("a picture too large to read")?];
            let i = r.next_frame(&mut px).map_err(|e| text(&e))?;
            px.truncate(i.buffer_size());
            return Ok(Image { w: i.width, h: i.height, rgba: to_rgba(px, i.color_type.samples()) });
        }
        if b.starts_with(&[0xff, 0xd8]) {
            use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
            let o = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
            let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), o);
            d.decode_headers().map_err(|e| text(&e))?;
            let (w, h) = d.dimensions().ok_or("a JPEG without a size")?;
            fits(w as u32, h as u32)?;
            let px = d.decode().map_err(|e| text(&e))?;
            return Ok(Image { w: w as u32, h: h as u32, rgba: to_rgba(px, 3) });
        }
        if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
            let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).map_err(|e| text(&e))?;
            let (w, h) = d.dimensions();
            fits(w, h)?;
            let mut px = vec![0; d.output_buffer_size().ok_or("a picture too large to read")?];
            d.read_image(&mut px).map_err(|e| text(&e))?;
            return Ok(Image { w, h, rgba: to_rgba(px, if d.has_alpha() { 4 } else { 3 }) });
        }
        Err("not a PNG, JPEG or WebP picture".into())
    }
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, self.w, self.h);
        e.set_color(png::ColorType::Rgba);
        e.write_header().and_then(|mut w| w.write_image_data(&self.rgba)).map_err(|e| e.to_string())?;
        Ok(out)
    }
    pub fn picture(&self) -> Picture { Picture { at: Rect { x: 0, y: 0, w: self.w, h: self.h }, px: self.rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() } }
    pub fn shot(&self) -> Shot { let p = self.picture(); Shot { at: p.at, of: Arc::new(p) } }
}

fn to_rgba(px: Vec<u8>, samples: usize) -> Vec<u8> {
    match samples {
        1 => px.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        2 => px.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        3 => px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_size() {
        let p = |w: u32, h: u32| Picture { at: Rect { x: 5, y: 6, w, h }, px: (0..w * h).flat_map(|i| [(i % w * 200 / (w - 1)) as u8, (i / w * 100 / (h - 1)) as u8, 7, 0]).collect() };
        for to in [(90, 40), (30, 20), (90, 20), (30, 40), (60, 30)] {
            let r = p(60, 30).resized(to);
            assert_eq!((r.at.w, r.at.h, r.px.len()), (to.0, to.1, (to.0 * to.1 * 4) as usize));
            let far = r.px.chunks_exact(4).zip(p(to.0, to.1).px.chunks_exact(4)).map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap()).max().unwrap();
            assert!(far <= 4, "{to:?}: {far}");
        }
    }

    fn slope(w: u32, h: u32) -> Shot {
        let at = Rect { x: 0, y: 0, w, h };
        let px = (0..h).flat_map(|_| (0..w).flat_map(move |x| [x as u8, x as u8, x as u8, 0])).collect();
        Shot { of: Arc::new(Picture { at, px }), at }
    }
    fn area(origin: Corner, x: f32, y: f32, w: f32, h: f32) -> Area { Area { origin, x, y, w, h } }

    #[test]
    fn an_area_keeps_its_place_in_every_picture() {
        let a = area(Corner::TopRight, -0.1, 0.05, 0.05, 0.05);
        assert_eq!(place(&a, (1920, 1080)), Rect { x: 1812, y: 54, w: 54, h: 54 });
        assert_eq!(place(&a, (3440, 1440)), Rect { x: 3296, y: 72, w: 72, h: 72 }); // wider than 16:9: the height counts
        assert_eq!(place(&a, (1600, 1200)), Rect { x: 1510, y: 45, w: 45, h: 45 }); // taller: the width does
    }

    #[test]
    fn shrinking_moves_nothing() {
        // On an even slope each cell must show the value at its middle, whatever the ratio.
        for to in [200, 128, 97, 64, 33, 10] {
            for (i, v) in slope(200, 4).read(Cut { x: 0, y: 0, w: 200, h: 4 }, (to, 2), Format::Gray8).iter().take(to as usize).enumerate() {
                let middle = (i as f64 + 0.5) * 200.0 / to as f64 - 0.5;
                assert!((*v as f64 - middle).abs() <= 1.0, "{to}: cell {i} is {v}, not {middle}");
            }
        }
    }

    #[test]
    fn colours_come_out_in_the_order_asked_for() {
        let at = Rect { x: 0, y: 0, w: 2, h: 2 };
        let s = Shot { of: Arc::new(Picture { at, px: [10, 20, 30, 0].repeat(4) }), at };
        assert_eq!(s.read(s.whole(), (1, 1), Format::Rgba8), [30, 20, 10, 255]);
        assert_eq!(s.read(s.whole(), (3, 1), Format::Rgba8), [30, 20, 10, 255].repeat(3)); // larger than it is
    }

    #[test]
    fn outside_the_picture_is_black() {
        let mut s = slope(100, 10);
        s.at = Rect { x: 90, y: -5, w: 20, h: 10 };
        let r = s.read(s.whole(), (20, 10), Format::Gray8);
        assert_eq!((r[0], r[5 * 20], r[5 * 20 + 9], r[5 * 20 + 10]), (0, 90, 99, 0));
    }
}
