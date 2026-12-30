//! What the official map has several points for though it is one reward, or none. Made from its own words by comparing them; the totals of the
//! game's achievements for chests lie 6 % below what is left, 11 % below what the map has.
use std::collections::HashMap;

/// `-ids`: only a step to a reward that has a point of its own. `chests id ids…`: spots that lead to the same reward, and how many chests it is.
const REWARDS: &str = include_str!("rewards.txt");

/// For a point that stands for more than itself: how many chests, and the others that it stands for. For any other of those, and for a mere step,
/// `None`.
pub fn rewards() -> HashMap<i64, Option<(u32, Vec<i64>)>> {
    let mut all = HashMap::new();
    for l in REWARDS.lines() {
        let steps = l.strip_prefix('-');
        let ids: Vec<i64> = steps.unwrap_or(l).split(' ').filter_map(|n| n.parse().ok()).collect();
        if steps.is_some() { all.extend(ids.into_iter().map(|i| (i, None))); continue }
        let [chests, id, others @ ..] = &ids[..] else { continue };
        all.extend(others.iter().map(|o| (*o, None)));
        all.insert(*id, Some((*chests as u32, others.to_vec())));
    }
    all
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_reward_has_one_point() {
        let all = super::rewards();
        let kept: Vec<_> = all.values().flatten().collect();
        assert!(kept.len() > 100 && all.len() > 400);
        assert!(kept.iter().flat_map(|k| &k.1).all(|o| all[o].is_none()));
        assert!(kept.iter().all(|k| k.0 > 1 || !k.1.is_empty()));
    }
}
