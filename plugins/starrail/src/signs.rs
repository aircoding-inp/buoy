//! What a skill of 大黑塔 has found shows on the opened map as a violet chest on a black square that stands on its corner: that one is not
//! collected yet.
use crate::{ON_PHONE, StarRail};
use minimap::buoy::{Cut, capture, touch};
use minimap::Shown;

/// The chest is so large on a picture 1080 high.
const WIDE: std::ops::RangeInclusive<usize> = 21..=33;
const HIGH: std::ops::RangeInclusive<usize> = 10..=24;
/// In metres: how far the place may lie from its sign, and how much further the next.
const NEAR: f64 = 5.0;
const LEAD: f64 = 4.0;

/// A treasure that stands in the open on a chart.
pub struct Thing { pub id: String, pub x: f64, pub y: f64 }

/// Those the opened map shows as not collected.
pub fn left(game: &StarRail, shown: &Shown) -> Vec<String> {
    let Some(things) = game.open.get(shown.chart) else { return vec![] };
    // Read so that a sign is as large as on a PC.
    let high = 1080.0 / if touch() { ON_PHONE } else { 1.0 };
    let size = ((shown.area.w * high) as u32, (shown.area.h * high) as u32);
    let Some(frame) = capture::look(shown.area) else { return vec![] };
    let (w, h) = frame.size();
    let px = frame.read(Cut { x: 0, y: 0, w, h }, size, capture::Format::Rgba8);
    violet(&px, size.0 as usize).into_iter().filter_map(|(x, y)| {
        // Metres in a pixel are those of a picture 1440 high.
        let at = |v: f32, all: u32| (v as f64 - all as f64 / 2.0) * shown.metres * 1440.0 / high as f64;
        nearest(things, shown.x + at(x, size.0), shown.y + at(y, size.1))
    }).collect()
}

/// The one place that can be meant.
pub fn nearest(things: &[Thing], x: f64, y: f64) -> Option<String> {
    let mut far: Vec<(f64, &str)> = things.iter().map(|t| ((t.x - x).hypot(t.y - y), t.id.as_str())).collect();
    far.sort_by(|a, b| a.0.total_cmp(&b.0));
    let first = far.first().filter(|f| f.0 <= NEAR)?;
    far.get(1).is_none_or(|next| next.0 >= first.0 + LEAD).then(|| first.1.to_string())
}

/// The middles of all violet chests.
pub fn violet(rgba: &[u8], wide: usize) -> Vec<(f32, f32)> {
    let high = rgba.len() / 4 / wide.max(1);
    let px = |x: usize, y: usize| -> [i32; 3] { let i = (y * wide + x) * 4; [rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32] };
    let mut open: Vec<bool> = (0..wide * high).map(|i| { let [r, g, b] = px(i % wide, i / wide); b > 115 && b - g > 35 && r - g > 5 && b - r > 10 }).collect();
    let mut found = vec![];
    for start in 0..open.len() {
        if !open[start] { continue }
        let (mut todo, mut n) = (vec![start], 0);
        let (mut l, mut t, mut r, mut b) = (wide, high, 0, 0);
        open[start] = false;
        while let Some(at) = todo.pop() {
            let (x, y) = (at % wide, at / wide);
            (l, t, r, b, n) = (l.min(x), t.min(y), r.max(x), b.max(y), n + 1);
            // Its parts have dark ones between them.
            for y in y.saturating_sub(4)..(y + 5).min(high) { for x in x.saturating_sub(4)..(x + 5).min(wide) { if std::mem::take(&mut open[y * wide + x]) { todo.push(y * wide + x); } } }
        }
        if n < 60 || !WIDE.contains(&(r - l + 1)) || !HIGH.contains(&(b - t + 1)) || t < 6 || b + 6 >= high { continue }
        let black = |y: usize| { let [r, g, b] = px((l + r) / 2, y); r.max(g).max(b) < 45 };
        if black(t - 5) && black(b + 5) { found.push(((l + r) as f32 / 2.0, (t + b) as f32 / 2.0)); }
    }
    found
}
