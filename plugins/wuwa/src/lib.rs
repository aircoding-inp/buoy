//! 《鸣潮》: the official map. The coordinates are the game's own, in centimetres, x to the east and y to the south; a tile of 1024 pixels
//! is 850 metres wide. Tiles are counted to the east and to the north, and the one at 0 begins a tile's width west of the middle.
mod floors;
mod notes;
mod open;
mod scan;
mod signs;
use minimap::buoy::{Corner, Cut, Settings, capture, json, log, touch};
use minimap::map::{Place, Places};
use minimap::{Arrow, Chart, Clue, Grid, Line, Look, Made, Open, See, Shown, Stroke, Told};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
struct Wuwa { chests: Vec<Chest>, left: Vec<String>, opening: open::Opening, shapes: Option<open::Shapes> }
/// `kind`: as in open::KINDS. `sure`: the detector would show it, if it were still there.
struct Chest { id: String, kind: Option<usize>, chart: &'static str, x: f64, y: f64, z: Option<f64>, sure: bool }
minimap::game!(Wuwa);

/// The photos of the official map: for each place its number, the name of the photo, and the day in that name with its ending in the last digit.
const PHOTOS: &[u8] = include_bytes!("photos.bin");
const PHOTO: usize = 28;
const ENDINGS: [&str; 4] = ["png", "jpg", "jpeg", "PNG"];
/// So large a picture has some 40 KB instead of 3.5 MB.
const SMALLER: &str = "?x-oss-process=image/resize,w_960/format,webp";
fn photo(id: u64) -> Option<String> {
    let of = |i: usize| u64::from_le_bytes(PHOTOS[i * PHOTO..i * PHOTO + 8].try_into().unwrap_or_default());
    let (mut from, mut to) = (0, PHOTOS.len() / PHOTO);
    while from < to { let i = (from + to) / 2; if of(i) < id { from = i + 1 } else { to = i } }
    if from * PHOTO >= PHOTOS.len() || of(from) != id { return None }
    let p = &PHOTOS[from * PHOTO + 8..][..PHOTO - 8];
    let day = u32::from_le_bytes(p[16..].try_into().ok()?);
    Some(format!("{}{:08}.{}{SMALLER}", p[..16].iter().map(|b| format!("{b:02x}")).collect::<String>(), day / 10, ENDINGS.get(day as usize % 10)?))
}
/// How high each place is, in centimetres: `{1251238781140373504ULL,0xcac5f4c3u,10815,Q::Near},`.
fn heights(text: &str) -> HashMap<u64, i32> {
    text.lines().filter_map(|l| { let mut p = l.strip_prefix('{')?.split(','); Some((p.next()?.strip_suffix("ULL")?.parse().ok()?, p.nth(1)?.parse().ok()?)) }).collect()
}
#[derive(Deserialize)]
struct Hidden { states: BTreeMap<String, Vec<String>> }

const TILE: f64 = 850.0;
/// Which maps have places, as places.txt fetches them.
const MAPS: [&str; 9] = ["8", "900", "902", "903", "905", "906", "909", "910", "912"];
/// The picture of 泰缇斯之底 lies beside its own places, so many metres to the west and to the south: 76 readings of what the game prints there
/// say 2.0 and 21.0, five icons on its own opened map 0.7 and 21.6. The open world and 906 were looked at in the same way and fit.
const OFF: (&str, f64, f64) = ("900", 1.5, -21.3);
/// The first is the open world: its areas are the countries, any other map is one of its own.
const WORLD: &str = "8";
/// The groups, by the number that the address of a kind's picture has. Of the puzzles those with a name for one of them only are left out.
const GROUPS: [(&str, &str, bool); 3] = [("61", "收集物", false), ("52", "探索", false), ("49", "采集物", true)];
const CHESTS: &str = "奇藏箱";
/// Nothing to be collected.
const NOT: [&str; 4] = ["分层入口", "贡多拉站台", "码头", "隐秘入口"];
/// Kinds with fewer places than this are put together, each place with the name of its kind: there are some forty of them.
const FEW: usize = 8;
const OTHERS: &str = "others";

#[derive(Deserialize)]
struct Reply<T> { code: i64, msg: String, data: Option<T> }
#[derive(Deserialize)]
struct Maps { state: Vec<Named>, country: Vec<Named> }
#[derive(Deserialize)]
struct Named { id: i64, name: String }
#[derive(Deserialize)]
struct Kind { #[serde(default)] icon: String, id: String, name: String, location: Vec<Location> }
#[derive(Deserialize)]
struct Location { id: String, x: f64, y: f64, #[serde(rename = "countryId", default)] country: Option<i64>, #[serde(default)] level: Option<String>, #[serde(rename = "gravityType", default)] gravity: i64, #[serde(default)] description: Option<String> }

impl minimap::Game for Wuwa {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(171.0, 160.0, 1.0)], outer: 113.0, inner: 34.0,
        // On foot, and on the motorcycle, where it shows twice as much.
        metres: &[0.664, 1.328], first: 2,
        // Halos and grey signs too. Hardly anything on the official map is as bright or as blue, and nothing as yellow or green.
        // Only the ground under water is as blue, a quarter of it, but as red as it is green, and that no sign is.
        sign: |[r, g, b]| { let (least, most) = (r.min(g).min(b), r.max(g).max(b)); (least >= 165 && most - least < 60) || r - b >= 60 || (b >= 150 && b - r >= 60 && (g - r).abs() >= 25) || (g >= 130 && g - r >= 60) },
        left: 0.74, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r >= 200 && g >= 165 && r - b >= 60, reach: 30.0, size: (150.0, 1500.0), within: None },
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
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "")];
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", "")];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.code, r.msg))
        }
        let pictures: String = data("pictures.json", file("pictures.json")?)?;
        let tiles: BTreeMap<String, Vec<String>> = data("tiles.json", file("tiles.json")?)?;
        let maps: Maps = data("maps.json", file("maps.json")?)?;
        // Both are the work of others and not part of the official map: without them he hears less, and that is all.
        let high = file("heights.inc").map(|b| heights(&String::from_utf8_lossy(&b))).unwrap_or_default();
        let hidden: HashSet<String> = file("hidden.json").ok().and_then(|b| json::from_slice::<Hidden>(&b).ok()).map(|h| h.states.into_values().flatten().collect()).unwrap_or_default();
        let mut all = Places::default();
        for c in &maps.country { all.area(&format!("country-{}", c.id), &c.name); }
        // A country with a map of its own as well is one area all the same.
        let country = |map: &str| maps.state.iter().find(|m| m.id.to_string() == map).and_then(|m| maps.country.iter().find(|c| c.name == m.name)).map(|c| format!("country-{}", c.id));
        for m in maps.state.iter().filter(|m| m.id.to_string() != WORLD && country(&m.id.to_string()).is_none()) { all.area(&m.id.to_string(), &m.name); }

        let (mut charts, mut kinds) = (vec![], vec![]);
        for map in MAPS {
            let Some(chart) = tiles.get(map).and_then(|t| chart(map, &pictures, t)) else { continue };
            let f = format!("places-{map}.json");
            let read: Vec<Kind> = json::from_slice(&file(&f)?).map_err(|e| format!("{f}: {e}"))?;
            // Much of it is not to be collected; it goes at once, for it is a lot.
            kinds.extend(read.into_iter().filter_map(|k| {
                let n = k.icon.split('/').nth(1).unwrap_or("");
                let g = GROUPS.iter().position(|g| g.0 == n && !NOT.contains(&k.name.as_str()))?;
                Some((g, map, k))
            }));
            charts.push(Chart { name: maps.state.iter().find(|m| map != WORLD && m.id.to_string() == map).map_or(String::new(), |m| m.name.clone()), ..chart });
        }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for (_, _, k) in &kinds { *count.entry(k.id.clone()).or_default() += k.location.len(); }
        kinds.sort_by_key(|(g, _, k)| (*g, !k.name.contains(CHESTS), usize::MAX - count[&k.id]));
        for (g, map, k) in kinds {
            let (_, group, again) = GROUPS[g];
            let few = count[&k.id] < FEW;
            if few { all.kind(OTHERS, "其他探索点", "探索", &k.icon, false); }
            else { all.kind(&k.id, &k.name, if k.name.contains(CHESTS) { "宝箱" } else { group }, &k.icon, again); }
            let Some(on) = charts.iter().find(|c| c.id == map).map(|c| &c.small) else { continue };
            for l in k.location {
                let (x, y) = (l.x / 100.0, l.y / 100.0);
                // Some lie far outside of everything.
                let p = on.pixel(x, y);
                if on.within((p.x.max(0.0) as u32, p.y.max(0.0) as u32), (1, 1)).next().is_none() { continue }
                let area = if map == WORLD { format!("country-{}", l.country.unwrap_or(0)) } else { country(map).unwrap_or(map.to_string()) };
                if map == WORLD && !maps.country.iter().any(|c| Some(c.id) == l.country) { all.area(&area, "其他"); }
                let said = l.description.unwrap_or_default();
                let layer = l.level.filter(|l| !l.is_empty() && l != "0").map(|l| floors::FLOORS.iter().find(|f| f.0 == map && f.1 == l).map_or("分层区域", |f| f.2));
                // Whether he has done the task nobody knows, so he hears of it before he sets out.
                let task = said.contains("任务").then_some("与任务有关");
                let gone = (k.name.contains(CHESTS) && said.contains("会消失")).then_some("主线后会消失");
                let unseen = hidden.contains(&l.id).then_some("测探仪扫不到");
                let at: Vec<&str> = layer.into_iter().chain(gone).chain(task).chain(unseen).collect();
                let number = l.id.parse().unwrap_or(0);
                // Where up is elsewhere a height says nothing.
                let z = high.get(&number).filter(|_| l.gravity <= 1).map(|z| *z as f64 / 100.0);
                if k.name.contains(CHESTS) {
                    // Where one stands behind a task or is won in a contest nobody knows whether it is there yet.
                    let sure = task.is_none() && gone.is_none() && unseen.is_none() && layer.is_none() && !["挑战", "委托", "剧情", "声骸", "显像"].iter().any(|w| said.contains(w));
                    self.chests.push(Chest { id: l.id.clone(), kind: open::KINDS.iter().position(|n| k.name.starts_with(n)), chart: map, x, y, z, sure });
                }
                all.place(Place { id: &l.id, kind: if few { OTHERS } else { &k.id }, name: if few { &k.name } else { "" }, area: &area, chart: map, x, y, z, at: &at.join(" · "), tip: &notes::tip(&said), photo: &photo(number).unwrap_or_default(), ..Place::default() });
            }
        }
        let below: Vec<Chart> = charts.iter().flat_map(|c| floors::charts(c, &pictures)).collect();
        charts.extend(below);
        Ok(all.made(charts))
    }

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
        let chests: Vec<open::Chest> = self.chests.iter().filter_map(|c| Some(open::Chest { id: &c.id, kind: c.kind?, chart: c.chart, x: c.x, y: c.y, z: c.z })).collect();
        let (which, again) = self.opening.look(see.now, read, at, &chests);
        if let Some(w) = &which { log(&format!("opened: {w:?}")); }
        Told { taken: which.and_then(Result::ok).map(str::to_string).into_iter().collect(), again, ..told }
    }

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
