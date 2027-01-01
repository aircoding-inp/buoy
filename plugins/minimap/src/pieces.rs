//! In which order the pieces of the small map are opened: what is opened and not there yet is fetched, so those around the player come first.

#[derive(Default)]
pub struct Pieces { order: Vec<usize>, first: usize, all: usize, /// Those that can be searched, by number: the sheets lie in this order.
    pub there: Vec<usize>, /// Those that may never come: nobody waits for them.
    late: Vec<usize> }

impl Pieces {
    pub fn new(all: usize, mut first: Vec<usize>, late: Vec<usize>) -> Pieces {
        first.sort_unstable();
        first.dedup();
        let rest: Vec<usize> = (0..all).filter(|i| !first.contains(i)).collect();
        Pieces { first: first.len(), order: first.into_iter().chain(rest).collect(), all, there: vec![], late }
    }
    pub fn is_empty(&self) -> bool { self.order.is_empty() }
    fn done(&self, i: usize) -> bool { self.there.contains(&i) || self.late.contains(&i) }
    pub fn begun(&self) -> bool { self.order[..self.first].iter().all(|i| self.done(*i)) }
    pub fn all(&self) -> bool { (0..self.all).all(|i| self.done(i)) }
    /// Opens what is not there yet, the rest as soon as the first are there: whoever has all of them on his disk hears of no file that comes.
    /// Whether there are more now.
    pub fn open(&mut self, mut open: impl FnMut(usize) -> bool) -> bool {
        let before = self.there.len();
        for part in [0..self.first, self.first..self.order.len()] {
            for &i in &self.order[part] { if !self.there.contains(&i) && open(i) { self.there.push(i); } }
            if !self.begun() { break }
        }
        self.there.sort_unstable();
        self.there.len() > before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first program that opened them one after the other knew only the first map of whoever had played before.
    #[test]
    fn all_on_the_disk_are_there_at_once() {
        let mut p = Pieces::new(5, vec![3], vec![]);
        assert!(p.open(|_| true) && p.all());
        assert_eq!(p.there, [0, 1, 2, 3, 4]);
        assert!(!p.open(|_| panic!("open already")));
    }
    #[test]
    fn those_around_him_are_fetched_before_the_others() {
        let (mut p, mut asked) = (Pieces::new(4, vec![2, 2], vec![]), vec![]);
        assert!(!p.open(|i| { asked.push(i); false }) && !p.begun());
        assert!(p.open(|i| { asked.push(i); i == 2 }) && p.begun() && !p.all());
        assert_eq!((asked, &p.there[..]), (vec![2, 2, 0, 1, 3], &[2][..]));
        assert!(p.open(|_| true) && p.all());
    }
    /// One picture of a new region that nobody had took the place away in all others.
    #[test]
    fn nobody_waits_for_one_that_may_never_come() {
        let mut p = Pieces::new(4, vec![0], vec![2]);
        assert!(p.open(|i| i == 0) && !p.all());
        assert!(p.open(|i| i != 2) && p.all());
        assert_eq!(p.there, [0, 1, 3]);
        assert!(p.open(|i| i == 2) && p.all(), "once it has come it is there like any other");
        assert_eq!(p.there, [0, 1, 2, 3]);
    }
}
