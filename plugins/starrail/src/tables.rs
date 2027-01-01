//! What the official map does not say of itself.
use crate::{Node, Point};
use std::collections::HashMap;

/// What there is to collect. `icon`: the number of the map's own sign for it.
pub struct Kind { pub id: &'static str, pub name: &'static str, pub group: &'static str, pub icon: i64 }
const fn kind_of(id: &'static str, name: &'static str, group: &'static str, icon: i64) -> Kind { Kind { id, name, group, icon } }
/// No two have the same name, for in the game's own bar nothing else tells them apart. As the game counts them on its opened map: what stands in the open, and apart from it what is hidden, behind a puzzle or in a room.
pub const KINDS: [Kind; 26] = [
    kind_of("659", "普通战利品", "战利品", 659), kind_of("660", "丰厚战利品", "战利品", 660), kind_of("661", "贵重战利品", "战利品", 661),
    kind_of("662", "次元扑满", "战利品", 662), kind_of("663", "王下一桶", "战利品", 663), kind_of("664", "贼灵", "战利品", 664), kind_of("837", "战狸品", "战利品", 837),
    kind_of("659-in", "房间·普通", "房间里", 659), kind_of("660-in", "房间·丰厚", "房间里", 660), kind_of("661-in", "房间·贵重", "房间里", 661),
    kind_of("665", "解谜·普通", "解谜", 665), kind_of("666", "解谜·丰厚", "解谜", 666), kind_of("667", "解谜·贵重", "解谜", 667),
    kind_of("668", "梦境迷钟", "解谜", 668), kind_of("679", "黄金替罪羊", "解谜", 679), kind_of("686", "浮脂溯源", "解谜", 686),
    kind_of("669", "隐藏·普通", "隐藏", 669), kind_of("670", "隐藏·丰厚", "隐藏", 670), kind_of("671", "隐藏·贵重", "隐藏", 671),
    kind_of("673", "若虫", "收集物", 673), kind_of("447", "折纸小鸟", "收集物", 447), kind_of("839", "无名尘灵", "收集物", 839),
    kind_of("306", "忆泡", "收集物", 306), kind_of("341", "冬城展品", "收集物", 341), kind_of("340", "涂鸦", "收集物", 340),
    kind_of(TEXTS, "可阅读的文本", "阅读物", 399),
];
/// The kind of all texts. On the map each of them is a kind of its own, and all those lie under this number.
pub const TEXTS: &str = "text";
pub const READING: i64 = 1;
/// The groups of the map in which all is to be collected: a kind that is not in `KINDS` yet is one of theirs. What came with the first worlds has
/// no group of its own there but lies among shops and games, so a new kind of that sort has to be added above.
pub fn group(label: i64) -> Option<&'static str> { match label { 656 => Some("战利品"), 657 => Some("隐藏"), 658 => Some("解谜"), _ => None } }
/// Older numbers of the same things.
const ONCE: [(i64, i64); 5] = [(17, 659), (19, 660), (20, 661), (452, 668), (461, 663)];
pub fn kind(label: i64, room: bool) -> Option<&'static str> {
    let label = ONCE.iter().find(|o| o.0 == label).map_or(label, |o| o.1).to_string();
    let find = |id: &str| KINDS.iter().find(|k| k.id == id).map(|k| k.id);
    if room && let Some(k) = find(&format!("{label}-in")) { return Some(k) }
    find(&label)
}
/// The door of a room that the game draws standing on its map.
pub const SOLID: i64 = 973;
/// Beside the door of a room the map often shows once more what is inside: one mark "x 7", or single ones close by. Which points those are, and
/// the points in the room they stand for. From the world 二相乐园 on it does so only at `SOLID`. That this leaves as many as the game counts is tested.
pub fn twice(nodes: &HashMap<i64, &Node>, points: &HashMap<i64, Vec<Point>>, doors: &HashMap<i64, (i64, &Point)>) -> HashMap<i64, Vec<i64>> {
    const LATER: i64 = 502;
    // In pixels of the map: how far a mark is drawn from the door, and two single ones that say that this room is shown so.
    const BESIDE: f64 = 230.0;
    const CLOSE: f64 = 130.0;
    let mut twice = HashMap::new();
    for (room, &(on, door)) in doors {
        let Some(n) = nodes.get(room) else { continue };
        let far = |p: &Point| (p.x_pos - door.x_pos).hypot(p.y_pos - door.y_pos);
        if door.label_id == SOLID {
            let mut behind = vec![*room];
            for i in 0.. {
                let Some(r) = behind.get(i).and_then(|r| nodes.get(r)) else { break };
                behind.extend(doors.iter().filter(|(next, (on, _))| !behind.contains(next) && r.children.iter().any(|f| f.id == *on)).map(|(next, _)| *next).collect::<Vec<_>>());
            }
            let inside: Vec<&Point> = behind.iter().filter_map(|r| nodes.get(r)).flat_map(|r| &r.children).filter_map(|f| points.get(&f.id)).flatten().collect();
            // How many it says is no help: that was written before all in there was found.
            for m in points.get(&on).into_iter().flatten().filter(|p| far(p) < CLOSE) {
                let Some(k) = kind(m.label_id, false) else { continue };
                let of: Vec<i64> = inside.iter().filter(|p| kind(p.label_id, false) == Some(k)).map(|p| p.id).collect();
                if !of.is_empty() { twice.insert(m.id, of); }
            }
            continue
        }
        if nodes.get(&n.parent_id).is_none_or(|w| w.id >= LATER) { continue }
        // Both times of day are behind one door, and the mark counts them together.
        let mut inside: HashMap<&str, Vec<&Point>> = HashMap::new();
        for r in [Some(n), nodes.get(&n.related_group_map)].into_iter().flatten() {
            for p in r.children.iter().filter_map(|f| points.get(&f.id)).flatten() { if let Some(k) = kind(p.label_id, false) { inside.entry(k).or_default().push(p); } }
        }
        let all = |l: &[&Point]| l.iter().map(|p| p.point_num.max(1)).sum::<u32>();
        // The nearest mark that says as many as there are.
        let marks: Vec<(&Point, &Vec<&Point>)> = inside.iter().filter_map(|(k, l)| {
            let near = points.get(&on)?.iter().filter(|p| kind(p.label_id, false) == Some(k) && p.point_num.max(1) == all(l) && far(p) < BESIDE);
            Some((near.min_by(|a, b| far(a).total_cmp(&far(b)))?, l))
        }).collect();
        if marks.iter().any(|m| m.0.point_num > 1) || marks.iter().filter(|m| far(m.0) < CLOSE).count() > 1 {
            twice.extend(marks.iter().map(|(m, l)| (m.id, l.iter().map(|p| p.id).collect())));
        }
    }
    twice
}
/// What is worth knowing there: that the game's number leaves these out is what its opened map says in 38 regions, the rest is in two guides.
pub fn tip(kind: &str) -> &'static str { match kind {
    "665" | "666" | "667" | "669" | "670" | "671" => "不算进地图左上角的数",
    "668" => "修好得怪梦积木，找「白日梦」酒店-梦境的迷钟主管换宝箱",
    "664" => "算进地图左上角的数",
    _ => "",
} }

/// Metres in a pixel of the minimap when he stands, on a screen 1080 high. The game never says how long a metre is; this makes the pictures of
/// its first two worlds three pixels to a metre, and a figure on them as large as a grown one.
pub const METRE: f64 = 0.2785;
/// How many pixels of the official picture lie in a pixel of the minimap when he stands, on a screen 1080 high: measured on pictures of the
/// screen, by laying the opened map or the minimap upon the official one in all sizes.
pub const SCALES: &[(&str, f64)] = &include!("scales.rs");
pub fn scale(region: &str) -> Option<f64> { SCALES.iter().find(|s| s.0 == region).map(|s| s.1) }

/// A region that is another one at the other time of day, line for line. The minimap does not tell them apart, and the opened map only by its
/// number.
const SAME_GROUND: [(&str, &str); 3] = [("「沉沦暮城」奥赫玛", "「永恒圣城」奥赫玛"), ("「命运重渊」雅努萨波利斯", "「神谕圣地」雅努萨波利斯"), ("「无晖祈堂」黎明云崖", "「半神议院」黎明云崖")];
pub fn same_ground(region: &str) -> Option<&'static str> { SAME_GROUND.iter().find(|s| s.0 == region).map(|s| s.1) }

/// Floors whose picture lies apart from the region's others, though the map says that all are counted from the same spot: how far, in pixels. Laid upon
/// each other the two of 生研院 are the same building.
const APART: [(i64, [f64; 2]); 1] = [(1015, [-884.0, 180.0])];
pub fn apart(id: i64) -> Option<[f64; 2]> { APART.iter().find(|a| a.0 == id).map(|a| a.1) }

/// Floors whose picture has the ground around the ways light and solid, where the minimap lets the game through as everywhere: its lines would drown in that.
const SOLID_GROUND: [i64; 5] = [1014, 1015, 1048, 1059, 1103];
pub fn solid_ground(id: i64) -> bool { SOLID_GROUND.contains(&id) }

/// The pictures of 二相乐园, saved without anything that says where on them its points are counted from: measured, by laying all points
/// of a region upon it so that each is on ground that is drawn, and where that leaves room by pictures of the screen beside a known point.
pub struct Plan { pub id: i64, pub size: [u32; 2], pub origin: [f64; 2] }
const PLANS: &[Plan] = &include!("plans.rs");
pub fn plan(id: i64) -> Option<&'static Plan> { PLANS.iter().find(|p| p.id == id) }

/// Which moment of a point's video shows most, in milliseconds: where it is, or the solved puzzle.
const MOMENTS: &str = include_str!("moments.txt");
pub fn moment(point: i64) -> u32 { MOMENTS.lines().filter_map(|l| l.split_once(' ')).find(|m| m.0.parse() == Ok(point)).and_then(|m| m.1.parse().ok()).unwrap_or(0) }
