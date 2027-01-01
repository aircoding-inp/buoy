//! Which files of the source become which kinds: its name, the kind's, its group, its picture, and whether it comes back.
pub struct Kind { pub id: &'static str, pub name: &'static str, pub group: &'static str, pub icon: &'static str, pub again: bool }
pub const fn k(id: &'static str, name: &'static str, group: &'static str, icon: &'static str, again: bool) -> Kind { Kind { id, name, group, icon, again } }

const FOOT: &str = "探索度";
const FINDS: &str = "收集物";
const BACK: &str = "会刷新";
const ODD: &str = "异象";

pub const STONE: &str = "oracle-stone";
pub const GIFT: &str = "gift-21";

/// Where a 谕石水晶 shows three stones or more, chosen by us among the places: 29 of them show 213 of the 267. The id of the place, and how
/// many stones. Set there, the opened map tells of each of these stones whether it is collected.
pub const CRYSTAL: Kind = k("crystal", "谕石水晶摆放处", FINDS, "crystal.png", false);
pub fn crystals() -> impl Iterator<Item = (&'static str, u32)> { include_str!("crystals.txt").lines().filter_map(|l| { let (id, n) = l.split_once('\t')?; Some((id, n.parse().ok()?)) }) }

/// What nobody collects but looks for on the map, and the files of each: they stay off until they are wanted. The source counts 无首铁驭 among the
/// places to travel to, but its name in the game is that of a boss like the other six.
const TRAVEL: &str = "挑战和传送";
pub const ASIDE: &[(Kind, &[&str])] = &[
    (k("hunt", "异象追猎", TRAVEL, "teleport/boss-07.png", false), &["boss-07", "boss-08", "boss-09", "boss-15", "boss-19", "boss-33", "headless-rider"]),
    (k("rounds", "异象巡礼", TRAVEL, "teleport/boss-10.png", false), &["boss-05", "boss-10", "boss-26", "boss-36"]),
    (k("travel", "传送点", TRAVEL, "teleport/mnzj.png", false), &["pinkpaw", "witch"]),
];
/// Every file with the kind of what is in it.
pub fn files() -> impl Iterator<Item = (&'static Kind, &'static str)> { KINDS.iter().map(|k| (k, k.id)).chain(ASIDE.iter().flat_map(|(k, of)| of.iter().map(move |f| (k, *f)))) }

pub const KINDS: &[Kind] = &[
    k(STONE, "谕石", FOOT, "explore/ys.png", false),
    k(GIFT, "21的赠礼", FOOT, "explore/gift21.png", false),
    k("checkin", "打卡点", FOOT, "explore/camera.png", false),
    k("flycar-checkin", "飞车打卡", FOOT, "explore/flycar.png", false),
    k("anomaly", "异象委托", FOOT, "explore/anomaly.png", false),
    k("sidequest", "支线任务", FOOT, "explore/sidequest.png", false),
    k("phonebooth", "电话亭", FOOT, "teleport/dht.png", false),
    k("tower", "维特海默塔", FOOT, "teleport/wthmt.png", false),
    k("magician-gift", "魔术师的馈赠", FINDS, "resources/magician-gift.png", false),
    k("category-010", "避役的包裹", FINDS, "resources/chameleon-package.png", false),
    k("hunter-guide", "特级猎人攻略", FINDS, "resources/hunter-guide.png", false),
    k("furniture", "废弃家具", FINDS, "resources/furniture.png", false),
    k("figurine", "手办", FINDS, "resources/figurine.png", false),
    k("lost-wallet", "丢失的钱包", BACK, "resources/lost_wallet.png", true),
    k("sundries", "杂物", BACK, "resources/sundries.png", true),
    k("city-crime", "城市违规行径", BACK, "city-crime.png", true),
    k("mosquito", "包包蚊", ODD, "", true),
    k("category-017", "无明众", ODD, "category-017.png", true),
    k("dismantler", "分解者", ODD, "dismantler.png", true),
    k("bettermap-monster-3cd5ff1b9b1be95b2cfd", "低语种", ODD, "whisper-spawn.png", true),
    k("vending-spirit", "售货附电灵", ODD, "vending-spirit.png", true),
    k("sunshine-doll", "扫晴娘", ODD, "sunshine-doll.png", true),
    k("hug-vine", "抱抱藤", ODD, "hug-vine.png", true),
    k("cotton", "棉绒绒", ODD, "cotton.png", true),
    k("fish-banner", "洄天鱼幡", ODD, "fish-banner.png", true),
    k("category-014", "纸翼战队", ODD, "category-014.png", true),
    k("lost", "迷失种", ODD, "lost.png", true),
    k("wind-cave", "风洞种", ODD, "wind-cave.png", true),
    k("record-spirit", "唱片附电灵", ODD, "record-spirit.png", true),
    k("rain-man", "雨人", ODD, "rain-man.png", true),
    k("mask-kite", "诡面筝", ODD, "mask-kite.png", true),
    k("dream", "流梦种", ODD, "dream.png", true),
    k("demon-blade", "妖刀", ODD, "demon-blade.png", true),
    k("eternal-lamp", "长明灯", ODD, "eternal-lamp.png", true),
    k("fake-phonebooth", "伪电话亭", ODD, "fake-phonebooth.png", true),
    k("nonos", "诺诺斯", ODD, "nonos.png", true),
    k("pop", "波普", ODD, "pop.png", true),
    k("feather-doll", "羽偶", ODD, "feather-doll.png", true),
    k("possessed", "凭依种", ODD, "possessed.png", true),
    k("sad-bear", "伤心英熊", ODD, "sad-bear.png", true),
    k("cardboard-castle", "瓦楞城堡", ODD, "ardboard-castle.png", true),
    k("towboat", "拖车艄", ODD, "towboat.png", true),
    k("bettermap-monster-0c4aba1eb7494cd58cba", "空铠甲", ODD, "empty-shell.png", true),
];
