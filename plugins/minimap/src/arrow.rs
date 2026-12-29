//! Which way the player's arrow points, and whether it is there: a patch of one colour in the middle, alike on both sides of its
//! axis and narrower towards its tip.
use crate::Look;
use buoy::{Cut, capture::{Format, Frame}};

const CELLS: u32 = 48;

/// Degrees clockwise from north.
pub fn read(minimap: &Frame, look: &Look) -> Option<f32> {
    let (w, h) = minimap.size();
    let part = |all: u32| { let side = (all as f32 * look.arrow.reach / look.outer) as u32; (all.saturating_sub(side) / 2, side.max(1)) };
    let ((x, w), (y, h)) = (part(w), part(h));
    let px = minimap.read(Cut { x, y, w, h }, (CELLS, CELLS), Format::Rgba8);
    let is: Vec<bool> = px.chunks_exact(4).map(|p| (look.arrow.is)([p[0] as i32, p[1] as i32, p[2] as i32])).collect();
    // A cell's size in pixels of a picture 1440 high.
    let cell = look.arrow.reach * 2.0 / CELLS as f32;
    turn(&is, |n| (look.arrow.size.0..look.arrow.size.1).contains(&(n as f32 * cell * cell)))
}

/// Whether around the arrow is what the game draws there.
pub fn within(minimap: &Frame, look: &Look) -> bool {
    let Some(is) = look.arrow.within else { return true };
    let (w, h) = minimap.size();
    let side = |all: u32| ((all as f32 * look.arrow.reach / look.outer) as u32).max(1);
    let (sw, sh) = (side(w), side(h));
    let px = minimap.read(Cut { x: (w - sw) / 2, y: (h - sh) / 2, w: sw, h: sh }, (CELLS, CELLS), Format::Rgba8);
    px.chunks_exact(4).filter(|p| is([p[0] as i32, p[1] as i32, p[2] as i32])).count() * 25 >= (CELLS * CELLS) as usize
}

/// Of the largest patch that hangs together, if it is as large as it should be.
fn turn(is: &[bool], fits: impl Fn(usize) -> bool) -> Option<f32> {
    let n = CELLS as usize;
    let (mut seen, mut best) = (vec![false; is.len()], vec![]);
    for start in 0..is.len() {
        if !is[start] || seen[start] { continue }
        let (mut all, mut i) = (vec![start], 0);
        seen[start] = true;
        while let Some(&at) = all.get(i) {
            i += 1;
            let (x, y) = (at % n, at / n);
            for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if x < n && y < n && is[y * n + x] && !std::mem::replace(&mut seen[y * n + x], true) { all.push(y * n + x) }
            }
        }
        if all.len() > best.len() { best = all }
    }
    if !fits(best.len()) { return None }
    let points: Vec<(f32, f32)> = best.iter().map(|i| ((i % n) as f32, (i / n) as f32)).collect();
    let m = best.len() as f32;
    let (cx, cy) = points.iter().fold((0.0, 0.0), |c, p| (c.0 + p.0 / m, c.1 + p.1 / m));
    // It turns around the middle of the minimap, so it cannot lie far from it.
    let middle = (n as f32 - 1.0) / 2.0;
    if (cx - middle).hypot(cy - middle) > n as f32 * 0.22 { return None }
    let cells: std::collections::BTreeSet<usize> = best.iter().copied().collect();
    let has = |x: f32, y: f32| { let (x, y) = ((x + cx).round(), (y + cy).round()); x >= 0.0 && y >= 0.0 && (x as usize) < n && (y as usize) < n && cells.contains(&(y as usize * n + x as usize)) };
    let alike = |a: f32| {
        let (s, c) = a.to_radians().sin_cos();
        // The axis points to (s, -c); its other side is the mirror image.
        points.iter().filter(|p| { let (x, y) = (p.0 - cx, p.1 - cy); let along = x * s - y * c; has(2.0 * along * s - x, -2.0 * along * c - y) }).count()
    };
    let best_axis = (0..90).map(|i| i as f32 * 2.0).max_by_key(|a| alike(*a))?;
    // The mean of those that are as good.
    let top = alike(best_axis);
    let good: Vec<f32> = (-6..=6).map(|i| best_axis + i as f32).filter(|a| alike(*a) + 1 + top / 50 >= top).collect();
    let axis = good.iter().sum::<f32>() / good.len() as f32;
    let (s, c) = axis.to_radians().sin_cos();
    // Towards its tip it reaches farther from its centre of mass.
    let along = points.iter().map(|p| (p.0 - cx) * s - (p.1 - cy) * c);
    let third: f32 = along.map(|a| a * a * a).sum();
    Some(if third >= 0.0 { axis } else { axis + 180.0 }.rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_points_where_it_was_drawn() {
        let n = CELLS as i32;
        for a in (0..360).step_by(7) {
            let (s, c) = (a as f32).to_radians().sin_cos();
            // An arrowhead with a notch behind.
            let is: Vec<bool> = (0..n * n).map(|i| {
                let (x, y) = ((i % n) as f32 - 23.5, (i / n) as f32 - 23.5);
                let (side, along) = (x * c + y * s, x * s - y * c);
                let (side, along) = (side.abs(), along + 4.0);
                along < 14.0 && side < (14.0 - along) * 0.45 && along > -6.0 + 0.0 * side && along > side * -0.9
            }).collect();
            let t = turn(&is, |_| true).unwrap();
            assert!(((t - a as f32 + 540.0).rem_euclid(360.0) - 180.0).abs() < 5.0, "{a}: {t}");
        }
        assert!(turn(&vec![true; (n * n) as usize], |n| n < 500).is_none());
    }
}
