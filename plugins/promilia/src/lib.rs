//! 《蓝色星原：旅谣》: 素素地图 has its maps, its places with their heights, and what the game's own exploration panel counts. The game's
//! coordinates are metres, x to the east, y up and z to the north. A map says itself how large it is and what lies in its middle, so a new one
//! needs nothing here, unless its minimap shows it in another scale than those in `METRES`.
mod ground;
mod signs;
mod table;
mod tips;
use minimap::buoy::json::Value;
use minimap::buoy::capture::{self, Format};
use minimap::buoy::{Area, Corner, Cut, Settings, log};
use minimap::map::{Lies, Place, Places};
use minimap::heights::Heights;
use minimap::{Arrow, Chart, Clue, Grid, Look, Made, Open, See, Shape, Told};
use signs::{Kind, Shapes, Spot as Sign};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use table::{File, Row, rows};

/// `signs`: what the minimap shows with a sign. `shapes`: made when the first is looked for. `missed`: signs that one look did not find, and
/// where he was then: one more from elsewhere, and it is certain.
#[derive(Default)]
struct Promilia { signs: Vec<Shows>, shapes: Option<Shapes>, missed: HashMap<usize, (f64, f64)>, told: HashSet<usize>, /// Metres in a pixel of the minimap, by chart.
    scales: HashMap<String, f64> }
struct Shows { id: String, chart: String, x: f64, y: f64, kind: Kind, area: u64, leaves: bool }
minimap::game!(Promilia);
/// The arrow while it points up.
const KITE: &[(f32, f32)] = &[(0.0, -13.8), (8.1, 4.8), (0.0, 11.6), (-8.1, 4.8)];

/// The part of a picture 1440 high that has the minimap in it, on a PC as on a phone.
const SIGNS: [f64; 4] = [80.0, 50.0, 328.0, 319.0];
/// A position older than this, in milliseconds, is not where he is.
const NOW: u64 = 2500;
/// So far apart, in metres, the two looks have to be: what hid a sign in the one does not in the other.
const APART: f64 = 4.0;

/// So many pixels of its own map the game shows in one of a picture 1440 high.
const ZOOM: f64 = 1.695;
/// That is so many metres: 新芽山谷 has 8192 for 2100 m,
/// 弗利斯城邦 as many for 2500 m, 夏露露村 2048 for 350 m.
const METRES: [f64; 3] = [0.4345, 0.5173, 0.2897];
/// Metres in a pixel of our two grids, which have to be the same for all charts: whatever a picture has is drawn in these.
const SMALL: f64 = 1.25;
const LARGE: f64 = 0.3125;
/// The whole map as one picture is so wide.
const BASE: f64 = 2048.0;
/// The player's home is a map as well; there is nothing on it.
const WORLD: u64 = 1;

/// How a kind counts: what is there once, what grows again, and what the player has to switch on.
#[derive(Clone, Copy, PartialEq)]
enum Goes { Once, Again, Aside }
/// The kinds as the player sees them, with their group. The first eight are those that the game's exploration panel counts; `device` is what stands
/// about like those but is not in it. What the file has besides becomes a kind of its own, called as the site calls it.
const KINDS: [(&str, &str, &str, Goes); 18] = [
    ("puzzle", "奇波解谜", "探索度", Goes::Once), ("challenge", "探索挑战", "探索度", Goes::Once), ("wumi", "乌咪", "探索度", Goes::Once), ("oculus", "星律", "探索度", Goes::Once), ("scenic", "拍照点", "探索度", Goes::Once),
    ("node", "星脉节点", "探索度", Goes::Once), ("build", "野外采集建筑", "探索度", Goes::Once), ("boss", "强敌", "探索度", Goes::Once),
    ("chest", "固定宝箱", "宝箱", Goes::Once), ("reading", "阅读物", "其他", Goes::Once), ("repair", "修复建筑", "其他", Goes::Once), ("device", "其他机关", "其他", Goes::Once),
    ("daily", "每日随机宝箱", "每日", Goes::Again), ("egg", "奇波蛋", "每日", Goes::Again), ("gather", "", "采集物", Goes::Again),
    ("duel", "奇波对决", "挑战", Goes::Aside), ("abyss", "日渡尘影", "挑战", Goes::Aside), ("way", "传送点", "传送", Goes::Aside),
];
/// So near to one that the panel counts, in metres, another one of its family that it does not count is the same.
const SAME: f64 = 20.0;
const SCENIC: &str = "拍照点";
const ALTAR: &str = "辉印祭坛";
/// So far around a place the ground is looked at, and by so much it has to lie higher or lower for the player to hear of it, in metres.
const AROUND: f64 = 30.0;
const HIGH: f64 = 8.0;

/// `x`, `z`: its middle; `size`: how wide it is. `per`: metres in a pixel of the minimap. `turned`: the game draws it with north below.
struct Map { id: u64, name: String, x: f64, z: f64, size: f64, per: f64, turned: bool, panel: bool }
impl Map {
    fn sign(&self) -> f64 { if self.turned { -1.0 } else { 1.0 } }
    /// On its chart, as the game draws it: x to the right, y down.
    fn at(&self, x: f64, z: f64) -> (f64, f64) { (self.x + self.sign() * (x - self.x), -self.z - self.sign() * (z - self.z)) }
    fn away(&self, x: f64, z: f64) -> String { tips::away(self.sign() * x, self.sign() * z) }
}
/// `family`: the kind it has in the file. `counted`: the area whose panel counts it, and `of` how many that wants out of how many places, if not all.
/// `lies`: how far above the ground, if it is not on it.
struct Spot { family: usize, row: Row, map: usize, x: f64, y: Option<f64>, z: f64, counted: Option<u64>, of: Option<(u64, u64)>, lies: Option<f64> }

fn number(r: &Row, key: &str) -> Option<f64> { r.get(key)?.as_f64() }
fn whole(r: &Row, key: &str) -> Option<u64> { r.get(key)?.as_u64() }
fn plain(v: Option<&Value>) -> String { v.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).unwrap_or_default() }

impl minimap::Game for Promilia {
    const MAP: &'static str = "蓝色星原地图";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomLeft, x: 125.0, y: 20.0, long: 12 }];
    const LOOK: Look = Look {
        // On a PC, and as the game on a phone has it, which is seen in an emulator's window too.
        corner: Corner::TopLeft, at: &[(194.0, 164.7, 1.0), (265.3, 226.4, 1.2556)], outer: 104.0, inner: 26.0,
        metres: &METRES, first: METRES.len(),
        // White signs, golden and red ones, the blue of the nodes, and the black of what is not lit yet.
        sign: |[r, g, b]| { let (least, most) = (r.min(g).min(b), r.max(g).max(b)); least >= 200 || most < 24 || (r >= 200 && r - b >= 90) || (b >= 200 && b - r >= 110) },
        left: 0.5, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        arrow: Arrow { shapes: &[
            // Yellow with a brown edge. Less its green it also stands out from a pale floor, and by its yellow alone from a white sign it lies on.
            Shape { parts: &[KITE], edge: 2.4, light: |[r, _, _]| r, points: true },
            Shape { parts: &[KITE], edge: 2.4, light: |[r, g, _]| r - g / 2, points: true },
            Shape { parts: &[KITE], edge: 2.4, light: |[r, _, b]| (r - b).max(0), points: true },
        ], reach: 24.0, within: None },
        open: Open { part: [-1080.0, -560.0, 2160.0, 1120.0], beside: Some(380.0), metres: (0.09, 1.1), ground: None },
    };
    const PHONE: &'static [(f32, f32, f32)] = &[(265.3, 226.4, 1.2556)];
    const ICONS: &'static [(&'static str, &'static str)] = &[("icons.txt", "")];

    fn takes() -> bool { true }
    const CLUES: &'static [Clue] = &[Clue { id: "signs", at: Area { origin: Corner::TopLeft, x: SIGNS[0] as f32 / 1440.0, y: SIGNS[1] as f32 / 1440.0, w: SIGNS[2] as f32 / 1440.0, h: SIGNS[3] as f32 / 1440.0 }, every: 500, change: 0.01, still: 0 }];
    fn clue(&mut self, _: &str, see: &See) -> Told {
        // Where he is may be found only after the minimap has come to rest.
        let Some(chart) = see.chart.filter(|_| see.ago <= NOW) else { return Told { again: Some(NOW as u32), ..Told::default() } };
        let Some(&per) = self.scales.get(chart) else { return Told::default() };
        let reach = 100.0 * per;
        let near: Vec<usize> = (0..self.signs.len()).filter(|&i| { let s = &self.signs[i]; s.chart == chart && (s.x - see.x).hypot(s.y - see.y) < reach }).collect();
        if near.is_empty() { return Told::default() }
        let Some(frame) = capture::look(Self::CLUES[0].at) else { return Told::default() };
        let (w, h) = frame.size();
        let own = h as f64 / SIGNS[3];
        let cut = |x: f64, y: f64, half: f64, side: usize| {
            let (x, y, wide) = (((x - half - SIGNS[0]) * own).round(), ((y - half - SIGNS[1]) * own).round(), (2.0 * half * own).round());
            (x >= 0.0 && y >= 0.0 && x + wide <= w as f64 && y + wide <= h as f64).then(|| frame.read(Cut { x: x as u32, y: y as u32, w: wide as u32, h: wide as u32 }, (side as u32, side as u32), Format::Rgba8))
        };
        let spots: Vec<Sign> = near.iter().map(|&i| { let s = &self.signs[i]; let (x, y) = (s.x - see.x, s.y - see.y); Sign { kind: s.kind, x: (x / per) as f32, y: (y / per) as f32, metres: x.hypot(y), area: s.area, leaves: s.leaves } }).collect();
        let shapes = self.shapes.get_or_insert_with(Shapes::new);
        let read = (see.arrow)().and_then(|(x, y, size)| Some(shapes.read(&cut(x as f64, y as f64, signs::HALF as f64 * size as f64, 2 * signs::HALF)?, &spots))).unwrap_or_default();
        let ids = |of: &[usize]| of.iter().map(|i| self.signs[near[*i]].id.clone()).collect::<Vec<_>>();
        let told = Told { left: ids(&read.left), taken: ids(&read.ticked), above: ids(&read.above), below: ids(&read.below), ..Told::default() };
        for i in &read.left { self.missed.remove(&near[*i]); }
        // That a missing sign means it is done nobody has seen in the running game yet, so it is only written down: a wrong mark would hide what is there.
        for i in &read.gone { if twice(&mut self.missed, near[*i], (see.x, see.y)) && self.told.insert(near[*i]) { log(&format!("no sign any more at {}", self.signs[near[*i]].id)); } }
        told
    }

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let f = File::read(&file("map.json")?).map_err(|e| format!("map.json: {e}"))?;
        let mut all = Places::default();
        let mut notes = vec![];
        let (maps, charts) = maps(&f, &mut all, &mut notes);
        let mut spots = spots(&f, &maps, &mut all);
        ground::layers(&f, &maps, &mut spots);
        for p in rows(&f.places).iter().filter(|p| p.get("kind").is_some_and(|k| k == "miniArea")) {
            let Some(map) = maps.iter().find(|m| Some(m.id / 1000) == whole(p, "scene")) else { continue };
            if let (Some(x), Some(z), Some(name)) = (number(p, "wx"), number(p, "wz"), p.get("name")) { let (x, y) = map.at(x / 100.0, z / 100.0); all.text(&map.id.to_string(), x, y, &f.text(name)); }
        }
        let entities = rows(&f.entities);
        let entity = |s: &Spot| whole(&s.row, "e").and_then(|e| entities.get(e as usize));
        // What the file knows of some kinds besides: solutions, above all.
        let more: HashMap<&str, HashMap<u64, Row>> = f.entity_extra.as_object().into_iter().flatten().map(|(k, t)| (k.as_str(), rows(t).into_iter().filter_map(|r| Some((whole(&r, "e")?, r))).collect())).collect();
        // Of each group of the daily chests so many come out each day, and so many places are there.
        let sets = rows(&f.ref_sets["dailyChest"]);
        let group = |s: &Spot| { let g = sets.get(whole(&s.row, "r")? as usize)?.get("group")?; Some((g["id"].as_u64()?, g["rebornQuantity"].as_u64()?)) };
        let mut groups: BTreeMap<u64, u64> = BTreeMap::new();
        let mut gates: HashMap<u64, Vec<&Spot>> = HashMap::new();
        for s in &spots {
            if f.family(s) == "dailyChest" && let Some((g, _)) = group(s) { *groups.entry(g).or_default() += 1; }
            if let Some(g) = whole(&s.row, "gate") { gates.entry(g).or_default().push(s); }
        }
        let mut heights = Heights::new(AROUND, HIGH);
        for s in spots.iter().filter(|s| s.lies.is_none()) { if let Some(y) = s.y { heights.add(&maps[s.map].id.to_string(), s.x, s.z, y); } }
        let mut signs = vec![];
        let id = |s: &Spot| format!("{}-{}", maps[s.map].id / 1000, plain(s.row.get("id")));

        let mut wanted: Vec<(usize, &Spot, &Row, String, String)> = vec![];
        let mut new = BTreeSet::new();
        for s in &spots {
            let family = f.family(s);
            let Some((e, name)) = entity(s).and_then(|e| Some((e, f.text(e.get("name")?)))) else { all.left(&f.called(family, ""), 1, "it does not say what it is"); continue };
            let part = e.get("sub").map(|v| f.text(v)).unwrap_or_default();
            // Where there is no panel nothing stands beside what it counts.
            let counts = s.counted.is_some() || !maps[s.map].panel;
            let kind = match (family, part.as_str()) {
                ("kiboPuzzle", _) => if counts { "puzzle" } else { "device" },
                ("exploreChallenge", _) => if name == SCENIC { "scenic" } else if counts { "challenge" } else { "device" },
                ("dailyChest", _) => "daily",
                ("eggNest", _) => "egg",
                ("kiboDuel", _) => "duel",
                ("mark", "abbys") => "abyss",
                ("mark", "npc" | "entrustTaskNpc" | "areaLevel") => { all.left(&f.called(family, &part), 1, "people and offices"); continue }
                ("kiboHabitat", _) => { all.left(&f.called(family, ""), 1, "the game counts species, not places"); continue }
                // A border says only the name of the map behind it.
                ("transfer", "sceneBorderTransfer") => {
                    let Some(to) = maps.iter().find(|m| m.name == name) else { all.left(&f.called(family, &part), 1, "it leads to no map that is here"); continue };
                    let (x, y) = maps[s.map].at(s.x, s.z);
                    all.lamp(&id(s), &maps[s.map].id.to_string(), x, y, "door", &format!("通往{name}"), "");
                    // Each side has its own, so none is the way back.
                    all.link(&id(s), &to.id.to_string(), "door", true);
                    continue
                }
                ("transfer", _) => if s.counted.is_some() { "node" } else { "way" },
                ("collection", _) => {
                    if !counts && spots.iter().any(|o| o.family == s.family && o.map == s.map && o.counted.is_some() && (o.x - s.x).hypot(o.z - s.z) < SAME) { all.left(&f.called(family, ""), 1, "the same as the one beside it"); continue }
                    "build"
                }
                ("mark", p) if !p.is_empty() => p,
                (k, _) => k,
            };
            let k = KINDS.iter().position(|k| k.0 == kind).unwrap_or(KINDS.len());
            if k == KINDS.len() && new.insert(kind.to_string()) { notes.push(format!("new in the file: {}", f.called(family, &part))); }
            wanted.push((k, s, e, name, kind.into()));
        }
        wanted.sort_by_key(|w| w.0);
        for (k, s, e, name, mut kind) in wanted {
            let (map, family) = (&maps[s.map], f.family(s));
            let icon = e.get("icon").and_then(|i| f.icon(i)).unwrap_or_default();
            let mut called = f.called(family, &kind);
            let (among, goes) = if let Some(k) = KINDS.get(k) { called = k.1.into(); (k.2, k.3) } else { ("其他", if f.once(family) { Goes::Once } else { Goes::Aside }) };
            if kind == "gather" { (kind, called) = (format!("gather-{}", plain(e.get("id"))), name.clone()); }
            all.kind(&kind, &called, among, &icon, goes == Goes::Again);
            if goes == Goes::Aside { all.aside(&kind); }
            let area = s.counted.or(whole(&s.row, "area")).filter(|a| !f.area(*a).is_empty()).unwrap_or(map.id);
            let around = f.area(area);
            let (mut said, mut tip) = (name.as_str(), String::new());
            match family {
                "kiboPuzzle" => { let (n, t) = tips::puzzle(&name); (said, tip) = (n, t.into()); }
                "exploreChallenge" => {
                    let x = Value::Object(more.get("challenge").and_then(|m| m.get(&whole(&s.row, "e")?)).cloned().unwrap_or_default());
                    tip = tips::challenge(&name, &x, map.turned);
                    if name == ALTAR && x["altar"][0]["k"].is_string() { said = "辉印石柱"; }
                    if name == SCENIC { said = ""; }
                }
                "chest" => if let Some(l) = s.row.get("links").and_then(Value::as_array) { tip = format!("先解开锁链：{}", l.iter().filter_map(|v| Some(map.away(v[0].as_f64()?, v[1].as_f64()?))).collect::<Vec<_>>().join("、")); },
                "dailyChest" => if let Some((g, n)) = group(s) && n < groups[&g] { tip = format!("这一组 {} 处，每天出 {n} 个", groups[&g]); }
                // Where it lies is said beside it.
                "transfer" | "collection" => said = name.strip_prefix(&around).unwrap_or(&name).trim_start_matches('·'),
                "kiboDuel" => if let Some(n) = more.get("duel").and_then(|m| m.get(&whole(&s.row, "e")?)?.get("levels")?["recommend"].as_u64()) { tip = format!("建议 {n} 级"); },
                _ => {}
            }
            if said == called { said = ""; }
            if let Some((n, all)) = s.of { tip = format!("{around}有 {all} 处，探索度只算 {n} 处"); }
            if let Some([a, b]) = whole(&s.row, "gate").and_then(|g| gates.get(&g)).map(|g| &g[..]) {
                let o = if std::ptr::eq(*a, s) { b } else { a };
                if o.map == s.map { tip = format!("{tip}，通向{}", map.away(o.x - s.x, o.z - s.z)); }
            }
            let mut at: Vec<String> = vec![];
            if s.lies.is_none() { at.extend(s.y.and_then(|y| heights.said(&map.id.to_string(), s.x, s.z, y))); }
            if let Some(p) = s.row.get("prereq") { let p = f.text(p); at.push(format!("先完成{}", p.strip_prefix("主线任务").unwrap_or(&p))); }
            if let Some(l) = whole(&s.row, "reqLv") { at.push(format!("要 {l} 级")); }
            let (x, y) = map.at(s.x, s.z);
            let id = id(s);
            // Only a sign that nothing else can keep away says by its absence that it is done.
            let leaves = at.is_empty() && s.lies.is_none() && !s.row.contains_key("gate");
            if let Some(kind) = match kind.as_str() { "puzzle" => Some(Kind::Puzzle), "challenge" | "scenic" => Some(Kind::Tent), "wumi" => Some(Kind::Wumi), "oculus" => Some(Kind::Planet), _ => None } {
                signs.push(Shows { id: id.clone(), chart: map.id.to_string(), x, y, kind, area: s.counted.unwrap_or(map.id), leaves });
            }
            let new = Place { id: &id, kind: &kind, name: said, area: &area.to_string(), chart: &map.id.to_string(), x, y, z: s.y, lies: s.lies.map(|m| Lies::Metres(m.round())), at: &at.join(" · "), tip: &tip, ..Place::default() };
            if !all.place(new) { all.left(&called, 1, "another one has its number"); }
        }
        self.signs = signs;
        self.scales = maps.iter().map(|m| (m.id.to_string(), m.per)).collect();
        let mut made = all.made(charts);
        made.left.extend(notes);
        Ok(made)
    }
}

/// Whether this sign was missing once before, seen from another spot. The first look is kept.
fn twice(missed: &mut HashMap<usize, (f64, f64)>, sign: usize, at: (f64, f64)) -> bool {
    let first = *missed.entry(sign).or_insert(at);
    (first.0 - at.0).hypot(first.1 - at.1) >= APART
}

/// The maps on which one goes about, and their charts. `notes`: for the log.
fn maps(f: &File, all: &mut Places, notes: &mut Vec<String>) -> (Vec<Map>, Vec<Chart>) {
    let list = |key: &str| f.map[key].as_array().map_or(&[][..], |a| a);
    let world = |id: &Value| list("scenes").iter().any(|s| s["id"] == *id && s["type"] == WORLD);
    let panels: Vec<u64> = rows(&f.explore_areas).iter().filter_map(|a| whole(a, "area")).collect();
    // The pictures keep their addresses when they are drawn anew, and would never be fetched again: so whatever changes of the maps goes into the address.
    let state = format!("{:08x}", format!("{}{}", f.map, f.explore_areas).bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)));
    let (mut maps, mut charts) = (vec![], vec![]);
    for a in list("areas") {
        let (Some(id), Some(size), Some(x), Some(z)) = (a["id"].as_u64(), a["sceneSize"][0].as_f64(), a["mapOffset"][0].as_f64(), a["mapOffset"][1].as_f64()) else { continue };
        if !world(&a["sceneId"]) || size <= 0.0 { continue }
        let turn = a["mapRotation"].as_f64().unwrap_or(0.0).rem_euclid(360.0);
        // How a quarter turn is meant no map of the world has shown yet, and a wrong place is worse than none.
        if turn != 0.0 && turn != 180.0 { notes.push(format!("map {id} is turned by {turn}")); continue }
        let map = Map { id, name: f.text(&a["name"]), x, z, size, per: ZOOM * size / a["mapSize"][0].as_f64().unwrap_or(8192.0), turned: turn == 180.0, panel: panels.iter().any(|p| p / 1000 == id / 1000) };
        // The minimap is compared only in the scales of `METRES`.
        if !METRES.iter().any(|m| (m / map.per - 1.0).abs() < 0.01) { notes.push(format!("map {id}: its minimap has {:.4} metres in a pixel, which is not looked for", map.per)); }
        let Some(chart) = chart(&map, &a["tiles"], &state) else { continue };
        all.area(&id.to_string(), &map.name);
        maps.push(map);
        charts.push(chart);
    }
    for a in list("areas") {
        if let (Some(id), Some(main)) = (a["id"].as_u64(), a["mainArea"].as_u64()) && main > 0 && !f.area(id).is_empty() { all.area_in(&id.to_string(), &f.text(&a["name"]), &main.to_string()); }
    }
    (maps, charts)
}
fn chart(m: &Map, tiles: &Value, state: &str) -> Option<Chart> {
    let id = m.id;
    let (left, top) = (m.x - m.size / 2.0, -m.z - m.size / 2.0);
    let wide = |metres: f64, per: f64| (metres / per).round() as u32;
    let one = |name: &str, per: f64| { let w = wide(m.size, per); Grid::of(&[(0, 0, format!("{name}/{id}.webp"), format!("{id}/base.webp?v={state}"))], w, m.size / w as f64, left, top, BASE / w as f64) };
    let fine = tiles["cells"].as_array().and_then(|cells| {
        let (across, pixels) = (tiles["cols"].as_f64()?, tiles["pixels"].as_f64()?);
        let w = wide(m.size / across, LARGE);
        let all: Vec<_> = cells.iter().filter_map(|c| { let (j, i) = (c[0].as_i64()? as i32, c[1].as_i64()? as i32); Some((i, j, format!("large/{id}-{j}-{i}.webp"), format!("{id}/{j}_{i}.webp?v={state}"))) }).collect();
        Grid::of(&all, w, m.size / across / w as f64, left, top, pixels / w as f64)
    });
    Some(Chart { id: id.to_string(), name: m.name.clone(), small: one("small", SMALL)?, large: fine.or_else(|| one("large", LARGE)), ..Chart::default() })
}

/// All that lies on one of these maps, in the order in which the file counts them, with what it says itself of how they lie.
fn spots(f: &File, maps: &[Map], all: &mut Places) -> Vec<Spot> {
    let (areas, sections, items) = (rows(&f.explore_areas), rows(&f.explore_sections), rows(&f.explore_items));
    // An item with a companion counts its habitats, not a place.
    let points = rows(&f.explore_points);
    let mut places: HashMap<u64, u64> = HashMap::new();
    for i in points.iter().filter_map(|p| whole(p, "item")) { *places.entry(i).or_default() += 1; }
    let counted: HashMap<u64, (u64, Option<(u64, u64)>)> = points.iter().filter_map(|p| {
        let i = whole(p, "item")?;
        let item = items.get(i as usize).filter(|i| !i.contains_key("pet"))?;
        let of = whole(item, "target").map(|n| (n, places[&i])).filter(|(n, all)| n < all);
        Some((whole(p, "spot")?, (whole(areas.get(whole(sections.get(whole(item, "section")? as usize)?, "area")? as usize)?, "area")?, of)))
    }).collect();
    let lies: HashMap<u64, f64> = rows(&f.layers).iter().filter_map(|l| Some((whole(l, "i")?, number(l, "v")?.signum() * number(l, "g")? / 100.0))).collect();
    let mut out = vec![];
    let mut n = 0;
    for (family, (name, t)) in f.spots.0.iter().enumerate() {
        for row in rows(t) {
            n += 1;
            let scene = whole(&row, "area").map(|a| a / 1000).or(whole(&row, "scene"));
            let Some(map) = maps.iter().position(|m| Some(m.id / 1000) == scene) else { all.left(&f.called(name, ""), 1, "its map is not here"); continue };
            let at = |key: &str| number(&row, key).map(|v| v / 100.0);
            let (Some(x), Some(z), y) = (at("wx"), at("wz"), at("wy")) else { all.left(&f.called(name, ""), 1, "it lies nowhere"); continue };
            let (counted, of) = counted.get(&(n - 1)).map_or((None, None), |c| (Some(c.0), c.1));
            out.push(Spot { family, map, x, y, z, counted, of, lies: lies.get(&(n - 1)).copied(), row });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use minimap::Game;
    use minimap::buoy::json;

    /// As the site had it on 2026-12-30; it lies on the owner's PC only.
    fn made() -> Option<(File, Made)> {
        let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/蓝色星原/data/susu/map.json")).ok()?;
        let made = Promilia::default().read(&|_| Ok(b.clone()), &Settings(vec![])).unwrap();
        Some((File::read(&b).unwrap(), made))
    }

    fn list(made: &Made) -> Value { json::from_str(&made.places).unwrap() }
    fn all<'a>(v: &'a Value, key: &str) -> &'a [Value] { v[key].as_array().unwrap() }

    #[test]
    fn one_look_is_not_enough() {
        let mut missed = HashMap::new();
        assert!(!twice(&mut missed, 7, (0.0, 0.0)));
        assert!(!twice(&mut missed, 7, (2.0, 1.0)), "from the same spot the same may hide it");
        assert!(twice(&mut missed, 7, (3.0, 3.0)));
        assert!(!twice(&mut missed, 8, (3.0, 3.0)), "each for itself");
        missed.remove(&7);
        assert!(!twice(&mut missed, 7, (9.0, 9.0)), "it was there after all");
    }

    /// The places of a map that nobody has seen yet, and kinds that nobody knows: 1.1 brings both.
    #[test]
    fn a_new_map_needs_only_the_file() {
        let Ok(b) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../local/研究/蓝色星原/data/susu/map.json")) else { return };
        let mut v: Value = json::from_str(&b).unwrap();
        let old = v["map"]["areas"].as_array().unwrap().iter().find(|a| a["id"] == 101000).unwrap().clone();
        let scene = old["sceneId"].clone();
        let mut new = old;
        (new["id"], new["sceneId"], new["name"]) = (102000.into(), 102.into(), "新图".into());
        v["map"]["areas"].as_array_mut().unwrap().push(new);
        let mut world = v["map"]["scenes"].as_array().unwrap().iter().find(|s| s["id"] == scene).unwrap().clone();
        world["id"] = 102.into();
        v["map"]["scenes"].as_array_mut().unwrap().push(world);
        for (key, once) in [("ruin", 1), ("race", 0)] {
            v["categories"].as_array_mut().unwrap().push(json::json!({ "key": key, "name": if once == 1 { "遗迹调查" } else { "赛跑" }, "once": once, "subs": [] }));
            v["spots"][key] = json::json!({ "$col": ["id", "e", "area", "wx", "wy", "wz"], "c": [[7_000_001 + once, 7_000_011 + once], { "$k": 531 }, { "$k": 102_000 }, [60000, 61000], [100, 100], [60000, 61000]] });
        }
        let b = v.to_string();
        let mut p = Promilia::default();
        let made = p.read(&|_| Ok(b.clone().into_bytes()), &Settings(vec![])).unwrap();
        assert_eq!(made.charts.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["新芽山谷", "弗利斯城邦", "夏露露村", "新图"]);
        let first = |m: &Made, c: usize| m.charts[c].large.as_ref().unwrap().tiles[0].address.clone();
        assert!(first(&made, 3).starts_with("102000/0_0.webp?v="));
        let l = list(&made);
        let kind = |id: &str| all(&l, "kinds").iter().find(|k| k["id"] == id).cloned().unwrap();
        assert_eq!([kind("ruin"), kind("race")].map(|k| (k["name"].clone(), k["group"].clone(), k["aside"].clone())), [("遗迹调查".into(), "其他".into(), Value::Null), ("赛跑".into(), "其他".into(), true.into())]);
        assert_eq!(all(&l, "places").iter().filter(|p| p["chart"] == "102000").count(), 4);
        assert!(["new in the file: 遗迹调查", "new in the file: 赛跑"].iter().all(|n| made.left.iter().any(|l| l == n)), "{:?}", made.left);
        assert_ne!(first(&made, 0), first(&super::tests::made().unwrap().1, 0), "the old maps may be drawn anew with it");
        assert!((p.scales["102000"] - 0.5173).abs() < 1e-3);
    }

    #[test]
    fn every_area_has_what_the_exploration_panel_counts() {
        let Some((f, made)) = made() else { return };
        let v: Value = json::from_str(&made.places).unwrap();
        let mut here: BTreeMap<(String, String), u64> = BTreeMap::new();
        for p in v["places"].as_array().unwrap() { *here.entry((p["area"].as_str().unwrap().into(), p["kind"].as_str().unwrap().into())).or_default() += 1; }
        let (areas, sections) = (rows(&f.explore_areas), rows(&f.explore_sections));
        let mut told: BTreeMap<(String, String), u64> = BTreeMap::new();
        for i in rows(&f.explore_items).iter().filter(|i| !i.contains_key("pet")) {
            let s = &sections[whole(i, "section").unwrap() as usize];
            let a = whole(&areas[whole(s, "area").unwrap() as usize], "area").unwrap().to_string();
            let kind = match (f.text(s.get("name").unwrap()).as_str(), f.text(i.get("name").unwrap()).as_str()) {
                ("星脉激活", _) => "node", ("建造增效设施", _) => "build", ("强敌挑战", _) => "boss",
                (_, "奇波解谜") => "puzzle", (_, "探索挑战") => "challenge", (_, "发现乌咪") => "wumi", (_, "星律") => "oculus", (_, "景观点") => "scenic", (a, b) => panic!("{a} {b}"),
            };
            *told.entry((a, kind.into())).or_default() += whole(i, "target").unwrap();
        }
        assert_eq!((told.len(), told.values().sum::<u64>()), (71, 722), "of 882, and the other 160 are species");
        // 融冬湖 has two altars of one name, and one of them is enough.
        *told.get_mut(&("101002".into(), "build".into())).unwrap() += 1;
        // In the village nothing is counted, and its things stand where they belong.
        let counted: BTreeMap<_, _> = here.iter().filter(|(k, _)| k.0 != "200000" && told.keys().any(|t| t.1 == k.1)).map(|(k, n)| (k.clone(), *n)).collect();
        assert_eq!(counted, told);
        let of = |kind: &str| here.iter().filter(|(k, _)| k.1 == kind).map(|(_, n)| n).sum::<u64>();
        assert_eq!(["chest", "reading", "repair", "daily", "egg", "device", "duel", "abyss", "way"].map(of), [83, 45, 44, 100, 119, 65, 78, 1, 4], "{here:?}");
        // Whatever the file has is on the map or has a reason in the log.
        assert!(made.left.iter().all(|l| l.starts_with("not on the map: ")), "{:?}", made.left);
        let left: usize = made.left.iter().map(|l| l.split(", ").nth(1).unwrap().split(':').next().unwrap().parse::<usize>().unwrap()).sum();
        let there: usize = f.spots.0.iter().map(|(_, t)| rows(t).len()).sum();
        assert_eq!((there, all(&v, "places").len(), all(&v, "lamps").len(), left), (8423, 6821, 4, 1598), "{:?}", made.left);
        // For a run of the plugin before the program knows it as ours.
        if let Ok(to) = std::env::var("BUOY_LISTS") {
            let write = |n: &str, l: Vec<(String, String)>| std::fs::write(format!("{to}/{n}.txt"), l.iter().map(|(a, b)| format!("{a}\t{b}\n")).collect::<String>()).unwrap();
            let tiles = |g: &Grid| g.tiles.iter().map(|t| (t.name.clone(), t.address.clone())).collect::<Vec<_>>();
            write("small", made.charts.iter().flat_map(|c| tiles(&c.small)).collect());
            write("large", made.charts.iter().filter_map(|c| c.large.as_ref()).flat_map(tiles).collect());
            write("icons", made.icons.clone());
            std::fs::write(format!("{to}/seen.json"), &made.places).unwrap();
        }
    }

    #[test]
    fn what_does_not_lie_on_the_ground_says_so() {
        let Some((f, made)) = made() else { return };
        let v = list(&made);
        let by: HashMap<&str, &Value> = all(&v, "places").iter().map(|p| (p["id"].as_str().unwrap(), p)).collect();
        let mut n = 0;
        let marks: HashMap<u64, f64> = rows(&f.layers).iter().map(|l| (whole(l, "i").unwrap(), number(l, "v").unwrap())).collect();
        let mut right = [0; 2];
        for (_, t) in &f.spots.0 { for r in rows(t) {
            if let Some(m) = marks.get(&n) {
                let p = by[&*format!("{}-{}", whole(&r, "area").map(|a| a / 1000).or(whole(&r, "scene")).unwrap(), plain(r.get("id")))];
                assert!(p["lies"].as_f64().is_some_and(|l| l * m > 0.0), "{p}");
                assert!(!plain(p.get("at")).contains("比四周"), "{p}");
                right[(*m > 0.0) as usize] += 1;
            }
            n += 1;
        } }
        assert_eq!(right, [11, 80]);
        assert_eq!(by["100-4000002"]["lies"], 94.0);
        let count = |on: &dyn Fn(&Value) -> bool| all(&v, "places").iter().filter(|p| on(p)).count();
        assert_eq!((count(&|p| p["floor"].is_string()), count(&|p| p["lies"].is_number()), count(&|p| plain(p.get("at")).contains("比四周"))), (0, 289, 617));
        assert!(made.charts.iter().all(|c| c.compared()) && all(&v, "places").iter().all(|p| p.get("floor").is_none()), "the source has no floors");
        // The names, each on its own map; and the four borders lead to the map behind them.
        let names = all(&v, "names");
        assert_eq!((names.len(), names.iter().find(|n| n["text"] == "坚岩隧洞").unwrap()), (44, &json::json!({ "chart": "100000", "x": 582.9, "y": 140.5, "text": "坚岩隧洞" })));
        assert_eq!(all(&v, "links").iter().map(|l| (l["from"].as_str().unwrap(), l["to"].as_str().unwrap(), l["one"] == true)).collect::<Vec<_>>(), [("100-1004003", "200000", true), ("100-1004004", "101000", true), ("101-1014001", "100000", true), ("200-2001002", "100000", true)]);
    }
}
