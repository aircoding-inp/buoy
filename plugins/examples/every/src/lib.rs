//! Uses every function, word and part of plugin.toml once and logs what it gets, but nothing the contract leaves open,
//! such as the words of an error. host/tests/growth.rs keeps a build of it for each version of the interface, to see that
//! such old ones run unchanged.

use buoy::{Area, Corner, Cut, Event, Plugin, Point, Settings, atlas, capture, facts, json, keeping, log, overlay, page, store, timer, touch};

const AREA: Area = Area { origin: Corner::TopLeft, x: 0.1, y: 0.1, w: 0.2, h: 0.2 };
const MAPS: &str = r#"{"now":"","maps":[{"id":"","name":"","by":"","home":"","number":1,"same":1}]}"#;
const WAY: &str = r#"{"aim":"","order":["a"],"spot":{"chart":"a","x":1,"y":1}}"#;
const HOME: &str = r#"{"number":1,"note":"n"}"#;
const CHOICE: &str = r#"{"number":[0,1],"areas":[{"id":"a","name":"a","in":"","got":0,"all":1,"left":1,"on":true}],"groups":[],"export":"n"}"#;
const SAID: &str = r#"{"text":"s"}"#;

struct Every { sheets: Option<atlas::Sheets> }

impl Plugin for Every {
    fn start(now: u64, settings: Settings) -> Self {
        log(&format!("start {now} {:?} {:?}", settings.0, capture::size()));
        log(&format!("touch {}", touch()));
        log(&format!("watch {:?}", capture::watch("w", AREA, 100, 0.05, 0)));
        log(&format!("position {:?}", facts::read("position@1").map(|f| (f.payload, f.at_ms))));
        log(&format!("route {:?}", facts::read("route@1").map(|f| f.payload)));
        log(&format!("pages {:?} {:?} {:?}", page::show("home@1", HOME), page::show("choice@1", CHOICE), page::show("said@1", SAID)));
        log(&format!("maps {:?} {:?}", page::show("maps@1", MAPS), page::show("way@1", WAY)));
        timer::after("t", 500);
        timer::after("never", 500);
        timer::cancel("never");
        log(&format!("laid {}", atlas::Sheets::open(&["laid.json".into()]).is_ok()));
        Every { sheets: atlas::Sheets::open(&["sheet.png".into()]).ok() }
    }
    fn handle(&mut self, _now: u64, events: Vec<Event>) {
        for e in &events {
            // What comes from the page may be what he has written.
            log(&format!("> {} {} {}", e.kind, e.id, if e.kind == "page" { "" } else { &*e.value }));
            match e.parts() {
                ("changed", "w", _) => self.look(),
                ("found", "a", _) => log(&format!("aligned {}", atlas::places("a").is_ok())),
                ("found", id, _) => log(&format!("places {:?}", atlas::places(id).map(|p| p.first().map(|p| (p.sheet, (p.at.x / 4.0).round() * 4.0, (p.at.y / 4.0).round() * 4.0, p.scale.round(), p.turn, p.score > 0.8, p.runner_up < p.score))))),
                ("timer", "t", _) => draw(),
                ("file", name, _) => log(&format!("file {:?}", store::file(name).ok().map(|b| b.len()))),
                ("key", "go", _) => keep(),
                _ => {}
            }
        }
    }
}
buoy::plugin!(Every);

impl Every {
    fn look(&self) {
        let Some(f) = capture::look(AREA) else { return log("no picture") };
        let ((w, h), side) = (f.size(), 64);
        let part = Cut { x: (w - side) / 2, y: (h - side) / 2, w: side, h: side };
        let gray = f.read(part, (side, side), capture::Format::Gray8);
        log(&format!("frame {w} {h}, {} grey, {:?}", gray.len(), f.read(part, (1, 1), capture::Format::Rgba8)));
        let Some(s) = &self.sheets else { return log("no sheets") };
        let near = vec![atlas::Place { sheet: 0, at: Point { x: 220.0, y: 220.0 }, scale: 1.0, turn: 0.0, score: 1.0, runner_up: 0.0 }];
        atlas::locate("l", s, &atlas::Patch { side, gray, mask: vec![255; (side * side) as usize] }, &atlas::Search { turns: vec![0.0], scales: vec![1.0], near: near.clone(), radius: 40.0 });
        atlas::align("a", s, &f, &near);
        atlas::survey("s", s, &f, &near, 0.8, 1.25);
        capture::keep(&f);
        capture::aside(0.0);
        capture::private(&[Area { origin: Corner::BottomLeft, x: 0.0, y: -0.04, w: 0.2, h: 0.04 }]);
        capture::unwatch("w");
    }
}

fn draw() {
    let p = overlay::Panel::new("p", AREA, true);
    p.column("plain");
    for look in ["apart", "line"] { p.row(look); p.end(); }
    for look in ["text", "title", "note", "number", "good", "warn"] { p.text("t", look); }
    for look in ["icon", "photo"] { p.image("sign.png", look); }
    p.arrow(90.0, "arrow");
    p.key("go");
    for look in ["pick", "drop"] { p.outline(look); }
    p.said("nowhere", 2, 0);
    p.show();
    overlay::Panel::new("q", AREA, false).show();
    overlay::hide("q");
    for id in ["v", "u"] { overlay::view(id, "city", AREA, true, Point { x: 1.0, y: 2.0 }, 600.0, 30.0); }
    overlay::end_view("u");
    let marks: Vec<_> = ["stop", "next", "way"].map(|l| overlay::Mark { at: Point { x: 1.0, y: 2.0 }, image: "".into(), look: l.into() }).into();
    overlay::marks("m", "city", true, &marks);
    for id in ["m", "n"] { overlay::veil(id, "city", Point { x: 1.0, y: 2.0 }, 8.0, 2, &[0, 128, 255, 0]); }
    overlay::veil("n", "city", Point { x: 1.0, y: 2.0 }, 8.0, 2, &[]);
}

fn keep() {
    capture::visit("example", "near");
    let step = |state: &str, at: u64| keeping::Step { place: "example".into(), state: state.into(), at, grounds: "player".into() };
    log(&format!("mark {:?}", keeping::mark(&[step("got", 1), step("later", 2)])));
    keeping::account("somebody");
    log(&format!("all {}", keeping::all()));
    log(&format!("before {:?}", store::get("n")));
    log(&format!("set {:?}, {:?}", store::set("n", Some(b"12")), store::get("n")));
    log(&format!("there {}, {}", store::file("photos/001.jpg").is_ok(), store::file("nowhere.bin").is_ok()));
    store::prepare(&["photos/002.jpg".into()]);
    store::spoilt("photos/002.jpg");
    let items = json::json!({ "whole": true, "items": [{ "name": "a", "count": 1, "seen-ms": 0 }] });
    log(&format!("publish {:?}", facts::publish("items@1", Some(&items.to_string()), true)));
}
