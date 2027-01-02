//! 「帮忙改进识别」: examples of the moments in which the place of the player was lost, or perhaps wrong, made only while he wants that. The
//! places before and after tell where he was in between, and the pictures follow each other a second apart, so that what he walked can be
//! read from one to the next. They consist of nothing but the small pictures that the plugin which finds him has given with `capture.keep`,
//! so what a plugin names as private is black in them and no menu is ever in one. Neither a time of day nor anything of the player is there.
//! Where he was never found since he came into the game nothing was lost, and that is the worst of all: it is an example as well.

use crate::{contract::Format, files, jpeg, maps::base64, picture, picture::{Image, Shot}};
use serde_json::{Value, json};
use std::{collections::VecDeque, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::{Duration, SystemTime}};

/// In the folder of a game: what waits to be sent.
pub const FOLDER: &str = "me/lost";
/// So many pictures of before; of the time itself every one, and one of after.
const BEFORE: usize = 2;
/// Of a time longer than twice this many pictures, so many from its beginning and so many up to its end: what lies between has no known place near it.
const EACH_END: usize = 30;
/// How far apart they are at least, in milliseconds.
const APART: u64 = 1000;
/// He has to have moved for so long without being found: only pictures that differ from the one before are looked at, so who stands still gives none.
const LONG: u64 = 5000;
const FEW: usize = 3;
/// Where the place was perhaps wrong, what led to it began no earlier; what the player marks himself reaches back a minute.
const LATELY: u64 = 20_000;
const MINUTE: u64 = 60_000;
/// After that long nobody waits for him to be found.
const LONGEST: u64 = 600_000;
/// Further than this he cannot have gone: metres in a second, and what a place may be off.
const SPEED: f64 = 40.0;
const OFF: f64 = 30.0;
/// The square on a map, in its own units, of which one example a day is enough.
const BLOCK: f64 = 50.0;
/// So many may wait, and that long.
const WAITING: usize = 20;
const DAYS: u64 = 7;

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub chart: String, pub x: f64, pub y: f64, /// In a pixel of a picture 1440 high; 0 while that is not known.
    pub metres: f64 }
#[derive(Clone)]
struct Pic { at: u64, shot: Shot, gray: Vec<u8>, place: Option<Place> }
struct Open { since: u64, before: Vec<Pic>, during: Vec<Pic>, /// Where he was carried on to without being found.
    carried: Option<Place>, /// He was not found before it either, since he came into the game.
    never: bool }
/// One of them, as it is to be written.
/// `why`: "lost", "never", "jump", "differs" or "noted"; `drift`: how far from the carried place he was found.
pub struct Example { pics: Vec<Pic>, why: &'static str, found: bool, drift: Option<f64> }

#[derive(Default)]
pub struct Lost {
    on: Arc<AtomicBool>,
    /// The last minute.
    last: VecDeque<Pic>,
    now: Option<Open>,
    /// The last certain place, and whether he is still known.
    place: Option<(u64, Place)>,
    known: bool,
    /// Nobody waited longer for him to be found: until he is, that time gives no second one.
    spent: bool,
}

impl Lost {
    pub fn is_on(&self) -> bool { self.on.load(SeqCst) }
    /// Off: none is made any more, and what was begun is gone.
    pub fn turn(&mut self, on: bool) {
        if on == self.is_on() { return }
        // A new one each time: what is still being written for the old one is not to stay.
        self.on.store(false, SeqCst);
        *self = Lost { on: Arc::new(AtomicBool::new(on)), ..Lost::default() };
    }
    /// The plugin that finds him has given this one: a minimap, which is square.
    pub fn picture(&mut self, now: u64, shot: &Shot) -> Option<Example> {
        if !self.is_on() || shot.at.w.abs_diff(shot.at.h) > 2 { return None }
        let old = self.ends(now);
        let newest = self.last.back();
        if newest.is_some_and(|p| now < p.at + APART) { return old }
        let gray = shot.read(shot.whole(), (32, 32), Format::Gray8);
        if newest.is_some_and(|p| p.gray.len() == gray.len() && picture::differs(&p.gray, &gray) < 0.02) { return old }
        let pic = Pic { at: now, shot: Shot { at: shot.at, of: Arc::new(shot.of.cut(shot.at)) }, gray, place: None };
        while self.last.front().is_some_and(|p| p.at + MINUTE < now) || self.last.len() >= 40 { self.last.pop_front(); }
        self.last.push_back(pic.clone());
        // Not found since he came: the seconds in which a game begins end soon, and half a minute of walking without a place is one.
        if self.now.is_none() && !self.known && !self.spent { self.now = Some(Open { since: now, before: vec![], during: vec![], carried: None, never: true }); }
        // One more than is kept: the newest may turn out to be the one on which he is found again.
        if let Some(o) = &mut self.now && !self.known { o.trim(); o.during.push(pic); }
        old
    }
    /// Where he is, seen on the last picture; None if nobody knows. `carried`: only carried on from where he was, nothing was recognised.
    pub fn place(&mut self, now: u64, place: Option<Place>, carried: bool) -> Option<Example> {
        if !self.is_on() { return None }
        let Some(p) = place.clone().filter(|_| !carried) else {
            let mut old = None;
            if std::mem::replace(&mut self.known, false) {
                old = self.now.take().and_then(|o| o.made(None, None));
                let back = |l: Vec<&Pic>| l.into_iter().rev().cloned().collect();
                let before = back(self.last.iter().rev().filter(|p| p.place.is_some()).take(BEFORE).collect());
                // The pictures since he was last found are the first ones of it: on them he was lost.
                let since = self.place.as_ref().map_or(now, |p| p.0);
                let during = back(self.last.iter().rev().take_while(|p| p.place.is_none() && p.at >= since).collect());
                self.now = Some(Open { since: now, before, during, carried: None, never: false });
            }
            if let Some(o) = &mut self.now && place.is_some() { o.carried = place; }
            return old;
        };
        let was = self.place.replace((now, p.clone()));
        let again = !std::mem::replace(&mut self.known, true);
        self.spent = false;
        let last = self.last.back_mut().filter(|l| l.at + APART > now).map(|l| { l.place.get_or_insert(p.clone()); l.clone() });
        let mut o = if again { self.now.take()? } else { return None };
        // On the last picture he was already found.
        if last.as_ref().is_some_and(|l| o.during.last().is_some_and(|d| d.at == l.at)) { o.during.pop(); }
        // Found where he cannot have walked to: he was brought there, and what is there says nothing of the time before.
        // Never found before, nothing says that he was brought here.
        let walked = o.never || was.is_some_and(|(at, w)| w.chart == p.chart && (w.x - p.x).hypot(w.y - p.y) <= OFF + SPEED * now.saturating_sub(at) as f64 / 1000.0);
        let drift = o.carried.as_ref().filter(|c| walked && c.chart == p.chart).map(|c| (c.x - p.x).hypot(c.y - p.y));
        o.made(last.filter(|_| walked), drift)
    }
    /// How many metres a pixel has where he was seen last: it is told after the place.
    pub fn metres(&mut self, metres: f64) {
        for p in [self.place.as_mut().map(|p| &mut p.1), self.last.back_mut().and_then(|p| p.place.as_mut())].into_iter().flatten() { if p.metres == 0.0 { p.metres = metres; } }
    }
    fn ends(&mut self, now: u64) -> Option<Example> { let o = self.now.take_if(|o| now > o.since + LONGEST)?; self.spent = true; o.made(None, None) }
    /// He leaves the game, or the plugin goes.
    pub fn gone(&mut self) -> Option<Example> { (self.known, self.place, self.spent) = (false, None, false); self.last.clear(); self.now.take()?.made(None, None) }
    /// The place was perhaps wrong, or he says so himself: what was seen until now. Which of the places is right is not known.
    pub fn doubted(&mut self, why: &'static str) -> Option<Example> {
        let from = self.last.back()?.at.saturating_sub(if why == "noted" { MINUTE } else { LATELY });
        let pics: Vec<Pic> = self.last.iter().filter(|p| p.at >= from).cloned().collect();
        (self.is_on() && pics.len() >= FEW).then_some(Example { pics, why, found: self.known, drift: None })
    }
    /// Writes it down for sending, on a thread of its own, unless he has changed his mind by then. `head`: what else is said of it.
    pub fn write(&self, e: Example, head: Value, folder: PathBuf) {
        let on = self.on.clone();
        std::thread::spawn(move || {
            let first = !matches!(e.why, "lost" | "never");
            let Some(b) = e.packed(head).and_then(|v| serde_json::to_vec(&v).ok()) else { return };
            let Ok(name) = crate::seal::random() else { return };
            let all = waiting(&folder);
            // Those of a doubtful place are worth more: of the others the oldest goes.
            if all.len() >= WAITING && let Some(f) = all.iter().find(|f| !doubtful(f)).or(all.first()) { let _ = std::fs::remove_file(f); }
            let to = folder.join(format!("{}-{}.json", if first { 0 } else { 1 }, &crate::seal::hex(&name)[..16]));
            if on.load(SeqCst) && files::put(&to, &b).is_ok() && !on.load(SeqCst) { let _ = std::fs::remove_file(to); }
        });
    }
}

impl Open {
    /// Room for one more: of a long time the middle goes, picture by picture.
    fn trim(&mut self) { if self.during.len() > 2 * EACH_END { self.during.remove(EACH_END); } }
    fn made(mut self, after: Option<Pic>, drift: Option<f64>) -> Option<Example> {
        self.trim();
        let least = if self.never { EACH_END } else { FEW };
        if self.during.len() < least || self.during.last()?.at + APART < self.during[0].at + LONG { return None }
        let (found, why) = (after.is_some(), if self.never { "never" } else { "lost" });
        Some(Example { pics: self.before.into_iter().chain(self.during).chain(after).collect(), why, found, drift })
    }
}
impl Example {
    fn packed(&self, mut head: Value) -> Option<Value> {
        let (first, round) = (self.pics.first()?.at, |v: f64, by: f64| (v * by).round() / by);
        let shots: Vec<Value> = self.pics.iter().map(|p| {
            let i = Image { w: p.shot.at.w, h: p.shot.at.h, rgba: p.shot.read(p.shot.whole(), (p.shot.at.w, p.shot.at.h), Format::Rgba8) };
            let mut v = json!({ "t": p.at - first, "jpg": base64(&jpeg::write(&i, 90)) });
            if let Some(a) = &p.place { v["at"] = json!([a.chart, round(a.x, 10.0), round(a.y, 10.0), round(a.metres, 1000.0)]); }
            v
        }).collect();
        (head["why"], head["found"], head["shots"]) = (self.why.into(), self.found.into(), shots.into());
        if let Some(d) = self.drift { head["drift"] = round(d, 10.0).into(); }
        Some(head)
    }
}

/// Of which version of which plugin it is and in which square of which map: the service counts them so, and says which it has enough of.
pub fn block(v: &Value) -> String {
    let at = v["shots"].as_array().into_iter().flatten().find_map(|s| Some((s["at"][0].as_str()?, s["at"][1].as_f64()?, s["at"][2].as_f64()?)));
    let plugin = v["plugin"].as_str().unwrap_or_default();
    at.map_or(format!("{plugin}|"), |(c, x, y)| format!("{plugin}|{c}|{}|{}", (x / BLOCK).floor(), (y / BLOCK).floor()))
}
fn doubtful(f: &Path) -> bool { f.file_name().is_some_and(|n| n.to_string_lossy().starts_with('0')) }
/// What waits there, those of a doubtful place first and then the oldest; what has waited too long is gone.
pub fn waiting(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<(bool, SystemTime, PathBuf)> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|f| Some((!doubtful(&f.path()), f.metadata().ok()?.modified().ok()?, f.path()))).filter(|f| f.2.extension().is_some_and(|e| e == "json")).collect();
    all.retain(|f| { let stays = f.1.elapsed().unwrap_or_default() < Duration::from_secs(DAYS * 86_400); if !stays { let _ = std::fs::remove_file(&f.2); } stays });
    all.sort();
    all.into_iter().map(|f| f.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Picture, Rect};

    fn shot(n: u64) -> Shot {
        let at = Rect { x: 0, y: 0, w: 96, h: 96 };
        let px = (0..96 * 96u64).flat_map(|i| { let v = ((i % 96 / 8 + i / 96 / 8 + n) % 7 * 36) as u8; [v, v, v, 255] }).collect();
        Shot { at, of: Arc::new(Picture { at, px }) }
    }
    fn on() -> Lost { let mut l = Lost::default(); l.turn(true); l }
    fn at(x: f64) -> Option<Place> { Some(Place { chart: "c".into(), x, y: 0.0, metres: 0.5 }) }
    /// He walks, is lost for so many seconds, carried on by 4 a second or not at all, and found again there.
    fn walk(l: &mut Lost, lost: u64, to: f64, carried: bool) -> Option<Example> {
        let mut out = None;
        let mut keep = |e: Option<Example>| if e.is_some() { out = e; };
        for s in 0..5 { keep(l.picture(s * 1000, &shot(s))); keep(l.place(s * 1000 + 50, at(s as f64 * 5.0), false)); }
        keep(l.place(4100, None, false));
        for s in 5..5 + lost { keep(l.picture(s * 1000, &shot(s))); if carried { keep(l.place(s * 1000 + 50, at(s as f64 * 4.0), true)); } }
        for s in 0..4 { let t = (5 + lost + s) * 1000; keep(l.picture(t, &shot(5 + lost + s))); keep(l.place(t + 50, at(to + s as f64 * 5.0), false)); }
        out
    }
    fn shape(e: &Example) -> (Vec<bool>, bool) { (e.pics.iter().map(|p| p.place.is_some()).collect(), e.found) }

    #[test]
    fn one_time_lost_is_one_example_between_two_known_ends() {
        for (lost, carried) in [(10, false), (10, true), (300, false)] {
            let e = walk(&mut on(), lost, 75.0, carried).unwrap();
            let whole = [vec![true; 2], vec![false; lost.min(60) as usize], vec![true]].concat();
            assert_eq!((shape(&e), e.why, e.drift), ((whole, true), "lost", carried.then_some(19.0)), "{lost} s");
        }
        let v = walk(&mut on(), 10, 75.0, true).unwrap().packed(json!({ "plugin": "1.2" })).unwrap();
        assert_eq!((&v["shots"][0]["t"], &v["shots"][0]["at"], v["shots"][3].get("at"), &v["drift"]), (&json!(0), &json!(["c", 15.0, 0.0, 0.5]), None, &json!(19.0)));
        assert_eq!(block(&v), "1.2|c|0|0");
    }
    #[test]
    fn where_he_was_brought_says_nothing_of_the_time_before() {
        let e = walk(&mut on(), 10, 5000.0, true).unwrap();
        assert_eq!((shape(&e), e.drift), (([vec![true; 2], vec![false; 10]].concat(), false), None));
    }
    /// Thinned out to five pictures nobody could tell from one to the next how he had walked, and the one on which he was lost was in none.
    #[test]
    fn every_second_of_it_is_there_from_the_picture_on_which_he_was_lost() {
        let mut l = on();
        for s in 0..3 { l.picture(s * 1000, &shot(s)); l.place(s * 1000 + 50, at(s as f64), false); }
        for s in 3..12 { l.picture(s * 1000, &shot(s)); assert!(l.place(s * 1000 + 50, None, false).is_none()); }
        l.picture(12_000, &shot(12));
        let e = l.place(12_050, at(12.0), false).unwrap();
        assert_eq!(e.pics.iter().map(|p| p.at / 1000).collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
        assert_eq!(shape(&e).0, [vec![true; 2], vec![false; 9], vec![true]].concat());
        // Of five minutes the first half minute and the last, each whole, whether he is found again or not.
        let seconds = |e: &Example| e.pics.iter().filter(|p| p.place.is_none()).map(|p| p.at / 1000).collect::<Vec<_>>();
        assert_eq!(seconds(&walk(&mut on(), 300, 75.0, false).unwrap()), (5..35).chain(275..305).collect::<Vec<_>>());
        let mut l = on();
        for s in 0..3 { l.picture(s * 1000, &shot(s)); l.place(s * 1000 + 50, at(s as f64), false); }
        l.place(2100, None, false);
        for s in 3..303 { l.picture(s * 1000, &shot(s)); }
        assert_eq!(seconds(&l.gone().unwrap()), (3..33).chain(273..303).collect::<Vec<_>>());
    }
    /// 燕云十六声 in the hills: whoever opened the program there was never found, so nothing was ever lost, and nobody heard of it.
    #[test]
    fn never_found_since_he_came_is_one_as_well_and_only_one() {
        let mut l = on();
        for s in 0..20 { assert!(l.picture(s * 1000, &shot(s)).is_none()); }
        assert!(l.place(19_050, at(0.0), false).is_none(), "a game that begins");
        let mut l = on();
        for s in 0..46 { l.picture(s * 1000, &shot(s)); }
        let e = l.place(45_050, at(9.0), false).unwrap();
        assert_eq!((shape(&e), e.why, e.pics.last().unwrap().at), (([vec![false; 45], vec![true]].concat(), true), "never", 45_000));
        let mut l = on();
        let all: Vec<Example> = (0..900).filter_map(|s| l.picture(s * 1000, &shot(s))).collect();
        assert_eq!(all.len(), 1, "ten minutes, and then no other until he is found");
        assert_eq!((all[0].why, all[0].found, all[0].pics.len(), all[0].pics[30].at), ("never", false, 60, 571_000));
        assert!(l.gone().is_none());
        for s in 0..40 { l.picture(s * 1000, &shot(s)); }
        assert_eq!(l.gone().map(|e| (e.why, e.pics.len())), Some(("never", 40)), "he came again");
    }
    #[test]
    fn a_menu_or_standing_still_is_none() {
        assert!(walk(&mut on(), 3, 40.0, false).is_none(), "too short");
        let mut l = on();
        l.picture(0, &shot(0)); l.place(50, at(0.0), false); l.place(100, None, false);
        for s in 1..60 { assert!(l.picture(s * 1000, &shot(1)).is_none()); }
        l.picture(60_000, &shot(2));
        assert!(l.place(60_050, at(0.0), false).is_none(), "he stood");
    }
    #[test]
    fn switched_off_none_is_made() {
        assert!(walk(&mut Lost::default(), 10, 80.0, false).is_none());
        let mut l = on();
        for s in 0..9 { l.picture(s * 1000, &shot(s)); }
        l.turn(false);
        assert!(l.last.is_empty() && l.doubted("noted").is_none());
    }
    #[test]
    fn what_he_marks_is_the_last_minute_and_what_jumps_is_shorter() {
        let mut l = on();
        for s in 0..90 { l.picture(s * 1000, &shot(s)); }
        for (why, from) in [("noted", 49_000), ("jump", 69_000)] {
            let e = l.doubted(why).unwrap();
            assert_eq!((e.why, e.pics.last().unwrap().at), (why, 89_000));
            assert!(e.pics[0].at >= from && e.pics.windows(2).all(|p| p[1].at == p[0].at + 1000), "{why} from {}", e.pics[0].at);
        }
    }
    #[test]
    fn doubtful_ones_go_first() {
        let d = std::env::temp_dir().join(format!("buoy-lost-{}", std::process::id()));
        for n in ["1-a.json", "0-b.json", "1-c.json", "x.part"] { files::put(&d.join(n), b"{}").unwrap(); }
        let all: Vec<String> = waiting(&d).iter().map(|f| f.file_name().unwrap().to_string_lossy().into()).collect();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!((all.len(), &*all[0]), (3, "0-b.json"));
    }
}
