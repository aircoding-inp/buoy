use super::*;
use minimap::Game;

const HERE: &str = "../../local/研究/星穹铁道/";

/// Everything as the player's PC has it, from the copy of the saved map in `local`; none where that is missing.
fn made() -> Option<(StarRail, Made)> { made_with(&|n| Err(format!("{n}: not there"))) }
/// `official`: what the official map answers for the files of now.txt and more.txt.
fn made_with(official: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Option<(StarRail, Made)> {
    let lines = include_str!("../places.txt");
    let path = |name: &str| lines.lines().filter_map(|l| l.split_once('\t')).find(|l| l.0 == name).map(|l| l.1.to_string());
    let plain = |p: &str| { let (mut out, mut b) = (vec![], p.bytes()); while let Some(c) = b.next() { out.push(if c == b'%' { let h: Vec<u8> = b.by_ref().take(2).collect(); u8::from_str_radix(std::str::from_utf8(&h).unwrap(), 16).unwrap() } else { c }); } String::from_utf8(out).unwrap() };
    let root = format!("{HERE}data/repo/StarRailMap/sr_maps/");
    if !std::path::Path::new(&root).exists() { return None }
    let mut game = StarRail::default();
    let m = game.read(&|n| if n == "tree-now.json" || n.starts_with("points/") || n.starts_with("shapes/") { official(n) } else { path(n).ok_or("not on the list".into()).and_then(|p| std::fs::read(format!("{root}{}", plain(&p))).map_err(|e| format!("{p}: {e}"))) }, &Settings(vec![])).unwrap();
    Some((game, m))
}

/// The same with what the official map answered on 2026-12-31, but for pictures of rooms; none where that is missing.
fn made_now() -> Option<(StarRail, Made)> {
    let now = |n: &str| std::fs::read(format!("{HERE}data/now/{n}")).map_err(|e| format!("{n}: {e}"));
    now("points/942.json").ok()?;
    made_with(&now)
}

/// What the game itself says on its opened map, read on screenshots of players and guides. The last seven only the official map has.
const COUNTED: [(&str, u64); 45] = [
    ("herta-基座舱段", 8), ("herta-收容舱段", 10), ("herta-支援舱段", 7), ("jarilo-铆钉镇", 9),
    ("luofu-流云渡", 11), ("luofu-鳞渊境", 15), ("luofu-幽囚狱", 23),
    ("penacony-朝露公馆", 27), // The game says 27 there: the official map has one more, and nothing tells which.
    ("penacony-筑梦边境", 28), ("penacony-晖长石号", 18), ("penacony-「白日梦」酒店-现实", 16), ("penacony-苏乐达™热砂海选会场", 32),
    ("amphoreus-「命运重渊」雅努萨波利斯", 22), ("amphoreus-「呓语密林」神悟树庭", 26), ("amphoreus-「灾梦余温」无名泰坦大墓", 15), ("amphoreus-哀丽秘榭", 17), ("amphoreus-「龙骸古城」斯缇科西亚", 37),
    ("amphoreus-「穹顶关塞」晨昏之眼", 26), ("amphoreus-「云端遗堡」晨昏之眼", 36), ("amphoreus-「沉沦暮城」奥赫玛", 38), ("amphoreus-「半神议院」黎明云崖", 16), ("amphoreus-「酣歌海垠」 斯缇科西亚", 31),
    ("amphoreus-「葬忆彼岸」时光归墟", 38), ("amphoreus-「辉痕圣林」神悟树庭", 25),
    ("amphoreus-「永恒圣城」奥赫玛", 39), ("amphoreus-「神谕圣地」雅努萨波利斯", 35), ("penacony-橡木鸣蛀之梦", 14),
    ("planarcadia-「世界尽头」酒馆", 29), ("planarcadia-二维市", 36), ("planarcadia-绘世学院", 38), ("planarcadia-幻月秘庭", 2), ("planarcadia-坠星的摇篮", 24), ("planarcadia-海原市", 28), ("planarcadia-海原电视塔", 30), ("planarcadia-鸽川区", 28), ("planarcadia-寂灭空飨妖都", 30),
    // The official map lacks one there.
    ("planarcadia-观览云岛站", 30),
    ("ether-决胜乐园：残响回廊", 5),
    ("planarcadia-点星船", 31), ("planarcadia-瞬息欢愉", 19), ("w938-千星城中心城区", 31), ("w938-指针塔", 25), ("w938-空声院", 2), ("w938-生研院", 22), ("w938-异容所", 26),
];

#[test]
fn as_many_as_the_game_counts() {
    let Some((game, m)) = made_now() else { return };
    let v: json::Value = json::from_str(&m.places).unwrap();
    let wrong: Vec<_> = COUNTED.iter().filter_map(|&(area, all)| {
        let Some(r) = game.regions.get(area) else { return Some((area, all, None)) };
        let n: u64 = v["places"].as_array().unwrap().iter().filter(|p| p["area"] == area && counter::COUNTED.contains(&p["kind"].as_str().unwrap())).map(|p| p["count"].as_u64().unwrap_or(1)).sum();
        (n != all || n != r.all as u64).then_some((area, all, Some(n)))
    }).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Nothing of what is to be collected is lost on the way: as many as the saved map has of each kind, whatever the numbers it gives them.
#[test]
fn all_of_the_map_is_there() {
    let Some((_, m)) = made() else { return };
    let v: json::Value = json::from_str(&m.places).unwrap();
    let places = v["places"].as_array().unwrap();
    let mut of: BTreeMap<(String, String), u64> = BTreeMap::new();
    for p in places { *of.entry((p["area"].as_str().unwrap().split('-').next().unwrap().into(), p["kind"].as_str().unwrap().into())).or_default() += p["count"].as_u64().unwrap_or(1); }
    for (k, n) in &of { println!("{} {} {n}", k.0, k.1); }
    let photos = places.iter().filter(|p| p["photo"].is_string()).count();
    println!("{} places, {photos} with a picture, {} charts, {} of them to be found on", places.len(), m.charts.len(), m.charts.iter().filter(|c| tables::scale(c.area.split_once('-').map_or("", |a| a.1).trim()).is_some()).count());
    assert_eq!(places.len(), PLACES);
    let kinds = v["kinds"].as_array().unwrap();
    assert!(kinds.iter().any(|k| k["id"] == tables::TEXTS && k["aside"] == true));
    let mut names: Vec<&str> = kinds.iter().map(|k| k["name"].as_str().unwrap()).collect();
    names.sort_unstable(); let n = names.len(); names.dedup();
    assert_eq!(n, names.len(), "two kinds with one name");
}
const PLACES: usize = 3249;

#[test]
fn reads_the_number_on_the_opened_map() {
    let Ok(said) = std::fs::read(format!("{HERE}pills/said.json")) else { return };
    let said: BTreeMap<String, Option<String>> = json::from_slice(&said).unwrap();
    for (name, said) in said {
        let got = counter::read(&std::fs::read(format!("{HERE}pills/{name}.rgba")).unwrap()).map(|(a, b)| format!("{a}/{b}"));
        assert_eq!(got, said, "{name}");
    }
}

/// Every point of the new floors that is to be collected is a place, but for the marks at doors of what is in the room, and nothing had to be left out.
#[test]
fn all_of_the_new_regions_is_there() {
    let (Some((_, before)), Some((_, m))) = (made(), made_now()) else { return };
    let of = |m: &Made| -> BTreeMap<String, json::Value> { json::from_str::<json::Value>(&m.places).unwrap()["places"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().into(), p.clone())).collect() };
    let (old, new) = (of(&before), of(&m));
    assert!(old.iter().all(|(id, p)| new[id] == *p) && !m.left.iter().any(|l| l.contains(".json: ")), "{:?}", m.left);
    // The sheet has only a running number.
    let charts = |m: &Made| json::from_str::<json::Value>(&m.places).unwrap()["charts"].as_array().unwrap().iter().cloned().map(|mut c| { c.as_object_mut().unwrap().remove("picture"); c }).collect::<Vec<_>>();
    let (was, now) = (charts(&before), charts(&m));
    let changed: Vec<_> = was.iter().filter(|c| !now.contains(c) || !c["grid"].is_null()).collect();
    assert!(changed.is_empty(), "{changed:?}");
    let guessed: Vec<_> = now.iter().filter(|c| !was.contains(c) && c["grid"] != 2).collect();
    assert!(guessed.is_empty(), "every new one has been measured: {guessed:?}");
    assert_eq!((now.len() - was.len(), m.charts.iter().filter(|c| c.late).count()), (12, 12));
    let twice: Vec<String> = new.values().flat_map(|p| p["of"].as_array().cloned().unwrap_or_default()).filter_map(|i| Some(i.as_str()?.to_string())).filter(|i| !old.values().any(|p| p["of"].as_array().is_some_and(|o| o.iter().any(|o| o == i.as_str())))).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    assert_eq!(twice, ["5651", "5652", "5653", "5654", "5655", "5656", "5788"]);
    assert_eq!(new.len() - old.len(), 318 - twice.len());
}

/// The floors of a region lie upon each other: a spot drawn on both has the same x and y.
#[test]
fn both_floors_of_one_building_lie_upon_each_other() {
    let Some((_, m)) = made_now() else { return };
    let at = |id: &str| { let c = m.charts.iter().find(|c| c.id == id).unwrap(); let g = c.large.as_ref().unwrap(); let t = &g.tiles[0]; g.metres(minimap::buoy::Point { x: t.at.0 as f64, y: t.at.1 as f64 }) };
    let ((x, y), (u, v), k) = (at("1014"), at("1015"), tables::scale("生研院").unwrap() / METRE);
    assert!((u - x + 884.0 / k).abs() < 0.3 && (v - y - 180.0 / k).abs() < 0.3, "{x} {y}, {u} {v}");
}

/// Every region whose size was measured is one of the map's, spelled as there.
#[test]
fn all_sizes_are_of_regions() {
    let Some((_, m)) = made_now() else { return };
    let on: Vec<&str> = m.charts.iter().filter(|c| tables::scale(c.area.split_once('-').map_or("", |a| a.1).trim()).is_some()).map(|c| c.area.split_once('-').map_or("", |a| a.1).trim()).collect();
    let lost: Vec<_> = tables::SCALES.iter().map(|s| s.0).filter(|s| !on.contains(s)).collect();
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn tells_the_times_of_day_apart_by_the_name() {
    let Ok(said) = std::fs::read(format!("{HERE}names/said.json")) else { return };
    let said: BTreeMap<String, Option<String>> = json::from_slice(&said).unwrap();
    for (picture, said) in said { assert_eq!(name::over(&std::fs::read(format!("{HERE}names/{picture}.gray")).unwrap()).and_then(|o| name::which(&o)).map(str::to_string), said, "{picture}"); }
}

#[test]
fn finds_the_violet_chest() {
    type Spots = Vec<(f32, f32)>;
    let Ok(said) = std::fs::read(format!("{HERE}signs/said.json")) else { return };
    let said: BTreeMap<String, (usize, Spots, Spots)> = json::from_slice(&said).unwrap();
    let mut missed = 0;
    for (picture, (wide, said, _)) in said {
        let found = signs::violet(&std::fs::read(format!("{HERE}signs/{picture}.rgba")).unwrap(), wide);
        let near = |a: &(f32, f32), all: &Spots| all.iter().any(|b| (a.0 - b.0).hypot(a.1 - b.1) < 4.0);
        assert!(found.iter().all(|f| near(f, &said)), "{picture}: {found:?}, not {said:?}");
        missed += said.iter().filter(|s| !near(s, &found)).count();
    }
    // Two that are chosen just then, in a ring of light; others in one are found.
    assert_eq!(missed, 2);
}

#[test]
fn a_sign_is_that_of_one_place_or_of_none() {
    let things = [("a", 0.0), ("b", 10.0), ("c", 12.0)].map(|(id, x)| signs::Thing { id: id.into(), x, y: 0.0 });
    let nearest = |x, y| signs::nearest(&things, x, y);
    assert_eq!((nearest(1.0, 1.0).as_deref(), nearest(11.0, 0.0), nearest(0.0, 9.0)), (Some("a"), None, None));
}

#[test]
fn a_number_is_that_of_a_region_with_so_many() {
    let region = |all, like: Option<&str>| counter::Region { all, like: like.map(str::to_string) };
    let game = StarRail { regions: [("a", region(24, None)), ("day", region(20, None)), ("night", region(22, Some("day")))].map(|(n, r)| (n.to_string(), r)).into(), ..Default::default() };
    let of = |area, all| counter::of(&game, area, all);
    let fits = |area, all| counter::fits(&game, area, all);
    assert_eq!((fits("a", 24), fits("a", 25), fits("day", 23), fits("a", 32), fits("night", 30)), (true, true, true, false, false));
    assert_eq!((of("a", 25).as_deref(), of("day", 22).as_deref(), of("night", 20).as_deref(), of("day", 21)), (Some("a"), Some("night"), Some("day"), None));
}

#[test]
fn another_name_is_another_place() {
    let Ok(said) = std::fs::read(format!("{HERE}names/regions.json")) else { return };
    let said: Vec<(String, String)> = json::from_slice(&said).unwrap();
    let over = |p: &str| name::over(&std::fs::read(format!("{HERE}names/{p}.gray")).unwrap()).unwrap();
    let (mut same, mut hidden, mut other, mut unsure) = (0, 0, 0, 0);
    for (a, of) in said.iter().step_by(6) { for (b, on) in said.iter().filter(|b| b.0 != *a) {
        let mut last = name::Last::default();
        assert_eq!(last.see(over(a), true), name::Now::Same);
        let first = last.see(over(b), false);
        if of == on { assert_ne!(first, name::Now::Perhaps, "{a} {b}"); same += 1; hidden += (first == name::Now::Nothing) as u32; continue }
        assert_ne!(first, name::Now::Same, "{a} {b}: {of}, {on}");
        if first == name::Now::Nothing { unsure += 1; continue }
        assert_eq!((first, last.see(over(b), false), last.see(over(b), false)), (name::Now::Perhaps, name::Now::Other, name::Now::Same));
        other += 1;
    } }
    println!("{same} the same, {hidden} of them unsure; {other} others, {unsure} more unsure");
    assert!(same > 30 && hidden * 10 < same && unsure * 10 < other);
}

/// A walk along a street of 鸽川区 to a chest, as a player's phone has recorded it, two pictures a second: the whole plugin in `buoy-dev`.
#[test]
fn finds_him_on_a_phone() {
    let (pictures, data) = (format!("{HERE}手机/帧"), format!("{HERE}手机/state"));
    let (Some((game, m)), Ok(pictures), Ok(_)) = (made(), std::fs::canonicalize(pictures), std::fs::metadata(&data)) else { return };
    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for f in std::fs::read_dir(from).unwrap().flatten() { if f.path().is_dir() { copy(&f.path(), &to.join(f.file_name())) } else { std::fs::copy(f.path(), to.join(f.file_name())).unwrap(); } }
    }
    let (here, temp) = (concat!(env!("CARGO_MANIFEST_DIR"), "/../.."), std::env::temp_dir().join(format!("buoy-starrail-{}", std::process::id())));
    // What an earlier run has learned is not there.
    copy(data.as_ref(), &temp.join("state"));
    let all: String = (0..55).map(|i| format!("{},{},0,0,1280,576,1280,576\n", i * 500, pictures.join(format!("f{:03}.png", i + 1)).display())).collect();
    std::fs::write(temp.join("index.csv"), format!("ms,file,x,y,w,h,W,H\n{all}")).unwrap();
    let out = std::process::Command::new(std::env::var("CARGO").unwrap_or("cargo".into())).args(["run", "--quiet", "--bin", "buoy-dev", "--manifest-path"]).arg(format!("{here}/host/Cargo.toml"))
        .arg("--").arg("run").arg(&temp).arg(format!("{here}/plugins/starrail")).args(["--phone", "--trace", "--state"]).arg(temp.join("state")).output().unwrap();
    std::fs::remove_dir_all(&temp).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    let said = String::from_utf8_lossy(&out.stdout);
    let told: Vec<(f64, &str)> = said.lines().filter_map(|l| { let (at, what) = l.split_once(" facts.publish position@1 ")?; Some((at.split_whitespace().next()?.parse().ok()?, what)) }).collect();
    assert!(told.iter().all(|t| t.1.starts_with('{')), "he was lost: {told:?}");
    let told: Vec<(f64, json::Value)> = told.into_iter().map(|(at, p)| (at, json::from_str(p).unwrap())).collect();
    // A place that is as it was is not told again: that is so on two of the pictures while he stands.
    println!("{} places, the first after {} s", told.len(), told[0].0);
    assert!(told.len() >= 50 && told[0].0 < 2.0);
    let far = |a: &json::Value, b: &json::Value| (a["x"].as_f64().unwrap() - b["x"].as_f64().unwrap()).hypot(a["y"].as_f64().unwrap() - b["y"].as_f64().unwrap());
    for t in &told { assert_eq!(game.charts[t.1["chart"].as_str().unwrap()], "planarcadia-鸽川区", "{t:?}"); }
    // He runs 8 m a second, and a place is told a moment after its picture.
    let taken = |t: f64| (t * 2.0).floor() / 2.0;
    for w in told.windows(2) { assert!(far(&w[0].1, &w[1].1) < 10.0 * (taken(w[1].0) - taken(w[0].0)), "{w:?}"); }
    // He faces where he goes. With an arrow drawn without its notch another corner was its tip on a third of these pictures.
    let (mut goes, mut another) = (0, 0);
    for w in told.windows(3) {
        let to = |k: &str| w[2].1[k].as_f64().unwrap() - w[0].1[k].as_f64().unwrap();
        if to("x").hypot(to("y")) < 3.0 { continue }
        goes += 1;
        let off = (w[1].1["turn"].as_f64().unwrap() - to("x").atan2(-to("y")).to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
        if off.abs() > 45.0 { another += 1; }
    }
    assert!(goes > 25 && another == 0, "{another} of {goes}");
    // From 19 to 21 s he stands at a chest and opens it.
    let v: json::Value = json::from_str(&m.places).unwrap();
    let chests: Vec<&json::Value> = v["places"].as_array().unwrap().iter().filter(|p| p["kind"] == "659").collect();
    for (at, p) in told.iter().filter(|t| (19.0..21.0).contains(&t.0)) {
        let near = chests.iter().filter(|c| c["chart"] == p["chart"]).map(|c| far(c, p)).fold(f64::MAX, f64::min);
        assert!(near < 2.5, "{at}: {near} m from the next chest");
    }
}

/// What the official map says when it does not take the number any more. The host lets no such answer through; if one came all the same it would do no harm.
const REFUSED: &[u8] = br#"{"retcode":-502,"message":"Something went wrong","data":null}"#;

#[test]
fn without_the_official_map_the_saved_one_is_all_there() {
    let (Some((_, m)), Some((_, refused))) = (made(), made_with(&|_| Ok(REFUSED.into()))) else { return };
    assert!(m.places == refused.places && m.charts.len() == refused.charts.len() && refused.left.len() == m.left.len() + 1);
    // Whoever is refused one file is refused all: no other is asked for.
    for m in [m, refused] { assert_eq!(m.more, [("tree-now.json".to_string(), String::new())]); }
}

fn tree_now() -> Option<Vec<u8>> { std::fs::read(format!("{HERE}data/now/tree-now.json")).ok() }

/// The tree as the official map had it last, but none of its new floors: no place of the saved map changes its id, its kind or where it lies.
#[test]
fn a_newer_tree_changes_nothing_of_the_saved_map() {
    let Some(tree) = tree_now() else { return };
    let (Some((_, m)), Some((_, now))) = (made(), made_with(&|n| if n == "tree-now.json" { Ok(tree.clone()) } else { Err(n.into()) })) else { return };
    assert_eq!(m.places, now.places);
}

/// What lies in the regions that the tree has today and the saved map lacks is asked for again every day, the rooms are not.
#[test]
fn now_asks_for_every_region_that_the_saved_map_lacks() {
    let Some(tree) = tree_now() else { return };
    let Ok(saved) = std::fs::read(format!("{HERE}data/repo/StarRailMap/sr_maps/tree.json")) else { return };
    let (saved, tree): (Reply<Tree>, Reply<Tree>) = (json::from_slice(&saved).unwrap(), json::from_slice(&tree).unwrap());
    let mut known = HashSet::new();
    ids(&saved.data.tree, &mut known);
    let new: Vec<String> = tree.data.tree.iter().flat_map(|w| &w.children).filter(|r| r.related_id.parse() == Ok(0)).flat_map(|r| &r.children).filter(|f| !known.contains(&f.id)).map(|f| format!("points/{}.json", f.id)).collect();
    let mut asked: Vec<&str> = NOW.lines().filter_map(|l| l.split('\t').next()).filter(|n| n.starts_with("points/")).collect();
    let mut new: Vec<&str> = new.iter().map(String::as_str).collect();
    new.sort_unstable(); asked.sort_unstable();
    assert_eq!(new, asked);
}

/// One number for all of it: the list and what the plugin asks for itself.
#[test]
fn asks_with_one_number() { assert!(NOW.lines().all(|l| l.ends_with(ASKED))); }

/// A little map of a world of its own: a region with a room behind a room, one whose picture did not come, and one nobody knew when now.txt was written.
#[test]
fn what_came_later_is_read_from_the_official_map() {
    let point = |id: i64, label: i64, x: f64, y: f64, to: i64| json::json!({ "id": id, "label_id": label, "x_pos": x, "y_pos": y, "point_num": 1, "related_jump_id": to.to_string(), "video_url": "", "day_night_status": 0 });
    let floor = |id: i64, of: i64, name: &str| json::json!({ "id": id, "name": name, "parent_id": of, "related_id": "0", "children": [] });
    let region = |id: i64, name: &str, of: i64, to: i64, floors: Vec<json::Value>| json::json!({ "id": id, "name": name, "parent_id": of, "related_id": to.to_string(), "children": floors });
    let hall = region(99001, "主控舱段", 1, 0, vec![floor(38, 99001, "1层")]);
    let old = json::json!({ "id": 1, "name": "空间站「黑塔」", "children": [hall] });
    let new = json::json!({ "id": 938, "name": "千星城", "children": [
        region(939, "千星城中心城区", 938, 0, vec![floor(943, 939, "2层"), floor(942, 939, "1层")]), region(1102, "异容所", 938, 0, vec![floor(1103, 1102, "异容所")]),
        region(949, "千星城中心区1", 938, 939, vec![floor(965, 949, "1")]), region(950, "千星城中心区2", 938, 949, vec![floor(966, 950, "1")]), region(90000, "新地方", 938, 0, vec![floor(90001, 90000, "新地方")]) ] });
    let labels = json::json!([{ "id": 659, "name": "普通战利品", "parent_id": 656, "icon": format!("{NEW}a.png") }, { "id": 836, "name": "二次元JUMP!", "parent_id": 394 }, { "id": 1200, "name": "「星星瓶」", "parent_id": 656, "icon": format!("{NEW}b.png") },
        { "id": 1201, "name": "普通战利品", "parent_id": 658 }, { "id": 1007, "name": "一封信", "parent_id": 1 }, { "id": 50, "name": "商店", "parent_id": 23 }]);
    let of = |file: &str| -> Option<Vec<json::Value>> { Some(match file {
        "places/38.json" => vec![point(1, 659, 10.0, 10.0, 0)],
        "points/942.json" => vec![point(2, 659, 100.0, 40.0, 0), point(3, 836, 200.0, 80.0, 965), point(4, 1007, 0.0, 0.0, 0), point(5, 50, 0.0, 0.0, 0), point(6, 1201, 1.0, 1.0, 0)],
        "points/943.json" => vec![], "points/965.json" => vec![point(7, 659, 5.0, 5.0, 0), point(8, 836, 0.0, 0.0, 966)], "points/966.json" => vec![point(9, 1200, 5.0, 5.0, 0)],
        "points/1103.json" | "points/90001.json" => vec![point(if file.contains("1103") { 10 } else { 11 }, 659, 0.0, 0.0, 0)],
        _ => return None,
    }) };
    let read_with = |has: &dyn Fn(&str) -> bool, picture: &str| {
        let shape = format!(r#"{{ "slices": [[{{ "url": "{NEW}{picture}" }}]], "origin": [2000, 2046], "total_size": [4096, 4096] }}"#);
        let mut game = StarRail::default();
        let m = game.read(&|n| {
            let data = if let Some(l) = of(n) { json::json!({ "point_list": l, "label_list": labels }) } else if n == "tree.json" { json::json!({ "tree": [old] }) } else if n == "tree-now.json" { json::json!({ "tree": [old, new] }) }
                else if n.starts_with("shapes/") && has(n) { json::json!({ "info": { "id": 1, "detail": shape } }) } else if n.contains('/') { return Err(n.into()) } else { return Ok(b"{}".to_vec()) };
            Ok(json::json!({ "retcode": 0, "message": "OK", "data": data }).to_string().into_bytes())
        }, &Settings(vec![])).unwrap();
        (json::from_str::<json::Value>(&m.places).unwrap(), m)
    };
    let read = |has: &dyn Fn(&str) -> bool| read_with(has, "x.png");
    let (v, m) = read(&|n| ["shapes/942.json", "shapes/943.json", "shapes/965.json"].contains(&n));
    let place = |v: &json::Value, id: &str| v["places"].as_array().unwrap().iter().find(|p| p["id"] == id).cloned();
    // On the floor itself, by the size that was measured; what is in the rooms around the door that leads to the first of them.
    let (two, k) = (place(&v, "2").unwrap(), tables::scale("千星城中心城区").unwrap() / METRE);
    assert_eq!((&two["chart"], &two["area"], two["x"].as_f64(), two["y"].as_f64()), (&json::json!("942"), &json::json!("w938-千星城中心城区"), Some((100.0 / k * 10.0_f64).round() / 10.0), Some((40.0 / k * 10.0_f64).round() / 10.0)));
    for (id, kind) in [("7", "659-in"), ("9", "1200")] {
        let p = place(&v, id).unwrap();
        assert_eq!((&p["chart"], &p["kind"], &p["area"]), (&json::json!("942"), &json::json!(kind), &json::json!("w938-千星城中心城区")));
        assert!((p["x"].as_f64().unwrap() - 200.0 / k).hypot(p["y"].as_f64().unwrap() - 80.0 / k) < 4.0, "{p}");
    }
    assert!(place(&v, "7").unwrap()["photo"].is_string() && place(&v, "9").unwrap()["photo"].is_null() && place(&v, "5").is_none() && place(&v, "10").is_none());
    let kinds: Vec<(&str, &str)> = v["kinds"].as_array().unwrap().iter().map(|k| (k["name"].as_str().unwrap(), k["group"].as_str().unwrap())).collect();
    assert!(kinds.contains(&("星星瓶", "战利品")) && kinds.contains(&("解谜·普通战利品", "解谜")) && !kinds.iter().any(|k| k.0 == "商店"), "{kinds:?}");
    // A floor with nothing to collect is a floor all the same.
    assert!(m.charts.iter().any(|c| c.id == "943" && c.floor == "2层"));
    // What lies in the regions known today is on now.txt.
    let more = |m: &Made| m.more.iter().filter(|f| !f.1.is_empty()).map(|f| f.0.clone()).collect::<HashSet<_>>();
    assert_eq!(more(&m), ["points/965.json", "points/966.json", "points/90001.json", "shapes/942.json", "shapes/943.json", "shapes/965.json", "shapes/966.json", "shapes/1103.json", "shapes/90001.json"].map(String::from).into());
    assert!(m.more.iter().all(|f| f.1.is_empty() && NOW.contains(&format!("{}\t", f.0)) || f.1.starts_with(OFFICIAL) && f.1.ends_with(ASKED)));
    // One of those that fails and comes later is heard of too.
    assert!(m.more.iter().any(|f| f.0 == "shapes/1103.json"));
    // Once that has come it is there like any other.
    let (v, m) = read(&|_| true);
    assert!(place(&v, "10").is_some_and(|p| p["area"] == "w938-异容所") && place(&v, "11").is_some_and(|p| p["area"] == "w938-新地方") && more(&m).len() == 9);
    // Where nobody has measured he is not looked for, and next to nothing of that chart is compared. What he makes there goes along on the day that somebody has.
    let chart = |id: &str| m.charts.iter().find(|c| c.id == id).unwrap();
    let on = |id: &str| v["charts"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap().clone();
    let (new, known) = (chart("90001"), chart("942"));
    assert!(new.small.size.0 < 200 && new.small.size.1 < 200 && known.small.size.0 > 300, "{:?}, {:?}", new.small.size, known.small.size);
    assert!(new.late && known.late && on("90001")["grid"].is_null());
    let by = (4.0 / k * 1e4).round() / 1e4;
    assert_eq!((&on("942")["grid"], &on("942")["was"]), (&json::json!(2), &json::json!({ "1": [by, 0.0, by, 0.0] })));
    // Drawn anew the picture has another name, or the old one would stay under the new places.
    assert_ne!(known.small.tiles[0].name, read_with(&|_| true, "y.png").1.charts.iter().find(|c| c.id == "942").unwrap().small.tiles[0].name);
    // What cannot be used says why.
    let odd = read_with(&|_| true, "z.png\"}, {\"url\": \"https://elsewhere/").1;
    assert!(!odd.charts.iter().any(|c| c.id == "942") && odd.left.iter().any(|l| l.starts_with("shapes/942.json: 2 pictures")), "{:?}", odd.left);
}
