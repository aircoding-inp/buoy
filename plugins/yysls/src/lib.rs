//! 《燕云十六声》. The ground is the official map's, cut into tiles as web maps are; the places are from the map that players keep up on 17173.
//! Lengths: 1 is about a metre. It was measured by the minimap, which shows 1.22 for each of its pixels in a picture 1080 high, and half of
//! that in towns and houses, on every map; and by what the game says of distances: 22 米 for 22, 31 米 for 28 seen from above.
mod ground;
mod kinds;
mod notes;
mod signs;
use kinds::{CAVE, KINDS, ODDITY};
use minimap::buoy::{Area, Corner, Cut, Settings, capture, far, json, log, touch};
use minimap::map::{Place, Places, Tile};
use minimap::{Arrow, Chart, Clue, Grid, Look, Made, Open, See, Told};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Default)]
struct Yysls { spots: Vec<Spot>, signs: signs::Signs, waits: u32, left: Vec<String> }
/// A place that the minimap has a sign for.
struct Spot { id: String, chart: &'static str, x: f64, y: f64 }
minimap::game!(Yysls);

/// Metres in a pixel of the small maps; the large ones are four times as fine.
const PER: f64 = 3.21616;
/// Places are told in pixels of this zoom, as those who draw web maps count them: the world is 2^13 tiles of 256 wide.
const ZOOM: u32 = 13;
const TILE: f64 = 256.0;

/// `folder`: of its tiles. `first`: the first tile both ways, and `across` how many there are, both at `ZOOM`. `zoom`: of the tiles of its
/// small map, each `wide` pixels there: that says how large the map is, for each is drawn as large as fits the page.
struct Map { id: &'static str, name: &'static str, folder: &'static str, first: i32, across: i32, zoom: u32, wide: u32, /// If caves are drawn beside it.
    ground: Option<&'static [u64; 64]> }
static MAPS: [Map; 6] = [
    Map { id: "qinghe", name: "清河", folder: "qinghe", first: 4064, across: 32, zoom: 10, wide: 256, ground: Some(&ground::QINGHE) },
    Map { id: "kaifeng", name: "开封", folder: "kaifeng", first: 4048, across: 64, zoom: 10, wide: 160, ground: Some(&ground::KAIFENG) },
    Map { id: "hexi", name: "河西", folder: "hexi-full", first: 4032, across: 64, zoom: 10, wide: 247, ground: Some(&ground::HEXI) },
    Map { id: "bujianshan", name: "不见山", folder: "bujianshan2", first: 4032, across: 64, zoom: 9, wide: 186, ground: None },
    Map { id: "hutuo", name: "滹沱", folder: "bujianshan-hutuo", first: 4032, across: 64, zoom: 9, wide: 192, ground: None },
    Map { id: "huanggong", name: "开封皇宫", folder: "huanggong", first: 4032, across: 64, zoom: 9, wide: 149, ground: None },
];
impl Map {
    /// Metres in a pixel at `ZOOM`.
    fn metres(&self) -> f64 { PER * self.wide as f64 / (TILE * (1 << (ZOOM - self.zoom)) as f64) }
    fn grid(&self, finer: u32) -> Option<Grid> {
        let zoom = self.zoom + finer;
        let (first, across) = (self.first >> (ZOOM - zoom), self.across >> (ZOOM - zoom));
        let tiles: Vec<_> = (0..across).flat_map(|j| (0..across).map(move |i| (i, j))).map(|(i, j)| self.tile(zoom, i + first, j + first, (i, j))).collect();
        Grid::of(&tiles, self.wide, PER / (1 << finer) as f64, 0.0, 0.0, TILE / self.wide as f64)
    }
    fn tile(&self, zoom: u32, x: i32, y: i32, at: (i32, i32)) -> (i32, i32, String, String) {
        (at.0, at.1, format!("{}-{zoom}-{y}_{x}.jpg", self.id), format!("{}/{zoom}/{y}_{x}.jpg", self.folder))
    }
    fn chart(&self) -> Option<Chart> { Some(Chart { id: self.id.into(), name: self.name.into(), small: self.grid(0)?, mid: Some(self.grid(1)?), large: Some(self.grid(2)?), ..Chart::default() }) }
    /// The caves have no picture and nobody is found in them: they lie on dark ground, one dark tile drawn as large as the map.
    fn below(&self) -> Option<Chart> {
        let all = self.grid(0)?;
        let Tile { name, address, .. } = all.tiles.first()?.clone();
        let small = Grid { tiles: vec![Tile { name, address, at: (0, 0), wide: all.size.0, high: all.size.0, light: 1.0, per: TILE / all.size.0 as f64 }], ..all };
        Some(Chart { id: format!("{}-below", self.id), name: format!("{}·地下", self.name), small, ..Chart::default() })
    }
}

/// A list of 17173, and how it lies on the map: `by` times the distance from the middle of the map, in pixels at `ZOOM`, and `off` further.
/// Found by where the minimaps on its photos say that they were taken (2026-12-30): half of these lie within 2 to 8 metres of their place.
struct List { of: u32, map: usize, by: (f64, f64), off: (f64, f64) }
const LISTS: [List; 8] = [
    List { of: 3000, map: 0, by: (1.0, 1.0), off: (-9.9, -10.2) },
    List { of: 3003, map: 1, by: (1.0, 1.0), off: (-16.3, -15.1) },
    List { of: 3004, map: 2, by: (1.3120, 1.3220), off: (-9146.6, -8643.4) },
    List { of: 3005, map: 2, by: (1.0726, 1.0853), off: (-5482.8, -5403.9) },
    List { of: 3006, map: 2, by: (1.0604, 1.0657), off: (-611.1, 277.3) },
    List { of: 3007, map: 3, by: (2.8807, 2.8205), off: (-14849.0, -14830.5) },
    List { of: 3008, map: 4, by: (2.7856, 2.7849), off: (-12212.7, -11040.5) },
    List { of: 3009, map: 5, by: (2.2385, 2.2391), off: (-9130.5, -9300.3) },
];
impl List {
    /// Metres on the map.
    fn at(&self, longitude: f64, latitude: f64) -> (f64, f64) {
        let map = &MAPS[self.map];
        let world = TILE * (1 << ZOOM) as f64;
        let (x, y) = ((longitude + 180.0) / 360.0 * world, (1.0 - latitude.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * world);
        let half = map.across as f64 * TILE / 2.0;
        let middle = map.first as f64 * TILE + half;
        (((x - middle) * self.by.0 + self.off.0 + half) * map.metres(), ((y - middle) * self.by.1 + self.off.1 + half) * map.metres())
    }
}

#[derive(Deserialize)]
struct Reply<T> { code: i64, #[serde(default)] message: String, data: Option<T> }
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
        ("御苑南", "御苑南"), ("御宛南", "御苑南"), ("御菀南", "御苑南"), ("鬼市子", "鬼市子"), ("无忧洞", "无忧洞"), ("达安村", "达安村"), ("雾隐", "雾隐之林")]),
    (3004, &[("马迷途", "马迷途"), ("金沙川", "金沙川"), ("阿依苏", "阿依苏"), ("迷津渡", "迷津渡")]),
    (3007, &[("墨城", "墨城"), ("碧水云涛", "碧水云涛"), ("晦谷", "晦谷"), ("绝障岭", "绝障岭"), ("卧星岩", "卧星岩"), ("流金坡", "流金坡"), ("扶摇峰", "扶摇峰"), ("千年渡", "千年渡")]),
    (3008, &[("耘丘", "耘丘"), ("栾城", "栾城"), ("封龙山", "封龙山")]),
];
const NEAR: f64 = 150.0;
/// 17173 writes some otherwise than the game does.
const WRITTEN: [(&str, &str); 1] = [("七阀坡", "七伐坡")];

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
    const LOOK: Look = Look {
        corner: Corner::TopLeft,
        // All of the interface becomes smaller with the width where a picture is higher than 16 to 9: this is 16 to 10.
        at: &[(162.7, 162.7, 1.0), (146.4, 146.4, 0.9)], outer: 90.0, inner: 22.0,
        // In the open; in towns and houses, where so little is shown that it is looked for on the map between.
        metres: &[0.915, 0.4575], first: 1,
        // Signs in colours, black ones and white ones: the map has none of these. With only the coloured ones left out, 78 of 189 pictures were
        // found, with all of them 88, and none wrong either way.
        sign: |p| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 50 || !(42..=246).contains(&minimap::light(p)),
        left: 0.3, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r > 165 && g > 140 && r - b > 45 && r - g < 60 && r >= g, reach: 27.0, size: (60.0, 420.0), within: None },
        open: Open { part: [-1060.0, -550.0, 2020.0, 1150.0], beside: None, metres: (0.4, 5.0), ground: None },
    };
    // On 18 pictures of seven players' phones, all 20 to 9: 398.5 and 157.5 pixels of 1080, and as large to 0.4 in 126. On one without a camera
    // in the screen it may lie further left.
    const PHONE: &'static [(f32, f32, f32)] = &[(451.0, 210.0, 1.238)];
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "https://ue.17173cdn.com/a/terra/icon/")];
    /// In towns: half as fine, 5 of 9 pictures were lost that are found when everything is tried. Of 774 pictures of known places 446 look most like
    /// some spot in a town: 96 of them pass this at the right one and none at a wrong one, also when the right map is left out.
    const AFAR: f64 = 26.0;
    const LEADS: (f32, f32) = (0.5, 0.15);
    /// Its maps are bright land on black: a shore with grass was 0.83 like 滹沱, 0.12 ahead. Five opened maps were 0.4 ahead and more.
    const AHEAD: f32 = 0.25;
    const PHOTOS: &'static [(&'static str, &'static str)] = &[("photos.txt", PHOTOS)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        fn data<T: serde::de::DeserializeOwned>(name: &str, b: Vec<u8>) -> Result<T, String> {
            let r: Reply<T> = json::from_slice(&b).map_err(|e| format!("{name}: {e}"))?;
            r.data.ok_or(format!("{name}: {} {}", r.code, r.message))
        }
        // Whoever took them stands with his number at the lower edge.
        let mut all = Places::default();
        all.shown = "0,0,1,0.955";
        all.rough = true;
        let mut charts: Vec<Chart> = MAPS.iter().filter_map(Map::chart).collect();
        for m in &MAPS { all.area(m.id, m.name); }
        for k in KINDS { all.kind(k.id, k.name, k.group, &if k.icon == 0 { String::new() } else { format!("https://ue.17173cdn.com/a/terra/icon/{}.png", kinds::BASE + k.icon) }, false); }
        let (mut known, mut left) = (HashSet::new(), 0);
        for list in &LISTS {
            let (map, name) = (&MAPS[list.map], format!("places-{}.json", list.of));
            let points: Vec<Point> = match json::from_slice(&file(&name)?) { Ok(p) => p, Err(_) => data(&name, file(&name)?)? };
            // Only two of the lists have regions.
            let f = format!("regions-{}.json", list.of);
            let regions: Vec<(String, Vec<(f64, f64)>)> = if list.map < 2 { regions(list, data(&f, file(&f)?)?) } else { vec![] };
            let points: Vec<(Point, f64, f64)> = points.into_iter().filter_map(|p| { let (x, y) = list.at(p.longitude?, p.latitude?); (x.is_finite() && y.is_finite()).then_some((p, x, y)) }).collect();
            let names = DISTRICTS.iter().find(|d| d.0 == list.of).map_or(&[][..], |d| d.1);
            let says = |p: &Point| district(names, p.title.as_deref().unwrap_or("")).or_else(|| district(names, p.description.as_deref().unwrap_or("")));
            let named: Vec<(&str, f64, f64)> = points.iter().filter_map(|(p, x, y)| Some((says(p)?, *x, *y))).collect();
            for (p, x, y) in &points {
                let (title, said) = (p.title.as_deref().unwrap_or(""), p.description.as_deref().unwrap_or(""));
                let Some(kind) = p.category_id.and_then(kinds::of) else { continue };
                if notes::junk(title, said) || notes::later_step(title) || notes::later_step(&said.chars().take(12).collect::<String>()) || !known.insert((kind.id, map.id, (x * 2.0) as i64, (y * 2.0) as i64)) { left += 1; continue }
                let side = map.across as f64 * TILE * map.metres();
                let below = map.ground.is_some_and(|g| !ground::is(g, x / side, y / side));
                if below && !charts.iter().any(|c| c.id.strip_suffix("-below") == Some(map.id)) { charts.extend(map.below()); }
                let region = regions.iter().find(|r| inside(&r.1, *x, *y)).map(|r| r.0.as_str()).or_else(|| says(p)).or_else(|| nearest(&named, *x, *y).filter(|_| !below));
                let area = match region {
                    Some(r) => { let id = format!("{}/{r}", map.id); all.area_in(&id, r, map.id); id }
                    None if below => { let id = format!("{}/", map.id); all.area_in(&id, "地下", map.id); id }
                    None => map.id.into(),
                };
                let called: Vec<&str> = regions.iter().map(|r| r.0.as_str()).chain(region).chain(names.iter().map(|n| n.0)).chain([map.name]).collect();
                let species = if kind.id == ODDITY { kinds::species(title, said) } else { "" };
                let own = if species.is_empty() { notes::name(title, &called) } else { species.into() };
                let own = if kind.name.contains(own.as_str()) { String::new() } else { own };
                let chest = kind.group == "宝箱";
                let winter = matches!(p.category_id, Some(c) if [102, 103].contains(&(c - kinds::BASE)));
                let at: Vec<&str> = [
                    (below || kind.id == CAVE).then_some("地下"), winter.then_some("冬日才有"),
                    (chest && (said.contains("不计数") || title.contains("不计数"))).then_some("不计入探索度"),
                    // Whether he has done the task nobody knows, so he hears of it before he sets out.
                    (chest && ["任务", "主线", "剧情", "通关"].iter().any(|w| said.contains(w))).then_some("与任务有关"),
                    Some(own.as_str()).filter(|n| chest && !n.is_empty()),
                ].into_iter().flatten().collect();
                if !below && kind.id == ODDITY { self.spots.push(Spot { id: p.id.to_string(), chart: map.id, x: *x, y: *y }); }
                let how = if kind.id == ODDITY { kinds::way(title, said) } else { "" };
                let mut said = notes::tip(title, said, &called);
                if !species.is_empty() && said.trim_end_matches(char::is_numeric) == species { said.clear(); }
                all.place(Place {
                    id: &p.id.to_string(), kind: kind.id, name: if chest { "" } else { &own }, area: &area, chart: &if below { format!("{}-below", map.id) } else { map.id.into() }, x: *x, y: *y,
                    at: &at.join(" · "), way: if how.is_empty() || said == own { "" } else { &said }, tip: if how.is_empty() { &said } else { how }, photo: &photo(p).unwrap_or_default(), ..Place::default()
                });
            }
        }
        log(&format!("{left} entries of 17173 are left out: no place, twice there, or a later step of one"));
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
        let forms = if touch() { Self::PHONE } else { Self::LOOK.at };
        let Some(px) = forms.iter().find_map(|form| {
            let frame = capture::look(minimap(*form))?;
            let (w, h) = frame.size();
            Some(frame.read(Cut { x: 0, y: 0, w, h }, (side, side), capture::Format::Rgba8)).filter(|px| signs::centred(px, Self::LOOK.arrow.is))
        }) else { return told };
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
    #[test]
    fn every_map_has_the_same_length_of_a_pixel() {
        for m in &MAPS {
            let (small, large) = (m.grid(0).unwrap(), m.grid(2).unwrap());
            assert_eq!((small.per, large.per), (PER, PER / 4.0));
            assert_eq!(small.size.0 * 4, large.size.0, "{}", m.id);
            // The first tile begins where the places are counted from.
            assert_eq!((small.x, small.y, large.x), (0.0, 0.0, 0.0));
            assert!((small.size.0 as f64 * PER - m.across as f64 * TILE * m.metres()).abs() < 0.01);
        }
        assert_eq!(MAPS[0].grid(0).unwrap().tiles[0].address, "qinghe/10/508_508.jpg");
    }
    #[test]
    fn a_place_lies_where_the_web_map_has_it() {
        // Its first tile begins there, and it ends at the equator.
        let (x, y) = LISTS[0].at(-1.40625, 0.0);
        assert!((x - LISTS[0].off.0 * MAPS[0].metres()).abs() < 1e-6 && (y - (32.0 * TILE + LISTS[0].off.1) * MAPS[0].metres()).abs() < 1e-6);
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
