//! All that can be collected, as `places@1` wants it: interface/names.md shows the form.
//!
//! The points are those of Gucia Library, fetched by each player for himself. What tables/ here says beside them are facts about the
//! game, checked against several maps and worded anew; NOTICE.md names them.
use crate::{CHARTS, Chart};
use buoy::json::{self, Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Metres for a pixel of the city's map, and how many pixels high that is.
const CITY: f64 = 0.390_625;
const HIGH: f64 = 4096.0;
/// World units of the heights, in a metre.
const UNITS: f64 = 100.0;
/// Of the same kind this close to one that is added, it is that very one, drawn by the map's author meanwhile. In map pixels.
const SAME: f64 = 60.0;
/// The map leaves this kind switched off. It counts for a district like the others, but the map knows only the area of each.
const RUMOUR: &str = "explore_rumor";
/// 电胞: runs away as soon as he comes to it, and he has to catch it.
const CELL: &str = "explore_cell";
/// How the map numbers its points. It reads only files with progress that say so.
const NUMBERS: (&str, &str) = ("__idScheme", "region-blocks-v1");

/// The value that a script gives to a name.
fn assigned(script: &str, name: &str) -> Result<Value, String> {
    let after = script.split_once(name).ok_or(format!("no {name}"))?.1.trim_start().strip_prefix('=').ok_or(format!("{name}: no value"))?;
    json::Deserializer::from_str(after).into_iter().next().ok_or(format!("{name}: no value"))?.map_err(|e| format!("{name}: {e}"))
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("").trim() }
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map_or(&[], |l| l) }
fn spot(v: &Value) -> (f64, f64) { (v[1].as_f64().unwrap_or(f64::NAN), v[0].as_f64().unwrap_or(f64::NAN)) }
fn far(a: (f64, f64), b: (f64, f64)) -> f64 { buoy::far(a.0 - b.0, a.1 - b.1) }
fn metres((x, y): (f64, f64)) -> (f64, f64) { (x * CITY, (HIGH - y) * CITY) }
fn round(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

/// What the table says against the map. A line names what it corrects; where the map has changed since, the map is right.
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

fn address(path: &str) -> String {
    path.trim_start_matches("./").bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// How high each point lies: the map's routes say it beside the points they lead to.
fn heights(routes: &Value) -> HashMap<&str, f64> {
    let mut all = HashMap::new();
    for r in routes.as_object().into_iter().flatten().flat_map(|(_, r)| r.as_array().into_iter().flatten()) {
        let own = [(r["pin"].as_str(), r["z"].as_f64())];
        for (id, z) in own.into_iter().chain(list(r, "stops").iter().map(|s| (s[0].as_str(), s[1].as_f64()))) { if let (Some(id), Some(z)) = (id, z) { all.entry(id).or_insert(z); } }
    }
    all
}

pub struct Made { pub places: String, /// For the source of the photos: the name of each and its address.
    pub photos: String }

/// Of `{with keys|by touching}` the one that fits the player.
fn said(t: &str, touch: bool) -> String {
    let mut all = t.split('{');
    let mut out = all.next().unwrap_or("").to_string();
    for part in all {
        match part.split_once('|').and_then(|(keys, rest)| Some((keys, rest.split_once('}')?))).filter(|(keys, _)| !keys.contains(['"', '\n'])) {
            Some((keys, (hand, rest))) => out.extend([if touch { hand } else { keys }, rest]),
            None => out.extend(["{", part]),
        }
    }
    out
}

/// From the three scripts of the map: its points, its sewers, its routes.
pub fn make(data: &str, indoor: &str, routes: &str, touch: bool) -> Result<Made, String> {
    let table = |t: &str| json::from_str::<Value>(t).map_err(|e| e.to_string());
    let (tips, opens, levels, looks_like, own_heights) = (table(&said(include_str!("tables/tips.json"), touch))?, table(include_str!("tables/opens.json"))?, table(include_str!("tables/levels.json"))?, table(include_str!("tables/alike.json"))?, table(include_str!("tables/heights.json"))?);
    let (indoor, routes) = (assigned(indoor, "window.INDOOR")?, assigned(routes, "const SURFACE_ROUTES")?);
    let heights = heights(&routes);
    let Value::Array(mut points) = assigned(data, "const markersData")? else { return Err("markersData is no list".into()) };
    let corrections = table(include_str!("tables/corrections.json"))?;
    correct(&mut points, &corrections);
    let same: Map<String, Value> = list(&corrections, "hide").iter().filter(|h| h["same"].is_string()).map(|h| (text(h, "id").to_string(), h["same"].clone())).collect();

    // Every sewer is an area of its own.
    let regions: Vec<(String, String, Vec<(f64, f64)>)> = assigned(data, "const DEFAULT_REGIONS")?.as_array().ok_or("DEFAULT_REGIONS is no list")?.iter()
        .map(|r| (text(r, "id").to_string(), text(r, "name").to_string(), list(r, "points").iter().map(|p| metres(spot(p))).collect())).collect();
    let sewers = list(&indoor, "scenes");
    let floor = |id: &str| -> Option<&Chart> { let sheet = format!("sheets/{}.json", id.strip_prefix("floor_")?); CHARTS.iter().find(|c| c.file == sheet) };
    let mut areas: Vec<Value> = regions.iter().map(|(id, name, shape)| json!({ "id": id, "name": name, "shape": shape.iter().map(|p| json!([round(p.0), round(p.1)])).collect::<Vec<_>>() })).collect();
    let mut charts = vec![json!({ "id": "surface", "picture": "charts/surface.json" })];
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
        for f in list(s, "floors") {
            let c = floor(text(f, "id")).ok_or(format!("{name}: a floor without a sheet"))?;
            charts.push(json!({ "id": c.name, "floor": c.floor, "area": id, "picture": format!("charts/{}.json", c.name) }));
        }
        for e in list(s, "entries") {
            let ((x, y), id) = (metres(spot(&e["pos"])), text(e, "id"));
            let mut o = json!({ "id": id, "chart": "surface", "to": text(s, "id"), "x": round(x), "y": round(y), "tip": tips["entrance"] });
            if let Some(p) = photo(id, &e["img"]) { o["photo"] = p.into(); }
            if let Some(w) = tips["entrances"][id].as_str() { o["way"] = w.into(); }
            entrances.push(o);
        }
    }

    let categories = assigned(data, "const categories")?;
    let kinds: Vec<Value> = categories.as_array().ok_or("categories is no list")?.iter().flat_map(|c| list(c, "items").iter().filter(|i| i["visible"] != false || i["id"] == RUMOUR).map(move |i| {
        let mut k = json!({ "id": i["id"], "name": i["name"], "group": c["name"], "image": format!("icons/{}.webp", text(i, "id")) });
        // Plants and ores grow again.
        if c["id"] == "gather" { k["again"] = true.into(); }
        // The picture of it that goes with the others is no cut-out, so this one is our own.
        if i["id"] == RUMOUR { k["aside"] = true.into(); k["image"] = "looks/rumour.png".into(); }
        if i["id"] == CELL { k["flees"] = true.into(); }
        k
    })).collect();
    let known: BTreeSet<&str> = kinds.iter().map(|k| text(k, "id")).collect();

    let (mut places, mut skills) = (vec![], Map::new());
    // The other kinds that the map leaves switched off are tasks.
    points.retain(|p| known.contains(text(p, "itemId")));
    points.sort_by(|a, b| text(a, "id").cmp(text(b, "id")));
    let there: BTreeSet<&str> = points.iter().map(|p| text(p, "id")).collect();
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
            let c = floor(text(below, "f")).ok_or(format!("{id}: no floor {}", below["f"]))?;
            let at = |k: &str| below[k].as_f64().ok_or(format!("{id}: no {k}"));
            (x, y) = (c.x + at("x")? * c.per, c.y + at("y")? * c.per);
            put("chart", c.name.into());
            put("or", looks_like[id].clone());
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
        let rumour = p["itemId"] == RUMOUR;
        // What is written there tells him what to look for; the map's author calls those without a title so.
        let title = Some(text(p, "title")).filter(|t| rumour && !t.is_empty() && !t.starts_with("无标题"));
        put("name", title.unwrap_or(name).into());
        if rumour {
            let (a, b) = (metres(spot(&p["range"][0])), metres(spot(&p["range"][1])));
            put("within", Some(far(a, b) / 2.0).filter(|w| w.is_finite()).map_or(Value::Null, |w| w.ceil().into()));
        }
        if let Some(z) = own_heights[id].as_f64().or(heights.get(id).copied()) { put("z", round(z / UNITS).into()); }
        if let Some(f) = photo(id, &p["image"]) { put("photo", f.into()); }
        let at: Value = match (tips["places"][id].as_str(), levels[id].as_str()) {
            (Some(t), _) | (None, Some(t)) => t.into(),
            (None, None) if p["itemId"] == "chest_sky" => "半空气球".into(),
            _ => Value::Null,
        };
        // Called by its title, it has to say what it is.
        put("at", if title.is_some() { [name, at.as_str().unwrap_or("")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ").into() } else { at });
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
    if places.is_empty() { return Err("no places".into()); }
    Ok(Made {
        places: json!({ "charts": charts, "kinds": kinds, "areas": areas, "skills": skills, "entrances": entrances, "places": places, "progress": { "head": { NUMBERS.0: NUMBERS.1 }, "same": same } }).to_string(),
        photos: photos.iter().map(|(n, a)| format!("{n}\t{a}\n")).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"const categories = [{"id":"chest","name":"宝箱","items":[{"id":"chest_safe","name":"保险箱"},{"id":"talk","name":"对话","visible":false},{"id":"explore_rumor","name":"流言","visible":false},{"id":"explore_cell","name":"电胞"}]}];
const markersData = [{"id":"SF9901","itemId":"chest_safe","name":"保险箱-甲区","region":"甲区","pos":[4095,2],"title":"密码：0123","image":"./assets/图 1.webp"},
{"id":"SF9902","itemId":"chest_safe","name":"保险箱-甲区·下水道","region":"","pos":[1,1],"indoor":{"s":"tower","f":"floor_11602","x":10,"y":20}},
{"id":"T1","itemId":"talk","name":"对话","pos":[1,1]},
{"id":"RM1","itemId":"explore_rumor","name":"流言-甲区","region":"甲区","title":"招聘启事","pos":[4050,5],"range":[[4040,5],[4060,5]]},
{"id":"RM2","itemId":"explore_rumor","name":"流言-甲区","region":"甲区","title":"无标题流言 · RM2","pos":[4050,5]}];
const DEFAULT_REGIONS = [{"id":"a","name":"甲区","points":[[4096,0],[4096,9],[4000,9],[4000,0]]}];"#;
    const INDOOR: &str = r#"window.INDOOR = {"scenes":[{"id":"tower","name":"甲区·下水道","floors":[{"id":"floor_11602"}],"entries":[{"id":"E","pos":[4094,4]}]}]};"#;

    #[test]
    fn a_phone_has_no_keys() {
        assert_eq!(said(r#"{ "a": "{按 F |}打开", "b": { "c": "{左|右}键" } }"#, true), r#"{ "a": "打开", "b": { "c": "右键" } }"#);
        let tips = |touch| said(include_str!("tables/tips.json"), touch);
        let words = tips(true);
        assert!(json::from_str::<Value>(&words).is_ok() && json::from_str::<Value>(&tips(false)).is_ok());
        for key in ["左键", "右键", "鼠标", "空格", "按 F", "W/S", "P 重置", "按键", "|"] { assert!(!words.contains(key), "{key}"); }
        assert!(tips(false).contains("长按左键抓住绿球，沿槽推进金圈，别碰红球；P 重置") && !tips(false).contains('|'));
    }
    #[test]
    fn a_small_map() {
        let m = make(DATA, INDOOR, r#"const SURFACE_ROUTES = {"甲区":[{"pin":"SF9901","z":1250,"stops":[["SF9902",-300],["SF9901",7]]}]};"#, false).unwrap();
        let v: Value = json::from_str(&m.places).unwrap();
        let at = |id: &str| list(&v, "places").iter().find(|p| p["id"] == id).unwrap();
        assert_eq!((&at("SF9901")["area"], &at("SF9901")["x"], &at("SF9901")["y"], &at("SF9901")["z"], &at("SF9901")["code"][0]), (&json!("a"), &json!(0.78), &json!(0.39), &json!(12.5), &json!("0123")));
        assert_eq!((&at("SF9902")["chart"], &at("SF9902")["area"], &at("SF9902")["x"], &at("SF9902")["name"]), (&json!("tower-b2"), &json!("tower"), &json!(761.07), &json!("保险箱")));
        assert_eq!((&at("RM1")["name"], &at("RM1")["at"], &at("RM1")["within"]), (&json!("招聘启事"), &json!("流言"), &json!(4.0)));
        assert_eq!((&at("RM2")["name"], &at("RM2")["at"], &at("RM2")["within"]), (&json!("流言"), &Value::Null, &Value::Null));
        assert!(v["kinds"][1]["aside"] == true && v["kinds"][0]["aside"] == Value::Null);
        assert!(v["kinds"][2]["flees"] == true && v["kinds"][0]["flees"] == Value::Null);
        assert!(!m.places.contains("T1") && v["areas"][1]["in"] == "a" && v["charts"][1]["floor"] == "B2" && v["entrances"][0]["to"] == "tower");
        assert_eq!(v["progress"], json!({ "head": { "__idScheme": "region-blocks-v1" }, "same": { "EG0901": "EG0902", "DZ0601": "DZ0602" } }));
        assert_eq!(m.photos, "photos/SF9901.webp\tassets/%E5%9B%BE%201.webp\n");
        assert!(make("", INDOOR, "", false).is_err());
    }

    /// The real one, where it is there.
    #[test]
    fn the_whole_map() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/silver/data/map/map");
        let read = |f: &str| std::fs::read_to_string(dir.join(f));
        let (Ok(data), Ok(indoor), Ok(routes)) = (read("data.js"), read("indoor-data.js"), read("surface-routes.js")) else { return println!("no map on this PC") };
        let m = make(&data, &indoor, &routes, false).unwrap();
        let v: Value = json::from_str(&m.places).unwrap();
        let n = |k: &str| list(&v, k).len();
        assert_eq!((n("charts"), n("kinds"), n("areas"), n("entrances"), n("places")), (8, 33, 16, 12, 1588));
        if let Ok(to) = std::env::var("MADE") { std::fs::write(to, &m.places).unwrap(); std::fs::write(dir.join("../../../../runs/gucia/photos.txt"), &m.photos).unwrap(); }
    }
}
