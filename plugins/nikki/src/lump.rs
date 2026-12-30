//! Dews lie two to four in one spot: nobody goes there for one of them, so a spot is one place.
use std::collections::HashMap;

/// So many metres from one to the next.
const NEXT: f64 = 5.0;

/// Which of these points lie together, each as its number in the list, the first in the order of the list.
pub fn lumps(points: &[(f64, f64, f64)]) -> Vec<Vec<usize>> {
    let cell = |p: &(f64, f64, f64)| ((p.0 / NEXT).floor() as i32, (p.1 / NEXT).floor() as i32);
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut up: Vec<usize> = (0..points.len()).collect();
    fn top(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    for (i, p) in points.iter().enumerate() {
        let (a, b) = cell(p);
        for near in (a - 1..=a + 1).flat_map(|a| (b - 1..=b + 1).map(move |b| (a, b))) {
            for &j in cells.get(&near).into_iter().flatten() {
                let q = points[j];
                if (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2) > NEXT * NEXT { continue }
                let (i, j) = (top(&mut up, i), top(&mut up, j));
                up[i.max(j)] = i.min(j);
            }
        }
        cells.entry((a, b)).or_default().push(i);
    }
    let mut all: Vec<Vec<usize>> = vec![];
    let mut at: HashMap<usize, usize> = HashMap::new();
    for i in 0..points.len() { let t = top(&mut up, i); let n = *at.entry(t).or_insert_with(|| { all.push(vec![]); all.len() - 1 }); all[n].push(i); }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_lies_together() {
        let p = [(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (4.0, 0.0, 0.0), (8.0, 0.0, 0.0), (100.0, 0.0, 9.0), (-1.0, -1.0, 0.5)];
        assert_eq!(lumps(&p), [vec![0, 2, 3, 5], vec![1], vec![4]]);
        assert!(lumps(&[]).is_empty());
    }
}
