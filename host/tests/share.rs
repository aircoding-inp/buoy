//! A slow plugin keeps to its share of a core and is left alone; one that breaks is stopped and begins again. All in one test after the
//! other, because the time of the whole process is measured.
mod bench;
use bench::*;
use buoy::hub::{Game, SHARE, Stage};
use buoy::words::For;
use std::sync::Mutex;
use std::time::Instant;

static ONE: Mutex<()> = Mutex::new(());
fn grey() -> Screen { Screen::new((1920, 1080), Box::new(|_, _| [90; 3])) }
fn bench(act: &str, start: Option<u64>) -> (Bench, Folder, Folder) {
    let state = Folder::new("share");
    std::fs::create_dir_all(state.0.join("unruly")).unwrap();
    std::fs::write(state.0.join("unruly/settings.json"), format!("{{\"act\":\"{act}\"}}")).unwrap();
    (Bench::new(&state, grey(), For::Player, start), plugin("unruly"), state)
}
fn lines(b: &Bench) -> Vec<String> { b.trace.lock().unwrap().iter().filter(|l| l.contains("! stopped")).cloned().collect() }

/// What it cannot do in its share it does later, whether it is always a little or at once far more than it may be ahead.
#[test]
fn slow_is_no_fault() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for work in [30_000, 5_000_000] {
        const SECONDS: f64 = 20.0;
        let (mut b, f, _s) = bench(&format!("work:{work}"), None);
        b.host.add(&f.0).unwrap();
        let mut from = None;
        b.host.run(|h| {
            if from.is_none() { let mut hub = h.hub(); if hub.game == Game::Front && hub.key("unruly", "act").is_ok() { from = Some((Instant::now(), buoy::machine::load().0)); } }
            from.is_some_and(|f| f.0.elapsed().as_secs_f64() > SECONDS)
        });
        // The processor time of all this program, so the host's own is in it as well.
        let used = (buoy::machine::load().0 - from.unwrap().1) as f64 / 1000.0;
        let most = SHARE * SECONDS + 1.0;
        println!("work:{work}: {used:.2} s of a core in {SECONDS} s\n{}", b.host.summary());
        assert_eq!(b.stopped("unruly"), None);
        assert!((0.6 * most..1.15 * most).contains(&used), "{used:.2} s of a core, {most} s allowed");
        assert!(b.host.hub().slots["unruly"].stats.handled > 1);
    }
}

/// Each time later, in the end not at all; one line in the log each time; the player reads one line while there is no guidance.
#[test]
fn what_breaks_comes_back_later_each_time() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (mut b, f, _s) = bench("panic at start", Some(BEGIN));
    b.host.hub().live = true;
    b.host.add(&f.0).unwrap();
    let says = |b: &Bench| b.panels().iter().flat_map(|p| p.pieces.iter().filter_map(|p| match p { buoy::overlay::Piece::Text(t, _) => Some(t.clone()), _ => None }).collect::<Vec<_>>()).collect::<Vec<_>>();
    b.host.step(500);
    assert_eq!((lines(&b).len(), says(&b)), (1, vec![]), "back in a moment, so not a word");
    b.host.step(5_000);
    assert_eq!((lines(&b).len(), says(&b)), (2, vec!["指引正在恢复".to_string()]));
    b.screen.game(Game::Covered);
    b.host.step(1_000);
    assert_eq!(says(&b).len(), 0);
    b.screen.game(Game::Front);
    b.host.step(3_600_000);
    let all = lines(&b);
    assert_eq!(all.len(), 6, "{all:#?}");
    for (l, s) in all.iter().zip([2, 10, 30, 120, 600]) { assert!(l.ends_with(&format!("; begins again in {s} s")), "{l}"); }
    assert!(all[5].ends_with("; does not begin again by itself"));
    assert_eq!(says(&b), ["指引出错了"]);
    // The player begins it again: it has all its tries. And whoever ran well for a while has them too.
    b.host.hub().set_setting("unruly", "act", "panic").unwrap();
    b.host.add(&f.0).unwrap();
    b.host.step(1_000);
    assert_eq!((b.stopped("unruly"), says(&b).len()), (None, 0));
    for (n, wait, pause) in [(7, 0, 2), (8, 0, 10), (9, 400_000, 2)] {
        b.host.step(wait);
        b.key("unruly", "act");
        let all = lines(&b);
        assert!(all.len() == n && all[n - 1].contains("crashed") && all[n - 1].ends_with(&format!("; begins again in {pause} s")), "{all:#?}");
        b.host.step(pause * 1000 + 500);
        assert_eq!(b.host.hub().slots["unruly"].stage, Stage::Runs);
    }
    b.key("unruly", "act");
    b.host.remove("unruly");
    b.host.step(60_000);
    assert!(b.host.hub().slots.is_empty(), "taken away, it stays away");
}

/// A replay gives the same each time: there nobody waits and nobody comes back, it is only told.
#[test]
fn a_replay_only_tells() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (mut b, f, _s) = bench("panic", Some(BEGIN));
    b.host.add(&f.0).unwrap();
    b.host.step(10);
    b.key("unruly", "act");
    b.host.step(1_000_000);
    assert!(b.stopped("unruly").is_some() && lines(&b).len() == 1 && !lines(&b)[0].contains("again"), "{:?}", lines(&b));
}
