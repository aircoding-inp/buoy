//! A recording for later tests: the round map 8 times a second, the whole picture twice a second, both without loss (QOI).
//! It stays in the folder `local`, which git leaves out.
use crate::{grab::*, win::*};
use std::{io::Write, path::Path, sync::mpsc::*};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// https://qoiformat.org, three channels, from BGRA.
pub fn qoi(px: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut o = Vec::with_capacity(px.len() / 3);
    o.extend(b"qoif");
    o.extend(w.to_be_bytes());
    o.extend(h.to_be_bytes());
    o.extend([3, 0]);
    let (mut seen, mut last, mut run) = ([[0u8; 4]; 64], [0u8, 0, 0, 255], 0u8);
    for p in px.chunks_exact(4) {
        let c = [p[2], p[1], p[0], 255];
        if c == last {
            run += 1;
            if run == 62 { o.push(0xc0 | 61); run = 0; }
            continue;
        }
        if run > 0 { o.push(0xc0 | (run - 1)); run = 0; }
        let slot = (c[0] as usize * 3 + c[1] as usize * 5 + c[2] as usize * 7 + 255 * 11) % 64;
        if seen[slot] == c { o.push(slot as u8); } else {
            seen[slot] = c;
            let d = |i: usize| c[i].wrapping_sub(last[i]) as i8;
            let (r, g, b) = (d(0), d(1), d(2));
            let (rg, bg) = (r.wrapping_sub(g), b.wrapping_sub(g));
            if (-2..2).contains(&r) && (-2..2).contains(&g) && (-2..2).contains(&b) {
                o.push(0x40 | ((r + 2) as u8) << 4 | ((g + 2) as u8) << 2 | (b + 2) as u8);
            } else if (-32..32).contains(&g) && (-8..8).contains(&rg) && (-8..8).contains(&bg) {
                o.extend([0x80 | (g + 32) as u8, ((rg + 8) as u8) << 4 | (bg + 8) as u8]);
            } else { o.extend([0xfe, c[0], c[1], c[2]]); }
        }
        last = c;
    }
    if run > 0 { o.push(0xc0 | (run - 1)); }
    o.extend([0, 0, 0, 0, 0, 0, 0, 1]);
    o
}

/// `skipped`: the disk was too slow; `failed`: Windows gave no picture, as while the PC is locked.
pub struct Kept { pub maps: usize, pub wholes: usize, pub skipped: usize, pub failed: usize, pub mb: f64 }
/// Records while `game` is in front; time spent elsewhere does not count.
pub fn run(dir: &Path, game: HWND, length: f64, anywhere: bool) -> Res<Kept> {
    std::fs::create_dir_all(dir)?;
    let (send, get) = sync_channel::<(String, i32, i32, Vec<u8>)>(6);
    let to = dir.to_path_buf();
    // packing and writing must not delay the next picture
    let writer = std::thread::spawn(move || -> std::io::Result<u64> {
        let mut n = 0;
        for (name, w, h, px) in get { let q = qoi(&px, w as u32, h as u32); n += q.len() as u64; std::fs::write(to.join(name), q)?; }
        Ok(n)
    });
    let mut index = std::io::BufWriter::new(std::fs::File::create(dir.join("index.csv"))?);
    writeln!(index, "ms,file,x,y,w,h,client_w,client_h")?;
    let mut kept = Kept { maps: 0, wholes: 0, skipped: 0, failed: 0, mb: 0.0 };
    let (alarm, step) = (Alarm::new()?, ticks(0.125));
    let (mut next, mut done, mut tick) = (qpc(), 0i64, 0u64);
    let mut held: Option<(RECT, Grab, Grab)> = None;
    while done < ticks(length) {
        alarm.until(next)?;
        next = (next + step).max(qpc());
        let Some(c) = client_of(game) else { if unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(game)) }.as_bool() { continue; } else { break; } };
        if !anywhere && unsafe { GetForegroundWindow() } != game { continue; }
        done += step;
        tick += 1;
        let m = minimap(c);
        if held.as_ref().is_none_or(|k| k.0 != c) { held = Some((c, Grab::new(m.right - m.left, m.bottom - m.top)?, Grab::new(c.right - c.left, c.bottom - c.top)?)); }
        let (_, map, whole) = held.as_ref().ok_or("no surface")?;
        let mut keep = |kind: &str, g: &Grab, x: i32, y: i32, n: &mut usize| -> Res<()> {
            let at = qpc();
            let Ok(px) = g.take(x, y).map(|p| p.to_vec()) else { kept.failed += 1; return Ok(()) };
            let name = format!("{kind}-{tick:05}.qoi");
            match send.try_send((name.clone(), g.w, g.h, px)) {
                Ok(()) => { *n += 1; writeln!(index, "{:.1},{name},{},{},{},{},{},{}", secs(at) * 1e3, x - c.left, y - c.top, g.w, g.h, c.right - c.left, c.bottom - c.top)?; }
                Err(TrySendError::Full(_)) => kept.skipped += 1,
                Err(_) => return Err("写不进录像，磁盘可能满了".into()),
            }
            Ok(())
        };
        let (mut a, mut b) = (0, 0);
        keep("map", map, m.left, m.top, &mut a)?;
        if tick % 4 == 1 { keep("whole", whole, c.left, c.top, &mut b)?; index.flush()?; }
        kept.maps += a;
        kept.wholes += b;
    }
    drop(send);
    index.flush()?;
    kept.mb = writer.join().map_err(|_| "写录像的线程出错")?? as f64 / 1e6;
    Ok(kept)
}

#[cfg(test)]
mod tests {
    /// The decoder of the format's page, written on its own to check the packer.
    fn open(d: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
        let n = |i: usize| u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as usize;
        let (w, h) = (n(4), n(8));
        let (mut o, mut seen, mut p, mut i) = (vec![], [[0u8; 4]; 64], [0u8, 0, 0, 255], 14);
        while o.len() < w * h {
            let b = d[i];
            i += 1;
            let mut run = 1;
            match b {
                0xfe => { p = [d[i], d[i + 1], d[i + 2], p[3]]; i += 3; }
                _ => match b >> 6 {
                    0 => p = seen[b as usize],
                    1 => for (k, s) in [(0, 4), (1, 2), (2, 0)] { p[k] = p[k].wrapping_add((b >> s) & 3).wrapping_sub(2); },
                    2 => { let (g, e) = ((b & 63).wrapping_sub(32), d[i]); i += 1; p[0] = p[0].wrapping_add(g).wrapping_add(e >> 4).wrapping_sub(8); p[1] = p[1].wrapping_add(g); p[2] = p[2].wrapping_add(g).wrapping_add(e & 15).wrapping_sub(8); }
                    _ => run = (b & 63) as usize + 1,
                },
            }
            seen[(p[0] as usize * 3 + p[1] as usize * 5 + p[2] as usize * 7 + p[3] as usize * 11) % 64] = p;
            for _ in 0..run { o.push([p[0], p[1], p[2]]); }
        }
        assert_eq!(&d[i..], [0, 0, 0, 0, 0, 0, 0, 1]);
        (w, h, o)
    }
    #[test]
    fn a_picture_comes_back_unchanged() {
        let (w, h) = (257usize, 131usize);
        let mut s = 5u32;
        let px: Vec<u8> = (0..w * h).flat_map(|i| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let (x, y, r) = (i % w, i / w, (s >> 24) as u8);
            match y / 26 { 0 => [0, 0, 0, 0], 1 => [x as u8, y as u8, 9, 0], 2 => [r, r.wrapping_mul(3), r ^ 90, 0], 3 => [100 + r % 4, 100 + r % 3, 100, 0], _ => [((x / 9) as u8).wrapping_mul(20), 40, (r % 8) * 30, 0] }
        }).collect();
        let (a, b, o) = open(&super::qoi(&px, w as u32, h as u32));
        assert_eq!((a, b), (w, h));
        assert!(px.chunks(4).zip(&o).all(|(p, q)| [p[2], p[1], p[0]] == *q));
    }
}
