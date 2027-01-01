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

struct Set { b: Bench, _state: Folder, dir: Folder }
/// The player lets everybody fetch.
fn set() -> Set {
    let state = Folder::new("state-strangers");
    let b = Bench::new(&state, Screen::new((1920, 1080), Box::new(|x, _| [if x < 162 { 40 } else { 200 }; 3])), For::Player, Some(BEGIN));
    b.host.hub().options.ours = false;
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
    s.b.host.hub().options.ours = true;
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
