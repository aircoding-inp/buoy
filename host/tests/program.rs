//! The program behind its window, driven as the page drives it: with example plugins, a made-up game and without any window.
mod bench;
use bench::*;
use buoy::files::Where;
use buoy::hub::Game;
use buoy::picture::Image;
use buoy::program::{Line, Msg, Program, Shelf, World as Around};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Page { line: Line, news: Receiver<String>, last: Value, screen: Screen, shelf: Shelf, guides: Arc<AtomicBool>, there: Arc<Mutex<Vec<String>>>, thread: Option<std::thread::JoinHandle<()>> }

fn open(home: &Folder) -> Page {
    let screen = Screen::new((1920, 1080), Box::new(|x, y| [90, (x / 8) as u8, (y / 8) as u8]));
    let (shelf, guides, there) = (Shelf::default(), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(vec![])));
    let ((out, news), (send, line)) = (channel(), channel());
    let (plugins, data, s) = (home.0.join("plugins"), home.0.join("data"), screen.clone());
    let (shelf_too, guides_too, there_too) = (shelf.clone(), guides.clone(), there.clone());
    let thread = std::thread::spawn(move || {
        let (p, l) = Program::new(Around {
            plugins, data, shelf: shelf_too, guides: guides_too, overlay: false,
            source: Box::new(move |_, _| Box::new(s.clone())),
            there: Box::new(move |all| all.iter().map(|w| there_too.lock().unwrap().iter().any(|t| w.title.contains(t))).collect()),
            net: Box::new(|| Ok(Box::new(Web::default()))),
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
    home.put("plugins/broken/plugin.toml", b"id = \"broken\"");
    home.put("plugins/broken/plugin.wasm", b"");
    home
}

#[test]
fn a_game_is_chosen_set_up_and_guided() {
    let home = home();
    // From an earlier time in the game.
    home.put("data/games/silver/panels.json", json!([
        { "plugin": "every", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["row", "", "plain"], ["text", "去那里", "title"], ["key", "go", ""], ["end", "", ""]] } },
        { "plugin": "every", "panel": { "id": "bad", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["end", "", ""]] } },
        { "plugin": "gone", "panel": { "id": "p", "at": ["top-left", 0.1, 0.1, 0.4, 0.1], "movable": true, "pieces": [["text", "x", "text"]] } },
    ]).to_string().as_bytes());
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
    assert_eq!((&v["open"]["state"], &v["open"]["bad"][0]["name"], &plug(&v, "every")["home"], &plug(&v, "place")["function"]), (&json!("off"), &json!("broken"), &json!({ "number": 1, "note": "n" }), &json!(false)));
    assert_eq!(v["open"]["fetch"][0], json!({ "plugin": "every", "name": "照片", "from": "example.org", "on": null, "whole": "", "all": 0, "missing": 0, "why": null }));

    // Keys: what is taken from another one gets the old one in exchange.
    assert_eq!((press(&v, "every", "go"), press(&v, "unruly", "act"), &v["open"]["moves"]), (&json!("F8"), &json!("F9"), &json!("Alt+Shift+M")));
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "F9" }));
    let v = p.until("changed", |v| press(v, "every", "go") == "F9");
    assert_eq!(press(&v, "unruly", "act"), "F8");
    p.tell(json!({ "do": "key", "plugin": "", "id": "moves", "press": "Shift+Alt+K" }));
    p.until("changed", |v| v["open"]["moves"] == "Shift+Alt+K");
    p.tell(json!({ "do": "key", "plugin": "every", "id": "go", "press": "K" }));
    let v = p.until("told", |v| v["says"][0] == 1);
    assert_eq!(press(&v, "every", "go"), "F9");

    // The panels as they will look, larger when the player wants it so.
    p.tell(json!({ "do": "panels", "on": true }));
    let v = p.until("shown", |v| v["open"]["panels"].as_array().is_some_and(|a| !a.is_empty()));
    let small = p.image(&v["open"]["panels"][0]["image"]);
    assert_eq!((v["open"]["panels"].as_array().unwrap().len(), v["open"]["panels"][0]["own"].clone()), (1, json!(false)));
    assert!(small.w > 40 && small.h > 15 && small.rgba.chunks(4).any(|p| p[3] == 0) && small.rgba.chunks(4).any(|p| p[3] > 200), "{}x{}", small.w, small.h);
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
    p.tell(json!({ "do": "function", "id": "unruly", "on": false }));
    let v = p.until("away", |v| plug(v, "unruly")["added"] == false);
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
    assert_eq!((press(&v, "every", "go"), &v["open"]["moves"], &plug(&v, "unruly")["added"], &plug(&v, "every")["settings"][0]["value"], &v["open"]["fetch"][0]["on"]), (&json!("F9"), &json!("Shift+Alt+K"), &json!(false), &json!("b"), &json!(true)));
    p.tell(json!({ "do": "function", "id": "unruly", "on": true }));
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
    let fetch = |on: Value, missing: u32, all: u32| json!({ "plugin": "place", "name": "地图", "from": "example.org", "on": on, "whole": "地图", "all": all, "missing": missing, "why": null });
    let waits = |v: &Value| ["place", "every"].iter().all(|id| plug(v, id)["stage"] == "starts");

    // Nobody has it.
    home.put(file, source("\"https://example.org/missing\"").as_bytes());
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
    let mut p = open(&home);
    p.tell(json!({ "do": "enter", "game": "silver" }));
    let v = p.until("begun", |v| plug(v, "every")["stage"] == "runs" && plug(v, "place")["stage"] == "runs");
    assert_eq!(v["open"]["fetch"][0], fetch(json!(true), 0, 0));
    assert!(["one", "two"].iter().all(|f| home.0.join("data/games/silver/place/data/m/map").join(f).is_file()));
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
    assert_eq!((&v["games"][0]["picture"], &v["games"][0]["ground"]), (&Value::Null, &json!("last")));
    p.tell(ground("mine.png"));
    let v = p.until("mine", |v| !v["games"][0]["picture"].is_null());
    assert_eq!((p.image(&v["games"][0]["picture"]).w, &v["games"][0]["ground"]), (40, &json!("own")));
    p.tell(json!({ "do": "ground", "game": "silver", "how": "none" }));
    p.until("none", |v| v["games"][0]["picture"].is_null());
    p.end();
    assert!(home.0.join("data/program.json").exists());
}

/// A file that cannot be read is set aside, and the program begins as if there was none.
#[test]
fn spoilt_settings() {
    let home = home();
    home.put("data/program.json", b"{");
    let mut p = open(&home);
    p.until("told", |v| v["says"][0] == 1 && v["games"][0]["id"] == "silver");
    p.end();
    assert_eq!(std::fs::read(home.0.join("data/program.bad")).unwrap(), b"{");
}
