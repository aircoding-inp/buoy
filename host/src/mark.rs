/// The program's mark, a flag on a ring on the ground: so wide and high, red, green, blue and opacity. build.rs makes the icon
/// of the .exe from the same lines.
pub fn mark(side: u32) -> Vec<u8> {
    const INK: [f32; 3] = [240.0, 205.0, 132.0];
    const FIELD: [f32; 3] = [20.0, 27.0, 32.0];
    // In a square of 24: a dark field with round corners, and on it the ring, the pole and the flag.
    let field = |x: f32, y: f32| { let d = |v: f32| (v - 12.0).abs() - 7.0; let (a, b) = (d(x).max(0.0), d(y).max(0.0)); a.hypot(b) <= 4.6 };
    let ring = |x: f32, y: f32| { let r = |a: f32, b: f32| ((x - 10.6) / a).hypot((y - 17.4) / b); r(6.2, 2.7) <= 1.0 && r(4.7, 1.4) > 1.0 };
    let pole = |x: f32, y: f32| (x - 10.6).abs() <= 0.8 && (4.8..=17.4).contains(&y);
    let flag = |x: f32, y: f32| (9.8..=17.2).contains(&x) && (4.8..=10.0).contains(&y);
    const FINE: u32 = 4;
    (0..side * side).flat_map(|i| {
        let (mut sum, mut seen) = ([0.0; 3], 0.0);
        for s in 0..FINE * FINE {
            let at = |p: u32, s: u32| (p as f32 + (s as f32 + 0.5) / FINE as f32) * 24.0 / side as f32;
            let (x, y) = (at(i % side, s % FINE), at(i / side, s / FINE));
            let c = if ring(x, y) || pole(x, y) || flag(x, y) { INK } else if field(x, y) { FIELD } else { continue };
            for (a, b) in sum.iter_mut().zip(c) { *a += b; }
            seen += 1.0;
        }
        let c = |v: f32| (v / f32::max(seen, 1.0)) as u8;
        [c(sum[0]), c(sum[1]), c(sum[2]), (seen * 255.0 / (FINE * FINE) as f32) as u8]
    }).collect()
}
