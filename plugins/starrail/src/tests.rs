use super::*;
use minimap::Game;

const HERE: &str = "../../local/研究/星穹铁道/";

/// Everything as the player's PC has it, from the copy of the saved map in `local`; none where that is missing.
fn made() -> Option<(StarRail, Made)> {
    let lines = include_str!("../places.txt");
    let path = |name: &str| lines.lines().filter_map(|l| l.split_once('\t')).find(|l| l.0 == name).map(|l| l.1.to_string());
    let plain = |p: &str| { let (mut out, mut b) = (vec![], p.bytes()); while let Some(c) = b.next() { out.push(if c == b'%' { let h: Vec<u8> = b.by_ref().take(2).collect(); u8::from_str_radix(std::str::from_utf8(&h).unwrap(), 16).unwrap() } else { c }); } String::from_utf8(out).unwrap() };
    let root = format!("{HERE}data/repo/StarRailMap/sr_maps/");
    if !std::path::Path::new(&root).exists() { return None }
    let mut game = StarRail::default();
    let m = game.read(&|n| path(n).ok_or("not on the list".into()).and_then(|p| std::fs::read(format!("{root}{}", plain(&p))).map_err(|e| format!("{p}: {e}"))), &Settings(vec![])).unwrap();
    Some((game, m))
}

/// What the game itself says on its opened map, read on screenshots of players and guides.
const COUNTED: [(&str, u64); 38] = [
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
];

#[test]
fn as_many_as_the_game_counts() {
    let Some((game, m)) = made() else { return };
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

/// Every region whose size was measured is one of the map's, spelled as there.
#[test]
fn all_sizes_are_of_regions() {
    let Some((_, m)) = made() else { return };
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
    assert_eq!((of("a", 24).as_deref(), of("a", 25).as_deref(), of("a", 32)), (Some("a"), Some("a"), None));
    assert_eq!((of("day", 22).as_deref(), of("night", 20).as_deref(), of("day", 21), of("day", 30)), (Some("night"), Some("day"), None, None));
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
