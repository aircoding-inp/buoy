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

pub use raw::overlay::plugin::{atlas, capture, facts, overlay, page, store, timer, types};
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
