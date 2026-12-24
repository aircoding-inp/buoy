//! Shows how large the game's picture is, and how often its middle has changed.
//!
//! The functions are those of interface/overlay.wit with Rust's names: `capture::watch`, `capture::Format::Gray8`, `overlay::Panel`.
//! The library adds `buoy::json` (that is serde_json, for facts), `buoy::far`, `Settings::get` and `Settings::on`, `Event::parts`.

use buoy::{Area, Corner, Event, Plugin, Settings, capture, log, overlay};

const MIDDLE: Area = Area { origin: Corner::Middle, x: -0.1, y: -0.1, w: 0.2, h: 0.2 };

struct Hello { changes: u32 }

impl Plugin for Hello {
    fn start(_now_ms: u64, _settings: Settings) -> Self {
        // Errors come back as text: it says what is wrong. The program notes them too.
        if let Err(e) = capture::watch("middle", MIDDLE, 200, 0.05, 0) { log(&e); }
        Hello { changes: 0 }
    }
    fn handle(&mut self, _now_ms: u64, events: Vec<Event>) {
        for e in &events {
            match e.parts() {
                ("changed", "middle", _) => { self.changes += 1; self.show(); }
                _ => {}
            }
        }
    }
}
buoy::plugin!(Hello);

impl Hello {
    fn show(&self) {
        let (w, h) = capture::size();
        let p = overlay::Panel::new("hello", Area { origin: Corner::Top, x: -0.15, y: 0.02, w: 0.3, h: 0.08 }, true);
        p.text(&format!("{w:.2} x {h:.2}"), "title");
        p.text(&self.changes.to_string(), "number");
        p.show();
    }
}
