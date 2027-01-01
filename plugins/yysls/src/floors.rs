//! What lies below the ground. 17173 draws every cave beside its map of the land above, floor after floor, each as large as it liked; its lists
//! have the places there. Where a cave lies below that ground is known of one only: every other one is a map by itself.
//!
//! How large each is drawn was measured by the minimaps on the photos of its places (2026-12-31): below the ground the game shows 0.244 metres for
//! each of their pixels in a picture 1080 high, a fifth of what it shows in the open, and in 鬼市子 as much as in towns.
use crate::PER;
use minimap::{Chart, Grid, Tile};

pub const FROM: &str = "https://ue.17173cdn.com/a/terra/tiles/yysls/";
/// Boxes are told in pixels of this zoom, from the first tile of the picture on.
const ZOOM: u32 = 11;
const TILE: f64 = 256.0;

type Cut = [i32; 4];
/// `of`: the list and the picture it is on; `map`: the land above. `lies`: where the `pin` of its floor lies on that, in metres, if it is known.
pub struct Cave { pub id: &'static str, pub name: &'static str, pub of: u32, pub map: &'static str, pub lies: Option<(f64, f64)>, pub floors: &'static [Floor] }
/// `drawn`: from where to where, left, top, right and bottom. `but`: what lies in there and is drawn of something else, by whole tiles.
/// `per`: metres in a pixel. `pin`: what lies at 0, 0; a spot that several floors have, such as a tower, lies there on each of them. Of the others it
/// is not known how they lie to each other: the middle of each is there. `seen`: tiles so wide that the minimap can be found on them.
pub struct Floor { pub name: &'static str, drawn: Cut, but: &'static [Cut], per: f64, pin: (f64, f64), seen: Option<u32> }

const fn floor(name: &'static str, per: f64, drawn: Cut) -> Floor { Floor { name, drawn, but: &[], per, pin: ((drawn[0] + drawn[2]) as f64 / 2.0, (drawn[1] + drawn[3]) as f64 / 2.0), seen: None } }
const fn cave(id: &'static str, name: &'static str, of: u32, map: &'static str, floors: &'static [Floor]) -> Cave { Cave { id, name, of, map, lies: None, floors } }
/// All around 清河 but one are drawn alike.
const ALIKE: f64 = 0.797;
/// So wide 鬼市子 is as large as its photos say, 0.99 metres in a pixel.
const TOWN: u32 = 158;
pub static CAVES: [Cave; 12] = [
    cave("ruoshuian", "弱水岸地下", 3000, "qinghe", &[floor("地下一层", ALIKE, [100, 650, 190, 740]), floor("地下二层", ALIKE, [100, 765, 230, 920])]),
    cave("foguangding", "佛光顶地下", 3000, "qinghe", &[floor("地下一层", ALIKE, [845, 78, 1330, 340]), floor("地下二层", ALIKE, [1380, 196, 1500, 340])]),
    cave("jiangjunci", "将军祠地下", 3000, "qinghe", &[floor("地下一层", ALIKE, [1930, 880, 2020, 975]), floor("地下二层", ALIKE, [1905, 1000, 2048, 1072]), floor("地下三层", ALIKE, [1905, 1096, 2048, 1232])]),
    // Laid on the ground by an opened map that shows both: 676 of 853 spots of the cave and 51 of the ground agree.
    Cave { lies: Some((2203.8, 1695.1)), ..cave("yanbeimeng", "燕北盟遗址", 3000, "qinghe", &[Floor { pin: (1790.0, 1262.0), ..floor("", 0.801, [1790, 1262, 2048, 1530]) }]) },
    cave("danya", "丹崖地下", 3000, "qinghe", &[floor("", 1.52, [1485, 1415, 1775, 1650])]),
    // The tower with eight sides goes through all three.
    cave("chunqiu", "春秋别馆地下", 3000, "qinghe", &[
        Floor { pin: (1098.0, 1746.0), ..floor("地下一层", ALIKE, [1075, 1685, 1165, 1770]) },
        Floor { pin: (1287.0, 1744.0), ..floor("地下二层", ALIKE, [1180, 1705, 1335, 1800]) },
        Floor { pin: (1509.0, 1730.0), ..floor("地下三层", ALIKE, [1370, 1690, 1540, 1790]) },
    ]),
    cave("taiping", "太平钟楼地下", 3000, "qinghe", &[floor("地下一层", ALIKE, [900, 1890, 985, 1990]), floor("地下二层", ALIKE, [1015, 1890, 1190, 2000])]),
    cave("yingyuan", "萤渊", 3000, "qinghe", &[
        Floor { but: &[[400, 1800, 512, 2048], [440, 1720, 512, 1800]], ..floor("地下一层", ALIKE, [0, 1385, 470, 1945]) },
        Floor { but: &[[640, 1664, 768, 1728]], ..floor("地下二层", ALIKE, [425, 1685, 765, 2045]) },
    ]),
    // 17173 has 鱼泊川 on the picture; its travel point and the titles of the places have what the game says. The two rafts are on the second and the third.
    cave("yubaichuan", "鱼柏川地下", 3003, "kaifeng", &[
        floor("地下一层", 0.44, [1125, 331, 1250, 400]),
        Floor { pin: (1223.0, 535.0), ..floor("地下二层", 0.249, [1067, 440, 1370, 705]) },
        Floor { pin: (926.0, 427.0), ..floor("地下三层", 0.249, [825, 335, 995, 475]) },
        floor("地下四层", 0.249, [760, 560, 1100, 1035]),
    ]),
    // Nobody has sent a photo from the third, nor from 熔炉区: these are as large as makes their passages as wide as the others.
    cave("kuangxu", "旷虚幽间", 3003, "kaifeng", &[
        floor("一层", 0.285, [330, 1430, 440, 1600]),
        Floor { but: &[[256, 1408, 512, 1664], [768, 1792, 896, 2048]], ..floor("二层", 0.309, [370, 1450, 860, 1930]) },
        floor("三层", 0.6, [745, 1845, 870, 2020]),
    ]),
    cave("ronglu", "熔炉区地下", 3003, "kaifeng", &[floor("一层", 0.55, [955, 2180, 1110, 2310]), floor("二层", 0.25, [640, 2180, 900, 2540])]),
    cave("guishizi", "鬼市子", 3003, "kaifeng", &[Floor { seen: Some(TOWN), ..floor("", PER * TOWN as f64 / 512.0, [3290, 2200, 3985, 2820]) }]),
];

/// The picture that belongs to a list: its folder, and the first tile both ways at `ZOOM`. They have a new folder whenever they draw it anew.
fn sheet(of: u32) -> (&'static str, i32) { if of == 3000 { ("3000_v4_uN4cS8", 1016) } else { ("3003_v8_65jd2", 1012) } }

/// Where a place of a list lies that is below the ground. `x`, `y`: in pixels of the zoom 13, counted over the whole world.
pub struct Below { pub cave: &'static Cave, pub floor: usize, pub x: f64, pub y: f64 }
pub fn below(of: u32, x: f64, y: f64) -> Option<Below> {
    let caves = CAVES.iter().filter(move |c| c.of == of);
    let first = caves.clone().next().map(|_| sheet(of).1 as f64 * TILE)?;
    let (x, y) = (x / 4.0 - first, y / 4.0 - first);
    let on = |f: &Floor, more: f64| x >= f.drawn[0] as f64 - more && x <= f.drawn[2] as f64 + more && y >= f.drawn[1] as f64 - more && y <= f.drawn[3] as f64 + more && !f.but.iter().any(|b| (b[0]..b[2]).contains(&(x as i32)) && (b[1]..b[3]).contains(&(y as i32)));
    // Some players have pointed beside it.
    [0.0, 6.0].iter().find_map(|more| caves.clone().find_map(|c| c.floors.iter().position(|f| on(f, *more)).map(|n| (c, n)))).map(|(cave, n)| {
        let (f, (left, top)) = (&cave.floors[n], cave.lies.unwrap_or_default());
        Below { cave, floor: n, x: left + (x - f.pin.0) * f.per, y: top + (y - f.pin.1) * f.per }
    })
}

impl Cave {
    /// Of the chart of a floor, the how manieth from the top.
    pub fn chart(&self, floor: usize) -> String { if self.floors.len() > 1 { format!("{}-{}", self.id, floor + 1) } else { self.id.into() } }
    pub fn charts(&self) -> impl Iterator<Item = Chart> {
        let (left, top) = self.lies.unwrap_or_default();
        self.floors.iter().enumerate().map(move |(n, f)| {
            let own = Chart { id: self.chart(n), floor: f.name.into(), ..Chart::default() };
            // What the minimap shows of the others is so near that it is not looked for: they are for the eye.
            let c = match f.seen {
                Some(wide) => Chart { small: f.grid(self.of, 10, wide, (left, top)), mid: Some(f.grid(self.of, 11, wide, (left, top))), large: Some(f.grid(self.of, 12, wide, (left, top))), ..own },
                None => Chart { large: Some(f.grid(self.of, 12, TILE as u32, (left, top))), fine: Some(f.grid(self.of, 13, TILE as u32, (left, top))), ..own },
            };
            if self.lies.is_none() { return Chart { area: self.id.into(), ..c } }
            let at = |v: i32, pin: f64, from: f64| from + (v as f64 - pin) * f.per;
            let within = [at(f.drawn[0], f.pin.0, left), at(f.drawn[1], f.pin.1, top), at(f.drawn[2], f.pin.0, left), at(f.drawn[3], f.pin.1, top)];
            Chart { name: self.name.into(), known: self.map.into(), stack: self.id.into(), world: self.map.into(), inside: true, within: Some(within), ..c }
        })
    }
}
impl Floor {
    /// Its part of the picture at this zoom, tiles `wide` pixels.
    fn grid(&self, of: u32, zoom: u32, wide: u32, (left, top): (f64, f64)) -> Grid {
        let (folder, first) = sheet(of);
        // Of a tile in pixels of a box, and of a pixel there here.
        let side = TILE * 2f64.powi(ZOOM as i32 - zoom as i32);
        let by = wide as f64 / side;
        let from = [0, 1].map(|i| (self.drawn[i] as f64 * by).floor() as i32);
        let size = [0, 1].map(|i| ((self.drawn[i + 2] as f64 * by).ceil() as i32 - from[i]) as u32);
        let tiles = |i: usize| (self.drawn[i] as f64 / side).floor() as i32..(self.drawn[i + 2] as f64 / side).ceil() as i32;
        let first = (first as f64 * TILE / side) as i32;
        let own = |i: i32, j: i32| { let at = |v: i32| (v as f64 + 0.5) * side; !self.but.iter().any(|b| at(i) >= b[0] as f64 && at(i) < b[2] as f64 && at(j) >= b[1] as f64 && at(j) < b[3] as f64) };
        let tiles = tiles(1).flat_map(|j| tiles(0).map(move |i| (i, j))).filter(|(i, j)| own(*i, *j)).map(|(i, j)| {
            let at = format!("{folder}/{zoom}/{}_{}.png", first + j, first + i);
            Tile { name: at.replace('/', "-"), address: format!("{FROM}{at}?v1"), at: (i * wide as i32 - from[0], j * wide as i32 - from[1]), wide, high: wide, per: TILE / wide as f64, light: 1.0 }
        }).collect();
        Grid { size: (size[0], size[1]), x: left + (from[0] as f64 / by - self.pin.0) * self.per, y: top + (from[1] as f64 / by - self.pin.1) * self.per, per: self.per / by, tiles, ground: None, levels: None, curve: &[] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cave_is_cut_out_of_the_picture() {
        let all: Vec<Chart> = CAVES.iter().flat_map(Cave::charts).collect();
        assert_eq!(all.len(), 26);
        for c in &all {
            let grids: Vec<&Grid> = [Some(&c.small), c.mid.as_ref(), c.large.as_ref(), c.fine.as_ref()].into_iter().flatten().filter(|g| !g.tiles.is_empty()).collect();
            for g in &grids {
                assert!((g.x - grids[0].x).abs() < grids[0].per && (g.y - grids[0].y).abs() < grids[0].per, "{}: all sizes begin where the floor does", c.id);
                for t in &g.tiles { assert!(t.at.0 > -(t.wide as i32) && t.at.1 > -(t.high as i32) && t.at.0 < g.size.0 as i32 && t.at.1 < g.size.1 as i32, "{}: {} lies outside", c.id, t.name); }
            }
            assert!(c.picture().unwrap().contains("\"within\""), "{}: the page is not told where its tiles end", c.id);
        }
        // A map has the same metres for a pixel on all charts on which he is looked for.
        for c in all.iter().filter(|c| c.compared()) { for (g, by) in [(&c.small, 1.0), (c.mid.as_ref().unwrap(), 2.0), (c.large.as_ref().unwrap(), 4.0)] { assert!((g.per - PER / by).abs() < 1e-9, "{}", c.id); } }
    }
    #[test]
    fn a_place_lies_on_the_floor_where_it_was_put() {
        let world = |of: u32, x: f64, y: f64| ((sheet(of).1 as f64 * TILE + x) * 4.0, (sheet(of).1 as f64 * TILE + y) * 4.0);
        let at = |of: u32, x: f64, y: f64| { let (x, y) = world(of, x, y); below(of, x, y).map(|b| (b.cave.chart(b.floor), b.x.round(), b.y.round())) };
        assert_eq!(at(3000, 1287.0, 1744.0), Some(("chunqiu-2".into(), 0.0, 0.0)));
        assert_eq!(at(3000, 1297.0, 1744.0), Some(("chunqiu-2".into(), 8.0, 0.0)));
        // Two boxes lap over each other: what is cut out of the first belongs to the second.
        assert_eq!(at(3000, 450.0, 1850.0).unwrap().0, "yingyuan-2");
        assert_eq!(at(3003, 380.0, 1500.0).unwrap().0, "kuangxu-1");
        assert_eq!(at(3000, 1791.0, 1262.0), Some(("yanbeimeng".into(), 2205.0, 1695.0)));
        assert_eq!((at(3000, 1000.0, 1200.0), below(3005, 0.0, 0.0).is_none()), (None, true));
    }
}
