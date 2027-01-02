//! 《异环》: its city, and the six maps of 沃伦大陆. The coordinates are the game's own, in metres, x to the east and y to the south.
mod areas;
mod ground;
mod kinds;
mod near;
mod notes;
mod scan;
mod sign;
mod warren;
#[cfg(test)]
mod tests;
use minimap::buoy::{Corner, Cut, Settings, capture, json, log, touch};
use minimap::map::{Place, Places};
use minimap::{Arrow, Chart, Clue, Look, Made, Open, See, Shape, Shown, Told};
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

#[derive(Deserialize)]
struct Entry { id: String, name: String, x: f64, y: f64, z: Option<f64>, #[serde(default)] district: Option<String>, #[serde(default)] images: Vec<String>, #[serde(default)] source: Option<Source> }
#[derive(Deserialize)]
struct Source { #[serde(rename = "rowId", default)] row: Option<String> }

impl minimap::Game for Nte {
    const MAP: &'static str = "MaaNTE";
    const WHO: &'static [minimap::Who] = &[minimap::Who { corner: Corner::BottomLeft, x: 0.0, y: 20.0, long: 12 }];
    const LOOK: Look = Look {
        // As it is since 1.6, and before that. Where the arrow turns: since 1.6 that is 7 below the middle of the round.
        corner: Corner::TopLeft, at: &[(227.6, 214.3, 1.0), (209.3, 185.4, 0.875)], outer: 136.0, inner: 30.0,
        // On foot, then and before; and in a car, where it shows more the faster it goes.
        metres: &[0.642, 1.2875, 1.46, 1.607, 1.375, 0.467, 0.936, 1.05, 1.164], first: 5,
        sign: |[r, g, b]| { let (least, most) = (r.min(g).min(b), r.max(g).max(b)); most - least >= 22 || most >= 118 },
        left: 0.8, light: minimap::light, lines: None, tint: None,
        veil: None, sector: None,
        arrow: Arrow { shapes: &[
            // Head and tail.
            Shape { parts: &[&[(0.7, -28.3), (18.0, 5.4), (0.4, 2.5), (-17.0, 5.4)], &[(0.4, 5.0), (8.3, 7.1), (0.4, 16.3), (-7.9, 7.1)]], edge: 3.0, light: |[r, g, b]| r.max(g).max(b), points: true },
        ], reach: 40.0, within: None },
        open: Open { part: [-1024.0, -576.0, 2048.0, 1152.0], beside: Some(560.0), metres: (0.21, 2.25), ground: None },
    };
    /// In the pictures of phones (2026-12) the arrow turns at 348 and 386; without a camera to keep away from, about 299.
    const PHONE: &'static [(f32, f32, f32)] = &[(290.0, 257.6, 1.0)];
    /// In a car it stays at one of the others for long. Of 133 pictures 97 are placed that way instead of 83, none wrong.
    const IN_TURN: bool = true;
    const ICONS: minimap::Lists = &[("icons.txt", ground::CITY), ("warren-icons.txt", warren::FROM)];
    const SMALL: minimap::Lists = &[("small.txt", ground::CITY), ("new-small.txt", ground::LATER), ("warren-small.txt", warren::FROM)];
    const LARGE: minimap::Lists = &[("large.txt", ground::CITY), ("new-large.txt", ground::LATER), ("warren-large.txt", warren::FROM)];
    const MORE: minimap::Lists = &[("warren.txt", warren::FROM)];
    const PHOTOS: minimap::Lists = &[("photos.txt", ground::CITY)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let mut entries: Vec<(&kinds::Kind, Entry)> = vec![];
        for (kind, name) in kinds::files() {
            let f = format!("places/{name}.json");
            let of: Vec<Entry> = json::from_slice(&file(&f)?).map_err(|e| format!("{f}: {e}"))?;
            entries.extend(of.into_iter().map(|e| (kind, e)));
        }
        let row = |e: &Entry| e.source.as_ref().and_then(|s| s.row.clone()).unwrap_or_default();
        let at = |e: &Entry| (e.x / 100.0, e.y / 100.0, e.z.unwrap_or(0.0) / 100.0);
        // Many have no district, and of the wallets some have the wrong one. They are where the edges say, and on an isle where the nearest stone or gift is.
        let edges = areas::Edges::read();
        let known: Vec<(f64, f64, &str)> = entries.iter().filter_map(|(_, e)| { let (x, y, _) = at(e); Some((x, y, areas::signed(&row(e))?)) }).collect();
        let area = |kind: &kinds::Kind, e: &Entry| {
            let ((x, y, _), row) = (at(e), row(e));
            let lies = edges.at(x, y);
            // 向阳岛 is part of 泊暮区 for some of the source's places.
            if lies == Some("009") { return "009" }
            let near = || known.iter().min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y))).map(|n| n.2);
            let said = || e.district.as_deref().filter(|_| !kind.again).and_then(areas::said);
            areas::signed(&row).or_else(|| areas::named(&row)).or_else(said).or(lies).or_else(near).unwrap_or("001")
        };
        let mut all = Places::default();
        for (id, name, _) in areas::AREAS { all.area(id, name); }
        for (id, edge) in edges.all() { all.shape(id, WORLD, edge); }
        for k in kinds::KINDS.iter().chain(kinds::ASIDE.iter().map(|k| &k.0)) { all.kind(k.id, k.name, k.group, &if k.icon.is_empty() { String::new() } else { format!("{}public/icons/{}", ground::CITY, k.icon) }, k.again); }
        for (k, _) in kinds::ASIDE { all.aside(k.id); }
        let heights: Vec<(f64, f64, f64)> = entries.iter().filter(|(_, e)| e.z.is_some()).map(|(_, e)| at(e)).collect();
        for (kind, e) in &entries {
            let ((x, y, z), row, area) = (at(e), row(e), area(kind, e));
            // The game's own name stays when the source counts its places anew.
            let id = if row.is_empty() { &e.id } else { &row };
            let lies = e.z.and_then(|_| notes::lies((x, y, z), !kind.again && !areas::HILLS.contains(&area), &heights));
            // Names that only count say nothing.
            let own = ["checkin", "flycar-checkin", "anomaly", "sidequest"].contains(&kind.id) || kinds::ASIDE.iter().any(|k| k.0.id == kind.id);
            let photo = e.images.first().map(|i| format!("{}public{i}", ground::CITY)).unwrap_or_default();
            let place = |id: &str, all: &mut Places| all.place(Place { id, kind: kind.id, name: if own { e.name.trim_matches(['「', '」']) } else { "" }, area, chart: WORLD, x, y, z: e.z.map(|_| z), lies, at: notes::holds(id), tip: notes::tip(id), photo: &photo, ..Place::default() });
            let id = if place(id, &mut all) { id } else if place(&e.id, &mut all) { &e.id } else { all.left(kind.name, 1, "there twice"); continue };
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
        let mut charts = vec![Chart { id: WORLD.into(), name: "海特洛市".into(), small: ground::grid(3, "s", SMALL), large: Some(ground::grid(1, "l", ground::TILE)), ..Chart::default() }];
        if warren::OPEN {
            let (name, address) = warren::FILE;
            all.more.push((name.into(), address.into()));
            // The city does not wait for it.
            if let Ok(b) = file(name) { charts.extend(warren::read(&b, &mut all).map_err(|e| format!("{name}: {e}"))?); }
        }
        Ok(all.made(charts))
    }

    fn takes() -> bool { true }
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
