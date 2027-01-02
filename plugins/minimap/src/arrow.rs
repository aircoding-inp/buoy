//! Where the player's arrow is on the screen and which way it points: `shape` finds it among the cells of the minimap's middle.
use crate::{Look, shape::{Drawn, Found}};
use buoy::{Cut, capture::{Format, Frame}};

const CELLS: u32 = 48;
/// One of so many of the cells around it has the colour that the game draws there.
const RIM: usize = 25;
/// And one of so many is enough for the arrow itself: over a white floor that colour is paler. Signs that look like it have none.
const FAINT: usize = 100;
/// What looks like it by so much less than the best does not count beside that: on pictures of phones the arrow came to 0.86 and 0.92, something
/// else on the same strip to 0.60 and 0.62.
const LESS: f32 = 0.15;
/// Where nobody knows it to be it has to look so much like it: parts of an opened map came to 0.68, the arrows of phones to 0.77 and more.
const CLEAR: f32 = 0.7;
/// Two that are so close, in cells, are the same.
const APART: f32 = 3.0;
/// What looks like the arrow so many cells from where the arrow was while his place was proven is something else. On what players of seven
/// games sent, 467 pictures, a sign on the arrow moved it by up to 4.2 and none of the 205 with a proven place by more; the banner of a region
/// in 原神 had something 7.5 from it and two films 6 and more: all 17 there that were no minimap and yet had an arrow.
const ELSEWHERE: f32 = 5.3;

fn cell(look: &Look) -> f32 { look.arrow.reach * 2.0 / CELLS as f32 }
pub fn drawn(look: &Look) -> Vec<Drawn> { look.arrow.shapes.iter().map(|s| Drawn::new(s, CELLS as usize, cell(look))).collect() }
/// `known`: where its point was, in cells beside the middle, while his place was proven.
pub fn read(minimap: &Frame, look: &Look, drawn: &[Drawn], known: Option<(f32, f32)>) -> Option<Found> {
    let px = middle(minimap, look);
    let faint = look.arrow.within.is_none_or(|w| px.iter().filter(|p| w(**p)).count() * FAINT >= px.len());
    drawn.iter().filter(|d| faint || !d.points).find_map(|d| d.find(&px).first().copied().filter(|f| f.sure() && known.is_none_or(|k| (f.x - k.0).hypot(f.y - k.1) <= ELSEWHERE)))
}

/// For the log: how much what is there looks like the arrow, and how much of what the game draws around it there is, in square pixels of a
/// picture 1440 high.
pub fn seen(minimap: &Frame, look: &Look, drawn: &[Drawn]) -> String {
    let px = middle(minimap, look);
    let like: Vec<String> = drawn.iter().filter_map(|d| d.find(&px).first().map(|f| format!("like it by {:.2}, by {:.2} less in other directions", f.like, f.ahead))).collect();
    like.join("; ") + &look.arrow.within.map_or(String::new(), |w| format!("; {:.0} around it", px.iter().filter(|p| w(**p)).count() as f32 * cell(look).powi(2)))
}
/// Whether around the arrow is what the game draws there.
pub fn within(minimap: &Frame, look: &Look) -> bool { look.arrow.within.is_none_or(|is| middle(minimap, look).into_iter().filter(|p| is(*p)).count() * RIM >= (CELLS * CELLS) as usize) }
fn middle(minimap: &Frame, look: &Look) -> Vec<[i32; 3]> {
    let (w, h) = minimap.size();
    let part = |all: u32| { let side = (all as f32 * look.arrow.reach / look.outer) as u32; (all.saturating_sub(side) / 2, side.max(1)) };
    let ((x, w), (y, h)) = (part(w), part(h));
    colours(minimap, Cut { x, y, w, h }, CELLS)
}
fn colours(frame: &Frame, cut: Cut, wide: u32) -> Vec<[i32; 3]> { frame.read(cut, (wide, CELLS), Format::Rgba8).chunks_exact(4).map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect() }

/// How far along this strip, `more` pixels longer than the arrow needs, the point lies around which it turns: 0 is at its left end.
/// None if there are two, unless just one of them is it by what the game draws around it. `known`: where it was when a place was last found;
/// something in a menu may look more like it, or have been taken for it a moment ago.
pub fn along(strip: &Frame, look: &Look, drawn: &[Drawn], more: f32, known: f32) -> Option<f32> {
    let (w, h) = strip.size();
    let (n, wide) = (CELLS as usize, (CELLS as f32 + more / cell(look)).round() as u32);
    let px = colours(strip, Cut { x: 0, y: 0, w, h }, wide);
    let all: Vec<Vec<Found>> = drawn.iter().map(|d| d.find(&px).into_iter().filter(Found::sure).collect()).collect();
    if let Some(f) = all.iter().flatten().find(|f| (f.x - known / cell(look)).abs() < APART) { return Some(f.x * cell(look)) }
    // Elsewhere only the first drawing counts: the others took something on an opened map for it.
    let found: Vec<Found> = all.into_iter().next()?.into_iter().filter(|f| f.like >= CLEAR).collect();
    let best = found.iter().map(|f| f.like).fold(0.0, f32::max);
    let mut at: Vec<f32> = vec![];
    for f in found.iter().filter(|f| f.like > best - LESS) { if at.iter().all(|x| (x - f.x).abs() > APART) { at.push(f.x); } }
    if at.len() > 1 {
        let is = look.arrow.within?;
        at.retain(|x| { let from = (x.round().max(0.0) as usize).min(wide as usize - n); px.chunks_exact(wide as usize).map(|row| row[from..][..n].iter().filter(|p| is(**p)).count()).sum::<usize>() * RIM >= n * n });
    }
    if at.len() == 1 { at.pop().map(|x| x * cell(look)) } else { None }
}
