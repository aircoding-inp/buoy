//! The floors of the official map: caves, halls, and what lies under water. The game's minimap lays their pictures upon the ground, which is dark then.
use crate::{TILE, corner};
use minimap::{Chart, Grid, Tile};

/// Of each picture its map, its floor, its name, with `@` for its tile, that tile, and which of its 1024 by 1024 pixels are drawn on: from x and y, to x and y.
const LAYERS: &str = include_str!("layers.txt");
/// So much of the ground around it, in metres, as the minimap shows of it on foot.
const AROUND: f64 = 80.0;
/// So far beyond what is drawn he may still stand on it.
const EDGE: f64 = 6.0;
/// How bright the ground is there.
const DARK: f64 = 0.25;

/// The floors that lie upon this chart. Players and places know them as that chart: what is there says itself on which floor it is.
pub fn charts(below: &Chart, pictures: &str) -> Vec<Chart> {
    struct Layer { address: String, at: (f64, f64), drawn: [f64; 4] }
    let mut all: Vec<(&str, Vec<Layer>)> = vec![];
    for l in LAYERS.lines() {
        let mut w = l.split(' ');
        let (Some(map), Some(floor), Some(name), Some(tile)) = (w.next(), w.next(), w.next(), w.next()) else { continue };
        let (Some((level, group)), Some((i, j))) = (floor.split_once('/'), tile.split_once('_')) else { continue };
        let (Ok(i), Ok(j)) = (i.parse::<f64>(), j.parse::<f64>()) else { continue };
        if map != below.id { continue }
        let at = corner(map, i, j);
        let m: Vec<f64> = w.filter_map(|v| v.parse::<f64>().ok()).map(|v| v * TILE / 1024.0).collect();
        let [x0, y0, x1, y1] = m[..] else { continue };
        let layer = Layer { address: format!("{pictures}/{map}/{group}/{}/{level}/{tile}.png", name.replace('@', tile)), at, drawn: [at.0 + x0, at.1 + y0, at.0 + x1, at.1 + y1] };
        match all.iter_mut().find(|a| a.0 == floor) { Some(a) => a.1.push(layer), None => all.push((floor, vec![layer])) }
    }
    all.into_iter().filter_map(|(floor, layers)| {
        let d = layers.iter().map(|l| l.drawn).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        let grid = |ground: &Grid, wide: u32, size: &str, how: &str| {
            let of = |v: f64| ((v / ground.per).floor()) as i32;
            let (i, j) = (of(d[0] - AROUND - ground.x), of(d[1] - AROUND - ground.y));
            let size_of = |from: f64, to: f64| ((to - from + 2.0 * AROUND) / ground.per).ceil() as u32;
            let area = (size_of(d[0], d[2]), size_of(d[1], d[3]));
            let mut tiles: Vec<Tile> = ground.tiles.iter().map(|t| Tile { at: (t.at.0 - i, t.at.1 - j), light: DARK, ..t.clone() }).collect();
            tiles.extend(layers.iter().map(|l| Tile { name: format!("{}-{}-{size}.webp", &pictures[..6.min(pictures.len())], l.address.split_once('/').map_or("", |a| a.1).trim_end_matches(".png").replace('/', "-")),
                address: format!("{}?x-oss-process=image/{how}format,webp", l.address), at: (((l.at.0 - ground.x) / ground.per).round() as i32 - i, ((l.at.1 - ground.y) / ground.per).round() as i32 - j), wide, high: wide, per: 1.0, light: 1.0 }));
            tiles.retain(|t| t.at.0 < area.0 as i32 && t.at.1 < area.1 as i32 && t.at.0 + t.wide as i32 > 0 && t.at.1 + t.high as i32 > 0);
            Grid { size: area, x: ground.x + i as f64 * ground.per, y: ground.y + j as f64 * ground.per, per: ground.per, tiles, ground: ground.ground, levels: None }
        };
        Some(Chart { inside: true, known: below.id.clone(), within: Some([d[0] - EDGE, d[1] - EDGE, d[2] + EDGE, d[3] + EDGE]), id: format!("{}:{floor}", below.id), name: below.name.clone(), world: below.id.clone(),
            small: grid(&below.small, 256, "s", "resize,w_256/"), large: below.large.as_ref().map(|g| grid(g, 1024, "l", "")), ..Chart::default() })
    }).collect()
}

/// Those that have one, as it names them: of which map, its number there, its name.
pub const FLOORS: &[(&str, &str, &str)] = &[
    ("8", "-1/1", "叩天关·上层"),
    ("8", "-2/1", "叩天关·中层"),
    ("8", "-3/1", "叩天关·下层"),
    ("8", "-1/66", "锈骨哨卡"),
    ("8", "-1/2", "环木阙·上层"),
    ("8", "-2/2", "环木阙·中层"),
    ("8", "-3/2", "环木阙·下层"),
    ("8", "-1/67", "游隼之瞳"),
    ("8", "-1/3", "眠龙庭·上层"),
    ("8", "-2/3", "眠龙庭·下层"),
    ("8", "-1/68", "蚀骨洞窟"),
    ("8", "-1/69", "提灯海窟"),
    ("8", "-1/70", "日光岩洞"),
    ("8", "-1/71", "褐瑚洞"),
    ("8", "-1/7", "寒雾深坑"),
    ("8", "-1/72", "赤瑚洞"),
    ("8", "-1/8", "浮光海窟"),
    ("8", "-1/73", "红丝绒之路"),
    ("8", "-1/9", "愚人乐土"),
    ("8", "-1/74", "穹泉山"),
    ("8", "-1/10", "赞悼圣迹 · 地下"),
    ("8", "-1/75", "穹泉山北"),
    ("8", "-1/11", "岩栖残垣"),
    ("8", "-1/76", "康耐特隧道"),
    ("8", "-1/12", "沉没幻想·遗址"),
    ("8", "-1/77", "盲窟"),
    ("8", "-1/13", "青栎庭院·下层"),
    ("8", "-1/78", "奥瑞亚海域表层区域"),
    ("8", "-2/78", "奥瑞亚海域中层区域"),
    ("8", "-3/78", "奥瑞亚海域全景区域"),
    ("8", "-4/78", "奥瑞亚海域底层区域"),
    ("8", "-5/78", "奥瑞亚海域深渊区域"),
    ("8", "-1/79", "弃梦隧道"),
    ("8", "-1/18", "秘藏之地·地下一层"),
    ("8", "-2/18", "秘藏之地·地下二层"),
    ("8", "-1/19", "阿维纽林·地下旧址"),
    ("8", "-1/20", "石龙寝上层"),
    ("8", "-2/20", "石龙寝下层"),
    ("8", "-1/21", "弥诺斯地下水道"),
    ("8", "-1/23", "静思所"),
    ("8", "-1/24", "鸣猎之穴"),
    ("8", "-1/25", "赤林岩窟"),
    ("8", "-1/26", "赤林西喉"),
    ("8", "-1/27", "溶蚀地窟"),
    ("8", "-1/44", "天槎空间站"),
    ("8", "-2/44", "封锁舱段·天槎空间站"),
    ("8", "-3/44", "实验舱段一区·天槎空间站"),
    ("8", "-4/44", "实验舱段二区·天槎空间站"),
    ("8", "-1/45", "观测廊道"),
    ("8", "-1/46", "永冻遗航"),
    ("8", "-1/47", "渐湖"),
    ("8", "-1/48", "元林再生舱"),
    ("8", "-1/54", "中枢构间"),
    ("8", "-1/55", "万机台"),
    ("8", "-1/56", "幽锁层·三层"),
    ("8", "-2/56", "幽锁层·二层"),
    ("8", "-3/56", "幽锁层"),
    ("8", "-4/56", "雾隐枢"),
    ("8", "-1/57", "雾隐帘洞"),
    ("8", "-1/58", "雾隐阁·上层"),
    ("8", "-2/58", "雾隐阁·下层"),
    ("8", "-1/59", "隐秘入口"),
    ("900", "-1/4", "金枝地·二层"),
    ("900", "-2/4", "金枝地·一层"),
    ("900", "-1/5", "一层·谬误收容所"),
    ("900", "-2/5", "地下一层·谬误收容所"),
    ("900", "-1/6", "艾多斯之镜·神秘房间"),
    ("902", "-1/16", "声骸藏区1楼"),
    ("902", "-2/16", "声骸藏区2楼"),
    ("902", "-3/16", "声骸藏区3楼"),
    ("902", "-4/16", "声骸藏区4楼"),
    ("902", "-1/17", "金库未知区域内部"),
    ("902", "-1/14", "声骸站台内部"),
    ("902", "-1/15", "贵金属与艺术品藏区1楼"),
    ("902", "-2/15", "贵金属与艺术品藏区2楼"),
    ("902", "-3/15", "贵金属与艺术品藏区3楼"),
    ("902", "-4/15", "贵金属与艺术品藏区4楼"),
    ("905", "-1/22", "蓄能中枢下层"),
    ("906", "-1/32", "眶折谷·北段"),
    ("906", "-1/33", "眶折谷·本段"),
    ("906", "-1/34", "眶折谷·南段"),
    ("906", "-1/35", "落辉长隧"),
    ("906", "-1/36", "联坠长廊·地下段"),
    ("906", "-1/37", "联坠长廊·基座段"),
    ("906", "-1/38", "深浮长廊"),
    ("906", "-1/39", "日树核心"),
    ("906", "-1/40", "一层·第一日树"),
    ("906", "-2/40", "二层·第一日树"),
    ("906", "-3/40", "三层·第一日树"),
    ("906", "-1/41", "一层·第二日树"),
    ("906", "-2/41", "二层·第二日树"),
    ("906", "-3/41", "三层·第二日树"),
    ("906", "-1/42", "一层·第三日树"),
    ("906", "-2/42", "二层·第三日树"),
    ("906", "-1/43", "一层·第四日树"),
    ("906", "-2/43", "二层·第四日树"),
    ("906", "-1/30", "星炬学院·广场区"),
    ("906", "-2/30", "星炬学院·教学区"),
    ("906", "-3/30", "星炬学院·运载区"),
    ("906", "-4/30", "文献中心·休憩区"),
    ("906", "-1/31", "溺森涡道"),
    ("909", "-1/49", "明日阈限"),
    ("909", "-1/50", "栖光岩窟"),
    ("909", "-1/51", "未竟残舍"),
    ("909", "-1/52", "入口·虚妄摇篮"),
    ("909", "-2/52", "一层·虚妄摇篮"),
    ("909", "-3/52", "二层·虚妄摇篮"),
    ("909", "-1/53", "锈丘"),
    ("912", "-1/64", "朔寒窟·上层"),
    ("912", "-2/64", "朔寒窟·下层"),
    ("912", "-1/65", "临渊窟"),
    ("912", "-1/60", "悬瀑秘窟"),
    ("912", "-1/61", "千绽窟"),
    ("912", "-1/62", "徊心墟"),
    ("912", "-1/63", "沉凄渡·上层"),
    ("912", "-2/63", "沉凄渡·下层"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A map with the tiles that have a floor on them.
    fn ground(map: &str) -> Chart {
        let mut tiles: Vec<(i32, i32)> = LAYERS.lines().filter(|l| l.split(' ').next() == Some(map)).map(|l| { let (i, j) = l.split(' ').nth(3).unwrap().split_once('_').unwrap(); (i.parse().unwrap(), -j.parse::<i32>().unwrap()) }).collect();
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
            let below = ground(map);
            for c in charts(&below, "pictures") {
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
        assert_eq!(pictures, LAYERS.lines().count());
    }
}
