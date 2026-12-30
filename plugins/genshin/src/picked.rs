//! The line at the left for an oculus that was just collected, 「散失的冰神瞳 ×1」. With where the player stands it tells which one that was.
use crate::star::Oculus;

/// The picture, 720 high, as all lengths in pixels here: what the lines lie in.
pub const LEFT: usize = 98;
pub const TOP: usize = 350;
pub const WIDE: usize = 130;
pub const TALL: usize = 190;
/// 「散失的」 and 「神瞳」, drawn with Noto Sans SC as large as the game writes them: a byte the width, one the height, then the pixels.
const DRAWN: &[u8] = include_bytes!("picked.bin");
/// Where the line begins in the picture, give or take, and how far after it the last two signs do; between them stands the element.
const BEGINS: std::ops::RangeInclusive<usize> = 2..=16;
const LAST: usize = 65;
/// How much alike both have to be.
const ALIKE: f32 = 0.62;
/// Words are nearly white: so many of the pixels of three signs at least, and at most.
const WHITE: f32 = 185.0;
const FILLED: std::ops::Range<usize> = 60..520;

struct Glyph { wide: usize, tall: usize, /// Less their mean, and the length of that.
    ink: Vec<f32>, long: f32 }
pub struct Words { first: Glyph, last: Glyph }
impl Default for Words {
    fn default() -> Words {
        let mut b = DRAWN;
        let mut next = || {
            let (wide, tall) = (b[0] as usize, b[1] as usize);
            let (own, rest) = b[2..].split_at(wide * tall);
            b = rest;
            let mean = own.iter().map(|v| *v as f32).sum::<f32>() / own.len() as f32;
            let ink: Vec<f32> = own.iter().map(|v| *v as f32 - mean).collect();
            Glyph { wide, tall, long: ink.iter().map(|v| v * v).sum::<f32>().sqrt(), ink }
        };
        Words { first: next(), last: next() }
    }
}

fn alike(of: &[f32], g: &Glyph, x: usize, y: usize) -> f32 {
    if x + g.wide > WIDE || y + g.tall > TALL { return 0.0 }
    let (mut sum, mut squares, mut both) = (0.0f32, 0.0f32, 0.0f32);
    for (j, ink) in g.ink.chunks_exact(g.wide).enumerate() {
        for (v, i) in of[(y + j) * WIDE + x..][..g.wide].iter().zip(ink) { sum += v; squares += v * v; both += v * i; }
    }
    let n = g.ink.len() as f32;
    // Where hardly anything is to be seen nothing is like a word.
    both / (g.long * (squares - sum * sum / n).max(n * 9.0).sqrt())
}

impl Words {
    /// How much alike the best line in this picture is; red, green, blue and one more for each pixel.
    fn best(&self, rgba: &[u8]) -> f32 {
        if rgba.len() != WIDE * TALL * 4 { return 0.0 }
        // Hardly anything behind the words is white, so of each pixel the darkest colour.
        let of: Vec<f32> = rgba.chunks_exact(4).map(|p| p[0].min(p[1]).min(p[2]) as f32).collect();
        let (from, to) = (*BEGINS.start(), *BEGINS.end());
        let white: Vec<usize> = of.chunks_exact(WIDE).map(|r| r[from..to + self.first.wide].iter().filter(|v| **v >= WHITE).count()).collect();
        let rows = (0..TALL - self.first.tall).filter(|y| FILLED.contains(&white[*y..y + self.first.tall].iter().sum()));
        rows.flat_map(|y| BEGINS.map(move |x| (x, y))).map(|(x, y)| {
            let first = alike(&of, &self.first, x, y);
            if first < ALIKE { return first.min(0.5) }
            let last = (y.saturating_sub(1)..=y + 1).flat_map(|y| (x + LAST - 2..=x + LAST + 2).map(move |x| (x, y))).map(|(x, y)| alike(&of, &self.last, x, y)).fold(0.0, f32::max);
            first.min(last)
        }).fold(0.0, f32::max)
    }
    pub fn there(&self, rgba: &[u8]) -> bool { self.best(rgba) >= ALIKE }
}

/// So near a place he stands who takes what is there, and so much further any other has to be, in metres. On videos he was 2 to 5 away, once 15.
const REACH: f64 = 20.0;
/// Further from every one of them nothing needs to be read.
pub const FAR: f64 = 60.0;
/// Which one he has just taken, if it can be no other.
pub fn which<'a>(all: &'a [Oculus], map: &str, x: f64, y: f64) -> Option<&'a str> {
    let mut near: Vec<(f64, &Oculus)> = all.iter().filter(|o| o.map == map).map(|o| ((o.x - x).hypot(o.y - y), o)).filter(|o| o.0 < 3.0 * REACH).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (far, one) = near.first().filter(|o| o.0 < REACH)?;
    near.get(1).is_none_or(|o| o.0 > far + REACH).then_some(&one.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_one_he_stands_at() {
        let o = |id: &str, x: f64| Oculus { id: id.into(), map: "2".into(), x, y: 0.0 };
        let all = [o("a", 0.0), o("b", 60.0), o("c", 75.0)];
        assert_eq!(which(&all, "2", 3.0, 0.0), Some("a"));
        assert_eq!(which(&all, "2", 62.0, 0.0), None, "b or c");
        assert_eq!(which(&all, "2", 25.0, 0.0), None);
        assert_eq!(which(&all, "9", 0.0, 0.0), None);
    }
    /// Four pictures a second of public videos, this part of them; not in this repository.
    #[test]
    fn on_real_videos() {
        let words = Words::default();
        for v in std::env::var("PICKED").unwrap_or("cao2".into()).split(',') {
            let Ok(b) = std::fs::read(format!("{}/../../local/研究/原神/视频/{v}.rgb", env!("CARGO_MANIFEST_DIR"))) else { continue };
            let (mut had, mut most) = (vec![], 0.0f32);
            for (n, f) in b.chunks_exact(260 * 200 * 3).enumerate() {
                let px: Vec<u8> = (0..TALL).flat_map(|y| (0..WIDE).flat_map(move |x| { let i = ((y + TOP - 340) * 260 + x + LEFT - 70) * 3; [f[i], f[i + 1], f[i + 2], 255] })).collect();
                let s = words.best(&px);
                if s >= ALIKE { had.push((n as f32 / 4.0, s)); } else { most = most.max(s); }
            }
            let mut events: Vec<(f32, f32, f32)> = vec![];
            for (t, s) in had { match events.last_mut() { Some(e) if t - e.1 <= 1.0 => { e.1 = t; e.2 = e.2.max(s); } _ => events.push((t, t, s)) } }
            println!("{v}: {} lines, of the others at most {most:.2}\n{events:?}", events.len());
        }
    }
}
