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
    fn a_quest_is_told_before_he_sets_out() {
        assert_eq!(before("击败镇守的蕴光异兽后解锁\n该宝箱会被附近的每日委托占用，完成委托后重新登录即可"), Some("可能被任务占用"));
        assert_eq!(before("完成世界任务「望月」后出现华丽的宝箱"), Some("与任务有关"));
        assert_eq!(before("任务期间处于秘境状态, 若未开启宝箱, 任务完成后则无法获取"), Some("任务后可能拿不到"));
        assert_eq!(before("直接开启"), None);
    }
}
