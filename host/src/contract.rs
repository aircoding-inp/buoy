//! interface/overlay.wit as Rust.

use std::collections::{BTreeMap, BTreeSet};
use wasmtime::Engine;
use wasmtime::component::{Component, types::ComponentItem};

wasmtime::component::bindgen!({
    path: "../interface/overlay.wit",
    world: "plugin",
    // Every function may stop the plugin instead of answering.
    imports: { default: trappable },
    with: {
        "overlay:plugin/capture.frame": crate::plugin::Frame,
        "overlay:plugin/atlas.sheets": crate::plugin::Sheets,
        "overlay:plugin/overlay.panel": crate::overlay::Panel,
    },
});

pub use overlay::plugin::capture::Format;
pub use overlay::plugin::types::{Area, Corner, Cut, Point};
pub use overlay::plugin::{atlas, capture, facts, overlay as drawing, keeping, page, store, timer, types};

/// The version of the interface, as the file itself says.
pub fn version() -> Version {
    let text = include_str!("../../interface/overlay.wit");
    let v = text.split_once('@').and_then(|t| t.1.split_once(';')).map_or("", |t| t.0);
    parts(v).expect("overlay.wit begins with its package and version")
}

pub fn version_text() -> String { let v = version(); format!("{}.{}.{}", v.0, v.1, v.2) }

type Version = (u32, u32, u32);

/// Every function of the interface, such as "capture.frame.read", and the version it came with, as `@since` says; without that 0.0.0.
pub fn offers() -> BTreeMap<String, Version> {
    use wit_parser::{Resolve, Stability, WorldItem};
    let mut own = Resolve::default();
    own.push_source("overlay.wit", include_str!("../../interface/overlay.wit")).expect("bindgen has read it too");
    let since = |s: &Stability| match s { Stability::Stable { since: v, .. } => (v.major as u32, v.minor as u32, v.patch as u32), _ => (0, 0, 0) };
    let inside = own.interfaces.iter().flat_map(|(_, i)| i.functions.iter().map(move |(f, x)| (short(i.name.as_deref().unwrap_or_default(), f), since(&x.stability).max(since(&i.stability)))));
    let world = own.worlds.iter().flat_map(|(_, w)| &w.imports).filter_map(|(_, i)| if let WorldItem::Function(f) = i { Some((f.name.clone(), since(&f.stability))) } else { None });
    inside.chain(world).collect()
}

/// Those a component asks for. It imports only what it can call, so this is what it needs, whichever version it was built with.
pub fn uses(engine: &Engine, component: &Component) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for (name, item) in component.component_type().imports(engine) {
        match item.ty {
            ComponentItem::ComponentInstance(i) => all.extend(i.exports(engine).filter(|e| matches!(e.1.ty, ComponentItem::ComponentFunc(_))).map(|e| short(name, e.0))),
            ComponentItem::ComponentFunc(_) => { all.insert(name.into()); }
            _ => {}
        }
    }
    all
}

/// "overlay:plugin/capture@0.3.1" and "[method]frame.read" make "capture.frame.read".
fn short(interface: &str, function: &str) -> String {
    format!("{}.{}", interface.split(['/', '@']).nth(1).unwrap_or(interface), function.rsplit(']').next().unwrap_or(function))
}

/// "0.3" is 0.3.0.
pub fn parts(version: &str) -> Option<Version> {
    let mut n = version.split('.').map(|n| n.parse().ok());
    let v = (n.next()??, n.next()??, n.next().unwrap_or(Some(0))?);
    n.next().is_none().then_some(v)
}
