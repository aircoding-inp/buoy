//! Builds a plugin from its source, for authors: `plugin.wasm` beside its plugin.toml. Needs Rust with the target
//! wasm32-unknown-unknown and nothing else.

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn build(folder: &Path) -> Result<PathBuf, String> {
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
