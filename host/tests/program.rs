//! The program behind its window, driven as the page drives it: with example plugins, a made-up game and without any window.
mod bench;
use bench::*;
use buoy::journal::Journal;
use buoy::files::Where;
use buoy::hub::Game;
use buoy::origins::{Origin, Origins, Via};
use buoy::package;
use buoy::picture::Image;
use buoy::words::For;
use buoy::program::{Line, Msg, Program, Shelf, World as Around};
use buoy::{seal, shop};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Again = Arc<Mutex<u32>>;
/// The shop on a made-up server, and what else is there.
#[derive(Clone)]
struct Store { files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>, key: seal::Secret, /// What is in the address of files that do not come yet.
    /// A server on this PC that stands in for Mirror 酱 and for the one that has its files.
    mirror: Arc<Mutex<String>>,
    held: Arc<Mutex<&'static str>>, /// What was sent, where to and with which ticket, and what is answered next; without an answer the line is dead.
    /// Where some addresses send whoever asks.
    leads: Arc<Mutex<BTreeMap<String, (u16, String)>>>, community: seal::Secret,
    sent: Arc<Mutex<Vec<(String, String, Vec<u8>)>>>, answers: Arc<Mutex<Vec<(u16, &'static str)>>> }
impl Store {
    fn new() -> Store { Store { files: Default::default(), key: seal::new().unwrap(), mirror: Default::default(), held: Default::default(), leads: Default::default(), community: seal::new().unwrap(), sent: Default::default(), answers: Default::default() } }
    fn address(&self) -> shop::Address { shop::Address { urls: vec!["https://shop.test/index".into()], branch: "main", key: self.key[..64].try_into().unwrap() } }
    fn put(&self, name: &str, b: &[u8]) -> Value {
        self.files.lock().unwrap().insert(format!("https://shop.test/{name}"), b.to_vec());
        json!({ "name": name.rsplit_once('@').map_or(name, |n| n.1), "at": name, "size": b.len(), "sha256": sha(b) })
    }
    /// The community's list, and a package on it.
    fn others(&self, list: Value) { let b = shop::Index::sealed(&list, &self.community).unwrap(); self.files.lock().unwrap().insert("https://shop.test/others/index.json".into(), b); }
    /// A repository on GitHub with this package as its newest release.
    fn release(&self, repo: &str, tag: &str, zip: &[u8]) {
        let (new, at, file) = (format!("https://github.com/{repo}/releases/latest/download/buoy-plugin.zip"), format!("https://github.com/{repo}/releases/download/{tag}/buoy-plugin.zip"), format!("https://release-assets.githubusercontent.com/{repo}/{tag}"));
        self.leads.lock().unwrap().extend([(new, (302, at.clone())), (at, (302, file.clone())), (format!("https://github.com/{repo}"), (200, String::new()))]);
        self.files.lock().unwrap().insert(file, zip.to_vec());
    }
    fn list(&self, list: Value) { let b = shop::Index::sealed(&list, &self.key).unwrap(); self.files.lock().unwrap().insert("https://shop.test/index".into(), b); }
    /// A plugin of these files, as the list has it.
    fn plugin(&self, id: &str, version: &str, toml: &str, wasm: &[u8]) -> Value {
        json!({ "id": id, "name": id, "version": version, "interface": "0.3", "from": ["https://shop.test"], "files": [self.put(&format!("{id}/{version}@plugin.toml"), toml.as_bytes()), self.put(&format!("{id}/{version}@plugin.wasm"), wasm)] })
    }
}
/// The plugin.toml of one that is put together of these.
fn head(id: &str, version: &str, parts: &[&str]) -> String { format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\ninterface = \"{}\"\nparts = {parts:?}\n", buoy::contract::version_text()) }
impl Store {
    /// One of several parts, each with its plugin.toml and its program.
    fn pack(&self, id: &str, version: &str, parts: &[(&str, String, Vec<u8>)]) -> Value {
        let mut files = vec![self.put(&format!("{id}/{version}@plugin.toml"), head(id, version, &parts.iter().map(|p| p.0).collect::<Vec<_>>()).as_bytes())];
        for (p, toml, wasm) in parts { files.extend([self.put(&format!("{id}/{version}@{p}/plugin.toml"), toml.as_bytes()), self.put(&format!("{id}/{version}@{p}/plugin.wasm"), wasm)]); }
        json!({ "id": id, "name": id, "version": version, "interface": "0.3", "from": ["https://shop.test"], "files": files })
    }
}
impl buoy::files::Net for Store {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://shop.test") && !url.starts_with("https://release-assets.") { return Web::default().get(url, so_far); }
        while { let held = *self.held.lock().unwrap(); !held.is_empty() && url.contains(held) } { std::thread::sleep(Duration::from_millis(20)); }
        self.files.lock().unwrap().get(url).cloned().ok_or("the server answers 404".into())
    }
    fn any(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<buoy::files::Answer, String> {
        let at = format!("{}/{}", self.mirror.lock().unwrap(), url.strip_prefix("https://").ok_or("not https")?);
        buoy::net::Https::here()?.any(&at, so_far)
    }
    fn tell(&self, url: &str, body: &str) -> Result<buoy::files::Answer, String> {
        if !url.ends_with("/log") { return Err("no network".into()); }
        self.sent.lock().unwrap().push((url.into(), String::new(), body.into()));
        Ok(buoy::files::Answer { status: 200, to: None, body: br#"{"did":[{"ok":1}]}"#.to_vec() })
    }
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { self.leads.lock().unwrap().get(url).map(|(s, t)| (*s, Some(t.clone()).filter(|t| !t.is_empty()))).ok_or("no connection to the server".into()) }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> {
        so_far(zip.len() as u64 / 2);
        while *self.held.lock().unwrap() == "feedback" { std::thread::sleep(Duration::from_millis(130)); so_far(zip.len() as u64 / 2); }
        self.sent.lock().unwrap().push((url.into(), ticket.into(), zip.into()));
        self.answers.lock().unwrap().pop().map(|(s, a)| (s, a.as_bytes().to_vec())).ok_or("no network".into())
    }
}
fn sha(b: &[u8]) -> String { use sha2::Digest; seal::hex(&sha2::Sha256::digest(b)) }

struct Page { line: Line, /// All that it was ever told.
    heard: String, news: Receiver<String>, last: Value, screen: Screen, shelf: Shelf, guides: Arc<AtomicBool>, there: Arc<Mutex<Vec<String>>>, faced: Arc<Mutex<Option<String>>>, thread: Option<std::thread::JoinHandle<()>> }

fn open(home: &Folder) -> Page { open_with(home, &Store::new(), &Again::default()) }
fn open_with(home: &Folder, store: &Store, again: &Again) -> Page { open_all(home, store, again, false, Journal::default(), channel().0) }
/// `shown`: the files that the player was shown in their folder.
fn open_all(home: &Folder, store: &Store, again: &Again, phone: bool, journal: Journal, shown: std::sync::mpsc::Sender<std::path::PathBuf>) -> Page { open_later(home, store, again, phone, journal, shown, Arc::default()) }
/// `ahead`: by how many milliseconds the player's clock is later than this one.
fn open_later(home: &Folder, store: &Store, again: &Again, phone: bool, journal: Journal, shown: std::sync::mpsc::Sender<std::path::PathBuf>, ahead: Arc<AtomicU64>) -> Page {
    let screen = Screen::new((1920, 1080), Box::new(|x, y| [90, (x / 8) as u8, (y / 8) as u8]));
    let (shelf, guides, there) = (Shelf::default(), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(vec![])));
    let faced = Arc::new(Mutex::new(None::<String>));
    let faced_too = faced.clone();
    let ((out, news), (send, line)) = (channel(), channel());
    let (plugins, data, s) = (home.0.join("plugins"), home.0.join("data"), screen.clone());
    let (store, again, program) = (store.clone(), again.clone(), Some(home.0.clone()));
    let (shelf_too, guides_too, there_too) = (shelf.clone(), guides.clone(), there.clone());
    let thread = std::thread::spawn(move || {
        let (p, l) = Program::new(Around {
            plugins, data, shelf: shelf_too, guides: guides_too, overlay: false, journal, show: Box::new(|_| ()), reveal: Box::new(move |f| { let _ = shown.send(f.into()); }),
            source: Box::new(move |_, _| Box::new(s.clone())),
            there: Box::new(move |all| all.iter().map(|w| there_too.lock().unwrap().iter().any(|t| w.title.contains(t))).collect()),
            front: Box::new(move |all| all.iter().position(|w| faced_too.lock().unwrap().as_ref().is_some_and(|t| w.title.contains(t)))), pad: Box::new(|| Some("playstation")),
            shop: store.address(), community: Some(shop::Address { urls: vec!["https://shop.test/others/index.json".into()], branch: "main", key: store.community[..64].try_into().unwrap() }), program, phone, again: Box::new(move || { *again.lock().unwrap() += 1; Ok(()) }),
            net: Box::new(move || Ok(Box::new(store.clone()))),
            out: Box::new(move |t| { let _ = out.send(t); }),
        });
        send.send(l).unwrap();
        p.with_clock(move || clock() + ahead.load(Relaxed)).run();
    });
    let line = line.recv().unwrap();
    line.tell(Msg::Window(true));
    Page { line, heard: String::new(), news, last: Value::Null, screen, shelf, guides, there, faced, thread: Some(thread) }
}
/// What the clock of this PC shows, in milliseconds.
fn clock() -> u64 { buoy::program::now_ms().saturating_add_signed(buoy::machine::ahead_of_utc_ms()) }
impl Page {
    /// As the page does, which knows in which plugin a part is.
    fn tell(&self, mut v: Value) {
        let part = v["plugin"].as_str().map(String::from);
        if ["key", "key-swap", "buttons", "hold", "keys-first"].contains(&v["do"].as_str().unwrap()) {
            let p = part.unwrap();
            for id in ["id", "with"] { if let Some(k) = v[id].as_str().map(|k| named(&p, k)) { v[id] = json!(k.1); } }
            v["plugin"] = json!(named(&p, "").0);
        } else if v["in"].is_null() && (part.is_some() || ["map", "export"].contains(&v["do"].as_str().unwrap())) { v["in"] = json!(full(&part.unwrap_or("every".into())).split('/').next().unwrap()); }
        self.line.tell(Msg::Do(v));
    }
    /// What the page knows as soon as this is so.
    fn until(&mut self, what: &str, so: impl Fn(&Value) -> bool) -> Value {
        let begin = Instant::now();
        while self.last.is_null() || !so(&self.last) {
            let left = Duration::from_secs(20).checked_sub(begin.elapsed());
            match left.and_then(|l| self.news.recv_timeout(l).ok()) { Some(t) => { self.last = serde_json::from_str(&t).unwrap(); self.heard.push_str(&t); } None => panic!("not {what}: {:#}", self.last) }
        }
        self.last.clone()
    }
    fn image(&self, name: &Value) -> Image {
        let at = self.shelf.lock().unwrap().get(name.as_str().unwrap()).cloned().expect("it is on the shelf");
        Image::decode(&at.read().unwrap()).unwrap()
    }
    fn end(mut self) { self.line.tell(Msg::Quit); self.thread.take().unwrap().join().unwrap(); }
}
/// The plugin that has most of what is looked at here.
const BOTH: &str = "place-every";
fn full(part: &str) -> String { if ["place", "every"].contains(&part) { format!("{BOTH}/{part}") } else { part.into() } }
/// Whose an action is on the page, and its id there.
fn named(part: &str, id: &str) -> (String, String) { let n = format!("{}/{id}", full(part)); let (p, id) = n.split_once('/').unwrap(); (p.into(), id.into()) }
fn key<'a>(v: &'a Value, plugin: &str, id: &str) -> &'a Value { let n = named(plugin, id); v["keys"]["all"].as_array().and_then(|a| a.iter().find(|k| k["id"] == n.1 && k["plugin"] == n.0)).unwrap_or(&Value::Null) }
fn seat<'a>(v: &'a Value, id: &str) -> &'a Value { v["open"]["plugins"].as_array().and_then(|a| a.iter().find(|p| p["id"] == id)).unwrap_or(&Value::Null) }
fn plug<'a>(v: &'a Value, part: &str) -> &'a Value { seat(v, full(part).split('/').next().unwrap())["parts"].as_array().and_then(|a| a.iter().find(|p| p["id"] == part)).unwrap_or(&Value::Null) }
fn press<'a>(v: &'a Value, plugin: &str, id: &str) -> &'a Value { &key(v, plugin, id)["press"] }
fn origin(home: &Folder, id: &str, from: Via) {
    let (mut origins, folder) = (Origins::read(&home.0.join("data")), home.0.join("plugins").join(id));
    let print = origins.print(&folder, &package::Whole::at(&folder, For::Player).unwrap()).unwrap();
    origins.put(id, Origin { from, print, ..Origin::default() }).unwrap();
}

/// As if the program itself had installed them, as they are now.
fn ours(home: &Folder) { for id in [BOTH, "unruly"] { origin(home, id, Via::Ours); } }
/// For one game: a plugin of two parts, of which one brings where the player is and the other needs it, and one of a single part that needs
/// nothing; and one that cannot be read.
fn home() -> Folder {
    let home = Folder::new("home");
    let put = |from: &str, id: &str, change: &dyn Fn(String) -> String| {
        let f = plugin(from);
        for file in ["plugin.wasm"] { home.put(&format!("plugins/{}/{file}", full(id)), &std::fs::read(f.0.join(file)).unwrap()); }
        let toml = std::fs::read_to_string(f.0.join("plugin.toml")).unwrap().replace("\r\n", "\n");
        home.put(&format!("plugins/{}/plugin.toml", full(id)), change(toml).as_bytes());
    };
    let looks = |t: String| t.split("[[screen]]").next().unwrap().to_string();
    put("reader", "place", &|t| looks(t).replace("id = \"reader\"", "id = \"place\"").replace("awake-on = [\"silver:walking\"]\n", ""));
    let data = "[[data]]\nid = \"d\"\nname = \"照片\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"\n";
    put("every", "every", &|t| looks(t).replace("awake-on = [\"*:walking\", \"city:sign\"]", "") + data);
    put("unruly", "unruly", &|t| t + "\n[game]\nid = \"silver\"\nwindow = { class = \"UnrealWindow\", title = [\"Made-up game\"] }\n");
    home.put(&format!("plugins/{BOTH}/plugin.toml"), head(BOTH, "1.0", &["place", "every"]).as_bytes());
    // As if the plaza had fetched them.
    ours(&home);
    home.put("plugins/broken/plugin.toml", b"id = \"broken\"");
    home.put("plugins/broken/plugin.wasm", b"");
    home
}

#[test]
fn a_game_is_chosen_set_up_and_guided() {
    let home = home();
    // From an earlier time in the game.
    home.put("data/plugins/place-every/panels.json", json!([
        { "plugin": "every", "version": "0.1.0", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["row", "", "plain"], ["text", "去那里", "title"], ["key", "go", ""], ["end", "", ""], ["image", "red.png", "photo"]] } },
        { "plugin": "every", "version": "0.1.0", "panel": { "id": "bad", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["end", "", ""]] } },
        { "plugin": "gone", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["text", "x", "text"]] } },
    ]).to_string().as_bytes());
    home.put("plugins/place-every/every/red.png", &Image { w: 40, h: 20, rgba: [255, 0, 0, 255].repeat(800) }.png().unwrap());
    let mut p = open(&home);
    p.screen.game(Game::Gone);
    p.tell(json!({ "do": "hello" }));
    let v = p.until("there", |v| v["games"].is_array());
    assert_eq!((v["games"].as_array().unwrap().len(), &v["games"][0]["id"], &v["games"][0]["there"], &v["open"], &v["last"]), (1, &json!("silver"), &json!(false), &Value::Null, &json!("")));
    p.there.lock().unwrap().push("Made-up game".into());
    p.until("seen that the game runs", |v| v["games"][0]["there"] == true);

    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| plug(v, "every")["stage"] == "runs" && plug(v, "unruly")["stage"] == "runs" && !plug(v, "every")["choice"].is_null() && v["open"]["state"] != "off");
    let ids: Vec<&str> = v["open"]["plugins"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [BOTH, "unruly"], "both that are for this game");
    assert_eq!((&v["open"]["state"], &v["shop"]["bad"][0]["name"], &plug(&v, "every")["home"]), (&json!("gone"), &json!("broken"), &json!({ "number": 1, "note": "n" })));
    assert_eq!(seat(&v, BOTH)["fetch"][0], json!({ "plugin": "every", "name": "照片", "from": "example.org", "live": null, "on": null, "whole": "", "all": 0, "missing": 0, "got": null, "why": null, "parts": [{ "name": "照片", "whole": false, "all": null, "here": 0, "bytes": 0, "failed": 0, "busy": false }] }), "nothing is fetched before he says so, not even the list that says how many photos there are");

    // Keys: what somebody else has only with his word.
    assert_eq!((press(&v, "every", "go"), press(&v, "unruly", "act"), press(&v, "", "walk")), (&json!("F8"), &json!("F9"), &json!("Alt+R")));
    assert_eq!(v["keys"]["plugins"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["held"].as_str().unwrap(), p["own"] == true)).collect::<Vec<_>>()[0], ("Buoy", "Alt", false));
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "F9" }));
    let v = p.until("told", |v| v["says"][0] == 1);
    assert_eq!((press(&v, "every", "go"), press(&v, "unruly", "act")), (&json!("F8"), &json!("F9")));
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "F9", "sure": true }));
    p.until("they have changed", |v| press(v, "every", "go") == "F9" && press(v, "unruly", "act") == "F8");
    p.tell(json!({ "do": "key", "plugin": "unruly", "id": "act", "press": "Ctrl+Mouse4" }));
    let v = p.until("a press of its own", |v| press(v, "unruly", "act") == "Ctrl+Mouse4");
    assert!(v["keys"]["all"].as_array().unwrap().iter().any(|k| k["text"] == "Ctrl+侧键 1"));
    p.tell(json!({ "do": "key-swap", "plugin": "", "id": "walk", "with": "note" }));
    p.until("laid on the other", |v| press(v, "", "walk") == "Alt+J");
    p.tell(json!({ "do": "hold", "plugin": "" }));
    let v = p.until("all of these", |v| press(v, "", "walk") == "Alt+Shift+J");
    assert_eq!((press(&v, "every", "go"), press(&v, "unruly", "act"), press(&v, "", "mark")), (&json!("F9"), &json!("Ctrl+Mouse4"), &json!("Alt+Shift+P")));

    // A file that a plugin offers, where he wants it; and one that is not there.
    let to = home.0.join("进度.json");
    p.tell(json!({ "do": "export", "plugin": "every", "file": "red.png", "to": to }));
    p.until("saved", |v| v["says"][1] == "已导出");
    assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(home.0.join("plugins/place-every/every/red.png")).unwrap());
    p.tell(json!({ "do": "export", "plugin": "every", "file": "nothing.json", "to": to }));
    p.until("told", |v| v["says"][1] == "没有可以导出的");
    // A map of his own, for a friend.
    p.tell(json!({ "do": "map", "what": "new", "id": "", "name": "我的" }));
    fn list(at: &std::path::Path) -> Option<Value> { std::fs::read_dir(at).ok()?.flatten().map(|f| f.path()).find_map(|f| if f.is_dir() { list(&f) } else if f.ends_with("me/maps.json") { serde_json::from_slice(&std::fs::read(f).ok()?).ok() } else { None }) }
    let id = || list(&home.0)?["maps"].as_object()?.keys().find(|k| *k != "ours").cloned();
    // The page has nothing new to say of it here, where no plugin has places.
    let wait = |so: &dyn Fn() -> bool| { let t = Instant::now(); while !so() { assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(20)); } };
    // Read once: the file is written anew now and then, and is away for a moment.
    let new = std::cell::OnceCell::new();
    wait(&|| id().is_some_and(|i| new.set(i).is_ok()));
    p.tell(json!({ "do": "export", "to": home.0.join("我的.json"), "map": new.get(), "name": "我的" }));
    let file = home.0.join("我的.json");
    wait(&|| file.exists());
    let out: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!((&out["buoy"], &out["map"]["name"]), (&json!("map@1"), &json!("我的")));

    // The panels as they will look, larger when the player wants it so.
    p.tell(json!({ "do": "panels", "on": true }));
    let v = p.until("shown", |v| seat(v, BOTH)["panels"].as_array().is_some_and(|a| !a.is_empty()));
    let small = p.image(&seat(&v, BOTH)["panels"][0]["image"]);
    assert_eq!((seat(&v, BOTH)["panels"].as_array().unwrap().len(), seat(&v, BOTH)["panels"][0]["own"].clone()), (1, json!(false)));
    assert!(small.w > 40 && small.h > 15 && small.rgba.chunks(4).any(|p| p[3] == 0) && small.rgba.chunks(4).any(|p| p[3] > 200), "{}x{}", small.w, small.h);
    assert!(small.rgba.chunks(4).filter(|p| p[0] > 200 && p[1] < 40).count() > 100, "with its picture, though nothing is shown in the game");
    let (at, name) = (seat(&v, BOTH)["panels"][0]["at"].clone(), seat(&v, BOTH)["panels"][0]["name"].clone());
    assert_eq!((name, at["wide"].clone(), at["high"].clone()), (json!("panel"), json!(1920), json!(1080)), "called as its plugin.toml says");
    assert!((at["x"].as_i64().unwrap() - 108).abs() < 200 && (at["y"].as_i64().unwrap() - 108).abs() < 100, "{at}");
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "size": 1.5, "shade": 0.5 }));
    let v = p.until("larger", |v| seat(v, BOTH)["panels"][0]["own"] == true);
    let large = p.image(&seat(&v, BOTH)["panels"][0]["image"]);
    assert!((large.w as f32 / small.w as f32 - 1.5).abs() < 0.12, "{} after {}", large.w, small.w);
    let was = seat(&v, BOTH)["panels"][0]["at"]["x"].as_i64().unwrap();
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "x": 0.1, "size": 1.5 }));
    let v = p.until("moved", |v| seat(v, BOTH)["panels"][0]["x"].as_f64().is_some_and(|x| x > 0.05));
    let (now, unit) = (seat(&v, BOTH)["panels"][0]["at"]["x"].as_i64().unwrap(), seat(&v, BOTH)["panels"][0]["unit"].as_f64().unwrap());
    assert!((now - was - (unit * 0.1) as i64).abs() <= 2, "{was} {now}: the page can tell where it will be");
    // Locked it stays as it is, and is locked for whoever changes something else of it; a lock alone is no look of its own.
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "x": 0.1, "size": 1.5, "locked": true }));
    let v = p.until("locked", |v| seat(v, BOTH)["panels"][0]["locked"] == true);
    assert_eq!(seat(&v, BOTH)["panels"][0]["own"], true);
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "size": 1.0, "shade": 1.0, "x": 0.0, "y": 0.0 }));
    p.until("locked, as the plugin has it", |v| seat(v, BOTH)["panels"][0]["own"] == false && seat(v, BOTH)["panels"][0]["locked"] == true);
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p" }));
    p.until("as before", |v| seat(v, BOTH)["panels"][0]["own"] == false && seat(v, BOTH)["panels"][0]["locked"] == false);
    // Made small and seen again, the page still shows them.
    p.line.tell(Msg::Window(false));
    std::thread::sleep(Duration::from_millis(300));
    while p.news.try_recv().is_ok() {}
    p.last = Value::Null;
    p.line.tell(Msg::Window(true));
    p.until("seen again", |v| seat(v, BOTH)["panels"].as_array().is_some_and(|a| !a.is_empty()));
    p.tell(json!({ "do": "panels", "on": false }));
    p.until("gone", |v| seat(v, BOTH)["panels"] == json!([]));
    assert!(p.shelf.lock().unwrap().values().all(|w| matches!(w, Where::Disk(_))), "painted ones are not kept");

    p.tell(json!({ "do": "set", "plugin": "every", "id": "word", "value": "b" }));
    p.until("set", |v| plug(v, "every")["settings"][0]["value"] == "b");
    p.tell(json!({ "do": "remove", "id": "unruly" }));
    let v = p.until("away", |v| seat(v, "unruly").is_null() && offer(v, "silver", "unruly").is_null());
    assert!(!home.0.join("plugins/unruly").exists() && home.0.join("data/deleted/unruly/plugin.wasm").is_file(), "it may be the only copy there is");
    assert_eq!(plug(&v, "every")["stage"], "runs");
    assert!(p.screen.0.lock().unwrap().taken.is_empty(), "there is nothing to look at yet");
    assert!(p.guides.load(Relaxed), "it waits for the game, also without its window");

    // Nobody has to begin it: the game comes, and it is guided.
    p.screen.game(Game::Front);
    p.until("guided", |v| v["open"]["state"] == "front");
    assert!(p.guides.load(Relaxed));
    let begin = Instant::now();
    while p.screen.0.lock().unwrap().taken.is_empty() { assert!(begin.elapsed() < Duration::from_secs(10), "no picture"); std::thread::sleep(Duration::from_millis(50)); }
    // Closing the window does not end it.
    p.line.tell(Msg::Window(false));
    std::thread::sleep(Duration::from_millis(300));
    while p.news.try_recv().is_ok() {}
    p.screen.game(Game::Gone);
    assert!(p.news.recv_timeout(Duration::from_millis(1500)).is_err(), "nobody is there to hear it");
    p.line.tell(Msg::Window(true));
    p.until("back", |v| v["open"]["state"] == "gone");
    // With the last one switched off there is nothing to do; it stays on the PC.
    p.tell(json!({ "do": "use", "id": BOTH, "on": false }));
    let v = p.until("ended", |v| v["open"]["state"] == "off");
    assert_eq!((offer(&v, "silver", BOTH)["on"].clone(), p.guides.load(Relaxed), home.0.join("plugins/place-every/every/plugin.wasm").is_file()), (json!(false), false, true));
    let n = p.screen.0.lock().unwrap().taken.len();
    p.screen.game(Game::Front);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(p.screen.0.lock().unwrap().taken.len(), n, "ended is ended");
    p.tell(json!({ "do": "use", "id": BOTH, "on": true }));
    p.until("at work again", |v| v["open"]["state"] == "front" && plug(v, "every")["stage"] == "runs");
    p.end();

    // The next time everything is as it was left.
    let mut p = open(&home);
    let v = p.until("there", |v| v["games"].is_array());
    assert_eq!((&v["last"], &offer(&v, "silver", BOTH)["home"], v["games"][0]["last"].as_u64().unwrap() > 0), (&json!("silver"), &json!(["全部", 1.0, "n"]), true));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| plug(v, "every")["stage"] == "runs");
    assert_eq!((press(&v, "every", "go"), press(&v, "", "walk"), &offer(&v, "silver", "unruly"), &plug(&v, "every")["settings"][0]["value"], &seat(&v, BOTH)["fetch"][0]["on"]), (&json!("F9"), &json!("Alt+Shift+J"), &&Value::Null, &json!("b"), &Value::Null));
    p.end();
}

/// The game that is played is the one that is open, whichever the window shows, and also without a window.
#[test]
fn the_game_in_front_is_the_one_that_is_open() {
    let home = home();
    let f = plugin("reader");
    let toml = std::fs::read_to_string(f.0.join("plugin.toml")).unwrap().replace("\r\n", "\n");
    let toml = toml.split("[[screen]]").next().unwrap().replace("id = \"reader\"", "id = \"far\"").replace("awake-on = [\"silver:walking\"]\n", "").replace("id = \"silver\"", "id = \"far\"").replace("Made-up game", "Far game");
    home.put("plugins/far/plugin.toml", toml.as_bytes());
    home.put("plugins/far/plugin.wasm", &std::fs::read(f.0.join("plugin.wasm")).unwrap());
    let mut p = open(&home);
    let front = |p: &Page, t: &str| *p.faced.lock().unwrap() = Some(t.into());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| v["open"]["game"] == "silver");
    front(&p, "Far game");
    p.until("the other", |v| v["open"]["game"] == "far" && v["last"] == "far" && v["open"]["state"] != "off");
    p.line.tell(Msg::Window(false));
    front(&p, "Made-up game");
    std::thread::sleep(Duration::from_millis(2500));
    while p.news.try_recv().is_ok() {}
    p.last = Value::Null;
    p.line.tell(Msg::Window(true));
    assert_eq!(p.until("told", |v| !v["open"].is_null())["open"]["game"], "silver");
    // One without a plugin that is on is nobody's business.
    p.tell(json!({ "do": "use", "id": "far", "on": false }));
    front(&p, "Far game");
    std::thread::sleep(Duration::from_millis(2500));
    p.tell(json!({ "do": "say", "text": "x" }));
    assert_eq!(p.until("said", |v| v["says"][1] == "x")["open"]["game"], "silver");
    p.end();
}

/// A game whose plugin has to fetch a map first: nothing starts without it, then all at once. From us it comes with the game; somebody else's asks.
#[test]
fn a_map_comes_first() {
    let home = home();
    let file = "plugins/place-every/place/plugin.toml";
    let toml = std::fs::read_to_string(home.0.join(file)).unwrap();
    let source = |from: &str| format!("{toml}\n[[data]]\nid = \"m\"\nname = \"地图\"\nfrom = [{from}]\nlist = \"map.txt\"\nwhole = true\n");
    home.put("plugins/place-every/place/map.txt", b"map/one\t1\nmap/two\t2\n");
    let fetch = |on: Value, missing: u32, all: u32| json!({ "plugin": "place", "name": "地图", "from": "example.org", "live": null, "on": on, "whole": "地图", "all": all, "missing": missing, "got": null, "why": null, "parts": [{ "name": "地图", "whole": true, "all": 2, "here": 2, "bytes": 2, "failed": 0, "busy": false }] });
    let waits = |v: &Value| ["place", "every"].iter().all(|id| plug(v, id)["stage"] == "starts");

    // Somebody else's: nothing is asked for before the player says so.
    home.put("plugins/place-every/every/files.txt", b"");
    home.put(file, source("\"https://example.org/m\"").as_bytes());
    ours(&home);
    origin(&home, BOTH, Via::Import);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("asked", |v| seat(v, BOTH)["fetch"][0]["missing"] == 2 && !v["open"]["plugins"].as_array().unwrap().is_empty());
    assert_eq!((&seat(&v, BOTH)["fetch"][0]["on"], waits(&v), home.0.join("data/plugins/place-every/place/data/m/map").exists()), (&Value::Null, true, false));
    p.end();

    std::fs::remove_file(home.0.join("plugins/place-every/every/files.txt")).unwrap();
    // Ours, and he has chosen it, but nobody has it: when the player wants it at once again, not only after half a minute.
    home.put(file, source("\"https://shop.test/late\"").as_bytes());
    ours(&home);
    let store = Store::new();
    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("asked too", |v| seat(v, BOTH)["fetch"][0]["missing"] == 2);
    // Which map he wants he says before any has come, and it is kept.
    assert_eq!((&seat(&v, BOTH)["maps"]["now"], &seat(&v, BOTH)["fetch"][0]["on"]), (&json!(""), &Value::Null));
    p.tell(json!({ "do": "map", "what": "take", "id": "ours" }));
    p.until("chosen", |v| seat(v, BOTH)["maps"]["now"] == "ours" && seat(v, BOTH)["fetch"][0]["on"].is_null());
    p.tell(json!({ "do": "fetch", "plugin": "place", "on": true }));
    let v = p.until("failed", |v| seat(v, BOTH)["fetch"][0]["why"].is_string());
    assert!(waits(&v) && seat(&v, BOTH)["fetch"][0]["on"] == true && seat(&v, BOTH)["fetch"][0]["why"].as_str().unwrap().contains("404"));
    for f in ["late/1", "late/2"] { store.put(f, b"map"); }
    p.tell(json!({ "do": "again", "plugin": "place" }));
    p.until("tried again", |v| plug(v, "place")["stage"] == "runs" && seat(v, BOTH)["fetch"][0]["why"].is_null());
    p.end();
    std::fs::remove_dir_all(home.0.join("data/plugins/place-every/place/data")).unwrap();

    // The second address has it.
    home.put(file, source("\"https://example.org/missing\", \"https://example.org/m\"").as_bytes());
    ours(&home);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("begun", |v| plug(v, "every")["stage"] == "runs" && plug(v, "place")["stage"] == "runs");
    assert_eq!((&seat(&v, BOTH)["fetch"][0], &seat(&v, BOTH)["maps"]["now"]), (&fetch(json!(true), 0, 0), &json!("ours")));
    assert!(["one", "two"].iter().all(|f| home.0.join("data/plugins/place-every/place/data/m/map").join(f).is_file()));
    p.end();

    // Something to spare that nobody has keeps no plugin waiting.
    home.put("plugins/place-every/place/more.txt", b"high\n");
    home.put(file, format!("{}\n[[data]]\nid = \"h\"\nname = \"高度\"\nfrom = \"https://example.org/missing\"\nlist = \"more.txt\"\nwhole = true\nspare = true\n", source("\"https://example.org/m\"")).as_bytes());
    ours(&home);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("begun without it", |v| plug(v, "place")["stage"] == "runs" && plug(v, "every")["stage"] == "runs");
    p.end();
}

/// What the window shows behind everything.
#[test]
fn grounds() {
    let home = home();
    home.put("mine.png", &png(40, 20, &[120; 800]));
    home.put("no picture.png", b"nothing");
    let mut p = open(&home);
    let ground = |file: &str| json!({ "do": "ground", "game": "silver", "how": "own", "file": home.0.join(file) });
    p.tell(ground("no picture.png"));
    let v = p.until("told", |v| v["says"][0] == 1);
    assert_eq!((&v["games"][0]["picture"], &v["games"][0]["ground"]), (&Value::Null, &json!("art")));
    p.tell(ground("mine.png"));
    let v = p.until("mine", |v| !v["games"][0]["picture"].is_null());
    assert_eq!((p.image(&v["games"][0]["picture"]).w, &v["games"][0]["ground"]), (40, &json!("own")));
    p.tell(json!({ "do": "ground", "game": "silver", "how": "none" }));
    p.until("none", |v| v["games"][0]["picture"].is_null());
    p.end();
    assert!(home.0.join("data/program.json").exists());
}

/// A picture by the game's makers comes from their server and stays; without it the game as it was seen last stands in.
#[test]
fn pictures_of_the_games() {
    let (home, store) = (home(), Store::new());
    // As it was kept before there were any.
    home.put("data/program.json", br#"{"games":{"silver":{"ground":"last"}}}"#);
    home.put("data/games/silver/last.png", &png(30, 20, &[90; 600]));
    let list = |serial: u64, silver: &[&str]| {
        let art = |all: &[&str]| all.iter().map(|a| json!({ "url": format!("https://shop.test/{a}"), "eye": "10% 20%" })).collect::<Vec<_>>();
        store.list(json!({ "serial": serial, "games": [
            { "id": "silver", "name": "银", "packs": [{ "id": "every" }], "art": art(silver) },
            { "id": "gold", "name": "金", "packs": [{ "id": "every" }], "art": art(&["nowhere.png"]) }] }));
    };
    let shop = |v: &Value, i: usize, k: &str| v["games"][i][k].clone();
    let files = || std::fs::read_dir(home.0.join("data/pictures")).into_iter().flatten().flatten().count();
    store.put("page.png", b"<html>");
    store.put("one.png", &png(40, 20, &[120; 800]));
    list(1, &["page.png", "one.png"]);
    let mut p = open_with(&home, &store, &Again::default());
    let v = p.until("the last picture", |v| v["games"][0]["picture"].is_string());
    assert_eq!((p.image(&v["games"][0]["seen"]).w, &v["games"][0]["ground"]), (30, &json!("art")));
    let v = p.until("the picture", |v| shop(v, 0, "eye").is_string());
    assert_eq!((p.image(&v["games"][0]["picture"]).w, p.image(&v["games"][0]["seen"]).w, shop(&v, 0, "eye")), (40, 30, json!("10% 20%")));
    assert_eq!((shop(&v, 1, "picture"), files()), (Value::Null, 1), "nobody has one of the other game");
    p.tell(json!({ "do": "ground", "game": "silver", "how": "seen" }));
    let v = p.until("the game itself", |v| v["games"][0]["ground"] == "seen");
    assert_eq!(p.image(&v["games"][0]["picture"]).w, 30);
    p.tell(json!({ "do": "ground", "game": "silver", "how": "art" }));
    p.until("as before", |v| v["games"][0]["ground"] == "art");

    // The list names another one: the old stays until that is there, and then goes.
    list(2, &["two.png"]);
    p.tell(json!({ "do": "look" }));
    let v = p.until("the second list", |v| v["shop"]["looks"] == false && shop(v, 0, "eye") == "");
    assert_eq!(p.image(&shop(&v, 0, "picture")).w, 40);
    store.put("two.png", &png(50, 20, &[120; 1000]));
    let old = shop(&v, 0, "picture");
    let begin = Instant::now();
    // Asked for anew whenever the plaza is opened.
    while shop(&p.last, 0, "picture") == old { assert!(begin.elapsed() < Duration::from_secs(10)); p.tell(json!({ "do": "plaza" })); std::thread::sleep(Duration::from_millis(100)); while let Ok(t) = p.news.try_recv() { p.last = serde_json::from_str(&t).unwrap(); } }
    assert_eq!((p.image(&shop(&p.last, 0, "picture")).w, files()), (50, 1));
    p.end();

    // It is there the next time, also without a network.
    store.files.lock().unwrap().clear();
    let mut p = open_with(&home, &store, &Again::default());
    let v = p.until("there", |v| v["games"][0]["eye"].is_string());
    assert_eq!(p.image(&v["games"][0]["picture"]).w, 50);
    p.end();
}

/// A file that cannot be read is set aside, and the program begins as if there was none.
#[test]
fn what_a_game_has_no_use_for_is_not_listed() {
    let home = home();
    let change = |id: &str, all: &[(&str, &str)]| {
        let file = home.0.join(format!("plugins/{}/plugin.toml", full(id)));
        let toml = all.iter().fold(std::fs::read_to_string(&file).unwrap(), |t, (from, to)| { assert!(t.contains(from), "{from}"); t.replace(from, to) });
        std::fs::write(&file, toml).unwrap();
    };
    // Another plugin of the game gives one of them as it starts: it says nothing to this one.
    change("unruly", &[("gives = [\"items@1\"]", "gives = [\"map@1\"]")]);
    change("every", &[("uses = [\"route@1\"]", "uses = [\"route@1\", \"places@1\", \"map@1\"]"), ("default = \"F8\"", "default = \"F8\"\nwith = \"places@1\""), ("default = \"a\"", "default = \"a\"\nwith = \"map@1\"")]);
    ours(&home);
    let mut p = open(&home);
    p.there.lock().unwrap().push("Made-up game".into());
    p.tell(json!({ "do": "hello" }));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "every")["stage"] == "runs" && plug(v, "unruly")["stage"] == "runs" && plug(v, "every")["settings"] == json!([]));
    p.until("his key, whatever the game has", |v| press(v, "every", "go") == "F8");
    p.end();
}

#[test]
fn spoilt_settings() {
    let home = home();
    home.put("data/program.json", b"{");
    let mut p = open(&home);
    p.until("told", |v| v["healed"] == "设置坏了，没能恢复" && v["games"][0]["id"] == "silver");
    p.end();
    assert_eq!(std::fs::read(home.0.join("data/program.damaged")).unwrap(), b"{");
}

/// The power fails and spoils his settings, his keys and his number for what he shares: they come back, and he hears of it once.
#[test]
fn what_is_broken_is_healed_and_said_once() {
    let home = home();
    let me = json!({ "me": "ab".repeat(32) }).to_string();
    home.put("data/program.json", br#"{"games":{"silver":{"ground":"none"}}}"#);
    home.put("data/keys.json", br#"{"of":{"place-every/every/go":"F7"}}"#);
    home.put("data/commons/me.json", me.as_bytes());
    let mut p = open(&home);
    p.until("as it was", |v| v["games"][0]["ground"] == "none" && v["healed"] == "");
    p.end();
    for f in ["program", "keys", "commons/me"] { for e in ["json", "old"] { home.put(&format!("data/{f}.{e}"), b"{"); } }
    let mut p = open(&home);
    let v = p.until("told", |v| v["healed"] != "");
    assert!(v["healed"].as_str().unwrap().starts_with("设置、按键、分享坏了，已恢复到 "), "{}", v["healed"]);
    assert_eq!((&v["games"][0]["ground"], press(&v, "every", "go")), (&json!("none"), &json!("F7")));
    p.tell(json!({ "do": "healed", "text": v["healed"] }));
    p.until("heard", |v| v["healed"] == "");
    p.end();
    let kept: Value = serde_json::from_slice(&std::fs::read(home.0.join("data/commons/me.json")).unwrap()).unwrap();
    assert_eq!(kept["me"], "ab".repeat(32));
    let mut p = open(&home);
    assert_eq!(p.until("again", |v| v["games"][0]["ground"] == "none")["healed"], "");
    p.end();
}

#[test]
fn what_could_not_be_written_is_tried_again() {
    let home = home();
    let mut p = open(&home);
    p.until("open", |v| press(v, "every", "go") == "F8");
    // In the place of the new file.
    let (stands, file) = (home.0.join("data/keys.new"), home.0.join("data/keys.json"));
    std::fs::create_dir_all(&stands).unwrap();
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "F6" }));
    p.until("it holds", |v| press(v, "every", "go") == "F6" && v["says"] == json!([1, buoy::files::FULL, 0]));
    let there = || std::fs::read_to_string(&file).is_ok_and(|t| t.contains("F6"));
    assert!(!there());
    std::fs::remove_dir(&stands).unwrap();
    let begin = Instant::now();
    while !there() { assert!(begin.elapsed() < Duration::from_secs(15)); std::thread::sleep(Duration::from_millis(100)); }
    p.end();
    let mut p = open(&home);
    p.until("kept", |v| press(v, "every", "go") == "F6");
    p.end();
}

/// Buoy stays on for days, always with the same game: each day has its copies, of how everything was before he played on.
#[test]
fn every_day_has_its_backup() {
    let home = home();
    home.put("data/program.json", b"{}");
    home.put("data/plugins/place-every/every/settings.json", br#"{"word":"a"}"#);
    let ahead = Arc::new(AtomicU64::new(0));
    let mut p = open_later(&home, &Store::new(), &Again::default(), false, Journal::default(), channel().0, ahead.clone());
    let days = [0, 1].map(|n| buoy::me::day(clock() + n * 86_400_000));
    let copy = |whose: &str, day: &str| std::fs::read(home.0.join("data/backup").join(day).join(format!("{whose} {}.zip", env!("CARGO_PKG_VERSION")))).ok().map(|b| buoy::me::unzip(&b).unwrap());
    let own = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap()["maps"].as_object().unwrap().keys().filter(|k| *k != "ours").count();
    // For a moment it is away while it is written anew.
    let maps = || std::fs::read(home.0.join("data/plugins/place-every/me/maps.json")).map_or(0, |b| own(&b));
    let wait = |what: &str, so: &dyn Fn() -> bool| { let t = Instant::now(); while !so() { assert!(t.elapsed() < Duration::from_secs(20), "not {what}"); std::thread::sleep(Duration::from_millis(20)); } };
    p.screen.game(Game::Gone);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "every")["stage"] == "runs");
    assert!([BOTH, "Buoy"].iter().all(|w| copy(w, &days[0]).is_some()), "the day it began on");
    p.screen.game(Game::Front);
    p.until("played", |v| v["open"]["state"] == "front");
    p.tell(json!({ "do": "map", "what": "new", "id": "", "name": "第一天" }));
    wait("kept", &|| maps() == 1);
    // Past midnight he still plays, and nothing holds that up.
    ahead.store(86_400_000, Relaxed);
    std::thread::sleep(Duration::from_millis(1500));
    assert!([BOTH, "Buoy"].iter().all(|w| copy(w, &days[1]).is_none()));
    p.screen.game(Game::Gone);
    p.until("left", |v| v["open"]["state"] == "gone");
    wait("copied", &|| [BOTH, "Buoy"].iter().all(|w| copy(w, &days[1]).is_some()));
    p.screen.game(Game::Front);
    p.until("played again", |v| v["open"]["state"] == "front");
    p.tell(json!({ "do": "map", "what": "new", "id": "", "name": "第二天" }));
    wait("kept too", &|| maps() == 2);
    p.end();
    let had = copy(BOTH, &days[1]).unwrap();
    assert_eq!(own(&had.iter().find(|f| f.0 == "maps.json").unwrap().1), 1, "all of the first day, and nothing of the second");
}

fn offer<'a>(v: &'a Value, game: &str, id: &str) -> &'a Value {
    v["games"].as_array().and_then(|a| a.iter().find(|g| g["id"] == game)).and_then(|g| g["plugins"].as_array()?.iter().find(|p| p["id"] == id)).unwrap_or(&Value::Null)
}

/// The example for silver, or for a second game that is called gold.
struct Parts { home: Folder }
impl Parts {
    fn new() -> Parts { Parts { home: home() } }
    fn of(&self, id: &str, f: &str) -> Vec<u8> { std::fs::read(self.home.0.join("plugins").join(full(id)).join(f)).unwrap() }
    fn all(&self, gold: bool) -> Vec<(&'static str, String, Vec<u8>)> {
        ["place", "every"].map(|p| { let t = String::from_utf8(self.of(p, "plugin.toml")).unwrap(); (p, if gold { t.replace("id = \"silver\"", "id = \"gold\"").replace("Made-up game", "Other game") } else { t }, self.of(p, "plugin.wasm")) }).to_vec()
    }
}

/// What is asked for while something else still comes is there in the end, and nothing that was not asked for.
#[test]
fn many_downloads_at_once() {
    let (parts, store) = (Parts::new(), Store::new());
    let games = |g: &str, name: &str, packs: [&str; 2]| json!({ "id": g, "name": name, "packs": packs.map(|p| json!({ "id": p })) });
    store.list(json!({ "serial": 1,
        "plugins": [store.pack("one", "1.0", &parts.all(false)), store.pack("two", "1.0", &parts.all(false)), store.pack("three", "1.0", &parts.all(true)), store.pack("four", "1.0", &parts.all(true))],
        "games": [games("silver", "银", ["one", "two"]), games("gold", "金", ["three", "four"])] }));
    let of = |v: &Value, k: &str| [("silver", "one"), ("silver", "two"), ("gold", "three"), ("gold", "four")].map(|(g, i)| offer(v, g, i)[k].clone());
    let quiet = |v: &Value| of(v, "done").iter().all(Value::is_null);
    let has = |v: &Value| of(v, "there").map(|t| t == true);
    for (held, asks, there) in [("/one/", ["two", "one"], [true, true, false, false]), ("/three/", ["one", "three"], [true, false, true, false]), ("@", ["four", "two"], [false, true, false, true])] {
        let home = Folder::new("many");
        let mut p = open_with(&home, &store, &Again::default());
        p.until("listed", |v| v["games"].as_array().is_some_and(|g| g.len() == 2));
        *store.held.lock().unwrap() = held;
        for id in asks { p.tell(json!({ "do": "get", "id": id })); }
        if held == "@" { p.until("coming", |v| of(v, "done").iter().filter(|d| d.is_number()).count() == 2); } else { p.until("the other one is there", |v| has(v).iter().filter(|t| **t).count() == 1); }
        *store.held.lock().unwrap() = "";
        assert_eq!(has(&p.until("all there", |v| quiet(v) && has(v).iter().filter(|t| **t).count() == 2)), there);
        p.end();
    }
}

/// A new version of which one file cannot be had: the old one stays, and the next time, even after the program was closed, only that file comes.
#[test]
fn a_download_that_breaks_off_goes_on() {
    let (parts, store) = (Parts::new(), Store::new());
    let list = |serial: u64, version: &str| store.list(json!({ "serial": serial, "plugins": [store.pack(BOTH, version, &parts.all(false))], "games": [{ "id": "silver", "name": "银", "packs": [{ "id": BOTH }] }] }));
    let there = |v: &Value| offer(v, "silver", BOTH)["there"] == true && offer(v, "silver", BOTH)["done"].is_null();
    let version = |home: &Folder| std::fs::read_to_string(home.0.join("plugins").join(BOTH).join("plugin.toml")).unwrap().lines().find(|l| l.starts_with("version")).unwrap().to_string();
    let (home, again) = (Folder::new("breaks-off"), Again::default());
    list(1, "1.0");
    let mut p = open_with(&home, &store, &again);
    p.until("listed", |v| !offer(v, "silver", BOTH).is_null());
    p.tell(json!({ "do": "get", "id": BOTH }));
    p.until("there", there);

    list(2, "1.1");
    let toml = store.files.lock().unwrap().remove("https://shop.test/place-every/1.1@plugin.toml").unwrap();
    // Nobody has a use for this any more.
    home.put("data/new/gone/x", b"x");
    p.tell(json!({ "do": "look" }));
    p.until("news", |v| v["shop"]["news"] == 1);
    p.tell(json!({ "do": "renew" }));
    let v = p.until("told", |v| offer(v, "silver", BOTH)["why"].is_string());
    assert!(offer(&v, "silver", BOTH)["why"].as_str().unwrap().contains("1 of 5 files") && offer(&v, "silver", BOTH)["there"] == true, "{v:#}");
    assert!(version(&home).contains("1.0") && home.0.join("data/new/place-every/every/plugin.wasm").is_file());
    p.end();

    let mut p = open_with(&home, &store, &again);
    p.until("news again", |v| v["shop"]["news"] == 1);
    assert!(home.0.join("data/new/place-every/every/plugin.wasm").is_file() && !home.0.join("data/new/gone").exists());
    // Now the server has only what was missing.
    { let mut files = store.files.lock().unwrap(); files.retain(|n, _| !n.contains("/1.1@")); files.insert("https://shop.test/place-every/1.1@plugin.toml".into(), toml); }
    p.tell(json!({ "do": "renew" }));
    p.until("renewed", |v| v["shop"]["news"] == 0 && there(v));
    assert!(version(&home).contains("1.1") && !home.0.join("data/new/place-every").exists());
    p.end();

    // A new program brings its plugins along at its first start; later the player says when.
    let kept = home.0.join("data/program.json");
    let mut k: Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    k["with"] = json!("0.0.1");
    std::fs::write(&kept, k.to_string()).unwrap();
    list(3, "1.2");
    let mut p = open_with(&home, &store, &again);
    p.until("come along", |v| offer(v, "silver", BOTH)["version"] == "1.2" && there(v));
    p.end();
    let (p, begin) = (open_with(&home, &store, &again), Instant::now());
    while std::fs::read_to_string(&kept).unwrap().contains("\"0.0.1\"") { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.end();
    list(4, "1.3");
    let mut p = open_with(&home, &store, &again);
    p.tell(json!({ "do": "look" }));
    p.until("news", |v| v["shop"]["news"] == 1);
    std::thread::sleep(Duration::from_millis(300));
    p.end();
    assert!(version(&home).contains("1.2"));
}

/// What he had in all games stays in each, and a controller has nothing until he sets it.
#[test]
fn a_controller_has_keys_of_its_own() {
    let home = home();
    home.put("data/keys.json", br#"{"held":"Ctrl+Alt","of":{"place-every/every/go":"K"}}"#);
    let mut p = open(&home);
    let buttons = |v: &Value, plugin: &str, id: &str| key(v, plugin, id)["buttons"].clone();
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("the controller is there", |v| v["keys"]["pad"] == "playstation" && v["keys"]["game"] == "silver");
    assert_eq!((buttons(&v, "every", "go"), press(&v, "every", "go"), press(&v, "", "walk")), (json!(0), &json!("Ctrl+Alt+K"), &json!("Ctrl+Alt+R")));
    p.tell(json!({ "do": "buttons", "plugin": "every", "id": "go", "press": 17 }));
    p.until("LB and A", |v| buttons(v, "every", "go") == 17);
    // A alone is a part of it, and belongs to somebody else.
    p.tell(json!({ "do": "buttons", "plugin": "", "id": "walk", "press": 1 }));
    let v = p.until("told", |v| v["says"][0] == 1);
    assert_eq!((buttons(&v, "every", "go"), buttons(&v, "", "walk")), (json!(17), json!(0)));
    p.tell(json!({ "do": "buttons", "plugin": "", "id": "walk", "press": 1, "sure": true }));
    p.until("with his word", |v| buttons(v, "every", "go") == 0 && buttons(v, "", "walk") == 1);
    p.end();
    let mut p = open(&home);
    let v = p.until("they are kept", |v| buttons(v, "", "walk") == 1);
    assert_eq!((press(&v, "every", "go"), buttons(&v, "every", "go")), (&json!("Ctrl+Alt+K"), json!(0)));
    // Each side goes back to its beginning alone, and one plugin alone.
    p.tell(json!({ "do": "keys-first", "plugin": "every" }));
    let v = p.until("the keys are as at first", |v| press(v, "every", "go") == "F8");
    assert_eq!((press(&v, "", "walk"), buttons(&v, "", "walk")), (&json!("Ctrl+Alt+R"), json!(1)));
    p.tell(json!({ "do": "keys-first", "plugin": "", "pad": true }));
    p.until("so is the controller", |v| buttons(v, "", "walk") == 0);
    p.end();
}

/// On a phone: only the game that its plugin knows there, no keys, and the program for phones.
#[test]
fn the_plaza_of_a_phone() {
    let (parts, store) = (Parts::new(), Store::new());
    let mut both = store.pack(BOTH, "1.0", &parts.all(false));
    both["phone"] = json!(true);
    let program = |name: &str, version: &str| json!({ "version": version, "from": ["https://shop.test"], "files": [store.put(&format!("buoy/{version}@{name}"), name.as_bytes())] });
    let art = json!([{ "url": "https://shop.test/art.png" }]);
    store.put("art.png", &png(40, 20, &[120; 800]));
    store.list(json!({ "serial": 1, "program": program("buoy.exe", "99.0"), "phone": program("buoy.apk", "98.0"), "plugins": [both, store.pack("other", "1.0", &parts.all(true))],
        "games": [{ "id": "gold", "name": "金", "packs": [{ "id": "other" }], "art": art }, { "id": "silver", "name": "银", "packs": [{ "id": BOTH }], "art": art }] }));
    let (home, again) = (Folder::new("phone"), Again::default());
    let mut p = open_all(&home, &store, &again, true, Journal::default(), channel().0);
    let v = p.until("listed", |v| v["games"].as_array().is_some_and(|g| !g.is_empty()));
    assert_eq!((v["games"].as_array().unwrap().len(), &v["games"][0]["id"], &v["shop"]["program"]["new"], &v["shop"]["known"]), (1, &json!("silver"), &json!("98.0"), &json!(true)));
    p.until("its picture", |v| v["games"][0]["picture"].is_string());
    p.tell(json!({ "do": "get", "id": BOTH }));
    p.until("there", |v| offer(v, "silver", BOTH)["there"] == true);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("runs", |v| plug(v, "every")["stage"] == "runs");
    assert_eq!(v["keys"], Value::Null);
    p.tell(json!({ "do": "renew", "what": "program" }));
    let begin = Instant::now();
    while *again.lock().unwrap() == 0 { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    let pictures: Vec<String> = std::fs::read_dir(home.0.join("data/pictures")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    assert!(matches!(&pictures[..], [one] if one.starts_with("silver-")), "of a game that is not offered here none is fetched: {pictures:?}");
    assert!(home.0.join("buoy.apk").exists() && !home.0.join("buoy.exe").exists());
    p.end();
}

/// From an empty folder to a game that is guided, and back: what the plaza does.
#[test]
fn the_plaza() {
    let (parts, store) = (Parts::new(), Store::new());
    let games = json!([
        { "id": "silver", "name": "银", "packs": [{ "id": BOTH, "tags": ["collect"] }] },
        { "id": "gold", "name": "金", "packs": [{ "id": "other" }] },
        { "id": "none", "name": "无", "packs": [] },
    ]);
    let plugins = |both: &str| json!([store.pack(BOTH, both, &parts.all(false)), store.pack("other", "1.0", &parts.all(true))]);
    store.list(json!({ "serial": 5, "plugins": plugins("1.0"), "games": games }));

    let (home, again) = (Folder::new("empty"), Again::default());
    let mut p = open_with(&home, &store, &again);
    // It looks by itself. Every game with a plugin is there at once, and nothing of it has been fetched.
    let v = p.until("listed", |v| v["games"].as_array().is_some_and(|g| g.len() == 2));
    assert_eq!((&offer(&v, "silver", BOTH)["there"], &offer(&v, "silver", BOTH)["tags"], &v["shop"]["news"], &v["shop"]["program"]["new"]), (&json!(false), &json!(["collect"]), &json!(0), &Value::Null));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("its page", |v| v["last"] == "silver" && v["open"].is_null());
    assert!(std::fs::read_dir(home.0.join("plugins")).map_or(true, |mut d| d.next().is_none()), "to look into a game fetches nothing");

    *store.held.lock().unwrap() = "@";
    p.tell(json!({ "do": "get", "id": BOTH }));
    p.until("coming", |v| offer(v, "silver", BOTH)["done"].is_number());
    *store.held.lock().unwrap() = "";
    // The game was waiting for it.
    let v = p.until("runs", |v| plug(v, "every")["stage"] == "runs" && offer(v, "silver", BOTH)["done"].is_null());
    assert_eq!((&offer(&v, "silver", BOTH)["there"], &offer(&v, "gold", "other")["there"]), (&json!(true), &json!(false)));

    // One for a second game comes and goes, and the open one hears nothing of it.
    p.tell(json!({ "do": "get", "id": "other" }));
    p.until("there too", |v| offer(v, "gold", "other")["there"] == true);
    p.tell(json!({ "do": "remove", "id": "other" }));
    let v = p.until("gone", |v| offer(v, "gold", "other")["there"] == false);
    assert!(home.0.join("plugins").join(BOTH).is_dir() && !home.0.join("plugins/other").exists() && !home.0.join("data/deleted").exists());
    assert_eq!((&plug(&v, "every")["stage"], v["games"].as_array().unwrap().len()), (&json!("runs"), 2), "the open game goes on");

    // A new version of one that runs: it is replaced under way.
    store.list(json!({ "serial": 6, "plugins": plugins("1.1"), "games": games }));
    p.tell(json!({ "do": "look" }));
    let v = p.until("news", |v| v["shop"]["news"] == 1);
    assert_eq!(offer(&v, "silver", BOTH)["new"], true);
    p.tell(json!({ "do": "renew" }));
    let v = p.until("renewed", |v| v["shop"]["news"] == 0 && plug(v, "every")["stage"] == "runs");
    assert_eq!(offer(&v, "silver", BOTH)["version"], "1.1");
    // An old list from a slow server changes nothing.
    store.list(json!({ "serial": 4, "plugins": [], "games": [] }));
    p.tell(json!({ "do": "look" }));
    let v = p.until("looked", |v| v["shop"]["looks"] == false);
    assert_eq!(v["games"].as_array().unwrap().len(), 2);

    // The program itself.
    home.put("buoy.exe", b"old");
    let mut exe = store.put("buoy/99@buoy.exe", b"new");
    store.list(json!({ "serial": 7, "plugins": plugins("1.1"), "games": games, "program": { "version": "99.0", "from": ["https://shop.test"], "files": [exe] } }));
    p.tell(json!({ "do": "look" }));
    p.until("a new program", |v| v["shop"]["program"]["new"] == "99.0");
    p.tell(json!({ "do": "renew", "what": "program" }));
    let begin = Instant::now();
    while *again.lock().unwrap() == 0 { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    assert_eq!((std::fs::read(home.0.join("buoy.exe")).unwrap(), std::fs::read(home.0.join("buoy.exe.old")).unwrap()), (b"new".to_vec(), b"old".to_vec()));
    // One that is not what the list says is not taken.
    exe["sha256"] = json!(sha(b"else"));
    store.list(json!({ "serial": 8, "plugins": plugins("1.1"), "games": games, "program": { "version": "99.1", "from": ["https://shop.test"], "files": [exe] } }));
    p.tell(json!({ "do": "look" }));
    p.until("listed", |v| v["shop"]["program"]["new"] == "99.1");
    p.tell(json!({ "do": "renew", "what": "program" }));
    p.until("told", |v| v["shop"]["program"]["why"].is_string());
    assert_eq!((std::fs::read(home.0.join("buoy.exe")).unwrap(), *again.lock().unwrap()), (b"new".to_vec(), 1));

    // All away again; what the player has done stays.
    let kept = home.0.join("data/plugins/place-every/every/store");
    let had = std::fs::read_dir(home.0.join("data/plugins/place-every/every")).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>();
    p.tell(json!({ "do": "remove", "id": BOTH }));
    p.until("empty", |v| offer(v, "silver", BOTH)["there"] == false && v["open"]["plugins"].as_array().is_none_or(Vec::is_empty));
    assert!(std::fs::read_dir(home.0.join("plugins")).unwrap().next().is_none() && !home.0.join("data/plugins/place-every/every/compiled.bin").exists(), "{had:?} {kept:?}");
    p.end();
    // Without a network it is as it was known last, and the old program is cleared away.
    store.files.lock().unwrap().clear();
    let mut p = open_with(&home, &store, &again);
    p.tell(json!({ "do": "look" }));
    let v = p.until("told", |v| v["shop"]["why"].is_string());
    assert_eq!(v["shop"]["known"], json!(true), "from the last time");
    assert_eq!((v["games"].as_array().unwrap().len(), home.0.join("buoy.exe.old").exists()), (2, false));
    p.end();
}

/// What is new is known from the list, until the player does not want to see it again; and then until there is something newer. Who begins
/// has nothing behind him: all of it counts as seen. What a later program brings is told as that, and is unread only when he has it.
/// The program's own news stand among them, also before there is a list.
#[test]
fn what_is_new() {
    let of = |v: &Value, title: &str| v["notes"]["all"].as_array().unwrap().iter().find(|n| n["title"] == title).cloned().unwrap_or_default();
    let (home, store, again) = (Folder::new("notes"), Store::new(), Again::default());
    let note = |program: &str, title: &str| json!({ "program": program, "title": title, "date": "2026-12-29", "text": ["a line"] });
    let list = |serial: u32, notes: Value| store.list(json!({ "serial": serial, "notes": notes }));
    list(1, json!([note("99.0", "later"), note("0.1.0", "first")]));
    let mut p = open_with(&home, &store, &again);
    let v = p.until("listed", |v| v["shop"]["known"] == true);
    let (later, first) = (of(&v, "later"), of(&v, "first"));
    assert_eq!((&later["later"], &later["read"], &first["later"], &first["read"], &v["notes"]["quiet"]), (&json!(true), &json!(false), &Value::Null, &json!(true), &json!(true)), "nothing opens at the first start, and that of a later program waits for it");
    p.tell(json!({ "do": "read", "on": false }));
    p.until("wanted", |v| v["notes"]["quiet"] == false && of(v, "first")["read"] == false);
    p.tell(json!({ "do": "read", "on": true }));
    p.until("quiet", |v| v["notes"]["quiet"] == true && of(v, "later")["read"] == false);
    p.end();
    let mut p = open_with(&home, &store, &again);
    p.until("still quiet", |v| v["notes"]["quiet"] == true && of(v, "first")["read"] == true);
    // A line that was mended is nothing new, a word to all is.
    let mut mended = note("0.1.0", "first");
    mended["text"] = json!(["another line"]);
    list(2, json!([mended]));
    p.tell(json!({ "do": "look" }));
    p.until("mended", |v| of(v, "first")["text"][0] == "another line" && v["notes"]["quiet"] == true);
    list(3, json!([note("", "to all"), mended]));
    p.tell(json!({ "do": "look" }));
    p.until("something new", |v| v["notes"]["quiet"] == false && of(v, "to all")["read"] == false);
    p.tell(json!({ "do": "read", "on": true }));
    p.until("quiet again", |v| v["notes"]["quiet"] == true);
    p.tell(json!({ "do": "read", "on": false }));
    p.until("wanted again", |v| v["notes"]["quiet"] == false);
    p.end();
}

/// Without a network at the first start he may open a game before any list has come: all of the first one is still as new as his program.
#[test]
fn what_is_new_after_a_start_without_a_network() {
    let (home, store, again) = (home(), Store::new(), Again::default());
    let mut p = open_with(&home, &store, &again);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open, and no list", |v| v["last"] == "silver" && v["shop"]["known"] == false && v["shop"]["why"].is_string());
    p.end();
    let mut p = open_with(&home, &store, &again);
    let v = p.until("open again", |v| v["last"] == "silver");
    assert!(v["notes"]["quiet"] == true && !v["notes"]["all"].as_array().unwrap().is_empty(), "nothing opens by itself, and it is there to be read");
    p.end();
    store.list(json!({ "serial": 1, "notes": [{ "program": "0.1.0", "title": "first", "date": "2026-12-29", "text": ["a line"] }] }));
    let mut p = open_with(&home, &store, &again);
    let v = p.until("listed", |v| v["shop"]["known"] == true);
    assert_eq!(v["notes"]["quiet"], true);
    p.end();
}

/// A phone and a PC have one list, and each says only what concerns it.
#[test]
fn what_is_new_on_a_phone() {
    let store = Store::new();
    let note = |on: &str, title: &str| json!({ "program": "0.1.0", "on": on, "title": title, "date": "2026-12-29", "text": ["a line"] });
    store.list(json!({ "serial": 1, "notes": [note("", "to all"), note("phone", "of phones"), note("pc", "of a PC"), note("fridge", "of what is not known here")] }));
    for phone in [false, true] {
        let (home, again) = (Folder::new(if phone { "notes-phone" } else { "notes-pc" }), Again::default());
        let mut p = open_all(&home, &store, &again, phone, Journal::default(), channel().0);
        let v = p.until("listed", |v| v["shop"]["known"] == true);
        let there = |title: &str| v["notes"]["all"].as_array().unwrap().iter().any(|n| n["title"] == title);
        assert_eq!(["to all", "of a PC", "of phones", "of what is not known here"].map(there), [true, !phone, phone, false]);
        p.tell(json!({ "do": "read", "on": true }));
        p.until("quiet", |v| v["notes"]["quiet"] == true);
        p.end();
    }
}

/// Under a setting stands what a part of the same plugin says of it, with the key as the player has it. Where no part says anything there is
/// no use for the setting, and it is not shown.
#[test]
fn a_setting_says_what_it_does_here() {
    let line = "\n[[setting]]\nid = \"taken\"\nname = \"拿到后自动标为已收集\"\ndefault = true\nline = \"能认出{says}，没标上的按 {key:go}\"\n";
    let with = |parts: &[(&str, &str)]| {
        let home = home();
        for (part, more) in parts { let at = format!("plugins/{BOTH}/{part}/plugin.toml"); let t = std::fs::read_to_string(home.0.join(&at)).unwrap(); home.put(&at, (t + *more).as_bytes()); }
        ours(&home);
        home
    };
    let taken = |v: &Value| plug(v, "every")["settings"].as_array().and_then(|s| s.iter().find(|s| s["id"] == "taken").cloned());
    let home = with(&[("every", line)]);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| plug(v, "every")["settings"].as_array().is_some_and(|s| !s.is_empty()));
    assert_eq!((taken(&v), &plug(&v, "every")["settings"][0]["id"], &plug(&v, "every")["settings"][0]["line"]), (None, &json!("word"), &Value::Null), "no part says what is recognised in this game");
    p.end();
    let home = with(&[("every", line), ("place", "\n[lines]\ntaken = \"宝箱\"\n")]);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("said", |v| taken(v).is_some());
    assert_eq!(taken(&v).unwrap(), json!({ "id": "taken", "name": "拿到后自动标为已收集", "line": "能认出宝箱，没标上的按 F8", "panel": null, "value": "true", "choices": [], "yes": true, "number": false }));
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "Ctrl+Mouse4" }));
    p.until("his own key", |v| taken(v).is_some_and(|s| s["line"] == "能认出宝箱，没标上的按 Ctrl+侧键 1"));
    p.end();
}

/// A setting that goes with a fact is there where another part gives that, though it has said nothing yet and no panel was drawn, and nowhere else.
#[test]
fn a_setting_goes_with_a_fact() {
    let home = home();
    let change = |part: &str, old: &str, new: &str| {
        let at = format!("plugins/{BOTH}/{part}/plugin.toml");
        let t = std::fs::read_to_string(home.0.join(&at)).unwrap();
        assert!(t.contains(old));
        home.put(&at, (t.replace(old, new) + if part == "every" { "\n[[setting]]\nid = \"taken\"\nname = \"拿到后自动标为已收集\"\ndefault = true\nwith = \"taken@1\"\n\n[[setting]]\nid = \"much\"\nname = \"多少\"\nchoices = [[\"all\", \"全部\", \"taken@1\"], [\"some\", \"一些\"], [\"none\", \"没有\"]]\ndefault = \"all\"\n" } else { "" }).as_bytes());
        ours(&home);
    };
    change("every", "uses = [\"route@1\"]", "uses = [\"route@1\", \"taken@1\"]");
    let ids = |v: &Value| plug(v, "every")["settings"].as_array().map(|s| s.iter().map(|s| s["id"].as_str().unwrap().to_string()).collect::<Vec<_>>()).unwrap_or_default();
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| !ids(v).is_empty());
    // A choice that goes with a fact is not offered while nobody gives that; what he has chosen stays his.
    let much = |v: &Value| plug(v, "every")["settings"].as_array().unwrap().iter().find(|s| s["id"] == "much").cloned().unwrap();
    assert_eq!((ids(&v), &much(&v)["choices"], &much(&v)["value"]), (vec!["word".to_string(), "much".into()], &json!([["some", "一些"], ["none", "没有"]]), &json!("all")));
    p.end();
    change("place", "gives = [\"position@1\"]", "gives = [\"position@1\", \"taken@1\"]");
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open again", |v| !ids(v).is_empty());
    assert_eq!((ids(&v), &seat(&v, BOTH)["panels"], much(&v)["choices"].as_array().unwrap().len()), (vec!["word".to_string(), "taken".into(), "much".into()], &json!([]), 3));
    p.end();
}

/// Before he has played, the page shows a panel as its part says that it looks, and what he sets there holds for the real one, which takes its place.
#[test]
fn a_panel_is_there_before_it_was_seen() {
    let home = home();
    let like = |id: &str, text: &str| json!({ "id": id, "at": ["top-left", 0.1, 0.1, 0.6, 0.1], "movable": true, "pieces": [["text", text, "title"]] });
    let of = |more: Value, panel: Value| { let mut v = more; v["panel"] = panel; v };
    home.put(&format!("plugins/{BOTH}/every/panels.json"), json!([
        of(json!({ "phone": false, "with": "position@1" }), like("p", "宝箱")), of(json!({ "phone": true }), like("p", "手机上的宝箱")), of(json!({ "with": "photos@1" }), like("p", "没有照片的宝箱")), of(json!({}), like("nobody", "没有名字")),
    ]).to_string().as_bytes());
    let show = |p: &mut Page| {
        p.tell(json!({ "do": "enter", "game": "silver" }));
        p.until("open", |v| plug(v, "every")["stage"] == "runs");
        p.tell(json!({ "do": "panels", "on": true }));
        p.until("shown", |v| seat(v, BOTH)["panels"].as_array().is_some_and(|a| !a.is_empty()))
    };
    let kept = format!("data/plugins/{BOTH}/panels.json");
    let mut p = open(&home);
    p.screen.game(Game::Gone);
    let v = show(&mut p);
    let all = seat(&v, BOTH)["panels"].as_array().unwrap();
    assert_eq!((all.len(), &all[0]["plugin"], &all[0]["id"], &all[0]["name"], &all[0]["own"]), (1, &json!("every"), &json!("p"), &json!("panel"), &json!(false)));
    let (wide, drawn) = (all[0]["at"]["w"].as_i64().unwrap(), p.image(&all[0]["image"]));
    assert!(drawn.rgba.chunks(4).any(|p| p[3] > 200));
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "x": 0.1, "size": 1.0, "locked": true }));
    p.until("put there", |v| seat(v, BOTH)["panels"][0]["own"] == true);
    p.end();
    assert!(!home.0.join(&kept).exists(), "nobody has seen it");
    // He has played since.
    home.put(&kept, json!([{ "plugin": "every", "version": "0.1.0", "panel": like("p", "广场边上的精致宝箱") }]).to_string().as_bytes());
    let mut p = open(&home);
    p.screen.game(Game::Gone);
    let v = show(&mut p);
    let all = seat(&v, BOTH)["panels"].as_array().unwrap();
    assert!(all.len() == 1 && all[0]["at"]["w"].as_i64().unwrap() > wide * 2, "the real one: {}", all[0]);
    assert_eq!((&all[0]["own"], &all[0]["locked"]), (&json!(true), &json!(true)), "as he has put it before");
    p.end();
    // What an older version of the part drew is not how it looks now: the guide of 0.3 had a plate and the words of the place in it.
    for older in [json!({ "plugin": "every", "version": "0.0.9" }), json!({ "plugin": "every" })] {
        home.put(&kept, json!([of(older, like("p", "旧版本画的，字多得多的一条指引"))]).to_string().as_bytes());
        let mut p = open(&home);
        p.screen.game(Game::Gone);
        let v = show(&mut p);
        assert_eq!(seat(&v, BOTH)["panels"][0]["at"]["w"].as_i64(), Some(wide), "as the part says that it looks now");
        p.end();
    }
}

/// What the system says of something that did not work is for the log. He reads that it did not, and what he had is still there.
#[test]
fn the_player_reads_our_words() {
    let home = home();
    home.put("mine.zip", &parcel("mine", "1.0", KEY));
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.tell(json!({ "do": "add", "how": "file", "file": home.0.join("mine.zip") }));
    p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    p.tell(json!({ "do": "accept" }));
    p.until("at work", |v| plug(v, "mine")["stage"] == "runs");
    // In the place of the folder where it would go.
    home.put("data/deleted", b"");
    p.tell(json!({ "do": "remove", "id": "mine" }));
    // It has something to say itself when it begins again.
    p.until("not deleted", |v| v["says"][1] == "没删掉，再试一次");
    p.until("goes on", |v| plug(v, "mine")["stage"] == "runs");
    p.tell(json!({ "do": "shot", "data": "/9j/AQ==" }));
    p.until("a picture", |v| v["feedback"]["pictures"].as_array().is_some_and(|a| a.len() == 1));
    let picture = home.0.join("data/feedback/draft/1.jpg");
    std::fs::remove_file(&picture).unwrap();
    std::fs::create_dir(&picture).unwrap();
    p.tell(json!({ "do": "unshot", "id": "1.jpg" }));
    p.until("not removed", |v| v["says"][1] == "没移除，再试一次");
    p.end();
}

/// The player chooses where the data comes from, and what its author changes comes without a new plugin.
#[test]
fn sources_of_data() {
    let home = home();
    let store = Store::new();
    let toml = std::fs::read_to_string(home.0.join("plugins/place-every/every/plugin.toml")).unwrap().split("[[data]]").next().unwrap().to_string();
    let source = |id: &str| format!("[[data]]\nid = \"{id}\"\nname = \"地图\"\nfrom = \"https://shop.test/{id}\"\nlist = \"map.txt\"\nwhole = true\nlive = true\nwhen = [\"source\", \"{id}\"]\n");
    home.put("plugins/place-every/every/plugin.toml", (toml + "[[setting]]\nid = \"source\"\nname = \"地图源\"\ndefault = \"a\"\nchoices = [[\"a\", \"甲\"], [\"b\", \"乙\"]]\n" + &source("a") + &source("b")).as_bytes());
    home.put("plugins/place-every/every/map.txt", b"points.json\tp?map=1\nmore.json\tm\n");
    ours(&home);
    for (at, what) in [("a/p?map=1", "a1"), ("a/m", "am"), ("b/p?map=1", "b1"), ("b/m", "bm")] { store.put(at, what.as_bytes()); }
    let data = home.0.join("data/plugins/place-every/every/data");
    let has = |f: &str| std::fs::read_to_string(data.join(f)).unwrap_or_default();

    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let fetch = |v: &Value| seat(v, BOTH)["fetch"].as_array().and_then(|a| a.iter().find(|f| f["plugin"] == "every").cloned()).unwrap_or_default();
    p.until("he is asked", |v| fetch(v)["on"].is_null() && fetch(v)["missing"] == 2);
    assert!(!data.join("a/points.json").exists(), "nothing is fetched before he has chosen");
    p.end();
    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("he is asked again", |v| fetch(v)["on"].is_null() && fetch(v)["missing"] == 2);
    assert!(!data.join("a/points.json").exists(), "nor when it starts again");
    p.tell(json!({ "do": "fetch", "plugin": "every", "on": true }));
    p.until("runs", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["at"].is_u64());
    assert_eq!((has("a/points.json").as_str(), data.join("b").exists()), ("a1", false));

    // Nothing new: it only knows that it has looked. Then something: it begins anew, and guiding goes on.
    p.until("guided", |v| v["open"]["state"] != "off");
    let old = std::time::SystemTime::now() - Duration::from_secs(90_000);
    for f in ["points.json", "more.json"] { std::fs::File::options().write(true).open(data.join("a").join(f)).unwrap().set_modified(old).unwrap(); }
    let before = p.until("old", |v| fetch(v)["live"]["at"].as_u64().is_some_and(|a| a < buoy::program::now_ms() - 80_000_000));
    p.tell(json!({ "do": "data", "plugin": "every" }));
    p.until("as new", |v| fetch(v)["live"]["at"].as_u64() > fetch(&before)["live"]["at"].as_u64() && fetch(v)["live"]["busy"] == false);
    store.put("a/p?map=1", b"a2");
    p.tell(json!({ "do": "data", "plugin": "every" }));
    let begin = Instant::now();
    while has("a/points.json") != "a2" { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.until("goes on", |v| plug(v, "every")["stage"] == "runs" && v["open"]["state"] != "off");
    assert_eq!(has("a/more.json"), "am");

    // A new version of the plugin asks for more under the same name: it has not to wait a day.
    store.put("a/p?map=1&more=1", b"a3");
    p.end();
    home.put("plugins/place-every/every/map.txt", b"points.json\tp?map=1&more=1\nmore.json\tm\n");
    let mut p = open_with(&home, &store, &Again::default());
    let begin = Instant::now();
    p.tell(json!({ "do": "enter", "game": "silver" }));
    while has("a/points.json") != "a3" { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.until("goes on", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["busy"] == false);
    home.put("plugins/place-every/every/map.txt", b"points.json\tp?map=1\nmore.json\tm\n");

    // The other source: it is fetched, and the first stays for whoever comes back to it.
    p.tell(json!({ "do": "set", "plugin": "every", "id": "source", "value": "b" }));
    p.until("the other", |v| plug(v, "every")["stage"] == "runs" && plug(v, "every")["settings"].as_array().unwrap().iter().any(|s| s["value"] == "b") && fetch(v)["missing"] == 0);
    assert_eq!((has("b/points.json").as_str(), has("a/points.json").as_str()), ("b1", "a3"));
    // Without a network the old data stays, and it says why.
    store.files.lock().unwrap().clear();
    p.tell(json!({ "do": "data", "plugin": "every" }));
    p.until("told", |v| fetch(v)["live"]["why"].is_string());
    assert_eq!(has("b/points.json"), "b1");
    p.end();
}

/// A player whose network does not reach all photos sees on the page what is here and what did not come, fetches the rest, tries again,
/// and takes away what he can spare; what the map cannot do without stays.
#[test]
fn what_is_here_of_the_data_and_what_he_does_with_it() {
    let home = home();
    let store = Store::new();
    // The sources are those of one part, which says at once what it gives; the page shows their pictures through the other part, which needs that
    // and so reads the files of the first.
    let manifest = |id: &str| std::fs::read_to_string(home.0.join("plugins").join(full(id)).join("plugin.toml")).unwrap();
    std::fs::copy(home.0.join("plugins/unruly/plugin.wasm"), home.0.join("plugins/place-every/place/plugin.wasm")).unwrap();
    home.put("plugins/place-every/every/plugin.toml", manifest("every").split("[[data]]").next().unwrap().replace("needs = [\"position@1\"]\nuses = [", "needs = [\"places@1\"]\nuses = [\"position@1\", ").as_bytes());
    let toml = manifest("unruly").replace("id = \"unruly\"", "id = \"place\"").replace("gives = [\"items@1\"]", "gives = [\"places@1\"]").replace("default = \"nothing\"", "default = \"publish at start\"") + "\n";
    let source = |id: &str, name: &str, more: &str| format!("[[data]]\nid = \"{id}\"\nname = \"{name}\"\nfrom = \"https://shop.test/{id}\"\nlist = \"{id}.txt\"\n{more}");
    home.put("plugins/place-every/place/plugin.toml", (toml + &source("map", "地图", "whole = true\n") + &source("a", "照片", "") + &source("b", "照片", "")).as_bytes());
    let names = |id: &str| (1..=10).map(|i| format!("{id}/{i:02}.jpg\tp/{i}\n")).collect::<String>();
    home.put("plugins/place-every/place/map.txt", b"ground.json\tg\n");
    home.put("plugins/place-every/place/a.txt", names("a").as_bytes());
    ours(&home);
    // The second list is fetched, and one photo on it the server does not have.
    store.put("map/g", b"ground");
    store.put("b/b.txt", names("b").as_bytes());
    for id in ["a", "b"] { for i in (1..=10).filter(|i| (id, *i) != ("b", 7)) { store.put(&format!("{id}/p/{i}"), &[7; 100]); } }
    let data = home.0.join("data/plugins/place-every/place/data");
    let list = names("b").len() as u64;

    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let parts = |v: &Value| seat(v, BOTH)["fetch"].as_array().and_then(|a| a.iter().find(|f| f["plugin"] == "place")).map(|f| f["parts"].clone()).unwrap_or_default();
    let photos = |all: u64, here: u64, bytes: u64, failed: u64, busy: bool| json!({ "name": "照片", "whole": false, "all": all, "here": here, "bytes": bytes, "failed": failed, "busy": busy });
    let does = |p: &Page, name: &str, what: &str| p.tell(json!({ "do": "data", "plugin": "place", "name": name, "what": what }));
    p.tell(json!({ "do": "fetch", "plugin": "place", "on": true }));
    let v = p.until("runs", |v| plug(v, "every")["stage"] == "runs" && parts(v)[0]["here"] == 1);
    assert_eq!((&parts(&v)[0], &parts(&v)[1]["here"]), (&json!({ "name": "地图", "whole": true, "all": 1, "here": 1, "bytes": 6, "failed": 0, "busy": false }), &json!(0)), "no photo is fetched before somebody needs it");

    // All of them: the list that nobody has yet comes first.
    does(&p, "照片", "all");
    p.until("all but one", |v| parts(v)[1] == photos(20, 19, list + 1900, 1, false));
    assert!(data.join("a/a/01.jpg").is_file() && data.join("b/b/10.jpg").is_file() && !data.join("b/b/07.jpg").exists());
    // The server has it now. Nobody waits for its next try.
    store.put("b/p/7", &[7; 100]);
    does(&p, "照片", "again");
    p.until("all", |v| parts(v)[1] == photos(20, 20, list + 2000, 0, false));

    // Away with them: the list stays, which says what there is, and all that is not in the folders of these sources. The picture
    // that the page shows through the other part is fetched again, and no other.
    let shown = |v: &Value| seat(v, BOTH)["pictures"]["a/01.jpg"].clone();
    p.tell(json!({ "do": "pictures", "plugin": "every", "files": ["a/01.jpg"] }));
    let before = shown(&p.until("shown", |v| shown(v).is_string()));
    std::fs::write(data.join("beside.txt"), "x").unwrap();
    does(&p, "地图", "drop");
    does(&p, "照片", "drop");
    let v = p.until("gone, and shown again", |v| parts(v)[1] == photos(20, 1, list + 100, 0, false) && shown(v).is_string() && shown(v) != before);
    assert_eq!(p.shelf.lock().unwrap().get(shown(&v).as_str().unwrap()).unwrap().read().unwrap(), [7; 100]);
    p.tell(json!({ "do": "pictures", "plugin": "every", "files": [] }));
    does(&p, "照片", "drop");
    let v = p.until("gone", |v| parts(v)[1] == photos(20, 0, list, 0, false));
    assert_eq!(parts(&v)[0]["here"], 1, "the ground of the map is not taken away");
    assert!(data.join("map/ground.json").is_file() && data.join("beside.txt").is_file() && data.join("b/b.txt").is_file() && !data.join("a/a").exists() && !data.join("b/b").exists());

    // He asks for all of them and then lets the plugin fetch no more: what was on its way comes, the rest does not.
    *store.held.lock().unwrap() = "/p/";
    does(&p, "照片", "all");
    p.until("on its way", |v| parts(v)[1]["busy"] == true);
    p.tell(json!({ "do": "fetch", "plugin": "place", "on": false }));
    p.until("no more", |v| seat(v, BOTH)["fetch"].as_array().is_some_and(|a| a.iter().any(|f| f["plugin"] == "place" && f["on"] == false)));
    *store.held.lock().unwrap() = "";
    let v = p.until("the last have come", |v| parts(v)[1]["busy"] == false);
    std::thread::sleep(Duration::from_millis(300));
    let here = std::fs::read_dir(data.join("a/a")).into_iter().chain(std::fs::read_dir(data.join("b/b"))).flatten().count();
    assert!(here <= 8 && parts(&v)[1]["here"].as_u64().is_some_and(|n| n <= 8), "{here} files, {}", parts(&v));
    p.end();
}

/// What one source no longer gives is no reason to keep the others from being renewed.
#[test]
fn a_spare_source_that_no_longer_answers() {
    let home = home();
    let store = Store::new();
    let toml = std::fs::read_to_string(home.0.join("plugins/place-every/every/plugin.toml")).unwrap().split("[[data]]").next().unwrap().to_string();
    let source = |id: &str, more: &str| format!("[[data]]\nid = \"{id}\"\nname = \"地图\"\nfrom = \"https://shop.test/{id}\"\nlist = \"{id}.txt\"\nwhole = true\nlive = true\n{more}");
    home.put("plugins/place-every/every/plugin.toml", (toml + &source("a", "") + &source("b", "spare = true\n")).as_bytes());
    for id in ["a", "b"] { home.put(&format!("plugins/place-every/every/{id}.txt"), format!("{id}-points.json\tp\n{id}-more.json\tm\n").as_bytes()); }
    ours(&home);
    for (at, what) in [("a/p", "a1"), ("a/m", "am"), ("b/p", "b1"), ("b/m", "bm")] { store.put(at, what.as_bytes()); }
    let data = home.0.join("data/plugins/place-every/every/data");
    let has = |f: &str| std::fs::read_to_string(data.join(f)).unwrap_or_default();
    let fetch = |v: &Value| seat(v, BOTH)["fetch"].as_array().and_then(|a| a.iter().find(|f| f["plugin"] == "every").cloned()).unwrap_or_default();
    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("he is asked", |v| fetch(v)["missing"] == 4);
    p.tell(json!({ "do": "fetch", "plugin": "every", "on": true }));
    p.until("runs", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["at"].is_u64() && has("b/b-more.json") == "bm");
    // Its first file is new, its second refused: it stays as it was, all of it.
    for (at, what) in [("a/p", "a2"), ("b/p", "b2"), ("b/m", r#"{"msg":"no more","code":600}"#)] { store.put(at, what.as_bytes()); }
    p.tell(json!({ "do": "data", "plugin": "every" }));
    let begin = Instant::now();
    while has("a/a-points.json") != "a2" { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.until("goes on", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["busy"] == false && fetch(v)["live"]["why"].is_null());
    assert_eq!((has("b/b-points.json").as_str(), has("b/b-more.json").as_str()), ("b1", "bm"));
    // Of the other nothing may be missing.
    store.put("a/p", b"a3");
    store.files.lock().unwrap().remove("https://shop.test/a/m");
    p.tell(json!({ "do": "data", "plugin": "every" }));
    p.until("told", |v| fetch(v)["live"]["why"].is_string());
    assert_eq!(has("a/a-points.json"), "a2");
    p.end();
}

/// The names of what is in a zip, by a tool that everybody has, and one of the files.
fn inside(home: &Folder, zip: &[u8], file: &str) -> (Vec<String>, String) {
    home.put("sent.zip", zip);
    let tar = |how: &[&str]| { let o = std::process::Command::new("tar").args(how).current_dir(&home.0).output().unwrap(); assert!(o.status.success(), "{o:?}"); o.stdout };
    let _ = std::fs::create_dir_all(home.0.join("out"));
    tar(&["-xf", "sent.zip", "-C", "out"]);
    fn below(at: &std::path::Path, name: &str, all: &mut Vec<String>) { for f in std::fs::read_dir(at).unwrap().flatten() { let n = format!("{name}{}", f.file_name().to_string_lossy()); if f.path().is_dir() { below(&f.path(), &format!("{n}/"), all) } else { all.push(n) } } }
    let mut all = vec![];
    below(&home.0.join("out"), "", &mut all);
    all.sort();
    let text = std::fs::read_to_string(home.0.join("out").join(file)).unwrap_or_default();
    std::fs::remove_dir_all(home.0.join("out")).unwrap();
    (all, text)
}

/// Words, pictures and the log go when the player says so, once, and nothing is lost if they do not arrive.
#[test]
fn a_player_tells_us_something() {
    let home = home();
    let (data, store) = (home.0.join("data"), Store::new());
    let j = Journal::begin(&data, &home.0).unwrap();
    let (shown, shows) = channel();
    let mut p = open_all(&home, &store, &Again::default(), false, j.clone(), shown.clone());
    p.tell(json!({ "do": "hello" }));
    let v = p.until("there", |v| v["feedback"].is_object());
    assert_eq!(v["feedback"], json!({ "text": "", "contact": "", "pictures": [], "sends": null, "why": null, "code": null }));
    // Without words nothing goes.
    p.tell(json!({ "do": "send" }));
    p.tell(json!({ "do": "draft", "text": "一直在定位", "contact": "12345" }));
    // The first bytes of a JPEG are all that is looked at here.
    for data in ["/9j/AQ==", "/9j/Ag==", "/9j/Aw==", "/9j/BA=="] { p.tell(json!({ "do": "shot", "data": data })); }
    let v = p.until("three pictures", |v| v["feedback"]["pictures"].as_array().unwrap().len() == 3);
    p.tell(json!({ "do": "shot", "data": "TVo=" }));
    assert_eq!(v["feedback"]["pictures"][2], json!({ "id": "3.jpg", "image": "draft/3.jpg" }));
    p.tell(json!({ "do": "unshot", "id": "2.jpg" }));
    p.until("one less", |v| v["feedback"]["pictures"].as_array().unwrap().len() == 2);
    p.tell(json!({ "do": "shot", "data": "TVo=" }));
    p.until("told that it is no picture", |v| v["says"][1] == "这张图打不开");
    p.tell(json!({ "do": "unshot", "id": "../../program.json" }));

    // No network; and sent twice while it goes, it goes once, as it was.
    *store.held.lock().unwrap() = "feedback";
    for _ in 0..2 { p.tell(json!({ "do": "send" })); }
    p.until("on its way", |v| v["feedback"]["sends"].as_f64().is_some_and(|s| s > 0.4));
    p.tell(json!({ "do": "draft", "text": "else", "contact": "" }));
    p.tell(json!({ "do": "unshot", "id": "1.jpg" }));
    *store.held.lock().unwrap() = "";
    let v = p.until("failed", |v| v["feedback"]["why"] == "没发出去");
    assert_eq!((&v["feedback"]["sends"], &v["feedback"]["text"], v["feedback"]["pictures"].as_array().unwrap().len(), store.sent.lock().unwrap().len()), (&Value::Null, &json!("一直在定位"), 2, 1));
    p.tell(json!({ "do": "pack" }));
    p.until("packed", |v| v["says"][1].as_str().unwrap().contains("QQ"));
    let file = shows.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(file.starts_with(data.join("feedback")) && file.extension().unwrap() == "zip");
    let (names, text) = inside(&home, &std::fs::read(&file).unwrap(), "反馈.txt");
    assert!(names.contains(&"反馈.txt".into()) && names.contains(&"截图-2.jpg".into()) && names.iter().any(|n| n.ends_with("/log.txt")), "{names:?}");
    assert!(text.contains("联系方式 12345\n\n一直在定位\n") && text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    p.end();

    // The next day it is still there, also as a program before 0.3.5 kept it, where the player could leave out the log.
    let draft = data.join("feedback/draft/draft.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&draft).unwrap()).unwrap();
    v["bare"] = true.into();
    std::fs::write(&draft, v.to_string()).unwrap();
    let mut p = open_all(&home, &store, &Again::default(), false, j.clone(), shown.clone());
    p.tell(json!({ "do": "hello" }));
    let v = p.until("there again", |v| v["feedback"].is_object());
    assert_eq!((&v["feedback"]["text"], &v["feedback"]["contact"], v["feedback"]["pictures"].as_array().unwrap().len(), &v["feedback"]["why"]), (&json!("一直在定位"), &json!("12345"), 2, &Value::Null));
    for (status, why) in [(429, "发得太多了，过一小时再试"), (413, "内容太大，移除一张截图再试"), (507, "没发出去"), (502, "没发出去")] {
        store.answers.lock().unwrap().push((status, "{}"));
        p.tell(json!({ "do": "send" }));
        p.until("refused", |v| v["feedback"]["why"] == why && v["feedback"]["sends"].is_null());
        p.tell(json!({ "do": "seen" }));
        p.until("seen", |v| v["feedback"]["why"].is_null());
    }
    // Something else answers, such as a page of the network's.
    store.answers.lock().unwrap().push((200, "<html>"));
    p.tell(json!({ "do": "send" }));
    p.until("no number", |v| v["feedback"]["why"] == "没发出去");
    store.answers.lock().unwrap().push((200, r#"{"code":"K7M2"}"#));
    p.tell(json!({ "do": "send" }));
    let v = p.until("there", |v| v["feedback"]["code"] == "K7M2");
    assert_eq!(v["feedback"], json!({ "text": "", "contact": "12345", "pictures": [], "sends": null, "why": null, "code": "K7M2" }));
    p.tell(json!({ "do": "seen" }));
    p.until("seen", |v| v["feedback"]["code"].is_null());

    // Another one; the list says that it goes elsewhere.
    store.list(json!({ "serial": 1, "feedback": "https://other.test/f" }));
    p.tell(json!({ "do": "look" }));
    p.until("looked", |v| v["shop"]["looks"] == false && v["shop"]["why"].is_null());
    p.tell(json!({ "do": "draft", "text": "一直在定位", "contact": "12345" }));
    store.answers.lock().unwrap().push((200, r#"{"code":"B3C4"}"#));
    p.tell(json!({ "do": "send" }));
    p.until("there", |v| v["feedback"]["code"] == "B3C4");
    p.end();
    let sent = store.sent.lock().unwrap();
    assert_eq!(sent.len(), 8);
    // The same is known again, also after a new start; another is not, though it says the same.
    assert!(sent[..7].iter().all(|s| s.1 == sent[0].1 && s.0 == "https://buoy-shop.pages.dev/feedback") && sent[7].1 != sent[0].1 && sent[7].0 == "https://other.test/f", "{:?}", sent.iter().map(|s| (&s.0, &s.1)).collect::<Vec<_>>());
    // The log goes along with each.
    for s in &*sent { assert!(inside(&home, &s.2, "").0.iter().any(|n| n.ends_with("/log.txt"))); }
    let t = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
    assert!(t.contains("the feedback is there") && !t.contains("K7M2") && t.contains("! the feedback was not sent: no network") && !t.contains("12345") && !t.contains("一直在定位"), "{t}");
    j.end();
}

/// A run is written down, one that fell is noticed by the next, and the player can send both.
#[test]
fn what_happened_can_be_sent() {
    let home = home();
    let data = home.0.join("data");
    let begin = || Journal::begin(&data, &home.0).unwrap();
    let fell = begin();
    fell.say(|| "and then nothing".into());
    fell.flush();
    let log = fell.folder().unwrap().join("log.txt");
    drop(fell);
    while std::fs::OpenOptions::new().append(true).open(&log).is_err() { std::thread::sleep(Duration::from_millis(5)); }
    let (j, (shown, shows)) = (begin(), channel());
    let mut p = open_all(&home, &Store::new(), &Again::default(), false, j.clone(), shown);
    p.tell(json!({ "do": "hello" }));
    p.until("told that the last run fell", |v| v["crashed"] == true);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "every")["stage"] == "runs");
    p.tell(json!({ "do": "key", "plugin": "", "id": "note", "press": "Alt+L" }));
    p.until("changed", |v| press(v, "", "note") == "Alt+L");
    p.until("in front", |v| v["open"]["state"] == "front");
    p.tell(json!({ "do": "drawn", "by": "84.0.4147.0" }));
    p.tell(json!({ "do": "fault", "text": "a word\nthat is not known" }));
    p.tell(json!({ "do": "again", "plugin": "nothing" }));
    p.tell(json!({ "do": "ground", "game": "nowhere", "how": "own", "file": "C:/Users/somebody/me.png" }));
    // Why is in the log, in English; to him it says nothing.
    p.until("three mistakes", |v| v["says"] == json!([3, "", 0]));
    p.tell(json!({ "do": "calm" }));
    p.tell(json!({ "do": "pack" }));
    p.until("packed", |v| v["crashed"] == false && v["says"][1].as_str().unwrap().contains("QQ"));
    let file = shows.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(inside(&home, &std::fs::read(&file).unwrap(), "").0.iter().filter(|l| l.ends_with("/log.txt")).count(), 2, "both runs");
    p.end();
    j.flush();
    let t = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
    for has in ["the run before this one ended by itself", " GB free on the disk", "silver is open", "guiding in silver: on", "silver is closed", "> enter game silver", "place    loaded, version", "every    runs, began in", "the game is front, 1920 x 1080", "every    watch Ok", "key note is Alt+L", "! said: no such game", "page: drawn by browser 84.0.4147.0", "! page: a word that is not known", " game nowhere how own\n", "of a core"] { assert!(t.contains(has), "{has}: {t}"); }
    assert!(!t.contains("somebody") && !t.contains(&*home.0.file_name().unwrap().to_string_lossy()), "{t}");
    j.end();
    assert!(!begin().crashed());
}

/// Of each run the text goes once, at the next start, if he could see the switch in that run and has not touched it since. So none of an
/// older version, and none from before he turned it on again.
#[test]
fn the_text_of_a_run_goes_at_the_next_start() {
    let (home, store) = (home(), Store::new());
    ours(&home);
    store.list(json!({ "serial": 1, "commons": "https://players.test", "commons_key": "ab".repeat(64) }));
    let data = home.0.join("data");
    let begin = || Journal::begin(&data, &home.0).unwrap();
    let start = |j: &Journal| open_all(&home, &store, &Again::default(), false, j.clone(), channel().0);
    let name = |j: &Journal| j.folder().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    let sent = || store.sent.lock().unwrap().iter().map(|s| (s.0.clone(), serde_json::from_slice::<Value>(&s.2).unwrap()["log"][0].clone())).collect::<Vec<_>>();
    begin().end();
    let first = begin();
    let mut p = start(&first);
    p.until("on from the beginning, and the list is there", |v| v["usage"] == true && v["shop"]["looks"] == false);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "every")["stage"] == "runs");
    p.end();
    first.end();

    let second = begin();
    let mut p = start(&second);
    let t = Instant::now();
    while sent().is_empty() { assert!(t.elapsed() < Duration::from_secs(20), "nothing went"); std::thread::sleep(Duration::from_millis(50)); }
    // Time enough for another one.
    std::thread::sleep(Duration::from_secs(4));
    let went = sent();
    assert!(went.len() == 1 && went[0].0 == "https://players.test/log" && went[0].1["run"] == name(&first), "{went:?}");
    let of = went[0].1["of"].as_str().unwrap();
    assert!(of.len() == 32 && std::fs::read_to_string(data.join("program.json")).unwrap().contains(of));
    for on in [false, true] { p.tell(json!({ "do": "usage", "on": on })); p.until("turned", |v| v["usage"] == on); }
    p.end();
    second.end();
    let t = std::fs::read_to_string(second.folder().unwrap().join("log.txt")).unwrap();
    assert!(t.contains(&format!("online: the log of {} sent, ", name(&first))) && !t.contains(of), "{t}");
    assert!(!std::fs::read_to_string(data.join("program.json")).unwrap().contains(of), "another number");

    let third = begin();
    let mut p = start(&third);
    p.until("there", |v| v["usage"] == true);
    std::thread::sleep(Duration::from_secs(7));
    assert_eq!(sent().len(), 1, "the second was there before he turned it on again");
    p.tell(json!({ "do": "usage", "on": false }));
    p.until("off", |v| v["usage"] == false);
    p.end();
    third.end();
    let fourth = begin();
    let mut p = start(&fourth);
    p.until("it stays off", |v| v["usage"] == false);
    p.end();
    assert!(std::fs::read_dir(data.join("logs")).unwrap().flatten().all(|r| !r.path().join("goes").exists()));
    fourth.end();
}

/// What he calls his maps, routes and himself, what he writes and where his files lie: every order with it once, also so that it goes
/// wrong, and nothing of it is in the folder of the run or in his track, not even how long it was. So with what the page tells of his presses.
#[test]
fn what_he_writes_is_not_in_the_log() {
    const HIS: &str = "老王的秘密";
    let home = home();
    let file = "plugins/unruly/plugin.toml";
    let toml = std::fs::read_to_string(home.0.join(file)).unwrap();
    home.put(file, toml.replace("gives = [\"items@1\"]", "gives = [\"places@1\"]").replace("default = \"nothing\"", "default = \"publish at start\"").as_bytes());
    home.put("plugins/unruly/x", json!({
        "charts": [{ "id": "surface" }], "kinds": [{ "id": "chest", "name": "木箱", "group": "宝箱", "image": "" }], "areas": [{ "id": "tower", "name": "塔", "shape": [[0, 0], [100, 0], [100, 100], [0, 100]] }],
        "places": [{ "id": "P1", "kind": "chest", "area": "tower", "chart": "surface", "x": 5, "y": 50 }],
    }).to_string().as_bytes());
    home.put("a file", b"");
    ours(&home);
    let j = Journal::begin(&home.0.join("data"), &home.0).unwrap();
    let mut p = open_all(&home, &Store::new(), &Again::default(), false, j.clone(), channel().0);
    p.tell(json!({ "do": "hello" }));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("there", |v| plug(v, "unruly")["stage"] == "runs" && plug(v, "every")["stage"].is_string());
    let map = |mut v: Value| { (v["do"], v["in"]) = (json!("map"), json!("unruly")); v };
    let list = |kind: &str| json!({ "map": { "name": HIS, "by": HIS }, "kinds": [{ "id": HIS, "name": HIS, "group": HIS }], "places": [{ "id": HIS, "kind": HIS, "x": 90, "y": 50, "way": HIS }, { "kind": kind, "x": 20, "y": 50, "name": HIS }] }).to_string();
    p.tell(map(json!({ "what": "bring", "name": HIS, "value": list("没有这种老王的秘密") })));
    p.until("not taken", |v| v["says"][1] == "这不是这个游戏的地图");
    p.tell(map(json!({ "what": "bring", "name": HIS, "value": list("chest") })));
    let v = p.until("taken", |v| v["says"][1] == format!("已换成「{HIS}」"));
    let kind = std::fs::read_dir(home.0.join("data/plugins/unruly/me/sets")).unwrap().flatten().find_map(|f| serde_json::from_slice::<Value>(&std::fs::read(f.path().join("map.json")).ok()?).ok()?["kinds"].as_object()?.keys().next().cloned()).unwrap();
    assert!(kind.contains(HIS), "{v:#}");
    for v in [json!({ "what": "new", "name": HIS }), json!({ "what": "name", "id": "nowhere", "name": HIS }), json!({ "what": HIS }),
        json!({ "what": "set", "id": "", "of": [["routes", "00000000000000a1", { "name": HIS, "by": HIS, "stops": [{ "chart": "surface", "x": 1, "y": 2 }] }], ["places", "00000000000000a2", { "kind": "sign.eye", "chart": "surface", "x": 1, "y": 2, "tip": HIS }], ["places", "P1", { "name": HIS, "way": HIS, "tip": HIS }]] }),
        json!({ "what": "set", "id": "", "of": [["kinds", kind, { "name": HIS }]] }),
        json!({ "what": "set", "id": "", "of": [["places", HIS, { "name": 5 }]] }), json!({ "what": "set", "id": "", "of": [["routes", "00000000000000a3", { "name": HIS, "stops": [{ "how": HIS }] }]] }),
        json!({ "what": "picture", "id": "", "file": HIS, "data": HIS })] { p.tell(map(v)); }
    for v in [json!({ "what": "name", "words": HIS }), json!({ "what": "say", "id": "00000000000000a2", "words": HIS }), json!({ "what": "publish", "id": "route/00000000000000a1" }), json!({ "what": "take", "id": HIS })] { let mut v = v; v["do"] = json!("commons"); p.tell(v); }
    for v in [json!({ "do": "page", "plugin": "every", "id": "import", "value": { "name": HIS } }), json!({ "do": "page", "plugin": "every", "id": "kind", "value": { "id": kind, "on": true } }),
        json!({ "do": "set", "plugin": "unruly", "id": "act", "value": HIS }), json!({ "do": "key", "plugin": "unruly", "id": "act", "press": HIS }), json!({ "do": "draft", "text": HIS, "contact": HIS }), json!({ "do": "add", "repo": HIS }), json!({ "do": "add", "file": home.0.join(HIS) }),
        json!({ "do": "fault", "text": format!("Unexpected token in \"{HIS}\"") }), json!({ "do": "say", "text": format!("「{HIS}」打不开") }), json!({ "do": "ground", "game": "silver", "how": "own", "file": home.0.join(HIS) }), json!({ "do": HIS }),
        json!({ "do": "map", "in": "unruly", "what": "take", "id": "0123456789abcdef/Wang" }), json!({ "do": "press", "act": "pick", "id": HIS, "to": "0123456789abcdef/Wang" }), json!({ "do": "at", "page": HIS }), json!({ "do": "slow", "what": HIS, "ms": 400 })] { p.tell(v); }
    p.tell(json!({ "do": "export", "in": "unruly", "map": "", "to": home.0.join("a file").join(HIS) }));
    p.until("told that it could not be written", |v| v["says"][1] == buoy::files::FULL);
    p.end();
    j.end();
    let mut all = vec![];
    everything(j.folder().unwrap(), &mut all);
    let tracks = home.0.join("data/plugins/unruly/me/tracks");
    if tracks.is_dir() { everything(&tracks, &mut all); }
    let log = String::from_utf8_lossy(&all.iter().find(|f| f.0.ends_with("log.txt")).unwrap().1).into_owned();
    for (name, b) in &all { assert!(!b.windows(HIS.len()).any(|w| w == HIS.as_bytes()), "{name}: {}", String::from_utf8_lossy(b)); }
    assert!(!log.contains("Wang") && !log.contains("letters>"), "{log}");
    for has in ["page     press pick id <hidden> to 0123456789abcdef/~", "page     at <hidden>", "page     slow: <hidden> took 400 ms", "> map in unruly name <hidden> what new", "map set routes/00000000000000a1, places/00000000000000a2, places/P1", "> commons what name words <hidden>", "setting act = <hidden>", "! an export not written: ", buoy::files::FULL] { assert!(log.contains(has), "{has}: {log}"); }
}

/// He picks a file with his progress and one with a route of a friend: what the window makes of them is told as it is, without the help of `Page::tell`,
/// for an order that does not say in which plugin the part is reaches nobody.
#[test]
fn what_he_imports_reaches_the_plugin() {
    let home = home();
    let file = "plugins/unruly/plugin.toml";
    let toml = std::fs::read_to_string(home.0.join(file)).unwrap();
    home.put(file, toml.replace("gives = [\"items@1\"]", "gives = [\"places@1\"]").replace("default = \"nothing\"", "default = \"publish at start\"").as_bytes());
    home.put("plugins/unruly/x", json!({
        "charts": [{ "id": "surface" }], "kinds": [{ "id": "chest", "name": "木箱", "group": "宝箱", "image": "" }], "areas": [],
        "places": [{ "id": "P1", "kind": "chest", "chart": "surface", "x": 5, "y": 50 }],
    }).to_string().as_bytes());
    ours(&home);
    let j = Journal::begin(&home.0.join("data"), &home.0).unwrap();
    let mut p = open_all(&home, &Store::new(), &Again::default(), false, j.clone(), channel().0);
    p.line.tell(Msg::Do(json!({ "do": "enter", "game": "silver" })));
    p.until("open", |v| plug(v, "unruly")["stage"] == "runs" && plug(v, "every")["stage"] == "runs");
    p.line.tell(Msg::Do(json!({ "do": "page", "in": BOTH, "plugin": "every", "id": "import", "value": "{\"P1\":true}" })));
    let route = json!({ "buoy": "route@1", "game": "silver", "route": { "name": "晨跑", "stops": [{ "id": "P1", "kind": "chest", "chart": "surface", "x": 5, "y": 50 }] } });
    p.line.tell(Msg::Do(json!({ "do": "map", "in": "unruly", "what": "route", "value": route.to_string() })));
    p.until("the route is there", |v| v["says"][1] == "导入了「晨跑」");
    // The plugin itself writes down what it hears.
    let (log, begin) = (j.folder().unwrap().join("log.txt"), Instant::now());
    while !std::fs::read_to_string(&log).unwrap().contains("> page import") { assert!(begin.elapsed() < Duration::from_secs(20), "the progress did not come"); std::thread::sleep(Duration::from_millis(20)); }
    p.end();
}

/// A plugin that breaks each time it begins: the page is quiet while it is back in a moment, then says so; 「开始」 and the
/// button on its page bring it back at once.
#[test]
fn what_was_stopped_is_brought_back() {
    let home = home();
    let mut p = open_all(&home, &Store::new(), &Again::default(), true, Journal::default(), channel().0);
    p.tell(json!({ "do": "hello" }));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "unruly")["stage"] == "runs" && plug(v, "every")["stage"] == "runs");
    p.tell(json!({ "do": "start", "on": true }));
    for by in [json!({ "do": "start", "on": true }), json!({ "do": "again", "plugin": "unruly" })] {
        p.tell(json!({ "do": "set", "plugin": "unruly", "id": "act", "value": "panic at start" }));
        p.until("set", |v| plug(v, "unruly")["settings"][0]["value"] == "panic at start");
        p.tell(json!({ "do": "again", "plugin": "unruly" }));
        p.until("told", |v| plug(v, "unruly")["stage"] == "stopped");
        // The next try would be ten seconds later.
        p.tell(json!({ "do": "set", "plugin": "unruly", "id": "act", "value": "nothing" }));
        p.tell(by);
        let begin = Instant::now();
        let v = p.until("there again", |v| plug(v, "unruly")["stage"] == "runs");
        assert!(begin.elapsed() < Duration::from_secs(5) && plug(&v, "every")["stage"] == "runs", "{:?}", begin.elapsed());
    }
    p.end();
}


// ---- Mirror 酱

const CDK: &str = "SECRETKEY-0123456789abcdef";
/// The way of a file: their address for it, and that of the server with the files.
const AT: &str = "mirrorchyan.com/api/resources/download/SECRETADDRESS";
const FILE: &str = "files.test/SECRETFILE/buoy.zip?sig=SECRETSIGN";
/// What is answered: to the question, and in place of the file.
#[derive(Clone)]
struct Says { question: Vec<u8>, file: Vec<u8> }
fn answer(status: &str, body: &[u8]) -> Vec<u8> { [format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(), body].concat() }
fn good(version: &str, more: Value) -> Vec<u8> {
    let mut d = json!({ "version_name": version, "version_number": 1, "channel": "stable", "os": "windows", "arch": "amd64", "release_note": "SECRETNOTE", "url": format!("https://{AT}"), "filesize": 400, "sha256": "0", "update_type": "full", "cdk_expired_time": 4_000_000_000u64 });
    for (k, v) in more.as_object().unwrap() { d[k] = v.clone(); }
    answer("200 OK", json!({ "code": 0, "msg": "SECRETWORD", "data": d }).to_string().as_bytes())
}
fn code(status: &str, code: i64) -> Vec<u8> { answer(status, json!({ "code": code, "msg": format!("SECRETWORD {CDK}"), "data": { "version_name": "v99.0" } }).to_string().as_bytes()) }
/// The server, and what it was asked.
struct Fake { says: Arc<Mutex<Says>>, asked: Arc<Mutex<Vec<String>>> }
impl Fake {
    fn begin(store: &Store, says: Says) -> Fake {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        *store.mirror.lock().unwrap() = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let f = Fake { says: Arc::new(Mutex::new(says)), asked: Default::default() };
        let (says, asked) = (f.says.clone(), f.asked.clone());
        std::thread::spawn(move || for s in l.incoming() {
            let (mut s, mut head, mut b) = (s.unwrap(), vec![], [0; 4096]);
            while !head.ends_with(b"\r\n\r\n") { let n = s.read(&mut b).unwrap_or(0); if n == 0 { break; } head.extend_from_slice(&b[..n]); }
            let head = String::from_utf8(head).unwrap();
            if head.is_empty() { continue; }
            let now = says.lock().unwrap().clone();
            let a = if head.contains("/latest?") { now.question } else if head.contains(AT) { format!("HTTP/1.1 302 Found\r\nLocation: https://{FILE}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").into_bytes() } else { now.file };
            asked.lock().unwrap().push(head);
            let _ = s.write_all(&a);
        });
        f
    }
    fn say(&self, question: Vec<u8>, file: Vec<u8>) { *self.says.lock().unwrap() = Says { question, file }; self.asked.lock().unwrap().clear(); }
    /// How often it was asked the question, sent somebody on, and gave a file.
    fn asked(&self) -> (usize, usize, usize) { let a = self.asked.lock().unwrap(); let n = |t: &str| a.iter().filter(|h| h.contains(t)).count(); (n("/latest?"), n(AT), n("files.test")) }
}
fn zipped(all: &[(&str, &[u8])]) -> Vec<u8> { let mut z = buoy::journal::Zip::default(); for (n, b) in all { z.add(n, b).unwrap(); } z.end() }
/// A plaza with a new program for both, which the free line has too.
fn renewed(store: &Store) {
    let (pc, phone) = (store.put("buoy/99@buoy.exe", b"new for the PC"), store.put("phone/99@buoy.apk", b"new for phones"));
    store.list(json!({ "serial": 7, "program": { "version": "99.0", "from": ["https://shop.test"], "files": [pc] }, "phone": { "version": "99.0", "from": ["https://shop.test"], "files": [phone] } }));
}
/// Every file below a folder, unpacked if it is a zip.
fn everything(at: &std::path::Path, all: &mut Vec<(String, Vec<u8>)>) {
    for f in std::fs::read_dir(at).unwrap().flatten().map(|f| f.path()) {
        if f.is_dir() { everything(&f, all); continue; }
        let b = std::fs::read(&f).unwrap_or_default();
        if f.extension().is_some_and(|e| e == "zip") { all.extend(package::open(&b).unwrap().into_iter().map(|(n, b)| (format!("{}: {n}", f.display()), b))); } else { all.push((f.display().to_string(), b)); }
    }
}
/// Where the key, an address or their words can be read.
fn secrets(home: &Folder, p: &Page) -> Vec<String> {
    let mut all = vec![("what the page was told".to_string(), p.heard.clone().into_bytes())];
    everything(&home.0, &mut all);
    assert!(all.iter().any(|f| f.0.ends_with("log.txt")) && all.iter().any(|f| f.0.contains("mirror.json")));
    let has = |b: &[u8], w: &str| b.windows(w.len()).any(|p| p.eq_ignore_ascii_case(w.as_bytes())) || { let w: Vec<u8> = w.encode_utf16().flat_map(u16::to_le_bytes).collect(); b.windows(w.len()).any(|p| p == w) };
    // The key in the ways in which it could be written, and any part of an address or of their words.
    all.iter().flat_map(|(n, b)| ["SECRET", CDK, &seal::hex(CDK.as_bytes()), "cdk=", "files.test"].iter().filter(|w| has(b, w)).map(|w| format!("{n}: {w}")).collect::<Vec<_>>()).collect()
}
fn nothing_secret(home: &Folder, p: &Page) {
    assert_eq!(secrets(home, p), Vec::<String>::new());
    // It would be found.
    home.put("data/feedback/planted.zip", &zipped(&[("log.txt", format!("a line with {CDK}").as_bytes())]));
    assert_eq!(secrets(home, p).len(), 2);
    std::fs::remove_file(home.0.join("data/feedback/planted.zip")).unwrap();
}

/// Without a key nobody there is asked, whatever line was chosen; and it is as it always was.
#[test]
fn without_a_key_it_is_as_before() {
    let (home, store, again) = (Folder::new("no-key"), Store::new(), Again::default());
    renewed(&store);
    let fake = Fake::begin(&store, Says { question: code("403 Forbidden", 7002), file: vec![] });
    home.put("buoy.exe", b"old");
    let mut p = open_with(&home, &store, &again);
    let v = p.until("a new program", |v| v["shop"]["program"]["new"] == "99.0");
    assert_eq!(v["shop"]["mirror"], json!({ "on": false, "cdk": "none", "until": null, "checks": false, "why": null, "buy": "https://mirrorchyan.com/?source=buoy_settings" }));
    assert!(buoy::page::known(v["shop"]["mirror"]["buy"].as_str().unwrap()), "the page may open it");
    p.tell(json!({ "do": "line", "how": "mirror" }));
    p.tell(json!({ "do": "cdk-check" }));
    let v = p.until("chosen", |v| v["shop"]["mirror"]["on"] == true);
    assert_eq!((&v["shop"]["program"]["by"], &v["shop"]["program"]["fault"]), (&json!("free"), &Value::Null));
    p.tell(json!({ "do": "cdk", "cdk": "not a key" }));
    p.until("told", |v| v["says"][1] == "CDK 格式不对");
    p.tell(json!({ "do": "renew", "what": "program" }));
    let begin = Instant::now();
    while *again.lock().unwrap() == 0 { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.end();
    assert_eq!((std::fs::read(home.0.join("buoy.exe")).unwrap(), fake.asked()), (b"new for the PC".to_vec(), (0, 0, 0)));
    assert!(open_with(&home, &store, &again).until("again", |v| v["shop"].is_object())["shop"]["mirror"]["on"] == true, "the line is kept");
}

#[test]
fn mirror_fails_and_the_free_line_takes_over() {
    let (home, store, again) = (Folder::new("mirror"), Store::new(), Again::default());
    renewed(&store);
    let right = zipped(&[("Buoy/buoy.exe", b"new for the PC"), ("Buoy/README.txt", b"read")]);
    let (file, yes) = (answer("200 OK", &right), good("v99.0", json!({})));
    let fake = Fake::begin(&store, Says { question: yes.clone(), file: file.clone() });
    home.put("buoy.exe", b"old");
    let (shown, shows) = channel();
    let j = Journal::begin(&home.0.join("data"), &home.0).unwrap();
    let mut p = open_all(&home, &store, &again, false, j.clone(), shown);
    p.until("a new program", |v| v["shop"]["program"]["new"] == "99.0");
    p.tell(json!({ "do": "line", "how": "mirror" }));
    let cut = { let mut a = file.clone(); a.truncate(a.len() - 60); a };
    let no = code("403 Forbidden", 0);
    // What is answered to the question and in place of the file; the fault, what the player reads, what is known of the key then, and what they were asked.
    let bad: Vec<(&str, Vec<u8>, Vec<u8>, &str, &str, &str, (usize, usize, usize))> = vec![
        ("7001", code("403 Forbidden", 7001), vec![], "expired", "CDK 已过期", "expired", (1, 0, 0)),
        ("7002", code("403 Forbidden", 7002), vec![], "wrong", "CDK 无效", "wrong", (1, 0, 0)),
        ("7003", code("403 Forbidden", 7003), vec![], "spent", "今天的下载次数用完了", "good", (1, 0, 0)),
        ("7004", code("403 Forbidden", 7004), vec![], "mismatch", "这个 CDK 不能用于 Buoy", "wrong", (1, 0, 0)),
        ("7005", code("403 Forbidden", 7005), vec![], "blocked", "CDK 已封禁", "wrong", (1, 0, 0)),
        ("8001", code("404 Not Found", 8001), vec![], "missing", "Mirror 酱上没有这一版", "good", (1, 0, 0)),
        ("a code nobody knows", code("400 Bad Request", 1), vec![], "server", "Mirror 酱暂时用不了", "good", (1, 0, 0)),
        ("a fault of theirs", code("500 Internal Server Error", -1), vec![], "server", "Mirror 酱暂时用不了", "good", (1, 0, 0)),
        ("a web page", answer("502 Bad Gateway", b"<html>SECRETWORD"), vec![], "server", "Mirror 酱暂时用不了", "good", (1, 0, 0)),
        ("no answer", vec![], vec![], "line", "连不上 Mirror 酱", "good", (1, 0, 0)),
        ("no address", good("v99.0", json!({ "url": null })), vec![], "missing", "Mirror 酱上没有这一版", "good", (1, 0, 0)),
        ("another version", good("v98.0", json!({})), file.clone(), "missing", "Mirror 酱上没有这一版", "good", (1, 0, 0)),
        ("an address without a seal of its own", good("v99.0", json!({ "url": "http://files.test/x" })), file.clone(), "missing", "Mirror 酱上没有这一版", "good", (1, 0, 0)),
        ("8009 in place of the file", yes.clone(), code("403 Forbidden", 8009), "trial", "测试用的 CDK 不能下载", "good", (1, 1, 1)),
        ("7003 in place of the file", yes.clone(), code("200 OK", 7003), "spent", "今天的下载次数用完了", "good", (1, 1, 1)),
        ("it breaks off", yes.clone(), cut, "line", "连不上 Mirror 酱", "good", (1, 1, 1)),
        ("nothing of it", yes.clone(), vec![], "line", "连不上 Mirror 酱", "good", (1, 1, 1)),
        ("another program", yes.clone(), answer("200 OK", &zipped(&[("Buoy/buoy.exe", b"evil")])), "spoilt", "下载的文件不对，没有安装", "good", (1, 1, 1)),
        ("no program in it", yes.clone(), answer("200 OK", &zipped(&[("changes.json", b"[]")])), "spoilt", "下载的文件不对，没有安装", "good", (1, 1, 1)),
        ("no zip", yes.clone(), answer("200 OK", b"new for the PC"), "spoilt", "下载的文件不对，没有安装", "good", (1, 1, 1)),
        ("nothing sensible", no, vec![], "server", "Mirror 酱暂时用不了", "good", (1, 0, 0)),
    ];
    for (what, question, instead, fault, why, key, asked) in bad {
        fake.say(yes.clone(), file.clone());
        p.tell(json!({ "do": "cdk", "cdk": format!(" {CDK}\n") }));
        p.until("being looked at", |v| v["shop"]["mirror"]["checks"] == true);
        let v = p.until("a good key", |v| v["shop"]["mirror"]["checks"] == false);
        assert_eq!((&v["shop"]["mirror"]["cdk"], &v["shop"]["mirror"]["until"], &v["shop"]["mirror"]["why"], &v["shop"]["program"]["by"], &v["shop"]["program"]["fault"], &v["shop"]["program"]["why"]), (&json!("good"), &json!(4_000_000_000_000u64), &Value::Null, &json!("mirror"), &Value::Null, &Value::Null), "{what}");
        assert_eq!(fake.asked(), (1, 0, 0), "{what}: looking at a key costs nothing");
        fake.say(question, instead);
        p.tell(json!({ "do": "renew", "what": "program" }));
        p.until("coming", |v| v["shop"]["program"]["done"].is_number());
        let v = p.until(what, |v| v["shop"]["program"]["done"].is_null());
        assert_eq!((v["shop"]["program"]["fault"].as_str(), v["shop"]["program"]["why"].as_str(), v["shop"]["program"]["by"].as_str(), v["shop"]["mirror"]["cdk"].as_str(), fake.asked()), (Some(fault), Some(why), Some("mirror"), Some(key), asked), "{what}");
        assert_eq!((std::fs::read(home.0.join("buoy.exe")).unwrap(), *again.lock().unwrap()), (b"old".to_vec(), 0), "{what}");
    }
    // The same while a key is looked at.
    for (question, is, why) in [(code("403 Forbidden", 7001), "expired", "CDK 已过期"), (code("403 Forbidden", 7002), "wrong", "CDK 无效"), (vec![], "kept", "连不上 Mirror 酱")] {
        fake.say(question, vec![]);
        p.tell(json!({ "do": "cdk", "cdk": CDK }));
        p.until("being looked at", |v| v["shop"]["mirror"]["checks"] == true);
        let v = p.until("known", |v| v["shop"]["mirror"]["checks"] == false);
        assert_eq!((v["shop"]["mirror"]["cdk"].as_str(), v["shop"]["mirror"]["why"].as_str(), v["shop"]["program"]["by"] == "mirror"), (Some(is), Some(why), is == "kept"));
    }
    // It fails once more, he takes the other line, and the choice stays.
    fake.say(yes.clone(), vec![]);
    p.tell(json!({ "do": "renew", "what": "program" }));
    p.until("failed", |v| v["shop"]["program"]["fault"] == "line");
    p.tell(json!({ "do": "pack" }));
    p.until("packed", |v| v["says"][1].as_str().unwrap().contains("QQ"));
    assert!(shows.recv_timeout(Duration::from_secs(5)).unwrap().is_file());
    fake.say(yes, file);
    p.tell(json!({ "do": "renew", "what": "program", "line": "free" }));
    let begin = Instant::now();
    while *again.lock().unwrap() == 0 { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    let v = p.until("done", |v| v["shop"]["program"]["done"].is_null() && v["shop"]["program"]["fault"].is_null());
    assert_eq!((std::fs::read(home.0.join("buoy.exe")).unwrap(), fake.asked(), &v["shop"]["mirror"]["on"]), (b"new for the PC".to_vec(), (0, 0, 0), &json!(true)));
    j.flush();
    nothing_secret(&home, &p);
    let log = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
    for has in ["! Mirror: expired: code 7001", "! Mirror: server: status 502", "! Mirror: line: ", "! Mirror: spoilt: no buoy.exe in it", "Mirror: the key is good", "> line how mirror"] { assert!(log.contains(has), "{has}: {log}"); }
    p.end();
}

#[test]
fn the_program_comes_from_mirror() {
    for (phone, name, new) in [(false, "buoy.exe", &b"new for the PC"[..]), (true, "buoy.apk", b"new for phones")] {
        let (home, store, again) = (Folder::new(if phone { "mirror-phone" } else { "mirror-pc" }), Store::new(), Again::default());
        renewed(&store);
        let sent = if phone { new.to_vec() } else { zipped(&[("Buoy/buoy.exe", new)]) };
        let fake = Fake::begin(&store, Says { question: good("v99.0", json!({ "filesize": sent.len() })), file: answer("200 OK", &sent) });
        home.put(name, b"old");
        let j = Journal::begin(&home.0.join("data"), &home.0).unwrap();
        let mut p = open_all(&home, &store, &again, phone, j.clone(), channel().0);
        p.until("a new program", |v| v["shop"]["program"]["new"] == "99.0");
        p.tell(json!({ "do": "cdk", "cdk": CDK }));
        let v = p.until("good", |v| v["shop"]["mirror"]["cdk"] == "good");
        assert_eq!(v["shop"]["program"]["by"], "free", "the line is not chosen yet");
        p.end();
        // It is still there the next time, and nobody is asked for that.
        fake.asked.lock().unwrap().clear();
        let mut p = open_all(&home, &store, &again, phone, j.clone(), channel().0);
        p.tell(json!({ "do": "line", "how": "mirror" }));
        let v = p.until("chosen", |v| v["shop"]["program"]["by"] == "mirror");
        assert_eq!((&v["shop"]["mirror"]["cdk"], &v["shop"]["mirror"]["until"], fake.asked()), (&json!("good"), &json!(4_000_000_000_000u64), (0, 0, 0)));
        p.tell(json!({ "do": "renew", "what": "program" }));
        let begin = Instant::now();
        while *again.lock().unwrap() == 0 { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
        assert_eq!((std::fs::read(home.0.join(name)).unwrap(), fake.asked()), (new.to_vec(), (1, 1, 1)));
        let asked = fake.asked.lock().unwrap().clone();
        assert!(asked[0].contains(if phone { "&os=android&arch=arm64 " } else { "&os=win&arch=x64 " }) && asked[1..].iter().all(|h| !h.contains(CDK)), "{asked:?}");
        for h in &asked { for tells in ["user-agent:", "cookie:", "referer:", "authorization:"] { assert!(!h.to_ascii_lowercase().contains(tells), "{h}"); } }
        j.flush();
        nothing_secret(&home, &p);
        // Taken away it is gone from the disk too.
        p.tell(json!({ "do": "cdk", "cdk": "" }));
        p.until("gone", |v| v["shop"]["mirror"]["cdk"] == "none");
        p.end();
        assert!(std::fs::read_to_string(home.0.join("data/mirror.json")).unwrap().contains("\"key\":\"\""));
    }
}

// ---- plugins by others

/// The example that uses everything, as somebody's package.
fn parcel(id: &str, version: &str, more: &str) -> Vec<u8> {
    let interface = buoy::contract::version_text();
    let toml = format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\ninterface = \"{interface}\"\nauthor = \"somebody\"\nabout = \"a line\"\nneeds = []\nuses = [\"position@1\", \"route@1\"]\n{more}") + if more.contains("[game]") { "" } else { GAME };
    package::pack(&[("plugin.toml".to_string(), toml.into_bytes()), ("plugin.wasm".into(), std::fs::read(plugin("every").0.join("plugin.wasm")).unwrap())].into()).unwrap()
}
const GAME: &str = "[game]\nid = \"silver\"\nwindow = { class = \"UnrealWindow\", title = [\"Made-up game\"] }\n";
const KEY: &str = "[[key]]\nid = \"go\"\nname = \"Go\"\ndefault = \"Alt+G\"\n";
fn theirs<'a>(v: &'a Value, id: &str) -> &'a Value { v["guests"]["all"].as_array().and_then(|a| a.iter().find(|p| p["id"] == id)).unwrap_or(&Value::Null) }
fn fault(v: &Value) -> &str { v["guests"]["now"]["fault"]["say"].as_str().unwrap_or_default() }

#[test]
fn one_from_a_file() {
    let home = home();
    home.put("mine.zip", &parcel("mine", "1.0", KEY));
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("open", |v| plug(v, "every")["stage"] == "runs");
    let file = home.0.join("mine.zip");
    p.tell(json!({ "do": "add", "how": "file", "file": file }));
    let v = p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    let c = &v["guests"]["now"]["card"];
    assert_eq!((&c["name"], &c["author"], &c["does"]["keys"], &c["community"], &c["old"]), (&json!("mine"), &json!("somebody"), &json!([["Go", "Alt+G"]]), &json!(false), &Value::Null));
    assert!(!home.0.join("plugins/mine").exists(), "not before the player says so");
    p.tell(json!({ "do": "refuse" }));
    p.until("gone", |v| v["guests"]["now"].is_null());
    p.tell(json!({ "do": "accept" }));
    p.tell(json!({ "do": "add", "how": "file", "file": file }));
    p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    p.tell(json!({ "do": "accept" }));
    let v = p.until("there and at work", |v| plug(v, "mine")["stage"] == "runs");
    assert_eq!((&theirs(&v, "mine")["game"], &theirs(&v, "mine")["on"], &theirs(&v, "mine")["community"]), (&json!("silver"), &json!(true), &json!(false)));
    assert_eq!(Origins::read(&home.0.join("data")).from("mine"), Via::Import);
    p.tell(json!({ "do": "use", "id": "mine", "on": false }));
    p.until("off", |v| seat(v, "mine").is_null() && theirs(v, "mine")["on"] == false);
    p.tell(json!({ "do": "use", "id": "mine", "on": true }));
    p.until("on again", |v| plug(v, "mine")["stage"] == "runs");
    p.tell(json!({ "do": "remove", "id": "mine" }));
    p.until("deleted", |v| theirs(v, "mine").is_null() && plug(v, "mine").is_null());
    assert!(!home.0.join("plugins/mine").exists());
    p.end();
}

#[test]
fn one_from_a_repository_and_its_later_versions() {
    let (home, store) = (home(), Store::new());
    let mut p = open_with(&home, &store, &Again::default());
    let add = |p: &Page, repo: &str| p.tell(json!({ "do": "add", "how": "repo", "repo": repo }));
    add(&p, "not one");
    p.until("no address", |v| fault(v) == "这不是 GitHub 仓库的地址");
    add(&p, "https://github.com/some/one");
    p.until("cut off", |v| fault(v) == "连不上 GitHub" && v["guests"]["now"]["fault"]["far"] == true);
    store.release("some/one", "v1.0", &parcel("mine", "1.0", ""));
    add(&p, "https://github.com/some/one");
    p.until("looked through", |v| v["guests"]["now"]["card"]["repo"] == "some/one");
    p.tell(json!({ "do": "accept" }));
    p.until("there", |v| theirs(v, "mine")["version"] == "1.0");
    let kept = home.0.join("data/plugins/mine/mine");
    home.put("data/plugins/mine/mine/store/x", b"of the first");

    // Nothing in it that the player does not know.
    store.release("some/one", "v1.1", &parcel("mine", "1.1", ""));
    p.tell(json!({ "do": "plaza" }));
    p.until("a later one", |v| theirs(v, "mine")["new"] == "1.1");
    p.tell(json!({ "do": "add", "how": "id", "id": "mine" }));
    p.until("renewed", |v| theirs(v, "mine")["version"] == "1.1" && v["guests"]["now"].is_null());
    // A new key: he is asked.
    store.release("some/one", "v1.2", &parcel("mine", "1.2", KEY));
    p.tell(json!({ "do": "add", "how": "id", "id": "mine" }));
    let v = p.until("asked", |v| v["guests"]["now"]["card"].is_object());
    assert_eq!((&v["guests"]["now"]["card"]["new"]["keys"], &v["guests"]["now"]["card"]["old"], &theirs(&v, "mine")["version"]), (&json!([["Go", "Alt+G"]]), &json!("1.1"), &json!("1.1")));
    p.tell(json!({ "do": "accept" }));
    p.until("renewed", |v| theirs(v, "mine")["version"] == "1.2");
    assert!(kept.join("store/x").exists());

    // Called otherwise than what is in it.
    store.release("some/one", "v1.4", &parcel("mine", "1.3", ""));
    p.tell(json!({ "do": "add", "how": "id", "id": "mine" }));
    p.until("refused", |v| fault(v).contains("对不上"));
    store.release("some/one", "v1.2", &parcel("mine", "1.2", KEY));

    // Another's of the same name has to wait until this one is gone, and then finds nothing of it.
    store.release("an/other", "v9.0", &parcel("mine", "9.0", ""));
    add(&p, "an/other");
    p.until("refused", |v| fault(v).contains("先删除它"));
    p.tell(json!({ "do": "remove", "id": "mine" }));
    p.until("deleted", |v| theirs(v, "mine").is_null());
    add(&p, "an/other");
    p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    p.tell(json!({ "do": "accept" }));
    p.until("there", |v| theirs(v, "mine")["version"] == "9.0");
    assert!(!kept.join("store/x").exists());
    p.tell(json!({ "do": "remove", "id": "mine" }));
    p.until("deleted", |v| theirs(v, "mine").is_null());
    // GitHub does not care about the case.
    store.release("Some/One", "v1.2", &parcel("mine", "1.2", KEY));
    add(&p, "Some/One");
    p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    p.tell(json!({ "do": "accept" }));
    p.until("there", |v| theirs(v, "mine")["version"] == "1.2");
    assert_eq!(std::fs::read(kept.join("store/x")).unwrap(), b"of the first", "the first one has its own again");
    p.end();
}

/// Without anything written down, and before there is a list, nobody knows that they are ours. Once there is one they are, with all they kept.
#[test]
fn ours_are_known_by_the_list() {
    let (home, store) = (home(), Store::new());
    std::fs::remove_file(home.0.join("data/origins.json")).unwrap();
    home.put("data/plugins/place-every/every/store/x", b"kept");
    store.list(json!({ "serial": 1, "plugins": [store.pack(BOTH, "1.0", &Parts::new().all(false))] }));
    *store.held.lock().unwrap() = "test/index";
    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("a stranger so far", |v| theirs(v, BOTH)["there"] == true && !plug(v, "every").is_null());
    *store.held.lock().unwrap() = "";
    p.until("ours", |v| v["shop"]["known"] == true && theirs(v, BOTH).is_null() && plug(v, "every")["stage"] == "runs");
    p.end();
    let origins = Origins::read(&home.0.join("data"));
    assert_eq!((origins.from(BOTH), origins.from("unruly")), (Via::Ours, Via::Import));
    assert_eq!(std::fs::read(home.0.join("data/plugins/place-every/every/store/x")).unwrap(), b"kept");
}

/// Neither by a package nor by hand does anybody stand in for one of ours.
#[test]
fn nobody_goes_by_our_names() {
    let (home, store) = (home(), Store::new());
    store.list(json!({ "serial": 1, "plugins": [store.plugin("official", "1.0", "", b"")], "games": [{ "id": "city", "name": "City", "packs": [{ "id": "official" }] }] }));
    let mut p = open_with(&home, &store, &Again::default());
    p.until("listed", |v| v["shop"]["known"] == true);
    let game = |id: &str, title: &str| format!("[game]\nid = \"{id}\"\nwindow = {{ class = \"UnrealWindow\", title = [\"{title}\"] }}\n");
    let own = std::fs::read_to_string(home.0.join("plugins/place-every/place/plugin.toml")).unwrap();
    let window = own.lines().find(|l| l.starts_with("window")).unwrap().to_string();
    let same = format!("[game]\nid = \"copy\"\n{window}\n");
    for (zip, why) in [(parcel("official", "1.0", ""), "官方插件的名字"), (parcel("mine", "1.0", &same), "同一个游戏窗口"), (parcel("mine", "1.0", &game("web", "微信")), "不合规定"), (b"PK".to_vec(), "不是 Buoy 的插件包")] {
        home.put("a.zip", &zip);
        p.tell(json!({ "do": "add", "how": "file", "file": home.0.join("a.zip") }));
        p.until(why, |v| fault(v).contains(why));
        p.tell(json!({ "do": "refuse" }));
        p.until("over", |v| v["guests"]["now"].is_null());
    }
    for (n, b) in package::open(&parcel("official", "1.0", "")).unwrap() { home.put(&format!("plugins/by-hand/{n}"), &b); }
    p.tell(json!({ "do": "scan" }));
    let v = p.until("not used", |v| v["shop"]["bad"].as_array().is_some_and(|b| b.iter().any(|b| b["name"] == "official" && b["known"] == true)));
    assert!(theirs(&v, "official").is_null());
    // One for a later program: its plugin.toml may hold what nobody knows here.
    for (n, b) in package::open(&parcel("late", "1.0", "")).unwrap() { home.put(&format!("plugins/late/{n}"), &b); }
    home.put("plugins/late/plugin.toml", b"id = \"late\"\nname = \"late\"\nversion = \"1.0\"\ninterface = \"0.99\"\nunheard = 1\n");
    p.tell(json!({ "do": "scan" }));
    p.until("to be updated for", |v| v["shop"]["bad"].as_array().is_some_and(|b| b.iter().any(|b| b["name"] == "late" && b["known"] == true && b["why"] == "先更新 Buoy")));
    p.end();
}

#[test]
fn those_that_the_community_has() {
    let (home, store) = (home(), Store::new());
    let zip = parcel("mine", "1.0", KEY);
    store.files.lock().unwrap().insert("https://shop.test/others/packages/mine.zip".into(), zip.clone());
    let entry = json!({ "id": "mine", "name": "Mine", "author": "somebody", "version": "1.0", "interface": buoy::contract::version_text(), "tags": ["timer"], "cover": { "at": "packages/cover.png", "sha256": sha(b"\x89PNG") }, "repo": "some/one", "at": "packages/mine.zip", "size": zip.len(), "sha256": sha(&zip), "deeds": { "game": ["silver", ["Made-up game"]], "keys": [["Go", "Alt+G"]] } });
    store.list(json!({ "serial": 1 }));
    store.others(json!({ "serial": 1, "plugins": [entry] }));
    // Nobody hears that the list cannot be had, and everything else goes on: the shop has nothing to complain of.
    let there = store.files.lock().unwrap().remove("https://shop.test/others/index.json").unwrap();
    let mut p = open_with(&home, &store, &Again::default());
    let v = p.until("without the list", |v| v["guests"]["why"].is_string() && v["shop"]["known"] == true);
    assert!(v["shop"]["why"].is_null() && v["says"][1] == "" && v["guests"]["now"].is_null() && v["guests"]["all"] == json!([]), "{v:#}");
    p.tell(json!({ "do": "plaza" }));
    store.files.lock().unwrap().insert("https://shop.test/others/index.json".into(), there);
    p.tell(json!({ "do": "look" }));
    store.files.lock().unwrap().insert("https://shop.test/others/packages/cover.png".into(), b"\x89PNG".to_vec());
    let v = p.until("offered", |v| theirs(v, "mine")["there"] == false);
    assert_eq!((&theirs(&v, "mine")["tags"], &theirs(&v, "mine")["cover"]), (&json!(["timer"]), &Value::Null));
    // Its picture is fetched once the player looks.
    p.tell(json!({ "do": "plaza" }));
    let v = p.until("a picture", |v| theirs(v, "mine")["cover"].is_string());
    assert_eq!(p.shelf.lock().unwrap()[theirs(&v, "mine")["cover"].as_str().unwrap()].read().unwrap(), b"\x89PNG");
    assert_eq!((&theirs(&v, "mine")["game"], &theirs(&v, "mine")["community"]), (&json!("silver"), &json!(true)));
    p.tell(json!({ "do": "add", "how": "community", "community": "mine" }));
    p.until("shown", |v| v["guests"]["now"]["card"]["community"] == true);
    p.tell(json!({ "do": "accept" }));
    p.until("there", |v| theirs(v, "mine")["there"] == true);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("at work", |v| plug(v, "mine")["stage"] == "runs");
    // It is taken off the list: it stops at once, and the player reads why.
    store.others(json!({ "serial": 2, "stopped": [{ "id": "mine", "why": "读错了位置" }] }));
    p.tell(json!({ "do": "look" }));
    let v = p.until("stopped", |v| plug(v, "mine").is_null() && v["shop"]["bad"].as_array().is_some_and(|b| b.iter().any(|b| b["name"] == "mine")));
    assert!(v["shop"]["bad"].as_array().unwrap().iter().any(|b| b["why"] == "已下架：读错了位置"), "{v:#}");
    assert_eq!(plug(&v, "every")["stage"], "runs", "the others go on");
    p.tell(json!({ "do": "remove", "id": "mine" }));
    p.until("deleted", |v| v["shop"]["bad"].as_array().is_some_and(|b| b.iter().all(|b| b["name"] != "mine")));
    assert!(!home.0.join("plugins/mine").exists() && std::fs::read_dir(home.0.join("data/covers")).unwrap().count() == 0);
    // Another file than the list says is none.
    let wrong = json!({ "id": "other", "name": "Other", "version": "1.0", "interface": buoy::contract::version_text(), "at": "packages/mine.zip", "size": 1, "sha256": "0", "deeds": { "game": ["silver", ["Made-up game"]] } });
    store.others(json!({ "serial": 3, "plugins": [wrong] }));
    p.tell(json!({ "do": "look" }));
    p.until("offered", |v| theirs(v, "other")["there"] == false);
    p.tell(json!({ "do": "add", "how": "community", "community": "other" }));
    p.until("not taken", |v| fault(v) == "没下完");
    p.end();
}
