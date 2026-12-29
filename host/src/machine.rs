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
