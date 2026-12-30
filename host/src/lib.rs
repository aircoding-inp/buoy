//! The host: it knows no game. docs/plan.md says why it is built this way, interface/ what plugins see of it.

pub mod atlas;
pub mod bell;
pub mod community;
pub mod contract;
pub mod cut;
pub mod draw;
pub mod files;
pub mod home;
pub mod host;
pub mod hub;
#[cfg(target_os = "android")]
pub mod java;
pub mod jpeg;
pub mod journal;
pub mod keys;
#[cfg(windows)]
pub mod live;
#[cfg(target_os = "android")]
#[path = "live/android.rs"]
pub mod live;
pub mod machine;
pub mod make;
pub mod manifest;
pub mod mark;
pub mod moments;
mod motion;
pub mod net;
pub mod overlay;
pub mod github;
pub mod origins;
pub mod package;
pub mod page;
pub mod picture;
pub mod plugin;
pub mod program;
pub mod recording;
pub mod route;
pub mod seal;
pub mod sheets;
pub mod shop;
pub mod stock;
pub mod store;
#[cfg(windows)]
pub mod window;
pub mod words;
