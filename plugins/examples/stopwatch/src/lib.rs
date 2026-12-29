//! One key begins to count from nothing and stops again: the smallest plugin with a use, made from the template.

use buoy::{Area, Corner, Event, Plugin, Settings, overlay, timer};

#[derive(Default)]
struct Stopwatch { /// Since when it runs, in milliseconds; None while it stands still.
    since: Option<u64>, passed: u64 }

impl Plugin for Stopwatch {
    fn start(_now_ms: u64, _settings: Settings) -> Self {
        let s = Stopwatch::default();
        s.show();
        s
    }
    fn handle(&mut self, now_ms: u64, events: Vec<Event>) {
        for e in &events {
            match e.parts() {
                ("key", "go", _) if self.since.is_some() => { self.passed = now_ms - self.since.take().unwrap_or(now_ms); timer::cancel("second"); }
                ("key", "go", _) => { self.since = Some(now_ms); self.passed = 0; }
                _ => {}
            }
        }
        if let Some(t) = self.since {
            self.passed = now_ms - t;
            // Asleep until the next whole second.
            timer::after("second", (1000 - self.passed % 1000) as u32);
        }
        self.show();
    }
}
buoy::plugin!(Stopwatch);

impl Stopwatch {
    fn show(&self) {
        let (p, s) = (overlay::Panel::new("time", Area { origin: Corner::Top, x: -0.1, y: 0.02, w: 0.2, h: 0.08 }, true), self.passed / 1000);
        p.text(&format!("{:02}:{:02}", s / 60, s % 60), "number");
        p.row("plain");
        p.key("go");
        p.text(if self.since.is_some() { "停住" } else { "开始" }, "note");
        p.end();
        p.show();
    }
}
