//! In which order to visit many places: a short way that begins at the first of them, and ends anywhere or goes round.

/// Up to this many nodes the best order is found outright, in about a million steps.
const EXACT: usize = 12;
/// A kick costs so many steps as there are pairs of nodes, and there are no more than this: of 121 nodes 41 kicks instead of 150 take a third of the
/// time and make the way 0.7 % longer.
const STEPS: usize = 600_000;
/// The page may ask for more at once than the guide ever does.
const MANY: usize = 200;
/// What a way has to be shorter by: less is only how the numbers were added up, and would never come to an end.
const LESS: f64 = 1e-6;

/// `cost`: n x n, from the row to the column; node 0 is the beginning. The order of the others. `kicks`: how often a good order is
/// disturbed and mended again, to find a better one. `round`: it goes back to the beginning.
pub fn order(cost: &[f64], n: usize, kicks: usize, round: bool) -> Vec<usize> { if n <= EXACT { exactly(cost, n, round) } else { nearly(cost, n, kicks, round) } }

/// Held and Karp: for every set of places and every last one of them the cheapest way.
fn exactly(cost: &[f64], n: usize, round: bool) -> Vec<usize> {
    let m = n - 1;
    if m == 0 { return vec![]; }
    let mut best = vec![(f64::INFINITY, usize::MAX); (1 << m) * m];
    for last in 0..m { best[(1 << last) * m + last].0 = cost[last + 1]; }
    for set in 1..1usize << m {
        for last in (0..m).filter(|l| set & 1 << l != 0) {
            let so_far = best[set * m + last].0;
            for next in (0..m).filter(|x| set & 1 << x == 0) {
                let (to, c) = (&mut best[(set | 1 << next) * m + next], so_far + cost[(last + 1) * n + next + 1]);
                if c < to.0 { *to = (c, last); }
            }
        }
    }
    let mut set = (1usize << m) - 1;
    let whole = |last: usize| best[set * m + last].0 + if round { cost[(last + 1) * n] } else { 0.0 };
    let mut last = (0..m).min_by(|&a, &b| whole(a).total_cmp(&whole(b))).unwrap_or(0);
    let mut path = vec![];
    while last != usize::MAX {
        path.push(last + 1);
        let before = best[set * m + last].1;
        set &= !(1 << last);
        last = before;
    }
    path.reverse();
    path
}

fn nearly(cost: &[f64], n: usize, kicks: usize, round: bool) -> Vec<usize> {
    let c = |a: usize, b: usize| cost[a * n + b];
    let end = round.then_some(0);
    let total = |p: &[usize]| p.windows(2).map(|w| c(w[0], w[1])).sum::<f64>() + p.last().zip(end).map_or(0.0, |(&a, b)| c(a, b));
    // The one that costs least is put in where it does; of so many that this would take long, one after the other.
    let look = if n > MANY { 1 } else { n };
    let mut path = vec![0];
    let mut rest: Vec<usize> = (1..n).collect();
    while !rest.is_empty() {
        let mut best = (f64::INFINITY, 0, 0);
        for (r, &node) in rest.iter().enumerate().take(look) {
            for at in 1..=path.len() {
                let before = path[at - 1];
                let more = c(before, node) + path.get(at).copied().or(end).map_or(0.0, |after| c(node, after) - c(before, after));
                if more < best.0 { best = (more, r, at); }
            }
        }
        let node = rest.swap_remove(best.1);
        path.insert(best.2, node);
    }
    mend(&mut path, &c, end);
    let (mut now, mut now_cost) = (path.clone(), total(&path));
    let mut best = now_cost;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut any = |below: usize| {
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for _ in 0..kicks.min(STEPS / (n * n)) {
        // Two stretches change places: that is what `mend` cannot undo in one step.
        let i = 1 + any(n - 2);
        let j = i + 1 + any(n - 1 - i);
        let k = j + 1 + any(n - j);
        let mut next = [&now[..i], &now[j..k], &now[i..j], &now[k..]].concat();
        mend(&mut next, &c, end);
        let cost = total(&next);
        // One that is a little worse is still a base to go on from, or there would be no way out of a dead end.
        if cost < now_cost + 0.02 * best {
            (now_cost, now) = (cost, next);
            if cost < best - LESS { best = cost; path.clone_from(&now); }
        }
    }
    path.remove(0);
    path
}

/// Turns stretches round and moves up to three neighbours elsewhere, until neither helps.
/// `end`: where it goes after the last one, if it goes anywhere.
fn mend(path: &mut Vec<usize>, c: &impl Fn(usize, usize) -> f64, end: Option<usize>) {
    let n = path.len();
    loop {
        let mut better = false;
        for i in 1..n {
            // What the stretch itself costs more the other way round: nothing where both ways cost the same.
            let mut turned = 0.0;
            for j in i + 1..n {
                turned += c(path[j], path[j - 1]) - c(path[j - 1], path[j]);
                let after = path.get(j + 1).copied().or(end);
                let old = c(path[i - 1], path[i]) + after.map_or(0.0, |a| c(path[j], a));
                let new = c(path[i - 1], path[j]) + after.map_or(0.0, |a| c(path[i], a)) + turned;
                if new < old - LESS { path[i..=j].reverse(); turned = -turned; better = true; }
            }
        }
        for long in 1..=3 {
            let mut i = 1;
            while i + long <= n {
                let (first, last, before) = (path[i], path[i + long - 1], path[i - 1]);
                let saved = c(before, first) + path.get(i + long).copied().or(end).map_or(0.0, |after| c(last, after) - c(before, after));
                let back: f64 = path[i..i + long].windows(2).map(|w| c(w[1], w[0]) - c(w[0], w[1])).sum();
                let mut best = (-LESS, 0, false);
                for at in (0..n).filter(|&p| p + 1 < i || p >= i + long) {
                    let (a, b) = (path[at], path.get(at + 1).copied().or(end));
                    for turned in [false, true] {
                        let (head, tail) = if turned { (last, first) } else { (first, last) };
                        let more = c(a, head) + b.map_or(0.0, |b| c(tail, b) - c(a, b)) - saved + if turned { back } else { 0.0 };
                        if more < best.0 { best = (more, at, turned); }
                    }
                }
                if best.0 < -LESS {
                    let mut part: Vec<usize> = path.drain(i..i + long).collect();
                    if best.2 { part.reverse(); }
                    let at = if best.1 < i { best.1 + 1 } else { best.1 + 1 - long };
                    path.splice(at..at, part);
                    better = true;
                }
                i += 1;
            }
        }
        if !better { return; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places on a plane, scattered but always the same.
    fn plane(n: usize, seed: u64) -> Vec<f64> {
        let mut s = seed;
        let mut any = || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 40) as f64 / 65536.0 };
        let at: Vec<(f64, f64)> = (0..n).map(|_| (any(), any())).collect();
        at.iter().flat_map(|a| at.iter().map(move |b| (a.0 - b.0).hypot(a.1 - b.1))).collect()
    }
    fn long(cost: &[f64], n: usize, path: &[usize]) -> f64 {
        let mut all = path.to_vec(); all.sort();
        assert_eq!(all, (1..n).collect::<Vec<_>>(), "every place once");
        path.iter().fold((0.0, 0), |(sum, at), &to| (sum + cost[at * n + to], to)).0
    }
    fn best(cost: &[f64], n: usize, at: usize, left: &mut Vec<usize>, round: bool) -> f64 {
        if left.is_empty() { return if round { cost[at * n] } else { 0.0 }; }
        (0..left.len()).map(|i| { let to = left.remove(i); let c = cost[at * n + to] + best(cost, n, to, left, round); left.insert(i, to); c }).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn short_ways_are_the_best_and_long_ones_come_close() {
        for seed in 1..=8 {
            let c = plane(8, seed);
            // A round too, and where the way back costs more than the way there.
            let steep: Vec<f64> = (0..EXACT * EXACT).map(|i| plane(EXACT, seed)[i] + if i / EXACT > i % EXACT { 60.0 } else { 0.0 }).collect();
            for round in [false, true] {
                let whole = |c: &[f64], n: usize, p: &[usize]| long(c, n, p) + if round { c[p[p.len() - 1] * n] } else { 0.0 };
                let b = best(&c, 8, 0, &mut (1..8).collect(), round);
                assert!((whole(&c, 8, &exactly(&c, 8, round)) - b).abs() < 1e-9);
                for c in [&plane(EXACT, seed), &steep] { assert!(whole(c, EXACT, &nearly(c, EXACT, 150, round)) <= 1.02 * whole(c, EXACT, &exactly(c, EXACT, round)), "{seed} {round}"); }
            }
        }
        for n in 1..=3 { let c = plane(n, 9); assert_eq!(order(&c, n, 15, true).len(), n - 1); }
    }
}
