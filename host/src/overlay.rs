//! What is to be drawn over the game. Who draws it, and how, is not known here.

use crate::contract::{Area, Point};
use crate::draw::skin::Skin;
use crate::files::Where;
use crate::words::{self, For};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Looks are the known words: what a plugin wrote has been checked or replaced.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Row(&'static str),
    Column(&'static str),
    End,
    Text(String, &'static str),
    Image(String, &'static str),
    Arrow(f32, &'static str),
    /// The key's id and what the player presses.
    Key(String, String),
    Outline(&'static str),
    /// What players say of a place, `most` of it, and how much `more` its plugin has left out; an empty place: one of a sample. The hub
    /// lays heads and words in its place: nothing draws this itself.
    Said(String, u8, u8),
    /// Who says something: the first letter of the name on a disc, in one of the skin's tones.
    Head(String, u8),
}

#[derive(Clone, Debug)]
pub struct Panel { pub id: String, pub at: Area, pub movable: bool, pub pieces: Vec<Piece> }

impl PartialEq for Panel {
    fn eq(&self, o: &Panel) -> bool { self.id == o.id && same(&self.at, &o.at) && self.movable == o.movable && self.pieces == o.pieces }
}

/// A panel in a file. Looks that are not known when it is read are the first of their kind, as with a plugin that has them.
#[derive(Serialize, Deserialize)]
struct Written { id: String, at: (String, f32, f32, f32, f32), movable: bool, pieces: Vec<(String, String, String)> }
impl Serialize for Panel {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let pieces = self.pieces.iter().map(|p| {
            let (kind, what, look) = match p {
                Piece::Row(l) => ("row", String::new(), *l), Piece::Column(l) => ("column", String::new(), *l), Piece::End => ("end", String::new(), ""), Piece::Text(t, l) => ("text", t.clone(), *l),
                Piece::Image(f, l) => ("image", f.clone(), *l), Piece::Arrow(t, l) => ("arrow", t.to_string(), *l), Piece::Key(id, press) => ("key", id.clone(), press.as_str()), Piece::Outline(l) => ("outline", String::new(), *l),
                Piece::Said(place, most, more) => return ("said".to_string(), place.clone(), format!("{most} {more}")), Piece::Head(letter, tone) => return ("head".to_string(), letter.clone(), tone.to_string()),
            };
            (kind.to_string(), what, look.to_string())
        }).collect();
        let a = &self.at;
        Written { id: self.id.clone(), at: (crate::manifest::corner(a.origin).into(), a.x, a.y, a.w, a.h), movable: self.movable, pieces }.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Panel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Panel, D::Error> {
        use serde::de::Error;
        let w = Written::deserialize(d)?;
        let (corner, x, y, width, h) = w.at;
        let at = Area { origin: crate::manifest::named(&corner).map_err(D::Error::custom)?, x, y, w: width, h };
        let mut open = 0;
        let pieces = w.pieces.into_iter().map(|(kind, what, look)| {
            let l = |all| words::look(For::Player, &look, all);
            open += match kind.as_str() { "row" | "column" => 1, "end" => -1, _ => 0 };
            if open < 0 { return Err("an end without a beginning".to_string()); }
            Ok(match kind.as_str() {
                "row" => Piece::Row(l(words::BOXES)?), "column" => Piece::Column(l(words::BOXES)?), "end" => Piece::End, "text" => Piece::Text(what, l(words::TEXTS)?), "image" => Piece::Image(what, l(words::IMAGES)?),
                "arrow" => Piece::Arrow(what.parse().map_err(|_| format!("arrow {what}"))?, l(words::ARROWS)?), "key" => Piece::Key(what, look), "outline" => Piece::Outline(l(words::OUTLINES)?),
                "said" => { let n: Vec<u8> = look.split(' ').filter_map(|n| n.parse().ok()).collect(); Piece::Said(what, *n.first().unwrap_or(&0), *n.get(1).unwrap_or(&0)) }
                "head" => Piece::Head(what.chars().take(1).collect(), look.parse().unwrap_or(0)),
                k => return Err(format!("a piece \"{k}\"")),
            })
        }).collect::<Result<Vec<_>, String>>().map_err(D::Error::custom)?;
        if open != 0 || !crate::picture::sane(&at) { return Err(D::Error::custom("not a panel")); }
        Ok(Panel { id: w.id, at, movable: w.movable, pieces })
    }
}

pub fn same(a: &Area, b: &Area) -> bool { a.origin == b.origin && (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h) }

impl Panel {
    /// Rows and columns still open.
    pub fn open(&self) -> usize {
        self.pieces.iter().fold(0, |n, p| match p { Piece::Row(_) | Piece::Column(_) => n + 1, Piece::End => n - 1, _ => n })
    }
    pub fn images(&self) -> impl Iterator<Item = &str> { self.pieces.iter().filter_map(|p| match p { Piece::Image(f, _) => Some(f.as_str()), _ => None }) }
    pub fn texts(&self) -> impl Iterator<Item = &str> { self.pieces.iter().filter_map(|p| match p { Piece::Text(t, _) => Some(t.as_str()), _ => None }) }
    pub fn arrow(&self) -> Option<f32> { self.pieces.iter().find_map(|p| match p { Piece::Arrow(t, _) => Some(*t), _ => None }) }
    pub fn outline(&self) -> Option<&'static str> { self.pieces.iter().find_map(|p| match p { Piece::Outline(l) => Some(*l), _ => None }) }
}

/// What the player has made of a movable panel: moved so far, in units of `area`, drawn so large, its plate so strong; and whether it is to
/// stay where it is while others are moved. `screen`: it is not with the game; the point from which it grows lies there on the screen, in the
/// screen's own pixels, wherever the game's window goes. Only on a PC.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own { pub x: f32, pub y: f32, pub size: f32, pub shade: f32, #[serde(default)] pub locked: bool, #[serde(default, skip_serializing_if = "Option::is_none")] pub screen: Option<[i32; 2]> }
/// No screen reaches further from the first one's corner.
const FAR: i32 = 1 << 17;
impl Default for Own { fn default() -> Own { Own { x: 0.0, y: 0.0, size: 1.0, shade: 1.0, locked: false, screen: None } } }
impl Own {
    /// Within what can still be read and found.
    pub fn sane(self) -> Own { let n = |v: f32, or: f32| if v.is_finite() { v } else { or }; Own { x: n(self.x, 0.0).clamp(-8.0, 8.0), y: n(self.y, 0.0).clamp(-8.0, 8.0), size: n(self.size, 1.0).clamp(0.6, 2.0), shade: n(self.shade, 1.0).clamp(0.0, 1.0), locked: self.locked, screen: self.screen.map(|s| s.map(|v| v.clamp(-FAR, FAR))) } }
    /// Only how it looks.
    pub fn look(self) -> Own { Own { locked: false, ..self } }
    /// As it is laid in the game's picture: one that is not with the game lies where the plugin wants it, and its window goes elsewhere.
    pub fn laid(self) -> Own { if self.screen.is_some() { Own { x: 0.0, y: 0.0, screen: None, ..self } } else { self } }
}

#[derive(Clone, Debug)]
pub struct View { pub chart: String, pub on: Area, pub round: bool, pub origin: Point, pub scale: f64, pub turn: f32 }

/// Before the id of a veil among the lists of marks: they have ids of their own.
pub const VEIL: &str = "\u{1}veil ";
#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub x: f64, pub y: f64, pub image: String, pub look: &'static str }
#[derive(Clone, Debug, PartialEq)]
pub struct Marks { pub chart: String, pub path: bool, pub items: Vec<Mark>, /// Set by `overlay.veil`, which gives nothing else.
    pub veil: Option<Veil> }
/// How strongly each cell of the ground is covered. The first one has its corner at (x, y), `cell` is as wide as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Veil { pub x: f64, pub y: f64, pub cell: f64, pub wide: usize, pub cells: Vec<u8> }
impl Veil {
    /// Between the middles of four cells, from 0 to 1. Beyond the cells there is nothing.
    pub fn at(&self, x: f64, y: f64) -> f32 {
        // Never less than 0, so that cutting off is rounding down: that is asked for a hundred thousand points of a map, and `floor` is a call.
        let (x, y) = ((x - self.x) / self.cell + 0.5, (y - self.y) / self.cell + 0.5);
        if x < 0.0 || y < 0.0 || x >= self.wide as f64 + 1.0 { return 0.0 }
        let (i, j) = (x as usize, y as usize);
        let (a, b) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let of = |i: usize, j: usize| if i == 0 || j == 0 || i > self.wide { 0 } else { self.cells.get((j - 1) * self.wide + i - 1).copied().unwrap_or(0) };
        let [p, q, r, s] = [of(i, j), of(i + 1, j), of(i, j + 1), of(i + 1, j + 1)];
        if p == q && q == r && r == s { return p as f32 / 255.0 }
        let [p, q, r, s] = [p, q, r, s].map(|c| c as f32 / 255.0);
        (p * (1.0 - a) + q * a) * (1.0 - b) + (r * (1.0 - a) + s * a) * b
    }
}
impl Marks { pub fn images(&self) -> impl Iterator<Item = &str> { self.items.iter().map(|i| i.image.as_str()).filter(|i| !i.is_empty()) } }

/// By plugin and name, where the pictures are that something shows. The number is another one whenever the picture is.
pub type Pictures = BTreeMap<(String, String), (u64, Where)>;

/// All that is visible now. Each drawing comes with the id of the plugin whose it is.
#[derive(Clone)]
pub struct Scene {
    pub skin: Arc<Skin>,
    /// Another number whenever anything here has changed.
    pub serial: u64,
    pub panels: Vec<(String, Arc<Panel>)>,
    pub views: Vec<(String, String, View)>,
    pub marks: Vec<(String, String, Arc<Marks>)>,
    /// Chart and place that `position@1` named last: paths begin there.
    pub player: Option<(String, f64, f64)>,
    /// By plugin and panel, where the player has changed something.
    pub own: BTreeMap<(String, String), Own>,
    /// Those that are there.
    pub pictures: Arc<Pictures>,
    /// He arranges the panels now: those that are not with the game can be taken with the mouse where they are on the screen.
    pub arrange: bool,
}

impl Scene {
    /// Whether the player can take hold of it while he moves panels.
    pub fn moves(&self, plugin: &str, p: &Panel) -> bool { p.movable && p.outline().is_none() && !self.own(plugin, p).locked }
    pub fn own(&self, plugin: &str, p: &Panel) -> Own { if p.movable { self.own.get(&(plugin.to_string(), p.id.clone())).copied().unwrap_or_default() } else { Own::default() } }
    /// Lists of marks on the chart of a view, with the plugin of each.
    pub fn on<'a>(&'a self, v: &'a View) -> impl Iterator<Item = (&'a str, &'a Marks)> { self.marks.iter().filter(|m| m.2.chart == v.chart).map(|m| (m.0.as_str(), &*m.2)) }
}

impl Panel {
    /// It stands on the game's picture itself, without a plate.
    pub fn free(&self) -> bool { matches!(self.pieces.iter().find(|p| !matches!(p, Piece::Outline(_))), Some(Piece::Row("free") | Piece::Column("free"))) }
}

impl std::fmt::Display for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}{}:", self.id, area(&self.at), if self.movable { " movable" } else { "" })?;
        for p in &self.pieces {
            match p {
                Piece::Row(l) => write!(f, " row.{l}("), Piece::Column(l) => write!(f, " column.{l}("), Piece::End => write!(f, " )"),
                Piece::Text(t, l) => write!(f, " {l} {t:?}"), Piece::Image(i, l) => write!(f, " {l} [{i}]"), Piece::Arrow(t, _) => write!(f, " arrow {t:.0}°"),
                Piece::Key(_, k) => write!(f, " key <{k}>"), Piece::Outline(l) => write!(f, " outline.{l}"), Piece::Said(p, most, more) => write!(f, " said of {p}: {most}, {more} more"), Piece::Head(l, _) => write!(f, " head {l}"),
            }?;
        }
        Ok(())
    }
}

pub fn area(a: &Area) -> String { format!("{} {:.3} {:.3} {:.3}x{:.3}", crate::manifest::corner(a.origin), a.x, a.y, a.w, a.h) }

/// For people: one line for each drawing.
impl std::fmt::Display for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (_, p) in &self.panels { writeln!(f, "panel {p}")?; }
        for (_, id, v) in &self.views { writeln!(f, "view {id} of {} on {}{}: {:.1} {:.1} scale {:.1} turn {:.0}°", v.chart, area(&v.on), if v.round { " round" } else { "" }, v.origin.x, v.origin.y, v.scale, v.turn)?; }
        for (_, id, m) in &self.marks {
            if let Some(v) = &m.veil { writeln!(f, "veil {} on {}: {} of {} cells", id.trim_start_matches(VEIL), m.chart, v.cells.iter().filter(|c| **c > 0).count(), v.cells.len())?; continue; }
            write!(f, "marks {id} on {}{}:", m.chart, if m.path { " with a path" } else { "" })?;
            for i in m.items.iter().take(12) { write!(f, " {} {:.0},{:.0}", i.look, i.x, i.y)?; }
            writeln!(f, "{}", if m.items.len() > 12 { format!(" and {} more", m.items.len() - 12) } else { String::new() })?;
        }
        Ok(())
    }
}
