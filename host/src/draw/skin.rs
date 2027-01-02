//! How a game's drawings look: interface/skin.toml, and what a game's plugin puts in the place of its lines.

use serde::Deserialize;
use toml::{Table, Value};

/// Red, green, blue and opacity, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct Color(pub [f32; 4]);

impl TryFrom<String> for Color {
    type Error = String;
    fn try_from(t: String) -> Result<Color, String> {
        let wrong = || format!("\"{t}\" is no colour: #rrggbb or #rrggbbaa");
        let h = t.strip_prefix('#').filter(|h| matches!(h.len(), 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(wrong)?;
        let n = |i: usize| h.get(i * 2..i * 2 + 2).map_or(1.0, |b| u8::from_str_radix(b, 16).unwrap_or(0) as f32 / 255.0);
        Ok(Color([n(0), n(1), n(2), n(3)]))
    }
}

impl std::fmt::Display for Color { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "#")?; self.0.iter().try_for_each(|c| write!(f, "{:02x}", (c * 255.0).round() as u8)) } }

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape { Round, Hollow, Cut }

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Plate { pub fill: Color, pub shape: Shape, pub corner: f32, pub frame: Color, pub frame_in: f32, pub frame_width: f32, pub pad: (f32, f32), pub gap: (f32, f32) }
/// What stands on the game's picture without a plate.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Free { pub size: f32, pub weight: i32, pub edge: Color, pub edge_width: f32, pub disc: Color, pub ring: Color, pub ring_width: f32 }
#[derive(Clone, Debug, Deserialize)]
pub struct Text { pub font: Vec<String>, pub size: f32, pub weight: i32, pub color: Color }
#[derive(Clone, Debug, Deserialize)]
pub struct Key { #[serde(flatten)] pub text: Text, pub fill: Color, pub corner: f32 }
/// Who says something: a letter on a disc, in the tone of that name.
#[derive(Clone, Debug, Deserialize)]
pub struct Head { #[serde(flatten)] pub text: Text, pub disc: f32, pub gap: f32, pub tones: Vec<Color> }
#[derive(Clone, Debug, Deserialize)]
pub struct Line { pub color: Color, pub width: f32 }
#[derive(Clone, Debug, Deserialize)]
pub struct Icon { pub size: f32 }
/// A lamp of the player's: its disc, the sign on it, how thick that is in a square of 24, and the light around.
#[derive(Clone, Debug, Deserialize)]
pub struct Lamp { pub size: f32, pub fill: Color, pub color: Color, pub width: f32, pub glow: Color }
#[derive(Clone, Debug, Deserialize)]
pub struct Photo { pub corner: f32, pub gap: f32 }
#[derive(Clone, Debug, Deserialize)]
pub struct Arrow { pub size: f32, pub color: Color, pub disc: Color }
#[derive(Clone, Debug, Deserialize)]
pub struct Outline { pub color: Color, pub width: f32, pub shade: Color }
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Path { pub color: Color, pub width: f32, pub edge: Color, pub edge_width: f32, pub later: f32, pub alone: f32 }
/// What covers the ground on a map.
#[derive(Clone, Debug, Deserialize)]
pub struct Veil { pub color: Color }
#[derive(Clone, Debug, Deserialize)]
pub struct Mark { pub size: f32, pub fill: Color, pub color: Color, pub width: f32 }

/// The program's window while this game is chosen.
#[derive(Clone, Debug, Deserialize)]
pub struct Window { pub title: Vec<String>, pub number: Vec<String>, pub text: Vec<String>, pub color: Color, pub accent: Color, pub shade: Color, pub sky: Color, pub ground: Color }

#[derive(Clone, Debug, Deserialize)]
pub struct Skin {
    pub plate: Plate, pub free: Free, pub text: Text, pub title: Text, pub note: Text, pub number: Text, pub good: Text, pub warn: Text, pub key: Key, pub head: Head,
    pub line: Line, pub icon: Icon, pub lamp: Lamp, pub photo: Photo, pub arrow: Arrow, pub pick: Outline, pub drop: Outline, pub path: Path, pub veil: Veil, pub stop: Mark, pub next: Mark, pub way: Mark, pub maybe: Mark, pub window: Window,
}

const PLAIN: &str = include_str!("../../../interface/skin.toml");
const TEXTS: [&str; 7] = ["title", "note", "number", "good", "warn", "key", "head"];

impl Default for Skin { fn default() -> Skin { Skin::read("").expect("interface/skin.toml is in order") } }

impl Skin {
    /// `own`: the lines that differ.
    pub fn read(own: &str) -> Result<Skin, String> {
        let mut all: Table = toml::from_str(PLAIN).map_err(|e| e.to_string())?;
        let own: Table = toml::from_str(own).map_err(|e| e.to_string())?;
        for (part, lines) in own {
            let known = all.keys().cloned().collect::<Vec<_>>();
            let to = all.get_mut(&part).and_then(Value::as_table_mut).ok_or_else(|| crate::words::unknown("part", &part, &known.iter().map(String::as_str).collect::<Vec<_>>()))?;
            let Value::Table(lines) = lines else { return Err(format!("`{part}` has to be a part: [{part}]")) };
            for (name, v) in lines {
                let text = part == "text" || TEXTS.contains(&part.as_str());
                if !to.contains_key(&name) && !(text && matches!(name.as_str(), "font" | "size" | "weight" | "color")) && (part.as_str(), name.as_str()) != ("key", "fill") {
                    return Err(format!("[{part}]: {}", crate::words::unknown("line", &name, &to.keys().map(String::as_str).collect::<Vec<_>>())));
                }
                to.insert(name, v);
            }
        }
        // A key is a cap in the look's own two colours: so it belongs to every game without a line of its skin.
        let cap = [("fill", all["text"]["color"].clone()), ("color", Value::String(all["plate"]["fill"].as_str().unwrap_or_default().chars().take(7).collect()))];
        if let Some(key) = all.get_mut("key").and_then(Value::as_table_mut) { for (name, v) in cap { key.entry(name).or_insert(v); } }
        let text = all["text"].as_table().cloned().unwrap_or_default();
        for t in TEXTS { if let Some(to) = all.get_mut(t).and_then(Value::as_table_mut) { for (k, v) in &text { if !to.contains_key(k) { to.insert(k.clone(), v.clone()); } } } }
        let s: Skin = Value::Table(all).try_into().map_err(|e: toml::de::Error| e.to_string())?;
        s.sane()?;
        Ok(s)
    }
    /// Sizes that no drawing can mean would cost memory or show nothing.
    fn sane(&self) -> Result<(), String> {
        let (p, a) = (&self.plate, &self.path);
        let texts = [&self.text, &self.title, &self.note, &self.number, &self.good, &self.warn, &self.key.text, &self.head.text];
        if self.head.tones.is_empty() { return Err("[head]: `tones` has a colour at least".into()); }
        if texts.iter().any(|t| !(4.0..=200.0).contains(&t.size) || !(1..=999).contains(&t.weight)) || !(1..=999).contains(&self.free.weight) { return Err("a text's `size` is from 4 to 200 and its `weight` from 1 to 999".into()); }
        let marks = [&self.stop, &self.next, &self.way, &self.maybe];
        let seen = [self.icon.size, self.lamp.size, self.head.disc, self.arrow.size, self.stop.size, self.next.size, self.way.size, self.maybe.size];
        let rest = [p.corner, p.frame_in, p.frame_width, p.pad.0, p.pad.1, p.gap.0, p.gap.1, self.key.corner, self.line.width, self.photo.corner, self.photo.gap, self.head.gap, self.pick.width, self.drop.width, a.width, a.edge_width, self.free.edge_width, self.free.ring_width, self.lamp.width];
        if seen.iter().any(|n| !(4.0..=200.0).contains(n)) { return Err("a `size` is from 4 to 200".into()); }
        if rest.iter().copied().chain(marks.map(|m| m.width)).any(|n| !(0.0..=100.0).contains(&n)) { return Err("a length is from 0 to 100".into()); }
        if !(0.5..=3.0).contains(&self.free.size) { return Err("[free]: `size` goes from 0.5 to 3".into()); }
        if !(0.0..=40.0).contains(&a.alone) { return Err("[path]: `alone` goes from 0 to 40".into()); }
        if !(0.0..=1.0).contains(&a.later) { return Err("[path]: `later` is a share from 0 to 1".into()); }
        Ok(())
    }
    /// The same where no plate is behind it: thin letters are lost on a bright sky.
    pub fn bare(&self, look: &str) -> Text { let t = self.words(look); Text { weight: t.weight.max(self.free.weight), ..t.clone() } }
    pub fn words(&self, look: &str) -> &Text { match look { "title" => &self.title, "note" => &self.note, "number" => &self.number, "good" => &self.good, "warn" => &self.warn, _ => &self.text } }
    pub fn mark(&self, look: &str) -> &Mark { match look { "next" => &self.next, "way" => &self.way, "maybe" => &self.maybe, _ => &self.stop } }
    pub fn outline(&self, look: &str) -> &Outline { if look == "drop" { &self.drop } else { &self.pick } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_differs_is_written() {
        let s = Skin::read("[text]\nfont = [\"Noto Serif SC\"]\n[title]\ncolor = \"#ffd98c80\"\n[plate]\nshape = \"hollow\"").unwrap();
        assert_eq!((s.title.font[0].as_str(), s.title.size, s.title.color), ("Noto Serif SC", 16.0, Color([1.0, 217.0 / 255.0, 140.0 / 255.0, 128.0 / 255.0])));
        assert_eq!((s.window.color.to_string(), s.title.color.to_string()), ("#ffffffff".into(), "#ffd98c80".into()));
        assert_eq!((s.key.text.font[0].as_str(), s.plate.shape, s.plate.corner), ("Noto Serif SC", Shape::Hollow, 10.0));
        // A key wears the look's own colours, until the skin gives it others.
        let s = Skin::read("[text]\ncolor = \"#ece5d8\"\n[plate]\nfill = \"#2b3240e0\"").unwrap();
        assert_eq!((s.key.fill.to_string(), s.key.text.color.to_string()), ("#ece5d8ff".into(), "#2b3240ff".into()));
        let s = Skin::read("[text]\ncolor = \"#ece5d8\"\n[key]\nfill = \"#454b50\"\ncolor = \"#f6f3ea\"").unwrap();
        assert_eq!((s.key.fill.to_string(), s.key.text.color.to_string()), ("#454b50ff".into(), "#f6f3eaff".into()));
    }
    #[test]
    fn mistakes_are_named() {
        let bad = |t: &str| Skin::read(t).unwrap_err();
        assert!(bad("[tittle]\nsize = 3").contains("title"));
        assert!(bad("[plate]\nround = 3").contains("corner"));
        assert!(bad("[text]\ncolor = \"red\"").contains("#rrggbb"));
        assert!(bad("[icon]\nsize = 5000").contains("200"));
        assert!(bad("[photo]\ncorner = nan").contains("100"));
    }
}
