//! The lines in the lower left for what was just picked up: "灵感露珠 ×1", "奇想星 ×1", "钻石 ×5" out of a chest. Together with where the player
//! stands they tell which place it was. Only what can be nothing else is told.
use minimap::buoy::{Area, Corner, Cut, capture};
use minimap::{Clue, Plays, See};
use std::collections::BTreeMap;

/// Of a picture 720 high, as all lengths in pixels here.
const HIGH: f32 = 720.0;
const LEFT: usize = 30;
const TOP: usize = 404;
const WIDE: usize = 176;
const TALL: usize = 215;
pub const AT: Area = Area { origin: Corner::TopLeft, x: LEFT as f32 / HIGH, y: TOP as f32 / HIGH, w: WIDE as f32 / HIGH, h: TALL as f32 / HIGH };
/// A line stands for two seconds, that of a star for less than one.
pub const CLUE: Clue = Clue { id: "picked", at: AT, every: 200, change: 0.0, still: 0 };

/// The words, drawn with Noto Sans SC as large as the game writes them in each of its forms: a byte the width, one the height, then the pixels.
const DRAWN: &[u8] = include_bytes!("lines.bin");
const WORDS: usize = 12;
const AMOUNTS: [u32; 12] = [5, 10, 30, 50, 20, 15, 60, 100, 40, 400, 200, 300];
/// In each form: where a word begins, and how far after it the amount.
const FORMS: [(usize, usize); 2] = [(53, 13), (66, 16)];
const SHIFT: usize = 3;
/// How much alike a word has to be, and by how much more than any other.
const ALIKE: f32 = 0.62;
const LEADS: f32 = 0.06;
const AMOUNT: f32 = 0.6;
const DIAMONDS: usize = 2;
const EXPERIENCE: usize = 3;
/// A word of each beginning.
const STARTS: [usize; 7] = [0, 1, DIAMONDS, 5, 7, 9, 11];
/// How much alike the beginning has to be before the whole words are laid there, and how many steps from white to dark it has at least.
const START: f32 = 0.45;
const STEPS: u32 = 60;
/// The kinds that the words mean, as on the official map.
const KINDS: [i64; WORDS] = [12, 11, 0, 0, 132, 133, 145, 146, 167, 168, 244, 245];

struct Glyph { wide: usize, tall: usize, /// Less their mean, and the length of that.
    ink: Vec<f32>, long: f32 }
/// `starts`: the first two signs of the words, which are looked for first.
struct Form { words: Vec<Glyph>, starts: Vec<Glyph>, amounts: Vec<Glyph> }
impl Glyph {
    fn of(own: &[u8], from: usize, wide: usize, tall: usize) -> Glyph {
        let own: Vec<f32> = own.chunks_exact(from).flat_map(|r| &r[..wide]).map(|v| *v as f32).collect();
        let mean = own.iter().sum::<f32>() / own.len() as f32;
        let ink: Vec<f32> = own.iter().map(|v| v - mean).collect();
        Glyph { wide, tall, long: ink.iter().map(|v| v * v).sum::<f32>().sqrt(), ink }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line { Kind(i64), Diamonds(u32), Experience(u32), /// The two together, as no quest and no game gives them.
    Chest(u32) }

pub struct Reader { forms: Vec<Form> }
impl Default for Reader {
    fn default() -> Reader {
        let mut b = DRAWN;
        let mut next = || {
            let (wide, tall) = (b[0] as usize, b[1] as usize);
            let (own, rest) = b[2..].split_at(wide * tall);
            b = rest;
            (own, wide, tall)
        };
        Reader { forms: FORMS.iter().map(|_| {
            let words: Vec<_> = (0..WORDS).map(|_| next()).collect();
            let two = words[DIAMONDS].1;
            Form {
                starts: STARTS.iter().map(|i| Glyph::of(words[*i].0, words[*i].1, two, words[*i].2)).collect(),
                words: words.iter().map(|w| Glyph::of(w.0, w.1, w.1, w.2)).collect(),
                amounts: AMOUNTS.iter().map(|_| { let w = next(); Glyph::of(w.0, w.1, w.1, w.2) }).collect(),
            }
        }).collect() }
    }
}

/// The picture: of each pixel the darkest colour, for the words are white and hardly anything behind them is.
struct Seen { of: Vec<f32>, wide: usize, tall: usize }
impl Seen {
    fn alike(&self, g: &Glyph, x: usize, y: usize) -> f32 {
        if x + g.wide > self.wide || y + g.tall > self.tall { return 0.0 }
        let (mut sum, mut squares, mut both) = (0.0f32, 0.0f32, 0.0f32);
        for (j, ink) in g.ink.chunks_exact(g.wide).enumerate() {
            let own = &self.of[(y + j) * self.wide + x..][..g.wide];
            for (v, i) in own.iter().zip(ink) { sum += v; squares += v * v; both += v * i; }
        }
        let n = g.ink.len() as f32;
        // Where hardly anything is to be seen, nothing is like a word.
        both / (g.long * (squares - sum * sum / n).max(n * 9.0).sqrt())
    }
    fn best(&self, g: &Glyph, xs: std::ops::RangeInclusive<usize>, ys: std::ops::RangeInclusive<usize>) -> (f32, usize, usize) {
        xs.flat_map(|x| ys.clone().map(move |y| (x, y))).map(|(x, y)| (self.alike(g, x, y), x, y)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default()
    }
}

impl Reader {
    pub fn look(&self) -> Option<Vec<Line>> {
        let frame = capture::look(AT)?;
        let (w, h) = frame.size();
        let b = frame.read(Cut { x: 0, y: 0, w, h }, (WIDE as u32, TALL as u32), capture::Format::Rgba8);
        Some(self.read(&b, WIDE, TALL))
    }
    fn read(&self, rgba: &[u8], wide: usize, tall: usize) -> Vec<Line> {
        let seen = Seen { of: rgba.as_chunks::<4>().0.iter().map(|p| p[0].min(p[1]).min(p[2]) as f32).collect(), wide, tall };
        // Words are white on dark: rows without a good many steps from one to the other have none.
        let steps: Vec<u32> = seen.of.chunks_exact(wide).map(|r| r[20..70].windows(3).filter(|v| (v[0] - v[2]).abs() >= 40.0).count() as u32).collect();
        for (f, (x, after)) in self.forms.iter().zip(FORMS) {
            let (x, mut lines, mut y) = (x - LEFT, vec![], 0);
            let tall_word = f.words[0].tall;
            while y + tall_word <= tall {
                if steps[y..y + tall_word].iter().sum::<u32>() < STEPS { y += 1; continue }
                if !f.starts.iter().any(|g| (x - SHIFT..=x + SHIFT).any(|x| seen.alike(g, x, y) >= START)) { y += 1; continue }
                let mut all: Vec<((f32, usize, usize), usize)> = f.words.iter().enumerate().map(|(i, g)| (seen.best(g, x - SHIFT..=x + SHIFT, y..=y + 2), i)).collect();
                all.sort_by(|a, b| b.0.0.total_cmp(&a.0.0));
                let ((score, at, top), word) = all[0];
                #[cfg(test)]
                if score >= ALIKE && std::env::var("STEPS").is_ok() { println!("steps {} {word} {score:.2} {:.2} start {:.2}", steps[top..top + tall_word].iter().sum::<u32>(), all[1].0.0, f.starts.iter().map(|g| seen.alike(g, at, top)).fold(0.0, f32::max)); }
                if score < ALIKE || score < all[1].0.0 + LEADS { y += 1; continue }
                if word == DIAMONDS || word == EXPERIENCE {
                    let from = at + f.words[word].wide + after;
                    let mut n: Vec<(f32, u32)> = f.amounts.iter().zip(AMOUNTS).map(|(g, n)| (seen.best(g, from - 3..=from + 3, top..=top + 4).0, n)).collect();
                    n.sort_by(|a, b| b.0.total_cmp(&a.0));
                    if n[0].0 >= AMOUNT && n[0].0 >= n[1].0 + LEADS { lines.push(if word == DIAMONDS { Line::Diamonds(n[0].1) } else { Line::Experience(n[0].1) }); }
                } else { lines.push(Line::Kind(KINDS[word])); }
                y = top + tall_word;
            }
            if !lines.is_empty() { return lines }
        }
        vec![]
    }
}

/// A place that a line can mean.
pub struct Spot { pub id: String, pub kind: i64, pub chart: String, pub x: f64, pub y: f64, pub count: u32, /// It runs, or is chased from here: who has it may be anywhere near.
    pub runs: bool }

/// So close he stands when he takes it, as far as the minimap tells, and so much further away has to be what else it could be; in metres.
const REACH: f64 = 12.0;
const OTHER: f64 = 14.0;
/// So far a star may lead him.
const RUNS: f64 = 100.0;
/// How old the place may be at which he was seen last, in milliseconds.
const FRESH: u64 = 1000;
/// And while the game has put the minimap away: it does so while a chest opens and a star is shown, and he stands there.
const AWAY: u64 = 6000;
/// The minimap needs no longer to be gone after he was last seen on it.
const GOES: u64 = 700;
/// Without a line for so long, the next is a new one.
const GONE: u64 = 900;
/// The chests by what is in them, diamonds and experience, and their kinds.
const CHESTS: [(u32, u32, &[i64]); 3] = [(5, 10, &[13]), (10, 20, &[14]), (30, 40, &[15, 16])];
/// The other chests: what is in them is not known.
const ODD: [i64; 5] = [17, 147, 151, 152, 259];
/// Those of the kinds above that do not lie in piles.
pub const MEANT: [i64; 14] = [11, 132, 145, 167, 244, 13, 14, 15, 16, 17, 147, 151, 152, 259];

/// By one player: how many of a pile, and which are told.
#[derive(Default)]
struct Taken { of: BTreeMap<usize, u32>, told: Vec<usize> }
impl Taken {
    /// Whether these were the last of it.
    fn add(&mut self, i: usize, n: u32, all: u32) -> bool {
        let of = self.of.entry(i).or_default();
        *of += n;
        let last = *of >= all && !self.told.contains(&i);
        if last { self.told.push(i); }
        last
    }
}

#[derive(Default)]
pub struct Picked { reader: Reader, pub spots: Vec<Spot>, /// Of each line: how many of it stand there, at most, since there was none; and when it was last seen.
    lines: Vec<(Line, u32, u64)>, /// What the picture before had: only what is read twice counts, for one line comes in over the other.
    before: Vec<Line>, his: Taken, /// What was taken since nobody knows who plays.
    since: Option<Taken>, /// When the arrow was last seen on the minimap.
    arrow: u64 }

impl Picked {
    /// What is certainly taken now.
    pub fn changed(&mut self, see: &See) -> Vec<String> {
        if (see.arrow)().is_some() { self.arrow = see.now; }
        let Some(lines) = self.reader.look() else { return vec![] };
        self.read(&lines, see)
    }
    pub fn read(&mut self, now: &[Line], see: &See) -> Vec<String> {
        let chest = CHESTS.iter().find(|c| now.contains(&Line::Diamonds(c.0)) && now.contains(&Line::Experience(c.1))).map(|c| Line::Chest(c.0));
        let gift = now.iter().any(|l| matches!(l, Line::Diamonds(_) | Line::Experience(_)));
        // What comes with diamonds may begin like a star, as long as it moves.
        let now: Vec<Line> = now.iter().copied().filter(|l| matches!(l, Line::Kind(k) if !gift || *k != 11)).chain(chest).collect();
        let before = std::mem::replace(&mut self.before, now.clone());
        let mut lines: Vec<Line> = vec![];
        for l in &now { let n = |v: &[Line]| v.iter().filter(|o| *o == l).count(); if n(&lines) < n(&before) { lines.push(*l); } }
        self.lines.retain(|l| see.now < l.2 + GONE);
        let mut taken = vec![];
        let mut kinds: Vec<Line> = vec![];
        for l in &lines { if !kinds.contains(l) { kinds.push(*l); } }
        for line in kinds {
            let n = lines.iter().filter(|l| **l == line).count() as u32;
            let had = match self.lines.iter_mut().find(|l| l.0 == line) { Some(l) => { l.2 = see.now; let had = l.1; l.1 = had.max(n); had } None => { self.lines.push((line, n, see.now)); 0 } };
            if n <= had { continue }
            let which = self.which(line, see);
            #[cfg(not(test))] // The host writes it down, and there is none.
            minimap::buoy::log(&format!("picked up {line:?} {}, at {:.0} {:.0}, {} ms ago: {}", n - had, see.x, see.y, see.ago, which.map_or("which is not known", |i| &self.spots[i].id)));
            let Some(i) = which else { continue };
            if self.since.as_mut().unwrap_or(&mut self.his).add(i, n - had, self.spots[i].count) { taken.push(self.spots[i].id.clone()); }
        }
        taken
    }
    /// Returns what is whole now that all of it was taken by the same one.
    pub fn plays(&mut self, who: Plays) -> Vec<String> {
        let since = self.since.take().unwrap_or_default();
        match who {
            Plays::Unsure => { self.since = Some(Taken::default()); vec![] }
            Plays::Other => { self.his = since; vec![] }
            Plays::Same => since.of.into_iter().filter(|(i, n)| self.his.add(*i, *n, self.spots[*i].count)).map(|(i, _)| self.spots[i].id.clone()).collect(),
        }
    }
    fn which(&self, line: Line, see: &See) -> Option<usize> {
        let chart = see.chart.filter(|_| see.ago <= FRESH || see.ago <= AWAY && matches!(line, Line::Kind(11) | Line::Chest(_)) && self.arrow <= see.now - see.ago + GOES)?;
        let is = |s: &Spot| match line { Line::Kind(k) => s.kind == k, Line::Chest(n) => CHESTS.iter().any(|c| c.0 == n && c.2.contains(&s.kind)) || ODD.contains(&s.kind), _ => false };
        let mut near: Vec<(f64, usize)> = self.spots.iter().enumerate().filter(|(_, s)| s.chart == chart && is(s)).map(|(i, s)| ((s.x - see.x).hypot(s.y - see.y), i)).filter(|n| n.0 < RUNS).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (d, i) = *near.first()?;
        let clear = near.get(1).is_none_or(|n| n.0 >= d + OTHER) && !near.iter().skip(1).any(|n| self.spots[n.1].runs) && !ODD.contains(&self.spots[i].kind);
        (d <= REACH && clear).then_some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(now: u64, x: f64, ago: u64) -> See<'static> { See { now, chart: Some("1"), x, y: 0.0, z: None, ago, metres: 0.3, turn: 0.0, arrow: &|| None } }
    fn around(of: &[(&str, i64, f64, u32)]) -> Picked {
        Picked { spots: of.iter().map(|(id, kind, x, count)| Spot { id: id.to_string(), kind: *kind, chart: "1".into(), x: *x, y: 0.0, count: *count, runs: false }).collect(), ..Picked::default() }
    }
    /// What is taken once these lines were read, a fifth of a second apart.
    fn taken(p: &mut Picked, from: u64, x: f64, lines: &[&[Line]]) -> Vec<String> { lines.iter().enumerate().flat_map(|(i, l)| p.read(l, &at(from + 200 * i as u64, x, 200))).collect() }
    const DEW: Line = Line::Kind(12);
    const STAR: Line = Line::Kind(11);

    #[test]
    fn a_pile_is_taken_with_its_last_dew() {
        let mut p = around(&[("d1", 12, 0.0, 3), ("d2", 12, 40.0, 2)]);
        assert_eq!(taken(&mut p, 1000, 2.0, &[&[DEW], &[DEW, DEW], &[DEW, DEW]]), [""; 0]);
        assert_eq!(taken(&mut p, 9000, 2.0, &[&[DEW], &[DEW], &[DEW]]), ["d1"]);
        assert_eq!(taken(&mut p, 20000, 38.0, &[&[DEW, DEW], &[DEW]]), [""; 0], "the second was read only once");
    }
    /// The dews lie there for each account: that one of them has taken some is nothing to the other.
    #[test]
    fn each_player_has_his_own_piles() {
        let mut p = around(&[("d", 12, 0.0, 3), ("s", 11, 60.0, 1)]);
        assert_eq!(taken(&mut p, 1000, 60.0, &[&[STAR], &[STAR]]), ["s"]);
        assert_eq!(taken(&mut p, 9000, 1.0, &[&[DEW, DEW], &[DEW, DEW]]), [""; 0]);
        // Entered again, and it is the same one after all: the third dew was the last.
        p.plays(Plays::Unsure);
        assert_eq!(taken(&mut p, 20_000, 1.0, &[&[DEW], &[DEW]]), [""; 0]);
        assert_eq!(p.plays(Plays::Same), ["d"]);
        // Another one: he takes the star too, and needs all three dews.
        p.plays(Plays::Unsure);
        assert_eq!(taken(&mut p, 40_000, 60.0, &[&[STAR], &[STAR]]), ["s"]);
        assert_eq!(p.plays(Plays::Other), [""; 0]);
        assert_eq!(taken(&mut p, 50_000, 1.0, &[&[DEW, DEW], &[DEW, DEW]]), [""; 0]);
        assert_eq!(taken(&mut p, 60_000, 1.0, &[&[DEW], &[DEW]]), ["d"]);
        assert_eq!(taken(&mut p, 70_000, 60.0, &[&[STAR], &[STAR]]), [""; 0], "that is told");
    }
    #[test]
    fn nothing_is_told_that_could_be_another() {
        assert_eq!(taken(&mut around(&[("a", 11, 0.0, 1), ("b", 11, 12.0, 1)]), 1000, 2.0, &[&[STAR], &[STAR]]), [""; 0]);
        assert_eq!(taken(&mut around(&[("a", 11, 0.0, 1), ("b", 11, 40.0, 1)]), 1000, 2.0, &[&[STAR], &[STAR]]), ["a"]);
        assert_eq!(taken(&mut around(&[("a", 11, 0.0, 1)]), 1000, 20.0, &[&[STAR], &[STAR]]), [""; 0], "too far");
        let mut runs = around(&[("a", 11, 0.0, 1), ("b", 11, 80.0, 1)]);
        runs.spots[1].runs = true;
        assert_eq!(taken(&mut runs, 1000, 2.0, &[&[STAR], &[STAR]]), [""; 0], "the other may have come here");
    }
    #[test]
    fn a_chest_is_known_by_what_comes_out_of_it() {
        let (five, ten) = ([Line::Diamonds(5), Line::Experience(10)], [Line::Diamonds(10), Line::Experience(20)]);
        let near = || around(&[("small", 13, 0.0, 1), ("larger", 14, 3.0, 1), ("star", 11, 1.0, 1)]);
        assert_eq!(taken(&mut near(), 1000, 1.0, &[&five, &five]), ["small"]);
        assert_eq!(taken(&mut near(), 1000, 1.0, &[&ten, &ten]), ["larger"]);
        assert_eq!(taken(&mut near(), 1000, 1.0, &[&[Line::Diamonds(5)], &[Line::Diamonds(5)]]), [""; 0], "that was a gift");
        assert_eq!(taken(&mut near(), 1000, 1.0, &[&[five[0], STAR], &[five[0], STAR]]), [""; 0], "a longer word that begins like it");
    }
    #[test]
    fn an_old_place_counts_only_while_the_minimap_is_away() {
        let stood = |arrow: u64| { let mut p = around(&[("a", 11, 0.0, 1)]); p.arrow = arrow; [10_000, 10_200].iter().flat_map(|now| p.read(&[STAR], &at(*now, 1.0, now - 7000))).collect::<Vec<_>>() };
        assert_eq!(stood(7200), ["a"]);
        assert_eq!(stood(9800), [""; 0], "he may have walked on");
    }

    /// The part of the picture as raw colours, one after the other, from a recording that stays on this PC.
    #[test]
    fn lines_in_a_recording() {
        let Ok(name) = std::env::var("LINES") else { return };
        let b = std::fs::read(name).unwrap();
        let (r, began) = (Reader::default(), std::time::Instant::now());
        let (mut n, mut longest) = (0, 0.0f64);
        for (i, p) in b.chunks_exact(WIDE * TALL * 4).enumerate() {
            let one = std::time::Instant::now();
            let l = r.read(p, WIDE, TALL);
            longest = longest.max(one.elapsed().as_secs_f64());
            n += 1;
            if !l.is_empty() { println!("{:.2} {l:?}", i as f64 / 5.0); }
        }
        println!("{:.2} ms each, {:.1} at most", began.elapsed().as_secs_f64() * 1000.0 / n as f64, longest * 1000.0);
    }
}
