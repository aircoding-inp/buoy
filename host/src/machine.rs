//! What this PC is, as far as it makes a difference to the program, and how much of it the program uses. No number that names this
//! very PC, and no name of a person.

#[cfg(windows)]
#[path = "machine/windows.rs"]
mod made;
#[cfg(target_os = "android")]
#[path = "machine/android.rs"]
mod made;

pub use made::*;

#[cfg(all(test, windows))]
mod tests {
    /// Short work after a sleep too, and nothing for the sleep.
    #[test]
    fn a_threads_time_is_what_it_worked() {
        // The same work each time. Other programs only make a piece longer, so the shortest one is the least that each has cost.
        let work = |n: u64| { let mut x = 1u64; for i in 0..n { x = std::hint::black_box(x.wrapping_mul(31) ^ i); } };
        let (from, mut passed, mut least) = (super::cpu(), 0.0, f64::MAX);
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(3));
            let t = std::time::Instant::now();
            work(400_000);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            (passed, least) = (passed + ms, ms.min(least));
        }
        let told = (super::cpu() - from) as f64 / 1e6;
        assert!(told > least * 40.0 * 0.5 && told < passed * 1.15, "{told:.1} ms, between {:.1} and {passed:.1}", least * 40.0);
    }
    #[test]
    fn what_this_pc_is() {
        let t = super::about();
        println!("{t}");
        assert!(t.starts_with("windows ") && t.contains("\nprocessor ") && !t.contains('?'), "{t}");
        let (cpu, memory) = super::load();
        assert!(memory > 1 << 20 && cpu < 3_600_000);
        assert!(super::ahead_of_utc_ms().abs() <= 14 * 3_600_000);
    }
}
