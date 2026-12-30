//! Does everything a plugin must not do, one thing for each value of its setting `act`. For the host's tests.

use buoy::{Area, Corner, Cut, Event, Plugin, Settings, atlas, capture, facts, log, overlay, store, timer};

struct Unruly { act: String, held: Vec<capture::Frame>, memory: Vec<Vec<u8>> }

const AREA: Area = Area { origin: Corner::TopLeft, x: 0.1, y: 0.1, w: 0.2, h: 0.2 };
const ALL: Area = Area { origin: Corner::TopLeft, x: 0.0, y: 0.0, w: 1.6, h: 1.0 };

impl Plugin for Unruly {
    fn start(_: u64, settings: Settings) -> Self {
        let act = settings.get("act").to_string();
        if act == "loop at start" { forever(); }
        if act == "panic at start" { panic!("this is part of the test"); }
        match act.as_str() {
            "size at start" => log(&format!("size {:?} look {}", capture::size(), capture::look(AREA).is_some())),
            "read at start" => log(&format!("read {}", facts::read("places@1").is_some())),
            "publish at start" => facts::publish("places@1", Some(r#"{"file":"x","version":"1"}"#), false).unwrap(),
            "hold" | "edge" => capture::watch("w", AREA, 100, 0.0, 0).unwrap(),
            "two watches" => for id in ["a", "b"] { capture::watch(id, AREA, 100, 0.0, 0).unwrap(); },
            "watch all" => capture::watch("w", ALL, 100, 0.0, 0).unwrap(),
            _ => {}
        }
        Unruly { act, held: vec![], memory: vec![] }
    }
    fn handle(&mut self, now: u64, events: Vec<Event>) {
        for e in &events {
            match e.parts() {
                ("setting", "act", v) => self.act = v.into(),
                ("changed", id, _) if self.act == "two watches" => {
                    let f = capture::look(AREA).unwrap();
                    log(&format!("{id} sees {}", f.read(Cut { x: 0, y: 0, w: 9, h: 9 }, (1, 1), capture::Format::Gray8)[0]));
                }
                ("changed", "w", _) if self.act == "hold" => {
                    for i in 0..4 { let f = capture::look(Area { x: 0.1 + i as f32 * 0.05, w: 0.05, ..AREA }).unwrap(); log(&format!("holds {:?}", f.size())); self.held.push(f); }
                    self.held.clear();
                }
                ("changed", "w", _) if self.act == "edge" => {
                    // One pixel of 1080 wider on each side than what is watched.
                    let p = 1.0 / 1080.0;
                    let f = capture::look(Area { x: 0.1 - p, y: 0.1 - p, w: 0.2 + 2.0 * p, h: 0.2 + 2.0 * p, ..AREA }).unwrap();
                    let (w, h) = f.size();
                    let g = f.read(Cut { x: 0, y: 0, w, h }, (w, h), capture::Format::Gray8);
                    log(&format!("{w}x{h}: corner {}, next {}", g[0], g[(w + 1) as usize]));
                }
                ("key", "act", _) => self.act(now),
                ("timer", "again", _) => timer::after("again", 0),
                ("timer", "work", _) => self.act(now),
                ("file", _, _) => log(&format!("{} {}", e.id, e.value)),
                ("fact", _, _) => facts::publish("items@1", Some("{}"), false).unwrap_or_default(),
                _ => {}
            }
        }
    }
}
buoy::plugin!(Unruly);

fn forever() { let mut n = 0u64; loop { n = std::hint::black_box(n.wrapping_mul(3) + 1); } }
fn work(n: usize) { for i in 0..n as u64 * 1000 { std::hint::black_box(i.wrapping_mul(3)); } }
fn deep(n: u64) -> u64 { let a = std::hint::black_box([n; 64]); deep(n + 1) + a[(n % 64) as usize] }

impl Unruly {
    fn act(&mut self, now: u64) {
        log(&format!("now: {}", self.act));
        let (act, n) = self.act.split_once(':').map_or((self.act.as_str(), 0), |(a, n)| (a, n.parse::<usize>().unwrap()));
        match act {
            "loop" => forever(),
            "panic" => { let v: Vec<u8> = vec![]; log(&format!("{}", v[now as usize])); }
            "deep" => { deep(0); }
            "memory" => loop { self.memory.push(vec![1; 1 << 20]); },
            "frames" => loop { self.held.extend(capture::look(ALL)); },
            "outside" => { if let Some(f) = capture::look(AREA) { let (w, h) = f.size(); f.read(Cut { x: 1, y: 0, w, h }, (8, 8), capture::Format::Gray8); } }
            "word" => overlay::Panel::new("a", AREA, false).text("x", "shiny"),
            "not mine" => { let _ = facts::publish("position@1", None, false); }
            "end" => overlay::Panel::new("a", AREA, false).end(),
            "nan" => overlay::view("a", "b", AREA, false, buoy::Point { x: f64::NAN, y: 0.0 }, 1.0, 0.0),
            "patch" => if let Ok(s) = atlas::Sheets::open(&["sheet.png".into()]) {
                let p = atlas::Patch { side: 9, gray: vec![1; 80], mask: vec![1; 81] };
                atlas::locate("a", &s, &p, &atlas::Search { turns: vec![0.0], scales: vec![1.0], near: vec![], radius: 0.0 });
            },
            "files" => for n in ["photos/001.jpg", "missing.bin", "nowhere.bin"] { log(&store::file(n).map(|b| format!("{b:?}")).unwrap_or_else(|e| e)); },
            "sheets" => { let r = atlas::Sheets::open(&["photos/001.jpg".into(), "photos/002.jpg".into()]); log(&r.err().unwrap_or_default()); }
            "prepare" => store::prepare(&["missing.bin".into()]),
            "reuse" => {
                let p = overlay::Panel::new("a", AREA, false);
                p.row("plain"); p.text("one", "text"); p.show(); p.text("two", "text"); p.show();
            }
            // Drawings nobody is stopped for, but that an author should look at.
            "misfits" => {
                let show = |id: &str, at: Area, text: &str, look: &str, n: usize| { let p = overlay::Panel::new(id, at, false); for _ in 0..n { p.text(text, look); } p.show(); };
                show("fine", AREA, "a", "title", 3);
                show("narrow", Area { w: 0.1, ..AREA }, "much too long for so little room", "title", 1);
                show("low", Area { h: 0.05, ..AREA }, "a", "note", 3);
                show("full", Area { h: 0.05, ..AREA }, "a", "note", 30);
                show("away", Area { origin: Corner::TopRight, ..AREA }, "a", "note", 1);
                overlay::view("v", "c", Area { x: -0.1, ..AREA }, false, buoy::Point { x: 0.0, y: 0.0 }, 1.0, 0.0);
            }
            "empty cut" => { if let Some(f) = capture::look(AREA) { f.read(Cut { x: 0, y: 0, w: 0, h: 5 }, (8, 8), capture::Format::Gray8); } }
            // More than there is room for. The number comes after a colon.
            "text" => { let p = overlay::Panel::new("p", AREA, false); let t = "x".repeat(4000); for _ in 0..n { p.text(&t, "text"); } p.show(); }
            "long text" => { let p = overlay::Panel::new("p", AREA, false); p.text(&"x".repeat(n), "text"); }
            "panels" => for i in 0..n { let p = overlay::Panel::new(&i.to_string(), AREA, false); p.text("x", "text"); p.show(); },
            "timers many" => for i in 0..n { timer::after(&i.to_string(), 1); },
            "watches many" => for i in 0..n { let _ = capture::watch(&i.to_string(), ALL, 100, 0.0, 0); },
            "fact" => log(&format!("{:?}", facts::publish("items@1", Some(&"x".repeat(n)), false))),
            "looks" => { let mut got = 0; for i in 0..n { let there = capture::look(Area { x: 0.01 * i as f32, w: 0.01, ..AREA }).is_some(); got += there as u32; } log(&format!("got {got}")); }
            // Little work of its own, much for the host.
            "read" => { let f = capture::look(AREA).unwrap(); for _ in 0..n { drop(f.read(Cut { x: 0, y: 0, w: 9, h: 9 }, (3000, 3000), capture::Format::Gray8)); } log("done"); }
            "work" => { work(n); timer::after("work", 0); }
            // What is allowed, however often.
            "timers" => timer::after("again", 0),
            "long but fine" => { for i in 0..300u32 { let _ = store::set("n", Some(&i.to_le_bytes())); } }
            _ => {}
        }
    }
}
