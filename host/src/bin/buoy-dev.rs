//! For authors of plugins: begin one, build it, and try it on a recording of the game.

use buoy::draw::{paint::Painter, sample, skin::Skin};
use buoy::files::{Answer, Net, Part};
use buoy::net::Https;
use buoy::host::{Host, Source};
use buoy::hub::{Game, Options, Stage};
use buoy::origins::{Origin, Origins, Via};
use buoy::live::{self, Sight, screen::Screen, show, stage};
use buoy::picture::Picture;
use buoy::recording::Recording;
use buoy::words::For;
use buoy::{community, contract, make, manifest, package, picture, seal, stock, words};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const HELP: &str = "\
buoy-dev new <folder>
    Begins a plugin there, with all it needs and what makes a release of it on GitHub. The folder's name becomes its id.
buoy-dev build <folder>
    Makes plugin.wasm. Needs Rust with the target wasm32-unknown-unknown.
buoy-dev renew <plugin folder>
    Puts the library and the interface of this buoy-dev into the plugin's folder `buoy`, and lets GitHub use this buoy-dev too.
buoy-dev zip <plugin folder> [--tag <tag>]
    Builds the plugin, checks it and makes buoy-plugin.zip beside its plugin.toml, for players: all that is in the folder but src,
    target, buoy, dev, Cargo.*, texts such as README.md and what begins with a dot. --tag: it has to be v and the plugin's version.
buoy-dev check <buoy-plugin.zip> [--json [<old.json>]]
    The same checks for a finished package, as the program makes them, and what it does: its keys, from where it fetches, which facts
    it reads and gives. --json: for a script; with what it said of an earlier version also what is `new`, or null.
buoy-dev community <folder> <secret>
    For the maintainer: makes and seals index.json of the repository buoy-plugins.
buoy-dev record <title of the game's window> <folder> [--for <seconds>] [--every <ms>]
    Pictures of the window, twice a second for half a minute, for `run`. They stay in the folder.
buoy-dev pack <folder> [<plugin>...]
    Builds these and puts them there with the program, laid together as shop/games.toml says, ready to be started. What is kept in the
    folder stays.
buoy-dev window <recording, or `screen` for the games themselves> <folder> [--shop <shop> | --mirror <zip>] [--community <list> --key <public half>] [--github <folder>] [--feedback <address>] [--commons <address> --seal <public half> [--list <index.json>]] [--server <address>]
    Opens the program's window on a folder made with `pack`, with a recording in place of the game. Nothing is drawn over it.
    --shop            the shop as `stock` has made it in a folder, not the one on the network
    --mirror          the zip of a release, in place of Mirror 酱 and as a new program, 99.0, on a list with nothing else. Any key is good
                      there, but 7001 to 8009 are answered with that fault, `off` with no connection, and with `bad` another file comes.
                      Renewed it lies in <folder>/renewed and begins
    --community       plugins by others as `community` has made it in a folder, and the half of its key that `key` has printed
    --github          a folder in place of GitHub: the package of a release lies in <owner>/<name>/<tag>/buoy-plugin.zip, the newest is the last
    --feedback        http://127.0.0.1:<port>/…, where what is sent with 反馈 goes, and not to us
    --commons         http://127.0.0.1:<port>/commons of `node online/trial.mjs`, and what public.txt in its folder says, for signs and all else that players put down for each other
buoy-dev key <file>
    Makes the key that seals the shop's list, and prints the half that belongs into src/shop.key. Whoever has the file can give every
    player a program: it goes nowhere, and without it no list can be sealed again.
buoy-dev stock <games.toml> <folder> <shop> <key file>
    Puts the program and the plugins of a folder made with `pack` into the shop, with a list that has the next number. The shop's
    commit needs that number as its tag: s1, s2, …
buoy-dev picture <recording> <second> <file.png> [<corner> <x> <y> <w> <h>] [--grid <corner>]
    The game's picture at that second, or the part of it at an area as in plugin.toml, such as: top-right -0.1 0.02 0.08 0.08
    --grid draws lines with their distances from a corner, for reading off an area.
    A recording may hold one part of the picture more often than the rest: this tells which, and from which second each is. Just
    after a change the two may not belong together, and an area watched across the edge between them changes all the time.
buoy-dev skin <recording> <second> <file.png> [<skin.toml>]
    One of everything that can be drawn, on that picture of the game, in the look of this file.
buoy-dev run <recording> <plugin folder>... [options]
    Builds the plugins and plays the recording to them, faster than it was. The same run gives the same. A moment
    from a player's log is such a recording too, with its play.txt for --play. One picture of the
    game, as PNG, JPEG or WebP, does as a recording that stands still.
    At the end: what is on the screen, how each plugin did, which screens were open when, and what is wrong.
    A folder with plugin.wasm but without Cargo.toml is a finished plugin and used as it is.
    All seconds are those of the recording, wherever a run begins.
    --from <second>   begins there
    --for <seconds>   ends after so long
    --still           the picture stays the one from the beginning, for a screen that the recording has only for a moment
    --picture <second> <file.png>
                      the game's picture then, with everything drawn on it as the player would see it; may be given several times
    --trace           every event a plugin gets (>), every call it makes, and what is wrong (!)
    --play <file>     what else happens; a line for each, in the order of time:
                          3.5 key <plugin> <id>
                          4 page <plugin> <id> <value>
                          0 setting <plugin> <id> <value>      one from before the beginning holds when the plugin starts
                          4 screen <game:screen> open          or closed; it stays so until: seen, as the picture shows it
                          4 fact position@1 {\"chart\": …}      or gone; from then on the plugin that gives it is not listened to
                          4 game covered                       or gone, or front: as in the recording
                          0 said <place> <name> <words>        a player says that of a place, after what was said before: for a panel with `said`
                          4 put <file.png> <corner> <x> <y> <w> <h>      a picture of yours over that area of the game's; put gone: none any more
    --phone           the recording is of a phone: the game's interface may keep away from its sides
    --size <w>x<h>    the game's picture as large as that; one made larger is a little blurred
    --state <folder>  keeps what the plugins store, and settings; without it they begin with nothing each time
    --fetch           gets from the network what the plugins name under [[data]]; with --state it is kept, and fetched only once
    --window          plays in real time in a small window, with the drawings on it as over the game: arrows turn, maps slide
    --watch           plays in real time, over and over, and loads a plugin again when its source changes
buoy-dev replay <run> [<plugin folder>] [--state <the plugin's folder in data/plugins>]
    Goes through a run of the log again, data/logs/<run> or what 反馈 has brought of one: puts the player where he was, presses what
    he pressed, and says where the plugin that leads would now lead him elsewhere, and why then and now. Without a folder it is the
    plugin in plugins/ that led then. The places come from the game's folder, for a run of one's own the one beside the logs.
buoy-dev live <plugin folder>... [--state <folder>] [--for <seconds>] [--every <ms>] [--fetch] [--trace] [--watch]
    Runs the plugins over the game itself, whose window the game's plugin names. Alt+Shift+M: panels can be moved with the mouse,
    the wheel makes them larger, with Shift fainter, the right button puts them back; once more ends it.
    --every           the clock of the captures; 100 without it
The rules for plugins are in the folder interface: overlay.wit, names.md, plugin.toml.";

type Res<T> = Result<T, String>;

fn pack(to: &Path, plugins: &[&str]) -> Result<(), String> {
    let parts = to.join(stock::PARTS);
    let _ = std::fs::remove_dir_all(&parts);
    for p in plugins {
        let p = Path::new(p);
        make::build(p)?;
        let id = manifest_of(p)?.id;
        for (n, b) in package::gather(p)? { buoy::files::put(&parts.join(&id).join(n), &b)?; }
    }
    if !plugins.is_empty() {
        for (folder, w) in stock::compose(GAMES, &parts, &to.join("plugins"))? {
            // The program takes for ours only what it knows to be so.
            let mut o = Origins::read(&to.join("data"));
            let print = o.print(&folder, &w)?;
            o.put(&w.is.id, Origin { from: Via::Ours, print, ..Origin::default() })?;
        }
    }
    let program = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("buoy.exe");
    std::fs::copy(&program, to.join("buoy.exe")).map_err(|e| format!("{}: {e}", to.display()))?;
    println!("{} --home {}", to.join("buoy.exe").display(), to.display());
    Ok(())
}
/// What the shop has.
const GAMES: &str = include_str!("../../../shop/games.toml");

fn key(file: &Path) -> Result<(), String> {
    if file.exists() { return Err(format!("{} is already there", file.display())); }
    let k = seal::new()?;
    buoy::files::put(file, seal::hex(&k).as_bytes())?;
    println!("{}", seal::hex(&k[..64]));
    Ok(())
}

/// What is in folders here and a place on this PC for what is sent, if they are given; everything else from the network.
#[derive(Clone, Default)]
struct Instead { mirror: Option<Arc<StandIn>>, shop: Option<PathBuf>, community: Option<PathBuf>, github: Option<PathBuf>, /// A server on this PC that is asked for everything, https://host/x as /host/x there.
    server: Option<String>, commons: Option<String>, /// The list that names that place.
    named: Option<Arc<Vec<u8>>> }
struct Near(Https, Instead, Option<(Https, String)>);
/// Where the program asks for what players put down for each other.
const COMMONS: &str = "https://online.test/commons";
impl Near {
    /// A package on the GitHub in a folder: where it is, if `url` is there. Everything else on GitHub is not there.
    fn on_github(&self, url: &str) -> Option<Result<(u16, Option<String>), String>> {
        let all = self.1.github.as_ref()?;
        let p: Vec<&str> = url.strip_prefix("https://github.com/")?.split('/').collect();
        let [owner, name, ref rest @ ..] = p[..] else { return Some(Ok((404, None))) };
        let tags = std::fs::read_dir(all.join(owner).join(name)).ok().map(|d| d.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).max());
        Some(Ok(match (rest, tags) {
            (_, None) => (404, None),
            ([], _) => (200, None),
            (["releases", "latest", "download", file], Some(Some(tag))) => (302, Some(format!("https://github.com/{owner}/{name}/releases/download/{tag}/{file}"))),
            (["releases", "download", tag, file], _) if all.join(owner).join(name).join(tag).join(file).is_file() => (302, Some(format!("https://release-assets.githubusercontent.com/{owner}/{name}/{tag}/{file}"))),
            _ => (404, None),
        }))
    }
}
impl Near {
    /// Trying out puts nothing down where all can see it.
    fn commons(&self, url: &str) -> Result<Option<String>, String> { match (url.strip_prefix(COMMONS), &self.1.commons) { (None, _) => Ok(None), (Some(rest), Some(to)) => Ok(Some(format!("{to}{rest}"))), _ => Err("not while trying out".into()) } }
}
impl Near {
    /// What is here in place of `url`.
    fn here(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Option<Vec<u8>>, String> {
        if let ("https://online.test/list", Some(l)) = (url, &self.1.named) { return Ok(Some(l.to_vec())); }
        if let Some(at) = self.commons(url)? { return Https::here()?.get(&at, so_far).map(Some); }
        if let Some(b) = self.1.mirror.as_ref().and_then(|m| m.free(url, so_far)) { return b.map(Some); }
        if let Some(s) = &self.1.server { return Https::here()?.get(&format!("{s}/{}", url.trim_start_matches("https://")), so_far).map(Some); }
        let below = |repo: &str| url.split_once(repo).and_then(|t| t.1.trim_start_matches(['@', '/']).split_once('/')).map(|t| t.1);
        let all = [(&self.1.shop, buoy::shop::name(url)), (&self.1.community, below("aircoding-inp/buoy-plugins")), (&self.1.github, url.strip_prefix("https://release-assets.githubusercontent.com/"))];
        let Some((folder, name)) = all.iter().find_map(|(f, n)| f.as_ref().zip(*n)) else { return Ok(None) };
        let b = std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))?;
        // Slow enough to be seen.
        for i in 1..=10 { std::thread::sleep(Duration::from_millis(40)); so_far(b.len() as u64 * i / 10); }
        Ok(Some(b))
    }
}
impl Net for Near {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { match self.here(url, so_far)? { Some(b) => Ok(b), None => self.0.get(url, so_far) } }
    fn rest(&self, url: &str, have: &mut Part, patient: bool, goes: &mut dyn FnMut(&Part) -> bool) -> Result<(), String> {
        match self.here(url, &mut |_| ())? { Some(bytes) => { *have = Part { bytes, of: None }; Ok(()) } None => self.0.rest(url, have, patient, goes) }
    }
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { match if body.is_none() { self.here(url, &mut |_| ())? } else { None } { Some(b) => Ok(b), None => self.0.named(url, body) } }
    fn costly(&self) -> bool { self.0.costly() }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.0.post(url, body) }
    fn any(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Answer, String> { match &self.1.mirror { Some(m) => m.paid(url, so_far), None => self.0.any(url, so_far) } }
    fn tell(&self, url: &str, body: &str) -> Result<Answer, String> { match self.commons(url)? { Some(at) => Https::here()?.tell(&at, body), None => self.0.tell(url, body) } }
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { self.on_github(url).unwrap_or_else(|| self.0.lead(url)) }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> { match &self.2 { Some((here, to)) => here.send(to, zip, ticket, so_far), None => self.0.send(url, zip, ticket, so_far) } }
}

/// Mirror 酱 as the page can meet it, and a list with this program as a new one, which the free line has too.
struct StandIn { zip: Vec<u8>, exe: Vec<u8>, list: Vec<u8> }
const NEW: &str = "99.0";
impl StandIn {
    fn new(zip: &Path) -> Result<(StandIn, buoy::shop::Address), String> {
        let zip = std::fs::read(zip).map_err(|e| format!("{}: {e}", zip.display()))?;
        let exe = package::one(&zip, "buoy.exe", 256 << 20, |_| true)?;
        let key = seal::new()?;
        let list = buoy::shop::Index::sealed(&serde_json::json!({ "serial": 1, "notes": [{ "program": NEW, "title": "地图自己画，路线自己排", "date": "2026-12-30", "text": ["地图自己画，路线自己排"] }], "program": { "version": NEW, "from": ["https://mirror.test"], "files": [{ "name": "buoy.exe", "at": "buoy.exe", "size": zip.len(), "sha256": package::print(&exe) }] } }), &key)?;
        Ok((StandIn { zip, exe, list }, buoy::shop::Address { urls: vec!["https://mirror.test/{}/list".into()], branch: "main", key: key[..64].try_into().map_err(|_| "no key")? }))
    }
    /// Slow enough to be seen.
    fn slowly(b: &[u8], so_far: &mut dyn FnMut(u64)) -> Vec<u8> { for i in 1..=20 { std::thread::sleep(Duration::from_millis(100)); so_far(b.len() as u64 * i / 20); } b.to_vec() }
    fn free(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Option<Result<Vec<u8>, String>> {
        Some(match url.strip_prefix("https://mirror.test/")? { "main/list" => Ok(self.list.clone()), "buoy.exe" => Ok(Self::slowly(&self.exe, so_far)), _ => Err("404".into()) })
    }
    /// The key says what is answered: a code of theirs, `off` for no connection, `bad` for another file; any other is good.
    fn paid(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Answer, String> {
        std::thread::sleep(Duration::from_millis(600));
        let say = |status, body: Vec<u8>| Ok(Answer { status, to: None, body });
        match url { "https://mirror.test/zip" => return say(200, Self::slowly(&self.zip, so_far)), "https://mirror.test/bad" => return say(200, Self::slowly(&self.zip[..100], so_far)), _ => {} }
        let key = url.split("&cdk=").nth(1).and_then(|k| k.split('&').next()).unwrap_or_default();
        if key == "off" { return Err("no connection to the server".into()); }
        if let Some(code) = key.parse::<u32>().ok().filter(|c| (7001..=8009).contains(c)) { return say(if code == 8001 { 404 } else { 403 }, format!("{{\"code\":{code}}}").into_bytes()); }
        let until = buoy::program::now_ms() / 1000 + 30 * 86400;
        say(200, serde_json::json!({ "code": 0, "data": { "version_name": format!("v{NEW}"), "url": if key == "bad" { "https://mirror.test/bad" } else { "https://mirror.test/zip" }, "filesize": self.zip.len(), "cdk_expired_time": until } }).to_string().into_bytes())
    }
}

fn window(recording: PathBuf, home: PathBuf, more: &[&str]) -> Result<(), String> {
    let real = recording == Path::new("screen");
    let open = move || Played::new(&recording, 0, None, Changes { game: vec![], put: vec![], size: None, still: None });
    if !real { open()?; }
    let (mut instead, mut feedback, mut half, mut shop, mut seals, mut list) = (Instead::default(), None, None, None, None, None);
    for m in more.chunks(2) { match m {
        ["--mirror", s] => { let (m, at) = StandIn::new(Path::new(s))?; (instead.mirror, shop) = (Some(Arc::new(m)), Some(at)); } ["--shop", s] => instead.shop = Some(s.into()), ["--community", s] => instead.community = Some(s.into()), ["--github", s] => instead.github = Some(s.into()),
        ["--server", a] => instead.server = Some(a.to_string()), ["--key", k] => half = Some(*k), ["--feedback", a] => feedback = Some(a.to_string()), ["--commons", a] => instead.commons = Some(a.to_string()), ["--list", f] => list = Some(*f), ["--seal", k] => seals = Some(*k), _ => return Err(format!("what is {}?", m.join(" "))),
    } }
    if let Some(k) = seals {
        let key = seal::new()?;
        // What else stands in a list, if he gives one: below its seal it is as it was sent.
        let mut all: serde_json::Value = match list { Some(f) => { let t = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?; serde_json::from_str(t.split_once('\n').map_or("", |t| t.1)).map_err(|e| format!("{f}: {e}"))? } None => serde_json::json!({ "serial": 1 }) };
        (all["commons"], all["commons_key"]) = (serde_json::json!(COMMONS), serde_json::json!(k));
        instead.named = Some(Arc::new(buoy::shop::Index::sealed(&all, &key)?));
        shop = Some(buoy::shop::Address { urls: vec!["https://online.test/list".into()], branch: "main", key: key[..64].try_into().map_err(|_| "no key")? });
    }
    let community = match half { Some(k) => Some(community::at(k).ok_or("--key: 128 hexadecimal digits, as `key` prints them")?), None => community::ours() };
    let renews = instead.mirror.is_some();
    let net = move || -> Result<Box<dyn buoy::files::Net>, String> { let to = feedback.clone().map(|a| Https::here().map(|h| (h, a))).transpose()?; Ok(Box::new(Near(Https::new()?, instead.clone(), to))) };
    // Its own folder: what was packed stays as it is.
    let program = if renews { let p = home.join("renewed"); std::fs::create_dir_all(&p).map_err(|e| e.to_string())?; Some(p) } else { None };
    if real { return buoy::window::start(home, program, shop, community, net, |w, sight| Box::new(Screen::new(vec![w.clone()], sight)), live::screen::there, live::screen::front, true); }
    buoy::window::start(home, program, shop, community, net, move |_, _| Box::new(open().expect("it was there a moment ago")), |all| vec![true; all.len()], |_| None, false)
}

fn main() -> std::process::ExitCode {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let r = match all.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["new", folder] => new(Path::new(folder)),
        ["build", folder] => make::build(Path::new(folder)).map(|p| println!("{}", p.display())),
        ["renew", folder] => make::renew(Path::new(folder)).map(|()| println!("made for interface {}", contract::version_text())),
        ["zip", folder] => zip(Path::new(folder), None),
        ["zip", folder, "--tag", tag] => zip(Path::new(folder), Some(tag)),
        ["check", file] => check(Path::new(file), false, None),
        ["check", file, "--json"] => check(Path::new(file), true, None),
        ["check", file, "--json", old] => check(Path::new(file), true, Some(Path::new(old))),
        ["community", folder, secret] => community::fill(Path::new(folder), &ours(), Path::new(secret)).map(|n| println!("list {n}")),
        ["record", title, folder, ref rest @ ..] => record(title, Path::new(folder), rest),
        ["pack", folder, ref plugins @ ..] => pack(Path::new(folder), plugins),
        ["window", recording, home, ref more @ ..] => window(PathBuf::from(recording), home.into(), more),
        ["key", file] => key(Path::new(file)),
        ["stock", list, built, shop, key] => stock::fill(Path::new(list), Path::new(built), Path::new(shop), Path::new(key)).map(|n| println!("s{n}")),
        ["picture", recording, second, file, ref area @ .., "--grid", corner] => save(recording, second, file, area, Some(corner)),
        ["picture", recording, second, file, ref area @ ..] => save(recording, second, file, area, None),
        ["skin", recording, second, file, ref own @ ..] if own.len() < 2 => skin(recording, second, file, own.first().copied()),
        ["run", recording, ref rest @ ..] => run(Path::new(recording), rest),
        ["replay", run, ref rest @ ..] => again(Path::new(run), rest),
        ["live", ref rest @ ..] => real(rest),
        _ => Err(HELP.into()),
    };
    match r { Ok(()) => 0.into(), Err(e) => { eprintln!("{e}"); 1.into() } }
}

fn new(folder: &Path) -> Res<()> {
    let id = folder.file_name().and_then(|n| n.to_str()).ok_or("the folder needs a name")?;
    if folder.exists() { return Err(format!("{} is already there", folder.display())); }
    make::begin(folder, id)?;
    println!("{}: write src/lib.rs and plugin.toml\nrules: {}", folder.display(), folder.join("buoy").display());
    Ok(())
}

fn zip(folder: &Path, tag: Option<&str>) -> Res<()> {
    let m = manifest_of(folder)?;
    if let Some(t) = tag && t.strip_prefix('v') != Some(&m.version) { return Err(format!("the tag is {t}, and plugin.toml says version {}: that would be v{}", m.version, m.version)); }
    ready(folder)?;
    let zip = package::pack(&package::gather(folder)?)?;
    let to = folder.join(package::FILE);
    let (_, about) = package::examine(&zip, &ours())?;
    buoy::files::put(&to, &zip)?;
    println!("{}\n{}", to.display(), said(&about));
    Ok(())
}
/// `old`: what this said of an earlier version.
fn check(file: &Path, json: bool, old: Option<&Path>) -> Res<()> {
    let read = |f: &Path| std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()));
    let (w, mut about) = package::examine(&read(file)?, &ours())?;
    if let Some(o) = old {
        let o: serde_json::Value = serde_json::from_slice(&read(o)?).map_err(|e| format!("{}: {e}", o.display()))?;
        let old = serde_json::from_value(o["deeds"].clone()).map_err(|e| format!("deeds: {e}"))?;
        let new = package::Deeds::of(&w).new_to(&old);
        about["new"] = if new.is_empty() { serde_json::Value::Null } else { serde_json::json!(new) };
    }
    println!("{}", if json { about.to_string() } else { said(&about) });
    Ok(())
}
fn said(a: &serde_json::Value) -> String {
    let t = |v: &serde_json::Value| v.as_str().unwrap_or("-").to_string();
    let list = |v: &serde_json::Value| { let all: Vec<String> = v.as_array().into_iter().flatten().map(|v| match v { serde_json::Value::Array(p) => p.iter().map(t).collect::<Vec<_>>().join(" "), v => t(v) }).collect(); if all.is_empty() { "-".into() } else { all.join(", ") } };
    let d = &a["deeds"];
    let game = if d["game"].is_null() { "-".into() } else { format!("{}, window {}", t(&d["game"][0]), list(&d["game"][1])) };
    format!("{} {} \"{}\", interface {}, by {}\n{} bytes, sha256 {}\nkeys: {}\nfetches from: {}\nreads: {}\ngives: {}\ngame: {game}\nawake on: {}\nfiles: {}",
        t(&a["id"]), t(&a["version"]), t(&a["name"]), t(&a["interface"]), t(&a["author"]), a["size"], t(&a["sha256"]), list(&d["keys"]), list(&d["from"]), list(&d["reads"]), list(&d["gives"]), list(&d["awake"]),
        a["files"].as_object().into_iter().flatten().map(|(n, s)| format!("{n} {s}")).collect::<Vec<_>>().join(", "))
}

/// Whole pictures of the window with this title, while it is in front, in the form of tools/framecheck.
fn record(title: &str, folder: &Path, rest: &[&str]) -> Res<()> {
    let (mut length, mut every) = (30.0, 500.0);
    for r in rest.chunks(2) { match r { ["--for", s] => length = number(s)?, ["--every", ms] => every = number(ms)?, _ => return Err(format!("what is {}?", r.join(" "))) } }
    if folder.join("index.csv").exists() { return Err(format!("{} has a recording already", folder.display())); }
    live::real_pixels();
    let sight = Arc::new(Sight::default());
    let begun = Instant::now();
    let late = || begun.elapsed() > Duration::from_secs(60);
    println!("bring the game to the front");
    let windows = loop { let w = live::screen::titled(title); if !w.is_empty() { break w; } if late() { return Err(format!("no window has the title \"{title}\"; it has to be the whole one")); } std::thread::sleep(Duration::from_millis(500)); };
    println!("window class: {}", windows.iter().map(|w| w.class.as_str()).collect::<Vec<_>>().join(", "));
    let mut screen = Screen::new(windows, sight);
    let (mut index, mut n, mut first) = (String::from("ms,file,x,y,w,h,width,height\n"), 0, None);
    while first.is_none_or(|f: Instant| f.elapsed().as_secs_f64() < length) {
        let next = Instant::now() + Duration::from_secs_f64(every / 1000.0);
        if let (Game::Front, size) = screen.game(0) && let Some(p) = screen.take(0, &[picture::Rect { x: 0, y: 0, w: size.0, h: size.1 }]).and_then(|mut p| p.pop()) {
            let at = first.get_or_insert_with(Instant::now).elapsed().as_millis();
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
            let file = format!("{n:05}.png");
            png(&folder.join(&file).to_string_lossy(), &p)?;
            index += &format!("{at},{file},0,0,{},{},{},{}\n", size.0, size.1, size.0, size.1);
            n += 1;
        } else if first.is_none() && late() { return Err(format!("\"{title}\" did not come to the front")); }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    buoy::files::put(&folder.join("index.csv"), index.as_bytes())?;
    println!("{}: {n} pictures", folder.display());
    Ok(())
}

fn number(t: &str) -> Res<f64> { t.parse().map_err(|_| format!("\"{t}\" is no number")) }

fn save(recording: &str, second: &str, file: &str, part: &[&str], grid: Option<&str>) -> Res<()> {
    let mut r = Recording::open(Path::new(recording))?.from((number(second)? * 1000.0) as u64);
    let (game, size) = r.game(0);
    let at = if part.is_empty() { picture::Rect { x: 0, y: 0, w: size.0, h: size.1 } } else { picture::place(&area(part)?, size) };
    let inside = at.inside(size).ok_or("this area is outside the picture")?;
    let mut p = r.take(0, &[inside]).and_then(|mut p| p.pop()).ok_or("no picture")?;
    if let Some(corner) = grid {
        let corner = manifest::named(corner)?;
        p = Painter::new().and_then(|d| d.on(&p, |d, dc| d.grid(dc, corner, size, &inside))).map_err(|e| e.to_string())?;
    }
    png(file, &p)?;
    println!("{file}: {} x {} pixels at {}, {} of a picture of {} x {}; the game is {game:?}; {}", inside.w, inside.h, inside.x, inside.y, size.0, size.1, r.about(0));
    Ok(())
}
fn skin(recording: &str, second: &str, file: &str, own: Option<&str>) -> Res<()> {
    let own = own.map(|f| std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))).transpose()?.unwrap_or_default();
    let mut r = Recording::open(Path::new(recording))?.from((number(second)? * 1000.0) as u64);
    let size = r.game(0).1;
    let (w, h) = (size.0 / 3, size.1 / 3);
    let parts = [picture::Rect { x: 0, y: 0, w: size.0, h: size.1 }, picture::Rect { x: w as i32, y: h as i32, w, h }];
    let [game, photo] = &r.take(0, &parts).ok_or("no picture")?[..] else { return Err("no picture".into()) };
    let photo = picture::Image { w, h, rgba: photo.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect() };
    let scene = sample::scene(Arc::new(Skin::read(&own)?), Some(&photo));
    let p = Painter::new().and_then(|mut d| d.whole(&scene, game)).map_err(|e| e.to_string())?;
    png(file, &p)
}
fn png(file: &str, p: &Picture) -> Res<()> {
    let rgb: Vec<u8> = p.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let out = std::fs::File::create(file).map_err(|e| format!("{file}: {e}"))?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(out), p.at.w, p.at.h);
    e.set_color(png::ColorType::Rgb);
    e.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| e.to_string())
}

/// What a script does to the recording. All seconds are the recording's.
#[derive(Clone, Default)]
struct Changes { game: Vec<(u64, Option<Game>)>, /// None: those before are gone.
    put: Vec<(u64, Option<(contract::Area, Arc<picture::Image>)>)>, size: Option<(u32, u32)>, still: Option<u64> }
/// The recording, from `skip` on, with those changes.
struct Played { of: Recording, with: Changes, skip: u64, begin: Option<u64> }
impl Played {
    fn new(recording: &Path, skip: u64, again: Option<u64>, with: Changes) -> Res<Played> {
        let r = Recording::open(recording)?;
        // One that stands still does so from its beginning, and that never comes again.
        let r = match with.still { Some(at) => r.from(at), None => r.from(skip) };
        Ok(Played { of: match again { Some(a) if with.still.is_none() => r.again(a), _ => r }, with, skip, begin: None })
    }
    /// For looking up a second of it, whichever is asked for first.
    fn from_zero(self) -> Played { Played { begin: Some(0), of: self.of.from_zero(), ..self } }
    /// Milliseconds for the recording, and those since its beginning.
    fn when(&mut self, now: u64) -> (u64, u64) {
        let begin = *self.begin.get_or_insert(now);
        (if self.with.still.is_some() { begin } else { now }, now - begin + self.skip)
    }
}
impl Source for Played {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) {
        let (now, at) = self.when(now);
        let (game, size) = self.of.game(now);
        (self.with.game.iter().rev().find(|s| s.0 <= at).and_then(|s| s.1).unwrap_or(game), self.with.size.unwrap_or(size))
    }
    fn take(&mut self, now: u64, parts: &[picture::Rect]) -> Option<Vec<Picture>> {
        let (now, at) = self.when(now);
        let own = self.of.game(now).1;
        let puts: Vec<_> = self.with.put.iter().take_while(|p| p.0 <= at).collect();
        let puts: Vec<_> = puts.rsplit(|p| p.1.is_none()).next().unwrap_or_default().iter().filter_map(|p| p.1.as_ref()).collect();
        let size = self.with.size.unwrap_or(own);
        if size == own && puts.is_empty() { return self.of.take(now, parts); }
        let mut p = self.of.take(now, &[picture::Rect { x: 0, y: 0, w: own.0, h: own.1 }])?.pop()?.resized(size);
        for (area, i) in puts {
            let at = picture::place(area, size);
            p.paste(&Picture { at, ..i.picture().resized((at.w, at.h)) });
        }
        Some(parts.iter().map(|r| p.cut(*r)).collect())
    }
    fn alone(&self, at: &picture::Rect) -> bool { self.of.alone(at) }
}

/// A replay does not depend on what the network says today.
/// The plugins whose data may be fetched: with `--fetch` whoever runs this has agreed for all of them.
fn agreed(folders: &[PathBuf], fetch: bool) -> Res<BTreeSet<String>> { folders.iter().filter(|_| fetch).map(|f| Ok(manifest_of(f)?.id)).collect() }
/// The names that are ours. For all other plugins the rules for strangers hold here as they do in the program.
fn ours() -> package::Taken {
    let list: toml::Value = toml::from_str(GAMES).expect("a test reads it");
    package::Taken::of(&serde_json::json!(list["game"]))
}
/// Whether one of them is ours; the rules for strangers hold for all or for none.
fn known(folders: &[PathBuf]) -> Res<bool> { let ours = ours().plugins; folders.iter().try_fold(false, |k, f| Ok(k || ours.contains(&manifest_of(f)?.id))) }
fn manifest_of(folder: &Path) -> Res<manifest::Manifest> {
    let f = folder.join("plugin.toml");
    std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| manifest::Manifest::read(&t, For::Developer)).map_err(|e| format!("{}: {e}", f.display()))
}


struct Line { at: u64, what: Vec<String>, text: String }

fn script(file: &str) -> Res<Vec<Line>> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let mut all = vec![];
    for (i, l) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
        // The last part may hold spaces: a value, a fact.
        let what: Vec<&str> = l.trim().split_whitespace().collect();
        let bad = || format!("{file}, line {}: not understood: {l}", i + 1);
        let parts = match what.get(1).copied() { Some("put") if what.get(2) != Some(&"gone") => 8, Some("page" | "setting") => 5, Some("said") => 5, Some("key" | "screen" | "fact") => 4, Some("game" | "put") => 3, _ => return Err(bad()) };
        if what.len() < parts { return Err(bad()); }
        let mut rest = l.trim();
        let mut split: Vec<String> = (1..parts).map(|_| { let (a, b) = rest.split_once(char::is_whitespace).unwrap_or((rest, "")); rest = b.trim_start(); a.into() }).collect();
        split.push(rest.into());
        // Found now and not when its time comes.
        let wrong = |e: String| format!("{file}, line {}: {e}", i + 1);
        match split[1..].iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["fact", name, payload] if payload != "gone" => words::fact(name, payload).map_err(wrong)?,
            ["screen", _, how] if !["open", "closed", "seen"].contains(&how) => return Err(bad()),
            ["game", how] if !["covered", "gone", "front"].contains(&how) => return Err(bad()),
            ["put", file, ref area @ ..] if file != "gone" => { put(file, area).map_err(wrong)?; }
            _ => {}
        }
        all.push(Line { at: (number(&split[0]).map_err(|_| bad())? * 1000.0) as u64, what: split[1..].to_vec(), text: l.into() });
    }
    all.sort_by_key(|l| l.at);
    Ok(all)
}

/// A picture that lies over an area of the game's.
fn put(file: &str, area: &[&str]) -> Res<(contract::Area, picture::Image)> {
    let i = std::fs::read(file).map_err(|e| e.to_string()).and_then(|b| picture::Image::decode(&b)).map_err(|e| format!("{file}: {e}"))?;
    Ok((self::area(area)?, i))
}
fn area(words: &[&str]) -> Res<contract::Area> {
    let [corner, x, y, w, h] = words else { return Err("an area is: corner x y width height".into()) };
    manifest::Look { at: (corner.to_string(), number(x)? as f32, number(y)? as f32, number(w)? as f32, number(h)? as f32), file: String::new(), score: 0.0 }.area()
}

fn play(h: &Host, l: &Line) -> Res<()> {
    let w: Vec<&str> = l.what.iter().map(String::as_str).collect();
    let mut hub = h.hub();
    match w[..] {
        ["key", _, _] if hub.game != Game::Front => { println!("not heard, because the game is not in front: {}", l.text); Ok(()) }
        ["key", plugin, _] if hub.slots.get(plugin).is_some_and(|s| s.stage == Stage::Runs && !s.awake) => { println!("not heard, because the plugin sleeps: {}", l.text); Ok(()) }
        ["key", plugin, id] => hub.key(plugin, id),
        ["page", plugin, id, value] => hub.page(plugin, id, value),
        ["setting", plugin, id, value] => hub.set_setting(plugin, id, value),
        ["screen", name, how] => { hub.fix_screen(name, match how { "open" => Some(true), "closed" => Some(false), _ => None }); Ok(()) }
        ["fact", name, payload] => {
            hub.options.chosen.insert(name.into(), "play".into());
            hub.publish("play", name, Some(payload.into()).filter(|_| payload != "gone"), false)
        }
        ["said", place, by, words] => {
            let mut all = hub.voiced().clone();
            all.entry(place.into()).or_default().push(buoy::hub::Voice { who: by.into(), by: by.into(), words: words.into() });
            hub.voices(all);
            Ok(())
        }
        _ => Ok(()),
    }.map_err(|e| format!("{}: {e}", l.text))
}

/// The second of a recording shows in the clock: it stands at a round number when the recording begins.
const BEGIN: u64 = 1_766_500_000_000;

fn run(recording: &Path, rest: &[&str]) -> Res<()> {
    let (mut folders, mut from, mut length, mut trace, mut watch, mut state, mut lines, mut pictures, mut still, mut window, mut size, mut fetch, mut phone) = (vec![], 0.0, None, false, false, None, vec![], vec![], false, false, None, false, false);
    let mut rest = rest.iter();
    while let Some(a) = rest.next() {
        let mut value = || rest.next().copied().ok_or(format!("{a} needs a value"));
        match *a {
            "--from" => from = number(value()?)?, "--for" => length = Some(number(value()?)?), "--play" => lines = script(value()?)?, "--state" => state = Some(PathBuf::from(value()?)),
            "--picture" => { let at = value()?; pictures.push(((number(at)? * 1000.0) as u64, value()?)); }
            "--size" => { let v = value()?; size = Some(v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).filter(|(w, h)| (320..=7680).contains(w) && (180..=4320).contains(h)).ok_or(format!("--size {v}: such as 1920x1080"))?); }
            "--trace" => trace = true, "--watch" => watch = true, "--still" => still = true, "--phone" => phone = true, "--window" => window = true, "--fetch" => fetch = true,
            o if o.starts_with("--") => return Err(format!("unknown option {o}\n\n{HELP}")),
            f => folders.push(PathBuf::from(f)),
        }
    }
    if folders.is_empty() { return Err(format!("which plugin?\n\n{HELP}")); }
    let skip = (from * 1000.0) as u64;
    let length = length.map_or(Recording::open(recording)?.length_ms().saturating_sub(skip), |l: f64| (l * 1000.0) as u64);
    if let Some(p) = pictures.iter().find(|p| p.0 < skip || p.0 > skip + length) { return Err(format!("--picture {}: this run goes from {} to {}", p.0 as f64 / 1000.0, skip as f64 / 1000.0, (skip + length) as f64 / 1000.0)); }
    lines.extend(pictures.iter().map(|(at, file)| Line { at: *at, what: vec!["picture".into(), file.to_string()], text: String::new() }));
    lines.sort_by_key(|l| l.at);
    let game = lines.iter().filter(|l| l.what[0] == "game").map(|l| (l.at, match l.what[1].as_str() { "covered" => Some(Game::Covered), "gone" => Some(Game::Gone), _ => None })).collect();
    let words = |l: &Line| l.what[1..].iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let puts = lines.iter().filter(|l| l.what[0] == "put").map(|l| { let w = words(l); let w: Vec<&str> = w.iter().map(String::as_str).collect(); Ok((l.at, if w[0] == "gone" { None } else { let (a, i) = put(w[0], &w[1..])?; Some((a, Arc::new(i))) })) }).collect::<Res<Vec<_>>>()?;
    let with = Changes { game, put: puts, size, still: still.then_some(skip) };
    if (watch || window) && !pictures.is_empty() { return Err("--picture does not go with --window or --watch".into()); }
    let r = Played::new(recording, skip, watch.then_some(length), with.clone())?;
    let temp = std::env::temp_dir().join(format!("buoy-dev-{}", std::process::id()));
    let own = state.clone().unwrap_or(temp.clone());
    // What a script tells is told by a plugin that is not there.
    let facts: BTreeSet<&str> = lines.iter().filter(|l| l.what[0] == "fact").map(|l| l.what[1].as_str()).collect();
    let options = Options { who: For::Developer, state: own, every_ms: 100, agreed: agreed(&folders, fetch)?, ours: known(&folders)?, chosen: BTreeMap::new(), game: None, phone };
    let mut host = Host::new(options, Box::new(r), Box::new(Https::new()?), (!watch && !window).then_some(BEGIN + skip))?;
    if trace { host.hub().trace = Some(Box::new(|l| println!("{l}"))); }
    if !facts.is_empty() {
        let (gives, v) = (facts.iter().collect::<Vec<_>>(), buoy::contract::version());
        host.puppet(&format!("id = \"play\"\nname = \"play\"\nversion = \"0\"\ninterface = \"{}.{}\"\ngives = {gives:?}", v.0, v.1), Path::new("."))?;
    }
    for f in &folders { ready(f)?; host.add(f)?; }
    // Until the script says so, who really gives a fact does.
    for f in facts {
        let mut hub = host.hub();
        let real = hub.slots.values().find(|s| &*s.me.id != "play" && s.manifest.gives.iter().any(|g| g == f)).map(|s| s.me.id.to_string());
        if let Some(id) = real { hub.options.chosen.insert(f.into(), id); }
    }
    let stage = if window { Some(show_on_stage(&mut host, Played::new(recording, skip, watch.then_some(length), with.clone())?)?) } else { None };
    let end = if watch || window { let l = lines.iter().filter(|l| holds(l, skip)).map(|l| Line { at: l.at.saturating_sub(skip), what: l.what.clone(), text: l.text.clone() }).collect::<Vec<_>>(); live(&mut host, &folders, &l, watch, (!watch).then_some(Duration::from_millis(length))) } else { replay(&mut host, recording, &lines, skip, length, &with) };
    if end.is_ok() && window { println!("{}", host.summary()); }
    drop((host, stage));
    if state.is_none() { let _ = std::fs::remove_dir_all(&temp); }
    end
}

fn again(run: &Path, rest: &[&str]) -> Res<()> {
    let (state, folder) = match rest { [] => (None, None), ["--state", s] => (Some(*s), None), [f] => (None, Some(*f)), [f, "--state", s] | ["--state", s, f] => (Some(*s), Some(*f)), _ => return Err(HELP.into()) };
    let folder = match folder { Some(f) => PathBuf::from(f), None => Path::new("plugins").join(buoy::replay::who(run)?) };
    ready(&folder)?;
    println!("{}", buoy::replay::replay(run, state.map(Path::new), &folder)?);
    Ok(())
}

fn ready(folder: &Path) -> Res<()> {
    if folder.join("plugin.wasm").exists() && !folder.join("Cargo.toml").exists() { return Ok(()); }
    make::build(folder).map(|_| ())
}

/// Whether a line of a script counts in a run from `skip` on: what came before still holds, except for what the player pressed.
fn holds(l: &Line, skip: u64) -> bool {
    let yes = l.at >= skip || !matches!(l.what[0].as_str(), "key" | "page");
    if !yes { println!("left out, because it comes before --from: {}", l.text); }
    yes
}

fn replay(host: &mut Host, recording: &Path, lines: &[Line], skip: u64, length: u64, with: &Changes) -> Res<()> {
    let t = Instant::now();
    let mut shots: Option<(Painter, Played)> = None;
    for l in lines.iter().filter(|l| l.at < skip + length || (l.at == skip + length && l.what[0] == "picture")) {
        let at = (l.at.max(skip) + BEGIN).saturating_sub(host.hub().now);
        if at > 0 { host.step(at); }
        let kind = l.what[0].as_str();
        if kind == "picture" {
            host.step(1);
            if shots.is_none() { shots = Some((Painter::new().map_err(|e| e.to_string())?, Played::new(recording, 0, None, with.clone())?.from_zero())); }
            if let Some((painter, r)) = &mut shots { shot(host, painter, r, l.at, &l.what[1])?; }
            continue;
        }
        if !holds(l, skip) { continue; }
        // These need a plugin that runs; a setting from before is there when it starts.
        if matches!(kind, "key" | "page") || (kind == "setting" && l.at > skip) { host.step(1); }
        play(host, l)?;
    }
    let left = (BEGIN + skip + length).saturating_sub(host.hub().now);
    host.step(left);
    println!("\n{} s of the recording in {:.1} s", length as f64 / 1000.0, t.elapsed().as_secs_f64());
    let scene = host.hub().scene();
    let pages: String = host.hub().slots.values().flat_map(|s| s.pages.iter().map(|(form, p)| format!("page {form} of {}: {p}\n", s.me.id))).collect();
    println!("on the screen at the end:\n{scene}{pages}\n{}", host.summary());
    stopped(host)
}
/// What the player would see now.
fn shot(host: &Host, painter: &mut Painter, r: &mut Played, at: u64, file: &str) -> Res<()> {
    let (scene, size) = { let h = host.hub(); (h.scene(), h.size) };
    let all = picture::Rect { x: 0, y: 0, w: size.0, h: size.1 };
    let game = r.take(at, &[all]).and_then(|mut p| p.pop()).ok_or("no picture")?;
    let p = painter.whole(&scene, &game).map_err(|e| e.to_string())?;
    png(file, &p)?;
    let sizes = scene.panels.iter().filter_map(|(id, p)| Some((id, &p.id, painter.lay(id, p, size, &scene.own(id, p)).ok()?.all()))).map(|(id, p, s)| format!("; {id}'s panel {p}: {} x {} at {}, {}", s.w, s.h, s.x, s.y)).collect::<String>();
    println!("{file}: {} x {} pixels{sizes}", size.0, size.1);
    Ok(())
}
fn stopped(host: &Host) -> Res<()> {
    let bad: Vec<String> = host.hub().slots.values().filter(|s| matches!(s.stage, Stage::Stopped(_))).map(|s| s.me.id.to_string()).collect();
    if bad.is_empty() { Ok(()) } else { Err(format!("stopped: {}", bad.join(", "))) }
}

/// When something of the plugin was last written, apart from what is built.
fn written(folder: &Path) -> Option<std::time::SystemTime> {
    std::fs::read_dir(folder).ok()?.flatten().filter(|f| !matches!(f.file_name().to_str(), Some("target" | "plugin.wasm" | "Cargo.lock")))
        .filter_map(|f| if f.path().is_dir() { written(&f.path()) } else { f.metadata().ok()?.modified().ok() }).max()
}

fn show_on_stage(host: &mut Host, mut r: Played) -> Res<stage::Stage> {
    live::real_pixels();
    let sight = Arc::new(Sight::default());
    let stage = stage::Stage::open("Buoy stage", 960, sight.clone(), move |ms| {
        let (_, size) = r.game(ms);
        r.take(ms, &[picture::Rect { x: 0, y: 0, w: size.0, h: size.1 }])?.pop()
    });
    host.show(sight, show::Options { keys: false });
    Ok(stage)
}

/// Over the game itself.
fn real(rest: &[&str]) -> Res<()> {
    let (mut folders, mut length, mut trace, mut watch, mut state, mut every, mut fetch) = (vec![], None, false, false, None, 100.0, false);
    let mut rest = rest.iter();
    while let Some(a) = rest.next() {
        let mut value = || rest.next().copied().ok_or(format!("{a} needs a value"));
        match *a {
            "--for" => length = Some(number(value()?)?), "--every" => every = number(value()?)?, "--state" => state = Some(PathBuf::from(value()?)), "--trace" => trace = true, "--watch" => watch = true, "--fetch" => fetch = true,
            o if o.starts_with("--") => return Err(format!("unknown option {o}\n\n{HELP}")),
            f => folders.push(PathBuf::from(f)),
        }
    }
    let games = folders.iter().map(|f| manifest_of(f).map(|m| m.game)).collect::<Res<Vec<_>>>()?;
    let games: Vec<manifest::Game> = games.into_iter().flatten().collect();
    let [game] = &games[..] else { return Err("give the plugin of one game: its [game] names the window".into()) };
    live::real_pixels();
    let temp = std::env::temp_dir().join(format!("buoy-dev-{}", std::process::id()));
    let sight = Arc::new(Sight::default());
    let options = Options { who: For::Developer, state: state.clone().unwrap_or(temp.clone()), every_ms: every as u32, agreed: agreed(&folders, fetch)?, ours: known(&folders)?, chosen: BTreeMap::new(), game: Some(game.id.clone()), phone: false };
    let mut host = Host::new(options, Box::new(Screen::new(vec![game.window.clone()], sight.clone())), Box::new(Https::new()?), None)?;
    if trace { host.hub().trace = Some(Box::new(|l| println!("{l}"))); }
    for f in &folders { ready(f)?; host.add(f)?; }
    host.show(sight, show::Options { keys: true });
    let end = live(&mut host, &folders, &[], watch, length.map(Duration::from_secs_f64));
    println!("{}", host.summary());
    drop(host);
    if state.is_none() { let _ = std::fs::remove_dir_all(&temp); }
    end
}

/// In real time; `watch`: plugins are loaded again when they change; `most`: for so long.
fn live(host: &mut Host, folders: &[PathBuf], lines: &[Line], watch: bool, most: Option<Duration>) -> Res<()> {
    let mut seen: Vec<_> = folders.iter().map(|f| written(f)).collect();
    let (begun, mut next) = (Instant::now(), 0);
    let mut told = 0;
    loop {
        let mut changed = None;
        host.run(|h| {
            while let Some(l) = lines.get(next).filter(|l| begun.elapsed() >= Duration::from_millis(l.at)) { if let Err(e) = play(h, l) { eprintln!("{e}"); } next += 1; }
            { let hub = h.hub(); for r in hub.reports.iter().skip(told) { println!("{}: {}", if r.plugin.is_empty() { "host" } else { &r.plugin }, r.text); } told = hub.reports.len(); }
            changed = if watch { folders.iter().zip(&seen).position(|(f, s)| written(f) != *s) } else { None };
            changed.is_some() || most.is_some_and(|m| begun.elapsed() >= m)
        });
        if most.is_some_and(|m| begun.elapsed() >= m) { return stopped(host); }
        let Some(i) = changed else { continue };
        let t = Instant::now();
        seen[i] = written(&folders[i]);
        match ready(&folders[i]).and_then(|_| host.add(&folders[i])) {
            Ok(me) => { host.run(|h| h.hub().slots[&*me.id].busy.is_none()); println!("{}: loaded again after {:.1} s", me.id, t.elapsed().as_secs_f64()); }
            Err(e) => eprintln!("{e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture taken for `--picture` is that of its second, also the first one.
    #[test]
    fn the_second_asked_for() {
        let folder = std::env::temp_dir().join(format!("buoy-second-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // Ten a second, each as red as its number.
        let mut index = String::from("ms,file,x,y,w,h,width,height\n");
        for i in 0..100u8 {
            let head = [&b"qoif"[..], &4u32.to_be_bytes(), &2u32.to_be_bytes(), &[3, 0]].concat();
            std::fs::write(folder.join(format!("{i}.qoi")), [head, [0xfe, i, 0, 0].repeat(8), vec![0, 0, 0, 0, 0, 0, 0, 1]].concat()).unwrap();
            index += &format!("{},{i}.qoi,0,0,4,2,4,2\n", 7000 + i as u32 * 100);
        }
        std::fs::write(folder.join("index.csv"), index).unwrap();
        let all = picture::Rect { x: 0, y: 0, w: 4, h: 2 };
        let red = |r: Played, at: &[u64]| { let mut r = r; at.iter().map(|t| r.take(*t, &[all]).unwrap()[0].px[2]).collect::<Vec<u8>>() };
        let none = || Changes { game: vec![], put: vec![], size: None, still: None };
        assert_eq!(red(Played::new(&folder, 0, None, none()).unwrap().from_zero(), &[5000, 5100, 9000]), [50, 51, 90]);
        assert_eq!(red(Played::new(&folder, 0, None, Changes { still: Some(3000), ..none() }).unwrap().from_zero(), &[5000, 9000]), [30, 30]);
        // As the host asks: the clock begins with the run.
        assert_eq!(red(Played::new(&folder, 3000, None, none()).unwrap(), &[77_000, 77_500]), [30, 35]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
