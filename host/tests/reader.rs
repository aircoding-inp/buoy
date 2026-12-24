//! The example "reader" on a made-up game: a round minimap that turns with the player, over a city and a sewer.
mod bench;
use bench::*;
use buoy::hub::Game;
use buoy::words::For;
use std::sync::{Arc, Mutex};

const PX: f64 = 2.0; // sheet pixels for a metre
const MAP: (usize, f64, f64) = (2048, -512.0, -512.0); // side in pixels, and the metres of its top left corner
const BELOW: (usize, f64, f64) = (512, 40.0, -120.0);
const DISC: (f64, f64, f64) = (150.0, 150.0, 100.0); // middle and radius of the minimap, for a picture 1080 high
const SHOWS: f64 = 60.0; // metres from its middle to its rim
const ICON: (u32, u32) = (1820, 40);

fn noise(x: f64, y: f64, size: f64, seed: u64) -> f64 {
    let (x, y) = (x / size, y / size);
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - i), s(y - j));
    let g = |a: f64, b: f64| mix((i + a) as i64, (j + b) as i64, seed);
    (g(0.0, 0.0) * (1.0 - u) + g(1.0, 0.0) * u) * (1.0 - v) + (g(0.0, 1.0) * (1.0 - u) + g(1.0, 1.0) * u) * v
}
/// Streets, blocks and parks for the city; pipes and basins for below.
fn sheet(side: usize, below: bool) -> Vec<u8> {
    let at = |x: f64, y: f64| {
        let (bx, by) = (x + 40.0 * noise(x, y, 160.0, 5), y + 40.0 * noise(x, y, 160.0, 6));
        let v = if below {
            let pipe = ((bx / 34.0).sin().abs() < 0.22) as u8 as f64 * 110.0 + ((by / 27.0).sin().abs() < 0.2) as u8 as f64 * 80.0;
            30.0 + pipe + 70.0 * noise(x, y, 48.0, 21) + 25.0 * noise(x, y, 9.0, 22)
        } else {
            let street = bx.rem_euclid(46.0) < 8.0 || by.rem_euclid(38.0) < 7.0;
            let block = 60.0 + 130.0 * mix((bx / 46.0).floor() as i64, (by / 38.0).floor() as i64, 9);
            (if street { 205.0 } else { block }) * (0.7 + 0.3 * noise(x, y, 90.0, 11)) + 24.0 * noise(x, y, 7.0, 12)
        };
        v.clamp(0.0, 255.0) as u8
    };
    (0..side * side).map(|i| at((i % side) as f64, (i / side) as f64)).collect()
}
fn icon(x: u32, y: u32) -> u8 { let (a, b) = (x as f32 - 31.5, y as f32 - 31.5); let r = a.hypot(b); if r > 30.0 { 35 } else if r > 24.0 || (a.abs() < 4.0 && b < 6.0) || (b.abs() < 4.0 && a > 0.0) { 235 } else { 90 } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Over { Nothing, Message, Menu, Dark }
#[derive(Clone, Copy)]
struct Now { x: f64, y: f64, turn: f64, below: bool, over: Over }

fn pixel(n: &Now, city: &[u8], low: &[u8], x: u32, y: u32) -> [u8; 3] {
    let grain = (mix(x as i64, y as i64, 77) * 6.0) as u8;
    if n.over == Over::Menu { let v = 40 + ((x / 60 + y / 40) % 2) as u8 * 20; return [v, v, v + 10]; }
    if (ICON.0..ICON.0 + 64).contains(&x) && (ICON.1..ICON.1 + 64).contains(&y) { return [icon(x - ICON.0, y - ICON.1); 3]; }
    if n.over == Over::Message && (30..460).contains(&x) && (30..280).contains(&y) { return [if y % 40 < 14 && x > 60 && x < 420 { 225 } else { 52 }; 3]; }
    let (dx, dy) = (x as f64 + 0.5 - DISC.0, y as f64 + 0.5 - DISC.1);
    let r = dx.hypot(dy);
    if r < DISC.2 {
        if n.over == Over::Dark { return [8; 3]; }
        if r < 7.0 && dy < 7.0 - dx.abs() { return [250, 250, 240]; } // the player's own sign
        let (s, c) = n.turn.to_radians().sin_cos();
        let k = SHOWS * PX / DISC.2;
        let ((side, left, top), px) = if n.below { (BELOW, low) } else { (MAP, city) };
        let (sx, sy) = ((n.x - left) * PX + k * (dx * c - dy * s) - 0.5, (n.y - top) * PX + k * (dx * s + dy * c) - 0.5);
        let g = |i: f64, j: f64| if i < 0.0 || j < 0.0 || i >= side as f64 || j >= side as f64 { 20.0 } else { px[j as usize * side + i as usize] as f64 };
        let (i, j) = (sx.floor(), sy.floor());
        let (u, v) = (sx - i, sy - j);
        let m = ((g(i, j) * (1.0 - u) + g(i + 1.0, j) * u) * (1.0 - v) + (g(i, j + 1.0) * (1.0 - u) + g(i + 1.0, j + 1.0) * u) * v) * 0.78 + 26.0;
        return [(m * 0.92) as u8 + grain, m as u8 + grain, (m * 0.85) as u8 + 12 + grain];
    }
    if r < DISC.2 + 5.0 { return [190, 170, 110]; }
    // the city itself, going by while the player walks
    let v = (noise(x as f64 + n.x * 30.0 + n.turn * 20.0, y as f64 + n.y * 9.0, 70.0, 31) * 170.0) as u8 + 30;
    [v, v, v + 15]
}

struct Walk { b: Bench, now: Arc<Mutex<Now>>, past: Vec<Now>, last: u64, errors: Vec<f64>, turns: Vec<f64>, wrong_chart: u32, missing: u32, samples: u32, views: Vec<String>, _folders: [Folder; 2] }

impl Walk {
    fn new() -> Walk {
        let (city, low) = (sheet(MAP.0, false), sheet(BELOW.0, true));
        let folder = plugin("reader");
        folder.put("map.png", &png(MAP.0 as u32, MAP.0 as u32, &city));
        folder.put("below.png", &png(BELOW.0 as u32, BELOW.0 as u32, &low));
        folder.put("looks/hud.png", &png(64, 64, &(0..64 * 64).map(|i| icon(i % 64, i / 64)).collect::<Vec<_>>()));
        let now = Arc::new(Mutex::new(Now { x: 90.0, y: 30.0, turn: 20.0, below: false, over: Over::Nothing }));
        let n = now.clone();
        let state = Folder::new("state-reader");
        let mut b = Bench::new(&state, Screen::new((1920, 1080), Box::new(move |x, y| pixel(&n.lock().unwrap(), &city, &low, x, y))), For::Developer, Some(BEGIN));
        b.host.add(&folder.0).unwrap();
        Walk { b, now, past: vec![], last: 0, errors: vec![], turns: vec![], wrong_chart: 0, missing: 0, samples: 0, views: vec![], _folders: [folder, state] }
    }
    fn go(&mut self, ms: u64, speed: f64, bend: f64) {
        for k in 0..ms / 20 {
            let n = { let mut n = self.now.lock().unwrap();
                n.turn += bend * 0.02 * (1.0 + (self.b.now() as f64 / 1300.0).sin());
                let (s, c) = n.turn.to_radians().sin_cos();
                n.x += s * speed * 0.02; n.y -= c * speed * 0.02; *n };
            self.past.push(n);
            self.b.host.step(20);
            self.judge(n, speed > 0.0 && k > 0);
        }
    }
    /// Every new position against where the player was in the last 0.4 s.
    fn judge(&mut self, n: Now, walking: bool) {
        let at = self.b.host.hub().facts.get("position@1").map_or(0, |f| f.at);
        if at != self.last && let Some(p) = self.b.read("position@1") {
            let g = |k: &str| p[k].as_f64().unwrap();
            let q = self.past.iter().rev().take(20).map(|q| ((q.x - g("x")).hypot(q.y - g("y")) * PX, off(q.turn, g("turn")), q.below)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            if p["chart"] != if q.2 { "sewer" } else { "surface" } { self.wrong_chart += 1; } else { self.errors.push(q.0); self.turns.push(q.1); }
        }
        self.last = at;
        if !walking || n.over != Over::Nothing || self.b.now() % 500 >= 20 { return; }
        self.samples += 1;
        if self.chart().is_none() { self.missing += 1; }
        let scene = self.b.host.hub().scene();
        let Some((_, _, v)) = scene.views.first() else { return };
        let r = buoy::picture::place(&v.on, (1920, 1080));
        let (beside, size) = ((r.x as f64 + r.w as f64 / 2.0 - DISC.0).hypot(r.y as f64 + r.h as f64 / 2.0 - DISC.1), r.w as f64 / 2.0 / DISC.2);
        let shows = v.scale * r.w as f64 / 1080.0 / 2.0 / size;
        let good = v.round && beside < 8.0 && (size - 1.0).abs() < 0.12 && (shows / SHOWS - 1.0).abs() < 0.08 && (v.origin.x - n.x).hypot(v.origin.y - n.y) * PX < 10.0 && off(n.turn, v.turn as f64) < 12.0;
        self.views.push(if good { String::new() } else { format!("{scene}") });
    }
    fn chart(&self) -> Option<String> { self.b.read("position@1").map(|p| p["chart"].as_str().unwrap().to_string()) }
    fn over(&mut self, o: Over) { self.now.lock().unwrap().over = o; }
    /// Goes on until it holds; how many milliseconds that took.
    fn until(&mut self, most: u64, speed: f64, f: impl Fn(&Walk) -> bool) -> u64 {
        let from = self.b.now();
        while self.b.now() - from < most { self.go(20, speed, 0.0); if f(self) { return self.b.now() - from; } }
        panic!("not within {most} ms; {:?}\n{}", self.chart(), self.b.host.summary());
    }
}
fn off(a: f64, b: f64) -> f64 { ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs() }

#[test]
fn finding_the_player() {
    let mut w = Walk::new();
    println!("found after {} ms", w.until(5000, 0.0, |w| w.chart().is_some()));
    assert_eq!(w.b.host.hub().open.iter().collect::<Vec<_>>(), ["silver:walking"]);
    w.go(1000, 0.0, 0.0);
    let still = { let (from, n) = (w.b.now(), w.b.calls("reader", "")); w.go(6000, 0.0, 0.0); (w.b.calls("reader", "") - n) as f64 * 1000.0 / (w.b.now() - from) as f64 };
    assert!(still <= 2.0, "{still} calls a second while standing still");
    let busy = { let (from, n) = (w.b.now(), w.b.calls("reader", "")); w.go(12_000, 6.0, 25.0); w.go(6000, 7.0, -40.0); (w.b.calls("reader", "") - n) as f64 * 1000.0 / (w.b.now() - from) as f64 };
    assert!(busy < 120.0, "{busy} calls a second while walking");

    w.over(Over::Message);
    println!("gone {} ms after a message came", w.until(1500, 6.0, |w| w.chart().is_none()));
    for _ in 0..100 { w.go(20, 6.0, 0.0); assert!(w.chart().is_none() && w.b.host.hub().scene().views.is_empty(), "under a message there is nothing to read"); }
    w.over(Over::Nothing);
    println!("back {} ms after the message", w.until(3000, 6.0, |w| w.chart().is_some()));
    w.go(4000, 6.0, 10.0);

    w.over(Over::Dark);
    w.go(400, 0.0, 0.0);
    { let mut n = w.now.lock().unwrap(); (n.below, n.x, n.y, n.over) = (true, 160.0, 10.0, Over::Nothing); }
    println!("on the other sheet after {} ms", w.until(4000, 5.0, |w| w.chart().as_deref() == Some("sewer")));
    w.go(9000, 5.0, 30.0);

    w.over(Over::Menu);
    w.until(1500, 0.0, |w| w.chart().is_none());
    w.go(2500, 0.0, 0.0);
    assert!(w.b.host.hub().open.is_empty() && w.b.host.hub().scene().views.is_empty());
    w.over(Over::Nothing);
    println!("back {} ms after the menu", w.until(3000, 5.0, |w| w.chart().as_deref() == Some("sewer")));
    w.go(4000, 5.0, -30.0);
    w.b.screen.game(Game::Covered);
    w.until(1500, 5.0, |w| w.b.host.hub().scene().views.is_empty());
    w.go(1500, 5.0, 0.0);
    w.b.screen.game(Game::Front);
    println!("back {} ms after another window", w.until(3000, 5.0, |w| w.chart().is_some() && !w.b.host.hub().scene().views.is_empty()));
    w.go(1000, 5.0, 0.0);

    let at = |v: &mut Vec<f64>, q: f64| { v.sort_by(f64::total_cmp); v[((v.len() - 1) as f64 * q) as usize] };
    let good = w.errors.iter().filter(|e| **e < 2.0).count();
    println!("{} positions: half below {:.2} map pixels, worst {:.2}; turned wrong by {:.1}° at half, {:.1}° at 95 of 100", w.errors.len(), at(&mut w.errors, 0.5), at(&mut w.errors, 1.0), at(&mut w.turns, 0.5), at(&mut w.turns, 0.95));
    println!("{}", w.b.host.summary());
    assert!(w.errors.len() > 100 && good * 100 >= w.errors.len() * 98, "{good} of {} positions are right", w.errors.len());
    assert!(at(&mut w.turns, 0.95) <= 10.0);
    assert!(w.wrong_chart <= 1, "{} times on the wrong chart", w.wrong_chart);
    assert!(w.missing * 100 <= w.samples * 15, "no position in {} of {} moments", w.missing, w.samples);
    let bad: Vec<&String> = w.views.iter().filter(|v| !v.is_empty()).collect();
    assert!(w.views.len() > 20 && bad.len() * 100 <= w.views.len() * 5, "the view is wrong in {} of {} moments, such as {}", bad.len(), w.views.len(), bad[0]);
    assert!(w.b.host.hub().reports.is_empty());
}

/// The same twice, to the last event and call.
#[test]
fn a_replay_repeats() {
    let run = || { let mut w = Walk::new(); w.go(8000, 6.0, 30.0); w.over(Over::Message); w.go(1500, 6.0, 0.0); w.over(Over::Nothing); w.go(3000, 6.0, -20.0); let t = w.b.trace.lock().unwrap().clone(); t };
    let (a, b) = std::thread::scope(|s| { let a = s.spawn(run); let b = s.spawn(run); (a.join().unwrap(), b.join().unwrap()) });
    assert!(a.len() > 300, "{}", a.len());
    if let Some(i) = (0..a.len().max(b.len())).find(|i| a.get(*i) != b.get(*i)) { panic!("line {i} of {} and {}:\n{:?}\n{:?}", a.len(), b.len(), a.get(i), b.get(i)); }
}
