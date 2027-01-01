//! What the makers' own map (https://16.163.com/map/) has of the grounds that 17173 does not have. Its places lie in the frame of its pictures, so
//! nothing is fitted. If its answers are missing, those grounds are there without places, and nothing else changes.
use crate::{Map, Spot, TILE, data, kinds, notes, world};
use minimap::buoy::far;
use minimap::map::{Lies, Place, Places};
use serde::Deserialize;

/// The number of a ground there, and ours.
pub const GROUNDS: [(u32, &str); 4] = [(7, "qingzhou"), (8, "jiangnan"), (9, "weiyang"), (10, "yaotai")];
/// The number behind each of its places says which one it is, on all of its maps together. Those of 17173 are numbers too.
const ID: &str = "o";
/// Its kinds have another number on every map, and the names that ours have, but for these.
const CALLED: [(&str, &str); 3] = [("宝箱收集（地上）", kinds::CHEST), ("宝箱收集（地下）", kinds::CAVE), ("蹊跷采集", kinds::ODDITY)];
/// The page sorts these four labels of 江南 under 姑苏泽 and all others under 杭州.
const PARTS: (&str, std::ops::RangeInclusive<u64>, &str, &str) = ("jiangnan", 148..=151, "姑苏泽", "杭州");
/// Written both ways there.
const WRITTEN: (&str, &str) = ("黄梁乡", "黄粱乡");

#[derive(Deserialize)]
struct Lists { categories: Vec<Group> }
#[derive(Deserialize)]
struct Group { #[serde(rename = "childCategories")] kinds: Vec<Kind> }
#[derive(Deserialize)]
struct Kind { name: String, #[serde(rename = "pointList", default)] points: Vec<Point> }
#[derive(Deserialize)]
struct Point { id: u64, #[serde(default)] name: Option<String>, #[serde(default)] description: Option<String>, longitude: String, latitude: String }
#[derive(Deserialize)]
struct Worlds { maps: Vec<World> }
#[derive(Deserialize)]
struct World { id: u32, #[serde(default)] regions: Vec<Label> }
#[derive(Deserialize)]
struct Label { id: u64, name: String, longitude: String, latitude: String }

/// Its degrees are written as octal numbers, 100000 to one.
fn degrees(t: &str) -> Option<f64> { Some(i64::from_str_radix(t.split('.').next()?, 8).ok()? as f64 / 1e5) }
/// Metres on this ground, if it lies there.
fn at(map: &Map, longitude: &str, latitude: &str) -> Option<(f64, f64)> {
    let ((x, y), first) = (world(degrees(longitude)?, degrees(latitude)?), map.first as f64 * TILE);
    let ground = 0.0..map.across as f64 * TILE;
    (ground.contains(&(x - first)) && ground.contains(&(y - first))).then(|| ((x - first) * map.metres(), (y - first) * map.metres()))
}

/// Puts the places of this ground, `of` there, into `all`, which knows the kinds of `kinds::KINDS` already. Of them those that the minimap has a sign for.
pub fn read(map: &Map, of: u32, points: Vec<u8>, regions: Vec<u8>, all: &mut Places) -> Result<Vec<Spot>, String> {
    let groups = data::<Lists>(&format!("official-{of}.json"), points)?.categories;
    let labels: Vec<(Label, f64, f64)> = match data::<Worlds>("official-regions.json", regions) {
        Ok(w) => w.maps.into_iter().filter(|m| m.id == of).flat_map(|m| m.regions).filter_map(|l| { let (x, y) = at(map, &l.longitude, &l.latitude)?; Some((l, x, y)) }).collect(),
        Err(e) => { all.left(&format!("the regions of {}", map.name), 1, &e); vec![] }
    };
    let mut spots = vec![];
    for k in groups.into_iter().flat_map(|g| g.kinds).filter(|k| !k.points.is_empty()) {
        if let Some(why) = kinds::left(&k.name) { all.left(&k.name, k.points.len(), why); continue }
        // One that is new there comes under its own name.
        let known = CALLED.iter().find(|c| c.0 == k.name).map(|c| c.1).or_else(|| kinds::KINDS.iter().find(|o| o.name == k.name).map(|o| o.id));
        let kind = known.map_or_else(|| { let id = format!("other-{}", k.name); all.kind(&id, &k.name, "其他", "", false); all.aside(&id); id }, String::from);
        for p in &k.points {
            let Some((x, y)) = at(map, &p.longitude, &p.latitude) else { all.left(&k.name, 1, "lies on no map"); continue };
            let label = labels.iter().min_by(|a, b| far(a.1 - x, a.2 - y).total_cmp(&far(b.1 - x, b.2 - y))).map(|l| &l.0);
            let area = label.map_or_else(|| map.id.to_string(), |l| area(map, l, all));
            let region = label.map_or("", |l| &l.name);
            let (title, said) = (p.name.as_deref().unwrap_or(""), p.description.as_deref().unwrap_or(""));
            let (name, spot) = words(title, &kind, &k.name, map.name, region);
            let id = format!("{ID}{}", p.id);
            let lies = (kind == kinds::CAVE).then_some(Lies::Below);
            if !all.place(Place { id: &id, kind: &kind, name: &name, area: &area, chart: map.id, x, y, lies, at: &spot.join(" · "), tip: &notes::tip(title, said, &[region, map.name]), ..Place::default() }) { all.left(&k.name, 1, "twice there"); continue }
            if kind == kinds::ODDITY { spots.push(Spot { id, chart: map.id.into(), x, y }); }
        }
    }
    Ok(spots)
}
/// The region of this label, in the part of the ground it belongs to.
fn area(map: &Map, l: &Label, all: &mut Places) -> String {
    let id = format!("{}/{}", map.id, l.name);
    let (ground, some, part, rest) = PARTS;
    if ground == map.id {
        let part = if some.contains(&l.id) { part } else { rest };
        let within = format!("{}/{part}", map.id);
        all.area_in(&within, part, map.id);
        all.area_in(&id, &l.name, &within);
    } else { all.area_in(&id, &l.name, map.id); }
    id
}

/// What it is called, if it has a name of its own, and where it is. There both stand in one line with strokes between, and with numbers that mean nothing
/// here; in 江南 the oddities say first where they are, elsewhere what they are.
fn words(title: &str, kind: &str, called: &str, map: &str, region: &str) -> (String, Vec<String>) {
    let (mut parts, mut when, mut plain): (Vec<String>, &str, bool) = (vec![], "", false);
    for p in title.split('-') {
        let mut p = p.trim();
        for (end, says) in [("白天", "白天"), ("夜晚", "夜里"), ("昼", "白天")] { if let Some(rest) = p.strip_suffix(end) { (p, when) = (rest.trim_end(), says); } }
        // "3号", "12", "荷塘2": which one of several.
        let digit = |c: char| c.is_ascii_digit();
        let p = p.strip_suffix('号').filter(|r| r.ends_with(digit)).unwrap_or(p).trim_end_matches(digit).replace(WRITTEN.0, WRITTEN.1);
        // "猫戏·某某", "不平事（某某）", "江南宝箱": the kind before what is said of it.
        let own = [called, "猫猫", "宝箱采集"].iter().find_map(|k| p.strip_prefix(k)).or_else(|| p.strip_prefix(map).filter(|r| *r == "宝箱").map(|_| ""));
        match own {
            None => if !p.is_empty() { parts.push(p) },
            Some(rest) => { plain = !rest.starts_with('·'); let rest = rest.trim_matches(['·', '（', '）', ' ']); if !rest.is_empty() { parts.push(rest.into()) } }
        }
    }
    let first = match kind {
        // A chest is a chest, and a camp has only a place.
        kinds::CHEST | kinds::CAVE | "camp" => None,
        kinds::ODDITY if map == "江南" => (parts.len() > 1).then_some(1),
        _ => (!plain && !parts.is_empty()).then_some(0),
    };
    let name = first.map_or_else(String::new, |i| parts.remove(i));
    parts.retain(|p| p != region && !map.contains(p.as_str()));
    if !when.is_empty() { parts.push(when.into()); }
    (name, parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PER;
    use minimap::buoy::json::{self, Value};

    static GROUND: Map = Map { id: "jiangnan", name: "江南", folder: "x", first: 4032, across: 64, zoom: 9, wide: Some(256) };
    const REGIONS: &str = r#"{"code":200,"msg":"","data":{"maps":[{"id":7,"regions":[{"id":1,"name":"别处","longitude":"0","latitude":"0"}]},
        {"id":8,"regions":[{"id":3,"name":"东村","longitude":"-207430","latitude":"207430"},{"id":150,"name":"西村","longitude":"-616430.0","latitude":"207430.0"}]}]}}"#;
    fn points(kinds: &str) -> Vec<u8> { format!(r#"{{"code":200,"msg":"","data":{{"categories":[{{"name":"","childCategories":[{kinds}]}}]}}}}"#).into() }
    fn known() -> Places { let mut all = Places::default(); all.area(GROUND.id, GROUND.name); for k in kinds::KINDS { all.kind(k.id, k.name, k.group, "", false); } all }

    #[test]
    fn each_place_comes_once_with_its_kind_region_and_metres() {
        let answer = points(r#"{"id":1,"name":"宝箱收集（地上）","pointList":[{"id":5,"name":"江南宝箱","description":"","longitude":"-207430","latitude":"207400"},{"id":6,"name":"江南宝箱","description":null,"longitude":"-207430","latitude":"207400"}]},
            {"id":2,"name":"蹊跷采集","pointList":[{"id":7,"name":"西村-纸鸢2-1昼","longitude":"-616000","latitude":"207430"}]},{"id":3,"name":"新花样","pointList":[{"id":8,"name":"新花样","longitude":"-616000","latitude":"207430"}]},
            {"id":4,"name":"万事知","pointList":[{"id":9,"longitude":"-616000","latitude":"207430"}]},{"id":5,"name":"见闻","pointList":[{"id":10,"longitude":"-616000","latitude":"-207430"}]},
            {"id":6,"name":"宝箱收集（地下）","pointList":[{"id":11,"name":"江南宝箱","longitude":"-207430","latitude":"207400"},{"id":11,"name":"江南宝箱","longitude":"-207430","latitude":"207400"}]}"#);
        let mut all = known();
        let spots = read(&GROUND, 8, answer, REGIONS.into(), &mut all).unwrap();
        let made = all.made(vec![]);
        let v: Value = json::from_str(&made.places).unwrap();
        let of = |i: usize, key: &str| v["places"][i][key].as_str().unwrap_or("").to_string();
        assert_eq!(v["places"].as_array().unwrap().len(), 5, "two chests on one spot are two; a step of a task and what lies off the map are none");
        assert_eq!((of(0, "id"), of(0, "kind"), of(0, "area"), of(0, "name"), of(0, "at")), ("o5".into(), "chest".into(), "jiangnan/东村".into(), String::new(), String::new()));
        assert_eq!((of(2, "area"), of(2, "name"), of(2, "at")), ("jiangnan/西村".into(), "纸鸢".into(), "白天".into()));
        assert_eq!((of(4, "kind"), of(4, "lies"), of(0, "lies")), (kinds::CAVE.into(), "below".into(), String::new()));
        assert_eq!((spots.len(), spots[0].id.as_str()), (1, "o7"));
        assert_eq!(made.left, ["not on the map: 万事知, 1: a step of a task", "not on the map: 宝箱收集（地下）, 1: twice there", "not on the map: 见闻, 1: lies on no map"]);
        assert!(v["kinds"].as_array().unwrap().iter().any(|k| k["name"] == "新花样" && k["group"] == "其他" && k["aside"] == true));
        let within = |id: &str| v["areas"].as_array().unwrap().iter().find(|a| a["id"] == id).unwrap()["in"].clone();
        assert_eq!((within("jiangnan/东村"), within("jiangnan/西村"), within("jiangnan/杭州")), ("jiangnan/杭州".into(), "jiangnan/姑苏泽".into(), "jiangnan".into()));
    }
    #[test]
    fn its_numbers_are_octal_and_begin_at_the_first_tile() {
        assert_eq!((degrees("-10"), degrees("17.0"), degrees("9"), degrees("")), (Some(-8e-5), Some(15e-5), None, None));
        // The ground goes from 2.8125 degrees west to the meridian, and from as far north to the equator. 140625 is 422521 in octal.
        let (side, (x, y)) = (64.0 * TILE * PER / 16.0, at(&GROUND, "-422521", "422521").unwrap());
        assert!((x - side / 2.0).abs() < 1e-6 && (y - side / 2.0).abs() < side / 1000.0, "{x} {y}");
        assert_eq!((at(&GROUND, "-1100000", "1"), at(&GROUND, "-1", "-1")), (None, None));
    }
    #[test]
    fn a_line_there_is_a_name_and_a_place() {
        for (title, kind, called, map, region, name, spot) in [
            ("宝箱采集", "chest", "宝箱收集（地上）", "青州", "东村", "", ""), ("青州宝箱", "chest", "宝箱收集（地上）", "青州", "东村", "", ""), ("某事-山上-白天", "chest", "宝箱收集（地上）", "江南", "", "", "某事 · 山上 · 白天"),
            ("蹊跷采集", "oddity", "蹊跷采集", "江南", "", "", ""), ("东村3号-白天", "oddity", "蹊跷采集", "江南", "东村", "", "白天"), ("长廊-8-昼-2", "oddity", "蹊跷采集", "江南", "东村", "", "长廊 · 白天"),
            ("纸鸢-码头-右侧", "oddity", "蹊跷采集", "未央城", "", "纸鸢", "码头 · 右侧"), ("纸鸢-楼2-3F楼梯", "oddity", "蹊跷采集", "未央城", "", "纸鸢", "楼 · 3F楼梯"), ("猫戏-三层", "cat-play", "猫戏", "未央城", "", "", "三层"), ("猫猫·某某", "cat-play", "猫戏", "青州", "", "某某", ""),
            ("不平事（非战斗）", "injustice", "不平事", "青州", "", "", "非战斗"), ("某事·二", "injustice", "不平事", "江南", "", "某事·二", ""), ("黄梁乡", "camp", "营地", "江南", "黄粱乡", "", ""), ("东岸·渡口", "waypoint", "传送点", "江南", "", "东岸·渡口", ""),
        ] { assert_eq!(words(title, kind, called, map, region), (name.to_string(), spot.split(" · ").filter(|s| !s.is_empty()).map(String::from).collect()), "{title}"); }
    }
    #[test]
    fn an_answer_that_is_none_leaves_the_ground_empty() {
        let mut all = known();
        // What it says when its number does not hold; the host does not even keep that.
        let e = read(&GROUND, 8, r#"{"msg":"服务器升级中","code":600}"#.into(), REGIONS.into(), &mut all).err().unwrap();
        assert!(e.contains("600") && e.contains("服务器升级中"), "{e}");
        assert!(read(&GROUND, 8, b"<html>".to_vec(), vec![], &mut all).is_err());
        // Without regions they are of the ground as a whole.
        read(&GROUND, 8, points(r#"{"id":1,"name":"见闻","pointList":[{"id":5,"longitude":"-207430","latitude":"207400"}]}"#), vec![], &mut all).unwrap();
        assert!(all.made(vec![]).places.contains(r#""area":"jiangnan","chart":"jiangnan""#));
    }
    #[test]
    fn every_kind_and_ground_of_it_is_one_of_ours() {
        for (_, id) in CALLED { assert!(kinds::KINDS.iter().any(|k| k.id == id), "{id}"); }
        for name in ["见闻", "前尘旧物", "妙妙喵", "曲径寻幽", "天地万籁", "野祀游火", "营地", "野外首领", "不平事", "奇遇", "武学", "心法", "奇术", "悬壶治疗", "猫戏", "传送点"] { assert!(kinds::KINDS.iter().any(|k| k.name == name), "{name}"); }
        for (of, id) in GROUNDS {
            assert!(crate::MAPS.iter().any(|m| m.id == id), "{id}");
            assert!(include_str!("../official.txt").contains(&format!("official-{of}.json\tcategory/points?mapId={of}\n")), "{of}");
        }
    }
}
