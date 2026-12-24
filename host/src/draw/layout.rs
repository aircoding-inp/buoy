//! Where the pieces of a panel stand. A plugin says what they are and where the panel may be; sizes come from the skin.
//!
//! A panel is as wide and as high as its pieces need, at most its `area`, and stands at that side of it from which the
//! area is measured. What is too long ends in "…", and if all is too high it is drawn smaller.

use super::skin::{Skin, Text};
use crate::contract::Corner;
use crate::overlay::{Own, Panel, Piece};
use crate::picture;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, HSTRING, Interface, Result, w};

/// Pixels of the game's picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl Spot {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn less(&self, by: f32) -> Spot { Spot { x: self.x + by, y: self.y + by, w: (self.w - 2.0 * by).max(0.0), h: (self.h - 2.0 * by).max(0.0) } }
}

#[derive(Debug)]
pub enum Item {
    /// `look` is a word for text, or "key".
    Text { at: Spot, text: IDWriteTextLayout, look: &'static str },
    Key { at: Spot },
    Icon { at: Spot, file: String },
    Photo { at: Spot, file: String },
    Arrow { at: Spot, turn: f32 },
    Line { at: Spot },
    Outline { at: Spot, look: &'static str },
}

/// `room`: the most it can take; `k`: pixels for 1 of the skin; `small`: how much smaller it is drawn than the skin says; `cut`: and still not all of it fits.
pub struct Laid { pub plate: Option<Spot>, pub items: Vec<Item>, pub room: Spot, pub k: f32, /// How far the picture's edge has pushed it from where the player wants it.
    pub pushed: (f32, f32), small: f32, cut: bool }

impl Laid {
    /// For authors: what does not fit, each with a word for it.
    pub fn slips(&self) -> Vec<(&'static str, String)> {
        let mut all = vec![];
        for i in &self.items {
            let Item::Text { text, look, .. } = i else { continue };
            let mut lines = [DWRITE_LINE_METRICS::default(); 16];
            let mut n = 0;
            // SAFETY: a plain call; with more lines than there is room for it gives an error, and those are no single line that was cut.
            if unsafe { text.GetLineMetrics(Some(&mut lines), &mut n) }.is_ok() && lines[..n as usize].iter().any(|l| l.isTrimmed.as_bool()) {
                all.push((*look, format!("a `{look}` is wider than there is room for and ends in \"…\"")));
            }
        }
        if self.cut { all.push(("cut", "it has more than fits into its area even when drawn small; the rest is not seen".into())); }
        else if self.small < 0.999 { all.push(("small", format!("it is too high for its area and drawn at {:.0} %", self.small * 100.0))); }
        all
    }
    /// Everything that is drawn lies in here.
    pub fn all(&self) -> Spot {
        let outline = self.items.iter().find_map(|i| match i { Item::Outline { at, .. } => Some(*at), _ => None });
        outline.or(self.plate).or(self.items.first().map(|i| match i { Item::Photo { at, .. } | Item::Text { at, .. } | Item::Key { at } | Item::Icon { at, .. } | Item::Arrow { at, .. } | Item::Line { at } | Item::Outline { at, .. } => *at })).unwrap_or_default()
    }
}

/// Height of a line of text for a size of 1, and where in it the letters stand. The same for every font, so that a panel
/// does not depend on which one is installed.
const LINE: f32 = 1.3;
const BASE: f32 = 1.03;

pub struct Fonts { dw: IDWriteFactory, there: IDWriteFontCollection, formats: RefCell<HashMap<(Vec<String>, i32, u32, bool), IDWriteTextFormat>> }

impl Fonts {
    pub fn new() -> Result<Fonts> {
        // SAFETY: plain calls; what they give is counted by the wrappers.
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut there = None;
            dw.GetSystemFontCollection(&mut there, false)?;
            Ok(Fonts { dw, there: there.ok_or(windows::Win32::Foundation::E_FAIL)?, formats: Default::default() })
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
    pub fn text(&self, t: &Text, text: &str, k: f32, most: f32, wraps: bool) -> Result<(IDWriteTextLayout, f32, f32)> {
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
            Ok((l, width, (m.lineCount.max(1) as f32 * t.size * k * LINE).ceil()))
        }
    }
}

/// Pieces in rows and columns, as they were opened and closed.
enum Node<'a> { Piece(&'a Piece), Box { row: bool, look: &'static str, kids: Vec<Node<'a>> } }

fn tree<'a>(pieces: &mut std::slice::Iter<'a, Piece>, sizes: Sizes) -> Vec<Node<'a>> {
    let mut all = vec![];
    while let Some(p) = pieces.next() {
        match p {
            Piece::End => break,
            Piece::Row(look) | Piece::Column(look) => {
                let kids = tree(pieces, sizes);
                if !kids.is_empty() { all.push(Node::Box { row: matches!(p, Piece::Row(_)), look, kids }); }
            }
            Piece::Outline(_) => {}
            // Not there, or not yet.
            Piece::Image(f, _) if sizes(f).is_none() => {}
            p => all.push(Node::Piece(p)),
        }
    }
    all
}

impl Node<'_> {
    /// Takes all the width there is.
    fn wide(&self) -> bool { match self { Node::Piece(p) => matches!(p, Piece::Image(_, "photo")), Node::Box { row, look, kids } => (*row && *look == "apart") || kids.iter().any(|k| k.wide()) } }
    fn photo(&self) -> bool { matches!(self, Node::Piece(Piece::Image(_, "photo"))) }
    /// May be made narrower.
    fn gives(&self) -> bool { !matches!(self, Node::Piece(Piece::Image(_, "icon") | Piece::Arrow(..) | Piece::Key(..))) }
}

/// Width and height of a picture; None while it is not there.
pub type Sizes<'a> = &'a dyn Fn(&str) -> Option<(u32, u32)>;

struct Work<'a> { fonts: &'a Fonts, skin: &'a Skin, k: f32, /// How much of their height photos get.
    photo: f32, sizes: Sizes<'a>, items: Vec<Item>, /// What was measured at this scale, by node and width: every row asks twice, so what lies eight deep would be measured 256 times.
    known: RefCell<HashMap<(*const (), u32), (f32, f32)>> }

impl Work<'_> {
    fn scale(&mut self, k: f32, photo: f32) { (self.k, self.photo) = (k, photo); self.known.get_mut().clear(); }
    fn gap(&self) -> (f32, f32) { ((self.skin.plate.gap.0 * self.k).round(), (self.skin.plate.gap.1 * self.k).round()) }
    /// Between two pieces one below the other.
    fn below(&self, a: &Node, b: &Node) -> f32 { self.gap().1 + if a.photo() || b.photo() { (self.skin.photo.gap * self.k).round() } else { 0.0 } }
    /// Above a box with a line: the line and as much room on both sides of it.
    fn above(&self, look: &str) -> f32 { if look == "line" { (self.skin.line.width * self.k).max(1.0).round() + 2.0 * (4.0 * self.k).round() } else { 0.0 } }
    /// Size of a node that may be `most` wide.
    fn size(&self, n: &Node, most: f32) -> Result<(f32, f32)> {
        let key = (std::ptr::from_ref(n).cast(), most.to_bits());
        if let Some(s) = self.known.borrow().get(&key) { return Ok(*s); }
        let s = self.measure(n, most)?;
        self.known.borrow_mut().insert(key, s);
        Ok(s)
    }
    fn measure(&self, n: &Node, most: f32) -> Result<(f32, f32)> {
        let (s, k) = (self.skin, self.k);
        Ok(match n {
            Node::Piece(Piece::Text(t, look)) => { let (_, w, h) = self.fonts.text(s.words(look), t, k, most, *look == "text")?; (w, h) }
            Node::Piece(Piece::Key(_, t)) => { let (_, w, h) = self.fonts.text(&s.key.text, t, k, most, false)?; (w + (13.0 * k).round(), h + (4.0 * k).round()) }
            Node::Piece(Piece::Image(f, "photo")) => {
                let (w, h) = (self.sizes)(f).unwrap_or((16, 9));
                let wide = if most < 1e4 { most } else { (160.0 * k).round() };
                (wide, (wide * h as f32 / w as f32 * self.photo).round())
            }
            Node::Piece(Piece::Image(..)) => { let a = (s.icon.size * k).round(); (a, a) }
            Node::Piece(Piece::Arrow(..)) => { let a = (s.arrow.size * k * if s.arrow.disc.0[3] > 0.0 { 1.4 } else { 1.0 }).round(); (a, a) }
            Node::Piece(_) => (0.0, 0.0),
            Node::Box { row: true, look, kids } => {
                let all = self.along(kids, most)?;
                (all.iter().map(|s| s.0).sum::<f32>() + self.gap().0 * (kids.len() - 1) as f32, all.iter().fold(0f32, |h, s| h.max(s.1)) + self.above(look))
            }
            Node::Box { row: false, look, kids } => { let (w, h) = self.stack(kids, most)?; (w, h + self.above(look)) }
        })
    }
    fn stack(&self, kids: &[Node], most: f32) -> Result<(f32, f32)> {
        let all = kids.iter().map(|n| self.size(n, most)).collect::<Result<Vec<_>>>()?;
        Ok((all.iter().fold(0.0, |a, s| s.0.max(a)), all.iter().map(|s| s.1).sum::<f32>() + kids.windows(2).map(|k| self.below(&k[0], &k[1])).sum::<f32>()))
    }
    /// How wide each in a row gets, and how high it is then. If there is not enough for all, the widest give first.
    fn along(&self, kids: &[Node], most: f32) -> Result<Vec<(f32, f32)>> {
        let free = kids.iter().map(|n| self.size(n, f32::INFINITY)).collect::<Result<Vec<_>>>()?;
        let mut w: Vec<f32> = free.iter().map(|s| s.0).collect();
        let room = most - self.gap().0 * (kids.len() - 1) as f32;
        if w.iter().sum::<f32>() > room {
            let mut left = room - kids.iter().zip(&w).filter(|k| !k.0.gives()).map(|k| k.1).sum::<f32>();
            let mut giving: Vec<usize> = (0..kids.len()).filter(|i| kids[*i].gives()).collect();
            giving.sort_by(|a, b| w[*a].total_cmp(&w[*b]));
            for (n, i) in giving.iter().enumerate() {
                w[*i] = w[*i].min((left / (giving.len() - n) as f32).floor()).max(0.0);
                left -= w[*i];
            }
        }
        // Again only where that can change the height.
        kids.iter().zip(&free).zip(w).map(|((n, s), w)| Ok((w, if w < s.0 || n.wide() { self.size(n, w)?.1 } else { s.1 }))).collect()
    }
    /// `side`: 0 is left, 1 is right.
    fn put(&mut self, n: &Node, at: Spot, side: f32) -> Result<()> {
        let (w, h) = self.size(n, at.w)?;
        let whole = matches!(n, Node::Box { .. }) && n.wide();
        let own = if whole { Spot { h, ..at } } else { Spot { x: (at.x + (at.w - w) * side).round(), y: at.y, w, h } };
        match n {
            Node::Piece(Piece::Text(t, look)) => { let text = self.fonts.text(self.skin.words(look), t, self.k, at.w, *look == "text")?.0; self.lean(&text, side)?; self.items.push(Item::Text { at: own, text, look }) }
            Node::Piece(Piece::Key(_, t)) => {
                let (text, w, h) = self.fonts.text(&self.skin.key.text, t, self.k, at.w, false)?;
                self.items.push(Item::Key { at: own });
                self.items.push(Item::Text { at: Spot { x: own.x + ((own.w - w) / 2.0).round(), y: own.y + ((own.h - h) / 2.0).round(), w, h }, text, look: "key" });
            }
            Node::Piece(Piece::Image(f, "photo")) => self.items.push(Item::Photo { at: own, file: f.clone() }),
            Node::Piece(Piece::Image(f, _)) => self.items.push(Item::Icon { at: own, file: f.clone() }),
            Node::Piece(Piece::Arrow(t, _)) => self.items.push(Item::Arrow { at: own, turn: *t }),
            Node::Piece(_) => {}
            Node::Box { row, look, kids } => {
                let above = self.above(look);
                if above > 0.0 { let t = (self.skin.line.width * self.k).max(1.0).round(); self.items.push(Item::Line { at: Spot { h: t, y: own.y + ((above - t) / 2.0).round(), ..at } }); }
                let own = Spot { y: own.y + above, h: own.h - above, ..own };
                if !row { return self.pile(kids, own, side); }
                let all = self.along(kids, at.w)?;
                let (gap, taken) = (self.gap().0, all.iter().map(|s| s.0).sum::<f32>() + self.gap().0 * (kids.len() - 1) as f32);
                let mut x = own.x;
                for (i, (n, (w, h))) in kids.iter().zip(all).enumerate() {
                    let last = *look == "apart" && i > 0 && i == kids.len() - 1;
                    if last { x += own.w - taken; }
                    self.put(n, Spot { x, y: own.y + ((own.h - h) / 2.0).round(), w, h }, if last { 1.0 } else { 0.0 })?;
                    x += w + gap;
                }
            }
        }
        Ok(())
    }
    fn pile(&mut self, kids: &[Node], at: Spot, side: f32) -> Result<()> {
        let mut y = at.y;
        for (i, n) in kids.iter().enumerate() {
            let h = self.size(n, at.w)?.1;
            self.put(n, Spot { y, h, ..at }, side)?;
            y += h + kids.get(i + 1).map_or(0.0, |next| self.below(n, next));
        }
        Ok(())
    }
    /// Lines of one text among each other.
    fn lean(&self, t: &IDWriteTextLayout, side: f32) -> Result<()> {
        // SAFETY: a plain call.
        unsafe { t.SetTextAlignment(if side == 0.0 { DWRITE_TEXT_ALIGNMENT_LEADING } else if side == 1.0 { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_CENTER }) }
    }
}

/// How small text may get before it is cut off instead.
const SMALLEST: f32 = 0.6;

/// `size`: of the game's picture.
pub fn panel(fonts: &Fonts, skin: &Skin, p: &Panel, size: (u32, u32), sizes: Sizes, own: &Own) -> Result<Laid> {
    use Corner::*;
    let side = match p.at.origin { TopLeft | Left | BottomLeft => 0.0, Top | Middle | Bottom => 0.5, TopRight | Right | BottomRight => 1.0 };
    let down = match p.at.origin { _ if p.outline().is_some() => 1.0, TopLeft | Top | TopRight => 0.0, Left | Middle | Right => 0.5, BottomLeft | Bottom | BottomRight => 1.0 };
    let r = picture::place(&p.at, size);
    let mut area = Spot { x: r.x as f32, y: r.y as f32, w: r.w as f32, h: r.h as f32 };
    // What points at something on the screen stays there.
    let moved = *own != Own::default() && p.outline().is_none();
    let own = if moved { *own } else { Own::default() };
    if moved {
        let (w, h, u) = ((area.w * own.size).round(), (area.h * own.size).round(), picture::unit(size));
        area = Spot { x: (area.x + (area.w - w) * side + own.x * u).round(), y: (area.y + (area.h - h) * down + own.y * u).round(), w, h };
    }
    let mut room = area;
    let kids = tree(&mut p.pieces.iter(), sizes);
    let outline = p.outline().map(|look| Item::Outline { at: area, look });
    let unit = picture::unit(size) / 1080.0 * own.size;
    let mut w = Work { fonts, skin, k: unit, photo: 1.0, sizes, items: outline.into_iter().collect(), known: RefCell::default() };
    if kids.is_empty() { return Ok(Laid { plate: None, items: w.items, room, k: unit, pushed: (0.0, 0.0), small: 1.0, cut: false }); }
    let alone = w.items.is_empty() && kids.len() == 1 && kids[0].photo();
    // In an outline the pieces stand at its bottom, off the line.
    let area = if let Some(l) = p.outline() { area.less((skin.outline(l).width + 4.0) * unit) } else { area };
    let (mut pad, mut content);
    loop {
        pad = if alone { (0.0, 0.0) } else { ((skin.plate.pad.0 * w.k).round(), (skin.plate.pad.1 * w.k).round()) };
        let (most, high) = ((area.w - 2.0 * pad.0).max(1.0), area.h - 2.0 * pad.1);
        w.scale(w.k, 1.0);
        content = w.stack(&kids, most)?;
        if content.1 > high {
            // Photos are cut first, but not to a strip: of what there is room for, a text leaves them two fifths.
            w.scale(w.k, 0.0);
            let rest = w.stack(&kids, most)?.1;
            let photos = (content.1 - rest).max(1.0);
            w.scale(w.k, ((high - rest) / photos).clamp(0.4 * (high / photos).clamp(0.0, 1.0), 1.0));
            content = w.stack(&kids, most)?;
        }
        if content.1 <= high + 1.0 || w.k <= unit * SMALLEST { break; }
        w.k = (w.k * 0.93).max(unit * SMALLEST);
    }
    let wide = kids.iter().any(|n| n.wide());
    // In steps, or the plate would tremble with every letter.
    let step = 8.0 * w.k;
    let width = if wide { area.w } else { (((content.0 + 2.0 * pad.0) / step).ceil() * step).round().min(area.w) };
    let height = (content.1 + 2.0 * pad.1).min(area.h);
    let cut = content.1 + 2.0 * pad.1 > area.h + 1.0;
    let mut plate = Spot { x: (area.x + (area.w - width) * side).round(), y: (area.y + (area.h - height) * down).round(), w: width, h: height };
    let mut pushed = (0.0, 0.0);
    if moved {
        // Never out of the picture.
        let (x, y) = (plate.x.min(size.0 as f32 - width).max(0.0) - plate.x, plate.y.min(size.1 as f32 - height).max(0.0) - plate.y);
        pushed = (x, y);
        (plate.x, plate.y, room.x, room.y) = (plate.x + x, plate.y + y, room.x + x, room.y + y);
    }
    // As wide as its area it reads like a page; a small one leans to its side.
    let side = if wide { 0.0 } else { side };
    w.pile(&kids, Spot { x: plate.x + pad.0, y: plate.y + pad.1, w: plate.w - 2.0 * pad.0, h: plate.h - 2.0 * pad.1 }, side)?;
    Ok(Laid { plate: (!alone).then_some(plate), room, k: w.k, pushed, small: w.k / unit, cut, items: w.items })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Area;

    fn lay(at: (Corner, f32, f32, f32, f32), pieces: Vec<Piece>) -> Laid {
        moved(at, pieces, Own::default())
    }
    fn moved(at: (Corner, f32, f32, f32, f32), pieces: Vec<Piece>, own: Own) -> Laid {
        let p = Panel { id: "p".into(), at: Area { origin: at.0, x: at.1, y: at.2, w: at.3, h: at.4 }, movable: true, pieces };
        panel(&Fonts::new().unwrap(), &Skin::default(), &p, (1920, 1080), &|_| Some((1600, 900)), &own).unwrap()
    }
    fn text(t: &str, look: &'static str) -> Piece { Piece::Text(t.into(), look) }
    fn spots(l: &Laid) -> Vec<Spot> { l.items.iter().filter_map(|i| match i { Item::Text { at, .. } | Item::Photo { at, .. } | Item::Arrow { at, .. } | Item::Icon { at, .. } => Some(*at), _ => None }).collect() }
    fn inside(l: &Laid) { let p = l.plate.unwrap(); for s in spots(l) { assert!(s.x >= p.x && s.y >= p.y && s.right() <= p.right() + 0.5 && s.bottom() <= p.bottom() + 0.5, "{s:?} in {p:?}"); } }

    #[test]
    fn as_large_as_its_pieces_and_at_its_corner() {
        let small = |c, x| lay((c, x, 0.1, 0.4, 0.3), vec![text("1.2 千米", "number"), text("总 38.5 千米", "note")]);
        let (l, m, r) = (small(Corner::TopLeft, 0.1), small(Corner::Top, -0.2), small(Corner::TopRight, -0.5));
        for p in [&l, &m, &r] { inside(p); assert!(p.plate.unwrap().w < 200.0 && p.plate.unwrap().h < 80.0); assert_eq!(p.plate.unwrap().y, 108.0); }
        assert_eq!(l.plate.unwrap().x, 108.0);
        assert!((m.plate.unwrap().x + m.plate.unwrap().w / 2.0 - 960.0).abs() <= 1.0);
        assert_eq!(r.plate.unwrap().right(), 1920.0 - 108.0);
        // the shorter text ends where the longer one does
        assert_eq!(spots(&r)[0].right(), spots(&r)[1].right());
        let b = lay((Corner::Bottom, -0.2, -0.3, 0.4, 0.3), vec![text("a", "text")]);
        assert_eq!(b.plate.unwrap().bottom(), 1080.0);
    }
    #[test]
    fn a_bar_with_both_ends_at_the_edges() {
        let name = "一个长得在这一行里怎么也放不下的宝箱名字，后面还有很多很多的说明文字";
        let l = lay((Corner::Top, -0.2, 0.02, 0.4, 0.1), vec![Piece::Row("apart"), Piece::Arrow(30.0, "arrow"), Piece::Column("plain"), text(name, "title"), text("临河区", "note"), Piece::End, Piece::Column("plain"), text("128", "number"), text("剩 1037", "note"), Piece::End, Piece::End]);
        let (p, s) = (l.plate.unwrap(), spots(&l));
        inside(&l);
        assert_eq!(p.w, 432.0);
        assert_eq!((s[0].x, s[4].right(), s[3].right()), (p.x + 14.0, p.right() - 14.0, p.right() - 14.0));
        assert!(s[1].right() < s[4].x && s[1].w > 200.0, "the long name gives way, not the number: {s:?}");
        assert_eq!(l.slips().iter().map(|s| s.0).collect::<Vec<_>>(), ["title"]);
    }
    #[test]
    fn too_much_is_drawn_smaller() {
        let l = lay((Corner::Top, -0.1, 0.02, 0.2, 0.1), (0..6).map(|i| text(&i.to_string(), "text")).collect());
        assert!(l.k < 1.0 && l.k >= SMALLEST && l.slips()[0].0 == "small");
        inside(&l);
        let l = lay((Corner::Top, -0.1, 0.02, 0.2, 0.1), (0..60).map(|i| text(&i.to_string(), "text")).collect());
        assert_eq!(l.plate.unwrap().h, 108.0);
        assert_eq!(l.slips()[0].0, "cut");
    }
    #[test]
    fn photos() {
        // alone it fills the width, without a plate
        let l = lay((Corner::Right, -0.36, -0.12, 0.32, 0.24), vec![Piece::Image("p.jpg".into(), "photo")]);
        assert!(l.plate.is_none() && matches!(l.items[0], Item::Photo { at: Spot { w: 346.0, h: 195.0, .. }, .. }));
        // with a line of text it is cut to what is left
        let l = lay((Corner::Right, -0.36, -0.12, 0.32, 0.2), vec![Piece::Image("p.jpg".into(), "photo"), text("石阶上", "note")]);
        inside(&l);
        assert_eq!(l.k, 1.0);
        assert!(spots(&l)[0].h > 140.0 && l.plate.unwrap().h <= 216.0);
        assert_eq!(spots(&l)[1].y - spots(&l)[0].bottom(), 7.0);
    }
    #[test]
    fn a_picture_that_is_not_there() {
        let p = |pieces| Panel { id: "p".into(), at: Area { origin: Corner::Right, x: -0.36, y: -0.12, w: 0.32, h: 0.2 }, movable: true, pieces };
        let lay = |p: &Panel, sizes: Sizes| panel(&Fonts::new().unwrap(), &Skin::default(), p, (1920, 1080), sizes, &Own::default()).unwrap();
        let (with, without) = (p(vec![Piece::Image("p.jpg".into(), "photo"), text("石阶上", "note")]), p(vec![text("石阶上", "note")]));
        assert_eq!(spots(&lay(&with, &|_| None)), spots(&lay(&without, &|_| None)));
        assert_eq!(lay(&p(vec![Piece::Image("p.jpg".into(), "photo")]), &|_| None).all(), Spot::default());
    }
    #[test]
    fn as_the_player_wants_it() {
        let at = (Corner::TopRight, -0.5, 0.1, 0.4, 0.2);
        let with = |own| { let l = moved(at, vec![text("1.2 千米", "number")], own); inside(&l); l.plate.unwrap() };
        let (a, b) = (with(Own::default()), with(Own { x: -0.1, y: 0.05, size: 1.5, shade: 1.0 }));
        assert_eq!((b.right(), b.y), (a.right() - 108.0, a.y + 54.0));
        assert!((b.h / a.h - 1.5).abs() < 0.05, "{a:?} {b:?}");
        // Too far away it stays at the edge.
        let c = with(Own { x: 9.0, y: 9.0, ..Own::default() });
        assert_eq!((c.right(), c.bottom()), (1920.0, 1080.0));
        let l = moved(at, vec![text("1.2 千米", "number")], Own { x: 0.2, ..Own::default() });
        assert_eq!(l.pushed, (l.plate.unwrap().x - a.x - 216.0, 0.0));
        assert!(l.pushed.0 < -100.0);
    }
    /// A photo that is higher than wide, and little room.
    #[test]
    fn an_upright_photo() {
        let p = |pieces| Panel { id: "p".into(), at: Area { origin: Corner::BottomRight, x: -0.34, y: -0.2, w: 0.32, h: 0.18 }, movable: true, pieces };
        let lay = |p: &Panel| panel(&Fonts::new().unwrap(), &Skin::default(), p, (1920, 1080), &|_| Some((900, 1600)), &Own::default()).unwrap();
        let photo = || Piece::Image("p.jpg".into(), "photo");
        assert_eq!(spots(&lay(&p(vec![photo()])))[0].h, 194.0);
        let l = lay(&p(vec![photo(), text("石阶上", "note")]));
        inside(&l);
        assert!(spots(&l)[0].h > 60.0);
    }
    #[test]
    fn what_is_empty_takes_no_room() {
        let (a, e) = (|| Piece::Row("apart"), || Piece::End);
        let l = lay((Corner::Top, -0.2, 0.0, 0.4, 0.3), vec![Piece::Row("line"), a(), e(), e()]);
        assert!(l.plate.is_none() && l.items.is_empty());
        // As wide as its area also with one piece left.
        let l = lay((Corner::Top, -0.2, 0.0, 0.4, 0.3), vec![a(), text("标为已收集", "note"), e()]);
        assert_eq!(l.plate.unwrap().w, 432.0);
        let p = l.plate.unwrap();
        assert!(spots(&l)[0].x < p.x + 20.0);
    }
    /// As deep as a plugin may go.
    #[test]
    fn rows_within_rows() {
        let deep = |n: usize| (0..n).flat_map(|i| [Piece::Row("plain"), text(&format!("第 {i} 层"), "text")]).chain((0..n).map(|_| Piece::End)).collect::<Vec<_>>();
        let l = lay((Corner::TopLeft, 0.0, 0.0, 1.0, 0.5), deep(8));
        inside(&l);
        assert_eq!(spots(&l).len(), 8);
        assert!(spots(&l).windows(2).all(|s| s[1].x > s[0].right()));
        // Each more costs as much as the one before, also where every width is asked for: here for the innermost photo, with too little room.
        let asked = |n: usize| {
            let count = std::cell::Cell::new(0);
            let pieces = (0..n).flat_map(|_| [Piece::Row("apart"), text("第几层", "text")]).chain([Piece::Image("p.jpg".into(), "photo"), text("石阶上", "text")]).collect();
            let p = Panel { id: "p".into(), at: Area { origin: Corner::Top, x: -0.2, y: 0.0, w: 0.4, h: 0.02 }, movable: true, pieces };
            panel(&Fonts::new().unwrap(), &Skin::default(), &p, (1920, 1080), &|_| { count.set(count.get() + 1); Some((1600, 900)) }, &Own::default()).unwrap();
            count.get()
        };
        let all = [2, 4, 6, 8].map(asked);
        assert!(all[3] < 2 * all[1] + 10, "{all:?}");
    }
    #[test]
    fn long_text_goes_over_lines() {
        let l = lay((Corner::Top, -0.15, 0.0, 0.3, 0.3), vec![text("从喷泉旁的石阶上到二层平台，绕过铁门，宝箱在花坛后面的长椅边上", "text")]);
        inside(&l);
        assert!(spots(&l)[0].h > 30.0);
    }
}
