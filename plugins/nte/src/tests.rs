//! What comes out of the files as a player's PC fetches them; they are not in this repository.
use super::*;
use minimap::Game;
use minimap::buoy::json::Value;
use std::collections::BTreeMap;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/异环/data/files/");
fn made(but: &str) -> Option<(Made, Value)> {
    if !std::path::Path::new(FILES).is_dir() { return None }
    let m = Nte::default().read(&|f| if f == but { Err("not there yet".into()) } else { std::fs::read(format!("{FILES}{f}")).map_err(|e| e.to_string()) }, &Settings(vec![])).unwrap();
    let v = json::from_str(&m.places).unwrap();
    Some((m, v))
}
fn list<'a>(v: &'a Value, of: &str) -> &'a [Value] { v[of].as_array().unwrap() }
fn t<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }
fn count<'a>(of: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> { of.fold(BTreeMap::new(), |mut n, k| { *n.entry(k).or_default() += 1; n }) }
/// Lies on the city's own ground.
fn city(p: &&Value) -> bool { p["chart"] == WORLD }

#[test]
fn the_city_has_all_that_the_source_has() {
    let Some((m, v)) = made("") else { return };
    let places: Vec<&Value> = list(&v, "places").iter().filter(city).collect();
    let crystals = kinds::crystals().count();
    assert_eq!((places.len(), crystals), (2860 + 29, 29));
    let kinds: BTreeMap<&str, &Value> = list(&v, "kinds").iter().map(|k| (t(k, "id"), k)).collect();
    let of = |id: &str| places.iter().filter(|p| p["kind"] == id).count();
    assert_eq!((of("hunt"), of("rounds"), of("travel")), (7, 4, 2));
    let counts = places.iter().filter(|p| { let k = kinds[t(p, "kind")]; k["again"] != true && k["aside"] != true });
    let by = count(counts.map(|p| t(p, "area")));
    assert_eq!((by.values().sum::<usize>(), by), (779, BTreeMap::from([("001", 153), ("002", 64), ("003", 150), ("004", 132), ("005", 149), ("006", 98), ("009", 33)])));
    if !warren::OPEN { assert!(m.charts.len() == 1 && m.more.is_empty()); return }
    // As long as nothing else is there he plays on as before.
    let (early, w) = made(warren::FILE.0).unwrap();
    assert_eq!((early.charts.len(), list(&w, "places").len(), &early.more, &m.more), (1, 2889, &m.more, &vec![(warren::FILE.0.to_string(), warren::FILE.1.to_string())]));
}

#[test]
fn a_district_is_the_same_by_its_name_and_by_its_edge() {
    let Some((_, v)) = made("") else { return };
    let (mut named, mut off) = (0, vec![]);
    let edges = areas::Edges::read();
    for p in list(&v, "places").iter().filter(city) {
        let (id, area) = (t(p, "id"), t(p, "area"));
        if id.contains("_E06_") && !id.starts_with("crystal-") { named += 1; assert!(area == "006", "{id} {area}"); }
        if edges.at(p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap()) != Some(area) { off.push(id); }
    }
    off.sort();
    // Two far isles, where no edge is drawn, and one task that the source gives to the district on the other side of the street.
    assert_eq!((named, off), (177, vec!["HTTargetPoint_PropBox_Item_E06_066_1_5_MainStory", "HTTargetPoint_PropBox_Item_E06_067_1_5_MainStory", "HTTargetPoint_PropBox_Item_E06_068_1_5_MainStory", "HTTargetPoint_PropBox_Item_E06_069_1_5_MainStory", "MapTransfer_00001", "S110701", "WQ100401"]));
    assert!(list(&v, "areas").iter().filter(|a| t(a, "id").starts_with('0')).all(|a| a["chart"] == WORLD && list(a, "shape").len() > 3));
}

#[test]
fn what_lies_below_ground_says_so() {
    let Some((_, v)) = made("") else { return };
    let mut low: Vec<(&str, String)> = list(&v, "places").iter().filter(city).filter(|p| p["lies"] == "below" || p["lies"].as_f64().is_some_and(|l| l < 0.0)).map(|p| (t(p, "id"), p["lies"].to_string())).collect();
    low.sort();
    let main = |n: u32| format!("HTTargetPoint_PropBox_Item_E06_{n:03}_1_5_MainStory");
    let of: Vec<String> = (66..70).map(main).chain(["S110831", "Vision_Mammon", "Vision_OceanChase", "WP_00509"].map(String::from)).collect();
    assert_eq!(low.iter().map(|l| l.0).collect::<Vec<_>>(), of);
    assert_eq!(low.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["\"below\"", "\"below\"", "\"below\"", "\"below\"", "\"below\"", "-52.0", "\"below\"", "\"below\""]);
    assert!(list(&v, "places").iter().all(|p| !t(p, "at").contains('米')), "a height is said once");
}

#[test]
fn warren_has_its_six_maps() {
    if !warren::OPEN { return }
    let Some((m, v)) = made("") else { return };
    let places: Vec<&Value> = list(&v, "places").iter().filter(|p| !city(p)).collect();
    let left: usize = m.left.iter().map(|l| l.split(", ").nth(1).unwrap().split(':').next().unwrap().parse::<usize>().unwrap()).sum();
    assert_eq!((places.len(), left, m.left.len()), (322, 5, 1), "{:?}", m.left);
    assert_eq!(count(places.iter().map(|p| t(p, "chart"))), BTreeMap::from([("warren-main", 32), ("warren-village", 25), ("warren-volcano", 69), ("warren-snow", 71), ("warren-lake", 57), ("warren-castle", 68)]));
    assert_eq!(count(places.iter().map(|p| t(p, "kind"))), BTreeMap::from([("treasurebox-normal", 225), ("treasurebox-dice", 30), ("minigame", 9), ("quest", 12), ("finaltower-campfire", 31), ("finaltower-portal", 15)]));
    assert!(places.iter().all(|p| p.get("floor").is_none()), "the source has no floors");
    // Each lies on its map, and only the city is one on which he is looked for.
    let charts: Vec<(&str, bool, bool)> = m.charts.iter().map(|c| (c.id.as_str(), c.compared(), c.picture().is_some())).collect();
    assert_eq!(charts, [(WORLD, true, true), ("warren-main", false, true), ("warren-village", false, true), ("warren-volcano", false, true), ("warren-snow", false, true), ("warren-lake", false, true), ("warren-castle", false, true)]);
    assert!(list(&v, "areas").iter().filter(|a| a["in"] == "warren").count() == 5);
    // From the mainland to each of the others and from their two ends back.
    let links: Vec<(&str, &str)> = list(&v, "links").iter().map(|l| (places.iter().find(|p| p["id"] == l["from"]).map(|p| t(p, "chart")).unwrap(), t(l, "to"))).collect();
    assert_eq!((links.len(), links.iter().filter(|l| l.0 == "warren-main").count()), (5 + 9, 5));
    assert!(links.iter().all(|l| l.0 != l.1 && (l.0 == "warren-main") != (l.1 == "warren-main")));
}

/// Every address has to be on one of the lists, or nobody fetches it.
#[test]
fn every_file_is_on_a_list() {
    let Some((m, _)) = made("") else { return };
    let on = |lists: minimap::Lists, a: &str| lists.iter().filter(|l| a.starts_with(l.1)).count() == 1;
    assert!(m.icons.iter().all(|(n, a)| n == "icons/crystal.png" || on(Nte::ICONS, a)) && m.photos.iter().all(|p| on(Nte::PHOTOS, &p.1)) && m.more.iter().all(|p| on(Nte::MORE, &p.1)));
    let mut names = std::collections::HashSet::new();
    for c in &m.charts {
        for t in c.small.tiles.iter().chain(c.mid.iter().flat_map(|g| &g.tiles)) { assert!(on(Nte::SMALL, &t.address) && names.insert(t.name.clone())); }
        for t in c.large.iter().flat_map(|g| &g.tiles) { assert!(on(Nte::LARGE, &t.address) && names.insert(t.name.clone())); }
    }
    let toml = include_str!("../plugin.toml");
    assert!(Nte::ICONS.iter().chain(Nte::SMALL).chain(Nte::LARGE).chain(Nte::PHOTOS).chain(Nte::MORE).all(|l| toml.contains(&format!("list = \"{}\"", l.0))));
}
