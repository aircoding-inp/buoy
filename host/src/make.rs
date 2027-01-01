//! For authors: begins a plugin, and builds it from its source, `plugin.wasm` beside its plugin.toml. Building needs Rust with the
//! target wasm32-unknown-unknown and nothing else.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a new plugin begins with, and what the repository buoy-plugin-template holds: plugins/template, and in `buoy` the library with the
/// interface, so that an author needs nothing of this repository.
const BEGIN: &[(&str, &str)] = &[
    ("plugin.toml", include_str!("../../plugins/template/plugin.toml")), ("Cargo.toml", include_str!("../../plugins/template/Cargo.toml")), ("Cargo.lock", include_str!("../../plugins/template/Cargo.lock")),
    ("src/lib.rs", include_str!("../../plugins/template/src/lib.rs")), ("README.md", include_str!("../../plugins/template/README.md")), ("教程.md", include_str!("../../plugins/template/教程.md")),
    ("LICENSE", include_str!("../../plugins/template/LICENSE")), (".gitignore", include_str!("../../plugins/template/.gitignore")), (".github/workflows/release.yml", include_str!("../../plugins/template/.github/workflows/release.yml")),
    ("buoy/Cargo.toml", include_str!("../../plugins/library/Cargo.toml")), ("buoy/src/lib.rs", include_str!("../../plugins/library/src/lib.rs")), ("buoy/LICENSE", include_str!("../../interface/LICENSE")),
    ("buoy/overlay.wit", include_str!("../../interface/overlay.wit")), ("buoy/names.md", include_str!("../../interface/names.md")), ("buoy/plugin.toml", include_str!("../../interface/plugin.toml")), ("buoy/skin.toml", include_str!("../../interface/skin.toml")),
];

/// The library and the interface in a plugin that was begun with an earlier program, and the program that makes its releases. What its
/// author has written stays.
pub fn renew(folder: &Path) -> Result<(), String> {
    if !folder.join("buoy/overlay.wit").is_file() { return Err(format!("{} has no folder buoy with the library, as `new` makes it", folder.display())); }
    lay(folder, "", |name| name.starts_with("buoy/"))?;
    let (file, at) = (folder.join(".github/workflows/release.yml"), "/releases/download/v");
    let Ok(text) = std::fs::read_to_string(&file) else { return Ok(()) };
    let Some((a, b)) = text.split_once(at) else { return Ok(()) };
    let Some((_, b)) = b.split_once('/') else { return Ok(()) };
    crate::files::put(&file, format!("{a}{at}{}/{b}", env!("CARGO_PKG_VERSION")).as_bytes())
}
/// `id`: the plugin's.
pub fn begin(folder: &Path, id: &str) -> Result<(), String> {
    if let Some(e) = crate::manifest::wrong("plugin", id) { return Err(e); }
    lay(folder, id, |_| true)
}
fn lay(folder: &Path, id: &str, which: impl Fn(&str) -> bool) -> Result<(), String> {
    for (name, text) in BEGIN.iter().filter(|b| which(b.0)) {
        let text = text.replace("\r\n", "\n");
        let text = match *name {
            "plugin.toml" | "Cargo.toml" | "Cargo.lock" => text.replace("\"hello\"", &format!("\"{id}\"")),
            ".github/workflows/release.yml" => text.replace("vVERSION", concat!("v", env!("CARGO_PKG_VERSION"))),
            // There it stands alone, with the interface beside it.
            "buoy/Cargo.toml" => text.replace("{ workspace = true }", "{ version = \"1\", features = [\"raw_value\"] }"),
            "buoy/src/lib.rs" => text.replace("../../interface/overlay.wit", "overlay.wit"),
            _ => text,
        };
        crate::files::put(&folder.join(name), text.as_bytes())?;
    }
    Ok(())
}

pub fn build(folder: &Path) -> Result<PathBuf, String> {
    let is = std::fs::read_to_string(folder.join("plugin.toml")).ok().and_then(|t| crate::manifest::Manifest::read(&t, crate::words::For::Developer).ok());
    if let Some(m) = is.filter(|m| !m.parts.is_empty()) { for p in &m.parts { build(&folder.join(p))?; } return Ok(folder.into()); }
    let cargo = std::env::var("CARGO").unwrap_or("cargo".into());
    let out = Command::new(&cargo).args(["build", "--release", "--target", "wasm32-unknown-unknown", "--message-format", "json-render-diagnostics", "--manifest-path"])
        .arg(folder.join("Cargo.toml")).output()
        .map_err(|e| format!("{}: building needs Rust, and `{cargo}` cannot be started; is its folder on the PATH? ({e})", folder.display()))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).into_owned()); }
    // The last library built is the plugin itself.
    let module = String::from_utf8_lossy(&out.stdout).lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|m| m["reason"] == "compiler-artifact")
        .find_map(|m| m["filenames"].as_array()?.iter().filter_map(|f| f.as_str()).find(|f| f.ends_with(".wasm")).map(PathBuf::from))
        .ok_or("cargo built no .wasm: Cargo.toml needs `[lib] crate-type = [\"cdylib\"]`")?;
    let module = std::fs::read(&module).map_err(|e| format!("{}: {e}", module.display()))?;
    let component = wit_component::ComponentEncoder::default().module(&module).and_then(|e| e.validate(true).encode()).map_err(|e| format!("{e:#}"))?;
    let to = folder.join("plugin.wasm");
    // Only when something changed: whoever watches the file would load it again for nothing.
    if std::fs::read(&to).ok().as_deref() != Some(&component) { std::fs::write(&to, component).map_err(|e| format!("{}: {e}", to.display()))?; }
    Ok(to)
}

#[cfg(test)]
mod tests {
    /// Where an author and a player read of the tags, all of them are named.
    #[test]
    fn every_tag_is_told() {
        let (page, tutorial, example) = (include_str!("../ui/base.js"), include_str!("../../plugins/template/教程.md"), include_str!("../../interface/plugin.toml"));
        let names = page.lines().find_map(|l| l.strip_prefix("export const TAGS = {")).unwrap();
        let (listed, told) = (example.lines().find(|l| l.contains("by which the player finds it")).unwrap(), tutorial.lines().filter(|l| l.starts_with("| `")).count());
        for t in crate::words::TAGS {
            let name = names.split(&format!("{t}: '")).nth(1).and_then(|r| r.split('\'').next()).unwrap_or_else(|| panic!("base.js: {t}"));
            assert!(tutorial.contains(&format!("| `{t}` | {name} |")) && listed.contains(t), "{t} {name}");
        }
        assert!(names.matches(": '").count() == crate::words::TAGS.len() && told > crate::words::TAGS.len());
    }
}
