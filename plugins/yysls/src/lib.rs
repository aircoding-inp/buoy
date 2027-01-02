//! 《燕云十六声》. The ground is the official map's, cut into tiles as web maps are; the places are from the map that players keep up on 17173,
//! and from the makers' map where that one has none.
//! Lengths: 1 is about a metre. It was measured by the minimap, which shows 1.22 for each of its pixels in a picture 1080 high, and half of
//! that in towns and houses, on every map; and by what the game says of distances: 22 米 for 22, 31 米 for 28 seen from above.
mod floors;
mod kinds;
mod labels;
mod notes;
mod official;
mod signs;
use kinds::{CAVE, KINDS, ODDITY, UNSORTED, WAY};
use minimap::buoy::{Area, Corner, Cut, Settings, capture, far, json};
use minimap::map::{Lies, Place, Places};
use minimap::{Arrow, Chart, Clue, Grid, Look, Made, Open, See, Shape, Told};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Default)]
struct Yysls { spots: Vec<Spot>, signs: signs::Signs, waits: u32, left: Vec<String> }
/// A place that the minimap has a sign for.
struct Spot { id: String, chart: String, x: f64, y: f64 }
minimap::game!(Yysls);

/// Metres in a pixel of the small maps; the large ones are four times as fine.
const PER: f64 = 3.21616;
/// Places are told in pixels of this zoom, as those who draw web maps count them: the world is 2^13 tiles of 256 wide.
const ZOOM: u32 = 13;
const TILE: f64 = 256.0;

/// Where the pictures of the ground are. The address has the day in it on which that page was made.
const GROUND: &str = "https://16.163.com/m/zt/20250124113117/data/map/";
/// `folder`: of its tiles. `first`: the first tile both ways, and `across` how many there are, both at `ZOOM`. `zoom`: of the tiles of its
/// small map, each `wide` pixels there: that says how large the map is, for each is drawn as large as fits the page. It is measured by the minimap:
/// `None` where there is no picture of the game with one yet. Such a ground is shown with its places, and nobody is looked for on it; the number
/// that belongs there is all it lacks.
struct Map { id: &'static str, name: &'static str, folder: &'static str, first: i32, across: i32, zoom: u32, wide: Option<u32> }
static MAPS: [Map; 11] = [
    Map { id: "qinghe", name: "清河", folder: "qinghe", first: 4064, across: 32, zoom: 10, wide: Some(256) },
    Map { id: "kaifeng", name: "开封", folder: "kaifeng", first: 4048, across: 64, zoom: 10, wide: Some(160) },
    Map { id: "huanggong", name: "开封皇宫", folder: "huanggong", first: 4032, across: 64, zoom: 9, wide: Some(149) },
    Map { id: "hexi", name: "河西", folder: "hexi-full", first: 4032, across: 64, zoom: 10, wide: Some(247) },
    Map { id: LIANGZHOU, name: "风催凉州", folder: "hexi-full-101", first: 4032, across: 64, zoom: 10, wide: Some(247) },
    Map { id: "bujianshan", name: "不见山", folder: "bujianshan2", first: 4032, across: 64, zoom: 9, wide: Some(186) },
    Map { id: "hutuo", name: "滹沱", folder: "bujianshan-hutuo", first: 4032, across: 64, zoom: 9, wide: Some(192) },
    Map { id: "jiangnan", name: "江南", folder: "jiangnan-5", first: 4032, across: 64, zoom: 10, wide: Some(235) },
    Map { id: "qingzhou", name: "青州", folder: "qingzhou-full", first: 4032, across: 64, zoom: 9, wide: None },
    Map { id: "weiyang", name: "未央城", folder: "weiyangcheng-chuan", first: 4032, across: 64, zoom: 9, wide: None },
    Map { id: "yaotai", name: "十二瑶台", folder: "weiyangcheng-12yaotai-2", first: 4032, across: 64, zoom: 9, wide: None },
];
/// 凉州 as it is while the winds rage: the same ground as in 河西, with places of its own. Nobody is looked for on it, for both pictures are too much
/// alike: of 21 minimaps from the 凉州 of 河西, 10 fit both within 0.1, and 3 the wrong one better by more. There he is found on 河西, at the same spot.
const LIANGZHOU: &str = "liangzhou";
/// As wide a tile is drawn while nobody has measured it: as that of 不见山, which the makers draw at the same zoom.
const UNMEASURED: u32 = 186;
impl Map {
    fn wide(&self) -> u32 { self.wide.unwrap_or(UNMEASURED) }
    /// Whether he is looked for on it.
    fn seen(&self) -> bool { self.wide.is_some() && self.id != LIANGZHOU }
    /// Metres in a pixel at `ZOOM`.
    fn metres(&self) -> f64 { PER * self.wide() as f64 / (TILE * (1 << (ZOOM - self.zoom)) as f64) }
    fn grid(&self, finer: u32) -> Option<Grid> {
        let zoom = self.zoom + finer;
        let (first, across) = (self.first >> (ZOOM - zoom), self.across >> (ZOOM - zoom));
        let tiles: Vec<_> = (0..across).flat_map(|j| (0..across).map(move |i| (i, j))).map(|(i, j)| self.tile(zoom, i + first, j + first, (i, j))).collect();
        Grid::of(&tiles, self.wide(), PER / (1 << finer) as f64, 0.0, 0.0, TILE / self.wide() as f64)
    }
    fn tile(&self, zoom: u32, x: i32, y: i32, at: (i32, i32)) -> (i32, i32, String, String) {
        (at.0, at.1, format!("{}-{zoom}-{y}_{x}.jpg", self.id), format!("{GROUND}{}/{zoom}/{y}_{x}.jpg", self.folder))
    }
    fn chart(&self) -> Option<Chart> {
        let own = Chart { id: self.id.into(), name: self.name.into(), ..Chart::default() };
        if !self.seen() { return Some(Chart { large: Some(self.grid(0)?), fine: Some(self.grid(2)?), ..own }) }
        Some(Chart { small: self.grid(0)?, mid: Some(self.grid(1)?), large: Some(self.grid(2)?), ..own })
    }
}

/// A list of 17173, and how it lies on the map: `by` times the distance from the middle of the map, in pixels at `ZOOM`, and `off` further.
/// Found by where the minimaps on its photos say that they were taken (2026-12-30): half of these lie within 2 to 8 metres of their place.
/// `east`: only what lies on this side of the middle of the world, if the list has two maps beside each other.
struct List { of: u32, map: &'static str, by: (f64, f64), off: (f64, f64), east: Option<bool> }
const LISTS: [List; 9] = [
    List { of: 3000, map: "qinghe", by: (1.0, 1.0), off: (-9.9, -10.2), east: None },
    List { of: 3003, map: "kaifeng", by: (1.0, 1.0), off: (-16.3, -15.1), east: None },
    List { of: 3004, map: "hexi", by: (1.3120, 1.3220), off: (-9146.6, -8643.4), east: None },
    List { of: 3005, map: "hexi", by: (1.0726, 1.0853), off: (-5482.8, -5403.9), east: Some(false) },
    List { of: 3005, map: LIANGZHOU, by: (1.0726, 1.0853), off: (-11846.8, -5421.9), east: Some(true) },
    List { of: 3006, map: "hexi", by: (1.0604, 1.0657), off: (-611.1, 277.3), east: None },
    List { of: 3007, map: "bujianshan", by: (2.8807, 2.8205), off: (-14849.0, -14830.5), east: None },
    List { of: 3008, map: "hutuo", by: (2.7856, 2.7849), off: (-12212.7, -11040.5), east: None },
    List { of: 3009, map: "huanggong", by: (2.2385, 2.2391), off: (-9130.5, -9300.3), east: None },
];
/// In pixels at `ZOOM`, from the top left of the world.
fn world(longitude: f64, latitude: f64) -> (f64, f64) {
    let all = TILE * (1 << ZOOM) as f64;
    ((longitude + 180.0) / 360.0 * all, (1.0 - latitude.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * all)
}
impl List {
    fn map(&self) -> &'static Map { MAPS.iter().find(|m| m.id == self.map).unwrap_or(&MAPS[0]) }
    /// Metres on the map.
    fn at(&self, longitude: f64, latitude: f64) -> (f64, f64) {
        let (map, (x, y)) = (self.map(), world(longitude, latitude));
        let half = map.across as f64 * TILE / 2.0;
        let middle = map.first as f64 * TILE + half;
        (((x - middle) * self.by.0 + self.off.0 + half) * map.metres(), ((y - middle) * self.by.1 + self.off.1 + half) * map.metres())
    }
    fn has(&self, longitude: f64) -> bool { self.east.is_none_or(|e| e == (longitude >= 0.0)) }
}

#[derive(Deserialize)]
struct Reply<T> { code: i64, #[serde(default, alias = "msg")] message: String, data: Option<T> }
fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
    let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
    r.data.ok_or(format!("{name}: {} {}", r.code, r.message))
}
#[derive(Deserialize)]
struct Point {
    id: u64, #[serde(default)] title: Option<String>, #[serde(default)] description: Option<String>, #[serde(default)] latitude: Option<f64>, #[serde(default)] longitude: Option<f64>,
    #[serde(default)] category_id: Option<u64>, #[serde(default)] image: Option<String>, #[serde(default)] images: Option<Vec<Option<String>>>,
}
#[derive(Deserialize)]
struct Region { #[serde(default)] title: Option<String>, #[serde(default)] coordinates: Vec<(String, String)> }

/// Of most ground there are no regions there, but many places begin with the name of theirs: by the list, how they are written and what they
/// are. What has none is where those nearest to it are. Of 634 around Kaifeng 95 in 100 would have been given theirs by the others.
const DISTRICTS: [(u32, &[(&str, &str)]); 4] = [
    (3003, &[("平野原", "平野原"), ("天上来", "天上来"), ("万胜镇", "万胜镇"), ("白马津", "白马津"), ("开封北郊", "开封北郊"), ("武成王庙", "武成王庙"), ("鸿沟古渠", "鸿沟古渠"), ("梓匠居", "梓匠居"), ("造像处", "造像处"), ("琵琶沟", "琵琶沟"),
        ("飞花渡", "飞花渡"), ("鱼柏川", "鱼柏川"), ("浮戏山", "浮戏山"), ("星隐野", "星隐野"), ("望淮南", "望淮南崖"), ("承恩镇", "承恩镇"), ("开封南郊", "开封南郊"), ("开封西郊", "开封西郊"), ("御苑北", "御苑北"), ("御宛北", "御苑北"), ("御菀北", "御苑北"),
        ("御苑南", "御苑南"), ("御宛南", "御苑南"), ("御菀南", "御苑南"), ("鬼市子", "鬼市子"), ("无忧洞", "无忧洞"), ("达安村", "达安村"), ("雾隐", "隐雾林"), ("隐雾", "隐雾林")]),
    (3004, &[("马迷途", "马迷途"), ("金沙川", "金沙川"), ("阿依苏", "阿依苏"), ("迷津渡", "迷津渡")]),
    (3007, &[("墨城旧址", "墨城旧址"), ("曲岸", "曲岸"), ("墨城", "墨城"), ("碧水云涛", "碧水云涛"), ("晦谷", "晦谷"), ("绝障岭", "绝嶂岭"), ("绝嶂岭", "绝嶂岭"), ("卧星岩", "卧星岩"), ("流金坡", "流金坡"), ("扶摇峰", "扶摇峰"), ("千年渡", "千年渡")]),
    (3008, &[("耘丘", "耘丘"), ("栾城", "栾城"), ("封龙山", "封龙山"), ("滹沱南岸", "滹沱南岸")]),
];
const NEAR: f64 = 150.0;
/// 17173 writes some otherwise than the game does.
const WRITTEN: [(&str, &str); 2] = [("七阀坡", "七伐坡"), ("雾隐之林", "隐雾林")];

/// Two districts had another id up to 0.3.6. One that is a part of what is still there is not among these: whoever switches that off later means only that.
const WAS: [(&str, &str); 2] = [("kaifeng/隐雾林", "kaifeng/雾隐之林"), ("bujianshan/绝嶂岭", "bujianshan/绝障岭")];

const ICONS: &str = "https://ue.17173cdn.com/a/terra/icon/";
const PHOTOS: &str = "https://i.17173cdn.com/gdthue/";
/// So large a picture has some 200 KB instead of 3 MB.
const SMALLER: &str = "!a-3-960x.webp";
/// Only what lies where 17173 keeps the pictures that players send in: there are other addresses on the list, and nobody knows what for.
fn photo(p: &Point) -> Option<String> {
    let all = p.images.iter().flatten().flatten().chain(&p.image);
    all.map(|a| a.trim_start_matches("https:").trim_start_matches("http:")).filter_map(|a| a.strip_prefix(PHOTOS.trim_start_matches("https:"))).find(|a| {
        a.chars().all(|c| c.is_ascii_alphanumeric() || "/_-.=".contains(c)) && !a.contains("..") && [".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| a.to_ascii_lowercase().ends_with(e))
    }).map(|a| format!("{PHOTOS}{a}{SMALLER}"))
}

impl minimap::Game for Yysls {
    const MAP: &'static str = "17173 地图";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomLeft, x: 0.0, y: 21.0, long: 10 }];
    const LOOK: Look = Look {
        corner: Corner::TopLeft,
        // All of the interface becomes smaller with the width where a picture is higher than 16 to 9: this is 16 to 10.
        at: &[(162.7, 162.7, 1.0), (146.4, 146.4, 0.9)], outer: 90.0, inner: 22.0,
        // In the open; in towns and houses, where so little is shown that it is looked for on the map between.
        metres: &[0.915, 0.4575], first: 1,
        // Signs in colours, black ones and white ones: the map has none of these. With only the coloured ones left out, 78 of 189 pictures were
        // found, with all of them 88, and none wrong either way.
        sign: |p| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 50 || !(42..=246).contains(&minimap::light(p)),
        left: 0.3, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        arrow: Arrow { shapes: &[
            Shape { parts: &[&[(0.0, -13.5), (11.2, 11.6), (0.0, 6.2), (-11.2, 11.6)]], edge: 2.0, light: |[r, g, b]| r.max(g).max(b), points: true },
        ], reach: 27.0, within: None },
        open: Open { part: [-1060.0, -550.0, 2020.0, 1150.0], beside: None, metres: (0.4, 5.0), ground: None },
    };
    // On 18 pictures of seven players' phones, all 20 to 9: 398.5 and 157.5 pixels of 1080, and as large to 0.4 in 126. On one without a camera
    // in the screen it may lie further left.
    const PHONE: &'static [(f32, f32, f32)] = &[(451.0, 210.0, 1.238)];
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", ICONS)];
    const SMALL: &'static [(&'static str, &'static str)] = &[("small.txt", GROUND), ("caves-small.txt", floors::FROM)];
    const LARGE: &'static [(&'static str, &'static str)] = &[("large.txt", GROUND), ("caves.txt", floors::FROM)];
    /// In towns: half as fine, 5 of 9 pictures were lost that are found when everything is tried. Of 774 pictures of known places 446 look most like
    /// some spot in a town: 96 of them pass this at the right one and none at a wrong one, also when the right map is left out.
    const AFAR: f64 = 26.0;
    const LEADS: (f32, f32) = (0.5, 0.15);
    /// Its maps are bright land on black: a shore with grass was 0.83 like 滹沱, 0.12 ahead. Five opened maps were 0.4 ahead and more.
    const AHEAD: f32 = 0.25;
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", PHOTOS)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        // Whoever took them stands with his number at the lower edge.
        let mut all = Places::default();
        all.shown = "0,0,1,0.955";
        all.rough = true;
        let charts: Vec<Chart> = MAPS.iter().filter_map(Map::chart).chain(floors::CAVES.iter().flat_map(floors::Cave::charts)).collect();
        for m in &MAPS { all.area(m.id, m.name); }
        for (id, old) in WAS { all.was(id, old); }
        for c in floors::CAVES.iter().filter(|c| c.lies.is_none()) {
            all.area_in(c.id, c.name, c.map);
            // A few were regions of the land above, and all else below it was one area.
            for old in [c.name, ""] { all.was(c.id, &format!("{}/{old}", c.map)); }
        }
        for k in KINDS { all.kind(k.id, k.name, k.group, &if k.icon == 0 { String::new() } else { format!("{ICONS}{}.png", kinds::BASE + k.icon) }, false); }
        for k in [WAY, UNSORTED] { all.aside(k); }
        let mut known = HashSet::new();
        for list in &LISTS {
            let (map, name) = (list.map(), format!("places-{}.json", list.of));
            let points: Vec<Point> = match json::from_slice(&file(&name)?) { Ok(p) => p, Err(_) => data(&name, file(&name)?)? };
            // Only two of the lists have regions, and there the caves are some too.
            let f = format!("regions-{}.json", list.of);
            let mut regions: Vec<(String, Vec<(f64, f64)>)> = if list.of < 3004 { regions(list, data(&f, file(&f)?)?) } else { vec![] };
            regions.retain(|r| !floors::CAVES.iter().any(|c| c.name == r.0));
            for (r, edge) in &regions {
                let id = format!("{}/{r}", map.id);
                all.area_in(&id, r, map.id);
                all.shape(&id, map.id, &edge.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>());
            }
            let names = DISTRICTS.iter().find(|d| d.0 == list.of).map_or(&[][..], |d| d.1);
            let says = |p: &Point| district(names, p.title.as_deref().unwrap_or("")).or_else(|| district(names, p.description.as_deref().unwrap_or("")));
            let nowhere = points.iter().filter(|p| p.longitude.is_none() || p.latitude.is_none()).count();
            if list.east != Some(true) { all.left("17173", nowhere, "lies nowhere"); }
            let points: Vec<(Point, f64, f64, Option<floors::Below>)> = points.into_iter().filter_map(|p| {
                let (long, lat) = (p.longitude?, p.latitude?);
                if !list.has(long) { return None }
                let ((x, y), (left, top)) = (list.at(long, lat), world(long, lat));
                let below = floors::below(list.of, left, top);
                Some((p, x, y, below))
            }).collect();
            let named: Vec<(&str, f64, f64)> = points.iter().filter(|p| p.3.is_none()).filter_map(|(p, x, y, _)| Some((says(p)?, *x, *y))).collect();
            for (p, x, y, below) in &points {
                let (title, said) = (p.title.as_deref().unwrap_or(""), p.description.as_deref().unwrap_or(""));
                let kind = match kinds::of(p.category_id.unwrap_or_default()) { Ok(k) => k, Err((name, why)) => { all.left(name, 1, why); continue } };
                // Those with a map of their own lie on it, and the one that is known lies on the ground, on its floor.
                let own = below.as_ref().filter(|b| b.cave.lies.is_none());
                let (x, y) = below.as_ref().map_or((*x, *y), |b| (b.x, b.y));
                let chart = own.map_or(map.id.to_string(), |b| b.cave.chart(b.floor));
                let floor = below.as_ref().filter(|b| b.cave.lies.is_some()).map_or(String::new(), |b| b.cave.chart(b.floor));
                let why = if notes::junk(title, said) { "no player wrote it" } else if notes::later_step(title) || notes::later_step(&said.chars().take(12).collect::<String>()) { "a later step of another one" } else if !known.insert((kind.id, chart.clone(), (x * 2.0) as i64, (y * 2.0) as i64)) { "twice there" } else { "" };
                if !why.is_empty() { all.left(kind.name, 1, why); continue }
                if kind.id == UNSORTED && notes::door(title, said) {
                    all.lamp(&p.id.to_string(), &chart, x, y, "door", title.replace(['【', '】'], " ").trim(), &notes::tip(title, said, &[]));
                    continue
                }
                let region = if own.is_some() { None } else { regions.iter().find(|r| inside(&r.1, x, y)).map(|r| r.0.as_str()).or_else(|| says(p)).or_else(|| nearest(&named, x, y)).or_else(|| labels::nearest(map.id, x, y)) };
                let area = match (own, region) {
                    (Some(b), _) => b.cave.id.into(),
                    (_, Some(r)) => { let id = format!("{}/{r}", map.id); all.area_in(&id, r, map.id); id }
                    _ => map.id.into(),
                };
                let called: Vec<&str> = regions.iter().map(|r| r.0.as_str()).chain(region).chain(below.as_ref().map(|b| b.cave.name)).chain(names.iter().map(|n| n.0)).chain([map.name]).collect();
                let species = if kind.id == ODDITY { kinds::species(title, said) } else { "" };
                let own = if species.is_empty() { notes::name(title, &called) } else { species.into() };
                let own = if kind.name.contains(own.as_str()) { String::new() } else { own };
                let chest = kind.group == "宝箱";
                let winter = matches!(p.category_id, Some(c) if [102, 103].contains(&(c - kinds::BASE)));
                let at: Vec<&str> = [
                    winter.then_some("冬日才有"),
                    (chest && (said.contains("不计数") || title.contains("不计数"))).then_some("不计入探索度"),
                    // Whether he has done the task nobody knows, so he hears of it before he sets out.
                    (chest && ["任务", "主线", "剧情", "通关"].iter().any(|w| said.contains(w))).then_some("与任务有关"),
                    Some(own.as_str()).filter(|n| chest && !n.is_empty()),
                ].into_iter().flatten().collect();
                if kind.id == ODDITY && floor.is_empty() { self.spots.push(Spot { id: p.id.to_string(), chart: chart.clone(), x, y }); }
                let how = if kind.id == ODDITY { kinds::way(title, said) } else { "" };
                let mut said = notes::tip(title, said, &called);
                if !species.is_empty() && said.trim_end_matches(char::is_numeric) == species { said.clear(); }
                all.place(Place {
                    id: &p.id.to_string(), kind: kind.id, name: if chest { "" } else { &own }, area: &area, chart: &chart, floor: &floor, x, y,
                    // These are below the ground, and in which cave nobody says.
                    lies: (kind.id == CAVE && below.is_none()).then_some(Lies::Below),
                    at: &at.join(" · "), way: if how.is_empty() || said == own { "" } else { &said }, tip: if how.is_empty() { &said } else { how }, photo: &photo(p).unwrap_or_default(), ..Place::default()
                });
            }
        }
        // Its answers are not needed: when its number holds no longer, those grounds are without places and all else is there.
        for (of, id) in official::GROUNDS {
            let Some(map) = MAPS.iter().find(|m| m.id == id) else { continue };
            match file(&format!("official-{of}.json")).and_then(|b| official::read(map, of, b, file("official-regions.json").unwrap_or_default(), &mut all)) {
                Ok(spots) => self.spots.extend(spots),
                Err(e) => all.left(map.name, 1, &format!("no places: {e}")),
            }
        }
        Ok(all.made(charts))
    }

    const CLUES: &'static [Clue] = &[signs_in(Self::LOOK.at[0])];
    const PHONE_CLUES: &'static [Clue] = &[signs_in(Self::PHONE[0])];
    /// What the minimap has a sign for is still there. That a sign is missing says nothing: the game shows some only at times.
    fn clue(&mut self, _: &str, see: &See) -> Told {
        let mut told = Told::default();
        // The minimap has changed, and he may be found on it in a moment. Till then, and for a while where he stands, what was read holds.
        let Some(chart) = see.chart.filter(|_| see.ago <= 300 && see.metres > 0.0) else {
            self.waits += 1;
            if self.waits <= 12 { told.again = Some(250); }
            if see.ago > 10_000 { self.left.clear(); }
            told.left = self.left.clone();
            return told
        };
        self.waits = 0;
        let side = signs::SIDE as u32;
        let Some(frame) = (see.arrow)().and_then(|form| capture::look(minimap(form))) else { return told };
        let (w, h) = frame.size();
        let px = frame.read(Cut { x: 0, y: 0, w, h }, (side, side), capture::Format::Rgba8);
        let metres = see.metres * 1440.0 / 1080.0;
        for s in self.signs.read(&px) {
            let (x, y) = (see.x + s.x as f64 * metres, see.y + s.y as f64 * metres);
            let Some(id) = of(&self.spots, chart, x, y) else { continue };
            told.left.push(id.into());
        }
        self.left = told.left.clone();
        told
    }
}

/// All of the minimap that lies so on the screen.
const fn minimap((x, y, size): (f32, f32, f32)) -> Area {
    let half = signs::SIDE as f32 / 2.0 / 1080.0 * size;
    Area { origin: Corner::TopLeft, x: x / 1440.0 - half, y: y / 1440.0 - half, w: 2.0 * half, h: 2.0 * half }
}
const fn signs_in(form: (f32, f32, f32)) -> Clue { Clue { id: "signs", at: minimap(form), every: 1000, change: 0.02, still: 0 } }
/// How far a sign may lie from its place, and how much further the next one has to be, in metres.
const OFF: f64 = 12.0;
const NEXT: f64 = 8.0;
fn of<'a>(spots: &'a [Spot], chart: &str, x: f64, y: f64) -> Option<&'a str> {
    let mut near: Vec<(f64, &Spot)> = spots.iter().filter(|s| s.chart == chart).map(|s| (far(s.x - x, s.y - y), s)).filter(|s| s.0 < OFF + NEXT).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let best = near.first().filter(|b| b.0 <= OFF)?;
    near.get(1).is_none_or(|n| n.0 > best.0 + NEXT).then_some(&best.1.id)
}

fn regions(list: &List, all: Vec<Region>) -> Vec<(String, Vec<(f64, f64)>)> {
    all.into_iter().filter_map(|r| {
        let title = r.title.filter(|t| !notes::junk(t, "") && !t.is_empty())?;
        let shape: Vec<(f64, f64)> = r.coordinates.iter().filter_map(|(x, y)| Some(list.at(x.parse().ok()?, y.parse().ok()?))).collect();
        (shape.len() > 2).then(|| (WRITTEN.iter().find(|w| w.0 == title).map_or(title, |w| w.1.into()), shape))
    }).collect()
}
fn inside(shape: &[(f64, f64)], x: f64, y: f64) -> bool {
    let from = shape.iter().skip(shape.len() - 1).chain(shape);
    from.zip(shape).filter(|((a, b), (c, d))| (*b > y) != (*d > y) && x < (a - c) * (y - d) / (b - d) + c).count() % 2 == 1
}
fn district(names: &[(&'static str, &'static str)], t: &str) -> Option<&'static str> { let t = t.trim_start_matches(['【', ' ']); names.iter().find(|c| t.starts_with(c.0)).map(|c| c.1) }
/// Of the five nearest that have a name; the nearer one is the more it says.
fn nearest(named: &[(&'static str, f64, f64)], x: f64, y: f64) -> Option<&'static str> {
    let mut near: Vec<(f64, &str)> = named.iter().map(|n| (far(n.1 - x, n.2 - y), n.0)).filter(|n| n.0 < NEAR).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(5);
    let says = |name: &str| near.iter().filter(|n| n.1 == name).map(|n| 1.0 / (n.0 + 5.0)).sum::<f64>();
    near.iter().map(|n| n.1).max_by(|a, b| says(a).total_cmp(&says(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(images: &[&str]) -> Point { Point { id: 1, title: None, description: None, latitude: None, longitude: None, category_id: None, image: None, images: Some(images.iter().map(|i| Some(i.to_string())).collect()) } }

    #[test]
    fn only_photos_of_players_are_fetched() {
        assert_eq!(photo(&point(&["http://127.0.0.1:81/a.jpg", "//i.17173cdn.com/gdthue/YWx/terra/a_b.jpg"])).as_deref(), Some("https://i.17173cdn.com/gdthue/YWx/terra/a_b.jpg!a-3-960x.webp"));
        for bad in ["//i.17173cdn.com/gdthue/../x.jpg", "//i.17173cdn.com/gdthue/x.php?m=1", "//elsewhere/gdthue/x.jpg", "//i.17173cdn.com/gdthue/x\ty.jpg"] { assert_eq!(photo(&point(&[bad])), None, "{bad}"); }
    }
    /// Else a district that he has switched off would be on again.
    #[test]
    fn an_old_id_is_said_of_a_district_that_there_is() {
        for (id, _) in WAS {
            let (map, name) = id.split_once('/').unwrap();
            assert!(LISTS.iter().filter(|l| l.map == map).any(|l| DISTRICTS.iter().any(|d| d.0 == l.of && d.1.iter().any(|n| n.1 == name))), "{id}");
        }
    }
    #[test]
    fn every_map_has_the_same_length_of_a_pixel() {
        for m in &MAPS {
            let (small, large) = (m.grid(0).unwrap(), m.grid(2).unwrap());
            assert_eq!((small.per, large.per), (PER, PER / 4.0));
            assert_eq!(small.size.0 * 4, large.size.0, "{}", m.id);
            // The first tile begins where the places are counted from.
            assert_eq!((small.x, small.y, large.x), (0.0, 0.0, 0.0));
            assert!((small.size.0 as f64 * PER - m.across as f64 * TILE * m.metres()).abs() < 0.01);
            let c = m.chart().unwrap();
            assert_eq!((c.compared(), c.picture().is_some()), (m.seen(), true), "{}", m.id);
        }
        assert_eq!(MAPS[0].grid(0).unwrap().tiles[0].address, format!("{GROUND}qinghe/10/508_508.jpg"));
    }
    /// A wrong place is worse than none: only what was measured is compared with the minimap.
    #[test]
    fn nobody_is_looked_for_on_a_ground_that_was_not_measured() {
        for m in MAPS.iter().filter(|m| m.wide.is_none()) { assert!(!m.chart().unwrap().compared(), "{}", m.id); }
        assert_eq!(MAPS.iter().filter(|m| m.seen()).map(|m| m.id).collect::<Vec<_>>(), ["qinghe", "kaifeng", "huanggong", "hexi", "bujianshan", "hutuo", "jiangnan"]);
        // The same ground twice: a mark lies on both at the same spot.
        let of = |id: &str| MAPS.iter().find(|m| m.id == id).unwrap();
        assert_eq!(of("hexi").metres(), of(LIANGZHOU).metres());
    }
    #[test]
    fn a_place_lies_where_the_web_map_has_it() {
        // Its first tile begins there, and it ends at the equator.
        let (x, y) = LISTS[0].at(-1.40625, 0.0);
        assert!((x - LISTS[0].off.0 * LISTS[0].map().metres()).abs() < 1e-6 && (y - (32.0 * TILE + LISTS[0].off.1) * LISTS[0].map().metres()).abs() < 1e-6);
    }
    /// 风催凉州 lies beside the rest of its list, and on its own map where the same ground lies on that of 河西.
    #[test]
    fn two_maps_of_one_list_are_told_apart() {
        let two: Vec<&List> = LISTS.iter().filter(|l| l.of == 3005).collect();
        assert_eq!((two[0].map, two[1].map), ("hexi", LIANGZHOU));
        for long in [-0.5, 0.0, 0.5] { assert_eq!(two.iter().filter(|l| l.has(long)).count(), 1); }
        assert!(LISTS.iter().all(|l| l.map().id == l.map));
    }
    #[test]
    fn a_region_is_what_its_edge_goes_around() {
        let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (4.0, 4.0), (4.0, 10.0), (0.0, 10.0)];
        assert!(inside(&l, 2.0, 8.0) && inside(&l, 8.0, 2.0) && !inside(&l, 8.0, 8.0) && !inside(&l, -1.0, 2.0));
        assert_eq!(district(DISTRICTS[0].1, "【平野原·宝箱】"), Some("平野原"));
        assert_eq!(nearest(&[("平野原", 0.0, 0.0), ("天上来", 50.0, 0.0), ("天上来", 60.0, 0.0)], 5.0, 0.0), Some("平野原"));
        assert_eq!(nearest(&[("平野原", 0.0, 0.0)], 500.0, 0.0), None);
    }
}
