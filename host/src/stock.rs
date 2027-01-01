//! Fills the shop: puts plugins and the program into the folder that becomes the shop's repository, and seals the list.
//! For the maintainer, by way of `buoy-dev stock`.

use crate::files;
use crate::manifest::Manifest;
use crate::seal;
use crate::shop::{Index, Note, PC, PHONE, REPO, SITE};
use crate::package::Whole;
use crate::words::For;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;

type Res<T> = Result<T, String>;

/// What only the author of a plugin needs.
pub const OWN: [&str; 5] = ["src", "target", "Cargo.toml", "Cargo.lock", "README.md"];
/// Plugins come over a network for files. That one takes no programs, so ours comes from two servers of pages: one that it is sent to, and
/// GitHub's, which .github/workflows/pages.yml fills from the release. They know no tag: what is published has to be there before the list.
/// Plugins lie on the first of the two as well: where jsDelivr does not get through, GitHub mostly does not either.
/// `gcore`: the others may send a player in China who asks for a picture on to GitHub, where nobody follows.
const PLUGINS: [&str; 5] = ["https://cdn.jsdelivr.net/gh/REPO@TAG", SITE, "https://gcore.jsdelivr.net/gh/REPO@TAG", "https://fastly.jsdelivr.net/gh/REPO@TAG", "https://raw.githubusercontent.com/REPO/TAG"];
const PROGRAM: [&str; 2] = [SITE, "https://aircoding-inp.github.io/buoy"];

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

/// What stands in notes.toml. `new`: the kinds of program that this list brings, and for each which versions the last list had not.
/// A note says it in lines or in groups. Of groups the lines are made here, so that the programs before 0.4.0 show the same.
fn notes(text: &str, old: &[Note], version: &str, new: &[(&str, Vec<String>)]) -> Res<Vec<Note>> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct All { note: Vec<Note> }
    // A program reads a note of a later one without the words that it does not know. Here such a word is a slip, and what it says would be missing.
    let raw = toml::from_str::<toml::Table>(text).map_err(|e| format!("notes.toml: {e}"))?;
    for n in raw.get("note").and_then(|n| n.as_array()).into_iter().flatten().filter_map(|n| n.as_table()) {
        let lines = ["new", "better", "fixed"].iter().filter_map(|g| n.get(*g)?.as_array()).flatten().filter_map(|c| c.as_table());
        let odd = n.keys().find(|k| !["program", "on", "title", "date", "text", "new", "better", "fixed"].contains(&k.as_str())).or_else(|| lines.flat_map(|c| c.keys()).find(|k| !["of", "text"].contains(&k.as_str())));
        if let Some(k) = odd { return Err(format!("notes.toml: {k:?} is no word of a note: {}", n.get("title").and_then(|t| t.as_str()).unwrap_or_default())); }
    }
    let mut all = toml::from_str::<All>(text).map_err(|e| format!("notes.toml: {e}"))?.note;
    for n in all.iter_mut().filter(|n| n.changes().next().is_some()) {
        if !n.text.is_empty() { return Err(format!("notes.toml: `text` or the groups `new`, `better`, `fixed`, not both: {}", n.id())); }
        if n.changes().any(|c| c.text.is_empty()) { return Err(format!("notes.toml: a line of a group has no `text`: {}", n.id())); }
        n.text = n.lines();
    }
    if let Some(n) = all.iter().find(|n| n.title.is_empty() || n.date.len() != 10 || n.text.is_empty() || n.text.iter().any(String::is_empty)) { return Err(format!("notes.toml: a title, a date such as 2026-12-29 and lines are needed: {n:?}")); }
    if let Some(n) = all.iter().find(|n| !["", PC, PHONE].contains(&n.on.as_str())) { return Err(format!("notes.toml: on = {:?} is neither {PC:?} nor {PHONE:?}", n.on)); }
    for kind in [PC, PHONE] {
        let mut ids = std::collections::BTreeSet::new();
        if let Some(n) = all.iter().find(|n| n.is_for(kind) && !ids.insert(n.id())) { return Err(format!("notes.toml: on a {kind} two have the same title and date: {}", n.id())); }
    }
    for (kind, new) in new {
        if !all.iter().any(|n| n.is_for(kind) && n.program == version) { return Err(format!("notes.toml says nothing of the program {version} for a {kind}")); }
        let seen = |n: &Note| old.iter().any(|o| o.is_for(kind) && o.id() == n.id());
        if !new.is_empty() && all.iter().all(|n| !n.is_for(kind) || seen(n)) { return Err(format!("notes.toml has nothing new for a {kind}, but these are: {}", new.join(", "))); }
    }
    Ok(all)
}

/// Beside `plugins` in a folder made with `pack`: each part by itself. Programs up to 0.3.6 take them as they are.
pub const PARTS: &str = "parts";
/// A plugin that is put together from parts here, as shop/games.toml names it under `packs`.
#[derive(serde::Deserialize)]
struct Pack { id: String, name: String, version: String, parts: Vec<String> }
impl Pack {
    fn all(games: &Value) -> Res<Vec<Pack>> {
        let mut all = vec![];
        for g in games["game"].as_array().into_iter().flatten() {
            for p in g["packs"].as_array().into_iter().flatten() {
                let p: Pack = serde_json::from_value(p.clone()).map_err(|e| format!("{}, packs: {e}", g["id"]))?;
                // A program that finds the two from before 0.4.0 calls what it makes of them so: heirs.rs.
                if let Some(by) = g["by"].as_str() && p.parts.first().is_some_and(|f| f == by) && p.id != p.parts.join("-") { return Err(format!("{}: it has to be called {}", p.id, p.parts.join("-"))); }
                all.push(p);
            }
        }
        Ok(all)
    }
    /// Its plugin.toml, and what it is.
    fn whole(&self, parts: &Path) -> Res<(String, Whole)> {
        let of = self.parts.iter().map(|p| Manifest::read(&text(&parts.join(p).join("plugin.toml"))?, For::Developer)).collect::<Res<Vec<_>>>()?;
        let head = Whole::head(&self.id, &self.name, &self.version, &of.iter().collect::<Vec<_>>());
        let w = Whole::read(For::Player, |n| if n == "plugin.toml" { Ok(head.clone()) } else { text(&parts.join(n)) }).map_err(|e| format!("{}: {e}", self.id))?;
        Ok((head, w))
    }
}
/// Puts together in `to` every plugin of the list whose parts lie in `parts`; the others there that stand by themselves go as they are.
pub fn compose(list: &str, parts: &Path, to: &Path) -> Res<Vec<(std::path::PathBuf, Whole)>> {
    let games = toml::from_str::<toml::Value>(list).map_err(|e| e.to_string()).and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))?;
    let (mut all, mut used) = (vec![], std::collections::BTreeSet::new());
    let copy = |from: &Path, to: &Path| -> Res<()> {
        let mut names = vec![];
        below(from, "", &mut names)?;
        names.iter().try_for_each(|n| files::put(&to.join(n), &read(&from.join(n))?))
    };
    let fresh = |id: &str| { let f = to.join(id); let _ = std::fs::remove_dir_all(&f); f };
    for p in Pack::all(&games)?.into_iter().filter(|p| p.parts.iter().all(|n| parts.join(n).is_dir())) {
        let ((head, w), folder) = (p.whole(parts)?, fresh(&p.id));
        for n in &p.parts { copy(&parts.join(n), &folder.join(n))?; used.insert(n.clone()); }
        files::put(&folder.join("plugin.toml"), head.as_bytes())?;
        all.push((folder, w));
    }
    for f in std::fs::read_dir(parts).map_err(|e| format!("{}: {e}", parts.display()))?.flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if used.contains(&n) { continue; }
        let w = Whole::at(&f.path(), For::Developer).map_err(|e| format!("{n}: {e}"))?;
        let folder = fresh(&n);
        copy(&f.path(), &folder)?;
        all.push((folder, w));
    }
    Ok(all)
}

/// `list`: shop/games.toml, with notes.toml beside it; `built`: a folder made with `pack`; `secret`: the file with the key. Beside that may lie `commons.txt`: the
/// address where players put things down for each other, and below it who seals the list there. Neither stands in the code.
pub fn fill(list: &Path, built: &Path, shop: &Path, secret: &Path) -> Res<u64> {
    let secret_at = secret;
    let games: Value = toml::from_str::<toml::Value>(&text(list)?).map_err(|e| format!("{}: {e}", list.display())).and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))?;
    let secret: seal::Secret = seal::unhex(text(secret)?.trim()).and_then(|k| k.try_into().ok()).ok_or("the secret is 192 hex digits")?;
    let old = std::fs::read(shop.join("index.json")).ok().map(|b| Index::read(&b, &secret[..64].try_into().unwrap_or([0; 64]))).transpose()?.unwrap_or_default();
    let serial = old.serial + 1;
    let from = |all: &[&str]| all.iter().map(|a| a.replace("REPO", REPO).replace("TAG", &format!("s{serial}"))).collect::<Vec<_>>();
    let mut plugins = vec![];
    for f in std::fs::read_dir(built.join(PARTS)).map_err(|e| format!("{}: {e}", built.display()))?.flatten() {
        let m = Manifest::read(&text(&f.path().join("plugin.toml"))?, For::Developer)?;
        let mut names = vec![];
        below(&f.path(), "", &mut names)?;
        plugins.push(json!({ "id": m.id, "name": m.name, "version": m.version, "interface": m.interface, "phone": m.game.as_ref().is_some_and(|g| !g.window.apps.is_empty()), "from": from(&PLUGINS), "files": place(shop, &m.id, &m.version, &f.path(), &names, false)? }));
    }
    // A pack is its own plugin.toml and the files of its parts, where these lie already.
    for p in Pack::all(&games)? {
        let (head, w) = p.whole(&built.join(PARTS))?;
        let own = built.join("new").join(&p.id);
        files::put(&own.join("plugin.toml"), head.as_bytes())?;
        let mut files = place(shop, &p.id, &p.version, &own, &["plugin.toml".into()], false)?;
        for n in &p.parts {
            let of = plugins.iter().find(|o| o["id"] == n.as_str()).ok_or_else(|| format!("{}: there is no {n}", p.id))?;
            files.extend(of["files"].as_array().into_iter().flatten().map(|f| { let mut f = f.clone(); f["name"] = json!(format!("{n}/{}", f["name"].as_str().unwrap_or_default())); f }));
        }
        let had = |f: &Value, o: &crate::shop::File| f["name"] == o.name.as_str() && f["sha256"] == o.sha256.as_str();
        if let Some(o) = old.plugin(&p.id) && o.package.version == p.version && (o.package.files.len() != files.len() || !files.iter().all(|f| o.package.files.iter().any(|o| had(f, o)))) { return Err(format!("a part of {} is another one: give it a new version", p.id)); }
        plugins.push(json!({ "id": p.id, "name": p.name, "version": p.version, "interface": w.is.interface, "phone": !w.game().window.apps.is_empty(), "from": from(&PLUGINS), "files": files }));
    }
    let _ = std::fs::remove_dir_all(built.join("new"));
    let ids: Vec<&str> = plugins.iter().filter_map(|p| p["id"].as_str()).collect();
    let feedback = games["feedback"].as_str().unwrap_or_default();
    if !feedback.is_empty() && !feedback.starts_with("https://") { return Err("feedback: https:// only".into()); }
    let games = games["game"].as_array().ok_or("no [[game]]")?;
    for g in games {
        if g["plugins"].as_array().is_none_or(Vec::is_empty) { return Err(format!("{}: nothing can be had for it", g["id"])); }
        for id in g["by"].as_str().into_iter().chain(g["plugins"].as_array().into_iter().flatten().filter_map(|o| o["id"].as_str())) {
            if !ids.contains(&id) { return Err(format!("{}: there is no plugin {id}", g["id"])); }
        }
        for o in g["plugins"].as_array().into_iter().chain(g["packs"].as_array()).flatten() {
            let tags = o["tags"].as_array().cloned().unwrap_or_default();
            if tags.is_empty() || tags.iter().any(|t| t.as_str().is_none_or(|t| !crate::words::TAGS.contains(&t))) { return Err(format!("{}: `tags` of {}, some of {}", g["id"], o["id"], crate::words::TAGS.join(", "))); }
        }
    }
    let version = env!("CARGO_PKG_VERSION");
    let names: Vec<String> = std::fs::read_dir(built).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().is_file()).map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    let program = json!({ "version": version, "from": from(&PROGRAM), "files": place(shop, "buoy", version, built, &names, true)? });
    // Phones have the same version, if the folder brings it for them.
    let apk = built.join("phone");
    let phone = if apk.join("buoy.apk").exists() { json!({ "version": version, "from": from(&PROGRAM), "files": place(shop, "phone", version, &apk, &["buoy.apk".into()], true)? }) } else { json!({}) };
    let had = |v: &Value, old: Option<&str>| (v["version"].as_str() != old && !v["version"].is_null()).then(|| format!("{} {}", v["id"].as_str().unwrap_or("the program"), v["version"].as_str().unwrap_or_default()));
    // Of a plugin only the one that knows its game on phones is known to concern them.
    let new = |kind: &str, own: &Value, last: &str| plugins.iter().filter(|p| kind == PC || p["phone"] == true).filter_map(|p| had(p, old.plugin(p["id"].as_str()?).map(|o| o.package.version.as_str()))).chain(had(own, Some(last))).collect::<Vec<_>>();
    let mut kinds = vec![(PC, new(PC, &program, &old.program.version))];
    if phone["version"].is_string() { kinds.push((PHONE, new(PHONE, &phone, &old.phone.version))); }
    let notes = notes(&text(&list.with_file_name("notes.toml"))?, &old.notes, version, &kinds)?;
    let all = json!({ "serial": serial, "program": program, "phone": phone, "plugins": plugins, "games": games, "feedback": feedback, "notes": notes });
    let mut all = all;
    if let Ok(t) = std::fs::read_to_string(secret_at.with_file_name("commons.txt")) {
        let l: Vec<&str> = t.split_whitespace().collect();
        let [to, key] = l[..] else { return Err("commons.txt: an address and a key".into()) };
        if !to.starts_with("https://") || seal::unhex(key).is_none_or(|k| k.len() != 64) { return Err("commons.txt: https:// and 128 hex digits".into()); }
        (all["commons"], all["commons_key"]) = (json!(to), json!(key));
    }
    let sealed = Index::sealed(&all, &secret)?;
    Index::read(&sealed, &secret[..64].try_into().map_err(|_| "")?)?;
    files::put(&shop.join("index.json"), &sealed)?;
    Ok(serial)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_new_goes_out_without_a_word() {
        let note = |program: &str, title: &str| format!("[[note]]\nprogram = \"{program}\"\ntitle = \"{title}\"\ndate = \"2026-12-29\"\ntext = [\"a\"]\n");
        let (one, two) = (note("1.0", "one"), note("", "two") + &note("1.0", "one"));
        let (new, none) = ([(PC, vec!["collect 0.2".to_string()])], [(PC, vec![])]);
        let old = notes(&one, &[], "1.0", &new).unwrap();
        assert!(notes(&one, &old, "1.0", &none).is_ok(), "the same list again");
        assert!(notes(&one, &old, "1.0", &new).unwrap_err().contains("collect 0.2"));
        assert!(notes(&one.replace("\"a\"", "\"mended\""), &old, "1.0", &new).is_err());
        assert_eq!(notes(&two, &old, "1.0", &new).unwrap().len(), 2);
        assert!(notes(&two, &old, "1.1", &new).unwrap_err().contains("1.1"));
        for bad in [one.clone() + &one, one.replace("title", "titel"), one.replace("[\"a\"]", "[]"), one.replace("one", "")] { assert!(notes(&bad, &[], "1.0", &none).is_err(), "{bad}"); }
        for (bad, word) in [(one.clone() + "newe = []\n", "newe"), (one.replace("text = [\"a\"]", "new = [{ of = \"a\", test = \"b\", text = \"c\" }]"), "test"), (one.replace("date", "on = \"pc\"\nday"), "day")] { assert!(notes(&bad, &[], "1.0", &none).unwrap_err().contains(&format!("{word:?} is no word")), "{bad}"); }
        let ours = notes(include_str!("../../shop/notes.toml"), &[], env!("CARGO_PKG_VERSION"), &[(PC, vec![]), (PHONE, vec![])]);
        assert!(ours.is_ok(), "{ours:?}");
    }

    /// A note in groups goes out with lines made of them, which is all that a program before 0.4.0 shows.
    #[test]
    fn groups_are_lines_for_the_programs_before() {
        let head = "[[note]]\nprogram = \"1.0\"\ntitle = \"one\"\ndate = \"2026-12-31\"\n";
        let groups = "new = [{ of = \"地图\", text = \"点一处就能去\" }, { of = \"地图\", text = \"能放大\" }]\nfixed = [{ text = \"接着下\" }]\nbetter = [{ of = \"定位\", text = \"更稳\" }]\n";
        let all = notes(&format!("{head}{groups}"), &[], "1.0", &[(PC, vec![])]).unwrap();
        assert_eq!(all[0].text, ["地图：点一处就能去", "地图：能放大", "定位：更稳", "接着下"], "new, better, fixed, whatever the order in the file");
        assert_eq!((all[0].new.len(), all[0].better.len(), all[0].fixed.len(), all[0].id().as_str()), (2, 1, 1, "2026-12-31 one"));
        let sent = serde_json::to_value(&all[0]).unwrap();
        assert_eq!((sent["text"][3].as_str(), sent["new"][1]["of"].as_str(), sent["fixed"][0].get("of")), (Some("接着下"), Some("地图"), None));
        // The same note in lines, as it stood before, is known by the same title and date: nobody is shown it again.
        let plain = notes(&format!("{head}text = [\"a\"]\n"), &[], "1.0", &[(PC, vec![])]).unwrap();
        assert_eq!((plain[0].id(), plain[0].changes().count(), serde_json::to_value(&plain[0]).unwrap().get("new")), (all[0].id(), 0, None));
        assert!(notes(&format!("{head}{groups}"), &plain, "1.0", &[(PC, vec!["collect 0.2".into()])]).unwrap_err().contains("nothing new"), "so groups alone are nothing new");
        for bad in [format!("{head}{groups}text = [\"a\"]\n"), format!("{head}new = [{{ of = \"地图\" }}]\n"), format!("{head}new = []\n")] { assert!(notes(&bad, &[], "1.0", &[(PC, vec![])]).is_err(), "{bad}"); }
    }

    #[test]
    fn each_kind_of_program_has_its_own_words() {
        let note = |on: &str, title: &str| format!("[[note]]\nprogram = \"1.0\"\non = \"{on}\"\ntitle = \"{title}\"\ndate = \"2026-12-29\"\ntext = [\"a\"]\n");
        let (pc, phone) = (note(PC, "one"), note(PHONE, "one"));
        let of = |kind, new: &[&str]| (kind, new.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        let both = pc.clone() + &phone;
        assert_eq!(notes(&both, &[], "1.0", &[of(PC, &[]), of(PHONE, &[])]).unwrap().len(), 2, "the same title, each on its own");
        for bad in [both.clone() + &note("", "one"), both.clone() + &phone, note("fridge", "one") + &both] { assert!(notes(&bad, &[], "1.0", &[of(PC, &[])]).is_err(), "{bad}"); }
        assert!(notes(&pc, &[], "1.0", &[of(PC, &[])]).is_ok(), "a list without the program for phones says nothing of it");
        assert!(notes(&pc, &[], "1.0", &[of(PC, &[]), of(PHONE, &[])]).unwrap_err().contains("for a phone"));
        let old = notes(&pc, &[], "1.0", &[of(PC, &[])]).unwrap();
        assert!(notes(&both, &old, "1.0", &[of(PC, &[]), of(PHONE, &["the program 1.0"])]).is_ok());
        assert!(notes(&both, &old, "1.0", &[of(PC, &["collect 0.2"]), of(PHONE, &[])]).unwrap_err().contains("collect 0.2"), "what is new on a phone is not seen on a PC");
        let old = notes(&both, &[], "1.0", &[of(PC, &[])]).unwrap();
        assert!(notes(&(both.clone() + &note(PC, "two")), &old, "1.0", &[of(PC, &["silver 0.2"]), of(PHONE, &["silver 0.2"])]).unwrap_err().contains("for a phone"));
        assert!(notes(&(both + &note("", "two")), &old, "1.0", &[of(PC, &["silver 0.2"]), of(PHONE, &["silver 0.2"])]).is_ok());
    }
}
