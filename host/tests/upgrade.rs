//! A player who comes from an older version loses nothing.
//!
//! homes/ holds what each version leaves on a player's PC: made with its own code out of invented places, never touched since. They go away
//! only with the versions from which nobody comes any more. The one of today is made with `KEEP=1 cargo test --test upgrade`; until it is
//! published it is made anew when a form changes, from then on never.
//!
//! What lies in local/upgrade, copies of real folders, is tried too, with the real plugins; nothing where that is missing. `SHOW=1` tells
//! how many of everything there were before and after.
mod bench;
use bench::*;
use buoy::home;
use buoy::journal::Journal;
use buoy::maps::Maps;
use buoy::me::Me;
use buoy::overlay::Own;
use buoy::program::{Line, Msg, Program, Shelf, World as Around};
use buoy::record::Records;
use buoy::store::Store;
use buoy::words::For;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

fn homes() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/homes") }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().flatten() { if f.path().is_dir() { copy(&f.path(), &to.join(f.file_name())) } else { std::fs::copy(f.path(), to.join(f.file_name())).unwrap(); } }
}
fn folders(at: &Path) -> Vec<(String, PathBuf)> {
    let mut all: Vec<_> = std::fs::read_dir(at).into_iter().flatten().flatten().filter(|f| f.path().is_dir()).map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).collect();
    all.sort();
    all
}
fn json_at(f: &Path) -> Value { std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
/// A copy is opened: reading a broken one sets it aside.
fn store(f: &Path) -> Store {
    let to = Folder::new("read");
    // All of it: its large values lie in files of their own beside it.
    for from in buoy::store::files(f) {
        let at = to.0.join(from.strip_prefix(f.parent().unwrap()).unwrap());
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        let _ = std::fs::copy(from, at);
    }
    Store::open(to.0.join(f.file_name().unwrap())).unwrap().0
}

/// The folder with what was kept for each game: since 0.4.0 that of a plugin.
fn states(data: &Path) -> Vec<(String, PathBuf)> {
    let program = json_at(&data.join("program.json"));
    let mut all: std::collections::BTreeMap<String, PathBuf> = folders(&data.join("games")).into_iter().collect();
    for (g, o) in program["games"].as_object().into_iter().flatten() { if let Some(h) = o["heir"].as_str() { all.insert(g.clone(), data.join("plugins").join(h)); } }
    all.into_iter().collect()
}
/// Its name in 0.3.6: a part was a plugin by itself then.
fn part(key: &str) -> &str { let n = key.matches('/').count(); if n > 1 { &key[key.find('/').unwrap() + 1..] } else { key } }

/// What the player has, whichever version keeps it.
fn had(data: &Path) -> Value {
    let mut games = Map::new();
    for (g, at) in states(data) {
        let own = store(&at.join("collect/store.bin"));
        let of = |key: &str| own.get(key).and_then(|b| serde_json::from_slice::<Value>(b).ok()).unwrap_or(Value::Null);
        let words = |key: &str| of(key).as_array().into_iter().flatten().map(|v| (v.as_str().unwrap().to_string(), Value::from(0))).collect::<Map<_, _>>();
        let (mut got, mut later, mut left) = (words("got"), words("later"), words("doubt"));
        left.extend(words("returned"));
        for (id, t) in of("when").as_object().into_iter().flatten() { if let Some(g) = got.get_mut(id) { *g = t.clone(); } }
        // Until 0.2.16 of the plugin areas were switched; since then it is said in which of them he collects.
        let picks: Vec<Value> = of("picks").as_array().into_iter().flatten().map(|p| p["area"].clone()).collect();
        let on = of("areas").as_object().filter(|a| a.values().any(|on| on == false)).map(|a| a.iter().filter(|a| a.1 == true).map(|a| json!(a.0)).collect::<Vec<_>>());
        let mut v = json!({ "areas": if picks.is_empty() { on.unwrap_or_default() } else { picks }, "kinds": of("kinds"), "veil": of("veil") });
        // From 0.3.15 of the interface on the host has the record.
        if at.join("me").is_dir() {
            let me = Me::new(&at);
            let (r, _) = Records::open(me.clone()).unwrap();
            if !of("taken-over").is_null() || own.get("got").is_none() {
                [&mut got, &mut later, &mut left].into_iter().for_each(Map::clear);
                for (id, steps) in r.all()["places"].as_object().unwrap() {
                    // One that was not collected after all may be put off besides.
                    for s in steps.as_array().unwrap() {
                        let state = s[0].as_str().unwrap();
                        for (name, all) in [("got", &mut got), ("later", &mut later), ("left", &mut left)] {
                            if name == state { all.insert(id.clone(), if state == "got" { s[1].clone() } else { 0.into() }); } else if name != "left" || state != "later" { all.remove(id); }
                        }
                    }
                }
            }
            v["accounts"] = json!(r.accounts().collect::<Vec<_>>());
            let made = Folder::new("made");
            let mut m = Maps::open(me, made.0.clone(), BEGIN).unwrap().0;
            (v["routes"], v["ways"]) = (json!(m.routes()), json!(m.ways().ways));
            let ids: Vec<String> = m.all()["maps"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect();
            v["maps"] = ids.iter().map(|id| (id.clone(), serde_json::to_value(m.map(id).unwrap()).unwrap())).collect::<Map<_, _>>().into();
        }
        (v["got"], v["later"], v["left"]) = (got.into(), later.into(), left.into());
        v["settings"] = folders(&at).into_iter().filter_map(|(p, f)| Some((p, json_at(&f.join("settings.json")))).filter(|s| s.1.is_object())).collect::<Map<_, _>>().into();
        v["panels"] = store(&at.join("places.bin")).iter().map(|(n, b)| (n.clone(), serde_json::from_slice(b).unwrap())).collect::<Map<_, _>>().into();
        // The ground that the plugin of 白银之城 knows, by how much of it.
        if let Some(k) = store(&at.join("silver/store.bin")).get("known") { v["known"] = k.iter().map(|b| b.count_ones()).sum::<u32>().into(); }
        games.insert(g, v);
    }
    let program = json_at(&data.join("program.json"));
    let of = |key: &str| program["games"].as_object().into_iter().flatten().filter(|g| !g.1[key].is_null()).map(|(g, o)| (g.clone(), o[key].clone())).collect::<Map<_, _>>();
    let mut off = of("off");
    let one = |id: &str| if id.starts_with("place-") { "silver" } else if id.starts_with("there-") { "wuwa" } else { "" };
    for (id, _) in program["plugins"].as_object().into_iter().flatten().filter(|p| p.1["off"] == true) { off.insert(one(id).into(), json!([id.split_once('-').unwrap().1])); }
    let mut keys = json_at(&data.join("keys.json"));
    for k in ["of", "whole"] { if let Some(o) = keys[k].as_object_mut() { *o = std::mem::take(o).into_iter().map(|(n, v)| (part(&n).to_string(), v)).collect(); } }
    json!({ "games": games, "last": program["game"], "off": off, "ground": of("ground"), "read": program["read"], "keys": keys, "draft": json_at(&data.join("feedback/draft/draft.json"))["text"], "number": json_at(&data.join("commons/me.json"))["me"], "shared": folders(&data.join("commons")).into_iter().map(|(g, f)| (g, json_at(&f.join("own.json")))).collect::<Map<_, _>>() })
}
/// All that was there and is not any more, or is another. What is new is no loss.
fn lost(at: &str, was: &Value, is: &Value) -> Vec<String> {
    match was {
        Value::Null => vec![],
        // What everybody had before there were pictures by the makers.
        _ if was == "last" && is == "art" => vec![],
        Value::Object(o) => o.iter().flat_map(|(k, v)| lost(&format!("{at}/{k}"), v, &is[k])).collect(),
        Value::Array(a) => a.iter().filter(|v| !is.as_array().is_some_and(|l| l.contains(v))).map(|v| format!("{at}: {v}")).collect(),
        _ if at.ends_with("/known") && is.as_u64() >= was.as_u64() => vec![],
        _ if was == is => vec![],
        _ => vec![format!("{at}: {was} is {is}")],
    }
}
/// What he has changed of his keys, with what he presses for it: until 0.3.6 in each game's folder, the host's own beside those.
fn keys(data: &Path) -> Vec<(String, String)> {
    if let Some(of) = json_at(&data.join("keys.json"))["of"].as_object() { return of.iter().map(|(k, v)| (part(k).to_string(), v.as_str().unwrap().into())).collect(); }
    let of = |plugin: &str, at: &Path| json_at(&at.join("keys.json")).as_object().into_iter().flatten().map(|(k, v)| (format!("{plugin}/{k}"), v.as_str().unwrap().rsplit('+').next().unwrap().to_string())).collect::<Vec<_>>();
    folders(&data.join("games")).into_iter().flat_map(|(_, g)| folders(&g).into_iter().flat_map(|(p, f)| of(&p, &f)).chain(of("", &g)).collect::<Vec<_>>()).collect()
}

struct NoNet;
impl buoy::files::Net for NoNet { fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err(format!("{url}: no network")) } }

fn parts(v: &Value) -> Vec<&Value> { v["open"]["plugins"].as_array().into_iter().flatten().flat_map(|p| p["parts"].as_array().into_iter().flatten()).collect() }
/// The program as a player starts it, with its window.
struct Page { line: Line, news: Receiver<String>, /// What it was told last.
    last: Value, thread: std::thread::JoinHandle<()> }
const LONG: Duration = Duration::from_secs(20);
impl Page {
    fn new(home: &Path) -> Page {
        let ((out, news), (send, line)) = (channel::<String>(), channel());
        let (plugins, data) = (home.join("plugins"), home.join("data"));
        let journal = Journal::begin(&data, home).unwrap();
        let thread = std::thread::spawn(move || {
            let screen = Screen::new((1920, 1080), Box::new(|_, _| [90; 3]));
            let (p, l) = Program::new(Around {
                plugins, data, shelf: Shelf::default(), guides: Default::default(), overlay: false, journal, show: Box::new(|_| ()), reveal: Box::new(|_| {}), source: Box::new(move |_, _| Box::new(screen.clone())), there: Box::new(|all| vec![false; all.len()]), front: Box::new(|_| None), pad: Box::new(|| None),
                shop: buoy::shop::ours(), community: None, program: None, phone: false, again: Box::new(|| Ok(())), net: Box::new(|| Ok(Box::new(NoNet))), out: Box::new(move |t| { let _ = out.send(t); }),
            });
            send.send(l).unwrap();
            p.run();
        });
        let line = line.recv().unwrap();
        for m in [Msg::Window(true), Msg::Do(json!({ "do": "hello" }))] { line.tell(m); }
        Page { line, news, last: Value::Null, thread }
    }
    fn tell(&self, v: Value) { self.line.tell(Msg::Do(v)); }
    /// Whether it came to be so in that time.
    fn until(&mut self, so: impl Fn(&Value) -> bool, most: Duration) -> bool {
        let begin = Instant::now();
        while !so(&self.last) && begin.elapsed() < most { if let Ok(t) = self.news.recv_timeout(Duration::from_millis(50)) { self.last = serde_json::from_str(&t).unwrap(); } }
        so(&self.last)
    }
    fn end(self) -> Value {
        self.line.tell(Msg::Quit);
        self.thread.join().unwrap();
        self.last
    }
}
/// The collecting plugin of this game knows what there is to collect.
fn collects(v: &Value, game: &str) -> bool { v["open"]["game"] == game && parts(v).iter().any(|p| p["id"] == "collect" && p["choice"]["number"][1].as_u64() > Some(0)) }
/// Starts the program there as a player does, opens every game, and ends it. What the page was told last.
fn run(home: &Path) -> Value {
    let games: Vec<String> = states(&home.join("data")).into_iter().map(|g| g.0).collect();
    let mut p = Page::new(home);
    p.until(|v| v["games"].is_array(), LONG);
    let first = p.last["last"].clone();
    // The one that he had open last at the end, or that would be another.
    for g in games.iter().filter(|g| **g != first).chain(games.iter().filter(|g| **g == first)) {
        p.tell(json!({ "do": "enter", "game": g }));
        // Without the network one that has no map yet waits for it: there is nothing more to see of it then.
        let lacks = |v: &Value| v["open"]["game"] == *g && v["open"]["plugins"].as_array().into_iter().flatten().flat_map(|p| p["fetch"].as_array().into_iter().flatten()).any(|f| f["whole"].is_string() && !f["why"].is_null() && f["missing"].as_u64() > Some(0));
        p.until(|v| collects(v, g) || lacks(v), LONG);
        if !collects(&p.last, g) { println!("  {g}: nothing to collect was shown: {}", json!(parts(&p.last).iter().map(|p| json!([p["id"], p["stage"], p["why"]])).collect::<Vec<_>>())); }
        p.until(|_| false, Duration::from_millis(700));
    }
    p.end()
}

/// The plugins of today, in the form that they had until 0.3.6: the program itself makes one of two.
struct Plugins(Vec<(&'static str, Folder)>);
impl Plugins {
    fn made_up() -> Plugins {
        let toml = |f: &Folder| std::fs::read_to_string(f.0.join("plugin.toml")).unwrap().replace("\r\n", "\n").split("[[screen]]").next().unwrap().to_string();
        let game = |id: &'static str, game: &str, title: &str| {
            let f = plugin("reader");
            let t = toml(&f).replace("awake-on = [\"silver:walking\"]\n", "").replace("gives = [\"position@1\"]", "gives = [\"position@1\", \"places@1\", \"taken@1\"]").replace("id = \"reader\"", &format!("id = \"{id}\"")).replace("id = \"silver\"", &format!("id = \"{game}\"")).replace("Made-up game", title);
            f.put("plugin.toml", t.as_bytes());
            (id, f)
        };
        let every = plugin("every");
        every.put("plugin.toml", toml(&every).as_bytes());
        Plugins(vec![game("place", "silver", "Made-up game"), game("there", "wuwa", "Another made-up game"), ("collect", plugin("collect")), ("every", every)])
    }
    fn put(&self, home: &Path) {
        for (id, f) in &self.0 { let _ = std::fs::remove_dir_all(home.join("plugins").join(id)); copy(&f.0, &home.join("plugins").join(id)); }
        installed(home, &self.0.iter().map(|p| p.0).collect::<Vec<_>>());
    }
}

/// Every key that he had changed does the same, and does only that.
fn pressed(was: &[(String, String)], page: &Value) {
    let all: Vec<(String, String)> = page["keys"]["all"].as_array().unwrap().iter().map(|k| (format!("{}/{}", k["plugin"].as_str().unwrap(), k["id"].as_str().unwrap()), k["press"].as_str().unwrap().to_string())).collect();
    for (name, key) in was {
        let all: Vec<(String, String)> = all.iter().map(|a| (part(&a.0).to_string(), a.1.clone())).collect();
        let now = &all.iter().find(|a| a.0 == *name).unwrap_or_else(|| panic!("{name} has no key")).1;
        assert_eq!(now.rsplit('+').next().unwrap(), key, "{name}");
        assert_eq!(all.iter().filter(|a| a.1 == *now).map(|a| &a.0).collect::<std::collections::BTreeSet<_>>(), [name].into(), "{now}");
    }
}

#[test]
fn who_comes_from_an_older_version_loses_nothing() {
    let new = Plugins::made_up();
    for (v, kept) in folders(&homes()) {
        // Up to 0.3.5 everything lay beside the program.
        let pc = Folder::new("upgrade");
        let (own, fixed) = (pc.0.join("own"), pc.0.join("fixed"));
        let first = if ["0.3.0", "0.3.3"].contains(&v.as_str()) { &own } else { &fixed };
        copy(&kept.join("data"), &first.join("data"));
        let (was, had_keys) = (had(&first.join("data")), keys(&first.join("data")));
        if v.starts_with("0.3.") {
            let of = |g: &str, what: &str| was["games"][g][what].as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(" ");
            // Else nothing could be lost.
            let got = if v == "0.3.6" { ["P001 P003 P004 P005 X900", "P002 P007 P008"] } else { ["P001 P003 P004 P005 P008 X900", "P002 P007"] };
            assert_eq!([of("silver", "got"), of("silver", "left"), of("silver", "later"), of("wuwa", "got")], [got[0], got[1], if v == "0.3.0" { "P007 P009" } else { "P006 P009" }, "W001 W002"], "{v}");
            assert_eq!((was["games"]["silver"]["got"]["P004"].as_u64() > Some(BEGIN), was["games"]["silver"]["panels"].as_object().unwrap().len(), had_keys.len(), &was["draft"], &was["ground"]["wuwa"], &was["off"]["silver"]), (true, 2, 4, &json!("还没写完的反馈"), &json!("none"), &json!(["every"])), "{v}");
        } else { assert_eq!(was, json_at(&kept.join("had.json")), "{v}"); }
        if first == &own { drop(home::settle(&own, Some(fixed.clone()), |_| false, || ()).unwrap().unwrap()); }
        new.put(&fixed);
        let page = run(&fixed);
        let now = had(&fixed.join("data"));
        assert_eq!(lost("", &was, &now), [""; 0], "{v}");
        pressed(&had_keys, &page);
        // He goes on with the map he used, which was the game's own, and is not asked which one he wants.
        for p in page["open"]["plugins"].as_array().unwrap().iter().filter(|p| p["maps"].is_object()) {
            assert_eq!((&p["maps"]["now"], p["maps"]["maps"].as_array().unwrap().iter().any(|m| m["id"] == "ours")), (&json!(""), true), "{v}");
            assert!(p["fetch"].as_array().unwrap().iter().all(|f| !f["on"].is_null()), "{v}: {}", p["fetch"]);
        }
        // And again: nothing comes twice, nothing goes.
        let page = run(&fixed);
        assert_eq!(had(&fixed.join("data")), now, "{v}, the second time");
        pressed(&had_keys, &page);
    }
}

/// Something goes wrong once while the two plugins become one or the record goes over to it. What puts it right again.
fn broken(how: &str, home: &Path) -> Box<dyn FnOnce()> {
    // As another program has it that lets others read it and nothing else.
    let hold = |f: &str| { use std::os::windows::fs::OpenOptionsExt; let f = std::fs::File::options().read(true).share_mode(1).open(home.join(f)).unwrap(); Box::new(move || drop(f)) };
    match how {
        "nothing can be laid together" => { let at = home.join("data/new"); std::fs::write(&at, b"").unwrap(); Box::new(move || std::fs::remove_file(at).unwrap()) }
        "an old plugin is held" => hold("plugins/place/plugin.wasm"),
        "the record is held" => hold("data/games/silver/collect/store.bin"),
        "the keys cannot be written" => { let at = home.join("data/keys.new"); std::fs::create_dir(&at).unwrap(); Box::new(move || std::fs::remove_dir(at).unwrap()) }
        _ => unreachable!(),
    }
}
/// The whole record comes to the one made of the two at the next try or the next start, and until then nothing begins an empty one that would hide it.
#[test]
fn what_breaks_off_is_finished_later() {
    let new = Plugins::made_up();
    let kept = homes().join("0.3.6");
    std::thread::scope(|s| for how in ["nothing can be laid together", "an old plugin is held", "the record is held", "the keys cannot be written"] {
        let (new, kept) = (&new, &kept);
        s.spawn(move || for at_once in [false, true] {
            let pc = Folder::new("later");
            let data = pc.0.join("data");
            copy(&kept.join("data"), &data);
            let (was, had_keys) = (had(&data), keys(&data));
            new.put(&pc.0);
            let mend = broken(how, &pc.0);
            let mut p = Page::new(&pc.0);
            assert!(p.until(|v| v["says"][0].as_u64() > Some(0), LONG), "{how}: he is told");
            let said = p.last["says"][1].clone();
            match how { "the keys cannot be written" => {} "the record is held" => assert_eq!(said, "旧的收集记录打不开，请点「反馈」告诉我们"), _ => assert_eq!(said, "插件没更新完，打开「插件」重试", "{how}") }
            for v in [json!({ "do": "enter", "game": "silver" }), json!({ "do": "say", "text": "entered" })] { p.tell(v); }
            assert!(p.until(|v| v["says"][1] == "entered", LONG), "{how}");
            assert!(["place", "place-collect"].iter().all(|n| !data.join("plugins").join(n).exists()), "{how}: an empty record was begun");
            assert_eq!(lost("", &was, &had(&data)), [""; 0], "{how}: it is where it was");
            assert_eq!(data.join("plugins/there-collect/collect/store.bin").exists(), how == "the record is held", "{how}: the other game does not wait for this one");
            mend();
            if at_once {
                if how == "the record is held" { for on in [false, true] { p.tell(json!({ "do": "use", "id": "place-collect", "on": on })); } } else { p.tell(json!({ "do": "plaza" })); }
                assert!(p.until(|v| collects(v, "silver"), LONG), "{how}: {:#}", p.last);
            }
            p.end();
            let page = run(&pc.0);
            assert_eq!(lost("", &was, &had(&data)), [""; 0], "{how}, at once: {at_once}");
            pressed(&had_keys, &page);
            let games = &json_at(&data.join("program.json"))["games"];
            assert_eq!((&games["silver"]["heir"], &games["wuwa"]["heir"]), (&json!("place-collect"), &json!("there-collect")), "{how}");
        });
    });
}

/// Without a list nobody knows that an old plugin alone is a part of another by now: it has the record until that one comes, at a start or while
/// the old one still runs, and what he did meanwhile goes along.
#[test]
fn what_an_old_plugin_had_alone_goes_on() {
    let new = Plugins::made_up();
    for at_once in [false, true] {
        let pc = Folder::new("alone");
        let data = pc.0.join("data");
        copy(&homes().join("0.3.6/data"), &data);
        let (was, had_keys) = (had(&data), keys(&data));
        new.put(&pc.0);
        let others: Vec<(&Folder, PathBuf)> = new.0.iter().filter(|p| ["collect", "every"].contains(&p.0)).map(|p| (&p.1, pc.0.join("plugins").join(p.0))).collect();
        for (_, at) in &others { std::fs::remove_dir_all(at).unwrap(); }
        let mut p = Page::new(&pc.0);
        p.tell(json!({ "do": "enter", "game": "silver" }));
        assert!(p.until(|v| v["open"]["game"] == "silver" && parts(v).iter().any(|p| p["id"] == "place" && p["stage"] == "runs"), LONG), "{:#}", p.last);
        assert!(data.join("plugins/place/collect/store.bin").is_file(), "it has the record");
        p.tell(json!({ "do": "map", "in": "place", "what": "new", "id": "", "name": "独自的" }));
        if at_once {
            for (f, at) in &others { copy(&f.0, at); }
            p.tell(json!({ "do": "plaza" }));
            assert!(p.until(|v| parts(v).iter().any(|p| p["id"] == "collect" && p["stage"] == "runs"), LONG), "{:#}", p.last);
            assert!(!p.last["says"][1].as_str().unwrap().contains("记录"), "nothing went wrong: {}", p.last["says"]);
            p.end();
        } else {
            p.end();
            for (f, at) in &others { copy(&f.0, at); }
        }
        let then = had(&data);
        assert!(then["games"]["silver"]["maps"].to_string().contains("独自的"), "at once: {at_once}");
        let page = run(&pc.0);
        let now = had(&data);
        assert_eq!(lost("", &then, &now), [""; 0], "at once: {at_once}");
        // What was off was a plugin that he has taken away since.
        assert_eq!(lost("", &was, &now).into_iter().filter(|l| !l.starts_with("/off/")).collect::<Vec<_>>(), [""; 0], "at once: {at_once}");
        pressed(&had_keys, &page);
        assert!(!data.join("plugins/place").exists());
    }
}

/// One file is broken: what stood in it is taken from the copy before it if there is one, and nothing else goes with it.
#[test]
fn a_broken_file_takes_nothing_with_it() {
    let new = Plugins::made_up();
    // Each version on its own thread: they have nothing in common.
    std::thread::scope(|s| {
        for (v, kept) in folders(&homes()).into_iter().filter(|h| h.0.starts_with("0.3.")) {
            let new = &new;
            s.spawn(move || {
                for (file, what) in [("program.json", vec!["/last", "/off", "/ground", "/read"]), ("games/silver/places.bin", vec!["/games/silver/panels/"]), ("games/silver/facts.bin", vec![]), ("games/silver/collect/settings.json", vec!["/games/silver/settings/"]), ("games/silver/place/store.bin", vec![]), ("games/silver/collect/store.bin", vec![])] {
                    let pc = Folder::new("broken");
                    copy(&kept.join("data"), &pc.0.join("data"));
                    let at = pc.0.join("data").join(file);
                    let b = std::fs::read(&at).unwrap();
                    std::fs::write(&at, &b[..b.len() / 2]).unwrap();
                    // As it is when the broken one is not read.
                    let mut was = had(&kept.join("data"));
                    if file.ends_with("collect/store.bin") { was = had(&pc.0.join("data")); assert!(was["games"]["silver"]["got"].as_object().unwrap().len() > 3, "{v}: {was:#}"); }
                    new.put(&pc.0);
                    run(&pc.0);
                    let gone: Vec<String> = lost("", &was, &had(&pc.0.join("data"))).into_iter().filter(|l| !what.iter().any(|w| l.starts_with(w))).collect();
                    assert_eq!(gone, [""; 0], "{v}, {file}");
                }
            });
        }
    });
}

/// The record that the host has taken over is gone, or was cut off and has no copy: what the older version kept is still there and comes back.
#[test]
fn a_record_that_is_lost_is_taken_over_again() {
    let new = Plugins::made_up();
    let kept = homes().join("0.3.6");
    let was = had(&kept.join("data"));
    let pc = Folder::new("again");
    copy(&kept.join("data"), &pc.0.join("data"));
    new.put(&pc.0);
    run(&pc.0);
    let me = pc.0.join("data/plugins/place-collect/me");
    let forget = |copies: bool| { if copies { let _ = std::fs::remove_dir_all(pc.0.join("data/backup")); let _ = std::fs::remove_file(me.join("record/a1.old")); } };
    let cut = || { let f = me.join("record/a1.json"); let b = std::fs::read(&f).unwrap(); assert!(b.len() > 100); std::fs::write(&f, &b[..b.len() / 2]).unwrap(); };
    let ways: [(&str, Box<dyn Fn()>); 4] = [
        ("cut, without a copy", Box::new(|| { cut(); forget(true); })),
        ("away", Box::new(|| { std::fs::remove_file(me.join("record/a1.json")).unwrap(); forget(true); })),
        ("all of it away", Box::new(|| { std::fs::remove_dir_all(&me).unwrap(); forget(true); })),
        ("cut, with its copies", Box::new(cut)),
    ];
    for (how, what) in ways {
        what();
        run(&pc.0);
        assert_eq!(lost("", &was, &had(&pc.0.join("data"))), [""; 0], "{how}");
    }
}

// ---- the one of today

fn city(first: char, count: usize) -> Value {
    json!({
        "charts": [{ "id": "surface" }], "kinds": [{ "id": "chest", "name": "木箱", "group": "宝箱" }, { "id": "cat", "name": "猫", "group": "收藏" }], "areas": [{ "id": "tower", "name": "塔" }, { "id": "harbour", "name": "港" }],
        "progress": { "head": { "__scheme": "v1" } },
        "places": (1..=count).map(|i| json!({ "id": format!("{first}{i:03}"), "kind": if i % 5 == 0 { "cat" } else { "chest" }, "area": if i > count * 3 / 4 { "harbour" } else { "tower" }, "chart": "surface", "x": 40 * i, "y": 50 })).collect::<Vec<_>>(),
    })
}
fn guided(state: &Folder, game: &str, by: &str, places: &Value) -> Bench {
    let mut b = Bench::new(state, Screen::new((1920, 1080), Box::new(|_, _| [90; 3])), For::Developer, Some(BEGIN));
    let me = b.host.puppet(&format!("id = \"{by}\"\nname = \"{by}\"\nversion = \"0.1.0\"\ninterface = \"0.3\"\ngives = [\"position@1\", \"places@1\", \"taken@1\"]\n"), &state.0).unwrap();
    b.host.hub().slot(&me).unwrap().store.set("places.json", Some(places.to_string().as_bytes())).unwrap();
    b.host.hub().publish(by, "places@1", Some(json!({ "file": "places.json", "version": "1" }).to_string()), true).unwrap();
    b.host.add(&plugin("collect").0).unwrap();
    b.open(&format!("{game}:walking"), true);
    b.host.step(1000);
    b.host.hub().page("collect", "lead", r#"{"on":true}"#).unwrap();
    b.host.step(200);
    b
}

/// Not a test: leaves the folder of this version, once.
#[test]
fn keep() {
    let to = homes().join("0.4.0");
    if std::env::var("KEEP").is_err() || to.exists() { return; }
    let pc = Folder::new("keep");
    let data = pc.0.join("data");
    let state = |p: &str| std::mem::ManuallyDrop::new(Folder(data.join("plugins").join(p)));
    {
        let s = state("place-collect");
        let mut b = guided(&s, "silver", "place", &city('P', 12));
        let at = |b: &mut Bench, i: usize| { b.fact("place", "position@1", Some(json!({ "chart": "surface", "floor": "", "or": [], "x": 40 * i, "y": 51, "turn": 0, "sure": 0.95 }))); b.host.step(1200); };
        let plays = |b: &Bench, now: u64, who: &str| { let mut h = b.host.hub(); for t in [0, 1000] { h.records.seen(now + t, who).unwrap(); } h.record_changed(); };
        for i in [2, 4] { at(&mut b, i); b.key("collect", "collect"); }
        at(&mut b, 6);
        b.key("collect", "later");
        plays(&b, 0, "made up 1");
        // A second account, and at the end the first again.
        plays(&b, 5000, "made up 2");
        b.host.step(400);
        at(&mut b, 1);
        b.key("collect", "collect");
        plays(&b, 9000, "made up 1");
        b.host.step(400);
        let tell = |b: &mut Bench, id: &str, v: Value| { b.host.hub().page("collect", id, &v.to_string()).unwrap(); b.host.step(400); };
        tell(&mut b, "mark", json!({ "id": "P002", "got": false }));
        tell(&mut b, "veil", json!({ "on": false }));
        tell(&mut b, "collect", json!({ "in": "", "kinds": ["chest", "cat"] }));
        tell(&mut b, "collect", json!({ "in": "tower", "kinds": ["chest", "cat"] }));
        let map = |b: &mut Bench, v: Value| { let id = b.host.hub().map(&v).unwrap(); b.host.step(400); id };
        map(&mut b, json!({ "what": "set", "id": "", "of": [
            ["places", "P010", { "x": 405, "y": 55 }], ["places", "P011", false],
            ["places", "00000000000000a1", { "kind": "sign.door", "chart": "surface", "x": 100, "y": 60, "tip": "从东门进" }],
            ["ways", "00000000000000b1", { "to": "P004", "at": 5, "spots": [{ "chart": "surface", "x": 100, "y": 60, "lamp": "00000000000000a1" }, { "chart": "surface", "x": 160, "y": 50 }] }],
            ["routes", "00000000000000c1", { "name": "晨跑", "loop": true, "at": 5, "stops": [{ "id": "P003", "chart": "surface", "x": 120, "y": 50 }, { "chart": "surface", "x": 140, "y": 70 }] }],
        ] }));
        let mine = map(&mut b, json!({ "what": "new", "name": "我的地图" }));
        map(&mut b, json!({ "what": "set", "id": mine, "of": [["places", "00000000000000d1", { "kind": "cat", "area": "tower", "chart": "surface", "x": 70, "y": 60 }]] }));
        b.host.hub().put("collect", "guide", Some(Own { x: 0.125, y: -0.25, size: 1.25, shade: 0.5, locked: false, screen: None })).unwrap();
        b.host.step(5000);
    }
    drop(guided(&state("there-collect"), "wuwa", "there", &city('W', 6)));
    Plugins::made_up().put(&pc.0);
    let write = |name: &str, v: Value| { let f = data.join(name); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, v.to_string()).unwrap(); };
    write("commons/me.json", json!({ "me": "0123456789abcdef".repeat(4), "name": "阿离", "share": true, "asked": true }));
    write("commons/silver/own.json", json!({ "things": { "mark/00000000000000a1": { "id": "00000000000000a1", "state": "lit", "up": 3 } } }));
    write("feedback/draft/draft.json", json!({ "text": "还没写完的反馈", "contact": "", "salt": "0".repeat(32) }));
    write("keys.json", json!({ "held": "Alt", "of": { "place-collect/collect/later": "Q", "there-collect/collect/later": "Q" } }));
    write("program.json", json!({ "game": "silver", "games": { "silver": { "heir": "place-collect", "ground": "none" }, "wuwa": { "heir": "there-collect" } }, "plugins": { "place-every": { "off": true } }, "read": ["2026-12-30 浮标 0.3.6"] }));
    run(&pc.0);
    let _ = std::fs::remove_dir_all(data.join("logs"));
    copy(&data, &to.join("data"));
    // The made-up plugin does not say again where its places are, as a real one does at each start.
    let facts = to.join("data/plugins/place-collect/facts");
    if facts.with_extension("old").exists() { std::fs::copy(facts.with_extension("old"), facts.with_extension("bin")).unwrap(); }
    for (_, g) in folders(&to.join("data/plugins")) { for (_, p) in folders(&g) { let _ = std::fs::remove_file(p.join("compiled.bin")); } let _ = std::fs::remove_file(g.join("lock")); }
    std::fs::write(to.join("had.json"), serde_json::to_vec_pretty(&had(&to.join("data"))).unwrap()).unwrap();
}

// ---- real ones

/// All of a plugin that a player gets.
fn whole(name: &str) -> Folder {
    let f = plugin(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins").join(name);
    for e in std::fs::read_dir(&from).unwrap().flatten().filter(|e| !buoy::stock::OWN.contains(&&*e.file_name().to_string_lossy()) && e.file_name() != "plugin.wasm") { let to = f.0.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } }
    f
}
/// How many of everything, in one line for each game.
fn numbers(v: &Value) -> Vec<String> {
    let n = |v: &Value| v.as_object().map_or(0, Map::len);
    v["games"].as_object().unwrap().iter().map(|(g, o)| format!("{g}: got {}, with a time {}, later {}, left {}, areas {}, kinds {}, settings {}, panels {}, known {}, maps {}, routes {}", n(&o["got"]), o["got"].as_object().unwrap().values().filter(|t| t.as_u64() > Some(0)).count(), n(&o["later"]), n(&o["left"]), n(&o["areas"]), n(&o["kinds"]),
        o["settings"].as_object().unwrap().values().map(n).sum::<usize>(), n(&o["panels"]), o["known"], n(&o["maps"]).saturating_sub(2), n(&o["routes"]))).collect()
}

#[test]
fn real_folders_lose_nothing() {
    let all = folders(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../local/upgrade"));
    // Several at once, each with its own copies; the plugins are made once.
    let made = std::sync::Mutex::new((Vec::<(String, Folder)>::new(), Folder::new("parts")));
    let (left, wrong) = (std::sync::Mutex::new(all.into_iter().filter(|a| std::env::var("ONLY").is_ok_and(|o| o == a.0) || std::env::var("ONLY").is_err()).collect::<Vec<_>>()), std::sync::Mutex::new(vec![]));
    let next = || left.lock().unwrap().pop();
    let one = || while let Some((name, from)) = next() {
        let pc = Folder::new("real");
        let (own, fixed) = (pc.0.join("own"), pc.0.join("fixed"));
        copy(&from, &own);
        let (was, had_keys) = (had(&own.join("data")), keys(&own.join("data")));
        let show = |what: &str, v: &Value| if std::env::var("SHOW").is_ok() { for l in numbers(v) { println!("{name} {what:<7} {l}"); } };
        show("before", &was);
        println!("{name}: keys {had_keys:?}");
        drop(home::settle(&own, Some(fixed.clone()), |_| false, || ()).unwrap().unwrap());
        let check = |what: &str| { let is = had(&fixed.join("data")); show(what, &is); wrong.lock().unwrap().extend(lost("", &was, &is).into_iter().map(|l| format!("{name}, {what}: {l}"))); };
        // First the program alone is new; the plaza renews the plugins after that.
        pressed(&had_keys, &run(&fixed));
        check("program");
        // Without a word on whose they are, and without a list, those of two stay as they were: then the player fetches the new one himself.
        let there: Vec<String> = folders(&fixed.join("plugins")).into_iter().map(|p| p.0).collect();
        for id in there.iter().filter(|id| *id != "collect").map(|id| if id.contains('-') { id.clone() } else { format!("{id}-collect") }) {
            let mut made = made.lock().unwrap();
            let (plugins, built) = &mut *made;
            for p in id.split('-') { if !built.0.join(p).exists() { copy(&whole(p).0, &built.0.join(p)); } }
            if !plugins.iter().any(|p| p.0 == id) { let to = Folder::new("today"); buoy::stock::compose(include_str!("../../shop/games.toml"), &built.0, &to.0).unwrap(); plugins.push((id.clone(), to)); }
            let to = fixed.join("plugins").join(&id);
            let _ = std::fs::remove_dir_all(&to);
            copy(&plugins.iter().find(|p| p.0 == id).unwrap().1.0.join(&id), &to);
            installed(&fixed, &[&id]);
        }
        for what in ["plugins", "again"] { pressed(&had_keys, &run(&fixed)); check(what); }
    };
    std::thread::scope(|s| for _ in 0..8 { s.spawn(one); });
    assert_eq!(wrong.into_inner().unwrap(), [""; 0]);
}
