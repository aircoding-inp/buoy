//! 样板：看着画面中间，数它变了多少次。
//!
//! 能用的函数都在 buoy/overlay.wit 里，名字换成 Rust 的写法：`capture::watch`、`capture::Format::Gray8`、`overlay::Panel`。
//! 另外还有 `buoy::json`（就是 serde_json）、`buoy::far`、`Settings::get` 和 `Settings::on`、`Event::parts`。

use buoy::{Area, Corner, Event, Plugin, Settings, capture, log, overlay};

/// 屏幕上的一块：从哪个角量起，1 是画面的高度，所以分辨率变了也不用改。
const MIDDLE: Area = Area { origin: Corner::Middle, x: -0.1, y: -0.1, w: 0.2, h: 0.2 };

struct Hello { changes: u32, size: bool }

impl Plugin for Hello {
    /// 开始时叫一次。最多 2 秒。
    fn start(_now_ms: u64, settings: Settings) -> Self {
        // 每 200 毫秒看一眼，变化超过 5 % 就发来一个 `changed`。出错会说明原因，写进日志就能看到。
        if let Err(e) = capture::watch("middle", MIDDLE, 200, 0.05, 0) { log(&e); }
        Hello { changes: 0, size: settings.on("size") }
    }
    /// 有事时才叫。先处理完所有事件，再画一次。
    fn handle(&mut self, _now_ms: u64, events: Vec<Event>) {
        for e in &events {
            match e.parts() {
                ("changed", "middle", _) => self.changes += 1,
                ("key", "zero", _) => self.changes = 0,
                ("setting", "size", v) => self.size = v == "true",
                _ => {}
            }
        }
        self.show();
    }
}
buoy::plugin!(Hello);

impl Hello {
    /// 只说“这是标题、这是数字”，字体和颜色由游戏的外观决定。最后的 true：玩家可以拖动、缩放它。
    fn show(&self) {
        let p = overlay::Panel::new("count", Area { origin: Corner::Top, x: -0.15, y: 0.02, w: 0.3, h: 0.12 }, true);
        p.text("画面中间变了", "note");
        p.text(&format!("{} 次", self.changes), "number");
        if self.size { let (w, h) = capture::size(); p.text(&format!("画面 {w:.2} x {h:.2}"), "note"); }
        p.row("plain");
        p.key("zero");
        p.text("从头数", "note");
        p.end();
        p.show();
    }
}
