//! 《崩坏：星穹铁道》: the official map as somebody has kept it. Each floor of each region is a chart of its own with one picture; what is
//! drawn on it, white lines around where one can walk, the minimap shows in the same way, with the world shining through.
//!
//! The pictures of different regions have between 1.4 and 13 pixels in a metre, and nothing in the data says how many: `tables::SCALES` does,
//! as it was measured. A region that is not there has its picture and its places, but he is not looked for on it.
mod counter;
mod name;
mod signs;
mod tables;
use minimap::buoy::{Corner, Settings, json};
use minimap::map::{Place, Places, WHOLE};
use minimap::{Arrow, Chart, Clue, Grid, Lists, Look, Made, Open, See, Shown, Tile, Told};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use tables::{KINDS, METRE, Plan, READING};

#[derive(Default)]
struct StarRail { /// The region each chart is of, and what the game counts there.
    charts: HashMap<String, String>, regions: HashMap<String, counter::Region>, /// What the screen calls the region, if that is one that looks like another.
    named: Option<&'static str>, name: name::Last, /// The treasures that stand in the open on each chart, and where.
    open: HashMap<String, Vec<signs::Thing>> }
minimap::game!(StarRail);

/// The worlds as places.txt fetches them, with a list of their pictures or without one.
const WORLDS: [(&str, &str, bool); 8] = [("train", "星穹列车", true), ("herta", "空间站「黑塔」", true), ("jarilo", "雅利洛-VI", true), ("luofu", "仙舟「罗浮」", true), ("penacony", "匹诺康尼", true), ("amphoreus", "翁法罗斯", true), ("planarcadia", "二相乐园", false), ("ether", "以太战线", true)];
/// Its regions are copies of others, line for line: on the minimap nobody can tell which he is in.
const COPIES: &str = "ether";
/// Those that have a list of the pictures of their rooms too.
const ROOMS: [&str; 4] = ["jarilo", "luofu", "penacony", "amphoreus"];
/// Where the saved map lies, as the first address in plugin.toml.
const SAVED: &str = "https://cdn.jsdelivr.net/gh/CodeNomad42-0/StarRailMap@c1c444227404dd9cf1443a531f6a0a28eb0a227e/sr_maps/";
const NEW: &str = "https://act-upload.mihoyo.com/";
const OLD: &str = "https://uploadstatic.mihoyo.com/";
const LISTED: &str = include_str!("../places.txt");
/// Metres in a pixel of the small map. The minimap is then 41 pixels wide on it; with fewer than 32 looking for him takes ten times as long.
const SMALL_PER: f64 = 1.2;
/// The least of the large map: with less than in a pixel of the minimap nothing is gained.
const LARGE_PER: f64 = 0.25;
const CORNER: u32 = 8;
/// The saved pictures of the newest world lie on black, where the opened map is bright, and nothing says how much shone through: this is how
/// bright the game shows each of their greys. Black is nothing, then comes what cannot be walked on, then the dark ground, then its lines.
const OPENED: [(u8, u8); 9] = [(0, 205), (10, 205), (33, 172), (40, 165), (52, 45), (75, 55), (130, 150), (220, 255), (255, 255)];
/// The lines are the brightest there is, but thin: made smaller they are darker.
const LINES: [(u8, u8); 2] = [(60, 120), (110, 195)];

#[derive(Deserialize)]
struct Floor { id: i64, category: String, detail: Detail, crop_box: [i32; 4] }
#[derive(Deserialize)]
struct Detail { slices: Vec<Vec<Slice>>, origin: [f64; 2], total_size: [u32; 2] }
#[derive(Deserialize)]
struct Slice { url: String }
#[derive(Deserialize)]
struct Reply<T> { data: T }
#[derive(Deserialize)]
struct Tree { tree: Vec<Node> }
/// A world, a region or a room in one, a floor. `related_id`: of a room, the region, or a floor of it. `related_group_map`: the same place
/// at the other time of day.
#[derive(Deserialize)]
struct Node { id: i64, name: String, #[serde(default)] parent_id: i64, #[serde(default)] preview: String, #[serde(default)] related_id: String, #[serde(default)] map_group_type: i64, #[serde(default)] related_group_map: i64, #[serde(default)] children: Vec<Node> }
#[derive(Deserialize)]
struct Points { #[serde(default)] point_list: Vec<Point>, #[serde(default)] label_list: Vec<Label> }
#[derive(Deserialize)]
struct Label { id: i64, name: String, #[serde(default)] icon: String, #[serde(default)] parent_id: i64 }
#[derive(Deserialize)]
struct Point { id: i64, label_id: i64, x_pos: f64, y_pos: f64, #[serde(default)] point_num: u32, #[serde(default)] related_jump_id: String, #[serde(default)] video_url: String, #[serde(default)] day_night_status: i64 }

impl minimap::Game for StarRail {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(185.5, 200.5, 1.0)], outer: 118.0, inner: 26.0,
        // Standing, and the more of it the faster he runs.
        metres: &[STILL, STILL * 1.25, STILL * 1.05, STILL * 1.1, STILL * 1.15, STILL * 1.2], first: 2,
        sign: |[r, g, b]| r - g >= 60 || b - r >= 90,
        // In the way of what shines through only the lines are as bright in all three colours.
        left: 0.0, light: |[r, g, b]| r.min(g).min(b), lines: Some(4),
        arrow: Arrow { is: |[r, g, b]| r <= 70 && g >= 180 && b >= 220, reach: 26.0, size: (60.0, 900.0), within: None },
        open: Open { part: [-900.0, -466.0, 1353.0, 986.0], beside: None, metres: (0.09, 0.48), ground: Some((205, 60.0)) },
    };
    const ICONS: Lists = &[("icons.txt", NEW), ("icons-old.txt", OLD)];
    const SMALL: Lists = &[("small.txt", NEW), ("small-old.txt", OLD), ("plans.txt", SAVED)];
    const LARGE: Lists = &[("large.txt", NEW), ("large-old.txt", OLD)];
    const PHOTOS: Lists = &[("photos.txt", NEW)];

    fn read(&mut self, file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let mut all = Places::default();
        all.rough = true;
        let tree: Reply<Tree> = parse(file, "tree.json")?;
        let mut nodes: HashMap<i64, &Node> = HashMap::new();
        fn know<'a>(l: &'a [Node], to: &mut HashMap<i64, &'a Node>) { for n in l { to.insert(n.id, n); know(&n.children, to); } }
        know(&tree.data.tree, &mut nodes);

        // The points of every floor first: a room is reached from a point on another one.
        let mut points: HashMap<i64, Vec<Point>> = HashMap::new();
        let mut labels: HashMap<i64, Label> = HashMap::new();
        let mut floors_of: Vec<(&str, &str, &Node)> = vec![];
        for (world, name, _) in WORLDS {
            let Some(w) = tree.data.tree.iter().find(|n| n.name == name) else { continue };
            floors_of.extend(w.children.iter().map(|r| (world, name, r)));
        }
        for f in floors_of.iter().flat_map(|r| &r.2.children) {
            // Where nothing is that is wanted there is no file.
            let name = format!("places/{}.json", f.id);
            if !LISTED.contains(&format!("{name}\t")) { continue }
            let Ok(p) = parse::<Reply<Points>>(file, &name) else { continue };
            for l in p.data.label_list { labels.entry(l.id).or_insert(l); }
            points.insert(f.id, p.data.point_list);
        }
        if points.is_empty() { return Err("no places are there".into()) }
        for k in &KINDS { all.kind(k.id, k.name, k.group, labels.get(&k.icon).map_or("", |l| &l.icon), false); }

        let mut pictures: HashMap<i64, Floor> = HashMap::new();
        for (world, _, listed) in WORLDS { if listed { pictures.extend(listed_in(file, &format!("{world}.json"))?.into_values().map(|f| (f.id, f))); } }
        // Without these the rooms have no pictures, and that is all.
        for world in ROOMS { if let Ok(l) = listed_in(file, &format!("{world}-rooms.json")) { pictures.extend(l.into_values().map(|f| (f.id, f))); } }
        let drawn = |id: i64| pictures.get(&id).is_some_and(|p| p.category != "分区小地图") || tables::plan(id).is_some();

        // From where one gets into each room: the floor and the point on it.
        let mut doors: HashMap<i64, (i64, &Point)> = HashMap::new();
        for (on, p) in points.iter().flat_map(|(f, l)| l.iter().map(move |p| (*f, p))) {
            if let Some(room) = p.related_jump_id.parse().ok().and_then(|j: i64| nodes.get(&j)).map(|n| if n.children.is_empty() { n.parent_id } else { n.id }) { doors.insert(room, (on, p)); }
        }

        let shown_twice = tables::twice(&nodes, &points, &doors);
        // Of each chart: pixels in a metre, and how far its points are moved.
        let mut counted: HashMap<String, (f64, f64, f64)> = HashMap::new();
        let (mut charts, mut away, mut rooms) = (vec![], vec![], vec![]);
        for &(world, name, region) in &floors_of {
            all.area(world, name);
            let mut floors: Vec<&Node> = region.children.iter().collect();
            if !floors.iter().any(|f| points.get(&f.id).is_some_and(|l| l.iter().any(|p| tables::kind(p.label_id, false).is_some() || labels.get(&p.label_id).is_some_and(|l| l.parent_id == READING)))) { continue }
            let of = home(region, &nodes);
            if of.is_some() && !floors.iter().any(|f| drawn(f.id)) { rooms.push((world, region, of)); continue }
            // A room drawn like a region has a chart, but its things are the region's, and so the game counts them.
            let of = of.unwrap_or(region);
            let area = format!("{world}-{}", of.name);
            all.area_in(&area, of.name.trim(), world);
            let scale = tables::scale(region.name.trim());
            // A place at another time of day has the same picture, counted from elsewhere: he is on both, until something tells them apart.
            let other = tables::same_ground(region.name.trim()).and_then(|o| floors_of.iter().find(|f| f.2.name.trim() == o)).map(|f| f.2);
            self.regions.entry(area.clone()).or_insert(counter::Region { all: 0, like: other.map(|o| format!("{world}-{}", o.name)) });
            let moved = |id: i64| {
                let from = |id: i64| pictures.get(&id).map(|p| p.detail.origin);
                other.and_then(|o| o.children.iter().find_map(|f| from(f.id))).zip(from(id)).map_or([0.0, 0.0], |(there, here)| [0, 1].map(|i| here[i] - there[i]))
            };
            // From the top; of a region with one floor it has the region's name.
            floors.sort_by_key(|f| -level(f));
            for f in floors {
                let id = f.id.to_string();
                let picture = match (pictures.get(&f.id), tables::plan(f.id)) {
                    (Some(p), _) => p.detail.slices.first().and_then(|r| r.first()).map(|s| Picture { address: s.url.clone(), size: p.detail.total_size, shown: p.crop_box, origin: [0, 1].map(|i| p.detail.origin[i] - moved(f.id)[i]), served: true }),
                    (None, Some(Plan { size, origin, .. })) => Some(Picture { address: format!("{SAVED}{}", quoted(&format!("{name}/大地图/{}_{}_{}.png", region.name, f.name, f.id))), size: *size, shown: [0, 0, size[0] as i32, size[1] as i32], origin: *origin, served: false }),
                    _ => None,
                };
                let Some(p) = picture else { continue };
                self.charts.insert(id.clone(), area.clone());
                let chart = Chart { id: id.clone(), floor: if level(f) == 0 { String::new() } else { f.name.clone() }, large: Some(p.large(&id, scale.unwrap_or(4.0 * METRE) / METRE)), drawn: if p.served { &[] } else { &OPENED }, ..Chart::default() };
                let chart = if of.id == region.id { Chart { area: area.clone(), world: other.map_or(String::new(), |o| format!("{world}-{}", o.name)), ..chart } } else { Chart { name: region.name.trim().into(), world: format!("{world}-{}", region.name), ..chart } };
                let k = scale.unwrap_or(4.0 * METRE) / METRE;
                let small = p.small(&id, k);
                match scale.filter(|_| world != COPIES) {
                    Some(_) => charts.push(Chart { small, ..chart }),
                    // Shown, but of what he is looked for on no more than its corner, where next to nothing is drawn.
                    None => { let at = small.tiles[0].at; away.push(Chart { small: Grid { size: (CORNER + at.0.max(0) as u32, CORNER + at.1.max(0) as u32), ..small }, ..chart }) }
                }
                let [right, down] = moved(f.id);
                counted.insert(id.clone(), (k, right, down));
                for p in points.get(&f.id).into_iter().flatten().filter(|p| !shown_twice.contains_key(&p.id)) {
                    let new = New { p, at: [when(p, None)], x: (p.x_pos + right) / k, y: (p.y_pos + down) / k, chart: &id, area: &area, room: of.id != region.id, photo: video(p), once: vec![] };
                    new.put(&mut all, &labels, self);
                }
            }
        }
        // What is in a room is where one goes in, and its picture shows where it is then.
        let mut at_door: HashMap<i64, u32> = HashMap::new();
        for (world, room, of) in rooms {
            let twin = room.related_group_map;
            let Some((on, door)) = doors.get(&room.id).or_else(|| doors.get(&twin)) else { continue };
            let Some(region) = nodes.get(on).and_then(|f| nodes.get(&f.parent_id)).or(of.as_ref()) else { continue };
            let (area, chart) = (format!("{world}-{}", region.name), on.to_string());
            let &(k, right, down) = counted.get(&chart).unwrap_or(&(4.0, 0.0, 0.0));
            for f in &room.children {
                for p in points.get(&f.id).into_iter().flatten() {
                    let wanted = tables::kind(p.label_id, true).is_some() || labels.get(&p.label_id).is_some_and(|l| l.parent_id == READING);
                    if !wanted { continue }
                    // Around the way in, for they would hide each other.
                    let n = at_door.entry(door.id).or_default();
                    let (far, turn) = (2.0 + *n as f64 * 0.25, *n as f64 * 2.4);
                    *n += 1;
                    let inside = match labels.get(&door.label_id).map(|l| l.name.trim_end_matches('!')) { Some(l) if !l.starts_with("地图跳转") => l.to_string(), _ => room.name.rsplit(['-', '_']).next().unwrap_or("").trim().to_string() };
                    let which = if room.children.len() > 1 { format!("{inside} 图{}", f.name.trim_end_matches('层')) } else { inside };
                    let photo = video(p).or_else(|| pictures.get(&f.id).and_then(|m| m.marked(p))).or_else(|| f.preview.strip_prefix(NEW).map(|a| format!("{NEW}{a}?x-oss-process=image/resize,w_960/format,jpg")));
                    let once = shown_twice.iter().filter(|(_, by)| by.contains(&p.id)).map(|(id, _)| id.to_string()).collect();
                    let time = when(p, Some(room.map_group_type));
                    let new = New { p, at: [which, time], x: (door.x_pos + right) / k + far * turn.cos(), y: (door.y_pos + down) / k + far * turn.sin(), chart: &chart, area: &area, room: true, photo, once };
                    new.put(&mut all, &labels, self);
                }
            }
        }
        // The first chart is the measure of the small map.
        charts.extend(away);
        // Some 600 texts to read, which nobody wants who has not asked for them.
        all.aside(tables::TEXTS);
        Ok(all.made(charts))
    }

    const CLUES: &'static [Clue] = &[Clue { id: "name", at: name::AREA, every: 1000, change: 0.03, still: 0 }];
    /// Where a phone writes the name nobody has seen yet: there only the number on the opened map tells two alike regions apart.
    const PHONE_CLUES: &'static [Clue] = &[];
    fn clue(&mut self, _: &str, see: &See) -> Told { name::look(self, see) }
    fn opened(&mut self, shown: Option<&Shown>, see: &See) -> Told { counter::opened(self, shown, see) }
}

/// Metres in a pixel of the minimap, 1440 high, when he stands.
const STILL: f64 = METRE * 0.75;

fn parse<T: serde::de::DeserializeOwned>(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, name: &str) -> Result<T, String> { json::from_slice(&file(name)?).map_err(|e| format!("{name}: {e}")) }
fn listed_in(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, name: &str) -> Result<BTreeMap<String, Floor>, String> { parse(file, name) }
fn level(f: &Node) -> i32 { f.name.trim_end_matches('层').parse().unwrap_or(0) }
/// The region a room belongs to: "二维市右8" of 二维市 is the only one that does not say.
fn home<'a>(room: &Node, nodes: &HashMap<i64, &'a Node>) -> Option<&'a Node> {
    if room.related_id.parse().unwrap_or(0) == 0 {
        let name = room.name.trim_end_matches(|c: char| c.is_ascii_digit()).strip_suffix(['左', '右'])?;
        return nodes.values().find(|n| n.parent_id == room.parent_id && n.name == name).copied();
    }
    let n = nodes.get(&room.related_id.parse().ok()?)?;
    if n.children.is_empty() { nodes.get(&n.parent_id).copied() } else { Some(n) }
}
/// The time of day it is there, said of the point or of all of the room.
fn when(p: &Point, room: Option<i64>) -> String { match if p.day_night_status > 0 { p.day_night_status } else { room.unwrap_or(0) } { 1 => "黎明时", 2 => "永夜时", _ => "" }.into() }
/// A picture out of the video that the official map has of it.
fn video(p: &Point) -> Option<String> { (p.video_url.starts_with(NEW) && p.video_url.ends_with(".mp4")).then(|| format!("{}?x-oss-process=video/snapshot,t_{},f_jpg,w_960,h_0", p.video_url, tables::moment(p.id))) }
/// As in an address.
fn quoted(path: &str) -> String { path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_./~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

struct New<'a, const N: usize> { p: &'a Point, at: [String; N], x: f64, y: f64, chart: &'a str, area: &'a str, room: bool, photo: Option<String>, once: Vec<String> }
impl<const N: usize> New<'_, N> {
    fn put(self, all: &mut Places, labels: &HashMap<i64, Label>, game: &mut StarRail) {
        let label = labels.get(&self.p.label_id);
        let reading = label.filter(|l| l.parent_id == READING);
        let Some(kind) = reading.map(|_| tables::TEXTS).or_else(|| tables::kind(self.p.label_id, self.room)) else { return };
        let at: Vec<&str> = self.at.iter().map(String::as_str).filter(|a| !a.is_empty()).collect();
        let count = self.p.point_num.max(1);
        let new = all.place(Place { id: &self.p.id.to_string(), kind, name: reading.map_or("", |l| l.name.trim()), area: self.area, chart: self.chart, x: self.x, y: self.y, at: &at.join(" · "), tip: tables::tip(kind), photo: self.photo.as_deref().unwrap_or(""), count, of: &self.once, ..Place::default() });
        if new && counter::COUNTED.contains(&kind) && let Some(r) = game.regions.get_mut(self.area) { r.all += count; }
        if new && !self.room && ["659", "660", "661"].contains(&kind) { game.open.entry(self.chart.into()).or_default().push(signs::Thing { id: self.p.id.to_string(), x: self.x, y: self.y }); }
    }
}

/// `shown`: the part of it with something drawn on it; `served`: by a host that makes it smaller when asked to.
struct Picture { address: String, size: [u32; 2], shown: [i32; 4], origin: [f64; 2], served: bool }
impl Picture {
    /// `k`: how many of its pixels a metre has.
    fn small(&self, id: &str, k: f64) -> Grid {
        if !self.served { return self.grid(k, SMALL_PER, format!("plans/{id}.png"), self.address.clone(), 1.0, 0) }
        let wide = (self.size[0] as f64 / (k * SMALL_PER)).round().max(1.0);
        self.grid(k, SMALL_PER, format!("small/{id}.webp"), format!("{}?x-oss-process=image/resize,w_{wide}/format,webp", self.address), wide / self.size[0] as f64, 0)
    }
    fn large(&self, id: &str, k: f64) -> Grid {
        let per = (1.0 / k).max(LARGE_PER);
        if !self.served { return self.grid(k, per, format!("plans/{id}.png"), self.address.clone(), 1.0, 1) }
        if per * k < 1.05 { return self.grid(k, 1.0 / k, format!("large/{id}.webp"), format!("{}?x-oss-process=image/format,webp", self.address), 1.0, 1) }
        let wide = (self.size[0] as f64 / (k * per)).round().max(1.0);
        self.grid(k, per, format!("large/{id}.webp"), format!("{}?x-oss-process=image/resize,w_{wide}/format,webp", self.address), wide / self.size[0] as f64, 1)
    }
    /// What is drawn of it, with a little of the dark around it, and `per` metres in a pixel. `made`: how large the file is beside the picture.
    /// Places are counted from its `origin`, the same for all floors of a region.
    fn grid(&self, k: f64, per: f64, name: String, address: String, made: f64, lines: usize) -> Grid {
        // Pixels of the picture for one of the grid.
        let step = k * per;
        let ([l, t], [r, b]) = ([0, 1].map(|i| ((self.shown[i] as f64 - 60.0) / step).round() as i32), [2, 3].map(|i| ((self.shown[i] as f64 + 60.0) / step).round() as i32));
        Grid {
            size: ((r - l).max(1) as u32, (b - t).max(1) as u32), per, x: l as f64 * per - self.origin[0] / k, y: t as f64 * per - self.origin[1] / k,
            tiles: vec![Tile { name, address, at: (-l, -t), wide: WHOLE, high: WHOLE, light: 1.0, per: step * made }],
            ground: Some(0), levels: Some(LINES[lines]),
        }
    }
}
impl Floor {
    /// The picture of a room with a ring around this point.
    fn marked(&self, p: &Point) -> Option<String> {
        const RING: &str = "4peO";
        let address = &self.detail.slices.first()?.first()?.url;
        let [l, t, r, b] = self.crop_box.map(|v| v as f64);
        let (l, t) = ((l - 40.0).max(0.0), (t - 40.0).max(0.0));
        let (w, h) = ((r + 40.0).min(self.detail.total_size[0] as f64) - l, (b + 40.0).min(self.detail.total_size[1] as f64) - t);
        let size = (w.max(h) / 18.0).round().max(12.0);
        let (x, y) = ((self.detail.origin[0] + p.x_pos - l - size / 2.0).round(), (self.detail.origin[1] + p.y_pos - t - size * 0.57).round());
        if !address.starts_with(NEW) || !(0.0..4096.0).contains(&x) || !(0.0..4096.0).contains(&y) || x > w || y > h { return None }
        Some(format!("{address}?x-oss-process=image/crop,x_{l},y_{t},w_{w},h_{h}/watermark,text_{RING},color_E53935,size_{size},g_nw,x_{x},y_{y}/resize,w_960/format,jpg"))
    }
}

#[cfg(test)]
mod tests;
