//! What a plugin that somebody else has made may do, and what it may not.
mod bench;
use bench::*;
use buoy::overlay::{Panel, Piece};
use buoy::contract::{Area, Corner};
use buoy::hub::Me;
use buoy::words::For;
use serde_json::json;
use std::sync::Arc;

fn toml(id: &str, more: &str) -> String { format!("id = \"{id}\"\nname = \"x\"\nversion = \"1.0\"\ninterface = \"0.3\"\n{more}\n") }
const SOURCE: &str = "[[data]]\nid = \"d\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"";
fn position(x: f64) -> serde_json::Value { json!({ "chart": "surface", "floor": "", "or": [], "x": x, "y": 0.0, "turn": 0.0, "sure": 1.0 }) }

struct Set { b: Bench, _state: Folder, dir: Folder }
/// Only "silver" is ours; the player lets everybody fetch.
fn set() -> Set {
    let state = Folder::new("state-strangers");
    let b = Bench::new(&state, Screen::new((1920, 1080), Box::new(|x, _| [if x < 162 { 40 } else { 200 }; 3])), For::Player, Some(BEGIN));
    b.host.hub().options.ours = Some(["silver".to_string()].into());
    for id in ["silver", "p", "a", "z"] { b.host.hub().options.agreed.insert(id.into()); }
    Set { b, _state: state, dir: Folder::new("strangers") }
}
impl Set {
    fn load(&mut self, id: &str, more: &str) -> Result<Me, String> { let d = self.dir.0.clone(); self.b.host.puppet(&toml(id, more), &d) }
    fn asked(&self) -> Vec<String> { self.b.web.0.lock().unwrap().clone() }
    /// The plugin writes this list itself, as with `store.set`, and asks for what is on it.
    fn makes_a_list(&mut self, id: &str) {
        self.b.host.hub().slots.get_mut(id).unwrap().store.set("files.txt", Some(b"a\tx?seen=secret\nb\tx\tpost\t\"secret\"\n")).unwrap();
        self.b.host.hub().made(id, "files.txt");
        for n in ["a", "b"] { let _ = self.b.host.hub().ask_file(id, n); }
        self.b.host.step(5_000);
    }
}

/// With a list of its own making it could put whatever it has read into an address, or into what is sent along.
#[test]
fn a_stranger_makes_up_no_address() {
    for whole in ["", "\nwhole = true"] {
        let mut s = set();
        // The list is not in the package, so nobody can see before what would be asked for.
        if s.load("p", &format!("{SOURCE}{whole}")).is_ok() { s.makes_a_list("p"); }
        assert!(s.asked().is_empty(), "a stranger has sent what it wanted: {:?}", s.asked());
        // With one that is there, its own does not count.
        s.dir.put("files.txt", b"c\tp/c.bin\n");
        s.load("p", &format!("{SOURCE}{whole}")).unwrap();
        s.makes_a_list("p");
        let _ = s.b.host.hub().ask_file("p", "c");
        s.b.host.step(5_000);
        assert_eq!(s.asked(), ["https://example.org/d/p/c.bin"]);
    }
}
/// Ours fetch an index first and make their lists from it.
#[test]
fn ours_make_their_lists() {
    let mut s = set();
    s.load("silver", SOURCE).unwrap();
    s.makes_a_list("silver");
    assert!(s.asked().contains(&"https://example.org/d/x?seen=secret".to_string()), "{:?}", s.asked());
}
/// A list that the author's server gives could be another one for everybody, and every hour.
#[test]
fn a_stranger_fetches_no_list() {
    let mut s = set();
    if s.load("p", SOURCE).is_ok() { let _ = s.b.host.hub().ask_file("p", "photos/001.jpg"); s.b.host.step(5_000); }
    assert!(s.asked().is_empty(), "{:?}", s.asked());
    let why = s.load("p", SOURCE).unwrap_err();
    assert!(why.contains("files.txt"), "{why}");
    s.dir.put("files.txt", (0..5001).map(|i| format!("{i}\t{i}\n")).collect::<String>().as_bytes());
    assert!(s.load("p", SOURCE).unwrap_err().contains("5000"));
}

/// Where the player is, is said by the game's own plugin, or paths lead astray.
#[test]
fn a_stranger_does_not_say_what_the_games_plugin_says() {
    let mut s = set();
    for fact in ["position@1", "places@1", "taken@1", "map@1", "walking@1", "photos@1"] {
        assert!(s.load("a", &format!("gives = [\"{fact}\"]")).unwrap_err().contains(fact), "{fact}");
    }
    // One that brings a game says it of that game.
    s.load("a", "gives = [\"position@1\"]\n[game]\nid = \"g\"\nwindow = { class = \"C\", title = [\"T\"] }").unwrap();
    // And ours goes before it, whoever came first and whoever gives it now.
    s.b.fact("a", "position@1", Some(position(1.0)));
    s.load("silver", "gives = [\"position@1\"]\n[game]\nid = \"silver\"\nwindow = { class = \"C\", title = [\"S\"] }").unwrap();
    assert!(s.b.read("position@1").is_none(), "what the stranger said is gone");
    assert!(s.b.host.hub().publish("a", "position@1", Some(position(2.0).to_string()), false).unwrap_err().contains("silver"));
    s.b.fact("silver", "position@1", Some(position(3.0)));
    assert_eq!(s.b.read("position@1").unwrap()["x"], 3.0);
}
/// Facts of one's own need no word in names.md; whose they are can be seen by their names.
#[test]
fn facts_of_ones_own() {
    let mut s = set();
    s.load("a", "gives = [\"a.weather@1\"]").unwrap();
    s.load("p", "needs = [\"a.weather@1\"]").unwrap();
    s.b.fact("a", "a.weather@1", Some(json!({ "rain": true })));
    s.b.host.step(300);
    assert!(s.b.told("p").contains(&"fact a.weather@1 new".to_string()));
    assert!(s.load("z", "gives = [\"a.weather@1\"]").unwrap_err().contains("z."));
}

/// One match is enough for a screen to be open, so a second description could open it always.
#[test]
fn a_stranger_does_not_open_the_games_screens() {
    let mut s = set();
    let half = |left: u8, right: u8| png(24, 24, &(0..24 * 24).map(|i| if i % 24 < 12 { left } else { right }).collect::<Vec<_>>());
    s.dir.put("same.png", &half(40, 200));
    s.dir.put("other.png", &half(200, 40));
    let screen = |id: &str, file: &str| format!("[[screen]]\ngame = \"silver\"\nid = \"{id}\"\nlooks = [{{ at = [\"top-left\", 0.1, 0.1, 0.1, 0.1], file = \"{file}\", score = 0.3 }}]\n");
    let open = |s: &mut Set, id: &str| { s.b.host.step(1_000); s.b.host.hub().open.contains(id) };
    // Where nobody of ours says anything, it may.
    s.load("a", &(screen("walking", "same.png") + &screen("bag", "same.png"))).unwrap();
    assert!(open(&mut s, "silver:walking") && open(&mut s, "silver:bag"));
    s.load("silver", &screen("walking", "other.png")).unwrap();
    assert!(!open(&mut s, "silver:walking"), "ours says that it is closed");
    assert!(open(&mut s, "silver:bag"));
    s.b.host.remove("silver");
    assert!(open(&mut s, "silver:walking"));
}

/// Two on the same key: ours has it.
#[test]
fn ours_has_the_key() {
    let mut s = set();
    let key = "[[key]]\nid = \"k\"\nname = \"k\"\ndefault = \"Alt+C\"";
    s.load("a", key).unwrap();
    s.load("silver", key).unwrap();
    s.b.host.step(300);
    assert_eq!(s.b.host.hub().keys().iter().map(|k| k.1.clone()).collect::<Vec<_>>(), ["silver", "a"]);
}

/// Names that are folders or files of the program itself.
#[test]
fn names_that_are_taken() {
    let mut s = set();
    for id in ["own", "lock", "program", "buoy", "phone"] { assert!(s.load(id, "").is_err(), "{id}"); }
}

/// A picture is asked for as any file is.
#[test]
fn nor_by_a_picture() {
    let mut s = set();
    s.dir.put("files.txt", b"c\tp/c.bin\n");
    s.load("p", SOURCE).unwrap();
    s.makes_a_list("p");
    let at = Area { origin: Corner::TopLeft, x: 0.1, y: 0.1, w: 0.2, h: 0.2 };
    s.b.host.hub().show("p", Arc::new(Panel { id: "x".into(), at, movable: false, pieces: vec![Piece::Image("a".into(), "photo"), Piece::Image("https://example.org/?secret".into(), "photo")] }));
    s.b.host.step(60_000);
    assert!(s.asked().is_empty(), "{:?}", s.asked());
}
