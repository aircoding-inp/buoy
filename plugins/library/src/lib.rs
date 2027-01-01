//! The interface for plugins as Rust. interface/overlay.wit explains every function, names.md the words.
//!
//! ```ignore
//! use buoy::{Event, Plugin, Settings, log};
//!
//! struct Hello;
//! impl Plugin for Hello {
//!     fn start(_now_ms: u64, _settings: Settings) -> Self { Hello }
//!     fn handle(&mut self, _now_ms: u64, events: Vec<Event>) {
//!         for e in &events {
//!             match e.parts() {
//!                 ("screen", "silver:walking", "open") => log("off we go"),
//!                 _ => {}
//!             }
//!         }
//!     }
//! }
//! buoy::plugin!(Hello);
//! ```

#[doc(hidden)]
#[allow(clippy::all)]
pub mod raw {
    wit_bindgen::generate!({ path: "../../interface/overlay.wit", world: "plugin", pub_export_macro: true, default_bindings_module: "buoy::raw" });
}

pub use raw::overlay::plugin::{atlas, capture, facts, overlay, keeping, page, store, timer, types};
pub use raw::{Event, log, touch};
pub use serde_json as json;
pub use types::{Area, Corner, Cut, Point};

pub trait Plugin: Sized + 'static {
    fn start(now_ms: u64, settings: Settings) -> Self;
    fn handle(&mut self, now_ms: u64, events: Vec<Event>);
}

impl Event {
    /// For `match`: kind, id, value.
    pub fn parts(&self) -> (&str, &str, &str) { (&self.kind, &self.id, &self.value) }
}

pub struct Settings(pub Vec<(String, String)>);

impl Settings {
    pub fn get(&self, id: &str) -> &str { self.0.iter().find(|s| s.0 == id).map_or("", |s| &s.1) }
    pub fn on(&self, id: &str) -> bool { self.get(id) == "true" }
}

/// How far that is. `f64::hypot` does the same 20 times slower here, because WebAssembly has only the square root.
pub fn far(x: f64, y: f64) -> f64 { (x * x + y * y).sqrt() }

/// Bytes as text and back, for facts and pages that hold a bit for each of many things.
pub fn base64(b: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as usize) << 16 | (*c.get(1).unwrap_or(&0) as usize) << 8 | *c.get(2).unwrap_or(&0) as usize;
        (0..4).map(move |i| if i <= c.len() { LETTERS[n >> (18 - 6 * i) & 63] as char } else { '=' })
    }).collect()
}
pub fn from_base64(t: &str) -> Option<Vec<u8>> {
    let of = |c: u8| Some(match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None } as u32);
    let mut out = Vec::with_capacity(t.len() / 4 * 3);
    for c in t.trim_end_matches('=').as_bytes().chunks(4) {
        let n = c.iter().try_fold(0, |n, c| Some(n << 6 | of(*c)?))? << (6 * (4 - c.len()));
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

/// Whose record holds, and whether it is sure that he plays: `keeping::all` without the places, of which there may be thousands.
pub fn playing() -> (String, bool) {
    use std::collections::BTreeMap;
    let all = keeping::all();
    let v: BTreeMap<&str, &json::value::RawValue> = json::from_str(&all).unwrap_or_else(|e| { log(&format!("record: {e}")); BTreeMap::new() });
    let of = |key: &str| v.get(key).map_or("", |v| v.get());
    (of("account").trim_matches('"').into(), of("sure") == "true")
}

/// Makes this type the plugin.
#[macro_export]
macro_rules! plugin {
    ($plugin:ty) => {
        const _: () = {
            struct Here;
            thread_local! { static PLUGIN: std::cell::RefCell<Option<$plugin>> = const { std::cell::RefCell::new(None) }; }
            impl $crate::raw::Guest for Here {
                fn start(now_ms: u64, settings: Vec<(String, String)>) {
                    // The program sees only that it ended; this tells why and where.
                    std::panic::set_hook(Box::new(|i| $crate::log(&i.to_string())));
                    let p = <$plugin as $crate::Plugin>::start(now_ms, $crate::Settings(settings));
                    PLUGIN.with(|x| *x.borrow_mut() = Some(p));
                }
                fn handle(now_ms: u64, events: Vec<$crate::Event>) {
                    PLUGIN.with(|x| if let Some(p) = x.borrow_mut().as_mut() { $crate::Plugin::handle(p, now_ms, events) });
                }
            }
            $crate::raw::export!(Here with_types_in $crate::raw);
        };
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn bytes_as_text() {
        for (b, t) in [(&b"Man"[..], "TWFu"), (b"Ma", "TWE="), (b"M", "TQ=="), (b"", "")] { assert_eq!((super::base64(b), super::from_base64(t)), (t.to_string(), Some(b.to_vec()))); }
        assert_eq!(super::from_base64("T!=="), None);
    }
}
