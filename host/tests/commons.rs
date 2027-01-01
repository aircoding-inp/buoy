//! What players put down for each other, whole: two programs as the page drives them, and the service in `online/` as it will run, on this
//! PC. Nothing where Node or Python is missing. In a process of its own, because it starts others.
mod bench;
use bench::*;
use buoy::files::{Answer, Net, Where};
use buoy::journal::Journal;
use buoy::net::Https;
use buoy::words::For;
use buoy::origins::{Origin, Origins, Via};
use buoy::record::Records;
use buoy::program::{Line, Msg, Program, Shelf, World as Around};
use buoy::{seal, shop};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const COMMONS: &str = "https://online.test/commons";
const WORD: &str = "for trying out";

/// `online/trial.mjs`: the forwarder, the files and the service.
struct Service { port: u16, child: Child, folder: std::path::PathBuf }
impl Service {
    fn new(numbers: Value) -> Option<Service> {
        static NEXT: AtomicU16 = AtomicU16::new(0);
        let port = 21000 + (std::process::id() % 800) as u16 * 10 * 5 + NEXT.fetch_add(10, Relaxed);
        let mut c = Command::new("node").arg("../online/trial.mjs").arg(port.to_string()).env("NUMBERS", numbers.to_string()).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn().ok()?;
        let mut said = String::new();
        BufReader::new(c.stdout.take()?).read_line(&mut said).ok()?;
        let Some(folder) = said.trim().strip_prefix("ready ") else { let _ = c.kill(); eprintln!("no service here: {said}"); return None };
        Some(Service { port, child: c, folder: folder.into() })
    }
    /// Who seals the list there.
    fn key(&self) -> String { std::fs::read_to_string(self.folder.join("public.txt")).unwrap().trim().into() }
    /// ok, off, silent, lost or a status.
    fn be(&self, how: &str) { Https::here().unwrap().get(&format!("http://127.0.0.1:{}/{how}", self.port + 3), &mut |_| ()).unwrap(); }
    /// What everybody can read of this game.
    fn index(&self) -> Value {
        let all = std::fs::read_to_string(self.folder.join("public/list.json")).unwrap_or_default();
        let v: Value = all.split_once('\n').and_then(|l| serde_json::from_str(l.1).ok()).unwrap_or_default();
        v["games"]["silver"].as_str().and_then(|f| self.given(f)).unwrap_or_default()
    }
    /// One of the files it names.
    fn given(&self, name: &str) -> Option<Value> { serde_json::from_slice(&std::fs::read(self.folder.join("public/silver").join(name)).ok()?).ok() }
    /// The owner's page, asked by its path.
    fn ask(&self, path: &str, cookie: &str, body: Option<Value>) -> (String, Vec<u8>) {
        use std::io::{Read, Write};
        let mut c = std::net::TcpStream::connect(("127.0.0.1", self.port + 2)).unwrap();
        let b = body.map(|b| b.to_string());
        let whole = format!("{} /look/{path} HTTP/1.0\r\nX-Look: 1\r\nCookie: {cookie}\r\nContent-Length: {}\r\n\r\n{}", if b.is_some() { "POST" } else { "GET" }, b.as_ref().map_or(0, String::len), b.unwrap_or_default());
        c.write_all(whole.as_bytes()).unwrap();
        let mut all = vec![];
        c.read_to_end(&mut all).unwrap();
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&all[..at]).into_owned(), all[at + 4..].to_vec())
    }
    fn sign_in(&self) -> String {
        let (head, _) = self.ask("in", "", Some(json!({ "password": "for trying out" })));
        head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap_or_else(|| panic!("{head}")).split(';').next().unwrap().to_string()
    }
    /// The owner opens the game there, or closes it.
    fn open(&self, on: bool) {
        assert!(self.ask("do", &self.sign_in(), Some(json!({ "game": "silver", "on": on }))).0.contains(" 200"));
        self.until("the list says so", || self.index().is_null() != on);
    }
    /// The owner shuts the player out whose mark this is, or lets him in again.
    fn shut(&self, id: &str, on: bool) {
        let cookie = self.sign_in();
        let v: Value = serde_json::from_slice(&self.ask("all", &cookie, None).1).unwrap();
        let of = v["all"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap()["player"].clone();
        assert!(self.ask("do", &cookie, Some(json!({ "player": of, "shut": on }))).0.contains(" 200"));
    }
    /// Somebody of whom only this order is known.
    fn hears(&self, order: Value) {
        let join = json!({ "do": "join", "user": "somebody", "salt": "ab".repeat(16), "proof": "ab".repeat(32), "box": "ab".repeat(112), "spare": "cd".repeat(32), "spare_box": "ab".repeat(112) });
        let ask = |key: &str, order: Value| -> Value {
            let a = Https::here().unwrap().tell(&format!("http://127.0.0.1:{}/commons/write", self.port), &json!({ "me": "cd".repeat(32), "key": key, "do": [order] }).to_string()).unwrap();
            let v: Value = serde_json::from_slice(&a.body).unwrap();
            assert_eq!(v["did"][0]["ok"], 1, "{v}");
            v["did"][0].clone()
        };
        ask(ask("", join)["key"].as_str().unwrap(), order);
    }
    /// The owner sees what is there, with its pictures, and takes this one away. How many there were.
    fn away(&self, id: &str) -> usize {
        let cookie = self.sign_in();
        let v: Value = serde_json::from_slice(&self.ask("all", &cookie, None).1).unwrap();
        let all = v["all"].as_array().unwrap();
        for o in all {
            if let Some(p) = o["photo"].as_str().filter(|p| !p.is_empty()) { assert!(self.ask(&format!("picture/{p}"), &cookie, None).1.starts_with(&[0xff, 0xd8]), "he sees it"); }
            if o["id"] == id { assert!(self.ask("do", &cookie, Some(json!({ "id": id, "do": "go", "mark": o["mark"] }))).0.contains(" 200")); }
        }
        all.len()
    }
    /// Pictures that the service has, for everybody or for itself.
    fn photos(&self, whose: &str) -> usize { std::fs::read_dir(self.folder.join(whose)).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg")).count() }
    fn number(&self) -> u64 { self.index()["marks"].as_array().into_iter().flatten().map(|b| b["number"].as_u64().unwrap()).sum() }
    fn until(&self, what: &str, so: impl Fn() -> bool) { let b = Instant::now(); while !so() { assert!(b.elapsed() < Duration::from_secs(20), "not {what}: {:#}", self.index()); std::thread::sleep(Duration::from_millis(50)); } }
}
impl Drop for Service {
    fn drop(&mut self) {
        // Its own child, the service in Python, ends when it is told to.
        let _ = Https::here().unwrap().get(&format!("http://127.0.0.1:{}/end", self.port + 3), &mut |_| ());
        for _ in 0..50 { if self.child.try_wait().ok().flatten().is_some() { break; } std::thread::sleep(Duration::from_millis(100)); }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
/// The network of a program: only what is asked of the service gets anywhere, and all that is said there is remembered.
#[derive(Clone)]
struct Way { port: u16, shop: Arc<Vec<u8>>, said: Arc<Mutex<Vec<String>>>, asked: Arc<Mutex<Vec<String>>>, /// Orders that the line loses, each once: on the way there, or (`true`) the answer on the way back.
    lose: Arc<Mutex<Vec<(&'static str, bool)>>> }
impl Way { fn at(&self, url: &str) -> Option<String> { Some(format!("http://127.0.0.1:{}/commons{}", self.port, url.strip_prefix(COMMONS)?)) } }
impl Net for Way {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { if url == "https://shop.test/index" { return Ok(self.shop.to_vec()); } let at = self.at(url).ok_or("404")?; self.asked.lock().unwrap().push(url.into()); Https::here()?.get(&at, so_far) }
    fn tell(&self, url: &str, body: &str) -> Result<Answer, String> {
        self.said.lock().unwrap().push(format!("{} {body}", url.rsplit('/').next().unwrap()));
        let lost = { let mut l = self.lose.lock().unwrap(); l.iter().position(|(w, _)| body.contains(&format!("\"do\":\"{w}\""))).map(|i| l.remove(i).1) };
        if lost == Some(false) { return Err("the line broke".into()); }
        let a = Https::here()?.tell(&self.at(url).ok_or("404")?, body);
        if lost == Some(true) { Err("the line broke".into()) } else { a }
    }
}

struct Player { line: Line, news: Receiver<String>, last: Value, shelf: Shelf, way: Way, thread: Option<std::thread::JoinHandle<()>> }
impl Player {
    /// `at`: where he stands, if his game says so.
    fn new(home: &Folder, s: &Service, at: Option<(f64, f64)>) -> Player { Player::with(home, s, at, true) }
    /// `there`: whether the maker's list says where the service is.
    fn with(home: &Folder, s: &Service, at: Option<(f64, f64)>, there: bool) -> Player { let mut p = Player::by(home, s.port, &s.key(), at, there); if there { p.joins(home); } p }
    /// He registers, if he is not signed in here; his name is that of his folder.
    fn joins(&mut self, home: &Folder) {
        self.until("the service is known", |_, c| c["on"] == true);
        if self.last["commons"]["account"]["in"] == true { return; }
        let name: String = home.0.file_name().unwrap().to_string_lossy().trim_start_matches("buoy").chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_lowercase()).rev().take(16).collect::<Vec<_>>().into_iter().rev().collect();
        self.tell(json!({ "do": "sign", "what": "join", "user": name, "name": name, "word": WORD }));
        self.until("he is registered", |_, c| c["account"]["in"] == true);
    }
    /// With the service at that port.
    fn by(home: &Folder, port: u16, seals: &str, at: Option<(f64, f64)>, there: bool) -> Player {
        let p = Player::on_the_games_map(home, port, seals, at, there);
        // What others do is on our map and on no other.
        p.tell(json!({ "do": "map", "in": "reader", "what": "take", "id": "ours" }));
        p
    }
    /// As everybody begins.
    fn on_the_games_map(home: &Folder, port: u16, seals: &str, at: Option<(f64, f64)>, there: bool) -> Player {
        let f = plugin("reader");
        home.put("plugins/reader/plugin.wasm", &std::fs::read(f.0.join("plugin.wasm")).unwrap());
        // It knows the places of its game, or nothing online goes with it.
        home.put("plugins/reader/plugin.toml", std::fs::read_to_string(f.0.join("plugin.toml")).unwrap().replace("gives = [\"position@1\"]", "gives = [\"position@1\", \"places@1\"]").as_bytes());
        let mut origins = Origins::read(&home.0.join("data"));
        let print = origins.print(&home.0.join("plugins/reader"), &buoy::package::Whole::at(&home.0.join("plugins/reader"), For::Player).unwrap()).unwrap();
        origins.put("reader", Origin { from: Via::Ours, print, ..Origin::default() }).unwrap();
        if let Some((x, y)) = at {
            let facts = home.0.join("data/plugins/reader/facts.bin");
            std::fs::create_dir_all(facts.parent().unwrap()).unwrap();
            let mut s = buoy::store::Store::open(facts).unwrap().0;
            s.set("position@1", Some(&serde_json::to_vec(&("reader", 1u64, json!({ "chart": "surface", "x": x, "y": y }).to_string())).unwrap())).unwrap();
            if let Some(p) = s.take() { p.write().unwrap(); }
        }
        let key = seal::new().unwrap();
        let list = shop::Index::sealed(&if there { json!({ "serial": 1, "commons": COMMONS, "commons_key": seals }) } else { json!({ "serial": 1 }) }, &key).unwrap();
        let way = Way { port, shop: Arc::new(list), said: Default::default(), asked: Default::default(), lose: Default::default() };
        let ((out, news), (send, line), shelf) = (channel(), channel(), Shelf::default());
        let (plugins, data, shelf_too, net) = (home.0.join("plugins"), home.0.join("data"), shelf.clone(), way.clone());
        let thread = std::thread::spawn(move || {
            let (p, l) = Program::new(Around {
                plugins, data, shelf: shelf_too, guides: Arc::new(AtomicBool::new(false)), overlay: false, journal: Journal::default(), show: Box::new(|_| ()), reveal: Box::new(|_| ()),
                // He looks at the window; the game is not running.
                source: Box::new(|_, _| { let s = Screen::new((1920, 1080), Box::new(|_, _| [90; 3])); s.game(buoy::hub::Game::Gone); Box::new(s) }),
                there: Box::new(|all| vec![false; all.len()]), front: Box::new(|_| None), pad: Box::new(|| None),
                shop: shop::Address { urls: vec!["https://shop.test/index".into()], branch: "main", key: key[..64].try_into().unwrap() }, community: None, program: None, phone: false, again: Box::new(|| Ok(())),
                net: Box::new(move || Ok(Box::new(net.clone()))), out: Box::new(move |t| { let _ = out.send(t); }),
            });
            send.send(l).unwrap();
            p.run();
        });
        let line = line.recv().unwrap();
        line.tell(Msg::Window(true));
        let p = Player { line, news, last: Value::Null, shelf, way, thread: Some(thread) };
        p.tell(json!({ "do": "enter", "game": "silver" }));
        p
    }
    fn tell(&self, v: Value) { self.line.tell(Msg::Do(v)); }
    fn say(&self, what: &str, mut v: Value) { (v["do"], v["what"]) = (json!("commons"), json!(what)); self.tell(v); }
    fn put_down(&self, id: &str, e: Value) { self.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": "ours", "of": [["places", id, e]] })); }
    fn until(&mut self, what: &str, so: impl Fn(&Player, &Value) -> bool) -> Value {
        let begin = Instant::now();
        while self.last.is_null() || !so(self, &self.last["commons"]) {
            let left = Duration::from_secs(40).checked_sub(begin.elapsed()).unwrap_or_else(|| panic!("not {what}: {:#}", self.last["commons"]));
            // What it says is looked at again now and then: others change files too.
            if let Ok(t) = self.news.recv_timeout(left.min(Duration::from_millis(200))) { self.last = serde_json::from_str(&t).unwrap(); }
        }
        self.last["commons"].clone()
    }
    fn asked(&self) -> Vec<String> { self.way.asked.lock().unwrap().clone() }
    /// What the page looks at now.
    fn list(&self, c: &Value) -> Vec<Value> { let Some(Where::Bytes(b)) = c["file"].as_str().and_then(|n| self.shelf.lock().unwrap().get(n).cloned()) else { return vec![] }; { let v: Value = serde_json::from_slice(&b).unwrap(); v["marks"].as_array().or(v.as_array()).unwrap().clone() } }
    /// What is said under places of the map, and what holds of them.
    fn under(&self, c: &Value) -> Value { let Some(Where::Bytes(b)) = c["file"].as_str().and_then(|n| self.shelf.lock().unwrap().get(n).cloned()) else { return Value::Null }; serde_json::from_slice(&b).unwrap() }
    fn end(mut self) { self.line.tell(Msg::Quit); self.thread.take().unwrap().join().unwrap(); }
}
/// A mark as the page puts it down on our map, and where that lies.
fn eye(x: f64) -> Value { json!({ "kind": "sign.eye", "chart": "surface", "x": x, "y": 5, "tip": "留意这里", "made": 1 }) }
const OURS: &str = "me/sets/ours/map.json";
fn state<'a>(c: &'a Value, k: &str) -> &'a str { c["game"]["things"][k]["state"].as_str().unwrap_or("") }
const A: &str = "00000000000000a1";
const B: &str = "00000000000000b2";
const MA: &str = "mark/00000000000000a1";
const MB: &str = "mark/00000000000000b2";
fn me(f: &Folder) -> Value { serde_json::from_slice(&std::fs::read(f.0.join("data/commons/me.json")).unwrap()).unwrap() }
fn file(f: &Folder, name: &str) -> Value { std::fs::read(f.0.join("data/plugins/reader").join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// What lies here of what he has given.
fn given(f: &Folder) -> Value { std::fs::read(f.0.join("data/commons/silver/own.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// What the program writes down while he goes round a corner to the place `p7`; `led`: by which way.
fn track(f: &Folder, id: &str, end: Value) { walk(f, id, "", end); }
/// The same while he shares it, under his word of now.
fn shared(f: &Folder, id: &str, end: Value) { walk(f, id, me(f)["turn"].as_str().unwrap(), end); }
fn walk(f: &Folder, id: &str, turn: &str, end: Value) {
    let mut t = json!({ "buoy": "track", "form": 1, "by": "0.4.0", "id": id, "game": "silver", "plugin": "0.4.0", "map": "1", "at": 1_766_480_000_000u64 }).to_string() + "\n";
    if !turn.is_empty() { t += &(json!({ "share": buoy::commons::mark(turn, id), "t": 0 }).to_string() + "\n"); }
    t += &(json!({ "leg": "start", "t": 0, "chart": "surface", "grid": 1 }).to_string() + "\n");
    for i in 0..60 { t += &format!("[{}, {}, {}, null, 1]\n", i * 5, if i < 30 { i * 2 } else { 60 }, if i < 30 { 0 } else { (i - 30) * 2 }); }
    t += &(end.to_string() + "\n");
    buoy::files::put(&f.0.join(format!("data/plugins/reader/me/tracks/{id}.jsonl")), t.as_bytes()).unwrap();
}

/// The same with so many ends, each on a leg of its own to a place that no map has; `at`: where the leg begins.
fn round(f: &Folder, id: &str, ends: usize, at: impl Fn(usize) -> usize) {
    let mut t = json!({ "buoy": "track", "form": 1, "by": "0.4.0", "id": id, "game": "silver", "plugin": "0.4.0", "map": "1", "at": 1_766_480_000_000u64 }).to_string() + "\n";
    t += &(json!({ "share": buoy::commons::mark(me(f)["turn"].as_str().unwrap(), id), "t": 0 }).to_string() + "\n");
    for n in 0..ends {
        let (begin, x) = (n * 100 + 10, at(n));
        t += &(json!({ "leg": if n == 0 { "start" } else { "taken" }, "t": begin, "chart": "surface", "grid": 1 }).to_string() + "\n");
        for i in 0..10 { t += &format!("[{}, {}, 5, null, 1]\n", begin + i * 5, x + i * 2); }
        t += &(json!({ "end": "took", "t": begin + 50, "id": format!("{id}.{n}"), "led": null }).to_string() + "\n");
    }
    buoy::files::put(&f.0.join(format!("data/plugins/reader/me/tracks/{id}.jsonl")), t.as_bytes()).unwrap();
}

/// He turns on that what he walks goes to the others.
fn gives(f: &Folder, s: &Service) {
    let mut a = Player::new(f, s, None);
    a.say("share", json!({ "on": true }));
    a.until("it is on", |_, c| c["share"] == true);
    a.end();
}

/// Asked again at once, so that nobody waits: what the numbers are for is tested in `online/`. A way that nobody has followed yet goes to all.
fn quick() -> Value { json!({ "ask_every": 10, "build_every": 1, "settled_hours": 0, "try": 1.0 }) }

#[test]
fn one_shares_it_and_the_other_sees_it() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-one"), Folder::new("online-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.put_down(B, json!({ "kind": "sign.warn", "chart": "surface", "x": 900, "y": 5, "tip": "自己想的一句", "made": 2 }));
    // Of what he only put down nobody hears.
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    assert!(a.last["commons"]["game"]["things"][MB].is_null() && !a.way.said.lock().unwrap().join("").contains("自己想的一句"));
    s.until("all can see it", || s.number() == 1);

    // The other one stands beside it.
    let mut b = Player::new(&two, &s, Some((12.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    let c = b.until("he sees it", |p, c| p.list(c).len() == 1 && p.list(c)[0]["been"] == true);
    let l = b.list(&c)[0].clone();
    assert_eq!((&l["id"], &l["kind"], &l["words"], l["own"].is_null(), &l["x"], &l["grid"]), (&json!(A), &json!("sign.eye"), &json!("留意这里"), true, &json!(10.0), &json!(1)));
    b.say("judge", json!({ "id": A, "up": true }));
    b.say("say", json!({ "id": A, "words": "从这里上去" }));
    b.until("all of it is there", |_, c| c["game"]["voices"][A]["up"] == true && c["game"]["says"][0]["state"] == "lit");
    let said = b.way.said.lock().unwrap().join("\n");
    assert!(!said.contains("\"x\":12"), "where he stands is told to nobody");
    // The number goes to the service, and never to the page.
    let secret = me(&two)["me"].as_str().unwrap().to_string();
    assert!(said.contains(&secret) && !b.last.to_string().contains(&secret) && !s.index().to_string().contains(&secret));

    // The first one starts again, hears of it, and takes it back; also from the others.
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("he hears what became of it", |_, c| c["game"]["things"][MA]["up"] == 1);
    a.say("leave", json!({ "id": MA }));
    a.until("it is gone there", |_, c| c["game"]["things"][MA].is_null());
    s.until("it is gone for all", || s.number() == 0);
    assert!(file(&one, OURS)["places"][A].is_object(), "it is still his");
    b.end();
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("none is left", |p, c| c["file"].is_string() && c["away"] == false && p.list(c).is_empty());
    a.end();
    b.end();
}

/// A sentence that somebody wrote under a mark can be reported like the mark, from wherever he is. It is gone for all, and who wrote it is told.
#[test]
fn a_comment_can_be_reported() {
    let mut n = quick();
    n["hide_reports"] = json!(1);
    let Some(s) = Service::new(n) else { return };
    let (one, two) = (Folder::new("online-bad-one"), Folder::new("online-bad-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    s.until("all can see it", || s.number() == 1);
    let mut b = Player::new(&two, &s, Some((12.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    b.until("he stands there", |p, c| p.list(c).len() == 1 && p.list(c)[0]["been"] == true);
    b.say("say", json!({ "id": A, "words": "小心脚下" }));
    b.until("it is there", |_, c| c["game"]["says"][0]["state"] == "lit");
    let of = |v: &Value| -> usize { v["marks"].as_array().into_iter().flatten().map(|b| { let l: Value = serde_json::from_slice(&std::fs::read(s.folder.join("public/silver").join(b["file"].as_str().unwrap())).unwrap()).unwrap(); l.as_array().unwrap().iter().map(|l| l["says"].as_array().map_or(0, Vec::len)).sum::<usize>() }).sum() };
    s.until("all can see that too", || of(&s.index()) == 1);
    a.end();
    // He starts again and sees what stands under his sign.
    let mut a = Player::new(&one, &s, None);
    a.say("looks", json!({ "value": "marks" }));
    let c = a.until("he sees the sentence", |p, c| p.list(c).first().is_some_and(|l| l["says"][0]["words"] == "小心脚下"));
    let id = a.list(&c)[0]["says"][0]["id"].as_str().unwrap().to_string();
    for _ in 0..2 { a.say("bad", json!({ "id": id })); }
    a.until("it has gone there", |_, c| c["game"]["voices"][&id]["bad"] == true);
    s.until("nobody sees it any more, but the sign", || s.number() == 1 && of(&s.index()) == 0);
    b.end();
    let mut b = Player::new(&two, &s, None);
    b.until("he is told", |_, c| c["game"]["says"][0]["state"] == "hidden");
    assert_eq!(a.way.said.lock().unwrap().join("").matches("\"report\"").count(), 1);
    a.end();
    b.end();
}

/// What he has reported is gone for him while all others see it, and does not come back with the next list. Of whom he wants to see nothing there is
/// nothing until he takes that back, and nobody hears of it.
#[test]
fn what_he_does_not_want_to_see_is_gone() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-unseen-one"), Folder::new("online-unseen-two"));
    const C: &str = "00000000000000c3";
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let share = |a: &mut Player, id: &str, x: f64| { let k = format!("mark/{id}"); a.put_down(id, eye(x)); a.say("publish", json!({ "id": k })); a.until("it is there", |_, c| state(c, &k) == "lit"); };
    share(&mut a, A, 10.0);
    share(&mut a, B, 300.0);
    s.until("all can see both", || s.number() == 2);
    let ids = |p: &Player, c: &Value| { let mut l: Vec<String> = p.list(c).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect(); l.sort(); l };
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("he sees both", |p, c| p.list(c).len() == 2);
    b.say("bad", json!({ "id": A }));
    b.until("it is gone", |p, c| ids(p, c) == [B]);
    share(&mut a, C, 600.0);
    s.until("all others see it still", || s.number() == 3);
    b.until("the next list is here", |p, c| ids(p, c).contains(&C.to_string()));
    assert_eq!(ids(&b, &b.last["commons"]), [B, C]);
    // All of that player, also after a start.
    let who = b.list(&b.last["commons"])[0]["who"].as_str().unwrap().to_string();
    b.say("unsee", json!({ "who": who, "on": true }));
    b.until("he is gone", |p, c| c["file"].is_string() && ids(p, c).is_empty() && c["unseen"] == 1);
    assert!(!b.way.said.lock().unwrap().join("").contains(&who), "that is told to nobody");
    b.end();
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("he stays gone", |p, c| c["file"].is_string() && c["game"]["is"] == true && ids(p, c).is_empty() && c["unseen"] == 1 && p.asked().iter().any(|u| u.ends_with("list.json")));
    b.say("unsee", json!({ "who": who, "on": false }));
    b.until("he is there again, and what was reported is not", |p, c| ids(p, c) == [B, C] && c["unseen"] == 0);
    b.say("unsee", json!({ "who": who, "on": true }));
    b.until("he is gone once more", |p, c| ids(p, c).is_empty() && c["unseen"] == 1);
    b.say("see", json!({}));
    b.until("all are there again", |p, c| ids(p, c) == [B, C] && c["unseen"] == 0);
    // His own he does not lose, whatever the page says.
    a.say("looks", json!({ "value": "marks" }));
    a.until("he sees his own", |p, c| p.list(c).len() == 3);
    a.say("unsee", json!({ "who": who, "on": true }));
    a.say("unsee", json!({ "who": "00000000000000ee", "on": true }));
    a.until("only the other one", |_, c| c["unseen"] == 1);
    assert_eq!(a.list(&a.last["commons"]).len(), 3);
    a.end();
    b.end();
}

/// We have shut him out: he is told, his program does not send it again and again, what he says of others goes on, and one press of his is one more try.
#[test]
fn who_is_shut_out_is_told_and_sends_it_no_more() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-shut");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    s.shut(A, true);
    let sent = |a: &Player, t: &str| a.way.said.lock().unwrap().iter().filter(|s| s.contains(t)).count();
    a.put_down(B, eye(300.0));
    a.say("publish", json!({ "id": MB }));
    a.until("he is told", |_, c| c["game"]["things"][MB]["why"] == "shut");
    a.say("lost", json!({ "id": "@p7", "at": { "chart": "surface", "x": 50, "y": 60 } }));
    a.until("all else goes on", |p, _| sent(p, "\"lost\":true") == 1);
    a.say("found", json!({ "id": "@p7" }));
    a.until("and on", |p, c| sent(p, "\"lost\":false") == 1 && c["away"] == false);
    assert_eq!(sent(&a, B), 1, "it went there once");
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("he is told after a start", |_, c| c["game"]["is"] == true && c["game"]["things"][MB]["why"] == "shut");
    a.say("lost", json!({ "id": "@p7", "at": { "chart": "surface", "x": 50, "y": 60 } }));
    a.until("all else goes on", |p, _| sent(p, "\"lost\":true") == 1);
    assert_eq!(sent(&a, B), 0, "and does not go by itself");
    a.say("publish", json!({ "id": MB }));
    a.until("he has tried it himself", |p, c| sent(p, B) == 1 && c["game"]["things"][MB]["why"] == "shut");
    s.shut(A, false);
    a.say("publish", json!({ "id": MB }));
    a.until("he is let in again", |_, c| state(c, MB) == "lit" && c["game"]["things"][MB]["why"] == "");
    a.end();
}

/// Others say that a place is gone, and he that it is still there: it is there again, and stays so for as long as he says it.
#[test]
fn what_is_still_there_does_not_go_again() {
    let mut n = quick();
    n["change_nets"] = json!(1);
    let Some(s) = Service::new(n) else { return };
    let one = Folder::new("online-still");
    let at = json!({ "chart": "surface", "x": 50.0, "y": 60.0 });
    s.hears(json!({ "do": "change", "id": "0123456789abcdef", "game": "silver", "place": "p7", "chart": "surface", "grid": 1, "x": 50, "y": 60, "to": { "gone": true } }));
    let mut a = Player::new(&one, &s, None);
    a.say("looks", json!({ "value": "marks" }));
    a.until("they say that it is gone", |p, c| p.under(c)["changed"][0]["gone"] == true);
    let mut e = at.clone();
    e["was"] = json!({ "kind": "chest", "chart": "surface", "x": 50.0, "y": 60.0 });
    a.put_down("p7", e);
    a.say("publish", json!({ "id": "change/p7" }));
    a.until("he has said that it is there", |_, c| state(c, "change/gone/p7") == "lit");
    assert!(a.way.said.lock().unwrap().join("").contains("{\"was\":\"gone\"}"));
    a.until("it is there again", |p, c| p.under(c)["changed"].as_array().is_some_and(Vec::is_empty));
    // His maps are looked through again, now that nobody says any more that it is gone.
    a.put_down(A, eye(300.0));
    a.say("publish", json!({ "id": MA }));
    a.until("another thing went there", |_, c| state(c, MA) == "lit");
    assert_eq!((state(&a.last["commons"], "change/gone/p7"), &a.last["commons"]["game"]["things"]["change/gone/p7"]["out"]), ("lit", &json!(false)));
    a.end();
}

/// Two say the same at one spot: a third sees it once, with how many say it.
#[test]
fn the_same_sentence_is_seen_once() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two, three) = (Folder::new("online-same-one"), Folder::new("online-same-two"), Folder::new("online-same-three"));
    let share = |f: &Folder, id: &str, x: f64| {
        let mut p = Player::new(f, &s, None);
        p.until("the game has something online", |_, c| c["game"]["is"] == true);
        p.put_down(id, eye(x));
        p.say("publish", json!({ "id": format!("mark/{id}") }));
        p.until("it is there", |_, c| state(c, &format!("mark/{id}")) == "lit");
        p
    };
    let (a, b) = (share(&one, A, 10.0), share(&two, B, 14.0));
    let text = || s.index()["marks"][0]["file"].as_str().and_then(|f| std::fs::read_to_string(s.folder.join("public/silver").join(f)).ok()).unwrap_or_default();
    s.until("the two are one", || s.number() == 1 && text().contains("\"more\":2"));
    let mut c = Player::new(&three, &s, Some((12.0, 5.0)));
    c.say("looks", json!({ "value": "marks" }));
    c.until("he sees one", |p, c| p.list(c).len() == 1 && p.list(c)[0]["more"] == 2);
    b.say("leave", json!({ "id": MB }));
    s.until("one is left", || s.number() == 1 && !text().contains("more"));
    a.end();
    b.end();
    c.end();
}

/// What is of no use to most of those who say so is seen by nobody but who made it, and he is told; whoever said it sees that he has.
#[test]
fn a_sign_that_is_of_no_use_goes() {
    let mut n = quick();
    n["hide_votes"] = json!(1);
    let Some(s) = Service::new(n) else { return };
    let (one, two) = (Folder::new("online-no-one"), Folder::new("online-no-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    s.until("all can see it", || s.number() == 1);
    let mut b = Player::new(&two, &s, Some((12.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    b.until("he stands there", |p, c| p.list(c).len() == 1 && p.list(c)[0]["been"] == true);
    // While the service is away it waits, also over a start.
    s.be("off");
    b.say("judge", json!({ "id": A, "up": false }));
    b.until("it waits", |_, c| c["away"] == true && c["game"]["voices"][A]["up"] == false);
    b.end();
    s.be("ok");
    let mut b = Player::new(&two, &s, None);
    s.until("nobody sees it any more", || s.number() == 0);
    b.until("what he said stands", |_, c| c["game"]["voices"][A]["up"] == false);
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("he is told", |_, c| state(c, MA) == "hidden");
    assert!(file(&one, OURS)["places"][A].is_object(), "he has it still");
    a.end();
    b.end();
}

/// Whoever puts a sign down says that it gives something away, and others see that before they read it; also when he says so afterwards.
#[test]
fn a_sign_says_that_it_gives_something_away() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-spoils-one"), Folder::new("online-spoils-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let mut e = eye(10.0);
    e["spoils"] = json!(true);
    a.put_down(A, e);
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    s.until("all can see it", || s.number() == 1);
    let mut b = Player::new(&two, &s, Some((900.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    b.until("he sees that it does, and has not been there", |p, c| p.list(c).len() == 1 && p.list(c)[0]["spoils"] == true && p.list(c)[0]["been"].is_null());
    b.end();
    // It is still so after a start, and he takes it back.
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("it is there", |_, c| state(c, MA) == "lit");
    assert_eq!(file(&one, OURS)["places"][A]["spoils"], true);
    a.put_down(A, eye(10.0));
    let hides = || s.index()["marks"][0]["file"].as_str().and_then(|f| std::fs::read_to_string(s.folder.join("public/silver").join(f)).ok()).is_none_or(|t| t.contains("\"spoils\""));
    s.until("others hear of it", || !hides());
    let mut b = Player::new(&two, &s, Some((900.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    b.until("he may read it at once", |p, c| p.list(c).len() == 1 && p.list(c)[0]["spoils"] == false);
    a.end();
    b.end();
}

/// What one has walked leads the other, and the service hears whether it led him there; nobody hears who they are.
#[test]
fn a_way_walked_by_one_leads_the_other() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-walks");
    gives(&one, &s);
    shared(&one, "00000000000000c1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::new(&one, &s, None);
    a.until("it is there", |_, c| c["ways"] == 1);
    let said = a.way.said.lock().unwrap().join("\n");
    let m = me(&one);
    let walks: Vec<&str> = said.lines().filter(|l| l.starts_with("walk ")).collect();
    assert!(!walks.is_empty() && !walks.iter().any(|l| l.contains(m["me"].as_str().unwrap())) && !said.contains("00000000000000c1") && !said.contains("17664800") && !said.contains(m["way"].as_str().unwrap()), "{said}");
    s.until("it leads others", || s.index()["ground"].as_array().is_some_and(|g| g.len() == 1));

    let given = |f: &Folder| file(f, "made/ways.json")["ways"]["p7"].clone();
    // Some are left to the plain arrow, so that it can be told which of them is better: the first who drew the way.
    let (two, b) = ('a'..='l').find_map(|i| {
        let two = Folder::new(&format!("online-follows-{i}"));
        let b = Player::new(&two, &s, Some((50.0, 40.0)));
        let drew = || std::fs::read(two.0.join("data/commons/silver/own.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|l| l["picks"]["p7"].as_str().map(str::to_string));
        let begin = Instant::now();
        let drew = loop { if let Some(d) = drew() { break d; } assert!(begin.elapsed() < Duration::from_secs(20), "nothing was drawn"); std::thread::sleep(Duration::from_millis(50)); };
        // Written before the draw is.
        assert_eq!(given(&two)["id"].as_str().unwrap_or(""), drew);
        if drew.is_empty() { b.end(); None } else { Some((two, b)) }
    }).expect("one of twelve draws the way");
    let w = given(&two);
    let l = w["spots"].as_array().unwrap();
    assert_eq!((&l[0]["chart"], &l[0]["grid"], l.iter().any(|p| p["x"] == 60.0 && p["y"] == 0.0), &l[l.len() - 1]["y"]), (&json!("surface"), &json!(1), true, &json!(58.0)), "{w}");
    // He walked it, and it brought him there.
    b.say("share", json!({ "on": true }));
    b.end();
    shared(&two, "00000000000000d1", json!({ "end": "took", "t": 300, "id": "p7", "led": w["id"] }));
    let mut b = Player::new(&two, &s, None);
    b.until("his went there too", |_, c| c["ways"] == 1);
    let db = s.folder.join("kept/commons.db");
    let led = || Command::new("py").args(["-3", "-c", "import sqlite3,sys;print(sqlite3.connect(sys.argv[1]).execute('SELECT count(*) FROM walks WHERE led=? AND what=?',(sys.argv[2],'took')).fetchone()[0])"]).arg(&db).arg(w["id"].as_str().unwrap()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap();
    if cfg!(windows) { assert_eq!(led(), "1"); }
    // The first one hears that it has led somebody, and keeps that over a start; nobody was asked for it.
    s.until("it is counted", || s.index()["led"].is_string());
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("he hears of it", |_, c| c["led"] == 1);
    assert!(!a.way.said.lock().unwrap().iter().any(|t| !t.starts_with("write ")));
    a.end();
    assert_eq!(me(&one)["led"].as_object().unwrap().len(), 1);
    let mut a = Player::new(&one, &s, None);
    a.until("he knows it still", |_, c| c["led"] == 1);
    // Without the service what was there still leads him. The first one takes his back, and it leads nobody any more.
    b.end();
    s.be("off");
    let b = Player::new(&two, &s, None);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(given(&two)["id"], w["id"]);
    b.end();
    s.be("ok");
    a.say("unwalk", json!({}));
    a.until("it is gone", |_, c| c["ways"] == 0 && c["unwalk"] == false && c["led"] == 0);
    s.until("for all", || s.index()["ground"].as_array().is_none_or(|g| g.is_empty()));
    a.end();
}

/// So many new places so close together are not all taken in one day: those are given up, and all that he walked after them goes.
#[test]
fn ways_that_are_not_taken_hold_up_no_others() {
    let mut n = quick();
    n["places_net_near"] = json!(3);
    let Some(s) = Service::new(n) else { return };
    let one = Folder::new("online-near");
    gives(&one, &s);
    // Eight of thirty end within one square, and a second track comes after. Of eight three are taken.
    round(&one, "00000000000000c1", 30, |n| if n < 8 { n * 5 } else { 1000 + n * 200 });
    round(&one, "00000000000000c2", 1, |_| 20_000);
    let done = |id: &str| given(&one)["tracks"][id].as_u64().unwrap_or(0);
    // Twenty go at once, and the rest with the next.
    for (ways, first, second) in [(3 + 12, 20, 0), (3 + 22 + 1, 30, 1)] {
        let mut a = Player::new(&one, &s, None);
        a.until("they are there", |_, c| c["ways"] == ways && done("00000000000000c1") == first && done("00000000000000c2") == second);
        a.end();
    }
}

/// A place that no map has goes from one to the other, says nothing of who found it, stays over a restart of both and goes when he takes it away.
#[test]
fn what_one_has_found_the_other_sees() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two, his) = (Folder::new("online-finds"), Folder::new("online-sees"), "00000000000000e7");
    let own = |p: &Player, e: Value| p.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": "", "of": [["places", his, e]] }));
    let found = json!({ "end": "took", "t": 300, "id": his, "own": true, "kind": "chest", "led": null });
    let mut a = Player::new(&one, &s, None);
    a.until("the game takes ways", |_, c| c["game"]["walks"] == true);
    own(&a, json!({ "kind": "chest", "chart": "surface", "x": 60, "y": 58 }));
    track(&one, "00000000000000c1", found.clone());
    a.say("share", json!({ "on": true }));
    a.until("it is on", |_, c| c["share"] == true);
    a.end();
    assert_eq!(s.index()["ground"].as_array().map_or(0, Vec::len), 0, "that was before he shared");
    shared(&one, "00000000000000c2", found);
    let mut a = Player::new(&one, &s, None);
    a.until("it is there", |_, c| c["ways"] == 1);
    let (said, m) = (a.way.said.lock().unwrap().join("\n"), me(&one));
    assert!(said.contains("\"kind\":\"chest\"") && ![his, "00000000000000c2", m["way"].as_str().unwrap()].iter().any(|t| said.contains(t)), "{said}");
    s.until("the others get it", || s.index()["ground"].as_array().is_some_and(|g| g.len() == 1));
    a.end();

    // What the other has of it: a place, and not a sure one.
    let there = || -> Vec<Value> { let k: Value = std::fs::read(two.0.join("data/commons/silver/all.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); k["ground"].as_object().into_iter().flatten().flat_map(|g| g.1[1].as_array().cloned().unwrap_or_default()).filter(|g| g["place"].as_str().is_some_and(|p| p.starts_with("b."))).collect() };
    let wait = |what: &str, n: usize| { let b = Instant::now(); while there().len() != n { assert!(b.elapsed() < Duration::from_secs(20), "not {what}: {:?}", there()); std::thread::sleep(Duration::from_millis(50)); } };
    let b = Player::new(&two, &s, Some((50.0, 40.0)));
    wait("seen", 1);
    b.end();
    let g = there().remove(0);
    assert_eq!((&g["kind"], &g["sure"], &g["chart"], &g["at"]), (&json!("chest"), &json!(false), &json!("surface"), &json!([60.0, 58.0])));
    assert!(!g.to_string().contains(his));
    let b = Player::new(&two, &s, Some((50.0, 40.0)));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(there().len(), 1, "after a restart too");
    b.end();

    // He takes it off his map, also with sharing turned off: there it goes too.
    let mut a = Player::new(&one, &s, None);
    a.until("his is still there", |_, c| c["ways"] == 1);
    a.say("share", json!({ "on": false }));
    a.until("it is off", |_, c| c["share"] == false);
    own(&a, Value::Null);
    a.until("it is taken back", |_, c| c["ways"] == 0);
    s.until("for all", || s.index()["ground"].as_array().is_none_or(|g| g.is_empty()));
    a.end();
    let b = Player::new(&two, &s, Some((50.0, 40.0)));
    wait("gone", 0);
    b.end();
}

/// Whatever he does with it, and however the program ends: of the ways only those go that he walked while it was on.
#[test]
fn nothing_walked_while_it_was_off_is_sent() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-off");
    let took = |place: &str| json!({ "end": "took", "t": 300, "id": place, "led": null });
    track(&one, "00000000000000f1", took("before"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game takes ways", |_, c| c["game"]["walks"] == true);
    a.say("share", json!({ "on": true }));
    a.until("it is on", |_, c| c["share"] == true);
    let first = me(&one)["turn"].as_str().unwrap().to_string();
    a.say("share", json!({ "on": false }));
    a.until("it is off", |_, c| c["share"] == false);
    let mut said = a.way.said.lock().unwrap().join("\n");
    a.end();
    assert_eq!(me(&one)["turn"], "");
    // He plays on without it; one that he had walked under the first word had not been sent yet.
    track(&one, "00000000000000b1", took("off"));
    walk(&one, "00000000000000c1", &first, took("waited"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game takes ways", |_, c| c["game"]["walks"] == true);
    a.say("share", json!({ "on": true }));
    a.until("it is on", |_, c| c["share"] == true);
    said += &a.way.said.lock().unwrap().join("\n");
    a.end();
    shared(&one, "00000000000000d1", took("on"));
    let mut a = Player::new(&one, &s, None);
    a.until("the new one is there", |_, c| c["ways"] == 1);
    said += &a.way.said.lock().unwrap().join("\n");
    a.end();
    let went = |p: &str| said.contains(&format!("\"place\":\"{p}\""));
    assert_eq!(["before", "off", "waited", "on"].map(went), [false, false, false, true], "{said}");
}

/// What he has walked himself leads him the next time, though he shares nothing and there is no network.
#[test]
fn his_own_way_leads_him_without_a_network() {
    let home = Folder::new("online-own");
    let led = || file(&home, "made/ways.json")["ways"].clone();
    // Nothing listens there.
    let begin = || Player::by(&home, 1, &"0".repeat(128), None, true);
    let until = |what: &str, so: &dyn Fn(&Value) -> bool| { let b = Instant::now(); while !so(&led()) { assert!(b.elapsed() < Duration::from_secs(20), "not {what}: {}", led()); std::thread::sleep(Duration::from_millis(50)); } };
    track(&home, "00000000000000e1", json!({ "end": "took", "t": 300, "id": "p7", "led": "straight" }));
    let p = begin();
    until("led by his own", &|w| w["p7"]["id"] == "own-00000000000000e1-0");
    let w = led()["p7"].clone();
    assert!(w["spots"].as_array().unwrap().iter().any(|s| s["x"] == 60.0 && s["y"] == 0.0), "round the corner: {w}");
    assert!(p.way.said.lock().unwrap().is_empty(), "nobody hears of it");
    p.end();
    // He did not want to be led that way again; to another place he has walked meanwhile.
    track(&home, "00000000000000e2", json!({ "end": "took", "t": 300, "id": "p8", "led": "straight" }));
    let kept = home.0.join("data/commons/silver/own.json");
    let mut own: Value = std::fs::read(&kept).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    own["not"] = json!([["p7", "own-00000000000000e1-0"]]);
    buoy::files::put(&kept, own.to_string().as_bytes()).unwrap();
    let p = begin();
    until("led to the other", &|w| w["p8"]["id"] == "own-00000000000000e2-0");
    assert!(led()["p7"].is_null());
    p.end();
}

#[test]
fn without_the_service_all_goes_on() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-away");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    // The answer gets lost, so it goes there twice, and it is one.
    a.until("nothing is on its way", |p, c| c["away"] == false && p.way.said.lock().unwrap().iter().any(|t| t.contains("kept")));
    std::thread::sleep(Duration::from_millis(500));
    s.be("lost");
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is not known whether it arrived", |_, c| c["away"] == true);
    s.until("it did", || s.number() == 1);
    s.be("off");
    a.put_down(B, eye(300.0));
    a.say("publish", json!({ "id": MB }));
    a.put_down("00000000000000c3", eye(600.0));
    a.put_down("00000000000000c3", Value::Null);
    // What is his is as he wants it, whatever the network does.
    a.until("his own goes on", |p, _| p.last["open"]["game"] == "silver");
    a.end();
    let kept = file(&one, OURS);
    assert!(kept["places"][B].is_object() && kept["places"]["00000000000000c3"].is_null());
    // Again without: what was read before is there.
    let mut a = Player::new(&one, &s, None);
    a.say("looks", json!({ "value": "marks" }));
    a.until("what is known is shown", |_, c| c["game"]["is"] == true && c["away"] == true);
    s.be("ok");
    a.end();
    let mut a = Player::new(&one, &s, None);
    let c = a.until("all is there now", |_, c| state(c, MA) == "lit" && state(c, MB) == "lit");
    assert!(c["away"] == false && c["game"]["things"].as_object().unwrap().len() == 2);
    s.until("each once", || s.number() == 2);
    a.end();
}

/// A game that is closed there takes nothing: nothing is offered and nothing goes, but what lies there can be taken back.
#[test]
fn a_game_that_is_closed_there_offers_nothing() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-closed");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true && c["game"]["off"] == false);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    a.end();
    s.open(false);
    track(&one, "00000000000000c1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::new(&one, &s, None);
    a.until("it is closed", |_, c| c["game"]["off"] == true && c["game"]["is"] == false && c["game"]["walks"] == false && !c["game"]["things"][MA].is_null());
    // The one that lies there is another one by now, and a second one is new: neither goes.
    a.put_down(A, json!({ "kind": "sign.up", "chart": "surface", "x": 10, "y": 5, "tip": "", "made": 1 }));
    a.put_down(B, eye(300.0));
    a.say("publish", json!({ "id": MB }));
    a.say("leave", json!({ "id": MA }));
    let c = a.until("taken back all the same", |_, c| c["game"]["things"][MA].is_null());
    assert!(c["game"]["things"][MB].is_null());
    let said = a.way.said.lock().unwrap().join("\n");
    assert!(said.contains("\"do\":\"out\"") && !said.contains("\"do\":\"mark\""), "{said}");
    a.end();
    s.open(true);
    let mut a = Player::new(&one, &s, None);
    a.until("it is open again", |_, c| c["game"]["is"] == true && c["game"]["walks"] == true);
    a.end();
}

/// While the maker's list has no address the page hears of nothing that has to do with sharing, and nothing is asked for or sent.
#[test]
fn without_an_address_there_is_nothing_of_it() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-nowhere");
    track(&one, "00000000000000c1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::new(&one, &s, None);
    a.until("the game takes ways", |_, c| c["on"] == true && c["game"]["walks"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    a.end();
    let mut a = Player::with(&one, &s, Some((12.0, 5.0)), false);
    a.say("looks", json!({ "value": "marks" }));
    a.put_down(B, eye(300.0));
    a.say("publish", json!({ "id": MB }));
    a.until("he looks", |p, c| c["looks"] == "marks" && p.last["open"]["game"] == "silver");
    std::thread::sleep(Duration::from_secs(2));
    let c = a.until("nothing of it", |_, c| c["on"] == false);
    assert!(c["game"].is_null() && c["file"].is_null(), "{c:#}");
    assert!(a.way.said.lock().unwrap().is_empty() && a.way.asked.lock().unwrap().is_empty());
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("it is all there again", |_, c| state(c, MA) == "lit" && c["game"]["things"][MB].is_null());
    a.end();
}

/// 收回 is seen at once, whatever the network does.
#[test]
fn what_he_takes_back_is_no_longer_shown_as_shared() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-out");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit" && c["game"]["things"][MA]["out"] == false);
    s.be("off");
    a.say("leave", json!({ "id": MA }));
    a.until("he sees that it goes", |_, c| c["game"]["things"][MA]["out"] == true && c["away"] == true);
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("also after a start", |_, c| c["game"]["things"][MA]["out"] == true);
    a.end();
    s.be("ok");
    let mut a = Player::new(&one, &s, None);
    a.until("it is gone there", |_, c| c["game"]["is"] == true && c["game"]["things"][MA].is_null());
    s.until("for all", || s.number() == 0);
    a.end();
}

#[test]
fn a_route_goes_from_one_to_the_other() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-from"), Folder::new("online-to"));
    let key = "route/00000000000000a1";
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let stops: Vec<Value> = (0..5).map(|i| json!({ "chart": "surface", "x": i * 20, "y": 0 })).collect();
    a.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": "", "of": [["routes", A, { "name": "", "loop": true, "stops": stops, "at": 5 }]] }));
    // Without a name of its own it goes out under the one that he was asked about.
    a.say("publish", json!({ "id": key, "name": "福荣区 12月31日" }));
    a.until("it is there", |_, c| state(c, key) == "lit" && c["game"]["things"][key]["code"].as_str().is_some_and(|c| c.len() == 8));
    assert_eq!(file(&one, "me/routes.json")["routes"][A]["name"], "福荣区 12月31日");
    s.until("all can see it", || s.index()["routes"].is_string());
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "routes" }));
    let c = b.until("he sees it", |p, c| p.list(c).len() == 1);
    assert_eq!((&b.list(&c)[0]["id"], &b.list(&c)[0]["name"], b.list(&c)[0]["been"].is_null()), (&json!(A), &json!("福荣区 12月31日"), true));
    b.say("take", json!({ "part": "route", "id": A }));
    b.until("he has it, and may say what he thinks", |p, c| p.list(c)[0]["been"] == true);
    let routes = file(&two, "me/routes.json");
    let (id, r) = routes["routes"].as_object().unwrap().iter().next().unwrap();
    assert_eq!((r["stops"].as_array().unwrap().len(), &r["from"], &r["loop"], &routes["now"]), (5, &json!(A), &json!(true), &json!(id)));
    // What is not his he cannot publish.
    b.say("publish", json!({ "id": format!("route/{id}") }));
    b.say("judge", json!({ "id": A, "up": true }));
    b.until("his voice is there", |_, c| c["game"]["voices"][A]["up"] == true);
    assert!(b.last["commons"]["game"]["things"].as_object().unwrap().is_empty());
    // For somebody whose chart has been measured anew it lies where it lies there; where nobody knows that it is not shown.
    let maps = |grid: u32| json!({ "buoy": "maps", "form": 1, "by": "0.4.0", "rev": 1, "grids": { "surface": grid }, "was": { "surface": [[1, [2.0, 10.0, 2.0, 0.0]]] } });
    let (three, four) = (Folder::new("online-anew"), Folder::new("online-unknown"));
    three.put("data/plugins/reader/me/maps.json", maps(2).to_string().as_bytes());
    let mut unknown = maps(3);
    unknown["was"] = json!({});
    four.put("data/plugins/reader/me/maps.json", unknown.to_string().as_bytes());
    let mut c = Player::new(&three, &s, None);
    c.say("looks", json!({ "value": "routes" }));
    let there = c.until("he sees it too", |p, v| p.list(v).len() == 1);
    assert_eq!(c.list(&there)[0]["line"][1], json!([50.0, 0.0]));
    c.say("take", json!({ "part": "route", "id": A }));
    c.until("he has it", |p, v| p.list(v)[0]["been"] == true);
    let got = file(&three, "me/routes.json");
    let stops = got["routes"].as_object().unwrap().values().next().unwrap()["stops"].clone();
    assert_eq!((stops[1]["x"].as_f64(), stops[1]["grid"].as_u64()), (Some(50.0), Some(2)));
    c.end();
    let mut d = Player::new(&four, &s, None);
    d.say("looks", json!({ "value": "routes" }));
    let there = d.until("the list has come", |_, v| v["file"].is_string() && file(&four, "../../commons/silver/all.json")["routes"][1].as_array().is_some_and(|l| l.len() == 1));
    assert!(d.list(&there).is_empty());
    d.end();
    // It is taken back, and stays with its maker, and with who has it.
    a.say("leave", json!({ "id": key }));
    s.until("nobody else sees it", || s.index()["routes"].is_null());
    assert!(file(&one, "me/routes.json")["routes"][A].is_object());
    a.end();
    b.end();
}

/// The code that a friend has given him: found though his list is older, said where it belongs while he looks elsewhere, and only then not there.
#[test]
fn a_friends_code_is_found() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-code-from"), Folder::new("online-code-to"));
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "routes" }));
    b.until("he has the list, and nothing is on it", |p, c| c["game"]["is"] == true && c["file"].is_string() && p.list(c).is_empty());
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let (stops, key) = ([0, 20].map(|x| json!({ "chart": "surface", "x": x, "y": 0 })), format!("route/{A}"));
    a.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": "", "of": [["routes", A, { "name": "", "stops": stops, "at": 5 }]] }));
    a.say("publish", json!({ "id": key }));
    let c = a.until("it has a code", |_, c| c["game"]["things"][&key]["code"].as_str().is_some_and(|c| c.len() == 8));
    let code = c["game"]["things"][&key]["code"].as_str().unwrap().to_string();
    s.until("all can see it", || s.index()["routes"].is_string());
    b.say("code", json!({ "value": code.to_lowercase() }));
    let c = b.until("it is in his list now", |p, c| c["code"]["what"] == "here" && p.list(c).len() == 1);
    assert_eq!((&c["code"]["is"], &b.list(&c)[0]["code"]), (&json!(code), &json!(code)));
    b.say("looks", json!({ "value": "maps" }));
    b.say("code", json!({ "value": code }));
    let c = b.until("he is told where it belongs", |_, c| c["code"]["what"] == "there");
    assert_eq!((&c["code"]["game"], &c["code"]["part"]), (&json!("silver"), &json!("route")));
    b.say("code", json!({ "value": "ZZZZ2222" }));
    b.until("nobody has that one", |_, c| c["code"]["what"] == "none");
    s.be("off");
    b.say("code", json!({ "value": code }));
    b.until("no network", |_, c| c["code"]["is"] == code.as_str() && c["code"]["what"] == "away");
    assert!(!b.way.asked.lock().unwrap().join(" ").contains(&code), "which one he has nobody learns");
    a.end();
    b.end();
}

/// What he has collected here, as it is written down; `at`: when, in seconds.
fn collects(f: &Folder, places: &[(&str, &str, u64)]) {
    let (mut r, _) = Records::open(buoy::me::Me::new(&f.0.join("data/plugins/reader"))).unwrap();
    r.mark(places.iter().map(|(id, what, at)| (id.to_string(), serde_json::from_value(json!([what, at, "player"])).unwrap())).collect()).unwrap();
    for p in r.take() { p.write().unwrap(); }
}
/// What was done last of each place.
fn collected(f: &Folder) -> Value {
    let (r, _) = Records::open(buoy::me::Me::new(&f.0.join("data/plugins/reader"))).unwrap();
    r.all()["places"].as_object().into_iter().flatten().map(|(k, s)| (k.clone(), s.as_array().unwrap().last().unwrap()[0].clone())).collect::<serde_json::Map<_, _>>().into()
}

/// Signed in on a second device he has there what he collected on the first, and both go on together; nobody at the service can read it. What he has shared is his
/// there too.
#[test]
fn his_account_is_the_same_on_all_his_devices() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-old"), Folder::new("online-new"));
    const NAME: &str = "onlineold";
    collects(&one, &[("chest-1", "got", 100), ("chest-2", "got", 100)]);
    let mut a = Player::new(&one, &s, None);
    let words = a.last["commons"]["account"]["spare"].as_str().expect("words for who forgets his password").to_string();
    a.tell(json!({ "do": "sign", "what": "seen" }));
    a.put_down(A, eye(3.0));
    a.put_down(B, eye(300.0));
    for l in [MA, MB] { a.say("publish", json!({ "id": l })); }
    a.until("both are there", |_, c| state(c, MA) == "lit" && state(c, MB) == "lit" && c["account"]["spare"].is_null());
    a.until("his record is there", |_, c| c["account"]["alike"] == true);
    let secret = me(&one);
    let said = a.way.said.lock().unwrap().join("\n");
    for t in [WORD, secret["vault"].as_str().unwrap(), "chest-1", &words] { assert!(!said.contains(t) && !a.last.to_string().contains(t), "{t}"); }

    // Nobody comes in with another password.
    let mut b = Player::by(&two, s.port, &s.key(), None, true);
    b.until("the service is known", |_, c| c["on"] == true);
    let enter = |p: &Player, word: &str| p.tell(json!({ "do": "sign", "what": "enter", "user": NAME, "word": word }));
    enter(&b, "for trying in");
    b.until("that is not his password", |_, c| c["account"]["why"] == "word" && c["account"]["in"] == false);
    enter(&b, WORD);
    b.say("looks", json!({ "value": "marks" }));
    let (fa, fb) = (format!("mark/@{A}"), format!("mark/@{B}"));
    let now = b.until("they are his", |p, c| c["account"]["in"] == true && state(c, &fa) == "lit" && state(c, &fb) == "lit" && p.list(c).len() == 2 && p.list(c).iter().all(|l| l["mine"].is_string()));
    assert!(!now.to_string().contains(secret["me"].as_str().unwrap()) && me(&two)["me"] == secret["me"] && me(&two)["key"] != secret["key"]);
    b.until("what he has collected is here", |_, c| c["account"]["alike"] == true && collected(&two) == json!({ "chest-1": "got", "chest-2": "got" }));

    // He takes back one of both there, and collects more: the other hears of it. What was done last holds.
    b.say("leave", json!({ "id": fa }));
    s.until("nobody else sees it", || s.number() == 1);
    b.end();
    a.end();
    collects(&two, &[("chest-2", "left", 300), ("chest-3", "got", 300)]);
    collects(&one, &[("chest-2", "got", 200), ("chest-4", "got", 200)]);
    let mut b = Player::new(&two, &s, None);
    b.until("it is there", |_, c| c["account"]["alike"] == true);
    let mut a = Player::new(&one, &s, None);
    let all = json!({ "chest-1": "got", "chest-2": "left", "chest-3": "got", "chest-4": "got" });
    a.until("both are one", |_, c| c["account"]["alike"] == true && collected(&one) == all && c["game"]["things"][MA].is_null() && state(c, MB) == "lit");
    assert!(file(&one, OURS)["places"][A].is_object(), "the sign is still on his map");
    b.end();
    let mut b = Player::new(&two, &s, None);
    b.until("the other has it too", |_, c| c["account"]["alike"] == true && collected(&two) == all);

    // With a new password all other devices are out, and what is there stays on them; with the words he comes in again.
    b.tell(json!({ "do": "sign", "what": "lock", "word": "another one now" }));
    b.until("it is another", |_, c| c["account"]["spare"].is_string());
    a.say("publish", json!({ "id": MA }));
    a.until("he is out", |_, c| c["account"]["in"] == false && c["account"]["out"] == true);
    assert_eq!(collected(&one), all);
    a.tell(json!({ "do": "sign", "what": "spare", "user": &*NAME.to_uppercase(), "word": words, "new": "and one more" }));
    a.until("the words are others too", |_, c| c["account"]["why"] == "word");
    let words = b.last["commons"]["account"]["spare"].as_str().unwrap().to_lowercase();
    a.tell(json!({ "do": "sign", "what": "spare", "user": &*NAME.to_uppercase(), "word": words, "new": "and one more" }));
    a.until("he is in again", |_, c| c["account"]["in"] == true && c["name"] == NAME);
    a.end();
    b.end();
}

/// What he has laid on the ground goes with his map, and so does the picture of a mark on it; what is too large for that does not, and both are told.
#[test]
fn a_map_goes_with_its_ground_or_says_so() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-ground-one"), Folder::new("online-ground-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.tell(json!({ "do": "map", "in": "reader", "what": "new", "id": "", "name": "屋顶" }));
    let begin = Instant::now();
    let id = loop {
        if let Some(i) = file(&one, "me/maps.json")["maps"].as_object().and_then(|m| m.keys().find(|k| *k != "ours").cloned()) { break i; }
        assert!(begin.elapsed() < Duration::from_secs(20), "no map");
        std::thread::sleep(Duration::from_millis(50));
    };
    let key = format!("map/{id}");
    let lay = |a: &Player, name: &str, side: u32| {
        let mut n = 7u32;
        let px: Vec<u8> = (0..side * side * 4).map(|_| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 24) as u8 }).collect();
        let mut b = vec![];
        image_webp::WebPEncoder::new(&mut b).encode(&px, side, side, image_webp::ColorType::Rgba8).unwrap();
        one.put(&format!("data/plugins/reader/me/sets/{id}/{name}"), &b);
        a.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": id, "of": [["grounds", "g", { "chart": "surface", "file": name, "x": 0, "y": 0, "w": 9, "h": 9 }], ["places", "m/1", { "kind": "chest", "chart": "surface", "x": 5, "y": 5 }], ["places", A, { "kind": "sign.eye", "chart": "surface", "x": 7, "y": 5, "tip": "看上面", "photo": format!("{A}.jpg"), "made": 1 }]] }));
        b
    };
    let shot = buoy::jpeg::write(&buoy::picture::Image { w: 320, h: 180, rgba: [200, 90, 60, 255].repeat(320 * 180) }, 80);
    one.put(&format!("data/plugins/reader/me/sets/{id}/{A}.jpg"), &shot);
    let small = lay(&a, "g1.webp", 40);
    a.say("publish", json!({ "id": key }));
    a.until("it is there at once", |_, c| state(c, &key) == "lit");
    s.until("all can have it", || s.index()["maps"].is_string());
    let given = || { s.until("a map is there", || s.index()["maps"].is_string()); let f = |n: &Value| s.given(n.as_str().unwrap()).unwrap(); let o = f(&s.index()["maps"])[0].clone(); (f(&o["file"]), o) };
    let (m, o) = given();
    assert_eq!((m["grounds"]["g"]["file"].as_str(), m["pictures"]["g1.webp"].as_str().unwrap().len(), o["bare"].is_null()), (Some("g1.webp"), small.len().div_ceil(3) * 4, true));
    // When he put it there is nobody's business, what he wrote and showed is.
    assert_eq!((&m["places"][A]["tip"], m["places"][A]["made"].is_null(), m["pictures"][format!("{A}.jpg")].as_str().unwrap().starts_with("/9j/")), (&json!("看上面"), true, true));
    assert!(lay(&a, "g2.webp", 800).len() > 2 << 20);
    a.until("his own says it", |_, c| c["game"]["things"][&key]["bare"] == true);
    s.until("the other ground is gone", || given().1["bare"] == 1);
    assert!(given().0["pictures"]["g1.webp"].is_null() && given().0["pictures"]["g2.webp"].is_null() && given().0["pictures"][format!("{A}.jpg")].is_string());
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "maps" }));
    b.until("and so does theirs", |p, c| p.list(c).first().is_some_and(|o| o["bare"] == true));
    a.end();
    b.end();
}

#[test]
fn who_wants_nothing_there_has_nothing_there() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-forget");
    gives(&one, &s);
    shared(&one, "00000000000000c1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    for (id, x) in [(A, 100.0), (B, 300.0)] { a.put_down(id, eye(x)); a.say("publish", json!({ "id": format!("mark/{id}") })); }
    a.until("all is there", |_, c| state(c, MA) == "lit" && state(c, MB) == "lit" && c["ways"] == 1);
    let first = me(&one);
    // Everything, while the service is away: it is not forgotten.
    s.be("off");
    a.say("forget", json!({}));
    a.until("it waits", |_, c| c["forget"] == true && c["away"] == true);
    a.end();
    let mut a = Player::by(&one, s.port, &s.key(), None, true);
    a.until("still", |_, c| c["forget"] == true && c["away"] == true);
    a.tell(json!({ "do": "sign", "what": "join", "user": "onlineforget", "word": WORD }));
    a.until("not as the one who is being deleted", |_, c| c["account"]["why"] == "goes");
    s.be("ok");
    a.end();
    let mut a = Player::by(&one, s.port, &s.key(), None, true);
    let c = a.until("all is gone", |_, c| c["forget"] == false && c["unwalk"] == false && c["ways"] == 0);
    assert_eq!(&c["share"], &json!(false));
    s.until("there too", || s.number() == 0 && s.index()["ground"].as_array().is_none_or(|g| g.is_empty()));
    a.end();
    let now = me(&one);
    assert!(first["me"] != now["me"] && now["me"] == "" && first["way"] != now["way"], "nobody finds out that it is the same player");
    assert_eq!(file(&one, OURS)["places"].as_object().unwrap().len(), 2, "what he has here stays here");
}

/// Over a line that loses what he says or what the service answers he registers, gets another password and signs in all the same, and the words that
/// he is shown are those that open his account; only where nothing answers three times he is told so.
#[test]
fn a_line_that_loses_things_keeps_him_not_out() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-line"), Folder::new("online-liner"));
    let mut a = Player::by(&one, s.port, &s.key(), None, true);
    a.until("the service is known", |_, c| c["on"] == true);
    // He is registered there, and does not hear of it.
    *a.way.lose.lock().unwrap() = vec![("join", true)];
    a.joins(&one);
    let words = a.last["commons"]["account"]["spare"].as_str().expect("the words").to_string();
    a.tell(json!({ "do": "sign", "what": "seen" }));
    a.until("he has them", |_, c| c["account"]["spare"].is_null());
    // The same with another password: the key of before is gone there, and he stays in.
    *a.way.lose.lock().unwrap() = vec![("lock", true)];
    a.tell(json!({ "do": "sign", "what": "lock", "word": "another one now" }));
    a.until("it is another", |_, c| c["account"]["spare"].is_string() && c["account"]["in"] == true);
    let new = a.last["commons"]["account"]["spare"].as_str().unwrap().to_string();
    assert_ne!(new, words);
    a.tell(json!({ "do": "sign", "what": "seen" }));
    a.put_down(A, eye(3.0));
    a.say("publish", json!({ "id": MA }));
    a.until("he is known there by the new key", |_, c| state(c, MA) == "lit");

    // Three times nothing: he is told. Once nothing: he is in, and the words of the first password open nothing any more.
    let mut b = Player::by(&two, s.port, &s.key(), None, true);
    b.until("the service is known", |_, c| c["on"] == true);
    let enter = |p: &Player, what: &str, word: &str| p.tell(json!({ "do": "sign", "what": what, "user": "onlineline", "word": word, "new": "and one more" }));
    *b.way.lose.lock().unwrap() = vec![("enter", false); 3];
    enter(&b, "enter", "another one now");
    b.until("nothing answers", |_, c| c["account"]["why"] == "away" && c["account"]["busy"] == false);
    enter(&b, "spare", &words);
    b.until("those words are of before", |_, c| c["account"]["why"] == "word");
    *b.way.lose.lock().unwrap() = vec![("enter", false)];
    enter(&b, "spare", &new);
    b.until("he is in", |_, c| c["account"]["in"] == true && c["account"]["spare"].is_string());
    assert_eq!(me(&two)["me"], me(&one)["me"]);
    a.end();
    b.end();
}

/// Without an account he sees what others put down, and nothing of his goes there; the ways that he shares make no number either.
#[test]
fn who_has_no_account_puts_nothing_there() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-nobody");
    track(&one, "00000000000000c1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::by(&one, s.port, &s.key(), None, true);
    a.until("the game takes ways", |_, c| c["game"]["walks"] == true);
    a.say("share", json!({ "on": false }));
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.say("aloud", json!({ "on": true }));
    a.until("that is over", |_, c| c["aloud"] == true);
    assert!(a.last["commons"]["game"]["things"][MA].is_null() && a.way.said.lock().unwrap().is_empty());
    assert_eq!((&me(&one)["me"], &me(&one)["way"]), (&json!(""), &json!("")));
    // A password that anybody could try out is none.
    a.tell(json!({ "do": "sign", "what": "join", "user": "onlinenobody", "word": "short" }));
    a.until("he is told", |_, c| c["account"]["why"] == "short");
    a.joins(&one);
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    // All is deleted, the account too, and then the name is free.
    a.say("forget", json!({}));
    a.until("nothing is left", |_, c| c["account"]["in"] == false && c["forget"] == false && c["game"]["things"][MA].is_null());
    assert_eq!(me(&one)["me"], "");
    a.joins(&one);
    a.end();
}

/// Everything of his is deleted, and that he wants to see nothing of the others stays as he has set it: with a number and without one.
#[test]
fn who_deletes_all_of_his_still_sees_nothing_of_the_others() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-forget-alone");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.say("alone", json!({ "on": true }));
    a.until("it is kept", |_, c| c["alone"] == true);
    a.say("forget", json!({}));
    let c = a.until("the account is gone", |_, c| c["account"]["in"] == false && c["forget"] == false);
    assert_eq!(c["alone"], true);
    a.joins(&one);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    a.say("forget", json!({}));
    let c = a.until("all is gone there", |_, c| c["forget"] == false && c["game"]["things"][MA].is_null());
    assert_eq!((&c["alone"], &me(&one)["alone"], &me(&one)["me"]), (&json!(true), &json!(true), &json!("")));
    a.end();
}

/// A mark of another game finds no place there: it waits alone, and what he shares and takes back in this one goes at once.
#[test]
fn what_waits_in_one_game_holds_up_no_other() {
    let mut n = quick();
    n["spot_net_day"] = json!(1);
    let Some(s) = Service::new(n) else { return };
    const C: &str = "00000000000000c3";
    let mark = json!({ "do": "mark", "chart": "g", "grid": 1, "x": 1, "y": 2, "kind": "sign.eye", "words": "" });
    let mut first = mark.clone();
    (first["id"], first["game"]) = (json!("00000000000000d4"), json!("endfield"));
    s.hears(first);
    let one = Folder::new("online-two-games");
    let key = format!("mark/{C}");
    one.put("data/commons/endfield/own.json", json!({ "things": { key: { "id": C, "body": mark, "want": "1" } } }).to_string().as_bytes());
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let tried = |a: &Player| a.way.said.lock().unwrap().iter().filter(|t| t.contains(C)).count();
    a.until("the other one was tried", |a, _| tried(a) == 1);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("this one is there", |_, c| state(c, MA) == "lit");
    a.say("leave", json!({ "id": MA }));
    a.until("and taken back", |_, c| c["game"]["things"][MA].is_null());
    assert_eq!(tried(&a), 1, "nor is it sent again and again");
    a.end();
}

/// He has said that a mark of somebody else is not there. While we have closed the game he sees no such mark, and his word is not taken back for that.
#[test]
fn his_word_on_a_mark_outlasts_a_closed_game() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-word-one"), Folder::new("online-word-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    a.end();
    s.until("all can see it", || s.number() == 1);
    let word = format!("change/gone/{A}");
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("he sees it", |p, c| p.list(c).len() == 1);
    b.put_down(A, json!(false));
    b.say("publish", json!({ "id": format!("change/{A}") }));
    b.until("his word is there", |_, c| state(c, &word) == "lit");
    s.open(false);
    b.until("he hears of it", |_, c| c["game"]["off"] == true);
    b.end();
    // From here on he begins without that mark.
    let mut b = Player::new(&two, &s, None);
    b.until("it is still closed", |_, c| c["game"]["off"] == true);
    s.open(true);
    b.until("it is open again", |_, c| c["game"]["is"] == true);
    b.say("looks", json!({ "value": "marks" }));
    b.until("he sees it again", |p, c| p.list(c).len() == 1);
    assert_eq!(state(&b.last["commons"], &word), "lit");
    assert!(!b.way.said.lock().unwrap().join("").contains("\"do\":\"out\""));
    b.end();
}

/// The longest route that can be made here goes there; a map that is too large is told so, and what comes after it goes all the same.
#[test]
fn what_is_too_large_holds_up_nothing() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-large");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let stops: Vec<Value> = (0..5000).map(|i| json!({ "chart": "surface", "x": i, "y": 0.5 })).collect();
    a.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": "", "of": [["routes", A, { "name": "", "stops": stops, "at": 5 }]] }));
    a.say("publish", json!({ "id": format!("route/{A}") }));
    a.until("all of the route is there", |_, c| state(c, &format!("route/{A}")) == "lit");
    a.tell(json!({ "do": "map", "in": "reader", "what": "new", "name": "大图" }));
    let made = || file(&one, "me/maps.json")["maps"].as_object().and_then(|m| m.keys().find(|k| *k != "ours").cloned());
    a.until("he has a map", |_, _| made().is_some());
    let map = made().unwrap();
    for n in 0..3 {
        let of: Vec<Value> = (0..1000).map(|i| json!(["places", format!("m/{n}-{i}"), { "kind": "m/k", "chart": "surface", "x": i, "y": n, "tip": "x".repeat(900) }])).collect();
        a.tell(json!({ "do": "map", "in": "reader", "what": "set", "id": map, "of": of }));
    }
    let key = format!("map/{map}");
    a.say("publish", json!({ "id": key }));
    a.until("he is told", |_, c| c["game"]["things"][&key]["why"] == "large");
    a.put_down(B, eye(10.0));
    a.say("publish", json!({ "id": MB }));
    let c = a.until("the sign goes", |_, c| state(c, MB) == "lit");
    assert_eq!(c["away"], json!(false));
    a.end();
}

#[test]
fn too_many_wait_for_room() {
    let mut n = quick();
    n["marks_each"] = json!(3);
    let Some(s) = Service::new(n) else { return };
    let one = Folder::new("online-many");
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    for i in 1..6 { let id = format!("{i:016x}"); a.put_down(&id, eye(i as f64 * 100.0)); a.say("publish", json!({ "id": format!("mark/{id}") })); }
    let of = |c: &Value, k: &str, is: &str| c["game"]["things"].as_object().map_or(0, |t| t.values().filter(|t| t[k] == is).count());
    a.until("three are there", |_, c| of(c, "state", "lit") == 3 && of(c, "why", "full") == 2);
    a.say("leave", json!({ "id": "mark/0000000000000001" }));
    a.until("another takes the place", |_, c| of(c, "state", "lit") == 3 && of(c, "why", "full") == 1);
    s.until("three", || s.number() == 3);
    a.end();
}

/// The picture of a mark goes only with one that he shares, others see it at once, and taken back it is nowhere.
/// By the game's map he asks seldom. Who takes ours does not wait for that time to be over.
#[test]
fn who_takes_our_map_soon_sees_what_is_new() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-takes-one"), Folder::new("online-takes-two"));
    let mut b = Player::on_the_games_map(&two, s.port, &s.key(), None, true);
    b.until("the game has something online, and he plays by its map", |_, c| c["game"]["is"] == true && c["ours"] == false);
    b.say("looks", json!({ "value": "marks" }));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.put_down(A, eye(10.0));
    a.say("publish", json!({ "id": MA }));
    a.until("it is there", |_, c| state(c, MA) == "lit");
    s.until("all can see it", || s.number() == 1);
    b.tell(json!({ "do": "map", "in": "reader", "what": "take", "id": "ours" }));
    b.until("he sees it", |b, c| b.list(c).len() == 1);
    a.end();
    b.end();
}

#[test]
fn a_picture_goes_with_its_mark() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-photo-one"), Folder::new("online-photo-two"));
    let jpg = |red: u8| buoy::jpeg::write(&buoy::picture::Image { w: 320, h: 180, rgba: [red, 90, 60, 255].repeat(320 * 180) }, 80);
    let mine = |id: &str| format!("data/plugins/reader/me/sets/ours/{id}.jpg");
    let laid = |id: &str, x: f64| { let mut e = eye(x); (e["grid"], e["photo"]) = (json!(1), json!(format!("{id}.jpg"))); e };
    for (id, red) in [(A, 200), (B, 40)] { one.put(&mine(id), &jpg(red)); }
    one.put(&format!("data/plugins/reader/{OURS}"), json!({ "buoy": "map", "form": 1, "by": "0.4.0", "rev": 1, "map": { "name": "共创地图" }, "places": { A: laid(A, 10.0), B: laid(B, 300.0) } }).to_string().as_bytes());
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    // Without the network the mark waits, and its picture with it.
    s.be("off");
    a.say("publish", json!({ "id": MA }));
    a.until("it does not get there", |_, c| c["away"] == true);
    a.end();
    s.be("ok");
    let mut a = Player::new(&one, &s, None);
    a.until("it is there, and its picture", |_, c| state(c, MA) == "lit" && given(&one)["things"][MA]["photo"] == "lit");
    let said = a.way.said.lock().unwrap().join("\n");
    assert_eq!(said.matches("\"photo\":\"/9j/").count(), 1, "one picture, that of the mark he shares");
    s.until("all can see both", || s.number() == 1 && s.photos("public/silver") == 1);

    // The other stands beside it: the picture comes by itself, and it is the one that was shared, with nothing in it but the picture.
    let here = || std::fs::read_dir(two.0.join("data/commons/silver/photos")).into_iter().flatten().flatten().count();
    let mut b = Player::new(&two, &s, Some((12.0, 5.0)));
    let begin = Instant::now();
    while here() == 0 { assert!(begin.elapsed() < Duration::from_secs(20), "he is near: it comes by itself"); std::thread::sleep(Duration::from_millis(50)); }
    b.say("looks", json!({ "value": "marks" }));
    b.say("photos", json!({ "ids": [A] }));
    let c = b.until("he sees the picture", |_, c| c["photos"][A].is_string());
    let Some(Where::Disk(f)) = b.shelf.lock().unwrap().get(c["photos"][A].as_str().unwrap()).cloned() else { panic!() };
    assert_eq!(std::fs::read(f).unwrap()[..2], [0xff, 0xd8]);
    b.end();

    // He sees how much of others' pictures lies with him, and sends it away: far from the place it does not come back by itself.
    let mut b = Player::new(&two, &s, Some((5000.0, 5000.0)));
    b.until("one picture is counted", |_, c| c["pictures"]["here"] == 1 && c["pictures"]["all"] == 1 && c["pictures"]["bytes"].as_u64() > Some(100) && c["pictures"]["failed"] == 0);
    b.say("pictures", json!({ "value": "drop" }));
    b.until("none is counted", |_, c| c["pictures"].is_null());
    assert_eq!(here(), 0, "the file is gone");
    assert_eq!(me(&two)["lean"], true, "and he is not sent all of them again");
    b.say("pictures", json!({ "value": "all" }));
    b.until("he wants them all again", |_, _| me(&two)["lean"] == false);
    assert_eq!(here(), 0, "what he neither looks at nor stands near, and no edition has, stays away");
    b.end();

    // The owner takes the second away, and nobody asked him before it was there. The first its maker takes back: neither picture is anywhere.
    a.say("publish", json!({ "id": MB }));
    s.until("two marks", || s.number() == 2);
    assert_eq!(s.away(B), 2);
    s.until("one is left", || s.number() == 1);
    a.say("leave", json!({ "id": MA }));
    a.until("it is gone there", |_, c| c["game"]["things"][MA].is_null());
    s.until("it is gone for all", || s.number() == 0 && s.photos("public/silver") == 0);
    assert!(one.0.join(mine(A)).is_file() && one.0.join(mine(B)).is_file(), "they are still his");
    let mut b = Player::new(&two, &s, Some((12.0, 5.0)));
    b.say("looks", json!({ "value": "marks" }));
    b.until("nothing is left", |p, c| c["file"].is_string() && p.list(c).is_empty());
    let begin = Instant::now();
    while here() > 0 { assert!(begin.elapsed() < Duration::from_secs(20), "also not with who has seen it"); std::thread::sleep(Duration::from_millis(50)); }
    a.end();
    b.end();
}

/// A picture that he deleted in the row where he writes stayed on the disk: the page had not said of which game it was. After a look at another
/// game the row showed empty frames. And words with pictures that he took back for himself lost them when one had not come yet.
#[test]
fn his_pictures_go_with_his_words_and_come_back() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-shots-one");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let list: Vec<Value> = (0..14u64).map(|i| json!({ "file": format!("{i}.jpg"), "at": now - 60_000 + i })).collect();
    for i in 0..14u8 { one.put(&format!("data/shots/silver/{i}.jpg"), &buoy::jpeg::write(&buoy::picture::Image { w: 320, h: 180, rgba: [i * 15, 90, 60, 255].repeat(320 * 180) }, 80)); }
    one.put("data/shots/silver/list.json", json!(list).to_string().as_bytes());
    let shot = |i: u8| one.0.join(format!("data/shots/silver/{i}.jpg"));
    // Far from everything: no picture comes because he stands near.
    let mut a = Player::new(&one, &s, Some((5000.0, 5000.0)));
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.say("pictures", json!({ "value": "stop" }));
    // Where he writes he has the newest twelve, and one of them he deletes there.
    let at_hand = |a: &Player| -> Vec<String> { a.last["open"]["shots"]["all"].as_array().into_iter().flatten().map(|s| s["file"].as_str().unwrap().to_string()).collect() };
    assert_eq!(at_hand(&a), (2..14).rev().map(|i| format!("{i}.jpg")).collect::<Vec<_>>());
    // He looks at another game and comes back: the pictures can still be seen. Once they were names of nothing from then on.
    a.tell(json!({ "do": "enter", "game": "another" }));
    a.until("he is away", |a, _| a.last["open"]["game"] != "silver");
    a.tell(json!({ "do": "enter", "game": "silver" }));
    a.until("he is back, and each of them is a file", |a, _| { let l = a.last["open"]["shots"]["all"].as_array().cloned().unwrap_or_default(); l.len() == 12 && l.iter().all(|s| matches!(a.shelf.lock().unwrap().get(s["src"].as_str().unwrap()), Some(Where::Disk(f)) if f.is_file())) });
    a.until("the game has something online again", |_, c| c["game"]["is"] == true);
    a.tell(json!({ "do": "shots", "what": "drop", "game": "silver", "files": ["13.jpg"] }));
    a.until("it is gone from the row", |a, _| at_hand(a).first().is_some_and(|f| f == "12.jpg"));
    assert!(!shot(13).exists() && shot(12).exists(), "the file is gone, and no other");
    // Three go with his words, and no fourth.
    let at = json!({ "chart": "surface", "x": 50, "y": 60 });
    a.say("say", json!({ "id": "@p7", "at": at, "words": "在下面", "shots": ["12.jpg", "11.jpg", "10.jpg", "9.jpg"] }));
    let c = a.until("all can read it", |_, c| c["game"]["says"][0]["state"] == "lit" && c["game"]["says"][0]["more"] == 2);
    let id = c["game"]["says"][0]["id"].as_str().unwrap().to_string();
    s.until("with three pictures", || s.photos("public/silver") == 3);
    assert!(shot(12).exists(), "what he has shown is still among his pictures");
    // He wants them for himself again. The pictures are not with him: nothing of it happens.
    let mine = |n: &str| one.0.join(format!("data/plugins/reader/me/sets/ours/{n}"));
    let hush = json!({ "do": "map", "in": "reader", "what": "hush", "id": "ours", "say": id, "note": "00000000000000c1", "files": ["00000000000000c1.jpg", "00000000000000c2.jpg", "00000000000000c3.jpg"], "entry": { "to": "p7", "chart": "surface", "x": 50, "y": 60, "text": "在下面", "at": 1, "photo": "00000000000000c1.jpg", "more": ["00000000000000c2.jpg", "00000000000000c3.jpg"] } });
    a.say("looks", json!({ "value": "marks" }));
    a.until("he sees his words", |p, c| p.under(c)["says"][0]["says"][0]["more"].as_array().is_some_and(|l| l.len() == 2));
    a.tell(hush.clone());
    a.until("he is told why not", |a, _| a.last["says"][1].as_str().is_some_and(|t| t.contains("稍后再试")));
    assert!(a.last["commons"]["game"]["says"][0]["state"] == "lit" && !mine("00000000000000c1.jpg").exists(), "the words stay where they are");
    // He looks at them, so they come; then all of it goes to his map.
    let ids = [id.clone(), format!("{id}+1"), format!("{id}+2")];
    a.say("photos", json!({ "ids": ids }));
    a.until("the pictures are here", |_, c| ids.iter().all(|i| c["photos"][i].is_string()));
    a.tell(hush);
    a.until("nobody reads them any more", |_, c| c["game"]["says"].as_array().is_some_and(Vec::is_empty));
    s.until("and nobody has the pictures", || s.photos("public/silver") == 0);
    assert!(["00000000000000c1.jpg", "00000000000000c2.jpg", "00000000000000c3.jpg"].iter().all(|n| std::fs::read(mine(n)).is_ok_and(|b| b[..2] == [0xff, 0xd8])), "the three lie beside his map");
    let map: Value = serde_json::from_slice(&std::fs::read(mine("map.json")).unwrap()).unwrap();
    assert_eq!(map["notes"]["00000000000000c1"]["more"], json!(["00000000000000c2.jpg", "00000000000000c3.jpg"]));
    a.end();
}

/// He cannot find it: the other sees that, answers with one press, and he hears of it once. Found, it is nobody's trouble any more.
#[test]
fn who_cannot_find_something_is_answered() {
    let Some(s) = Service::new(quick()) else { return };
    let (one, two) = (Folder::new("online-help-one"), Folder::new("online-help-two"));
    let at = json!({ "chart": "surface", "x": 50, "y": 60 });
    let mut a = Player::new(&one, &s, Some((50.0, 58.0)));
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    a.say("looks", json!({ "value": "marks" }));
    a.say("lost", json!({ "id": "@p7", "at": at, "words": "塔顶上没有" }));
    a.until("he has asked", |_, c| c["game"]["asks"]["@p7"]["answers"] == 0 && c["game"]["says"][0]["state"] == "lit");
    assert!(!a.way.said.lock().unwrap().join("").contains("\"y\":58"), "where he stands is told to nobody");
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("the other sees it", |p, c| { let u = p.under(c); u["says"][0]["place"] == "p7" && u["says"][0]["lost"] == 1 && u["says"][0]["says"][0]["words"] == "塔顶上没有" });
    // He plays by another map: there nothing of it is.
    b.tell(json!({ "do": "map", "in": "reader", "what": "take", "id": "" }));
    b.until("nothing of others is there", |p, c| c["ours"] == false && p.under(c)["says"].as_array().is_some_and(Vec::is_empty));
    b.tell(json!({ "do": "map", "in": "reader", "what": "take", "id": "ours" }));
    b.until("and here it is", |p, c| p.under(c)["says"][0]["lost"] == 1);
    b.say("say", json!({ "id": "@p7", "at": at, "words": "在下面" }));
    b.until("the answer is there", |_, c| c["game"]["says"][0]["state"] == "lit");
    a.until("he hears of it", |_, c| c["game"]["asks"]["@p7"] == json!({ "answers": 1, "told": false, "due": false }));
    a.say("told", json!({ "id": "@p7" }));
    a.until("once", |_, c| c["game"]["asks"]["@p7"]["told"] == true);
    a.end();
    let mut a = Player::new(&one, &s, None);
    a.until("also after a start", |_, c| c["game"]["asks"]["@p7"]["told"] == true && c["game"]["asks"]["@p7"]["answers"] == 1);
    a.say("found", json!({ "id": "@p7" }));
    a.until("he has it", |_, c| c["game"]["asks"].as_object().is_some_and(|a| a.is_empty()));
    b.until("his question is gone, the answer stays", |p, c| { let u = p.under(c); u["says"][0]["lost"].as_u64().unwrap_or(0) == 0 && u["says"][0]["says"].as_array().is_some_and(|l| l.len() == 1 && l[0]["words"] == "在下面") });
    a.end();
    b.end();
}

/// What he moves is his alone until he shares it; then it is what he says, and holds for the others once enough say so. He takes it back, and all is as it was.
#[test]
fn what_he_moves_holds_for_others_when_enough_say_so() {
    let mut n = quick();
    n["change_nets"] = json!(1);
    let Some(s) = Service::new(n) else { return };
    let (one, two) = (Folder::new("online-moves-one"), Folder::new("online-moves-two"));
    let mut a = Player::new(&one, &s, None);
    a.until("the game has something online", |_, c| c["game"]["is"] == true);
    let was = json!({ "kind": "chest", "chart": "surface", "x": 50.0, "y": 60.0 });
    a.put_down("p7", json!({ "x": 90, "y": 60, "tip": "我自己记的", "was": was }));
    a.put_down("p8", json!({ "tip": "只是记一句", "was": was }));
    let key = "change/at/p7";
    for p in ["p7", "p8"] { a.say("publish", json!({ "id": format!("change/{p}") })); }
    a.until("it is there", |_, c| state(c, key) == "lit" && c["game"]["things"].as_object().unwrap().len() == 1);
    assert!(!a.way.said.lock().unwrap().join("").contains("自己记的"), "what he wrote for himself does not go");
    let mut b = Player::new(&two, &s, None);
    b.say("looks", json!({ "value": "marks" }));
    b.until("it holds", |p, c| { let u = p.under(c)["changed"].clone(); u.as_array().is_some_and(|l| l.len() == 1) && u[0]["place"] == "p7" && u[0]["at"][2] == 90.0 });
    a.put_down("p7", json!({ "tip": "我自己记的", "was": was }));
    a.until("he says it no more", |_, c| c["game"]["things"].as_object().unwrap().is_empty());
    b.until("it is where it was", |p, c| p.under(c)["changed"].as_array().is_some_and(Vec::is_empty));
    a.end();
    b.end();
}

/// One moment in which he was lost at x, waiting to be sent.
fn moment(f: &Folder, name: &str, x: f64) {
    let px: Vec<u8> = (0..200 * 200u32).flat_map(|i| { let v = (i * 7 % 251) as u8; [v, v, v, 255] }).collect();
    let jpg = buoy::maps::base64(&buoy::jpeg::write(&buoy::picture::Image { w: 200, h: 200, rgba: px }, 90));
    let shots: Vec<Value> = (0..5).map(|i| if i == 0 { json!({ "t": 0, "jpg": jpg, "at": ["surface", x, 5.0, 0.5] }) } else { json!({ "t": i * 1000, "jpg": jpg }) }).collect();
    let v = json!({ "game": "silver", "plugin": "0.4.0", "map": "1", "by": "0.4.0", "size": [1920, 1080], "phone": false, "why": "lost", "found": false, "shots": shots });
    buoy::files::put(&f.0.join(format!("data/plugins/reader/me/lost/{name}.json")), v.to_string().as_bytes()).unwrap();
}
fn waiting(f: &Folder) -> usize { std::fs::read_dir(f.0.join("data/plugins/reader/me/lost")).into_iter().flatten().count() }

/// 星穹铁道 and 燕云十六声 take no ways, only examples of lost places. The page turned 一起完善地图 on where ways are taken: who played only
/// those two was never told of it, and no example of theirs ever came.
#[test]
fn a_game_without_ways_still_has_something_to_help_with() {
    let mut n = quick();
    n["walks"] = json!({});
    let Some(s) = Service::new(n) else { return };
    let one = Folder::new("online-only-lost");
    let mut a = Player::new(&one, &s, None);
    a.until("the page knows that examples are taken", |_, c| c["game"]["is"] == true && c["game"]["walks"] == false && c["game"]["lost"] == true);
    a.end();
}

/// Takes a minute: before that nothing goes, for he may be in the game again at once.
#[test]
fn moments_in_which_he_was_lost_go_only_if_he_wants_that_and_come_back() {
    let Some(s) = Service::new(quick()) else { return };
    let one = Folder::new("online-lost");
    track(&one, "00000000000000d1", json!({ "end": "took", "t": 300, "id": "p7", "led": null }));
    let mut a = Player::new(&one, &s, None);
    a.until("the game takes ways", |_, c| c["game"]["walks"] == true && c["share"] == false);
    let begin = Instant::now();
    a.say("share", json!({ "on": true }));
    a.until("it is on", |_, c| c["share"] == true);
    // Two in the same square: one is enough.
    for (n, x) in [("1-a", 100.0), ("1-b", 101.0), ("0-c", 900.0)] { moment(&one, n, x); }
    let there = || std::fs::read_dir(s.folder.join("kept/lost")).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")).count();
    while there() < 2 || waiting(&one) > 0 { assert!(begin.elapsed() < Duration::from_secs(110), "not sent: {} there, {} wait: {:?}", there(), waiting(&one), a.way.said.lock().unwrap().len()); std::thread::sleep(Duration::from_millis(200)); }
    assert!(begin.elapsed() >= Duration::from_secs(55), "not before he has been out of the game for a minute");
    let said: Vec<String> = a.way.said.lock().unwrap().iter().filter(|t| !t.starts_with("write ")).cloned().collect();
    let m = me(&one);
    assert!(said.iter().all(|t| t.starts_with("lost ") && !t.contains(m["me"].as_str().unwrap()) && !t.contains(m["way"].as_str().unwrap()) && !t.contains("1-a")), "not the way he walked before, and nothing that says who he is");
    assert!(said[0].contains("900"), "one of a doubtful place goes first");
    assert_eq!((there(), said.len()), (2, 2));
    // Off: what waits is gone, and what is there stays until he takes all back.
    moment(&one, "1-d", 1900.0);
    a.say("share", json!({ "on": false }));
    let c = a.until("it is off", |_, c| c["share"] == false);
    assert!(waiting(&one) == 0 && there() == 2, "{c}");
    a.say("forget", json!({}));
    let begin = Instant::now();
    while there() > 0 { assert!(begin.elapsed() < Duration::from_secs(80), "still there"); std::thread::sleep(Duration::from_millis(200)); }
    a.end();
}
