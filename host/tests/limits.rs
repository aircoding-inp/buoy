//! What a plugin does wrong costs only itself.
mod bench;
use bench::*;
use buoy::hub::Game;
use buoy::words::For;
use std::sync::OnceLock;
use std::time::Instant;

fn unruly() -> &'static Folder { static F: OnceLock<Folder> = OnceLock::new(); F.get_or_init(|| plugin("unruly")) }
fn screen() -> Screen { Screen::new((1920, 1080), Box::new(|x, y| [(x / 8) as u8, (y / 8) as u8, 90])) }

/// What counts is the plugin's own time on a core; on a busy PC the clock on the wall runs further, hence the wide bounds below.
/// Loads it twice, under two names; the first does what `act` says, the second must not notice.
fn run(act: &str, who: For) -> (Bench, Option<String>, f64) {
    let state = Folder::new(&format!("state-{}-{who:?}", act.replace(' ', "-")));
    let mut b = Bench::new(&state, screen(), who, Some(BEGIN));
    let other = Folder::new(&format!("other-{}-{who:?}", act.replace(' ', "-")));
    for f in ["plugin.wasm", "plugin.toml"] {
        let c = std::fs::read(unruly().0.join(f)).unwrap();
        let c = if f == "plugin.toml" { String::from_utf8(c).unwrap().replacen("\"unruly\"", "\"other\"", 1).replace("items@1", "places@1").into_bytes() } else { c };
        other.put(f, &c);
    }
    let sheet = png(64, 64, &(0..64 * 64).map(|i| (mix(i % 64, i / 64, 1) * 255.0) as u8).collect::<Vec<_>>());
    unruly().put("sheet.png", &sheet);
    std::fs::create_dir_all(state.0.join("unruly")).unwrap();
    std::fs::write(state.0.join("unruly/settings.json"), format!("{{\"act\":\"{act}\"}}")).unwrap();
    b.host.add(&unruly().0).unwrap();
    b.host.add(&other.0).unwrap();
    b.host.step(10);
    let t = Instant::now();
    let _ = b.host.hub().key("unruly", "act");
    b.host.step(500);
    let took = t.elapsed().as_secs_f64();
    b.told("other");
    b.host.hub().key("other", "act").unwrap();
    b.host.step(10);
    assert_eq!(b.told("other"), ["key act"], "{act}: the other plugin");
    let s = b.stopped("unruly");
    (b, s, took)
}

#[test]
fn endless_loops() {
    let (_, why, took) = run("loop", For::Player);
    assert!(why.as_ref().is_some_and(|w| w.contains("more than 5 s in one go")), "{why:?}");
    assert!((4.5..30.0).contains(&took), "stopped after {took:.2} s");
    let why = run("loop at start", For::Player).1;
    assert!(why.as_ref().is_some_and(|w| w.contains("more than 20 s in one go")), "{why:?}");
}

#[test]
fn crashes_tell_where() {
    let (b, why, _) = run("panic", For::Developer);
    assert!(why.is_some_and(|w| w.starts_with("crashed")));
    let log = b.trace.lock().unwrap().join("\n");
    assert!(log.contains("index out of bounds") && log.contains("lib.rs"), "{log}");
    assert!(run("deep", For::Player).1.is_some_and(|w| w.starts_with("used up its stack")));
}

#[test]
fn memory() {
    let (b, why, _) = run("memory", For::Player);
    assert_eq!(why.as_deref(), Some("wanted more than 64 MB"));
    assert!(b.host.hub().slots["unruly"].stats.memory <= 64 << 20);
    assert!(run("frames", For::Player).1.is_some_and(|w| w.contains("frames")));
}

#[test]
fn misuse_is_named() {
    for (act, says) in [("outside", "reaches out of the frame of 216 x 216"), ("word", "unknown look \"shiny\". Known: text, title"), ("not mine", "not under `gives`"), ("end", "no row or column"), ("nan", "infinite or none")] {
        let why = run(act, For::Developer).1;
        assert!(why.as_ref().is_some_and(|w| w.contains(says)), "{act}: {why:?}");
    }
    // A player is spared what only an author can mend.
    assert_eq!(run("word", For::Player).1, None);
    let (b, why, _) = run("patch", For::Developer);
    assert_eq!(why, None);
    assert!(b.host.hub().slots["unruly"].stats.calls["atlas.locate"] == 1);
}

#[test]
fn what_is_allowed() {
    assert_eq!(run("timers", For::Player).1, None);
    assert_eq!(run("long but fine", For::Player).1, None);
}

/// The same in real time, with threads that do not wait for each other: it hangs at a quarter of a core, is stopped, and begins again
/// by itself.
#[test]
fn a_loop_in_real_time() {
    let state = Folder::new("state-real");
    std::fs::create_dir_all(state.0.join("unruly")).unwrap();
    std::fs::write(state.0.join("unruly/settings.json"), "{\"act\":\"loop\"}").unwrap();
    let mut b = Bench::new(&state, screen(), For::Player, None);
    let folder = plugin("unruly");
    b.host.add(&folder.0).unwrap();
    let t = Instant::now();
    let mut pressed = None;
    b.host.run(|h| {
        let mut hub = h.hub();
        if pressed.is_none() && hub.game == Game::Front && hub.key("unruly", "act").is_ok() { pressed = Some(Instant::now()); h.wake(); }
        t.elapsed().as_secs() >= 50 || matches!(hub.slots["unruly"].stage, buoy::hub::Stage::Stopped(_))
    });
    let took = pressed.unwrap().elapsed().as_secs_f64();
    // 5 s of work, of which the first may be done at once: 1 + 4 * 4 s, longer where the PC is busy.
    assert!(b.stopped("unruly").is_some_and(|w| w.contains("5 s in one go")) && took > 14.0, "after {took:.2} s: {:?}", b.stopped("unruly"));
    let (t, life) = (Instant::now(), b.host.hub().slots["unruly"].me.life);
    b.host.run(|h| h.hub().slots["unruly"].stage == buoy::hub::Stage::Runs || t.elapsed().as_secs() > 10);
    assert!(b.stopped("unruly").is_none() && b.host.hub().slots["unruly"].me.life > life && (1.8..6.0).contains(&t.elapsed().as_secs_f64()), "after {:?}", t.elapsed());
    // Loaded again while it loops: the old one goes, the new one lives.
    b.host.add(&folder.0).unwrap();
    let t = Instant::now();
    b.host.run(|h| { let _ = h.hub().key("unruly", "act"); t.elapsed().as_millis() >= 100 });
    b.host.add(&folder.0).unwrap();
    let t = Instant::now();
    b.host.run(|h| h.hub().slots["unruly"].stage == buoy::hub::Stage::Runs || t.elapsed().as_secs() > 3);
    assert_eq!(b.stopped("unruly"), None);
}

/// Files from a source: only after the player agreed, only what its list names, and the plugin hears how it ended.
#[test]
fn files_that_come_later() {
    let state = Folder::new("state-files");
    std::fs::create_dir_all(state.0.join("unruly")).unwrap();
    std::fs::write(state.0.join("unruly/settings.json"), "{\"act\":\"files\"}").unwrap();
    let folder = plugin("unruly");
    let toml = std::fs::read_to_string(folder.0.join("plugin.toml")).unwrap() + "\n[[data]]\nid = \"d\"\nfrom = \"https://example.org/d\"\nlist = \"files.txt\"\n";
    folder.put("plugin.toml", toml.as_bytes());
    let mut b = Bench::new(&state, screen(), For::Player, Some(BEGIN));
    b.host.add(&folder.0).unwrap();
    b.host.step(10);
    b.key("unruly", "act");
    assert!(b.web.0.lock().unwrap().is_empty(), "nothing leaves this PC before the player agrees");
    // That happens in the program's window, so the game is not in front.
    b.screen.game(Game::Covered);
    b.host.step(500);
    b.told("unruly");
    b.host.hub().let_fetch("unruly", true);
    b.host.step(10_000);
    let told = b.told("unruly");
    assert_eq!(told, ["file nowhere.bin failed", "file missing.bin failed", "file photos/001.jpg here"], "in the order it becomes known");
    // Those on the list are asked for at once, so either may be the first; the one that failed is asked for again, and he hears of it once.
    let mut asked = b.web.0.lock().unwrap().clone();
    asked[1..].sort();
    asked.dedup();
    assert_eq!(asked, ["https://example.org/d/files.txt", "https://example.org/d/p/1.jpg", "https://example.org/d/p/missing.bin"]);
}
