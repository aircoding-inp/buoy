//! The window's page: its own files, and the pictures and texts that the program has laid out for it.

use crate::program::Shelf;
use std::path::Path;

const PAGE: [(&str, &str, &[u8]); 57] = [
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("fonts/sans.ttf", "font/ttf", include_bytes!("../ui/fonts/sans.ttf")),
    ("fonts/serif.ttf", "font/ttf", include_bytes!("../ui/fonts/serif.ttf")),
    // It goes wherever the fonts go.
    ("fonts/OFL.txt", "text/plain; charset=utf-8", include_bytes!("../ui/fonts/OFL.txt")),
    ("buoy.webp", "image/webp", include_bytes!("../ui/buoy.webp")),
    ("logo.webp", "image/webp", include_bytes!("../ui/logo.webp")),
    // The ground of what has no picture yet.
    ("land.webp", "image/webp", include_bytes!("../ui/land.webp")),
    ("fault.js", "text/javascript; charset=utf-8", include_bytes!("../ui/fault.js")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    ("base.js", "text/javascript; charset=utf-8", include_bytes!("../ui/base.js")),
    ("card.js", "text/javascript; charset=utf-8", include_bytes!("../ui/card.js")),
    ("nav.js", "text/javascript; charset=utf-8", include_bytes!("../ui/nav.js")),
    ("home.js", "text/javascript; charset=utf-8", include_bytes!("../ui/home.js")),
    ("games.js", "text/javascript; charset=utf-8", include_bytes!("../ui/games.js")),
    ("deck.js", "text/javascript; charset=utf-8", include_bytes!("../ui/deck.js")),
    ("land.js", "text/javascript; charset=utf-8", include_bytes!("../ui/land.js")),
    ("ground.js", "text/javascript; charset=utf-8", include_bytes!("../ui/ground.js")),
    ("maps.js", "text/javascript; charset=utf-8", include_bytes!("../ui/maps.js")),
    ("own.css", "text/css; charset=utf-8", include_bytes!("../ui/own.css")),
    ("stage.css", "text/css; charset=utf-8", include_bytes!("../ui/stage.css")),
    ("screen.css", "text/css; charset=utf-8", include_bytes!("../ui/screen.css")),
    ("ring.css", "text/css; charset=utf-8", include_bytes!("../ui/ring.css")),
    ("news.css", "text/css; charset=utf-8", include_bytes!("../ui/news.css")),
    ("deck.css", "text/css; charset=utf-8", include_bytes!("../ui/deck.css")),
    ("maps.css", "text/css; charset=utf-8", include_bytes!("../ui/maps.css")),
    ("routes.css", "text/css; charset=utf-8", include_bytes!("../ui/routes.css")),
    ("city.css", "text/css; charset=utf-8", include_bytes!("../ui/city.css")),
    ("caps.css", "text/css; charset=utf-8", include_bytes!("../ui/caps.css")),
    ("quick.css", "text/css; charset=utf-8", include_bytes!("../ui/quick.css")),
    ("lead.css", "text/css; charset=utf-8", include_bytes!("../ui/lead.css")),

    ("zone.css", "text/css; charset=utf-8", include_bytes!("../ui/zone.css")),
    ("space.js", "text/javascript; charset=utf-8", include_bytes!("../ui/space.js")),
    ("news.js", "text/javascript; charset=utf-8", include_bytes!("../ui/news.js")),
    ("own.js", "text/javascript; charset=utf-8", include_bytes!("../ui/own.js")),
    ("trace.js", "text/javascript; charset=utf-8", include_bytes!("../ui/trace.js")),
    ("edit.js", "text/javascript; charset=utf-8", include_bytes!("../ui/edit.js")),
    ("route.js", "text/javascript; charset=utf-8", include_bytes!("../ui/route.js")),
    ("mark.js", "text/javascript; charset=utf-8", include_bytes!("../ui/mark.js")),
    ("commons.js", "text/javascript; charset=utf-8", include_bytes!("../ui/commons.js")),
    ("signs.js", "text/javascript; charset=utf-8", include_bytes!("../ui/signs.js")),
    ("people.js", "text/javascript; charset=utf-8", include_bytes!("../ui/people.js")),
    ("routes.js", "text/javascript; charset=utf-8", include_bytes!("../ui/routes.js")),
    ("city.js", "text/javascript; charset=utf-8", include_bytes!("../ui/city.js")),
    ("caps.js", "text/javascript; charset=utf-8", include_bytes!("../ui/caps.js")),
    ("quick.js", "text/javascript; charset=utf-8", include_bytes!("../ui/quick.js")),
    ("lead.js", "text/javascript; charset=utf-8", include_bytes!("../ui/lead.js")),

    ("zone.js", "text/javascript; charset=utf-8", include_bytes!("../ui/zone.js")),
    ("runs.js", "text/javascript; charset=utf-8", include_bytes!("../ui/runs.js")),
    ("screen.js", "text/javascript; charset=utf-8", include_bytes!("../ui/screen.js")),
    ("backdrop.js", "text/javascript; charset=utf-8", include_bytes!("../ui/backdrop.js")),
    ("store.js", "text/javascript; charset=utf-8", include_bytes!("../ui/store.js")),
    ("pad.js", "text/javascript; charset=utf-8", include_bytes!("../ui/pad.js")),
    ("ring.js", "text/javascript; charset=utf-8", include_bytes!("../ui/ring.js")),
    ("sign.js", "text/javascript; charset=utf-8", include_bytes!("../ui/sign.js")),
    ("buoy.js", "text/javascript; charset=utf-8", include_bytes!("../ui/buoy.js")),
    ("letter.js", "text/javascript; charset=utf-8", include_bytes!("../ui/letter.js")),
];

/// Where the page may send the player's own browser: to our repository, and to where a key for the second line is had.
pub fn known(address: &str) -> bool { ["https://github.com/aircoding-inp/", "https://mirrorchyan.com/"].iter().any(|a| address.starts_with(a)) }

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
        for late in [".toSorted(", ".toReversed(", ".toSpliced(", ".with(", ".at(", ".findLast", ".replaceAll(", ".groupBy(", ".hasOwn(", "structuredClone", ".any(", "||=", "&&=", "??=", ".replaceChildren(", ".roundRect("] {
            for (page, ..) in PAGE.iter().filter(|p| p.0.ends_with(".js")) { assert!(!of(page).contains(late), "{page}: {late}"); }
        }
        let css = PAGE.iter().filter(|p| p.0.ends_with(".css")).map(|p| of(p.0)).collect::<String>();
        for late in ["inset:", ":has(", ":is(", ":where(", "aspect-ratio", "container", "cqw", "cqh", "dvh", "svh", ";translate:", "{translate:", ";scale:", "{scale:", ";rotate:", "{rotate:", "color-mix", "oklch", "@layer"] {
            assert!(!css.contains(late), "a style: {late}");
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
