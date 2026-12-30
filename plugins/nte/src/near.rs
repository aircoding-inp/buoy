//! What the minimap shows of 谕石 and 21的赠礼 near the player: a sign where one is still there. That there is none says nothing: how near the
//! player has to be is not known. Everything here in pixels of a picture 1080 high; the minimap as it is since 1.6.
use crate::sign::{HALF, Sign, rgb};
use minimap::Clue;
use minimap::buoy::{Area, Corner};

/// The middle of the round, and how far from it a sign can lie whole.
const MIDDLE: (f32, f32) = (171.0, 155.0);
const ROUND: f32 = 99.0;
/// Where the player stands on it, and how much his arrow hides.
const HE: (f32, f32) = (170.7, 160.7);
const HIDDEN: f32 = 24.0;
const WIDE: usize = 246;
const LEFT: f32 = MIDDLE.0 - WIDE as f32 / 2.0;
const TOP: f32 = MIDDLE.1 - WIDE as f32 / 2.0;
pub const SIZE: (usize, usize) = (WIDE, WIDE);
const fn area(x: f32, y: f32) -> Area { Area { origin: Corner::TopLeft, x: x / 1080.0, y: y / 1080.0, w: WIDE as f32 / 1080.0, h: WIDE as f32 / 1080.0 } }
pub const CLUE: Clue = Clue { id: "near", at: area(LEFT, TOP), every: 400, change: 0.004, still: 0 };
/// The same around the arrow of a phone, which turns there in a picture 1440 high.
pub const fn on_phone((x, y, _): (f32, f32, f32)) -> Area { area(x * 0.75 - HE.0 + LEFT, y * 0.75 - HE.1 + TOP) }
/// How old his place may be, in milliseconds. He is seen anew whenever the minimap changes, so while he stands it grows old; if he has moved
/// on unseen, the signs no longer lie where they belong.
pub const FRESH: u64 = 3000;
/// The metres in a pixel are not told, so all of them are tried.
const METRES: [f32; 5] = [0.856, 1.717, 1.947, 2.143, 1.833];

/// Where a sign lies from its place, and by how much that may differ.
const OFF: (i32, i32) = (-1, -1);
const MAY: i32 = 3;
/// How like the drawn one, and how much pink its fringe has at least. On 90 pictures of the minimap (2026-12-30) the eyes were like it by 0.62 and
/// more and anything else by at most 0.46, the dice by 0.51 and more and anything else by at most 0.34.
const EYE: (f32, usize) = (0.58, 60);
const DIE: (f32, usize) = (0.49, 14);
const VARIES: f32 = 55.0;
/// A sign belongs to a place only if no other lies as near to it, whatever the metres.
const ALONE: f32 = 14.0;

/// `at`: how far the places are from the player, in metres, and whether they are gifts. Which of them have a sign.
pub fn read(px: &[u8], at: &[(f32, f32, bool)]) -> Vec<usize> {
    if px.len() != WIDE * WIDE * 4 { return vec![] }
    let signs = [Sign::eye(), Sign::die()];
    let mut spots: Vec<(usize, f32, f32)> = vec![];
    for (i, s) in at.iter().enumerate() { for m in METRES {
        let (x, y) = (HE.0 + s.0 / m, HE.1 + s.1 / m);
        if (x - MIDDLE.0).hypot(y - MIDDLE.1) <= ROUND && (x - HE.0).hypot(y - HE.1) >= HIDDEN { spots.push((i, x - LEFT, y - TOP)); }
    } }
    let mut out: Vec<usize> = vec![];
    for &(i, x, y) in &spots {
        if out.contains(&i) { continue }
        let gift = at[i].2;
        let from = (x.round() as i32 + OFF.0, y.round() as i32 + OFF.1);
        let (least, pink) = if gift { DIE } else { EYE };
        let Some(f) = signs[gift as usize].find(px, SIZE, from, MAY).filter(|f| f.score >= least && f.varies >= VARIES) else { continue };
        let (sx, sy) = (from.0 + f.off.0, from.1 + f.off.1);
        let other = signs[!gift as usize].find(px, SIZE, (sx, sy), 0).map_or(0.0, |o| o.score);
        if f.score > other && fringe(px, sx, sy) >= pink && spots.iter().all(|s| s.0 == i || at[s.0].2 != gift || (s.1 - sx as f32).hypot(s.2 - sy as f32) > ALONE) { out.push(i); }
    }
    out.sort();
    out
}

fn fringe(px: &[u8], x: i32, y: i32) -> usize {
    let r = HALF + 1;
    (y - r..=y + r).flat_map(|y| (x - r..=x + r).map(move |x| (x, y))).filter(|&(x, y)| x >= 0 && y >= 0 && x < WIDE as i32 && y < WIDE as i32)
        .filter(|&(x, y)| { let [r, g, b] = rgb(px, y as usize * WIDE + x as usize); r > 120 && r - g > 35 && b - g > 5 }).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn map(signs: &[(bool, i32, i32)], pink: bool) -> Vec<u8> {
        let mut px: Vec<u8> = (0..WIDE * WIDE).flat_map(|i| { let g = 25 + ((i % WIDE / 30 + i / WIDE / 30) % 2) as u8 * 20; [g, g, g, 255] }).collect();
        for &(gift, x, y) in signs {
            let (x, y) = (x - LEFT as i32, y - TOP as i32);
            if gift { Sign::die() } else { Sign::eye() }.paint(&mut px, WIDE, (x, y));
            if pink { for i in -11..=11i32 { for (dx, dy) in [(i, -11), (i, 11), (-11, i), (11, i)] { let at = ((y + dy) as usize * WIDE + (x + dx) as usize) * 4; px[at..at + 3].copy_from_slice(&[220, 60, 150]); } } }
        }
        px
    }

    #[test]
    fn a_sign_tells_which_place_is_left() {
        // 60 m to the east and 50 m to the north, on foot.
        let at = [(60.0 * 1.717, 0.0, false), (0.0, -50.0 * 1.717, true), (-60.0 * 1.717, 0.0, false)];
        let signs = [(false, 230, 160), (true, 170, 110)];
        assert_eq!(read(&map(&signs, true), &at), [0, 1]);
        assert_eq!(read(&map(&signs, false), &at).len(), 0, "white alone is something else");
        assert_eq!(read(&map(&[(true, 230, 160)], true), &at).len(), 0, "a die is not a stone");
        assert_eq!(read(&map(&[], true), &at).len(), 0);
    }
    #[test]
    fn between_two_places_it_tells_nothing() {
        assert_eq!(read(&map(&[(false, 230, 160)], true), &[(103.0, 0.0, false), (103.0, 8.0, false)]).len(), 0);
    }
}
