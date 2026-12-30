//! What a player needs to know at a place, in a sentence: what opens it, and the solution where the map has it. Offsets are in metres, x to the
//! east and z to the north, and so as on the minimap; `turned` where the game draws a map the other way round.
use minimap::buoy::json::Value;

/// What a puzzle wants: a companion of this element beside it.
const PUZZLES: [(&str, &str, &str); 16] = [
    ("木桩息灵", "", "伪装成木桩的息灵"), ("石堆息灵", "", "伪装成石堆的息灵"), ("石壶嫩苗", "", "需要木属性奇波"), ("花苞", "", "需要木属性奇波"), ("木属性", "含苞植株", "需要木属性奇波"),
    ("风属性", "落叶堆", "需要风属性或火属性奇波"), ("地属性", "巨石", "需要地属性奇波"), ("缠绕石碑", "", "需要火属性奇波"), ("许愿池", "", "需要水属性奇波"), ("流水神龛", "", "需要水属性奇波"),
    ("空洞石碑", "", "需要光属性奇波"), ("烛台景观", "", "需要光属性奇波"), ("缺损壁画", "", "需要暗属性奇波"), ("碎裂雕像", "", "需要雷属性奇波"), ("菜鸡喷泉", "", "需要冰属性奇波"), ("传送石门", "", "需要雷属性奇波"),
];
const CHALLENGES: [(&str, &str); 24] = [
    ("坐骑挑战", "限时碰到所有加速种子"), ("指路草引路", "顺着它指的方向走"), ("奇波群落", "疏散聚集的奇波"), ("寻觅潜影", "转动镜头找到藏着的乌咪，拍下来"), ("解救奇波", "打倒看守，破坏拘束装置"),
    ("怪物宝箱", "打倒守卫后开箱"), ("息灵的游戏", "跟着息灵走过它停留的每一处"), ("变身菜鸡", "限时收集种子"), ("洄洇鸟", "跟着它找到元素漩涡"), ("祖赞卡之梯", "把图腾柱对准叠高"),
    ("花灵演奏", "音符到判定区时按对应颜色"), ("锁芯校准", "判定线进入解锁区时点击"), ("鸣雷之门", "需要雷属性奇波"), ("嘟噜回巢", "从背后靠近，把嘟噜赶回围栏"), ("涌现的息灵", "息灵探头时打，别碰植物"),
    ("滚地飞犰", "蓄力翻滚，撞飞所有障碍"), ("深藏器中·乌咪", "记住乌咪藏进哪个容器"), ("守护稻草人", "修好稻草人，守到危机解除"), ("数浮云", "只点浮云"), ("奇波好伙伴", "把两只相同的奇波配对"),
    ("巡灵踏板", "每块踏板只踩一次"), ("祭火之坛", "按顺序点燃"), ("遗碑方阵", "把石碑推到指定位置"), ("列序石柱", "把三层花纹转到连通"),
];

/// The name the player knows it by, and what it wants.
pub fn puzzle(name: &str) -> (&str, &'static str) { PUZZLES.iter().find(|p| p.0 == name).map_or((name, ""), |p| (if p.1.is_empty() { name } else { p.1 }, p.2)) }

fn numbers(v: &Value) -> Vec<f64> { v.as_array().into_iter().flatten().map(|n| n.as_f64().unwrap_or(0.0)).collect() }
fn list(v: &Value) -> Vec<Vec<f64>> { v.as_array().into_iter().flatten().map(numbers).collect() }
/// In eighths of a circle, clockwise from north.
fn eighth(x: f64, z: f64) -> usize { (x.atan2(z).to_degrees() / 45.0).round().rem_euclid(8.0) as usize }
const WAYS: [&str; 8] = ["北", "东北", "东", "东南", "南", "西南", "西", "西北"];
const ARROWS: [&str; 8] = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"];
/// "东北 12 米".
pub fn away(x: f64, z: f64) -> String { let far = x.hypot(z).round(); if far < 1.0 { "脚下".into() } else { format!("{} {far} 米", WAYS[eighth(x, z)]) } }

/// The solution, or how it goes. `x`: what the map knows about this one.
pub fn challenge(name: &str, x: &Value, turned: bool) -> String {
    let s = if turned { -1.0 } else { 1.0 };
    let general = CHALLENGES.iter().find(|c| c.0 == name).map_or("", |c| c.1);
    let end = numbers(&x["end"]);
    if let [ex, _, ez] = end[..] && ex.hypot(ez) >= 5.0 {
        let to = away(s * ex, s * ez);
        return match name { "指路草引路" => format!("宝箱在{to}"), "解救奇波" => format!("{general}，再送到{to}"), _ => format!("{general}，终点在{to}") };
    }
    let own = [("solvePath", path as fn(&Value, f64) -> Option<String>), ("solveMap", lights), ("solvePushbox", push)].iter().find_map(|(key, f)| f(&x[*key], s));
    own.or_else(|| x["altar"].as_array()?.iter().find_map(|a| altar(a, s))).unwrap_or_else(|| general.into())
}

/// One of the three pillars of an altar, or the altar itself.
fn altar(a: &Value, s: f64) -> Option<String> {
    let of = |v: &Value, how: fn(&Value, f64) -> Option<String>| how(v, s);
    match a["k"].as_str() {
        None => Some("先修好光柱指向的三处石柱".into()),
        Some("fight") => Some(format!("清理 {} 组怪物", a["n"].as_u64()?)),
        Some("activate") => Some("直接修复".into()),
        Some("pedal") => of(&a["s"], path), Some("switch") => of(&a["s"], lights), Some("pushbox") => of(&a["s"], push),
        Some("rotate") => {
            let all: Vec<String> = list(&a["c"]).iter().map(|c| match c[..] { [x, z, a, b, c] => Some(format!("{}的：上 {a} 中 {b} 下 {c}", away(s * x, s * z))), _ => None }).collect::<Option<_>>()?;
            Some(format!("各层转几次，{}", all.join("；")))
        }
        _ => None,
    }
}
/// Every pedal once: the first, and from each to the next.
fn path(v: &Value, s: f64) -> Option<String> {
    let all: Vec<(f64, f64)> = list(v).iter().map(|p| (s * p[0], s * p.get(1).copied().unwrap_or(0.0))).collect();
    let steps: String = all.windows(2).map(|w| ARROWS[eighth(w[1].0 - w[0].0, w[1].1 - w[0].1)]).collect();
    (all.len() > 1).then(|| format!("从{}的踏板起：{steps}", away(all[0].0, all[0].1)))
}
/// Those with a number, in its order; the others stay as they are.
fn lights(v: &Value, s: f64) -> Option<String> {
    let mut all: Vec<Vec<f64>> = list(v).into_iter().filter(|p| p.len() == 3 && p[2] > 0.0).collect();
    all.sort_by(|a, b| a[2].total_cmp(&b[2]));
    (!all.is_empty()).then(|| format!("依次点燃：{}", all.iter().map(|p| away(s * p[0], s * p[1])).collect::<Vec<_>>().join("、")))
}
/// `f`: where the first axis of the board points. The steles are pushed along both axes, the pillars go up and down.
fn push(v: &Value, s: f64) -> Option<String> {
    let f = numbers(&v["f"]);
    let turn = (s * *f.first()?).atan2(s * *f.get(1)?) / std::f64::consts::FRAC_PI_2;
    // Eighths of a circle in which the axes point; the second lies a quarter further.
    let one = turn.round().rem_euclid(4.0) as usize * 2;
    let place = |c: &Vec<f64>| -> Option<(f64, f64)> { let (a, b) = (*c.first()?, *c.get(1)?); let at = |e: usize| { let r = (e as f64 * 45.0).to_radians(); (r.sin().round(), r.cos().round()) }; let (p, q) = (at(one), at(one + 2)); Some((a * p.0 + b * q.0, a * p.1 + b * q.1)) };
    let named = |key: &str, what: &str| -> Option<Vec<String>> {
        let all: Vec<(f64, f64)> = list(&v[key]).iter().map(place).collect::<Option<_>>()?;
        if all.len() < 2 { return Some(all.iter().map(|_| what.to_string()).collect()) }
        let n = all.len() as f64;
        let mid = all.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
        let names: Vec<&str> = all.iter().map(|p| if (p.0 - mid.0).hypot(p.1 - mid.1) < 0.1 { "中间" } else { WAYS[eighth(p.0 - mid.0, p.1 - mid.1)] }).collect();
        // Two with one name would be none.
        names.iter().enumerate().all(|(i, n)| !names[..i].contains(n)).then(|| names.iter().map(|n| format!("{n}{what}")).collect())
    };
    let steles = named("b", "碑")?;
    let steps = v["s"].as_array()?;
    let pillars = if steps.iter().any(|t| t[0] == "t") { named("o", "柱")? } else { vec![] };
    let words: Vec<String> = steps.iter().map(|t| {
        let i = t[1].as_u64()? as usize;
        if t[0] == "t" { return Some(format!("升降{}", pillars.get(i)?)) }
        let (a, b) = (t[2].as_i64()?, t[3].as_i64()?);
        let way = one + match (a, b) { (1.., 0) => 0, (0, 1..) => 2, (..=-1, 0) => 4, _ => 6 };
        Some(format!("{}{}", steles.get(i)?, ARROWS[way % 8]))
    }).collect::<Option<_>>()?;
    Some(format!("依次：{}", words.join("、")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use minimap::buoy::json::json;

    #[test]
    fn solutions_are_told_as_the_map_has_them() {
        assert_eq!(challenge("指路草引路", &json!({ "end": [-37.16, -15.8, 18.33] }), false), "宝箱在西北 41 米");
        assert_eq!(challenge("指路草引路", &json!({ "end": [-37.16, -15.8, 18.33] }), true), "宝箱在东南 41 米");
        assert_eq!(challenge("祭火之坛", &json!({ "solveMap": [[0.0, 0.0, 1], [3.01, 3.72, 0], [5.07, 10.29, 3], [1.94, 10.13, 2]] }), false), "依次点燃：脚下、北 10 米、东北 11 米");
        assert_eq!(challenge("巡灵踏板", &json!({ "solvePath": [[0.0, 0.0, 0], [1.05, -1.11, 0], [2.17, -0.08, 0], [3.2, -1.19, 0], [2.09, -2.23, 0]] }), false), "从脚下的踏板起：↘↗↘↙");
        assert_eq!(challenge("辉印祭坛", &json!({ "altar": [{ "g": 10194 }] }), false), "先修好光柱指向的三处石柱");
        assert_eq!(challenge("列序石柱", &json!({ "altar": [{ "k": "rotate", "c": [[5.89, 0.41, 2, 1, 2], [-7.72, 0.6, 0, 1, 2]] }] }), false), "各层转几次，东 6 米的：上 2 中 1 下 2；西 8 米的：上 0 中 1 下 2");
        assert_eq!(challenge("试炼之石", &json!({}), false), "");
    }
    /// The site draws this board with its first axis to the right for f = [1, 0], the second down.
    #[test]
    fn steles_go_along_the_axes_of_their_board() {
        let board = |f: [f64; 2]| json!({ "solvePushbox": { "b": [[4, 2]], "o": [[0, 2, 1], [3, 0, 1]], "f": f, "s": [["p", 0, -1, 0], ["p", 0, 0, -1], ["t", 1], ["p", 0, 1, 0]] } });
        assert_eq!(challenge("遗碑方阵", &board([0.8586, -0.5126]), false), "依次：碑←、碑↑、升降东北柱、碑→");
        assert_eq!(challenge("遗碑方阵", &board([0.2, 0.98]), false), "依次：碑↓、碑←、升降西北柱、碑↑");
        let two = json!({ "solvePushbox": { "b": [[1, 4], [3, 1]], "o": [], "f": [1.0, 0.0], "s": [["p", 1, -1, 0], ["p", 0, 0, -1]] } });
        assert_eq!(challenge("遗碑方阵", &two, false), "依次：东北碑←、西南碑↑");
    }
}
