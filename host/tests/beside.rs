//! Two plugins over one game: neither knows of the other, and the game is disturbed no more often than by one.

mod bench;
use bench::*;
use buoy::host::{Common, Host};
use buoy::hub::Options;
use buoy::words::For;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

const LOOK: &str = "[game]\nid = \"g\"\nwindow = { class = \"G\", title = [\"G\"] }\n[[screen]]\nid = \"walking\"\nlooks = [{ at = [\"top-left\", 0.1, 0.1, 0.05, 0.05], file = \"grey.png\", score = 0.8 }]";
fn toml(id: &str, more: &str) -> String { format!("id = \"{id}\"\nname = \"x\"\nversion = \"1\"\ninterface = \"0.3\"\n{more}\n") }
fn options(state: &Folder) -> Options { Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::new(), ours: true, chosen: BTreeMap::new(), game: Some("g".into()), phone: false } }

struct Two { screen: Screen, common: Common, hosts: Vec<Host>, _all: Vec<Folder> }
/// So many hosts over one game, each with the same two parts; the later ones come some time after the first.
fn hosts(n: usize) -> Two {
    let screen = Screen::new((1920, 1080), Box::new(|x, y| [(x * 7 % 251) as u8, (y * 5 % 241) as u8, 90]));
    let common = Common::new(Box::new(screen.clone()), None).unwrap();
    let (mut hosts, mut all) = (vec![], vec![]);
    for i in 0..n {
        let (state, dir) = (Folder::new("beside"), Folder::new("parts"));
        dir.put("grey.png", include_bytes!("bench/grey.png"));
        let mut h = Host::beside(&format!("p{i}"), options(&state), &common, Arc::new(Web::default())).unwrap();
        h.puppet(&toml("game", &format!("gives = [\"position@1\"]\n{LOOK}")), &dir.0).unwrap();
        h.puppet(&toml("lead", "needs = [\"position@1\"]\n[[key]]\nid = \"k\"\nname = \"k\"\ndefault = \"Alt+C\""), &dir.0).unwrap();
        hosts.push(h);
        all.extend([state, dir]);
        std::thread::sleep(Duration::from_millis(130));
    }
    Two { screen, common, hosts, _all: all }
}
fn run(t: &mut Two, ms: u64) {
    let (common, begun) = (t.common.clone(), Instant::now());
    Host::together(&common, &mut t.hosts.iter_mut().collect::<Vec<_>>(), |_| begun.elapsed() >= Duration::from_millis(ms));
}

#[test]
fn two_disturb_the_game_no_more_than_one() {
    let count = |n: usize| { let mut t = hosts(n); run(&mut t, 700); let before = t.screen.0.lock().unwrap().taken.len(); run(&mut t, 4000); let w = t.screen.0.lock().unwrap(); w.taken.len() - before };
    let (one, three) = (count(1), count(3));
    assert!(one >= 5 && three <= one + 1, "{one} pictures for one, {three} for three");
}

/// Every thread of a host that is gone ends, or each game that is left would stay in memory with all that it had.
#[test]
fn of_one_that_goes_nothing_stays() {
    let (state, net) = (Folder::new("gone"), Arc::new(Web::default()));
    let common = Common::new(Box::new(Screen::new((640, 360), Box::new(|_, _| [90; 3]))), None).unwrap();
    let mut h = Host::beside("p", options(&state), &common, net.clone()).unwrap();
    let begun = Instant::now();
    Host::together(&common, &mut [&mut h], |_| begun.elapsed() >= Duration::from_millis(300));
    assert!(Arc::strong_count(&net) > 2, "those that fetch have it");
    drop(h);
    let begun = Instant::now();
    while Arc::strong_count(&net) > 1 { assert!(begun.elapsed() < Duration::from_secs(5), "{} threads are left", Arc::strong_count(&net) - 1); std::thread::sleep(Duration::from_millis(20)); }
}

#[test]
fn what_one_says_the_other_never_hears() {
    let mut t = hosts(2);
    let place = json!({ "chart": "surface", "floor": "", "or": [], "x": 1.0, "y": 0.0, "turn": 0.0, "sure": 1.0 }).to_string();
    t.hosts[0].hub().publish("game", "position@1", Some(place), false).unwrap();
    run(&mut t, 300);
    assert!(t.hosts[0].hub().facts.contains_key("position@1") && !t.hosts[1].hub().facts.contains_key("position@1"));
    // One goes, the other stays as it is.
    t.hosts.remove(0);
    run(&mut t, 300);
    assert_eq!(t.common.all().iter().map(|s| s.whose.clone()).collect::<Vec<_>>(), ["p1"]);
    assert_eq!(t.hosts[0].hub().slots.len(), 2);
}
