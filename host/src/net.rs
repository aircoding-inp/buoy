//! Fetches over HTTPS with what the system brings along.

#[cfg(windows)]
#[path = "net/windows.rs"]
mod made;
#[cfg(target_os = "android")]
#[path = "net/android.rs"]
mod made;

pub use made::Https;

/// More belongs to no plugin, and it has to fit into the memory.
const MOST: u64 = 64 << 20;
/// A server that sends less than this in a second is given up, after it had some time to begin.
const SLOW: u64 = 8 << 10;
const BEGIN: std::time::Duration = std::time::Duration::from_secs(20);
const SILENT_MS: i32 = 15_000;
/// Until there is an answer to what was sent: it goes through several hands.
const ANSWER_MS: i32 = 60_000;
/// Of an answer to what was sent.
const SHORT: usize = 4 << 10;
/// How much is handed over at a time.
const PART: usize = 32 << 10;
