//! What of the official map comes onto ours, and as what: by the numbers of its groups and kinds. A kind that is new there is on ours as well, under
//! the name that it has; what is left out is said with its reason.
use minimap::map::Places;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Kinds { pub tree: Vec<Group> }
#[derive(Deserialize)]
pub struct Group { pub id: i64, pub name: String, #[serde(default)] pub children: Vec<Kind> }
/// `point_count`: how many of it there are on the first map.
#[derive(Deserialize)]
pub struct Kind { pub id: i64, pub name: String, #[serde(default)] pub icon: String, #[serde(default)] pub point_count: usize }

const PRECIOUS: i64 = 4;
const CHESTS: i64 = 13;
/// Of the many puzzles that give a chest these are kinds of their own, all others are one.
const PUZZLES: i64 = 186;
const OWN: [i64; 10] = [18, 64, 77, 70, 79, 75, 69, 71, 72, 148];
/// Where one can travel to at once: statues, waypoints, domains, the camps, lifts and totems, and in one kind those that are the only one of theirs.
const TRAVEL: i64 = 1;
const TRAVELS: [i64; 7] = [2, 3, 154, 693, 518, 821, 659];
/// Landmarks, and of those the mouths of caves, on land and under water, and the ways from one floor to another.
const MARKS: i64 = 426;
pub const MOUTHS: [i64; 2] = [410, 521];
pub const PASSAGES: [i64; 3] = [488, 489, 490];
/// Of what there is to see and to hear: quests, books, recipes, sights and what one is given for a talk; the small people of the woods; and
/// the vaults that open once all of their keys are found.
const TALES: i64 = 51;
const QUEST: i64 = 52;
const TOLD: [i64; 5] = [QUEST, 111, 112, 85, 317];
const ARANARA: [i64; 2] = [395, 424];
const VAULTS: [i64; 4] = [639, 724, 792, 839];
/// How the names of the boxes with a little money end that lie about everywhere, in every country another kind.
const STASH: &str = "藏物箱";
/// Those of it that are not on ours.
const NOT: [(&str, &[i64]); 4] = [
    ("people and shops", &[171, 763]),
    ("lies about in many places and is no goal", &[114, 127, 130, 223, 224]),
    ("only to be read", &[453]),
    ("a part of a puzzle or a quest", &[
        361, 260, 321, 332, 330, 331, 439, 367, 128, 264, 87, 208, 253, 267, 268, 147, 146, 145, 144, 323, 324, 334, 322, 347, 358, 404, 406, 409, 415, 365, 416, 156, 159, 349, 486, 341, 363, 364, 368,
        556, 370, 187, 188, 189, 572, 573, 574, 575, 584, 587, 595, 601, 602, 640, 641, 642, 647, 664, 672, 684, 689, 691, 692, 725, 726, 727, 728, 729, 730, 731, 732, 733, 734, 735, 741, 742, 760,
        775, 776, 777, 778, 779, 780, 766, 767, 789, 793, 794, 795, 825, 826, 827, 828, 840, 841, 842, 682, 884, 886, 890,
    ]),
];
/// What grows in one country only.
const LOCAL: i64 = 10;
/// Ores, what else lies about to be gathered, fish, wildlife and wood.
const AGAIN: [i64; 6] = [LOCAL, 11, 60, 232, 273, 173];
/// After how many hours it is there again, as the open wiki of the game has it, https://genshin-impact.fandom.com/wiki/Reset (read on 2026-12-31):
/// what grows in one country, white iron, starsilver and electro crystals, mist flowers and flaming flowers; and some wildlife. Iron comes back at an
/// hour of the server, and of the rest nobody has written when.
const GROWS: [(u32, &[i64]); 2] = [(48, &[15, 139, 61, 62, 63]), (12, &[82, 90, 94, 116, 195])];
fn grows(group: i64, kind: i64) -> Option<u32> { if group == LOCAL { Some(48) } else { GROWS.iter().find(|g| g.1.contains(&kind)).map(|g| g.0) } }
/// Enemies. Those that are the only one of theirs in the world are its bosses, two of them not on the first map.
const FOES: i64 = 50;
const BOSSES: [i64; 2] = [333, 352];
/// The groups that are fetched.
const FETCHED: [i64; 13] = [TRAVEL, PRECIOUS, CHESTS, PUZZLES, TALES, MARKS, LOCAL, 11, 60, 232, 273, 173, FOES];

/// A kind of its own; one of a kind that several make up, by the id that has here; or none, and why.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum As { Own, Of(&'static str), Left(&'static str) }

fn sort(g: &Group, k: &Kind) -> As {
    match g.id {
        CHESTS | PRECIOUS => As::Own,
        PUZZLES => if OWN.contains(&k.id) { As::Own } else { As::Of("puzzle") },
        TRAVEL => if TRAVELS.contains(&k.id) { As::Own } else { As::Of("travel") },
        MARKS if MOUTHS.contains(&k.id) => As::Own,
        MARKS if PASSAGES.contains(&k.id) => As::Of("passage"),
        MARKS => As::Left("a landmark with nothing to collect"),
        TALES if k.name.ends_with(STASH) => As::Of("stash"),
        TALES if TOLD.contains(&k.id) => As::Own,
        TALES if ARANARA.contains(&k.id) => As::Of("aranara"),
        TALES if VAULTS.contains(&k.id) => As::Of("vault"),
        TALES => NOT.iter().find(|n| n.1.contains(&k.id)).map_or(As::Of("other"), |n| As::Left(n.0)),
        FOES => if k.point_count == 1 || BOSSES.contains(&k.id) { As::Of("boss") } else { As::Left("a common enemy") },
        g if AGAIN.contains(&g) => As::Own,
        _ => As::Of("other"),
    }
}

/// What one of them is here, by its own number. `id`: that of the kind that it is, if it is one; `group`: the name of its group.
pub struct Sorted<'a> { to: As, id: String, pub name: &'a str, pub group: &'a str, quest: bool, told: bool }
impl Sorted<'_> {
    pub fn id(&self) -> Option<&str> { (!self.id.is_empty()).then_some(&self.id) }
    pub fn left(&self) -> Option<&'static str> { if let As::Left(why) = self.to { Some(why) } else { None } }
    /// One of several kinds that are one here keeps its name, unless that says no more.
    pub fn named(&self) -> &str { if matches!(self.to, As::Of(id) if id != "aranara" && id != "passage") { self.name } else { "" } }
    /// What is said of it may begin with the name of this one.
    pub fn told(&self) -> bool { self.told }
    pub fn quest(&self) -> bool { self.quest }
}
fn sorted<'a>(g: &'a Group, k: &'a Kind) -> Sorted<'a> {
    let to = sort(g, k);
    let id = match to { As::Own => k.id.to_string(), As::Of(id) => id.into(), As::Left(_) => String::new() };
    Sorted { to, id, name: &k.name, group: &g.name, quest: k.id == QUEST, told: [TRAVEL, MARKS, TALES].contains(&g.id) && to != As::Of("stash") }
}

impl Kinds {
    /// All of them into the list, in the order in which the player reads them.
    pub fn list(&self, all: &mut Places) -> std::collections::HashMap<i64, Sorted<'_>> {
        let of = |id: i64| self.tree.iter().filter(move |g| g.id == id);
        let icon = |id: i64| self.tree.iter().flat_map(|g| &g.children).find(|k| k.id == id).map_or("", |k| k.icon.as_str());
        let own = |all: &mut Places, g: &Group, again: bool, aside: bool| for k in g.children.iter().filter(|k| sort(g, k) == As::Own) {
            all.kind(&k.id.to_string(), &k.name, &g.name, &k.icon, again);
            if let Some(h) = grows(g.id, k.id).filter(|_| again) { all.every(&k.id.to_string(), h); }
            if aside { all.aside(&k.id.to_string()); }
        };
        for g in of(CHESTS) { own(all, g, false, false); }
        for g in of(PRECIOUS) { own(all, g, false, false); }
        for g in of(PUZZLES) { own(all, g, false, false); all.kind("puzzle", "其他解谜", &g.name, "", false); }
        for g in of(TALES) {
            if let Some(k) = g.children.iter().filter(|k| k.name.ends_with(STASH)).min_by_key(|k| k.id) { all.kind("stash", STASH, STASH, &k.icon, false); }
            own(all, g, false, true);
            for (id, name, like) in [("aranara", "兰那罗", ARANARA[1]), ("vault", "秘藏之地", VAULTS[0])] { all.kind(id, name, &g.name, icon(like), false); all.aside(id); }
        }
        for g in of(TRAVEL) { own(all, g, false, true); all.kind("travel", "其他传送点", &g.name, "", false); all.aside("travel"); }
        for g in of(MARKS) { own(all, g, false, true); all.kind("passage", "通路", &g.name, icon(PASSAGES[2]), false); all.aside("passage"); }
        for g in of(FOES) { all.kind("boss", "首领", &g.name, "", false); all.aside("boss"); }
        for id in AGAIN { for g in of(id) { own(all, g, true, false); } }
        all.kind("other", "其他", "其他", "", false);
        all.aside("other");
        for g in self.tree.iter().filter(|g| !FETCHED.contains(&g.id)) { all.left(&g.name, g.children.iter().map(|k| k.point_count).sum(), "not fetched, counted on the first map only"); }
        self.tree.iter().flat_map(|g| g.children.iter().map(move |k| (k.id, sorted(g, k)))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_new_there_is_here_too() {
        let k = |id: i64, name: &str, point_count: usize| Kind { id, name: name.into(), icon: String::new(), point_count };
        let of = |g: i64, one: Kind| sort(&Group { id: g, name: String::new(), children: vec![] }, &one);
        assert_eq!([of(CHESTS, k(9001, "新的宝箱", 3)), of(PUZZLES, k(9001, "新的机关", 3)), of(TALES, k(9001, "新的见闻", 3)), of(TALES, k(9001, "新的藏物箱", 3)), of(TRAVEL, k(9001, "新的聚所", 1)), of(60, k(9001, "新的花", 3))], [As::Own, As::Of("puzzle"), As::Of("other"), As::Of("stash"), As::Of("travel"), As::Own]);
        assert_eq!([of(FOES, k(9001, "新的首领", 1)), of(FOES, k(333, "深海龙蜥之群", 0))], [As::Of("boss"); 2]);
        assert!(matches!(of(FOES, k(55, "丘丘人", 1286)), As::Left(_)) && matches!(of(TALES, k(171, "商人", 128)), As::Left(_)));
    }
    /// One that stands twice would be left out for a reason that is not its own.
    #[test]
    fn each_is_left_out_for_one_reason() {
        let mut all: Vec<i64> = NOT.iter().flat_map(|n| n.1).copied().chain(TOLD).chain(ARANARA).chain(VAULTS).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
