//! What is pressed on a controller while the game is in front. It is only read: nothing is sent to one, and what the game gets of it is
//! not touched, so all that is pressed here reaches the game as well.
//!
//! Two ways, because none has all of them. Controllers for Xbox, and the many that pass for one, are asked through XInput: it answers a
//! program that is not in front too (SDL relies on it: "it continues to provide data in the background", SDL_rawinputjoystick.c). Those
//! of PlayStation and Switch are not in there. Windows brings their own reports as raw input, with RIDEV_INPUTSINK also "when the caller
//! is not in the foreground" (RAWINPUTDEVICE in Microsoft's documentation). GameInput would have all of them, but its present versions
//! come with an installer of their own, and give nothing in the background unless they are told to.
//!
//! What the bytes of a report mean is taken from Linux (hid-playstation.c) and SDL (SDL_hidapi_switch.c).

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Input::XboxController::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{s, w};

/// Who made it, which says what its buttons are called and what its reports look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind { DualSense, DualShock, Switch, Xbox }

/// How often a controller for Xbox is asked: faster than anybody presses and lets go.
const ASK: Duration = Duration::from_millis(16);
/// How often it is looked whether our own window is in front, which nobody tells.
const LOOK: Duration = Duration::from_millis(500);

/// All that are there.
fn all() -> Vec<(HANDLE, Kind)> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    // SAFETY: Windows is told how much room there is, and fills no more.
    unsafe {
        let mut n = 0;
        GetRawInputDeviceList(None, &mut n, size);
        // One may have been plugged in between.
        let mut list = vec![RAWINPUTDEVICELIST::default(); n as usize + 4];
        n = list.len() as u32;
        let n = GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut n, size);
        if n == u32::MAX { return vec![]; }
        list.truncate(n as usize);
        list.into_iter().filter(|d| d.dwType == RIM_TYPEHID).filter_map(|d| Some((d.hDevice, kind(d.hDevice)?))).collect()
    }
}
fn kind(device: HANDLE) -> Option<Kind> {
    let (mut info, mut size) = (RID_DEVICE_INFO { cbSize: size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() }, size_of::<RID_DEVICE_INFO>() as u32);
    // SAFETY: as above; it says itself that it is a HID.
    let hid = unsafe {
        if GetRawInputDeviceInfoW(Some(device), RIDI_DEVICEINFO, Some(&mut info as *mut _ as _), &mut size) as i32 <= 0 { return None; }
        info.Anonymous.hid
    };
    // A joystick or a gamepad.
    if hid.usUsagePage != 1 || ![4, 5].contains(&hid.usUsage) { return None; }
    let (mut name, mut n) = ([0u16; 512], 512);
    // SAFETY: as above, in letters.
    let n = unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, Some(name.as_mut_ptr() as _), &mut n) };
    // Microsoft's own sign for one that XInput has.
    if n != u32::MAX && String::from_utf16_lossy(&name[..n as usize]).contains("IG_") { return Some(Kind::Xbox); }
    match (hid.dwVendorId, hid.dwProductId) {
        (0x054c, 0x0ce6 | 0x0df2) => Some(Kind::DualSense),
        (0x054c, 0x05c4 | 0x09cc | 0x0ba0) => Some(Kind::DualShock),
        (0x057e, 0x2009) => Some(Kind::Switch),
        _ => None,
    }
}
/// Whose names the buttons have on the page. A helper may show another one beside the real one as if it were for Xbox.
pub fn there() -> Option<&'static str> { all().into_iter().map(|d| d.1).min().map(called) }
fn called(k: Kind) -> &'static str { match k { Kind::DualSense | Kind::DualShock => "playstation", Kind::Switch => "switch", Kind::Xbox => "xbox" } }

type Ask = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
/// Only where there is such a controller, and not linked: a Windows without it could not even start the program.
fn xinput() -> Option<Ask> {
    // SAFETY: Windows' own library, and the function as its documentation has it.
    unsafe {
        let library = LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(library, s!("XInputGetState")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Ask>(f))
    }
}

/// The buttons of all controllers, by the numbers of keys.rs, `Pad`: one that a helper doubles is pressed once.
#[derive(Default)]
pub struct Reader {
    window: Option<HWND>,
    /// Those that send reports, by their handles.
    raw: BTreeMap<isize, (Kind, u16)>,
    ask: Option<Ask>,
    /// The places at XInput where one is.
    slots: Vec<(u32, u16)>,
    asked: Option<Instant>,
    before: u16,
    /// Whose button was down last, and when by the clock of Windows.
    used: Option<(&'static str, u32)>,
}

impl Reader {
    /// Listens as long as there is something to listen for.
    pub fn listen(&mut self, on: bool) {
        if on == self.window.is_some() { return; }
        if !on { self.stop(); return; }
        // SAFETY: plain calls; the window belongs to this thread, and to it alone the reports go.
        unsafe {
            let Ok(h) = CreateWindowExW(Default::default(), w!("STATIC"), w!("Buoy"), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) else { return };
            self.window = Some(h);
            let _ = RegisterRawInputDevices(&[4, 5].map(|u| RAWINPUTDEVICE { usUsagePage: 1, usUsage: u, dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwndTarget: h }), size_of::<RAWINPUTDEVICE>() as u32);
        }
        self.before = u16::MAX;
        self.look_again();
    }
    fn stop(&mut self) {
        let Some(h) = self.window.take() else { return };
        // SAFETY: as above.
        unsafe {
            let _ = RegisterRawInputDevices(&[4, 5].map(|u| RAWINPUTDEVICE { usUsagePage: 1, usUsage: u, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() }), size_of::<RAWINPUTDEVICE>() as u32);
            let _ = DestroyWindow(h);
        }
        *self = Reader::default();
    }
    /// One has come or gone.
    pub fn look_again(&mut self) {
        let all = all();
        let old = std::mem::take(&mut self.raw);
        self.raw = all.iter().filter(|d| d.1 != Kind::Xbox).map(|d| (d.0.0 as isize, old.get(&(d.0.0 as isize)).copied().unwrap_or((d.1, 0)))).collect();
        self.slots.clear();
        if all.iter().any(|d| d.1 == Kind::Xbox) {
            if self.ask.is_none() { self.ask = xinput(); }
            // An empty place takes long to answer, so only now.
            if let Some(ask) = self.ask { self.slots = (0..XUSER_MAX_COUNT).filter(|i| read(ask, *i).is_some()).map(|i| (i, 0)).collect(); }
        }
    }
    /// How long nothing has to be done here, in milliseconds. Reports come by themselves; what must be asked for is asked for only `here`.
    pub fn rest(&self, here: bool) -> u32 {
        if self.slots.is_empty() { return u32::MAX; }
        self.asked.map_or(0, |t| (if here { ASK } else { LOOK }).saturating_sub(t.elapsed()).as_millis() as u32)
    }
    /// A report of one that sends them.
    pub fn hears(&mut self, l: LPARAM) {
        // The longest is that of a DualShock over Bluetooth, 547 bytes, and several may come at once. In eights, as the header wants to lie.
        let (mut room, mut size) = ([0u64; 512], 4096);
        let head = size_of::<RAWINPUTHEADER>();
        // SAFETY: Windows is told how much room there is, and what is read lies in it.
        let (device, all) = unsafe {
            let n = GetRawInputData(HRAWINPUT(l.0 as *mut c_void), RID_INPUT, Some(room.as_mut_ptr() as _), &mut size, head as u32);
            if n == u32::MAX || (n as usize) < head + 8 { return; }
            ((*(room.as_ptr() as *const RAWINPUTHEADER)).hDevice.0 as isize, std::slice::from_raw_parts(room.as_ptr() as *const u8, n as usize))
        };
        let Some((kind, now)) = self.raw.get_mut(&device) else { return };
        let long = u32::from_ne_bytes(all[head..head + 4].try_into().unwrap()) as usize;
        // Of several at once the last says how it is; what was pressed and let go between two of them took no time.
        if long > 0 && let Some(r) = all[head + 8..].chunks_exact(long).last() && let Some(b) = report(*kind, r) { *now = b; }
    }
    /// Which were down at the last look and which are now. Whoever comes back to the game with a button down has not pressed it here.
    pub fn pressed(&mut self, here: bool) -> (u16, u16) {
        let due = self.rest(here) == 0;
        if due { self.asked = Some(Instant::now()); }
        if !here { self.before = u16::MAX; return (u16::MAX, 0); }
        if due && let Some(ask) = self.ask { for (i, now) in &mut self.slots { *now = read(ask, *i).map_or(0, |g| xbox(&g, *now)); } }
        let now = self.raw.values().map(|r| r.1).chain(self.slots.iter().map(|s| s.1)).fold(0u16, |a, b| a | b);
        // SAFETY: a plain call.
        if now != 0 { self.used = Some((called(self.raw.values().find(|r| r.1 != 0).map_or(Kind::Xbox, |r| r.0)), unsafe { GetTickCount() })); }
        (std::mem::replace(&mut self.before, now), now)
    }
    /// The controller that he plays with: he has pressed something on it later than anything on the keyboard or the mouse.
    pub fn in_use(&self) -> Option<&'static str> {
        let (kind, at) = self.used?;
        let mut other = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: it fills what it is given.
        (unsafe { GetLastInputInfo(&mut other) }.as_bool() && at.wrapping_sub(other.dwTime) < 1 << 31).then_some(kind)
    }
}
impl Drop for Reader { fn drop(&mut self) { self.stop(); } }

/// Whether the last button of this press has gone down.
pub fn new(before: u16, now: u16, press: u16) -> bool { now & press == press && before & press != press }

fn read(ask: Ask, i: u32) -> Option<XINPUT_GAMEPAD> {
    let mut s = XINPUT_STATE::default();
    // SAFETY: it fills what it is given.
    (unsafe { ask(i, &mut s) } == 0).then_some(s.Gamepad)
}
/// `before`: a finger that rests on a trigger does not press it again and again.
fn xbox(g: &XINPUT_GAMEPAD, before: u16) -> u16 {
    let pulled = |v: u8, b: u8| -> u16 { let least = if before >> b & 1 == 1 { 40 } else { 90 }; if v >= least { 1 << b } else { 0 } };
    // From its lowest bit; two are not used.
    const AT: [u16; 16] = [UP, DOWN, LEFT, RIGHT, 1 << 9, 1 << 8, 1 << 10, 1 << 11, 1 << 4, 1 << 5, 0, 0, 1, 2, 4, 8];
    AT.iter().enumerate().filter(|b| g.wButtons.0 >> b.0 & 1 == 1).fold(0u16, |a, b| a | *b.1) | pulled(g.bLeftTrigger, 6) | pulled(g.bRightTrigger, 7)
}

const UP: u16 = 1 << 12;
const DOWN: u16 = 1 << 13;
const LEFT: u16 = 1 << 14;
const RIGHT: u16 = 1 << 15;
/// The cross where it is told as a direction, from above round to the right.
fn cross(v: u8) -> u16 { [UP, UP | RIGHT, RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP].get((v & 15) as usize).copied().unwrap_or(0) }

/// What is pressed by this report; None: it says something else, or is cut short.
fn report(kind: Kind, r: &[u8]) -> Option<u16> {
    let at = |i: usize| r.get(i).copied();
    let picked = |v: u8, of: [u16; 8]| of.iter().enumerate().filter(|b| v >> b.0 & 1 == 1).fold(0u16, |a, b| a | *b.1);
    match kind {
        Kind::DualShock | Kind::DualSense => {
            let first = match (at(0)?, kind) {
                // Over Bluetooth each says little until a program has asked it for all, and then with another number. Windows makes all
                // reports as long as the longest, by which the little one of a DualSense is told from the one over USB.
                (1, Kind::DualSense) if r.len() == 64 => 8,
                (1, _) => 5,
                (0x11, Kind::DualShock) => 7,
                (0x31, Kind::DualSense) => 9,
                _ => return None,
            };
            let faces = at(first)?;
            Some(cross(faces) | picked(faces >> 4, [4, 1, 2, 8, 0, 0, 0, 0]) | (at(first + 1)? as u16) << 4)
        }
        Kind::Switch => match at(0)? {
            0x3f => Some(at(1)? as u16 | (at(2)? as u16 & 15) << 8 | cross(at(3)?)),
            0x30 | 0x21 | 0x31 => Some(picked(at(3)?, [4, 8, 1, 2, 0, 0, 1 << 5, 1 << 7]) | picked(at(4)?, [1 << 8, 1 << 9, 1 << 11, 1 << 10, 0, 0, 0, 0]) | picked(at(5)?, [DOWN, UP, RIGHT, LEFT, 0, 0, 1 << 4, 1 << 6])),
            _ => None,
        },
        Kind::Xbox => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_is_one_press() {
        let (lb, a, b) = (1 << 4, 1, 2);
        // At which turns LB and A were pressed.
        let turns = |all: &[u16], press: u16| { let mut before = 0; all.iter().map(|now| new(std::mem::replace(&mut before, *now), *now, press)).collect::<Vec<_>>() };
        assert_eq!(turns(&[lb, lb | a, lb | a, lb, lb | a, 0], lb | a), [false, true, false, false, true, false]);
        // Whichever of them comes last, whatever else is down; neither alone.
        assert_eq!(turns(&[a, 0, lb, 0, a, a | lb, a | lb | b], lb | a), [false, false, false, false, false, true, false]);
        // Both between two looks, and one alone.
        assert_eq!((turns(&[lb | b], lb | b), turns(&[b, b, 0, b | lb], b)), (vec![true], vec![true, false, false, true]));
    }
    #[test]
    fn not_in_another_window() {
        let mut r = Reader::default();
        r.raw.insert(1, (Kind::Switch, 0));
        let mut turn = |now: u16, here: bool| { r.raw.get_mut(&1).unwrap().1 = now; let (before, now) = r.pressed(here); new(before, now, 17) };
        assert_eq!([turn(16, true), turn(17, false), turn(17, true), turn(16, true), turn(17, true)], [false, false, false, false, true]);
    }
    #[test]
    fn a_doubled_one_presses_once() {
        let mut r = Reader::default();
        r.raw = [(1, (Kind::DualShock, 17)), (2, (Kind::DualSense, 16))].into();
        assert_eq!(r.pressed(true), (0, 17));
        r.raw.get_mut(&2).unwrap().1 = 17;
        assert_eq!(r.pressed(true), (17, 17));
    }
    /// The left one above, the lower face button, the one on its left, the cross up and right, the right stick, each kind in its own bytes.
    #[test]
    fn what_each_kind_says() {
        let all = 1 | 4 | 1 << 4 | 1 << 11 | UP | RIGHT;
        let long = |n: usize, at: &[(usize, u8)]| { let mut r = vec![0; n]; for (i, b) in at { r[*i] = *b; } r };
        // A stick in the middle is 0x80, and a counter runs beside the buttons: neither is one.
        for (kind, r) in [
            (Kind::DualShock, long(64, &[(0, 1), (1, 0x80), (4, 0x80), (5, 0x31), (6, 0x81), (7, 0xfc)])),
            (Kind::DualShock, long(547, &[(0, 0x11), (1, 0xc0), (3, 0x80), (6, 0x80), (7, 0x31), (8, 0x81), (9, 0xfc)])),
            (Kind::DualSense, long(64, &[(0, 1), (1, 0x80), (5, 0xff), (7, 0x5a), (8, 0x31), (9, 0x81)])),
            (Kind::DualSense, long(78, &[(0, 1), (1, 0x80), (4, 0x80), (5, 0x31), (6, 0x81), (8, 0xff)])),
            (Kind::DualSense, long(78, &[(0, 0x31), (1, 0x10), (2, 0x80), (6, 0xff), (8, 0x5a), (9, 0x31), (10, 0x81)])),
            (Kind::Switch, long(12, &[(0, 0x3f), (1, 0x15), (2, 0x08), (3, 0x01), (5, 0x80), (7, 0x80)])),
            (Kind::Switch, long(64, &[(0, 0x30), (1, 0x5a), (2, 0x8e), (3, 0x05), (4, 0x04), (5, 0x46), (7, 0x08)])),
        ] { assert_eq!(report(kind, &r).map(|b| format!("{b:016b}")), Some(format!("{all:016b}")), "{kind:?} {:x?}", &r[..12]); }
        // Nothing pressed, and what is no such report.
        assert_eq!(report(Kind::DualShock, &long(64, &[(0, 1), (5, 8)])), Some(0));
        assert_eq!(report(Kind::Switch, &long(12, &[(0, 0x3f), (3, 8)])), Some(0));
        assert_eq!([report(Kind::Switch, &long(64, &[(0, 0x81), (1, 1)])), report(Kind::DualSense, &[1, 2]), report(Kind::DualShock, &[])], [None; 3]);
        let mut g = XINPUT_GAMEPAD { wButtons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_X | XINPUT_GAMEPAD_LEFT_SHOULDER | XINPUT_GAMEPAD_RIGHT_THUMB | XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT, ..Default::default() };
        assert_eq!(xbox(&g, 0), all);
        // A trigger that trembles is one press.
        g = XINPUT_GAMEPAD { bRightTrigger: 60, ..Default::default() };
        assert_eq!((xbox(&g, 0), xbox(&g, 1 << 7)), (0, 1 << 7));
    }
}
