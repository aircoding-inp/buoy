//! Pictures of marks: one of the game for each that the player puts down, beside the map that it stands on, and those of others that lie here.
//!
//! His own are made only of the part of the picture that the game's plugin names as one that never shows who plays (`photo` in plugin.toml);
//! what is outside of it is never written down.

use crate::contract::Format;
use crate::jpeg;
use crate::picture::{Image, Shot};
use std::collections::BTreeSet;
use std::path::Path;

/// What the service takes: so wide or high, and so many bytes.
const WIDE: u32 = 960;
const LARGE: usize = 120 << 10;
/// How much of it is kept, the best first. The last always fits.
const GOOD: [u32; 5] = [82, 70, 55, 40, 20];

pub fn made(s: &Shot) -> Option<Vec<u8>> {
    let long = s.at.w.max(s.at.h);
    let to = if long > WIDE { ((s.at.w * WIDE / long).max(1), (s.at.h * WIDE / long).max(1)) } else { (s.at.w, s.at.h) };
    let i = Image { w: to.0, h: to.1, rgba: s.read(s.whole(), to, Format::Rgba8) };
    GOOD.iter().map(|g| jpeg::write(&i, *g)).find(|b| b.len() <= LARGE)
}

/// Whether what came is a picture as the service gives them out.
pub fn good(b: &[u8]) -> bool { b.len() <= 2 * LARGE && b.starts_with(&[0xff, 0xd8]) && Image::decode(b).is_ok_and(|i| i.w <= WIDE && i.h <= WIDE) }

/// A picture that he has laid on the ground, as it goes to others: only what is drawn, without what a program has noted in it.
pub fn plain(b: &[u8]) -> Option<Vec<u8>> {
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WEBP" { return None; }
    let (mut out, mut i) = (b"RIFF\0\0\0\0WEBP".to_vec(), 12);
    while i < b.len() {
        let (kind, long) = (b.get(i..i + 4)?, u32::from_le_bytes(b.get(i + 4..i + 8)?.try_into().ok()?) as usize);
        let part = b.get(i + 8..)?.get(..long)?;
        match kind {
            b"ICCP" | b"EXIF" | b"XMP " => (),
            b"VP8X" | b"ALPH" | b"VP8 " | b"VP8L" => {
                let at = out.len();
                out.extend_from_slice(&b[i..i + 8]);
                out.extend_from_slice(part);
                // Of what it says about itself only that one can see through it.
                if kind == b"VP8X" { *out.get_mut(at + 8)? &= 0x10; }
                if long % 2 == 1 { out.push(0); }
            }
            _ => return None,
        }
        i += 8 + long + long % 2;
    }
    let long = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&long.to_le_bytes());
    Some(out)
}

/// Only those of these names stay.
pub fn tidy(folder: &Path, stay: &BTreeSet<String>) {
    for f in std::fs::read_dir(folder).into_iter().flatten().flatten() { if !stay.contains(&*f.file_name().to_string_lossy()) { let _ = std::fs::remove_file(f.path()); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{Picture, Rect};
    use std::sync::Arc;

    /// Noise is the worst that a game can show; also that has to fit, or the service refuses it.
    #[test]
    fn whatever_the_game_shows_fits() {
        let mut n = 7u32;
        let at = Rect { x: 0, y: 0, w: 2400, h: 1350 };
        let px = (0..at.w as usize * at.h as usize * 4).map(|_| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); (n >> 24) as u8 }).collect();
        let b = made(&Shot { of: Arc::new(Picture { at, px }), at: Rect { x: 100, y: 100, w: 2000, h: 1127 } }).unwrap();
        let i = Image::decode(&b).unwrap();
        assert_eq!((i.w, i.h, good(&b)), (960, 540, true));
        assert!(!good(b"<html>") && !good(&b[..200]));
    }
    /// What a camera or a program has noted in it stays here, and what is drawn is the same.
    #[test]
    fn a_ground_goes_without_notes() {
        let mut b = vec![];
        image_webp::WebPEncoder::new(&mut b).encode(&[9, 80, 200, 120].repeat(64), 8, 8, image_webp::ColorType::Rgba8).unwrap();
        let mut noted = [&b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x18\0\0\0\x07\0\0\x07\0\0"[..], &b[12..], b"EXIF\x05\0\0\0home!\0"].concat();
        let long = noted.len() as u32 - 8;
        noted[4..8].copy_from_slice(&long.to_le_bytes());
        let p = plain(&noted).unwrap();
        assert!(!p.windows(4).any(|w| w == b"home" || w == b"EXIF") && p[20] == 0x10 && u32::from_le_bytes(p[4..8].try_into().unwrap()) as usize == p.len() - 8);
        assert_eq!(Image::decode(&p).unwrap().rgba, Image::decode(&b).unwrap().rgba);
        assert_eq!(plain(&b).unwrap(), b);
        for bad in [&noted[..noted.len() - 3], b"", b"\x89PNG", b"RIFF\0\0\0\0WEBPANIM\0\0\0\0"] { assert!(plain(bad).is_none()); }
    }
}
