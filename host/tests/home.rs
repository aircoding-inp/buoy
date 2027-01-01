//! What was collected with a program in another folder comes in through the plugin itself: the real `collect`, in the program behind its
//! window. How the folders are taken over is tested beside `src/home.rs`.
mod bench;
use bench::*;
use buoy::home;
use buoy::journal::Journal;
use buoy::program::{Msg, Program, Shelf, World as Around};
use buoy::store::Store;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const RECORD: &str = "data/games/silver/collect";
/// Where all of it lies once a program of today has run there.
fn kept(home: &Path) -> std::path::PathBuf { let new = home.join("data/plugins/place-collect"); if new.exists() { new } else { home.join("data/games/silver") } }

/// A folder as a program leaves it: a game with these places, and what is collected of them.
fn left(home: &Path, collect: &Folder, places: &[&str], got: &[&str]) {
    let put = |name: &str, b: &[u8]| { let f = home.join(name); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, b).unwrap(); };
    let keep = |name: &str, key: &str, b: &[u8]| { let f = home.join(name); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); let (mut s, _) = Store::open(f).unwrap(); s.set(key, Some(b)).unwrap(); if let Some(p) = s.take() { p.write().unwrap(); } };
    let place = plugin("reader");
    let toml = std::fs::read_to_string(place.0.join("plugin.toml")).unwrap().replace("\r\n", "\n");
    let toml = toml.split("[[screen]]").next().unwrap().replace("id = \"reader\"", "id = \"place\"").replace("awake-on = [\"silver:walking\"]\n", "").replace("gives = [\"position@1\"]", "gives = [\"position@1\", \"places@1\"]");
    put("plugins/place/plugin.toml", toml.as_bytes());
    for (from, to) in [(&place, "place"), (collect, "collect")] { put(&format!("plugins/{to}/plugin.wasm"), &std::fs::read(from.0.join("plugin.wasm")).unwrap()); }
    put("plugins/collect/plugin.toml", &std::fs::read(collect.0.join("plugin.toml")).unwrap());
    installed(home, &["place", "collect"]);
    let list = json!({
        "charts": [{ "id": "surface", "picture": "surface.json" }], "kinds": [{ "id": "chest", "name": "木箱", "group": "宝箱", "image": "chest.png" }], "areas": [{ "id": "tower", "name": "塔", "shape": [[0, 0], [100, 0], [100, 100], [0, 100]] }],
        "progress": { "head": { "__scheme": "v1" }, "same": { "OLD": "P3" } },
        "places": places.iter().enumerate().map(|(i, p)| json!({ "id": p, "kind": "chest", "area": "tower", "chart": "surface", "x": 9 * i + 5, "y": 50 })).collect::<Vec<_>>(),
    });
    keep("data/games/silver/place/store.bin", "places.json", list.to_string().as_bytes());
    keep("data/games/silver/facts.bin", "places@1", &serde_json::to_vec(&("place", BEGIN, json!({ "file": "places.json", "version": "1" }).to_string())).unwrap());
    if !got.is_empty() {
        let at = format!("{RECORD}/store.bin");
        keep(&at, "got", json!(got).to_string().as_bytes());
        keep(&at, "progress.json", json!(got.iter().map(|g| (g.to_string(), Value::from(true))).chain([("__scheme".to_string(), json!("v1"))]).collect::<serde_json::Map<_, _>>()).to_string().as_bytes());
    }
}

/// Runs the program there until the page shows that so many are collected, does this if there is something to do (else the page may
/// never show that number: what is joined comes at once), and goes on until it shows `till`. What it has said by then.
fn run(home: &Path, number: u64, then: &[Value], till: u64) -> Vec<String> {
    let ((out, news), (send, line)) = (channel(), channel());
    let (plugins, data) = (home.join("plugins"), home.join("data"));
    let journal = Journal::begin(&data, home).unwrap();
    let thread = std::thread::spawn(move || {
        let screen = Screen::new((1920, 1080), Box::new(|_, _| [90; 3]));
        let (p, l) = Program::new(Around {
            plugins, data, shelf: Shelf::default(), guides: Default::default(), overlay: false, journal, show: Box::new(|_| ()), reveal: Box::new(|_| {}), source: Box::new(move |_, _| Box::new(screen.clone())), there: Box::new(|all| vec![false; all.len()]), front: Box::new(|_| None), pad: Box::new(|| None),
            shop: buoy::shop::Address { urls: vec![], branch: "main", key: [b'0'; 64] }, community: None, program: None, phone: false, again: Box::new(|| Ok(())), net: Box::new(|| Ok(Box::new(Web::default()))), out: Box::new(move |t| { let _ = out.send(t); }),
        });
        send.send(l).unwrap();
        p.run();
    });
    let line = line.recv().unwrap();
    for m in [Msg::Window(true), Msg::Do(json!({ "do": "hello" })), Msg::Do(json!({ "do": "enter", "game": "silver" }))] { line.tell(m); }
    let (begun, mut said, mut last, mut then) = (Instant::now(), vec![], Value::Null, Some(then).filter(|t| !t.is_empty()));
    let mut quiet = None;
    // A while longer than it takes: nothing may come after.
    while quiet.is_none_or(|q: Instant| q.elapsed() < Duration::from_millis(700)) {
        assert!(begun.elapsed() < Duration::from_secs(20), "{last:#}");
        if let Ok(t) = news.recv_timeout(Duration::from_millis(50)) {
            last = serde_json::from_str(&t).unwrap();
            if let Some(s) = last["says"][1].as_str().map(str::to_string).filter(|s| !s.is_empty() && said.last() != Some(s)) { said.push(s); }
        }
        let n = last["open"]["plugins"][0]["parts"].as_array().and_then(|a| a.iter().find(|p| p["id"] == "collect")).and_then(|p| p["choice"]["number"][0].as_u64());
        if then.is_some() && n == Some(number) { for v in then.take().unwrap() { line.tell(Msg::Do(v.clone())); } }
        if then.is_none() && n == Some(till) { quiet.get_or_insert_with(Instant::now); } else { quiet = None; }
    }
    line.tell(Msg::Quit);
    thread.join().unwrap();
    said
}
/// The same as the plugin kept it itself until 0.3.14.
fn before(home: &Path) -> Vec<String> { serde_json::from_slice(Store::open(home.join(RECORD).join("store.bin")).unwrap().0.get("got").unwrap()).unwrap() }
/// What the host's record says is collected, by name.
fn got(home: &Path) -> Vec<String> {
    let v: Value = serde_json::from_slice(&std::fs::read(kept(home).join("me/record/a1.json")).unwrap()).unwrap();
    v["places"].as_object().unwrap().iter().filter(|p| p.1.as_array().unwrap().last().unwrap()[0] == "got").map(|p| p.0.clone()).collect()
}
fn joined(home: &Path) -> Value { serde_json::from_slice(&std::fs::read(kept(home).join("collect/joined.json")).unwrap()).unwrap() }
fn start(own: &Path, fixed: &Path) { drop(home::settle(own, Some(fixed.into()), |_| false, || ()).unwrap().unwrap()); }

#[test]
fn what_another_folder_had_more_is_collected_once() {
    // Another build of the plugin than the one here, such as the published one: its folder.
    let collect = std::env::var_os("BUOY_COLLECT").map(|f| { let to = Folder::new("collect"); for n in ["plugin.toml", "plugin.wasm"] { to.put(n, &std::fs::read(Path::new(&f).join(n)).unwrap()); } to }).unwrap_or_else(|| plugin("collect"));
    let pc = Folder::new("joins");
    let [a, b, fixed] = ["a", "b", "fixed"].map(|f| pc.0.join(f));
    let places = ["P1", "P2", "P3", "P4", "P5", "P6"];
    left(&a, &collect, &places, &["P1", "P2"]);
    // Most of what is new there has left the map since, and one is called otherwise now.
    left(&b, &collect, &places, &["P2", "OLD", "P4", "X1", "X2", "X3"]);
    start(&a, &fixed);
    start(&b, &fixed);
    assert_eq!(run(&fixed, 2, &[], 4), ["并入了原来的 2 处收集记录"]);
    assert_eq!(got(&fixed)[..4], ["P1", "P2", "P3", "P4"].map(String::from));
    assert_eq!(joined(&fixed)["add"], json!({}));
    // Taken back stays taken back, whichever folder the program is started in, and nothing more is said.
    let back = ["P2", "P4"].map(|i| json!({ "do": "page", "in": "place-collect", "plugin": "collect", "id": "mark", "value": { "id": i, "got": false } }));
    run(&fixed, 4, &back, 2);
    for own in [&a, &b] { start(own, &fixed); }
    assert_eq!(run(&fixed, 2, &[], 2), [""; 0]);
    // The old program has gone on there.
    left(&b, &collect, &places, &["P2", "OLD", "P4", "P6"]);
    start(&b, &fixed);
    assert_eq!(run(&fixed, 2, &[], 3), ["并入了原来的 1 处收集记录"]);
    assert_eq!(before(&b), ["P2", "OLD", "P4", "P6"]);
}

/// A file that the plugin refuses: it waits, and the player is told nothing he could not make sense of.
#[test]
fn what_the_plugin_does_not_take_waits() {
    let (collect, pc) = (plugin("collect"), Folder::new("waits"));
    let [a, b, fixed] = ["a", "b", "fixed"].map(|f| pc.0.join(f));
    left(&a, &collect, &["P1", "P2"], &["P1"]);
    left(&b, &collect, &["P1", "P2"], &["X1", "X2", "X3"]);
    start(&a, &fixed);
    start(&b, &fixed);
    let waits = joined(&fixed);
    assert_eq!(run(&fixed, 1, &[], 1), [""; 0]);
    assert!(joined(&fixed) == waits && waits["add"]["X1"] == true);
}

/// What was handed over waits until the host's record is on the disk, not only the plugin's own store.
#[test]
fn what_is_not_on_the_disk_yet_waits() {
    let (collect, pc) = (plugin("collect"), Folder::new("unwritten"));
    let [a, b, fixed] = ["a", "b", "fixed"].map(|f| pc.0.join(f));
    left(&a, &collect, &["P1", "P2"], &["P1"]);
    left(&b, &collect, &["P1", "P2"], &["P2"]);
    start(&a, &fixed);
    run(&fixed, 1, &[], 1);
    start(&b, &fixed);
    // Where the new one would be written first.
    let stands = kept(&fixed).join("me/record/a1.new");
    std::fs::create_dir(&stands).unwrap();
    run(&fixed, 1, &[], 2);
    std::fs::remove_dir(&stands).unwrap();
    assert_eq!((got(&fixed), joined(&fixed)["add"]["P2"].clone()), (vec!["P1".to_string()], json!(true)));
    run(&fixed, 1, &[], 2);
    assert_eq!((got(&fixed), joined(&fixed)["add"].clone()), (vec!["P1".to_string(), "P2".to_string()], json!({})));
}
