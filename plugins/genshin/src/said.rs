//! What the official map says about a place: a sentence or two of it, unchanged, and the few things to know before one sets out.

/// So many characters fit beside the game.
const MOST: usize = 80;
/// Sentences with these are for whoever reads the map itself: where its video is, how its points hang together, what is in every chest alike.
const NOT: [&str; 17] = ["图片看不清", "攻略", "见视频", "视频中", "详见", "】-【", "记录于", "无宝箱", "有概率获得", "至多获得", "最多获取", "不再获得", "集齐", "可开启「", "注意看图", "标注", "完成任务获得成就"];

pub fn tip(said: &str) -> String {
    let mut tip = String::new();
    for s in sentences(said) {
        let words = s.trim();
        if words.is_empty() || has(words, &NOT) { continue }
        let long = tip.chars().count() + words.chars().count();
        if long > MOST && !tip.is_empty() { break }
        let ended = tip.is_empty() || tip.ends_with(['。', '！', '？', '；', '：', '!', '?', ';', ':', '，', ',', '.', '～']);
        if !ended { tip.push('。'); }
        if long <= MOST { tip.push_str(words); continue }
        // One long sentence: as many of its parts as there is room for.
        let part: String = words.chars().take(MOST).collect();
        match part.rfind(['，', ',', '；', '、']) { Some(i) if i > part.len() / 3 => tip.push_str(&part[..i]), _ => tip.push_str(&part) }
        tip.push('…');
        break;
    }
    tip.trim_end_matches(['。', '，', '；', '：', ':']).into()
}
/// What stands before a name in the first line, besides the word for its kind.
const NAMES: [&str; 4] = ["任务名称", "祝圣秘境", "洞口名称", "世界任务"];
/// Lines about where a way lies and leads: the map shows that.
const WHERE: [&str; 3] = ["所属区域", "通往区域", "通行区域"];
/// The name that the first line gives it, or nothing, and what else is said. `kind`: how its kind is called. For a `way` it is the two ends of it.
pub fn title(said: &str, kind: &str, way: bool) -> (String, String) {
    let first = said.lines().next().unwrap_or("").trim();
    let edge = |c: char| "：:·- ".contains(c);
    let name = NAMES.iter().chain([&kind]).filter(|w| !w.is_empty()).find_map(|w| first.strip_prefix(w)?.strip_prefix(edge)).map(|n| n.trim_matches(edge)).filter(|n| (1..=24).contains(&n.chars().count()));
    let mut rest: Vec<&str> = said.lines().skip(name.is_some() as usize).filter(|l| !WHERE.iter().any(|w| l.trim_start().starts_with(w))).collect();
    let mut name = name.unwrap_or("").to_string();
    if let Some(first) = rest.first_mut().filter(|_| way) && let Some(at) = first.find(['⇌', '→']) {
        let l = *first;
        let (from, to) = (l[..at].rfind('【'), l[at..].find('】').map(|i| at + i));
        let ends = &l[from.map_or(0, |i| i + '【'.len_utf8())..to.unwrap_or(l.len())];
        name = ends.split_inclusive(['⇌', '→']).map(|p| { let end = p.trim_end_matches(['⇌', '→']); format!("{}{}", end.trim(), match &p[end.len()..] { "" => String::new(), a => format!(" {a} ") }) }).collect();
        *first = to.map_or("", |i| &l[i + '】'.len_utf8()..]);
    }
    let rest: Vec<&str> = rest.into_iter().map(|l| ["解锁方式：", "解锁方法："].iter().find_map(|w| l.trim_start().strip_prefix(w)).unwrap_or(l)).collect();
    (name, rest.join("\n"))
}
/// Whether one of these is in it. In one go: there are ten thousand places, and to look for each word by itself takes many times as long.
fn has(said: &str, words: &[&str]) -> bool { said.char_indices().any(|(i, _)| words.iter().any(|w| said.as_bytes()[i..].starts_with(w.as_bytes()))) }
fn sentences(said: &str) -> impl Iterator<Item = &str> { said.split_inclusive(['。', '！', '；', '\n']) }

/// In a word each: that a quest leads there, that one holds it back for a while, that it is gone after one.
pub fn before(said: &str) -> Option<&'static str> {
    if !has(said, &["任务", "委托"]) { return None }
    if has(said, &["占用", "占住"]) { return Some("可能被任务占用") }
    if has(said, &["无法获取", "后消失", "会消失"]) { return Some("任务后可能拿不到") }
    let leads = |s: &str| has(s, &["任务", "委托"]) && !has(s, &["任务完成获得", "完成任务获得成就"]);
    sentences(said).any(leads).then_some("与任务有关")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_is_whole_sentences_of_what_the_map_says() {
        assert_eq!(tip("靠近后出现2只水史莱姆、1只大型水史莱姆，击败后解锁"), "靠近后出现2只水史莱姆、1只大型水史莱姆，击败后解锁");
        assert_eq!(tip("世界任务「莫雷谷的伙伴们」期间解锁\n\n开启宝箱有概率获得「恒月印磐·伦波岛」，集齐3枚可解除「月灵盈藏之地·伦波岛」的封印"), "世界任务「莫雷谷的伙伴们」期间解锁");
        assert_eq!(tip("完成解谜解锁；注意看图片内标注。\n【图片看不清的话，网页端可以-右键图片-在新的标签页中打开图片】"), "完成解谜解锁");
        assert_eq!(tip("水下\n完成机关解谜"), "水下。完成机关解谜");
        let long = format!("{}。{}。", "一".repeat(50), "二".repeat(50));
        assert_eq!(tip(&long), "一".repeat(50));
        assert!(tip(&"把它推到石板上，".repeat(20)).ends_with("石板上…"));
        assert_eq!(tip(""), "");
    }
    #[test]
    fn the_first_line_may_be_a_name() {
        let of = |said: &str, kind: &str| { let (name, rest) = title(said, kind, kind.is_empty()); (name, tip(&rest)) };
        let are = |name: &str, tip: &str| (name.to_string(), tip.to_string());
        assert_eq!(of("世界任务：据守的规划\n触发方式：完成「幽境危战」后", "世界任务"), are("据守的规划", "触发方式：完成「幽境危战」后"));
        assert_eq!(of("传送锚点·铄石之丘·北\n从铄石之丘解密进入地下", "传送锚点"), are("铄石之丘·北", "从铄石之丘解密进入地下"));
        assert_eq!(of("食谱: 饭团\n获取方式: 完成", "食谱").0, "饭团");
        assert_eq!(of("洞口名称：沙虫洞(A)\n所属区域：须弥 列柱沙原\n通往区域：沙虫隧道\n解锁方式：由内打开", ""), are("沙虫洞(A)", "由内打开"));
        assert_eq!(of("【沙虫隧道·中层⇌ 沙虫隧道·下层】此通道需要解密", ""), are("沙虫隧道·中层 ⇌ 沙虫隧道·下层", "此通道需要解密"));
        assert_eq!(of("与NPC「德尼谢尔」对话\n奖励：机关正齿轮×3", "交互奖励"), are("", "与NPC「德尼谢尔」对话。奖励：机关正齿轮×3"));
        assert_eq!(of("", ""), are("", ""));
    }
    #[test]
    fn a_quest_is_told_before_he_sets_out() {
        assert_eq!(before("击败镇守的蕴光异兽后解锁\n该宝箱会被附近的每日委托占用，完成委托后重新登录即可"), Some("可能被任务占用"));
        assert_eq!(before("完成世界任务「望月」后出现华丽的宝箱"), Some("与任务有关"));
        assert_eq!(before("任务期间处于秘境状态, 若未开启宝箱, 任务完成后则无法获取"), Some("任务后可能拿不到"));
        assert_eq!(before("直接开启"), None);
    }
}
