//! Fills the shop: puts plugins and the program into the folder that becomes the shop's repository, and seals the list.
//! For the maintainer, by way of `buoy-dev stock`.

use crate::files;
use crate::manifest::Manifest;
use crate::seal;
use crate::shop::Index;
use crate::words::For;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;

type Res<T> = Result<T, String>;

/// What only the author of a plugin needs.
pub const OWN: [&str; 5] = ["src", "target", "Cargo.toml", "Cargo.lock", "README.md"];
/// Plugins come over a network for files. That one takes no programs, so ours comes from two servers of pages that follow it, and from the
/// repository itself, which few in China reach. The pages know no tag: what is published has to be there before the list.
/// `gcore`: the others may send a player in China who asks for a picture on to GitHub, where nobody follows.
const PLUGINS: [&str; 4] = ["https://cdn.jsdelivr.net/gh/aircoding-inp/buoy-shop@TAG", "https://gcore.jsdelivr.net/gh/aircoding-inp/buoy-shop@TAG", "https://fastly.jsdelivr.net/gh/aircoding-inp/buoy-shop@TAG", "https://raw.githubusercontent.com/aircoding-inp/buoy-shop/TAG"];
const PROGRAM: [&str; 3] = ["https://buoy-shop.pages.dev", "https://aircoding-inp.github.io/buoy-shop", "https://raw.githubusercontent.com/aircoding-inp/buoy-shop/TAG"];

fn read(p: &Path) -> Res<Vec<u8>> { std::fs::read(p).map_err(|e| format!("{}: {e}", p.display())) }
fn text(p: &Path) -> Res<String> { std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())) }

/// All files below a folder, by their names from there.
fn below(folder: &Path, name: &str, all: &mut Vec<String>) -> Res<()> {
    for f in std::fs::read_dir(folder.join(name)).map_err(|e| format!("{}: {e}", folder.display()))?.flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if name.is_empty() && OWN.contains(&n.as_str()) { continue; }
        let n = if name.is_empty() { n } else { format!("{name}/{n}") };
        if f.path().is_dir() { below(folder, &n, all)?; } else { all.push(n); }
    }
    all.sort();
    Ok(())
}

/// Puts these files of one version there, or finds them unchanged: what players already have under a version never changes.
fn place(shop: &Path, id: &str, version: &str, folder: &Path, names: &[String], pack: bool) -> Res<Vec<Value>> {
    names.iter().map(|n| {
        let b = read(&folder.join(n))?;
        let at = format!("{id}/{version}/{n}{}", if pack { ".z" } else { "" });
        let sha = seal::hex(&Sha256::digest(&b));
        let to = shop.join(&at);
        let sent = if pack {
            let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
            z.write_all(&b).and_then(|()| z.finish()).map_err(|e| e.to_string())?
        } else { b };
        match std::fs::read(&to) {
            Ok(old) if old != sent => return Err(format!("{at} is there already and differs: give {id} a new version")),
            Ok(_) => {}
            Err(_) => files::put(&to, &sent)?,
        }
        Ok(json!({ "name": n, "at": at, "size": sent.len(), "sha256": sha }))
    }).collect()
}

/// `list`: shop/games.toml; `built`: a folder made with `pack`; `secret`: the file with the key.
pub fn fill(list: &Path, built: &Path, shop: &Path, secret: &Path) -> Res<u64> {
    let games: Value = toml::from_str::<toml::Value>(&text(list)?).map_err(|e| format!("{}: {e}", list.display())).and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))?;
    let secret: seal::Secret = seal::unhex(text(secret)?.trim()).and_then(|k| k.try_into().ok()).ok_or("the secret is 192 hex digits")?;
    let old = std::fs::read(shop.join("index.json")).ok().map(|b| Index::read(&b, &secret[..64].try_into().unwrap_or([0; 64]))).transpose()?.unwrap_or_default();
    let serial = old.serial + 1;
    let from = |all: &[&str]| all.iter().map(|a| a.replace("TAG", &format!("s{serial}"))).collect::<Vec<_>>();
    let mut plugins = vec![];
    for f in std::fs::read_dir(built.join("plugins")).map_err(|e| format!("{}: {e}", built.display()))?.flatten() {
        let m = Manifest::read(&text(&f.path().join("plugin.toml"))?, For::Developer)?;
        let mut names = vec![];
        below(&f.path(), "", &mut names)?;
        plugins.push(json!({ "id": m.id, "name": m.name, "version": m.version, "interface": m.interface, "phone": m.game.as_ref().is_some_and(|g| !g.window.apps.is_empty()), "from": from(&PLUGINS), "files": place(shop, &m.id, &m.version, &f.path(), &names, false)? }));
    }
    let ids: Vec<&str> = plugins.iter().filter_map(|p| p["id"].as_str()).collect();
    let feedback = games["feedback"].as_str().unwrap_or_default();
    if !feedback.is_empty() && !feedback.starts_with("https://") { return Err("feedback: https:// only".into()); }
    let games = games["game"].as_array().ok_or("no [[game]]")?;
    for g in games {
        if g["plugins"].as_array().is_none_or(Vec::is_empty) { return Err(format!("{}: nothing can be had for it", g["id"])); }
        for id in g["by"].as_str().into_iter().chain(g["plugins"].as_array().into_iter().flatten().filter_map(|o| o["id"].as_str())) {
            if !ids.contains(&id) { return Err(format!("{}: there is no plugin {id}", g["id"])); }
        }
    }
    let version = env!("CARGO_PKG_VERSION");
    let names: Vec<String> = std::fs::read_dir(built).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().is_file()).map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    let program = json!({ "version": version, "from": from(&PROGRAM), "files": place(shop, "buoy", version, built, &names, true)? });
    // Phones have the same version, if the folder brings it for them.
    let apk = built.join("phone");
    let phone = if apk.join("buoy.apk").exists() { json!({ "version": version, "from": from(&PROGRAM), "files": place(shop, "phone", version, &apk, &["buoy.apk".into()], true)? }) } else { json!({}) };
    let all = json!({ "serial": serial, "program": program, "phone": phone, "plugins": plugins, "games": games, "feedback": feedback });
    let sealed = Index::sealed(&all, &secret)?;
    Index::read(&sealed, &secret[..64].try_into().map_err(|_| "")?)?;
    files::put(&shop.join("index.json"), &sealed)?;
    Ok(serial)
}
