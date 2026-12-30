//! The program behind its window, driven as the page drives it: with example plugins, a made-up game and without any window.
mod bench;
use bench::*;
use buoy::journal::Journal;
use buoy::files::Where;
use buoy::hub::Game;
use buoy::origins::{Origin, Origins, Via};
use buoy::package;
use buoy::picture::Image;
use buoy::program::{Line, Msg, Program, Shelf, World as Around};
use buoy::{seal, shop};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Again = Arc<Mutex<u32>>;
/// The shop on a made-up server, and what else is there.
#[derive(Clone)]
struct Store { files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>, key: seal::Secret, /// What is in the address of files that do not come yet.
    held: Arc<Mutex<&'static str>>, /// What was sent, where to and with which ticket, and what is answered next; without an answer the line is dead.
    /// Where some addresses send whoever asks.
    leads: Arc<Mutex<BTreeMap<String, (u16, String)>>>, community: seal::Secret,
    sent: Arc<Mutex<Vec<(String, String, Vec<u8>)>>>, answers: Arc<Mutex<Vec<(u16, &'static str)>>> }
impl Store {
    fn new() -> Store { Store { files: Default::default(), key: seal::new().unwrap(), held: Default::default(), leads: Default::default(), community: seal::new().unwrap(), sent: Default::default(), answers: Default::default() } }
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
impl buoy::files::Net for Store {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://shop.test") && !url.starts_with("https://release-assets.") { return Web::default().get(url, so_far); }
        while { let held = *self.held.lock().unwrap(); !held.is_empty() && url.contains(held) } { std::thread::sleep(Duration::from_millis(20)); }
        self.files.lock().unwrap().get(url).cloned().ok_or("404".into())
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

struct Page { line: Line, news: Receiver<String>, last: Value, screen: Screen, shelf: Shelf, guides: Arc<AtomicBool>, there: Arc<Mutex<Vec<String>>>, thread: Option<std::thread::JoinHandle<()>> }

fn open(home: &Folder) -> Page { open_with(home, &Store::new(), &Again::default()) }
fn open_with(home: &Folder, store: &Store, again: &Again) -> Page { open_all(home, store, again, false, Journal::default(), channel().0) }
/// `shown`: the files that the player was shown in their folder.
fn open_all(home: &Folder, store: &Store, again: &Again, phone: bool, journal: Journal, shown: std::sync::mpsc::Sender<std::path::PathBuf>) -> Page {
    let screen = Screen::new((1920, 1080), Box::new(|x, y| [90, (x / 8) as u8, (y / 8) as u8]));
    let (shelf, guides, there) = (Shelf::default(), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(vec![])));
    let ((out, news), (send, line)) = (channel(), channel());
    let (plugins, data, s) = (home.0.join("plugins"), home.0.join("data"), screen.clone());
    let (store, again, program) = (store.clone(), again.clone(), Some(home.0.clone()));
    let (shelf_too, guides_too, there_too) = (shelf.clone(), guides.clone(), there.clone());
    let thread = std::thread::spawn(move || {
        let (p, l) = Program::new(Around {
            plugins, data, shelf: shelf_too, guides: guides_too, overlay: false, journal, reveal: Box::new(move |f| { let _ = shown.send(f.into()); }),
            source: Box::new(move |_, _| Box::new(s.clone())),
            there: Box::new(move |all| all.iter().map(|w| there_too.lock().unwrap().iter().any(|t| w.title.contains(t))).collect()),
            shop: store.address(), community: Some(shop::Address { urls: vec!["https://shop.test/others/index.json".into()], branch: "main", key: store.community[..64].try_into().unwrap() }), program, phone, again: Box::new(move || { *again.lock().unwrap() += 1; Ok(()) }),
            net: Box::new(move || Ok(Box::new(store.clone()))),
            out: Box::new(move |t| { let _ = out.send(t); }),
        });
        send.send(l).unwrap();
        p.run();
    });
    let line = line.recv().unwrap();
    line.tell(Msg::Window(true));
    Page { line, news, last: Value::Null, screen, shelf, guides, there, thread: Some(thread) }
}
impl Page {
    fn tell(&self, v: Value) { self.line.tell(Msg::Do(v)); }
    /// What the page knows as soon as this is so.
    fn until(&mut self, what: &str, so: impl Fn(&Value) -> bool) -> Value {
        let begin = Instant::now();
        while self.last.is_null() || !so(&self.last) {
            let left = Duration::from_secs(20).checked_sub(begin.elapsed());
            match left.and_then(|l| self.news.recv_timeout(l).ok()) { Some(t) => self.last = serde_json::from_str(&t).unwrap(), None => panic!("not {what}: {:#}", self.last) }
        }
        self.last.clone()
    }
    fn image(&self, name: &Value) -> Image {
        let at = self.shelf.lock().unwrap().get(name.as_str().unwrap()).cloned().expect("it is on the shelf");
        Image::decode(&at.read().unwrap()).unwrap()
    }
    fn end(mut self) { self.line.tell(Msg::Quit); self.thread.take().unwrap().join().unwrap(); }
}
fn plug<'a>(v: &'a Value, id: &str) -> &'a Value { v["open"]["plugins"].as_array().and_then(|a| a.iter().find(|p| p["id"] == id)).unwrap_or(&Value::Null) }
fn press<'a>(v: &'a Value, plugin: &str, id: &str) -> &'a Value { plug(v, plugin)["keys"].as_array().and_then(|a| a.iter().find(|k| k["id"] == id)).map_or(&Value::Null, |k| &k["press"]) }

/// A game that brings where the player is, a function that needs it, one that needs nothing, one of another game, one that needs
/// what nobody gives, and one that cannot be read.
/// As if the program itself had installed them, as they are now.
fn ours(home: &Folder) {
    let mut origins = Origins::read(&home.0.join("data"));
    for id in ["place", "every", "elsewhere", "hungry", "unruly"] {
        let print = origins.print(&home.0.join("plugins").join(id)).unwrap();
        origins.put(id, Origin { from: Via::Ours, print, ..Origin::default() }).unwrap();
    }
}
fn home() -> Folder {
    let home = Folder::new("home");
    let put = |from: &str, id: &str, change: &dyn Fn(String) -> String| {
        let f = plugin(from);
        for file in ["plugin.wasm"] { home.put(&format!("plugins/{id}/{file}"), &std::fs::read(f.0.join(file)).unwrap()); }
        let toml = std::fs::read_to_string(f.0.join("plugin.toml")).unwrap().replace("\r\n", "\n");
        home.put(&format!("plugins/{id}/plugin.toml"), change(toml).as_bytes());
    };
    let looks = |t: String| t.split("[[screen]]").next().unwrap().to_string();
    put("reader", "place", &|t| looks(t).replace("id = \"reader\"", "id = \"place\"").replace("awake-on = [\"silver:walking\"]\n", ""));
    let every = |id: &str, awake: &str, needs: &str| { let (id, awake, needs) = (id.to_string(), awake.to_string(), needs.to_string()); move |t: String| {
        let data = "[[data]]\nid = \"d\"\nname = \"照片\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"\n";
        looks(t).replace("id = \"every\"", &format!("id = \"{id}\"")).replace("name = \"全部\"", &format!("name = \"{id}\"")).replace("awake-on = [\"*:walking\", \"city:sign\"]", &awake).replace("position@1", &needs) + data
    } };
    put("every", "every", &every("every", "", "position@1"));
    put("every", "elsewhere", &every("elsewhere", "awake-on = [\"city:sign\"]", "position@1"));
    put("every", "hungry", &every("hungry", "", "places@1"));
    put("unruly", "unruly", &|t| t);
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
    home.put("data/games/silver/panels.json", json!([
        { "plugin": "every", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["row", "", "plain"], ["text", "去那里", "title"], ["key", "go", ""], ["end", "", ""], ["image", "red.png", "photo"]] } },
        { "plugin": "every", "panel": { "id": "bad", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["end", "", ""]] } },
        { "plugin": "gone", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["text", "x", "text"]] } },
    ]).to_string().as_bytes());
    home.put("plugins/every/red.png", &Image { w: 40, h: 20, rgba: [255, 0, 0, 255].repeat(800) }.png().unwrap());
    let mut p = open(&home);
    p.tell(json!({ "do": "hello" }));
    let v = p.until("there", |v| v["games"].is_array());
    assert_eq!((v["games"].as_array().unwrap().len(), &v["games"][0]["id"], &v["games"][0]["there"], &v["open"], &v["last"]), (1, &json!("silver"), &json!(false), &Value::Null, &json!("")));
    p.there.lock().unwrap().push("Made-up game".into());
    p.until("seen that the game runs", |v| v["games"][0]["there"] == true);

    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| plug(v, "every")["stage"] == "runs" && plug(v, "unruly")["stage"] == "runs" && !plug(v, "every")["choice"].is_null());
    let ids: Vec<&str> = v["open"]["plugins"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["place", "every", "unruly"], "the game first, and only what finds in it what it needs");
    assert_eq!((&v["open"]["state"], &v["shop"]["bad"][0]["name"], &plug(&v, "every")["home"], &plug(&v, "place")["function"]), (&json!("off"), &json!("broken"), &json!({ "number": 1, "note": "n" }), &json!(false)));
    assert_eq!(v["open"]["fetch"][0], json!({ "plugin": "every", "name": "照片", "from": "example.org", "live": null, "on": null, "whole": "", "all": 0, "missing": 0, "why": null }));

    // Keys: what is taken from another one gets the old one in exchange.
    assert_eq!((press(&v, "every", "go"), press(&v, "unruly", "act"), &v["open"]["keys"][0]["press"]), (&json!("F8"), &json!("F9"), &json!("Alt+Shift+M")));
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "F9" }));
    let v = p.until("changed", |v| press(v, "every", "go") == "F9");
    assert_eq!(press(&v, "unruly", "act"), "F8");
    p.tell(json!({ "do": "key", "plugin": "", "id": "moves", "press": "Shift+Alt+K" }));
    p.until("changed", |v| v["open"]["keys"][0]["press"] == "Shift+Alt+K");
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "K" }));
    let v = p.until("told", |v| v["says"][0] == 1);
    assert_eq!(press(&v, "every", "go"), "F9");

    // A file that a plugin offers, where he wants it; and one that is not there.
    let to = home.0.join("进度.json");
    p.tell(json!({ "do": "export", "plugin": "every", "file": "red.png", "to": to }));
    p.until("saved", |v| v["says"][1] == "已导出");
    assert_eq!(std::fs::read(&to).unwrap(), std::fs::read(home.0.join("plugins/every/red.png")).unwrap());
    p.tell(json!({ "do": "export", "plugin": "every", "file": "nothing.json", "to": to }));
    p.until("told", |v| v["says"][1] == "没有可以导出的");

    // The panels as they will look, larger when the player wants it so.
    p.tell(json!({ "do": "panels", "on": true }));
    let v = p.until("shown", |v| v["open"]["panels"].as_array().is_some_and(|a| !a.is_empty()));
    let small = p.image(&v["open"]["panels"][0]["image"]);
    assert_eq!((v["open"]["panels"].as_array().unwrap().len(), v["open"]["panels"][0]["own"].clone()), (1, json!(false)));
    assert!(small.w > 40 && small.h > 15 && small.rgba.chunks(4).any(|p| p[3] == 0) && small.rgba.chunks(4).any(|p| p[3] > 200), "{}x{}", small.w, small.h);
    assert!(small.rgba.chunks(4).filter(|p| p[0] > 200 && p[1] < 40).count() > 100, "with its picture, though nothing is shown in the game");
    let (at, name) = (v["open"]["panels"][0]["at"].clone(), v["open"]["panels"][0]["name"].clone());
    assert_eq!((name, at["wide"].clone(), at["high"].clone()), (json!("panel"), json!(2560), json!(1440)), "called as its plugin.toml says");
    assert!((at["x"].as_i64().unwrap() - 144).abs() < 200 && (at["y"].as_i64().unwrap() - 144).abs() < 100, "{at}");
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p", "size": 1.5, "shade": 0.5 }));
    let v = p.until("larger", |v| v["open"]["panels"][0]["own"] == true);
    let large = p.image(&v["open"]["panels"][0]["image"]);
    assert!((large.w as f32 / small.w as f32 - 1.5).abs() < 0.12, "{} after {}", large.w, small.w);
    p.tell(json!({ "do": "put", "plugin": "every", "id": "p" }));
    p.until("as before", |v| v["open"]["panels"][0]["own"] == false);
    p.tell(json!({ "do": "panels", "on": false }));
    p.until("gone", |v| v["open"]["panels"] == json!([]));
    assert!(p.shelf.lock().unwrap().values().all(|w| matches!(w, Where::Disk(_))), "painted ones are not kept");

    p.tell(json!({ "do": "set", "plugin": "every", "id": "word", "value": "b" }));
    p.until("set", |v| plug(v, "every")["settings"][0]["value"] == "b");
    p.tell(json!({ "do": "fetch", "plugin": "every", "on": true }));
    p.until("agreed", |v| v["open"]["fetch"][0]["on"] == true);
    p.tell(json!({ "do": "remove", "game": "silver", "id": "unruly" }));
    let v = p.until("away", |v| plug(v, "unruly")["added"] == false);
    assert!(home.0.join("plugins/unruly/plugin.wasm").is_file(), "the only copy there is");
    assert_eq!(plug(&v, "every")["stage"], "runs");
    assert!(p.screen.0.lock().unwrap().taken.is_empty(), "the game is not looked at before the player begins");
    assert!(!p.guides.load(Relaxed));

    p.tell(json!({ "do": "start", "on": true }));
    p.until("guided", |v| v["open"]["state"] == "front");
    assert!(p.guides.load(Relaxed));
    let begin = Instant::now();
    while p.screen.0.lock().unwrap().taken.is_empty() { assert!(begin.elapsed() < Duration::from_secs(10), "no picture"); std::thread::sleep(Duration::from_millis(50)); }
    // Going back to the other games does not end it, and neither does closing the window.
    p.tell(json!({ "do": "leave" }));
    p.line.tell(Msg::Window(false));
    std::thread::sleep(Duration::from_millis(300));
    while p.news.try_recv().is_ok() {}
    p.screen.game(Game::Gone);
    assert!(p.news.recv_timeout(Duration::from_millis(1500)).is_err(), "nobody is there to hear it");
    p.line.tell(Msg::Window(true));
    p.until("back", |v| v["open"]["state"] == "gone");
    p.tell(json!({ "do": "start", "on": false }));
    p.until("ended", |v| v["open"]["state"] == "off");
    let n = p.screen.0.lock().unwrap().taken.len();
    p.screen.game(Game::Front);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(p.screen.0.lock().unwrap().taken.len(), n, "ended is ended");
    p.tell(json!({ "do": "leave" }));
    p.until("left", |v| v["open"].is_null());
    p.end();

    // The next time everything is as it was left.
    let mut p = open(&home);
    let v = p.until("there", |v| v["games"].is_array());
    assert_eq!((&v["last"], &v["games"][0]["home"], v["games"][0]["last"].as_u64().unwrap() > 0), (&json!("silver"), &json!(["every", 1.0, "n"]), true));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| plug(v, "every")["stage"] == "runs");
    assert_eq!((press(&v, "every", "go"), &v["open"]["keys"][0]["press"], &plug(&v, "unruly")["added"], &plug(&v, "every")["settings"][0]["value"], &v["open"]["fetch"][0]["on"]), (&json!("F9"), &json!("Shift+Alt+K"), &json!(false), &json!("b"), &json!(true)));
    p.tell(json!({ "do": "get", "game": "silver", "id": "unruly" }));
    p.until("there again", |v| plug(v, "unruly")["stage"] == "runs");
    p.end();
}

/// A game whose plugin has to fetch a map first: nothing starts without it, then all at once.
#[test]
fn a_map_comes_first() {
    let home = home();
    let file = "plugins/place/plugin.toml";
    let toml = std::fs::read_to_string(home.0.join(file)).unwrap();
    let source = |from: &str| format!("{toml}\n[[data]]\nid = \"m\"\nname = \"地图\"\nfrom = [{from}]\nlist = \"map.txt\"\nwhole = true\n");
    home.put("plugins/place/map.txt", b"map/one\t1\nmap/two\t2\n");
    let fetch = |on: Value, missing: u32, all: u32| json!({ "plugin": "place", "name": "地图", "from": "example.org", "live": null, "on": on, "whole": "地图", "all": all, "missing": missing, "why": null });
    let waits = |v: &Value| ["place", "every"].iter().all(|id| plug(v, id)["stage"] == "starts");

    // Nobody has it.
    home.put(file, source("\"https://example.org/missing\"").as_bytes());
    ours(&home);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("asked", |v| v["open"]["fetch"][0]["missing"] == 2 && !v["open"]["plugins"].as_array().unwrap().is_empty());
    assert_eq!((&v["open"]["fetch"][0], waits(&v)), (&fetch(Value::Null, 2, 2), true));
    p.tell(json!({ "do": "fetch", "plugin": "place", "on": true }));
    let v = p.until("failed", |v| v["open"]["fetch"][0]["why"].is_string());
    assert!(waits(&v) && v["open"]["fetch"][0]["why"].as_str().unwrap().contains("404"));
    p.end();

    // The second address has it; the player has agreed before.
    home.put(file, source("\"https://example.org/missing\", \"https://example.org/m\"").as_bytes());
    ours(&home);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("begun", |v| plug(v, "every")["stage"] == "runs" && plug(v, "place")["stage"] == "runs");
    assert_eq!(v["open"]["fetch"][0], fetch(json!(true), 0, 0));
    assert!(["one", "two"].iter().all(|f| home.0.join("data/games/silver/place/data/m/map").join(f).is_file()));
    p.end();

    // Something to spare that nobody has keeps no plugin waiting.
    home.put("plugins/place/more.txt", b"high\n");
    home.put(file, format!("{}\n[[data]]\nid = \"h\"\nname = \"高度\"\nfrom = \"https://example.org/missing\"\nlist = \"more.txt\"\nwhole = true\nspare = true\n", source("\"https://example.org/m\"")).as_bytes());
    ours(&home);
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("opened", |v| v["open"]["plugins"].as_array().is_some_and(|p| !p.is_empty()));
    p.tell(json!({ "do": "fetch", "plugin": "place", "on": true }));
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
            { "id": "silver", "name": "银", "plugins": [{ "id": "every" }], "art": art(silver) },
            { "id": "gold", "name": "金", "plugins": [{ "id": "every" }], "art": art(&["nowhere.png"]) }] }));
    };
    let shop = |v: &Value, i: usize, k: &str| v["shop"]["games"][i][k].clone();
    let files = || std::fs::read_dir(home.0.join("data/pictures")).into_iter().flatten().flatten().count();
    store.put("page.png", b"<html>");
    store.put("one.png", &png(40, 20, &[120; 800]));
    list(1, &["page.png", "one.png"]);
    let mut p = open_with(&home, &store, &Again::default());
    let v = p.until("the last picture", |v| v["games"][0]["picture"].is_string());
    assert_eq!((p.image(&v["games"][0]["seen"]).w, &v["games"][0]["ground"]), (30, &json!("art")));
    let v = p.until("the picture", |v| shop(v, 0, "picture").is_string());
    assert_eq!((p.image(&v["games"][0]["picture"]).w, p.image(&v["games"][0]["seen"]).w, shop(&v, 0, "eye"), &v["games"][0]["picture"]), (40, 30, json!("10% 20%"), &shop(&v, 0, "picture")));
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
    let v = p.until("there", |v| v["games"][0]["picture"].is_string());
    assert_eq!(p.image(&v["games"][0]["picture"]).w, 50);
    p.end();
}

/// A file that cannot be read is set aside, and the program begins as if there was none.
#[test]
fn what_a_game_has_no_use_for_is_not_listed() {
    let home = home();
    let change = |id: &str, all: &[(&str, &str)]| {
        let file = home.0.join(format!("plugins/{id}/plugin.toml"));
        let toml = all.iter().fold(std::fs::read_to_string(&file).unwrap(), |t, (from, to)| { assert!(t.contains(from), "{from}"); t.replace(from, to) });
        std::fs::write(&file, toml).unwrap();
    };
    // One gives a fact as it starts, and nobody gives the other.
    change("unruly", &[("gives = [\"items@1\"]", "gives = [\"places@1\"]"), ("default = \"nothing\"", "default = \"publish at start\"")]);
    change("every", &[("gives = ", "uses = [\"places@1\", \"map@1\"]\ngives = "), ("default = \"F8\"", "default = \"F8\"\nwith = \"places@1\""), ("default = \"a\"", "default = \"a\"\nwith = \"map@1\"")]);
    ours(&home);
    let mut p = open(&home);
    p.there.lock().unwrap().push("Made-up game".into());
    p.tell(json!({ "do": "hello" }));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("open", |v| press(v, "every", "go") == "F8");
    assert_eq!(plug(&v, "every")["settings"], json!([]));
    // Without the one that gives it there is no key either.
    p.tell(json!({ "do": "remove", "game": "silver", "id": "unruly" }));
    p.until("gone", |v| plug(v, "every")["keys"] == json!([]));
    p.end();
}

#[test]
fn spoilt_settings() {
    let home = home();
    home.put("data/program.json", b"{");
    let mut p = open(&home);
    p.until("told", |v| v["says"][0] == 1 && v["games"][0]["id"] == "silver");
    p.end();
    assert_eq!(std::fs::read(home.0.join("data/program.bad")).unwrap(), b"{");
}

fn offer<'a>(v: &'a Value, game: &str, id: &str) -> &'a Value {
    v["shop"]["games"].as_array().and_then(|a| a.iter().find(|g| g["id"] == game)).and_then(|g| g["plugins"].as_array()?.iter().find(|p| p["id"] == id)).unwrap_or(&Value::Null)
}

/// What is asked for while something else still comes is there in the end, in the games it was asked for and in no other.
#[test]
fn many_downloads_at_once() {
    let built = home();
    let of = |id: &str, f: &str| std::fs::read(built.0.join("plugins").join(id).join(f)).unwrap();
    let text = |id: &str| String::from_utf8(of(id, "plugin.toml")).unwrap();
    let version = |id: &str| text(id).lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"').map(String::from)).unwrap();
    let other = text("place").replace("id = \"place\"", "id = \"other\"").replace("id = \"silver\"", "id = \"gold\"").replace("Made-up game", "Other game");
    let lone = text("every").replace("id = \"every\"", "id = \"lone\"");
    let store = Store::new();
    let both = json!([{ "id": "every" }, { "id": "lone" }]);
    store.list(json!({ "serial": 1,
        "plugins": [store.plugin("place", &version("place"), &text("place"), &of("place", "plugin.wasm")), store.plugin("other", &version("place"), &other, &of("place", "plugin.wasm")),
            store.plugin("every", &version("every"), &text("every"), &of("every", "plugin.wasm")), store.plugin("lone", &version("every"), &lone, &of("every", "plugin.wasm"))],
        "games": [{ "id": "silver", "name": "银", "by": "place", "plugins": both }, { "id": "gold", "name": "金", "by": "other", "plugins": both }] }));
    let get = |p: &Page, game: &str, id: &str| p.tell(json!({ "do": "get", "game": game, "id": id }));
    let has = |v: &Value| ["silver", "gold"].map(|g| ["every", "lone"].map(|i| offer(v, g, i)["there"] == true));
    let quiet = |v: &Value| ["silver", "gold"].iter().all(|g| ["every", "lone"].iter().all(|i| offer(v, g, i)["done"].is_null()));
    let start = |name: &str| { let home = Folder::new(name); let mut p = open_with(&home, &store, &Again::default()); p.until("listed", |v| v["shop"]["games"].as_array().is_some_and(|g| g.len() == 2)); (home, p) };

    // The first game is there, what was asked for in it is not yet, and the same is asked for in the second.
    let (_a, mut p) = start("both");
    *store.held.lock().unwrap() = "/every/";
    get(&p, "silver", "every");
    p.until("the first game", |v| v["games"].as_array().unwrap().len() == 1);
    get(&p, "gold", "every");
    p.until("asked for", |v| offer(v, "gold", "every")["done"].is_number());
    *store.held.lock().unwrap() = "";
    assert_eq!(has(&p.until("all there", |v| quiet(v) && offer(v, "gold", "every")["there"] == true)), [[true, false], [true, false]]);
    p.end();

    // Two functions of one game; the first, had by another game, is there before the game is.
    let (_b, mut p) = start("two");
    *store.held.lock().unwrap() = "/place/";
    get(&p, "gold", "every");
    get(&p, "silver", "every");
    p.until("the other game", |v| offer(v, "gold", "every")["there"] == true);
    get(&p, "silver", "lone");
    p.until("asked for", |v| offer(v, "silver", "lone")["done"].is_number());
    *store.held.lock().unwrap() = "";
    assert_eq!(has(&p.until("all there", |v| quiet(v) && offer(v, "silver", "lone")["there"] == true)), [[true, true], [true, false]]);
    p.end();

    // Each something else, asked for before anything is there.
    let (_c, mut p) = start("apart");
    *store.held.lock().unwrap() = "@plugin";
    get(&p, "silver", "every");
    get(&p, "gold", "lone");
    p.until("coming", |v| offer(v, "gold", "lone")["done"].is_number());
    *store.held.lock().unwrap() = "";
    assert_eq!(has(&p.until("all there", |v| quiet(v) && v["games"].as_array().unwrap().len() == 2)), [[true, false], [false, true]]);
    p.end();
}

/// A new version of which one file cannot be had: the old one stays, and the next time, even after the program was closed, only that file comes.
#[test]
fn a_download_that_breaks_off_goes_on() {
    let built = home();
    let of = |id: &str, f: &str| std::fs::read(built.0.join("plugins").join(id).join(f)).unwrap();
    let toml = |id: &str, version: &str| { let t = String::from_utf8(of(id, "plugin.toml")).unwrap(); let old = t.lines().find(|l| l.starts_with("version")).unwrap().to_string(); t.replace(&old, &format!("version = \"{version}\"")) };
    let store = Store::new();
    let list = |serial: u64, every: &str| { let new = store.plugin("every", every, &toml("every", every), &of("every", "plugin.wasm")); store.list(json!({ "serial": serial, "plugins": [store.plugin("place", "1.0", &toml("place", "1.0"), &of("place", "plugin.wasm")), new], "games": [{ "id": "silver", "name": "银", "by": "place", "plugins": [{ "id": "every" }] }] })) };
    let there = |v: &Value| offer(v, "silver", "every")["there"] == true && offer(v, "silver", "every")["done"].is_null();
    let version = |home: &Folder| std::fs::read_to_string(home.0.join("plugins/every/plugin.toml")).unwrap().lines().find(|l| l.starts_with("version")).unwrap().to_string();
    let (home, again) = (Folder::new("breaks-off"), Again::default());
    list(1, "1.0");
    let mut p = open_with(&home, &store, &again);
    p.until("listed", |v| !offer(v, "silver", "every").is_null());
    p.tell(json!({ "do": "get", "game": "silver", "id": "every" }));
    p.until("there", there);

    list(2, "1.1");
    let toml = store.files.lock().unwrap().remove("https://shop.test/every/1.1@plugin.toml").unwrap();
    // Nobody has a use for this any more.
    home.put("data/new/gone/x", b"x");
    p.tell(json!({ "do": "look" }));
    p.until("news", |v| v["shop"]["news"] == 1);
    p.tell(json!({ "do": "renew" }));
    let v = p.until("told", |v| offer(v, "silver", "every")["why"].is_string());
    assert!(offer(&v, "silver", "every")["why"].as_str().unwrap().contains("1 of 2 files") && offer(&v, "silver", "every")["there"] == true, "{v:#}");
    assert!(version(&home).contains("1.0") && home.0.join("data/new/every/plugin.wasm").is_file());
    p.end();

    let mut p = open_with(&home, &store, &again);
    p.until("news again", |v| v["shop"]["news"] == 1);
    assert!(home.0.join("data/new/every/plugin.wasm").is_file() && !home.0.join("data/new/gone").exists());
    // Now the server has only what was missing.
    { let mut files = store.files.lock().unwrap(); files.remove("https://shop.test/every/1.1@plugin.wasm"); files.insert("https://shop.test/every/1.1@plugin.toml".into(), toml); }
    p.tell(json!({ "do": "renew" }));
    p.until("renewed", |v| v["shop"]["news"] == 0 && there(v));
    assert!(version(&home).contains("1.1") && !home.0.join("data/new/every").exists());
    p.end();
}

/// On a phone: only the game that its plugin knows there, no keys, and the program for phones.
#[test]
fn the_plaza_of_a_phone() {
    let built = home();
    let of = |id: &str, f: &str| std::fs::read(built.0.join("plugins").join(id).join(f)).unwrap();
    let text = |id: &str| String::from_utf8(of(id, "plugin.toml")).unwrap();
    let store = Store::new();
    let other = text("place").replace("id = \"place\"", "id = \"other\"").replace("id = \"silver\"", "id = \"gold\"").replace("Made-up game", "Other game");
    let mut place = store.plugin("place", "1.0", &text("place"), &of("place", "plugin.wasm"));
    place["phone"] = json!(true);
    place["version"] = json!(text("place").lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).unwrap());
    let every = store.plugin("every", text("every").lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).unwrap(), &text("every"), &of("every", "plugin.wasm"));
    let program = |name: &str, version: &str| json!({ "version": version, "from": ["https://shop.test"], "files": [store.put(&format!("buoy/{version}@{name}"), name.as_bytes())] });
    let art = json!([{ "url": "https://shop.test/art.png" }]);
    store.put("art.png", &png(40, 20, &[120; 800]));
    store.list(json!({ "serial": 1, "program": program("buoy.exe", "99.0"), "phone": program("buoy.apk", "98.0"), "plugins": [place, store.plugin("other", "1.0", &other, &of("place", "plugin.wasm")), every],
        "games": [{ "id": "gold", "name": "金", "by": "other", "plugins": [{ "id": "every" }], "art": art }, { "id": "silver", "name": "银", "by": "place", "plugins": [{ "id": "every" }], "art": art }] }));
    let (home, again) = (Folder::new("phone"), Again::default());
    let mut p = open_all(&home, &store, &again, true, Journal::default(), channel().0);
    let v = p.until("listed", |v| v["shop"]["games"].as_array().is_some_and(|g| !g.is_empty()));
    assert_eq!((v["shop"]["games"].as_array().unwrap().len(), &v["shop"]["games"][0]["id"], &v["shop"]["program"]["new"], &v["shop"]["known"]), (1, &json!("silver"), &json!("98.0"), &json!(true)));
    p.until("its picture", |v| v["shop"]["games"][0]["picture"].is_string());
    p.tell(json!({ "do": "get", "game": "silver", "id": "every" }));
    p.until("there", |v| offer(v, "silver", "every")["there"] == true);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("runs", |v| plug(v, "every")["stage"] == "runs");
    assert_eq!((&v["open"]["keys"], &plug(&v, "every")["keys"]), (&json!([]), &json!([])));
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
    let built = home();
    let of = |id: &str, f: &str| std::fs::read(built.0.join("plugins").join(id).join(f)).unwrap();
    let toml = |id: &str, version: &str| { let t = String::from_utf8(of(id, "plugin.toml")).unwrap(); let old = t.lines().find(|l| l.starts_with("version")).unwrap().to_string(); t.replace(&old, &format!("version = \"{version}\"")) };
    let other = |t: String| t.replace("id = \"place\"", "id = \"other\"").replace("id = \"silver\"", "id = \"gold\"").replace("Made-up game", "Other game");
    let store = Store::new();
    let games = json!([
        { "id": "silver", "name": "银", "by": "place", "plugins": [{ "id": "every" }] },
        { "id": "gold", "name": "金", "by": "other", "plugins": [{ "id": "every", "trial": true }] },
        { "id": "none", "name": "无", "plugins": [] },
    ]);
    let plugins = |every: &str| json!([store.plugin("place", "1.0", &toml("place", "1.0"), &of("place", "plugin.wasm")), store.plugin("other", "1.0", &other(toml("place", "1.0")), &of("place", "plugin.wasm")), store.plugin("every", every, &toml("every", every), &of("every", "plugin.wasm"))]);
    store.list(json!({ "serial": 5, "plugins": plugins("1.0"), "games": games }));

    let (home, again) = (Folder::new("empty"), Again::default());
    let mut p = open_with(&home, &store, &again);
    // It looks by itself, and nothing is there but what could be had.
    let v = p.until("listed", |v| v["shop"]["games"].as_array().is_some_and(|g| g.len() == 2));
    assert_eq!((&v["games"], &offer(&v, "silver", "every")["there"], &offer(&v, "gold", "every")["trial"], &v["shop"]["news"], &v["shop"]["program"]["new"]), (&json!([]), &json!(false), &json!(true), &json!(0), &Value::Null));

    *store.held.lock().unwrap() = "@plugin";
    p.tell(json!({ "do": "get", "game": "silver", "id": "every" }));
    p.until("coming", |v| offer(v, "silver", "every")["done"].is_number());
    *store.held.lock().unwrap() = "";
    let v = p.until("there", |v| offer(v, "silver", "every")["there"] == true && offer(v, "silver", "every")["done"].is_null());
    assert_eq!((v["games"].as_array().unwrap().len(), &v["games"][0]["id"], &offer(&v, "gold", "every")["there"]), (1, &json!("silver"), &json!(false)));
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("runs", |v| plug(v, "every")["stage"] == "runs");

    // A second game gets its own and shares the rest; what is in one game is not in the other by itself.
    p.tell(json!({ "do": "get", "game": "gold", "id": "every" }));
    p.until("there too", |v| offer(v, "gold", "every")["there"] == true && v["games"].as_array().unwrap().len() == 2);
    p.tell(json!({ "do": "remove", "game": "gold", "id": "every" }));
    let v = p.until("gone", |v| v["games"].as_array().unwrap().len() == 1);
    assert!(home.0.join("plugins/every").is_dir() && !home.0.join("plugins/other").exists());
    assert_eq!(plug(&v, "every")["stage"], "runs", "the open game goes on");

    // A new version of one that runs: it is replaced under way.
    store.list(json!({ "serial": 6, "plugins": plugins("1.1"), "games": games }));
    p.tell(json!({ "do": "look" }));
    let v = p.until("news", |v| v["shop"]["news"] == 1);
    assert_eq!(offer(&v, "silver", "every")["new"], true);
    p.tell(json!({ "do": "renew" }));
    let v = p.until("renewed", |v| v["shop"]["news"] == 0 && plug(v, "every")["stage"] == "runs");
    assert!(offer(&v, "silver", "every")["versions"].as_str().unwrap().contains("every 1.1"));
    // An old list from a slow server changes nothing.
    store.list(json!({ "serial": 4, "plugins": [], "games": [] }));
    p.tell(json!({ "do": "look" }));
    let v = p.until("looked", |v| v["shop"]["looks"] == false);
    assert_eq!(v["shop"]["games"].as_array().unwrap().len(), 2);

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
    let kept = home.0.join("data/games/silver/every/store");
    p.tell(json!({ "do": "leave" }));
    let had = std::fs::read_dir(home.0.join("data/games/silver/every")).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>();
    p.tell(json!({ "do": "remove", "game": "silver", "id": "every" }));
    p.until("empty", |v| v["games"].as_array().unwrap().is_empty());
    assert!(std::fs::read_dir(home.0.join("plugins")).unwrap().next().is_none() && !home.0.join("data/games/silver/every/compiled.bin").exists(), "{had:?} {kept:?}");
    p.end();
    // Without a network it is as it was known last, and the old program is cleared away.
    store.files.lock().unwrap().clear();
    let mut p = open_with(&home, &store, &again);
    p.tell(json!({ "do": "look" }));
    let v = p.until("told", |v| v["shop"]["why"].is_string());
    assert_eq!(v["shop"]["known"], json!(true), "from the last time");
    assert_eq!((v["shop"]["games"].as_array().unwrap().len(), home.0.join("buoy.exe.old").exists()), (2, false));
    p.end();
}

/// What is new is known from the list, until the player does not want to see it again; and then until there is something newer.
#[test]
fn what_is_new() {
    let (home, store, again) = (Folder::new("notes"), Store::new(), Again::default());
    let note = |program: &str, title: &str| json!({ "program": program, "title": title, "date": "2026-12-29", "text": ["a line"] });
    let list = |serial: u32, notes: Value| store.list(json!({ "serial": serial, "notes": notes }));
    list(1, json!([note("99.0", "later"), note("0.1.0", "first")]));
    let mut p = open_with(&home, &store, &again);
    let v = p.until("listed", |v| v["notes"]["all"].as_array().is_some_and(|a| !a.is_empty()));
    assert_eq!((v["notes"]["all"].as_array().unwrap().len(), &v["notes"]["all"][0]["title"], &v["notes"]["quiet"]), (1, &json!("first"), &json!(false)), "that of a later program waits for it");
    p.tell(json!({ "do": "read", "on": true }));
    p.until("quiet", |v| v["notes"]["quiet"] == true);
    p.end();
    let mut p = open_with(&home, &store, &again);
    p.until("still quiet", |v| v["notes"]["quiet"] == true && v["notes"]["all"].as_array().unwrap().len() == 1);
    // A line that was mended is nothing new, a word to all is.
    let mut mended = note("0.1.0", "first");
    mended["text"] = json!(["another line"]);
    list(2, json!([mended]));
    p.tell(json!({ "do": "look" }));
    p.until("mended", |v| v["notes"]["all"][0]["text"][0] == "another line" && v["notes"]["quiet"] == true);
    list(3, json!([note("", "to all"), mended]));
    p.tell(json!({ "do": "look" }));
    p.until("something new", |v| v["notes"]["quiet"] == false && v["notes"]["all"].as_array().unwrap().len() == 2);
    p.tell(json!({ "do": "read", "on": true }));
    p.until("quiet again", |v| v["notes"]["quiet"] == true);
    p.tell(json!({ "do": "read", "on": false }));
    p.until("wanted again", |v| v["notes"]["quiet"] == false);
    p.end();
}

/// A phone and a PC have one list, and each says only what concerns it.
#[test]
fn what_is_new_on_a_phone() {
    let store = Store::new();
    let note = |on: &str, title: &str| json!({ "program": "0.1.0", "on": on, "title": title, "date": "2026-12-29", "text": ["a line"] });
    store.list(json!({ "serial": 1, "notes": [note("", "to all"), note("phone", "of phones"), note("pc", "of a PC"), note("fridge", "of what is not known here")] }));
    for (phone, own) in [(false, "of a PC"), (true, "of phones")] {
        let (home, again) = (Folder::new(if phone { "notes-phone" } else { "notes-pc" }), Again::default());
        let mut p = open_all(&home, &store, &again, phone, Journal::default(), channel().0);
        let v = p.until("listed", |v| v["notes"]["all"].as_array().is_some_and(|a| !a.is_empty()));
        assert_eq!(v["notes"]["all"].as_array().unwrap().iter().map(|n| n["title"].as_str().unwrap()).collect::<Vec<_>>(), ["to all", own]);
        p.tell(json!({ "do": "read", "on": true }));
        p.until("quiet", |v| v["notes"]["quiet"] == true);
        p.end();
    }
}

/// The player chooses where the data comes from, and what its author changes comes without a new plugin.
#[test]
fn sources_of_data() {
    let home = home();
    let store = Store::new();
    let toml = std::fs::read_to_string(home.0.join("plugins/every/plugin.toml")).unwrap().split("[[data]]").next().unwrap().to_string();
    let source = |id: &str| format!("[[data]]\nid = \"{id}\"\nname = \"地图\"\nfrom = \"https://shop.test/{id}\"\nlist = \"map.txt\"\nwhole = true\nlive = true\nwhen = [\"source\", \"{id}\"]\n");
    home.put("plugins/every/plugin.toml", (toml + "[[setting]]\nid = \"source\"\nname = \"地图源\"\ndefault = \"a\"\nchoices = [[\"a\", \"甲\"], [\"b\", \"乙\"]]\n" + &source("a") + &source("b")).as_bytes());
    home.put("plugins/every/map.txt", b"points.json\tp?map=1\nmore.json\tm\n");
    for (at, what) in [("a/p?map=1", "a1"), ("a/m", "am"), ("b/p?map=1", "b1"), ("b/m", "bm")] { store.put(at, what.as_bytes()); }
    let data = home.0.join("data/games/silver/every/data");
    let has = |f: &str| std::fs::read_to_string(data.join(f)).unwrap_or_default();

    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let fetch = |v: &Value| v["open"]["fetch"].as_array().and_then(|a| a.iter().find(|f| f["plugin"] == "every").cloned()).unwrap_or_default();
    let v = p.until("asked", |v| fetch(v)["missing"] == 2);
    assert_eq!((&fetch(&v)["live"], plug(&v, "every")["stage"].as_str()), (&Value::Null, Some("starts")));
    p.tell(json!({ "do": "fetch", "plugin": "every", "on": true }));
    p.until("runs", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["at"].is_u64());
    assert_eq!((has("a/points.json").as_str(), data.join("b").exists()), ("a1", false));

    // Nothing new: it only knows that it has looked. Then something: it begins anew, and guiding goes on.
    p.tell(json!({ "do": "start", "on": true }));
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
    home.put("plugins/every/map.txt", b"points.json\tp?map=1&more=1\nmore.json\tm\n");
    let mut p = open_with(&home, &store, &Again::default());
    let begin = Instant::now();
    p.tell(json!({ "do": "enter", "game": "silver" }));
    while has("a/points.json") != "a3" { assert!(begin.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(20)); }
    p.until("goes on", |v| plug(v, "every")["stage"] == "runs" && fetch(v)["live"]["busy"] == false);
    home.put("plugins/every/map.txt", b"points.json\tp?map=1\nmore.json\tm\n");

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
    for (status, why) in [(429, "发得太多了，过一小时再试"), (413, "内容太大，去掉一张截图再试"), (507, "没发出去"), (502, "没发出去")] {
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
    assert!(t.contains("the feedback is there, number K7M2") && t.contains("! the feedback was not sent: no network") && !t.contains("12345") && !t.contains("一直在定位"), "{t}");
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
    p.tell(json!({ "do": "key", "plugin": "", "id": "note", "press": "Alt+Shift+L" }));
    p.until("changed", |v| v["open"]["keys"][1] == json!({ "id": "note", "press": "Alt+Shift+L", "taken": false }));
    p.tell(json!({ "do": "start", "on": true }));
    p.until("in front", |v| v["open"]["state"] == "front");
    p.tell(json!({ "do": "drawn", "by": "84.0.4147.0" }));
    p.tell(json!({ "do": "fault", "text": "a word\nthat is not known" }));
    p.tell(json!({ "do": "again", "plugin": "nothing" }));
    p.tell(json!({ "do": "ground", "game": "nowhere", "how": "own", "file": "C:/Users/somebody/me.png" }));
    p.until("told of a mistake", |v| v["says"][1] == "no such game");
    p.tell(json!({ "do": "calm" }));
    p.tell(json!({ "do": "pack" }));
    p.until("packed", |v| v["crashed"] == false && v["says"][1].as_str().unwrap().contains("QQ"));
    let file = shows.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(inside(&home, &std::fs::read(&file).unwrap(), "").0.iter().filter(|l| l.ends_with("/log.txt")).count(), 2, "both runs");
    p.end();
    let t = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
    for has in ["the run before this one ended by itself", "> enter game silver", "place    loaded, version", "every    runs, began in", "buoy     > start on true", "the game is front, 1920 x 1080", "every    watch Ok", "key note is Alt+Shift+L", "! said: no such game", "page: drawn by browser 84.0.4147.0", "! page: a word that is not known", "> ground game nowhere how own\n", "of a core"] { assert!(t.contains(has), "{has}: {t}"); }
    assert!(!t.contains("somebody") && !t.contains(&*home.0.file_name().unwrap().to_string_lossy()), "{t}");
    j.end();
    assert!(!begin().crashed());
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

// ---- plugins by others

/// The example that uses everything, as somebody's package.
fn parcel(id: &str, version: &str, more: &str) -> Vec<u8> {
    let interface = buoy::contract::version_text();
    let toml = format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\ninterface = \"{interface}\"\nauthor = \"somebody\"\nabout = \"a line\"\nneeds = [\"position@1\"]\n{more}");
    package::pack(&[("plugin.toml".to_string(), toml.into_bytes()), ("plugin.wasm".into(), std::fs::read(plugin("every").0.join("plugin.wasm")).unwrap())].into()).unwrap()
}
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
    assert_eq!((&theirs(&v, "mine")["games"], &theirs(&v, "mine")["on"], &theirs(&v, "mine")["community"]), (&json!(["silver"]), &json!(["silver"]), &json!(false)));
    assert_eq!(Origins::read(&home.0.join("data")).from("mine"), Via::Import);
    p.tell(json!({ "do": "use", "game": "silver", "id": "mine", "on": false }));
    p.until("off", |v| plug(v, "mine")["added"] == false && theirs(v, "mine")["on"] == json!([]));
    p.tell(json!({ "do": "use", "game": "silver", "id": "mine", "on": true }));
    p.until("on again", |v| plug(v, "mine")["stage"] == "runs");
    p.tell(json!({ "do": "delete", "id": "mine" }));
    p.until("deleted", |v| theirs(v, "mine").is_null() && plug(v, "mine").is_null());
    assert!(!home.0.join("plugins/mine").exists());
    p.tell(json!({ "do": "delete", "id": "every" }));
    p.tell(json!({ "do": "hello" }));
    assert!(home.0.join("plugins/every").exists(), "ours go another way");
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
    let kept = home.0.join("data/games/silver/mine");
    home.put("data/games/silver/mine/store/x", b"of the first");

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
    p.tell(json!({ "do": "delete", "id": "mine" }));
    p.until("deleted", |v| theirs(v, "mine").is_null());
    add(&p, "an/other");
    p.until("looked through", |v| v["guests"]["now"]["card"].is_object());
    p.tell(json!({ "do": "accept" }));
    p.until("there", |v| theirs(v, "mine")["version"] == "9.0");
    assert!(!kept.join("store/x").exists());
    p.tell(json!({ "do": "delete", "id": "mine" }));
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
    home.put("data/games/silver/every/store/x", b"kept");
    let read = |id: &str, f: &str| std::fs::read(home.0.join("plugins").join(id).join(f)).unwrap();
    let all: Vec<Value> = ["place", "every"].map(|id| store.plugin(id, "0.1.0", &String::from_utf8(read(id, "plugin.toml")).unwrap(), &read(id, "plugin.wasm"))).to_vec();
    store.list(json!({ "serial": 1, "plugins": all }));
    *store.held.lock().unwrap() = "test/index";
    let mut p = open_with(&home, &store, &Again::default());
    p.tell(json!({ "do": "enter", "game": "silver" }));
    p.until("a stranger so far", |v| theirs(v, "every")["there"] == true && !plug(v, "every").is_null());
    *store.held.lock().unwrap() = "";
    p.until("ours", |v| v["shop"]["known"] == true && theirs(v, "every").is_null() && plug(v, "every")["stage"] == "runs");
    p.end();
    let origins = Origins::read(&home.0.join("data"));
    assert_eq!((origins.from("place"), origins.from("every"), origins.from("unruly")), (Via::Ours, Via::Ours, Via::Import));
    assert_eq!(std::fs::read(home.0.join("data/games/silver/every/store/x")).unwrap(), b"kept");
}

/// Neither by a package nor by hand does anybody stand in for one of ours.
#[test]
fn nobody_goes_by_our_names() {
    let (home, store) = (home(), Store::new());
    store.list(json!({ "serial": 1, "plugins": [store.plugin("official", "1.0", "", b"")], "games": [{ "id": "city", "name": "City", "by": "official", "plugins": [{ "id": "official" }] }] }));
    let mut p = open_with(&home, &store, &Again::default());
    p.until("listed", |v| v["shop"]["known"] == true);
    let game = |id: &str, title: &str| format!("[game]\nid = \"{id}\"\nwindow = {{ class = \"UnrealWindow\", title = [\"{title}\"] }}\n");
    let own = std::fs::read_to_string(home.0.join("plugins/place/plugin.toml")).unwrap();
    let window = own.lines().find(|l| l.starts_with("window")).unwrap().to_string();
    let same = format!("[game]\nid = \"copy\"\n{window}\n");
    for (zip, why) in [(parcel("official", "1.0", ""), "官方插件的名字"), (parcel("mine", "1.0", &game("city", "City")), "官方已有的游戏"), (parcel("mine", "1.0", &same), "同一个游戏窗口"), (parcel("mine", "1.0", &game("web", "微信")), "不合规定"), (b"PK".to_vec(), "不是浮标的插件包")] {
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
    p.until("to be updated for", |v| v["shop"]["bad"].as_array().is_some_and(|b| b.iter().any(|b| b["name"] == "late" && b["known"] == true && b["why"] == "先更新浮标")));
    p.end();
}

#[test]
fn those_that_the_community_has() {
    let (home, store) = (home(), Store::new());
    let zip = parcel("mine", "1.0", KEY);
    store.files.lock().unwrap().insert("https://shop.test/others/packages/mine.zip".into(), zip.clone());
    let entry = json!({ "id": "mine", "name": "Mine", "author": "somebody", "version": "1.0", "interface": buoy::contract::version_text(), "tags": ["timer"], "cover": { "at": "packages/cover.png", "sha256": sha(b"\x89PNG") }, "repo": "some/one", "at": "packages/mine.zip", "size": zip.len(), "sha256": sha(&zip), "deeds": { "keys": [["Go", "Alt+G"]] } });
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
    assert_eq!((&theirs(&v, "mine")["games"], &theirs(&v, "mine")["community"]), (&json!(["silver"]), &json!(true)));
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
    p.tell(json!({ "do": "delete", "id": "mine" }));
    p.until("deleted", |v| v["shop"]["bad"].as_array().is_some_and(|b| b.iter().all(|b| b["name"] != "mine")));
    assert!(!home.0.join("plugins/mine").exists() && std::fs::read_dir(home.0.join("data/covers")).unwrap().count() == 0);
    // Another file than the list says is none.
    let wrong = json!({ "id": "other", "name": "Other", "version": "1.0", "interface": buoy::contract::version_text(), "at": "packages/mine.zip", "size": 1, "sha256": "0" });
    store.others(json!({ "serial": 3, "plugins": [wrong] }));
    p.tell(json!({ "do": "look" }));
    p.until("offered", |v| theirs(v, "other")["there"] == false);
    p.tell(json!({ "do": "add", "how": "community", "community": "other" }));
    p.until("not taken", |v| fault(v) == "下载失败");
    p.end();
}
