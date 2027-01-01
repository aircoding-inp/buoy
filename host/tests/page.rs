//! What the page reckons by itself, without a window: its modules run in node. Where that is missing nothing is tested.

use std::process::Command;

#[test]
fn routes() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/page");
    let Ok(o) = Command::new("node").arg("trace.mjs").current_dir(folder).output() else { return eprintln!("no node") };
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// What the page shows of sharing, and when it shows nothing of it; and what it tells the program of the cards and settings that he leaves.
#[test]
fn sharing() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/page");
    let Ok(o) = Command::new("node").arg("sharing.mjs").current_dir(folder).output() else { return eprintln!("no node") };
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// What the page offers for each kind of a map's data: nothing goes of what the map cannot do without, and nothing without his word.
#[test]
fn stock() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/page");
    let Ok(o) = Command::new("node").arg("stock.mjs").current_dir(folder).output() else { return eprintln!("no node") };
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// Which place's words the key opens over the game: the one he is led to while he is near it, else what is beside him, and nothing from afar.
#[test]
fn zone() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/page");
    let Ok(o) = Command::new("node").arg("zone.mjs").current_dir(folder).output() else { return eprintln!("no node") };
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// A slip in one file leaves the whole window empty.
#[test]
fn every_file_can_be_read() {
    let ui = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/ui"));
    // Node takes a file for a module by its name.
    let at = std::env::temp_dir().join(format!("buoy-page-{}.mjs", std::process::id()));
    for f in std::fs::read_dir(ui).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "js")) {
        std::fs::copy(&f, &at).unwrap();
        let o = Command::new("node").arg("--check").arg(&at).output();
        let _ = std::fs::remove_file(&at);
        let Ok(o) = o else { return eprintln!("no node") };
        assert!(o.status.success(), "{}: {}", f.display(), String::from_utf8_lossy(&o.stderr));
    }
}
