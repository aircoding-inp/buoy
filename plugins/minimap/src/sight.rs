//! What lies on the minimap and is on no map: the sector of light that shows where he looks, and the cover the game lays over ground he
//! has not uncovered yet. Where the ground says little, as on water, sand and snow, the two rays of the sector are the strongest lines in the
//! picture, and the rim of the cover is another. Of 274 minimaps of players of 鸣潮 whose place is known, the map around it showed that
//! place for certain on 136 with them and on 179 without.
use crate::SIDE;

/// The rays are looked for every so many degrees, each compared with those so many steps to either side, at so many distances from the
/// middle, from there to there as shares of the way out: further in is the arrow, further out the rim and what the game draws on it.
const STEP: usize = 3;
const ARM: usize = 2;
const RADII: usize = 24;
const REACH: (f32, f32) = (0.36, 0.88);
/// By so much it is brighter inside, at the least, and on such a share of a ray: the ground has lines of its own, but none that runs
/// from the middle all the way out, and none that has its like a sector's width further on.
const BRIGHTER: f32 = 6.0;
const ALONG: f32 = 0.7;
/// So many degrees beyond its rays are left out too: their edges are soft.
const BESIDE: f32 = 6.0;
/// The cover is an area, not a line: so much of what surrounds a cell, two cells to every side, has its colour. And so far around it
/// nothing is compared, in cells: its rim is ragged.
const AREA: f32 = 0.6;
const RIM: usize = 2;

/// From which degree to which the sector reaches, clockwise from up, if there is one that is as wide as `wide` says.
pub fn sector(light: &[i32], sign: &[bool], wide: (f32, f32)) -> Option<(f32, f32)> {
    let (n, turns) = (SIDE as usize, 360 / STEP);
    let ray = |r: usize, t: usize| {
        let (far, a) = ((REACH.0 + (REACH.1 - REACH.0) * r as f32 / (RADII - 1) as f32) * n as f32 / 2.0, ((t * STEP) as f32).to_radians());
        let i = ((n as f32 / 2.0 - far * a.cos()) as usize).min(n - 1) * n + ((n as f32 / 2.0 + far * a.sin()) as usize).min(n - 1);
        (!sign[i]).then_some(light[i] as f32)
    };
    let rays: Vec<Vec<Option<f32>>> = (0..RADII).map(|r| (0..turns).map(|t| ray(r, t)).collect()).collect();
    // How much brighter it gets clockwise at each: on what share of the ray by enough, on what share darker, and in the middle of them all.
    let steps: Vec<Option<(f32, f32, f32)>> = (0..turns).map(|t| {
        let mut by: Vec<f32> = rays.iter().filter_map(|r| Some(r[(t + ARM) % turns]? - r[(t + turns - ARM) % turns]?)).collect();
        if by.len() * 2 < RADII { return None }
        by.sort_by(f32::total_cmp);
        let share = |f: &dyn Fn(f32) -> bool| by.iter().filter(|b| f(**b)).count() as f32 / by.len() as f32;
        Some((share(&|b| b >= BRIGHTER), share(&|b| b <= -BRIGHTER), by[by.len() / 2]))
    }).collect();
    let mut best: Option<(f32, usize, usize)> = None;
    for (i, up) in steps.iter().enumerate().filter_map(|(i, s)| Some((i, s.filter(|s| s.0 >= ALONG)?))) {
        for w in (wide.0 / STEP as f32) as usize..=(wide.1 / STEP as f32) as usize {
            let Some(down) = steps[(i + w) % turns].filter(|s| s.1 >= ALONG) else { continue };
            let score = (up.0 + down.1) * up.2.min(-down.2);
            if best.is_some_and(|b| b.0 >= score) { continue }
            // Brighter inside than outside, on every ray by itself: a road is brighter than what lies beside it only where it runs.
            let mut more: Vec<f32> = rays.iter().filter_map(|r| {
                let mean = |of: &mut dyn Iterator<Item = usize>| { let v: Vec<f32> = of.filter_map(|t| r[t % turns]).collect(); (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32) };
                Some(mean(&mut (i + ARM..=i + w - ARM))? - mean(&mut (i + w + ARM + 1..i + turns - ARM))?)
            }).collect();
            if more.len() * 2 < RADII { continue }
            more.sort_by(f32::total_cmp);
            if more[more.len() / 2] >= BRIGHTER { best = Some((score, i, w)); }
        }
    }
    best.map(|(_, i, w)| ((i * STEP) as f32, ((i + w) * STEP % 360) as f32))
}

/// The cells under the cover, which has the colour `veil`, and those around it. None if there is none.
pub fn veiled(px: &[[i32; 3]], veil: fn([i32; 3]) -> bool) -> Option<Vec<bool>> {
    let n = SIDE as usize;
    let of: Vec<bool> = px.iter().map(|p| veil(*p)).collect();
    let around = |i: usize, by: usize| { let (x, y) = (i % n, i / n); (y.saturating_sub(by)..(y + by + 1).min(n)).flat_map(move |y| (x.saturating_sub(by)..(x + by + 1).min(n)).map(move |x| y * n + x)) };
    let area: Vec<bool> = (0..n * n).map(|i| of[i] && around(i, 2).filter(|j| of[*j]).count() as f32 >= AREA * around(i, 2).count() as f32).collect();
    area.contains(&true).then(|| (0..n * n).map(|i| around(i, RIM).any(|j| area[j])).collect())
}

/// The cells in the sector, with what lies beside its rays. None if there is none.
pub fn lit(light: &[i32], sign: &[bool], wide: (f32, f32)) -> Option<Vec<bool>> {
    let (from, to) = sector(light, sign, wide)?;
    let (n, half) = (SIDE as usize, SIDE as f32 / 2.0);
    let (from, wide) = (from - BESIDE, (to - from).rem_euclid(360.0) + 2.0 * BESIDE);
    Some((0..n * n).map(|i| { let (x, y) = ((i % n) as f32 + 0.5 - half, (i / n) as f32 + 0.5 - half); (x.atan2(-y).to_degrees() - from).rem_euclid(360.0) <= wide }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    const N: usize = SIDE as usize;
    /// Ground with soft hills and a few lines on it, as bright as `ground` in the mean.
    fn ground(ground: f32) -> Vec<f32> {
        (0..N * N).map(|i| {
            let (x, y) = ((i % N) as f32, (i / N) as f32);
            let line = if ((x * 0.8 + y * 0.6) as usize).is_multiple_of(23) || ((x * 0.3 - y + 200.0) as usize).is_multiple_of(31) { -25.0 } else { 0.0 };
            ground + 8.0 * (x / 9.0).sin() + 6.0 * (y / 13.0).cos() + line
        }).collect()
    }
    /// The same with a sector of light over it: a quarter of the way to white.
    fn lit(mut g: Vec<f32>, from: f32, wide: f32) -> Vec<i32> {
        for (i, v) in g.iter_mut().enumerate() {
            let (x, y) = ((i % N) as f32 + 0.5 - N as f32 / 2.0, (i / N) as f32 + 0.5 - N as f32 / 2.0);
            if (x.atan2(-y).to_degrees() - from).rem_euclid(360.0) <= wide { *v += (255.0 - *v) * 0.25; }
        }
        g.into_iter().map(|v| v as i32).collect()
    }
    fn plain(g: Vec<f32>) -> Vec<i32> { g.into_iter().map(|v| v as i32).collect() }
    const WIDE: (f32, f32) = (45.0, 95.0);

    #[test]
    fn the_sector_is_found_wherever_he_looks() {
        let none = vec![false; N * N];
        for ground in [45.0, 70.0, 120.0] {
            for from in (0..360).step_by(25) {
                let (from, wide) = (from as f32, 68.0);
                let s = sector(&lit(self::ground(ground), from, wide), &none, WIDE);
                let off = |a: f32, b: f32| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs();
                assert!(s.is_some_and(|s| off(s.0, from) <= 6.0 && off(s.1, from + wide) <= 6.0), "on ground {ground} from {from}: {s:?}");
            }
        }
    }
    #[test]
    fn ground_alone_has_no_sector() {
        let none = vec![false; N * N];
        for g in [45.0, 70.0, 120.0] { assert_eq!(sector(&plain(ground(g)), &none, WIDE), None); }
        // A road from the middle to the rim is as wide all the way, so it is narrow as a sector far out; and one that passes beside the middle has no rays.
        let mut road = ground(70.0);
        for i in 0..N * N { let (x, y) = ((i % N) as f32 - 48.0, (i / N) as f32 - 48.0); if (x - y * 0.3).abs() < 5.0 && y < 0.0 || (y - 14.0).abs() < 4.0 { road[i] = 170.0; } }
        assert_eq!(sector(&plain(road), &none, WIDE), None);
        // Half of it bright, half dark, as at a shore: brighter on one side, but no sector's width further on it does not get darker again.
        let shore: Vec<f32> = ground(60.0).into_iter().enumerate().map(|(i, v)| if i % N > N / 2 { v + 50.0 } else { v }).collect();
        assert_eq!(sector(&plain(shore), &none, WIDE), None);
    }
    #[test]
    fn what_is_hidden_is_the_cover_and_the_sector() {
        fn veil([r, _, b]: [i32; 3]) -> bool { b - r >= 12 && b <= 56 }
        let light = lit(ground(70.0), 100.0, 68.0);
        // The upper third is covered, and a thin dark line of the cover's colour crosses the rest.
        let px: Vec<[i32; 3]> = light.iter().enumerate().map(|(i, l)| if i / N < 32 || i / N == 70 { [15, 28, 40] } else { [*l, *l, *l] }).collect();
        let light: Vec<i32> = px.iter().map(|p| crate::light(*p)).collect();
        let none = vec![false; N * N];
        let (under, within) = (veiled(&px, veil).unwrap(), super::lit(&light, &none, WIDE).unwrap());
        let at = |of: &[bool], x: usize, y: usize| of[y * N + x];
        assert!(at(&under, 20, 10) && at(&under, 80, 31) && at(&under, 48, 32) && !at(&under, 48, 36), "the cover and its rim");
        assert!(!at(&under, 20, 70) && !at(&under, 20, 60) && !at(&under, 85, 60), "a line is no cover");
        assert!(at(&within, 85, 60) && at(&within, 70, 80) && !at(&within, 20, 50) && !at(&within, 40, 90), "the sector, and nothing else");
        // Ground without them hides nothing.
        let plain: Vec<i32> = plain(ground(70.0));
        assert_eq!(veiled(&plain.iter().map(|l| [*l; 3]).collect::<Vec<_>>(), veil), None);
        assert_eq!(super::lit(&plain, &none, WIDE), None);
    }
}
