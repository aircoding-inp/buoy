//! A plugin as others hand it over: one zip with plugin.toml, plugin.wasm and what the plugin shows. What may be in it, and what a plugin
//! that we have not made may do. `buoy-dev check`, the program and the repository of the community's plugins all ask here.
//!
//! What is in a package comes from strangers. It is read whole and within limits before anything of it reaches the disk.

use crate::contract;
use crate::files;
use crate::manifest::Manifest;
use crate::words::{self, For};
use serde::Serialize;
use sha2::Digest;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

/// The package itself, all of it unpacked, and how many files.
pub const MOST: usize = 5 << 20;
const WHOLE: usize = 32 << 20;
const COUNT: usize = 2000;
/// Lines in all lists of what is fetched. Which of them a plugin asks for, and when, is all that it can still tell their server.
const LINES: usize = 5000;
/// What the name of a release's file is, so that it can be asked for without knowing more than the repository.
pub const FILE: &str = "buoy-plugin.zip";
/// Pictures, texts and data. No other kind has a use: a plugin can only read them.
const KINDS: &[&str] = &["png", "jpg", "jpeg", "webp", "json", "txt", "csv", "tsv", "toml", "bin"];
/// In the author's folder, but not for players: beside these all that begins with a dot, and texts such as README.md.
const AUTHORS: &[&str] = &["src", "target", "buoy", "dev", "buoy-dev.exe", "Cargo.toml", "Cargo.lock", FILE];
/// Letters under a setting: one line on the page.
const LINE: usize = 60;
/// As much of a list as anybody reads in a dialog.
const ITEMS: usize = 40;

/// Its picture in the plaza, if it brings one, under one of these names. Without it the game's stands there.
const COVERS: [&str; 3] = ["cover.jpg", "cover.png", "cover.webp"];
const COVER: usize = 500 << 10;

/// By their names from the package's root.
pub type Files = BTreeMap<String, Vec<u8>>;

/// `say`: what the player reads; `why`: what the author needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Bad { pub say: &'static str, pub why: String }
fn none(why: impl Into<String>) -> Bad { Bad { say: "这不是 Buoy 的插件包", why: why.into() } }
fn unfit(why: impl Into<String>) -> Bad { Bad { say: "这个插件包不合规定", why: why.into() } }
fn large(why: impl Into<String>) -> Bad { Bad { say: "这个插件包太大", why: why.into() } }

fn short() -> Bad { none("not a zip, or not all of it") }
/// A file in a zip, as its list has it.
struct Part<'a> { zip: &'a [u8], name: &'a [u8], flags: usize, how: usize, crc: usize, packed: usize, size: usize, body: usize }
/// Every file on its list, until `f` does not want more.
fn each(zip: &[u8], f: &mut dyn FnMut(Part) -> Result<(), Bad>) -> Result<(), Bad> {
    let two = |at: usize| zip.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(short);
    let four = |at: usize| zip.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(short);
    // Its last part, of 22 bytes and a comment, says where the list is.
    let end = (0..=zip.len().checked_sub(22).ok_or_else(short)?).rev().take(1 << 16).find(|i| zip[*i..].starts_with(b"PK\x05\x06")).ok_or_else(short)?;
    let (count, mut at) = (two(end + 10)?, four(end + 16)?);
    if count > COUNT { return Err(large(format!("{count} files; at most {COUNT}"))); }
    for _ in 0..count {
        if !zip.get(at..).is_some_and(|z| z.starts_with(b"PK\x01\x02")) { return Err(short()); }
        let (flags, how, crc, packed, size) = (two(at + 8)?, two(at + 10)?, four(at + 16)?, four(at + 20)?, four(at + 24)?);
        let (name, more, note, body) = (two(at + 28)?, two(at + 30)?, two(at + 32)?, four(at + 42)?);
        let name_of = zip.get(at + 46..at + 46 + name).ok_or_else(short)?;
        at += 46 + name + more + note;
        f(Part { zip, name: name_of, flags, how, crc, packed, size, body })?;
    }
    Ok(())
}
impl Part<'_> {
    fn read(&self, name: &str) -> Result<Vec<u8>, Bad> {
        let two = |at: usize| self.zip.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(short);
        if self.flags & 1 != 0 { return Err(unfit(format!("{name}: it has a password"))); }
        let from = self.body + 30 + two(self.body + 26)? + two(self.body + 28)?;
        let raw = self.zip.get(from..from + self.packed).ok_or_else(short)?;
        let mut b = Vec::with_capacity(self.size);
        match self.how {
            0 => b.extend(raw),
            // Not more than it says, whatever it says.
            8 => { flate2::read::DeflateDecoder::new(raw).take(self.size as u64 + 1).read_to_end(&mut b).map_err(|e| none(format!("{name}: {e}")))?; }
            n => return Err(unfit(format!("{name}: packed in a way ({n}) that not every program knows; use the usual one, \"deflate\""))),
        }
        let mut c = flate2::Crc::new();
        c.update(&b);
        if b.len() != self.size || c.sum() as usize != self.crc { return Err(none(format!("{name}: damaged"))); }
        Ok(b)
    }
}

/// Unpacks it.
pub fn open(zip: &[u8]) -> Result<Files, Bad> {
    if zip.len() > MOST { return Err(large(format!("{} bytes; at most {} MB", zip.len(), MOST >> 20))); }
    let (mut all, mut same, mut sum) = (Files::new(), BTreeSet::new(), 0);
    each(zip, &mut |p| {
        // What Windows brings along put `\` between folders for a long time.
        let name = &std::str::from_utf8(p.name).map_err(|_| unfit("a file name that is not UTF-8"))?.replace('\\', "/");
        if name.ends_with('/') { return Ok(()); }
        allowed(name)?;
        // Windows makes one file of both.
        if !same.insert(name.to_lowercase()) { return Err(unfit(format!("{name}: twice, or only its case differs"))); }
        sum += p.size;
        if sum > WHOLE { return Err(large(format!("more than {} MB unpacked", WHOLE >> 20))); }
        all.insert(name.into(), p.read(name)?);
        Ok(())
    })?;
    Ok(all)
}
/// The one file of this name that is `right`, in whatever folder of a zip that is no plugin's. Nothing else of it is unpacked.
pub fn one(zip: &[u8], name: &str, most: usize, right: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>, String> {
    let (mut found, mut sum, mut why) = (None, 0, format!("no {name} in it"));
    each(zip, &mut |p| {
        if found.is_some() || p.name.rsplit(|b| b"/\\".contains(b)).next() != Some(name.as_bytes()) { return Ok(()); }
        sum += p.size;
        if sum > most { return Err(large(format!("{name}: more than {} MB unpacked", most >> 20))); }
        let b = p.read(name)?;
        if right(&b) { found = Some(b); } else { why = format!("another {name} than the list says"); }
        Ok(())
    }).map_err(|b| b.why)?;
    found.ok_or(why)
}

fn allowed(name: &str) -> Result<(), Bad> {
    // Names that Windows changes, or keeps for devices, lie somewhere else than they say.
    let odd = |p: &str| p.ends_with(['.', ' ']) || p.chars().any(|c| c.is_control() || "<>\"|?*".contains(c)) || crate::manifest::device(&p.split('.').next().unwrap_or_default().to_lowercase());
    if !files::plain(name) || name.len() > 120 || name.split('/').any(odd) { return Err(unfit(format!("{name:?}: not a name for a file in a folder"))); }
    let licence = |n: &str| ["LICENSE", "LICENCE", "NOTICE"].contains(&n.split('.').next().unwrap_or_default()) && matches!(n.split_once('.'), None | Some((_, "md" | "txt")));
    let kind = name.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |k| k.1.to_lowercase());
    // Whether that folder is one of its parts is known only when its plugin.toml is read, in `check`.
    if name == "plugin.wasm" || name.split_once('/').is_some_and(|n| n.1 == "plugin.wasm") || licence(name) || KINDS.contains(&kind.as_str()) { return Ok(()); }
    Err(unfit(format!("{name}: a plugin has no use for this kind of file; it reads {}", KINDS.join(", "))))
}

/// What is in an author's folder for players.
pub fn gather(folder: &Path) -> Result<Files, String> {
    fn below(folder: &Path, name: &str, all: &mut Files) -> Result<(), String> {
        let wrong = |e: std::io::Error| format!("{}: {e}", folder.join(name).display());
        for f in std::fs::read_dir(folder.join(name)).map_err(wrong)? {
            let f = f.map_err(wrong)?;
            let n = f.file_name().into_string().map_err(|n| format!("{n:?}: a name that is not UTF-8"))?;
            // A part has its own source beside it.
            let own = name.is_empty() || !name.contains('/') && folder.join(name).join("plugin.toml").is_file();
            let authors = own && (AUTHORS.contains(&n.as_str()) || n.ends_with(".md") && !n.starts_with("LICEN") && !n.starts_with("NOTICE"));
            if n.starts_with('.') || authors { continue; }
            let n = if name.is_empty() { n } else { format!("{name}/{n}") };
            if f.path().is_dir() { below(folder, &n, all)?; } else { all.insert(n, std::fs::read(f.path()).map_err(wrong)?); }
        }
        Ok(())
    }
    let mut all = Files::new();
    below(folder, "", &mut all)?;
    Ok(all)
}

/// One file of them. The same files give the same.
pub fn pack(all: &Files) -> Result<Vec<u8>, String> {
    let mut z = crate::journal::Zip::default();
    for (n, b) in all { z.add(n, b)?; }
    Ok(z.end())
}

/// Its fingerprint.
pub fn print(zip: &[u8]) -> String { crate::seal::hex(&sha2::Sha256::digest(zip)) }

/// The picture among these names.
pub fn cover(there: impl Fn(&str) -> bool) -> Option<&'static str> { COVERS.into_iter().find(|n| there(n)) }
/// It fills a band of 21 to 9, and a part of it would be cut off if it had another form.
fn covers(all: &Files) -> Result<(), String> {
    let mut there = COVERS.iter().filter_map(|n| Some((n, all.get(*n)?)));
    let Some((n, b)) = there.next() else { return Ok(()) };
    if let Some((other, _)) = there.next() { return Err(format!("{n} and {other}: one is enough")); }
    if b.len() > COVER { return Err(format!("{n}: {} KB; at most {}", b.len() >> 10, COVER >> 10)); }
    let i = crate::host::safely(|| crate::picture::Image::decode(b)).unwrap_or_else(|| Err("not a picture".into())).map_err(|e| format!("{n}: {e}"))?;
    let form = i.w as f32 / i.h as f32;
    if !(600..=2400).contains(&i.w) || !(2.2..=2.5).contains(&form) { return Err(format!("{n}: {} x {}; it has to be 21 to 9 and 600 to 2400 wide, such as 1050 x 450", i.w, i.h)); }
    Ok(())
}

/// A plugin as the player has it: what it is, and the parts that do its work. Most are their only part. Parts know each other's facts, and
/// nothing goes from one plugin to another.
#[derive(Clone, Debug)]
pub struct Whole { pub is: Manifest, /// The folder of each in the plugin's own, empty for the plugin itself.
    pub parts: Vec<(String, Manifest)> }
impl Whole {
    /// `file`: a text in its folder.
    pub fn read(who: For, file: impl Fn(&str) -> Result<String, String>) -> Result<Whole, String> {
        let is = Manifest::read(&file("plugin.toml")?, who)?;
        if is.parts.is_empty() { let own = is.clone(); return Whole { is, parts: vec![(String::new(), own)] }.fits(); }
        let parts = is.parts.iter().map(|p| {
            let m = Manifest::read(&file(&format!("{p}/plugin.toml"))?, who).map_err(|e| format!("{p}: {e}"))?;
            if !m.parts.is_empty() { return Err(format!("{p}: a part has no `parts`")); }
            if m.id != *p { return Err(format!("{p}: its id is \"{}\"; a part's folder is called as it is", m.id)); }
            Ok((p.clone(), m))
        }).collect::<Result<Vec<_>, String>>()?;
        Whole { is, parts }.fits()
    }
    pub fn at(folder: &Path, who: For) -> Result<Whole, String> { Whole::read(who, |n| std::fs::read_to_string(folder.join(n)).map_err(|e| format!("{n}: {e}"))) }
    /// It has to stand by itself: a game that it recognises, and among its parts one that gives what another needs.
    fn fits(self) -> Result<Whole, String> {
        match self.games().count() { 1 => (), 0 => return Err("no [game]: a plugin belongs to a game and says how its window is found".into()), _ => return Err("[game] in more than one part".into()) }
        for (p, m) in &self.parts {
            if let Some(f) = m.needs.iter().find(|f| !words::OF_THE_HOST.contains(&f.as_str()) && !self.parts.iter().any(|(_, o)| o.gives.contains(f))) {
                return Err(format!("{}needs \"{f}\", which nothing in this plugin gives", if p.is_empty() { String::new() } else { format!("{p}: ") }));
            }
        }
        Ok(self)
    }
    fn games(&self) -> impl Iterator<Item = &crate::manifest::Game> { self.parts.iter().filter_map(|p| p.1.game.as_ref()) }
    pub fn game(&self) -> &crate::manifest::Game { self.games().next().expect("looked at in `fits`") }
    pub fn part(&self, id: &str) -> Option<&Manifest> { self.parts.iter().map(|p| &p.1).find(|m| m.id == id) }
    pub fn manifests(&self) -> impl Iterator<Item = &Manifest> { self.parts.iter().map(|p| &p.1) }
    /// Whether one of its parts gives this fact, now or as soon as it has something to say.
    pub fn gives(&self, fact: &str) -> bool { self.manifests().any(|m| m.gives.iter().any(|g| g == fact)) }
    /// The one with [game].
    pub fn face(&self) -> &Manifest { self.manifests().find(|m| m.game.is_some()).expect("looked at in `fits`") }
    /// The name of a file of a part, in the plugin's own folder.
    fn name(part: &str, file: &str) -> String { if part.is_empty() { file.into() } else { format!("{part}/{file}") } }
    /// Those with a program, and where it lies.
    pub fn folders<'a>(&'a self, own: &'a Path) -> impl Iterator<Item = std::path::PathBuf> + 'a { self.parts.iter().map(move |(p, _)| if p.is_empty() { own.to_path_buf() } else { own.join(p) }) }
    /// What it is and what it does, without the pictures: whoever changes one of these has made another plugin.
    pub fn files(&self) -> Vec<String> {
        let head = (!self.is.parts.is_empty()).then(|| "plugin.toml".to_string());
        head.into_iter().chain(self.parts.iter().flat_map(|(p, _)| ["plugin.toml", "plugin.wasm"].map(|f| Whole::name(p, f)))).collect()
    }
    /// The plugin.toml for one of these parts.
    pub fn head(id: &str, name: &str, version: &str, parts: &[&Manifest]) -> String {
        let since = parts.iter().filter_map(|m| contract::parts(&m.interface)).max().unwrap_or_default();
        let ids: Vec<&str> = parts.iter().map(|m| m.id.as_str()).collect();
        format!("id = {id:?}\nname = {name:?}\nversion = {version:?}\ninterface = \"{}.{}.{}\"\nparts = {ids:?}\n", since.0, since.1, since.2)
    }
}

/// Everything that can be said of a package without knowing which other plugins there are.
pub fn check(all: &Files, who: For) -> Result<Whole, Bad> {
    for n in all.keys() { allowed(n)?; }
    let text = all.get("plugin.toml").ok_or_else(|| none("no plugin.toml at its root"))?;
    let text = std::str::from_utf8(text).map_err(|_| none("plugin.toml is not UTF-8"))?;
    if let Some(v) = newer(text) { return Err(Bad { say: EARLY, why: format!("made for interface {v}, this program offers {}", contract::version_text()) }); }
    let w = Whole::read(who, |n| all.get(n).ok_or(format!("no {n} in the package")).and_then(|b| String::from_utf8(b.clone()).map_err(|_| format!("{n} is not UTF-8")))).map_err(|e| unfit(format!("plugin.toml: {e}")))?;
    about(&w.is).map_err(unfit)?;
    covers(all).map_err(unfit)?;
    if let Some(n) = all.keys().find(|n| n.ends_with("plugin.wasm") && !w.files().contains(n)) { return Err(unfit(format!("{n}: that folder is not one of its `parts`"))); }
    for (p, m) in &w.parts {
        stranger(m, |n| all.get(&Whole::name(p, n)).cloned()).map_err(unfit)?;
        let at = Whole::name(p, "plugin.wasm");
        let program = all.get(&at).ok_or_else(|| none(format!("no {at} in it")))?;
        // A component, version 13: what `buoy-dev build` makes.
        if !program.starts_with(b"\0asm\x0d\0\x01\0") { return Err(none(format!("{at} was not made with `buoy-dev build`"))); }
        for l in m.screen.iter().flat_map(|s| &s.looks).map(|l| &l.file).chain(m.game.iter().filter_map(|g| g.skin.as_ref())) {
            if !all.contains_key(&Whole::name(p, l)) { return Err(unfit(format!("plugin.toml names \"{l}\", which is not in the package"))); }
        }
    }
    Ok(w)
}
/// What the player hears of a plugin that was made for a later program.
pub const EARLY: &str = "先更新 Buoy";
/// The version of the interface that it was made for, if that is later than ours: the rest of its plugin.toml may not be known here.
pub fn newer(text: &str) -> Option<String> {
    let v = toml::from_str::<toml::Table>(text).ok()?.get("interface")?.as_str()?.to_string();
    (contract::parts(&v)? > contract::version()).then_some(v)
}
/// Whether the program in it can run: with nothing but the interface, and with no more of it than plugin.toml says. It has to be compiled for that.
pub fn runs(all: &Files, w: &Whole) -> Result<(), String> {
    let (engine, offers) = (crate::plugin::engine()?, contract::offers());
    for (p, m) in &w.parts {
        let (at, said) = (Whole::name(p, "plugin.wasm"), contract::parts(&m.interface).unwrap_or_default());
        let c = wasmtime::component::Component::new(&engine, all.get(&at).ok_or(format!("no {at}"))?).map_err(|e| format!("{at}: {e:#}"))?;
        for u in contract::uses(&engine, &c) {
            let since = offers.get(&u).ok_or(format!("{at} asks for {u}, which the interface does not have"))?;
            if *since > said { return Err(format!("{u} came with interface {}.{}.{}: write that under `interface` in plugin.toml", since.0, since.1, since.2)); }
        }
    }
    Ok(())
}

/// All that has to be right with a package before it goes out, and what there is to say of it.
pub fn examine(zip: &[u8], taken: &Taken) -> Result<(Whole, serde_json::Value), String> {
    let all = open(zip).map_err(|b| b.why)?;
    let w = check(&all, For::Developer).map_err(|b| b.why)?;
    let m = &w.is;
    taken.allows(m).map_err(|b| b.why)?;
    if m.tags.is_empty() { return Err(format!("`tags` in plugin.toml: what it is for, one or two of {}", words::TAGS.join(", "))); }
    runs(&all, &w)?;
    let about = serde_json::json!({ "id": m.id, "name": m.name, "version": m.version, "interface": m.interface, "author": m.author, "home": m.home, "about": m.about, "tags": m.tags, "cover": cover(|n| all.contains_key(n)).map(|n| print(&all[n])),
        "sha256": print(zip), "print": crate::origins::print(w.files().iter().map(|n| &all[n][..])), "size": zip.len(), "files": all.iter().map(|(n, b)| (n.clone(), b.len())).collect::<BTreeMap<_, _>>(), "deeds": Deeds::of(&w) });
    Ok((w, about))
}

/// What one that is not ours says of itself to the player.
fn about(m: &Manifest) -> Result<(), String> {
    for (what, text, most) in [("name", Some(&m.name), 20), ("version", Some(&m.version), 20), ("author", m.author.as_ref(), 30), ("about", m.about.as_ref(), 60)] {
        let Some(t) = text else { continue };
        if t.trim().is_empty() || t.chars().count() > most { return Err(format!("`{what}`: 1 to {most} characters")); }
        if t.chars().any(hidden) { return Err(format!("`{what}`: characters that cannot be seen")); }
    }
    // It is a folder's name on servers, and the later one has to be known.
    if contract::parts(&m.version).is_none() || m.version.contains(|c: char| c != '.' && !c.is_ascii_digit()) { return Err("`version`: two or three numbers, such as 1.0 or 1.0.2".into()); }
    Ok(())
}
/// What applies to every plugin that is not ours, and to each of its parts. `file`: what lies in its folder.
///
/// It sees the screen, so what it can say to the outside has to be small: it fetches only what is on a list in its package, which everybody
/// can read before. A list from a server, or of its own making, could put anything into an address.
pub fn stranger(m: &Manifest, file: impl Fn(&str) -> Option<Vec<u8>>) -> Result<(), String> {
    about(m)?;
    let lines = m.setting.iter().flat_map(|s| [("line", s.line.as_ref()), ("line-phone", s.line_phone.as_ref())]).chain(m.lines.values().map(|l| ("lines", Some(l)))).chain(m.lines_phone.values().map(|l| ("lines-phone", Some(l))));
    for (what, l) in lines.filter_map(|(what, l)| Some((what, l?))) {
        if l.chars().count() > LINE { return Err(format!("`{what}`: at most {LINE} characters")); }
        if l.chars().any(hidden) { return Err(format!("`{what}`: characters that cannot be seen")); }
    }
    if let Some(w) = m.game.as_ref().map(|g| &g.window) {
        if w.class.trim() != w.class || w.class.is_empty() && w.title.is_empty() || w.title.iter().any(|t| t.trim().is_empty() || t.chars().any(hidden)) { return Err("[game]: `window` needs whole titles, and a class without spaces around it if the game has one that stays".into()); }
        if let Some(t) = private(&w.class, &w.title) { return Err(format!("[game]: \"{t}\" is no game: a plugin does not look at browsers, chats and the like")); }
    }
    let mut lines = 0;
    for list in m.data.iter().map(|d| &d.list).collect::<BTreeSet<_>>() {
        let b = file(list).ok_or(format!("[[data]]: \"{list}\" has to be in the package: what is fetched can be read there before"))?;
        lines += b.split(|c| *c == b'\n').filter(|l| !l.trim_ascii().is_empty()).count();
        if lines > LINES { return Err(format!("[[data]]: more than {LINES} files")); }
    }
    Ok(())
}
/// Windows in which people read, write and talk. Never complete: what a plugin looks at is also shown to the player before it comes in.
pub(crate) fn private<'a>(class: &'a str, titles: &'a [String]) -> Option<&'a str> {
    const CLASSES: &[&str] = &["chrome_widgetwin_", "mozilla", "ieframe", "applicationframewindow", "windows.ui.core.corewindow", "wechat", "weixin", "wxwork", "wework", "txguifoundation", "dingtalk", "standardframe", "lark",
        "cabinetwclass", "explorewclass", "progman", "workerw", "shell_traywnd", "consolewindowclass", "cascadia_hosting", "mintty", "putty", "notepad", "opusapp", "xlmain", "pptframeclass", "rctrl_renwnd32", "#32770", "tscshellcontainerclass"];
    // Many programs, and emulators too, have a class that says nothing: those go by their title.
    const TITLES: &[&str] = &["微信", "wechat", "weixin", "企业微信", "wecom", "qq", "tim", "钉钉", "dingtalk", "飞书", "feishu", "lark", "telegram", "telegramdesktop", "whatsapp", "discord", "slack", "skype", "teams", "microsoftteams", "zoom", "腾讯会议", "支付宝", "alipay", "outlook", "steam"];
    let c = class.trim().to_lowercase();
    if CLASSES.iter().any(|p| c.starts_with(p)) { return Some(class); }
    titles.iter().find(|t| TITLES.contains(&t.split_whitespace().collect::<String>().to_lowercase().as_str())).map(String::as_str)
}
/// The names of our plugins and of their parts: nobody else may use them, or he could stand in for them.
#[derive(Clone, Debug, Default)]
pub struct Taken { pub plugins: BTreeSet<String> }
impl Taken {
    /// What the shop's list has.
    pub fn listed(i: &crate::shop::Index) -> Taken {
        let by = i.games.iter().flat_map(|g| g.by.iter().chain(g.plugins.iter().chain(&g.packs).map(|o| &o.id)));
        Taken { plugins: i.plugins.iter().map(|p| &p.id).chain(by).cloned().collect() }
    }
    /// `games`: as in shop/games.toml.
    pub fn of(games: &serde_json::Value) -> Taken {
        let mut t = Taken::default();
        for g in games.as_array().into_iter().flatten() {
            t.plugins.extend(g["by"].as_str().into_iter().chain(["plugins", "packs"].iter().flat_map(|k| g[*k].as_array().into_iter().flatten()).filter_map(|p| p["id"].as_str())).map(String::from));
        }
        t
    }
    pub fn allows(&self, m: &Manifest) -> Result<(), Bad> {
        if self.plugins.contains(&m.id) { return Err(Bad { say: "这个插件用了官方插件的名字", why: format!("the id \"{}\" is that of an official plugin", m.id) }); }
        Ok(())
    }
}

/// Those that turn or hide the letters around them, so that a name reads like another.
fn hidden(c: char) -> bool { c.is_control() || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}') }

/// What somebody wants to know before a plugin comes in, and what makes him look again when a new version has it otherwise.
#[derive(Clone, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Deeds {
    /// Pressed while the plugin is awake; the game does not get them.
    pub keys: Vec<(String, String)>,
    /// From where it fetches.
    pub from: Vec<String>,
    pub reads: Vec<String>, pub gives: Vec<String>,
    /// Its game, and the titles of the window that it looks at.
    pub game: Option<(String, Vec<String>)>,
    /// The screens and games it is there for; none: all.
    pub awake: Vec<String>,
}
impl Deeds {
    pub fn of(w: &Whole) -> Deeds {
        let all = || w.manifests();
        // Of what goes between its own parts the player has nothing.
        let given: BTreeSet<&String> = all().flat_map(|m| &m.gives).collect();
        let sorted = |all: Vec<String>| all.into_iter().collect::<BTreeSet<_>>().into_iter().take(ITEMS).collect::<Vec<_>>();
        Deeds {
            keys: all().flat_map(|m| &m.key).map(|k| (k.name.clone(), k.default.clone())).collect(), from: sorted(all().flat_map(|m| &m.data).flat_map(|d| d.from.all()).map(|f| f.trim_end_matches('/').to_string()).collect()),
            reads: sorted(all().flat_map(|m| m.reads()).filter(|f| !given.contains(f)).cloned().collect()), gives: sorted(given.iter().map(|g| g.to_string()).collect()), // Until 0.3.6 one could be without.
            game: w.games().next().map(|g| (g.id.clone(), g.window.title.clone())), awake: sorted(all().flat_map(|m| m.awake_on.iter().flatten()).cloned().collect()),
        }
    }
    /// What this one has that the player has not agreed to with the one before.
    pub fn new_to(&self, old: &Deeds) -> Deeds {
        let more = |new: &[String], old: &[String]| new.iter().filter(|n| !old.contains(n)).cloned().collect();
        Deeds {
            keys: self.keys.iter().filter(|k| old.keys.iter().all(|o| o.1 != k.1)).cloned().collect(), from: more(&self.from, &old.from), reads: more(&self.reads, &old.reads), gives: more(&self.gives, &old.gives),
            game: self.game.clone().filter(|g| old.game.as_ref() != Some(g)), awake: more(&self.awake, &old.awake),
        }
    }
    pub fn is_empty(&self) -> bool { *self == Deeds::default() }
}
/// Whose an address is, for the player: the server, and where many share one, the part that is this one's.
pub fn whose(address: &str) -> String {
    let rest = address.trim_start_matches("https://").trim_end_matches('/');
    let mut p = rest.split('/');
    let host = p.next().unwrap_or_default();
    let more: Vec<&str> = match host {
        "github.com" | "raw.githubusercontent.com" | "gitee.com" | "gitlab.com" => p.take(2).collect(),
        h if h.ends_with("jsdelivr.net") => p.take(3).collect(),
        _ => vec![],
    };
    std::iter::once(host).chain(more).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "id = \"mine\"\nname = \"我的\"\nversion = \"1.0.0\"\ninterface = \"0.3\"\n";
    const GAME: &str = "[game]\nid = \"g\"\nwindow = { class = \"G\", title = [\"G\"] }\n";
    fn some(more: &str) -> Files { [("plugin.toml", format!("{TOML}{more}\n{GAME}").into_bytes()), ("plugin.wasm", b"\0asm\x0d\0\x01\0".to_vec()), ("looks/a.png", vec![7; 1000])].map(|(n, b)| (n.to_string(), b)).into() }
    fn why(all: &Files) -> String { check(all, For::Player).unwrap_err().why }
    fn with(name: &str) -> Vec<u8> { let mut z = crate::journal::Zip::default(); z.add(name, b"x").unwrap(); z.end() }

    #[test]
    fn packed_and_unpacked() {
        let all = some("");
        let zip = pack(&all).unwrap();
        assert!(open(&zip).unwrap() == all && pack(&all).unwrap() == zip);
        assert_eq!(check(&all, For::Developer).unwrap().is.id, "mine");
        // Made by another program: with folders of their own, times, and a comment at the end.
        for made in [&include_bytes!("package/python.zip")[..], include_bytes!("package/windows.zip")] { assert_eq!(open(made).unwrap(), [("looks/a.txt".to_string(), b"look ".repeat(40)), ("plugin.toml".into(), b"id = \"mine\"\n".to_vec())].into()); }
    }
    #[test]
    fn no_file_leaves_its_folder() {
        for n in ["../a.png", "/a.png", "C:/a.png", "a\\..\\b.png", "a/../b.png", "a//b.png", "nul.png", "looks/COM1.txt", "a.png.", "a .png /x.png", "looks./a.png", "a\u{7}.png", "a?.png"] { assert!(open(&with(n)).unwrap_err().why.contains("not a name"), "{n}"); }
        for n in ["run.exe", "a.dll", "a.js", "a.lnk", "a.png.bat", "noending", "other.wasm", "a/b/plugin.wasm", "a.zip", "x.ttf"] { assert!(open(&with(n)).unwrap_err().why.contains("no use"), "{n}"); }
        for n in ["LICENSE", "LICENSE.md", "NOTICE.txt", "图/一.PNG", "a.b.json"] { assert!(open(&with(n)).is_ok(), "{n}"); }
        let mut z = crate::journal::Zip::default();
        z.add("a.png", b"x").unwrap();
        z.add("A.png", b"y").unwrap();
        assert!(open(&z.end()).unwrap_err().why.contains("case"));
    }
    #[test]
    fn one_that_is_broken_or_lies_is_refused() {
        let zip = pack(&some("")).unwrap();
        for n in 0..zip.len() { assert!(open(&zip[..n]).is_err()); }
        // Any byte wrong: refused, or what is read is the same.
        for i in 0..zip.len() { let mut z = zip.clone(); z[i] ^= 0x55; if let Ok(all) = open(&z) { assert!(all == some("") || all.len() != 3 || all.keys().ne(some("").keys()), "byte {i}"); } }
        assert_eq!(open(&vec![0; MOST + 1]).unwrap_err().say, "这个插件包太大");
        // Few bytes that become many, whether it says so or not.
        let mut z = crate::journal::Zip::default();
        for i in 0..3 { z.add(&format!("{i}.bin"), &vec![0; WHOLE / 2]).unwrap(); }
        let z = z.end();
        assert!(z.len() < MOST && open(&z).unwrap_err().why.contains("unpacked"));
        let mut z = crate::journal::Zip::default();
        z.add("a.bin", &vec![0; 100_000]).unwrap();
        let mut z = z.end();
        let list = z.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        z[list + 24..list + 28].copy_from_slice(&10u32.to_le_bytes());
        assert!(open(&z).unwrap_err().why.contains("damaged"));
    }
    #[test]
    fn one_file_of_a_zip_that_is_no_plugins() {
        let mut z = crate::journal::Zip::default();
        for (n, b) in [("Buoy/", &b""[..]), ("Buoy/buoy.exe", b"right"), ("other/buoy.exe", b"wrong"), ("Buoy/not-buoy.exe", b"x"), ("../evil.dll", b"x")] { z.add(n, b).unwrap(); }
        let zip = z.end();
        assert_eq!(one(&zip, "buoy.exe", 100, |b| b == b"right").unwrap(), b"right");
        for (name, most, says) in [("none.exe", 100, "no none.exe"), ("buoy.exe", 4, "unpacked"), ("not-buoy.exe", 100, "another")] { assert!(one(&zip, name, most, |b| b == b"right").unwrap_err().contains(says), "{says}"); }
        for n in 0..zip.len() { assert!(one(&zip[..n], "buoy.exe", 100, |_| true).is_err()); }
    }
    #[test]
    fn what_has_to_be_there() {
        for n in ["plugin.toml", "plugin.wasm"] { let mut a = some(""); a.remove(n); assert!(why(&a).contains(n)); }
        let mut a = some("");
        a.insert("looks/plugin.wasm".into(), a["plugin.wasm"].clone());
        assert!(why(&a).contains("not one of its `parts`"));
        let mut a = some("");
        a.insert("plugin.wasm".into(), b"\0asm\x01\0\0\0".to_vec());
        assert!(why(&a).contains("buoy-dev build"));
        assert!(why(&some("[[screen]]\ngame = \"g\"\nid = \"s\"\nlooks = [{ at = [\"top\", 0.0, 0.0, 0.1, 0.1], file = \"b.png\", score = 0.8 }]")).contains("b.png"));
        let next = { let v = contract::version(); format!("{}.{}.{}", v.0, v.1, v.2 + 1) };
        let mut a = some("");
        a.insert("plugin.toml".into(), (TOML.replace("0.3", &next) + GAME).into_bytes());
        assert_eq!(check(&a, For::Player).unwrap_err().say, EARLY);
        for (bad, says) in [("我的", "\"浮标\u{202e}\""), ("我的", "\"\""), ("我的", "\"一二三四五六七八九十一二三四五六七八九十一\"")] { let mut a = some(""); a.insert("plugin.toml".into(), (TOML.replace(&format!("\"{bad}\""), says) + GAME).into_bytes()); assert!(why(&a).contains("`name`"), "{says}"); }
    }
    /// What stands under a setting is read by the player as its name is, whichever part has the words.
    #[test]
    fn the_lines_under_settings_can_be_seen() {
        let of = |line: &str, phone: &str, more: &str| some(&format!("{more}[[setting]]\nid = \"s\"\nname = \"开关\"\ndefault = true\nline = \"{line}\"\nline-phone = \"{phone}\"\n"));
        assert!(check(&of("短短一行", "", "lines = { t = \"\" }\n"), For::Player).is_ok(), "no words are words too");
        let long = "长".repeat(LINE + 1);
        for (what, all) in [("`line`", of("好\u{202e}坏", "", "")), ("`line-phone`", of("", "好\u{200b}", "")), ("`lines`", of("", "", "lines = { t = \"好\u{202e}\" }\n")), ("`lines-phone`", of("", "", "lines-phone = { t = \"好\u{202e}\" }\n")), ("`line`", of(&long, "", "")), ("`lines`", of("", "", &format!("lines = {{ t = \"{long}\" }}\n")))] {
            assert!(why(&all).contains(what), "{what}: {}", why(&all));
        }
    }
    #[test]
    fn its_picture() {
        let of = |w: u32, h: u32| crate::picture::Image { w, h, rgba: vec![90; (w * h * 4) as usize] }.png().unwrap();
        let with = |all: &[(&str, Vec<u8>)]| { let mut f = some(""); f.extend(all.iter().map(|(n, b)| (n.to_string(), b.clone()))); check(&f, For::Player).map(|_| ()).map_err(|e| e.why) };
        assert_eq!(with(&[("cover.png", of(1050, 450))]), Ok(()));
        for (bad, says) in [(vec![("cover.png", of(600, 600))], "600 x 600"), (vec![("cover.png", of(210, 90))], "210 x 90"), (vec![("cover.jpg", b"\xff\xd8x".to_vec())], "cover.jpg"), (vec![("cover.webp", vec![0; COVER + 1])], "at most 500"), (vec![("cover.png", of(1050, 450)), ("cover.jpg", vec![])], "one is enough")] { assert!(with(&bad).unwrap_err().contains(says), "{says}"); }
    }
    #[test]
    fn what_is_new_in_a_version() {
        let m = |more: &str| Whole::read(For::Player, |_| Ok(format!("{TOML}{more}\n{GAME}"))).unwrap();
        let key = |k: &str| format!("[[key]]\nid = \"k\"\nname = \"键\"\ndefault = \"{k}\"\n");
        let data = |from: &str| format!("[[data]]\nid = \"d\"\nfrom = \"{from}\"\nlist = \"a.txt\"\n");
        let old = Deeds::of(&m(&(key("Alt+C") + &data("https://example.org/a/"))));
        assert!(Deeds::of(&m(&(key("Alt+C") + &data("https://example.org/a")))).new_to(&old).is_empty() && Deeds::of(&m("")).new_to(&old).is_empty());
        let new = Deeds::of(&m(&(key("Alt+D") + &data("https://example.org/b")))).new_to(&old);
        assert_eq!((new.keys, new.from), (vec![("键".to_string(), "Alt+D".to_string())], vec!["https://example.org/b".to_string()]));
    }
    #[test]
    fn whose_an_address_is() {
        for (a, w) in [("https://example.org/x/y", "example.org"), ("https://cdn.jsdelivr.net/gh/who/what@1/x", "cdn.jsdelivr.net/gh/who/what@1"), ("https://raw.githubusercontent.com/who/what/main/x", "raw.githubusercontent.com/who/what"), ("https://a.pages.dev", "a.pages.dev")] { assert_eq!(whose(a), w); }
    }
    #[test]
    fn a_plugin_of_several_parts() {
        const GAME: &str = "gives = [\"position@1\"]\n[game]\nid = \"g\"\nwindow = { class = \"G\", title = [\"G\"] }";
        let toml = |id: &str, more: &str| format!("id = \"{id}\"\nname = \"x\"\nversion = \"1.0\"\ninterface = \"0.3\"\n{more}\n");
        let read = |all: &[(&str, String)]| Whole::read(For::Player, |n| all.iter().find(|a| a.0 == n).map(|a| a.1.clone()).ok_or(format!("no {n}")));
        let both = [("plugin.toml", toml("g-collect", "parts = [\"g\", \"collect\"]")), ("g/plugin.toml", toml("g", GAME)), ("collect/plugin.toml", toml("collect", "needs = [\"position@1\"]"))];
        let w = read(&both).unwrap();
        assert_eq!((w.is.id.as_str(), w.game().id.as_str(), w.parts.len(), w.part("collect").is_some()), ("g-collect", "g", 2, true));
        assert_eq!(w.folders(Path::new("a")).collect::<Vec<_>>(), [Path::new("a/g"), Path::new("a/collect")]);
        let head = Whole::head("g-collect", "x", "1.0", &w.manifests().collect::<Vec<_>>());
        assert_eq!((Manifest::read(&head, For::Player).unwrap().parts, w.files().len()), (vec!["g".to_string(), "collect".to_string()], 5));
        // One that is its only part.
        assert_eq!(read(&[("plugin.toml", toml("g", GAME))]).unwrap().folders(Path::new("a")).collect::<Vec<_>>(), [Path::new("a")]);
        // One that would need another plugin, or no game, or says both.
        let with = |i: usize, to: String| { let mut b = both.clone(); b[i].1 = to; read(&b).unwrap_err() };
        for (why, says) in [(read(&[("plugin.toml", toml("c", ""))]).unwrap_err(), "no [game]"), (with(2, toml("collect", "needs = [\"places@1\"]")), "nothing in this plugin gives"), (with(2, toml("collect", GAME)), "more than one part"),
            (with(2, toml("other", "")), "called as it is"), (with(2, toml("collect", "parts = [\"g\"]")), "has no `parts`"), (with(0, toml("g-collect", "parts = [\"g\", \"g\"]")), "two parts"),
            (with(0, toml("g-collect", "parts = [\"g\"]\nneeds = [\"position@1\"]")), "says only what it is"), (with(0, toml("g-collect", "parts = [\"..\"]")), "letters a to z"), (read(&both[..2]).unwrap_err(), "no collect/plugin.toml")] { assert!(why.contains(says), "{why} / {says}"); }
    }
}
