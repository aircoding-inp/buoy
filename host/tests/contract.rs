//! The contract, sentence by sentence.
mod bench;
use bench::*;
use buoy::contract::{Area, Corner};
use buoy::files::Net;
use buoy::host::Host;
use buoy::hub::{Game, Me, Options, Order};
use buoy::manifest::Manifest;
use buoy::overlay::{Mark, Marks, Panel, Piece};
use buoy::words::For;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

const A: Area = Area { origin: Corner::TopLeft, x: 0.1, y: 0.1, w: 0.2, h: 0.2 };

/// A game whose whole picture is one grey that a test can change.
fn grey() -> (Screen, Arc<AtomicU32>) {
    let g = Arc::new(AtomicU32::new(50));
    let c = g.clone();
    (Screen::new((1920, 1080), Box::new(move |_, _| [c.load(Relaxed) as u8; 3])), g)
}
fn toml(id: &str, more: &str) -> String { format!("id = \"{id}\"\nname = \"x\"\nversion = \"1\"\ninterface = \"0.3\"\n{more}\n") }
fn place(n: f64) -> serde_json::Value { json!({ "chart": "surface", "floor": "", "or": [], "x": n, "y": 0.0, "turn": 0.0, "sure": 1.0 }) }
fn image_panel(id: &str, file: &str) -> Arc<Panel> { Arc::new(Panel { id: id.into(), at: A, movable: false, pieces: vec![Piece::Image(file.into(), "photo")] }) }
fn text_panel(id: &str, t: &str) -> Arc<Panel> { Arc::new(Panel { id: id.into(), at: A, movable: false, pieces: vec![Piece::Text(t.into(), "text")] }) }

struct Set { b: Bench, grey: Arc<AtomicU32>, _state: Folder, dir: Folder }
fn set(name: &str) -> Set {
    let state = Folder::new(&format!("state-{name}"));
    let (s, grey) = grey();
    let b = Bench::new(&state, s, For::Developer, Some(BEGIN));
    Set { b, grey, _state: state, dir: Folder::new(name) }
}
impl Set {
    fn puppet(&mut self, id: &str, more: &str) -> Me { let d = self.dir.0.clone(); self.b.host.puppet(&toml(id, more), &d).unwrap() }
}

// ------------------------------------------------------------------------------------------------------ waking and sleeping

#[test]
fn first_waking_later_ones_and_falling_asleep() {
    let mut s = set("wake");
    let pub_ = s.puppet("pub", "gives = [\"position@1\", \"items@1\"]");
    s.b.open("g:walking", true);
    s.b.open("g:hud", true);
    s.b.fact("pub", "position@1", Some(place(1.0)));
    s.b.fact("pub", "items@1", Some(json!({ "whole": false, "items": [] })));
    s.b.fact("pub", "items@1", None);
    let p = s.puppet("p", "needs = [\"position@1\", \"items@1\"]\nawake-on = [\"*:walking\"]\n[[key]]\nid = \"k\"\nname = \"k\"\ndefault = \"F9\"\n[[setting]]\nid = \"s\"\nname = \"s\"\ndefault = 1");
    s.b.host.hub().show("p", text_panel("x", "x"));
    s.b.told("p");
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["game  front", "screen g:hud open", "screen g:walking open", "fact position@1 new"], "at first it hears what is so");
    // Several changes, then asleep by a closing screen: that one still arrives.
    s.b.open("g:walking", false);
    assert!(s.b.host.hub().scene().panels.iter().all(|x| x.0 != "p"), "hidden");
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["screen g:walking closed"]);
    // Asleep: nothing of the world, but what the player does in the program. Keys go to the game.
    s.b.fact("pub", "position@1", None);
    s.b.open("g:bag", true);
    s.b.open("g:bag", false);
    s.b.open("g:map", true);
    s.b.host.hub().set_setting("p", "s", "2").unwrap();
    s.b.host.hub().page("p", "area", "{}").unwrap();
    s.b.host.hub().key("p", "k").unwrap();
    s.b.host.step(300);
    assert_eq!(s.b.told("p"), ["setting s 2", "page area {}"]);
    assert!(s.b.host.hub().keys().is_empty());
    s.b.screen.game(Game::Covered);
    s.b.host.step(300);
    s.b.host.hub().key("p", "k").unwrap();
    s.b.host.step(300);
    assert!(s.b.told("p").is_empty(), "no key while the game is not in front");
    s.b.screen.0.lock().unwrap().size = (1280, 720);
    s.b.screen.game(Game::Front);
    s.b.open("g:walking", true);
    s.b.host.hub().set_screen("g:walking", true);
    s.b.host.step(300);
    assert_eq!(s.b.told("p"), ["game  size", "screen g:map open", "screen g:walking open", "fact position@1 gone"], "what has changed since");
    s.b.screen.game(Game::Gone);
    s.b.host.step(300);
    assert_eq!(s.b.told("p"), ["game  gone", "screen g:hud closed", "screen g:map closed", "screen g:walking closed"], "it ends with all its screens");
    let _ = (pub_, p);
}

#[test]
fn timers_pause_and_ids_replace() {
    let mut s = set("timers");
    let p = s.puppet("p", "");
    s.b.host.hub().after(&p, "early", 200); // before the first waking
    s.b.screen.game(Game::Covered);
    s.b.host.step(1000);
    assert!(s.b.told("p").is_empty());
    s.b.screen.game(Game::Front);
    s.b.host.step(190);
    assert_eq!(s.b.told("p"), ["game  front"]);
    s.b.host.step(20);
    assert_eq!(s.b.told("p"), ["timer early"]);
    s.b.host.hub().after(&p, "t", 500);
    s.b.host.step(200);
    s.b.host.hub().set_game(Game::Covered, (1920, 1080));
    s.b.screen.game(Game::Covered);
    s.b.host.step(5000);
    assert_eq!(s.b.told("p"), ["game  covered"]);
    s.b.screen.game(Game::Front);
    s.b.host.hub().set_game(Game::Front, (1920, 1080));
    s.b.host.step(290);
    assert_eq!(s.b.told("p"), ["game  front"]);
    s.b.host.step(20);
    assert_eq!(s.b.told("p"), ["timer t"]);
    let mut h = s.b.host.hub();
    h.after(&p, "a", 100); h.after(&p, "a", 300); h.after(&p, "b", 100); h.cancel(&p, "b"); h.cancel(&p, "never there");
    drop(h);
    s.b.host.step(200);
    assert!(s.b.told("p").is_empty());
    s.b.host.step(200);
    assert_eq!(s.b.told("p"), ["timer a"]);
}

/// "a fact that was gone in between, also while the plugin slept, is told as `gone` and then `new`"
#[test]
fn a_loss_is_heard() {
    let mut s = set("loss");
    s.puppet("pub", "gives = [\"position@1\"]");
    s.puppet("p", "needs = [\"position@1\"]\nawake-on = [\"g:walking\"]");
    let new = |s: &Set, n: Option<f64>| s.b.fact("pub", "position@1", n.map(place));
    s.b.open("g:walking", true);
    new(&s, Some(1.0));
    s.b.host.step(10);
    s.b.told("p");
    for n in [Some(2.0), None, Some(3.0), Some(4.0)] { new(&s, n); }
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 gone", "fact position@1 new"], "handed over together");
    for n in [Some(5.0), None] { new(&s, n); }
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 gone"]);
    new(&s, Some(6.0));
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 new"]);
    s.b.open("g:walking", false);
    s.b.host.step(10);
    for n in [None, Some(7.0)] { new(&s, n); }
    s.b.host.step(10);
    s.b.open("g:walking", true);
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["screen g:walking closed", "screen g:walking open", "fact position@1 gone", "fact position@1 new"], "lost while it slept");
}

// ---------------------------------------------------------------------------------------------------------------- searches

#[test]
fn answers_belong_to_their_screen_and_waking() {
    let mut s = set("search");
    let p = s.puppet("p", "awake-on = [\"g:walking\", \"g:map\"]");
    let ask = |s: &Set, id: &str| s.b.host.hub().ask(&p, id, "", true, Box::new(|| Ok(vec![])));
    ask(&s, "in start");
    s.b.open("g:walking", true);
    s.b.host.step(1000);
    assert!(!s.b.told("p").iter().any(|t| t.starts_with("found")), "after waking, none asked before");
    ask(&s, "a");
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["found a"]);
    ask(&s, "b"); // running when the screen closes, the plugin stays awake
    s.b.host.step(5);
    s.b.open("g:map", true);
    s.b.open("g:walking", false);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:map open", "screen g:walking closed"]);
    assert!(s.b.host.hub().answer(&p, "b").is_err());
    ask(&s, "c"); // running while a window covers the game
    s.b.host.step(5);
    s.b.screen.game(Game::Covered);
    s.b.host.hub().set_game(Game::Covered, (1920, 1080));
    s.b.host.step(5);
    s.b.screen.game(Game::Front);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["game  covered", "game  front"]);
}

/// While a plugin is busy, a `found` replaces a waiting one of the same id; what it then reads is the newer answer.
#[test]
fn a_search_and_its_replacement() {
    let mut s = set("merge");
    let p = s.puppet("p", "");
    s.b.host.step(10);
    s.b.told("p");
    let mut h = s.b.host.hub();
    let at = |score: f32| -> buoy::hub::Work { Box::new(move || Ok(vec![buoy::atlas::Place { sheet: 0, x: 0.0, y: 0.0, scale: 1.0, turn: 0.0, score, runner_up: 0.0 }])) };
    h.ask(&p, "a", "", true, at(0.1));
    let first = h.job().unwrap(); // a thread has taken it
    h.ask(&p, "a", "", true, at(0.2));
    for j in [first, h.job().unwrap()] { let r = (j.work)(); h.found(&j.me, &j.id, j.asked, r); }
    drop(h);
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["found a"]);
    assert_eq!(s.b.host.hub().answer(&p, "a").unwrap()[0].score, 0.2);
}

/// Who asks again and again keeps its place among those that wait.
#[test]
fn a_replaced_search_keeps_its_turn() {
    let mut s = set("turn");
    let p = s.puppet("p", "");
    s.b.host.step(10);
    let mut h = s.b.host.hub();
    for id in ["a", "b", "a"] { h.ask(&p, id, "", false, Box::new(|| Ok(vec![]))); }
    assert_eq!([h.job().unwrap().id, h.job().unwrap().id], ["a", "b"]);
    assert!(h.job().is_none());
}

/// "Kept until the next answer of that id, or until 16 newer ones have come".
#[test]
fn numbered_searches_are_not_kept_for_ever() {
    let mut s = set("numbered");
    let p = s.puppet("p", "");
    s.b.host.step(10);
    for i in 0..500 { s.b.host.hub().ask(&p, &i.to_string(), "", true, Box::new(|| Ok(vec![]))); s.b.host.step(25); }
    let mut h = s.b.host.hub();
    let kept = (0..500).filter(|i| h.answer(&p, &i.to_string()).is_ok()).count();
    assert!(kept == 16 && h.answer(&p, "499").is_ok(), "{kept} of 500 answers are still kept");
}

// ----------------------------------------------------------------------------------------------------------------- watches

#[test]
fn watches() {
    let mut s = set("watch");
    let p = s.puppet("p", "");
    s.b.host.hub().watch(&p, "w", A, 100, 0.0, 0);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["game  front", "changed w"], "the first look, then nothing");
    s.grey.store(60, Relaxed); // differs by exactly 10
    s.b.host.step(300);
    assert!(s.b.told("p").is_empty());
    s.grey.store(61, Relaxed); // by 11 from the last reported one
    s.b.host.step(300);
    assert_eq!(s.b.told("p"), ["changed w"]);
    s.b.host.hub().watch(&p, "w", A, 100, 0.0, 0); // set again: a first look again
    s.b.host.step(300);
    assert_eq!(s.b.told("p"), ["changed w"]);
    s.b.screen.game(Game::Covered);
    s.b.host.step(500);
    s.b.screen.game(Game::Front);
    s.b.host.step(500);
    assert_eq!(s.b.told("p"), ["game  covered", "game  front", "changed w"], "after each waking");
    // At rest for as long as asked, the first time too.
    s.b.host.hub().unwatch(&p, "w");
    s.b.host.hub().watch(&p, "still", A, 100, 0.0, 300);
    s.b.host.step(250);
    assert!(s.b.told("p").is_empty());
    s.b.host.step(250);
    assert_eq!(s.b.told("p"), ["changed still"]);
    for i in 0..10 { s.grey.store(100 + i * 15, Relaxed); s.b.host.step(100); }
    assert!(s.b.told("p").is_empty(), "not while it moves");
    s.b.host.step(500);
    assert_eq!(s.b.told("p"), ["changed still"]);
}

/// Set again or removed while a change is queued.
#[test]
fn a_queued_change_goes_with_its_watch() {
    let mut s = set("queued");
    let p = s.puppet("p", "");
    s.b.host.step(10);
    s.b.told("p");
    s.b.host.hub().watch(&p, "w", A, 100, 0.0, 0);
    let mut h = s.b.host.hub();
    h.now += 100;
    let picture = |w: &buoy::hub::Want| { let at = w.at; buoy::picture::Shot { of: Arc::new(buoy::picture::Picture { at, px: vec![9; (at.w * at.h * 4) as usize] }), at } };
    let w = h.wants();
    assert_eq!(w.len(), 1);
    let all = w.into_iter().map(|w| { let p = buoy::hub::Copies::default().of(&w, picture(&w)); (w, Some(p)) }).collect();
    h.looked(all);
    h.unwatch(&p, "w");
    h.watch(&p, "w", A, 100, 0.0, 0);
    h.now += 100;
    let late = h.wants();
    h.watch(&p, "w", A, 100, 0.0, 0); // while the picture for the old one is being taken
    let all = late.into_iter().map(|w| { let p = buoy::hub::Copies::default().of(&w, picture(&w)); (w, Some(p)) }).collect();
    h.looked(all);
    drop(h);
    let id = "p".to_string();
    assert!(!s.b.host.hub().deliver(&id), "nothing is left to tell");
}

/// "Looks are at least `every-ms` apart."
#[test]
fn looks_are_at_least_every_ms_apart() {
    let mut s = set("apart");
    let p = s.puppet("p", "");
    s.b.host.step(150);
    s.b.host.hub().watch(&p, "w", A, 1000, 0.0, 0);
    s.b.host.step(1500);
    let at: Vec<u64> = s.b.screen.0.lock().unwrap().taken.iter().map(|t| t.0 - BEGIN).collect();
    assert!(at.windows(2).all(|w| w[1] - w[0] >= 1000), "looks at {at:?} ms");
}

/// All screens come from one picture, and in none of the two was the plugin's screen missing.
#[test]
fn changing_from_map_to_walking_does_not_put_to_sleep() {
    let mut s = set("change");
    let which = two_screens(&mut s);
    let p = s.puppet("p", "awake-on = [\"g:walking\", \"g:map\"]");
    s.b.host.hub().watch(&p, "quiet", Area { x: 1.0, ..A }, 100, 0.0, 0); // where nothing ever changes
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["game  front", "screen g:walking open", "changed quiet"]);
    which.store(1, Relaxed);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:walking closed", "screen g:map open"], "one way");
    which.store(0, Relaxed);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:map closed", "screen g:walking open"], "and back");
}

// ------------------------------------------------------------------------------------------------------------------- facts

#[test]
fn facts() {
    let mut s = set("facts");
    let me = s.puppet("pub", "gives = [\"position@1\", \"items@1\"]");
    let p = s.puppet("p", "needs = [\"position@1\"]");
    s.b.host.step(10);
    s.b.told("p");
    s.b.fact("pub", "position@1", Some(place(1.0)));
    s.b.host.step(10);
    s.b.fact("pub", "position@1", Some(place(1.0)));
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 new", "fact position@1 new"], "at every publish");
    s.b.fact("pub", "position@1", None);
    s.b.fact("pub", "position@1", None);
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 gone"]);
    s.b.fact("pub", "position@1", Some(place(1.0)));
    s.b.host.hub().publish("pub", "items@1", Some(json!({ "whole": true, "items": [] }).to_string()), true).unwrap();
    s.b.host.step(10);
    s.b.told("p");
    s.b.host.hub().stop("pub", "test");
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["fact position@1 gone"], "the publisher has stopped");
    assert!(s.b.read("items@1").is_some(), "kept");
    s.b.host.step(3000);
    // Without a proper end: what was written by then must be enough.
    let disk = Folder::new("disk-then");
    disk.put("facts.bin", &std::fs::read(s._state.0.join("facts.bin")).unwrap());
    let (again, _) = grey();
    let mut b = Bench::new(&disk, again, For::Developer, Some(BEGIN + 86_400_000));
    let q = b.host.puppet(&toml("q", "needs = [\"items@1\"]"), &s.dir.0).unwrap();
    b.host.step(10);
    assert_eq!(b.told("q"), ["game  front", "fact items@1 new"], "yesterday's fact");
    assert!(b.host.hub().facts["items@1"].at < BEGIN + 1000, "with the time it was published at");
    let _ = (me, p, q);
}

/// A plugin that knows from its own search whether the player walks needs no sign on the screen for that.
#[test]
fn a_screen_that_is_open_while_a_fact_is_there() {
    let mut s = set("fact-screen");
    let me = s.puppet("pub", "gives = [\"position@1\"]\n[[screen]]\ngame = \"g\"\nid = \"on-foot\"\nfact = \"position@1\"");
    let p = s.puppet("p", "needs = [\"position@1\"]\nawake-on = [\"*:on-foot\"]");
    s.b.host.step(10);
    s.b.told("p");
    s.b.fact("pub", "position@1", Some(place(1.0)));
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["game  front", "screen g:on-foot open", "fact position@1 new"]);
    s.b.fact("pub", "position@1", None);
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["screen g:on-foot closed", "fact position@1 gone"]);
    let _ = (me, p);
}

/// "Each fact of a game has one publisher; if two plugins offer it, the player chooses."
#[test]
fn what_the_wrong_publisher_said_goes_when_the_chosen_one_comes() {
    let mut s = set("two");
    s.b.host.hub().options.chosen.insert("position@1".into(), "b".into());
    s.puppet("a", "gives = [\"position@1\"]");
    s.b.fact("a", "position@1", Some(place(1.0)));
    s.puppet("b", "gives = [\"position@1\"]");
    assert_eq!(s.b.host.hub().publish("a", "position@1", Some(place(2.0).to_string()), false), Err("\"position@1\" is given by \"b\"".into()));
    let back = s.b.host.hub().publish("a", "position@1", None, false);
    s.b.host.step(60_000);
    assert_eq!(s.b.read("position@1"), None, "a can neither renew nor take it back ({back:?}), b has said nothing");
}

/// A plugin that waits for ever for its own needs holds back one that runs.
#[test]
fn a_publisher_that_never_starts_does_not_block_another() {
    let mut s = set("waiting");
    let (send, _orders) = std::sync::mpsc::channel::<Order>();
    let m = Manifest::read(&toml("a", "needs = [\"items@1\"]\ngives = [\"position@1\"]"), For::Developer).unwrap();
    let dir = s.dir.0.clone();
    s.b.host.hub().load(m, dir, 99, Some(send)).unwrap();
    s.puppet("b", "gives = [\"position@1\"]");
    let r = s.b.host.hub().publish("b", "position@1", Some(place(1.0).to_string()), false);
    assert_eq!(r, Ok(()), "a waits for items@1, which nobody gives");
}

/// Opening a large map takes seconds, and the page needs only the places.
#[test]
fn what_is_said_in_start_is_used_before_its_end() {
    let mut s = set("early");
    let dir = s.dir.0.clone();
    let ((send, _a), (other, _b)) = (std::sync::mpsc::channel::<Order>(), std::sync::mpsc::channel::<Order>());
    let load = |s: &mut Set, rest: &str, id: &str, life, send| { let m = Manifest::read(&toml(id, rest), For::Developer).unwrap(); s.b.host.hub().load(m, dir.clone(), life, Some(send)).unwrap() };
    let map = load(&mut s, "gives = [\"position@1\", \"places@1\", \"items@1\"]", "map", 98, send);
    load(&mut s, "needs = [\"position@1\", \"places@1\", \"items@1\"]", "a", 99, other);
    let mut h = s.b.host.hub();
    assert!(!h.deliver("a") && h.deliver("map") && !h.deliver("a"), "first the one that gives");
    h.publish("map", "items@1", Some(json!({ "whole": true, "items": [] }).to_string()), true).unwrap();
    assert!(!h.deliver("a"), "a kept fact may be old");
    h.publish("map", "places@1", Some(json!({ "file": "places.json", "version": "1" }).to_string()), false).unwrap();
    assert!(h.deliver("a"), "the places are there, the position comes when he plays");
    h.done(&map, Ok(()), (1.0, 1.0), 0);
}

/// "So the order in which plugins start does not matter", also when a fact was kept.
#[test]
fn a_kept_fact_and_the_files_of_its_publisher() {
    let mut s = set("kept");
    let places = json!({ "file": "places.json", "version": "1" }).to_string();
    let me = s.puppet("silver", "gives = [\"places@1\"]");
    s.b.host.hub().slot(&me).unwrap().store.set("places.json", Some(b"{}")).unwrap();
    s.b.host.hub().publish("silver", "places@1", Some(places), true).unwrap();
    let Set { b, _state: state, dir, .. } = s;
    drop(b);
    // The next day "collect" is loaded before "silver", and starts at once because the fact was kept.
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN + 86_400_000));
    b.host.puppet(&toml("collect", "needs = [\"places@1\"]"), &dir.0).unwrap();
    b.host.step(100);
    assert!(b.told("collect").contains(&"fact places@1 new".to_string()));
    let early = b.host.hub().ask_file("collect", "places.json").err().map(|e| e.why());
    b.host.puppet(&toml("silver", "gives = [\"places@1\"]"), &dir.0).unwrap();
    b.host.step(60_000);
    assert!(b.host.hub().ask_file("collect", "places.json").is_ok(), "now it is there");
    assert!(!b.told("collect").is_empty(), "its file was \"{}\"; now it is there, and collect hears nothing", early.unwrap());
}

/// "then it outlasts restarts, written within a few seconds of the last change"
#[test]
fn a_kept_fact_is_written_after_a_failure() {
    let mut s = set("disk");
    let me = s.puppet("pub", "gives = [\"items@1\"]");
    // The disk refuses for a moment.
    for f in ["facts.new", "pub/store.new"] { std::fs::create_dir_all(s._state.0.join(f)).unwrap(); }
    s.b.host.hub().publish("pub", "items@1", Some(json!({ "whole": true, "items": [] }).to_string()), true).unwrap();
    s.b.host.hub().slot(&me).unwrap().store.set("n", Some(b"1")).unwrap();
    s.b.host.hub().note_unwritten();
    s.b.host.step(3000);
    assert_eq!(s.b.host.hub().reports.len(), 2);
    for f in ["facts.new", "pub/store.new"] { std::fs::remove_dir(s._state.0.join(f)).unwrap(); }
    s.b.host.step(20_000);
    let Set { b, _state: state, .. } = s;
    drop(b);
    let b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    assert!(state.0.join("pub/store.bin").exists(), "the store is written as soon as it goes again");
    assert!(b.read("items@1").is_some(), "the kept fact is not");
}

// ------------------------------------------------------------------------------------------------------------------- files

const SOURCE: &str = "[[data]]\nid = \"d\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"\n";

#[test]
fn where_files_are_looked_for() {
    let mut s = set("files");
    let city = Folder::new("city");
    city.put("icons/a.png", b"city");
    city.put("icons/b.png", b"city");
    let me = s.b.host.puppet(&toml("city", "gives = [\"places@1\"]"), &city.0).unwrap();
    s.b.host.hub().slot(&me).unwrap().store.set("made", Some(b"city")).unwrap();
    s.dir.put("icons/a.png", b"own");
    let p = s.puppet("p", "needs = [\"places@1\"]");
    let read = |s: &Set, n: &str| s.b.host.hub().ask_file("p", n).map_err(|e| e.why()).and_then(|w| w.read());
    assert_eq!(read(&s, "icons/a.png").unwrap(), b"own");
    assert!(read(&s, "icons/b.png").is_err(), "the fact is not there yet");
    s.b.fact("city", "places@1", Some(json!({ "file": "x", "version": "1" })));
    assert_eq!(read(&s, "icons/b.png").unwrap(), b"city");
    assert_eq!(read(&s, "made").unwrap(), b"city");
    s.b.host.hub().slot(&p).unwrap().store.set("made", Some(b"own")).unwrap();
    assert_eq!(read(&s, "made").unwrap(), b"own");
    s.b.fact("city", "places@1", None);
    assert!(read(&s, "icons/b.png").is_err());
    assert!(s.b.web.0.lock().unwrap().is_empty());
}

/// He fetches a map in our window, with the game behind it or not even there: what has begun without places shows them on its page then.
#[test]
fn a_map_that_has_just_been_fetched_reaches_one_that_sleeps() {
    let mut s = set("fetched");
    s.b.screen.game(Game::Gone);
    s.puppet("city", "gives = [\"places@1\"]");
    s.puppet("p", "needs = [\"places@1\"]\nawake-on = [\"*:walking\"]");
    s.b.host.step(400);
    s.b.told("p");
    let map = |v: &str| Some(json!({ "file": "x", "version": v }));
    for v in ["1", "2"] {
        s.b.fact("city", "places@1", map(v));
        s.b.host.step(5);
        assert_eq!(s.b.told("p"), ["fact places@1 new"]);
    }
    s.b.screen.game(Game::Front);
    s.b.open("g:walking", true);
    s.b.host.step(400);
    assert!(!s.b.told("p").iter().any(|t| t.starts_with("fact")), "it has heard of it");
}

#[test]
fn panels_do_not_wait_for_images() {
    let mut s = set("panels");
    s.dir.put("files.txt", b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n");
    let p = s.puppet("silver", SOURCE); // the bench has agreed for "silver"
    s.b.host.step(10);
    let on = |s: &Set| s.b.panels().iter().map(|p| p.to_string().split(": ").nth(1).unwrap_or("").to_string()).collect::<Vec<_>>();
    let at = |s: &Set, name: &str| s.b.host.hub().scene().pictures.get(&("silver".to_string(), name.to_string())).map(|p| p.0);
    s.b.host.hub().show("silver", text_panel("a", "old"));
    s.b.told("silver");
    s.b.host.hub().show("silver", image_panel("a", "1.jpg"));
    assert_eq!(on(&s), ["photo [1.jpg]"], "at once; whoever draws it leaves out what is not there");
    assert_eq!(at(&s, "1.jpg"), None);
    let drawn = s.b.host.hub().drawn;
    s.b.host.step(4000);
    let first = at(&s, "1.jpg");
    assert!(first.is_some() && s.b.host.hub().drawn > drawn);
    assert!(s.b.told("silver").is_empty(), "the plugin need not know");
    s.b.host.hub().show("silver", image_panel("a", "3.jpg"));
    assert!(s.b.host.hub().reports.iter().any(|r| r.plugin == "silver" && r.text.starts_with("panel a: no file \"3.jpg\"")));
    assert_eq!(at(&s, "1.jpg"), None, "nothing shows it any more");
    // One the plugin makes itself, and makes anew.
    let make = |s: &Set, name: &str, to: &[u8]| { let mut h = s.b.host.hub(); h.slot(&p).unwrap().store.set(name, Some(to)).unwrap(); let before = h.drawn; h.made("silver", name); h.drawn > before };
    assert!(make(&s, "3.jpg", b"one"));
    let one = at(&s, "3.jpg");
    assert!(one.is_some() && !make(&s, "3.jpg", b"one") && !make(&s, "other", b"two") && at(&s, "3.jpg") == one);
    assert!(make(&s, "3.jpg", b"two") && at(&s, "3.jpg") > one);
    // What is fetched for something else changes nothing here.
    let drawn = |s: &Set| s.b.host.hub().drawn;
    let (before, two) = (drawn(&s), at(&s, "3.jpg"));
    assert!(s.b.host.hub().ask_file("silver", "2.jpg").is_err());
    s.b.host.step(4000);
    assert_eq!(s.b.told("silver"), ["file 2.jpg here"]);
    assert_eq!((drawn(&s), at(&s, "3.jpg")), (before, two));
    s.b.host.hub().hide(&p, "a");
    assert!(on(&s).is_empty() && s.b.host.hub().scene().pictures.is_empty());
    let marks = |image: &str, n: usize| Marks { chart: "c".into(), path: false, veil: None, items: (0..n).map(|_| Mark { x: 0.0, y: 0.0, image: image.into(), look: "stop" }).collect() };
    s.b.host.hub().marks(&p, "m", marks("", 2));
    assert_eq!(s.b.marks_on("c").len(), 2);
    s.b.host.hub().marks(&p, "m", marks("", 0));
    assert_eq!(s.b.marks_on("c").len(), 0);
}

/// The game's plugin has the picture, and says nothing while a menu is open.
#[test]
fn a_picture_that_lies_with_a_publisher() {
    let mut s = set("lies");
    let city = Folder::new("lies-city");
    city.put("a.png", b"a");
    s.b.host.puppet(&toml("city", "gives = [\"position@1\"]"), &city.0).unwrap();
    s.puppet("p", "needs = [\"position@1\"]\nawake-on = [\"g:walking\"]");
    s.b.open("g:walking", true);
    s.b.host.hub().show("p", image_panel("a", "a.png"));
    let at = |s: &Set| s.b.host.hub().scene().pictures.values().map(|p| p.0).collect::<Vec<_>>();
    assert!(at(&s).is_empty());
    s.b.fact("city", "position@1", Some(place(1.0)));
    let first = at(&s);
    assert_eq!(first.len(), 1);
    s.b.fact("city", "position@1", None);
    s.b.open("g:walking", false);
    s.b.open("g:walking", true);
    assert_eq!(at(&s), first);
    // Its plugin is loaded again: the picture may be another one now.
    s.b.host.puppet(&toml("city", "gives = [\"position@1\"]"), &city.0).unwrap();
    assert!(at(&s).len() == 1 && at(&s) > first);
}

/// What is read when this picture is drawn.
fn seen(h: &Host, plugin: &str, name: &str) -> Option<Vec<u8>> { h.hub().scene().pictures.get(&(plugin.to_string(), name.to_string())).map(|p| p.1.read().unwrap()) }
/// As `store.set` does.
fn make(h: &Host, me: &Me, name: &str, to: Option<&[u8]>) { let mut h = h.hub(); h.slot(me).unwrap().store.set(name, to).unwrap(); h.made(&me.id, name); }
fn items() -> serde_json::Value { json!({ "whole": false, "items": [] }) }

/// "Made anew with `store.set`, it is drawn anew", "left out while the file is not there": also when it lies with another plugin.
#[test]
fn a_picture_that_becomes_another_one() {
    let mut s = set("another");
    let (a, b, q) = (Folder::new("a"), Folder::new("b"), Folder::new("q"));
    let p = s.b.host.puppet(&toml("a", "gives = [\"items@1\"]"), &a.0).unwrap();
    s.b.host.puppet(&toml("q", "needs = [\"items@1\"]"), &q.0).unwrap();
    make(&s.b.host, &p, "i.png", Some(b"one"));
    s.b.fact("a", "items@1", Some(items()));
    s.b.host.hub().show("q", image_panel("a", "i.png"));
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"one");
    // While the publisher says nothing it stays; made anew meanwhile, it comes with the fact.
    s.b.fact("a", "items@1", None);
    make(&s.b.host, &p, "i.png", Some(b"two"));
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"one");
    s.b.fact("a", "items@1", Some(items()));
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"two");
    make(&s.b.host, &p, "i.png", None);
    assert_eq!(seen(&s.b.host, "q", "i.png"), None);
    // Loaded again it makes it before it publishes, now without a break in between.
    make(&s.b.host, &p, "i.png", Some(b"three"));
    let p = s.b.host.puppet(&toml("a", "gives = [\"items@1\"]"), &a.0).unwrap();
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"three");
    make(&s.b.host, &p, "i.png", Some(b"four"));
    s.b.fact("a", "items@1", Some(items()));
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"four");
    // It is gone for good, and another plugin gives the fact.
    s.b.host.remove("a");
    assert_eq!(seen(&s.b.host, "q", "i.png"), None);
    assert!(s.b.host.hub().reports.iter().any(|r| r.plugin == "q" && r.text.starts_with("no file \"i.png\"")));
    b.put("i.png", b"of b");
    s.b.host.puppet(&toml("b", "gives = [\"items@1\"]"), &b.0).unwrap();
    s.b.fact("b", "items@1", Some(items()));
    assert_eq!(seen(&s.b.host, "q", "i.png").unwrap(), b"of b");
}
/// The new version of a plugin has a picture on its list and no longer in its folder.
#[test]
fn a_picture_that_moves_to_the_network() {
    let mut s = set("moves");
    let q = Folder::new("q");
    s.dir.put("a.png", b"one");
    s.puppet("silver", "gives = [\"items@1\"]");
    s.b.host.puppet(&toml("q", "needs = [\"items@1\"]"), &q.0).unwrap();
    s.b.fact("silver", "items@1", Some(items()));
    s.b.host.hub().show("q", image_panel("a", "a.png"));
    assert_eq!(seen(&s.b.host, "q", "a.png").unwrap(), b"one");
    std::fs::remove_file(s.dir.0.join("a.png")).unwrap();
    s.dir.put("files.txt", b"a.png\tp/a.bin\n");
    s.puppet("silver", &format!("gives = [\"items@1\"]\n{SOURCE}"));
    s.b.fact("silver", "items@1", Some(items()));
    s.b.host.step(5_000);
    assert_eq!(seen(&s.b.host, "q", "a.png").unwrap(), [1]);
    // A slip that only the list shows is told to the author.
    std::fs::remove_file(s.dir.0.join("files.txt")).unwrap();
    s.b.host.hub().show("q", image_panel("a", "photos/typo.jpg"));
    s.puppet("silver", &format!("gives = [\"items@1\"]\n{SOURCE}"));
    s.b.fact("silver", "items@1", Some(items()));
    s.b.host.step(60_000);
    assert!(s.b.host.hub().reports.iter().any(|r| r.plugin == "q" && r.text.starts_with("no file \"photos/typo.jpg\"")));
}
/// A kept fact of a plugin that is no longer there is taken over by another one.
#[test]
fn a_picture_with_a_kept_fact() {
    let state = Folder::new("state-kept-fact");
    let (a, b, q) = (Folder::new("a"), Folder::new("b"), Folder::new("q"));
    b.put("i.png", b"of b");
    {
        let mut s = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
        s.host.puppet(&toml("a", "gives = [\"items@1\"]"), &a.0).unwrap();
        s.host.hub().publish("a", "items@1", Some(items().to_string()), true).unwrap();
    }
    let mut s = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    s.host.puppet(&toml("b", "gives = [\"items@1\"]"), &b.0).unwrap();
    s.host.puppet(&toml("q", "needs = [\"items@1\"]"), &q.0).unwrap();
    s.host.hub().show("q", image_panel("a", "i.png"));
    assert_eq!(seen(&s.host, "q", "i.png"), None);
    s.host.hub().publish("b", "items@1", Some(items().to_string()), true).unwrap();
    assert_eq!(seen(&s.host, "q", "i.png").unwrap(), b"of b");
}
/// Whoever waits for a file hears of it once, whatever becomes of the plugin that has it.
#[test]
fn waiting_for_a_file_of_a_plugin_that_ends() {
    let mut s = set("ends");
    let q = Folder::new("q");
    let all = ["1.jpg", "2.jpg", "3.jpg"];
    s.dir.put("files.txt", b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n3.jpg\tp/3.jpg\n");
    let silver = format!("gives = [\"items@1\"]\n{SOURCE}");
    s.puppet("silver", &silver);
    s.b.host.puppet(&toml("q", "needs = [\"items@1\"]"), &q.0).unwrap();
    s.b.fact("silver", "items@1", Some(items()));
    s.b.host.step(10);
    let files = |s: &mut Set| { let mut all: Vec<String> = s.b.told("q").into_iter().filter(|t| t.starts_with("file")).collect(); all.sort(); all };
    for n in all { assert!(s.b.host.hub().ask_file("q", n).is_err()); }
    // Loaded again in the middle of it.
    s.puppet("silver", &silver);
    s.b.host.step(5_000);
    let early = files(&mut s);
    s.b.fact("silver", "items@1", Some(items()));
    s.b.host.step(5_000);
    assert_eq!([early, files(&mut s)].concat().into_iter().collect::<BTreeSet<_>>(), all.map(|n| format!("file {n} here")).into());
    // And gone for good.
    std::fs::remove_dir_all(s._state.0.join("silver")).unwrap();
    s.puppet("silver", &silver);
    s.b.fact("silver", "items@1", Some(items()));
    for n in all { assert!(s.b.host.hub().ask_file("q", n).is_err()); }
    s.b.told("q");
    s.b.host.remove("silver");
    s.b.host.step(60_000);
    assert_eq!(files(&mut s), all.map(|n| format!("file {n} failed")));
}
/// The network is gone when a plugin asks, and comes back: it hears once that there is nothing, and then that the file is here.
#[test]
fn a_file_that_comes_after_all_is_told() {
    let state = Folder::new("state-back");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "silver", "prepare", |t| t + SOURCE);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.told("silver");
    b.key("silver", "act");
    b.host.step(60_000);
    assert_eq!(b.told("silver"), ["key act", "file missing.bin failed"]);
    b.web.1.store(true, std::sync::atomic::Ordering::Relaxed);
    b.host.step(60_000);
    assert_eq!(b.told("silver"), ["file missing.bin here"]);
}

/// The publisher's list could not be had at first, and the reader has a source of its own that the player has not agreed to.
#[test]
fn a_list_that_failed_once() {
    #[derive(Clone)]
    struct Late(Arc<Mutex<(bool, u32)>>);
    impl Net for Late { fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { let mut s = self.0.lock().unwrap(); s.1 += 1; if !s.0 { return Err("no network".into()); } Ok(if url.ends_with("files.txt") { b"1.jpg\tp/1.jpg\n".to_vec() } else { vec![7] }) } }
    let (state, p, q) = (Folder::new("state-late"), Folder::new("p"), Folder::new("q"));
    let net = Late(Arc::new(Mutex::new((false, 0))));
    let options = Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: ["p".to_string()].into(), ours: true, chosen: Default::default(), game: None, phone: false };
    let mut host = Host::new(options, Box::new(grey().0), Box::new(net.clone()), Some(BEGIN)).unwrap();
    host.puppet(&toml("p", &format!("gives = [\"items@1\"]\n{SOURCE}")), &p.0).unwrap();
    host.puppet(&toml("q", &format!("needs = [\"items@1\"]\n{SOURCE}")), &q.0).unwrap();
    host.hub().publish("p", "items@1", Some(items().to_string()), false).unwrap();
    host.hub().show("q", image_panel("a", "1.jpg"));
    host.step(5_000);
    assert_eq!((net.0.lock().unwrap().1, seen(&host, "q", "1.jpg")), (1, None));
    net.0.lock().unwrap().0 = true;
    host.step(60_000);
    assert_eq!((net.0.lock().unwrap().1, seen(&host, "q", "1.jpg")), (3, Some(vec![7])));
}

#[test]
fn a_key_that_another_program_holds() {
    let mut s = set("taken");
    s.puppet("p", "[[key]]\nid = \"k\"\nname = \"k\"\ndefault = \"F9\"\n[[key]]\nid = \"l\"\nname = \"l\"\ndefault = \"F10\"");
    s.b.host.step(10);
    assert_eq!(s.b.host.hub().keys().len(), 2);
    let key = |k: &str| Piece::Key(k.into(), k.into());
    let t = |t: &str| Piece::Text(t.into(), "note");
    let mut p = (*text_panel("a", "x")).clone();
    p.pieces = vec![t("one"), Piece::Row("plain"), key("k"), t("fold"), t("two"), key("l"), t("more"), Piece::End];
    s.b.host.hub().show("p", Arc::new(p));
    let on = |s: &Set| s.b.panels()[0].texts().map(String::from).collect::<Vec<_>>();
    assert_eq!(on(&s), ["one", "fold", "two", "more"]);
    s.b.host.hub().taken(BTreeSet::from([("p".to_string(), "k".to_string())]));
    assert_eq!(on(&s), ["one", "two", "more"]);
    s.b.host.hub().taken(BTreeSet::new());
    assert_eq!(on(&s).len(), 4);
}

/// Where paths begin: with the large map open nobody says where the player is, and he has not moved.
#[test]
fn where_the_player_was_last() {
    let mut s = set("last");
    s.puppet("pub", "gives = [\"position@1\"]");
    s.b.host.step(10);
    let player = |s: &Set| s.b.host.hub().scene().player.map(|p| p.1);
    s.b.fact("pub", "position@1", Some(place(7.0)));
    assert_eq!(player(&s), Some(7.0));
    s.b.fact("pub", "position@1", None);
    assert_eq!(player(&s), Some(7.0));
    s.b.screen.game(Game::Gone);
    s.b.host.step(1000);
    assert_eq!(player(&s), None);
}

/// Here the player agrees after the panel was shown.
#[test]
fn a_panel_shown_before_the_player_agrees() {
    let mut s = set("agree");
    s.dir.put("files.txt", b"1.jpg\tp/1.jpg\n");
    s.puppet("p", SOURCE);
    s.b.host.step(10);
    s.b.host.hub().show("p", image_panel("photo", "1.jpg"));
    s.b.host.step(1000);
    assert!(s.b.web.0.lock().unwrap().is_empty());
    s.b.host.hub().let_fetch("p", true);
    s.b.host.step(120_000);
    assert!(s.b.host.hub().file("p", "1.jpg").is_ok(), "two minutes after the player agreed; asked of the network: {:?}", s.b.web.0.lock().unwrap());
}

/// A network that is away for a while.
#[derive(Clone)]
struct Flaky(Arc<AtomicBool>, Arc<Mutex<Vec<String>>>);
impl Net for Flaky { fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.1.lock().unwrap().push(url.into()); if self.0.load(Relaxed) { Ok(vec![1]) } else { Err("no network".into()) } } }

#[test]
fn a_panel_whose_image_failed_once() {
    let (state, dir) = (Folder::new("state-flaky"), Folder::new("flaky"));
    dir.put("files.txt", b"1.jpg\tp/1.jpg\n");
    let net = Flaky(Arc::new(false.into()), Arc::default());
    let options = Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::from(["p".into()]), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
    let mut host = Host::new(options, Box::new(grey().0), Box::new(net.clone()), Some(BEGIN)).unwrap();
    host.puppet(&toml("p", SOURCE), &dir.0).unwrap();
    host.step(10);
    host.hub().show("p", image_panel("photo", "1.jpg"));
    host.step(100_000);
    let tried = net.1.lock().unwrap().len();
    assert!((3..=5).contains(&tried), "about every half minute: {tried}");
    net.0.store(true, Relaxed);
    host.step(40_000);
    assert!(host.hub().file("p", "1.jpg").is_ok(), "asked for: {:?}", net.1.lock().unwrap());
    let done = net.1.lock().unwrap().len();
    host.step(100_000);
    assert_eq!(net.1.lock().unwrap().len(), done);
}

/// What nothing works without and did not come is missing until it comes, also after a restart, and soon it is said why.
#[test]
fn what_did_not_come_is_still_missing() {
    let (state, dir) = (Folder::new("state-lacks"), Folder::new("lacks"));
    let net = Flaky(Arc::new(false.into()), Arc::default());
    let new = || {
        let options = Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::from(["p".into()]), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
        let mut host = Host::new(options, Box::new(grey().0), Box::new(net.clone()), Some(BEGIN)).unwrap();
        let me = host.puppet(&toml("p", &format!("{SOURCE}whole = true\n")), &dir.0).unwrap();
        (host, me)
    };
    let (mut host, me) = new();
    make(&host, &me, "files.txt", Some(b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n"));
    host.step(2_000);
    assert_eq!((net.1.lock().unwrap().len(), host.hub().whole("p")), (2, (2, 2, None)), "both were tried just now");
    host.step(2_000);
    let (all, missing, why) = host.hub().whole("p");
    assert!((all, missing) == (2, 2) && why.as_ref().is_some_and(|w| w.contains("no network")), "{all} {missing} {why:?}");
    drop(host);
    let (mut host, _) = new();
    assert_eq!(host.hub().whole("p"), (2, 2, None));
    net.0.store(true, Relaxed);
    host.step(60_000);
    assert_eq!(host.hub().whole("p"), (2, 0, None));
}

/// Of what is on its way counts what has come. Where nothing comes for twenty seconds it is said, and the next byte takes that back.
#[test]
fn servers_that_say_nothing() {
    let mut s = set("silent");
    let me = s.puppet("silver", &format!("{SOURCE}whole = true\n"));
    make(&s.b.host, &me, "files.txt", Some(b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n"));
    let mut h = s.b.host.hub();
    let (one, two) = (h.fetch().unwrap(), h.fetch().unwrap());
    let silence = Some("the servers say nothing".to_string());
    h.now += 19_000;
    assert_eq!((h.whole("silver"), h.coming_of("silver").len()), ((2, 2, None), 0));
    h.now += 2_000;
    assert_eq!(h.whole("silver").2, silence);
    h.comes(&one.to, 700);
    // Another server begins with it from the front.
    h.comes(&one.to, 100);
    assert_eq!((h.whole("silver").2, h.coming_of("silver")), (None, [(one.to.clone(), 700)].into()));
    h.now += 21_000;
    assert_eq!(h.whole("silver").2, silence);
    buoy::files::put(&one.to, b"x").unwrap();
    h.fetched(&one, Ok(()));
    assert_eq!((h.whole("silver"), h.coming_of("silver").len()), ((2, 1, None), 0));
    h.now += 1_000;
    h.fetched(&two, Err("no network".into()));
    assert_eq!(h.whole("silver"), (2, 1, None), "a moment ago something came");
    h.now += 2_500;
    assert_eq!(h.whole("silver"), (2, 1, Some("no network".into())));
}

/// The first minutes with a new game: its plugin runs on the part of the map that is here, and the player may stand on the part that still
/// comes. Then nobody is looking for him in vain: the host says that the map is being fetched, until the last of it is here or will not come.
#[test]
fn the_map_by_which_he_is_found_still_comes() {
    let mut s = set("loading");
    let me = s.puppet("silver", &format!("gives = [\"position@1\"]\n{SOURCE}whole = true\n"));
    let other = s.puppet("other", &format!("{SOURCE}whole = true\n"));
    let says = |s: &Set| { let mut h = s.b.host.hub(); let now = h.now; h.advance(now); h.facts.get("loading@1").map(|f| f.payload.clone()) };
    assert_eq!(says(&s), None, "nothing is asked for yet");
    make(&s.b.host, &other, "files.txt", Some(b"9.jpg\tp/9.jpg\n"));
    assert_eq!(says(&s), None, "what another plugin fetches keeps nobody from being found");
    make(&s.b.host, &me, "files.txt", Some(b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n"));
    assert_eq!(says(&s).as_deref(), Some("{}"));
    let mut h = s.b.host.hub();
    let all: Vec<_> = std::iter::from_fn(|| h.fetch()).collect();
    let mine: Vec<_> = all.into_iter().filter(|f| !f.to.ends_with("9.jpg")).collect();
    assert_eq!(mine.len(), 2);
    // Where the size of the map is known he is told how much of it is here: by bytes, as the program's page says it.
    // Of a hundred bytes each is a hundredth; the list lies there already and counts, as on the page.
    let here = h.got("silver");
    assert!(here > 0 && here < 90);
    h.map_weighs(Some(100));
    let mut later = |h: &mut buoy::hub::Hub| { h.now += 1000; let now = h.now; h.advance(now); h.facts.get("loading@1").map(|f| f.payload.clone()) };
    assert_eq!(later(&mut h), Some(format!(r#"{{"percent":{here}}}"#)));
    buoy::files::put(&mine[0].to, b"x").unwrap();
    h.fetched(&mine[0], Ok(()));
    assert_eq!(later(&mut h), Some(format!(r#"{{"percent":{}}}"#, here + 1)), "one of two");
    assert_eq!((buoy::hub::hundredths(3, 4), buoy::hub::hundredths(9, 4)), (75, 99), "the size is only about right: never all of it before it is here");
    h.fetched(&mine[1], Err("404".into()));
    h.now += 60_000;
    let now = h.now;
    h.advance(now);
    assert!(h.facts.contains_key("loading@1"), "it is tried again");
    buoy::files::put(&mine[1].to, b"x").unwrap();
    h.fetched(&mine[1], Ok(()));
    assert!(!h.facts.contains_key("loading@1"));
}

/// A player wants all photos of a map before he goes where his network is bad: they come after what the game needs just now, he sees which
/// did not come and tries them again at once, and what he takes away is fetched again for whoever shows it.
#[test]
fn all_of_a_source_as_the_player_asks() {
    let mut s = set("stock");
    let me = s.puppet("silver", &format!("{SOURCE}name = \"照片\"\n"));
    s.puppet("q", SOURCE);
    make(&s.b.host, &me, "files.txt", Some(b"1.jpg\tp/1.jpg\n2.jpg\tp/2.jpg\n3.jpg\tp/3.jpg\n4.jpg\tp/4.jpg\n"));
    s.b.host.step(10);
    s.b.told("silver");
    let mut h = s.b.host.hub();
    h.options.agreed.insert("q".into());
    let stock = |h: &mut buoy::hub::Hub, of: &str| { let d = h.data(of); assert_eq!(d.len(), 1); (d[0].all, d[0].here, d[0].failed, d[0].busy) };
    let name = |f: &buoy::files::Far| f.to.file_name().unwrap().to_str().unwrap().to_string();
    assert_eq!(stock(&mut h, "silver"), (Some(4), 0, 0, false));
    assert!(h.want_data("silver", "地图", false).is_err(), "no source is called so");
    assert_eq!(h.want_data("silver", "照片", false), Ok(4));
    // The game shows the third now: it does not wait for the two before it.
    assert!(h.ask_file("silver", "3.jpg").is_err());
    let all: Vec<_> = std::iter::from_fn(|| h.fetch()).collect();
    assert_eq!(all.iter().map(name).collect::<Vec<_>>(), ["3.jpg", "1.jpg", "2.jpg", "4.jpg"]);
    assert_eq!(stock(&mut h, "silver"), (Some(4), 0, 0, true));
    for f in &all[..3] { buoy::files::put(&f.to, b"xx").unwrap(); h.fetched(f, Ok(())); }
    h.fetched(&all[3], Err("no network".into()));
    assert_eq!((stock(&mut h, "silver"), h.data("silver")[0].bytes), ((Some(4), 3, 1, false), 6));
    // Again: the one that did not come, now and not when its next try is due; nothing else.
    assert_eq!(h.want_data("silver", "照片", true), Ok(1));
    assert_eq!(stock(&mut h, "silver"), (Some(4), 3, 0, true));
    let again = h.fetch().unwrap();
    assert!(name(&again) == "4.jpg" && h.fetch().is_none());
    h.fetched(&again, Err("no network".into()));
    assert_eq!(stock(&mut h, "silver"), (Some(4), 3, 1, false));
    // What he no longer wants is not asked for; nor what a plugin may no longer fetch.
    assert_eq!(h.want_data("silver", "照片", false), Ok(1));
    h.stop_data("silver", "照片");
    assert!(h.fetch().is_none() && !stock(&mut h, "silver").3);
    assert_eq!(h.want_data("silver", "照片", false), Ok(1));
    h.let_fetch("silver", false);
    assert!(h.fetch().is_none() && h.want_data("silver", "照片", false).is_err());
    h.let_fetch("silver", true);

    // He takes them away while the game shows one: that one is fetched again, and the plugin hears that it is here.
    h.show("silver", image_panel("a", "1.jpg"));
    assert_eq!(h.drop_data("silver", "照片"), Ok((3, 6)));
    assert!(!all[0].to.exists() && !all[1].to.exists());
    let back = h.fetch().unwrap();
    assert!(name(&back) == "1.jpg" && h.fetch().is_none());
    assert_eq!(stock(&mut h, "silver"), (Some(4), 0, 0, false));
    buoy::files::put(&back.to, b"xx").unwrap();
    h.fetched(&back, Ok(()));
    assert_eq!(stock(&mut h, "silver"), (Some(4), 1, 0, false));

    // Where nobody has the list yet it comes first, and then what it names.
    assert_eq!((stock(&mut h, "q"), h.want_data("q", "", false)), ((None, 0, 0, false), Ok(1)));
    let list = h.fetch().unwrap();
    assert!(name(&list) == "files.txt" && h.fetch().is_none() && stock(&mut h, "q") == (None, 0, 0, true));
    buoy::files::put(&list.to, b"a.jpg\tp/a.jpg\nb.jpg\tp/b.jpg\n").unwrap();
    h.fetched(&list, Ok(()));
    assert_eq!(stock(&mut h, "q"), (Some(2), 0, 0, true));
    assert_eq!(std::iter::from_fn(|| h.fetch()).map(|f| name(&f)).collect::<Vec<_>>(), ["a.jpg", "b.jpg"]);
    drop(h);
    s.b.host.step(10);
    assert_eq!(s.b.told("silver"), ["file 3.jpg here", "file 1.jpg here"], "what it asked for, and what it shows after it was taken away");
}

/// A file that its plugin cannot read is fetched again, and the plugin hears when it is there; the second time the player is told. What lies
/// in the plugin's folder is all there is of it, and stays.
#[test]
fn a_file_that_cannot_be_read_is_fetched_again() {
    let mut s = set("spoilt");
    s.dir.put("own.json", b"{");
    let me = s.puppet("silver", &format!("{SOURCE}whole = true\n"));
    make(&s.b.host, &me, "files.txt", Some(b"1.json\tp/1.json\n"));
    s.b.host.step(10_000);
    let there = |s: &Set| s.b.host.hub().whole("silver");
    assert_eq!(there(&s), (1, 0, None));
    s.b.host.hub().spoilt("silver", "own.json");
    assert!(s.dir.0.join("own.json").is_file());
    s.b.told("silver");
    s.b.host.hub().spoilt("silver", "1.json");
    assert_eq!(there(&s), (1, 1, None), "it is not said the first time");
    s.b.host.step(10_000);
    assert_eq!((s.b.told("silver"), there(&s)), (vec!["file 1.json here".to_string()], (1, 0, None)));
    s.b.host.hub().spoilt("silver", "1.json");
    assert_eq!(there(&s), (1, 1, Some("it cannot be read".into())));
    s.b.host.step(60_000);
    assert_eq!((s.b.told("silver").len(), there(&s).1), (0, 1), "the same file would come again");
    s.b.host.step(600_000);
    assert_eq!((s.b.told("silver"), there(&s)), (vec!["file 1.json here".to_string()], (1, 0, None)));
}

#[test]
fn what_is_on_the_screen_is_fetched_first() {
    let mut s = set("first");
    s.dir.put("files.txt", (0..20).map(|i| format!("{i}.jpg\tp/{i}.jpg\n")).collect::<String>().as_bytes());
    s.puppet("silver", SOURCE);
    s.b.host.step(10);
    for i in 0..20 { assert!(s.b.host.hub().ask_file("silver", &format!("{i}.jpg")).is_err()); }
    s.b.host.hub().show("silver", image_panel("photo", "19.jpg"));
    s.b.host.step(20_000);
    let asked: Vec<String> = s.b.web.0.lock().unwrap().iter().map(|u| u.rsplit('/').next().unwrap().to_string()).collect();
    // Eight at a time, in no order among them.
    assert!(asked.len() == 20 && asked[..8].contains(&"19.jpg".into()), "{asked:?}");
}

/// A plugin's own source, to which the player has not agreed, hides the files of the fact's publisher.
#[test]
fn an_own_source_without_consent_hides_the_publishers_files() {
    let mut s = set("own");
    let city = Folder::new("city2");
    city.put("files.txt", b"photos/007.jpg\tp/7.jpg\n");
    s.b.host.puppet(&toml("silver", &format!("gives = [\"places@1\"]\n{SOURCE}")), &city.0).unwrap(); // agreed
    s.b.fact("silver", "places@1", Some(json!({ "file": "x", "version": "1" })));
    s.puppet("p", &format!("needs = [\"places@1\"]\n{SOURCE}")); // not agreed, its list is not here
    let why = s.b.host.hub().ask_file("p", "photos/007.jpg").err().map(|e| e.why());
    s.b.host.step(60_000);
    assert_eq!(*s.b.web.0.lock().unwrap(), ["https://example.org/d/p/7.jpg"], "silver's list has it and the player has agreed to silver; p is told {why:?}");
}

/// "a `file` event tells when it is there", also when that happens while `start` still runs.
#[test]
fn a_file_that_comes_during_start() {
    let s = set("during");
    s.dir.put("files.txt", b"1.jpg\tp/1.jpg\n");
    let (send, orders) = std::sync::mpsc::channel::<Order>();
    let m = Manifest::read(&toml("silver", SOURCE), For::Developer).unwrap();
    let mut h = s.b.host.hub();
    h.set_game(Game::Front, (1920, 1080));
    let me = h.load(m, s.dir.0.clone(), 99, Some(send)).unwrap();
    h.deliver("silver");
    assert!(matches!(orders.recv().unwrap(), Order::Start { .. }));
    // Inside `start`:
    assert!(h.ask_file("silver", "1.jpg").is_err());
    let far = h.fetch().unwrap();
    buoy::files::put(&far.to, b"x").unwrap();
    h.fetched(&far, Ok(()));
    h.set_setting("silver", "none", "").unwrap_err();
    h.done(&me, Ok(()), (1.0, 1.0), 0); // `start` returns
    h.deliver("silver");
    let Order::Handle { events, .. } = orders.recv().unwrap() else { panic!() };
    let all: Vec<String> = events.iter().map(|e| e.to_string()).collect();
    assert!(all.iter().any(|e| e == "file 1.jpg here"), "{all:?}");
}

/// A plugin has to recognise its screens before anything is fetched.
#[test]
fn a_screens_file_is_in_the_plugins_folder() {
    let mut s = set("lookfile");
    s.dir.put("files.txt", b"looks/bag.png\tp/bag.png\n");
    let dir = s.dir.0.clone();
    let r = s.b.host.puppet(&toml("silver", &format!("{SOURCE}[[screen]]\ngame = \"g\"\nid = \"bag\"\nlooks = [{{ at = [\"top\", 0.0, 0.0, 0.1, 0.1], file = \"looks/bag.png\", score = 0.8 }}]")), &dir);
    assert!(r.unwrap_err().contains("no file \"looks/bag.png\" in the plugin's folder"));
}

// ------------------------------------------------------------------------------------------------------------- plugin.toml

/// They become names of folders, and Windows does not tell Bag from bag.
#[test]
fn ids_have_no_capitals() {
    let s = set("case");
    let dir = s.dir.0.clone();
    let mut b = s.b;
    assert!(b.host.puppet(&toml("Bag", ""), &dir).unwrap_err().contains("letters a to z"));
}

#[test]
fn a_plugin_that_could_not_be_loaded_leaves_nothing() {
    let mut s = set("half");
    s.dir.put("a.png", &png(2, 2, &[0, 255, 0, 255]));
    let look = |id: &str| format!("[[screen]]\ngame = \"g\"\nid = \"{id}\"\nlooks = [{{ at = [\"top\", 0.0, 0.0, 0.1, 0.1], file = \"{id}.png\", score = 0.8 }}]\n");
    let dir = s.dir.0.clone();
    for _ in 0..3 { s.b.host.puppet(&toml("p", &(look("a") + &look("b"))), &dir).unwrap_err(); }
    assert_eq!(s.b.host.hub().screens().map(|s| s.0.to_string()).collect::<Vec<_>>(), Vec::<String>::new());
}

#[test]
fn two_games_keep_apart() {
    let dir = Folder::new("two-games");
    let states = [Folder::new("one-game"), Folder::new("other-game")];
    for (i, st) in states.iter().enumerate() {
        let mut b = Bench::new(st, grey().0, For::Player, Some(BEGIN));
        let me = b.host.puppet(&toml("p", "gives = [\"items@1\"]"), &dir.0).unwrap();
        assert!(b.host.hub().slot(&me).unwrap().store.get("k").is_none() && b.read("items@1").is_none(), "{i}");
        b.host.hub().slot(&me).unwrap().store.set("k", Some(b"v")).unwrap();
        b.host.hub().publish("p", "items@1", Some("{}".into()), true).unwrap();
    }
}

// ------------------------------------------------------------------------------------------------------- with a real plugin

fn unruly() -> &'static Folder { static F: OnceLock<Folder> = OnceLock::new(); F.get_or_init(|| plugin("unruly")) }
/// The plugin under another name, with its setting.
/// The machine code of "unruly", made once: a state without it takes a quarter of a second longer, and some tests need hundreds.
fn made(state: &Folder, id: &str) {
    static CODE: OnceLock<Vec<u8>> = OnceLock::new();
    let code = CODE.get_or_init(|| {
        let first = Folder::new("made");
        let engine = buoy::plugin::engine().unwrap();
        let kept = first.0.join("compiled.bin");
        buoy::plugin::compiled(&engine, &std::fs::read(unruly().0.join("plugin.wasm")).unwrap(), &kept).unwrap();
        std::fs::read(kept).unwrap()
    });
    state.put(&format!("{id}/compiled.bin"), code);
}
fn act(b: &Bench, state: &Folder, id: &str, act: &str, change: impl Fn(String) -> String) -> Folder {
    let f = Folder::new(&format!("{id}-copy"));
    f.put("plugin.wasm", &std::fs::read(unruly().0.join("plugin.wasm")).unwrap());
    f.put("plugin.toml", change(std::fs::read_to_string(unruly().0.join("plugin.toml")).unwrap().replacen("\"unruly\"", &format!("\"{id}\""), 1)).as_bytes());
    state.put(&format!("{id}/settings.json"), format!("{{\"act\":\"{act}\"}}").as_bytes());
    made(state, id);
    let _ = b;
    f
}
fn logs(b: &Bench, id: &str) -> Vec<String> { b.trace.lock().unwrap().iter().filter_map(|l| { let (who, what) = l[10..].split_once(' ')?; (who == id).then(|| what.trim().strip_prefix("log ").map(str::to_string)).flatten() }).collect() }

/// "in a replay … or the same recording gives different results"
#[test]
fn the_same_start_gives_the_same() {
    unruly();
    for (reads, gives) in [("a", "b"), ("b", "a")] {
        let mut all: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..60 {
            let state = Folder::new("race");
            let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
            let read = act(&b, &state, reads, "read at start", |t| t.replace("needs = []", "needs = [\"places@1\"]").replace("gives = [\"items@1\"]", "gives = []"));
            let give = act(&b, &state, gives, "publish at start", |t| t.replace("items@1", "places@1"));
            b.host.add(&read.0).unwrap();
            b.host.add(&give.0).unwrap();
            b.host.step(200);
            *all.entry(logs(&b, reads).join(" ")).or_default() += 1;
        }
        println!("{reads} reads in `start` what {gives} publishes in `start`: {all:?}");
        if (reads, gives) == ("b", "a") { assert_eq!(all.len(), 1, "{all:?}"); }
    }
}

/// The game is in front and 1920 x 1080 from the first moment on.
#[test]
fn the_size_in_start() {
    let mut all: BTreeMap<String, u32> = BTreeMap::new();
    for _ in 0..20 {
        let state = Folder::new("size");
        let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
        let f = ["a", "b"].map(|id| act(&b, &state, id, "size at start", |t| if id == "b" { t.replace("items@1", "places@1") } else { t }));
        for f in &f { b.host.add(&f.0).unwrap(); }
        b.host.step(500);
        for id in ["a", "b"] { *all.entry(format!("{id}: {}", logs(&b, id).join(" "))).or_default() += 1; }
        assert_eq!(b.told("a"), ["game  front"], "no `size` comes later");
    }
    assert!(all.len() == 2 && all.keys().all(|k| k.contains("(1.7777778, 1.0)")), "{all:#?}");
}

/// A name asked for with `sheets.open` when it was not there yet gives a `file` event.
#[test]
fn every_sheet_asked_for_is_fetched() {
    let state = Folder::new("sheets");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "silver", "sheets", |t| t + SOURCE);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.told("silver");
    b.key("silver", "act");
    b.host.step(60_000);
    let mut told = b.told("silver");
    told.sort();
    assert_eq!(told, ["file photos/001.jpg here", "file photos/002.jpg here", "key act"], "{:?}", b.web.0.lock().unwrap());
}

/// "`show` closes those still open."
#[test]
fn a_panel_used_again_after_show() {
    let state = Folder::new("reuse");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "a", "reuse", |t| t);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.key("a", "act");
    assert_eq!(b.stopped("a"), None);
    let p = b.panels()[0].to_string();
    assert!(p.ends_with("row.plain( text \"one\" ) text \"two\""), "{p}");
}

/// What one plugin watches must not count as another's memory.
#[test]
fn small_frames_beside_a_plugin_that_watches_everything() {
    for others in [false, true] {
        let state = Folder::new("hold");
        let screen = Screen::new((3840, 2160), Box::new(|_, _| [90; 3]));
        let mut b = Bench::new(&state, screen, For::Player, Some(BEGIN));
        let f = act(&b, &state, "small", "hold", |t| t);
        let g = act(&b, &state, "large", "watch all", |t| t.replace("items@1", "places@1"));
        if others { b.host.add(&g.0).unwrap(); }
        b.host.add(&f.0).unwrap();
        b.host.step(500);
        assert_eq!(b.stopped("small"), None, "four frames of 108 x 432 pixels; {}another plugin watches the whole picture: {:?}", if others { "" } else { "not " }, logs(&b, "small"));
    }
}

/// "an area inside the watched one is cut from the very picture …; any other is taken anew"
#[test]
fn an_area_a_pixel_larger_than_the_watched_one() {
    let state = Folder::new("edge");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "a", "edge", |t| t);
    b.host.add(&f.0).unwrap();
    b.host.step(500);
    assert_eq!(logs(&b, "a"), ["218x218: corner 50, next 50"], "the whole picture is a grey of 50");
}

#[test]
fn unknown_words_for_player_and_developer() {
    for (who, ok) in [(For::Player, true), (For::Developer, false)] {
        let state = Folder::new("words");
        let mut b = Bench::new(&state, grey().0, who, Some(BEGIN));
        assert_eq!(b.host.puppet(&toml("x", "needs = [\"weather@1\"]"), &state.0).is_ok(), ok);
        let f = act(&b, &state, "a", "word", |t| t);
        b.host.add(&f.0).unwrap();
        b.host.step(10);
        b.key("a", "act");
        assert_eq!(b.stopped("a").is_none(), ok, "{:?}", b.stopped("a"));
    }
}

#[test]
fn the_text_for_an_empty_part() {
    let state = Folder::new("empty");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "a", "empty cut", |t| t);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.key("a", "act");
    let why = b.stopped("a").unwrap();
    assert!(why.contains("is empty or reaches out"), "{why}");
}

// ------------------------------------------------------------------------------------------------------------------- more

/// Two screens told apart by a pattern in the corner; the rest of the picture is grey, another grey on each.
fn two_screens(s: &mut Set) -> Arc<AtomicU32> {
    let which = Arc::new(AtomicU32::new(0));
    let w = which.clone();
    let state = Folder::new("two-screens");
    s.b = Bench::new(&state, Screen::new((1920, 1080), Box::new(move |x, y| { let k = w.load(Relaxed); if x < 200 { if (y / 20 + x / 20 * k) % 2 == 0 { [250; 3] } else { [0; 3] } } else if x < 1000 { [77 + 90 * k as u8; 3] } else { [77; 3] } })), For::Developer, Some(BEGIN));
    s._state = state;
    let look = |k: u32| png(108, 108, &(0..108 * 108u32).map(|i| if ((i / 108) / 20 + (i % 108) / 20 * k) % 2 == 0 { 250 } else { 0 }).collect::<Vec<u8>>());
    s.dir.put("walking.png", &look(0));
    s.dir.put("map.png", &look(1));
    s.puppet("game", &their_looks());
    which
}
fn their_looks() -> String { ["walking", "map"].map(|id| format!("[[screen]]\ngame = \"g\"\nid = \"{id}\"\nlooks = [{{ at = [\"top-left\", 0.0, 0.0, 0.1, 0.1], file = \"{id}.png\", score = 0.9 }}]\n")).concat() }

/// "Asleep means: no events, no looks", and it is so "whenever … no screen of `awake-on` is open".
#[test]
fn no_change_is_told_from_a_picture_of_another_screen() {
    let mut s = set("late");
    let which = two_screens(&mut s);
    let p = s.puppet("p", "awake-on = [\"g:walking\"]");
    s.b.host.hub().watch(&p, "minimap", Area { x: 1.0, ..A }, 100, 0.0, 0);
    s.b.host.step(1150); // the screens are looked at every 300 ms: next at 1200, together with the watch
    s.b.told("p");
    which.store(1, Relaxed);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:walking closed", "screen g:map open"], "one picture showed both: that the map is open, and the change");
}

/// The game was closed on the walking screen and is started again: it shows something else.
#[test]
fn no_change_is_told_when_the_game_comes_back_on_another_screen() {
    let mut s = set("back");
    let which = two_screens(&mut s);
    let p = s.puppet("p", "awake-on = [\"g:walking\"]");
    s.b.host.hub().watch(&p, "minimap", Area { x: 1.0, ..A }, 100, 0.0, 0);
    s.b.host.step(1000);
    s.b.screen.game(Game::Gone);
    s.b.host.step(1000);
    s.b.told("p");
    which.store(1, Relaxed);
    s.b.screen.game(Game::Front);
    s.b.host.step(1000);
    let told = s.b.told("p");
    assert!(!told.iter().any(|t| t.starts_with("changed")), "{told:?}");
}

/// A screen that some other plugin describes closes while this one's screen stays open.
#[test]
fn an_answer_survives_the_closing_of_a_strangers_screen() {
    let mut s = set("stranger");
    let p = s.puppet("p", "awake-on = [\"g:walking\"]");
    s.b.open("g:walking", true);
    s.b.open("g:hint", true);
    s.b.host.step(100);
    s.b.told("p");
    s.b.host.hub().ask(&p, "a", "", true, Box::new(|| Ok(vec![])));
    s.b.host.step(5);
    s.b.open("g:hint", false);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:hint closed", "found a"]);
}

/// "if several come together, from the newest that holds it"
#[test]
fn two_changes_of_different_moments_handed_over_together() {
    let state = Folder::new("moments");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "p", "two watches", |t| t);
    b.host.add(&f.0).unwrap();
    b.host.step(1000);
    let before = logs(&b, "p").len();
    // As when the plugin was busy for a while: a changed at one moment, b at a later one.
    {
        let mut h = b.host.hub();
        for (n, grey) in [(0usize, 120u8), (1, 220)] {
            h.now += 200;
            let all: Vec<_> = h.wants().into_iter().enumerate().filter(|(i, _)| *i == n).map(|(_, w)| { let at = w.at; let p = buoy::hub::Copies::default().of(&w, buoy::picture::Shot { of: Arc::new(buoy::picture::Picture { at, px: vec![grey; (at.w * at.h * 4) as usize] }), at }); (w, Some(p)) }).collect();
            assert_eq!(all.len(), 1);
            h.looked(all);
        }
        assert!(h.deliver("p"));
    }
    let t = std::time::Instant::now();
    while logs(&b, "p").len() < before + 2 && t.elapsed().as_secs() < 5 { std::thread::sleep(std::time::Duration::from_millis(5)); }
    assert_eq!(logs(&b, "p")[before..before + 2], ["a sees 220", "b sees 220"]);
}

/// `file`: "a name asked for when it was not there yet, with … `store.prepare`": here or failed.
#[test]
fn prepare_soon_after_a_failure() {
    let state = Folder::new("prepare");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "silver", "prepare", |t| t + SOURCE);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.told("silver");
    b.key("silver", "act");
    b.host.step(10_000);
    assert_eq!(b.told("silver"), ["key act", "file missing.bin failed"]);
    b.key("silver", "act");
    b.host.step(120_000);
    assert_eq!(b.told("silver"), ["key act", "file missing.bin failed"], "asked again ten seconds later, waited two minutes; reports: {:?}", b.host.hub().reports.iter().map(|r| r.text.clone()).collect::<Vec<_>>());
    // Every other way of asking hears of it too, and only after another try.
    let tries = |b: &Bench| b.web.0.lock().unwrap().iter().filter(|u| u.ends_with("missing.bin")).count();
    b.key("silver", "act");
    b.host.step(10_000);
    let before = tries(&b);
    b.told("silver");
    assert!(b.host.hub().ask_file("silver", "missing.bin").is_err());
    b.host.step(5_000);
    assert_eq!((b.told("silver"), tries(&b)), (vec![], before), "it is too early");
    b.host.step(30_000);
    assert_eq!((b.told("silver"), tries(&b)), (vec!["file missing.bin failed".to_string()], before + 1));
    b.host.step(120_000);
    assert_eq!((b.told("silver"), tries(&b)), (vec![], before + 5), "it goes on every half a minute, and nobody is told the same again");
}

/// "… in the lists of its data sources …; then in the same places of the publishers"
#[test]
fn the_own_list_comes_before_the_publishers_folder() {
    let mut s = set("order");
    let city = Folder::new("city3");
    city.put("icons/a.png", b"city");
    s.b.host.puppet(&toml("city", "gives = [\"places@1\"]"), &city.0).unwrap();
    s.b.fact("city", "places@1", Some(json!({ "file": "x", "version": "1" })));
    s.dir.put("files.txt", b"icons/a.png\tp/a.png\n");
    s.puppet("silver", &format!("needs = [\"places@1\"]\n{SOURCE}")); // agreed
    let got = s.b.host.hub().ask_file("silver", "icons/a.png").map_err(|e| e.why()).and_then(|w| w.read()).map(|b| String::from_utf8(b).unwrap());
    s.b.host.step(60_000);
    assert_eq!(*s.b.web.0.lock().unwrap(), ["https://example.org/d/p/a.png"], "got {got:?}");
}

/// "It runs for the game the player has chosen."
#[test]
fn screens_of_other_games_are_not_looked_for() {
    let mut s = set("games");
    // A chess board of four fields, in the corner that both screens look at.
    let board = Screen::new((1920, 1080), Box::new(|x, y| if (x / 54 + y / 54) % 2 == 0 { [0; 3] } else { [250; 3] }));
    let state = Folder::new("silver-only");
    s.b = Bench::new(&state, board, For::Developer, Some(BEGIN));
    s._state = state;
    s.b.host.hub().options.game = Some("silver".into());
    let look = "looks = [{ at = [\"top-left\", 0.0, 0.0, 0.1, 0.1], file = \"g.png\", score = 0.9 }]";
    s.dir.put("g.png", &png(2, 2, &[0, 250, 250, 0]));
    s.puppet("p", &format!("[[screen]]\ngame = \"g\"\nid = \"walking\"\n{look}\n[[screen]]\ngame = \"silver\"\nid = \"bag\"\n{look}"));
    s.puppet("silver", "[game]\nid = \"silver\"\nwindow = { class = \"UnrealWindow\", title = [\"SilverPalace\"] }");
    s.b.host.step(1000);
    let open = s.b.host.hub().open.clone();
    assert_eq!(open.iter().collect::<Vec<_>>(), ["silver:bag"], "the game is silver");
}

/// "The host finds out how far by the looks; from then on the areas … that begin at a left or right corner lie so much further in."
#[test]
fn a_phones_game_keeps_away_from_the_camera() {
    let field = |x: u32, y: u32| if (x / 9 * (y / 9 + 1)) % 5 < 2 { 240 } else { 20 };
    for (phone, by, found) in [(true, 77, Some(77)), (true, 0, Some(0)), (true, 300, None), (false, 77, None)] {
        let mut s = set("camera");
        // The same sign at both sides, 108 wide and 108 away from where the interface ends.
        let screen = Screen::new((2400, 1080), Box::new(move |x, y| { let x = if x < 1200 { x.wrapping_sub(108 + by) } else { x.wrapping_sub(2400 - 216 - by) }; [if x < 108 && y < 108 { field(x, y) } else { 90 }; 3] }));
        let state = Folder::new("camera");
        s.b = Bench::new(&state, screen, For::Developer, Some(BEGIN));
        s._state = state;
        s.b.host.hub().options.phone = phone;
        s.dir.put("g.png", &png(108, 108, &(0..108 * 108u32).map(|i| field(i % 108, i / 108)).collect::<Vec<u8>>()));
        s.puppet("p", "[game]\nid = \"g\"\nwindow = { class = \"x\", title = [\"y\"] }\ninset = 0.2\n[[screen]]\nid = \"walking\"\nlooks = [{ at = [\"top-left\", 0.1, 0.0, 0.1, 0.1], file = \"g.png\", score = 0.9 }, { at = [\"top-right\", -0.2, 0.0, 0.1, 0.1], file = \"g.png\", score = 0.9 }]");
        s.b.host.step(2000);
        let mut h = s.b.host.hub();
        assert_eq!(h.open.contains("g:walking"), found.is_some(), "{by} on a phone: {phone}");
        let at = |origin| h.place(&Area { origin, x: 0.0, y: 0.0, w: 0.1, h: 0.1 }).x;
        let by = found.unwrap_or(0);
        assert_eq!((at(Corner::Left), at(Corner::Top), at(Corner::BottomRight)), (by, 1200, 2400 - by));
        // A plugin that has found it out itself says so.
        h.keep_aside(0.125);
        assert_eq!((h.place(&Area { origin: Corner::Left, x: 0.0, y: 0.0, w: 0.1, h: 0.1 }).x, h.place(&Area { origin: Corner::TopRight, x: 0.0, y: 0.0, w: 0.1, h: 0.1 }).x), (135, 2400 - 135));
    }
}

/// A phone records the overlay too, so nothing is drawn where something is read: no longer than that.
#[test]
fn what_was_looked_at_is_read_only_on_that_screen() {
    let mut s = set("looked");
    let home = Folder::new("looked-log");
    let j = buoy::journal::Journal::begin(&home.0, &home.0).unwrap();
    s.b.host.log(j.clone());
    let p = s.puppet("p", "");
    s.b.open("g:map", true);
    s.b.host.step(200);
    let at = s.b.host.hub().place(&A);
    s.b.host.hub().looked_at(&p, at);
    s.b.host.step(1000);
    assert!(s.b.host.hub().reads().contains(&at), "it may look there again at any moment");
    s.b.open("g:map", false);
    s.b.host.step(200);
    assert!(!s.b.host.hub().reads().contains(&at));
    j.end();
}

/// What an author reads.
#[test]
fn texts() {
    let mut s = set("texts");
    let dir = s.dir.0.clone();
    s.dir.put("a.png", b"no picture");
    let screen = |at: &str, more: &str| format!("[[screen]]\n{more}id = \"bag\"\nlooks = [{{ at = {at}, file = \"a.png\", score = 0.8 }}]");
    for (t, wants) in [
        (toml("p", "").replace("name = \"x\"\n", ""), "name"), (toml("p", "").replace("0.3", "0.3.99"), "0.3.99"), (toml("p", "").replace("0.3", "1.0"), "made for interface 1.0"),
        (toml("p", "gives = [\"position\"]"), "position@1"), (toml("p", "awake-on = []"), "never be awake"),
        (toml("p", &screen("[\"upper\", 0.0, 0.0, 0.1, 0.1]", "game = \"g\"\n")), "top-left"), (toml("p", &screen("[\"top\", 0.0, 0.0, 0.1, 0.1]", "")), "of which `game`"),
        (toml("p", &screen("[\"top\", 0.0, 0.0, 0.1, 0.1]", "game = \"g\"\n")), "a.png"), (toml("p", "[[setting]]\nid = \"a\"\nname = \"a\"\ndefault = [1]"), "true, false, a number or a text"),
        (toml("p", "[[key]]\nid = \"a\"\nname = \"a\""), "default"), (toml("我", ""), "letters a to z"),
    ] { let e = s.b.host.puppet(&t, &dir).unwrap_err(); assert!(e.contains(wants), "{t}\n{e}"); }
    let r = Folder::new("nothing");
    assert!(s.b.host.add(&r.0).unwrap_err().contains("plugin.toml"));
    r.put("plugin.toml", toml("p", "").as_bytes());
    assert!(s.b.host.add(&r.0).unwrap_err().contains("plugin.wasm"));
    r.put("plugin.wasm", b"\0asm\x01\0\0\0");
    assert!(s.b.host.add(&r.0).unwrap_err().contains("buoy-dev build"));
    // Names that nothing answers to.
    let p = s.puppet("p", "awake-on = [\"g:walkin\"]");
    s.b.host.hub().marks(&p, "m", Marks { chart: "nowhere".into(), path: false, veil: None, items: vec![Mark { x: 0.0, y: 0.0, image: String::new(), look: "stop" }] });
    s.b.open("g:walking", true);
    let t = s.b.host.summary();
    assert!(t.contains("unknown screen \"g:walkin\". Known: g:walking") && t.contains("chart \"nowhere\": no view has shown it"), "{t}");
}

/// What does not fit or is not seen, and when what was open.
#[test]
fn drawings_an_author_should_look_at() {
    let state = Folder::new("misfits");
    let mut b = Bench::new(&state, grey().0, For::Developer, Some(BEGIN));
    let f = act(&b, &state, "a", "misfits", |t| t);
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.key("a", "act");
    b.key("a", "act");
    b.open("g:bag", true);
    b.host.step(1000);
    b.open("g:bag", false);
    assert_eq!(b.stopped("a"), None);
    let t = b.host.summary();
    for wants in ["panel narrow: a `title` is wider", "panel low: it is too high for its area and drawn at", "panel full: it has more than fits", "panel away: its area top-right 0.100", "is outside the picture", "view v: its area", "reaches out of the picture", "g:bag was open: "] { assert!(t.contains(wants), "{wants}\n{t}"); }
    assert!(!t.contains("panel fine") && t.matches("panel narrow").count() == 1, "{t}");
}

/// For trying things out: what a script says holds against the picture.
#[test]
fn a_screen_that_stays_as_it_was_set() {
    let mut s = set("fixed");
    two_screens(&mut s);
    s.puppet("p", "awake-on = [\"*:walking\", \"*:map\"]");
    s.b.host.step(1000);
    s.b.told("p");
    let fix = |s: &Set, name: &str, open| { s.b.host.hub().fix_screen(name, open); };
    fix(&s, "g:map", Some(true));
    fix(&s, "g:walking", Some(false));
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:map open", "screen g:walking closed"]);
    // Also when the game ends and begins, and when whoever describes it is loaded again.
    s.b.screen.game(Game::Gone);
    s.b.host.step(1000);
    s.b.screen.game(Game::Front);
    s.b.host.step(1000);
    s.puppet("game", &their_looks());
    s.b.host.step(1000);
    assert_eq!(s.b.host.hub().open.iter().collect::<Vec<_>>(), ["g:map"]);
    s.b.told("p");
    // One that nobody describes.
    fix(&s, "g:bag", Some(true));
    assert!(s.b.host.hub().open.contains("g:bag"));
    fix(&s, "g:bag", None);
    assert!(!s.b.host.hub().open.contains("g:bag"));
    s.b.host.step(1000);
    s.b.told("p");
    fix(&s, "g:map", None);
    fix(&s, "g:walking", None);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:map closed", "screen g:walking open"]);
}

/// "it can be described several times, also by several plugins: one match is enough"
#[test]
fn a_screen_described_twice_by_one_plugin() {
    let mut s = set("twice");
    let which = two_screens(&mut s);
    let def = |file: &str| format!("[[screen]]\ngame = \"g\"\nid = \"either\"\nlooks = [{{ at = [\"top-left\", 0.0, 0.0, 0.1, 0.1], file = \"{file}\", score = 0.9 }}]\n");
    s.puppet("both", &(def("walking.png") + &def("map.png")));
    s.puppet("p", "awake-on = [\"g:either\"]");
    s.b.host.step(1000);
    assert!(s.b.told("p").contains(&"screen g:either open".to_string()));
    which.store(1, Relaxed);
    s.b.host.step(1000);
    assert_eq!(s.b.told("p"), ["screen g:walking closed", "screen g:map open"], "the other description takes over without a gap");
}

#[test]
fn a_setting_with_choices() {
    let mut s = set("choices");
    s._state.put("p/settings.json", br#"{"s":"gone"}"#);
    s.puppet("p", "[[setting]]\nid = \"s\"\nname = \"s\"\ndefault = \"a\"\nchoices = [[\"a\", \"甲\"], [\"b\", \"乙\"]]");
    s.b.host.step(10);
    s.b.told("p");
    assert!(s.b.host.hub().set_setting("p", "s", "c").unwrap_err().contains("Known: a, b"));
    assert!(s.b.host.hub().set_setting("p", "t", "a").unwrap_err().contains("Known: s"));
    s.b.host.hub().set_setting("p", "s", "b").unwrap();
    s.b.host.step(10);
    assert_eq!(s.b.told("p"), ["setting s b"]);
    assert_eq!(std::fs::read_to_string(s._state.0.join("p/settings.json")).unwrap().split_whitespace().collect::<String>(), r#"{"s":"b"}"#);
}

#[test]
fn a_setting_that_could_not_be_written_is_written_later() {
    let mut s = set("late");
    s.puppet("p", "[[setting]]\nid = \"s\"\nname = \"s\"\ndefault = \"a\"\nchoices = [[\"a\", \"甲\"], [\"b\", \"乙\"]]");
    // In the place of the new file.
    let stands = s._state.0.join("p/settings.new");
    std::fs::create_dir_all(&stands).unwrap();
    assert!(s.b.host.hub().set_setting("p", "s", "b").is_err());
    std::fs::remove_dir(&stands).unwrap();
    s.b.host.step(6000);
    assert!(std::fs::read_to_string(s._state.0.join("p/settings.json")).unwrap().contains("\"b\""));
}

/// A game's plugin says how all drawings look, also those of others.
#[test]
fn the_skin_of_the_game() {
    let mut s = set("skin");
    let game = |more: &str| format!("[game]\nid = \"g\"\nwindow = {{ class = \"c\", title = [\"t\"] }}\n{more}");
    let dir = s.dir.0.clone();
    assert!(s.b.host.puppet(&toml("g", &game("skin = \"skin.toml\"")), &dir).unwrap_err().contains("skin.toml"));
    s.dir.put("skin.toml", b"[icon]\nsise = 30");
    assert!(s.b.host.puppet(&toml("g", &game("skin = \"skin.toml\"")), &dir).unwrap_err().contains("Known: size"));
    let size = |s: &Set| s.b.host.hub().scene().skin.icon.size;
    s.puppet("g", &game(""));
    assert_eq!(size(&s), 24.0);
    s.dir.put("skin.toml", b"[icon]\nsize = 30");
    let before = s.b.host.hub().scene().serial;
    s.puppet("g", &game("skin = \"skin.toml\""));
    assert!(size(&s) == 30.0 && s.b.host.hub().scene().serial > before);
}

/// Settings that cannot be read do not keep the plugin away.
#[test]
fn damaged_settings() {
    let mut s = set("damaged");
    s._state.put("p/settings.json", b"{");
    s.puppet("p", "[[setting]]\nid = \"s\"\nname = \"s\"\ndefault = 1");
    assert!(s.b.host.hub().reports.iter().any(|r| r.text.contains("settings.json")));
}

/// The number that the game prints into its corner is read again and again, and a larger area lies over it: no picture has it.
#[test]
fn the_number_of_the_player_is_in_no_picture() {
    use buoy::contract::{Area, Corner};
    use buoy::picture::{Image, Rect, Shot};
    let (state, home) = (Folder::new("state-private"), Folder::new("private"));
    let number = |x: i32, y: i32, w: u32, h: u32| Rect { x: 40, y: 1044, w: 200, h: 32 }.meets(&Rect { x, y, w, h });
    // Nothing else is as bright.
    let screen = Screen::new((1920, 1080), Box::new(move |x, y| [if number(x as i32, y as i32, 1, 1) { 255 } else { 40 + (x * 7 + y * 5) as u8 % 100 }; 3]));
    let mut b = Bench::new(&state, screen, For::Player, Some(BEGIN));
    let j = buoy::journal::Journal::begin(&home.0, &home.0).unwrap();
    b.host.log(j.clone());
    let game = b.host.puppet(&toml("g", ""), &state.0).unwrap();
    let other = b.host.puppet(&toml("p", ""), &state.0).unwrap();
    let area = |x: f32, y: f32, w: f32, h: f32| Area { origin: Corner::BottomLeft, x: x / 1080.0, y: -y / 1080.0, w: w / 1080.0, h: h / 1080.0 };
    b.host.hub().private(&game, vec![area(36.0, 40.0, 208.0, 40.0)]);
    b.host.step(500);
    for n in 0..4 {
        let small = b.host.hub().place(&area(36.0, 40.0, 208.0, 40.0));
        let large = b.host.hub().place(&area(0.0, 200.0, 300.0, 200.0));
        let of = b.host.picture(large).unwrap();
        let mut h = b.host.hub();
        h.looked_at(&game, small);
        h.looked_at(&other, large);
        h.keep(&game, Shot { of: of.clone(), at: small }).unwrap();
        h.keep(&other, Shot { of, at: large }).unwrap();
        if n == 2 { h.noted(); }
        drop(h);
        b.host.step(3500);
    }
    j.flush();
    let run = j.folder().unwrap();
    let pictures: Vec<_> = std::fs::read_dir(&run).unwrap().flatten().filter(|f| f.path().is_dir()).flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten()).map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    assert!(pictures.len() > 1, "{pictures:?}");
    for p in pictures {
        let i = Image::decode(&std::fs::read(&p).unwrap()).unwrap();
        assert!((i.w, i.h) == (300, 200) && i.rgba.chunks_exact(4).all(|p| p[0] < 200) && i.rgba.chunks_exact(4).filter(|p| p[0] > 30).count() > 45_000, "{p:?}: {} x {}", i.w, i.h);
    }
    drop(b);
    j.end();
}

/// What goes to the log when the player says so, and that nothing large does.
#[test]
fn a_moment_for_the_log() {
    let (state, home) = (Folder::new("state-log"), Folder::new("log"));
    let gray = |x: u32, y: u32| (40.0 + 200.0 * mix((x / 6) as i64, (y / 6) as i64, 7)) as u8;
    let picture = |x0: u32, y0: u32, w: u32, h: u32| png(w, h, &(0..w * h).map(|i| gray(x0 + i % w, y0 + i / w)).collect::<Vec<_>>());
    let every = plugin("every");
    every.put("sign.png", &picture(108, 108, 216, 216));
    every.put("sheet.png", &picture(0, 0, 400, 400));
    let screen = Screen::new((1920, 1080), Box::new(move |x, y| [gray(x, y); 3]));
    let mut b = Bench::new(&state, screen.clone(), For::Player, Some(BEGIN));
    let j = buoy::journal::Journal::begin(&home.0, &home.0).unwrap();
    b.host.log(j.clone());
    b.host.puppet("id = \"p\"\nname = \"p\"\nversion = \"0\"\ninterface = \"0.3\"\ngives = [\"position@1\"]", &state.0).unwrap();
    b.fact("p", "position@1", Some(json!({ "chart": "city", "floor": "", "or": [], "x": 1, "y": 2, "turn": 3, "sure": 1 })));
    b.host.add(&every.0).unwrap();
    b.open("city:walking", true);
    b.host.step(3000);
    let folders = || { j.flush(); std::fs::read_dir(j.folder().unwrap()).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect::<Vec<_>>() };
    assert!(folders().is_empty(), "nothing went wrong");
    let quiet = b.host.hub().scene().panels.len();
    b.host.hub().noted();
    b.host.step(200);
    let sign = b.host.hub().scene().panels.pop().unwrap();
    assert_eq!((b.host.hub().scene().panels.len(), sign.0.as_str(), sign.1.texts().next()), (quiet + 1, "", Some("问题已标记")));
    b.host.step(3000);
    assert_eq!(b.host.hub().scene().panels.len(), quiet, "and gone again");
    let [one] = &folders()[..] else { panic!("{:?}", folders()) };
    let list = std::fs::read_to_string(one.join("kept.csv")).unwrap();
    assert!(list.lines().skip(1).count() > 0 && list.lines().skip(1).all(|l| l.ends_with(",108,108,216,216,1920,1080")), "{list}");
    assert_eq!(std::fs::read_to_string(one.join("play.txt")).unwrap(), "0 screen city:sign open\n0 screen city:walking open\n");
    // He is where nobody can get so fast.
    b.fact("p", "position@1", Some(json!({ "chart": "city", "floor": "", "or": [], "x": 1, "y": 2, "turn": 3, "sure": 1 })));
    b.host.step(100);
    b.fact("p", "position@1", Some(json!({ "chart": "city", "floor": "", "or": [], "x": 900, "y": 2, "turn": 3, "sure": 1 })));
    b.host.step(100);
    assert!(folders().iter().any(|f| f.to_string_lossy().ends_with("-jump")), "{:?}", folders());
    // Without the game in front there is no picture to be had, and the words are kept all the same.
    screen.game(Game::Covered);
    b.host.step(60_000);
    b.host.hub().noted();
    b.host.step(500);
    assert_eq!(folders().len(), 2);
    let t = std::fs::read_to_string(j.folder().unwrap().join("log.txt")).unwrap();
    assert_eq!(t.matches("NOTED: ").count(), 2, "{t}");
    assert!(t.contains("position city 900.0 2.0, sure 1, 899 from where he was") && t.contains("the game is covered") && t.contains("% of a core"), "{t}");
    drop(b);
    j.end();
}

/// A sign keeps a picture of what the plugin names as free of anything that tells who plays, and of nothing else: here all outside of that is
/// red. And none where that is not sure.
#[test]
fn a_sign_keeps_a_picture_without_who_plays() {
    let state = Folder::new("state-photo");
    // 0.8 x 0.4 of the height around the middle of 1920 x 1080.
    let paint = |x: u32, y: u32| if (528..1392).contains(&x) && (324..756).contains(&y) { [0, 160, 0] } else { [255, 0, 0] };
    let mut b = Bench::new(&state, Screen::new((1920, 1080), Box::new(paint)), For::Developer, Some(BEGIN));
    let dir = Folder::new("photo");
    let game = |photo: &str| toml("g", &format!("gives = [\"position@1\", \"walking@1\"]\n[[screen]]\nid = \"walking\"\nfact = \"walking@1\"\n[game]\nid = \"g\"\nwindow = {{ title = [\"g\"] }}\n{photo}"));
    b.host.puppet(&game("photo = [\"middle\", -0.4, -0.2, 0.8, 0.4]"), &dir.0).unwrap();
    let mut x = 0.0;
    let put = |b: &mut Bench, x: &mut f64| -> Option<Vec<u8>> {
        // Far from the one before, and later than the key would change that.
        *x += 100.0;
        let x = *x;
        b.fact("g", "position@1", Some(place(x)));
        b.host.step(7000);
        b.host.hub().put_down();
        let id = b.host.hub().fresh().unwrap().to_string();
        b.host.step(1500);
        let f = state.0.join(format!("me/sets/own/{id}.jpg"));
        let first = std::fs::read(&f).ok();
        // Another sign there is the same one, and its picture that of the moment when he put it down.
        b.host.hub().put_down();
        assert_eq!(b.host.hub().fresh(), Some(id.as_str()));
        b.host.step(1500);
        assert_eq!(std::fs::read(&f).ok(), first);
        first
    };
    b.fact("g", "walking@1", Some(json!({})));
    assert!(put(&mut b, &mut x).is_none(), "something else may lie over the game, or it is a phone");
    b.screen.0.lock().unwrap().alone = true;
    b.fact("g", "walking@1", None);
    assert!(put(&mut b, &mut x).is_none(), "a menu may show his name");
    b.fact("g", "walking@1", Some(json!({})));
    b.open("g:map", true);
    assert!(put(&mut b, &mut x).is_none(), "the map");
    b.open("g:map", false);
    // A plugin sees a menu later than it is there: then it may have been on the picture already.
    x += 100.0;
    b.fact("g", "position@1", Some(place(x)));
    b.host.step(7000);
    b.host.hub().put_down();
    let id = b.host.hub().fresh().unwrap().to_string();
    b.host.step(700);
    b.fact("g", "walking@1", None);
    b.host.step(100);
    b.fact("g", "walking@1", Some(json!({})));
    b.host.step(3000);
    assert!(b.screen.0.lock().unwrap().taken.iter().any(|t| t.1.iter().any(|r| (r.w, r.h) == (864, 432))) && !state.0.join(format!("me/sets/own/{id}.jpg")).exists(), "it was taken, and not kept");
    let i = buoy::picture::Image::decode(&put(&mut b, &mut x).expect("a picture")).unwrap();
    assert_eq!((i.w, i.h), (864, 432));
    assert!(i.rgba.chunks_exact(4).all(|p| p[0] < 40 && p[1] > 120), "nothing from outside");
    // One whose mark is gone goes with the next start; the others stay.
    let have = || { let mut n: Vec<String> = std::fs::read_dir(state.0.join("me/sets/own")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect(); n.sort(); n };
    put(&mut b, &mut x).unwrap();
    let two = have();
    assert_eq!(two.len(), 2);
    let gone = two[0].trim_end_matches(".jpg");
    b.host.hub().map(&json!({ "what": "set", "id": "", "of": [["places", gone, null]] })).unwrap();
    b.host.step(3000);
    drop(b);
    let b = Bench::new(&state, Screen::new((1920, 1080), Box::new(paint)), For::Developer, Some(BEGIN));
    assert_eq!(have(), two[1..]);
    // A plugin that does not say where that is sure gets none.
    let mut b = b;
    b.screen.0.lock().unwrap().alone = true;
    b.host.puppet(&game(""), &dir.0).unwrap();
    b.fact("g", "walking@1", Some(json!({})));
    assert!(put(&mut b, &mut x).is_none());
}
