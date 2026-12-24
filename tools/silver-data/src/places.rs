//! All that can be collected, as `places@1` wants it: interface/names.md shows the form.
use crate::sheets::{FLOORS, PER, Sheet};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Metres for a pixel of the city's map.
const CITY: f64 = 0.390_625;
/// World units of the heights, in a metre.
const UNITS: f64 = 100.0;
/// The charts of plugins/silver, in the order of FLOORS.
const CHARTS: [(&str, &str); 7] = [("tower-b1", "B1"), ("tower-b2", "B2"), ("tower-b3", "B3"), ("tower-b4", "B4"), ("church-south-b1", "B1"), ("church-north-b1", "B1"), ("meadow-b1", "B1")];
/// What the minimap shows of a sewer, in metres around the player: without his arrow and the rim.
const SEEN: std::ops::Range<f64> = 2.4..10.6;
/// Two floors that differ by less look the same to plugins/silver.
const ALIKE: f64 = 0.97;
/// Of the same kind this close to one that is added, it is that very one, drawn by the map's author meanwhile. In map pixels.
const SAME: f64 = 60.0;

/// The value that a script gives to a name.
fn assigned(script: &str, name: &str) -> Res<Value> {
    let after = script.split_once(name).ok_or(format!("no {name}"))?.1.trim_start().strip_prefix('=').ok_or(format!("{name}: no value"))?;
    Ok(serde_json::Deserializer::from_str(after).into_iter().next().ok_or(format!("{name}: no value"))??)
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("").trim() }
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map_or(&[], |l| l) }
fn spot(v: &Value) -> (f64, f64) { (v[1].as_f64().unwrap_or(f64::NAN), v[0].as_f64().unwrap_or(f64::NAN)) }
fn far(a: (f64, f64), b: (f64, f64)) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }

/// What the tables say against the map. A line names what it corrects; where the map has changed since, the map is right.
fn correct(points: &mut Vec<Value>, c: &Value) {
    points.retain(|p| !list(c, "hide").iter().any(|h| h["id"] == p["id"] && far(spot(&h["at"]), spot(&p["pos"])) <= 0.5));
    for p in points.iter_mut() {
        let id = text(p, "id").to_string();
        if let Some(to) = list(c, "change").iter().find(|c| c["id"] == p["id"] && far(spot(&c["at"]), spot(&p["pos"])) <= 0.5) {
            if to["to"].is_array() { p["pos"] = to["to"].clone(); }
            if let Some(r) = to["region"].as_str() {
                let kind = text(p, "name").rsplit_once('-').map_or(text(p, "name"), |n| n.0).to_string();
                p["name"] = format!("{kind}-{r}").into();
                p["region"] = r.into();
            }
            if to["floor"].is_string() && p["indoor"].is_object() { p["indoor"]["f"] = to["floor"].clone(); }
        }
        if text(p, "note").is_empty() && c["note"][&id].is_string() { p["note"] = c["note"][&id].clone(); }
        for (old, new) in c["rename"].as_object().into_iter().flatten() {
            if let Some(rest) = text(p, "name").strip_prefix(old.as_str()) { p["name"] = format!("{}{rest}", new.as_str().unwrap_or(old)).into(); }
        }
    }
    for new in list(c, "add") {
        if !points.iter().any(|p| p["itemId"] == new["itemId"] && far(spot(&p["pos"]), spot(&new["pos"])) <= SAME) { points.push(new.clone()); }
    }
}

/// Four digits after a word for "password", with a few signs between.
fn codes(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for word in ["密码", "密碼", "口令"] {
        for (i, _) in text.match_indices(word) {
            let digits: String = text[i + word.len()..].trim_start_matches(|c: char| c.is_whitespace() || "是为為:：(（[「“\"`".contains(c)).chars().take_while(char::is_ascii_digit).collect();
            if digits.len() == 4 && !all.contains(&digits) { all.push(digits); }
        }
    }
    all
}

fn inside(shape: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    (0..shape.len()).filter(|&i| {
        let (a, b) = (shape[i], shape[(i + shape.len() - 1) % shape.len()]);
        (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0
    }).count() % 2 == 1
}

/// How to do a place: safes and crisis areas come in kinds that work differently.
fn skill(p: &Value, codes: &[String]) -> String {
    let kind = text(p, "itemId");
    let more = match (kind, text(p, "objective")) {
        ("chest_safe", _) if !codes.is_empty() => ":code",
        ("chest_safe", _) if text(p, "note").contains("撬锁") => ":lock",
        ("explore_crisis", "challenge.exercise" | "challenge.stealth") => ":stealth",
        ("explore_crisis", "challenge.rescue") => ":rescue",
        ("explore_crisis", "challenge.clear") => ":clear",
        _ => "",
    };
    format!("{kind}{more}")
}

/// Whether two floors look the same around a place, in their pixels.
fn alike(a: &Sheet, b: &Sheet, x: f64, y: f64) -> bool {
    let per = CITY * PER;
    let (mut n, mut s) = (0.0, [0.0; 5]);
    let reach = (SEEN.end / per).ceil() as i64;
    for (j, i) in (-reach..=reach).flat_map(|j| (-reach..=reach).map(move |i| (j, i))) {
        let (px, py) = (x.floor() as i64 + i, y.floor() as i64 + j);
        if !SEEN.contains(&((px as f64 + 0.5 - x).hypot(py as f64 + 0.5 - y) * per)) || px < 0 || py < 0 || px >= a.w as i64 || py >= a.h as i64 { continue; }
        let k = py as usize * a.w + px as usize;
        let (p, q) = (a.gray[k], b.gray[k]);
        n += 1.0;
        for (s, v) in s.iter_mut().zip([p, q, p * p, q * q, p * q]) { *s += v; }
    }
    let spread = ((s[2] - s[0] * s[0] / n) * (s[3] - s[1] * s[1] / n)).sqrt();
    spread > 0.0 && (s[4] - s[0] * s[1] / n) / spread >= ALIKE
}

fn address(path: &str) -> String {
    path.trim_start_matches("./").bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn make(pack: &Path, tables: &Path, to: &Path, high: f64, floors: &[Sheet]) -> Res<()> {
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let table = |name: &str| -> Res<Value> { Ok(serde_json::from_str(&read(&tables.join(name))?).map_err(|e| format!("{name}: {e}"))?) };
    let (data, indoor) = (read(&pack.join("data.js"))?, assigned(&read(&pack.join("indoor-data.js"))?, "window.INDOOR")?);
    let (tips, opens, heights, levels) = (table("point_tips.json")?, table("chest_links.json")?, table("marker_heights.json")?, table("elevation.json")?);
    let mut points: Vec<Value> = assigned(&data, "const markersData")?.as_array().ok_or("markersData is no list")?.clone();
    correct(&mut points, &table("point_corrections.json")?);

    let round = |v: f64| (v * 100.0).round() / 100.0;
    let metres = |(x, y): (f64, f64)| (x * CITY, (high - y) * CITY);
    // Every sewer is an area of its own.
    let regions: Vec<(String, String, Vec<(f64, f64)>)> = assigned(&data, "const DEFAULT_REGIONS")?.as_array().ok_or("DEFAULT_REGIONS is no list")?.iter()
        .map(|r| (text(r, "id").to_string(), text(r, "name").to_string(), list(r, "points").iter().map(|p| metres(spot(p))).collect())).collect();
    let sewers = list(&indoor, "scenes");
    let floor = |id: &str| FLOORS.iter().position(|f| id.strip_prefix("floor_") == Some(f.0));
    let mut areas: Vec<Value> = regions.iter().map(|(id, name, shape)| json!({ "id": id, "name": name, "shape": shape.iter().map(|p| json!([round(p.0), round(p.1)])).collect::<Vec<_>>() })).collect();
    let mut charts = vec![json!({ "id": "surface" })];
    let (mut entrances, mut photos) = (vec![], BTreeMap::new());
    let mut photo = |id: &str, path: &Value| path.as_str().map(|p| {
        let name = format!("photos/{id}.{}", p.rsplit('.').next().unwrap_or("webp"));
        photos.insert(name.clone(), address(p));
        name
    });
    for s in sewers {
        let (id, name) = (text(s, "id"), text(s, "name"));
        let above = regions.iter().find(|r| name.starts_with(&r.1)).ok_or(format!("{name} lies below no district"))?;
        areas.push(json!({ "id": id, "name": name, "in": above.0 }));
        let mine: Vec<usize> = list(s, "floors").iter().map(|f| floor(text(f, "id")).ok_or(format!("{name}: a floor without a sheet"))).collect::<Result<_, _>>()?;
        for &f in &mine { charts.push(json!({ "id": CHARTS[f].0, "floor": CHARTS[f].1, "area": id })); }
        for e in list(s, "entries") {
            let ((x, y), id) = (metres(spot(&e["pos"])), text(e, "id"));
            let mut o = json!({ "id": id, "chart": "surface", "to": text(s, "id"), "x": round(x), "y": round(y), "tip": tips["entrance"] });
            if let Some(p) = photo(id, &e["img"]) { o["photo"] = p.into(); }
            if let Some(w) = tips["entrances"][id].as_str() { o["way"] = w.into(); }
            entrances.push(o);
        }
    }

    let categories = assigned(&data, "const categories")?;
    let kinds: Vec<Value> = categories.as_array().ok_or("categories is no list")?.iter().flat_map(|c| list(c, "items").iter().filter(|i| i["visible"] != false)
        .map(|i| {
            let mut k = json!({ "id": i["id"], "name": i["name"], "group": c["name"], "image": format!("icons/{}.webp", text(i, "id")) });
            // Plants and ores grow again.
            if c["id"] == "gather" { k["again"] = true.into(); }
            k
        }).collect::<Vec<_>>()).collect();
    let known: BTreeSet<&str> = kinds.iter().map(|k| text(k, "id")).collect();
    std::fs::create_dir_all(to.join("icons"))?;
    for k in &known { let f = format!("{k}.webp"); std::fs::copy(tables.join("icons").join(&f), to.join("icons").join(&f)).map_err(|e| format!("{f}: {e}"))?; }

    let (mut places, mut skills, mut aside) = (vec![], Map::new(), 0f64);
    // Kinds that the map leaves switched off, talks and rumours, cannot be collected.
    points.retain(|p| known.contains(text(p, "itemId")));
    let there: BTreeSet<String> = points.iter().map(|p| text(p, "id").to_string()).collect();
    if there.len() != points.len() { return Err("an id is there twice".into()); }
    for p in &points {
        let id = text(p, "id");
        let (mut x, mut y) = metres(spot(&p["pos"]));
        let mut o = Map::new();
        let mut put = |k: &str, v: Value| { if v != Value::Null && v != "" { o.insert(k.into(), v); } };
        put("id", id.into());
        put("kind", p["itemId"].clone());
        let below = &p["indoor"];
        let area = if below.is_object() {
            // Where the floor's own sheet shows it: against that the player is placed.
            let f = floor(text(below, "f")).ok_or(format!("{id}: no floor {}", below["f"]))?;
            let at = |k: &str| below[k].as_f64().ok_or(format!("{id}: no {k}"));
            let (fx, fy) = (at("x")?, at("y")?);
            let on = ((FLOORS[f].1 + fx * PER) * CITY, (FLOORS[f].2 + fy * PER) * CITY);
            aside = aside.max(far(on, (x, y)));
            (x, y) = on;
            put("chart", CHARTS[f].0.into());
            let or: Vec<&str> = (0..FLOORS.len()).filter(|&g| g != f && FLOORS[g].1 == FLOORS[f].1 && alike(&floors[f], &floors[g], fx, fy)).map(|g| CHARTS[g].0).collect();
            if !or.is_empty() { put("or", json!(or)); }
            text(below, "s").to_string()
        } else {
            put("chart", "surface".into());
            let named = |n: &str| regions.iter().find(|r| r.1 == n);
            named(text(p, "region")).or(regions.iter().find(|r| inside(&r.2, (x, y)))).or(text(p, "name").rsplit_once('-').and_then(|n| named(n.1.trim())))
                .ok_or(format!("{id} lies in no district"))?.0.clone()
        };
        let name = regions.iter().map(|r| r.1.as_str()).chain(sewers.iter().map(|s| text(s, "name"))).filter_map(|r| text(p, "name").strip_suffix(r)?.strip_suffix('-')).min_by_key(|n| n.len()).unwrap_or(text(p, "name"));
        put("area", area.into());
        put("x", round(x).into());
        put("y", round(y).into());
        put("name", name.into());
        if let Some(z) = heights[id].as_f64() { put("z", round(z / UNITS).into()); }
        if let Some(f) = photo(id, &p["image"]) { put("photo", f.into()); }
        put("at", match (tips["places"][id].as_str(), levels[id]["l"].as_str()) {
            (Some(t), _) => t.into(),
            (None, Some(l)) if l != "unknown" => levels[id]["t"].clone(),
            (None, None) if p["itemId"] == "chest_sky" => "半空气球".into(),
            _ => Value::Null,
        });
        put("way", tips["ways"][id].clone());
        put("tip", tips["points"][id].clone());
        put("by", tips["via"][id].clone());
        let code = codes(&[text(p, "title"), text(p, "note"), text(p, "rewardNote")].join(" "));
        let skill = skill(p, &code);
        if let Some(t) = tips["types"].get(&skill) { skills.insert(skill.clone(), t.clone()); put("skill", skill.into()); }
        if !code.is_empty() { put("code", json!(code)); }
        let chests: Vec<&Value> = list(&opens, id).iter().filter(|c| c.as_str().is_some_and(|c| there.contains(c))).collect();
        if !chests.is_empty() { put("opens", json!(chests)); }
        places.push(Value::Object(o));
    }
    places.sort_by(|a, b| text(a, "id").cmp(text(b, "id")));
    let known = |key: &str| areas.iter().any(|a| places.iter().any(|p| p[key] == a["id"]));
    if !known("area") { return Err("no place in any area".into()); }

    // One line for each, so that two versions can be compared.
    let lines = |l: &[Value]| l.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",\n");
    let all = format!("{{\"charts\":[\n{}],\n\"kinds\":[\n{}],\n\"areas\":[\n{}],\n\"skills\":{},\n\"entrances\":[\n{}],\n\"places\":[\n{}]}}\n",
        lines(&charts), lines(&kinds), lines(&areas), Value::Object(skills), lines(&entrances), lines(&places));
    serde_json::from_str::<Value>(&all)?;
    std::fs::write(to.join("places.json"), &all)?;
    std::fs::write(to.join("photos.txt"), photos.iter().map(|(n, a)| format!("{n}\t{a}\n")).collect::<String>())?;
    println!("{} places, {} entrances, {} kinds, {} areas, {} photos, {} KB; a sewer's place is up to {aside:.1} m off where the city's map has it",
        places.len(), entrances.len(), kinds.len(), areas.len(), photos.len(), all.len() / 1024);
    Ok(())
}
