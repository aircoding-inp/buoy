//! The window's page: its own files, and the pictures and texts that the program has laid out for it.

use crate::program::Shelf;
use std::path::Path;

const PAGE: [(&str, &str, &[u8]); 5] = [
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("fault.js", "text/javascript; charset=utf-8", include_bytes!("../ui/fault.js")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    ("map.js", "text/javascript; charset=utf-8", include_bytes!("../ui/map.js")),
];

/// A file of the page or something from the shelf.
pub fn page(path: &str, shelf: &Shelf) -> Option<(&'static str, Vec<u8>)> {
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some((name, kind, built_in)) = PAGE.iter().find(|p| p.0 == path) {
        // While it is being worked on, as it is on the disk.
        let live = if cfg!(debug_assertions) { std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name)).ok() } else { None };
        return Some((kind, live.unwrap_or_else(|| built_in.to_vec())));
    }
    let at = shelf.lock().unwrap_or_else(|e| e.into_inner()).get(path.strip_prefix("shelf/")?).cloned()?;
    let b = at.read().ok()?;
    let kind = if path.ends_with(".txt") { "text/plain; charset=utf-8" } else if path.ends_with(".json") { "application/json" } else if b.starts_with(b"\x89PNG") { "image/png" } else if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else if b.get(8..12) == Some(b"WEBP") { "image/webp" } else { return None };
    Some((kind, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Where;

    /// On a phone the page is drawn by the browser part that it came with, see `NEEDS` in fault.js. With one of these in it, a phone
    /// showed nothing at all.
    #[test]
    fn older_browsers_know_every_word() {
        let of = |name: &str| std::str::from_utf8(PAGE.iter().find(|p| p.0 == name).unwrap().2).unwrap();
        for late in [".toSorted(", ".toReversed(", ".toSpliced(", ".with(", ".at(", ".findLast", ".replaceAll(", ".groupBy(", ".hasOwn(", "structuredClone", ".any(", "||=", "&&=", "??=", ".replaceChildren("] {
            for page in ["app.js", "map.js"] { assert!(!of(page).contains(late), "{page}: {late}"); }
        }
        // Of the title bar, which phones do not have.
        let css = of("style.css").replace("#win:has(#over:not(:empty,.note)) #bar{", "");
        for late in ["inset:", ":has(", ":is(", ":where(", "aspect-ratio", "container", "cqw", "cqh", "dvh", "svh", ";translate:", "{translate:", ";scale:", "{scale:", ";rotate:", "{rotate:", "color-mix", "oklch", "@layer"] {
            assert!(!css.contains(late), "style.css: {late}");
        }
    }

    #[test]
    fn the_page_gets_what_is_its_own() {
        let shelf = Shelf::default();
        shelf.lock().unwrap().insert("p1".into(), Where::Bytes(b"\x89PNG...".as_slice().into()));
        shelf.lock().unwrap().insert("p2".into(), Where::Bytes(b"MZ".as_slice().into()));
        assert_eq!(page("", &shelf).unwrap().0, "text/html; charset=utf-8");
        assert_eq!(page("shelf/p1", &shelf).unwrap().0, "image/png");
        shelf.lock().unwrap().insert("log/a/log.txt".into(), Where::Bytes(b"<b>".as_slice().into()));
        assert_eq!(page("shelf/log/a/log.txt", &shelf).unwrap().0, "text/plain; charset=utf-8");
        for bad in ["shelf/p2", "shelf/p3", "p1", "../Cargo.toml", "shelf/../p1"] { assert!(page(bad, &shelf).is_none(), "{bad}"); }
    }
}
