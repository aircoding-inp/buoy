//! At the top left of the opened map the game says how many of a region's treasures are collected: "17 / 24" beside a golden chest.
use crate::{StarRail, signs};
use minimap::buoy::{Area, Corner, Cut, capture, log, touch};
use minimap::{Count, See, Shown, Told};

/// Which kinds the number is of: what stands in the open, on the map or in its rooms, but nothing that is hidden or behind a puzzle.
pub const COUNTED: [&str; 10] = ["659", "660", "661", "662", "663", "664", "837", "659-in", "660-in", "661-in"];
/// How many the map has there; `like`: the area that looks the same at the other time of day.
pub struct Region { pub all: u32, pub like: Option<String> }

/// Where the number stands, further to the right while a task is followed: in pixels of a picture 1080 high.
const AT: (f32, f32) = (40.0, 120.0);
const WIDE: usize = 520;
const HIGH: usize = 95;
/// How each digit looks, and the stroke between the two numbers: 8 x 12 cells of it, from 0 to f.
const SIGNS: &str = include_str!("digits.txt");
const CELLS: (usize, usize) = (8, 12);
/// The best sign has to be so much closer than the next.
const CLEAR: f32 = 0.9;

pub fn opened(game: &StarRail, shown: Option<&Shown>, _: &See) -> Told {
    let mut told = Told::default();
    let Some((shown, area)) = shown.and_then(|s| Some((s, game.charts.get(s.chart)?))) else { return told };
    let at = Area { origin: Corner::TopLeft, x: AT.0 / 1080.0, y: AT.1 / 1080.0, w: WIDE as f32 / 1080.0, h: HIGH as f32 / 1080.0 };
    let Some(frame) = capture::look(if touch() { crate::on_phone(at) } else { at }) else { return told };
    let (w, h) = frame.size();
    if let Some((got, all)) = read(&frame.read(Cut { x: 0, y: 0, w, h }, (WIDE as u32, HIGH as u32), capture::Format::Rgba8)) {
        if !fits(game, area, all) { log(&format!("the map says {all}, which {area} does not have")); return Told { another: true, ..told } }
        let Some(area) = of(game, area, all) else { return told };
        log(&format!("the map says {got} of {all} in {area}"));
        // Of two that look the same the number has told which it is, and only then a sign is that of a place.
        if game.charts.get(shown.chart) == Some(&area) { told.left = signs::left(game, shown); }
        told.counts.push(Count { area, kinds: COUNTED.iter().map(|k| k.to_string()).collect(), got, all });
    }
    told
}

/// The region that is drawn the same.
fn like(game: &StarRail, area: &str) -> Option<String> { game.regions.get(area).and_then(|r| r.like.clone()).or_else(|| game.regions.iter().find(|(_, r)| r.like.as_deref() == Some(area)).map(|(a, _)| a.clone())) }
/// Whether this region or the one like it has so many. If not it is another map than the one it was taken for.
pub fn fits(game: &StarRail, area: &str, all: u32) -> bool {
    // In two regions the map knows one more or one less than the game.
    let near = |a: &str| game.regions.get(a).is_some_and(|r| r.all.abs_diff(all) <= 1);
    near(area) || like(game, area).is_some_and(|o| near(&o))
}
/// Of this region and the one drawn the same: the one with so many, or else the one whose name stood above the minimap. None if neither helps.
pub fn of(game: &StarRail, area: &str, all: u32) -> Option<String> {
    let Some(other) = like(game, area) else { return Some(area.into()) };
    let has = |a: &str| game.regions.get(a).is_some_and(|r| r.all == all);
    let named = |a: &str| game.named.is_some_and(|n| a.contains(n));
    match (has(area), has(&other)) {
        (true, false) => Some(area.into()),
        (false, true) => Some(other),
        _ if named(area) => Some(area.into()),
        _ => named(&other).then_some(other),
    }
}

/// How many are collected, and of how many.
pub fn read(rgba: &[u8]) -> Option<(u32, u32)> {
    if rgba.len() < WIDE * HIGH * 4 { return None }
    let px = |x: usize, y: usize| -> [i32; 3] { let i = (y * WIDE + x) * 4; [rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32] };
    let gold = |x: usize, y: usize| { let [r, g, b] = px(x, y); r > 150 && g > 110 && r - b > 45 && r >= g };
    let columns: Vec<bool> = (0..WIDE).map(|x| (0..HIGH).filter(|&y| gold(x, y)).count() >= 6).collect();
    // The chest: columns with much gold, with small gaps between them.
    let (mut chests, mut from, mut last) = (vec![], None, 0);
    for x in 0..=WIDE {
        if x < WIDE && columns[x] { from.get_or_insert(x); last = x; }
        else if let Some(f) = from.filter(|_| x == WIDE || x > last + 6) { chests.push((f, last)); from = None; }
    }
    chests.into_iter().filter(|(a, b)| (26..=50).contains(&(b - a + 1))).find_map(|(a, b)| {
        let rows: Vec<usize> = (0..HIGH).filter(|&y| (a..=b).filter(|&x| gold(x, y)).count() >= 4).collect();
        let (top, left) = (((rows.first()? + rows.last()?) / 2).checked_sub(15)?, b + 6);
        let (high, wide) = (31, 150);
        if top + high > HIGH || left + wide > WIDE { return None }
        let least = |x: usize, y: usize| { let p = px(left + x, top + y); p[0].min(p[1]).min(p[2]) };
        let mut all: Vec<i32> = (0..wide * high).map(|i| least(i % wide, i / wide)).collect();
        let dark = *all.select_nth_unstable(wide * high / 2).1;
        if dark > 85 { return None }
        let ink = |x: usize, y: usize| { let p = px(left + x, top + y); let l = least(x, y); 2 * l > dark + 175 && p[0].max(p[1]).max(p[2]) - l < 40 };
        let (mut said, mut x) = (String::new(), 0);
        while x < wide {
            let end = (x..wide).find(|&x| !(0..high).any(|y| ink(x, y))).unwrap_or(wide);
            let rows: Vec<usize> = (0..high).filter(|&y| (x..end).any(|x| ink(x, y))).collect();
            if end >= x + 2 && let (Some(&t), Some(&b)) = (rows.first(), rows.last()) && b - t >= 12 { said.push(sign(&|i, j| ink(i, j), (x, t), (end - x, b + 1 - t))?); }
            x = end.max(x) + 1;
        }
        let (got, all) = said.split_once('/')?;
        let (got, all): (u32, u32) = (got.parse().ok()?, all.parse().ok()?);
        (got <= all && (1..100).contains(&all)).then_some((got, all))
    })
}

/// Which sign this is, `from` its corner.
fn sign(ink: &dyn Fn(usize, usize) -> bool, from: (usize, usize), size: (usize, usize)) -> Option<char> {
    // How much of each cell is ink.
    let part = |i: usize, all: usize, cells: usize| (i as f32 * all as f32 / cells as f32, (i + 1) as f32 * all as f32 / cells as f32);
    let cell = |i: usize, j: usize| {
        let ((x0, x1), (y0, y1)) = (part(i, size.0, CELLS.0), part(j, size.1, CELLS.1));
        let over = |v: usize, a: f32, b: f32| ((v + 1) as f32).min(b) - (v as f32).max(a);
        let mut sum = 0.0;
        for y in y0 as usize..(y1.ceil() as usize).min(size.1) { for x in x0 as usize..(x1.ceil() as usize).min(size.0) { if ink(from.0 + x, from.1 + y) { sum += over(x, x0, x1).max(0.0) * over(y, y0, y1).max(0.0); } } }
        sum / ((x1 - x0) * (y1 - y0))
    };
    let seen: Vec<f32> = (0..CELLS.0 * CELLS.1).map(|n| cell(n % CELLS.0, n / CELLS.0)).collect();
    let mut far: Vec<(f32, char)> = SIGNS.lines().filter_map(|l| {
        let (c, cells) = l.split_once(' ')?;
        Some((cells.chars().filter_map(|h| h.to_digit(16)).zip(&seen).map(|(h, s)| (h as f32 / 15.0 - s).abs()).sum::<f32>(), c.chars().next()?))
    }).collect();
    far.sort_by(|a, b| a.0.total_cmp(&b.0));
    (far.first()?.0 < far.get(1)?.0 * CLEAR).then_some(far[0].1)
}
