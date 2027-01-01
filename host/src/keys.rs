//! Keys as authors and the player write them, "Alt+Shift+C", and who has which: one press is one action.

use std::collections::{BTreeMap, BTreeSet};

/// `held`: Ctrl, Alt and Shift as Windows numbers them for its hot keys; `key`: its number of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Press { pub held: u32, pub key: u16 }

impl Press {
    /// Whether it stays with the game and is only looked at. What Windows takes for a hot key the game no longer gets, and it may need a
    /// letter, a Tab or a button of the mouse.
    pub fn watched(self) -> bool { self.key < 7 || self.held & 3 == 0 && !(0x70..=0x87).contains(&self.key) }
}

/// One action: whose it is, nothing for those of the program itself, its id there, with its part where a plugin has parts, and the press that its author would like for it.
pub type Action = (String, String, String);

/// What the player presses in one game, by plugin and id with a stroke between them. No two of them are alike, and on a controller none is
/// a part of another: LB and A together would press A as well.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Given { /// Whole: "Alt+C", "X", "Ctrl+Mouse4". Empty: it has none until he sets one.
    pub keys: BTreeMap<String, String>,
    /// The buttons that are pressed together, a bit for each, by the number that browsers give a button by where it lies: 0 to 3 below,
    /// right, left, above, 4 to 7 LB, RB, LT, RT, 8 and 9 the small ones in the middle, 10 and 11 the sticks, 12 to 15 up, down, left, right.
    pub pad: BTreeMap<String, u16> }

/// The file: what he has in each game, and beside it what he had in all of them until 0.3.6, which that version still reads there.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Keys { #[serde(flatten)] pub before: Before, pub games: BTreeMap<String, Given> }

/// Until 0.3.6 most shared one held key, and all of a controller one held button.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Before { held: String, of: BTreeMap<String, String>, whole: BTreeMap<String, String>, pad: PadBefore }
impl Default for Before { fn default() -> Before { Before { held: "Alt".into(), of: Default::default(), whole: Default::default(), pad: PadBefore::default() } } }
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PadBefore { held: Option<u8>, of: BTreeMap<String, u8> }

const BUTTONS: u8 = 16;
/// What is held with a letter that somebody else has already, one after the other.
const HOLDS: [&str; 3] = ["Alt", "Alt+Shift", "Ctrl+Alt"];
/// What he can hold for all actions of a plugin at once: Ctrl alone copies and saves in every other program.
const TOGETHER: [&str; 4] = ["Alt", "Alt+Shift", "Ctrl+Alt", "Ctrl+Shift"];
/// Windows does something with them itself.
const NEVER: [&str; 4] = ["Alt+F4", "Alt+Tab", "Alt+Shift+Tab", "Ctrl+Alt+Delete"];
/// How the buttons of one press are written: those that are held come first.
const ORDER: [u8; 16] = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3];

/// What stands on the buttons, by who made the controller; `NAMES` in pad.js says the same.
pub const NAMES: [(&str, [&str; 16]); 3] = [
    ("xbox", ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "⧉", "☰", "L3", "R3", "↑", "↓", "←", "→"]),
    ("playstation", ["×", "○", "□", "△", "L1", "R1", "L2", "R2", "分享", "选项", "L3", "R3", "↑", "↓", "←", "→"]),
    ("switch", ["B", "A", "Y", "X", "L", "R", "ZL", "ZR", "−", "＋", "L3", "R3", "↑", "↓", "←", "→"])];

/// What stands on the buttons of this press, on a controller of this kind.
pub fn on(kind: &str, press: u16) -> Option<String> {
    let names = &NAMES.iter().find(|n| n.0 == kind)?.1;
    (press != 0).then(|| ORDER.iter().filter(|b| press >> **b & 1 == 1).map(|b| names[*b as usize]).collect::<Vec<_>>().join("+"))
}

fn name(a: &Action) -> String { format!("{}/{}", a.0, a.1) }
fn whose(name: &str) -> &str { name.split('/').next().unwrap_or_default() }
fn one<'a>(all: &'a [Action], plugin: &str, id: &str) -> Result<&'a Action, String> { all.iter().find(|a| a.0 == plugin && a.1 == id).ok_or(format!("no key \"{id}\" of \"{plugin}\"")) }
/// The key itself of one with what is held, and that.
fn parts(press: &str) -> (&str, &str) { press.rsplit_once('+').map_or(("", press), |p| p) }
/// Always the same letters for the same press; nothing for what is none.
fn written(press: &str) -> String {
    let Ok(p) = read(press) else { return String::new() };
    HELD.iter().filter(|h| p.held & h.1 != 0).map(|h| h.0).chain([parts(press).1]).collect::<Vec<_>>().join("+")
}
/// Whether one of the two cannot be pressed without the other.
fn meets(a: u16, b: u16) -> bool { a != 0 && b != 0 && (a & b == a || a & b == b) }

impl Given {
    /// As the host of one plugin has them, by its parts: `silver-collect/collect/done` is `collect/done` there. Our own are the same for all.
    pub fn within(&self, plugin: &str) -> Given {
        fn own<T: Clone>(all: &BTreeMap<String, T>, plugin: &str) -> BTreeMap<String, T> {
            all.iter().filter_map(|(n, k)| match n.split_once('/')? { ("", _) => Some((n.clone(), k.clone())), (p, rest) if p == plugin => Some((if rest.contains('/') { rest.into() } else { n.clone() }, k.clone())), _ => None }).collect()
        }
        Given { keys: own(&self.keys, plugin), pad: own(&self.pad, plugin) }
    }
    /// What he presses for it. `like`: as its author has it, where nobody has given out any.
    pub fn press(&self, plugin: &str, id: &str, like: &str) -> Option<String> {
        self.keys.get(&format!("{plugin}/{id}")).cloned().or_else(|| Some(written(like))).filter(|k| !k.is_empty())
    }
    /// The same on a controller; 0: nothing.
    pub fn buttons(&self, plugin: &str, id: &str) -> u16 { self.pad.get(&format!("{plugin}/{id}")).copied().unwrap_or(0) }

    /// Gives each of `all` that has nothing yet its press: `wish`, or where somebody has that the letter with something else held, or another
    /// one. Who stands first in `all` is given first, and whoever has one keeps it. `stays`: whether what has this name is still there.
    pub fn settle(&mut self, all: &[Action], wish: impl Fn(&Action) -> (String, u16), stays: impl Fn(&str) -> bool) {
        let known: BTreeSet<String> = all.iter().map(name).collect();
        self.keys.retain(|n, k| (known.contains(n) || stays(n)) && (k.is_empty() || !written(k).is_empty()));
        self.pad.retain(|n, b| (known.contains(n) || stays(n)) && *b != 0);
        // Two alike are only in a file that somebody has written himself: the first keeps it.
        let (mut keys, mut pads) = (BTreeSet::new(), Vec::<u16>::new());
        let order: Vec<String> = all.iter().map(name).chain(self.keys.keys().chain(self.pad.keys()).filter(|n| !known.contains(*n)).cloned().collect::<BTreeSet<_>>()).collect();
        for n in &order {
            if let Some(k) = self.keys.get_mut(n) { *k = written(k); if !k.is_empty() && !keys.insert(k.clone()) { self.keys.remove(n); } }
            if let Some(b) = self.pad.get(n).copied() { if pads.iter().any(|p| meets(*p, b)) { self.pad.remove(n); } else { pads.push(b); } }
        }
        for a in all.iter().filter(|a| !self.keys.contains_key(&name(a))).collect::<Vec<_>>() {
            let (key, buttons) = wish(a);
            let k = self.free(&key);
            self.keys.insert(name(a), k);
            if buttons != 0 && !self.pad.values().any(|b| meets(*b, buttons)) { self.pad.insert(name(a), buttons); }
        }
    }
    /// The first press for this wish that nobody has.
    fn free(&self, wish: &str) -> String {
        let had: BTreeSet<&str> = self.keys.values().map(String::as_str).collect();
        let key = parts(wish).1.to_string();
        std::iter::once(wish.to_string()).chain(HOLDS.map(|h| format!("{h}+{key}"))).chain(HOLDS.iter().flat_map(|h| ('A'..='Z').map(move |c| format!("{h}+{c}"))))
            .map(|k| written(&k)).find(|k| !k.is_empty() && !had.contains(k.as_str()) && !NEVER.contains(&k.as_str())).unwrap_or_default()
    }
    /// What he has pressed for one of `all`. Another one of the same plugin that has it changes places with it. If it belongs to somebody
    /// else nothing changes until he has said yes to that: `sure`.
    pub fn set(&mut self, all: &[Action], plugin: &str, id: &str, press: &str, sure: bool) -> Result<(), String> {
        let (me, press) = (name(one(all, plugin, id)?), { read(press)?; written(press) });
        if NEVER.contains(&press.as_str()) { return Err(format!("\"{press}\" belongs to Windows")); }
        let had: Vec<String> = self.keys.iter().filter(|(n, k)| **k == press && **n != me).map(|(n, _)| n.clone()).collect();
        self.asked(all, &me, &had, sure)?;
        let mut old = self.keys.insert(me, press).unwrap_or_default();
        for n in had { if all.iter().any(|a| name(a) == n) { self.keys.insert(n, std::mem::take(&mut old)); } else { self.keys.remove(&n); } }
        Ok(())
    }
    /// The same on a controller: the buttons of one press.
    pub fn set_buttons(&mut self, all: &[Action], plugin: &str, id: &str, press: u16, sure: bool) -> Result<(), String> {
        if press == 0 { return Err("no button".into()); }
        let me = name(one(all, plugin, id)?);
        let had: Vec<String> = self.pad.iter().filter(|(n, b)| meets(**b, press) && **n != me).map(|(n, _)| n.clone()).collect();
        self.asked(all, &me, &had, sure)?;
        for n in &had { self.pad.remove(n); }
        let old = self.pad.insert(me, press).unwrap_or(0);
        // What he has given up may be a part of another one by now.
        if let Some(n) = had.into_iter().find(|n| all.iter().any(|a| name(a) == *n)) && old != 0 && !self.pad.values().any(|b| meets(*b, old)) { self.pad.insert(n, old); }
        Ok(())
    }
    fn asked(&self, all: &[Action], me: &str, had: &[String], sure: bool) -> Result<(), String> {
        match had.iter().find(|n| whose(n) != whose(me) && all.iter().any(|a| name(a) == **n)) { Some(n) if !sure => Err(format!("\"{n}\" has it")), _ => Ok(()) }
    }
    /// Two of one plugin change places.
    pub fn swap(&mut self, all: &[Action], plugin: &str, a: &str, b: &str, pad: bool) -> Result<(), String> {
        let (a, b) = (name(one(all, plugin, a)?), name(one(all, plugin, b)?));
        if pad { let (x, y) = (self.pad.remove(&a), self.pad.remove(&b)); self.pad.extend(y.map(|k| (a, k)).into_iter().chain(x.map(|k| (b, k)))); }
        else { let (x, y) = (self.keys.remove(&a).unwrap_or_default(), self.keys.remove(&b).unwrap_or_default()); self.keys.extend([(a, y), (b, x)]); }
        Ok(())
    }
    /// What is held for most actions of this plugin.
    pub fn held(&self, plugin: &str) -> String {
        let mut times = BTreeMap::<&str, usize>::new();
        for (_, k) in self.keys.iter().filter(|k| whose(k.0) == plugin) { let h = parts(k).0; if !h.is_empty() { *times.entry(h).or_default() += 1; } }
        times.into_iter().max_by_key(|t| t.1).map(|t| t.0.to_string()).unwrap_or_default()
    }
    /// Another one is held for all of those: the next that nobody else needs with one of their letters.
    pub fn hold(&mut self, plugin: &str) {
        let held = self.held(plugin);
        let (mine, others): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut self.keys).into_iter().partition(|(n, k)| whose(n) == plugin && !held.is_empty() && parts(k).0 == held);
        let at = TOGETHER.iter().position(|h| *h == held).map_or(0, |i| i + 1);
        let with = |h: &str| -> BTreeMap<String, String> { mine.iter().map(|(n, k)| (n.clone(), written(&format!("{h}+{}", parts(k).1)))).collect() };
        let new = (0..TOGETHER.len()).map(|i| with(TOGETHER[(at + i) % TOGETHER.len()])).find(|m| m.values().all(|k| !k.is_empty() && !NEVER.contains(&k.as_str()) && !others.values().any(|o| o == k)));
        self.keys = others;
        self.keys.extend(new.unwrap_or(mine));
    }
    /// This plugin's as at first, as far as nobody else has them; on a controller none.
    pub fn first(&mut self, all: &[Action], plugin: &str, pad: bool) {
        if pad { self.pad.retain(|n, _| whose(n) != plugin); return; }
        self.keys.retain(|n, _| whose(n) != plugin);
        for a in all.iter().filter(|a| a.0 == plugin) { let k = self.free(&a.2); self.keys.insert(name(a), k); }
    }
}

impl Before {
    /// What he pressed for it then.
    fn press(&self, a: &Action) -> String {
        let name = name(a);
        if let Some(k) = self.whole.get(&name).filter(|k| read(k).is_ok()) { return k.clone(); }
        let key = self.of.get(&name).map(String::as_str);
        if key.is_none() && self.held == "Alt" { return a.2.clone(); }
        let key = key.unwrap_or(parts(&a.2).1);
        if read(key).is_ok_and(|p| matches!(p.key, 0x60..=0x69 | 0x70..=0x87)) { return key.into(); }
        let held = if read(&format!("{}+A", self.held)).is_ok() { &self.held } else { "Alt" };
        format!("{held}+{key}")
    }
    /// What a plugin's keys were goes on as those of others: until 0.3.6 one plugin served several games.
    pub fn renamed(&mut self, from: &str, to: &[String]) {
        fn all<T: Clone>(of: &mut BTreeMap<String, T>, from: &str, to: &[String]) {
            let old: Vec<(String, T)> = of.extract_if(.., |n, _| n.split_once('/').is_some_and(|n| n.0 == from)).collect();
            of.extend(old.iter().flat_map(|(n, k)| to.iter().map(move |t| (format!("{t}/{}", &n[from.len() + 1..]), k.clone()))));
        }
        all(&mut self.of, from, to);
        all(&mut self.whole, from, to);
        all(&mut self.pad.of, from, to);
    }
    /// That, and on a controller.
    pub fn wish(&self, a: &Action) -> (String, u16) {
        let pad = self.pad.held.zip(self.pad.of.get(&name(a)).copied()).filter(|(h, b)| *h < BUTTONS && *b < BUTTONS && h != b).map_or(0, |(h, b)| 1 << h | 1 << b);
        (self.press(a), pad)
    }
    /// Until 0.3.4 each game had keys of its own, each with what is held for it: `old`, the last changed first. What most of them hold is held for all.
    pub fn of_games(old: &[(String, String)]) -> Before {
        let mut keys = Before::default();
        let mut times = BTreeMap::<String, usize>::new();
        for (name, press) in old {
            if read(press).is_err() || keys.of.contains_key(name) { continue; }
            if let Some((held, _)) = press.rsplit_once('+') && read(&format!("{held}+A")).is_ok() { *times.entry(held.into()).or_default() += 1; }
            // Two that differed only in what is held cannot both have it.
            if keys.of.values().any(|k| k == parts(press).1) { continue; }
            keys.of.insert(name.clone(), parts(press).1.into());
        }
        let sum: usize = times.values().sum();
        if let Some(most) = times.into_iter().max_by_key(|t| t.1) && most.1 * 2 > sum { keys.held = most.0; }
        keys
    }
}

const HELD: [(&str, u32); 3] = [("Ctrl", 2), ("Alt", 1), ("Shift", 4)];
/// How each is written, its number, and what the player reads where that is something else.
const NAMED: [(&str, u16, &str); 38] = [("MouseLeft", 1, "左键"), ("MouseRight", 2, "右键"), ("MouseMiddle", 4, "中键"), ("Mouse4", 5, "侧键 1"), ("Mouse5", 6, "侧键 2"),
    ("Space", 0x20, "空格"), ("Tab", 9, ""), ("CapsLock", 0x14, ""), ("Enter", 0x0d, ""), ("Backspace", 8, ""), ("Pause", 0x13, ""), ("ScrollLock", 0x91, ""),
    ("PageUp", 0x21, ""), ("PageDown", 0x22, ""), ("End", 0x23, ""), ("Home", 0x24, ""), ("Left", 0x25, "←"), ("Up", 0x26, "↑"), ("Right", 0x27, "→"), ("Down", 0x28, "↓"), ("Insert", 0x2d, ""), ("Delete", 0x2e, ""),
    ("`", 0xc0, ""), ("-", 0xbd, ""), ("=", 0xbb, ""), ("[", 0xdb, ""), ("]", 0xdd, ""), ("\\", 0xdc, ""), (";", 0xba, ""), ("'", 0xde, ""), (",", 0xbc, ""), (".", 0xbe, ""), ("/", 0xbf, ""),
    ("NumMultiply", 0x6a, "Num*"), ("NumAdd", 0x6b, "Num+"), ("NumSubtract", 0x6d, "Num-"), ("NumDecimal", 0x6e, "Num."), ("NumDivide", 0x6f, "Num/")];

/// As the player reads it.
pub fn shown(press: &str) -> String { press.split('+').map(|p| NAMED.iter().find(|n| n.0 == p && !n.2.is_empty()).map_or(p, |n| n.2)).collect::<Vec<_>>().join("+") }

pub fn read(text: &str) -> Result<Press, String> {
    let wrong = |w: &str| Err(format!("key \"{text}\": {w}; write Ctrl, Alt or Shift and one of A to Z, 0 to 9, F1 to F24, Num0 to Num9, {}, such as \"Alt+Shift+C\"", NAMED.map(|n| n.0).join(" ")));
    let mut parts: Vec<&str> = text.split('+').collect();
    let last = parts.pop().unwrap_or("");
    let mut held = 0;
    for p in parts {
        let Some(h) = HELD.iter().find(|h| h.0 == p) else { return wrong(&format!("\"{p}\" is not held")) };
        if held & h.1 != 0 { return wrong(&format!("{p} twice")); }
        held |= h.1;
    }
    let number = |begin: &str, most: u16| last.strip_prefix(begin).filter(|n| !n.starts_with('0') || *n == "0").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= most);
    let key = match last.as_bytes() {
        [c @ (b'A'..=b'Z' | b'0'..=b'9')] => *c as u16,
        _ => match (number("F", 24).filter(|n| *n > 0), number("Num", 9), NAMED.iter().find(|n| n.0 == last)) {
            (Some(n), ..) => 0x6f + n,
            (_, Some(n), _) => 0x60 + n,
            (.., Some(n)) => n.1,
            _ => return wrong(&format!("\"{last}\" is no key")),
        },
    };
    // Nobody could play any more.
    if held == 0 && key < 3 { return wrong("not alone"); }
    Ok(Press { held, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(l: &[(&str, &str, &str)]) -> Vec<Action> { l.iter().map(|(p, i, d)| (p.to_string(), i.to_string(), d.to_string())).collect() }
    fn new(all: &[Action]) -> Given { let mut g = Given::default(); g.settle(all, |a| (a.2.clone(), 0), |_| false); g }
    fn now(g: &Given, all: &[Action]) -> String { all.iter().map(|a| g.press(&a.0, &a.1, &a.2).unwrap_or("-".into())).collect::<Vec<_>>().join(" ") }

    #[test]
    fn who_comes_later_takes_nobodys() {
        let mut all = acts(&[("", "walk", "Alt+R"), ("c", "a", "Alt+C"), ("c", "b", "F8")]);
        let mut g = new(&all);
        assert_eq!(now(&g, &all), "Alt+R Alt+C F8");
        // The letter with another hold, twice, and then another letter.
        all.extend(acts(&[("d", "a", "Alt+C"), ("d", "b", "Shift+Alt+R"), ("e", "a", "Alt+C"), ("f", "a", "Alt+C"), ("f", "b", "F8")]));
        g.settle(&all, |a| (a.2.clone(), 0), |_| false);
        assert_eq!(now(&g, &all), "Alt+R Alt+C F8 Alt+Shift+C Alt+Shift+R Ctrl+Alt+C Alt+A Alt+F8");
        let had = g.clone();
        g.settle(&all, |a| (a.2.clone(), 0), |_| false);
        assert_eq!(g, had, "and then it stays");
        // Those of one that cannot be read just now wait for it; of one that is gone they are free.
        all.retain(|a| a.0 != "c");
        g.settle(&all, |a| (a.2.clone(), 0), |n| n.starts_with("c/"));
        assert_eq!(g, had);
        g.settle(&all, |a| (a.2.clone(), 0), |_| false);
        all.extend(acts(&[("g", "a", "Alt+C")]));
        g.settle(&all, |a| (a.2.clone(), 0), |_| false);
        assert_eq!(g.press("g", "a", ""), Some("Alt+C".into()));
        // Nothing is left: it has none. And what Windows needs is given to nobody.
        let many: Vec<Action> = (0..90).map(|i| ("m".into(), i.to_string(), "Alt+C".into())).collect();
        let g = new(&many);
        assert_eq!((g.keys.values().filter(|k| k.is_empty()).count(), g.press("m", "89", "Alt+C")), (12, None));
        assert_eq!(now(&new(&acts(&[("a", "a", "F4"), ("b", "a", "F4")])), &acts(&[("a", "a", ""), ("b", "a", "")])), "F4 Alt+Shift+F4");
    }
    #[test]
    fn what_he_presses_is_what_it_has() {
        let all = acts(&[("", "walk", "Alt+R"), ("", "note", "Alt+J"), ("c", "a", "Alt+C"), ("c", "b", "Alt+X"), ("d", "a", "Alt+V")]);
        let mut g = new(&all);
        for (p, i, press) in [("c", "a", "X"), ("d", "a", "Mouse4"), ("", "note", "Shift+Ctrl+F5")] { g.set(&all, p, i, press, false).unwrap(); }
        assert_eq!(now(&g, &all), "Alt+R Ctrl+Shift+F5 X Alt+X Mouse4");
        // In one plugin the two change places, also when it has none.
        g.set(&all, "c", "b", "X", false).unwrap();
        g.set(&all, "", "walk", "Ctrl+Shift+F5", false).unwrap();
        assert_eq!(now(&g, &all), "Ctrl+Shift+F5 Alt+R Alt+X X Mouse4");
        g.keys.insert("c/a".into(), String::new());
        g.set(&all, "c", "a", "X", false).unwrap();
        assert_eq!(now(&g, &all), "Ctrl+Shift+F5 Alt+R X - Mouse4");
        // Somebody else's only with his yes.
        let had = g.clone();
        assert!(g.set(&all, "c", "b", "Mouse4", false).is_err() && g.set(&all, "c", "a", "Alt+R", false).is_err() && g.set(&all, "", "walk", "X", false).is_err() && g == had);
        g.set(&all, "c", "a", "Alt+R", true).unwrap();
        assert_eq!(now(&g, &all), "Ctrl+Shift+F5 X Alt+R - Mouse4");
        for bad in ["MouseLeft", "Alt", "Ü", "Alt+F4", ""] { assert!(g.set(&all, "c", "a", bad, true).is_err(), "{bad}"); }
        assert!(g.set(&all, "c", "no", "K", true).is_err());
        // Back to the beginning: what somebody else has by now stays with him.
        g.first(&all, "", false);
        assert_eq!(now(&g, &all), "Alt+Shift+R Alt+J Alt+R - Mouse4");
        g.first(&all, "c", false);
        assert_eq!(now(&g, &all), "Alt+Shift+R Alt+J Alt+C Alt+X Mouse4");
    }
    #[test]
    fn one_is_held_for_all_of_a_plugin() {
        let all = acts(&[("c", "a", "Alt+C"), ("c", "b", "Alt+X"), ("c", "d", "F9"), ("d", "a", "Alt+Shift+X"), ("d", "b", "Alt+C")]);
        let mut g = new(&all);
        assert_eq!(now(&g, &all), "Alt+C Alt+X F9 Alt+Shift+X Alt+Shift+C");
        // Alt+Shift has the other one with these letters.
        g.hold("c");
        assert_eq!((now(&g, &all), g.held("c")), ("Ctrl+Alt+C Ctrl+Alt+X F9 Alt+Shift+X Alt+Shift+C".into(), "Ctrl+Alt".into()));
        g.hold("c");
        g.hold("c");
        assert_eq!((now(&g, &all), g.held("d"), g.held("e")), ("Alt+C Alt+X F9 Alt+Shift+X Alt+Shift+C".into(), "Alt+Shift".into(), String::new()));
    }
    #[test]
    fn none_is_a_part_of_another_on_a_controller() {
        let all = acts(&[("c", "a", "Alt+C"), ("c", "b", "Alt+X"), ("c", "d", "Alt+B"), ("d", "a", "Alt+V")]);
        let (a, b, lb, rb) = (1, 2, 1 << 4, 1 << 5);
        let mut g = new(&all);
        let now = |g: &Given| [g.buttons("c", "a"), g.buttons("c", "b"), g.buttons("c", "d"), g.buttons("d", "a")];
        assert_eq!(now(&g), [0; 4]);
        g.set_buttons(&all, "c", "a", lb | a, false).unwrap();
        g.set_buttons(&all, "c", "b", lb | b, false).unwrap();
        // The same buttons, and those that are in it.
        g.set_buttons(&all, "c", "b", lb | a, false).unwrap();
        assert_eq!(now(&g), [lb | b, lb | a, 0, 0]);
        g.set_buttons(&all, "c", "d", rb | a, false).unwrap();
        g.set_buttons(&all, "c", "a", a, false).unwrap();
        assert_eq!(now(&g), [a, lb | b, 0, 0], "the first gets what is free now, the other has none");
        // LB and B stay with him who has them, for LB alone would press them too.
        assert!(g.set_buttons(&all, "d", "a", lb, false).is_err());
        g.set_buttons(&all, "d", "a", lb, true).unwrap();
        assert_eq!(now(&g), [a, 0, 0, lb]);
        g.swap(&all, "c", "a", "d", true).unwrap();
        assert_eq!(now(&g), [0, 0, a, lb]);
        g.first(&all, "c", true);
        assert_eq!(now(&g), [0, 0, 0, lb]);
        assert!(g.set_buttons(&all, "c", "a", 0, true).is_err());
        assert_eq!((on("xbox", lb | a), on("playstation", 1 << 12 | 4 | 1 << 7), on("switch", 0)), (Some("LB+A".into()), Some("R2+↑+□".into()), None));
    }
    /// What a player of 0.3.6 has stays as it is; of two that were alike the first keeps it.
    #[test]
    fn keys_of_before_stay() {
        let all = acts(&[("", "walk", "Alt+R"), ("c", "a", "Alt+C"), ("c", "b", "Alt+X"), ("c", "d", "Alt+B"), ("o", "f", "F9")]);
        let give = |text: &str| { let k: Keys = serde_json::from_str(text).unwrap(); let mut g = Given::default(); g.settle(&all, |a| k.before.wish(a), |_| false); g };
        let g = give(r#"{"held":"Ctrl+Alt","of":{"c/a":"K","c/b":"K"},"whole":{"c/d":"Mouse5"},"pad":{"held":4,"of":{"c/a":0,"c/b":0,"/walk":2,"o/f":4}}}"#);
        assert_eq!(now(&g, &all), "Ctrl+Alt+R Ctrl+Alt+K Alt+K Mouse5 F9");
        assert_eq!([("", "walk"), ("c", "a"), ("c", "b"), ("o", "f")].map(|(p, i)| g.buttons(p, i)), [1 << 4 | 4, 1 << 4 | 1, 0, 0]);
        assert_eq!(now(&give("{}"), &all), "Alt+R Alt+C Alt+X Alt+B F9");
        // The older version finds its own in the same file.
        let k = Keys { before: serde_json::from_str(r#"{"held":"Ctrl+Alt","of":{"c/a":"K"}}"#).unwrap(), games: [("g".to_string(), g)].into() };
        let v = serde_json::to_value(&k).unwrap();
        assert_eq!((&v["held"], &v["of"]["c/a"], serde_json::from_value::<Keys>(v.clone()).unwrap() == k), (&"Ctrl+Alt".into(), &"K".into(), true));
        let old = |l: &[(&str, &str)]| { let b = Before::of_games(&l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>()); let mut g = Given::default(); g.settle(&all, |a| b.wish(a), |_| false); now(&g, &all) };
        assert_eq!(old(&[("c/a", "Ctrl+K"), ("c/b", "Ctrl+J"), ("/walk", "F2"), ("c/a", "Alt+Q")]), "F2 Ctrl+K Ctrl+J Ctrl+B F9");
        assert_eq!(old(&[("c/a", "Ctrl+K"), ("c/b", "Alt+K"), ("/walk", "nonsense")]), "Alt+R Alt+K Alt+X Alt+B F9");
    }
    /// Whatever he does, in whatever order: no two alike, none a part of another, and of one plugin nothing changes by what is done to another.
    #[test]
    fn no_two_are_ever_alike() {
        let mut n = 7u64;
        let mut roll = |most: usize| { n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (n >> 33) as usize % most };
        let of = |p: usize| -> Vec<Action> { let own = p == 0; (0..4).map(|i| (if own { String::new() } else { format!("p{p}") }, i.to_string(), ["Alt+C", "Alt+X", "F8", "Q"][(i + p) % 4].into())).collect() };
        let presses = ["Alt+C", "Alt+X", "X", "F8", "Mouse4", "Ctrl+Alt+C", "Alt+Shift+X"];
        let (mut g, mut there) = (Given::default(), vec![0usize]);
        for turn in 0..4000 {
            let all: Vec<Action> = there.iter().flat_map(|p| of(*p)).collect();
            g.settle(&all, |a| (a.2.clone(), 0), |_| false);
            let had = g.clone();
            let (a, b, sure) = (all[roll(all.len())].clone(), roll(4).to_string(), roll(6) == 0);
            let mut touched = a.0.clone();
            match roll(8) {
                0 => { let p = 1 + roll(5); if !there.contains(&p) { there.push(p); } touched = format!("p{p}"); }
                1 => { let p = 1 + roll(5); there.retain(|t| *t != p); touched = format!("p{p}"); }
                2 | 3 => { let _ = g.set(&all, &a.0, &a.1, presses[roll(presses.len())], sure); }
                4 | 5 => { let _ = g.set_buttons(&all, &a.0, &a.1, (1 << roll(4)) | (1 << roll(6)), sure); }
                6 => g.swap(&all, &a.0, &a.1, &b, roll(2) == 0).unwrap(),
                _ => match roll(3) { 0 => g.hold(&a.0), n => g.first(&all, &a.0, n == 1) },
            }
            let all: Vec<Action> = there.iter().flat_map(|p| of(*p)).collect();
            g.settle(&all, |a| (a.2.clone(), 0), |_| false);
            let keys: Vec<&String> = g.keys.values().filter(|k| !k.is_empty()).collect();
            assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len(), "turn {turn}: {g:?}");
            assert_eq!(g.keys.len(), all.len());
            let pads: Vec<_> = g.pad.iter().collect();
            assert!(pads.iter().all(|a| pads.iter().all(|b| a.0 == b.0 || !meets(*a.1, *b.1))), "turn {turn}: {g:?}");
            if !sure { for a in all.iter().filter(|a| a.0 != touched) { let n = name(a); assert_eq!((g.keys.get(&n), g.pad.get(&n)), (had.keys.get(&n), had.pad.get(&n)), "turn {turn}: {n}"); } }
        }
    }
    #[test]
    fn each_host_has_its_own() {
        let g = Given { keys: [("/walk", "Alt+R"), ("g-collect/collect/done", "Alt+C"), ("chess/hint", "Alt+H"), ("chess-2/hint", "F8")].map(|(n, k)| (n.into(), k.into())).into(), pad: [("g-collect/collect/done".into(), 17)].into() };
        let of = |p: &str| { let w = g.within(p); (w.keys.into_iter().map(|(n, k)| format!("{n} {k}")).collect::<Vec<_>>().join(", "), w.pad.len()) };
        assert_eq!((of("g-collect"), of("chess")), (("/walk Alt+R, collect/done Alt+C".into(), 1), ("/walk Alt+R, chess/hint Alt+H".into(), 0)));
    }
    #[test]
    fn what_the_game_may_need_stays_with_it() {
        let w = |k: &str| read(k).unwrap().watched();
        assert!(["X", "Shift+X", "Space", "Tab", "Num5", "Mouse4", "Alt+MouseMiddle", "Ctrl+MouseLeft", ","].into_iter().all(w));
        assert!(!["Alt+X", "Ctrl+Space", "F5", "Shift+F5", "Ctrl+Num5", "Alt+Shift+-"].into_iter().any(w));
        assert_eq!((shown("Alt+Mouse4"), shown("Ctrl+NumAdd"), shown("Alt+Shift+C"), shown("Left")), ("Alt+侧键 1".into(), "Ctrl+Num+".into(), "Alt+Shift+C".into(), "←".into()));
    }
    /// The page and the panels call a button alike.
    #[test]
    fn a_button_has_one_name() {
        let js = include_str!("../ui/pad.js");
        for (kind, all) in NAMES { assert!(js.contains(&format!("{kind}: [{}, ...REST]", all[..12].iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", "))), "{kind}"); assert!(js.contains(&format!("REST = [{}]", all[12..].iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ")))); }
    }
    #[test]
    fn keys_are_read() {
        assert_eq!(read("Alt+C"), Ok(Press { held: 1, key: 0x43 }));
        assert_eq!(read("Shift+Alt+C"), read("Alt+Shift+C"));
        assert_eq!((read("F1").unwrap().key, read("Ctrl+F24").unwrap().key, read("Num0").unwrap().key, read("Ctrl+PageUp").unwrap().key), (0x70, 0x87, 0x60, 0x21));
        for bad in ["", "Alt", "Alt+", "Alt+Foo+B", "Alt+c", "alt+C", "Alt+Alt+C", "MouseRight", "Esc", "Win+C", "F0", "F25", "F01", "Num10", "Alt+Ü", "Alt+C+", "+C"] { assert!(read(bad).is_err(), "{bad}"); }
    }
}
