use super::*;
use crate::origins::{Origin, Via};
use crate::record::Records;
use serde_json::json;
use std::cell::Cell;
use std::collections::BTreeMap;

// ---- breaking off: after so many files and renames nothing more is written, as when the power fails

thread_local!(static LEFT: Cell<usize> = const { Cell::new(usize::MAX) });
pub fn left() -> usize { LEFT.get() }
pub fn may(n: usize) -> Result<(), String> { let l = LEFT.get(); if n > l { return Err("broken off".into()); } LEFT.set(l - n); Ok(()) }

struct Pc(PathBuf);
impl Drop for Pc { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Pc {
    fn new(name: &str) -> Pc { let d = std::env::temp_dir().join(format!("buoy-home-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); Pc(d) }
    fn fixed(&self) -> PathBuf { self.0.join("fixed") }
    /// The program in this folder begins, and ends.
    fn start(&self, own: &str) -> Home { settle(&self.0.join(own), Some(self.fixed()), |_| false, || ()).unwrap().unwrap() }
    fn put(&self, file: &str, b: impl AsRef<[u8]>) { files::put(&self.0.join(file), b.as_ref()).unwrap(); }
    /// What the collecting plugin keeps when these are collected.
    fn collected(&self, home: &str, game: &str, ids: &[&str]) {
        let mut s = Store::open(self.0.join(home).join("data/games").join(game).join("collect/store.bin")).unwrap().0.wide();
        s.set("got", Some(json!(ids).to_string().as_bytes())).unwrap();
        s.set(EXPORT, Some(json!(ids.iter().map(|i| (i.to_string(), Value::from(true))).chain([("__scheme".to_string(), Value::from("v1"))]).collect::<Map<_, _>>()).to_string().as_bytes())).unwrap();
        if let Some(p) = s.take() { p.write().unwrap(); }
    }
    fn json(&self, file: &str) -> Value { serde_json::from_slice(&std::fs::read(self.0.join(file)).unwrap()).unwrap() }
    /// What is in the record in the fixed place, and what waits there to be taken in.
    fn record(&self, game: &str) -> (Vec<String>, Vec<String>) {
        let at = self.fixed().join("data/games").join(game).join("collect");
        let got = Store::open(at.join("store.bin")).unwrap().0.get("got").map(|b| serde_json::from_slice(b).unwrap()).unwrap_or_default();
        (got, Joined::read(&at).unwrap().add.into_iter().filter(|a| a.1 == true).map(|a| a.0).collect())
    }
    /// The plugin has taken in what waits.
    fn taken_in(&self, game: &str) {
        let (mut got, more) = self.record(game);
        got.extend(more);
        self.collected("fixed", game, &got.iter().map(String::as_str).collect::<Vec<_>>());
        let at = self.fixed().join("data/games").join(game).join("collect");
        let j = Joined::read(&at).unwrap();
        assert!(j.waits() && j.taken(Store::open(at.join("store.bin")).unwrap().0.get(EXPORT)) && j.file().as_object().unwrap().iter().filter(|f| f.1 == true).count() == j.add.len() - 1);
        j.done(&at).unwrap();
    }
    /// The program of today runs there: the plugin made of the two has what lay in the game's folder.
    fn handed(&self, home: &str) {
        let data = self.0.join(home).join("data");
        std::fs::create_dir_all(data.join("plugins")).unwrap();
        std::fs::rename(data.join("games/silver"), data.join("plugins/silver-collect")).unwrap();
        self.put(&format!("{home}/data/program.json"), json!({ "game": "silver", "games": { "silver": { "heir": "silver-collect", "fetch": {} } }, "looked": home }).to_string());
    }
    /// What the program itself has in its record there, after these were collected too.
    fn marked(&self, at: &str, more: &[&str]) -> Vec<String> {
        let mut r = Records::open(Me::new(&self.0.join(at))).unwrap().0;
        if !more.is_empty() { r.mark(more.iter().map(|i| (i.to_string(), ("got".to_string(), 5, "player".to_string()))).collect()).unwrap(); }
        for p in r.take() { p.write().unwrap(); }
        r.all()["places"].as_object().unwrap().keys().cloned().collect()
    }
    /// Every file below, and what is in it.
    fn all(&self, folder: &str) -> BTreeMap<String, Vec<u8>> {
        let (mut all, mut folders) = (BTreeMap::new(), vec![self.0.join(folder)]);
        while let Some(f) = folders.pop() { for (_, f) in inside(&f) { if f.is_dir() { folders.push(f); } else if !f.ends_with("lock") { all.insert(f.strip_prefix(&self.0).unwrap().display().to_string().replace('\\', "/"), std::fs::read(&f).unwrap()); } } }
        all
    }
    /// A folder as a program before this one has left it.
    fn old(&self, own: &str, game: &str, ids: &[&str]) {
        let toml = |id: &str, more: &str| format!("id = \"{id}\"\nname = \"a\"\nversion = \"1.0\"\ninterface = \"0.3.12\"\n{more}");
        self.put(&format!("{own}/buoy.exe"), "program");
        for (id, more) in [("collect", String::new()), (game, format!("[game]\nid = \"{game}\"\nwindow = {{ class = \"\", title = [\"{game}\"] }}\n"))] {
            self.put(&format!("{own}/plugins/{id}/plugin.toml"), toml(id, &more));
            self.put(&format!("{own}/plugins/{id}/plugin.wasm"), id);
        }
        let origin = |id: &str| (id.to_string(), Origin { from: Via::Ours, print: id.into(), ..Origin::default() });
        self.put(&format!("{own}/data/origins.json"), serde_json::to_vec(&[origin("collect"), origin(game)].into_iter().collect::<BTreeMap<_, _>>()).unwrap());
        self.put(&format!("{own}/data/program.json"), json!({ "game": game, "games": { game: { "fetch": { game: true }, "last": 5 } }, "looked": own }).to_string());
        self.collected(own, game, ids);
        for (f, b) in [("places.bin", "places"), ("lock", ""), ("collect/keys.json", "{}"), ("map/data/map/1.webp", "picture"), ("map/data/map.from", "https://example.org"), ("map/data/map/2.webp.part", "half")] { self.put(&format!("{own}/data/games/{game}/{f}"), b); }
        for (f, b) in [("browser/cache", "x"), ("new/collect/plugin.wasm", "x"), ("logs/20261230-192705/log.txt", "x"), ("pictures/a", "x"), ("shop.json", "x")] { self.put(&format!("{own}/data/{f}"), b); }
    }
}
fn of(ids: &[&str]) -> Vec<String> { ids.iter().map(|i| i.to_string()).collect() }

#[test]
fn the_first_start_finds_all_that_lay_beside_the_program() {
    let pc = Pc::new("first");
    pc.old("a", "silver", &["S1", "S2"]);
    let was = pc.all("a");
    let h = pc.start("a");
    assert_eq!((h.folder.clone(), h.named), (pc.fixed(), false));
    drop(h);
    assert_eq!(pc.record("silver"), (of(&["S1", "S2"]), vec![]));
    let there = pc.all("fixed");
    for (f, b) in &was {
        let f = f.replacen("a/", "", 1);
        let not = ["buoy.exe", "data/browser/", "data/new/", "lock", ".part"].iter().any(|n| f.contains(n));
        assert_eq!(there.get(&format!("fixed/{f}")), Some(b).filter(|_| !not), "{f}");
    }
    assert_eq!(there.len(), was.len() - 4 + 2, "and nothing but joined.json and taken.json besides: {:?}", there.keys());
    let age = |f: &str| pc.0.join(f).metadata().unwrap().modified().unwrap();
    assert_eq!(age("a/data/games/silver/map/data/map/1.webp"), age("fixed/data/games/silver/map/data/map/1.webp"), "data that changes in place is asked for by its age");
    // Later starts, from there and from anywhere: nothing happens.
    for own in ["a", "b", "a"] { assert!(pc.start(own).told.is_empty()); }
    assert_eq!((pc.all("fixed"), pc.all("a")), (there, was));
}

#[test]
fn a_second_old_folder_is_joined_to_the_first() {
    let pc = Pc::new("second");
    pc.old("a", "silver", &["S1", "S2"]);
    pc.old("b", "silver", &["S2", "S3"]);
    // It has one more game, one that somebody has put there, and what the player has agreed to there.
    pc.collected("b", "wuwa", &["W1"]);
    pc.put("b/plugins/wuwa/plugin.toml", "id = \"wuwa\"\nname = \"w\"\nversion = \"1.0\"\ninterface = \"0.3\"\n");
    pc.put("b/plugins/mine/plugin.toml", "id = \"mine\"\nname = \"m\"\nversion = \"1.0\"\ninterface = \"0.3\"\n");
    let mut o = pc.json("b/data/origins.json");
    o["wuwa"] = o["silver"].clone();
    pc.put("b/data/origins.json", o.to_string());
    pc.put("b/data/program.json", json!({ "game": "wuwa", "quiet": true, "games": { "silver": { "last": 9, "fetch": { "silver": false, "collect": true } }, "wuwa": { "last": 7 } } }).to_string());
    pc.start("a");
    let was = (pc.all("a"), pc.all("b"));
    let told = pc.start("b").told;
    assert!(told.contains(&"collect in silver: 1 of another record wait to be taken in".to_string()), "{told:?}");
    assert_eq!((pc.record("silver"), pc.record("wuwa")), ((of(&["S1", "S2"]), of(&["S3"])), (of(&["W1"]), vec![])));
    assert_eq!(Joined::read(&pc.fixed().join("data/games/silver/collect")).unwrap().add["__scheme"], "v1", "whose file it is");
    assert_eq!(pc.json("fixed/data/program.json"), json!({ "game": "silver", "looked": "a", "games": { "silver": { "last": 5, "fetch": { "silver": true, "collect": true } }, "wuwa": { "last": 7, "fetch": {} } } }));
    assert_eq!(inside(&pc.fixed().join("plugins")).into_iter().map(|p| p.0).collect::<Vec<_>>(), ["collect", "silver", "wuwa"]);
    assert!(pc.json("fixed/data/origins.json")["wuwa"].is_object());
    // It waits as long as it has to, and is not said again.
    assert!(pc.start("b").told.is_empty() && pc.start("a").told.is_empty());
    assert_eq!(pc.record("silver").1, of(&["S3"]));
    assert_eq!((pc.all("a"), pc.all("b")), was);
}

/// Who has collected some hundred: his record is too long for the file of the small values and lies in one of its own beside it. Taken
/// over without that one, he would begin at nothing.
#[test]
fn a_long_record_is_taken_over_and_joined_like_a_short_one() {
    let pc = Pc::new("long");
    let ids = |of: std::ops::Range<usize>| of.map(|i| format!("S{i:04}")).collect::<Vec<_>>();
    let (one, two) = (ids(0..600), ids(300..900));
    for (home, all) in [("a", &one), ("b", &two)] { pc.old(home, "silver", &all.iter().map(String::as_str).collect::<Vec<_>>()); }
    let at = |home: &str| pc.0.join(home).join("data/games/silver/collect/store.bin");
    assert!(store::files(&at("a")).len() > 1 && std::fs::metadata(at("a")).unwrap().len() < 100, "the record lies apart");
    pc.start("a");
    assert_eq!(pc.record("silver"), (one.clone(), vec![]));
    let told = pc.start("b").told;
    assert!(told.contains(&"collect in silver: 300 of another record wait to be taken in".to_string()), "{told:?}");
    assert_eq!(pc.record("silver"), (one, ids(600..900)));
    // Nothing new there: it is not looked at again, and after one more it is.
    assert!(pc.start("b").told.is_empty());
    pc.collected("b", "silver", &ids(300..901).iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(std::fs::metadata(at("b")).unwrap().len(), std::fs::metadata(at("a")).unwrap().len(), "only the file beside it has changed");
    pc.start("b");
    assert_eq!(pc.record("silver").1, ids(600..901));
}

#[test]
fn what_is_taken_back_stays_so_and_what_is_new_there_comes() {
    let pc = Pc::new("back");
    pc.old("a", "silver", &["S1", "S2"]);
    pc.old("b", "silver", &["S3", "S4"]);
    pc.start("a");
    pc.start("b");
    pc.taken_in("silver");
    pc.collected("fixed", "silver", &["S1", "S3"]);
    for own in ["a", "b"] { pc.start(own); }
    assert_eq!(pc.record("silver"), (of(&["S1", "S3"]), vec![]));
    // The player moves the folder, and takes a game away.
    std::fs::rename(pc.0.join("a"), pc.0.join("moved")).unwrap();
    std::fs::remove_dir_all(pc.fixed().join("plugins/silver")).unwrap();
    assert!(pc.start("moved").told.is_empty() && !pc.fixed().join("plugins/silver").exists());
    // An old program has been used there again.
    pc.collected("moved", "silver", &["S1", "S2", "S5"]);
    pc.collected("moved", "wuwa", &["W1"]);
    pc.put("moved/data/program.json", json!({ "games": {}, "looked": 2 }).to_string());
    pc.start("moved");
    assert_eq!((pc.record("silver"), pc.record("wuwa")), ((of(&["S1", "S3"]), of(&["S5"])), (of(&["W1"]), vec![])));
    // And once more before the plugin has run.
    pc.collected("moved", "silver", &["S1", "S2", "S5", "S6"]);
    pc.start("moved");
    assert_eq!(pc.record("silver"), (of(&["S1", "S3"]), of(&["S5", "S6"])));
    assert!(!pc.fixed().join("plugins/silver").exists());
}

/// At each file and each rename of both kinds of beginning.
#[test]
fn broken_off_anywhere_the_next_start_goes_on() {
    let whole = |cut: Option<(usize, usize)>| {
        let pc = Pc::new("broken");
        pc.old("a", "silver", &["S1", "S2"]);
        pc.old("b", "silver", &["S2", "S3"]);
        pc.collected("b", "wuwa", &["W1"]);
        pc.put("b/data/games/silver/facts.bin", "facts");
        let old = (pc.all("a"), pc.all("b"));
        let mut broke = false;
        for (i, own) in ["a", "b"].into_iter().enumerate() {
            if let Some((_, n)) = cut.filter(|c| c.0 == i) {
                LEFT.set(n);
                let h = pc.start(own);
                broke = LEFT.replace(usize::MAX) < usize::MAX && h.told.iter().any(|t| t.contains("broken off"));
                // Without the old records the player would see an empty program; it goes on where they are.
                assert_eq!(h.folder, if broke && i == 0 { pc.0.join("a") } else { pc.fixed() });
                if broke && i == 0 { assert!(["data", "data.part", "taking"].iter().all(|d| !pc.fixed().join(d).exists()), "{n}"); }
                // Without power it could not even clear away.
                if broke { for f in &["taking/junk", "data.part/games/silver/collect/store.bin"][..2 - i] { pc.put(&format!("fixed/{f}"), "half"); } }
            }
            pc.start(own);
        }
        assert_eq!((pc.all("a"), pc.all("b")), old);
        assert_eq!((pc.record("silver"), pc.record("wuwa")), ((of(&["S1", "S2"]), of(&["S3"])), (of(&["W1"]), vec![])), "{cut:?}");
        (pc.all("fixed"), broke)
    };
    let right = whole(None).0;
    for i in 0..2 {
        let mut steps = 0;
        loop {
            let (all, broke) = whole(Some((i, steps)));
            // Only the names of folders with a part of the way to them may differ, and none does.
            assert_eq!(all.keys().collect::<Vec<_>>(), right.keys().collect::<Vec<_>>(), "{i} {steps}");
            assert!(all == right, "{i} {steps}");
            if !broke { break; }
            steps += 1;
        }
        println!("{steps} steps");
        assert!(steps > 8, "{steps}");
    }
}

/// The program went on beside itself, because there was no room; what the player did then is what holds.
#[test]
fn what_happens_beside_it_meanwhile_is_not_lost() {
    let pc = Pc::new("meanwhile");
    pc.old("a", "silver", &["S1", "S2"]);
    LEFT.set(17);
    assert_eq!(pc.start("a").folder, pc.0.join("a"));
    LEFT.set(usize::MAX);
    pc.collected("a", "silver", &["S2", "S3"]);
    pc.put("a/plugins/collect/plugin.wasm", "renewed");
    pc.start("a");
    assert_eq!(pc.record("silver"), (of(&["S2", "S3"]), vec![]));
    assert_eq!(std::fs::read(pc.fixed().join("plugins/collect/plugin.wasm")).unwrap(), b"renewed");
}

/// The same, but he had played with this program in the fixed place before: what he collected in the one run beside it comes to the rest, wherever
/// that breaks off, and nothing that is there goes.
#[test]
fn one_run_beside_it_comes_to_what_is_there() {
    let pc = Pc::new("one-run");
    pc.old("a", "silver", &["S1"]);
    drop(pc.start("a"));
    let route = |name: &str| json!({ "name": name });
    for (home, id, own) in [("fixed", "F", "r1"), ("a", "A", "r2")] {
        pc.handed(home);
        let at = format!("{home}/data/plugins/silver-collect");
        pc.marked(&at, &["S1", id]);
        pc.put(&format!("{at}/me/routes.json"), json!({ "form": 1, "routes": { "both": route(home), own: route(home) } }).to_string());
    }
    pc.put("a/data/plugins/silver-collect/me/sets/m1/map.json", "{}");
    let was = pc.all("a");
    let mut steps = 0;
    loop {
        LEFT.set(steps);
        let told = pc.start("a").told;
        LEFT.set(usize::MAX);
        if !told.iter().any(|t| t.contains("broken off")) { break; }
        steps += 1;
    }
    assert!(steps > 3, "{steps}");
    let at = "fixed/data/plugins/silver-collect";
    assert_eq!(pc.marked(at, &[]), of(&["A", "F", "S1"]));
    assert_eq!(pc.json(&format!("{at}/me/routes.json"))["routes"], json!({ "both": route("fixed"), "r1": route("fixed"), "r2": route("a") }));
    assert!(pc.0.join(at).join("me/sets/m1/map.json").is_file());
    let there = pc.all("fixed");
    assert!(pc.start("a").told.is_empty());
    assert_eq!((pc.all("fixed"), pc.all("a")), (there, was));
    // One more such run, in which he only makes a route.
    pc.put("a/data/plugins/silver-collect/me/routes.json", json!({ "form": 1, "routes": { "r3": route("a") } }).to_string());
    pc.start("a");
    assert_eq!(pc.json(&format!("{at}/me/routes.json"))["routes"]["r3"], route("a"));
}

/// The first run of this program is the one beside itself: in the fixed place the record still lies as an older program has left it, and the plugin that
/// takes it over at this start gets both. A folder of the plugin that stood there already would be in its way.
#[test]
fn one_run_beside_it_comes_to_what_an_older_program_left() {
    let pc = Pc::new("one-run-older");
    pc.old("a", "silver", &["S1"]);
    drop(pc.start("a"));
    pc.handed("a");
    pc.marked("a/data/plugins/silver-collect", &["S1", "A"]);
    pc.start("a");
    assert!(!pc.fixed().join("data/plugins").exists());
    assert_eq!((pc.marked("fixed/data/games/silver", &[]), pc.record("silver")), (of(&["A", "S1"]), (of(&["S1"]), vec![])));
}

#[test]
fn where_the_fixed_place_cannot_be_used() {
    let pc = Pc::new("closed");
    pc.old("a", "silver", &["S1"]);
    pc.put("file", "no folder");
    let was = pc.all("a");
    for fixed in [None, Some(pc.0.join("file")), Some(pc.0.join("file/below"))] {
        let h = settle(&pc.0.join("a"), fixed, |_| false, || ()).unwrap().unwrap();
        assert!(h.folder == pc.0.join("a") && !h.named && h.told.len() == 1 && h.told[0].starts_with("! "), "{:?}", h.told);
    }
    // A program that was unpacked into the very place has nothing to take over.
    pc.old("fixed", "silver", &["S1"]);
    assert!(pc.start("fixed").told.is_empty() && !pc.fixed().join("data/taken.json").exists());
    assert_eq!(pc.all("a"), was);
}

#[test]
fn only_one_program_at_a_time() {
    let pc = Pc::new("one");
    pc.old("a", "silver", &["S1"]);
    for at in ["a/data", "fixed/data"] { assert!(settle(&pc.0.join("a"), Some(pc.fixed()), |d| d == pc.0.join(at), || ()).unwrap().is_none()); }
    assert!(!pc.fixed().join("data").exists());
    // One that is just beginning has no window yet: the second waits, and then finds it.
    let first = pc.start("a");
    let begun = Instant::now();
    assert!(settle(&pc.0.join("a"), Some(pc.fixed()), |d| d == pc.fixed().join("data") && begun.elapsed() > Duration::from_millis(400), || ()).unwrap().is_none());
    // One that ends lets go.
    std::thread::scope(|s| { s.spawn(|| { std::thread::sleep(Duration::from_millis(400)); drop(first); }); assert!(settle(&pc.0.join("a"), Some(pc.fixed()), |_| false, || ()).unwrap().is_some()); });
}

#[test]
fn records_that_cannot_be_joined_stay_where_they_are() {
    let pc = Pc::new("not");
    pc.old("a", "silver", &["S1"]);
    pc.start("a");
    // Damaged: its last good copy counts, and nothing is put aside in the old folder.
    pc.old("b", "silver", &["S2"]);
    pc.collected("b", "silver", &["S2", "S3"]);
    pc.put("b/data/games/silver/collect/store.bin", "damaged");
    // Before 0.3.5 the plugin offered no file.
    pc.old("c", "silver", &["S4"]);
    let (mut s, _) = Store::open(pc.0.join("c/data/games/silver/collect/store.bin")).unwrap();
    s.set(EXPORT, None).unwrap();
    s.take().unwrap().write().unwrap();
    pc.put("c/plugins/collect/plugin.toml", "id = \"collect\"\nname = \"a\"\nversion = \"0.2.3\"\ninterface = \"0.3.2\"\n");
    // Of the same name, by somebody else.
    pc.old("d", "silver", &["S5"]);
    let mut o = pc.json("d/data/origins.json");
    o["collect"] = json!({ "from": "community", "repo": "Some/One" });
    pc.put("d/data/origins.json", o.to_string());
    // Its plugin is new enough, but has not run since.
    pc.old("e", "silver", &["S6"]);
    let (mut s, _) = Store::open(pc.0.join("e/data/games/silver/collect/store.bin")).unwrap();
    s.set(EXPORT, None).unwrap();
    s.take().unwrap().write().unwrap();
    assert!(pc.start("e").told[0].contains("nothing in its record"));
    pc.collected("e", "silver", &["S6"]);
    pc.start("e");
    let was = ["b", "c", "d"].map(|f| pc.all(f));
    let told = ["b", "c", "d"].map(|own| pc.start(own).told.join("\n"));
    assert_eq!(pc.record("silver"), (of(&["S1"]), of(&["S2", "S6"])));
    assert!(told[1].contains("nothing in its record") && told[2].contains("another's"), "{told:?}");
    // It is said at every start, for it is still to be done.
    assert!(pc.start("c").told.iter().any(|t| t.contains("nothing in its record")) && pc.start("d").told.is_empty());
    assert_eq!(["b", "c", "d"].map(|f| pc.all(f)), was);
    // Nothing that is said tells where anything lies.
    assert!(!told.concat().contains(&*pc.0.to_string_lossy()));
}
