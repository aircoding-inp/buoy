//! Wakes a thread, at once or after a while that is kept to the millisecond.

use std::time::Duration;

#[cfg(windows)]
pub use made::Bell;

#[cfg(windows)]
mod made {
    use super::Duration;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::Win32::{Foundation::HANDLE, System::Threading::*};

    /// Wakes one thread; a ring while nobody waits is not lost.
    pub struct Bell { rung: OwnedHandle, timer: OwnedHandle }

    impl Bell {
        pub fn new() -> Result<Bell, String> {
            // The usual ways to wait are up to 15 ms late, too much for a clock of captures.
            // SAFETY: both are new, and closed by their owner alone.
            unsafe {
                let own = |h: windows::core::Result<HANDLE>| h.map(|h| OwnedHandle::from_raw_handle(h.0)).map_err(|e| e.to_string());
                Ok(Bell { rung: own(CreateEventW(None, false, false, None))?, timer: own(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0))? })
            }
        }
        pub fn ring(&self) {
            // SAFETY: it lives as long as this.
            let _ = unsafe { SetEvent(HANDLE(self.rung.as_raw_handle())) };
        }
        /// None: until it rings.
        pub fn handle(&self) -> HANDLE { HANDLE(self.rung.as_raw_handle()) }
        pub fn wait(&self, most: Option<Duration>) {
            let both = [HANDLE(self.rung.as_raw_handle()), HANDLE(self.timer.as_raw_handle())];
            // SAFETY: both live as long as this. A negative time counts from now, in steps of 100 ns.
            unsafe {
                let timed = most.is_some_and(|m| SetWaitableTimer(both[1], &-(m.as_nanos() as i64 / 100), 0, None, None, false).is_ok());
                WaitForMultipleObjects(&both[..1 + timed as usize], false, INFINITE);
            }
        }
    }
}

/// Wakes one thread; a ring while nobody waits is not lost.
#[cfg(not(windows))]
pub struct Bell { rung: std::sync::Mutex<bool>, waits: std::sync::Condvar }

#[cfg(not(windows))]
impl Bell {
    pub fn new() -> Result<Bell, String> { Ok(Bell { rung: Default::default(), waits: Default::default() }) }
    pub fn ring(&self) { *self.rung.lock().unwrap_or_else(|e| e.into_inner()) = true; self.waits.notify_one(); }
    /// None: until it rings.
    pub fn wait(&self, most: Option<Duration>) {
        let rung = self.rung.lock().unwrap_or_else(|e| e.into_inner());
        let mut rung = match most {
            None => self.waits.wait_while(rung, |r| !*r).unwrap_or_else(|e| e.into_inner()),
            Some(m) => self.waits.wait_timeout_while(rung, m, |r| !*r).unwrap_or_else(|e| e.into_inner()).0,
        };
        *rung = false;
    }
}
