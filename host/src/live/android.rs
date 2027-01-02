//! The phone's screen: the game's picture comes from Android's own way to record it, which the player has allowed, and the overlay is
//! a window of our own that lets every touch through.
//!
//! Where only the game is recorded, the picture is free of what we draw. Where the whole screen is, it is not: then nothing is drawn
//! where a plugin reads.

#[path = "phone/show.rs"]
pub mod show;

use crate::host::Source;
use crate::hub::Game;
use crate::java::{Arg, Thing, memory, side};
use crate::journal::Journal;
use crate::manifest::Window;
use crate::picture::{Picture, Rect};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};

pub type Number = isize;
/// Where the game's window lies on the screen: on a phone it is the screen.
pub fn game_at() -> Option<Rect> { None }

/// How the game lies on the screen, and whether what we draw is in the pictures.
#[derive(Default)]
pub struct Sight { game: Mutex<Option<(Number, Rect)>>, whole: AtomicBool }
impl Sight {
    /// On a phone there is nothing to write down of it.
    pub fn new(_: Journal) -> Sight { Sight::default() }
    fn at(&self) -> MutexGuard<'_, Option<(Number, Rect)>> { self.game.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn game(&self) -> Option<(Number, Rect)> { *self.at() }
    /// None: it cannot be seen now.
    pub fn set_game(&self, to: Option<(Number, Rect)>) { *self.at() = to; }
    pub fn sees_us(&self) -> bool { self.whole.load(Relaxed) }
}

/// Which of these games are on this phone.
pub fn there(games: &[&Window]) -> Vec<bool> { games.iter().map(|g| side("there", &[Arg::Ss(&g.apps)]).unwrap_or(false)).collect() }

pub struct Screen { sight: Arc<Sight>, size: (u32, u32) }
impl Screen { pub fn new(sight: Arc<Sight>) -> Screen { Screen { sight, size: (0, 0) } } }

/// Held while a picture is read: until then Java may not throw it away.
static READS: Mutex<()> = Mutex::new(());
pub fn reads() -> MutexGuard<'static, ()> { READS.lock().unwrap_or_else(|e| e.into_inner()) }

impl Source for Screen {
    fn game(&mut self, _: u64) -> (Game, (u32, u32)) {
        // 0: nothing is recorded; 1: something else is in front; 2: the game is. Then whether the whole screen is recorded, and the size.
        let s: Vec<i32> = side("screen", &[]).unwrap_or_default();
        let [how, whole, w, h] = s[..] else { return (Game::Gone, self.size) };
        if self.sight.whole.swap(whole != 0, Relaxed) != (whole != 0) { show::again(); }
        if how == 0 { self.sight.set_game(None); return (Game::Gone, self.size); }
        self.size = (w as u32, h as u32);
        let front = how == 2;
        self.sight.set_game(front.then_some((1, Rect { x: 0, y: 0, w: w as u32, h: h as u32 })));
        (if front { Game::Front } else { Game::Covered }, self.size)
    }
    fn take(&mut self, _: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let _held = reads();
        let b: Thing = side::<Option<Thing>>("frame", &[Arg::I(self.size.0 as i32), Arg::I(self.size.1 as i32)]).ok()??;
        let row = side::<i32>("row", &[]).ok()? as usize;
        let (from, long) = memory(&b)?;
        parts.iter().map(|p| {
            let wide = p.w as usize * 4;
            let mut px = vec![0u8; wide * p.h as usize];
            for (y, to) in px.chunks_exact_mut(wide).enumerate() {
                let at = (p.y as usize + y) * row + p.x as usize * 4;
                if at + wide > long { return None; }
                // SAFETY: inside the buffer, which `_held` keeps from being let go.
                unsafe { std::ptr::copy_nonoverlapping(from.add(at), to.as_mut_ptr(), wide); }
                for c in to.chunks_exact_mut(4) { c.swap(0, 2); }
            }
            Some(Picture { at: *p, px })
        }).collect()
    }
}
