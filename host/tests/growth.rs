//! A plugin made for an older version of the interface runs unchanged.
//!
//! kept/ holds for each published version what the example "every" was then: the program, its plugin.toml, and all it
//! was told and answered. Those files never change; they go away only with the versions this program no longer runs.
//!
//! To let the interface grow: raise the version in overlay.wit, put `@since` before what is new, use it in "every" and
//! name the version in its plugin.toml, then `KEEP=1 cargo test --test growth`.
mod bench;
use bench::*;
use buoy::contract::{offers, parts, uses, version};
use buoy::words::For;
use serde_json::json;
use std::path::{Path, PathBuf};

fn kept() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept") }

/// What it is told and answered in a short made-up game.
fn life(folder: &Folder) -> Result<String, String> {
    let gray = |x: u32, y: u32| (40.0 + 200.0 * mix((x / 6) as i64, (y / 6) as i64, 7)) as u8;
    let picture = |x0: u32, y0: u32, w: u32, h: u32| png(w, h, &(0..w * h).map(|i| gray(x0 + i % w, y0 + i / w)).collect::<Vec<_>>());
    folder.put("sign.png", &picture(108, 108, 216, 216));
    folder.put("sheet.png", &picture(0, 0, 400, 400));
    folder.put("laid.json", br#"{"size":[800,400],"gaps":true,"ground":90,"levels":[20,230],"layers":[{"file":"sheet.png","x":-200}]}"#);
    let state = Folder::new("state-growth");
    let mut b = Bench::new(&state, Screen::new((1920, 1080), Box::new(move |x, y| [gray(x, y); 3])), For::Developer, Some(BEGIN));
    b.host.hub().options.agreed.insert("every".into());
    b.host.puppet("id = \"p\"\nname = \"p\"\nversion = \"0\"\ninterface = \"VERSION\"\ngives = [\"position@1\"]".replace("VERSION", &format!("{}.{}", version().0, version().1)).as_str(), &state.0)?;
    b.fact("p", "position@1", Some(json!({ "chart": "city", "floor": "", "or": [], "x": 1, "y": 2, "turn": 3, "sure": 1 })));
    b.host.add(&folder.0)?;
    b.host.step(3000);
    b.key("every", "go");
    b.host.hub().page("every", "area", "{}")?;
    b.host.hub().set_setting("every", "word", "b")?;
    b.host.step(8000);
    let scene = b.host.hub().scene();
    assert_eq!((scene.panels.len(), scene.panels[0].1.pieces.len(), scene.views.len(), scene.marks.iter().map(|m| m.2.items.len()).sum::<usize>()), (1, 18, 1, 3), "{scene}");
    b.open("city:walking", true);
    b.fact("p", "position@1", None);
    b.host.step(100);
    if let Some(why) = b.stopped("every") { return Err(why); }
    let all = b.trace.lock().unwrap();
    Ok(all.iter().filter_map(|l| l.split_once(" every ")?.1.trim().strip_prefix("log ")).fold(String::new(), |t, l| t + l + "\n"))
}

#[test]
fn old_plugins_run_unchanged() {
    let engine = buoy::plugin::engine().unwrap();
    // The one of today. From here on it is an old one.
    let now = plugin("every");
    let (a, b, c) = version();
    let name = format!("{a}.{b}.{c}");
    if std::env::var("KEEP").is_ok() && !kept().join(format!("{name}.wasm")).exists() {
        let told = life(&now).unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir_all(kept()).unwrap();
        for (from, to) in [("plugin.wasm", "wasm"), ("plugin.toml", "toml")] { std::fs::copy(now.0.join(from), kept().join(format!("{name}.{to}"))).unwrap(); }
        std::fs::write(kept().join(format!("{name}.txt")), told).unwrap();
    }

    for file in std::fs::read_dir(kept()).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "wasm")) {
        let of = file.file_stem().unwrap().to_str().unwrap();
        let folder = Folder::new("kept");
        for (from, to) in [("wasm", "plugin.wasm"), ("toml", "plugin.toml")] { folder.put(to, &std::fs::read(file.with_extension(from)).unwrap()); }
        // What it asks for is all there was then: nothing of it is gone, and nothing new pretends to be old.
        let asks = uses(&engine, &wasmtime::component::Component::from_file(&engine, &file).unwrap());
        let was = offers().into_iter().filter(|f| f.1 <= parts(of).unwrap()).map(|f| f.0).collect();
        assert_eq!(asks, was, "left: what the kept plugin of {of} uses; right: what overlay.wit says was there. New functions need `@since` and a higher version");
        let told = life(&folder).unwrap_or_else(|e| panic!("the plugin made for {of} no longer runs: {e}"));
        assert_eq!(told, std::fs::read_to_string(file.with_extension("txt")).unwrap().replace('\r', ""), "a plugin made for {of} sees something else now");
    }
    // Last, so that this does not hide what became of the old ones.
    assert!(kept().join(format!("{name}.wasm")).exists(), "interface {name} is not kept yet; the first lines of this file say how");
}
