//! interface/names.md as Rust: the words that may get new members, and the forms of JSON payloads.

use serde_json::Value;

pub const TEXTS: &[&str] = &["text", "title", "note", "number", "good", "warn"];
pub const BOXES: &[&str] = &["plain", "apart", "line"];
pub const IMAGES: &[&str] = &["icon", "photo"];
pub const ARROWS: &[&str] = &["arrow"];
pub const OUTLINES: &[&str] = &["pick", "drop"];
pub const MARKS: &[&str] = &["stop", "next", "way"];
pub const FACTS: &[&str] = &["position@1", "places@1", "taken@1", "known@1", "count@1", "items@1", "map@1", "walking@1", "photos@1"];
/// Those that names.md leaves to the game's plugin.
pub const OF_THE_GAME: &[&str] = &["position@1", "places@1", "taken@1", "known@1", "count@1", "map@1", "walking@1", "photos@1"];
/// What a plugin is for: the player chooses by these in the plaza, where app.js has their Chinese names.
pub const TAGS: &[&str] = &["collect", "fight", "puzzle", "build", "timer", "count", "tool"];
/// How a visit to a place goes: `capture.visit`.
pub const VISITS: &[&str] = &["near", "taken", "missed", "left"];
pub const FORMS: &[&str] = &["choice@1", "home@1", "said@1", "map@1"];

/// Who the host is for. A plugin's author wants to be stopped at a mistake, a player does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For { Player, Developer }

/// The word itself, or what stands in for one that is not known.
pub fn look(who: For, word: &str, known: &'static [&'static str]) -> Result<&'static str, String> {
    match known.iter().find(|k| **k == word) {
        Some(k) => Ok(k),
        None if who == For::Player => Ok(known[0]),
        None => Err(unknown("look", word, known)),
    }
}

pub fn unknown(what: &str, word: &str, known: &[&str]) -> String {
    format!("unknown {what} \"{word}\". {}", if known.is_empty() { "There is none".into() } else { format!("Known: {}", known.join(", ")) })
}

/// Whose a fact of a plugin's own is, such as "weather" of `weather.sky@1`; those of names.md are nobody's.
pub fn owner(fact: &str) -> Option<&str> {
    let (id, rest) = fact.split_once('.')?;
    let (name, number) = rest.split_once('@')?;
    let good = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    (good(name) && number.parse::<u16>().is_ok_and(|n| n > 0 && n.to_string() == number)).then_some(id)
}

/// Checks a fact's payload. Facts that are not known pass.
pub fn fact(name: &str, payload: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(payload).map_err(|e| format!("{name}: {e}"))?;
    match name {
        "position@1" => form(&v, name, "chart:t floor:t or:l x:n y:n z:n? turn:n sure:n"),
        "places@1" => form(&v, name, "file:t version:t"),
        "items@1" => { form(&v, name, "whole:b items:l")?; each(&v, name, "items", "name:t count:n seen-ms:n") }
        "map@1" => form(&v, name, "chart:t x:n y:n wide:n high:n"),
        "taken@1" => form(&v, name, "left:l taken:l above:l? below:l?"),
        "known@1" => form(&v, name, "chart:t x:n y:n cell:n wide:n bits:t kinds:l"),
        "count@1" => { form(&v, name, "counts:l")?; each(&v, name, "counts", "area:t kinds:l got:n all:n") }
        "walking@1" | "photos@1" => form(&v, name, ""),
        _ => Ok(()),
    }
}

/// Checks what a plugin shows on its page.
pub fn page(name: &str, payload: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(payload).map_err(|e| format!("{name}: {e}"))?;
    match name {
        "home@1" => form(&v, name, "number:n note:t"),
        "said@1" => form(&v, name, "text:t"),
        "map@1" => { form(&v, name, "file:t version:t got:t ground:o veil:b")?; if v["ground"].is_null() { return Ok(()) } fact("known@1", &v["ground"].to_string()) }
        "choice@1" => {
            form(&v, name, "number:l areas:l groups:l recent:l? export:t?")?;
            each(&v, name, "recent", "id:t name:t area:t image:t at:n")?;
            if v["number"].as_array().is_none_or(|n| n.len() != 2 || n.iter().any(|n| !n.is_number())) { return Err(format!("{name}: `number` is [collected, total]")); }
            each(&v, name, "areas", "id:t name:t in:t got:n all:n left:n? on:b differs:l?")?;
            for a in v["areas"].as_array().into_iter().flatten() { each(a, name, "differs", "name:t here:n game:n")?; }
            each(&v, name, "groups", "name:t kinds:l")?;
            for g in v["groups"].as_array().into_iter().flatten() { each(g, name, "kinds", "id:t name:t image:t left:n on:b")?; }
            Ok(())
        }
        _ => Err(unknown("page form", name, FORMS)),
    }
}

/// `names`: each with the first letter of what it holds: text, number, boolean, list, object or null; with a question mark it may be missing.
fn form(v: &Value, at: &str, names: &str) -> Result<(), String> {
    let Some(map) = v.as_object() else { return Err(format!("{at}: not an object")) };
    let names: Vec<(&str, &str)> = names.split(' ').filter_map(|n| n.split_once(':')).collect();
    for (n, kind) in &names {
        let (kind, may) = kind.strip_suffix('?').map_or((*kind, false), |k| (k, true));
        let (ok, want) = match (map.get(*n), kind) {
            (None, _) if may => continue,
            (None, _) => return Err(format!("{at}: `{n}` is missing")),
            (Some(v), "t") => (v.is_string(), "a text"),
            (Some(v), "n") => (v.is_number(), "a number"),
            (Some(v), "b") => (v.is_boolean(), "true or false"),
            (Some(v), "o") => (v.is_object() || v.is_null(), "an object or null"),
            (Some(v), _) => (v.is_array(), "a list"),
        };
        if !ok { return Err(format!("{at}: `{n}` is not {want}")); }
    }
    match map.keys().find(|k| !names.iter().any(|n| n.0 == *k)) {
        Some(k) => Err(format!("{at}: {}", unknown("name", k, &names.iter().map(|n| n.0).collect::<Vec<_>>()))),
        None => Ok(()),
    }
}

fn each(v: &Value, at: &str, list: &str, names: &str) -> Result<(), String> {
    v[list].as_array().into_iter().flatten().try_for_each(|e| form(e, &format!("{at} {list}"), names))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// names.md is what authors read; the two must not drift apart.
    #[test]
    fn every_word_is_in_names_md() {
        let text = include_str!("../../interface/names.md");
        for w in [TEXTS, BOXES, IMAGES, ARROWS, OUTLINES, MARKS].concat() { assert!(text.contains(&format!("`{w}`")), "{w}"); }
        for w in [FACTS, FORMS].concat() { assert!(text.contains(&format!("\n`{w}`")), "{w}"); }
        for w in FACTS { assert_eq!(text.contains(&format!("\n`{w}`, by the game's plugin")), OF_THE_GAME.contains(w), "{w}"); }
        // and its examples pass the checks made here
        let example = |name: &str| {
            let t = &text[text.find(&format!("\n`{name}`")).unwrap()..];
            let (from, to) = (t.find('{').unwrap(), t.find('{').unwrap() + t[t.find('{').unwrap()..].find("```").or(t[t.find('{').unwrap()..].find('`')).unwrap());
            t[from..to].trim_end_matches(['`', '\n']).to_string()
        };
        for f in FACTS { fact(f, &example(f)).unwrap(); }
        let choice = text.rfind("```json").map(|i| text[i + 7..].split("```").next().unwrap()).unwrap();
        page("choice@1", choice).unwrap();
        page("home@1", r#"{"number":1037,"note":"未收集"}"#).unwrap();
        page("said@1", &example("said@1")).unwrap();
        page("map@1", r#"{"file":"places.json","version":"5","got":"gA==","ground":{"chart":"a","x":0,"y":0,"cell":8,"wide":4,"bits":"gA==","kinds":[]},"veil":true}"#).unwrap();
        assert!(page("map@1", r#"{"file":"places.json","version":"5","got":"gA==","ground":{},"veil":true}"#).is_err());
    }

    #[test]
    fn whose_a_fact_is() {
        assert_eq!((owner("weather.sky@1"), owner("my_tool.a-b@12")), (Some("weather"), Some("my_tool")));
        for n in ["position@1", "a.b", "a.@1", "a.b@0", "a.b@01", "a.B@1", "a.b.c@1"] { assert_eq!(owner(n), None, "{n}"); }
    }

    #[test]
    fn an_author_is_told_a_player_is_spared() {
        assert_eq!(look(For::Player, "shiny", TEXTS), Ok("text"));
        assert!(look(For::Developer, "shiny", TEXTS).unwrap_err().contains("title"));
        assert!(fact("position@1", r#"{"chart":"a","floor":"","or":[],"x":1,"y":2,"turn":3}"#).unwrap_err().contains("`sure` is missing"));
    }
}
