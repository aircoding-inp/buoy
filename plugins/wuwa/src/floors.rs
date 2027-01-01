//! The floors of the official map: caves, halls, towers, and what lies under water. The game's minimap lays their pictures upon the ground, which is dark then.
//! What there is and what it is called the map says itself, in a file for each version of its pictures, so a new one appears by itself. Here is only
//! what it does not say.
use crate::{TILE, corner};
use minimap::{Chart, Grid, Tile};
use serde::Deserialize;

/// Of each picture its map, its floor, its tile, and which of its 1024 by 1024 pixels are drawn on: from x and y, to x and y; nothing after the tile if none
/// are. One that does not stand here counts as drawn all over.
const LAYERS: &str = include_str!("layers.txt");
/// The buildings above the ground. The map counts their floors from the bottom, all others from the top: in each of these the things lie higher from
/// one floor to the next, on the trees of 拉海洛 from 250 to 610 metres, with the ground around them at 40.
const ABOVE: [(&str, &str); 8] = [("902", "15"), ("902", "16"), ("906", "30"), ("906", "39"), ("906", "40"), ("906", "41"), ("906", "42"), ("906", "43")];
/// So much of the ground around it, in metres, as the minimap shows of it on foot.
const AROUND: f64 = 80.0;
/// So far beyond what is drawn he may still stand on it.
const EDGE: f64 = 6.0;
/// What lies further than this from all that is drawn of its building, and on another one, belongs to that: the map has a few such.
const ASTRAY: f64 = 50.0;
/// How bright the ground is there.
const DARK: f64 = 0.25;

/// A cave, a hall, a tower, as the map has it.
#[derive(Deserialize)]
pub struct Building { id: String, name: String, floors: Vec<Level> }
/// `tiles`: where its pictures lie, from the folder of its map on.
#[derive(Deserialize)]
struct Level { id: String, name: String, #[serde(default)] sort: i64, #[serde(default)] tiles: Vec<String> }

/// `id`: of its chart. `said`: what the places have as their `level`. `called`: the building as the map calls it, and `name` as we do. `drawn`: from where to where, in metres.
pub struct Floor { pub id: String, map: String, said: String, stack: String, called: String, name: String, floor: String, pub above: bool, layers: Vec<Layer>, drawn: Option<[f64; 4]> }
struct Layer { address: String, at: (f64, f64) }
#[derive(Default)]
pub struct Floors(Vec<Floor>);

impl Floors {
    /// `region`: whether a region is called so.
    pub fn read(&mut self, map: &str, all: Vec<Building>, region: &dyn Fn(&str) -> bool) {
        for b in all {
            let above = ABOVE.contains(&(map, &b.id));
            let (name, floors) = names(&b, region);
            let mut new: Vec<(i64, Floor)> = b.floors.iter().zip(floors).map(|(l, floor)| {
                let (mut layers, mut drawn) = (vec![], None::<[f64; 4]>);
                for t in &l.tiles {
                    let tile = t.rsplit('/').next().and_then(|t| t.strip_suffix(".png")).unwrap_or("");
                    let Some((i, j)) = tile.split_once('_').and_then(|(i, j)| Some((i.parse::<f64>().ok()?, j.parse::<f64>().ok()?))) else { continue };
                    let known = LAYERS.lines().find_map(|k| { let mut w = k.split(' '); (w.next()? == map && w.next()? == l.id && w.next()? == tile).then(|| w.filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<_>>()) });
                    let [x0, y0, x1, y1] = match known.as_deref() { None => [0.0, 0.0, 1024.0, 1024.0], Some(&[a, b, c, d]) => [a, b, c, d], Some(_) => continue }.map(|v| v * TILE / 1024.0);
                    let at = corner(map, i, j);
                    let a = [at.0 + x0, at.1 + y0, at.0 + x1, at.1 + y1];
                    drawn = Some(drawn.map_or(a, |d| [d[0].min(a[0]), d[1].min(a[1]), d[2].max(a[2]), d[3].max(a[3])]));
                    layers.push(Layer { address: format!("{map}{t}"), at });
                }
                (l.sort, Floor { id: id(map, &l.id), map: map.into(), said: l.id.clone(), stack: format!("{map}/{}", b.id), called: b.name.clone(), name: name.clone(), floor, above, layers, drawn })
            }).collect();
            new.sort_by_key(|f| f.0);
            if above { new.reverse(); }
            self.0.extend(new.into_iter().map(|f| f.1));
        }
    }
    fn on(&self, map: &str) -> impl Iterator<Item = &Floor> { self.0.iter().filter(move |f| f.map == map) }
    /// All floors of the building that `level` names, which may be no more than its number: `-1000000/7`.
    fn building(&self, map: &str, level: &str) -> Vec<&Floor> {
        let stack = level.split_once('/').map(|l| format!("{map}/{}", l.1));
        self.on(map).filter(|f| Some(&f.stack) == stack.as_ref()).collect()
    }
    /// The floors on whose ground this lies, if they are all of one building.
    fn under(&self, map: &str, x: f64, y: f64) -> Vec<&Floor> {
        let all: Vec<&Floor> = self.on(map).filter(|f| f.drawn.is_some() && f.off(x, y) == 0.0).collect();
        if all.iter().all(|f| f.stack == all[0].stack) { all } else { vec![] }
    }
    /// The floor of a place that the map puts on `level`; an error that says whether it is above the ground where only the building is certain.
    pub fn of(&self, map: &str, level: &str, x: f64, y: f64) -> Option<Result<&Floor, bool>> {
        let own = self.building(map, level);
        let first = own.first()?;
        if own.iter().all(|f| f.off(x, y) > ASTRAY) && let [f] = self.under(map, x, y)[..] { return Some(Ok(f)) }
        Some(own.iter().find(|f| f.said == level).or(Some(first).filter(|_| own.len() == 1)).copied().ok_or(first.above))
    }
    /// Where a door leads: all floors of its building, first the one on which one comes in. `words`: what the map says of it.
    pub fn behind(&self, map: &str, level: &str, words: &str, x: f64, y: f64) -> Vec<&Floor> {
        let mut own = self.building(map, level);
        if own.iter().all(|f| f.off(x, y) > ASTRAY) {
            let other = self.under(map, x, y).first().copied().or_else(|| self.on(map).find(|f| own.is_empty() && words.contains(&f.called)));
            if let Some(o) = other { own = self.on(map).filter(|f| f.stack == o.stack).collect(); }
        }
        if own.first().is_some_and(|f| f.above) { own.reverse(); }
        own.sort_by_key(|f| f.said != level);
        own
    }
    /// The charts of the floors that lie upon this one. Players and places know them as that chart: what is there says itself on which floor it is.
    pub fn charts(&self, below: &Chart, pictures: &str) -> Vec<Chart> { self.on(&below.id).map(|f| f.chart(below, pictures)).collect() }
}

impl Floor {
    /// How far outside of what is drawn of it, in metres.
    fn off(&self, x: f64, y: f64) -> f64 { self.drawn.map_or(0.0, |[l, t, r, b]| (l - x).max(x - r).max(0.0).hypot((t - y).max(y - b).max(0.0))) }
    /// Whether these words only say that this is the way in.
    pub fn only_names(&self, words: &str) -> bool { words.ends_with("入口") || words == self.called }
    fn chart(&self, below: &Chart, pictures: &str) -> Chart {
        let chart = Chart { inside: true, known: below.id.clone(), id: self.id.clone(), name: self.name.clone(), floor: self.floor.clone(), stack: self.stack.clone(), above: self.above, world: below.id.clone(), ..Chart::default() };
        let Some(d) = self.drawn else { return chart };
        let grid = |ground: &Grid, wide: u32, size: &str, how: &str| {
            let of = |v: f64| ((v / ground.per).floor()) as i32;
            let (i, j) = (of(d[0] - AROUND - ground.x), of(d[1] - AROUND - ground.y));
            let size_of = |from: f64, to: f64| ((to - from + 2.0 * AROUND) / ground.per).ceil() as u32;
            let area = (size_of(d[0], d[2]), size_of(d[1], d[3]));
            let mut tiles: Vec<Tile> = ground.tiles.iter().map(|t| Tile { at: (t.at.0 - i, t.at.1 - j), light: DARK, ..t.clone() }).collect();
            tiles.extend(self.layers.iter().map(|l| Tile { name: format!("{}-{}-{size}.webp", &pictures[..6.min(pictures.len())], l.address.trim_end_matches(".png").replace('/', "-")),
                address: format!("{pictures}/{}?x-oss-process=image/{how}format,webp", l.address), at: (((l.at.0 - ground.x) / ground.per).round() as i32 - i, ((l.at.1 - ground.y) / ground.per).round() as i32 - j), wide, high: wide, per: 1.0, light: 1.0 }));
            tiles.retain(|t| t.at.0 < area.0 as i32 && t.at.1 < area.1 as i32 && t.at.0 + t.wide as i32 > 0 && t.at.1 + t.high as i32 > 0);
            Grid { size: area, x: ground.x + i as f64 * ground.per, y: ground.y + j as f64 * ground.per, per: ground.per, tiles, ground: ground.ground, levels: None, curve: &[] }
        };
        Chart { within: Some([d[0] - EDGE, d[1] - EDGE, d[2] + EDGE, d[3] + EDGE]), small: grid(&below.small, 256, "s", "resize,w_256/"), large: below.large.as_ref().map(|g| grid(g, 1024, "l", "")), ..chart }
    }
}

/// Of the chart of the floor that the places of this map call so.
pub fn id(map: &str, level: &str) -> String { format!("{map}:{level}") }
/// What a building is called, and each of its floors: `叩天关·上层` is 叩天关 and 上层. One that is alone has a name of its own only if it says more.
fn names(b: &Building, region: &dyn Fn(&str) -> bool) -> (String, Vec<String>) {
    let plain = |t: &str| t.trim_matches([' ', '·']).to_string();
    let beside = |f: &Level, name: &str| if f.name.contains(name) { plain(&f.name.replacen(name, "", 1)) } else { f.name.clone() };
    if let [f] = &b.floors[..] {
        // The one cave of 虎口山脉 is called like the region. Of two names that have nothing in common the building's is right: the map has mixed up
        // those of the floors of 永冻遗航 and 观测廊道, as the names of their pictures and the words of the places there say.
        let name = if region(&b.name) { &f.name } else { &b.name };
        return (plain(name), vec![if f.name.contains(name) { beside(f, name) } else { String::new() }])
    }
    // 奥瑞亚海域表层区域 is what the map calls all five of that sea: then it is what they have in common.
    let of_all = b.floors.iter().any(|f| f.name != b.name && f.name.contains(&b.name));
    let common = b.floors.iter().map(|f| f.name.as_str()).reduce(|a, f| &a[..a.char_indices().zip(f.chars()).take_while(|((_, a), f)| a == f).map(|((i, a), _)| i + a.len_utf8()).last().unwrap_or(0)]).map(plain).unwrap_or_default();
    let name = if !of_all && common.chars().count() > 1 { common } else { b.name.clone() };
    let floors = b.floors.iter().map(|f| Some(beside(f, &name)).filter(|t| !t.is_empty()).unwrap_or(f.name.clone())).collect();
    (name, floors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn building(id: &str, name: &str, floors: &[(&str, &str)]) -> Building { Building { id: id.into(), name: name.into(), floors: floors.iter().map(|(id, name)| Level { id: id.to_string(), name: name.to_string(), sort: 0, tiles: vec![] }).collect() } }
    /// All that LAYERS knows, as the map's own file has it: a building of one map with its floors, called by their numbers.
    fn known(map: &str) -> Vec<Building> {
        let mut all: Vec<Building> = vec![];
        for l in LAYERS.lines().filter(|l| l.split(' ').next() == Some(map)) {
            let mut w = l.split(' ').skip(1);
            let (floor, tile) = (w.next().unwrap(), w.next().unwrap());
            let (level, id) = floor.split_once('/').unwrap();
            let b = match all.iter().position(|b| b.id == id) { Some(i) => i, None => { all.push(building(id, id, &[])); all.len() - 1 } };
            let f = match all[b].floors.iter().position(|f| f.id == floor) { Some(i) => i, None => { all[b].floors.push(Level { id: floor.into(), name: format!("{id}·{level}"), sort: 0, tiles: vec![] }); all[b].floors.len() - 1 } };
            all[b].floors[f].tiles.push(format!("/{id}/T/{level}/{tile}.png"));
        }
        all
    }
    /// A map with the tiles that have a floor on them.
    fn ground(map: &str) -> Chart {
        let mut tiles: Vec<(i32, i32)> = LAYERS.lines().filter(|l| l.split(' ').next() == Some(map)).map(|l| { let (i, j) = l.split(' ').nth(2).unwrap().split_once('_').unwrap(); (i.parse().unwrap(), -j.parse::<i32>().unwrap()) }).collect();
        tiles.sort();
        tiles.dedup();
        let tiles: Vec<_> = tiles.into_iter().map(|(i, j)| (i, j, format!("{i}_{j}"), format!("{i}_{j}"))).collect();
        let (x, y) = corner(map, 0.0, 0.0);
        let grid = |wide: u32| Grid::of(&tiles, wide, TILE / wide as f64, x, y, 1.0).unwrap();
        Chart { id: map.into(), small: grid(256), large: Some(grid(1024)), ..Chart::default() }
    }

    #[test]
    fn every_floor_lies_where_it_is_drawn() {
        let mut maps: Vec<&str> = LAYERS.lines().filter_map(|l| l.split(' ').next()).collect();
        maps.dedup();
        let mut pictures = 0;
        for map in maps {
            let (below, mut floors) = (ground(map), Floors::default());
            floors.read(map, known(map), &|_| false);
            for c in floors.charts(&below, "pictures") {
                let within = c.within.unwrap();
                assert!(c.inside && c.known == map, "{}", c.id);
                for g in [&c.small, c.large.as_ref().unwrap()] {
                    let layers: Vec<&Tile> = g.tiles.iter().filter(|t| t.light == 1.0).collect();
                    assert!(!layers.is_empty() && g.tiles.iter().any(|t| t.light == DARK), "{}: a floor without a picture or without ground", c.id);
                    // All that is drawn lies on the chart, and each picture where the ground's tile lies.
                    let (right, foot) = (g.x + g.size.0 as f64 * g.per, g.y + g.size.1 as f64 * g.per);
                    assert!(g.x <= within[0] && g.y <= within[1] && right >= within[2] && foot >= within[3], "{}", c.id);
                    for l in &layers { assert!(g.tiles.iter().any(|t| t.light == DARK && (t.at.0 - l.at.0).abs() <= 1 && (t.at.1 - l.at.1).abs() <= 1), "{}: {}", c.id, l.name); }
                    if g.per == c.small.per { pictures += layers.len(); }
                }
            }
        }
        assert_eq!(pictures, LAYERS.lines().filter(|l| l.split(' ').count() == 7).count());
    }

    #[test]
    fn a_floor_is_called_what_tells_it_from_the_others() {
        let said = |name: &str, floors: &[&str]| names(&building("1", name, &floors.iter().map(|f| ("", *f)).collect::<Vec<_>>()), &|n| n == "虎口山脉");
        for (name, floors, building, own) in [
            ("叩天关", &["叩天关·上层", "叩天关·中层"][..], "叩天关", &["上层", "中层"][..]), ("石龙寝", &["石龙寝上层", "石龙寝下层"], "石龙寝", &["上层", "下层"]),
            ("第一日树", &["一层·第一日树", "二层·第一日树"], "第一日树", &["一层", "二层"]), ("秘藏之地", &["秘藏之地·地下一层", "秘藏之地·地下二层"], "秘藏之地", &["地下一层", "地下二层"]),
            ("星炬学院", &["星炬学院·广场区", "文献中心·休憩区"], "星炬学院", &["广场区", "文献中心·休憩区"]), ("幽锁层", &["幽锁层·三层", "幽锁层", "雾隐枢"], "幽锁层", &["三层", "幽锁层", "雾隐枢"]),
            ("奥瑞亚海域表层区域", &["奥瑞亚海域表层区域", "奥瑞亚海域中层区域"], "奥瑞亚海域", &["表层区域", "中层区域"]),
            ("锈丘", &["锈丘"], "锈丘", &[""]), ("艾多斯之镜", &["艾多斯之镜·神秘房间"], "艾多斯之镜", &["神秘房间"]), ("虎口山脉", &["寒雾深坑"], "寒雾深坑", &[""]), ("永冻遗航", &["观测廊道"], "永冻遗航", &[""]),
        ] { assert_eq!(said(name, floors), (building.to_string(), own.iter().map(|f| f.to_string()).collect::<Vec<_>>())); }
    }

    /// Two towers and a cave, each a tile, and between them nothing.
    fn three() -> Floors {
        let mut all = vec![building("40", "树", &[("-1/40", "一层·树"), ("-2/40", "二层·树")]), building("900", "洞", &[("-1/900", "洞")]), building("901", "井", &[("-1/901", "井·上层"), ("-2/901", "井·下层")])];
        for (b, tile) in all.iter_mut().zip(["1_0", "5_0", "9_0"]) { for f in &mut b.floors { f.tiles.push(format!("/{}/T/-1/{tile}.png", b.id)); } }
        let mut floors = Floors::default();
        floors.read("906", all, &|_| false);
        floors
    }
    fn ids<'a>(of: impl IntoIterator<Item = &'a Floor>) -> Vec<&'a str> { of.into_iter().map(|f| f.id.as_str()).collect() }

    #[test]
    fn a_new_building_is_there_by_itself_and_all_go_from_the_top() {
        let floors = three();
        assert_eq!(ids(&floors.0), ["906:-2/40", "906:-1/40", "906:-1/900", "906:-1/901", "906:-2/901"]);
        let grid = |wide: u32| Grid::of(&(0..10).map(|i| (i, 0, format!("{i}"), String::new())).collect::<Vec<_>>(), wide, TILE / wide as f64, -TILE, 0.0, 1.0).unwrap();
        let charts = floors.charts(&Chart { id: "906".into(), small: grid(256), large: Some(grid(1024)), ..Chart::default() }, "pictures");
        assert_eq!(charts.iter().map(|c| (c.name.as_str(), c.floor.as_str(), c.above)).collect::<Vec<_>>(), [("树", "二层", true), ("树", "一层", true), ("洞", "", false), ("井", "上层", false), ("井", "下层", false)]);
        // Nobody knows yet what of it is drawn, so he may be anywhere on it.
        assert_eq!(charts[2].within, Some([4.0 * TILE - EDGE, -EDGE, 5.0 * TILE + EDGE, TILE + EDGE]));
        assert!(charts.iter().all(|c| c.compared() && c.picture().is_some()));
    }
    #[test]
    fn a_place_far_from_its_building_is_on_the_one_where_it_lies() {
        let (floors, on) = (three(), |level: &str, x: f64| three().of("906", level, x, 100.0).map(|f| f.map(|f| f.id.clone())));
        assert_eq!(on("-2/901", 8.0 * TILE + 10.0), Some(Ok("906:-2/901".into())));
        assert_eq!(on("-1/901", 8.0 * TILE - 40.0), Some(Ok("906:-1/901".into())), "at its edge");
        assert_eq!(on("-1/901", 4.0 * TILE + 10.0), Some(Ok("906:-1/900".into())));
        assert_eq!(on("-1/900", 8.0 * TILE + 10.0), Some(Ok("906:-1/900".into())), "on which floor there nobody says");
        assert_eq!((on("-1000000/900", 4.0 * TILE + 10.0), on("-1000000/901", 8.0 * TILE + 10.0), on("-1000000/40", 10.0), on("-1/7", 4.0 * TILE + 10.0)), (Some(Ok("906:-1/900".into())), Some(Err(false)), Some(Err(true)), None));
        // A tower is entered at its foot, and a door leads to the building on which it stands.
        let behind = |level: &str, words: &str, x: f64| ids(floors.behind("906", level, words, x, 100.0));
        assert_eq!(behind("-1000000/40", "", 10.0), ["906:-1/40", "906:-2/40"]);
        assert_eq!(behind("-2/901", "", 8.0 * TILE), ["906:-2/901", "906:-1/901"]);
        assert_eq!((behind("-1000000/901", "", 4.0 * TILE + 10.0), behind("0", "", 4.0 * TILE + 10.0), behind("0", "洞地下入口", 6.0 * TILE)), (vec!["906:-1/900"], vec!["906:-1/900"], vec!["906:-1/900"]));
        assert!(behind("0", "", 6.0 * TILE).is_empty());
    }
}
