//! Where the player went, from the start of the program to its end: once a second his place, or why nobody knows it. It belongs to the
//! log, but has a file of its own, so that the log's limits never cut it off, and stays longer: `data/routes/<the run>/route.txt`.
//!
//! Each line begins with the second of the run it tells of:
//!
//! | line | what |
//! |---|---|
//! | `12 412.5 -88.0 31 93` | he is there: x, y, where he looks, how sure that is of 100, and his height if it is known. Not written again while nothing changes |
//! | `13 gap map` | from here on his place is not known, until the next line with one: `map`, `menu` (or anything else that is not walking), `lost` (he walks and is not found), `away` (another window), `gone` (the game has ended) |
//! | `40 travel`, `40 chart` | he was brought elsewhere, or is on another chart, between the place before and the next |
//! | `12 on surface roof` | the chart of all that follows, and those that look the same there |
//! | `55 visit near - S7`, `70 visit taken near-68.jpg S7` | what `capture.visit` said of which place, and the picture, called after its second |
//! | `90 lost lost-90.jpg` | the minimap while he was not found |
//! | `0 game silver 0.9.2`, `3 places 5f5c` | the game and its plugin, the version of its places |
//!
//! Nothing is ever put in for what was not seen: whoever draws it leaves a gap where there is one.

use crate::jpeg;
use crate::picture::{Image, Shot};
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const FILE: &str = "route.txt";
/// The pictures of places begin with this, those of the minimap with that.
pub const NEAR: &str = "near-";
const LOST: &str = "lost-";
/// So many seconds in which the game was there are kept, always whole runs, and so much of pictures of earlier runs.
const KEPT_S: u64 = 100 * 3600;
const PICTURES: u64 = 40 << 20;
/// Of one run: pictures of places, and of the minimap; of these from each time that he is lost only the beginning, for there the search
/// can go on from where he was.
const PLACES: usize = 60;
const STRAYS: usize = 300;
pub const STRAY_MS: u64 = 120_000;
/// How often it goes to the disk.
const WRITE: Duration = Duration::from_secs(5);
/// Of a place that he is about so many are held, no wider than this.
const HELD: usize = 4;
const WIDE: u32 = 960;
const GOOD: u32 = 80;
/// What was seen so shortly before he took it may already show it taken.
const BEFORE_MS: u64 = 1500;
/// Nobody walks or drives that far: metres, and metres a second for as long as nobody knew.
const FAR: f64 = 60.0;
const FAST: f64 = 40.0;

/// How he stands at this second.
pub enum Is<'a> { /// The payload of `position@1`.
    Here(&'a str), Not(&'static str) }

struct Here { chart: String, x: f64, y: f64 }
/// Turns what is so each second into lines, without the second itself.
#[derive(Default)]
pub struct Trail {
    second: u64,
    /// Whether anything was written yet: before he is seen for the first time there is nothing to tell.
    open: bool,
    was: Option<Here>, line: String,
    gap: Option<&'static str>,
    /// Since when he has been lost, and for how many seconds since he was last known he may have moved.
    lost: Option<u64>, unseen: u64,
    game: String, places: String, told: (String, String),
}

fn word(t: &str) -> String { t.split_whitespace().collect::<Vec<_>>().join("_") }

impl Trail {
    /// What is played, and of which version its places are.
    pub fn game(&mut self, id: &str, version: &str) { self.game = format!("game {} {}", word(id), word(version)); }
    pub fn places(&mut self, version: &str) { self.places = format!("places {}", word(version)); }
    /// Since when he walks and is not found.
    pub fn lost(&self) -> Option<u64> { self.lost }
    /// The game is left, though the program goes on.
    pub fn end(&mut self) -> Option<String> { (self.open && self.gap != Some("gone")).then(|| { self.gap = Some("gone"); "gap gone".into() }) }
    pub fn due(&self, now: u64) -> bool { now / 1000 != self.second }
    /// The lines for this second; none if nothing has changed.
    pub fn look(&mut self, now: u64, is: Is) -> Vec<String> {
        let gone = (now / 1000).saturating_sub(self.second);
        self.second = now / 1000;
        let mut all = vec![];
        let is = match is { Is::Here(p) => match serde_json::from_str::<Value>(p).ok().and_then(|v| Some((here(&v)?, v))) { Some(h) => Ok(h), None => Err("menu") }, Is::Not(why) => Err(why) };
        self.lost = if matches!(is, Err("lost")) { self.lost.or(Some(now)) } else { None };
        if !self.open && !matches!(is, Ok(_) | Err("lost")) { return all; }
        self.open = true;
        for (new, told) in [(&self.game, &mut self.told.0), (&self.places, &mut self.told.1)] { if new != told { all.push(new.clone()); told.clone_from(new); } }
        let ((h, line), v) = match is {
            Ok(h) => h,
            Err(why) => {
                // Behind a menu he stays where he is, unless he travels.
                if why == "lost" { self.unseen += gone; }
                if self.gap != Some(why) { all.push(format!("gap {why}")); self.gap = Some(why); }
                return all;
            }
        };
        let far = (FAR + FAST * std::mem::take(&mut self.unseen) as f64).max(FAR + FAST * gone.min(5) as f64);
        let known = self.gap.take().is_none();
        if let Some(w) = &self.was {
            if (w.x - h.x).hypot(w.y - h.y) > far { all.push("travel".into()); } else if w.chart != h.chart { all.push("chart".into()); }
        }
        if self.was.as_ref().is_none_or(|w| w.chart != h.chart) { all.push(format!("on {}", std::iter::once(h.chart.as_str()).chain(v["or"].as_array().into_iter().flatten().filter_map(Value::as_str)).map(word).collect::<Vec<_>>().join(" "))); }
        self.was = Some(h);
        if !known || line != self.line { all.push(line.clone()); self.line = line; }
        all
    }
}
fn here(v: &Value) -> Option<(Here, String)> {
    let n = |k: &str| v[k].as_f64();
    let h = Here { chart: v["chart"].as_str()?.into(), x: n("x")?, y: n("y")? };
    let mut t = format!("{:.1} {:.1} {:.0} {:.0}", h.x, h.y, n("turn").unwrap_or(0.0).rem_euclid(360.0), n("sure").unwrap_or(0.0) * 100.0);
    if let Some(z) = n("z") { let _ = write!(t, " {z:.0}"); }
    Some((h, t))
}

// ------------------------------------------------------------------------------------------ on the thread that writes the log

/// Middle of the game's picture, in shares of it: without what games have along the edges, where the player's number and the chat are, and
/// without our own bar and photo as they stand at first.
pub fn middle(size: (u32, u32)) -> crate::picture::Rect {
    let (w, h) = ((size.0 as f32 * 0.58) as u32, (size.1 as f32 * 0.6) as u32);
    crate::picture::Rect { x: ((size.0 - w) / 2) as i32, y: ((size.1 - h) / 2) as i32, w, h }
}

/// Smaller, as a JPEG.
pub fn picture(s: &Shot, wide: u32) -> Vec<u8> {
    let to = if s.at.w > wide { (wide, (s.at.h as u64 * wide as u64 / s.at.w as u64).max(1) as u32) } else { (s.at.w, s.at.h) };
    jpeg::write(&Image { w: to.0, h: to.1, rgba: s.read(s.whole(), to, crate::contract::Format::Rgba8) }, GOOD)
}

/// The file of this run.
pub struct Route {
    folder: PathBuf, head: String, begun: u64,
    file: Option<File>, waits: String, since: Instant,
    /// The place he is about, and pictures from there.
    about: Option<String>, held: VecDeque<(u64, Vec<u8>)>,
    places: VecDeque<PathBuf>, strays: VecDeque<PathBuf>,
}

impl Route {
    pub fn new(folder: PathBuf, begun: u64, ahead_ms: i64) -> Route {
        let head = format!("buoy route 1\nbegun {begun} {}\nprogram {} {}\n", ahead_ms / 1000, env!("CARGO_PKG_VERSION"), std::env::consts::OS);
        Route { folder, head, begun, file: None, waits: String::new(), since: Instant::now(), about: None, held: VecDeque::new(), places: VecDeque::new(), strays: VecDeque::new() }
    }
    fn second(&self, at: u64) -> u64 { at.saturating_sub(self.begun) / 1000 }
    pub fn line(&mut self, at: u64, text: &str) {
        if self.waits.is_empty() { self.since = Instant::now(); }
        let _ = writeln!(self.waits, "{} {text}", self.second(at));
        if self.since.elapsed() >= WRITE { self.write(); }
    }
    /// How long nothing needs to be written yet; none if there is nothing.
    pub fn rests(&self) -> Option<Duration> { (!self.waits.is_empty()).then(|| WRITE.saturating_sub(self.since.elapsed())) }
    /// To the disk. If that fails it is tried again with the next lines.
    pub fn write(&mut self) {
        if self.waits.is_empty() { return; }
        self.since = Instant::now();
        if self.file.is_none() {
            let _ = std::fs::create_dir_all(&self.folder);
            self.file = File::options().create(true).append(true).open(self.folder.join(FILE)).ok().and_then(|mut f| { f.write_all(self.head.as_bytes()).ok()?; f.flush().ok()?; f.sync_data().ok()?; Some(f) });
        }
        if let Some(f) = &mut self.file && f.write_all(self.waits.as_bytes()).is_ok() && f.flush().is_ok() && f.sync_data().is_ok() { self.waits.clear(); }
        // The disk is full, or the folder is gone: not for ever more.
        if self.waits.len() > 1 << 20 { self.waits.clear(); }
    }
    fn keep(&mut self, name: &str, b: &[u8], stray: bool) -> bool {
        let to = self.folder.join(name);
        if crate::files::put(&to, b).is_err() { return false; }
        let (all, most) = if stray { (&mut self.strays, STRAYS) } else { (&mut self.places, PLACES) };
        all.push_back(to);
        if all.len() > most && let Some(old) = all.pop_front() { let _ = std::fs::remove_file(old); }
        true
    }
    /// The minimap, while he is lost.
    pub fn stray(&mut self, at: u64, s: &Shot) {
        let name = self.picture_name(LOST, self.second(at));
        if self.keep(&name, &picture(s, WIDE), true) { self.line(at, &format!("lost {name}")); }
    }
    /// What he sees near the place he is about.
    pub fn scene(&mut self, at: u64, s: &Shot) {
        if self.about.is_none() { return; }
        if self.held.len() == HELD { self.held.pop_front(); }
        self.held.push_back((at, picture(s, WIDE)));
    }
    pub fn visit(&mut self, at: u64, place: &str, how: &str) {
        let had = std::mem::take(&mut self.held);
        let same = self.about.take().is_some_and(|a| a == place);
        let mut name = "-".to_string();
        if how == "near" { self.about = Some(place.into()); }
        else if same && how != "left" && let Some((when, b)) = had.iter().rev().find(|h| h.0 + BEFORE_MS <= at).or(had.back()) {
            let n = self.picture_name(NEAR, self.second(*when));
            if self.keep(&n, b, false) { name = n; }
        }
        self.line(at, &format!("visit {how} {name} {}", word(place)));
    }
    fn picture_name(&self, prefix: &str, second: u64) -> String {
        let used = |name: &str| self.folder.join(name).exists() || self.places.iter().chain(self.strays.iter()).any(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name));
        let first = format!("{prefix}{second}.jpg");
        if !used(&first) { return first; }
        (1..).map(|n| format!("{prefix}{second}-{n}.jpg")).find(|n| !used(n)).unwrap()
    }
}
impl Drop for Route { fn drop(&mut self) { self.write(); } }

/// How many seconds the game was there in that run.
fn length(text: &str) -> u64 {
    let (mut sum, mut since, mut last) = (0, None, 0);
    for l in text.lines() {
        let mut w = l.split(' ');
        let Some(s) = w.next().and_then(|n| n.parse::<u64>().ok()) else { continue };
        last = s;
        let out = w.next() == Some("gap") && matches!(w.next(), Some("away" | "gone"));
        if out { if let Some(from) = since.take() { sum += s.saturating_sub(from); } } else { since.get_or_insert(s); }
    }
    sum + since.map_or(0, |from| last.saturating_sub(from))
}
/// Those too old go, the oldest first; of `runs`, the newest last, as they are found in their folder.
pub fn sweep(runs: &[PathBuf]) {
    let (mut long, mut large) = (0, 0);
    for r in runs.iter().rev() {
        if long < KEPT_S { long += std::fs::read_to_string(r.join(FILE)).map_or(0, |t| length(&t)); } else { let _ = std::fs::remove_dir_all(r); continue; }
        for p in pictures(r).into_iter().rev() {
            large += p.metadata().map_or(0, |m| m.len());
            if large > PICTURES { let _ = std::fs::remove_file(p); }
        }
    }
}
/// The pictures of a run, the oldest first.
pub fn pictures(run: &Path) -> Vec<PathBuf> {
    let mut all: Vec<((u64, u64), PathBuf)> = std::fs::read_dir(run).into_iter().flatten().flatten().filter_map(|f| {
        let n = f.file_name();
        let n = n.to_str()?;
        let stem = n.strip_prefix(NEAR).or(n.strip_prefix(LOST))?.strip_suffix(".jpg")?;
        let (second, serial) = stem.split_once('-').map_or((stem, "0"), |(s, n)| (s, n));
        Some(((second.parse().ok()?, serial.parse().ok()?), f.path()))
    }).collect();
    all.sort();
    all.into_iter().map(|p| p.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Picture, Rect};
    use std::sync::Arc;

    fn at(chart: &str, x: f64) -> String { format!(r#"{{"chart":"{chart}","floor":"","or":["roof"],"x":{x},"y":-88.04,"turn":31.4,"sure":0.93}}"#) }

    #[test]
    fn every_second_has_its_place_or_a_reason() {
        let mut t = Trail::default();
        t.game("city", "1.2");
        t.places("ab");
        let mut now = 1_000_000;
        let mut next = |t: &mut Trail, is: Is| { assert!(t.due(now + 1000) && !t.due(now)); now += 1000; t.look(now, is).join("; ") };
        t.second = 1000;
        assert_eq!(next(&mut t, Is::Not("gone")), "", "nobody has played yet");
        assert_eq!(next(&mut t, Is::Not("menu")), "");
        assert_eq!(next(&mut t, Is::Here(&at("surface", 412.52))), "game city 1.2; places ab; on surface roof; 412.5 -88.0 31 93");
        assert_eq!(next(&mut t, Is::Here(&at("surface", 412.52))), "", "he stands");
        assert_eq!(next(&mut t, Is::Here(&at("surface", 418.0))), "418.0 -88.0 31 93");
        assert_eq!(next(&mut t, Is::Not("map")), "gap map");
        assert_eq!((next(&mut t, Is::Not("map")), next(&mut t, Is::Not("menu"))), ("".into(), "gap menu".into()));
        assert_eq!(next(&mut t, Is::Here(&at("surface", 418.0))), "418.0 -88.0 31 93", "in the same place, but that has to be said");
        next(&mut t, Is::Not("map"));
        assert_eq!(next(&mut t, Is::Here(&at("surface", 900.0))), "travel; 900.0 -88.0 31 93");
        assert_eq!(next(&mut t, Is::Here(&at("b1", 901.0))), "chart; on b1 roof; 901.0 -88.0 31 93");
        assert_eq!(next(&mut t, Is::Here(&at("surface", 0.0))), "travel; on surface roof; 0.0 -88.0 31 93");
        assert_eq!(next(&mut t, Is::Not("lost")), "gap lost");
        let since = t.lost();
        for _ in 0..19 { assert_eq!(next(&mut t, Is::Not("lost")), ""); }
        assert!(since.is_some() && t.lost() == since);
        assert_eq!(next(&mut t, Is::Here(&at("surface", 800.0))), "800.0 -88.0 31 93", "he may have driven there");
        assert_eq!(t.lost(), None);
        t.game("city", "1.3");
        assert_eq!(next(&mut t, Is::Not("away")), "game city 1.3; gap away");
    }

    #[test]
    fn a_picture_only_of_what_he_took() {
        let f = std::env::temp_dir().join(format!("buoy-route-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        let shot = |c: u8| { let at = Rect { x: 0, y: 0, w: 1200, h: 600 }; Shot { of: Arc::new(Picture { at, px: [c, c, c, 0].repeat(1200 * 600) }), at } };
        let mut r = Route::new(f.join("a"), 5000, 0);
        r.scene(5500, &shot(1));
        r.visit(6000, "S1", "near");
        assert!(!f.join("a").exists(), "nothing on the disk that quickly");
        r.scene(7000, &shot(1));
        r.visit(8000, "S1", "left");
        r.visit(9000, "S 7", "near");
        for i in 0..6 { r.scene(10_000 + i * 2000, &shot(40 * i as u8)); }
        r.visit(20_900, "S 7", "taken");
        r.visit(21_000, "S9", "taken");
        r.stray(22_000, &shot(9));
        r.write();
        let t = std::fs::read_to_string(f.join("a").join(FILE)).unwrap();
        assert_eq!(t.lines().skip(3).collect::<Vec<_>>(), ["1 visit near - S1", "3 visit left - S1", "4 visit near - S 7".replace("S 7", "S_7").as_str(), "15 visit taken near-13.jpg S_7", "16 visit taken - S9", "17 lost lost-17.jpg"]);
        let i = Image::decode(&std::fs::read(f.join("a/near-13.jpg")).unwrap()).unwrap();
        assert!((i.w, i.h) == (960, 480) && i.rgba[0].abs_diff(160) < 3, "the one before the last, for that may show it taken: {}", i.rgba[0]);
        // More than are kept.
        for i in 0..PLACES as u64 + 3 { r.visit(100_000 + i * 9000, "p", "near"); r.scene(101_000 + i * 9000, &shot(9)); r.visit(105_000 + i * 9000, "p", "missed"); }
        assert_eq!(pictures(&f.join("a")).iter().filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(NEAR)).count(), PLACES);
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn pictures_in_the_same_second_get_different_names() {
        let f = std::env::temp_dir().join(format!("buoy-route-same-second-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        let at = Rect { x: 0, y: 0, w: 32, h: 16 };
        let shot = Shot { of: Arc::new(Picture { at, px: [20, 20, 20, 0].repeat(32 * 16) }), at };
        let mut r = Route::new(f.join("a"), 5000, 0);
        r.visit(6000, "one", "near");
        r.scene(7000, &shot);
        r.visit(8000, "one", "taken");
        r.visit(8000, "two", "near");
        r.scene(7500, &shot);
        r.visit(8000, "two", "taken");
        r.write();
        let names: Vec<_> = pictures(&f.join("a")).into_iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
        assert_eq!(names, ["near-2.jpg", "near-2-1.jpg"]);
        std::fs::remove_dir_all(f).unwrap();
    }

    #[test]
    fn whole_runs_go_and_the_oldest_first() {
        assert_eq!(length("buoy route 1\nbegun 1 2\n3 gap lost\n10 1 2 3 4\n20 gap away\n100 1 2 3 4\n105 gap menu\n110 gap gone\n"), 17 + 10);
        let f = std::env::temp_dir().join(format!("buoy-routes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        let runs: Vec<PathBuf> = (0..5).map(|i| f.join(i.to_string())).collect();
        for r in &runs { std::fs::create_dir_all(r).unwrap(); std::fs::write(r.join(FILE), format!("0 1 2 3 4\n{} 1 2 3 4\n", KEPT_S / 2)).unwrap(); std::fs::write(r.join("near-10.jpg"), vec![0; (PICTURES / 2) as usize + 1]).unwrap(); std::fs::write(r.join("lost-9.jpg"), b"x").unwrap(); }
        sweep(&runs);
        assert_eq!(runs.iter().map(|r| (r.exists(), pictures(r).len())).collect::<Vec<_>>(), [(false, 0), (false, 0), (false, 0), (true, 0), (true, 2)]);
        std::fs::remove_dir_all(f).unwrap();
    }
}

