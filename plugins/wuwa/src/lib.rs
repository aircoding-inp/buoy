//! 《鸣潮》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; a tile of 1024 pixels
//! is 850 metres wide. Tiles are counted to the east and to the north, and the one at 0 begins a tile's width west of the middle.
mod floors;
mod notes;
mod open;
mod regions;
mod scan;
mod signs;
use minimap::buoy::{Corner, Cut, Settings, capture, json, log, store, touch};
use minimap::map::{Lies, Place, Places};
use minimap::{Arrow, Chart, Clue, Found, Grid, Line, Lists, Look, Made, Open, Plays, See, Shape, Shown, Stroke, Tint, Told};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
struct Wuwa { chests: Vec<Chest>, /// What the map calls each of open::KINDS.
    kinds: [Option<String>; 4], left: Vec<String>, opening: open::Opening, shapes: Option<open::Shapes> }
/// `kind`: as in open::KINDS. `sure`: the detector would show it, if it were still there.
struct Chest { id: String, kind: Option<usize>, chart: String, x: f64, y: f64, z: Option<f64>, sure: bool }
minimap::game!(Wuwa);

/// The photos of the official map: for each its place's number, the name of the photo, and the day in that name with its ending in the last digit.
/// Those of one place stand one after the other, as on the map.
const PHOTOS: &[u8] = include_bytes!("photos.bin");
const PHOTO: usize = 28;
const ENDINGS: [&str; 4] = ["png", "jpg", "jpeg", "PNG"];
/// So large a picture has some 40 KB instead of 3.5 MB.
const SMALLER: &str = "?x-oss-process=image/resize,w_960/format,webp";
fn photos(id: u64) -> Vec<String> {
    let of = |i: usize| u64::from_le_bytes(PHOTOS[i * PHOTO..i * PHOTO + 8].try_into().unwrap_or_default());
    let (mut from, mut to) = (0, PHOTOS.len() / PHOTO);
    while from < to { let i = (from + to) / 2; if of(i) < id { from = i + 1 } else { to = i } }
    (from..PHOTOS.len() / PHOTO).take_while(|i| of(*i) == id).filter_map(|i| {
        let p = &PHOTOS[i * PHOTO + 8..][..PHOTO - 8];
        let day = u32::from_le_bytes(p[16..].try_into().ok()?);
        Some(format!("{}{:08}.{}{SMALLER}", p[..16].iter().map(|b| format!("{b:02x}")).collect::<String>(), day / 10, ENDINGS.get(day as usize % 10)?))
    }).collect()
}
/// How high each place is, in centimetres: `{1251238781140373504ULL,0xcac5f4c3u,10815,Q::Near},`.
fn heights(text: &str) -> HashMap<u64, i32> {
    text.lines().filter_map(|l| { let mut p = l.strip_prefix('{')?.split(','); Some((p.next()?.strip_suffix("ULL")?.parse().ok()?, p.nth(1)?.parse().ok()?)) }).collect()
}
#[derive(Deserialize)]
struct Hidden { states: BTreeMap<String, Vec<String>> }

const TILE: f64 = 850.0;
/// Which maps have places, as places.txt fetches them. One that came later is asked for by itself, but not every day as these.
const MAPS: [&str; 9] = ["8", "900", "902", "903", "905", "906", "909", "910", "912"];
/// The picture of 泰缇斯之底 lies beside its own places, so many metres to the west and to the south: 76 readings of what the game prints there
/// say 2.0 and 21.0, five icons on its own opened map 0.7 and 21.6. The open world and 906 were looked at in the same way and fit.
const OFF: (&str, f64, f64) = ("900", 1.5, -21.3);
const WORLD: &str = "8";
/// What becomes of a kind: `Rare`: with fewer than FEW places it comes into one with the others like it, some forty, and each place has the name of
/// its own. `Aside`: all of the group are one, of this id, and off until he wants them. `Not`: why it is left out.
#[derive(Clone, Copy)]
enum How { Once, Rare, Again, Aside(&'static str), Not(&'static str) }
/// The groups of the map's own list of kinds, what they are called here, and what becomes of them.
const GROUPS: [(&str, &str, How); 8] = [
    ("收集物", "收集物", How::Once), ("探索", "探索", How::Rare), ("采集物", "采集物", How::Again),
    ("BOSS", "首领", How::Aside("bosses")), ("强敌", "强敌", How::Aside("elites")), ("挑战", "挑战", How::Aside("trials")),
    ("敌人", "", How::Not("ordinary enemies")), ("NPC及服务点", "", How::Not("shops and people")),
];
const FIGHTS: &str = "首领和挑战";
/// What the list does not have, or has in a group that is not known here.
const NEW: &str = "其他";
const FEW: usize = 8;
const OTHERS: &str = "others";
const CHESTS: &str = "奇藏箱";
/// Among the puzzles, and nothing to be done there: ways in, which are doors here, and where boats land.
const DOORS: [&str; 2] = ["分层入口", "隐秘入口"];
const LANDINGS: [&str; 2] = ["贡多拉站台", "码头"];
/// Of a fight the map mostly tells a tale. It is a hint if one of these is in it.
const HINTS: [&str; 6] = ["任务", "解锁", "时段", "传送", "洞口", "入口"];
const MORE: &str = "more.txt";

#[derive(Deserialize)]
struct Reply<T> { code: i64, msg: String, data: Option<T> }
#[derive(Deserialize)]
struct Maps { state: Vec<Named>, country: Vec<Named> }
#[derive(Deserialize)]
struct Named { id: i64, name: String }
/// Of the map's own list of kinds.
#[derive(Deserialize)]
struct Group { name: String, #[serde(default)] icon: String, children: Vec<Listed> }
#[derive(Deserialize)]
struct Listed { id: String, name: String, #[serde(default)] icon: String }
/// `states`: its parts by number, and `called` their names, with commas; a part of it on another map is only told by its number there.
#[derive(Deserialize)]
struct Country { #[serde(rename = "countryId")] id: i64, #[serde(rename = "mapStateId", default)] states: String, #[serde(rename = "mapStateName", default)] called: String, #[serde(rename = "countrys")] regions: Vec<Region> }
#[derive(Deserialize)]
struct Region { #[serde(rename = "stateId")] map: i64, #[serde(rename = "mapState", default)] state: String, #[serde(default)] children: Option<Vec<Quarter>> }
#[derive(Deserialize)]
struct Quarter { name: String, #[serde(rename = "stateId")] map: i64, #[serde(rename = "xPosition")] x: f64, #[serde(rename = "yPosition")] y: f64 }
#[derive(Deserialize)]
struct Kind { #[serde(default)] icon: String, id: String, name: String, location: Vec<Location> }
#[derive(Deserialize)]
struct Location { id: String, x: f64, y: f64, #[serde(rename = "countryId", default)] country: Option<i64>, #[serde(default)] level: Option<String>, #[serde(rename = "gravityType", default)] gravity: i64, #[serde(default)] description: Option<String> }

impl minimap::Game for Wuwa {
    const MAP: &'static str = "库街区地图";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomRight, x: 22.0, y: 20.0, long: 9 }, minimap::Who { corner: Corner::BottomRight, x: 90.0, y: 20.0, long: 9 }];
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(171.0, 160.0, 1.0)], outer: 113.0, inner: 34.0,
        // On foot, and on the motorcycle, where it shows twice as much.
        metres: &[0.664, 1.328], first: 2,
        // Halos and grey signs too. Hardly anything on the official map is as bright or as blue, and nothing as yellow or green.
        // Only the ground under water is as blue, a quarter of it, but as red as it is green, and that no sign is.
        sign: |[r, g, b]| { let (least, most) = (r.min(g).min(b), r.max(g).max(b)); (least >= 165 && most - least < 60) || r - b >= 60 || (b >= 150 && b - r >= 60 && (g - r).abs() >= 25) || (g >= 130 && g - r >= 60) },
        left: 0.74, light: minimap::light, lines: None, tint: Some(Tint { of: |[r, _, b]| r - b, gain: (0.66, 0.9) }),
        // What he has not uncovered lies under dark blue, and the ground shines through nowhere. The sea is as dark and as blue, on the minimap
        // and on the map. The sector that shows where he looks is some 70 degrees wide and soft at its rays.
        veil: Some(|[r, g, b]| b - r >= 10 && b <= 64 && minimap::light([r, g, b]) < 48), sector: Some((48.0, 93.0)),
        arrow: Arrow { shapes: &[
            // Its white core; the yellow around that glows into the ground.
            Shape { parts: &[&[(0.0, -12.1), (11.1, 13.1), (0.0, 4.7), (-11.1, 13.1)]], edge: 3.2, light: |[r, g, b]| r.min(g).min(b), points: true },
        ], reach: 30.0, within: Some(|[r, g, b]| r >= 200 && g >= 165 && r - b >= 60) },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: Some(420.0), metres: (0.33, 2.1), ground: None },
    };
    // On thirteen phones: always as large as on a PC, 248 to 267 pixels of 1080 from the side, and in one of two heights; since 4.0 the first.
    const PHONE: &'static [(f32, f32, f32)] = &[(254.0, 180.3, 1.0), (254.0, 202.7, 1.0)];
    // In the lower left corner of every picture, faint and with a dark edge: "-1246,656,108  2026-05-14 15:35:08+8".
    const PRINTED: Option<Line> = Some(Line {
        corner: Corner::BottomLeft, x: 0.0, y: -35.0, from: 40.5, top: 11, phone: (37.5, 5), signs: signs::SIGNS,
        digit: 12.9, minus: 8.2, comma: 6.4, colon: 6.2, space: 4.0, gap: 15.5,
        // From nine pictures without loss, on ground from 35 to 179.
        fill: (55.0, 0.29), edge: (1.0, 0.095),
    });
    // Of 29 searches everywhere on minimaps of players who were lost, the place that was right was the best on the small map in 2.
    const BACK: bool = true;
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "")];
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", "")];
    const MORE: Lists = &[(MORE, "")];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.code, r.msg))
        }
        let pictures: String = data("pictures.json", file("pictures.json")?)?;
        let tiles: BTreeMap<String, Vec<String>> = data("tiles.json", file("tiles.json")?)?;
        let maps: Maps = data("maps.json", file("maps.json")?)?;
        let mut all = Places::default();
        let (tiled, named) = (|m: &str| tiles.get(m).is_some_and(|t| !t.is_empty()), |m: &str| maps.state.iter().find(|s| s.id.to_string() == m).map_or("", |s| &s.name));
        let mut later: Vec<String> = maps.state.iter().map(|m| m.id.to_string()).filter(|m| !MAPS.contains(&m.as_str()) && tiled(m)).collect();
        later.sort();
        let listed: Vec<&str> = MAPS.into_iter().chain(later.iter().map(String::as_str)).collect();
        // Where the kinds, the floors and the names stand only the version of the pictures says, and they change with it alone.
        let own = |f: &str| format!("{}-{f}.json", &pictures[..6.min(pictures.len())]);
        all.more = [(own("kinds"), format!("catalog/{pictures}/{WORLD}/catalog.json")), (own("lands"), format!("country/{pictures}/country.json"))].into_iter()
            .chain(listed.iter().map(|m| (own(&format!("floors-{m}")), format!("layer/{pictures}/{m}/layer.json")))).chain(later.iter().map(|m| (own(&format!("places-{m}")), format!("position/{m}/position.json")))).collect();
        // Without those of the known maps nobody could say what is there, and a map with nothing on it would undo what the player has changed on his. So they
        // are asked for here, and it is read again with each that comes. The list first: who asks for a file before it is there asks the server for the list.
        let list = all.more.iter().map(|(n, a)| format!("{n}\t{a}\n")).collect::<String>();
        if cfg!(target_family = "wasm") && store::get(MORE).is_none_or(|had| had != list.as_bytes()) { store::set(MORE, Some(list.as_bytes())).map_err(|e| format!("{MORE}: {e}"))?; }
        let must = &all.more[..2 + MAPS.len()];
        let mut beside: Vec<Vec<u8>> = must.iter().map_while(|f| file(&f.0).ok()).collect();
        if beside.len() < must.len() {
            let lack: Vec<&str> = all.more.iter().filter(|f| file(&f.0).is_err()).map(|f| f.0.as_str()).collect();
            return Err(format!("{}: still to come, one of {}", lack[0], lack.len()))
        }
        let floors_of = beside.split_off(2);
        fn whole<T: serde::de::DeserializeOwned>(name: &str, b: &[u8]) -> Result<T, String> { json::from_slice(b).map_err(|e| format!("{name}: {e}")) }
        let groups: Vec<Group> = whole(&own("kinds"), &beside[0])?;
        let lands: Vec<Country> = whole(&own("lands"), &beside[1])?;
        // Of each kind its group, what the game calls it, for the places have another name for some, and its picture.
        let known: HashMap<&str, (usize, &str, &str)> = groups.iter().filter_map(|g| Some((GROUPS.iter().position(|k| k.0 == g.name)?, g))).flat_map(|(i, g)| g.children.iter().map(move |k| (k.id.as_str(), (i, k.name.as_str(), k.icon.as_str())))).collect();

        // Both are the work of others and not part of the official map: without them he hears less, and that is all.
        let high = file("heights.inc").map(|b| heights(&String::from_utf8_lossy(&b))).unwrap_or_default();
        let hidden: HashSet<String> = file("hidden.json").ok().and_then(|b| json::from_slice::<Hidden>(&b).ok()).map(|h| h.states.into_values().flatten().collect()).unwrap_or_default();
        for c in &maps.country { all.area(&format!("country-{}", c.id), &c.name); }
        let regions = regions::Regions::new();
        for r in &regions.all {
            all.area_in(&r.id, r.name, &format!("country-{}", r.country));
            // Up to 0.3.6 a map of its own was one area.
            if r.map != WORLD { all.was(&r.id, r.map); }
        }
        // A map of which no regions are known here is one itself.
        let land = |m: &str| lands.iter().find_map(|c| Some((c, c.regions.iter().find(|r| r.map.to_string() == m)?)));
        for m in listed.iter().filter(|m| !regions.has(m)) { all.area_in(m, named(m), &land(m).map_or(String::new(), |l| format!("country-{}", l.0.id))); }

        let (mut charts, mut kinds, mut floors) = (vec![], vec![], floors::Floors::default());
        for (n, map) in listed.iter().enumerate() {
            let Some(chart) = tiles.get(*map).and_then(|t| chart(map, &pictures, t)) else { continue };
            let (f, read) = match floors_of.get(n) {
                Some(b) => { floors.read(map, whole(&own(&format!("floors-{map}")), b)?, &|n| regions.all.iter().any(|r| r.name == n)); let f = format!("places-{map}.json"); let b = file(&f)?; (f, b) }
                None => {
                    let f = own(&format!("places-{map}"));
                    let Ok(b) = file(&f) else { continue };
                    if let Ok(b) = file(&own(&format!("floors-{map}"))) { floors.read(map, whole(&own(&format!("floors-{map}")), &b)?, &|_| false); }
                    (f, b)
                }
            };
            // Much of it is not to be collected; it goes at once, for it is a lot.
            for k in whole::<Vec<Kind>>(&f, &read)? {
                let g = known.get(k.id.as_str()).map(|k| k.0);
                let why = match g.map(|g| GROUPS[g].2) { Some(How::Not(why)) => why, _ if LANDINGS.contains(&k.name.as_str()) => "landings", _ => { kinds.push((g.unwrap_or(GROUPS.len()), *map, k)); continue } };
                all.left(g.filter(|g| matches!(GROUPS[*g].2, How::Not(_))).map_or(k.name.as_str(), |g| GROUPS[g].0), k.location.len(), why);
            }
            // The map of 拉海洛 is called like the country around it.
            let name = land(map).filter(|_| maps.country.iter().any(|c| c.name == named(map))).and_then(|(c, r)| c.called.split(',').nth(c.states.split(',').position(|s| s == r.state)?)).unwrap_or(named(map));
            charts.push(Chart { name: if *map == WORLD { String::new() } else { name.into() }, ..chart });
        }
        for q in lands.iter().flat_map(|c| &c.regions).flat_map(|r| r.children.iter().flatten()) { all.text(&q.map.to_string(), q.x / 100.0, q.y / 100.0, &q.name); }

        // The list has 藏宝地 twice, those under water once more: for him they are one.
        let mut first: HashMap<(usize, &str), &str> = HashMap::new();
        for g in &groups { for k in &g.children { if let Some((i, name, _)) = known.get(k.id.as_str()) { first.entry((*i, *name)).or_insert(&k.id); } } }
        for (g, _, k) in &mut kinds { if let Some(id) = known.get(k.id.as_str()).and_then(|k| first.get(&(*g, k.1))) { k.id = id.to_string(); } }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for (_, _, k) in &kinds { *count.entry(k.id.clone()).or_default() += k.location.len(); }
        kinds.sort_by_key(|(g, _, k)| (*g, !k.name.contains(CHESTS), usize::MAX - count[&k.id]));
        for (g, map, k) in kinds {
            let Some(on) = charts.iter().find(|c| c.id == map).map(|c| &c.small) else { continue };
            if DOORS.contains(&k.name.as_str()) {
                for l in k.location {
                    let (x, y, said) = (l.x / 100.0, l.y / 100.0, notes::tip(&l.description.unwrap_or_default()));
                    let behind = floors.behind(map, l.level.as_deref().unwrap_or(""), &said, x, y);
                    let Some(first) = behind.first() else { all.left(&k.name, 1, "nobody says where it leads"); continue };
                    let (way, tip) = if said.contains("任务") { ("", said.as_str()) } else if first.only_names(&said) { ("", "") } else { (said.as_str(), "") };
                    all.entrance(&l.id, map, x, y, &first.id, way, tip);
                    for f in &behind[1..] { all.link(&l.id, &f.id, "door", false); }
                }
                continue
            }
            let (called, icon) = known.get(k.id.as_str()).map_or((k.name.as_str(), k.icon.as_str()), |k| (k.1, k.2));
            let (_, group, how) = GROUPS.get(g).copied().unwrap_or((NEW, NEW, How::Once));
            let (kind, name) = match how {
                How::Aside(id) => { all.kind(id, group, FIGHTS, groups.iter().find(|l| l.name == GROUPS[g].0).map_or("", |l| &l.icon), false); all.aside(id); (id, called) }
                How::Rare if count[&k.id] < FEW => { all.kind(OTHERS, "其他探索点", group, icon, false); (OTHERS, called) }
                _ => { all.kind(&k.id, called, if k.name.contains(CHESTS) { "宝箱" } else { group }, icon, matches!(how, How::Again)); (k.id.as_str(), "") }
            };
            // Nobody knows whether it is there to be collected: it may as well be an enemy.
            if g == GROUPS.len() { all.aside(kind); }
            if let Some(i) = open::KINDS.iter().position(|n| k.name.strip_prefix(n) == Some(CHESTS)) { self.kinds[i].get_or_insert(k.id.clone()); }
            for l in k.location {
                let (x, y) = (l.x / 100.0, l.y / 100.0);
                // Some lie far outside of everything.
                let p = on.pixel(x, y);
                if on.within((p.x.max(0.0) as u32, p.y.max(0.0) as u32), (1, 1)).next().is_none() { all.left(called, 1, "off the map"); continue }
                // The map says of some 500 places that they are in 瑝珑 which lie in the middle of another country, so where a place lies goes first.
                let area = match regions.at(map, x, y) { Some(r) => r.id.clone(), None if !regions.has(map) => map.to_string(), None => format!("country-{}", l.country.unwrap_or(0)) };
                if area == "country-0" { all.area(&area, NEW); }
                let said = l.description.unwrap_or_default();
                let level = l.level.filter(|l| !l.is_empty() && l != "0");
                // One that names only the building stays on the ground, unless that has a single floor.
                let floor = level.as_ref().and_then(|l| floors.of(map, l, x, y));
                let lies = match floor { Some(Err(above)) => Some(if above { Lies::Above } else { Lies::Below }), _ => None };
                // Whether he has done the task nobody knows, so he hears of it before he sets out.
                let task = said.contains("任务").then_some("与任务有关");
                let gone = (k.name.contains(CHESTS) && said.contains("会消失")).then_some("主线后会消失");
                let unseen = hidden.contains(&l.id).then_some("测探仪扫不到");
                let at: Vec<&str> = gone.into_iter().chain(task).chain(unseen).collect();
                let number = l.id.parse().unwrap_or(0);
                // Where up is elsewhere a height says nothing.
                let z = high.get(&number).filter(|_| l.gravity <= 1).map(|z| *z as f64 / 100.0);
                if k.name.contains(CHESTS) {
                    // Where one stands behind a task or is won in a contest nobody knows whether it is there yet.
                    let sure = task.is_none() && gone.is_none() && unseen.is_none() && level.is_none() && !["挑战", "委托", "剧情", "声骸", "显像"].iter().any(|w| said.contains(w));
                    self.chests.push(Chest { id: l.id.clone(), kind: open::KINDS.iter().position(|n| k.name.starts_with(n)), chart: map.into(), x, y, z, sure });
                }
                let tip = Some(notes::tip(&said)).filter(|t| !matches!(how, How::Aside(_)) || HINTS.iter().any(|w| t.contains(w))).unwrap_or_default();
                let photos = photos(number);
                all.place(Place { id: &l.id, kind, name, area: &area, chart: map, floor: floor.and_then(Result::ok).map_or("", |f| &f.id), x, y, z, lies, at: &at.join(" · "), tip: &tip, photo: photos.first().map_or("", |p| p), photos: photos.get(1..).unwrap_or_default(), ..Place::default() });
            }
        }
        let below: Vec<Chart> = charts.iter().flat_map(|c| floors.charts(c, &pictures)).collect();
        charts.extend(below);
        Ok(all.made(charts))
    }

    fn takes() -> bool { true }
    const CLUES: &'static [Clue] = &[Clue { id: "open", at: open::AREA, every: 400, change: 0.01, still: 0 }];
    const PHONE_CLUES: &'static [Clue] = &[Clue { at: open::on_phone(Self::PHONE[0].0 * 0.75), ..Self::CLUES[0] }];
    fn clue(&mut self, _: &str, see: &See) -> Told {
        // What the opened map has shown holds until that is looked at again.
        let told = Told { left: self.left.clone(), ..Told::default() };
        let at = if touch() { Self::PHONE_CLUES } else { Self::CLUES }[0].at;
        let Some(frame) = capture::look(at) else { return told };
        let (w, h) = frame.size();
        let read = self.shapes.get_or_insert_with(open::Shapes::new).read(&frame.read(Cut { x: 0, y: 0, w, h }, open::SIZE, capture::Format::Gray8));
        let at = see.chart.filter(|_| see.ago < u64::MAX).map(|c| open::At { t: see.now.saturating_sub(see.ago), chart: c.into(), x: see.x, y: see.y, z: see.z, turn: see.turn });
        let chests: Vec<open::Chest> = self.chests.iter().map(|c| open::Chest { id: &c.id, kind: c.kind, chart: &c.chart, x: c.x, y: c.y, z: c.z }).collect();
        let (which, again) = self.opening.look(see.now, read, at, &chests);
        if let Some(w) = &which { log(&format!("opened: {w:?}")); }
        let (taken, found) = match which {
            Some(Ok(id)) => (vec![id.to_string()], None),
            Some(Err(open::No::New(kind, a))) => (vec![], self.kinds[kind].clone().map(|kind| Found { kind, chart: a.chart, x: a.x, y: a.y, z: a.z, within: open::HAND })),
            _ => (vec![], None),
        };
        Told { taken, found, again, ..told }
    }

    fn plays(&mut self, who: Plays) -> Vec<String> { self.opening.plays(who) }
    fn opened(&mut self, shown: Option<&Shown>, _: &See) -> Told {
        self.left.clear();
        let Some(s) = shown else { return Told::default() };
        // As much of the picture as one 1080 high has.
        let (w, h) = ((s.area.w * 1080.0).round(), (s.area.h * 1080.0).round());
        let metres = s.metres * 1440.0 / 1080.0;
        let here: Vec<&Chest> = self.chests.iter().filter(|c| c.chart == s.chart && (c.x - s.x).abs() < metres * w as f64 / 2.0 && (c.y - s.y).abs() < metres * h as f64 / 2.0).collect();
        if here.is_empty() { return Told::default() }
        let Some(frame) = capture::look(s.area) else { return Told::default() };
        let (fw, fh) = frame.size();
        let px: Vec<u8> = frame.read(Cut { x: 0, y: 0, w: fw, h: fh }, (w as u32, h as u32), capture::Format::Rgba8).chunks_exact(4).map(|p| p[0].min(p[1]).min(p[2])).collect();
        let at: Vec<scan::Chest> = here.iter().map(|c| scan::Chest { x: (w as f64 / 2.0 + (c.x - s.x) / metres) as f32, y: (h as f64 / 2.0 + (c.y - s.y) / metres) as f32, sure: c.sure }).collect();
        let r = scan::read(&px, (w as usize, h as usize), (scan::REACH / metres) as f32, &at);
        if !r.circles.is_empty() || !r.left.is_empty() { log(&format!("detector: {} circles, {} chests left, {} collected", r.circles.len(), r.left.len(), r.taken.len())); }
        let ids = |of: &[usize]| of.iter().map(|&i| here[i].id.clone()).collect();
        self.left = ids(&r.left);
        Told { left: self.left.clone(), taken: ids(&r.taken), ..Told::default() }
    }
}

/// Where a tile begins, in metres.
fn corner(map: &str, i: f64, j: f64) -> (f64, f64) {
    let off = if map == OFF.0 { (OFF.1, OFF.2) } else { (0.0, 0.0) };
    (off.0 + (i - 1.0) * TILE, off.1 - j * TILE)
}
fn chart(map: &str, pictures: &str, tiles: &[String]) -> Option<Chart> {
    let of: Vec<(i32, i32)> = tiles.iter().filter_map(|t| { let mut n = t.split('_').skip(1).map(|n| n.parse().ok()); Some((n.next()??, n.next()??)) }).collect();
    let (x, y) = corner(map, 0.0, 0.0);
    let grid = |size: &str, wide: u32, how: &str| {
        let tiles: Vec<_> = of.iter().map(|(i, j)| (*i, -*j, format!("{}-{map}_{i}_{j}-{size}.webp", &pictures[..6.min(pictures.len())]), format!("{pictures}/{map}/{map}_{i}_{j}.png?x-oss-process=image/{how}format,webp"))).collect();
        Grid::of(&tiles, wide, TILE / wide as f64, x, y, 1.0)
    };
    Some(Chart { id: map.into(), floor: String::new(), small: grid("s", 256, "resize,w_256/")?, large: grid("l", 1024, ""), ..Chart::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use minimap::Game;
    use minimap::buoy::Settings;

    type Files = HashMap<String, Vec<u8>>;
    /// All that is read, made up as the map's servers have it: one place of each sort on the open world, and a map that nobody here has heard of.
    fn files() -> Files {
        let mut all: Files = HashMap::new();
        let mut put = |name: &str, v: json::Value| { all.insert(name.into(), v.to_string().into_bytes()); };
        let reply = |data: json::Value| json::json!({ "code": 200, "msg": "", "data": data });
        put("pictures.json", reply(json::json!("ABCDEF99")));
        put("tiles.json", reply(json::json!({ "8": ["8_0_0", "8_1_0", "8_5_0"], "906": ["906_0_0"], "913": ["913_1_0"] })));
        put("maps.json", reply(json::json!({ "state": [{ "id": 8, "name": "都在这" }, { "id": 906, "name": "罗伊冰原" }, { "id": 913, "name": "新地方" }], "country": [{ "id": 1, "name": "瑝珑" }, { "id": 4, "name": "罗伊冰原" }] })));
        put("ABCDEF-lands.json", json::json!([
            { "countryId": 4, "mapStateId": "5,6", "mapStateName": "拉海洛,冰原地表", "countrys": [{ "stateId": 906, "mapState": "5", "name": "星炬学院", "children": [{ "name": "峦岩肋", "stateId": 906, "xPosition": -1000.0, "yPosition": 2000.0 }] }] },
            { "countryId": 1, "mapStateId": "", "mapStateName": "", "countrys": [{ "stateId": 913, "mapState": "", "name": "新地方" }] },
        ]));
        let kind = |id: &str, name: &str| json::json!({ "id": id, "name": name });
        put("ABCDEF-kinds.json", json::json!([
            { "name": "收集物", "children": [kind("box", "朴素奇藏箱")] }, { "name": "探索", "children": [kind("door", "分层入口"), kind("boat", "码头"), kind("37", "烬潮之梦")] },
            { "name": "采集物", "children": [kind("urchin", "蒺藜海胆"), kind("twin", "蒺藜海胆")] }, { "name": "BOSS", "icon": "boss.png", "children": [kind("5", "无冠者"), kind("6", "罗蕾莱")] }, { "name": "敌人", "children": [kind("7", "先锋幼岩")] },
        ]));
        // The numbers in the addresses of the pictures say nothing.
        let places = |id: &str, name: &str, all: &[(&str, f64, &str, &str)]| json::json!({ "id": id, "name": name, "icon": "adminConfig/88/a.png", "location": all.iter().map(|(id, x, level, said)| json::json!({ "id": id, "x": x, "y": 10000.0, "level": level, "countryId": 1, "description": said })).collect::<Vec<_>>() });
        put("places-8.json", json::json!([
            places("box", "朴素奇藏箱", &[("1", -80000.0, "0", ""), ("2", -80000.0, "-1/80", "完成任务后"), ("3", 9e9, "0", "")]), places("37", "镜影流电之瞬", &[("4", 0.0, "0", "")]), places("urchin", "蒺藜海胆", &[("5", 0.0, "0", "")]), places("twin", "蒺藜海胆", &[("13", 0.0, "0", "")]), places("urchin", "蒺藜海胆", &[("5", 0.0, "0", "")]),
            places("5", "无冠者", &[("6", 0.0, "0", "很久以前")]), places("6", "罗蕾莱", &[("7", 0.0, "0", "仅在特定时段出现")]), places("7", "先锋幼岩", &[("8", 0.0, "0", "")]), places("boat", "码头", &[("9", 0.0, "0", "")]),
            places("door", "分层入口", &[("10", -80000.0, "-1000000/80", "新楼分层入口"), ("11", 80000.0, "0", "")]), places("99", "没见过的", &[("12", 0.0, "0", "")]),
        ]));
        for m in &MAPS[1..] { put(&format!("places-{m}.json"), json::json!([])); }
        for m in MAPS { put(&format!("ABCDEF-floors-{m}.json"), json::json!([])); }
        put("ABCDEF-floors-8.json", json::json!([{ "id": "80", "name": "新楼", "floors": [{ "id": "-1/80", "name": "新楼·上层", "sort": 1, "tiles": ["/80/T/-1/0_0.png"] }, { "id": "-2/80", "name": "新楼·下层", "sort": 2, "tiles": ["/80/T/-2/0_0.png"] }] }]));
        put("ABCDEF-floors-913.json", json::json!([]));
        put("ABCDEF-places-913.json", json::json!([places("box", "朴素奇藏箱", &[("20", 1000.0, "0", "")])]));
        all
    }
    fn read(files: &Files) -> (Wuwa, Made, json::Value) {
        let mut g = Wuwa::default();
        let m = g.read(&|f| files.get(f).cloned().ok_or("not there".into()), &Settings(vec![])).unwrap();
        let v = json::from_str(&m.places).unwrap();
        (g, m, v)
    }
    fn of<'a>(v: &'a json::Value, list: &str, id: &str) -> &'a json::Value { v[list].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap_or(&json::Value::Null) }

    #[test]
    fn what_the_map_has_new_is_there_by_itself() {
        let (_, m, v) = read(&files());
        // A building, a map, a kind.
        assert_eq!(v["charts"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap(), c["name"].as_str().unwrap_or(""), c["floor"].as_str().unwrap())).collect::<Vec<_>>(), [("8", "", ""), ("906", "拉海洛", ""), ("913", "新地方", ""), ("8:-1/80", "新楼", "上层"), ("8:-2/80", "新楼", "下层")]);
        assert_eq!((&of(&v, "places", "20")["area"], &of(&v, "areas", "913")["in"]), (&json::json!("913"), &json::json!("country-1")));
        assert_eq!((&of(&v, "kinds", "99")["group"], &of(&v, "kinds", "99")["name"], &of(&v, "kinds", "99")["aside"]), (&json::json!("其他"), &json::json!("没见过的"), &json::json!(true)));
        assert_eq!(v["names"], json::json!([{ "chart": "906", "x": -10.0, "y": 20.0, "text": "峦岩肋" }]));
        assert!(m.more.contains(&("ABCDEF-places-913.json".into(), "position/913/position.json".into())) && m.more.contains(&("ABCDEF-floors-8.json".into(), "layer/ABCDEF99/8/layer.json".into())));
    }
    #[test]
    fn a_kind_is_what_the_list_of_the_map_says() {
        let (g, m, v) = read(&files());
        let kind = |id: &str| of(&v, "places", id)["kind"].as_str().unwrap_or("");
        assert_eq!(["1", "4", "5", "13", "6", "7", "8", "9"].map(kind), ["box", OTHERS, "urchin", "urchin", "bosses", "bosses", "", ""]);
        assert_eq!((&of(&v, "places", "4")["name"], &of(&v, "places", "7")["name"]), (&json::json!("烬潮之梦"), &json::json!("罗蕾莱")));
        assert_eq!((&of(&v, "places", "6")["tip"], &of(&v, "places", "7")["tip"]), (&json::Value::Null, &json::json!("仅在特定时段出现")));
        assert_eq!((&of(&v, "kinds", "urchin")["again"], &of(&v, "kinds", "bosses")["aside"], &of(&v, "kinds", OTHERS)["aside"]), (&json::json!(true), &json::json!(true), &json::Value::Null));
        assert_eq!(m.left, ["not on the map: 分层入口, 1: nobody says where it leads", "not on the map: 敌人, 1: ordinary enemies", "not on the map: 朴素奇藏箱, 1: off the map", "not on the map: 码头, 1: landings"]);
        assert_eq!(g.chests.iter().map(|c| (c.chart.as_str(), c.sure)).collect::<Vec<_>>(), [("8", true), ("8", false), ("913", true)]);
    }
    #[test]
    fn a_place_names_its_floor_and_a_door_leads_to_all_of_a_building() {
        let (_, _, v) = read(&files());
        assert_eq!((&of(&v, "places", "2")["floor"], &of(&v, "places", "2")["at"]), (&json::json!("8:-1/80"), &json::json!("与任务有关")));
        assert_eq!(v["links"], json::json!([{ "from": "10", "to": "8:-1/80", "how": "door" }, { "from": "10", "to": "8:-2/80", "how": "door" }]));
        assert_eq!(v["lamps"], json::json!([{ "id": "10", "chart": "8", "x": -800.0, "y": 100.0, "sign": "door" }]), "that it is the way in is not said twice");
    }

    /// The files as they are on a day, in the folder WUWA under the names that the plugin gives them; they are not in this repository. All that the source has is
    /// here or left out with a reason, every floor is there with its picture, and in every building what lies on one floor is higher than what lies below.
    #[test]
    fn the_map_as_it_is() {
        let Ok(folder) = std::env::var("WUWA") else { return println!("not tested: WUWA names no folder with its files") };
        let file = |f: &str| std::fs::read(format!("{folder}/{f}")).map_err(|e| e.to_string());
        let from = std::time::Instant::now();
        let m = Wuwa::default().read(&file, &Settings(vec![])).unwrap();
        println!("read in {} ms, {} KB", from.elapsed().as_millis(), m.places.len() / 1024);
        if let Ok(to) = std::env::var("DUMP") { std::fs::write(to, &m.places).unwrap(); }
        let v: json::Value = json::from_str(&m.places).unwrap();
        let list = |k: &str| v[k].as_array().unwrap();
        // By chart and level, how high all lies of which that is known, enemies too.
        let (high, mut lies, mut source) = (heights(&String::from_utf8_lossy(&file("heights.inc").unwrap())), BTreeMap::<String, Vec<i32>>::new(), 0);
        for map in MAPS { for l in json::from_slice::<Vec<Kind>>(&file(&format!("places-{map}.json")).unwrap()).unwrap().into_iter().flat_map(|k| k.location) {
            source += 1;
            if let Some(z) = high.get(&l.id.parse().unwrap()) { lies.entry(floors::id(map, l.level.as_deref().unwrap_or(""))).or_default().push(*z); }
        } }
        let left: usize = m.left.iter().map(|l| l.rsplit(", ").next().unwrap().split(':').next().unwrap().parse::<usize>().unwrap()).sum();
        println!("{source} in the source, {} places, {} doors, {left} left out\n{}", list("places").len(), list("lamps").len(), m.left.join("\n"));
        assert_eq!(source, list("places").len() + list("lamps").len() + left);
        let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
        for p in list("places") { *groups.entry(of(&v, "kinds", p["kind"].as_str().unwrap())["group"].as_str().unwrap()).or_default() += 1; }
        assert_eq!(groups["探索"], 1140);
        println!("{groups:?}, {} names, {} on a floor, {} links", list("names").len(), list("places").iter().filter(|p| p["floor"].is_string()).count(), list("links").len());

        let floors: Vec<&json::Value> = list("charts").iter().filter(|c| c["under"].is_string()).collect();
        println!("{} floors", floors.len());
        assert_eq!((list("names").len(), list("lamps").len(), floors.len()), (220, 64, 116));
        assert!(floors.iter().all(|c| c["picture"].is_string() && c["within"].is_array()));
        let (mut above, mut wrong) = (None::<(&str, &str, i32)>, vec![]);
        for c in &floors {
            let (stack, id) = (c["stack"].as_str().unwrap(), c["id"].as_str().unwrap());
            let mut z = lies.remove(id).unwrap_or_default();
            z.sort();
            println!("{id} {} {}{} {:?}, {} places", c["name"], c["floor"], if c["above"] == true { " above" } else { "" }, z.get(z.len() / 2).map(|z| z / 100), list("places").iter().filter(|p| p["floor"] == c["id"]).count());
            let Some(&z) = z.get(z.len() / 2) else { continue };
            if let Some((_, id_above, higher)) = above.filter(|a| a.0 == stack) { if higher < z { wrong.push(format!("{id_above} lies at {higher}, and {id} below it at {z}")); } }
            above = Some((stack, id, z));
        }
        // What the sea has are no floors but zones, each somewhere else, and in the upper two lie three and ten places.
        assert!(wrong.iter().all(|w| w.starts_with("8:-1/78 ")), "{wrong:#?}");
        // Each door leads somewhere, and all that it leads to is there.
        for l in list("lamps") { println!("{} {} {}: {}", l["id"], l["words"], l["tip"], list("links").iter().filter(|k| k["from"] == l["id"]).map(|k| { let c = of(&v, "charts", k["to"].as_str().unwrap()); assert!(c.is_object()); format!("{} {}", c["name"], c["floor"]) }).collect::<Vec<_>>().join(", ")); }
        for p in list("places").iter().filter(|p| p["lies"].is_string()) { println!("{} {}", p["id"], p["lies"]); }
        for k in list("kinds") { println!("{} {} {}{}{}", k["id"], k["group"], k["name"], if k["again"] == true { " again" } else { "" }, if k["aside"] == true { " aside" } else { "" }); }
    }
}
