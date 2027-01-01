//! The game's picture from a recording, as tools/framecheck writes it: whole pictures now and then, and parts of them
//! more often, listed in index.csv with the time and place of each. A moment of somebody's log has the same list in kept.csv: few
//! pictures, seconds apart, and in between the game was in front all the time.

use crate::host::Source;
use crate::hub::Game;
use crate::picture::{Picture, Rect};
use std::path::{Path, PathBuf};

pub struct Recording { folder: PathBuf, all: Vec<Entry>, skip: u64, again: Option<u64>, begin: Option<u64>, next: usize, now: Option<Picture>, still: bool, kept: bool }

struct Entry { ms: f64, file: String, at: Rect, size: (u32, u32) }

/// A longer gap between two pictures means that the game was not in front.
const GAP_MS: f64 = 700.0;
/// The list of a moment that a log has kept.
pub const KEPT: &str = "kept.csv";

impl Recording {
    /// Or one picture of the game, which stands still.
    pub fn open(folder: &Path) -> Result<Recording, String> {
        if folder.is_file() {
            let i = std::fs::read(folder).map_err(|e| e.to_string()).and_then(|b| crate::picture::Image::decode(&b)).map_err(|e| format!("{}: {e}", folder.display()))?;
            let at = Rect { x: 0, y: 0, w: i.w, h: i.h };
            let px = i.rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            return Ok(Recording { folder: folder.into(), all: vec![Entry { ms: 0.0, file: String::new(), at, size: (i.w, i.h) }], skip: 0, again: None, begin: None, next: 1, now: Some(Picture { at, px }), still: true, kept: false });
        }
        let kept = folder.join(KEPT).is_file();
        let path = folder.join(if kept { KEPT } else { "index.csv" });
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let all: Vec<Entry> = text.lines().skip(1).filter(|l| !l.is_empty()).map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let n = |i: usize| f.get(i).and_then(|t| t.trim().parse::<f64>().ok()).ok_or(format!("{}: not understood: {l}", path.display()));
            Ok(Entry { ms: n(0)?, file: f[1].into(), at: Rect { x: n(2)? as i32, y: n(3)? as i32, w: n(4)? as u32, h: n(5)? as u32 }, size: (n(6)? as u32, n(7)? as u32) })
        }).collect::<Result<_, String>>()?;
        if all.is_empty() { return Err(format!("{}: no pictures", path.display())); }
        Ok(Recording { folder: folder.into(), all, skip: 0, again: None, begin: None, next: 0, now: None, still: false, kept })
    }
    pub fn length_ms(&self) -> u64 { if self.still { 10_000 } else if self.kept { (self.all[self.all.len() - 1].ms - self.all[0].ms) as u64 + 5_000 } else { (self.all[self.all.len() - 1].ms - self.all[0].ms) as u64 } }
    /// Leaves out the beginning.
    pub fn from(self, ms: u64) -> Recording { Recording { skip: ms, ..self } }
    /// Begins again after so long.
    pub fn again(self, ms: u64) -> Recording { Recording { again: Some(ms.max(1)), ..self } }
    /// The clock it is asked by begins with it, not with the first question.
    pub fn from_zero(self) -> Recording { Recording { begin: Some(0), ..self } }
    /// Where the recording is then, and the last picture taken by that time, as a place in the list.
    fn reach(&mut self, now: u64) -> (f64, usize) {
        let gone = now - *self.begin.get_or_insert(now);
        let at = self.all[0].ms + (self.skip + self.again.map_or(gone, |a| gone % a)) as f64;
        (at, self.all.partition_point(|e| e.ms <= at).max(1) - 1)
    }
    /// For authors: from which second each part of the picture is that is shown then.
    pub fn about(&mut self, now: u64) -> String {
        let last = self.reach(now).1;
        let mut seen: Vec<Rect> = vec![];
        let mut told = vec![];
        for e in self.all[..=last].iter().rev() {
            let whole = (e.at.w, e.at.h) == e.size;
            if !seen.contains(&e.at) { seen.push(e.at); told.push(format!("{} from second {:.2}", if whole { "the whole".into() } else { format!("{} x {} at {}, {}", e.at.w, e.at.h, e.at.x, e.at.y) }, (e.ms - self.all[0].ms) / 1000.0)); }
            if whole { break; }
        }
        told.join(", ")
    }
    fn show(&mut self, last: usize) -> Result<(), String> {
        if self.next > last + 1 { self.next = 0; }
        if self.next > last { return Ok(()); }
        // What lies under a whole picture need not be read.
        let from = (self.next..=last).rev().find(|i| { let e = &self.all[*i]; (e.at.w, e.at.h) == e.size }).unwrap_or(self.next);
        for e in &self.all[from..=last] {
            let path = self.folder.join(&e.file);
            let px = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| if b.starts_with(b"\x89PNG") { crate::picture::Image::decode(&b).map(|i| (i.w, i.h, i.picture().px)) } else { qoi(&b) }).map_err(|w| format!("{}: {w}", path.display()))?;
            if (px.0, px.1) != (e.at.w, e.at.h) { return Err(format!("{}: is not {} x {}", path.display(), e.at.w, e.at.h)); }
            let p = Picture { at: e.at, px: px.2 };
            let all = Rect { x: 0, y: 0, w: e.size.0, h: e.size.1 };
            if e.at == all { self.now = Some(p); continue; }
            let whole = self.now.take().filter(|w| w.at == all).unwrap_or_else(|| Picture { at: all, px: vec![0; all.w as usize * all.h as usize * 4] });
            self.now.insert(whole).paste(&p);
        }
        self.next = last + 1;
        Ok(())
    }
}

impl Source for Recording {
    fn game(&mut self, now: u64) -> (Game, (u32, u32)) {
        let (at, last) = self.reach(now);
        let e = &self.all[last];
        (if at - e.ms > GAP_MS && !self.still && !self.kept { Game::Covered } else { Game::Front }, e.size)
    }
    fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> {
        let last = self.reach(now).1;
        self.show(last).unwrap_or_else(|e| panic!("the recording cannot be read: {e}"));
        let p = self.now.as_ref()?;
        Some(parts.iter().map(|r| p.cut(*r)).collect())
    }
    fn alone(&self, _: &Rect) -> bool { true }
}

/// Reads a QOI picture as blue, green, red and an unused byte.
pub fn qoi(b: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let n = |i: usize| b.get(i..i + 4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes).ok_or("too short");
    if !b.starts_with(b"qoif") { return Err("not a QOI picture".into()); }
    let (w, h) = (n(4)?, n(8)?);
    let all = (w as usize).checked_mul(h as usize).filter(|n| *n > 0 && *n < 1 << 28).ok_or("an impossible size")? * 4;
    let mut out = vec![0; all];
    let (mut seen, mut p, mut i, mut run) = ([[0u8; 4]; 64], [0u8, 0, 0, 255], 14, 0);
    let mut byte = || { i += 1; b.get(i - 1).copied().ok_or("ends too early") };
    for to in out.chunks_exact_mut(4) {
        if run > 0 { run -= 1; to.copy_from_slice(&[p[2], p[1], p[0], 0]); continue; }
        let t = byte()?;
        match t {
            0xfe => p = [byte()?, byte()?, byte()?, p[3]],
            0xff => p = [byte()?, byte()?, byte()?, byte()?],
            0..=0x3f => p = seen[t as usize],
            0x40..=0x7f => for (c, s) in [(0, 4), (1, 2), (2, 0)] { p[c] = p[c].wrapping_add((t >> s & 3).wrapping_sub(2)); },
            0x80..=0xbf => {
                let (g, u) = ((t & 63).wrapping_sub(32), byte()?);
                p[0] = p[0].wrapping_add(g).wrapping_add((u >> 4).wrapping_sub(8));
                p[1] = p[1].wrapping_add(g);
                p[2] = p[2].wrapping_add(g).wrapping_add((u & 15).wrapping_sub(8));
            }
            _ => run = t & 63,
        }
        seen[(p[0] as usize * 3 + p[1] as usize * 5 + p[2] as usize * 7 + p[3] as usize * 11) % 64] = p;
        to.copy_from_slice(&[p[2], p[1], p[0], 0]);
    }
    Ok((w, h, out))
}
