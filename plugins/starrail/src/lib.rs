//! 《崩坏：星穹铁道》: the official map as somebody has kept it. Each floor of each region is a chart of its own with one picture; what is
//! drawn on it, white lines around where one can walk, the minimap shows in the same way, with the world shining through.
use minimap::buoy::{Corner, Settings, json};
use minimap::map::Places;
use minimap::{Arrow, Chart, Grid, Lists, Look, Made, Open, Tile};
use serde::Deserialize;
use std::collections::BTreeMap;

struct StarRail;
minimap::game!(StarRail);

/// The worlds, and the file each is described in, as places.txt fetches them.
const WORLDS: [(&str, &str); 6] = [("train", "星穹列车"), ("herta", "空间站「黑塔」"), ("jarilo", "雅利洛-VI"), ("luofu", "仙舟「罗浮」"), ("penacony", "匹诺康尼"), ("amphoreus", "翁法罗斯")];
/// What a player collects, by the number the map gives it.
const KINDS: [(i64, &str, &str); 13] = [
    (659, "普通战利品", "战利品"), (660, "丰厚战利品", "战利品"), (661, "贵重战利品", "战利品"), (662, "次元扑满", "战利品"), (663, "王下一桶", "战利品"), (664, "贼灵", "战利品"), (837, "战狸品", "战利品"),
    (665, "普通战利品", "解谜"), (666, "丰厚战利品", "解谜"), (667, "贵重战利品", "解谜"), (668, "梦境迷钟", "解谜"), (679, "黄金替罪羊", "解谜"), (686, "浮脂溯源", "解谜"),
];
/// Numbers the map gives the same thing where it is not in the open: which of the others it is, and what to say of it.
const SAME: [(i64, i64, &str); 6] = [(669, 659, "隐藏"), (670, 660, "隐藏"), (671, 661, "隐藏"), (665, 665, "解谜"), (666, 666, "解谜"), (667, 667, "解谜")];
const MORE: [(i64, &str, &str); 2] = [(673, "若虫", "收集物"), (306, "忆泡", "收集物")];
/// Pixels of its pictures in a metre. Nowhere to be found, and only guessed from how fast one runs: so lengths are called rough.
const METRE: f64 = 4.0;
/// How large the small map is, in hundredths. The minimap should still be 32 pixels wide on it, or looking for him takes ten times as long.
const SMALL: i32 = 28;
/// The lines are the brightest there is, but thin: made smaller they are darker.
const LINES: [(u8, u8); 2] = [(60, 120), (110, 195)];

#[derive(Deserialize)]
struct Floor { id: i64, name: String, parent_name: String, category: String, detail: Detail, crop_box: [i32; 4], point_count: usize }
#[derive(Deserialize)]
struct Detail { slices: Vec<Vec<Slice>>, origin: [f64; 2] }
#[derive(Deserialize)]
struct Slice { url: String }
#[derive(Deserialize)]
struct Reply { data: Points }
#[derive(Deserialize)]
struct Points { point_list: Vec<Point> }
#[derive(Deserialize)]
struct Point { id: i64, label_id: i64, x_pos: f64, y_pos: f64 }

impl minimap::Game for StarRail {
    const LOOK: Look = Look {
        corner: Corner::TopLeft, at: &[(185.5, 200.5)], outer: 118.0, inner: 26.0,
        // Standing, and the more of it the faster he runs.
        metres: &[0.1556, 0.195, 0.163, 0.171, 0.179, 0.187], first: 2,
        sign: |[r, g, b]| r - g >= 60 || b - r >= 90,
        // In the way of what shines through only the lines are as bright in all three colours.
        left: 0.0, light: |[r, g, b]| r.min(g).min(b), lines: Some(4),
        arrow: Arrow { is: |[r, g, b]| r <= 70 && g >= 180 && b >= 220, reach: 26.0, size: (100.0, 900.0), within: None },
        open: Open { part: [-900.0, -466.0, 1353.0, 986.0], beside: None, metres: (0.07, 0.36), ground: Some((205, 45.0)) },
    };
    const ICONS: Lists = &[];
    const SMALL: Lists = &[("small.txt", "https://act-upload.mihoyo.com/"), ("small-old.txt", "https://uploadstatic.mihoyo.com/")];
    const LARGE: Lists = &[("large.txt", "https://act-upload.mihoyo.com/"), ("large-old.txt", "https://uploadstatic.mihoyo.com/")];

    fn read(file: &dyn Fn(&str) -> Result<Vec<u8>, String>, _: &Settings) -> Result<Made, String> {
        let mut all = Places::default();
        all.rough = true;
        for (id, name, group) in KINDS.iter().chain(&MORE) { all.kind(&id.to_string(), name, group, "", false); }
        let mut charts = vec![];
        for (world, name) in WORLDS {
            all.area(world, name);
            let f = format!("{world}.json");
            let floors: BTreeMap<String, Floor> = json::from_slice(&file(&f)?).map_err(|e| format!("{f}: {e}"))?;
            let mut floors: Vec<Floor> = floors.into_values().filter(|f| f.category == "区域大地图").collect();
            // From the top; of a region with one floor it has the region's name.
            let level = |f: &Floor| f.name.trim_end_matches('层').parse::<i32>().unwrap_or(0);
            floors.sort_by_key(|f| (f.parent_name.clone(), -level(f)));
            let with: Vec<String> = floors.iter().filter(|f| f.point_count > 0).map(|f| f.parent_name.clone()).collect();
            for f in floors.iter().filter(|f| with.contains(&f.parent_name)) {
                let Some(address) = f.detail.slices.first().and_then(|r| r.first()).map(|s| s.url.as_str()) else { continue };
                let region = format!("{world}-{}", f.parent_name);
                all.area_in(&region, f.parent_name.trim(), world);
                let chart = f.id.to_string();
                let floor = if level(f) == 0 { String::new() } else { f.name.clone() };
                charts.push(Chart {
                    id: chart.clone(), floor: floor.clone(), area: region.clone(),
                    small: grid(f, &format!("small/{chart}.webp"), &format!("{address}?x-oss-process=image/resize,p_{SMALL}/format,webp"), SMALL),
                    large: Some(grid(f, &format!("large/{chart}.webp"), &format!("{address}?x-oss-process=image/format,webp"), 100)), ..Chart::default()
                });
                if f.point_count == 0 { continue }
                let n = format!("places/{chart}.json");
                let points: Reply = json::from_slice(&file(&n)?).map_err(|e| format!("{n}: {e}"))?;
                for p in points.data.point_list {
                    let (kind, at) = SAME.iter().find(|s| s.0 == p.label_id).map_or((p.label_id, ""), |s| (s.1, s.2));
                    if !KINDS.iter().chain(&MORE).any(|k| k.0 == kind) { continue }
                    all.place(&p.id.to_string(), &kind.to_string(), "", &region, &chart, p.x_pos / METRE, p.y_pos / METRE, None, at, "");
                }
            }
        }
        Ok(all.made(charts))
    }
}

/// What is drawn of the picture, at so many hundredths of its size. Places are counted from its `origin`, the same for all floors of a region.
fn grid(f: &Floor, name: &str, address: &str, size: i32) -> Grid {
    // With a little of the dark around it.
    let ([l, t], [r, b]) = ([0, 1].map(|i| (f.crop_box[i] - 60) * size / 100), [2, 3].map(|i| (f.crop_box[i] + 60) * size / 100));
    let (per, levels) = (100.0 / size as f64 / METRE, Some(LINES[(size == 100) as usize]));
    let size = ((r - l).max(1) as u32, (b - t).max(1) as u32);
    Grid {
        size, per, x: l as f64 * per - f.detail.origin[0] / METRE, y: t as f64 * per - f.detail.origin[1] / METRE,
        tiles: vec![Tile { name: name.into(), address: address.into(), at: (-l, -t), wide: 1 << 13, per: 1.0 }],
        ground: Some(0), levels,
    }
}
