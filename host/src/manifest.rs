//! plugin.toml: what the host knows of a plugin before it runs. The example in interface/plugin.toml explains it.

use crate::contract::{self, Area, Corner};
use crate::{files, keys, picture};
use crate::words::{self, For};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub interface: String,
    /// Who has made it, where there is more about it, and what it does in one sentence.
    pub author: Option<String>,
    pub home: Option<String>,
    pub about: Option<String>,
    /// What it is for, of `words::TAGS`. One that is not known here is passed over.
    #[serde(default)] pub tags: Vec<String>,
    #[serde(default)] pub needs: Vec<String>,
    /// Facts it reads if somebody gives them, and does not wait for.
    #[serde(default)] pub uses: Vec<String>,
    #[serde(default)] pub gives: Vec<String>,
    pub awake_on: Option<Vec<String>>,
    #[serde(default)] pub key: Vec<Key>,
    #[serde(default)] pub setting: Vec<Setting>,
    #[serde(default)] pub panel: Vec<Named>,
    #[serde(default)] pub screen: Vec<Screen>,
    #[serde(default)] pub data: Vec<Data>,
    /// What this part has to say under a setting of another part of the same plugin, by that setting's id: the words for `{says}` in its `line`.
    /// So a part for all games names what it does in this one without knowing any. `lines_phone`: on a phone, where it is other there; empty
    /// words: nothing.
    #[serde(default)] pub lines: BTreeMap<String, String>,
    #[serde(default)] pub lines_phone: BTreeMap<String, String>,
    pub game: Option<Game>,
    /// Folders in its own, each with a plugin.toml and a plugin.wasm: it does nothing itself, they do, and they know each other's facts.
    #[serde(default)] pub parts: Vec<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key { pub id: String, pub name: String, pub default: String, /// Only while this fact is there; without it the player does not see it.
    pub with: Option<String>,
    /// A fact, and what the key is called while that is there: it then undoes what it did before.
    #[serde(rename = "while")] pub whilst: Option<(String, String)> }
impl Key {
    /// Its name now, by the facts that are `there`.
    pub fn called(&self, there: impl Fn(&str) -> bool) -> &str { self.whilst.as_ref().filter(|w| there(&w.0)).map_or(&self.name, |w| &w.1) }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting { pub id: String, pub name: String, pub default: toml::Value, /// What the plugin gets, and what the player reads.
    #[serde(default)] pub choices: Vec<Choice>, /// As of a key.
    pub with: Option<String>, /// The panel it stands beside, where that is not the one with its own id.
    pub panel: Option<String>,
    /// What he reads under its name, and on a phone if it is other there: see `told`.
    pub line: Option<String>, #[serde(rename = "line-phone")] pub line_phone: Option<String> }
/// One of what a setting can be: what the plugin gets, what the player reads, and the fact with which alone it can be chosen.
#[derive(Clone, Debug)]
pub struct Choice(pub String, pub String, pub Option<String>);
impl<'de> Deserialize<'de> for Choice {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Choice, D::Error> {
        let mut l = Vec::<String>::deserialize(d)?.into_iter();
        match (l.next(), l.next(), l.next(), l.next()) { (Some(a), Some(b), with, None) => Ok(Choice(a, b, with)), _ => Err(serde::de::Error::custom("a choice is what the plugin gets and what the player reads, and it may name a fact after them")) }
    }
}
/// What the player reads of a panel.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named { pub id: String, pub name: String, /// As of a key.
    pub with: Option<String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen { pub game: Option<String>, pub id: String, #[serde(default)] pub looks: Vec<Look>,
    /// Instead of looks: it is open while this fact of the plugin's own is there.
    pub fact: Option<String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look { pub at: At, pub file: String, pub score: f32 }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data { pub id: String, /// What the player reads when he is asked whether it may be fetched.
    #[serde(default)] pub name: String, pub from: From, pub list: String,
    /// Without it the plugin can do nothing: it starts when all of it is there.
    #[serde(default)] pub whole: bool,
    /// With `whole`: what of it cannot be fetched does not keep the plugin from starting.
    #[serde(default)] pub spare: bool,
    /// Its author changes it in place: it is fetched again now and then.
    #[serde(default)] pub live: bool,
    /// Its server gives nothing to a program that does not say what it is: it is told "Buoy", and no more.
    #[serde(default)] pub named: bool,
    /// Its files are JSON that anybody may write into: whatever in a list has one of these words in it is left out before anything is kept.
    #[serde(default)] pub without: Vec<String>,
    /// Only while this setting has this value.
    pub when: Option<(String, String)> }
/// One address, or several that have the same; the next one is tried when one fails.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum From { One(String), Any(Vec<String>) }
impl From { pub fn all(&self) -> &[String] { match self { From::One(a) => std::slice::from_ref(a), From::Any(all) => all } } }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game { pub id: String, /// What the player calls it. Our list knows it for most.
    pub name: Option<String>, pub window: Window, pub skin: Option<String>,
    /// How far its interface may keep away from the left and right edge of a phone's screen, because of the camera there.
    #[serde(default)] pub inset: f32,
    /// The part of the picture that never shows who plays, while the game's screen `walking` is open. Without it no picture goes with a sign.
    pub photo: Option<At> }
/// Corner, x, y, width and height.
pub type At = (String, f32, f32, f32, f32);
fn area((corner, x, y, w, h): &At) -> Result<Option<Area>, String> { let a = Area { origin: named(corner)?, x: *x, y: *y, w: *w, h: *h }; Ok(picture::sane(&a).then_some(a)) }
impl Game { pub fn photo(&self) -> Option<Area> { area(self.photo.as_ref()?).ok()? } }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window { /// Empty if it is another one each time the game starts.
    #[serde(default)] pub class: String, pub title: Vec<String>, /// On a phone: the names of its packages.
    #[serde(default)] pub apps: Vec<String> }

/// Whether a plugin made for this version of the interface runs here.
pub fn offered(v: (u32, u32, u32)) -> bool {
    let own = contract::version();
    // Before 1.0 the second number is what may break.
    v.0 == own.0 && (v.0 != 0 || v.1 == own.1) && v <= own
}

/// Names that Windows keeps for devices.
const RESERVED: &[&str] = &["nul", "con", "aux", "prn"];
/// Files and folders of the program that lie where those of plugins do.
const OWN: &[&str] = &["own", "lock", "program", "buoy", "phone"];

impl Manifest {
    pub fn read(text: &str, who: For) -> Result<Manifest, String> {
        // The version first: a newer plugin.toml may have parts that are not known here.
        #[derive(Deserialize)]
        struct Made { interface: String }
        let Made { interface } = toml::from_str(text).map_err(|e| e.to_string())?;
        let v = contract::parts(&interface).ok_or(format!("interface \"{interface}\" is not a version such as \"0.3\""))?;
        let own = contract::version();
        if !offered(v) {
            return Err(format!("made for interface {interface}, this program offers {}.{}.{}", own.0, own.1, own.2));
        }
        let m: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
        let ids = [("plugin", vec![&m.id]), ("key", m.key.iter().map(|k| &k.id).collect()), ("setting", m.setting.iter().map(|s| &s.id).collect()),
            ("panel", m.panel.iter().map(|p| &p.id).collect()), ("data source", m.data.iter().map(|d| &d.id).collect()), ("game", m.game.iter().map(|g| &g.id).collect())];
        for (what, ids) in ids {
            for (i, id) in ids.iter().enumerate() {
                if let Some(e) = wrong(what, id) { return Err(e); }
                if ids[..i].contains(id) { return Err(format!("two {what} ids \"{id}\"")); }
            }
        }
        if !m.parts.is_empty() {
            let own = [m.needs.len(), m.uses.len(), m.gives.len(), m.key.len(), m.setting.len(), m.panel.len(), m.screen.len(), m.data.len(), m.lines.len(), m.lines_phone.len(), m.game.iter().len(), m.awake_on.iter().len()];
            if own.iter().any(|n| *n > 0) { return Err("a plugin with `parts` says only what it is: the rest stands in the plugin.toml of its parts".into()); }
            for (i, p) in m.parts.iter().enumerate() {
                if let Some(e) = wrong("part", p) { return Err(e); }
                if m.parts[..i].contains(p) { return Err(format!("two parts \"{p}\"")); }
            }
        }
        if OWN.contains(&m.id.as_str()) { return Err(format!("plugin id \"{}\": the program needs that name itself", m.id)); }
        for s in &m.screen { if let Some(e) = wrong("screen", &s.id) { return Err(e); } }
        for f in m.needs.iter().chain(&m.uses).chain(&m.gives) {
            if who == For::Developer && !words::FACTS.contains(&f.as_str()) && words::owner(f).is_none() { return Err(format!("{}; one of a plugin's own begins with its id: \"{}.name@1\"", words::unknown("fact", f, words::FACTS), m.id)); }
        }
        if let Some(f) = m.gives.iter().find(|f| words::OF_THE_HOST.contains(&f.as_str())) { return Err(format!("fact \"{f}\": the host itself gives it")); }
        if let Some(f) = m.gives.iter().find(|f| words::owner(f).is_some_and(|o| o != m.id)) { return Err(format!("fact \"{f}\": only that plugin gives it; one of this plugin's own begins with \"{}.\"", m.id)); }
        let with = m.key.iter().map(|k| (&k.id, &k.with)).chain(m.setting.iter().map(|s| (&s.id, &s.with))).chain(m.panel.iter().map(|p| (&p.id, &p.with)));
        for (id, f) in with { if let Some(f) = f && !m.reads().any(|r| r == f) { return Err(format!("\"{id}\": `with = \"{f}\"` is one of `needs` or `uses`")); } }
        // What the plugin does itself is the commonest reason for another name, so a fact of its own counts too.
        for k in &m.key { if let Some((f, name)) = &k.whilst && (name.is_empty() || !m.reads().chain(&m.gives).any(|r| r == f)) { return Err(format!("key \"{}\": `while = [\"{f}\", \"{name}\"]` is one of `needs`, `uses` or `gives`, and the name while that fact is there", k.id)); } }
        let presses = m.key.iter().map(|k| keys::read(&k.default).map_err(|e| format!("key \"{}\": {e}", k.id))).collect::<Result<Vec<_>, _>>()?;
        if let Some(i) = (1..presses.len()).find(|i| presses[..*i].contains(&presses[*i])) { return Err(format!("two keys on {}", m.key[i].default)); }
        let keys: Vec<&str> = m.key.iter().map(|k| k.id.as_str()).collect();
        for s in &m.setting {
            if let Some(p) = &s.panel && !m.panel.iter().any(|n| n.id == *p) { return Err(format!("setting \"{}\": `panel`: {}", s.id, words::unknown("panel", p, &m.panel.iter().map(|n| n.id.as_str()).collect::<Vec<_>>()))); }
            for c in &s.choices { if let Some(f) = &c.2 && !m.reads().any(|r| r == f) { return Err(format!("setting \"{}\": the choice \"{}\" goes with \"{f}\", which is one of `needs` or `uses`", s.id, c.0)); } }
            let t = s.text().ok_or(format!("setting \"{}\": `default` is true, false, a number or a text", s.id))?;
            s.takes(&t).map_err(|e| format!("setting \"{}\": `default`: {e}", s.id))?;
            // A phone has no keys.
            for (name, line, keys) in [("line", &s.line, Some(keys.as_slice())), ("line-phone", &s.line_phone, None)] {
                if let Some(l) = line { fills(l, keys).map_err(|e| format!("setting \"{}\": `{name}`: {e}", s.id))?; }
            }
        }
        for id in m.lines.keys().chain(m.lines_phone.keys()) { if let Some(e) = wrong("setting", id) { return Err(format!("`lines`: {e}")); } }
        for s in &m.screen {
            match &s.fact {
                Some(f) if !s.looks.is_empty() || !m.gives.contains(f) => return Err(format!("screen \"{}\": `fact` stands for `looks` and is one of `gives`", s.id)),
                None if s.looks.is_empty() => return Err(format!("screen \"{}\" has no `looks`", s.id)),
                _ => {}
            }
            if s.game.is_none() && m.game.is_none() { return Err(format!("screen \"{}\": of which `game`?", s.id)); }
            for l in &s.looks { l.area()?; if !(0.3..=1.0).contains(&l.score) { return Err(format!("{}: a `score` of {}; from 0.3 to 1, or anything would match", l.file, l.score)); } }
        }
        if m.screen.iter().map(|s| s.looks.len()).sum::<usize>() > 64 { return Err("more than 64 `looks`: they are compared all the time".into()); }
        if m.game.as_ref().is_some_and(|g| !(0.0..=0.5).contains(&g.inset)) { return Err("`inset` is from 0 to 0.5".into()); }
        if let Some(g) = &m.game && let Some(p) = &g.photo {
            if area(p)?.is_none() { return Err("`photo` is [corner, x, y, width, height]; 1 is the height of the screen".into()); }
            if !m.screen.iter().any(|s| s.id == "walking") { return Err("`photo` counts while the screen \"walking\" is open, and there is none".into()); }
        }
        if let Some(d) = m.data.iter().find(|d| d.from.all().is_empty() || d.from.all().iter().any(|f| f.strip_prefix("https://").is_none_or(|r| !server(r.split('/').next().unwrap_or_default())))) { return Err(format!("data source \"{}\": `from` has to begin with https:// and the name of a server", d.id)); }
        if let Some(d) = m.data.iter().find(|d| !files::plain(&d.list)) { return Err(format!("data source \"{}\": `list` is the name of a file in the plugin's folder or below `from`", d.id)); }
        for d in &m.data { if let Some((setting, value)) = &d.when {
            let s = m.setting.iter().find(|s| s.id == *setting).ok_or_else(|| format!("data source \"{}\": `when`: {}", d.id, words::unknown("setting", setting, &m.setting.iter().map(|s| s.id.as_str()).collect::<Vec<_>>())))?;
            s.takes(value).map_err(|e| format!("data source \"{}\": `when`: {e}", d.id))?;
        } }
        if m.home.as_ref().is_some_and(|h| !h.starts_with("https://")) { return Err("`home` has to begin with https://".into()); }
        // Programs before that stop at a word they do not know, and would not say that they are too old.
        if who == For::Developer && v < (0, 3, 9) && (m.author.is_some() || m.home.is_some() || m.about.is_some() || !m.tags.is_empty()) { return Err("`author`, `home`, `about` and `tags` came with interface 0.3.9: write that under `interface`".into()); }
        if who == For::Developer && v < (0, 3, 15) && (!m.lines.is_empty() || !m.lines_phone.is_empty() || m.setting.iter().any(|s| s.line.is_some() || s.line_phone.is_some())) { return Err("`line`, `line-phone`, `lines` and `lines-phone` came with interface 0.3.15: write that under `interface`".into()); }
        if who == For::Developer && v < (0, 3, 16) && m.key.iter().any(|k| k.whilst.is_some()) { return Err("`while` of a key came with interface 0.3.16: write that under `interface`".into()); }
        if who == For::Developer && v < (0, 3, 17) && m.setting.iter().any(|s| s.panel.is_some() || s.choices.iter().any(|c| c.2.is_some())) { return Err("`panel` of a setting and a fact for a choice came with interface 0.3.17: write that under `interface`".into()); }
        if who == For::Developer && let Some(t) = m.tags.iter().find(|t| !words::TAGS.contains(&t.as_str())) { return Err(words::unknown("tag", t, words::TAGS)); }
        if m.tags.len() > 2 || m.tags.len() == 2 && m.tags[0] == m.tags[1] { return Err("`tags`: one or two different ones".into()); }
        if m.awake_on.as_ref().is_some_and(|a| a.is_empty()) { return Err("`awake-on` is empty: the plugin would never be awake".into()); }
        Ok(m)
    }

    /// The data sources that count with these settings.
    pub fn sources(&self, settings: &BTreeMap<String, String>) -> Vec<Data> { self.data.iter().filter(|d| d.when.as_ref().is_none_or(|(s, v)| settings.get(s) == Some(v))).cloned().collect() }
    /// Whether this setting decides about data sources: then the plugin begins anew with it.
    pub fn chooses(&self, setting: &str) -> bool { self.data.iter().any(|d| d.when.as_ref().is_some_and(|w| w.0 == setting)) }
    /// The facts it may read.
    pub fn reads(&self) -> impl Iterator<Item = &String> { self.needs.iter().chain(&self.uses) }
    /// What it says under the setting `id` of another part, on this kind of device.
    pub fn says(&self, id: &str, phone: bool) -> Option<&str> { self.lines_phone.get(id).filter(|_| phone).or_else(|| self.lines.get(id)).map(String::as_str) }
    /// Whether its `awake-on` names this screen.
    pub fn names(&self, screen: &str) -> bool { self.awake_on.iter().flatten().any(|w| matches(w, screen)) }
    /// The names of its screens, `game:screen`.
    pub fn screens(&self) -> impl Iterator<Item = (String, &Screen)> {
        let own = self.game.as_ref().map(|g| g.id.as_str());
        self.screen.iter().map(move |s| (format!("{}:{}", s.game.as_deref().or(own).unwrap_or(""), s.id), s))
    }
}

/// Whether a line can be filled: in braces stands `says`, or `key:` and the id of one of these keys.
fn fills(line: &str, keys: Option<&[&str]>) -> Result<(), String> {
    let mut rest = line;
    while let Some((_, after)) = rest.split_once('{') {
        let (slot, after) = after.split_once('}').ok_or("a `{` without its `}`")?;
        match (slot.strip_prefix("key:"), keys) {
            (Some(k), Some(keys)) if !keys.contains(&k) => return Err(words::unknown("key", k, keys)),
            (Some(_), None) => return Err("`{key:…}`: nothing has keys on a phone".into()),
            (None, _) if slot != "says" => return Err(format!("`{{{slot}}}`: in braces stands `says`, or `key:` and the id of a key of this plugin")),
            _ => {}
        }
        rest = after;
    }
    Ok(())
}

fn server(name: &str) -> bool { !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') }

/// Whether Windows keeps this name for a device.
pub fn device(name: &str) -> bool { RESERVED.contains(&name) || ["com", "lpt"].iter().any(|d| name.strip_prefix(d).is_some_and(|n| n.len() == 1 && n != "0" && n.parse::<u8>().is_ok())) }

/// They become names of folders and files.
pub fn wrong(what: &str, id: &str) -> Option<String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') { return Some(format!("{what} id \"{id}\": letters a to z, digits, - and _ only")); }
    (id.len() > 40 || device(id)).then(|| format!("{what} id \"{id}\": Windows takes no such folder, or it is longer than 40"))
}

impl Setting {
    /// What the player reads under its name, among the parts of its plugin: its line, with the words of the first part that has some for
    /// `{says}` and with what `key` gives for each `{key:<id>}`. `Some(None)`: no line, also where a key in it has no press: half a sentence is
    /// worse than none. `None`: it waits for words that no part has, so there is no use for it here and it is not shown.
    pub fn told<'a>(&self, mut parts: impl Iterator<Item = &'a Manifest>, phone: bool, key: impl Fn(&str) -> Option<String>) -> Option<Option<String>> {
        let Some(line) = self.line_phone.as_deref().filter(|_| phone).or(self.line.as_deref()).filter(|l| !l.is_empty()) else { return Some(None) };
        let says = if line.contains("{says}") { parts.find_map(|p| p.says(&self.id, phone)).filter(|s| !s.is_empty())? } else { "" };
        let (mut out, mut rest) = (String::new(), line);
        while let Some((before, slot, after)) = rest.split_once('{').and_then(|(b, a)| a.split_once('}').map(|(s, a)| (b, s, a))) {
            out.push_str(before);
            match slot.strip_prefix("key:") { Some(k) => match key(k) { Some(press) => out.push_str(&press), None => return Some(None) }, None => out.push_str(says) }
            rest = after;
        }
        Some(Some(out + rest))
    }
    /// Whether the player writes it himself.
    pub fn written(&self) -> bool { self.choices.is_empty() && matches!(self.default, toml::Value::String(_)) }
    /// Whether it can have this value.
    pub fn takes(&self, value: &str) -> Result<(), String> {
        if self.choices.is_empty() || self.choices.iter().any(|c| c.0 == value) { return Ok(()); }
        Err(words::unknown("choice", value, &self.choices.iter().map(|c| c.0.as_str()).collect::<Vec<_>>()))
    }
    /// What the plugin gets.
    pub fn text(&self) -> Option<String> {
        match &self.default {
            toml::Value::String(t) => Some(t.clone()),
            toml::Value::Boolean(b) => Some(b.to_string()),
            toml::Value::Integer(n) => Some(n.to_string()),
            toml::Value::Float(n) => Some(n.to_string()),
            _ => None,
        }
    }
}

const CORNERS: [(&str, Corner); 9] = [
    ("top-left", Corner::TopLeft), ("top", Corner::Top), ("top-right", Corner::TopRight), ("left", Corner::Left), ("middle", Corner::Middle),
    ("right", Corner::Right), ("bottom-left", Corner::BottomLeft), ("bottom", Corner::Bottom), ("bottom-right", Corner::BottomRight),
];

/// The corner as authors write it.
pub fn corner(c: Corner) -> &'static str { CORNERS.iter().find(|k| k.1 == c).map_or("", |k| k.0) }

pub fn named(name: &str) -> Result<Corner, String> { CORNERS.iter().find(|c| c.0 == name).map(|c| c.1).ok_or_else(|| words::unknown("corner", name, &CORNERS.map(|c| c.0))) }

impl Look {
    pub fn area(&self) -> Result<Area, String> {
        area(&self.at)?.ok_or_else(|| format!("{}: `at` is [corner, x, y, width, height]; 1 is the height of the screen", self.file))
    }
}

/// `*:map` stands for the map of every game.
pub fn matches(want: &str, screen: &str) -> bool {
    want == screen || want.strip_prefix("*:").is_some_and(|w| screen.split_once(':').is_some_and(|s| s.1 == w))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../interface/plugin.toml");

    #[test]
    fn the_example_is_read_also_with_its_switched_off_parts() {
        let m = Manifest::read(EXAMPLE, For::Developer).unwrap();
        assert_eq!((m.id.as_str(), m.needs.len(), m.setting[0].text()), ("collect", 2, Some("true".into())));
        let all: String = EXAMPLE.lines().map(|l| match l.strip_prefix("# ") { Some(r) if !r.starts_with("parts = ") && (r.starts_with('[') || r.contains(" = ")) => r, _ => l }).fold(String::new(), |a, l| a + l + "\n").replacen("\"0.3\"", "\"0.3.17\"", 1).replace("https://…", "https://example.org");
        let m = Manifest::read(&all.replace("default = true", "default = \"long\"").replace("gives = []", "gives = [\"position@1\"]"), For::Developer).unwrap();
        assert_eq!((m.setting[0].choices.len(), m.game.as_ref().unwrap().skin.as_deref()), (2, Some("skin.toml")));
        let all = all.replace("gives = []", "gives = [\"position@1\"]");
        assert!(Manifest::read(&all, For::Developer).unwrap_err().contains("Known: short, long"));
        assert_eq!((m.screens().next().unwrap().0.as_str(), m.screen[1].fact.as_deref()), ("silver:bag", Some("position@1")));
        assert!(m.data[0].live && m.chooses("hint") && m.sources(&[("hint".into(), "short".into())].into()).is_empty());
        assert_eq!((m.data[0].list.as_str(), m.data[0].from.all().len(), m.data[0].whole), ("files.txt", 2, true));
        assert_eq!((m.setting[0].line_phone.as_deref(), m.says("hint", false), m.says("hint", true)), (Some("提示{says}怎么走"), Some("宝箱和解谜"), Some("")));
        assert_eq!(m.setting[0].told(std::iter::once(&m), false, |k| Some(format!("<{k}>"))), Some(Some("提示宝箱和解谜怎么走，拿到后按 <collect>".into())));
        assert_eq!(m.setting[0].told(std::iter::once(&m), true, |_| None), None, "on a phone the example says that there is nothing");
        assert!(m.game.unwrap().window.title.contains(&"SilverPalace".to_string()));
    }

    /// A part for all games has the sentence, the game's part the words for it, and the key is whatever the player has given it.
    #[test]
    fn a_line_is_filled_by_the_other_parts_and_the_players_key() {
        let part = |id: &str, more: &str| Manifest::read(&format!("id = \"{id}\"\nname = \"n\"\nversion = \"1\"\ninterface = \"0.3.15\"\n{more}"), For::Developer).unwrap();
        let line = "[[key]]\nid = \"collect\"\nname = \"k\"\ndefault = \"Alt+C\"\n[[setting]]\nid = \"taken\"\nname = \"s\"\ndefault = true\nline = \"能认出{says}，没标上的按 {key:collect}\"\n";
        let all = part("all", &format!("{line}line-phone = \"能认出{{says}}，没标上的点「标为已收集」\"\n[[setting]]\nid = \"plain\"\nname = \"s\"\ndefault = 1\nline = \"只在夜里\"\n[[setting]]\nid = \"bare\"\nname = \"s\"\ndefault = 1\n"));
        let (game, other, none) = (part("game", "[lines]\ntaken = \"宝箱\"\n"), part("other", "[lines]\ntaken = \"神瞳\"\n[lines-phone]\ntaken = \"\"\n"), part("none", "[lines]\nelse = \"宝箱\"\n"));
        let his = |k: &str| (k == "collect").then(|| "Ctrl+侧键 1".to_string());
        let (taken, plain, bare) = (&all.setting[0], &all.setting[1], &all.setting[2]);
        assert_eq!(taken.told([&all, &none].into_iter(), false, his), None, "no part says what it knows here: there is no use for the setting");
        assert_eq!(taken.told([&all, &none, &game].into_iter(), false, his), Some(Some("能认出宝箱，没标上的按 Ctrl+侧键 1".into())), "the words of the game's part, and his key");
        assert_eq!(taken.told([&game].into_iter(), false, |_| None), Some(None), "a key without a press: the setting without a line");
        assert_eq!(taken.told([&game].into_iter(), true, |_| None), Some(Some("能认出宝箱，没标上的点「标为已收集」".into())), "on a phone its own line, with the same words");
        assert_eq!((taken.told([&other].into_iter(), false, his).flatten().is_some_and(|l| l.contains("神瞳")), taken.told([&other, &game].into_iter(), true, his)), (true, None), "a part can say that there is nothing on a phone");
        assert_eq!((plain.told(std::iter::empty(), true, his), bare.told(std::iter::empty(), false, his)), (Some(Some("只在夜里".into())), Some(None)), "a line that asks for nothing stands as it is, also on a phone");
        // A line that cannot be filled is named when the plugin is read.
        let bad = |from: &str, to: &str| Manifest::read(&format!("id = \"all\"\nname = \"n\"\nversion = \"1\"\ninterface = \"0.3.15\"\n{}", line.replace(from, to)), For::Player).unwrap_err();
        assert!(bad("{key:collect}", "{key:colect}").contains("Known: collect") && bad("{says}", "{say}").contains("`{say}`") && bad("{key:collect}", "{key:collect").contains("without"));
        assert!(bad("line = ", "line-phone = ").contains("phone") && Manifest::read(&format!("id = \"all\"\nname = \"n\"\nversion = \"1\"\ninterface = \"0.3.14\"\n{line}"), For::Developer).unwrap_err().contains("0.3.15"));
        assert!(Manifest::read("id = \"all\"\nname = \"n\"\nversion = \"1\"\ninterface = \"0.3.15\"\nparts = [\"a\"]\n[lines]\ntaken = \"宝箱\"\n", For::Player).unwrap_err().contains("parts"));
    }

    #[test]
    fn mistakes_are_named() {
        let bad = |from: &str, to: &str| Manifest::read(&EXAMPLE.replacen(from, to, 1), For::Developer).unwrap_err();
        assert!(bad("name = ", "nmae = ").contains("nmae"));
        assert!(bad("\"0.3\"", "\"0.9\"").contains("0.9"));
        assert!(Manifest::read(&format!("{EXAMPLE}\n[[data]]\nid = \"a\"\nfrom = \"http://example.org\"\nlist = \"l\""), For::Player).unwrap_err().contains("https://"));
        assert!(Manifest::read(&format!("{EXAMPLE}\n[[data]]\nid = \"a\"\nfrom = [\"https://example.org\", \"http://example.org\"]\nlist = \"l\""), For::Player).unwrap_err().contains("https://"));
        let with = |more: &str| Manifest::read(&format!("{EXAMPLE}\n{more}"), For::Player);
        assert!(with("[[data]]\nid = \"a\"\nfrom = \"https://example.org\"\nlist = \"l\"\nwhen = [\"map\", \"x\"]").unwrap_err().contains("map"));
        assert!(with("[[screen]]\ngame = \"g\"\nid = \"a\"\nfact = \"position@1\"").unwrap_err().contains("gives"));
        assert!(bad("[[setting]]", "[[setting]]\nwith = \"map@1\"").contains("uses"));
        // A key that undoes what it did is called by what the next press does.
        let named = |interface: &str, fact: &str| Manifest::read(&EXAMPLE.replacen("\"0.3\"", interface, 1).replacen("default = \"Alt+C\"", &format!("default = \"Alt+C\"\nwhile = [\"{fact}\", \"改\"]"), 1), For::Developer);
        assert!(named("\"0.3.16\"", "map@1").unwrap_err().contains("`needs`, `uses` or `gives`") && named("\"0.3.15\"", "taken@1").unwrap_err().contains("0.3.16"));
        let k = named("\"0.3.16\"", "taken@1").unwrap().key.remove(0);
        assert_eq!((k.called(|_| false), k.called(|f| f == "taken@1")), ("标为已收集", "改"));
        // A setting stands beside the panel that it names, and a choice is offered only with the fact that it names.
        let set = |interface: &str, more: &str| Manifest::read(&EXAMPLE.replacen("\"0.3\"", interface, 1).replacen("default = true", more, 1), For::Developer);
        let with_panel = "default = true\npanel = \"card\"\n[[panel]]\nid = \"card\"\nname = \"卡片\"";
        assert!(set("\"0.3.16\"", with_panel).unwrap_err().contains("0.3.17") && set("\"0.3.17\"", "default = true\npanel = \"card\"").unwrap_err().contains("panel"));
        assert_eq!(set("\"0.3.17\"", with_panel).unwrap().setting[0].panel.as_deref(), Some("card"));
        let choices = |fact: &str| set("\"0.3.17\"", &format!("default = \"a\"\nchoices = [[\"a\", \"甲\", \"{fact}\"], [\"b\", \"乙\"]]"));
        assert!(choices("map@1").unwrap_err().contains("`needs` or `uses`") && set("\"0.3.17\"", "default = \"a\"\nchoices = [[\"a\"]]").is_err());
        assert_eq!(choices("taken@1").unwrap().setting[0].choices[0].2.as_deref(), Some("taken@1"));
        assert!(bad("position@1", "positon@1").contains("position@1"));
        assert!(bad("id = \"collect\"", "id = \"../x\"").contains("letters"));
        assert!(bad("Alt+C\"", "Alt+Foo+C\"").contains("Foo"));
        let tags = |t: &str, who: For| Manifest::read(&EXAMPLE.replacen("interface = \"0.3\"", &format!("interface = \"0.3.9\"\ntags = {t}"), 1), who);
        assert!(tags("[\"collect\", \"timer\"]", For::Developer).is_ok() && tags("[\"later\"]", For::Player).is_ok());
        assert!(tags("[\"later\"]", For::Developer).unwrap_err().contains("puzzle") && tags("[\"tool\", \"tool\"]", For::Player).is_err() && tags("[\"tool\", \"timer\", \"count\"]", For::Player).is_err());
        assert!(bad("[[setting]]", "[[key]]\nid = \"b\"\nname = \"b\"\ndefault = \"Alt+C\"\n[[setting]]").contains("two keys"));
        assert!(Manifest::read(&EXAMPLE.replacen("position@1", "weather@1", 1), For::Player).is_ok());
    }

    #[test]
    fn a_star_stands_for_every_game() {
        assert!(matches("*:map", "silver:map") && matches("silver:map", "silver:map"));
        assert!(!matches("*:map", "silver:bag") && !matches("other:map", "silver:map"));
    }
}
