//! The plugin for 《白银之城》 on a recording of the real game and against a reference made another way. Both, and the map as it is
//! fetched, stay on the owner's PC; without them there is nothing to test here.
mod bench;
use bench::*;
use buoy::contract::{Corner, Point};
use buoy::host::{Host, Source};
use buoy::hub::{Game, Options};
use buoy::picture::{Picture, Rect};
use buoy::recording::Recording;
use buoy::words::For;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Top left in metres and metres for a sheet pixel, as measured in the game; and the name of the same map in the reference.
const CHARTS: [(&str, f64, f64, f64, &str); 8] = [
    ("surface", 0.0, 0.0, 0.390_625, "city"), ("church-north-b1", 1757.47, 61.35, 0.2, "floor_11801"), ("church-south-b1", 1513.07, 843.35, 0.2, "floor_11701"), ("meadow-b1", 818.68, 192.45, 0.2, "floor_11901"),
    ("tower-b1", 759.07, 765.65, 0.2, "floor_11601"), ("tower-b2", 759.07, 765.65, 0.2, "floor_11602"), ("tower-b3", 759.07, 765.65, 0.2, "floor_11603"), ("tower-b4", 759.07, 765.65, 0.2, "floor_11604"),
];

/// The recording's folder and the plugin's, built.
fn there() -> Option<(PathBuf, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (game, plugin) = (root.join("local/framecheck/20261223-233316"), root.join("plugins/silver"));
    if !game.join("reference.csv").exists() || !map().exists() { println!("no recording or no map on this PC"); return None; }
    buoy::make::build(&plugin).unwrap();
    Some((game, plugin))
}
fn map() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../local/silver/data-1.0.3/map/map") }
/// With the map already fetched.
fn host(source: impl Source + 'static, plugin: &Path, state: &Folder) -> Host {
    for f in std::fs::read_dir(map()).unwrap().flatten() { state.put(&format!("silver/data/map/map/{}", f.file_name().to_string_lossy()), &std::fs::read(f.path()).unwrap()); }
    let options = Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::new(), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
    let mut h = Host::new(options, Box::new(source), Box::new(Web::default()), Some(BEGIN)).unwrap();
    h.add(plugin).unwrap();
    h
}
/// The recording is of a minimap that stays north up. Here it turns all the time, as the game's other setting has it turn with the
/// player: so many degrees a second. In the game its signs stay upright, here they turn too.
const TURNING: f64 = 70.0;
struct Turning { of: Recording, by: f64 }
impl Source for Turning {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) { self.of.game(now) }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let mut all = self.of.take(now, parts)?;
        // What turns around the player's arrow, up to there.
        let (x, y, far) = (253.74, 190.48, 129.5);
        let (sin, cos) = ((now - BEGIN) as f64 / 1000.0 * self.by).to_radians().sin_cos();
        if self.by == 0.0 || !parts.iter().any(|r| r.x < 384 && r.y < 321) { return Some(all) }
        let from = self.of.take(now, &[Rect { x: 123, y: 59, w: 262, h: 263 }])?.remove(0);
        for p in &mut all {
            for i in 0..p.at.w as usize * p.at.h as usize {
                let (dx, dy) = ((p.at.x + (i % p.at.w as usize) as i32) as f64 + 0.5 - x, (p.at.y + (i / p.at.w as usize) as i32) as f64 + 0.5 - y);
                if dx.hypot(dy) >= far { continue }
                let (u, v) = (x + dx * cos - dy * sin - 123.5, y + dx * sin + dy * cos - 59.5);
                let (a, b) = (u.floor(), v.floor());
                let at = |c: usize, dx: usize, dy: usize| from.px[((b as usize + dy) * 262 + a as usize + dx) * 4 + c] as f64;
                for c in 0..3 { p.px[i * 4 + c] = ((at(c, 0, 0) * (1.0 - u + a) + at(c, 1, 0) * (u - a)) * (1.0 - v + b) + (at(c, 0, 1) * (1.0 - u + a) + at(c, 1, 1) * (u - a)) * (v - b)).round() as u8; }
            }
        }
        Some(all)
    }
}
fn part(v: &mut [f64], q: f64) -> f64 { v.sort_by(f64::total_cmp); v[((v.len() - 1) as f64 * q) as usize] }

/// Every position told, against the picture it was read from.
#[test]
fn positions() { positions_told(0.0) }
#[test]
fn positions_while_the_minimap_turns() { positions_told(TURNING) }
fn positions_told(by: f64) {
    let Some((game, plugin)) = there() else { return };
    let table = |f: &str| -> (Vec<String>, Vec<Vec<String>>) {
        let t = std::fs::read_to_string(game.join(f)).unwrap();
        let mut l = t.lines().map(|l| l.split(',').map(String::from).collect::<Vec<_>>());
        (l.next().unwrap(), l.collect())
    };
    let ((_, index), (names, reference)) = (table("recording/index.csv"), table("reference.csv"));
    let col = |n: &str| names.iter().position(|c| c == n).unwrap();
    let begin: f64 = index[0][0].parse().unwrap();
    // The pictures of the whole screen between them are not in the reference.
    let pictures: Vec<(f64, Option<&Vec<String>>)> = index.iter().map(|l| ((l[0].parse::<f64>().unwrap() - begin) / 1000.0, reference.iter().find(|r| r[0] == l[1]))).collect();
    const PARTS: u64 = 8;
    let long = Recording::open(&game.join("recording")).unwrap().length_ms().div_ceil(PARTS);
    // Second and what was told: a place, or that there is none.
    let told: Vec<(f64, f64, Option<serde_json::Value>)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..PARTS).map(|i| { let (game, plugin) = (&game, &plugin); s.spawn(move || {
            let state = Folder::new("silver");
            let mut h = host(Turning { of: Recording::open(&game.join("recording")).unwrap().from(i * long), by }, plugin, &state);
            let trace: Arc<Mutex<Vec<String>>> = Default::default();
            let t = trace.clone();
            h.hub().trace = Some(Box::new(move |l| t.lock().unwrap().push(l)));
            h.step(long);
            assert!(h.hub().reports.is_empty(), "{}", h.summary());
            let (mut look, mut told) = (0.0, vec![]);
            for l in trace.lock().unwrap().iter() {
                let at = l[..10].trim().parse::<f64>().unwrap() - (BEGIN / 1000 % 100_000) as f64 + (i * long) as f64 / 1000.0;
                if l.contains(" capture.look ") { look = at; }
                if let Some((_, p)) = l.split_once(" facts.publish position@1 ") { told.push((at, look, serde_json::from_str(p).ok())); }
            }
            told.push((((i + 1) * long) as f64 / 1000.0, 0.0, None));
            told
        }) }).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let shown = |r: &Vec<String>| r[col("own_state")] == "shown";
    let (mut off, mut turns) = ([vec![], vec![]], vec![]);
    for (_, look, p) in &told {
        let Some(p) = p else { continue };
        // Of two pictures at nearly the same moment nobody can say which one it was.
        if pictures.iter().any(|q| (q.0 - look).abs() < 0.0101) { continue; }
        let Some(r) = pictures[pictures.partition_point(|q| q.0 <= *look) - 1].1 else { continue };
        let c = CHARTS.iter().find(|c| p["chart"] == c.0).unwrap();
        assert!(shown(r) && c.4 == r[col("own_map")], "{} at {look}: {p}", r[0]);
        let n = |k: &str| r[col(k)].parse::<f64>().unwrap();
        // The reference tells the middle of the disc, the player stands a pixel beside it.
        let per = if c.3 == 0.2 { 0.10708 } else { 0.40105 };
        let (x, y) = ((p["x"].as_f64().unwrap() + per - c.1) / c.3 - 0.5, (p["y"].as_f64().unwrap() - 0.25 * per - c.2) / c.3 - 0.5);
        let away = (x - n("own_x")).hypot(y - n("own_y"));
        off[(c.3 == 0.2) as usize].push(away);
        if let Ok(h) = r[col("heading")].parse::<f64>() { turns.push(((p["turn"].as_f64().unwrap() - h + 540.0).rem_euclid(360.0) - 180.0).abs()); }
    }
    let [city, sewer] = &mut off;
    let seen: Vec<f64> = pictures.iter().filter(|q| q.1.is_some_and(shown)).map(|q| q.0).collect();
    let known = seen.iter().filter(|t| told.iter().rev().find(|p| p.0 <= **t + 0.35).is_some_and(|p| p.2.is_some())).count();
    println!("{} places in the city, off by {:.2} map pixels at half, {:.2} at 99 of 100, {:.2} at most; {} in the sewer, {:.2} and {:.2}", city.len(), part(city, 0.5), part(city, 0.99), part(city, 1.0), sewer.len(), part(sewer, 0.5), part(sewer, 1.0));
    println!("turned otherwise than the old program says: {:.1}° at half, {:.1}° at 95 of 100; {known} of {} moments with a minimap have a place", part(&mut turns, 0.5), part(&mut turns, 0.95), seen.len());
    assert!(city.len() > 300 && part(city, 0.99) < 0.5 && part(city, 1.0) < if by == 0.0 { 0.5 } else { 1.2 } && sewer.len() > 10 && part(sewer, 1.0) < 0.6);
    assert!(part(&mut turns, 0.5) < 3.0 && known * 100 >= seen.len() * 96);
}

/// Something lies over the map in the minimap, not over its arrow and rim, between these moments of the recording: something in colours on
/// most of it, or the grey plan of a building, which takes the place of all of the map. All the time the wings of the north can be hidden too, as on a small screen.
struct Covered { of: Recording, from: u64, to: u64, grey: bool, wingless: bool }
impl Source for Covered {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) { self.of.game(now) }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let mut all = self.of.take(now, parts)?;
        let covered = (self.from..self.to).contains(&(now - BEGIN));
        for p in &mut all {
            for i in 0..p.at.w as usize * p.at.h as usize {
                let (x, y) = (p.at.x + (i % p.at.w as usize) as i32, p.at.y + (i / p.at.w as usize) as i32);
                // Beside the ring around the letter, on both sides.
                let (a, b) = ((x as f64 - 254.8).abs(), y as f64 - 83.5);
                if self.wingless && a.hypot(b) > 14.5 && a < 24.0 && b.abs() < 9.0 { let v = 40 + ((x * 7 + y * 13) % 5 * 30) as u8; p.px[i * 4..i * 4 + 3].fill(v); }
                let (dx, dy) = (x as f64 - 253.7, y as f64 - 190.5);
                // The four letters on the rim reach into the map.
                let letter = (dx.abs().max(dy.abs()) - 107.0).hypot(dx.abs().min(dy.abs())) < 17.0;
                if covered && !letter && (if self.grey { 22.0..100.0 } else { 34.0..88.0 }).contains(&dx.hypot(dy)) { let v = 60 + ((x as u64 / 12 * 7 + y as u64 / 12 * 13 + now / 100 * 5) % 11 * 12) as u8; p.px[i * 4..i * 4 + 3].copy_from_slice(&if self.grey { [v, v, v] } else { [v / 2, v, v] }); }
            }
        }
        Some(all)
    }
}
/// So long with that source, and what the plugin did: milliseconds and line.
fn traced(source: impl Source + 'static, plugin: &Path, long: u64) -> Vec<(u64, String)> {
    let state = Folder::new("silver");
    let h = host(source, plugin, &state);
    trace(h, long)
}
fn trace(mut h: Host, long: u64) -> Vec<(u64, String)> {
    let trace: Arc<Mutex<Vec<String>>> = Default::default();
    let t = trace.clone();
    h.hub().trace = Some(Box::new(move |l| t.lock().unwrap().push(l)));
    h.step(long);
    let all = trace.lock().unwrap();
    all.iter().map(|l| ((l[..10].trim().parse::<f64>().unwrap() * 1000.0) as u64 - BEGIN % 100_000_000, l.clone())).collect()
}
/// He is found again as soon as he can be seen, and a phone, which needs seconds to look everywhere, does not do so for a short while.
/// In a building, whose plan is grey, the city is not searched at all.
#[test]
fn something_over_the_minimap() {
    let Some((game, plugin)) = there() else { return };
    std::thread::scope(|s| for (long, grey) in [(500, false), (1500, false), (5000, false), (5000, true)] { let (game, plugin) = (&game, &plugin); s.spawn(move || {
        let of = Recording::open(&game.join("recording")).unwrap().from(116_000);
        let trace: Vec<_> = traced(Covered { of, from: 5000, to: 5000 + long, grey, wingless: false }, plugin, 5000 + long + 2000).into_iter().filter(|l| l.0 >= 5000).collect();
        let everywhere = long > 2000;
        let again = trace.iter().find(|l| l.1.contains("found again")).unwrap_or_else(|| panic!("covered for {long} ms, never found again; it logged {:?}", trace.iter().filter(|l| l.1.contains(" log ") || l.1.contains("position@1 taken")).collect::<Vec<_>>()));
        println!("covered for {long} ms, grey {grey}: {:?}", again);
        assert!(again.0 <= 5000 + long + if everywhere { 1000 } else { 400 }, "covered for {long} ms, found again at {}", again.0);
        assert_eq!(trace.iter().any(|l| l.1.contains("near 0 within 0")), everywhere);
        // The first pictures may be from just before.
        if grey { assert!(!trace.iter().any(|l| (5300..5000 + long).contains(&l.0) && l.1.contains("atlas.locate city")), "{trace:?}"); }
        assert_eq!(trace.iter().any(|l| l.1.contains("position@1 taken back")), long > 600);
    }); });
}
/// The recording, whose minimap shows the plan of a building between these moments: as large as those of the sewers, and drawn from where the
/// player stands in the city. From `other` on it is another floor.
struct Building { of: Recording, way: Vec<(u64, f64, f64)>, from: u64, to: u64, other: u64 }
fn at(way: &[(u64, f64, f64)], t: u64) -> (f64, f64) {
    let i = way.partition_point(|w| w.0 <= t).clamp(1, way.len() - 1);
    let (a, b) = (way[i - 1], way[i]);
    let part = (t.saturating_sub(a.0) as f64 / (b.0 - a.0).max(1) as f64).min(1.0);
    (a.1 + (b.1 - a.1) * part, a.2 + (b.2 - a.2) * part)
}
impl Source for Building {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) { self.of.game(now) }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let (mut all, t) = (self.of.take(now, parts)?, now - BEGIN);
        if !(self.from..self.to).contains(&t) { return Some(all) }
        let (x, y) = at(&self.way, t);
        let floor = if t < self.other { 0.0 } else { 500.0 };
        for p in &mut all {
            for i in 0..p.at.w as usize * p.at.h as usize {
                let (dx, dy) = ((p.at.x + (i % p.at.w as usize) as i32) as f64 - 253.7, (p.at.y + (i / p.at.w as usize) as i32) as f64 - 190.5);
                let letter = (dx.abs().max(dy.abs()) - 107.0).hypot(dx.abs().min(dy.abs())) < 17.0;
                if letter || !(22.0..100.0).contains(&dx.hypot(dy)) { continue }
                let (a, b) = (x + dx * 0.10708 + floor, y + dy * 0.10708 + floor);
                let one = |a: f64, b: f64| ((a.floor() * 12.9898 + b.floor() * 78.233).sin() * 43758.5453).rem_euclid(1.0);
                let wall = a.rem_euclid(6.3) < 0.5 && one(a / 6.3, b / 1.9) < 0.8 || b.rem_euclid(4.7) < 0.5 && one(a / 2.3, b / 4.7) < 0.8;
                let v = if wall { 190 } else if one(a / 1.7, b / 1.3) > 0.85 { 120 } else { 75 };
                p.px[i * 4..i * 4 + 3].fill(v);
            }
        }
        Some(all)
    }
}
/// No sheet has the plan of a building, but the way on is told by how the plan moves, and it ends when that cannot be said any more.
/// The plans of the sewers have not come yet: in the city he is found all the same, also after he was looked for everywhere, and nobody is told to be in a sewer.
#[test]
fn without_the_floors() {
    let Some((game, plugin)) = there() else { return };
    let state = Folder::new("silver-bare");
    for f in ["data.js", "indoor-data.js", "surface-routes.js", "city.webp"] { state.put(&format!("silver/data/map/map/{f}"), &std::fs::read(map().join(f)).unwrap()); }
    let of = Recording::open(&game.join("recording")).unwrap().from(116_000);
    let options = Options { who: For::Developer, state: state.0.clone(), every_ms: 100, agreed: BTreeSet::new(), ours: true, chosen: BTreeMap::new(), game: None, phone: false };
    let mut h = Host::new(options, Box::new(Covered { of, from: 5000, to: 10_000, grey: false, wingless: false }), Box::new(Web::default()), Some(BEGIN)).unwrap();
    h.add(&plugin).unwrap();
    let all = trace(h, 12_000);
    assert!(all.iter().any(|l| l.0 > 10_000 && l.1.contains("found again")), "{all:?}");
    assert!(!all.iter().any(|l| l.1.contains("atlas.locate sewers") || l.1.contains("stopped:")));
}

#[test]
fn through_a_building() {
    let Some((game, plugin)) = there() else { return };
    let open = || Recording::open(&game.join("recording")).unwrap().from(116_000);
    let places = |trace: &[(u64, String)]| -> Vec<(u64, Option<serde_json::Value>)> { trace.iter().filter_map(|l| Some((l.0, serde_json::from_str(l.1.split_once("facts.publish position@1 ")?.1).ok()))).collect() };
    let way: Vec<_> = places(&traced(Covered { of: open(), from: 0, to: 0, grey: false, wingless: false }, &plugin, 14_000)).into_iter().filter_map(|(t, p)| { let p = p?; Some((t, p["x"].as_f64()?, p["y"].as_f64()?)) }).collect();
    let (from, to) = (4000, 12_000);
    std::thread::scope(|s| for other in [u64::MAX, 8000] { let (open, places, way, plugin) = (&open, &places, &way, &plugin); s.spawn(move || {
        let trace = traced(Building { of: open(), way: way.clone(), from, to, other }, plugin, 14_000);
        let (all, end) = (places(&trace), to.min(other));
        for l in trace.iter().filter(|l| l.1.contains(" log ")) { println!("{:.1} s: {}", l.0 as f64 / 1000.0, l.1.trim()); }
        let off = |t: u64, p: &serde_json::Value| { let (x, y) = at(way, t); (p["x"].as_f64().unwrap() - x).hypot(p["y"].as_f64().unwrap() - y) };
        let inside: Vec<f64> = all.iter().filter(|p| (from + 300..end).contains(&p.0)).map(|p| off(p.0, p.1.as_ref().unwrap_or_else(|| panic!("lost at {} ms", p.0)))).collect();
        println!("{} places in {:.0} s and {:.0} m, off by {:.1} m at most", inside.len(), (end - from) as f64 / 1000.0, way.windows(2).filter(|w| (from..end).contains(&w[0].0)).map(|w| (w[1].1 - w[0].1).hypot(w[1].2 - w[0].2)).sum::<f64>(), inside.iter().fold(0.0, |a, b| b.max(a)));
        assert!(inside.len() > (end - from) as usize / 200 && inside.iter().all(|o| *o < 3.0), "{inside:.1?}");
        if other < to {
            assert!(all.iter().any(|p| (other..other + 1000).contains(&p.0) && p.1.is_none()));
            assert!(!all.iter().any(|p| (other + 1000..to).contains(&p.0) && p.1.is_some()));
        }
        // Outside he is found as before.
        let again = all.iter().find(|p| p.0 >= to && p.1.as_ref().is_some_and(|v| off(p.0, v) < 1.0)).unwrap();
        println!("outside again after {} ms", again.0 - to);
        assert!(again.0 < to + if other < to { 1500 } else { 500 });
    }); });
}
/// Where the wings of the north cannot be made out, only that letter is taken for it which is where the north always was.
#[test]
fn a_north_without_wings() {
    let Some((game, plugin)) = there() else { return };
    let of = Recording::open(&game.join("recording")).unwrap().from(116_000);
    let trace = traced(Covered { of, from: 0, to: 0, grey: false, wingless: true }, &plugin, 10_000);
    let places = trace.iter().filter(|l| l.1.contains("facts.publish position@1 {")).count();
    let turns: Vec<usize> = trace.iter().filter(|l| l.1.contains("atlas.locate")).map(|l| l.1.split_once("turns [").unwrap_or_else(|| panic!("{}", l.1)).1.split(']').next().unwrap().split(',').count()).collect();
    println!("{places} places; directions tried {turns:?}");
    let first = turns.iter().position(|n| *n == 1).expect("never sure of the north");
    assert!(places > 30 && (20..=25).contains(&first) && turns[..first].iter().all(|n| *n == 4) && turns[first..].iter().all(|n| *n == 1), "{turns:?}");
}

/// The open map, standing still, then moved by hand.
#[test]
fn the_open_map() {
    let Some((game, plugin)) = there() else { return };
    let size = (2560, 1440);
    let mut r = Recording::open(&game.join("recording")).unwrap();
    r.game(BEGIN);
    let px = r.take(BEGIN + 100, &[Rect { x: 0, y: 0, w: size.0, h: size.1 }]).unwrap().remove(0).px;
    let moved = Arc::new(Mutex::new((0i32, 0i32)));
    let m = moved.clone();
    // Only the map moves, not the game's panels at the edges.
    let screen = Screen::new(size, Box::new(move |x, y| {
        let (dx, dy) = *m.lock().unwrap();
        let inside = (128..2368).contains(&x) && (144..1296).contains(&y);
        let (x, y) = if inside { ((x as i32 + dx).rem_euclid(size.0 as i32), (y as i32 + dy).rem_euclid(size.1 as i32)) } else { (x as i32, y as i32) };
        let p = &px[(y as usize * size.0 as usize + x as usize) * 4..][..3];
        [p[2], p[1], p[0]]
    }));
    let state = Folder::new("silver-map");
    let mut h = host(screen, &plugin, &state);
    let view = |h: &Host| h.hub().scene().views.first().map(|v| {
        let on = v.2.on;
        assert_eq!(on.origin, Corner::Top);
        // The chart's point in the middle of the screen; the area begins at the middle of its upper edge.
        let to = |half: f64, start: f32, long: f32| (half - (start + long / 2.0) as f64) * v.2.scale;
        (v.2.chart.clone(), Point { x: v.2.origin.x + to(0.0, on.x, on.w), y: v.2.origin.y + to(0.5, on.y, on.h) }, v.2.scale)
    });
    h.step(1200);
    let (chart, at, scale) = view(&h).expect("the map is found");
    assert_eq!(chart, "surface");
    // The player's sign on it, against where the minimap put him a second later.
    let there = |x: f64, y: f64| (at.x + (x - 1280.0) / 1440.0 * scale, at.y + (y - 720.0) / 1440.0 * scale);
    let (x, y) = there(1330.0, 564.0);
    println!("a screen pixel is {:.4} m; he is at {x:.1}, {y:.1}", scale / 1440.0);
    assert!((x - 1808.4).hypot(y - 290.9) < 2.0, "{x} {y}");
    *moved.lock().unwrap() = (60, -45);
    h.step(200);
    assert!(view(&h).is_none(), "drawings would stand in the wrong place");
    h.step(800);
    let (_, new, _) = view(&h).expect("the map is found again");
    let by = ((new.x - at.x) / scale * 1440.0, (new.y - at.y) / scale * 1440.0);
    assert!((by.0 - 60.0).hypot(by.1 + 45.0) < 0.5, "{by:?}");
    println!("{}", h.summary());
}

const LEFT: [&str; 5] = ["CL0403", "FC0408", "LP0406", "PG0403", "SS0401"];
const TAKEN: [&str; 2] = ["BC0408", "CL0402"];
/// The collecting plugin beside it, in which these have been marked as collected before it began.
fn collecting(h: &mut Host, got: &[&str]) -> Folder {
    let collect = plugin("collect");
    h.add(&collect.0).unwrap();
    h.step(200);
    h.hub().page("collect", "import", &serde_json::json!({ "collectedIds": got }).to_string()).unwrap();
    h.step(200);
    h.remove("collect");
    h.add(&collect.0).unwrap();
    collect
}

/// What the game's own signs on the minimap say, over the whole recording. Which ones are there was looked up by eye.
#[test]
fn what_is_still_to_be_collected() {
    let Some((game, plugin)) = there() else { return };
    let run = |shown: Option<&str>, by: f64| {
        let state = Folder::new("silver-signs");
        let r = Recording::open(&game.join("recording")).unwrap();
        let long = r.length_ms();
        let mut h = host(Turning { of: r, by }, &plugin, &state);
        if let Some(s) = shown { h.hub().slots.get_mut("silver").unwrap().store.set("shown", Some(s.as_bytes())).unwrap(); }
        // All of them were marked before, rightly or not, one by the number it had on the map until 1.0.2. Those with a sign are put back as he comes by.
        let _collect = collecting(&mut h, &[&LEFT[..], &TAKEN].concat().into_iter().map(|id| if id == "PG0403" { "XPG0403" } else { id }).collect::<Vec<_>>());
        let mut left = std::collections::BTreeSet::new();
        let (mut at, mut taken) = (400, vec![]);
        while at < long {
            h.step(500);
            at += 500;
            let Some(v) = h.hub().facts.get("taken@1").map(|f| serde_json::from_str::<serde_json::Value>(&f.payload).unwrap()) else { continue };
            let of = |k: &str| v[k].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect::<Vec<_>>();
            left.extend(of("left"));
            taken = of("taken");
        }
        assert!(h.hub().reports.is_empty(), "{}", h.summary());
        let record = h.hub().records.all().clone();
        let got: Vec<String> = record["places"].as_object().unwrap().iter().filter(|p| p.1.as_array().unwrap().last().is_some_and(|s| s[0] == "got")).map(|p| p.0.clone()).collect();
        taken.sort();
        (left.into_iter().collect::<Vec<_>>(), taken, got)
    };
    let known = |kinds: &[&str]| serde_json::Value::Object(kinds.iter().map(|k| (k.to_string(), serde_json::json!({ "ids": ["X", "Y"], "near": 40 }))).collect()).to_string();
    let all = known(&["chest_white", "Chest_Medium", "explore_calibrate", "explore_grid", "explore_scene", "explore_LostPackage"]);
    let (first, second, turning) = std::thread::scope(|s| {
        let (a, b, c) = (s.spawn(|| run(None, 0.0)), s.spawn(|| run(Some(&all), 0.0)), s.spawn(|| run(Some(&all), TURNING)));
        (a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
    });
    // Both were marked by the player long before. FC0406 has no sign either, but its puzzle is not solved. CL0402 is a tuning
    // puzzle: that those have signs is known only to who has seen two of them.
    assert_eq!((&first.0[..], &first.1[..]), (&LEFT.map(String::from)[..], &TAKEN.map(String::from)[..1]));
    assert_eq!((&second.0, &second.1[..]), (&first.0, &TAKEN.map(String::from)[..]));
    assert_eq!((&turning.0, &turning.1), (&second.0, &second.1));
    // FC0408 only comes by at the rim, for less than two seconds: that is not enough to put it back.
    for r in [first.2, second.2, turning.2] { assert_eq!(BTreeSet::from_iter(r), BTreeSet::from(["FC0408", TAKEN[0], TAKEN[1]].map(String::from))); }
}

/// What a player's log holds of a moment is enough to find the same place again on another PC.
#[test]
fn a_moment_from_a_log() {
    let Some((game, plugin)) = there() else { return };
    let (state, home) = (Folder::new("silver-log"), Folder::new("silver-log-home"));
    let mut h = host(Recording::open(&game.join("recording")).unwrap().from(60_000), &plugin, &state);
    let j = buoy::journal::Journal::begin(&home.0, &home.0).unwrap();
    h.log(j.clone());
    h.step(60_000);
    h.hub().noted();
    h.step(300);
    let was: serde_json::Value = serde_json::from_str(&h.hub().facts["position@1"].payload).unwrap();
    drop(h);
    j.flush();
    let one = std::fs::read_dir(j.folder().unwrap()).unwrap().flatten().map(|f| f.path()).find(|p| p.to_string_lossy().ends_with("-noted")).unwrap();
    let size: u64 = std::fs::read_dir(&one).unwrap().flatten().map(|f| f.metadata().unwrap().len()).sum();
    let count = std::fs::read_dir(&one).unwrap().count() - 2;
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_buoy-dev")).arg("run").arg(&one).arg(&plugin).arg("--play").arg(one.join("play.txt")).arg("--state").arg(&state.0).arg("--trace").output().unwrap();
    let t = String::from_utf8_lossy(&run.stdout);
    let told: Vec<serde_json::Value> = t.lines().filter_map(|l| serde_json::from_str(l.split_once("facts.publish position@1 ")?.1).ok()).collect();
    println!("{count} pictures, {} KB; {} places told again\nwas {was}\nis  {:?}", size / 1024, told.len(), told.last());
    if let Ok(to) = std::env::var("MOMENT") { for f in std::fs::read_dir(&one).unwrap().flatten() { std::fs::copy(f.path(), Path::new(&to).join(f.file_name())).unwrap(); } }
    let last = told.last().unwrap_or_else(|| panic!("{t}\n{}", String::from_utf8_lossy(&run.stderr)));
    let off = |k: &str| (last[k].as_f64().unwrap() - was[k].as_f64().unwrap()).abs();
    assert!(last["chart"] == was["chart"] && off("x") < 3.0 && off("y") < 3.0, "{last}");
    j.end();
}

/// A sign in the real game: the plugin's own words for where he walks and what may be seen of it, on the game's own picture.
#[test]
fn a_mark_keeps_what_was_before_him() {
    let Some((game, plugin)) = there() else { return };
    let state = Folder::new("silver-photo");
    let mut h = host(Recording::open(&game.join("recording")).unwrap().from(116_000), &plugin, &state);
    for _ in 0..100 { h.step(100); }
    h.hub().put_down();
    let id = h.hub().fresh().expect("he stands somewhere").to_string();
    for _ in 0..16 { h.step(100); }
    let b = std::fs::read(state.0.join(format!("me/sets/own/{id}.jpg"))).expect("a picture");
    if let Ok(to) = std::env::var("PICTURE") { std::fs::write(to, &b).unwrap(); }
    let i = buoy::picture::Image::decode(&b).unwrap();
    // 1.1 x 0.62 of the height: the number, the chat and the team are farther out.
    assert!(i.w == 960 && (539..=543).contains(&i.h) && buoy::photos::good(&b), "{}x{}, {} bytes", i.w, i.h, b.len());
    // How another player comes upon it.
    let Ok(to) = std::env::var("DRAWN") else { return };
    let theirs = { let mut hub = h.hub(); let l = hub.maps.marks().remove(0).1; buoy::commons::Mark { id: "aa".into(), chart: l["chart"].as_str().unwrap().into(), x: l["x"].as_f64().unwrap(), y: l["y"].as_f64().unwrap(), kind: "sign.up".into(), words: "从这里爬上去".into(), photo: format!("{id}.jpg"), ..Default::default() } };
    h.hub().map(&serde_json::json!({ "what": "set", "id": "", "of": [["places", id, null]] })).unwrap();
    { let mut hub = h.hub(); hub.light([theirs].iter(), &Default::default()); }
    for _ in 0..5 { h.step(100); }
    let at = buoy::picture::Rect { x: 0, y: 0, w: 2560, h: 1440 };
    let whole = Recording::open(&game.join("recording")).unwrap().from(127_000).take(0, &[at]).unwrap().remove(0);
    let scene = h.hub().scene();
    let p = buoy::draw::paint::Painter::new().unwrap().whole(&scene, &whole).unwrap();
    let rgba: Vec<u8> = p.px.chunks_exact(4).flat_map(|c| [c[2], c[1], c[0], 255]).collect();
    std::fs::write(to, buoy::jpeg::write(&buoy::picture::Image { w: 2560, h: 1440, rgba }, 85)).unwrap();
}
