//! The window's page: its own files, and the pictures and texts that the program has laid out for it.

use crate::program::Shelf;
use std::path::{Component, Path, PathBuf};

const PAGE: [(&str, &str, &[u8]); 4] = [
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("fault.js", "text/javascript; charset=utf-8", include_bytes!("../ui/fault.js")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
];

/// A file of the page or something from the shelf.
pub fn page(path: &str, shelf: &Shelf) -> Option<(&'static str, Vec<u8>)> {
    let path = if path.is_empty() { "index.html" } else { path };
    if path == "gucia/buoy-bridge.js" {
        return Some(("text/javascript; charset=utf-8", include_str!("../ui/gucia-bridge.js").as_bytes().to_vec()));
    }
    if let Some(rel) = path.strip_prefix("gucia/") {
        return gucia(gucia_dir()?, rel);
    }
    if let Some((name, kind, built_in)) = PAGE.iter().find(|p| p.0 == path) {
        // While it is being worked on, as it is on the disk.
        let live = if cfg!(debug_assertions) { std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(name)).ok() } else { None };
        return Some((kind, live.unwrap_or_else(|| built_in.to_vec())));
    }
    let at = shelf.lock().unwrap_or_else(|e| e.into_inner()).get(path.strip_prefix("shelf/")?).cloned()?;
    let b = at.read().ok()?;
    let kind = if path.ends_with(".txt") { "text/plain; charset=utf-8" } else if b.starts_with(b"\x89PNG") { "image/png" } else if b.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else if b.get(8..12) == Some(b"WEBP") { "image/webp" } else { return None };
    Some((kind, b))
}

/// The Gucia Library files kept beside the program. While trying it out they
/// can be pointed at with `BUOY_GUCIA_DIR`.
fn gucia_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("BUOY_GUCIA_DIR") { return Some(PathBuf::from(dir)); }
    let here = std::env::current_exe().ok()?.parent()?.join("gucia-web");
    here.is_dir().then_some(here)
}

fn percent(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = |c: u8| (c as char).to_digit(16);
            let n = h(*b.get(i + 1)?)? * 16 + h(*b.get(i + 2)?)?;
            out.push(n as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn gucia_type(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webp" => "image/webp",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "ogg" => "audio/ogg",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// One file of the bundled library. Nothing outside its folder can be named,
/// with either kind of slash or with a percent-escaped name.
fn gucia(root: PathBuf, rel: &str) -> Option<(&'static str, Vec<u8>)> {
    let name = if rel.is_empty() { "index.html".to_string() } else { percent(rel)? };
    if name.contains('\\') || name.contains(':') { return None; }
    let rel = Path::new(&name);
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) { return None; }
    let root = std::fs::canonicalize(root).ok()?;
    let file = std::fs::canonicalize(root.join(rel)).ok()?;
    if !file.starts_with(&root) || !file.is_file() { return None; }
    let mut bytes = std::fs::read(&file).ok()?;
    if name == "index.html" {
        if let Ok(mut text) = String::from_utf8(bytes.clone()) {
            if let Some(at) = text.rfind("</body>") {
                text.insert_str(at, "<script src=\"./buoy-bridge.js\"></script>\n");
            }
            bytes = text.into_bytes();
        }
    }
    Some((gucia_type(&name), bytes))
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
            assert!(!of("app.js").contains(late), "app.js: {late}");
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
