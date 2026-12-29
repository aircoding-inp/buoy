//! What the official map says about a place, as a hint in the game.

/// So many characters fit beside the game.
const MOST: usize = 80;
const ENDS: [char; 5] = ['。', '！', '!', '；', '\n'];

pub fn tip(said: &str) -> String {
    let t = without_finder(said);
    let t = t.trim();
    if t.chars().count() <= MOST { return t.into(); }
    let part: String = t.chars().take(MOST).collect();
    // Whole sentences, if that leaves enough of it.
    match part.rfind(ENDS).map(|i| part[..i].trim_end()) {
        Some(p) if p.chars().count() >= MOST / 3 => format!("{p}。"),
        _ => format!("{}…", part.trim_end_matches(['，', ',', '、', ' '])),
    }
}

/// Who found the place or sent in the picture is no hint: "（标点由玩家某某提供）".
fn without_finder(said: &str) -> String {
    let mut t = said.to_string();
    let mut from = 0;
    while let Some(who) = t[from..].find("玩家").map(|i| from + i) {
        let edge = |c: char| "（）()【】[]，,。；;！!\n".contains(c);
        let Some(given) = t[who..].find("提供").map(|i| who + i).filter(|g| !t[who..*g].contains(edge)) else { from = who + "玩家".len(); continue };
        let mut start = t[..who].rfind(|c| edge(c) || c == ' ').map_or(0, |i| i + t[i..].chars().next().map_or(0, char::len_utf8));
        let mut end = t[given..].find(edge).map_or(t.len(), |i| given + i);
        // Nothing else stands in these brackets, or the closing one was forgotten.
        if let Some(open) = t[..start].chars().next_back().filter(|c| "（(".contains(*c)) {
            let shut = t[end..].chars().next().filter(|c| "）)".contains(*c));
            if shut.is_some() || end == t.len() { start -= open.len_utf8(); end += shut.map_or(0, char::len_utf8); }
        }
        t.replace_range(start..end, "");
        from = start;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_found_it_is_left_out() {
        for (said, left) in [
            ("完成任务朽剑之梦时可开启（标点由玩家某某提供）", "完成任务朽剑之梦时可开启"),
            ("解密后获得（由玩家 某 某提供）\n注意敌人", "解密后获得\n注意敌人"),
            ("在屋顶上（感谢玩家某某提供图片", "在屋顶上"),
            ("跳上去（可查看对应攻略完成 标点由玩家某某提供）", "跳上去（可查看对应攻略完成 ）"),
            ("（标点由玩家某某提供）", ""),
            ("前方温泉可提供治疗增益", "前方温泉可提供治疗增益"),
            ("玩家需要先跳下去。前方温泉可提供治疗", "玩家需要先跳下去。前方温泉可提供治疗"),
        ] { assert_eq!(tip(said), left); }
    }

    #[test]
    fn a_long_one_ends_with_a_sentence() {
        let (one, two) = ("先".repeat(50), "后".repeat(50));
        assert_eq!(tip(&format!("{one}。{two}。")), format!("{one}。"));
        assert_eq!(tip(&format!("{one}，{two}")).chars().count(), 81);
        assert_eq!(tip(&one), one);
    }
}
