//! What somebody meets who writes a plugin with nothing but the template.
mod bench;
use bench::*;
use buoy::words::For;
use buoy::{make, package};

/// The whole way: begun, built, packed, checked, and run as a stranger's.
#[test]
fn a_plugin_from_the_template() {
    let all = Folder::new("author");
    let own = all.0.join("mine");
    make::begin(&own, "mine").unwrap();
    // On its own, in a folder far from this repository.
    make::build(&own).unwrap_or_else(|e| panic!("{e}"));
    all.put("mine/dev/game.png", b"not for players");
    all.put("mine/buoy-dev.exe", b"nor this");
    let files = package::gather(&own).unwrap();
    assert_eq!(files.keys().map(String::as_str).collect::<Vec<_>>(), ["LICENSE", "plugin.toml", "plugin.wasm"]);
    let zip = package::pack(&files).unwrap();
    let files = package::open(&zip).unwrap();
    let m = package::check(&files, For::Developer).unwrap();
    package::runs(&files, &m).unwrap();
    assert!(m.is.id == "mine" && zip.len() < package::MOST / 4, "{} bytes", zip.len());

    let (state, to) = (Folder::new("state-author"), Folder::new("installed"));
    for (n, b) in &files { to.put(n, b); }
    let mut b = Bench::new(&state, Screen::new((1920, 1080), Box::new(|_, _| [50; 3])), For::Developer, Some(BEGIN));
    b.host.hub().options.ours = false;
    b.host.add(&to.0).unwrap();
    b.host.step(1_000);
    b.screen.0.lock().unwrap().paint = Box::new(|_, _| [200; 3]);
    b.host.step(1_000);
    assert_eq!(b.stopped("mine"), None);
    let text = |b: &Bench| b.panels()[0].texts().map(String::from).collect::<Vec<_>>();
    assert!(text(&b).contains(&"2 次".to_string()), "{:?}", text(&b));
    b.key("mine", "zero");
    assert!(text(&b).contains(&"0 次".to_string()), "{:?}", text(&b));
}

/// The author's own stays as it is, the library becomes that of this program.
#[test]
fn a_newer_library() {
    let all = Folder::new("renew");
    let own = all.0.join("mine");
    make::begin(&own, "mine").unwrap();
    let read = |f: &str| std::fs::read_to_string(own.join(f)).unwrap();
    let (wit, yml) = (read("buoy/overlay.wit"), read(".github/workflows/release.yml"));
    all.put("mine/src/lib.rs", b"mine");
    all.put("mine/buoy/overlay.wit", b"old");
    all.put("mine/.github/workflows/release.yml", yml.replace(env!("CARGO_PKG_VERSION"), "0.0.1").as_bytes());
    make::renew(&own).unwrap();
    assert_eq!((read("src/lib.rs").as_str(), read("buoy/overlay.wit"), read(".github/workflows/release.yml")), ("mine", wit, yml));
    assert!(make::renew(&all.0).unwrap_err().contains("no folder buoy"));
}

#[test]
fn a_name_that_is_none() { assert!(make::begin(&Folder::new("bad").0, "Meine").unwrap_err().contains("letters")); }

/// It says `interface = "0.3"` but calls what came later.
#[test]
fn more_than_it_says() {
    let f = plugin("every");
    let mut files = package::gather(&f.0).unwrap();
    let text = String::from_utf8(files["plugin.toml"].clone()).unwrap();
    let text = text.replace("needs = [\"position@1\"]", "needs = []").replace("uses = [", "uses = [\"position@1\", ").replace(&format!("interface = \"{}\"", buoy::contract::version_text()), "interface = \"0.3.2\"");
    let m = package::Whole::read(For::Player, |_| Ok(text.clone())).unwrap();
    assert!(package::runs(&files, &m).unwrap_err().contains("interface 0.3."));
    files.insert("plugin.wasm".into(), b"\0asm\x0d\0\x01\0".to_vec());
    assert!(package::runs(&files, &m).is_ok(), "an empty one asks for nothing");
}
