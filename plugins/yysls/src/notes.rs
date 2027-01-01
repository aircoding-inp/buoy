//! What players have written about a place, made fit to be read beside the game. Anybody can write there, so nothing of it is taken as it is.

/// So many characters fit beside the game.
const MOST: usize = 60;
const ENDS: [char; 6] = ['。', '！', '!', '；', ';', '？'];
/// A clause with one of these is about the page it was written for, or the writer.
const PAGE: [&str; 22] = ["图中", "左侧", "望周知", "位置：", "获得新版", "攻略", "教程", "视频", "链接", "如图", "见图", "看图", "下图", "图片", "地图范围", "审核", "提供", "作者", "网页", "17173", "up主", "搬运"];
/// Says nothing that the kind of the place does not say.
const EMPTY: [&str; 20] = ["普通宝箱", "宝箱", "箱子", "一个", "有bug", "营地宝箱", "众生宝箱", "暂无", "无", "偷听", "地上", "地下", "见闻", "妙妙喵", "漠漠喵", "地下宝箱", "归属", "对话", "冬日宝箱", "蹊跷"];
const KINDS: [&str; 41] = ["宝箱收集", "宝箱", "箱子", "蹊跷采集", "蹊跷", "奇珍采集", "见闻", "妙妙喵", "漠漠喵", "猫猫", "猫戏", "曲径寻幽", "曲径通幽", "天地万籁", "野祀游火", "蓝蝴蝶", "黄蝴蝶", "红蝴蝶", "营地",
    "不平事", "奇遇", "前尘旧物", "博物志", "博物", "博识", "见识", "拾遗", "心法", "奇术", "武学", "投壶雅戏", "渔获之竞", "话术论道", "射术比试", "悬壶治疗", "丝竹雅韵", "以武会友", "叶子戏", "射覆", "相扑", "众生"];

/// No player wrote this: the list is full of what somebody has sent to try the page's locks, some of it with other people's cookies in it.
pub fn junk(title: &str, said: &str) -> bool {
    let t = title.trim();
    let strange = |t: &str| t.contains(['<', '>', '{', '\\', '`']) || t.contains("://") && !t.contains("http") || t.contains('=') && t.contains(';') || t.contains("arx9") || t.contains("artx9");
    strange(t) || strange(&without_links(said)) || (!t.is_empty() && !t.chars().any(chinese) && !t.chars().all(|c| c.is_ascii_digit() || " .-".contains(c)))
}
fn chinese(c: char) -> bool { ('\u{4e00}'..='\u{9fff}').contains(&c) }
/// Whether it goes on with something begun elsewhere: "第二步".
pub fn later_step(t: &str) -> bool {
    t.match_indices('第').any(|(i, _)| { let mut c = t[i + '第'.len_utf8()..].chars(); matches!((c.next(), c.next()), (Some(n), Some('步')) if !"一1".contains(n)) })
}

/// Whether it is a way in and nothing to collect: "地窖入口".
pub fn door(title: &str, said: &str) -> bool {
    let short = said.lines().next().unwrap_or("").trim();
    ["入口", "洞口"].iter().any(|w| title.contains(w) || short.ends_with(w) && short.chars().count() < 5)
}

/// The hint, or nothing.
pub fn tip(title: &str, said: &str, known: &[&str]) -> String {
    let said = without_links(said);
    let (whole, title) = (title.trim(), bare(title));
    let mut parts: Vec<String> = vec![];
    for line in said.lines() {
        let line = match line.find("更新时间") { Some(i) => &line[..i], None => line };
        let line = without_credit(line);
        let line = line.trim();
        // Many begin with the title once more.
        let line = [whole, &title].iter().filter(|t| !t.is_empty()).find_map(|t| line.strip_prefix(*t)).unwrap_or(line);
        for part in line.split_inclusive(['。', '；', '！', '，', ',', ';', '\u{3000}']) {
            let words = part.trim_matches(|c: char| edge(c) || ENDS.contains(&c));
            if words.chars().count() < 2 || !words.chars().any(chinese) || EMPTY.contains(&words) || says_kind(words, known) || PAGE.iter().any(|p| words.contains(p)) || bare(words) == title { continue }
            if parts.iter().any(|p| p.contains(words)) { continue }
            parts.push(format!("{words}{}", if part.ends_with(['。', '！', '；']) { "。" } else { "，" }));
        }
        if let Some(l) = parts.last_mut() && l.ends_with('，') { l.pop(); l.push('。'); }
    }
    let t = parts.concat();
    let t = t.trim_end_matches(['。', '，']);
    if t.chars().count() <= MOST { return balanced(t) }
    let part: String = t.chars().take(MOST).collect();
    balanced(match part.rfind(ENDS).or(part.rfind('，')) { Some(i) if part[..i].chars().count() >= MOST / 3 => &part[..i], _ => &part })
}
/// Nothing but the kind and the region, as in "马迷途众生宝箱".
fn says_kind(words: &str, known: &[&str]) -> bool {
    let mut t = words.to_string();
    for k in known.iter().chain(&KINDS) { t = t.replace(k, ""); }
    for k in ["NPC", "npc", "对话", "获得", "据点内", "普通", "此处", "这里", "可以", "收集", "完成", "开启"] { t = t.replace(k, ""); }
    t.chars().filter(|c| chinese(*c)).count() < 2
}
fn edge(c: char) -> bool { c.is_whitespace() || "，,、：:·-—_~.（）()【】[]\"“”*#".contains(c) }
/// A bracket whose other half was cut off goes too.
fn balanced(t: &str) -> String {
    let mut out: Vec<char> = vec![];
    for c in t.chars() { if !("）)】".contains(c) && out.iter().filter(|o| "（(【".contains(**o)).count() <= out.iter().filter(|o| "）)】".contains(**o)).count()) { out.push(c); } }
    let (open, shut) = (out.iter().filter(|o| "（(【".contains(**o)).count(), out.iter().filter(|o| "）)】".contains(**o)).count());
    if open > shut && let Some(i) = out.iter().rposition(|c| "（(【".contains(*c)) { out.remove(i); }
    out.into_iter().collect::<String>().trim_matches(|c: char| c.is_whitespace() || "，,、".contains(c)).to_string()
}
/// "[here](https://…)" and "https://…" are for a page.
fn without_links(said: &str) -> String {
    let mut t = said.to_string();
    while let Some(i) = t.find("](") {
        let from = t[..i].rfind('[').unwrap_or(i);
        let to = t[i..].find(')').map_or(t.len(), |e| i + e + 1);
        t.replace_range(from..to, " ");
    }
    while let Some(i) = t.find("http") {
        let to = t[i..].find(|c: char| c.is_whitespace() || chinese(c)).map_or(t.len(), |e| i + e);
        t.replace_range(i..to.max(i + 4), " ");
    }
    t
}
/// "（by somebody）", "by somebody": who has put it there is no hint.
fn without_credit(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let Some(i) = lower.match_indices("by").map(|m| m.0).find(|i| !lower[..*i].ends_with(|c: char| c.is_ascii_alphabetic())) else { return line.into() };
    line[..i].trim_end_matches(['（', '(', ' ']).into()
}

/// The title without what every place of its kind has in it: brackets, numbers, the kind.
fn bare(title: &str) -> String {
    let t = title.trim();
    // "【将军祠·宝箱】" says where and what, and the name comes after it, or not at all.
    let t = match (t.starts_with('【'), t.find('】')) { (true, Some(i)) => &t[i + '】'.len_utf8()..], _ => t };
    let mut t = t.replace(['【', '】', '《', '》', '「', '」'], " ");
    // That something is above ground nobody needs to hear; what is below says so by itself.
    for k in KINDS.iter().chain(&["地上"]) { t = t.replace(k, " "); }
    t.trim_matches(|c: char| edge(c) || c.is_ascii_digit() || "一二三四五六七八九十".contains(c) && t.chars().count() < 3).to_string()
}
/// What the place itself is called, if its title says more than kind and region.
pub fn name(title: &str, known: &[&str]) -> String {
    let mut t = bare(title);
    // "清河 ：断石之构", "天上来 宝箱": several may stand before it.
    while let Some(rest) = known.iter().find_map(|k| t.strip_prefix(k)).filter(|r| r.is_empty() || r.starts_with(|c: char| edge(c) || c.is_ascii_digit() || c == '的')) {
        t = rest.trim_matches(|c: char| edge(c) || c.is_ascii_digit() || c == '的').to_string();
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let long = t.chars().filter(|c| chinese(*c)).count();
    if long < 2 || t.chars().count() > 16 || EMPTY.contains(&t.as_str()) || known.contains(&t.as_str()) { String::new() } else { balanced(&t) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_is_what_the_player_can_use() {
        for (title, said, tip_) in [
            ("【开封北郊·宝箱】", "下井，有三个，这是第二个，地下二层  \n更新时间：2025-1-9 16:28:28", "下井，有三个，这是第二个，地下二层"),
            ("宝箱", "（by折伞听雨）", ""),
            ("宝箱", "有个熊，用太极砸石头 \n      by折伞听雨", "有个熊，用太极砸石头"),
            ("马迷途的宝箱", "马迷途众生宝箱", ""),
            ("见闻", "和NPC对话获得见闻", ""),
            ("雾隐宝箱6", "雾隐宝箱6，射花", "射花"),
            ("平野原宝箱5", "平野原宝箱5", ""),
            ("奇术：摄星拿月", "需要先完成偷师。详细内容可查看下方攻略", "需要先完成偷师"),
            ("宝箱（晚上供奉）", "https://www.example.com/video/BV1?p=4", ""),
            ("白头偕老", "第一步：与王奶奶对话，需要晚上触发 \n\n [详细教程连接](http://news.example.com/a.shtml)", "第一步：与王奶奶对话，需要晚上触发"),
        ] { assert_eq!(tip(title, said, &["马迷途"]), tip_, "{said}"); }
        assert!(tip("宝箱", &"先从东边的楼梯上去，".repeat(1), &[]).chars().count() < 12);
        assert!(tip("宝箱", &(0..30).map(|i| format!("走过第{i}个门，")).collect::<String>(), &[]).chars().count() <= MOST);
    }
    #[test]
    fn a_name_is_more_than_kind_and_region() {
        for (title, name_) in [("【神仙渡·见闻】鬼祟踪影", "鬼祟踪影"), ("见闻：不打劫的沙匪", "不打劫的沙匪"), ("寿昌坊宝箱14", ""), ("13", ""), ("【将军祠·宝箱】", ""), ("宝箱（地上）", ""), ("博物志-诗话-别录-悬泉驿", "诗话-别录-悬泉驿"), ("妙妙喵", ""), ("心法：四时无常", "四时无常"), ("寿昌坊 ：断石之构", "断石之构"), ("寿昌坊夜话", "寿昌坊夜话")] { assert_eq!(name(title, &["寿昌坊"]), name_, "{title}"); }
    }
    #[test]
    fn what_was_sent_to_try_the_locks_is_no_place() {
        assert!(junk("arx9c_123", "ARX9C|a=1; b=2") && junk("宝箱", "a=1; b=2") && junk("宝箱", "<img src=x>") && junk("z", ""));
        assert!(!junk("宝箱", "从井口下去") && !junk("13", "") && !junk("宝箱", "[详细教程](http://a.b/c?d=e;f)") && !junk("", ""));
        assert!(door("老鼠洞入口", "") && door("天工地窟·心如止水", "入口") && !door("宝箱两个", "开听声，找灰色活板门"));
        assert!(later_step("阴兵借道 第二步") && !later_step("白头偕老 第一步") && !later_step("第三层"));
    }
}
