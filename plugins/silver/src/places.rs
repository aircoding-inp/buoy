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
/// Switched off there too, and sorted by how each begins; for the player all of a category are one kind, by its id.
const TASKS: [(&str, &str); 2] = [("errand", "icons/errand_talk.webp"), ("anecdote", "icons/anecdote_talk.webp")];
/// Things that have a name of their own, as all tasks have, and all kinds that stand only at the points.
const NAMED: [&str; 2] = [RUMOUR, "collect_special"];
/// 电胞: runs away as soon as he comes to it, and he has to catch it.
const CELL: &str = "explore_cell";
/// There again each day: tooltip.gg says so on its pages of 小罐螺 and 可回收白砂, and on those that by their Japanese names are the other two.
const DAILY: [&str; 4] = ["gather_whitesand", "gather_snail", "gather_electrocore", "gather_mistletoe"];
/// What is below the street, where there is no plan: a fight in a hall, and what is in two cellars.
const BELOW: [&str; 3] = ["DZ0602", "SC0201", "RM0108"];
/// Whatever lies within so few metres is simply there.
const EXACT: f64 = 1.0;
/// How the map numbers its points. It reads only files with progress that say so.
const NUMBERS: (&str, &str) = ("__idScheme", "region-blocks-v1");

/// The value that a script gives to a name.
fn assigned(script: &str, name: &str) -> Result<Value, String> {
    let after = script.split_once(name).ok_or(format!("no {name}"))?.1.trim_start().strip_prefix('=').ok_or(format!("{name}: no value"))?;
    json::Deserializer::from_str(after).into_iter().next().ok_or(format!("{name}: no value"))?.map_err(|e| format!("{name}: {e}"))
}
/// The points stand in tables, each `[fields, columns, rows]`: field i of a row is in its column `columns[i]`, and first comes the point's number.
fn points(script: &str) -> Result<Vec<Value>, String> {
    let wrong = |e: &str| format!("const markersData: {e}");
    let after = script.split_once("const markersData").and_then(|s| s.1.split_once("})(")).ok_or(wrong("no tables"))?.1;
    let tables: Vec<(Vec<String>, Vec<usize>, Vec<Vec<Value>>)> = json::Deserializer::from_str(after).into_iter().next().ok_or(wrong("no value"))?.map_err(|e| wrong(&e.to_string()))?;
    let mut all = BTreeMap::new();
    for (fields, columns, rows) in tables {
        for mut row in rows {
            let n = row.first().and_then(Value::as_u64).ok_or(wrong("a row without a number"))?;
            let point: Map<String, Value> = fields.iter().zip(&columns).map(|(f, &c)| Some((f.clone(), row.get_mut(c)?.take()))).collect::<Option<_>>().ok_or(wrong("a row is too short"))?;
            if all.insert(n, point.into()).is_some() { return Err(wrong("a number is there twice")); }
        }
    }
    Ok(all.into_values().collect())
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("").trim() }
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().map_or(&[], |l| l) }
fn spot(v: &Value) -> (f64, f64) { (v[1].as_f64().unwrap_or(f64::NAN), v[0].as_f64().unwrap_or(f64::NAN)) }
fn far(a: (f64, f64), b: (f64, f64)) -> f64 { buoy::far(a.0 - b.0, a.1 - b.1) }
fn metres((x, y): (f64, f64)) -> (f64, f64) { (x * CITY, (HIGH - y) * CITY) }
fn round(v: f64) -> f64 { (v * 100.0).round() / 100.0 }

/// What the table says against the map. A line names what it corrects; where the map has changed since, the map is right. Where its author
/// is not sure himself nobody is led. What is taken away: for each kind and reason how many.
fn correct(points: &mut Vec<Value>, c: &Value) -> BTreeMap<(String, String), usize> {
    let mut left = BTreeMap::new();
    points.retain(|p| {
        let why = list(c, "hide").iter().find(|h| h["id"] == p["id"] && far(spot(&h["at"]), spot(&p["pos"])) <= 0.5).map(|h| text(h, "why"));
        let Some(why) = why.or((p["provisional"] == true).then_some("地图作者标为暂定")) else { return true };
        *left.entry((called(p).into(), why.into())).or_default() += 1;
        false
    });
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
        let alike: Vec<&Value> = points.iter().filter(|p| p["itemId"] == new["itemId"]).collect();
        if !alike.is_empty() && !alike.iter().any(|p| far(spot(&p["pos"]), spot(&new["pos"])) <= SAME) { points.push(new.clone()); }
    }
    left
}
/// The first part of a point's name is that of its kind, the last the district.
fn called(p: &Value) -> &str { let n = text(p, "name"); n.split_once(['-', '·']).map_or(n, |n| n.0) }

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
    pub photos: String, /// What is not on the list, a line for the log each.
    pub left: Vec<String> }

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

/// Which of the three scripts breaks off or lacks what is read of it.
pub fn broken(data: &str, indoor: &str, routes: &str) -> [bool; 3] {
    let lacks = |script: &str, names: &[&str]| names.iter().any(|n| assigned(script, n).is_err());
    [points(data).is_err() || lacks(data, &["const DEFAULT_REGIONS", "const categories"]), lacks(indoor, &["window.INDOOR"]), lacks(routes, &["const SURFACE_ROUTES"])]
}

/// From the three scripts of the map: its points, its sewers, its routes.
pub fn make(data: &str, indoor: &str, routes: &str, touch: bool) -> Result<Made, String> {
    let table = |t: &str| json::from_str::<Value>(t).map_err(|e| e.to_string());
    let (buildings, tips, opens, looks_like, own_heights) = (table(include_str!("tables/buildings.json"))?, table(&said(include_str!("tables/tips.json"), touch))?, table(include_str!("tables/opens.json"))?, table(include_str!("tables/alike.json"))?, table(include_str!("tables/heights.json"))?);
    let (indoor, routes) = (assigned(indoor, "window.INDOOR")?, assigned(routes, "const SURFACE_ROUTES")?);
    let heights = heights(&routes);
    let mut points = points(data)?;
    let corrections = table(include_str!("tables/corrections.json"))?;
    let mut left = correct(&mut points, &corrections);

    // Every sewer is an area of its own.
    let regions: Vec<(String, String, Vec<(f64, f64)>)> = assigned(data, "const DEFAULT_REGIONS")?.as_array().ok_or("DEFAULT_REGIONS is no list")?.iter()
        .map(|r| (text(r, "id").to_string(), text(r, "name").to_string(), list(r, "points").iter().map(|p| metres(spot(p))).collect())).collect();
    let sewers = list(&indoor, "scenes");
    let floor = |id: &str| -> Option<&Chart> { let sheet = format!("sheets/{}.json", id.strip_prefix("floor_")?); CHARTS.iter().find(|c| c.file == sheet) };
    let mut areas: Vec<Value> = regions.iter().map(|(id, name, shape)| json!({ "id": id, "name": name, "shape": shape.iter().map(|p| json!([round(p.0), round(p.1)])).collect::<Vec<_>>() })).collect();
    // A building has no plan and no edge: what is in it lies on the city's map, and says so by its area.
    let mut rooms = HashMap::new();
    for b in buildings.as_array().into_iter().flatten() {
        let Some(above) = regions.iter().find(|r| r.1 == text(b, "in")) else { continue };
        areas.push(json!({ "id": b["id"], "name": b["name"], "in": above.0 }));
        for id in list(b, "places").iter().filter_map(Value::as_str) { rooms.insert(id, text(b, "id")); }
    }
    let mut charts = vec![json!({ "id": "surface", "picture": "charts/surface.json" })];
    let (mut entrances, mut lamps, mut links, mut photos) = (vec![], vec![], vec![], BTreeMap::new());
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
            // Said twice: as it was before 0.3.14, for programs and plugins that know no lamps.
            lamps.push(json!({ "id": id, "chart": "surface", "x": o["x"], "y": o["y"], "sign": "door", "words": o["way"].as_str().unwrap_or(""), "tip": o["tip"], "photo": o["photo"].as_str().unwrap_or("") }));
            links.push(json!({ "from": id, "to": o["to"], "how": "door" }));
            entrances.push(o);
        }
    }

    let categories = assigned(data, "const categories")?;
    let (mut kinds, mut known, mut fresh) = (vec![], BTreeSet::new(), BTreeSet::new());
    for c in categories.as_array().ok_or("categories is no list")? {
        if let Some((id, image)) = TASKS.iter().find(|t| c["id"] == t.0) {
            for p in points.iter_mut().filter(|p| p["categoryId"] == *id) { p["itemId"] = (*id).into(); }
            known.insert(id.to_string());
            kinds.push(json!({ "id": id, "name": c["name"], "group": "任务", "image": image, "aside": true }));
            continue;
        }
        let mut all: Vec<(String, String)> = list(c, "items").iter().map(|i| (text(i, "id").to_string(), text(i, "name").to_string())).collect();
        // Another script of the page adds kinds that only their points name.
        for p in points.iter().filter(|p| p["categoryId"] == c["id"]) {
            let id = text(p, "itemId");
            if !all.iter().any(|k| k.0 == id) { fresh.insert(id.to_string()); all.push((id.into(), called(p).into())); }
        }
        for (id, name) in all {
            let mut k = json!({ "id": id, "name": name, "group": c["name"], "image": format!("icons/{id}.webp") });
            // Plants and ores grow again.
            if c["id"] == "gather" { k["again"] = true.into(); }
            if DAILY.contains(&&*id) { k["every"] = "day".into(); }
            // The picture of it that goes with the others is no cut-out, so this one is our own.
            if id == RUMOUR { k["aside"] = true.into(); k["image"] = "looks/rumour.png".into(); }
            if id == CELL { k["flees"] = true.into(); }
            known.insert(id);
            kinds.push(k);
        }
    }

    for p in &points {
        let id = text(p, "itemId");
        if !id.is_empty() && known.insert(id.to_string()) {
            fresh.insert(id.to_string());
            kinds.push(json!({ "id": id, "name": called(p), "group": "其他", "image": format!("icons/{id}.webp") }));
        }
    }

    let (mut places, mut skills) = (vec![], Map::new());
    points.retain(|p| known.contains(text(p, "itemId")) || { *left.entry((called(p).into(), "地图没说它属于哪一类".into())).or_default() += 1; false });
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
        let room = rooms.get(id);
        let area = room.map_or(area, |r| r.to_string());
        let name = regions.iter().map(|r| r.1.as_str()).chain(sewers.iter().map(|s| text(s, "name"))).filter_map(|r| text(p, "name").strip_suffix(r)?.strip_suffix('-')).min_by_key(|n| n.len()).unwrap_or(text(p, "name"));
        put("area", area.into());
        put("x", round(x).into());
        put("y", round(y).into());
        let kind = text(p, "itemId");
        // What is written there tells him what to look for; the map's author calls those without a title so.
        let named = NAMED.contains(&kind) || TASKS.iter().any(|t| t.0 == kind) || fresh.contains(kind);
        let title = Some(text(p, "title")).filter(|t| named && !t.is_empty() && !t.starts_with("无标题"));
        put("name", title.unwrap_or(name).into());
        // Some give a circle, others two ends of a line across.
        let wide = p["catalog"]["radius"].as_f64().map(|r| r * CITY).or_else(|| p["range"].is_array().then(|| far(metres(spot(&p["range"][0])), metres(spot(&p["range"][1]))) / 2.0));
        put("within", wide.filter(|w| *w > EXACT).map_or(Value::Null, |w| w.ceil().into()));
        if let Some(z) = own_heights[id].as_f64().or(heights.get(id).copied()) { put("z", round(z / UNITS).into()); }
        if let Some(f) = photo(id, &p["image"]) { put("photo", f.into()); }
        // Of a cellar the map has only the ground above it.
        if BELOW.contains(&id) { put("lies", "below".into()); }
        let at = if kind == "chest_sky" { "半空气球" } else { "" };
        // Called by its title, it has to say what it is.
        put("at", if title.is_some() { [name, at].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ").into() } else { at.into() });
        put("way", tips["ways"][id].clone());
        put("tip", tips["points"][id].clone());
        put("by", tips["via"][id].clone());
        if let Some(e) = tips["via"][id].as_str() { links.push(json!({ "from": e, "to": id, "how": "door" })); }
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
        places: json!({ "map": { "name": "Gucia Library", "by": "Mercynuonuo", "home": "https://github.com/Mercynuonuo/gucia-library-map" }, "charts": charts, "kinds": kinds, "areas": areas, "skills": skills, "entrances": entrances, "lamps": lamps, "links": links, "places": places, "progress": { "head": { NUMBERS.0: NUMBERS.1 }, "same": corrections["same"] } }).to_string(),
        left: left.iter().map(|((kind, why), n)| format!("not on the map: {kind}, {n}: {why}")).collect(),
        photos: photos.iter().map(|(n, a)| format!("{n}\t{a}\n")).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"const categories = [{"id":"chest","name":"宝箱","items":[{"id":"chest_safe","name":"保险箱"},{"id":"explore_rumor","name":"流言","visible":false},{"id":"explore_cell","name":"电胞"}]},{"id":"gather","name":"采集物","items":[{"id":"gather_snail","name":"小罐螺"},{"id":"gather_new","name":"新的"}]},{"id":"errand","name":"差事","items":[{"id":"errand_talk","name":"对话","visible":false}]}];
const markersData = ((tables) => { const points = []; return points; })([
[["id","categoryId","itemId","name","region","pos","title","image","indoor","range","provisional","catalog"],[1,2,3,4,5,6,7,8,9,10,11,12],[
[5,"SF9901","chest","chest_safe","保险箱-甲区","甲区",[4095,2],"密码：0123","./assets/图 1.webp",null,null,null,null],
[0,"SF9902","chest","chest_safe","保险箱-甲区·下水道","",[1,1],"",null,{"s":"tower","f":"floor_11602","x":10,"y":20},null,null,null],
[1,"T1","errand","errand_talk","对话-甲区","甲区",[4050,5],"怪事",null,null,null,null,null],
[2,"RM1","chest","explore_rumor","流言-甲区","甲区",[4050,5],"招聘启事",null,null,[[4040,5],[4060,5]],null,null],
[3,"RM2","chest","explore_rumor","流言-甲区","甲区",[4050,5],"无标题流言 · RM2",null,null,null,null,null],
[4,"X1","chest","chest_safe","保险箱-甲区","甲区",[4050,5],"",null,null,null,true,null]]],
[["id","name","pos","categoryId","itemId","region","catalog"],[2,1,3,4,5,6,7],[
[6,"藏书-甲区","BK1",[4050,5],"chest","book","甲区",{"radius":10}],
[7,"怪物-甲区","N1",[4050,5],"none","beast","甲区",null],
[8,"路人-甲区","N2",[4050,5],"none","","甲区",null]]]]);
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
        let kind = |id: &str| list(&v, "kinds").iter().find(|k| k["id"] == id).unwrap();
        assert!(kind("explore_rumor")["aside"] == true && kind("errand")["aside"] == true && kind("chest_safe")["aside"] == Value::Null);
        assert!(kind("explore_cell")["flees"] == true && kind("chest_safe")["flees"] == Value::Null);
        assert_eq!((&kind("gather_snail")["every"], &kind("gather_new")["again"], &kind("gather_new")["every"]), (&json!("day"), &json!(true), &Value::Null), "when a new one grows again nobody has said");
        assert_eq!((&at("T1")["kind"], &at("T1")["name"], &at("T1")["at"]), (&json!("errand"), &json!("怪事"), &json!("对话")));
        assert_eq!((&kind("book")["name"], &kind("book")["group"], &at("BK1")["within"]), (&json!("藏书"), &json!("宝箱"), &json!(4.0)));
        assert_eq!((&kind("beast")["name"], &kind("beast")["group"], list(&v, "kinds").len()), (&json!("怪物"), &json!("其他"), 8), "what nobody has heard of is there under its own name");
        assert_eq!(m.left, ["not on the map: 保险箱, 1: 地图作者标为暂定", "not on the map: 路人, 1: 地图没说它属于哪一类"]);
        assert!(v["charts"][1]["floor"] == "B2" && v["entrances"][0]["to"] == "tower" && list(&v, "areas").iter().any(|a| a["id"] == "tower" && a["in"] == "a"));
        assert_eq!(v["progress"]["head"], json!({ "__idScheme": "region-blocks-v1" }));
        assert_eq!(m.photos, "photos/SF9901.webp\tassets/%E5%9B%BE%201.webp\n");
        assert!(make("", INDOOR, "", false).is_err());
        assert_eq!((broken(DATA, INDOOR, "const SURFACE_ROUTES = {};"), broken(&DATA[..DATA.len() - 9], INDOOR, "")), ([false; 3], [true, false, true]));
    }

    /// The real one, where it is there.
    #[test]
    fn the_whole_map() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/silver/data-1.0.3/map/map");
        let read = |f: &str| std::fs::read_to_string(dir.join(f));
        let (Ok(data), Ok(indoor), Ok(routes)) = (read("data.js"), read("indoor-data.js"), read("surface-routes.js")) else { return println!("no map on this PC") };
        let m = make(&data, &indoor, &routes, false).unwrap();
        let v: Value = json::from_str(&m.places).unwrap();
        let n = |k: &str| list(&v, k).len();
        assert_eq!((n("charts"), n("kinds"), n("areas"), n("entrances"), n("lamps"), n("places")), (8, 38, 16 + 9, 12, 12, 1562));
        assert_eq!(list(&v, "kinds").iter().filter(|k| k["every"] == "day").count(), DAILY.len());
        assert_eq!(n("links"), 12 + list(&v, "places").iter().filter(|p| p["by"].is_string()).count());

        let of = |key: &str, is: &str| list(&v, "places").iter().filter(|p| p[key] == is).count();
        assert_eq!(["gather_snail", "gather_mistletoe", "collect_special", "catalog_book", "catalog_story", "errand", "anecdote"].map(|k| of("kind", k)), [77, 89, 5, 7, 9, 22, 17]);
        assert_eq!(["tower-b1", "tower-b2", "tower-b3", "tower-b4"].map(|c| of("chart", c)), [35, 9, 1, 37]);
        let stacks: Vec<(&str, &str)> = list(&v, "charts")[1..].iter().map(|c| (text(c, "area"), text(c, "floor"))).collect();
        assert_eq!(stacks.iter().map(|s| s.0).collect::<BTreeSet<_>>().len(), 4);
        assert_eq!(stacks.iter().filter(|s| s.0 == "current_indoor_116").map(|s| s.1).collect::<Vec<_>>(), ["B1", "B2", "B3", "B4"]);

        // Nothing of the source is lost without a word: what is there, what is left out, and the one that is ours.
        let source: Vec<Value> = points(&data).unwrap();
        let left: usize = m.left.iter().map(|l| l.split(", ").nth(1).and_then(|n| n.split(':').next()?.parse::<usize>().ok()).unwrap()).sum();
        assert_eq!((source.len(), left, n("places")), (1568, 7, source.len() - left + 1));

        // Every id that a table names is one of the map; an old one leads to one that is there.
        let there: BTreeSet<&str> = list(&v, "places").iter().map(|p| text(p, "id")).collect();
        let table = |t: &str| json::from_str::<Value>(t).unwrap();
        let (tips, buildings) = (table(include_str!("tables/tips.json")), table(include_str!("tables/buildings.json")));
        let (inside, opens) = (table(include_str!("tables/inside.json")), table(include_str!("tables/opens.json")));
        for t in [&tips["ways"], &tips["points"], &tips["via"], &opens] { for id in t.as_object().unwrap().keys() { assert!(there.contains(&id[..]), "{id}"); } }
        for t in std::iter::once(&inside).chain(buildings.as_array().unwrap().iter().map(|b| &b["places"])) { for id in t.as_array().unwrap() { assert!(there.contains(id.as_str().unwrap()), "{id}"); } }
        for (old, new) in v["progress"]["same"].as_object().unwrap() { assert!(!there.contains(&old[..]) && there.contains(new.as_str().unwrap()), "{old}"); }
        assert_eq!(v["progress"]["same"]["XPG0403"], "PG0403");

        // Of each kind the plugin has or fetches the picture.
        let icons = include_str!("../icons.txt");
        for k in list(&v, "kinds") { let i = text(k, "image"); assert!(i.starts_with("looks/") || icons.contains(&format!("{i}\t")), "{i}"); }
        if let Ok(to) = std::env::var("MADE") { std::fs::write(&to, &m.places).unwrap(); std::fs::write(to + ".photos", &m.photos).unwrap(); }
    }
}
