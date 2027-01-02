//! The plugin "collect" on a made-up city: 30 places, one of its two charts below ground.
mod bench;
use bench::*;
use buoy::hub::Game;
use buoy::journal::{Journal, Zip};
use buoy::track;
use buoy::words::For;
use serde_json::{Value, json};
use std::path::Path;

// id, kind, area, x, y: metres, x to the east, y to the south. Area 2 is the sewer.
const PLACES: [(u16, u16, u16, f32, f32); 30] = [
    (1, 1, 0, 38.0, 34.0), (2, 0, 0, 92.0, 28.0), (3, 2, 0, 151.0, 41.0), (4, 1, 0, 188.0, 77.0), (5, 3, 0, 64.0, 82.0), (6, 0, 0, 128.0, 88.0),
    (7, 1, 0, 26.0, 131.0), (8, 2, 0, 81.0, 139.0), (9, 1, 0, 137.0, 146.0), (10, 0, 0, 186.0, 158.0), (11, 3, 0, 52.0, 188.0), (12, 1, 0, 118.0, 197.0),
    (13, 1, 1, 243.0, 52.0), (14, 0, 1, 291.0, 44.0), (15, 2, 1, 347.0, 61.0), (16, 1, 1, 396.0, 58.0), (17, 3, 1, 262.0, 104.0), (18, 1, 1, 318.0, 117.0),
    (19, 0, 1, 377.0, 122.0), (20, 1, 1, 248.0, 171.0), (21, 2, 1, 304.0, 188.0), (22, 1, 1, 369.0, 193.0),
    (23, 0, 2, 58.0, 47.0), (24, 1, 2, 119.0, 38.0), (25, 2, 2, 171.0, 62.0), (26, 1, 2, 84.0, 102.0), (27, 0, 2, 156.0, 119.0), (28, 1, 2, 47.0, 158.0),
    (29, 3, 2, 103.0, 171.0), (30, 1, 2, 172.0, 184.0),
];
const ENTRANCE: (f32, f32) = (110.0, 96.0);
const KINDS: [(&str, &str, &str); 4] = [("chest_safe", "保险箱", "宝箱"), ("chest_wood", "木箱", "宝箱"), ("letter", "信件", "收藏"), ("cat", "猫", "收藏")];
const CITY: &str = r#"
id = "city"
name = "城"
version = "0.1.0"
interface = "0.3"
gives = ["position@1", "places@1", "taken@1", "known@1", "map@1", "photos@1"]
[[data]]
id = "photos"
from = "https://example.org/city"
list = "files.txt"
"#;

/// The same, and the game says how many are collected.
fn counting() -> String { CITY.replace("gives = [", "gives = [\"count@1\", ") }

#[derive(Clone, Copy)]
struct Player { x: f64, y: f64, turn: f64, below: bool }
impl Player { fn chart(&self) -> &'static str { if self.below { "tower-sewer" } else { "surface" } } }

struct Life { b: Bench, at: Player, arrow: Vec<f64>, metres_bad: u32, unled: u32, /// Beside each place that he came to: whether the map's photo of it was shown.
    photo: Vec<bool>, _city: Folder, _collect: Folder }

fn life(state: &Folder, at: Player) -> Life { life_of(CITY, state, at, BEGIN) }
fn life_in(game: &str, state: &Folder, at: Player) -> Life { life_of(game, state, at, BEGIN) }
fn life_from(state: &Folder, at: Player, begin: u64) -> Life { life_of(CITY, state, at, begin) }
/// He is led from here on, as somebody is who has started it.
fn life_of(game: &str, state: &Folder, at: Player, begin: u64) -> Life {
    let mut l = life_not_led(game, state, at, begin);
    l.b.host.hub().page("collect", "lead", r#"{"on":true}"#).unwrap();
    l.b.host.step(40);
    l
}
fn life_not_led(game: &str, state: &Folder, at: Player, begin: u64) -> Life {
    let screen = Screen::new((1920, 1080), Box::new(|_, _| [90; 3]));
    let mut b = Bench::new(state, screen, For::Developer, Some(begin));
    b.host.hub().options.agreed.insert("city".into());
    let city = Folder::new("city");
    for k in KINDS { city.put(&format!("icons/{}.png", k.0), &png(1, 1, &[9])); }
    let areas = ["tower", "harbour", "tower-sewer"];
    let shape = |x: f64| json!([[x, 0], [x + 220.0, 0], [x + 220.0, 220], [x, 220]]);
    let f = json!({
        "charts": [{ "id": "surface", "picture": "surface.json" }, { "id": "tower-sewer", "floor": "B1", "area": "tower-sewer" }],
        "kinds": KINDS.iter().map(|k| json!({ "id": k.0, "name": k.1, "group": k.2, "image": format!("icons/{}.png", k.0) })).collect::<Vec<_>>(),
        "areas": [{ "id": "tower", "name": "中心环塔", "shape": shape(0.0) }, { "id": "harbour", "name": "旧港", "shape": shape(220.0) }, { "id": "tower-sewer", "name": "下水道", "in": "tower" }],
        "entrances": [{ "id": "E1", "chart": "surface", "x": ENTRANCE.0, "y": ENTRANCE.1, "to": "tower-sewer" }],
        "places": PLACES.iter().map(|p| json!({ "id": name(p.0), "kind": KINDS[p.1 as usize].0, "area": areas[p.2 as usize], "chart": if p.2 == 2 { "tower-sewer" } else { "surface" }, "x": p.3, "y": p.4, "photo": format!("photos/{:03}.jpg", p.0) })).collect::<Vec<_>>(),
    }).to_string();
    let me = b.host.puppet(game, &city.0).unwrap();
    // As a plugin does that has built the file itself.
    b.host.hub().slot(&me).unwrap().store.set("places.json", Some(f.as_bytes())).unwrap();
    b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "1" })));
    let collect = plugin("collect");
    b.host.add(&collect.0).unwrap();
    b.open("silver:walking", true);
    b.host.step(1000);
    Life { b, at, arrow: vec![], metres_bad: 0, unled: 0, photo: vec![], _city: city, _collect: collect }
}

fn name(id: u16) -> String { format!("P{id:03}") }
fn place_at(x: f64, y: f64, below: bool) -> Option<u16> { PLACES.iter().find(|p| (p.2 == 2) == below && (p.3 as f64 - x).hypot(p.4 as f64 - y) < 1.0).map(|p| p.0) }

impl Life {
    /// The places of which the record says this, those without a time first, then the oldest.
    fn are(&self, state: &str) -> Vec<String> {
        let mut all: Vec<(u64, String)> = self.b.host.hub().records.all()["places"].as_object().unwrap().iter().filter_map(|(i, s)| { let l = s.as_array().unwrap().last().unwrap(); (l[0] == state).then(|| (l[1].as_u64().unwrap(), i.clone())) }).collect();
        all.sort();
        all.into_iter().map(|a| a.1).collect()
    }
    fn tell(&mut self) {
        let (p, r) = (self.at, |v: f64| (v * 100.0).round() / 100.0);
        self.b.fact("city", "position@1", Some(json!({ "chart": p.chart(), "floor": if p.below { "B1" } else { "" }, "or": [], "x": r(p.x), "y": r(p.y), "turn": r(p.turn.rem_euclid(360.0)), "sure": 0.95 })));
    }
    /// What the arrow has to point at: the mark `next` on the player's chart, else the mark `way`.
    fn target(&self) -> Option<(f64, f64)> {
        let all = self.b.marks_on(self.at.chart());
        all.iter().find(|m| m.look == "next").or(all.iter().find(|m| m.look == "way")).map(|m| (m.x, m.y))
    }
    fn next(&self) -> Option<u16> { self.target().and_then(|t| place_at(t.0, t.1, self.at.below)) }
    fn marked(&self) -> Vec<u16> { [("surface", false), ("tower-sewer", true)].iter().flat_map(|(c, below)| self.b.marks_on(c).into_iter().filter_map(move |m| place_at(m.x, m.y, *below))).collect() }
    /// How wrong the arrow is, and how far the target.
    fn arrow(&self) -> Option<(f64, f64)> {
        let (p, t) = (self.at, self.target()?);
        let (dx, dy) = (t.0 - p.x, t.1 - p.y);
        let a = self.b.panels().iter().find_map(|p| p.arrow())? as f64;
        Some((((a - dx.atan2(-dy).to_degrees() + p.turn + 540.0).rem_euclid(360.0) - 180.0).abs(), dx.hypot(dy)))
    }
    fn led(&self) -> bool { self.arrow().is_some_and(|a| a.0 < 10.0) }
    fn metres(&self) -> Vec<f64> { self.b.panels().iter().flat_map(|p| p.texts().filter_map(|t| t.strip_suffix(" 米")?.parse().ok()).collect::<Vec<_>>()).collect() }
    /// Walks to the target, 6 m/s, looking to and fro.
    fn walk(&mut self) {
        let t = self.target().expect("a target");
        let marks = self.b.calls("collect", "overlay.marks");
        for k in 0..4000 {
            let (dx, dy) = (t.0 - self.at.x, t.1 - self.at.y);
            let far = dx.hypot(dy);
            if far < 1.0 { break; }
            let go = 0.24f64.min(far);
            self.at.x += dx / far * go; self.at.y += dy / far * go;
            self.at.turn = dx.atan2(-dy).to_degrees() + 50.0 * (self.b.now() as f64 / 900.0).sin();
            if k % 3 == 0 { self.tell(); }
            self.b.host.step(40);
            if k % 3 == 0 && k > 6 && far > 9.0 {
                match self.arrow() { Some((e, d)) => { self.arrow.push(e); if !self.metres().iter().any(|m| (m - d).abs() <= 2.0) { self.metres_bad += 1; } } None => self.unled += 1 }
            }
        }
        assert_eq!(self.b.calls("collect", "overlay.marks"), marks, "marks are sent only when they change");
        if let Some(id) = self.next() { let f = format!("photos/{id:03}.jpg"); let there = self.b.panels().iter().any(|p| p.images().any(|i| i == f)); self.photo.push(there); }
    }
    /// The world is entered, and his number is read again and again.
    fn enters(&mut self, who: &str, times: usize) { self.b.host.hub().plays(""); for _ in 0..times { self.b.host.hub().plays(who); self.b.host.step(11_000); } }
    /// What the game's plugin says of him who plays: of an area how many are collected, of all, and which places are taken.
    fn shows(&mut self, counts: &[(&str, u64, u64)], taken: &[u16]) {
        let kinds: Vec<&str> = KINDS.iter().map(|k| k.0).collect();
        self.b.fact("city", "count@1", Some(json!({ "counts": counts.iter().map(|(area, got, all)| json!({ "area": area, "kinds": kinds, "got": got, "all": all })).collect::<Vec<_>>() })));
        self.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": taken.iter().map(|i| name(*i)).collect::<Vec<_>>() })));
        self.b.host.step(400);
    }
    fn number(&self) -> Value { self.b.page("collect", "choice@1")["number"].clone() }
    /// These kinds and no others in an area, or with "" on all of the map; none: nothing more there.
    fn collects(&mut self, area: &str, kinds: Option<&[&str]>) { let mut v = json!({ "in": area }); if let Some(k) = kinds { v["kinds"] = json!(k); } self.b.host.hub().page("collect", "collect", &v.to_string()).unwrap(); self.b.host.step(200); }
    /// One kind on all of the map, the others as they are.
    fn choose(&mut self, kind: &str, on: bool) {
        let c = self.b.page("collect", "choice@1");
        let l: Vec<&str> = c["groups"].as_array().unwrap().iter().flat_map(|g| g["kinds"].as_array().unwrap()).filter(|k| if k["id"] == kind { on } else { k["on"] == true }).map(|k| k["id"].as_str().unwrap()).collect();
        self.collects("", Some(&l));
    }
}

#[test]
fn collecting() {
    let state = Folder::new("state-collect");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 40.0, below: false });
    assert!(l.b.panels().is_empty(), "nothing to say before the position is known");
    l.tell();
    l.b.host.step(800);
    assert!(l.led(), "{}", l.b.host.hub().scene());
    let page = l.b.page("collect", "choice@1");
    assert_eq!((page["areas"].as_array().unwrap().len(), page["groups"].as_array().unwrap().len(), &page["number"]), (3, 2, &json!([0, 30])));
    let still = l.b.rate("collect", |b| b.host.step(12_000));
    assert!(still <= 1.0, "{still} calls a second while standing still");

    let mut got = vec![];
    for n in 1..=4 {
        let busy = { let (from, calls) = (l.b.now(), l.b.calls("collect", "")); l.walk(); (l.b.calls("collect", "") - calls) as f64 * 1000.0 / (l.b.now() - from) as f64 };
        assert!(busy < 60.0, "{busy} calls a second while walking");
        let id = l.next().unwrap();
        l.b.key("collect", "collect");
        got.push(id);
        assert!(l.next() != Some(id) && !l.marked().contains(&id) && l.number() == json!([n, 30]), "{id}: {} {:?}", l.number(), l.marked());
        l.b.host.step(600);
    }
    let old = l.next();
    l.b.key("collect", "later");
    assert!(l.next().is_some() && l.next() != old && l.number() == json!([4, 30]));
    l.walk();

    let lefts = |l: &Life| -> u64 { l.b.page("collect", "choice@1")["groups"].as_array().unwrap().iter().flat_map(|g| g["kinds"].as_array().unwrap()).map(|k| k["left"].as_u64().unwrap()).sum() };
    let before = lefts(&l);
    let all = KINDS.map(|k| k.0);
    l.collects("tower", Some(&all));
    assert_eq!(before - lefts(&l), PLACES.iter().filter(|p| p.2 == 1 && !got.contains(&p.0)).count() as u64);
    l.collects("tower", Some(&all[..3]));
    let left = l.marked();
    assert!(!left.is_empty() && !left.iter().any(|id| PLACES.iter().any(|p| p.0 == *id && (p.2 == 1 || p.1 == 3))), "{left:?}");

    // Each has kinds of its own: in the one only cats, in the other none.
    l.collects("harbour", Some(&["cat"]));
    let c = l.b.page("collect", "choice@1");
    let of = |area: &str| c["areas"].as_array().unwrap().iter().find(|a| a["id"] == area).unwrap()["left"].as_u64().unwrap();
    let there = |area: u16, cat: bool| PLACES.iter().filter(|p| p.2 as u16 == area && (p.1 == 3) == cat && !got.contains(&p.0)).count() as u64;
    assert_eq!((of("tower"), of("harbour"), &c["picks"]), (there(0, false), there(1, true), &json!([{ "area": "tower", "kinds": all[..3] }, { "area": "harbour", "kinds": ["cat"] }])));
    l.collects("harbour", None);

    // What lies within goes with it, or is chosen without it. Only places below are left then: first to the entrance, then below ground.
    l.collects("tower", None);
    assert_eq!(lefts(&l), before, "with none of them it is all of the map again");
    l.collects("tower-sewer", Some(&all[..3]));
    assert_eq!(l.target(), Some((ENTRANCE.0 as f64, ENTRANCE.1 as f64)));
    l.walk();
    l.at.below = true;
    l.tell();
    l.b.host.step(400);
    let id = l.next().unwrap();
    assert!(id >= 23);
    l.walk();
    l.b.key("collect", "collect");
    got.push(id);
    assert_eq!(l.number(), json!([5, 30]));

    l.b.fact("city", "position@1", None);
    l.b.host.step(100);
    assert!(l.led(), "a moment without a position is no matter");
    l.b.host.step(3000);
    assert!(l.arrow().is_none() && l.metres().is_empty() && !l.b.panels().is_empty() && !l.marked().is_empty(), "then there is no arrow, but still what to look for");
    l.tell();
    l.b.host.step(400);
    assert!(l.led());

    let good = l.arrow.iter().filter(|e| **e <= 10.0).count();
    assert!(l.arrow.len() > 100 && l.unled == 0 && good * 100 >= l.arrow.len() * 97, "the arrow is right in {good} of {} moments, missing in {}", l.arrow.len(), l.unled);
    assert!(l.metres_bad as usize * 100 <= l.arrow.len() * 3, "the distance is wrong in {} of {} moments", l.metres_bad, l.arrow.len());
    // Beside a place he sees the map's photo of it, and only those of the places ahead were fetched.
    assert!(l.photo.len() >= 5 && l.photo.iter().filter(|p| !**p).count() <= 1, "{:?}", l.photo);
    let asked = l.b.web.0.lock().unwrap().clone();
    assert!(asked[0].ends_with("files.txt") && asked.len() < 20 && asked.iter().filter(|u| u.ends_with("files.txt")).count() == 1, "{asked:?}");
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
    println!("{}", l.b.host.summary());
    drop(l);

    // Another day: what was collected is still known.
    let p = PLACES.iter().find(|p| p.0 == got[0]).unwrap();
    let mut l = life(&state, Player { x: p.3 as f64 + 2.0, y: p.4 as f64, turn: 200.0, below: false });
    assert_eq!(l.number(), json!([5, 30]));
    l.collects("tower-sewer", None);
    l.tell();
    l.b.host.step(800);
    assert!(l.next().is_some() && !l.marked().iter().any(|m| got.contains(m)), "{:?}", l.marked());

    // Another screen, then back; the player has moved meanwhile, or is lost.
    l.b.open("silver:walking", false);
    l.b.host.step(300);
    assert!(l.b.panels().is_empty() && l.b.marks_on("surface").is_empty(), "asleep, nothing is drawn");
    l.at.x += 60.0; l.at.turn += 120.0;
    l.tell();
    l.b.open("silver:map", true);
    l.b.host.step(300);
    assert!(!l.b.marks_on("surface").is_empty() && l.b.panels().iter().all(|p| p.arrow().is_none()), "on the map there are marks and no arrow");
    l.b.open("silver:map", false);
    l.b.host.step(300);
    l.b.fact("city", "position@1", None);
    l.b.open("silver:walking", true);
    l.b.host.step(20);
    l.b.host.step(2000);
    assert!(l.arrow().is_none(), "lost while asleep");
    l.tell();
    l.b.host.step(400);
    assert!(l.led());
    l.b.screen.game(Game::Covered);
    l.b.host.step(500);
    assert!(l.b.panels().is_empty());
    l.at.turn += 90.0;
    l.tell();
    l.b.screen.game(Game::Front);
    l.b.host.step(300);
    assert!(l.led(), "the arrow is right as soon as the game is back");
}

/// Whoever is new here starts it himself: until then he sees only the key for that, once. Paused, all of it is gone, also after a restart.
#[test]
fn he_starts_and_pauses_it() {
    let state = Folder::new("state-start");
    let begin = || life_not_led(CITY, &state, Player { x: 60.0, y: 60.0, turn: 40.0, below: false }, BEGIN);
    let says = |l: &Life| l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>();
    let leading = |l: &Life| l.b.page("collect", "way@1")["leading"].clone();
    let mut l = begin();
    l.tell();
    l.b.host.step(400);
    assert_eq!((says(&l), l.marked(), leading(&l), l.b.read("led@1")), (vec!["开始指引".to_string()], vec![], json!(false), None));
    l.b.host.step(6000);
    assert!(l.b.panels().is_empty());
    l.b.open("silver:walking", false);
    l.b.host.step(400);
    l.b.open("silver:walking", true);
    l.b.host.step(400);
    assert!(l.b.panels().is_empty(), "once is enough");
    // The other keys do nothing; what the game shows is marked all the same.
    l.b.key("collect", "collect");
    l.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": ["P005"] })));
    l.b.host.step(400);
    assert_eq!(l.are("got"), ["P005"]);
    drop(l);
    // That he has a record by now does not start it.
    let mut l = begin();
    l.tell();
    l.b.host.step(400);
    assert_eq!((says(&l), leading(&l)), (vec!["开始指引".to_string()], json!(false)));
    // The key is called by what the next press does: on a phone it is a button with that name.
    let key = |l: &Life| l.b.host.hub().key_name("collect", "guide").map(String::from);
    assert_eq!(key(&l).as_deref(), Some("开始指引"));
    l.b.key("collect", "guide");
    assert!(l.led() && !l.marked().is_empty() && leading(&l) == true && l.b.read("led@1").is_some());
    assert_eq!(key(&l).as_deref(), Some("暂停指引"));
    l.b.key("collect", "guide");
    assert!(l.b.panels().is_empty() && l.marked().is_empty() && leading(&l) == false && l.b.read("led@1").is_none());
    assert_eq!(key(&l).as_deref(), Some("开始指引"));
    l.b.host.hub().page("collect", "lead", r#"{"on":true}"#).unwrap();
    l.b.host.step(400);
    assert!(l.led());
    for on in [true, false] {
        if !on { l.b.key("collect", "guide"); }
        drop(l);
        l = begin();
        l.tell();
        l.b.host.step(400);
        assert_eq!((l.led(), !l.marked().is_empty(), leading(&l)), (on, on, json!(on)));
    }
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Who was led before there was a start is led on at once.
#[test]
fn who_was_led_before_goes_on() {
    use buoy::store::Store;
    let state = Folder::new("state-led-before");
    let mut s = Store::open(state.0.join("collect/store.bin")).unwrap().0;
    s.set("kinds", Some(br#"{"cat":false}"#)).unwrap();
    s.take().unwrap().write().unwrap();
    let mut l = life_not_led(CITY, &state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false }, BEGIN);
    l.tell();
    l.b.host.step(400);
    assert!(l.led());
}

/// The order that he sees on the page is the one that he is led along, wherever he goes, and after a restart; kinds chosen anew make a new one.
#[test]
fn a_locked_route() {
    let state = Folder::new("state-locked");
    let be = |l: &mut Life, x: f64, y: f64| { (l.at.x, l.at.y) = (x, y); l.tell(); l.b.host.step(600); };
    let page = |l: &mut Life, what: &str, v: Value| { l.b.host.hub().page("collect", what, &v.to_string()).unwrap(); l.tell(); l.b.host.step(600); };
    let way = |l: &Life| { let w = l.b.page("collect", "way@1"); (w["locked"] == true, w["order"].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect::<Vec<_>>()) };
    let signed = |l: &Life| l.b.panels().iter().any(|p| p.images().any(|i| i == "lock.png"));
    let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>();
    let at = Player { x: 60.0, y: 60.0, turn: 0.0, below: false };
    let mut l = life(&state, at);
    be(&mut l, 60.0, 60.0);
    assert!(!way(&l).0 && !signed(&l));
    page(&mut l, "lock", json!({ "on": true, "order": [name(16), name(3), "nowhere", name(8)] }));
    assert_eq!((way(&l), signed(&l)), ((true, ids(&[16, 3, 8])), true));
    assert_eq!(l.b.read("led@1").unwrap()["locked"], json!(true));
    be(&mut l, 151.0, 41.0);
    assert_eq!(way(&l).1, ids(&[16, 3, 8]));
    page(&mut l, "mark", json!({ "id": name(16), "got": true }));
    drop(l);
    let mut l = life(&state, at);
    be(&mut l, 81.0, 139.0);
    assert_eq!(way(&l), (true, ids(&[3, 8])));
    // Taken back on the page it is where it was.
    page(&mut l, "mark", json!({ "id": name(16), "got": false }));
    assert_eq!(way(&l).1, ids(&[16, 3, 8]));
    // Other kinds: anew from here, and locked all the same.
    l.collects("", Some(&["cat"]));
    l.tell(); l.b.host.step(600);
    let (locked, new) = way(&l);
    let mut all = new.clone();
    all.sort();
    assert_eq!((locked, all, new[0].as_str()), (true, ids(&[5, 11, 17, 29]), "P011"));
    drop(l);
    let mut l = life(&state, at);
    be(&mut l, 262.0, 104.0);
    assert_eq!(way(&l), (true, new), "after another restart, elsewhere");
    l.b.key("collect", "lock");
    be(&mut l, 263.0, 104.0);
    assert_eq!((way(&l).0, signed(&l), l.next()), (false, false, Some(17)));
    drop(l);
    let mut l = life(&state, at);
    be(&mut l, 60.0, 60.0);
    assert!(!way(&l).0);
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// What the game shows counts like a key pressed, until the player says no.
#[test]
fn what_the_game_shows() {
    let state = Folder::new("state-shown");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>();
    let show = |l: &mut Life, left: &[u16], taken: &[u16]| { l.b.fact("city", "taken@1", Some(json!({ "left": ids(left), "taken": ids(taken) }))); l.b.host.step(400); };
    // Which ones, in no order: what comes from a file has no time of its own.
    let sorted = |mut all: Vec<String>| { all.sort(); all };
    let (got, ids) = (|l: &Life| sorted(l.are("got")), |n: &[u16]| sorted(ids(n)));
    let mut l = life(&state, at);
    l.tell();
    l.b.host.step(400);
    let first = l.next().unwrap();
    show(&mut l, &[2], &[first, 5]);
    assert_eq!((got(&l), l.number()), (ids(&[first, 5]), json!([2, 30])));
    assert!(l.next().is_some_and(|n| n != first && n != 5), "it leads on by itself");
    // Marked by the player, though the game shows it, before or after: that stays.
    l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P002"]}"#).unwrap();
    show(&mut l, &[2, 3], &[first, 5]);
    assert_eq!(got(&l), ids(&[2, first, 5]));
    l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P007"]}"#).unwrap();
    l.b.host.step(400);
    // One far off whose sign he comes to see, for a while: it was marked by mistake. If he marks it again it stays.
    show(&mut l, &[2, 3, 7], &[first, 5]);
    assert_eq!(got(&l), ids(&[2, 7, first, 5]));
    l.b.host.step(2000);
    assert_eq!((got(&l), l.number()), (ids(&[2, first, 5]), json!([3, 30])));
    let told = |l: &Life| l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).find(|t| t.contains("已放回"));
    assert!(told(&l).is_some_and(|t| t.starts_with("「木箱」还没收集，已放回")), "{:?}", told(&l));
    l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P007"]}"#).unwrap();
    for left in [&[2, 3][..], &[2, 3, 7]] { show(&mut l, left, &[first, 5]); l.b.host.step(4000); }
    assert_eq!(got(&l), ids(&[2, 7, first, 5]));
    l.b.host.hub().page("collect", "mark", &json!({ "id": name(5), "got": false }).to_string()).unwrap();
    show(&mut l, &[3], &[first, 5, 2]);
    assert_eq!(got(&l), ids(&[2, 7, first]));
    drop(l);
    let mut l = life(&state, at);
    show(&mut l, &[3, 7], &[first, 5, 2, 8]);
    assert_eq!(got(&l), ids(&[2, 7, 8, first]));
    // Taken back with the key it stays so, until the game has shown it and shows it no more.
    l.tell();
    l.b.host.step(400);
    let next = l.next().unwrap();
    l.b.key("collect", "collect");
    assert_eq!(got(&l), ids(&[2, 7, 8, first, next]));
    l.b.key("collect", "undo");
    show(&mut l, &[3], &[first, 2, 8, next]);
    assert_eq!(got(&l), ids(&[2, 7, 8, first]));
    show(&mut l, &[3, next], &[first, 2, 8]);
    show(&mut l, &[3], &[first, 2, 8, next]);
    assert_eq!(got(&l), ids(&[2, 7, 8, first, next]));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Who marks all himself: nothing the game shows changes his record, in either way, until he switches it on again.
#[test]
fn who_marks_all_himself() {
    let state = Folder::new("state-himself");
    let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>();
    let show = |l: &mut Life, left: &[u16], taken: &[u16]| { l.b.fact("city", "taken@1", Some(json!({ "left": ids(left), "taken": ids(taken) }))); l.b.host.step(400); };
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    l.tell();
    l.b.host.hub().set_setting("collect", "taken", "false").unwrap();
    l.b.host.step(400);
    let first = l.next().unwrap();
    show(&mut l, &[2], &[first, 5]);
    assert_eq!((l.are("got"), l.next()), (vec![], Some(first)), "neither marked nor led on");
    l.b.key("collect", "collect");
    show(&mut l, &[2], &[5]);
    show(&mut l, &[2, first], &[5]);
    l.b.host.step(4000);
    assert_eq!(l.are("got"), ids(&[first]), "nor put back");
    drop(l);
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    show(&mut l, &[2], &[5]);
    assert_eq!(l.are("got"), ids(&[first]), "also after the next start");
    l.b.host.hub().set_setting("collect", "taken", "true").unwrap();
    l.b.host.step(400);
    let (mut got, mut both) = (l.are("got"), ids(&[first, 5]));
    (got.sort(), both.sort());
    assert_eq!(got, both, "and marked again by what the game shows");
}

/// Fault 20: a chest that was never opened was marked. Its sign brings it back, but not the sign that has yet to go.
#[test]
fn what_was_marked_by_mistake() {
    let state = Folder::new("state-mistake");
    let show = |l: &mut Life, left: &[u16], taken: &[u16]| { let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>(); l.b.fact("city", "taken@1", Some(json!({ "left": ids(left), "taken": ids(taken) }))); l.b.host.step(300); };
    let got = |l: &Life| l.are("got");
    let go = |l: &mut Life, x: f64, y: f64| { (l.at.x, l.at.y) = (x, y); l.tell(); l.b.host.step(400); };
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    go(&mut l, 38.0, 34.0);
    assert_eq!(l.next(), Some(1));
    // The game is quicker than his key.
    show(&mut l, &[2], &[1]);
    l.b.key("collect", "collect");
    assert_eq!(got(&l), [name(1)]);
    // Marked where he stands. Its sign goes only later, and is seen again for a moment.
    go(&mut l, 92.0, 28.0);
    l.b.key("collect", "collect");
    assert_eq!(got(&l), [name(1), name(2)]);
    for left in [&[2][..], &[], &[2]] { show(&mut l, left, &[1]); l.b.host.step(5000); }
    assert_eq!(got(&l), [name(1), name(2)]);
    // He walks away and comes back, and there it is, now or after the program has been closed.
    for again in [false, true] {
        if again { l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P007"]}"#).unwrap(); l.b.host.step(400); drop(l); l = life(&state, Player { x: 26.0, y: 100.0, turn: 0.0, below: false }); }
        let (id, near) = if again { (7, (26.0, 110.0)) } else { (2, (80.0, 28.0)) };
        go(&mut l, 180.0, 77.0);
        show(&mut l, &[], &[1]);
        go(&mut l, near.0, near.1);
        show(&mut l, &[id], &[1]);
        assert!(got(&l).contains(&name(id)));
        l.b.host.step(2500);
        assert!(!got(&l).contains(&name(id)), "{id}");
        // Taken at last, that counts.
        show(&mut l, &[], &[1, id]);
        assert!(got(&l).contains(&name(id)), "{id}");
    }
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// He wants to go through an area once more: what he has there is to be collected again, also where the game shows it as taken, and what he has
/// elsewhere stays his. One press takes it back.
#[test]
fn an_area_is_collected_anew() {
    let state = Folder::new("state-anew");
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    let page = |l: &mut Life, id: &str, v: Value| { l.b.host.hub().page("collect", id, &v.to_string()).unwrap(); l.b.host.step(400); };
    let harbour = json!({ "area": "harbour", "kinds": KINDS.iter().map(|k| k.0).collect::<Vec<_>>() });
    l.enters("1", 4);
    page(&mut l, "mark", json!({ "id": "P001", "got": true }));
    page(&mut l, "bulk", harbour.clone());
    assert_eq!(l.are("got").len(), 11);
    page(&mut l, "clear", harbour);
    assert_eq!((l.are("got"), l.are("left").len()), (vec!["P001".to_string()], 10));
    l.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": ["P013", "P014"] })));
    l.b.host.step(400);
    assert_eq!(l.are("got"), ["P001"], "the game shows two of them as taken, and he goes there all the same");
    page(&mut l, "bulk-undo", json!({}));
    assert_eq!((l.are("got").len(), l.are("left").len()), (11, 0));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// A region and the country around it have one record: what he marks in the one is emptied with the other, and several at once come back with one press.
#[test]
fn a_region_and_its_country_have_one_record() {
    let state = Folder::new("state-region");
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    let page = |l: &mut Life, id: &str, mut v: Value| { v["kinds"] = KINDS.iter().map(|k| k.0).collect(); l.b.host.hub().page("collect", id, &v.to_string()).unwrap(); l.b.host.step(400); };
    l.enters("1", 4);
    page(&mut l, "bulk", json!({ "area": "tower-sewer" }));
    assert_eq!(l.are("got").len(), 8);
    page(&mut l, "clear", json!({ "area": "tower" }));
    assert_eq!((l.are("got").len(), l.are("left").len()), (0, 8));
    page(&mut l, "bulk", json!({ "areas": ["tower-sewer", "harbour"] }));
    assert_eq!((l.are("got").len(), l.are("left").len()), (18, 0));
    page(&mut l, "bulk-undo", json!({}));
    assert_eq!((l.are("got").len(), l.are("left").len()), (0, 8));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// He collects in an area that the map then divides: he collects in all of its parts, and can take each of them away.
#[test]
fn an_area_that_is_several_now_stays_chosen() {
    let state = Folder::new("state-divided");
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    l.collects("harbour", Some(&["cat"]));
    let mut f: Value = serde_json::from_slice(&l.b.host.hub().slots["city"].store.get("places.json").unwrap()).unwrap();
    f["areas"][1] = json!({ "id": "quay", "name": "码头", "was": ["harbour"] });
    f["areas"].as_array_mut().unwrap().push(json!({ "id": "docks", "name": "船坞", "was": ["harbour"] }));
    let mut n = 0;
    for p in f["places"].as_array_mut().unwrap().iter_mut().filter(|p| p["area"] == "harbour") { p["area"] = ["quay", "docks"][n % 2].into(); n += 1; }
    l.b.host.hub().slots.get_mut("city").unwrap().store.set("places.json", Some(f.to_string().as_bytes())).unwrap();
    l.b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "2" })));
    l.b.host.step(400);
    let picks = |l: &Life| l.b.page("collect", "choice@1")["picks"].clone();
    assert_eq!(picks(&l), json!([{ "area": "quay", "kinds": ["cat"] }, { "area": "docks", "kinds": ["cat"] }]));
    l.collects("quay", None);
    assert_eq!(picks(&l), json!([{ "area": "docks", "kinds": ["cat"] }]));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// He marks a whole area, and then he plays with his other account: there nothing of it is taken back, and with the first one it still can be.
#[test]
fn a_bulk_mark_is_undone_only_for_the_account_that_has_it() {
    let state = Folder::new("state-bulk-accounts");
    let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
    let page = |l: &mut Life, id: &str, v: Value| { l.b.host.hub().page("collect", id, &v.to_string()).unwrap(); l.b.host.step(400); };
    l.enters("1", 4);
    l.enters("2", 2);
    page(&mut l, "mark", json!({ "id": "P013", "got": true }));
    l.enters("1", 2);
    page(&mut l, "bulk", json!({ "area": "harbour", "kinds": KINDS.iter().map(|k| k.0).collect::<Vec<_>>() }));
    assert_eq!(l.are("got").len(), 10);
    l.enters("2", 2);
    page(&mut l, "bulk-undo", json!({}));
    assert_eq!(l.are("got"), ["P013"]);
    l.enters("1", 2);
    // He has just come back into the world: it is done as soon as he is known.
    l.b.host.hub().plays("");
    page(&mut l, "bulk-undo", json!({}));
    assert_eq!(l.are("got").len(), 10);
    l.enters("1", 2);
    assert!(l.are("got").is_empty());
    l.enters("2", 2);
    assert_eq!(l.are("got"), ["P013"]);
}

/// The game counts all of the harbour as his, and then he plays with his other account, which has taken one thing elsewhere: nothing of the first one's
/// goes to it, also not what is said while the game's plugin has not yet noticed the change.
#[test]
fn what_the_game_shows_of_one_account_marks_nothing_for_another() {
    let state = Folder::new("state-shown-accounts");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let mut l = life_in(&counting(), &state, at);
    l.enters("1", 4);
    l.shows(&[("harbour", 10, 10)], &[1]);
    assert_eq!(l.are("got").len(), 11);
    l.enters("2", 2);
    l.shows(&[("harbour", 10, 10)], &[1, 2]);
    assert!(l.are("got").is_empty(), "{:?}", l.are("got"));
    for fact in ["count@1", "taken@1"] { l.b.fact("city", fact, None); }
    l.shows(&[("tower-sewer", 2, 8)], &[3]);
    assert_eq!(l.are("got"), ["P003"]);
    let page = l.b.page("collect", "choice@1");
    let differs: Vec<(&str, &Value)> = page["areas"].as_array().unwrap().iter().filter(|a| !a["differs"].is_null()).map(|a| (a["id"].as_str().unwrap(), &a["differs"][0]["game"])).collect();
    assert_eq!(differs, [("tower-sewer", &json!(2))], "his record is compared with his own count");
    drop(l);
    let mut l = life_in(&counting(), &state, at);
    l.shows(&[("tower-sewer", 2, 8)], &[3]);
    l.enters("2", 2);
    assert_eq!(l.are("got"), ["P003"]);
    l.enters("1", 2);
    assert_eq!(l.are("got").len(), 11);
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// The game's plugin says at its start what it had counted the last time. Until his number is read another may play, and then it is not his.
#[test]
fn what_was_counted_before_waits_until_he_is_known() {
    let state = Folder::new("state-count-waits");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let mut l = life_in(&counting(), &state, at);
    l.enters("1", 4);
    drop(l);
    // Today it is another one.
    let mut l = life_in(&counting(), &state, at);
    l.shows(&[("harbour", 10, 10)], &[]);
    l.enters("2", 2);
    assert!(l.are("got").is_empty(), "{:?}", l.are("got"));
    l.enters("1", 2);
    drop(l);
    // And today it is he.
    let mut l = life_in(&counting(), &state, at);
    l.shows(&[("harbour", 10, 10)], &[]);
    assert!(l.are("got").is_empty());
    l.enters("1", 1);
    assert!(l.are("got").is_empty(), "read once he may still be another one");
    l.b.host.hub().plays("1");
    l.b.host.step(400);
    assert_eq!(l.are("got").len(), 10);
}

/// What grows again is a number of its own on the map, and is not added to the one of the first page either.
#[test]
fn what_grows_again_is_counted_apart() {
    let state = Folder::new("state-again");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let mut f: Value = serde_json::from_slice(&l.b.host.hub().slots["city"].store.get("places.json").unwrap()).unwrap();
    f["kinds"].as_array_mut().unwrap().push(json!({ "id": "flower", "name": "花", "group": "采集", "image": "", "again": true }));
    f["places"].as_array_mut().unwrap().push(json!({ "id": "F1", "kind": "flower", "area": "tower", "chart": "surface", "x": 60, "y": 45, "name": "花", "at": "路边" }));
    l.b.host.hub().slots.get_mut("city").unwrap().store.set("places.json", Some(f.to_string().as_bytes())).unwrap();
    l.b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "2" })));
    l.tell();
    l.b.host.step(400);
    let home = |l: &Life| { let h = l.b.page("collect", "home@1"); (h["number"].clone(), h["note"].clone()) };
    assert_eq!(home(&l), (json!(30), json!("待收集")));
    l.choose("flower", true);
    assert_eq!(home(&l), (json!(30), json!("待收集")));
    for k in KINDS { l.choose(k.0, false); }
    assert_eq!(home(&l), (json!(1), json!("已刷新")));
}

/// A flower grows again in 72 seconds, as the map says. Nobody rewrites the record for that, and all that he sees follows the time.
#[test]
fn what_grows_again_comes_back_in_its_time() {
    const GROWS: u64 = 72_000;
    let state = Folder::new("state-grows");
    let begin = |from: u64| {
        let mut l = life_from(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false }, from);
        let mut f: Value = serde_json::from_slice(&l.b.host.hub().slots["city"].store.get("places.json").unwrap()).unwrap();
        f["kinds"].as_array_mut().unwrap().push(json!({ "id": "flower", "name": "花", "group": "采集", "image": "", "again": true, "every": 0.02 }));
        for (id, x) in [("F1", 60), ("F2", 90)] { f["places"].as_array_mut().unwrap().push(json!({ "id": id, "kind": "flower", "area": "tower", "chart": "surface", "x": x, "y": 45 })); }
        l.b.host.hub().slots.get_mut("city").unwrap().store.set("places.json", Some(f.to_string().as_bytes())).unwrap();
        l.b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "2" })));
        l.b.host.step(200);
        l.choose("flower", true);
        for k in KINDS { l.choose(k.0, false); }
        l.tell();
        l.b.host.step(400);
        l
    };
    let there = |l: &Life| { let mut all: Vec<f64> = l.b.marks_on("surface").iter().map(|m| m.x).collect(); all.sort_by(f64::total_cmp); all };
    let until = |l: &Life| l.b.page("collect", "map@1")["until"].clone();
    let page = |l: &mut Life, what: &str, v: Value| { l.b.host.hub().page("collect", what, &v.to_string()).unwrap(); l.b.host.step(200); };
    let last = |l: &Life, id: &str| l.b.host.hub().records.all()["places"][id].as_array().unwrap().last().unwrap().clone();

    let mut l = begin(BEGIN);
    // A record from before times were kept: nobody knows when, so it is there.
    page(&mut l, "import", json!({ "collectedIds": ["F1", "P001"] }));
    assert_eq!((there(&l), last(&l, "F1")[1].clone()), (vec![60.0, 90.0], json!(0)));
    let at = l.b.host.hub().now;
    l.b.key("collect", "collect");
    assert_eq!((there(&l), last(&l, "F1"), until(&l)), (vec![90.0], json!(["got", at, "player"]), json!({ "F1": at + GROWS })), "taken anew, at another time");
    let choice = l.b.page("collect", "choice@1");
    assert_eq!((&choice["number"], &choice["groups"][2]["name"]), (&json!([1, 30]), &json!("0.02 小时")));
    assert_eq!(l.b.page("collect", "home@1"), json!({ "number": 1, "note": "已刷新" }));
    let out: Value = serde_json::from_slice(&l.b.host.hub().file("collect", "progress.json").unwrap().read().unwrap()).unwrap();
    assert_eq!(out, json!({ "P001": true }), "it is no progress to take along");
    l.b.host.step(GROWS - 2000);
    assert_eq!(there(&l), [90.0]);
    l.b.host.step(2000);
    assert_eq!((there(&l), until(&l), last(&l, "F1")[1].clone()), (vec![60.0, 90.0], Value::Null, json!(at)), "it is a goal again by itself");
    // On the page he takes it once more, and then it has grown earlier than anybody thought.
    page(&mut l, "mark", json!({ "id": "F1", "got": true }));
    assert_eq!(there(&l), [90.0]);
    page(&mut l, "mark", json!({ "id": "F1", "got": false }));
    assert_eq!(there(&l), [60.0, 90.0]);
    page(&mut l, "mark", json!({ "id": "F1", "got": true }));
    let at = last(&l, "F1")[1].as_u64().unwrap();
    // The game goes on saying what was taken since it began: that is not said anew when it has grown again.
    l.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": ["F1", "F2"] })));
    l.b.host.step(400);
    assert!(there(&l).is_empty());
    l.b.host.step(GROWS);
    l.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": ["F1", "F2", "P002"] })));
    l.b.host.step(400);
    assert_eq!(there(&l), [60.0, 90.0]);
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
    drop(l);
    // The clock of this PC is another one now: a little earlier it is still gone, and who had a clock years ahead does not wait for years.
    assert_eq!(there(&begin(at + 1000)), [] as [f64; 0]);
    assert_eq!(there(&begin(at - 5000)), [] as [f64; 0]);
    assert_eq!(there(&begin(at - 1_000_000_000)), [60.0, 90.0]);
    assert_eq!(there(&begin(at + GROWS + 5000)), [60.0, 90.0]);
}

/// A kind that came with a newer map and that few want: who has everything still has everything, until he switches it on.
#[test]
fn a_kind_that_is_kept_aside() {
    let state = Folder::new("state-aside");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let mut f: Value = serde_json::from_slice(&l.b.host.hub().slots["city"].store.get("places.json").unwrap()).unwrap();
    f["kinds"].as_array_mut().unwrap().push(json!({ "id": "rumour", "name": "流言", "group": "收藏", "image": "", "aside": true }));
    f["places"].as_array_mut().unwrap().push(json!({ "id": "R1", "kind": "rumour", "area": "tower", "chart": "surface", "x": 60, "y": 45, "name": "招聘启事", "at": "流言", "within": 12 }));
    l.b.host.hub().slots.get_mut("city").unwrap().store.set("places.json", Some(f.to_string().as_bytes())).unwrap();
    l.b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "2" })));
    l.tell();
    l.b.host.step(400);
    let tower = |l: &Life| { let a = l.b.page("collect", "choice@1")["areas"][0].clone(); (a["all"].clone(), a["left"].clone()) };
    let texts = |l: &Life| l.b.panels().iter().flat_map(|p| p.texts().map(str::to_string).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!((l.number(), tower(&l), l.b.page("collect", "home@1")["number"].clone()), (json!([0, 30]), (json!(12), json!(12)), json!(30)));
    for k in KINDS { l.choose(k.0, false); }
    l.choose("rumour", true);
    assert_eq!((l.number(), tower(&l), l.b.page("collect", "home@1")["number"].clone()), (json!([0, 31]), (json!(13), json!(1)), json!(1)));
    assert!(texts(&l).contains(&"约 15 米".to_string()) && texts(&l).contains(&"招聘启事".to_string()) && l.arrow().is_some(), "{:?}", texts(&l));
    // Now it may be anywhere around him.
    l.at.y = 55.0;
    l.tell();
    l.b.host.step(400);
    assert!(texts(&l).iter().any(|t| t.contains("就在附近")) && l.arrow().is_none(), "{:?}", texts(&l));
    l.b.key("collect", "collect");
    assert_eq!(l.number(), json!([1, 31]));
    l.choose("rumour", false);
    assert_eq!(l.number(), json!([0, 30]));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Out into a file and in again, as the map's own page writes and reads it.
#[test]
fn progress_as_a_file() {
    let (one, two) = (Folder::new("state-out"), Folder::new("state-in"));
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let said = |l: &mut Life, text: &str| { l.b.host.hub().page("collect", "import", text).unwrap(); l.b.host.step(200); l.b.host.hub().slots.get_mut("collect").unwrap().pages.remove("said@1").map(|p| serde_json::from_str::<Value>(&p).unwrap()["text"].as_str().unwrap().to_string()).unwrap() };
    let file = |l: &Life| -> Option<String> { let name = l.b.page("collect", "choice@1")["export"].as_str()?.to_string(); Some(String::from_utf8(l.b.host.hub().file("collect", &name).ok()?.read().unwrap()).unwrap()) };
    let has = |l: &mut Life, progress: Value| {
        { let mut hub = l.b.host.hub(); let slot = hub.slots.get_mut("city").unwrap(); let mut f: Value = serde_json::from_slice(&slot.store.get("places.json").unwrap()).unwrap(); f["progress"] = progress; slot.store.set("places.json", Some(f.to_string().as_bytes())).unwrap(); }
        l.b.fact("city", "places@1", Some(json!({ "file": "places.json", "version": "2" })));
        l.b.host.step(200);
    };
    let numbers = json!({ "head": { "__scheme": "v1" }, "same": { "P091": "P002" } });

    let mut l = life(&one, at);
    has(&mut l, numbers.clone());
    assert_eq!(file(&l), None, "nothing is collected yet");
    // Another way to number them, none at all, another game, another file: nothing of it is taken.
    for bad in [r#"{"__scheme":"v2","P001":true}"#, r#"{"P001":true}"#, r#"{"__scheme":"v1","1":true,"2":true,"P001":true}"#, r#"{"__scheme":"v1"}"#, "[1]", "no"] { assert_eq!(said(&mut l, bad), "这不是这个游戏的收集进度", "{bad}"); }
    assert_eq!(l.number(), json!([0, 30]));
    // One of them has two ids there, one is not on our map, and what is not collected there may well be here.
    assert_eq!(said(&mut l, "\u{feff}{\"P001\":true,\"P003\":false,\"P004\":true,\"P091\":true,\"XX99\":true,\"__notes\":{\"P004\":\"n\"},\"__scheme\":\"v1\"}"), "已导入 3 处");
    assert_eq!(said(&mut l, r#"{"__scheme":"v1","P001":false,"P004":true}"#), "没有新的，都已收集过");
    assert_eq!(l.number(), json!([3, 30]));
    let out = file(&l).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), json!({ "__scheme": "v1", "P001": true, "P002": true, "P004": true, "P091": true, "XX99": true }));


    let mut l = life(&two, at);
    has(&mut l, numbers);
    assert_eq!(said(&mut l, &out), "已导入 3 处");
    assert_eq!((l.number(), file(&l).unwrap()), (json!([3, 30]), out));
}

/// Until 0.3.14 the plugin kept the record itself. All of that comes over once, also what an older program adds later, and stays there too.
#[test]
fn the_record_as_it_was_kept_before() {
    use buoy::store::Store;
    let state = Folder::new("state-before");
    let file = state.0.join("collect/store.bin");
    let old = |all: &[(&str, Value)]| { let mut s = Store::open(file.clone()).unwrap().0; for (k, v) in all { s.set(k, Some(v.to_string().as_bytes())).unwrap(); } s.take().unwrap().write().unwrap(); };
    old(&[("got", json!(["P002", "XX99", "P001"])), ("when", json!({ "P001": BEGIN - 5 })), ("later", json!(["P003"])), ("doubt", json!(["P004"])), ("returned", json!(["P005", "P002"]))]);
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let mut l = life(&state, at);
    l.b.host.step(400);
    let all = l.b.host.hub().records.all()["places"].clone();
    assert_eq!(all, json!({ "P001": [["got", BEGIN - 5, "before"]], "P002": [["left", 0, "game"], ["got", 0, "before"]], "P003": [["later", 0, "before"]], "P004": [["left", 0, "player"]], "P005": [["left", 0, "game"]], "XX99": [["got", 0, "before"]] }));
    assert_eq!(l.number(), json!([2, 30]));
    // The game's sign does not count against his word, as before.
    l.b.fact("city", "taken@1", Some(json!({ "left": [], "taken": ["P004", "P006"] })));
    l.b.host.step(400);
    assert_eq!(l.are("got"), ["P002", "XX99", "P001", "P006"]);
    drop(l);
    assert!(state.0.join("me/record/a1.json").is_file());
    // He takes one back; then an older program adds one. The one stays away and the other comes.
    let mut l = life(&state, at);
    l.b.host.hub().page("collect", "mark", r#"{"id":"P001","got":false}"#).unwrap();
    l.b.host.step(400);
    drop(l);
    old(&[("got", json!(["P002", "XX99", "P001", "P009"]))]);
    let l = life(&state, at);
    assert_eq!(l.are("got"), ["P002", "P009", "XX99", "P006"]);
}

/// The host's record cannot be written for a while. The plugin does not say then that it is there, so it comes over at the next start.
#[test]
fn nothing_counts_as_taken_over_that_is_not_on_the_disk() {
    use buoy::store::Store;
    let state = Folder::new("state-unwritten");
    let file = state.0.join("collect/store.bin");
    let says = || Store::open(file.clone()).unwrap().0.get("taken-over").is_some();
    let mut s = Store::open(file.clone()).unwrap().0;
    s.set("got", Some(br#"["P001"]"#)).unwrap();
    s.take().unwrap().write().unwrap();
    // In the place of the new file.
    let stands = state.0.join("me/record/a1.new");
    std::fs::create_dir_all(&stands).unwrap();
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let mut l = life(&state, at);
    l.b.host.step(5000);
    assert!(l.are("got") == ["P001"] && !says());
    drop(l);
    assert!(!says());
    std::fs::remove_dir(&stands).unwrap();
    let mut l = life(&state, at);
    l.b.host.step(5000);
    assert!(says());
    drop(l);
    assert_eq!(life(&state, at).are("got"), ["P001"]);
}

/// Real ones, by copies: BUOY_RECORDS names store.bin files, parted by `;`. Without it nothing is tested.
#[test]
fn real_records_of_older_programs() {
    use buoy::store::Store;
    use std::collections::BTreeSet;
    let Ok(all) = std::env::var("BUOY_RECORDS") else { return println!("no records given") };
    for (n, file) in all.split(';').enumerate() {
        let state = Folder::new(&format!("state-real-{n}"));
        std::fs::create_dir_all(state.0.join("collect")).unwrap();
        std::fs::copy(file, state.0.join("collect/store.bin")).unwrap();
        let old = Store::open(state.0.join("collect/store.bin")).unwrap().0;
        let list = |k: &str| -> BTreeSet<String> { old.get(k).map_or(Default::default(), |b| serde_json::from_slice(b).unwrap()) };
        let when: std::collections::BTreeMap<String, u64> = old.get("when").map_or(Default::default(), |b| serde_json::from_slice(b).unwrap());
        let mut l = life(&state, Player { x: 38.0, y: 34.0, turn: 0.0, below: false });
        l.b.host.step(400);
        assert_eq!(l.are("got").into_iter().collect::<BTreeSet<_>>(), list("got"), "{file}");
        assert!(list("later").difference(&list("got")).all(|i| l.are("later").contains(i)), "{file}");
        let now = l.b.host.hub().records.all()["places"].clone();
        assert!(when.iter().filter(|w| list("got").contains(w.0)).all(|(i, t)| now[i].as_array().unwrap().last().unwrap()[1] == *t), "{file}");
        println!("{n}: {} collected, {} of them with a time, {} put off", list("got").len(), when.len(), list("later").len());
    }
}

/// It is added to what is known, and nothing in it is lost, not even what the map does not know. One of them can be taken back.
#[test]
fn progress_of_another_program() {
    let state = Folder::new("state-progress");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let first = r#"{"collectedIds":["P002","XX99","P001"],"laterIds":["P003"],"other":1}"#;
    let stored = |l: &Life, state: &str| json!(l.are(state));
    let import = |l: &mut Life, text: &str| { l.b.host.hub().page("collect", "import", text).unwrap(); l.b.host.step(200); };
    let mut l = life(&state, at);
    l.b.host.step(200);
    import(&mut l, first);
    l.tell();
    l.b.host.step(400);
    assert_eq!((l.number(), stored(&l, "got"), stored(&l, "later")), (json!([2, 30]), json!(["P001", "P002", "XX99"]), json!(["P003"])));
    assert!(!l.marked().iter().any(|id| [1, 2, 3].contains(id)), "{:?}", l.marked());
    l.walk();
    let id = l.next().unwrap();
    l.b.key("collect", "collect");
    drop(l);

    // The same file again changes nothing.
    let mut l = life(&state, at);
    l.b.host.step(200);
    import(&mut l, first);
    assert_eq!((l.number(), stored(&l, "got")), (json!([3, 30]), json!(["P001", "P002", "XX99", name(id)])));

    // A newer one adds only what is new.
    import(&mut l, r#"{"collectedIds":["P001","P012"]}"#);
    assert_eq!((l.number(), stored(&l, "got")), (json!([4, 30]), json!(["P001", "P002", "P012", "XX99", name(id)])));

    let recent = |l: &Life| l.b.page("collect", "choice@1")["recent"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["at"].as_u64().unwrap() > BEGIN)).collect::<Vec<_>>();
    assert_eq!(recent(&l), [("P012".to_string(), false), (name(id), true), ("P002".into(), false), ("P001".into(), false)]);
    l.b.host.hub().page("collect", "mark", &json!({ "id": name(id), "got": false }).to_string()).unwrap();
    l.b.host.step(200);
    assert_eq!((l.number(), recent(&l).len()), (json!([3, 30]), 3));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

#[test]
fn the_opened_map_shows_all_that_is_left_there() {
    let state = Folder::new("state-collect-map");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let map = |chart: &str, x: f64, wide: f64| Some(json!({ "chart": chart, "x": x, "y": 110.0, "wide": wide, "high": wide }));
    let harbour = |l: &Life| l.marked().iter().filter(|m| (13..=22).contains(*m)).count();
    // Also before he was ever found.
    l.b.fact("city", "map@1", map("surface", 320.0, 220.0));
    l.b.host.step(200);
    assert_eq!(harbour(&l), 0, "only while the map is open");
    l.b.open("city:map", true);
    l.b.host.step(200);
    assert_eq!((harbour(&l), l.marked().len()), (10, 10));
    // Another map, and then one so far away that all lie in a few spots.
    l.b.fact("city", "map@1", map("tower-sewer", 110.0, 220.0));
    l.b.host.step(200);
    assert_eq!(l.marked().iter().filter(|m| **m >= 23).count(), 8);
    assert_eq!(harbour(&l), 0);
    l.b.fact("city", "map@1", map("surface", 200.0, 4000.0));
    l.b.host.step(200);
    assert!((4..15).contains(&l.marked().len()), "{:?}", l.marked());
    // What is switched off is not shown.
    l.b.fact("city", "map@1", map("surface", 320.0, 220.0));
    l.choose("chest_wood", false);
    assert_eq!(harbour(&l), PLACES.iter().filter(|p| p.2 == 1 && p.1 != 1).count());
    // On his way he is led by the route alone.
    l.b.open("city:map", false);
    l.b.host.step(200);
    assert!(l.marked().is_empty());
}

/// Two rows of the surface are known, the upper one of cells of 10 m; the key takes the cover away and brings it back.
#[test]
fn unknown_ground_is_covered_on_the_opened_map() {
    let state = Folder::new("state-veil");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let known = |b: &str| Some(json!({ "chart": "surface", "x": 0.0, "y": 0.0, "cell": 10.0, "wide": 48, "bits": b.to_string() + &"A".repeat(192 - b.len()), "kinds": [] }));
    let covered = |l: &Life| l.b.host.hub().scene().marks.iter().filter_map(|m| m.2.veil.as_ref()).map(|v| v.cells.iter().filter(|c| **c > 0).count()).sum::<usize>();
    l.b.fact("city", "known@1", known(""));
    l.b.host.step(200);
    assert_eq!(covered(&l), 0, "only while the map is open");
    l.b.open("city:map", true);
    l.b.host.step(200);
    // 44 x 22 cells of areas, and three more for the streets around them, but for the corner.
    assert_eq!(covered(&l), 47 * 24 - 3);
    l.b.fact("city", "known@1", known("////////"));
    l.b.host.step(200);
    assert_eq!(covered(&l), 47 * 23 - 3);
    l.b.key("collect", "veil");
    l.b.host.step(200);
    assert_eq!(covered(&l), 0);
    drop(l);
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.b.fact("city", "known@1", known(""));
    l.b.open("city:map", true);
    l.b.host.step(200);
    assert_eq!(covered(&l), 0, "as he left it");
    l.b.key("collect", "veil");
    l.b.host.step(200);
    assert_eq!(covered(&l), 47 * 24 - 3);
}

/// What the page draws its map from, and what the player does there.
#[test]
fn the_map_of_the_page() {
    let state = Folder::new("state-map");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell();
    l.b.open("city:map", true);
    l.b.host.step(600);
    let map = |l: &Life| l.b.page("collect", "map@1");
    let tell = |l: &mut Life, what: &str, v: Value| { l.b.host.hub().page("collect", what, &v.to_string()).unwrap(); l.b.host.step(200); };
    assert_eq!(map(&l), json!({ "file": "places.json", "version": "1", "got": "AAAAAA==", "ground": null, "veil": true }));
    assert!(l.marked().contains(&9) && l.marked().contains(&1), "{:?}", l.marked());
    // The ninth of the places, and the first.
    for id in [name(9), name(1)] { tell(&mut l, "mark", json!({ "id": id, "got": true })); }
    assert_eq!((&map(&l)["got"], l.number()), (&json!("gIAAAA=="), json!([2, 30])));
    tell(&mut l, "mark", json!({ "id": name(9), "got": true }));
    tell(&mut l, "mark", json!({ "id": name(1), "got": false }));
    tell(&mut l, "mark", json!({ "id": "nowhere", "got": true }));
    assert_eq!((&map(&l)["got"], l.number(), l.marked().contains(&9), l.marked().contains(&1)), (&json!("AIAAAA=="), json!([1, 30]), false, true));
    let known = json!({ "chart": "surface", "x": 0.0, "y": 0.0, "cell": 10.0, "wide": 8, "bits": "gA==", "kinds": [] });
    l.b.fact("city", "known@1", Some(known.clone()));
    tell(&mut l, "veil", json!({ "on": false }));
    assert_eq!((&map(&l)["ground"], &map(&l)["veil"]), (&known, &json!(false)));
}

/// All letters of the harbour are marked, and the game counts one less: he goes to them once more, and the record stays as it is.
#[test]
fn once_more_to_what_is_marked() {
    let state = Folder::new("state-round");
    let at = Player { x: 335.0, y: 80.0, turn: 0.0, below: false };
    let page = |l: &mut Life, what: &str, v: Value| { l.b.host.hub().page("collect", what, &v.to_string()).unwrap(); l.b.host.step(200); };
    let round = |l: &Life| l.b.page("collect", "way@1")["round"].clone();
    let record = |l: &Life| l.b.host.hub().records.all()["places"].clone();
    let letters = json!({ "kind": "letter", "area": "harbour" });
    let left = |n: u32| json!({ "kind": "letter", "area": "harbour", "left": n });

    let mut l = life(&state, at);
    l.tell();
    for i in [15, 21] { page(&mut l, "mark", json!({ "id": name(i), "got": true })); }
    let (was, map) = (record(&l), l.b.page("collect", "map@1")["got"].clone());
    page(&mut l, "round", letters.clone());
    let there = |l: &Life| { let mut all = l.marked(); all.sort(); all };
    assert_eq!((there(&l), l.next(), round(&l), l.number()), (vec![15, 21], Some(15), left(2), json!([2, 30])));
    assert_ne!(l.b.page("collect", "map@1")["got"], map, "the map shows where he still has to go");
    // His key is for this round only, and taken back it is one place more to go to, not one less in the record.
    l.b.key("collect", "collect");
    assert_eq!((there(&l), round(&l)), (vec![21], left(1)));
    l.b.key("collect", "undo");
    assert_eq!((there(&l), round(&l)), (vec![15, 21], left(2)));
    l.b.key("collect", "later");
    assert_eq!((l.next(), record(&l)), (Some(21), was.clone()), "put off, not given back");
    drop(l);

    // It goes on where he was. The last one ends it, and that can be taken back too.
    let mut l = life(&state, at);
    l.tell();
    l.b.host.step(400);
    assert_eq!((there(&l), round(&l)), (vec![15, 21], left(2)));
    page(&mut l, "mark", json!({ "id": name(21), "got": true }));
    l.b.key("collect", "collect");
    assert_eq!((round(&l), l.number(), record(&l)), (Value::Null, json!([2, 30]), was.clone()));
    assert!(there(&l).len() > 2 && !there(&l).contains(&15), "{:?}", l.marked());
    l.b.key("collect", "undo");
    assert_eq!((there(&l), round(&l), record(&l)), (vec![15], left(1), was.clone()));

    // The game shows the sign of one: that is the one that he lacks.
    l.b.fact("city", "taken@1", Some(json!({ "left": ["P015"], "taken": [] })));
    l.b.host.step(4000);
    assert_eq!((l.number(), round(&l), l.next()), (json!([1, 30]), left(1), Some(15)));
    page(&mut l, "round", json!({ "kind": "" }));
    assert_eq!((round(&l), l.number()), (Value::Null, json!([1, 30])));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Several maps of one game: one more is brought, used, changed and dropped, and what is collected stays with the place itself.
#[test]
fn maps_of_the_players_own() {
    let state = Folder::new("state-maps");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let tell = |l: &mut Life, what: &str, v: Value| { l.b.host.hub().page("collect", what, &v.to_string()).unwrap(); l.b.host.step(400); };
    let map = |l: &mut Life, v: Value| { let r = l.b.host.hub().map(&v); l.b.host.step(2500); r };
    let maps = |l: &Life| l.b.host.hub().maps.all();
    // He is led to a place that the short map does not have.
    l.tell(); l.b.host.step(600);
    tell(&mut l, "go", json!({ "id": name(22) }));
    l.tell(); l.b.host.step(600);
    assert_eq!(l.b.page("collect", "way@1")["order"][0], json!(name(22)));
    tell(&mut l, "mark", json!({ "id": name(9), "got": true }));
    assert_eq!((maps(&l)["maps"].as_array().unwrap().len(), &maps(&l)["now"], &maps(&l)["maps"][1]["number"]), (2, &json!(""), &json!(30)));
    // The ninth place, half a metre beside where the first map has it, and one that only this one knows.
    let own = json!({ "map": { "name": "屋顶", "by": "阿离" }, "places": [{ "id": "a", "kind": "chest_wood", "x": 137.5, "y": 146.0 }, { "id": "b", "kind": "木箱", "x": 60.0, "y": 20.0 }] });
    let id = map(&mut l, json!({ "what": "bring", "value": own.to_string() })).unwrap();
    let m = maps(&l);
    assert_eq!((m["maps"].as_array().unwrap().len(), &m["now"], &m["maps"][2]["name"], &m["maps"][2]["by"], &m["maps"][2]["number"], &m["maps"][2]["same"]), (3, &json!(id), &json!("屋顶"), &json!("阿离"), &json!(2), &json!(1)));
    assert_eq!(l.number(), json!([1, 2]), "the ninth is collected on this one too");
    // What is collected here counts on the first one as well, if it is there.
    map(&mut l, json!({ "what": "take", "id": "" })).unwrap();
    assert_eq!(l.number(), json!([1, 30]));
    // Something that is no map says so, and leaves all as it was.
    assert!(map(&mut l, json!({ "what": "bring", "value": "{}" })).is_err());
    assert_eq!((maps(&l)["maps"].as_array().unwrap().len(), l.number()), (3, json!([1, 30])));
    // One that only it has is collected on it alone.
    let more = l.b.host.hub().maps.map(&id).unwrap().places.keys().find(|i| **i != name(9)).unwrap().clone();
    map(&mut l, json!({ "what": "take", "id": id })).unwrap();
    tell(&mut l, "mark", json!({ "id": more, "got": true }));
    assert_eq!(l.number(), json!([2, 2]));
    map(&mut l, json!({ "what": "take", "id": "" })).unwrap();
    assert_eq!(l.number(), json!([1, 30]));

    // One made after the game's: a place taken away, one put in, a way over both, and all of it soon with the plugin.
    let mine = map(&mut l, json!({ "what": "new", "name": "我的", "id": "" })).unwrap();
    assert_eq!(l.number(), json!([1, 30]));
    let new = format!("{mine}/1");
    map(&mut l, json!({ "what": "set", "id": mine, "of": [["places", name(1), false], ["places", name(2), false], ["places", new, { "kind": "cat", "x": 70, "y": 60 }], ["routes", format!("{mine}/2"), { "name": "一圈", "stops": [{ "id": new, "chart": "surface", "x": 70, "y": 60 }] }]] })).unwrap();
    assert_eq!(l.number(), json!([1, 29]));
    tell(&mut l, "mark", json!({ "id": new, "got": true }));
    assert_eq!((l.number(), &l.b.read("collected@1").unwrap()["last"][0]["id"]), (json!([2, 29]), &json!(new)));
    assert_eq!(l.b.read("route@1"), None);
    map(&mut l, json!({ "what": "follow", "route": format!("{mine}/2") })).unwrap();
    assert_eq!(l.b.read("route@1").unwrap()["stops"][0]["id"], json!(new));
    // The game's map is another one from now on: what he has not touched follows it.
    let there = |l: &Life| -> Value { let f = l.b.read("places@1").unwrap()["file"].as_str().unwrap().to_string(); serde_json::from_slice(&l.b.host.hub().file("collect", &f).unwrap().read().unwrap()).unwrap() };
    let mut v: Value = serde_json::from_slice(l.b.host.hub().slots["city"].store.get("places.json").unwrap()).unwrap();
    v["places"][4]["x"] = json!(66.0);
    v["places"].as_array_mut().unwrap().pop();
    l.b.host.hub().slots.get_mut("city").unwrap().store.set("places2.json", Some(v.to_string().as_bytes())).unwrap();
    l.b.fact("city", "places@1", Some(json!({ "file": "places2.json", "version": "2" })));
    l.b.host.step(400);
    assert_eq!((l.number(), there(&l)["places"].as_array().unwrap().iter().find(|p| p["id"] == name(5)).unwrap()["x"].clone()), (json!([2, 28]), json!(66.0)));

    // He changes it in our window, with the game behind that and the plugin asleep: the page shows it at once.
    l.b.screen.game(Game::Covered);
    l.b.host.step(400);
    let version = |l: &Life| l.b.page("collect", "map@1")["version"].clone();
    let before = version(&l);
    map(&mut l, json!({ "what": "set", "id": mine, "of": [["areas", format!("{mine}/3"), { "name": "码头", "chart": "surface", "shape": [[50, 50], [90, 50], [90, 70], [50, 70]] }]] })).unwrap();
    assert_ne!(version(&l), before);
    assert!(l.b.page("collect", "choice@1")["areas"].as_array().unwrap().iter().any(|a| a["name"] == "码头"));
    let before = version(&l);
    map(&mut l, json!({ "what": "set", "id": mine, "of": [["areas", format!("{mine}/3"), null]] })).unwrap();
    assert_ne!(version(&l), before);

    // All of it is there when the program begins anew, and dropped while it is used, the game's is there again.
    drop(l);
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    assert_eq!((&maps(&l)["now"], l.number(), l.b.read("route@1").is_some()), (&json!(mine), json!([2, 29]), true));
    map(&mut l, json!({ "what": "drop", "id": mine })).unwrap();
    assert_eq!((&maps(&l)["now"], l.number(), l.b.read("route@1").is_some()), (&json!(""), json!([1, 30]), true), "a route belongs to the game, not to a map");
}

/// One key begins to write down where he goes, and ends it: what he collected on the way is a stop. Then he is led along it.
#[test]
fn a_way_that_is_walked() {
    let state = Folder::new("state-walk");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let go = |l: &mut Life, way: &[(f64, f64)]| for c in way { while (c.0 - l.at.x).hypot(c.1 - l.at.y) > 0.1 { let (x, y) = (c.0 - l.at.x, c.1 - l.at.y); let k = (2.0 / x.hypot(y)).min(1.0); (l.at.x, l.at.y) = (l.at.x + x * k, l.at.y + y * k); l.tell(); l.b.host.step(400); } };
    let says = |l: &Life| -> Vec<String> { l.b.host.hub().scene().panels.iter().filter(|p| p.0.is_empty()).flat_map(|p| p.1.texts().map(String::from).collect::<Vec<_>>()).collect() };
    let routes = |l: &Life| -> Vec<(String, Value)> { l.b.host.hub().maps.routes().clone().into_iter().collect() };
    l.tell(); l.b.host.step(600);
    l.b.host.hub().own_key("walk");
    assert_eq!(says(&l), ["开始录制路线"]);
    let Some(first) = l.next() else { panic!("led nowhere") };
    let at = l.target().unwrap();
    go(&mut l, &[(60.0, 100.0), (at.0, 100.0), at]);
    l.b.key("collect", "collect"); l.b.host.step(600);
    go(&mut l, &[(at.0 + 40.0, at.1)]);
    let (far, places) = l.b.host.hub().walk().unwrap();
    assert!(far > 80.0 && places == 1, "{far} {places}");
    l.b.host.hub().own_key("walk");
    assert!(says(&l)[0].starts_with("路线已录制 · 1 处 · "), "{:?}", says(&l));
    let all = routes(&l);
    let stops = all[0].1["stops"].as_array().unwrap();
    assert!(all.len() == 1 && stops.len() <= 5 && stops.iter().filter(|s| s["id"] == json!(name(first))).count() == 1, "{}", all[0].1);

    // The program ends in the middle of another one: that is a route when it begins again.
    l.b.host.hub().own_key("walk");
    go(&mut l, &[(60.0, 60.0), (60.0, 140.0)]);
    drop(l);
    let mut l = life(&state, Player { x: 60.0, y: 140.0, turn: 0.0, below: false });
    assert_eq!((routes(&l).len(), l.b.host.hub().walk()), (2, None));

    // Along the first one: over its corner, though the place beside him is nearer, and to the place that it has.
    l.b.host.hub().page("collect", "mark", &json!({ "id": name(first), "got": false }).to_string()).unwrap();
    l.b.host.hub().map(&json!({ "what": "follow", "route": all[0].0 })).unwrap();
    (l.at.x, l.at.y) = (60.0, 60.0);
    l.tell(); l.b.host.step(600);
    assert_eq!(l.b.page("collect", "way@1")["order"], json!([name(first)]));
    go(&mut l, &[(60.0, 100.0), (at.0, 100.0), at]);
    assert_eq!(l.next(), Some(first));
    l.b.key("collect", "collect"); l.b.host.step(600);
    assert!(l.b.panels().iter().any(|p| p.texts().any(|t| t == "路线走完了")), "{:?}", l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>());
    l.b.host.hub().map(&json!({ "what": "follow", "route": "" })).unwrap();
    l.tell(); l.b.host.step(600);
    assert!(l.b.page("collect", "way@1")["order"].as_array().unwrap().len() > 1);
}

/// The page puts nothing in order itself: what it shows and what he is led along is the same.
#[test]
fn the_page_and_the_game_have_one_order() {
    let mut l = life(&Folder::new("state-order"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell(); l.b.host.step(600);
    let ask = |l: &mut Life, v: Value| { l.b.host.hub().page("collect", "order", &v.to_string()).unwrap(); l.tell(); l.b.host.step(600); l.b.page("collect", "way@1") };
    let way = ask(&mut l, json!({ "ask": "1", "chart": "surface", "again": false, "high": false }));
    let (led, line) = (way["order"].as_array().unwrap(), way["sorted"]["order"].as_array().unwrap());
    assert!(way["sorted"]["ask"] == "1" && led.len() > 1 && line.len() >= led.len(), "{way}");
    assert_eq!(led[..], line[..led.len()]);
    // The same places as a route of his: the first stays, and the others come as they come from there.
    let stop = |x: f64| json!({ "id": format!("only-his-{x}"), "chart": "surface", "x": x, "y": 60 });
    let way = ask(&mut l, json!({ "ask": "2", "loop": false, "stops": [stop(10.0), stop(90.0), { "chart": "surface", "x": 40, "y": 60 }, stop(50.0), stop(70.0)] }));
    assert_eq!(way["sorted"], json!({ "ask": "2", "order": [0, 2, 3, 4, 1] }));
}

/// The player names the place that comes next.
#[test]
fn a_place_to_go_to() {
    let mut l = life(&Folder::new("state-aim"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell(); l.b.host.step(600);
    let go = |l: &mut Life, id: &str| { l.b.host.hub().page("collect", "go", &json!({ "id": id }).to_string()).unwrap(); l.tell(); l.b.host.step(600); };
    let way = |l: &Life| l.b.page("collect", "way@1");
    let first = way(&l)["order"][0].clone();
    assert!(first.is_string() && first != json!(name(16)), "{}", way(&l));
    go(&mut l, &name(16));
    assert_eq!((&way(&l)["aim"], &way(&l)["order"][0]), (&json!(name(16)), &json!(name(16))));
    // Collected: he is led on as before.
    l.b.host.hub().page("collect", "mark", &json!({ "id": name(16), "got": true }).to_string()).unwrap();
    l.tell(); l.b.host.step(600);
    assert!(way(&l)["aim"].as_str().is_none_or(str::is_empty) && way(&l)["order"][0] != json!(name(16)), "{}", way(&l));
}

/// Free ground stays his goal over a restart, on the page too, until he is there or does not want it any more.
#[test]
fn free_ground_to_go_to() {
    let state = Folder::new("state-spot");
    let begin = || { let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false }); l.tell(); l.b.host.step(600); l };
    let go = |l: &mut Life, v: Value| { l.b.host.hub().page("collect", "go", &v.to_string()).unwrap(); l.tell(); l.b.host.step(600); };
    let goal = |l: &Life| (l.b.page("collect", "way@1")["spot"].clone(), l.b.read("led@1").unwrap()["to"] == "spot");
    let spot = json!({ "chart": "surface", "x": 160.0, "y": 90.5 });
    let mut l = begin();
    assert_eq!(goal(&l), (Value::Null, false));
    go(&mut l, spot.clone());
    assert_eq!(goal(&l), (spot.clone(), true));
    drop(l);
    let mut l = begin();
    assert_eq!(goal(&l), (spot.clone(), true), "after a restart");
    // Another mark comes meanwhile.
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", "x/1", { "kind": "sign.eye", "chart": "surface", "x": 10, "y": 10, "tip": "" }]] })).unwrap();
    l.tell(); l.b.host.step(2000);
    assert_eq!(goal(&l), (spot.clone(), true));
    (l.at.x, l.at.y) = (159.0, 90.0);
    l.tell(); l.b.host.step(600);
    assert_eq!(goal(&l), (Value::Null, false), "he is there");
    drop(l);
    let mut l = begin();
    assert_eq!(goal(&l), (Value::Null, false), "and is not led there again");
    // Taken back on the page, with the key, and by going elsewhere.
    for k in 0..3 {
        go(&mut l, spot.clone());
        assert!(goal(&l).1);
        match k { 0 => go(&mut l, json!({ "id": "" })), 1 => { l.b.key("collect", "later"); l.tell(); l.b.host.step(600); } _ => go(&mut l, json!({ "id": name(16) })) }
        assert_eq!(goal(&l), (Value::Null, false), "{k}");
        if k < 2 { assert!(l.are("later").is_empty(), "no place is put off for it"); }
    }
    drop(l);
    assert_eq!(goal(&begin()), (Value::Null, false));
}

/// On a PC the key for a mark and the one for what is said where he is call the window, and tell it where he stood; without a place there is
/// nothing to call it for. A phone has no window over the game, and there the mark lies at once.
#[test]
fn a_key_calls_the_window_to_where_he_stands() {
    let mut l = life(&Folder::new("state-calls"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    (l.at.x, l.at.y) = (60.0, 60.0); l.tell(); l.b.host.step(400);
    let called = |l: &mut Life, key: &str| { l.b.host.hub().own_key(key); l.b.host.hub().wish().map(|w| (w.put, (w.spot["chart"].clone(), w.spot["x"].clone(), w.spot["y"].clone()))) };
    let here = (json!("surface"), json!(60.0), json!(60.0));
    assert_eq!(called(&mut l, "near"), Some((false, here.clone())));
    assert!(l.b.host.hub().wish().is_none(), "the window is called once for a press");
    assert_eq!(called(&mut l, "mark"), Some((true, here)));
    assert!(l.b.host.hub().maps.marks().is_empty(), "what it is and what it says he chooses in the window");
    // Nobody knows where he is: neither has a place, and he is told so over the game.
    l.b.host.hub().publish("city", "position@1", None, false).unwrap();
    l.b.host.step(7000);
    assert_eq!((called(&mut l, "near"), called(&mut l, "mark")), (None, None));
    let said: Vec<String> = l.b.host.hub().scene().panels.iter().filter(|p| p.0.is_empty() && p.1.id == "noted").flat_map(|p| p.1.texts().map(String::from).collect::<Vec<_>>()).collect();
    assert_eq!(said, ["正在定位，稍后再试"]);
    (l.at.x, l.at.y) = (60.0, 60.0); l.tell(); l.b.host.step(400);
    l.b.host.hub().options.phone = true;
    assert_eq!(called(&mut l, "mark"), None);
    assert_eq!(l.b.host.hub().maps.marks().len(), 1);
}

/// A player whose network does not reach the photos saw an empty card near every place, and nothing told him why.
/// Marks of others are seen over the game like his own; his own among them is one mark, and one that spoils something says so only on the page.
#[test]
fn marks_of_others() {
    let mut l = life(&Folder::new("state-others"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let own = |l: &Life| -> Vec<String> { l.b.host.hub().scene().panels.iter().filter(|p| p.0.is_empty() && p.1.id == "mark").flat_map(|p| p.1.pieces.iter().filter_map(|p| match p { buoy::overlay::Piece::Text(t, _) => Some(t.clone()), buoy::overlay::Piece::Image(s, _) => Some(format!("<{s}>")), _ => None }).collect::<Vec<_>>()).collect() };
    let be = |l: &mut Life, x: f64| { (l.at.x, l.at.y) = (x, 60.0); l.tell(); l.b.host.step(400); };
    let mark = |id: &str, x: f64, spoils: bool| buoy::commons::Mark { id: id.into(), chart: "surface".into(), x, y: 60.0, kind: "sign.door".into(), words: "别人的".into(), spoils, ..Default::default() };
    be(&mut l, 60.0);
    l.b.host.hub().put_down();
    let mine = l.b.host.hub().maps.marks()[0].0.clone();
    assert_eq!(l.b.host.hub().fresh(), Some(mine.as_str()), "it may get another sign yet");
    let all = [mark("aa", 60.0, false), mark("bb", 100.0, false), mark("cc", 140.0, true)];
    l.b.host.hub().light(all.iter(), &std::collections::BTreeMap::from([("aa".to_string(), mine.clone())]));
    assert_eq!(own(&l), ["<eye>", "留意这里"], "his own as he has it");
    l.b.host.step(7000);
    assert!(l.b.host.hub().fresh().is_none());
    be(&mut l, 95.0);
    assert_eq!(own(&l), ["<door>", "别人的"]);
    be(&mut l, 140.0);
    assert_eq!(own(&l), ["<door>"]);
    assert_eq!(l.b.host.hub().stood().into_iter().collect::<Vec<_>>(), ["aa", "bb", "cc"]);
    assert!(l.b.host.hub().stood().is_empty());
    // With how many say it; and of two at one spot the one that was of use to somebody, though the other is a little nearer.
    let many = |id: &str, x: f64, more: u64, down: u64| buoy::commons::Mark { more, down, ..mark(id, x, false) };
    l.b.host.hub().light([many("dd", 200.0, 12, 0)].iter(), &Default::default());
    be(&mut l, 200.0);
    assert_eq!(own(&l), ["<door>", "别人的 ×12"]);
    let two = [buoy::commons::Mark { words: "没用的".into(), ..many("ee", 240.0, 0, 4) }, mark("ff", 243.0, false)];
    l.b.host.hub().light(two.iter(), &Default::default());
    be(&mut l, 240.0);
    assert_eq!(own(&l), ["<door>", "别人的"]);
    l.b.host.hub().light(two[..1].iter(), &Default::default());
    assert_eq!(own(&l), ["<door>", "没用的"], "alone it is still there, or nobody could say otherwise");
    l.b.host.hub().stood();
    // Without the network there are none, and his own is still there.
    l.b.host.hub().light([].iter(), &Default::default());
    assert!(own(&l).is_empty());
    be(&mut l, 60.0);
    assert_eq!(own(&l), ["<eye>", "留意这里"]);
    // Whoever finds something soon after he stood at one was brought there by it; long after he was not.
    l.b.host.hub().light(all.iter(), &Default::default());
    l.b.host.step(200_000);
    l.b.host.hub().brought(Some(&json!({ "last": [] }).to_string()));
    be(&mut l, 100.0);
    l.b.host.hub().brought(Some(&json!({ "last": [{ "id": "p1", "at": 1 }] }).to_string()));
    assert_eq!(l.b.host.hub().helped().into_iter().collect::<Vec<_>>(), ["bb"]);
    l.b.host.hub().brought(Some(&json!({ "last": [{ "id": "p1", "at": 1 }] }).to_string()));
    assert!(l.b.host.hub().helped().is_empty());
}

/// One key puts a mark where he stands; he sees it when he comes by, one at a time, on the map that he put it on. Pressed again it is another
/// one, and also a target.
#[test]
fn marks_where_he_stands() {
    let state = Folder::new("state-marks");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let own = |l: &Life, id: &str| -> Vec<String> { l.b.host.hub().scene().panels.iter().filter(|p| p.0.is_empty() && p.1.id == id).flat_map(|p| p.1.texts().map(String::from).collect::<Vec<_>>()).collect() };
    let be = |l: &mut Life, x: f64, y: f64| { (l.at.x, l.at.y) = (x, y); l.tell(); l.b.host.step(400); };
    let marks = |l: &Life| -> Vec<Value> { l.b.host.hub().maps.marks().into_iter().map(|m| m.1).collect() };
    be(&mut l, 60.0, 60.0);
    l.b.host.hub().put_down();
    assert_eq!((own(&l, "mark"), marks(&l).len()), (vec!["留意这里".to_string()], 1));
    // Again at once and past the targets: the next sign, with what that says.
    for _ in 0..4 { l.b.host.hub().put_down(); }
    assert_eq!((own(&l, "mark"), marks(&l).len(), marks(&l)[0]["kind"].clone()), (vec!["从这里上去".to_string()], 1, json!("sign.up")));
    // A while later it is another mark.
    l.b.host.step(7000);
    be(&mut l, 60.0, 80.0);
    assert!(own(&l, "mark").is_empty(), "20 m away");
    l.b.host.hub().put_down();
    assert_eq!((own(&l, "mark"), marks(&l).len()), (vec!["留意这里".to_string()], 2));
    // Between both the one that he sees stays, until the other is clearly nearer.
    be(&mut l, 60.0, 69.0);
    assert_eq!(own(&l, "mark"), ["留意这里"]);
    be(&mut l, 60.0, 66.0);
    assert_eq!(own(&l, "mark"), ["从这里上去"]);
    // One floor above is not here, and what the page changes is seen at once.
    let id = l.b.host.hub().maps.marks().into_iter().find(|e| e.1["kind"] == "sign.up").unwrap().0;
    let set = |l: &Life, e: Value| { l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", id, e]] })).unwrap(); };
    let mut e = marks(&l).into_iter().find(|e| e["kind"] == "sign.up").unwrap();
    e["tip"] = json!("自己写的");
    set(&l, e.clone());
    assert_eq!(own(&l, "mark"), ["自己写的"]);
    e["chart"] = json!("elsewhere");
    set(&l, e);
    assert_eq!(own(&l, "mark"), ["留意这里"]);
    be(&mut l, 60.0, 40.0);
    assert!(own(&l, "mark").is_empty());

    // Nobody knows where he is: the mark stays for a moment, and then none can be put down.
    be(&mut l, 60.0, 80.0);
    l.b.host.hub().publish("city", "position@1", None, false).unwrap();
    assert_eq!(own(&l, "mark"), ["留意这里"]);
    l.b.host.step(6000);
    assert!(own(&l, "mark").is_empty());
    l.b.host.hub().put_down();
    assert_eq!((own(&l, "noted"), marks(&l).len()), (vec!["正在定位，稍后再试".to_string()], 2));

    // At one that is there already the key means that one; again at once, and it is one more.
    be(&mut l, 61.5, 81.0);
    l.b.host.hub().put_down();
    assert_eq!((own(&l, "mark"), marks(&l).len()), (vec!["留意这里".to_string()], 2));
    for _ in 0..4 { l.b.host.hub().put_down(); }
    assert_eq!((marks(&l).len(), own(&l, "mark")), (3, vec!["从这里上去".to_string()]));

    // A map made from this one has them as its own, and after the first mark the key puts down targets: the kinds of the game, and once he has put
    // some there those come first.
    let mine = l.b.host.hub().map(&json!({ "what": "new", "name": "我的" })).unwrap();
    assert_eq!(marks(&l).len(), 3);
    be(&mut l, 61.0, 60.0);
    let put = |l: &Life| -> Vec<Value> { l.b.host.hub().maps.map(&mine).unwrap().places.values().filter(|p| p["made"].is_null()).cloned().collect() };
    let press = |l: &mut Life, n: usize| { for _ in 0..n { l.b.host.hub().put_down(); } };
    press(&mut l, 1);
    assert_eq!((marks(&l).len(), put(&l).len()), (4, 0));
    press(&mut l, 1);
    assert_eq!((marks(&l).len(), put(&l)[0]["kind"].clone(), own(&l, "noted")), (3, json!("chest_safe"), vec!["保险箱".to_string()]));
    for name in ["木箱", "信件"] { press(&mut l, 1); assert_eq!((put(&l).len(), own(&l, "noted")), (1, vec![name.to_string()])); }
    press(&mut l, 1);
    assert_eq!((marks(&l).len(), put(&l).len(), own(&l, "mark")), (4, 0, vec!["从这里上去".to_string()]), "through the targets to the next mark");
    let id = format!("{mine}/50");
    l.b.host.hub().map(&json!({ "what": "set", "id": mine, "of": [["places", id, { "kind": "cat", "x": 200, "y": 200, "chart": "surface" }]] })).unwrap();
    l.b.host.step(7000);
    be(&mut l, 100.0, 41.0);
    press(&mut l, 2);
    assert_eq!((put(&l).len(), own(&l, "noted")), (2, vec!["猫".to_string()]));
    let p = put(&l).into_iter().find(|p| p["x"] == 100.0).unwrap();
    assert_eq!((&p["kind"], &p["y"], put(&l).len()), (&json!("cat"), &json!(41.0), 2));
    // Everybody who wants to know hears of the marks.
    assert_eq!(l.b.read("ways@1").unwrap()["file"], json!("my/given.json"));
}

/// Also on the game's own map a target takes one press more than a mark; it is there after a restart and can be taken off again.
#[test]
fn a_target_where_he_stands() {
    let state = Folder::new("state-target");
    let begin = || { let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false }); l.tell(); l.b.host.step(600); l };
    let mut l = begin();
    assert_eq!(l.number(), json!([0, 30]));
    for _ in 0..2 { l.b.host.hub().put_down(); }
    l.b.host.step(8000);
    assert_eq!((l.number(), l.b.host.hub().maps.marks().len()), (json!([0, 31]), 0));
    drop(l);
    let mut l = begin();
    assert_eq!(l.number(), json!([0, 31]));
    let id = l.b.host.hub().maps.map("").unwrap().places.keys().next().unwrap().clone();
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", id, null]] })).unwrap();
    l.b.host.step(2500);
    assert_eq!(l.number(), json!([0, 30]));
}

/// Marks and what joins them lead to a place, and over the game each of them is said once.
#[test]
fn mark_by_mark() {
    let mut l = life(&Folder::new("state-ways"), Player { x: 40.0, y: 150.0, turn: 0.0, below: true });
    let of = |parts: Value| json!({ "what": "set", "id": "", "of": parts });
    let go = |l: &mut Life, at: (f64, f64, bool)| { l.at = Player { x: at.0, y: at.1, turn: 0.0, below: at.2 }; l.tell(); l.b.host.step(600); l.b.host.step(4000); l.tell(); l.b.host.step(600); };
    let says = |l: &Life| -> Vec<String> { let bar = l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>(); bar };
    let own = |l: &Life| -> usize { l.b.host.hub().scene().panels.iter().filter(|p| p.0.is_empty() && p.1.id == "mark").count() };
    let led = |l: &Life| l.b.read("led@1").unwrap()["lamps"].clone();
    l.b.host.hub().page("collect", "go", &json!({ "id": name(30) }).to_string()).unwrap();
    go(&mut l, (110.0, 60.0, false));
    assert_eq!(led(&l), json!(["E1"]), "without a link by the entrance that is nearest");

    // Another way in, with a mark below: he is led there at once, though it is further.
    l.b.host.hub().map(&of(json!([["places", "x/1", { "kind": "sign.door", "chart": "surface", "x": 200, "y": 200, "tip": "从东门进" }], ["places", "x/2", { "kind": "sign.warn", "chart": "tower-sewer", "x": 190, "y": 196, "tip": "贴着墙走" }],
        ["ways", "x/3", { "to": name(30), "spots": [{ "chart": "surface", "x": 200, "y": 200, "lamp": "x/1" }, { "chart": "tower-sewer", "x": 190, "y": 196, "how": "door", "lamp": "x/2" }] }]]))).unwrap();
    go(&mut l, (110.0, 62.0, false));
    assert_eq!((led(&l), l.b.read("led@1").unwrap()["to"].clone()), (json!(["x/1", "x/2"]), json!(name(30))));
    assert!(!says(&l).iter().any(|t| t == "从东门进"), "too early for it: {:?}", says(&l));
    assert!(l.b.marks_on("surface").iter().any(|m| (m.x, m.y) == (200.0, 200.0)) && l.b.marks_on("tower-sewer").iter().any(|m| (m.x, m.y) == (190.0, 196.0)));
    go(&mut l, (199.0, 201.0, false));
    assert_eq!((own(&l), says(&l).iter().filter(|t| t.starts_with("从东门进")).count()), (0, 1), "said once: {:?}", says(&l));
    go(&mut l, (192.0, 197.0, true));
    assert_eq!((led(&l), own(&l), says(&l).iter().filter(|t| *t == "贴着墙走").count()), (json!(["x/2"]), 0, 1));
    go(&mut l, (180.0, 188.0, true));
    assert_eq!((led(&l), says(&l).contains(&"贴着墙走".to_string())), (json!([]), false));
    // Taken away again: as before, and where he is led to stays.
    l.b.host.hub().map(&of(json!([["ways", "x/3", null]]))).unwrap();
    go(&mut l, (110.0, 62.0, false));
    assert_eq!((led(&l), l.b.read("led@1").unwrap()["to"].clone()), (json!(["E1"]), json!(name(30))));
    // To free ground: he is led there, 「稍后再去」 gives it up without putting off a place, and once he is there it goes on.
    let later = |l: &Life| l.b.read("led@1").unwrap()["to"].clone();
    l.b.host.hub().page("collect", "go", &json!({ "chart": "surface", "x": 160.0, "y": 90.0 }).to_string()).unwrap();
    go(&mut l, (150.0, 150.0, false));
    assert_eq!(later(&l), json!("spot"));
    go(&mut l, (160.0, 91.0, false));
    assert_ne!(later(&l), json!("spot"));
    l.b.host.hub().page("collect", "go", &json!({ "id": name(30) }).to_string()).unwrap();
    // To a mark itself.
    l.b.host.hub().page("collect", "go", &json!({ "id": "x/1" }).to_string()).unwrap();
    go(&mut l, (150.0, 150.0, false));
    assert_eq!(l.b.read("led@1").unwrap()["to"], json!("x/1"));
    go(&mut l, (199.0, 199.0, false));
    assert_eq!(l.b.read("led@1").unwrap()["to"], json!(name(30)), "and on as before");
}

#[test]
fn track_has_places_guidance_later_and_the_packet_file() {
    let state = Folder::new("state-track");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 40.0, below: false });
    let journal = Journal::begin(&state.0, Path::new("D:\\Buoy")).unwrap();
    l.b.host.log(journal.clone());
    l.b.host.hub().shares(Some("a word".into()));
    l.tell();
    l.b.host.step(800);
    let first = l.next().unwrap();
    assert_eq!(l.b.read("led@1").unwrap()["to"], json!(name(first)));
    l.walk();
    l.b.key("collect", "collect");
    let next = l.next().unwrap();
    let way = "0123456789abcdef";
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["ways", way, {
        "to": name(next), "kind": "chest_safe", "chart": "surface", "grid": 1, "x": l.at.x, "y": l.at.y,
        "spots": [{"chart": "surface", "grid": 1, "x": l.at.x + 12.0, "y": l.at.y}, {"chart": "surface", "grid": 1, "x": l.at.x + 24.0, "y": l.at.y}]
    }]] })).unwrap();
    l.tell();
    l.b.host.step(1000);
    assert_eq!(l.b.read("led@1").unwrap()["way"], json!(way));
    l.b.key("collect", "later");
    drop(l);

    let file = std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten().next().unwrap().path();
    let text = std::fs::read_to_string(&file).unwrap();
    let read = track::read(&text).unwrap();
    let took = read.ends.iter().find(|e| e.end["end"] == "took").unwrap();
    assert_eq!(took.end["id"], json!(name(first)));
    assert_eq!(took.share, buoy::commons::mark("a word", read.head["id"].as_str().unwrap()));
    assert!(!text.contains("a word"));
    assert_eq!(took.end["place"]["chart"], json!("surface"));
    assert_eq!(took.end["place"]["grid"], json!(1));
    assert_eq!(took.end["led"], json!("straight"));
    let later = read.ends.iter().find(|e| e.end["end"] == "later").unwrap();
    assert_eq!(later.end["id"], json!(name(next)));
    assert_eq!(later.end["led"], json!(way));
    journal.way(BEGIN, "a route line".into());
    let packet = journal.runs(200 << 20);
    assert!(packet.iter().all(|r| r.files.iter().all(|f| !f.0.starts_with("told"))), "what he was told stays here");
    let mut zip = Zip::default();
    for run in &packet { for (name, path) in &run.files { zip.add(&format!("{}/{}", run.name, name), &std::fs::read(path).unwrap()).unwrap(); } }
    let packet = zip.end();
    assert!(packet.windows(b"track.jsonl".len()).any(|w| w == b"track.jsonl"));
    assert!(packet.windows(b"route.txt".len()).any(|w| w == b"route.txt"));
}

/// What stands beside a run is enough to lead the same way again, also when the program fell before it could say anything; and where a place
/// is another now, that is said with the reason of then and of now.
#[test]
fn a_run_is_gone_through_again() {
    let data = Folder::new("led-again");
    let state = Folder(data.0.join("games/city"));
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let journal = Journal::begin(&data.0, &data.0).unwrap();
    l.b.host.log(journal.clone());
    l.tell();
    l.b.host.step(800);
    let first = name(l.next().unwrap());
    for (i, key) in ["collect", "later", "collect"].iter().enumerate() {
        l.walk();
        l.b.host.step(5000);
        l.b.key("collect", key);
        // Its sign still stands there.
        if i == 0 { l.b.fact("city", "taken@1", Some(json!({ "left": [first], "taken": [] }))); }
        l.b.host.step(2000);
    }
    l.choose("cat", false);
    l.b.host.step(5000);
    let route = "00000000000000a1";
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["routes", route, { "name": "老王的秘密", "stops": [{ "chart": "surface", "grid": 1, "x": 200.0, "y": 200.0 }] }]] })).unwrap();
    l.b.host.hub().map(&json!({ "what": "follow", "route": route })).unwrap();
    l.b.host.step(6000);
    let run = journal.folder().unwrap().to_path_buf();
    // A program that falls says no last word: the packet of the next one has the track all the same.
    let track = journal.runs(200 << 20).remove(0).files.into_iter().find(|f| f.0 == "track.jsonl").expect("a track").1;
    assert!(track.starts_with(&data.0));
    drop(l);
    journal.end();
    let log = std::fs::read_to_string(run.join("log.txt")).unwrap();
    for has in [format!("target {first} "), "first in the shortest order".into(), "next best P".into(), format!("collected {first}, by the key"), format!("seen as left, but collected only just now: {first}"), "stored city/collect/store.bin, ".into()] { assert!(log.contains(&has), "{has}: {log}"); }
    let told = std::fs::read_to_string(run.join("told.jsonl")).unwrap();
    assert!(told.contains(route) && told.contains("<hidden>") && !told.contains("老王"), "{told}");

    let collect = plugin("collect");
    let same = buoy::replay::replay(&run, None, &collect.0).unwrap();
    assert!(!same.contains("now P") && !same.contains("only ") && !same.contains("! "), "{same}");
    // The first place he was led to is not on the map of today.
    let (mut s, _) = buoy::store::Store::open(state.0.join("city/store.bin")).unwrap();
    let mut places: Value = serde_json::from_slice(s.get("places.json").unwrap()).unwrap();
    places["places"].as_array_mut().unwrap().retain(|p| p["id"] != json!(first));
    s.set("places.json", Some(places.to_string().as_bytes())).unwrap();
    s.take().unwrap().write().unwrap();
    // The next start packs the run; it is read all the same.
    Journal::begin(&data.0, &data.0).unwrap().end();
    assert!(run.join("told.jsonl.gz").is_file() && !run.join("log.txt").exists());
    let other = buoy::replay::replay(&run, None, &collect.0).unwrap();
    assert!(other.contains("the places are others than then") && other.contains(&format!("then {first}, now P")) && other.contains(&format!("then: target {first} ")) && other.contains("now:  target P") && other.contains(&format!("only then: collected {first}, by the key")), "{other}");
}

/// A game whose plugin sees what he does and what he gets: both are in the track, each pick-up once, and what it says of him is taken by
/// those to whom his way goes.
#[test]
fn what_the_game_sees_of_him_is_in_the_track() {
    let state = Folder::new("state-track-seen");
    let game = CITY.replace("gives = [", "gives = [\"doing@1\", \"got@1\", ");
    let mut l = life_in(&game, &state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.b.host.log(Journal::begin(&state.0, Path::new("D:\\Buoy")).unwrap());
    let herb = |n: u64| json!({ "n": n, "kind": "letter", "count": 1, "stood": { "chart": "surface", "x": 60.0, "y": 60.0 }, "ago": 0, "sure": 0.9 });
    l.tell();
    l.b.host.step(1000);
    // Two of the same at the same spot, and then the place that he goes to, which the record says too.
    l.b.fact("city", "got@1", Some(json!({ "last": [herb(1)] })));
    l.b.fact("city", "got@1", Some(json!({ "last": [herb(2), herb(1)] })));
    l.b.fact("city", "doing@1", Some(json!({ "what": "climb", "sure": 0.9, "ago": 50, "since": BEGIN })));
    let to = l.next().unwrap();
    l.walk();
    l.b.fact("city", "got@1", Some(json!({ "last": [{ "n": 3, "id": name(to), "count": 1, "ago": 0, "sure": 0.9 }, herb(2), herb(1)] })));
    l.b.key("collect", "collect");
    // Down he goes, still climbing, and it is not clear for a while how far.
    l.at.below = true;
    for (x, y, sure) in [(0.0, 0.0, 0.9), (4.0, 3.0, 0.3), (4.0, -3.0, 0.9)] {
        (l.at.x, l.at.y) = (l.at.x + x, l.at.y + y);
        l.b.fact("city", "position@1", Some(json!({ "chart": "tower-sewer", "floor": "B1", "floor-sure": sure, "or": [], "x": l.at.x, "y": l.at.y, "turn": 0, "sure": 0.95 })));
        l.b.host.step(500);
    }
    l.b.fact("city", "doing@1", None);
    l.at.x += 4.0;
    l.tell();
    l.b.fact("city", "got@1", Some(json!({ "last": [herb(4), { "n": 3, "id": name(to), "count": 1, "ago": 1500, "sure": 0.9 }] })));
    drop(l);
    let file = std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten().next().unwrap().path();
    let read = track::read(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let got: Vec<&str> = read.ends.iter().map(|e| e.end["id"].as_str().or(e.end["kind"].as_str()).unwrap()).collect();
    assert_eq!(got, ["letter", "letter", &*name(to), "letter"]);
    assert!(read.ends[2].end["place"]["x"].is_number(), "where it lies, by the map");
    let last = read.ends.last().unwrap();
    assert_eq!(last.leg.iter().map(|p| (&*p.act, p.floor_sure)).collect::<Vec<_>>(), [("climb", Some(0.9)), ("climb", Some(0.3)), ("climb", Some(0.9)), ("", Some(0.9))]);
    assert!(track::sent(&read.head, last).is_none(), "nobody has said that the map has none there");
    let sent = track::sent(&read.head, &track::End { end: json!({ "end": "took", "id": name(to) }), ..last.clone() }).unwrap();
    let (spots, acts) = (sent["spots"].as_array().unwrap(), sent["acts"].as_array().unwrap());
    assert!(spots.len() == 2 && spots.iter().all(|s| s[5].as_u64().is_some_and(|i| (i as usize) < acts.len())), "{sent}");
}

#[test]
fn a_way_leads_over_its_spots_before_straight() {
    let state = Folder::new("state-track-way");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell();
    l.b.host.step(800);
    let target = l.next().unwrap();
    let straight = l.b.read("led@1").unwrap();
    assert_eq!(straight["to"], json!(name(target)));
    assert!(straight["way"].is_null());
    let way = "fedcba9876543210";
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [
        ["places", "1111111111111111", { "kind": "sign.eye", "chart":"surface","grid":1,"x":84.0,"y":60.0, "tip": "" }],
        ["ways", way, {"to":name(target),"kind":"chest_safe","chart":"surface","grid":1,"x":60.0,"y":60.0,
            "spots":[{"chart":"surface","grid":1,"x":84.0,"y":60.0,"lamp":"1111111111111111"},{"chart":"surface","grid":1,"x":108.0,"y":60.0}]}]
    ]})).unwrap();
    l.tell();
    l.b.host.step(1000);
    let led = l.b.read("led@1").unwrap();
    assert_eq!(led["way"], json!(way));
    assert_eq!(led["lamps"], json!(["1111111111111111"]));
}

#[test]
fn track_and_log_keep_private_words_accounts_and_paths_out() {
    let state = Folder::new("state-track-private");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let journal = Journal::begin(&state.0, Path::new("D:\\Buoy")).unwrap();
    l.b.host.log(journal.clone());
    l.tell();
    l.b.host.step(800);
    let mine = l.b.host.hub().map(&json!({ "what": "new", "name": "player private words" })).unwrap();
    l.b.host.hub().map(&json!({ "what": "set", "id": mine, "of": [["places", "private-place", {
        "kind": "chest_safe", "chart": "surface", "grid": 1, "x": 60, "y": 60, "at": "player private words"
    }]] })).unwrap();
    l.b.host.step(1000);
    drop(l);
    journal.flush();
    let track = std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten().next().unwrap().path();
    let log = std::fs::read_dir(state.0.join("logs")).unwrap().flatten().next().unwrap().path().join("log.txt");
    let all = format!("{}\n{}", std::fs::read_to_string(track).unwrap(), std::fs::read_to_string(log).unwrap());
    assert!(!all.contains("player private words") && !all.contains("\"a1\"") && !all.contains("USERPROFILE"), "{all}");
    assert!(!all.contains(state.0.to_string_lossy().as_ref()));
}

/// Of a map, a place and a way that only he has nothing goes along with what he walks: they would join all of it.
#[test]
fn what_only_he_has_stays_out_of_what_is_sent() {
    let state = Folder::new("state-track-own");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 40.0, below: false });
    l.tell();
    l.b.host.step(800);
    let set = |l: &Life, map: &str, of: Value| l.b.host.hub().map(&json!({ "what": "set", "id": map, "of": of })).unwrap();
    let mine = l.b.host.hub().map(&json!({ "what": "new", "name": "我的", "id": "" })).unwrap();
    let (his, kind, odd, way) = ("9999999999999999", "8888888888888888", "7777777777777777", "6666666666666666");
    set(&l, &mine, json!([["kinds", kind, { "name": "自己的" }],
        ["places", his, { "kind": "chest_safe", "chart": "surface", "grid": 1, "x": 90, "y": 60 }], ["places", odd, { "kind": kind, "chart": "surface", "grid": 1, "x": 90, "y": 90 }]]));
    let theirs = name(1);
    set(&l, "", json!([["ways", way, { "to": theirs, "kind": "chest_safe", "chart": "surface", "grid": 1, "x": 60, "y": 60, "spots": [{ "chart": "surface", "grid": 1, "x": 70, "y": 65 }] }]]));
    l.b.host.step(1000);
    for (id, x, y) in [(his, 90.0, 60.0), (odd, 90.0, 90.0), (&*theirs, 38.0, 34.0)] {
        l.b.host.hub().page("collect", "go", &json!({ "id": id }).to_string()).unwrap();
        let from = l.at;
        for k in 1..=40 { (l.at.x, l.at.y) = (from.x + (x - from.x) * k as f64 / 40.0, from.y + (y - from.y) * k as f64 / 40.0); l.tell(); l.b.host.step(200); }
        l.b.key("collect", "collect");
        l.b.host.step(400);
    }
    drop(l);
    let mut kinds = vec![];
    for f in std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten() {
        let read = track::read(&std::fs::read_to_string(f.path()).unwrap()).unwrap();
        assert_eq!(read.head["map"], "1", "{}", read.head);
        for e in &read.ends {
            let Some(v) = track::sent(&read.head, e) else { kinds.push(format!("{} stays here", e.end["id"].as_str().unwrap())); continue };
            let text = v.to_string();
            assert!([his, kind, odd, way, &mine].iter().all(|p| !text.contains(p)), "{text}");
            kinds.push(v["place"].as_str().or(v["kind"].as_str()).unwrap().to_string());
        }
    }
    kinds.sort();
    let mut all = vec![format!("{odd} stays here"), "chest_safe".into(), theirs];
    all.sort();
    assert_eq!(kinds, all);
}

/// What the game has shown to be taken where its map has nothing is a place of his from then on: once, also after a restart, and until he takes it away.
#[test]
fn what_the_map_does_not_have_becomes_a_place_of_his() {
    let state = Folder::new("state-find");
    let at = Player { x: 200.0, y: 100.0, turn: 0.0, below: false };
    let mut l = life(&state, at);
    let found = |l: &mut Life, left: &[String]| {
        l.b.fact("city", "taken@1", Some(json!({ "left": left, "taken": [], "found": [{ "kind": "cat", "chart": "surface", "x": 200, "y": 100, "within": 5 }] })));
        l.b.host.step(1000);
    };
    l.at.x -= 6.0;
    for _ in 0..3 { l.tell(); l.b.host.step(600); l.at.x += 3.0; }
    l.at.x -= 3.0;
    found(&mut l, &[]);
    found(&mut l, &[name(1)]);
    let ids = l.are("got");
    assert_eq!((ids.len(), l.number()), (1, json!([1, 31])));
    assert!(l.b.host.hub().not_found(ids.clone()).is_empty());
    drop(l);
    // It goes to the others by its kind and where he stood: the id that it has here would tell that two are by the same player.
    let mut sent = vec![];
    for f in std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten() {
        let read = track::read(&std::fs::read_to_string(f.path()).unwrap()).unwrap();
        sent.extend(read.ends.iter().filter_map(|e| track::sent(&read.head, e)));
    }
    assert_eq!((sent.len(), &sent[0]["kind"], &sent[0]["place"]), (1, &json!("cat"), &Value::Null));
    assert!(!sent[0].to_string().contains(&ids[0]));

    let mut l = life(&state, at);
    l.tell(); l.b.host.step(600);
    found(&mut l, &[]);
    assert_eq!((l.are("got"), l.number()), (ids.clone(), json!([1, 31])), "the same one again");
    l.b.host.hub().page("collect", "mark", &json!({ "id": ids[0], "got": false }).to_string()).unwrap();
    l.b.host.step(400);
    assert_eq!(l.b.host.hub().not_found(ids.clone()), ids, "he has not taken it after all");
    l.b.host.hub().page("collect", "mark", &json!({ "id": ids[0], "got": true }).to_string()).unwrap();
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", ids[0], null]] })).unwrap();
    l.b.host.step(2500);
    let gone = l.b.host.hub().not_found(ids.clone());
    assert_eq!((gone, l.number()), (ids, json!([0, 30])));
}

/// What others have found is on his map and counts nowhere until it is certain; and he is led to where one stands to take a place.
#[test]
fn what_others_have_found_may_be_there() {
    let mut l = life(&Folder::new("state-maybe"), Player { x: 60.0, y: 70.0, turn: 0.0, below: false });
    l.tell(); l.b.host.step(800);
    // What others do is on our map alone.
    l.b.host.hub().map(&json!({ "what": "take", "id": "ours" })).unwrap();
    let id = "b.0000000000000001";
    let give = |l: &mut Life, maybe: bool| {
        let mut f = json!({ "kind": "cat", "chart": "surface", "x": 60, "y": 95, "within": 8 });
        if maybe { f["maybe"] = json!(true); }
        l.b.host.hub().beside(buoy::maps::Beside { finds: [(id.to_string(), f)].into(), stands: [(name(1), json!(["surface", 42.0, 36.0]))].into(), ..Default::default() });
        l.b.host.step(2500); l.tell(); l.b.host.step(600);
    };
    give(&mut l, true);
    assert_eq!((l.number(), l.target().is_some_and(|t| t != (60.0, 95.0))), (json!([0, 30]), true), "the nearest, but not a certain one");
    let go = |l: &mut Life, id: &str| { l.b.host.hub().page("collect", "go", &json!({ "id": id }).to_string()).unwrap(); l.tell(); l.b.host.step(600); };
    go(&mut l, &name(1));
    assert_eq!(l.target(), Some((42.0, 36.0)));
    go(&mut l, id);
    assert_eq!(l.target(), Some((60.0, 95.0)));
    assert!(l.b.panels().iter().any(|p| p.texts().any(|t| t.contains("可能有"))));
    // He takes it: his record has it, whatever the number says until it is certain.
    l.at.y = 95.0; l.tell(); l.b.host.step(600);
    l.b.key("collect", "collect"); l.b.host.step(600);
    assert_eq!((l.are("got"), l.number()), (vec![id.to_string()], json!([0, 30])));
    give(&mut l, false);
    assert_eq!(l.number(), json!([1, 31]));
}

/// What others say is gone stays on his map as that, and nowhere else: it is in no number, he is not led to it, not even if he had wanted to go
/// there, and the game's opened map has no sign for it. Once they no longer say so it is a place like all others.
#[test]
fn what_others_say_is_gone_is_only_shown() {
    let mut l = life(&Folder::new("state-gone"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell(); l.b.host.step(800);
    l.b.host.hub().map(&json!({ "what": "take", "id": "ours" })).unwrap();
    l.b.host.step(2500); l.tell(); l.b.host.step(600);
    let first = l.next().unwrap();
    l.b.host.hub().page("collect", "go", &json!({ "id": name(first) }).to_string()).unwrap();
    l.tell(); l.b.host.step(600);
    let say = |l: &mut Life, fixes: &[(u16, Value)]| {
        l.b.host.hub().beside(buoy::maps::Beside { fixes: fixes.iter().map(|(i, f)| (name(*i), f.clone())).collect(), ..Default::default() });
        l.b.host.step(2500); l.tell(); l.b.host.step(600);
    };
    let there = |l: &Life| -> Value { let f = l.b.read("places@1").unwrap()["file"].as_str().unwrap().to_string(); let v: Value = serde_json::from_slice(&l.b.host.hub().file("collect", &f).unwrap().read().unwrap()).unwrap(); v["places"].as_array().unwrap().iter().find(|p| p["id"] == name(first)).unwrap().clone() };
    let home = |l: &Life| l.b.page("collect", "home@1")["number"].clone();
    assert_eq!((l.number(), home(&l), l.next()), (json!([0, 30]), json!(30), Some(first)));
    say(&mut l, &[(first, json!({ "gone": true }))]);
    assert_eq!((&there(&l)["gone"], l.number(), home(&l)), (&json!(true), json!([0, 29]), json!(29)));
    assert!(l.next().is_some_and(|n| n != first), "led to another one");
    l.b.fact("city", "map@1", Some(json!({ "chart": "surface", "x": 110.0, "y": 110.0, "wide": 220.0, "high": 220.0 })));
    l.b.open("city:map", true);
    l.b.host.step(200);
    let all = l.marked();
    assert!(all.len() > 9 && !all.contains(&first), "{all:?}");
    l.b.open("city:map", false);
    say(&mut l, &[]);
    assert_eq!((&there(&l)["gone"], l.number(), home(&l), l.next()), (&Value::Null, json!([0, 30]), json!(30), Some(first)));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Marked from afar it is only his: where he stands then is not where it lies.
#[test]
fn who_is_not_there_tells_nobody_of_a_place() {
    let state = Folder::new("state-find-far");
    let mut l = life(&state, Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell(); l.b.host.step(800);
    let his = "9999999999999999";
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", his, { "kind": "cat", "chart": "surface", "x": 200, "y": 100 }]] })).unwrap();
    l.b.host.step(2500);
    l.at.x += 1.0; l.tell(); l.b.host.step(400);
    l.b.host.hub().page("collect", "mark", &json!({ "id": his, "got": true }).to_string()).unwrap();
    l.b.host.step(1000);
    drop(l);
    let ends: Vec<_> = std::fs::read_dir(state.0.join("me/tracks")).unwrap().flatten().flat_map(|f| { let r = track::read(&std::fs::read_to_string(f.path()).unwrap()).unwrap(); r.ends.iter().map(|e| (e.end["id"].clone(), track::sent(&r.head, e))).collect::<Vec<_>>() }).collect();
    assert_eq!(ends, [(json!(his), None)]);
}

/// A way that somebody else has walked leads him, spot after spot; put off, that way is told, and another one takes its place.
#[test]
fn a_way_of_others_leads_and_can_be_put_off() {
    let mut l = life(&Folder::new("state-others-way"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell();
    l.b.host.step(800);
    let to = name(l.next().unwrap());
    let way = "00000000000000aa-00000000000000bb";
    let (x, y) = (l.at.x, l.at.y);
    let spots: Vec<serde_json::Value> = (1..60).map(|i| json!({ "chart": "surface", "grid": 1, "x": if i < 30 { x + i as f64 } else { x + 30.0 }, "y": if i < 30 { y } else { y + (i - 30) as f64 } })).collect();
    let give = |l: &mut Life, id: &str, spots: &[serde_json::Value]| { l.b.host.hub().led_by_others([(to.clone(), json!({ "id": id, "spots": spots }))].into()); l.tell(); l.b.host.step(1000); };
    give(&mut l, way, &spots);
    let led = |l: &Life| l.b.read("led@1").unwrap();
    assert_eq!((&led(&l)["to"], &led(&l)["way"]), (&json!(to), &json!(way)));
    // On along it, he is still on it after the corner.
    for i in [15usize, 29, 45] { (l.at.x, l.at.y) = (spots[i]["x"].as_f64().unwrap(), spots[i]["y"].as_f64().unwrap()); l.tell(); l.b.host.step(400); }
    assert_eq!(led(&l)["way"], json!(way));
    assert!(l.b.host.hub().refused().is_empty());
    l.b.key("collect", "later");
    assert_eq!(l.b.host.hub().refused(), [(to.clone(), way.to_string())]);
    // His own way there goes before those of others.
    l.b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["ways", "0123456789abcdef", { "to": to, "at": 1, "spots": [{ "chart": "surface", "x": x + 9.0, "y": y }] }]] })).unwrap();
    assert_eq!(l.b.host.hub().maps.ways().ways.len(), 1, "what others walked is not among his");
}

/// The first minutes with a new game, on a slow server: the map is still being fetched, and he may stand on the part that is not here. He reads
/// that, and not that he is being looked for, until the last of it has come.
#[test]
fn not_found_while_the_map_still_comes() {
    let game = format!("{CITY}[[data]]\nid = \"map\"\nfrom = \"https://example.org/missing\"\nlist = \"map.txt\"\nwhole = true\n");
    let mut l = life_in(&game, &Folder::new("state-loading"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell();
    l.b.host.step(800);
    let texts = |l: &Life| -> Vec<String> { l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).collect() };
    let has = |l: &Life, t: &str| texts(l).iter().any(|s| s.contains(t));
    let list = |l: &Life, files: &[u8]| { let mut h = l.b.host.hub(); h.slots.get_mut("city").unwrap().store.set("map.txt", Some(files)).unwrap(); h.made("city", "map.txt"); };
    list(&l, b"1.png\tm/1.png\n2.png\tm/2.png\n");
    l.b.fact("city", "position@1", None);
    for _ in 0..40 { l.b.host.step(100); }
    assert!(has(&l, "正在下载地图") && !has(&l, "正在定位") && !has(&l, "%"), "{:?}", texts(&l));
    // Where somebody has measured the map, he reads how much of it is here, as on the program's page: half of it, if it is twice what has come.
    { let mut h = l.b.host.hub(); let here = h.got("city"); assert!(here > 0); h.map_weighs(Some(here * 2)); }
    for _ in 0..20 { l.b.host.step(100); }
    assert!(has(&l, "正在下载地图 50%"), "{:?}", texts(&l));
    l.b.web.1.store(true, std::sync::atomic::Ordering::Relaxed);
    for _ in 0..90 { l.b.host.step(1000); if !has(&l, "正在下载地图") { break } }
    assert!(has(&l, "正在定位") && !has(&l, "正在下载地图"), "{:?}", texts(&l));
    // With all of the map here he is still not found after a while: then it is the place, and he reads what helps. The time of the download
    // does not count for that.
    for _ in 0..5 { l.b.host.step(1000); }
    assert!(has(&l, "正在定位") && !has(&l, "认不出"), "{:?}", texts(&l));
    for _ in 0..5 { l.b.host.step(1000); }
    assert!(has(&l, "这里认不出位置，换个地方会自动接上") && !has(&l, "正在定位"), "{:?}", texts(&l));
}

/// Where nobody sees him any more, in a house, he is told what comes next on that way, and says himself when he has done it.
#[test]
fn step_by_step_without_a_position() {
    let mut l = life(&Folder::new("state-by-hand"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    l.tell();
    l.b.host.step(800);
    let to = name(l.next().unwrap());
    let texts = |l: &Life| -> Vec<String> { l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).collect() };
    let has = |l: &Life, t: &str| texts(l).iter().any(|s| s == t);
    let spots: Vec<Value> = (1..60).map(|i| json!({ "chart": "surface", "grid": 1, "x": 60 + i.min(30), "y": 60 + (i - 30).max(0) })).collect();
    l.b.host.hub().led_by_others([(to, json!({ "id": "00000000000000aa", "spots": spots }))].into());
    l.tell();
    l.b.host.step(1000);
    assert!(l.arrow().is_some() && !has(&l, "下一步"), "{:?}", texts(&l));
    l.b.fact("city", "position@1", None);
    for _ in 0..20 { l.b.host.step(100); }
    assert!(l.arrow().is_some() && !has(&l, "下一步"), "a moment without a position is no matter: {:?}", texts(&l));
    for _ in 0..15 { l.b.host.step(100); }
    assert!(l.arrow().is_none() && l.metres().is_empty() && has(&l, "右转") && has(&l, "下一步"), "{:?}", texts(&l));
    // At the end he is told to look around, and can mark it.
    for _ in 0..4 { if !has(&l, "就在附近") { l.b.key("collect", "next"); l.b.host.step(300); } }
    assert!(has(&l, "就在附近") && has(&l, "已收集") && !has(&l, "下一步"), "{:?}", texts(&l));
    l.tell();
    l.b.host.step(400);
    assert!(l.arrow().is_some() && !has(&l, "就在附近"), "{:?}", texts(&l));
}

/// What players say of the place he is led to stands beside the game all the way: from afar the most useful of it, once he is close the
/// map's photo and two of them, and the key opens the rest. Where nothing is said and the map has no way there, nothing stands there from
/// afar; and who wants it only once he is close sets that.
#[test]
fn what_players_say_of_the_place() {
    let mut l = life(&Folder::new("state-said"), Player { x: 10.0, y: 60.0, turn: 40.0, below: false });
    l.tell();
    l.b.host.step(800);
    let (id, far) = (l.next().unwrap(), l.arrow().unwrap().1);
    assert!(far > 25.0, "{far} m: from afar");
    let card = |l: &Life| l.b.panels().into_iter().find(|p| p.id == "photo");
    let texts = |l: &Life| card(l).map(|p| p.texts().map(String::from).collect::<Vec<_>>());
    assert!(card(&l).is_none(), "nothing is said there: {:?}", texts(&l));
    let voice = |by: &str, words: &str| buoy::hub::Voice { who: by.into(), by: by.into(), words: words.into() };
    l.b.host.hub().voices([(name(id), vec![voice("甲", "在长椅后面"), voice("乙", "晚上才亮"), voice("丙", "要先开门")])].into());
    l.b.host.step(400);
    assert_eq!(texts(&l), Some(vec!["甲".into(), "在长椅后面".into(), "还有 2 条".into()]), "from afar the most useful one, and how many more the key opens");
    assert!(card(&l).unwrap().images().next().is_none() && card(&l).unwrap().pieces.iter().any(|p| matches!(p, buoy::overlay::Piece::Key(k, press) if k == "near" && !press.is_empty())));
    // How much of it stands there by itself he says for the way and for close by, each for itself.
    let set = |l: &mut Life, id: &str, v: &str| { l.b.host.hub().set_setting("collect", id, v).unwrap(); l.b.host.step(400); };
    let photo = format!("photos/{id:03}.jpg");
    set(&mut l, "far", "none");
    assert!(card(&l).is_none(), "nothing on the way: {:?}", texts(&l));
    set(&mut l, "far", "photo");
    assert!(card(&l).unwrap().images().any(|i| i == photo) && texts(&l).unwrap().len() == 3, "the picture on the way too, and no more words for it: {:?}", texts(&l));
    set(&mut l, "far", "text");
    assert!(card(&l).unwrap().images().next().is_none());
    l.walk();
    let t = texts(&l).unwrap();
    assert!(card(&l).unwrap().images().any(|i| i == photo) && t.iter().any(|t| t == "晚上才亮") && !t.iter().any(|t| t == "要先开门") && t.last().unwrap() == "还有 1 条", "close: {t:?}");
    set(&mut l, "near", "text");
    assert!(card(&l).unwrap().images().next().is_none() && texts(&l).unwrap() == t, "close by in words alone, and the same words: {:?}", texts(&l));
    set(&mut l, "near", "none");
    assert!(card(&l).is_none(), "{:?}", texts(&l));
    set(&mut l, "near", "photo");
    // The key opens all of it where the card stands: at the right, as the plugin has it, and then where he has dragged it.
    let opens = |l: &Life| { l.b.host.hub().own_key("near"); l.b.host.hub().wish().unwrap().at.unwrap() };
    let first = opens(&l);
    assert!(first["side"] == 1.0 && first["down"] == 0.0 && first["x"].as_f64().unwrap() > 0.9 && (first["y"].as_f64().unwrap() - 0.14).abs() < 0.01, "{first}");
    l.b.host.hub().put("collect", "photo", Some(buoy::overlay::Own { x: -0.5, y: 0.1, ..Default::default() })).unwrap();
    let then = opens(&l);
    assert!(then["x"].as_f64().unwrap() < first["x"].as_f64().unwrap() - 0.2 && (then["y"].as_f64().unwrap() - 0.24).abs() < 0.01, "{first} {then}");
    // What is said goes away: the card is the map's alone again.
    l.b.host.hub().voices(Default::default());
    l.b.host.step(400);
    assert!(texts(&l).is_some_and(|t| !t.iter().any(|t| t == "在长椅后面" || t.starts_with("还有"))), "{:?}", texts(&l));
}
