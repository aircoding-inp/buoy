//! The plugin "collect" on a made-up city: 30 places, one of its two charts below ground.
mod bench;
use bench::*;
use buoy::hub::Game;
use buoy::words::For;
use serde_json::{Value, json};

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

#[derive(Clone, Copy)]
struct Player { x: f64, y: f64, turn: f64, below: bool }
impl Player { fn chart(&self) -> &'static str { if self.below { "tower-sewer" } else { "surface" } } }

struct Life { b: Bench, at: Player, arrow: Vec<f64>, metres_bad: u32, unled: u32, photo: Vec<bool>, _city: Folder, _collect: Folder }

fn life(state: &Folder, at: Player) -> Life {
    let screen = Screen::new((1920, 1080), Box::new(|_, _| [90; 3]));
    let mut b = Bench::new(state, screen, For::Developer, Some(BEGIN));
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
    let me = b.host.puppet(CITY, &city.0).unwrap();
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
    fn number(&self) -> Value { self.b.page("collect", "choice@1")["number"].clone() }
    fn choose(&mut self, what: &str, id: &str, on: bool) { self.b.host.hub().page("collect", what, &json!({ "id": id, "on": on }).to_string()).unwrap(); self.b.host.step(200); }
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
    l.choose("area", "harbour", false);
    assert_eq!(before - lefts(&l), PLACES.iter().filter(|p| p.2 == 1 && !got.contains(&p.0)).count() as u64);
    l.choose("kind", "cat", false);
    let left = l.marked();
    assert!(!left.is_empty() && !left.iter().any(|id| PLACES.iter().any(|p| p.0 == *id && (p.2 == 1 || p.1 == 3))), "{left:?}");

    // Only places below are left: first to the entrance, then below ground.
    l.choose("area", "tower", false);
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
    l.choose("area", "tower", true);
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

/// What the game shows counts like a key pressed, until the player says no.
#[test]
fn what_the_game_shows() {
    let state = Folder::new("state-shown");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>();
    let show = |l: &mut Life, left: &[u16], taken: &[u16]| { l.b.fact("city", "taken@1", Some(json!({ "left": ids(left), "taken": ids(taken) }))); l.b.host.step(400); };
    let got = |l: &Life| -> Vec<String> { serde_json::from_slice(&l.b.host.hub().slots["collect"].store.get("got").unwrap()).unwrap() };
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
    assert_eq!(got(&l), ids(&[first, 5, 2]));
    l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P007"]}"#).unwrap();
    l.b.host.step(400);
    // One far off whose sign he comes to see, for a while: it was marked by mistake. If he marks it again it stays.
    show(&mut l, &[2, 3, 7], &[first, 5]);
    assert_eq!(got(&l), ids(&[first, 5, 2, 7]));
    l.b.host.step(2000);
    assert_eq!((got(&l), l.number()), (ids(&[first, 5, 2]), json!([3, 30])));
    let told = |l: &Life| l.b.panels().iter().flat_map(|p| p.texts().map(String::from).collect::<Vec<_>>()).find(|t| t.contains("已放回"));
    assert!(told(&l).is_some_and(|t| t.starts_with("「木箱」还没收集，已放回")), "{:?}", told(&l));
    l.b.host.hub().page("collect", "import", r#"{"collectedIds":["P007"]}"#).unwrap();
    for left in [&[2, 3][..], &[2, 3, 7]] { show(&mut l, left, &[first, 5]); l.b.host.step(4000); }
    assert_eq!(got(&l), ids(&[first, 5, 2, 7]));
    l.b.host.hub().page("collect", "back", &json!({ "id": name(5) }).to_string()).unwrap();
    show(&mut l, &[3], &[first, 5, 2]);
    assert_eq!(got(&l), ids(&[first, 2, 7]));
    drop(l);
    let mut l = life(&state, at);
    show(&mut l, &[3, 7], &[first, 5, 2, 8]);
    assert_eq!(got(&l), ids(&[first, 2, 7, 8]));
    // Taken back with the key it stays so, until the game has shown it and shows it no more.
    l.tell();
    l.b.host.step(400);
    let next = l.next().unwrap();
    l.b.key("collect", "collect");
    assert_eq!(got(&l), ids(&[first, 2, 7, 8, next]));
    l.b.key("collect", "undo");
    show(&mut l, &[3], &[first, 2, 8, next]);
    assert_eq!(got(&l), ids(&[first, 2, 7, 8]));
    show(&mut l, &[3, next], &[first, 2, 8]);
    show(&mut l, &[3], &[first, 2, 8, next]);
    assert_eq!(got(&l), ids(&[first, 2, 7, 8, next]));
    assert!(l.b.host.hub().reports.is_empty(), "{}", l.b.host.summary());
}

/// Fault 20: a chest that was never opened was marked. Its sign brings it back, but not the sign that has yet to go.
#[test]
fn what_was_marked_by_mistake() {
    let state = Folder::new("state-mistake");
    let show = |l: &mut Life, left: &[u16], taken: &[u16]| { let ids = |all: &[u16]| all.iter().map(|i| name(*i)).collect::<Vec<_>>(); l.b.fact("city", "taken@1", Some(json!({ "left": ids(left), "taken": ids(taken) }))); l.b.host.step(300); };
    let got = |l: &Life| -> Vec<String> { serde_json::from_slice(&l.b.host.hub().slots["collect"].store.get("got").unwrap_or(&b"[]".to_vec())).unwrap() };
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
    for k in KINDS { l.choose("kind", k.0, false); }
    l.choose("kind", "rumour", true);
    assert_eq!((l.number(), tower(&l), l.b.page("collect", "home@1")["number"].clone()), (json!([0, 31]), (json!(13), json!(1)), json!(1)));
    assert!(texts(&l).contains(&"约 15 米".to_string()) && texts(&l).contains(&"招聘启事".to_string()) && l.arrow().is_some(), "{:?}", texts(&l));
    // Now it may be anywhere around him.
    l.at.y = 55.0;
    l.tell();
    l.b.host.step(400);
    assert!(texts(&l).iter().any(|t| t.contains("就在附近")) && l.arrow().is_none(), "{:?}", texts(&l));
    l.b.key("collect", "collect");
    assert_eq!(l.number(), json!([1, 31]));
    l.choose("kind", "rumour", false);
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
    assert_eq!(said(&mut l, "\u{feff}{\"P001\":true,\"P003\":false,\"P004\":true,\"P091\":true,\"XX99\":true,\"__notes\":{\"P004\":\"n\"},\"__scheme\":\"v1\"}"), "加入了 3 处");
    assert_eq!(said(&mut l, r#"{"__scheme":"v1","P001":false,"P004":true}"#), "里面的都已经收集过了");
    assert_eq!(l.number(), json!([3, 30]));
    let out = file(&l).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), json!({ "__scheme": "v1", "P001": true, "P002": true, "P004": true, "P091": true, "XX99": true }));

    // Several are taken out at once, and put back as they were.
    let recent = |l: &Life| l.b.page("collect", "choice@1")["recent"].clone();
    let page = |l: &mut Life, id: &str, value: &str| { l.b.host.hub().page("collect", id, value).unwrap(); l.b.host.step(200); l.b.host.hub().slots.get_mut("collect").unwrap().pages.remove("said@1").map(|p| serde_json::from_str::<Value>(&p).unwrap()["text"].as_str().unwrap().to_string()) };
    let before = recent(&l);
    assert_eq!(page(&mut l, "back", r#"{"ids":["P001","P004","P020"]}"#).unwrap(), "移除了 2 处");
    assert_eq!((l.number(), recent(&l).as_array().unwrap().len()), (json!([1, 30]), 1));
    assert_eq!(page(&mut l, "restore", "{}").unwrap(), "恢复了 2 处");
    assert_eq!((l.number(), recent(&l)), (json!([3, 30]), before));
    assert_eq!((page(&mut l, "restore", "{}"), file(&l).unwrap()), (None, out.clone()));

    let mut l = life(&two, at);
    has(&mut l, numbers);
    assert_eq!(said(&mut l, &out), "加入了 3 处");
    assert_eq!((l.number(), file(&l).unwrap()), (json!([3, 30]), out));
}

/// It is added to what is known, and nothing in it is lost, not even what the map does not know. One of them can be taken back.
#[test]
fn progress_of_another_program() {
    let state = Folder::new("state-progress");
    let at = Player { x: 38.0, y: 34.0, turn: 0.0, below: false };
    let first = r#"{"collectedIds":["P002","XX99","P001"],"laterIds":["P003"],"other":1}"#;
    let stored = |l: &Life, key: &str| -> Value { serde_json::from_slice(&l.b.host.hub().slots["collect"].store.get(key).unwrap()).unwrap() };
    let import = |l: &mut Life, text: &str| { l.b.host.hub().page("collect", "import", text).unwrap(); l.b.host.step(200); };
    let mut l = life(&state, at);
    l.b.host.step(200);
    import(&mut l, first);
    l.tell();
    l.b.host.step(400);
    assert_eq!((l.number(), stored(&l, "got"), stored(&l, "later")), (json!([2, 30]), json!(["P002", "XX99", "P001"]), json!(["P003"])));
    assert!(!l.marked().iter().any(|id| [1, 2, 3].contains(id)), "{:?}", l.marked());
    l.walk();
    let id = l.next().unwrap();
    l.b.key("collect", "collect");
    drop(l);

    // The same file again changes nothing.
    let mut l = life(&state, at);
    l.b.host.step(200);
    import(&mut l, first);
    assert_eq!((l.number(), stored(&l, "got")), (json!([3, 30]), json!(["P002", "XX99", "P001", name(id)])));

    // A newer one adds only what is new.
    import(&mut l, r#"{"collectedIds":["P001","P012"]}"#);
    assert_eq!((l.number(), stored(&l, "got")), (json!([4, 30]), json!(["P002", "XX99", "P001", name(id), "P012"])));

    let recent = |l: &Life| l.b.page("collect", "choice@1")["recent"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["at"].as_u64().unwrap() > BEGIN)).collect::<Vec<_>>();
    assert_eq!(recent(&l), [("P012".to_string(), false), (name(id), true), ("P001".into(), false), ("P002".into(), false)]);
    l.b.host.hub().page("collect", "back", &json!({ "id": name(id) }).to_string()).unwrap();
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
    l.choose("kind", "chest_wood", false);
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

#[test]
fn a_game_without_photos_has_no_key_for_them() {
    let l = life(&Folder::new("state-photos"), Player { x: 60.0, y: 60.0, turn: 0.0, below: false });
    let has = || { let h = l.b.host.hub(); let [key, button] = [h.keys().iter().any(|k| k.2 == "photo"), h.touches().iter().any(|k| k.1 == "photo")]; assert_eq!(key, button, "a phone has it too"); key };
    assert!(!has() && l.b.host.hub().keys().len() == 5);
    l.b.fact("city", "photos@1", Some(json!({})));
    assert!(has());
    l.b.fact("city", "photos@1", None);
    assert!(!has());
}
