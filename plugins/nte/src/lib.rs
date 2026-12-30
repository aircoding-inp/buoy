//! 《异环》. The coordinates are the game's own, in metres, x to the east and y to the south.
mod ground;
mod kinds;
mod near;
mod notes;
mod scan;
mod sign;
use minimap::buoy::{Corner, Cut, Settings, capture, json, log, touch};
use minimap::map::{Place, Places};
use minimap::{Arrow, Chart, Clue, Look, Made, Open, See, Shown, Told};
use serde::Deserialize;

#[derive(Default)]
struct Nte { signed: Vec<Signed>, crystals: Vec<(String, f64, f64)> }
/// A stone or a gift: the game has signs of them.
struct Signed { id: String, x: f64, y: f64, gift: bool }
minimap::game!(Nte);

const WORLD: &str = "world";
/// A crystal this near to a spot shows what the spot is for, in metres.
const CLOSE: f64 = 40.0;
/// The small map is laid a little larger than its tiles are, 2.02 m to a pixel: only so the host can begin its search everywhere where the
/// minimap is 16 cells wide, and takes a quarter of the time.
const SMALL: i32 = 620;
/// The districts, by the number the game's own names for its places have, and what the source calls them.
const AREAS: [(&str, &str, &[&str]); 7] = [
    ("001", "桥间地", &["桥间地"]), ("002", "未闻浦", &["未闻浦"]), ("003", "绘空町", &["绘空町"]), ("004", "米格尔区", &["米格尔区", "米尔格"]),
    ("005", "新赫兰德区", &["新赫兰德区", "新赫兰德"]), ("006", "泊暮区", &["泊暮区"]), ("009", "向阳岛", &["向阳岛"]),
];
/// 向阳岛, which is part of 泊暮区 for some of the source's places: from where to where, in metres.
const ISLE: [f64; 4] = [-2950.0, 3250.0, -2050.0, 3800.0];
/// Around these there are hills, and a height above the lowest places near says nothing.
const HILLS: [&str; 3] = ["002", "006", "009"];

#[derive(Deserialize)]
struct Entry { id: String, name: String, x: f64, y: f64, z: Option<f64>, #[serde(default)] district: Option<String>, #[serde(default)] images: Vec<String>, #[serde(default)] source: Option<Source> }
#[derive(Deserialize)]
struct Source { #[serde(rename = "rowId", default)] row: Option<String> }

/// The number of the district in the game's own name for a stone or a gift: `OracleStone_009_004`, `Lv3_TreasureBox_009_002`.
fn district(row: &str) -> Option<&'static str> {
    let rest = row.split_once("OracleStone_").or(row.split_once("TreasureBox_"))?.1;
    AREAS.iter().find(|a| rest.starts_with(a.0)).map(|a| a.0)
}

impl minimap::Game for Nte {
    const LOOK: Look = Look {
        // As it is since 1.6, and before that. Where the arrow turns: since 1.6 that is 7 below the middle of the round.
        corner: Corner::TopLeft, at: &[(227.6, 214.3, 1.0), (209.3, 185.4, 0.875)], outer: 136.0, inner: 30.0,
        // On foot, then and before; and in a car, where it shows more the faster it goes.
        metres: &[0.642, 1.2875, 1.46, 1.607, 1.375, 0.467, 0.936, 1.05, 1.164], first: 5,
        sign: |[r, g, b]| { let (least, most) = (r.min(g).min(b), r.max(g).max(b)); most - least >= 22 || most >= 118 },
        left: 0.8, light: minimap::light, lines: None,
        arrow: Arrow { is: |[r, g, b]| r >= 200 && r - g <= 45 && b >= 125 && r - b >= 36, reach: 40.0, size: (440.0, 640.0), within: None },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: Some(560.0), metres: (0.21, 2.25), ground: None },
    };
    /// In the pictures of phones (2026-12) the arrow turns at 348 and 386; without a camera to keep away from, about 299.
    const PHONE: &'static [(f32, f32, f32)] = &[(290.0, 257.6, 1.0)];
    /// In a car it stays at one of the others for long. Of 133 pictures 97 are placed that way instead of 83, none wrong.
    const IN_TURN: bool = true;
    const ICONS: minimap::Lists = &[("icons.txt", ground::CITY)];
    const SMALL: minimap::Lists = &[("small.txt", ground::CITY), ("new-small.txt", ground::LATER)];
    const LARGE: minimap::Lists = &[("large.txt", ground::CITY), ("new-large.txt", ground::LATER)];
    const PHOTOS: minimap::Lists = &[("photos.txt", ground::CITY)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let mut entries: Vec<(&kinds::Kind, Entry)> = vec![];
        for kind in kinds::KINDS {
            let f = format!("places/{}.json", kind.id);
            let of: Vec<Entry> = json::from_slice(&file(&f)?).map_err(|e| format!("{f}: {e}"))?;
            entries.extend(of.into_iter().map(|e| (kind, e)));
        }
        let row = |e: &Entry| e.source.as_ref().and_then(|s| s.row.clone()).unwrap_or_default();
        let at = |e: &Entry| (e.x / 100.0, e.y / 100.0, e.z.unwrap_or(0.0) / 100.0);
        // Many have no district, and of the wallets some have the wrong one: they are where the nearest stone or gift is.
        let known: Vec<(f64, f64, &str)> = entries.iter().filter_map(|(_, e)| { let (x, y, _) = at(e); Some((x, y, district(&row(e))?)) }).collect();
        let area = |kind: &kinds::Kind, e: &Entry| {
            let (x, y, _) = at(e);
            if x >= ISLE[0] && y >= ISLE[1] && x <= ISLE[2] && y <= ISLE[3] { return "009" }
            let near = || known.iter().min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y))).map(|n| n.2);
            let said = || e.district.as_deref().and_then(|d| AREAS.iter().find(|a| a.2.contains(&d))).map(|a| a.0);
            district(&row(e)).or_else(|| if kind.again { None } else { said() }).or_else(near).unwrap_or("001")
        };
        let mut all = Places::default();
        for (id, name, _) in AREAS { all.area(id, name); }
        for k in kinds::KINDS { all.kind(k.id, k.name, k.group, &if k.icon.is_empty() { String::new() } else { format!("{}public/icons/{}", ground::CITY, k.icon) }, k.again); }
        let heights: Vec<(f64, f64, f64)> = entries.iter().filter(|(_, e)| e.z.is_some()).map(|(_, e)| at(e)).collect();
        for (kind, e) in &entries {
            let ((x, y, z), row, area) = (at(e), row(e), area(kind, e));
            // The game's own name stays when the source counts its places anew.
            let id = if row.is_empty() { &e.id } else { &row };
            let high = e.z.filter(|_| !kind.again && !HILLS.contains(&area)).and_then(|_| notes::above((x, y, z), &heights)).map(|h| format!("离街面约 {h:.0} 米"));
            let spot = [notes::holds(id), high.as_deref().unwrap_or("")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            // Names that only count say nothing.
            let own = ["checkin", "flycar-checkin", "anomaly", "sidequest"].contains(&kind.id);
            let photo = e.images.first().map(|i| format!("{}public{i}", ground::CITY)).unwrap_or_default();
            let place = |id: &str, all: &mut Places| all.place(Place { id, kind: kind.id, name: if own { e.name.trim_matches(['「', '」']) } else { "" }, area, chart: WORLD, x, y, z: e.z.map(|_| z), at: &spot, tip: notes::tip(id), photo: &photo, ..Place::default() });
            let id = if place(id, &mut all) { id } else { place(&e.id, &mut all); &e.id };
            if [kinds::STONE, kinds::GIFT].contains(&kind.id) { self.signed.push(Signed { id: id.clone(), x, y, gift: kind.id == kinds::GIFT }); }
        }
        let c = &kinds::CRYSTAL;
        // Its picture is drawn by us and lies in the package.
        all.kind(c.id, c.name, c.group, c.icon, false);
        all.aside(c.id);
        for (of, n) in kinds::crystals() {
            let Some((kind, e)) = entries.iter().find(|(_, e)| e.id == of || row(e) == of) else { log(&format!("no {of} for a crystal")); continue };
            let ((x, y, z), id) = (at(e), format!("crystal-{of}"));
            all.place(Place { id: &id, kind: c.id, area: area(kind, e), chart: WORLD, x, y, z: e.z.map(|_| z), tip: &format!("放下后打开大地图，能对上 {n} 颗谕石"), ..Place::default() });
            self.crystals.push((id, x, y));
        }
        Ok(all.made(vec![Chart { id: WORLD.into(), small: ground::grid(3, "s", SMALL), large: Some(ground::grid(1, "l", ground::TILE)), ..Chart::default() }]))
    }

    const CLUES: &'static [Clue] = &[near::CLUE];
    const PHONE_CLUES: &'static [Clue] = &[Clue { at: near::on_phone(Self::PHONE[0]), ..near::CLUE }];
    fn clue(&mut self, _: &str, see: &See) -> Told {
        if see.chart != Some(WORLD) || see.ago > near::FRESH { return Told { again: Some(500), ..Told::default() } }
        let here: Vec<&Signed> = self.signed.iter().filter(|c| (c.x - see.x).hypot(c.y - see.y) < 230.0).collect();
        if here.is_empty() { return Told::default() }
        let Some(frame) = capture::look(if touch() { Self::PHONE_CLUES } else { Self::CLUES }[0].at) else { return Told::default() };
        let (w, h) = frame.size();
        let px = frame.read(Cut { x: 0, y: 0, w, h }, (near::SIZE.0 as u32, near::SIZE.1 as u32), capture::Format::Rgba8);
        let at: Vec<(f32, f32, bool)> = here.iter().map(|c| ((c.x - see.x) as f32, (c.y - see.y) as f32, c.gift)).collect();
        Told { left: near::read(&px, &at).into_iter().map(|i| here[i].id.clone()).collect(), ..Told::default() }
    }
    fn opened(&mut self, shown: Option<&Shown>, _: &See) -> Told {
        let Some(s) = shown else { return Told::default() };
        // As much of the picture as one 1080 high has.
        let (w, h) = ((s.area.w * 1080.0).round(), (s.area.h * 1080.0).round());
        let metres = s.metres * 1440.0 / 1080.0;
        let here: Vec<&Signed> = self.signed.iter().filter(|c| !c.gift && (c.x - s.x).abs() < metres * w as f64 / 2.0 && (c.y - s.y).abs() < metres * h as f64 / 2.0).collect();
        let spots: Vec<(&str, (f32, f32))> = self.crystals.iter().map(|(id, x, y)| (id.as_str(), ((w as f64 / 2.0 + (x - s.x) / metres) as f32, (h as f64 / 2.0 + (y - s.y) / metres) as f32))).filter(|(_, p)| p.0 > 0.0 && p.1 > 0.0 && p.0 < w && p.1 < h).collect();
        if here.is_empty() && spots.is_empty() { return Told::default() }
        let Some(frame) = capture::look(s.area) else { return Told::default() };
        let (fw, fh) = frame.size();
        let px = frame.read(Cut { x: 0, y: 0, w: fw, h: fh }, (w as u32, h as u32), capture::Format::Rgba8);
        let at: Vec<(f32, f32)> = here.iter().map(|c| ((w as f64 / 2.0 + (c.x - s.x) / metres) as f32, (h as f64 / 2.0 + (c.y - s.y) / metres) as f32)).collect();
        let r = scan::read(&px, (w as usize, h as usize), (metres <= scan::FINE).then_some((scan::REACH / metres) as f32), &at, !spots.is_empty());
        if !r.circles.is_empty() || !r.left.is_empty() { log(&format!("crystals: {} circles, {} stones left, {} collected", r.circles.len(), r.left.len(), r.taken.len())); }
        let ids = |of: &[usize]| of.iter().map(|&i| here[i].id.clone()).collect();
        let mut taken: Vec<String> = ids(&r.taken);
        // One is set there, or not far from it.
        taken.extend(spots.iter().filter(|(_, p)| r.circles.iter().any(|c| ((c.0 - p.0).hypot(c.1 - p.1) as f64) * metres < CLOSE)).map(|(id, _)| id.to_string()));
        Told { left: ids(&r.left), taken, ..Told::default() }
    }
}
