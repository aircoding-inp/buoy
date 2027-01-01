use super::*;

struct Dice(u32);
impl Dice { fn upto(&mut self, n: usize) -> usize { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as usize % n } }

/// A made-up town: houses of all sizes and brightnesses over soft hills, and some grain.
#[derive(Clone)]
struct Town { w: usize, h: usize, px: Vec<u8> }
impl Town {
    fn new(w: usize, h: usize, seed: u32) -> Town {
        let mut d = Dice(seed);
        let mut t = Town { w, h, px: (0..w * h).map(|i| (90.0 + 30.0 * ((i % w) as f32 / 37.0 + seed as f32).sin() + 25.0 * ((i / w) as f32 / 53.0).cos()) as u8).collect() };
        for _ in 0..w * h / 900 {
            let (x, y, a, b, v) = (d.upto(w), d.upto(h), 5 + d.upto(40), 5 + d.upto(40), 20 + d.upto(220));
            t.fill(x, y, a, b, |_, _| v as u8);
        }
        for p in &mut t.px { *p = p.saturating_add(d.upto(12) as u8); }
        t
    }
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, f: impl Fn(usize, usize) -> u8) {
        for j in y..(y + h).min(self.h) { for i in x..(x + w).min(self.w) { self.px[j * self.w + i] = f(i, j); } }
    }
    fn sheet(&self) -> Sheet { Sheet::new(self.w, self.h, self.px.clone(), None).unwrap() }
    fn at(&self, x: f64, y: f64) -> f64 {
        let (x, y) = ((x - 0.5).clamp(0.0, self.w as f64 - 1.001), (y - 0.5).clamp(0.0, self.h as f64 - 1.001));
        let (i, j, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let p = |a: usize, b: usize| self.px[(j + b) * self.w + i + a] as f64;
        (p(0, 0) * (1.0 - fx) + p(1, 0) * fx) * (1.0 - fy) + (p(0, 1) * (1.0 - fx) + p(1, 1) * fx) * fy
    }
    /// What a game would show of it: up in the picture is `turn` degrees clockwise from north.
    fn view(&self, x: f64, y: f64, scale: f64, turn: f64, w: usize, h: usize) -> Vec<u8> {
        let (up, right) = ((turn.to_radians().sin(), -turn.to_radians().cos()), (turn.to_radians().cos(), turn.to_radians().sin()));
        let n = scale.ceil() as usize + 1;
        (0..w * h).map(|i| {
            let mut s = 0.0;
            for v in 0..n { for u in 0..n {
                let a = ((i % w) as f64 + (u as f64 + 0.5) / n as f64 - w as f64 / 2.0) * scale;
                let b = -((i / w) as f64 + (v as f64 + 0.5) / n as f64 - h as f64 / 2.0) * scale;
                s += self.at(x + a * right.0 + b * up.0, y + a * right.1 + b * up.1);
            } }
            (s / (n * n) as f64).round() as u8
        }).collect()
    }
    /// A round minimap of it.
    fn patch(&self, x: f64, y: f64, scale: f64, turn: f64, side: usize) -> Patch {
        let r = side as f64 / 2.0;
        let mask = (0..side * side).map(|i| ((((i % side) as f64 + 0.5 - r).hypot((i / side) as f64 + 0.5 - r)) < r - 1.0) as u8).collect();
        Patch { side: side as u32, gray: self.view(x, y, scale, turn, side, side), mask }
    }
}
fn how(turns: &[f32], scales: &[f32]) -> Search { Search { turns: turns.to_vec(), scales: scales.to_vec(), ..Search::default() } }
fn at(sheet: u32, x: f64, y: f64) -> Place { Place { sheet, x, y, ..Place::default() } }
#[track_caller]
fn is_at(p: &Place, x: f64, y: f64, within: f64) { assert!((p.x - x).hypot(p.y - y) <= within, "{p:?} is not at {x}, {y}"); }

/// Every processor's own way against plain arithmetic.
#[test]
fn eight_at_once() {
    let of = |k: usize| std::array::from_fn::<i16, LANES, _>(|i| ((i * 7919 + k * 104_729) % 4001) as i16 - 2000);
    for k in 0..200 {
        let (a, b) = (of(k), of(k * 3 + 1));
        let [x, y] = [a, b].map(|v| Eight::load(&v));
        let plain = |f: &dyn Fn(usize) -> i64| (0..LANES).map(f).sum::<i64>() as f64;
        assert_eq!(x.dot(y).total(), plain(&|i| a[i] as i64 * b[i] as i64));
        assert_eq!(Eight::zero().plus(x.dot(y)).plus(y.dot(y)).total(), plain(&|i| (a[i] as i64 + b[i] as i64) * b[i] as i64));
        assert_eq!(x.times(y).dot(y).total(), plain(&|i| a[i].wrapping_mul(b[i]) as i64 * b[i] as i64));
    }
}

#[test]
fn finds_a_place_anywhere_to_a_part_of_a_pixel() {
    let t = Town::new(900, 700, 1);
    let s = t.sheet();
    for (x, y, scale, side) in [(300.3, 400.7, 1.0, 100), (611.5, 222.25, 2.0, 64), (450.0, 350.0, 1.37, 96), (120.8, 590.1, 0.8, 128)] {
        let r = locate(&[&s], &t.patch(x, y, scale, 0.0, side), &how(&[0.0], &[scale as f32]), 2);
        assert_eq!(r.len(), 1);
        is_at(&r[0], x, y, 0.3);
        assert!(r[0].score > 0.93 && r[0].runner_up < 0.5, "{:?}", r[0]);
        assert_eq!((r[0].sheet, r[0].scale, r[0].turn), (0, scale as f32 as f64, 0.0));
    }
}

#[test]
fn an_identical_picture_scores_one_also_when_darker_or_paler() {
    let t = Town::new(600, 600, 2);
    let mut p = t.patch(300.0, 300.0, 1.0, 0.0, 120);
    let find = |p: &Patch| locate(&[&t.sheet()], p, &how(&[0.0], &[1.0]), 1)[0];
    assert!(find(&p).score > 0.98, "{:?}", find(&p));
    p.gray.iter_mut().for_each(|g| *g = *g / 2 + 20);
    assert!(find(&p).score > 0.97, "{:?}", find(&p));
    is_at(&find(&p), 300.0, 300.0, 0.1);
}

#[test]
fn the_turn_tells_what_points_up() {
    let t = Town::new(700, 700, 3);
    let s = t.sheet();
    // Turned by hand, pixel by pixel: to the right on the sheet, that is east, is up in the picture.
    let (side, x0, y0) = (100, 250, 330);
    let gray = (0..side * side).map(|i| t.px[(y0 + i % side) * t.w + x0 + side - 1 - i / side]).collect();
    let r = locate(&[&s], &Patch { side: side as u32, gray, mask: vec![1; side * side] }, &how(&[0.0, 90.0, 180.0, 270.0], &[1.0]), 1);
    assert_eq!(r[0].turn, 90.0);
    is_at(&r[0], 300.0, 380.0, 0.2);
    for turn in [12.0, 137.0, 275.0, -40.0, 400.0] {
        let turns: Vec<f32> = [-60.0, -4.0, 0.0, 4.0, 90.0].iter().map(|d| turn + d).collect();
        let r = locate(&[&s], &t.patch(400.6, 300.2, 1.5, turn as f64, 80), &how(&turns, &[1.4, 1.5, 1.6]), 2);
        assert_eq!((r[0].turn, r[0].scale), (turn, 1.5), "exactly the turns and scales given");
        is_at(&r[0], 400.6, 300.2, 0.3);
    }
}

#[test]
fn near_means_within_the_radius() {
    let t = Town::new(800, 600, 4);
    let s = t.sheet();
    let p = t.patch(400.0, 300.0, 1.0, 0.0, 100);
    let search = |near: Vec<Place>, radius: f32| locate(&[&s], &p, &Search { near, radius, ..how(&[0.0], &[1.0]) }, 1);
    is_at(&search(vec![at(0, 407.0, 294.0)], 12.0)[0], 400.0, 300.0, 0.1);
    // The other members of a place do not count here.
    let odd = Place { score: f32::NAN, scale: 9.0, turn: 77.0, runner_up: 5.0, ..at(0, 407.0, 294.0) };
    is_at(&search(vec![odd], 12.0)[0], 400.0, 300.0, 0.1);
    is_at(&search(vec![at(0, 100.0, 100.0), at(0, 395.0, 300.0)], 12.0)[0], 400.0, 300.0, 0.1);
    // Out of reach: something else or nothing, but nothing outside.
    for (x, y, r) in [(420.0, 300.0, 12.0f32), (404.0, 300.0, 3.0), (400.5, 300.0, 0.0), (100.0, 500.0, 30.0)] {
        for f in search(vec![at(0, x, y)], r) { is_at(&f, x, y, r as f64 + 1e-6); assert!(f.score < 0.99); }
    }
    assert!(search(vec![at(0, 404.0, 300.0)], 3.0)[0].score < search(vec![at(0, 404.0, 300.0)], 5.0)[0].score);
    // With no radius the score is that of the very point.
    let (there, fair) = (search(vec![at(0, 401.5, 300.0)], 0.0)[0], search(vec![at(0, 400.0, 300.0)], 0.0)[0]);
    assert!((there.x, fair.x) == (401.5, 400.0) && fair.score > 0.98 && there.score < 0.85, "{there:?} {fair:?}");
    // Wherever the point lies in its cell, it is that very point that is judged, and the farther off the lower.
    let judged: Vec<(f64, f32)> = (0..45).map(|i| {
        let (x, y) = (397.75 + (i % 9) as f64 * 0.55, 298.25 + (i / 9) as f64 * 0.8);
        let f = search(vec![at(0, x, y)], 0.0);
        assert!(f.len() == 1 && (f[0].x, f[0].y) == (x, y), "{x} {y}: {f:?}");
        ((x - 400.0).hypot(y - 300.0), f[0].score)
    }).collect();
    for a in &judged { for b in &judged { assert!(a.0 > b.0 - 0.7 || a.1 > b.1, "{a:?} {b:?}"); } }
    // No other spot was searched.
    assert_eq!(search(vec![at(0, 400.0, 300.0)], 8.0)[0].runner_up, 0.0);
}

#[test]
fn several_sheets_best_first() {
    let towns = [Town::new(500, 400, 5), Town::new(600, 500, 6), Town::new(300, 300, 7)];
    let s: Vec<Sheet> = towns.iter().map(Town::sheet).collect();
    let on: Vec<&Sheet> = s.iter().collect();
    let p = towns[1].patch(222.0, 333.0, 1.2, 0.0, 90);
    let r = locate(&on, &p, &how(&[0.0], &[1.2]), 3);
    assert_eq!(r[0].sheet, 1);
    is_at(&r[0], 222.0, 333.0, 0.2);
    assert!(r.windows(2).all(|w| w[0].score >= w[1].score));
    assert!(r.iter().all(|a| r.iter().filter(|b| a.sheet == b.sheet).count() == 1), "one place for a sheet");
    let r = locate(&on, &p, &Search { near: vec![at(2, 150.0, 150.0), at(0, 200.0, 200.0), at(9, 1.0, 1.0)], radius: 40.0, ..how(&[0.0], &[1.2]) }, 3);
    assert!(!r.is_empty() && r.iter().all(|p| p.sheet != 1), "sheets that are not near stay out");
}

#[test]
fn the_runner_up_is_another_spot_of_the_same_sheet() {
    let mut t = Town::new(900, 600, 8);
    let search = |t: &Town| locate(&[&t.sheet()], &t.patch(200.0, 300.0, 1.0, 0.0, 100), &how(&[0.0], &[1.0]), 2)[0];
    let alone = search(&t);
    assert!(alone.score > 0.98 && alone.runner_up > 0.0 && alone.runner_up < 0.6, "{alone:?}");
    // The same streets once more, elsewhere.
    let first = t.clone();
    t.fill(620, 230, 140, 140, |x, y| first.px[(y - 230 + 230) * 900 + x - 620 + 130]);
    let p = search(&t);
    assert!(p.runner_up > 0.95 && p.runner_up <= p.score, "{p:?}");
    let r = locate(&[&t.sheet()], &t.patch(200.0, 300.0, 1.0, 0.0, 100), &Search { near: vec![at(0, 690.0, 300.0)], radius: 9.0, ..how(&[0.0], &[1.0]) }, 1);
    is_at(&r[0], 690.0, 300.0, 0.1);
    assert_eq!(r[0].runner_up, 0.0);
}

#[test]
fn what_is_masked_or_transparent_is_not_compared() {
    let t = Town::new(700, 700, 9);
    let mut p = t.patch(350.4, 350.0, 1.0, 0.0, 120);
    // An arrow in the middle and a sign, both glaring and both masked.
    for i in 0..120 * 120 { let (x, y) = (i % 120, i / 120); if (45..75).contains(&x) && (45..75).contains(&y) || (20..40).contains(&x) && (70..95).contains(&y) { p.gray[i] = 255 * ((x / 3 + y / 3) % 2) as u8; p.mask[i] = 0; } }
    let r = locate(&[&t.sheet()], &p, &how(&[0.0], &[1.0]), 1);
    is_at(&r[0], 350.4, 350.0, 0.2);
    assert!(r[0].score > 0.95, "{:?}", r[0]);
    // A sewer: only a bent corridor is there, the rest is transparent and full of rubbish.
    let there = |x: usize, y: usize| (330..372).contains(&x) && y > 250 || (330..560).contains(&x) && (250..290).contains(&y);
    let mut d = Dice(3);
    let gray: Vec<u8> = (0..700 * 700).map(|i| if there(i % 700, i / 700) { t.px[i] } else { d.upto(256) as u8 }).collect();
    let mask: Vec<u8> = (0..700 * 700).map(|i| if there(i % 700, i / 700) { 255 } else { 0 }).collect();
    let s = Sheet::new(700, 700, gray, Some(&mask)).unwrap();
    let r = locate(&[&s], &t.patch(360.0, 280.0, 1.0, 0.0, 120), &how(&[0.0], &[1.0]), 1);
    is_at(&r[0], 360.0, 280.0, 0.3);
    assert!(r[0].score > 0.9, "{:?}", r[0]);
}

#[test]
fn at_the_edge_of_the_sheet_a_part_is_enough() {
    let t = Town::new(500, 500, 10);
    for (x, y) in [(12.0, 250.0), (490.0, 488.0)] {
        let mut p = t.patch(x, y, 1.0, 0.0, 100);
        for i in 0..100 * 100 { let (u, v) = (x + (i % 100) as f64 - 49.5, y + (i / 100) as f64 - 49.5); if u < 0.0 || v < 0.0 || u > 500.0 || v > 500.0 { p.gray[i] = 30; } }
        let r = locate(&[&t.sheet()], &p, &how(&[0.0], &[1.0]), 1);
        is_at(&r[0], x, y, 0.4);
    }
}

#[test]
fn the_number_of_threads_changes_nothing() {
    let t = Town::new(700, 500, 11);
    let s = [t.sheet(), Town::new(300, 600, 12).sheet()];
    let on = [&s[0], &s[1]];
    let p = t.patch(400.0, 300.0, 1.3, 20.0, 80);
    let whole = how(&[0.0, 10.0, 20.0, 30.0], &[1.2, 1.3]);
    let near = Search { near: vec![at(0, 390.0, 305.0), at(1, 200.0, 200.0)], radius: 200.0, ..whole.clone() };
    let v = t.view(350.0, 250.0, 0.7, 0.0, 800, 450);
    let one = (locate(&on, &p, &whole, 1), locate(&on, &p, &near, 1), align(&on, (800, 450, &v), &[], 1));
    for n in [0, 2, 3, 8, 8, 8] {
        assert_eq!(one, (locate(&on, &p, &whole, n), locate(&on, &p, &near, n), align(&on, (800, 450, &v), &[], n)), "{n} threads");
    }
}

#[test]
fn odd_input_does_no_harm() {
    let t = Town::new(300, 200, 13);
    let s = t.sheet();
    let p = t.patch(150.0, 100.0, 1.0, 0.0, 64);
    let fine = how(&[0.0], &[1.0]);
    assert!(Sheet::new(0, 5, vec![], None).is_none() && Sheet::new(2, 2, vec![1; 3], None).is_none() && Sheet::new(2, 2, vec![1; 4], Some(&[1])).is_none() && Sheet::new(usize::MAX, 2, vec![], None).is_none());
    // Pictures
    for bad in [Patch::default(), Patch { side: 64, ..Patch::default() }, Patch { side: u32::MAX, ..p.clone() }, Patch { mask: vec![0; 64 * 64], ..p.clone() }, Patch { gray: vec![0; 64 * 64], ..p.clone() }, Patch { side: 1, gray: vec![9], mask: vec![1] }] {
        assert!(locate(&[&s], &bad, &fine, 2).is_empty());
    }
    let mut few = Patch { mask: vec![0; 64 * 64], ..p.clone() };
    few.mask[..40].fill(1);
    locate(&[&s], &few, &fine, 2);
    // Searches
    let odd = [f32::NAN, f32::INFINITY, -f32::INFINITY, 0.0, -1.0, 1e-30, 1e30, 1e9, 1e-3, 50.0];
    assert!(locate(&[&s], &p, &how(&[], &[1.0]), 1).is_empty() && locate(&[&s], &p, &how(&[0.0], &[]), 1).is_empty() && locate(&[], &p, &fine, 1).is_empty());
    assert!(locate(&[&s], &p, &how(&[f32::NAN], &[1.0]), 1).is_empty());
    let r = locate(&[&s], &p, &how(&[f32::NAN, 0.0, f32::INFINITY], &[f32::NAN, 1.0, 0.0, -2.0, f32::INFINITY]), 1);
    is_at(&r[0], 150.0, 100.0, 0.2);
    for v in odd {
        locate(&[&s], &p, &how(&[v], &[1.0]), 1);
        locate(&[&s], &p, &how(&[0.0], &[v]), 1);
        for w in [f32::NAN, f32::INFINITY, -1.0, 0.0, 50.0] { locate(&[&s], &p, &Search { near: vec![at(0, v as f64, 100.0), at(0, 100.0, v as f64)], radius: w, ..fine.clone() }, 1); }
        for q in locate(&[&s], &p, &Search { near: vec![at(0, 150.0, 100.0)], radius: v, ..fine.clone() }, 1) { assert!(q.x.is_finite() && q.y.is_finite() && q.score.is_finite()); }
        let near = [Place { scale: v as f64, ..at(0, 100.0, 100.0) }, Place { scale: 1.0, ..at(0, v as f64, 100.0) }, Place { scale: 1.0, score: v, ..at(7, 1.0, 1.0) }];
        align(&[&s], (160, 90, &t.view(150.0, 100.0, 1.0, 0.0, 160, 90)), &near, 1);
    }
    assert!(locate(&[&s], &p, &Search { near: vec![at(0, f64::NAN, 1.0)], radius: 9.0, ..fine.clone() }, 1).is_empty(), "nowhere is not everywhere");
    // Sheets: tiny ones, flat ones, empty ones
    for (w, h) in [(1, 1), (2, 1), (1, 300), (3, 3), (17, 40), (40, 40)] {
        let small = Sheet::new(w, h, (0..w * h).map(|i| (i * 91) as u8).collect(), None).unwrap();
        locate(&[&small], &p, &how(&[0.0, 30.0], &[0.3, 1.0]), 2);
        align(&[&small], (64, 64, &p.gray), &[], 2);
    }
    let flat = Sheet::new(300, 200, vec![77; 300 * 200], None).unwrap();
    let gone = Sheet::new(300, 200, t.px.clone(), Some(&[0; 300 * 200])).unwrap();
    assert!(locate(&[&flat, &gone], &p, &fine, 1).is_empty());
    assert!(align(&[&flat, &gone], (64, 64, &p.gray), &[], 1).is_empty());
    for (w, h, n) in [(0, 0, 0), (5, 0, 0), (10, 10, 99), (1, 1, 1), (2000, 1, 2000), (usize::MAX, 3, 5)] { align(&[&s], (w, h, &vec![7; n]), &[], 1); }
}

#[test]
fn a_big_map_is_found_at_any_scale_under_its_signs() {
    let t = Town::new(2000, 1400, 14);
    let s = t.sheet();
    for (x, y, scale) in [(700.0, 800.0, 0.45), (1100.3, 650.8, 1.0), (1000.0, 700.0, 1.62), (1500.0, 420.0, 0.77)] {
        let (w, h) = (960, 540);
        let mut v = t.view(x, y, scale, 0.0, w, h);
        let mut d = Dice(5);
        for _ in 0..40 { let (a, b, c) = (d.upto(w - 30), d.upto(h - 30), d.upto(200)); for i in 0..900 { v[(b + i / 30) * w + a + i % 30] = if (i % 30 / 5 + i / 150) % 2 == 0 { 250 } else { c as u8 }; } }
        let corner = |p: &Place| (((p.x - x) - (p.scale - scale) * w as f64 / 2.0) / scale).hypot(((p.y - y) - (p.scale - scale) * h as f64 / 2.0) / scale);
        let r = align(&[&s], (w, h, &v), &[], 2);
        assert!(corner(&r[0]) < 1.0 && r[0].score > 0.7 && r[0].turn == 0.0, "{:?}, corner off by {}", r[0], corner(&r[0]));
        // Moved by a third of the frame and zoomed since; then with a last answer that is quite wrong.
        for last in [Place { x: x + 0.33 * w as f64 * scale, scale: scale * 1.2, ..r[0] }, Place { x: 100.0, y: 100.0, scale: 3.0, ..r[0] }] {
            let again = align(&[&s], (w, h, &v), &[last], 2);
            assert!(corner(&again[0]) < 1.0, "{:?}", again[0]);
        }
    }
    let other = Town::new(960, 540, 99);
    assert!(align(&[&s], (960, 540, &other.px), &[], 2).iter().all(|p| p.score < 0.4));
}

#[test]
fn one_map_of_many_is_found_when_nothing_is_known() {
    let towns: Vec<Town> = (0..5).map(|i| Town::new(1500 + 200 * i, 1400, 30 + i as u32)).collect();
    let sheets: Vec<Sheet> = towns.iter().map(Town::sheet).collect();
    let on: Vec<&Sheet> = sheets.iter().collect();
    for (n, x, y, scale) in [(3, 700.0, 800.0, 0.45), (0, 800.3, 650.8, 1.3), (4, 1500.0, 420.0, 0.77)] {
        let v = towns[n].view(x, y, scale, 0.0, 960, 540);
        let r = survey(&on, (960, 540, &v), &[], (0.35, 1.8), 2);
        assert!(r[0].sheet == n as u32 && r[0].score > 0.8 && (r[0].scale / scale - 1.0).abs() < 0.01 && r.get(1).is_none_or(|o| o.score < 0.5), "{r:?}");
        is_at(&r[0], x, y, 2.0);
        assert_eq!(r, survey(&on, (960, 540, &v), &[], (0.35, 1.8), 7));
        // Moved since; then with a last answer on another map.
        let moved = survey(&on, (960, 540, &v), &[Place { x: x - 150.0, scale: scale * 1.1, ..r[0] }], (0.35, 1.8), 2);
        assert!(moved.len() == 1 && moved[0].sheet == n as u32, "{moved:?}");
        is_at(&moved[0], x, y, 2.0);
        assert_eq!(r, survey(&on, (960, 540, &v), &[Place { sheet: (n as u32 + 1) % 5, ..r[0] }], (0.35, 1.8), 2));
    }
    // Two thirds of it lie beyond the edge.
    assert!(survey(&on, (960, 540, &towns[1].view(-160.0, 700.0, 1.0, 0.0, 960, 540)), &[], (0.8, 1.2), 2).iter().all(|p| p.score < 0.5));
    for (least, most) in [(0.0, 1.0), (f64::NAN, 1.0), (2.0, 1.0), (1.0, f64::INFINITY), (1e-9, 1e-9), (1e9, 1e9)] { survey(&on[..1], (960, 540, &towns[0].px[..960 * 540]), &[], (least, most), 1); }
    assert!(survey(&on, (0, 0, &[]), &[], (0.5, 1.0), 1).is_empty() && survey(&[], (960, 540, &towns[0].px[..960 * 540]), &[], (0.5, 1.0), 1).is_empty());
}

#[test]
fn a_large_sheet_takes_a_third_of_its_pixels() {
    let s = Sheet::new(6144, 4096, vec![9; 6144 * 4096], None).unwrap();
    assert!(s.bytes() < 8_500_000, "{}", s.bytes());
}

/// An empty screen with one dark box in its corner is no map, however much the rim of the box is like a shore.
#[test]
fn a_screen_with_hardly_anything_on_it_is_no_map() {
    let sea = |boxes: &[[usize; 4]]| { let mut t = Town { w: 1600, h: 1200, px: vec![70; 1600 * 1200] }; for &[x, y, w, h] in boxes { t.fill(x, y, w, h, |_, _| 15); } t };
    let (shore, town) = (sea(&[[500, 300, 60, 130]]), Town::new(1600, 1200, 5));
    let sheets = [shore.sheet(), town.sheet()];
    let on: Vec<&Sheet> = sheets.iter().collect();
    // All of the box, and a corner of it.
    for (x, y) in [(960.0, 560.0), (1020.0, 630.0)] {
        let empty = shore.view(x, y, 1.0, 0.0, 960, 540);
        for near in [vec![], vec![Place { scale: 1.0, score: 0.8, ..at(0, x, y) }]] { assert_eq!(survey(&on, (960, 540, &empty), &near, (0.7, 1.4), 2), vec![]); }
    }
    let r = survey(&on, (960, 540, &town.view(800.0, 600.0, 1.0, 0.0, 960, 540)), &[], (0.7, 1.4), 2);
    assert!(r[0].sheet == 1 && r[0].score > 0.9, "{r:?}");
}
