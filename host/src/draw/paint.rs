//! Paints what plugins show: on a picture in memory, or on whatever a window shows.

use super::canvas::{At, Bitmap, Canvas, Easel, Figure, Fonts, Result, Step, Words};
use super::layout::{self, Item, Laid, Spot};
use super::skin::{Color, Mark as MarkLook, Shape, Skin, Text};
use crate::contract::{Area, Corner};
use crate::files::Where;
use crate::overlay::{Mark, Own, Panel, Piece, Scene, Veil, View};
use crate::picture::{self, Image, Picture, Rect};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
/// A plugin's picture, kept while something shows it. `size`: as it came; what is kept is `has`, no more than it is drawn with.
struct Kept { size: (u32, u32), has: (u32, u32), bitmap: Bitmap }
impl Kept { fn enough(&self, side: u32) -> bool { self.has == self.size || self.has.0.min(self.has.1) >= side } }

/// How much of a photo without a plate stays when it is faded: it has to be found again.
const FAINT: f32 = 0.25;

pub struct Painter {
    skin: Arc<Skin>,
    pub fonts: Fonts,
    pub easel: Easel,
    /// With the number they have in the scene; None: it cannot be read.
    pictures: HashMap<(String, String), (u64, Option<Kept>)>,
}

fn v(x: f32, y: f32) -> At { At { x, y } }
fn seen(c: &Color) -> bool { c.0[3] > 0.0 }
impl Painter {
    pub fn new() -> Result<Painter> { Ok(Painter { skin: Default::default(), fonts: Fonts::new()?, easel: Easel::new()?, pictures: HashMap::new() }) }

    // ---- pictures of plugins

    /// `side`: how many pixels it is drawn with at the most, the shorter way.
    fn load(&self, at: &Where, side: u32) -> Option<Kept> {
        let i = Image::decode(&at.read().ok()?).ok()?;
        let (size, mut has, mut px) = ((i.w, i.h), (i.w, i.h), i.rgba);
        for p in px.chunks_exact_mut(4) { let m = |c: u8| (c as u32 * p[3] as u32 / 255) as u8; [p[0], p[1], p[2]] = [m(p[0]), m(p[1]), m(p[2])]; }
        while has.0.min(has.1) / 2 >= side.max(1) { px = halved(&px, has.0 as usize); has = (has.0 / 2, has.1 / 2); }
        Some(Kept { size, has, bitmap: self.easel.bitmap(has, px).ok()? })
    }
    /// Gets ready for a scene over a picture of this size: its skin, and the pictures it needs and no others. Which of them are
    /// not what they were.
    pub fn take(&mut self, scene: &Scene, size: (u32, u32)) -> BTreeSet<(String, String)> {
        self.skin = scene.skin.clone();
        let (skin, unit) = (self.skin.clone(), picture::unit(size));
        let mut all: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        let mut need = |id, file, side: f32| { let n = all.entry((id, file)).or_default(); *n = (*n).max(side.ceil() as u32); };
        for (id, p) in &scene.panels {
            let by = scene.own(id, p).size * unit * if p.free() { skin.free.size } else { 1.0 };
            for i in &p.pieces { if let Piece::Image(f, look) = i && *look != "lamp" { need(id.as_str(), f.as_str(), by * if *look == "photo" { p.at.w } else { skin.icon.size / 1080.0 }); } }
        }
        for (_, _, v) in &scene.views { for (id, m) in scene.on(v) { for i in m.items.iter().filter(|i| !i.image.is_empty()) { need(id, i.image.as_str(), skin.mark(i.look).size * unit / 1080.0); } } }
        self.pictures.retain(|k, _| all.contains_key(&(k.0.as_str(), k.1.as_str())));
        let mut other = BTreeSet::new();
        for ((id, name), side) in all {
            let key = (id.to_string(), name.to_string());
            let (at, old) = (scene.pictures.get(&key), self.pictures.get(&key));
            if at.map(|a| a.0) == old.map(|o| o.0) && old.and_then(|o| o.1.as_ref()).is_none_or(|k| k.enough(side)) { continue; }
            match at { Some((n, at)) => { let k = self.load(at, side); self.pictures.insert(key.clone(), (*n, k)); } None => { self.pictures.remove(&key); } }
            other.insert(key);
        }
        other
    }
    fn picture(&self, plugin: &str, name: &str) -> Option<&Kept> { self.pictures.get(&(plugin.to_string(), name.to_string()))?.1.as_ref() }

    pub fn lay(&self, plugin: &str, p: &Panel, size: (u32, u32), own: &Own) -> Result<Laid> { layout::panel(&self.fonts, &self.skin, p, size, &|f| self.picture(plugin, f).map(|k| k.size), own) }

    // ---- drawing; the place of everything is that in the game's picture, `to` has it moved to where it belongs

    /// The plate's outline, so far inside its edge.
    fn edge(&self, s: &Spot, k: f32, inside: f32) -> Figure {
        let (s, r) = (s.less(inside), self.skin.plate.corner * k);
        let r = match self.skin.plate.shape { Shape::Hollow => r, _ => (r - inside).max(0.0) }.min(s.w / 2.0).min(s.h / 2.0);
        if self.skin.plate.shape == Shape::Round || r <= 0.0 { return Figure::Round(s, r); }
        let (l, t, e, b) = (s.x, s.y, s.right(), s.bottom());
        let corners = [(v(e - r, t), v(e, t + r)), (v(e, b - r), v(e - r, b)), (v(l + r, b), v(l, b - r)), (v(l, t + r), v(l + r, t))];
        Figure::Shape(v(l + r, t), corners.into_iter().flat_map(|(from, corner)| [Step::Line(from), if self.skin.plate.shape == Shape::Cut { Step::Line(corner) } else { Step::Arc(corner, r) }]).collect())
    }
    /// `shade`: how much of the plate's own opacity the player leaves it.
    pub fn panel(&self, to: &Canvas, plugin: &str, l: &Laid, shade: f32, arrows: bool) -> Result<()> {
        let (s, k) = (&self.skin, l.k);
        for i in &l.items {
            let Item::Outline { at, look } = i else { continue };
            let o = s.outline(look);
            let (w, r) = (o.width * k, s.plate.corner * k);
            if seen(&o.shade) { to.fill(&Figure::Round(*at, r), &o.shade, 1.0)?; }
            to.draw(&Figure::Round(at.less(w / 2.0), r - w / 2.0), &o.color, 1.0, w)?;
        }
        let Some(p) = &l.plate else { return self.items(to, plugin, l, shade, arrows) };
        if l.free { return to.inside(p, || self.items(to, plugin, l, 1.0, arrows)); }
        if seen(&s.plate.fill) && shade > 0.0 { to.fill(&self.edge(p, k, 0.0), &s.plate.fill, shade)?; }
        if seen(&s.plate.frame) { let w = (s.plate.frame_width * k).max(1.0); to.draw(&self.edge(p, k, s.plate.frame_in * k + w / 2.0), &s.plate.frame, shade, w)?; }
        // What is too much for its area ends here.
        to.inside(p, || self.items(to, plugin, l, shade, arrows))
    }
    fn items(&self, to: &Canvas, plugin: &str, l: &Laid, shade: f32, arrows: bool) -> Result<()> {
        let (s, k) = (&self.skin, l.k);
        for i in &l.items {
            match i {
                Item::Text { at, text, look } => {
                    let (c, on) = match *look { "key" => (&s.key.text.color, true), "head" => (&s.head.text.color, true), look => (&s.words(look).color, false) };
                    // A key's letters stand on their cap, not on the game, and a head's on its disc.
                    if l.free && !on { self.glow(to, text, at, k * s.words(look).size / s.title.size)?; }
                    // On a faded plate letters need an edge of their own.
                    if shade < 0.5 && !on {
                        let dark = Color([0.0, 0.0, 0.0, 0.35]);
                        for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 1.4)] { to.text(text, v(at.x + x * k, at.y + y * k), &dark, false)?; }
                    }
                    to.text(text, v(at.x, at.y), c, true)?;
                }
                Item::Key { at } => to.fill(&Figure::Round(*at, s.key.corner * k), &s.key.fill, 1.0)?,
                Item::Head { at, tone } => to.fill(&Figure::Disc(*at), &s.head.tones[*tone as usize % s.head.tones.len()], 1.0)?,
                Item::Line { at } => to.fill_rect(at, &s.line.color)?,
                Item::Icon { at, file } => self.icon(to, plugin, file, at)?,
                Item::Lamp { at, sign } => self.lamp(to, sign, at)?,
                Item::Photo { at, file } => self.photo(to, plugin, file, at, s.photo.corner * k, if l.plate.is_none() { shade.max(FAINT) } else { 1.0 })?,
                Item::Arrow { at, turn } => {
                    let disc = if l.free { &s.free.disc } else { &s.arrow.disc };
                    if seen(disc) { to.fill(&Figure::Disc(*at), disc, 1.0)?; }
                    if l.free && seen(&s.free.ring) { let w = s.free.ring_width * k; to.draw(&Figure::Disc(at.less(w / 2.0)), &s.free.ring, 1.0, w)?; }
                    if arrows { self.arrow(to, at, *turn, l.free)?; }
                }
                Item::Outline { .. } => {}
            }
        }
        Ok(())
    }
    /// It lights up what is around it: the light grows from its edge to the disc, on which its sign stands.
    fn lamp(&self, to: &Canvas, sign: &str, at: &Spot) -> Result<()> {
        let (s, r) = (&self.skin.lamp, at.w / 2.0);
        let disc = r * 0.66;
        for i in 0..9 { to.fill(&Figure::Disc(at.less((r - disc) * i as f32 / 9.0)), &s.glow, 0.035 + 0.012 * i as f32)?; }
        to.fill(&Figure::Disc(at.less(r - disc)), &s.fill, 1.0)?;
        let k = disc * 1.3 / 24.0;
        for l in crate::signs::sign(sign).iter().flat_map(|s| &s.strokes) {
            let l: Vec<At> = l.iter().map(|p| v(at.x + r + (p.0 - 12.0) * k, at.y + r + (p.1 - 12.0) * k)).collect();
            to.line(&l, &s.color, 1.0, s.width * k)?;
        }
        Ok(())
    }
    /// `k`: of the title; smaller letters have less around them.
    /// What letters without a plate stand on: dark at them, less further out, so that they can be read on snow too.
    fn glow(&self, to: &Canvas, text: &Words, at: &Spot, k: f32) -> Result<()> {
        let Color([r, g, b, a]) = self.skin.free.edge;
        if a <= 0.0 { return Ok(()) }
        for (part, dark) in [(1.0, 0.06), (0.6, 0.12), (0.25, 0.3)] {
            let far = self.skin.free.edge_width * k * part;
            for i in 0..12 {
                let (y, x) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                to.text(text, v(at.x + x * far, at.y + y * far), &Color([r, g, b, a * dark]), false)?;
            }
        }
        Ok(())
    }
    /// The needle alone: it is what turns.
    pub fn arrow(&self, to: &Canvas, at: &Spot, turn: f32, free: bool) -> Result<()> {
        let half = if seen(if free { &self.skin.free.disc } else { &self.skin.arrow.disc }) { at.w / 2.8 } else { at.w / 2.0 };
        let (sin, cos) = turn.to_radians().sin_cos();
        let p = |x: f32, y: f32| v(at.x + at.w / 2.0 + (x * cos - y * sin) * half, at.y + at.h / 2.0 + (x * sin + y * cos) * half);
        to.fill(&Figure::Shape(p(0.0, -0.92), vec![Step::Line(p(0.7, 0.82)), Step::Line(p(0.0, 0.42)), Step::Line(p(-0.7, 0.82))]), &self.skin.arrow.color, 1.0)
    }
    /// Shown whole.
    fn icon(&self, on: &Canvas, plugin: &str, file: &str, at: &Spot) -> Result<()> {
        let Some(p) = self.picture(plugin, file) else { return Ok(()) };
        let (w, h) = (p.has.0 as f32, p.has.1 as f32);
        let k = (at.w / w).min(at.h / h);
        let to = Spot { x: at.x + (at.w - w * k) / 2.0, y: at.y + (at.h - h * k) / 2.0, w: w * k, h: h * k };
        on.bitmap(&p.bitmap, &to, None, 1.0)
    }
    /// Fills its place.
    fn photo(&self, to: &Canvas, plugin: &str, file: &str, at: &Spot, corner: f32, shade: f32) -> Result<()> {
        let Some(p) = self.picture(plugin, file) else { return Ok(()) };
        let (w, h) = (p.has.0 as f32, p.has.1 as f32);
        let k = (at.w / w).max(at.h / h);
        let from = Spot { x: (w - at.w / k) / 2.0, y: (h - at.h / k) / 2.0, w: at.w / k, h: at.h / k };
        to.within(&Figure::Round(*at, corner), at, || to.bitmap(&p.bitmap, at, Some(&from), shade))
    }

    /// What lies on a view, and where.
    pub fn chart<'a>(&self, scene: &'a Scene, w: &'a View, size: (u32, u32)) -> Chart<'a> {
        let r = picture::place(&w.on, size);
        let mut c = Chart { on: Spot { x: r.x as f32, y: r.y as f32, w: r.w as f32, h: r.h as f32 }, round: w.round, k: picture::unit(size) / 1080.0, gap: if w.round { self.skin.path.alone * picture::unit(size) / 1080.0 } else { 0.0 }, veils: vec![], ends: [r.x > 0, r.y > 0, r.right() < size.0 as i32, r.bottom() < size.1 as i32], sight: (w.origin.x, w.origin.y, w.scale / picture::unit(size) as f64, w.turn), paths: vec![], marks: vec![], held: vec![] };
        let look = Looking::new(w, &c.on, size);
        for (plugin, m) in scene.on(w) {
            if let Some(v) = &m.veil { if !w.round { c.veils.push(v); } continue; }
            let spots: Vec<At> = m.items.iter().map(|i| look.at(i.x, i.y)).collect();
            if m.path {
                let from = scene.player.as_ref().filter(|p| p.0 == w.chart).map(|p| look.at(p.1, p.2));
                c.paths.push((from.is_some(), from.into_iter().chain(spots.iter().copied()).collect()));
            }
            if c.gap > 0.0 { continue; }
            for (i, at) in m.items.iter().zip(spots) {
                let half = self.skin.mark(i.look).size * c.k / 2.0;
                if look.shows(&at, half) { c.marks.push((plugin, i, at, 1.0)); }
                // Where to go next stays in sight.
                else if i.look == "next" { c.held.push((plugin, i, look.rim(&at, half * 0.8), 0.8)); }
            }
        }
        c.marks.sort_by_key(|m| match m.1.look { "maybe" => 0, "stop" => 1, "way" => 2, _ => 3 });
        c
    }
    /// All of it lies in here; None: there is nothing. What reaches out of the view does so by at most `over`.
    pub fn reach(&self, c: &Chart, over: f32) -> Option<Spot> {
        let (l, t, r, b) = (c.on.x - over, c.on.y - over, c.on.right() + over, c.on.bottom() + over);
        if !c.veils.is_empty() { return Some(Spot { x: l.floor(), y: t.floor(), w: r.ceil() - l.floor(), h: b.ceil() - t.floor() }); }
        let p = &self.skin.path;
        let paths = c.paths.iter().map(|p| &p.1).filter(|p| p.len() > 1).flatten().map(|at| (*at, (p.width / 2.0 + p.edge_width) * c.k));
        let marks = c.marks.iter().map(|m| (m.2, self.skin.mark(m.1.look).size * c.k * m.3 / 2.0));
        around(paths.chain(marks), [l, t, r, b])
    }
    /// The same for the marks held at the rim.
    pub fn reach_held(&self, c: &Chart) -> Option<Spot> {
        around(c.held.iter().map(|m| (m.2, self.skin.mark(m.1.look).size * c.k * m.3 / 2.0)), [c.on.x, c.on.y, c.on.right(), c.on.bottom()])
    }
    /// `cut`: paths end at the view's rim; without, whoever shows it cuts it there.
    pub fn view(&self, to: &Canvas, c: &Chart, cut: bool) -> Result<()> {
        let draw = || c.veils.iter().try_for_each(|w| self.veil(to, c, w)).and_then(|()| c.paths.iter().try_for_each(|(led, p)| self.path(to, p, *led, c.gap, c.k))).and_then(|()| self.marks(to, c, &c.marks));
        if cut { to.within(&if c.round { Figure::Disc(c.on) } else { Figure::Round(c.on, 0.0) }, &c.on, draw) } else { draw() }
    }
    /// Reckoned for one of so many pixels each way and smoothed between, and fading where the view ends within the picture. It reaches out of the view as far as it may slide.
    fn veil(&self, to: &Canvas, c: &Chart, w: &Veil) -> Result<()> {
        const EACH: f32 = 4.0;
        let Color([r, g, b, a]) = self.skin.veil.color;
        let all = c.on.less(-64.0);
        let (wide, high) = ((all.w / EACH).ceil() as u32, (all.h / EACH).ceil() as u32);
        let (x0, y0, per, turn) = c.sight;
        let (sin, cos) = (turn as f64).to_radians().sin_cos();
        // From 0 at one edge or the other to 1 further in.
        let fade = |at: f32, from: f32, to: f32, (first, last): (bool, bool)| { let r = 48.0 * c.k; [(first, at - from), (last, to - at)].iter().filter(|e| e.0).fold(1.0, |s: f32, e| s * (e.1 / r).clamp(0.0, 1.0)) };
        let [left, top, right, bottom] = c.ends;
        let mut px = Vec::with_capacity((wide * high * 4) as usize);
        let across: Vec<f32> = (0..wide).map(|i| fade(all.x + (i as f32 + 0.5) * EACH, c.on.x, c.on.right(), (left, right))).collect();
        for j in 0..high {
            let down = fade(all.y + (j as f32 + 0.5) * EACH, c.on.y, c.on.bottom(), (top, bottom));
            let y = ((j as f32 + 0.5) * EACH - all.h / 2.0) as f64 * per;
            for i in 0..wide {
                let x = ((i as f32 + 0.5) * EACH - all.w / 2.0) as f64 * per;
                let s = w.at(x0 + x * cos - y * sin, y0 + x * sin + y * cos);
                // Steeper than the way from cell to cell: the edge is soft, and the cells do not show.
                let s = ((s - 0.2) / 0.6).clamp(0.0, 1.0);
                let s = s * s * (3.0 - 2.0 * s) * a * 255.0 * down * across[i as usize];
                px.extend([r * s, g * s, b * s, s].map(|v| (v + 0.5) as u8));
            }
        }
        to.bitmap(&self.easel.bitmap((wide, high), px)?, &Spot { w: wide as f32 * EACH, h: high as f32 * EACH, ..all }, None, 1.0)
    }
    /// The marks held at the rim: they do not move with the map.
    pub fn held(&self, to: &Canvas, c: &Chart) -> Result<()> { self.marks(to, c, &c.held) }
    fn marks(&self, to: &Canvas, c: &Chart, all: &[Placed]) -> Result<()> { all.iter().try_for_each(|(plugin, m, at, by)| self.mark(to, plugin, m, at, c.k * by)) }
    /// Around a panel that can be moved now.
    pub fn hold(&self, to: &Canvas, at: &Spot, k: f32) -> Result<()> {
        let w = (1.5 * k).max(1.0);
        for (inside, c) in [(w / 2.0, [1.0, 1.0, 1.0, 0.9]), (w * 1.5, [0.0, 0.0, 0.0, 0.5])] {
            to.draw(&Figure::Round(at.less(inside), 0.0), &Color(c), 1.0, w)?;
        }
        Ok(())
    }
    fn mark(&self, to: &Canvas, plugin: &str, m: &Mark, at: &At, k: f32) -> Result<()> {
        let MarkLook { size, fill, color, width } = self.skin.mark(m.look);
        let s = Spot { x: at.x - size * k / 2.0, y: at.y - size * k / 2.0, w: size * k, h: size * k };
        if seen(fill) { to.fill(&Figure::Disc(s), fill, 1.0)?; }
        if seen(color) && *width > 0.0 { to.draw(&Figure::Disc(s.less(width * k / 2.0)), color, 1.0, width * k)?; }
        if self.picture(plugin, &m.image).is_none() { return if seen(color) { to.fill(&Figure::Disc(s.less(s.w * 0.36)), color, 1.0) } else { Ok(()) }; }
        self.icon(to, plugin, &m.image, &s.less(s.w * 0.15))
    }
    /// Clear is the way from the player to the first place, if it is `led` there; what comes after it is only hinted at.
    fn path(&self, to: &Canvas, all: &[At], led: bool, gap: f32, k: f32) -> Result<()> {
        if gap > 0.0 {
            for (i, leg) in all.windows(2).enumerate() {
                let ((a, b), at_player) = ((leg[0], leg[1]), led && i == 0);
                let (x, y) = (b.x - a.x, b.y - a.y);
                let (long, from) = (x.hypot(y), if at_player { 0.0 } else { gap });
                if long <= from + gap { continue; }
                let on = |d: f32| At { x: a.x + x * d / long, y: a.y + y * d / long };
                self.line(to, &[on(from), on(long - gap)], k, if at_player { 1.0 } else { self.skin.path.later })?;
            }
            return Ok(());
        }
        self.line(to, &all[led as usize..], k, self.skin.path.later)?;
        if led { self.line(to, &all[..all.len().min(2)], k, 1.0)?; }
        Ok(())
    }
    fn line(&self, to: &Canvas, all: &[At], k: f32, shade: f32) -> Result<()> {
        if all.len() < 2 { return Ok(()); }
        let p = &self.skin.path;
        if seen(&p.edge) && p.edge_width > 0.0 { to.line(all, &p.edge, shade, (p.width + 2.0 * p.edge_width) * k)?; }
        to.line(all, &p.color, shade, p.width * k)
    }

    // ---- all at once

    /// The game's whole picture with everything on it, as the player would see it.
    pub fn whole(&mut self, scene: &Scene, game: &Picture) -> Result<Picture> {
        let size = (game.at.w, game.at.h);
        self.take(scene, size);
        self.on(game, |me, dc| {
            for (_, _, v) in &scene.views { let c = me.chart(scene, v, size); me.view(dc, &c, true)?; me.held(dc, &c)?; }
            for (plugin, p) in &scene.panels { let own = scene.own(plugin, p); me.panel(dc, plugin, &me.lay(plugin, p, size, &own)?, own.shade, true)?; }
            Ok(())
        })
    }
    /// One panel by itself with nothing behind it, as large as in a game's picture of this size, and where in that it lies. The
    /// scene names its skin, its pictures and what the player made of it. Last, how far the picture's edge has pushed it.
    pub fn alone(&mut self, scene: &Scene, plugin: &str, p: &Panel, size: (u32, u32)) -> Result<(Image, Rect, (f32, f32))> {
        self.take(scene, size);
        let own = scene.own(plugin, p);
        let l = self.lay(plugin, p, size, &own)?;
        let s = l.all().less(-1.0);
        let at = Rect { x: s.x.floor() as i32, y: s.y.floor() as i32, w: (s.w.ceil() as u32 + 1).clamp(1, size.0), h: (s.h.ceil() as u32 + 1).clamp(1, size.1) };
        let mut px = vec![0; at.w as usize * at.h as usize * 4];
        self.easel.over(&mut px, at.w, at.h, |to| { to.begin_at(v(at.x as f32, at.y as f32)); self.panel(to, plugin, &l, own.shade, true) })?;
        for p in px.chunks_exact_mut(4) { let a = p[3].max(1) as u32; let m = |c: u8| (c as u32 * 255 / a).min(255) as u8; [p[0], p[1], p[2]] = [m(p[2]), m(p[1]), m(p[0])]; }
        Ok((Image { w: at.w, h: at.h, rgba: px }, at, l.pushed))
    }
    /// Lines with their distances from a corner in units of `area`, over the part of the game's picture that is to be read.
    pub fn grid(&self, to: &Canvas, corner: Corner, size: (u32, u32), part: &Rect) -> Result<()> {
        let unit = picture::unit(size);
        let zero = picture::place(&Area { origin: corner, x: 0.0, y: 0.0, w: 0.001, h: 0.001 }, size);
        let step = [0.002, 0.005, 0.01, 0.02, 0.05, 0.1].into_iter().find(|s| part.w.max(part.h) as f32 / unit / s <= 20.0).unwrap_or(0.2);
        let words = Text { font: vec![], size: 11.0 * part.w.min(part.h) as f32 / unit + 5.0, weight: 600, color: Color([1.0, 1.0, 0.3, 1.0]) };
        let (l, t, r, b) = (part.x as f32, part.y as f32, part.right() as f32, part.bottom() as f32);
        let k = unit / 1080.0;
        for upright in [true, false] {
            let (from, end, zero) = if upright { (l, r, zero.x as f32) } else { (t, b, zero.y as f32) };
            for i in ((from - zero) / unit / step).ceil() as i32..=((end - zero) / unit / step).floor() as i32 {
                let at = (zero + i as f32 * step * unit).round();
                let line = if upright { Spot { x: at, y: t, w: 1.0, h: b - t } } else { Spot { x: l, y: at, w: r - l, h: 1.0 } };
                let (text, w, h) = self.fonts.text(&words, &format!("{:.*}", if step < 0.01 { 3 } else { 2 }, i as f32 * step), k, 1000.0, false)?;
                let place = if upright { Spot { x: (at + 2.0).min(r - w), y: t, w, h } } else { Spot { x: l, y: (at + 1.0).min(b - h), w, h } };
                to.fill_rect(&line, &Color([1.0, 1.0, 0.3, if i % 5 == 0 { 0.8 } else { 0.4 }]))?;
                to.fill_rect(&place, &Color([0.0, 0.0, 0.0, 0.7]))?;
                to.text(&text, v(place.x, place.y), &words.color, false)?;
            }
        }
        Ok(())
    }
    /// Draws over a picture and gives back the result.
    pub fn on(&self, under: &Picture, draw: impl FnOnce(&Painter, &Canvas) -> Result<()>) -> Result<Picture> {
        let mut px: Vec<u8> = under.px.clone();
        for p in px.chunks_exact_mut(4) { p[3] = 255; }
        self.easel.over(&mut px, under.at.w, under.at.h, |to| draw(self, to))?;
        Ok(Picture { at: Rect { ..under.at }, px })
    }
}

/// What reaches so far from these places, in whole pixels and within `most`.
fn around(all: impl Iterator<Item = (At, f32)>, [l, t, r, b]: [f32; 4]) -> Option<Spot> {
    let all = all.map(|(at, half)| [at.x - half, at.y - half, at.x + half, at.y + half]).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
    let (x, y) = ((all[0] - 1.0).clamp(l, r).floor(), (all[1] - 1.0).clamp(t, b).floor());
    let s = Spot { x, y, w: (all[2] + 1.0).clamp(l, r).ceil() - x, h: (all[3] + 1.0).clamp(t, b).ceil() - y };
    (s.w >= 1.0 && s.h >= 1.0).then_some(s)
}

/// A mark, whose it is, where it lies in the game's picture, and how large it is drawn.
pub type Placed<'a> = (&'a str, &'a Mark, At, f32);
/// Places are those of the game's picture. `held`: marks beyond the view, held at its rim.
pub struct Chart<'a> { on: Spot, round: bool, k: f32, /// Only paths are shown, and they stop so far from each place; 0: marks too.
    gap: f32, veils: Vec<&'a Veil>, /// The chart's point in its middle, units in a pixel, and what points up.
    sight: (f64, f64, f64, f32), /// Whether the game's picture goes on beyond its left, upper, right and lower edge.
    ends: [bool; 4], /// Whether it begins at the player, and all its points.
    paths: Vec<(bool, Vec<At>)>, marks: Vec<Placed<'a>>, pub held: Vec<Placed<'a>> }

/// Half as wide and high, each pixel the mean of four; `w`: as it is.
fn halved(px: &[u8], w: usize) -> Vec<u8> {
    let row = w * 4;
    let mut out = Vec::with_capacity(px.len() / 4);
    for two in px.chunks_exact(row * 2) {
        let (a, b) = two.split_at(row);
        for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) { out.extend((0..4).map(|c| ((a[c] as u32 + a[c + 4] as u32 + b[c] as u32 + b[c + 4] as u32 + 2) / 4) as u8)); }
    }
    out
}

/// From places on a chart to places in the game's picture.
struct Looking<'a> { on: &'a Spot, round: bool, origin: (f64, f64), per: f64, turn: (f64, f64) }

impl Looking<'_> {
    fn new<'a>(w: &View, on: &'a Spot, size: (u32, u32)) -> Looking<'a> { Looking { on, round: w.round, origin: (w.origin.x, w.origin.y), per: w.scale / picture::unit(size) as f64, turn: (w.turn as f64).to_radians().sin_cos() } }
    fn at(&self, x: f64, y: f64) -> At {
        let (dx, dy, (sin, cos)) = ((x - self.origin.0) / self.per, (y - self.origin.1) / self.per, self.turn);
        // What draws counts in 32 bits: what lies very far away is only a direction.
        let far = |v: f64| v.clamp(-1e6, 1e6) as f32;
        v(self.on.x + self.on.w / 2.0 + far(dx * cos + dy * sin), self.on.y + self.on.h / 2.0 + far(dy * cos - dx * sin))
    }
    fn away(&self, p: &At) -> (f32, f32) { (p.x - self.on.x - self.on.w / 2.0, p.y - self.on.y - self.on.h / 2.0) }
    fn shows(&self, p: &At, half: f32) -> bool {
        let ((x, y), (w, h)) = (self.away(p), (self.on.w / 2.0 - half * 0.5, self.on.h / 2.0 - half * 0.5));
        if self.round { w > 0.0 && h > 0.0 && (x / w).hypot(y / h) <= 1.0 } else { x.abs() <= w && y.abs() <= h }
    }
    /// The spot at the rim in that direction.
    fn rim(&self, p: &At, half: f32) -> At {
        let (x, y) = self.away(p);
        let (w, h) = ((self.on.w / 2.0 - half).max(1e-3), (self.on.h / 2.0 - half).max(1e-3));
        let k = if self.round { 1.0 / (x / w).hypot(y / h).max(1e-6) } else { (w / x.abs().max(1e-3)).min(h / y.abs().max(1e-3)) };
        v(self.on.x + self.on.w / 2.0 + x * k, self.on.y + self.on.h / 2.0 + y * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Point;
    use crate::draw::sample;
    use crate::overlay::{Marks, Piece};

    const SIZE: (u32, u32) = (1920, 1080);
    fn grey() -> Picture { Picture { at: Rect { x: 0, y: 0, w: SIZE.0, h: SIZE.1 }, px: [100u8, 100, 100, 0].repeat((SIZE.0 * SIZE.1) as usize) } }
    fn draw(s: &Scene) -> Picture { Painter::new().unwrap().whole(s, &grey()).unwrap() }
    fn at(p: &Picture, x: f32, y: f32) -> [u8; 3] { let i = (y as usize * SIZE.0 as usize + x as usize) * 4; [p.px[i + 2], p.px[i + 1], p.px[i]] }
    fn like(a: [u8; 3], c: [u8; 3]) -> bool { a.iter().zip(c).all(|(a, c)| a.abs_diff(c) <= 6) }
    const AMBER: [u8; 3] = [0xfb, 0xbf, 0x24];
    fn empty() -> Scene { let mut s = sample::scene(Default::default(), None); s.panels.clear(); s.views.clear(); s.marks.clear(); s.player = None; s }
    /// A view 324 pixels wide around the middle of the picture, 1000 metres for a height of it.
    fn looking(round: bool, turn: f32, path: bool, items: Vec<(f64, f64, &'static str)>) -> Scene {
        let on = Area { origin: Corner::Middle, x: -0.15, y: -0.15, w: 0.3, h: 0.3 };
        let items = items.into_iter().map(|(x, y, look)| Mark { x: 500.0 + x, y: -300.0 + y, image: String::new(), look }).collect();
        Scene {
            views: vec![("p".into(), "v".into(), View { chart: "c".into(), on, round, origin: Point { x: 500.0, y: -300.0 }, scale: 1080.0, turn })],
            marks: vec![("q".into(), "m".into(), Arc::new(Marks { chart: "c".into(), path, veil: None, items }))], ..empty()
        }
    }

    #[test]
    fn an_arrow_points_where_it_is_told() {
        for (turn, x, y) in [(0.0, 0.0, -1.0), (90.0, 1.0, 0.0), (180.0, 0.0, 1.0), (-90.0, -1.0, 0.0), (45.0 + 720.0, 0.707, -0.707)] {
            let mut s = empty();
            let p = Panel { id: "p".into(), at: Area { origin: Corner::Middle, x: -0.1, y: -0.1, w: 0.2, h: 0.2 }, movable: false, pieces: vec![Piece::Arrow(turn, "arrow")] };
            s.panels.push(("p".into(), Arc::new(p)));
            let p = draw(&s);
            // 15 pixels from the middle to the tip; behind the middle the needle is open.
            assert!(like(at(&p, 960.0 + x * 9.0, 540.0 + y * 9.0), AMBER), "{turn}");
            assert!(!like(at(&p, 960.0 - x * 9.0, 540.0 - y * 9.0), AMBER), "{turn}");
        }
    }
    #[test]
    fn marks_lie_where_the_map_has_them() {
        // One metre is one pixel. With east up, what lies in the east is above the middle.
        let ring = |p: &Picture, x: f32, y: f32| like(at(p, 960.0 + x, 540.0 + y), AMBER);
        let p = draw(&looking(true, 0.0, false, vec![(80.0, 40.0, "next")]));
        assert!(ring(&p, 80.0, 40.0));
        let p = draw(&looking(true, 90.0, false, vec![(80.0, 40.0, "next")]));
        assert!(ring(&p, 40.0, -80.0) && !ring(&p, 80.0, 40.0));
        // Outside: the next one is held at the rim, others are left out.
        let far = |look| draw(&looking(true, 0.0, false, vec![(1e9, 0.0, look)]));
        let blank = grey().px.iter().enumerate().map(|(i, b)| if i % 4 == 3 { 255 } else { *b }).collect::<Vec<u8>>();
        assert!(far("stop").px == blank && far("next").px != blank);
        let p = far("next");
        let x = (0..SIZE.0).filter(|x| ring(&p, *x as f32 - 960.0, 0.0)).max().unwrap();
        assert!((1100..=1122).contains(&x), "{x}");
        // The rectangle's corner is not in the circle.
        let count = |round| draw(&looking(round, 0.0, false, vec![(150.0, 150.0, "stop")])).px != blank;
        assert!(count(false) && !count(true));
    }
    /// A view that is round but wider than high.
    #[test]
    fn an_oval() {
        for (y, seen) in [(-60.0f32, -60.0f32), (-100.0, -66.0), (-300.0, -66.0)] {
            let mut s = looking(true, 0.0, false, vec![(0.0, y as f64, "next")]);
            s.views[0].2.on = Area { origin: Corner::Middle, x: -0.15, y: -0.075, w: 0.3, h: 0.15 };
            let p = draw(&s);
            let all: Vec<f32> = (-81..81).map(|i| i as f32).filter(|d| like(at(&p, 960.0, 540.0 + d), AMBER)).collect();
            let middle = (all[0] + all[all.len() - 1]) / 2.0;
            assert!((middle - seen).abs() < 6.0, "{y}: {middle}");
        }
    }
    /// East of a line is covered: there it is darker, also when the map is turned; and beyond the cells nothing is.
    #[test]
    fn a_veil_lies_on_the_ground() {
        let mut s = looking(false, 0.0, false, vec![(80.0, 0.0, "stop")]);
        let veil = Veil { x: 340.0, y: -460.0, cell: 8.0, wide: 40, cells: (0..40 * 40).map(|i| if i % 40 >= 20 && i / 40 < 35 { 255 } else { 0 }).collect() };
        s.marks.push(("q".into(), "w".into(), Arc::new(Marks { chart: "c".into(), path: false, items: vec![], veil: Some(veil) })));
        let dark = |s: &Scene, x: f32, y: f32| at(&draw(s), 960.0 + x, 540.0 + y)[0] < 70;
        assert!(dark(&s, 40.0, 0.0) && dark(&s, 40.0, -60.0) && !dark(&s, -40.0, 0.0) && !dark(&s, 40.0, 135.0));
        assert!(at(&draw(&s), 960.0 + 80.0 - 10.0, 540.0)[0] > 150, "marks lie above it");
        s.views[0].2.turn = 90.0;
        assert!(dark(&s, 0.0, -40.0) && !dark(&s, 0.0, 40.0) && !dark(&s, -40.0, 40.0));
        s.views[0].2.round = true;
        assert!(!dark(&s, 0.0, -40.0));
    }
    /// On a round view of a game with signs of its own there: the way there, and nothing on the place itself.
    #[test]
    fn a_path_alone() {
        let mut s = looking(true, 0.0, true, vec![(60.0, 0.0, "next"), (60.0, 60.0, "stop")]);
        s.player = Some(("c".into(), 500.0, -300.0));
        let on = |s: &Scene, x: f32, y: f32| at(&draw(s), 960.0 + x, 540.0 + y) != at(&grey(), 960.0 + x, 540.0 + y);
        assert!(on(&s, 30.0, 0.0) && on(&s, 60.0, 0.0));
        s.skin = Arc::new(Skin::read("[path]\nalone = 13").unwrap());
        assert!(on(&s, 30.0, 0.0) && on(&s, 60.0, 30.0));
        assert!([(60.0, 0.0), (52.0, 0.0), (60.0, 8.0), (60.0, 60.0)].iter().all(|p| !on(&s, p.0, p.1)));
        // Far away: no mark at the rim, the way leads out of the view.
        let far = |s: &mut Scene| { s.marks[0].2 = Arc::new(Marks { items: vec![Mark { x: 1500.0, y: -300.0, ..s.marks[0].2.items[0].clone() }], ..(*s.marks[0].2).clone() }); };
        far(&mut s);
        assert!(on(&s, 60.0, 0.0) && !on(&s, 152.0, 6.0));
        s.views[0].2.round = false;
        assert!(on(&s, 152.0, 6.0));
    }
    #[test]
    fn a_path_begins_at_the_player() {
        let mut s = looking(false, 0.0, true, vec![(100.0, 0.0, "stop")]);
        let on = |s: &Scene| like(at(&draw(s), 960.0 + 50.0, 540.0), AMBER);
        assert!(!on(&s));
        s.player = Some(("c".into(), 500.0, -300.0));
        assert!(on(&s));
        s.player = Some(("another".into(), 500.0, -300.0));
        assert!(!on(&s));
    }
    /// Everything at once, in every shape of plate: it comes out, nothing lands outside its area, and twice the same.
    #[test]
    fn one_of_everything() {
        for shape in ["round", "hollow", "cut"] {
            let skin = Arc::new(Skin::read(&format!("[plate]\nshape = \"{shape}\"\nframe = \"#ffffff80\"")).unwrap());
            let photo = Image { w: 320, h: 180, rgba: [200, 30, 30, 255].repeat(320 * 180) };
            let s = sample::scene(skin, Some(&photo));
            let mut painter = Painter::new().unwrap();
            let mut draw = || painter.whole(&s, &grey()).unwrap();
            let (a, b) = (draw(), draw());
            assert!(a.px == b.px);
            let areas: Vec<Rect> = s.panels.iter().map(|p| picture::place(&p.1.at, SIZE)).chain(s.views.iter().map(|v| picture::place(&v.2.on, SIZE))).collect();
            for r in &areas { assert!((r.y..r.bottom()).any(|y| (r.x..r.right()).any(|x| !like(at(&a, x as f32, y as f32), [100; 3]))), "{shape}: nothing in {r:?}"); }
            let stray = (0..SIZE.0 * SIZE.1).filter(|i| a.px[*i as usize * 4..][..3] != [100; 3]).map(|i| ((i % SIZE.0) as i32, (i / SIZE.0) as i32)).find(|(x, y)| !areas.iter().any(|r| *x >= r.x && *y >= r.y && *x < r.right() && *y < r.bottom()));
            assert_eq!(stray, None, "{shape}");
            // The photo alone, in its middle.
            let r = areas[2];
            assert!(like(at(&a, (r.x + r.w as i32 / 2) as f32, (r.y + r.h as i32 / 2) as f32), [200, 30, 30]));
        }
    }
    #[test]
    fn a_plate_lets_the_game_through() {
        let mut s = empty();
        s.skin = Arc::new(Skin::read("[plate]\nfill = \"#00000080\"").unwrap());
        s.panels.push(("p".into(), Arc::new(Panel { id: "p".into(), at: Area { origin: Corner::Middle, x: -0.1, y: -0.1, w: 0.2, h: 0.2 }, movable: false, pieces: vec![Piece::Row("apart"), Piece::Text("a".into(), "text"), Piece::Text("b".into(), "text"), Piece::End] })));
        assert!(like(at(&draw(&s), 960.0, 540.0), [50; 3]));
    }
    /// White letters on snow: nothing lies under them, but around them it is dark.
    #[test]
    fn without_a_plate_letters_can_still_be_read() {
        let draw = |look, under: u8| {
            let mut s = empty();
            s.panels.push(("p".into(), Arc::new(Panel { id: "p".into(), at: Area { origin: Corner::Middle, x: -0.1, y: -0.05, w: 0.2, h: 0.1 }, movable: false, pieces: vec![Piece::Row(look), Piece::Arrow(0.0, "arrow"), Piece::Text("宝箱".into(), "title"), Piece::End] })));
            let mut p = Painter::new().unwrap();
            let ground = Picture { px: [under, under, under, 0].repeat((SIZE.0 * SIZE.1) as usize), ..grey() };
            p.take(&s, SIZE);
            let l = p.lay("p", &s.panels[0].1, SIZE, &Own::default()).unwrap();
            (p.whole(&s, &ground).unwrap(), l)
        };
        let (a, l) = draw("free", 255);
        assert!(l.free && l.slips().is_empty());
        let (Some(plate), Some(text)) = (l.plate, l.items.iter().find_map(|i| match i { Item::Text { at, .. } => Some(*at), _ => None })) else { panic!() };
        assert_eq!(at(&a, plate.x + 2.0, plate.y + 2.0), [255; 3], "no plate");
        let row = |p: &Picture| (text.x as i32..text.right() as i32).map(|x| at(p, x as f32, text.y + text.h / 2.0)[0]).collect::<Vec<_>>();
        assert!(row(&a).iter().any(|c| *c < 90) && row(&a).iter().any(|c| *c > 220), "{:?}", row(&a));
        assert!(draw("plain", 255).1.plate.unwrap().h < plate.h, "and larger than on a plate");
    }
    /// A panel with one picture, as large as this, red.
    fn with(look: &'static str, w: f32, size: (u32, u32), number: u64) -> Scene {
        let mut s = empty();
        s.panels.push(("p".into(), Arc::new(Panel { id: "p".into(), at: Area { origin: Corner::Middle, x: -w / 2.0, y: -0.2, w, h: 0.4 }, movable: true, pieces: vec![Piece::Image("a".into(), look)] })));
        let i = Image { w: size.0, h: size.1, rgba: [200, 30, 30, 255].repeat((size.0 * size.1) as usize) };
        s.pictures = Arc::new([(("p".to_string(), "a".to_string()), (number, Where::Bytes(i.png().unwrap().into())))].into());
        s
    }
    fn red(p: &Picture) -> usize { p.px.chunks_exact(4).filter(|c| c[2] > 150 && c[1] < 60).count() }
    /// Every sign stands on the disc of its lamp, and the light around that ends where the lamp does.
    #[test]
    fn a_lamp_has_its_sign() {
        for (i, s) in crate::signs::SIGNS.iter().enumerate() {
            let mut scene = empty();
            let at = Area { origin: Corner::Top, x: -0.28, y: 0.23, w: 0.56, h: 0.12 };
            scene.panels.push((String::new(), Arc::new(Panel { id: "lamp".into(), at, movable: true, pieces: vec![Piece::Row("free"), Piece::Image(s.name.into(), "lamp"), Piece::Text(s.says.clone(), "text"), Piece::End] })));
            let p = draw(&scene);
            if let Some(to) = std::env::var_os("LAMPS") { std::fs::write(std::path::Path::new(&to).join(format!("lamp-{i}.png")), Image { w: SIZE.0, h: SIZE.1, rgba: p.px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], 255]).collect() }.png().unwrap()).unwrap(); }
            let is = |c: [u8; 3]| (248..380).flat_map(|y| (650..1270).map(move |x| (x, y))).filter(|(x, y)| like(at_(&p, *x, *y), c)).count();
            assert!(is([255, 255, 255]) > 400 && is([0x14, 0x16, 0x2c]) > 60, "{}: {} {}", s.name, is([255, 255, 255]), is([0x14, 0x16, 0x2c]));
        }
    }
    fn at_(p: &Picture, x: usize, y: usize) -> [u8; 3] { at(p, x as f32, y as f32) }
    /// Who says something has a head in the tone of his name, with its letter on it, and the words stand beside that, below the map's own.
    #[test]
    fn what_players_say_has_heads() {
        let said = |all: &[(&str, u8, &str)], more: usize| {
            let mut l = vec![Piece::Column("said")];
            for (by, tone, words) in all { l.extend([Piece::Row("plain"), Piece::Head(by.chars().take(1).collect(), *tone), Piece::Column("plain"), Piece::Text((*by).into(), "note"), Piece::Text((*words).into(), "text"), Piece::End, Piece::End]); }
            if more > 0 { l.extend([Piece::Row("plain"), Piece::Key("near".into(), "Alt+V".into()), Piece::Text(format!("还有 {more} 条"), "note"), Piece::End]); }
            l.push(Piece::End);
            l
        };
        let mut s = with("photo", 0.28, (364, 202), 1);
        let photo = s.panels.pop().unwrap().1;
        let near = [vec![Piece::Image("a".into(), "photo"), Piece::Text("先调查亮着的灯，再用光釜把光束接到坏灯上".into(), "text"), Piece::Text("Gucia Library".into(), "note")], said(&[("七号线", 1, "站远一点才照得到"), ("自雨中来", 0, "先和旁边的女士说话，灯才会亮，这一句长得要换行")], 2)].concat();
        s.panels.push(("p".into(), Arc::new(Panel { at: Area { origin: Corner::TopRight, x: -0.333, y: 0.14, w: 0.28, h: 0.34 }, pieces: near, ..(*photo).clone() })));
        let far = [vec![Piece::Text("灯在拱门顶上，从右侧台阶绕上去".into(), "text")], said(&[], 4)].concat();
        s.panels.push(("p".into(), Arc::new(Panel { id: "far".into(), at: Area { origin: Corner::TopLeft, x: 0.1, y: 0.14, w: 0.28, h: 0.34 }, movable: true, pieces: far })));
        s.panels.push(("p".into(), Arc::new(Panel { id: "one".into(), at: Area { origin: Corner::TopLeft, x: 0.1, y: 0.4, w: 0.28, h: 0.34 }, movable: true, pieces: said(&[("七号线", 1, "站远一点才照得到")], 3) })));
        s.panels.push(("p".into(), Arc::new(Panel { id: "edge".into(), at: Area { origin: Corner::BottomRight, x: -0.333, y: -0.3, w: 0.28, h: 0.2 }, movable: true, pieces: said(&[("Mika", 3, "短"), ("阿洛", 4, "这一句比上面那句长得多")], 2) })));
        let mut painter = Painter::new().unwrap();
        painter.take(&s, SIZE);
        let p = painter.whole(&s, &grey()).unwrap();
        if let Some(to) = std::env::var_os("SAID") { std::fs::write(std::path::Path::new(&to).join("said.png"), Image { w: SIZE.0, h: SIZE.1, rgba: p.px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], 255]).collect() }.png().unwrap()).unwrap(); }
        let is = |c: [u8; 3], x: std::ops::Range<usize>| (100..700).flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| like(at_(&p, *x, *y), c)).count();
        // A disc of 24 has about 450 pixels, less its letter.
        assert!(is([0xd2, 0x57, 0x7a], 1200..1920) > 250 && is([0x2f, 0x7f, 0xd6], 1200..1920) > 250, "two heads, each in its tone: {} {}", is([0xd2, 0x57, 0x7a], 1200..1920), is([0x2f, 0x7f, 0xd6], 1200..1920));
        assert!(is([0xd2, 0x57, 0x7a], 0..900) > 250 && is([0x2f, 0x7f, 0xd6], 0..900) == 0, "one head where one speaks");
        // At the right edge too the heads stand below each other and the key below them, however short a line is.
        let l = painter.lay("p", &s.panels[3].1, SIZE, &s.own("p", &s.panels[3].1)).unwrap();
        let (heads, key): (Vec<f32>, Vec<f32>) = (l.items.iter().filter_map(|i| match i { Item::Head { at, .. } => Some(at.x), _ => None }).collect(), l.items.iter().filter_map(|i| match i { Item::Key { at } => Some(at.x), _ => None }).collect());
        assert!(heads.len() == 2 && heads[0] == heads[1] && key == [heads[0]], "{heads:?} {key:?}");
    }
    #[test]
    fn pictures_are_read_when_they_become_others() {
        let mut p = Painter::new().unwrap();
        let mut s = with("photo", 0.4, (160, 90), 1);
        let key = ("p".to_string(), "a".to_string());
        let set = |s: &mut Scene, to: Option<(u64, &[u8])>| { let all = Arc::make_mut(&mut s.pictures); match to { Some((n, b)) => { all.insert(key.clone(), (n, Where::Bytes(b.into()))); } None => { all.clear(); } } };
        assert_eq!(p.take(&s, SIZE).len(), 1);
        assert!(p.take(&s, SIZE).is_empty() && red(&p.whole(&s, &grey()).unwrap()) > 1000);
        // The same number: not looked at.
        set(&mut s, Some((1, b"none")));
        assert!(p.take(&s, SIZE).is_empty() && red(&p.whole(&s, &grey()).unwrap()) > 1000);
        set(&mut s, Some((2, b"none")));
        assert_eq!((p.take(&s, SIZE).len(), p.take(&s, SIZE).len()), (1, 0), "once, although it is no picture");
        assert_eq!(red(&p.whole(&s, &grey()).unwrap()), 0);
        set(&mut s, None);
        assert_eq!((p.take(&s, SIZE).len(), p.take(&s, SIZE).len()), (1, 0));
    }
    /// What is kept of a large picture is about what is drawn of it.
    #[test]
    fn large_pictures_are_not_kept_whole() {
        let mut p = Painter::new().unwrap();
        let mut has = |s: &Scene, size| { p.take(s, size); p.picture("p", "a").unwrap().has };
        assert_eq!(has(&with("icon", 0.4, (1600, 1200), 1), SIZE), (50, 37));
        let mut s = with("photo", 0.4, (1600, 1200), 2);
        assert_eq!(has(&s, SIZE), (800, 600));
        // The player makes it larger, and smaller again.
        s.own.insert(("p".into(), "p".into()), Own { size: 2.0, ..Own::default() });
        assert_eq!(has(&s, SIZE), (1600, 1200));
        s.own.clear();
        assert_eq!((has(&s, SIZE), has(&s, (2560, 1440))), ((1600, 1200), (1600, 1200)));
        assert_eq!(has(&with("photo", 0.4, (300, 200), 3), SIZE), (300, 200));
        let px: Vec<u8> = (0..6 * 4u8).flat_map(|i| [i, 2 * i, 100, 255]).collect();
        assert_eq!(halved(&px, 6), [(0, 1, 6, 7), (2, 3, 8, 9), (4, 5, 10, 11), (12, 13, 18, 19), (14, 15, 20, 21), (16, 17, 22, 23)].map(|(a, b, c, d)| { let s = a + b + c + d; [(s + 2) / 4, (2 * s + 2) / 4, 100, 255] }).concat());
    }
    #[test]
    fn a_photo_fills_its_place_and_can_be_faded() {
        for corner in [8, 0] {
            let mut s = with("photo", 0.4, (100, 200), 1);
            s.skin = Arc::new(Skin::read(&format!("[photo]\ncorner = {corner}")).unwrap());
            let row = |s: &Scene| { let p = draw(s); (0..SIZE.0).filter(|x| at(&p, *x as f32, 540.0) != [100; 3]).count() };
            assert_eq!(row(&s), 432, "{corner}");
            let (full, mut last) = (at(&draw(&s), 960.0, 540.0), 256);
            for shade in [1.0, 0.6, 0.0] {
                s.own.insert(("p".into(), "p".into()), Own { shade, ..Own::default() });
                let r = at(&draw(&s), 960.0, 540.0)[0];
                assert!((r as i32) < last && r > 110, "{shade}: {r}, {full:?}");
                last = r as i32;
            }
        }
    }
}
