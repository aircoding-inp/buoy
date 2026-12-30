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
    pub game: Option<Game>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key { pub id: String, pub name: String, pub default: String, /// Only while this fact is there; without it the player does not see it.
    pub with: Option<String> }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting { pub id: String, pub name: String, pub default: toml::Value, /// What the plugin gets, and what the player reads.
    #[serde(default)] pub choices: Vec<(String, String)>, /// As of a key.
    pub with: Option<String> }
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
pub struct Look { pub at: (String, f32, f32, f32, f32), pub file: String, pub score: f32 }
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
pub struct Game { pub id: String, pub window: Window, pub skin: Option<String>,
    /// How far its interface may keep away from the left and right edge of a phone's screen, because of the camera there.
    #[serde(default)] pub inset: f32 }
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
        if OWN.contains(&m.id.as_str()) { return Err(format!("plugin id \"{}\": the program needs that name itself", m.id)); }
        for s in &m.screen { if let Some(e) = wrong("screen", &s.id) { return Err(e); } }
        for f in m.needs.iter().chain(&m.uses).chain(&m.gives) {
            if who == For::Developer && !words::FACTS.contains(&f.as_str()) && words::owner(f).is_none() { return Err(format!("{}; one of a plugin's own begins with its id: \"{}.name@1\"", words::unknown("fact", f, words::FACTS), m.id)); }
        }
        if let Some(f) = m.gives.iter().find(|f| words::owner(f).is_some_and(|o| o != m.id)) { return Err(format!("fact \"{f}\": only that plugin gives it; one of this plugin's own begins with \"{}.\"", m.id)); }
        let with = m.key.iter().map(|k| (&k.id, &k.with)).chain(m.setting.iter().map(|s| (&s.id, &s.with))).chain(m.panel.iter().map(|p| (&p.id, &p.with)));
        for (id, f) in with { if let Some(f) = f && !m.reads().any(|r| r == f) { return Err(format!("\"{id}\": `with = \"{f}\"` is one of `needs` or `uses`")); } }
        let presses = m.key.iter().map(|k| keys::read(&k.default).map_err(|e| format!("key \"{}\": {e}", k.id))).collect::<Result<Vec<_>, _>>()?;
        if let Some(i) = (1..presses.len()).find(|i| presses[..*i].contains(&presses[*i])) { return Err(format!("two keys on {}", m.key[i].default)); }
        for s in &m.setting {
            let t = s.text().ok_or(format!("setting \"{}\": `default` is true, false, a number or a text", s.id))?;
            s.takes(&t).map_err(|e| format!("setting \"{}\": `default`: {e}", s.id))?;
        }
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
        if let Some(d) = m.data.iter().find(|d| d.from.all().is_empty() || d.from.all().iter().any(|f| f.strip_prefix("https://").is_none_or(|r| !server(r.split('/').next().unwrap_or_default())))) { return Err(format!("data source \"{}\": `from` has to begin with https:// and the name of a server", d.id)); }
        if let Some(d) = m.data.iter().find(|d| !files::plain(&d.list)) { return Err(format!("data source \"{}\": `list` is the name of a file in the plugin's folder or below `from`", d.id)); }
        for d in &m.data { if let Some((setting, value)) = &d.when {
            let s = m.setting.iter().find(|s| s.id == *setting).ok_or_else(|| format!("data source \"{}\": `when`: {}", d.id, words::unknown("setting", setting, &m.setting.iter().map(|s| s.id.as_str()).collect::<Vec<_>>())))?;
            s.takes(value).map_err(|e| format!("data source \"{}\": `when`: {e}", d.id))?;
        } }
        if m.home.as_ref().is_some_and(|h| !h.starts_with("https://")) { return Err("`home` has to begin with https://".into()); }
        // Programs before that stop at a word they do not know, and would not say that they are too old.
        if who == For::Developer && v < (0, 3, 9) && (m.author.is_some() || m.home.is_some() || m.about.is_some() || !m.tags.is_empty()) { return Err("`author`, `home`, `about` and `tags` came with interface 0.3.9: write that under `interface`".into()); }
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
    /// Whether its `awake-on` names this screen.
    pub fn names(&self, screen: &str) -> bool { self.awake_on.iter().flatten().any(|w| matches(w, screen)) }
    /// The names of its screens, `game:screen`.
    pub fn screens(&self) -> impl Iterator<Item = (String, &Screen)> {
        let own = self.game.as_ref().map(|g| g.id.as_str());
        self.screen.iter().map(move |s| (format!("{}:{}", s.game.as_deref().or(own).unwrap_or(""), s.id), s))
    }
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
        let (corner, x, y, w, h) = &self.at;
        let origin = named(corner)?;
        let a = Area { origin, x: *x, y: *y, w: *w, h: *h };
        if picture::sane(&a) { Ok(a) } else { Err(format!("{}: `at` is [corner, x, y, width, height]; 1 is the height of the screen", self.file)) }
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
        let all: String = EXAMPLE.lines().map(|l| match l.strip_prefix("# ") { Some(r) if r.starts_with('[') || r.contains(" = ") => r, _ => l }).fold(String::new(), |a, l| a + l + "\n").replacen("\"0.3\"", "\"0.3.9\"", 1).replace("https://…", "https://example.org");
        let m = Manifest::read(&all.replace("default = true", "default = \"long\"").replace("gives = []", "gives = [\"position@1\"]"), For::Developer).unwrap();
        assert_eq!((m.setting[0].choices.len(), m.game.as_ref().unwrap().skin.as_deref()), (2, Some("skin.toml")));
        let all = all.replace("gives = []", "gives = [\"position@1\"]");
        assert!(Manifest::read(&all, For::Developer).unwrap_err().contains("Known: short, long"));
        assert_eq!((m.screens().next().unwrap().0.as_str(), m.screen[1].fact.as_deref()), ("silver:bag", Some("position@1")));
        assert!(m.data[0].live && m.chooses("hint") && m.sources(&[("hint".into(), "short".into())].into()).is_empty());
        assert_eq!((m.data[0].list.as_str(), m.data[0].from.all().len(), m.data[0].whole), ("files.txt", 2, true));
        assert!(m.game.unwrap().window.title.contains(&"SilverPalace".to_string()));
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
