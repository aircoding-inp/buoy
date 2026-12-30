//! What there is to collect. 17173 has some sixty kinds, by numbers that all begin alike; those of which it has only a few are one here.
//! Left out is what cannot be collected (ways to travel, people, tasks of several steps), what nobody has sorted, and 猫戏: see plugin.toml.

/// Which of 17173's it is; what it is called here, by what name and in which group; and the picture 17173 has for it.
pub struct Kind { pub of: &'static [u64], pub id: &'static str, pub name: &'static str, pub group: &'static str, pub icon: u64 }
/// All its numbers begin so.
pub const BASE: u64 = 17_310_010_000;
pub const CHEST: &str = "chest";
pub const CAVE: &str = "chest-below";
pub const ODDITY: &str = "oddity";
const fn kind(of: &'static [u64], id: &'static str, name: &'static str, group: &'static str) -> Kind { Kind { of, id, name, group, icon: of[0] } }
pub static KINDS: &[Kind] = &[
    kind(&[6, 103], CHEST, "宝箱", "宝箱"),
    kind(&[7], CAVE, "地下宝箱", "宝箱"),
    kind(&[8], ODDITY, "蹊跷", "收集"),
    kind(&[92], "lore", "见闻", "收集"),
    Kind { icon: 25, ..kind(&[20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35], "museum", "博物志", "收集") },
    kind(&[1], "relic", "前尘旧物", "收集"),
    kind(&[3, 102], "cat", "妙妙喵", "收集"),
    kind(&[12], "blue", "曲径寻幽", "探索"),
    kind(&[15], "yellow", "天地万籁", "探索"),
    kind(&[90], "red", "野祀游火", "探索"),
    kind(&[94], "moon", "月影错叠", "探索"),
    kind(&[10], "camp", "营地", "探索"),
    kind(&[19], "boss", "野外首领", "探索"),
    kind(&[9], "injustice", "不平事", "探索"),
    kind(&[2], "adventure", "奇遇", "探索"),
    kind(&[85], "martial", "武学", "武学"),
    kind(&[86], "inner", "心法", "武学"),
    kind(&[87], "mystic", "奇术", "武学"),
    kind(&[16], "heal", "悬壶治疗", "雅趣"),
    kind(&[13], "debate", "话术论道", "雅趣"),
    kind(&[18], "duel", "以武会友", "雅趣"),
    kind(&[5], "pitch", "投壶雅戏", "雅趣"),
    kind(&[11], "fish", "渔获之竞", "雅趣"),
    kind(&[17], "music", "丝竹雅韵", "雅趣"),
    kind(&[14], "archery", "射术比试", "雅趣"),
    kind(&[80], "cards", "叶子戏", "雅趣"),
    kind(&[79], "chess", "象棋", "雅趣"),
    kind(&[82], "sumo", "相扑", "雅趣"),
    kind(&[95], "hero", "四海豪客", "雅趣"),
    Kind { icon: 0, ..kind(&[91], "riddle", "射覆", "雅趣") },
    Kind { icon: 0, ..kind(&[98], "dog", "犬戏", "雅趣") },
    Kind { icon: 0, ..kind(&[89, 93, 96, 97, 99, 100, 101, 104, 105, 106, 107], "others", "其他玩法", "雅趣") },
];
pub fn of(category: u64) -> Option<&'static Kind> {
    let n = category.checked_sub(BASE)?;
    KINDS.iter().find(|k| k.of.contains(&n))
}

/// The oddities: what players write of one, what it is called, and how it is caught where guides agree on that.
const ODDITIES: [(&[&str], &str, &str); 22] = [
    (&["金刀", "螳螂"], "金刀铁翼螂", "贴近会飞走，隐身靠近，追到它停下再采"),
    (&["匕见将军", "蟋蟀", "蛐蛐"], "匕见将军", "砸开附近的罐子、木桶或石头"),
    (&["抬头见花红"], "抬头见花红", "在发红光的蘑菇上起跳，空中碰到就算"),
    (&["百目莲"], "幻歌百目莲", "先用弓箭射散周围的三团蝴蝶，再采花"),
    (&["蜂窝"], "细语蜂窝", "别靠近，会中毒；用火箭射下来再采"),
    (&["金蟾", "蛤蟆", "蟾蜍"], "悼月金蟾", "追上去抓"),
    (&["夜磨子", "老鼠", "耗子"], "三更夜磨子", "砸开罐子，老鼠跑出来就追"),
    (&["燕盏", "鸟窝", "鸟巢"], "风巢燕盏", "在屋顶上"),
    (&["雷公絮"], "雷公絮", "在绒球落地前接住"),
    (&["射鸟", "飞鸟"], "", "用弓箭射鸟，再捡掉下的东西"),
    (&["香炉"], "", "用火箭射香炉"),
    (&["昆山青鸟"], "昆山青鸟", ""), (&["飞天舞乐兔"], "飞天舞乐兔", ""), (&["匿影飞鱼"], "匿影飞鱼", ""), (&["优昙婆罗花"], "优昙婆罗花", ""),
    (&["玉鸣蝉"], "玉鸣蝉", ""), (&["当康陶"], "当康陶", ""), (&["玄金鲮"], "玄金鲮", ""), (&["竹文鳐"], "竹文鳐", ""), (&["玄金甲"], "玄金甲", ""), (&["飞夷由"], "飞夷由", ""), (&["幻幕莲歌"], "幻幕莲歌", ""),
];
fn oddity(title: &str, said: &str) -> (&'static str, &'static str) { ODDITIES.iter().find(|w| w.0.iter().any(|t| title.contains(t) || said.contains(t))).map_or(("", ""), |w| (w.1, w.2)) }
pub fn species(title: &str, said: &str) -> &'static str { oddity(title, said).0 }
pub fn way(title: &str, said: &str) -> &'static str { oddity(title, said).1 }
