//! What the opened map says in its upper right corner of the region in its middle: "17/96" stars and "105/513" dews. The name is not read:
//! no two regions have the same two totals, and what differs from ours is not told at all.
use minimap::buoy::{Area, Corner, Cut, capture};

/// The stars and the dews of a map, and what stands for them on the small ones.
pub const PAIRS: [[i64; 2]; 5] = [[11, 12], [132, 133], [145, 146], [167, 168], [244, 245]];
/// So many of each there are in this area and in those within it.
pub struct Total { pub area: String, pub pair: usize, pub all: [u32; 2] }

/// In pixels of a picture 1080 high, from its right corner: the middles of the two lines.
const LINES: [f32; 2] = [165.5, 213.5];
const FROM: f32 = 275.0;
const HIGH: f32 = 34.0;
const SIZE: (usize, usize) = (290, 68);
/// 0 to 9 and the stroke, drawn with Arimo (Apache 2.0), without the foot of the 1: how wide each is to its height, in hundredths, and all of
/// it in a box of this size.
const DRAWN: &[u8] = include_bytes!("digits.bin");
const BOX: (usize, usize) = (12, 18);
/// How much like a sign has to be, and more than any other.
const ALIKE: f32 = 0.3;
const LEADS: f32 = 0.035;
const NARROW: f32 = 1.5;

/// Collected and total, of both lines.
pub fn look() -> Option<[[u32; 2]; 2]> {
    let one = |line: f32| {
        let frame = capture::look(Area { origin: Corner::TopRight, x: -FROM / 1080.0, y: (line - HIGH / 2.0) / 1080.0, w: SIZE.0 as f32 / SIZE.1 as f32 * HIGH / 1080.0, h: HIGH / 1080.0 })?;
        let (w, h) = frame.size();
        read(&frame.read(Cut { x: 0, y: 0, w, h }, (SIZE.0 as u32, SIZE.1 as u32), capture::Format::Rgba8), SIZE.0)
    };
    Some([one(LINES[0])?, one(LINES[1])?])
}

fn read(rgba: &[u8], wide: usize) -> Option<[u32; 2]> {
    let px: Vec<f32> = rgba.as_chunks::<4>().0.iter().map(|p| p[0].min(p[1]).min(p[2]) as f32).collect();
    let mut order = px.clone();
    order.sort_unstable_by(f32::total_cmp);
    let (dark, bright) = (order[order.len() / 2], order[order.len() * 199 / 200]);
    if bright - dark < 60.0 || bright < 190.0 { return None }
    let on = |x: usize, y: usize| px[y * wide + x] > (dark + bright) / 2.0;
    let tall = px.len() / wide;
    // Each sign stands apart from the next. What reaches the edge is something else.
    let mut signs = vec![];
    let mut x = 0;
    while x < wide {
        let from = x;
        while x < wide && (0..tall).any(|y| on(x, y)) { x += 1; }
        if x > from && from > 0 && x < wide {
            let rows: Vec<usize> = (0..tall).filter(|y| (from..x).any(|x| on(x, *y))).collect();
            signs.push((from, x, rows[0], rows[rows.len() - 1] + 1));
        }
        x += 1;
    }
    let mut highs: Vec<usize> = signs.iter().map(|s| s.3 - s.2).collect();
    highs.sort_unstable();
    let high = *highs.get(highs.len() / 2)? as f32;
    let mut said = String::new();
    for (x0, x1, y0, y1) in signs {
        let h = (y1 - y0) as f32;
        if !(high * 0.85..=high * 1.25).contains(&h) { return None }
        // As much of the box as each pixel covers.
        let (sx, sy) = ((x1 - x0) as f32 / BOX.0 as f32, h / BOX.1 as f32);
        let over = |i: usize, s: f32| { let (a, b) = (i as f32 * s, (i + 1) as f32 * s); (a as usize..b.ceil() as usize).map(move |p| (p, (b.min(p as f32 + 1.0) - a.max(p as f32)).max(0.0))) };
        let own: Vec<f32> = (0..BOX.1).flat_map(|j| (0..BOX.0).map(move |i| (i, j))).map(|(i, j)| {
            over(j, sy).flat_map(|(y, a)| over(i, sx).map(move |(x, b)| (x, y, a * b))).map(|(x, y, a)| a * px.get((y0 + y).min(tall - 1) * wide + (x0 + x).min(wide - 1)).map_or(0.0, |v| (v - dark).clamp(0.0, bright - dark))).sum::<f32>()
        }).collect();
        let mut like: Vec<(f32, char)> = DRAWN.chunks_exact(BOX.0 * BOX.1 + 1).zip("0123456789/".chars()).map(|(d, c)| {
            (alike(&own, &d[1..]) - NARROW * ((x1 - x0) as f32 / h / (d[0] as f32 / 100.0)).ln().abs(), c)
        }).collect();
        like.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        if like[0].0 < ALIKE || like[0].0 < like[1].0 + LEADS { return None }
        said.push(like[0].1);
    }
    let (got, all) = said.split_once('/')?;
    let (got, all) = (got.parse().ok()?, all.parse().ok()?);
    (got <= all).then_some([got, all])
}
fn alike(a: &[f32], b: &[u8]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().map(|v| *v as f32).sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) { let (x, y) = (x - ma, *y as f32 - mb); ab += x * y; aa += x * x; bb += y * y; }
    ab / (aa * bb).sqrt().max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The two lines of a panel one after the other, from pictures that stay on this PC: <name>\t<what stands there>, and name.raw.
    #[test]
    fn totals_in_pictures() {
        let folder = std::path::Path::new("../../local/研究/无限暖暖/data/panels");
        let Ok(list) = std::fs::read_to_string(folder.join("list.txt")) else { return };
        for l in list.lines() {
            let (name, said) = l.split_once('\t').unwrap();
            let b = std::fs::read(folder.join(name)).unwrap();
            let got: Vec<String> = b.chunks_exact(b.len() / 2).map(|b| read(b, SIZE.0).map_or("-".into(), |[a, b]| format!("{a}/{b}"))).collect();
            assert_eq!(got.join(" "), said, "{name}");
        }
    }
}
