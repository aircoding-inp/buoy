//! Android.

use crate::java::{Arg, side};
use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::atomic::AtomicIsize;

/// Android, the phone's kind, its processor, memory and screen, and how the last run ended; a line each.
pub fn about() -> String { side("about", &[]).unwrap_or_else(|e| format!("android ? {e}")) }

fn time_of(clock: libc::clockid_t) -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: a place to write to.
    if unsafe { libc::clock_gettime(clock, &mut t) } == 0 { t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64 } else { u64::MAX / 2 }
}
/// Nanoseconds this thread has run.
pub fn cpu() -> u64 { time_of(libc::CLOCK_THREAD_CPUTIME_ID) }

pub fn ahead_of_utc_ms() -> i64 {
    // SAFETY: places to read from and write to.
    unsafe { let t = libc::time(std::ptr::null_mut()); let mut l = std::mem::zeroed::<libc::tm>(); if libc::localtime_r(&t, &mut l).is_null() { 0 } else { l.tm_gmtoff as i64 * 1000 } }
}

/// How long this program has kept a core busy in all, in milliseconds, and its memory in bytes.
pub fn load() -> (u64, u64) {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|t| t.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0);
    // SAFETY: a plain call.
    (time_of(libc::CLOCK_PROCESS_CPUTIME_ID) / 1_000_000, pages * unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64)
}

/// How many bytes can still be written where this folder lies.
pub fn free(at: &Path) -> Option<u64> {
    let at = std::ffi::CString::new(at.to_str()?).ok()?;
    // SAFETY: a name that ends, and a place to write to.
    unsafe { let mut s = std::mem::zeroed::<libc::statvfs>(); (libc::statvfs(at.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64) }
}

/// A fault that is not Rust's belongs to Java's own handlers; Android says at the next start why the last run ended, see `about`.
pub fn on_crash(_: &'static AtomicIsize) {}

/// Whether a run that did not end as it should fell. Android ends programs in the background whenever it likes; what it calls a crash is one.
pub fn fell() -> bool { side("fell", &[]).unwrap_or(false) }

/// How the game's picture is.
pub fn window(_: isize) -> String { side("window", &[]).unwrap_or_default() }

/// Offers the file to other programs, as Android has no folders that players look into.
pub fn reveal(file: &Path) { let _ = side::<()>("reveal", &[Arg::S(&file.to_string_lossy())]); }

/// A file that nobody else has locked, and that is locked as long as it is open.
pub fn alone(at: &Path) -> std::io::Result<File> { let f = OpenOptions::new().write(true).create(true).truncate(false).open(at)?; f.try_lock()?; Ok(f) }
/// A file that is written at its end, and by nobody else as long as it is open.
pub fn append(at: &Path) -> std::io::Result<File> { let f = OpenOptions::new().append(true).create(true).open(at)?; f.try_lock()?; Ok(f) }
/// Whether it is being written now.
pub fn appended(at: &Path) -> bool { OpenOptions::new().append(true).open(at).is_ok_and(|f| f.try_lock().is_err()) }
pub fn number_of(f: &File) -> isize { std::os::fd::AsRawFd::as_raw_fd(f) as isize }
/// Android lets no other program into this one's folder, and makes no copy of it elsewhere (`allowBackup`).
pub fn lock(b: &[u8]) -> Result<Vec<u8>, String> { Ok(b.to_vec()) }
pub fn unlock(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }
