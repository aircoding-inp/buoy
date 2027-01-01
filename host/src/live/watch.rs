//! Keys and buttons of the mouse that stay with the game: they are only looked at, while the game is in front and only where the player has
//! given one to something. No hook, and nothing is taken away. Of a game that runs as administrator Windows tells an ordinary program
//! nothing here; what goes through `RegisterHotKey` works there too.

use crate::keys::Press;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How often: faster than anybody presses and lets go.
const LOOK: Duration = Duration::from_millis(16);

#[derive(Default)]
pub struct Watch { pub of: BTreeSet<Press>, down: BTreeSet<u16>, looked: Option<Instant>, away: bool }

impl Watch {
    /// How long nothing has to be done here, in milliseconds.
    pub fn rest(&self, here: bool) -> u32 { if self.of.is_empty() || !here { u32::MAX } else { self.looked.map_or(0, |t| LOOK.saturating_sub(t.elapsed()).as_millis() as u32) } }
    pub fn pressed(&mut self, here: bool) -> Vec<Press> {
        if here && self.rest(here) > 0 { return vec![]; }
        self.looked = Some(Instant::now());
        // SAFETY: a plain call.
        self.look(here, |k| unsafe { GetAsyncKeyState(k as i32) } < 0)
    }
    /// Which were pressed since the last look, with just what they name held. Whoever comes back to the game with one down has not pressed it here.
    fn look(&mut self, here: bool, is: impl Fn(u16) -> bool) -> Vec<Press> {
        if !here { self.away = true; return vec![]; }
        let down: BTreeSet<u16> = self.of.iter().map(|p| p.key).filter(|k| is(*k)).collect();
        let before = std::mem::replace(&mut self.down, down);
        if std::mem::take(&mut self.away) { return vec![]; }
        let held = [(VK_MENU, MOD_ALT), (VK_CONTROL, MOD_CONTROL), (VK_SHIFT, MOD_SHIFT)].into_iter().filter(|m| is(m.0.0)).fold(0, |a, m| a | m.1.0);
        self.of.iter().filter(|p| p.held == held && self.down.contains(&p.key) && !before.contains(&p.key)).copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_a_press_and_only_with_what_it_names() {
        let of = |k: &str| crate::keys::read(k).unwrap();
        let mut w = Watch { of: ["X", "Alt+MouseMiddle", "Mouse4"].map(of).into(), ..Watch::default() };
        let (x, middle, side, alt, shift) = (0x58, 4, 5, VK_MENU.0, VK_SHIFT.0);
        let mut turn = |here: bool, down: &[u16]| w.look(here, |k| down.contains(&k));
        assert_eq!(turn(true, &[x]), [of("X")]);
        assert_eq!([turn(true, &[x]), turn(true, &[]), turn(true, &[shift, x]), turn(true, &[x]), turn(true, &[middle])], [vec![], vec![], vec![], vec![], vec![]]);
        assert_eq!(turn(true, &[]), []);
        assert_eq!(turn(true, &[alt, middle, side]), [of("Alt+MouseMiddle")]);
        // Pressed in another window, and still down as he comes back.
        assert_eq!([turn(true, &[]), turn(false, &[]), turn(true, &[side]), turn(true, &[])], [vec![], vec![], vec![], vec![]]);
        assert_eq!(turn(true, &[side]), [of("Mouse4")]);
    }
}
