//! The sheets of a plugin from their files: a picture each, or several laid upon each other, as overlay.wit says.

use crate::atlas::Sheet;
use crate::files::Where;
use crate::hub::Miss;
use crate::picture::Image;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Laid { layers: Vec<Layer>, /// Else it is as large as the last layer.
    size: Option<(usize, usize)>, /// It also opens without those that could not be fetched.
    #[serde(default)] gaps: bool, /// How bright it is where nothing is laid, if that is to be compared.
    #[serde(default)] ground: Option<u8>, #[serde(default)] levels: Option<(u8, u8)> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    file: String,
    #[serde(default)] x: f64,
    #[serde(default)] y: f64,
    #[serde(default = "one")] per: f64,
    #[serde(default = "one")] light: f64,
    /// How bright the game draws what is that bright in the file, by steps between which it is even; else as it is.
    #[serde(default)] curve: Vec<(u8, u8)>,
}
fn one() -> f64 { 1.0 }
impl Layer {
    /// The same for a picture made so many times smaller.
    fn of(&self, by: usize) -> Layer { let by = by as f64; Layer { file: String::new(), x: self.x / by, y: self.y / by, per: self.per / by, light: self.light, curve: self.curve.clone() } }
}

/// Brightness in 1/256 and what is there, from 0 to 255.
struct Gray { w: usize, h: usize, light: Vec<u16>, there: Vec<u8>, /// How many of its picture's pixels one of these is wide.
    by: usize }
impl Gray {
    /// Made smaller by a whole number, `by`, if it is much larger than it is laid: the floors of some maps are as large as all of their level, and a
    /// hundred of those would take gigabytes and half a minute. A pixel between is then the average of those in it.
    fn read(b: &[u8], by: usize) -> Result<Gray, String> {
        if by >= SMALLER && let Some(g) = Gray::smaller(b, by)? { return Ok(g) }
        let i = Image::decode(b)?;
        let (light, there) = i.rgba.chunks_exact(4).map(|p| (p[0] as u16 * 77 + p[1] as u16 * 151 + p[2] as u16 * 28, p[3])).unzip();
        Ok(Gray { w: i.w as usize, h: i.h as usize, light, there, by: 1 })
    }
    /// Row by row, for a large PNG with a palette. None if it is another picture.
    fn smaller(b: &[u8], by: usize) -> Result<Option<Gray>, String> {
        if !b.starts_with(b"\x89PNG") { return Ok(None) }
        let mut d = png::Decoder::new(std::io::Cursor::new(b));
        d.set_transformations(png::Transformations::IDENTITY);
        let mut rows = d.read_info().map_err(|e| e.to_string())?;
        let i = rows.info();
        let (w, h) = (i.width as usize, i.height as usize);
        let Some(palette) = i.palette.as_ref().filter(|_| i.color_type == png::ColorType::Indexed && i.bit_depth == png::BitDepth::Eight && !i.interlaced && w.saturating_mul(h) <= LARGEST * 2) else { return Ok(None) };
        let clear = i.trns.as_deref().unwrap_or(&[]);
        // Of each colour how much is there, and that times how bright it is.
        let colours: Vec<(u32, u32)> = (0..256).map(|c| { let p = palette.get(c * 3..c * 3 + 3).unwrap_or(&[0; 3]); let there = clear.get(c).map_or(255, |t| *t as u32); (there, (p[0] as u32 * 77 + p[1] as u32 * 151 + p[2] as u32 * 28) * there / 255) }).collect();
        let (cols, lines) = (w.div_ceil(by), h.div_ceil(by));
        let mut g = Gray { w: cols, h: lines, light: Vec::with_capacity(cols * lines), there: Vec::with_capacity(cols * lines), by };
        let (mut sums, mut n) = (vec![(0u32, 0u64); cols], 0);
        while let Some(row) = rows.next_row().map_err(|e| e.to_string())? {
            for (s, cell) in sums.iter_mut().zip(row.data().chunks(by)) { for c in cell { let (there, light) = colours[*c as usize]; s.0 += there; s.1 += light as u64; } }
            n += 1;
            if n % by == 0 || n == h {
                for s in &mut sums {
                    g.there.push((s.0 / (by * by) as u32) as u8);
                    g.light.push(if s.0 == 0 { 0 } else { (s.1 * 255 / s.0 as u64).min(65535) as u16 });
                    *s = (0, 0);
                }
            }
        }
        Ok(Some(g))
    }
    fn sheet(self) -> Option<Sheet> { Sheet::new(self.w, self.h, self.light.iter().map(|l| (l >> 8) as u8).collect(), Some(&self.there)) }
    fn sheet_as_it_is(self) -> Option<Sheet> { Sheet::halved(self.w, self.h, self.light.iter().map(|l| (l >> 8) as u8).collect(), Some(&self.there), 0) }
    /// Half as large, a pixel for four, each as much as is there of it.
    fn half(&self) -> Gray {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let (light, there) = (0..w * h).map(|i| {
            let (x, y) = (i % w * 2, i / w * 2);
            let (mut sum, mut part) = (0u32, 0u32);
            for k in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].into_iter().filter(|p| p.0 < self.w && p.1 < self.h).map(|p| p.1 * self.w + p.0) { sum += self.light[k] as u32 * self.there[k] as u32; part += self.there[k] as u32; }
            (sum.checked_div(part).unwrap_or(0) as u16, (part / 4) as u8)
        }).unzip();
        Gray { w, h, light, there, by: self.by }
    }
    /// As the game draws it.
    fn drawn(&self, curve: &[(u8, u8)]) -> Gray {
        let to = |v: u8| match curve.iter().position(|c| c.0 >= v) {
            Some(0) => curve[0].1 as f64,
            Some(i) => { let (a, b) = (curve[i - 1], curve[i]); a.1 as f64 + (b.1 as f64 - a.1 as f64) * (v - a.0) as f64 / (b.0 - a.0) as f64 }
            None => curve.last().map_or(v, |c| c.1) as f64,
        };
        let all: Vec<u16> = (0..=255).map(|v| (to(v) * 256.0) as u16).collect();
        Gray { w: self.w, h: self.h, light: self.light.iter().map(|l| all[(l >> 8) as usize]).collect(), there: self.there.clone(), by: self.by }
    }
    /// Lays one upon what is there.
    fn lay(&mut self, l: &Layer, g: &Gray) {
        if !l.curve.is_empty() { return self.lay(&Layer { file: String::new(), curve: vec![], ..*l }, &g.drawn(&l.curve)) }
        // `at` looks at four pixels: of a much finer picture it would miss the thin lines between them.
        if l.per > 2.5 && g.w.min(g.h) > 1 { return self.lay(&Layer { file: String::new(), curve: vec![], x: l.x / 2.0, y: l.y / 2.0, per: l.per / 2.0, ..*l }, &g.half()) }
        let (w, h) = (self.w, self.h);
        // Only where it lies; half a pixel beyond its edge it still shows a little.
        let reach = |at: f64, size: usize, most: usize| (((-0.5 - at) / l.per - 0.5).floor().clamp(0.0, most as f64) as usize, ((size as f64 + 0.5 - at) / l.per + 0.5).ceil().clamp(0.0, most as f64) as usize);
        let ((x0, x1), (y0, y1)) = (reach(l.x, g.w, w), reach(l.y, g.h, h));
        if x0 >= x1 || y0 >= y1 { return; }
        let rows = (y1 - y0).div_ceil(4).max(64);
        std::thread::scope(|s| for (n, (light, there)) in self.light[y0 * w..y1 * w].chunks_mut(rows * w).zip(self.there[y0 * w..y1 * w].chunks_mut(rows * w)).enumerate() {
            let mut work = move || for (j, (light, there)) in light.chunks_exact_mut(w).zip(there.chunks_exact_mut(w)).enumerate() {
                let y = l.y + ((y0 + n * rows + j) as f64 + 0.5) * l.per;
                for i in x0..x1 {
                    let (bright, part) = g.at(l.x + (i as f64 + 0.5) * l.per, y);
                    if part <= 0.0 { continue; }
                    // `bright` holds its share already.
                    let below = there[i] as f64 / 255.0 * (1.0 - part);
                    let all = part + below;
                    light[i] = ((bright * l.light + light[i] as f64 / 256.0 * below) / all * 256.0).round().min(65535.0) as u16;
                    there[i] = (all * 255.0).round() as u8;
                }
            };
            if y1 - y0 <= rows { work() } else { s.spawn(work); }
        });
    }
    /// Between pixels; x and y from the corner. How bright, times how much of it is there, and that: nothing outside.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (x - i, y - j);
        let mut all = (0.0, 0.0);
        for (dx, dy, part) in [(0.0, 0.0, (1.0 - u) * (1.0 - v)), (1.0, 0.0, u * (1.0 - v)), (0.0, 1.0, (1.0 - u) * v), (1.0, 1.0, u * v)] {
            let (i, j) = (i + dx, j + dy);
            if part == 0.0 || i < 0.0 || j < 0.0 || i >= self.w as f64 || j >= self.h as f64 { continue; }
            let k = j as usize * self.w + i as usize;
            let part = self.there[k] as f64 / 255.0 * part;
            all.0 += self.light[k] as f64 / 256.0 * part;
            all.1 += part;
        }
        all
    }
}

/// Layers upon each other are a few; as the tiles of a map there may be many.
const LAYERS: usize = 8;
/// From so many of a picture's pixels in one of the sheet's it is read smaller.
const SMALLER: usize = 4;
const TILES: usize = 4096;
/// Pixels of a sheet laid from tiles: they are all kept, as its author has chosen how fine they are.
const LARGEST: usize = 32 << 20;

/// `find`: where these files are, asked for all together, so that all that are missing come. `spoilt` hears of each that is there and is no picture.
pub fn open(files: &[String], find: impl Fn(&[String]) -> Vec<Result<Where, Miss>>, spoilt: &(dyn Fn(&str) + Sync)) -> Result<Vec<Sheet>, String> {
    let mut found: HashMap<String, Result<Where, Miss>> = files.iter().cloned().zip(find(files)).collect();
    let read = |found: &HashMap<String, Result<Where, Miss>>, f: &str| match found.get(f) { Some(Ok(w)) => w.read().map_err(|e| format!("{f}: {e}")), Some(Err(m)) => Err(m.clone().why()), None => Err(format!("{f}: not asked for")) };
    let plans = files.iter().map(|f| {
        if !f.ends_with(".json") { return Ok(None); }
        let l: Laid = serde_json::from_slice(&read(&found, f)?).map_err(|e| format!("{f}: {e}"))?;
        let bad = l.layers.iter().any(|l| ![l.x, l.y, l.per, l.light].iter().all(|n| n.is_finite()) || l.per <= 0.0 || !(0.0..=1.0).contains(&l.light) || l.curve.windows(2).any(|c| c[0].0 >= c[1].0));
        let most = if l.size.is_some() { TILES } else { LAYERS };
        if l.layers.is_empty() || l.layers.len() > most || bad { return Err(format!("{f}: one to {most} layers, `per` above 0, `light` from 0 to 1, `curve` with rising steps")); }
        if l.size.is_some_and(|(w, h)| w == 0 || h == 0 || w.saturating_mul(h) > LARGEST) { return Err(format!("{f}: `size` of at most {} million pixels", LARGEST >> 20)); }
        Ok(Some(l))
    }).collect::<Result<Vec<_>, String>>()?;
    let layers = || plans.iter().flatten().flat_map(|p| &p.layers);
    let mut more: Vec<String> = layers().map(|l| l.file.clone()).filter(|f| !found.contains_key(f)).collect();
    more.sort();
    more.dedup();
    found.extend(more.iter().cloned().zip(find(&more)));
    // Where there may be gaps, one that could not be had is one.
    let gaps: HashSet<&str> = plans.iter().flatten().filter(|p| p.gaps).flat_map(|p| &p.layers).map(|l| l.file.as_str()).collect();
    // The first that is missing, before anything is read in vain.
    for f in files.iter().chain(&more) { match found.get(f) { Some(Err(Miss::Failed(..))) if gaps.contains(f.as_str()) => {} Some(Err(m)) => return Err(m.clone().why()), _ => {} } }

    // One that lies below several is read once.
    let mut uses: HashMap<&str, usize> = HashMap::new();
    // How much smaller each may be read: as fine as the finest of its sheets needs it, and not at all if its pixels are drawn otherwise, one by one.
    let mut by: HashMap<&str, usize> = HashMap::new();
    for l in layers() { *uses.entry(&l.file).or_default() += 1; let n = by.entry(&l.file).or_insert(usize::MAX); *n = (*n).min(if l.curve.is_empty() { l.per as usize } else { 1 }); }
    let by = |f: &str| by.get(f).copied().filter(|n| *n >= SMALLER).unwrap_or(1);
    let gray = |f: &str| read(&found, f).and_then(|b| Gray::read(&b, by(f)).map_err(|e| { spoilt(f); format!("{f}: {e}") }));
    let mut kept: HashMap<&str, Gray> = HashMap::new();
    files.iter().zip(&plans).map(|(f, plan)| {
        let Some(plan) = plan else { return gray(f)?.sheet().ok_or(format!("{f}: an empty picture")) };
        let mut all = plan.size.map(|(w, h)| Gray { w, h, light: vec![plan.ground.unwrap_or(0) as u16 * 256; w * h], there: vec![if plan.ground.is_some() { 255 } else { 0 }; w * h], by: 1 });
        // A few at a time, read by several threads: a plugin waits for it, and the game goes on beside it.
        for part in if plan.size.is_some() { plan.layers.chunks(16) } else { plan.layers.chunks(LAYERS) } {
            let mut new: Vec<&str> = part.iter().map(|l| l.file.as_str()).filter(|f| !kept.contains_key(f)).collect();
            new.sort();
            new.dedup();
            let read: Vec<Result<Gray, String>> = std::thread::scope(|s| {
                let threads: Vec<_> = new.chunks(new.len().div_ceil(4).max(1)).map(|c| s.spawn(|| c.iter().map(|f| gray(f)).collect::<Vec<_>>())).collect();
                threads.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
            });
            for (f, g) in new.iter().zip(read) { match g { Ok(g) => { kept.insert(f, g); } Err(_) if plan.gaps => {} Err(e) => return Err(e) } }
            if all.is_none() { let top = plan.layers.last().and_then(|l| kept.get(l.file.as_str())).ok_or("a sheet without its last layer")?; all = Some(Gray { w: top.w, h: top.h, light: vec![0; top.w * top.h], there: vec![0; top.w * top.h], by: 1 }); }
            if let Some(all) = &mut all { for l in part { if let Some(g) = kept.get(l.file.as_str()) { all.lay(&l.of(g.by), g); } } }
            kept.retain(|f, _| uses.get(f).is_some_and(|n| *n > 1));
        }
        let mut all = all.ok_or("no layers")?;
        if let Some((from, to)) = plan.levels { let (from, to) = (from as u32 * 256, to as u32 * 256); all.light.iter_mut().for_each(|l| *l = ((*l as u32).clamp(from, to.max(from)) - from).checked_mul(255 * 256).map_or(0, |v| v / (to.max(from + 1) - from)) as u16); }
        if plan.size.is_some() { all.sheet_as_it_is() } else { all.sheet() }.ok_or(format!("{f}: an empty picture"))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(w: usize, h: usize, px: &[(u8, u8)]) -> Gray { Gray { w, h, light: px.iter().map(|p| p.0 as u16 * 256).collect(), there: px.iter().map(|p| p.1).collect(), by: 1 } }
    fn lay(all: &[(&Layer, &Gray)]) -> Gray { let (w, h) = all.last().map(|l| (l.1.w, l.1.h)).unwrap(); let mut g = Gray { w, h, light: vec![0; w * h], there: vec![0; w * h], by: 1 }; for (l, on) in all { g.lay(l, on); } g }
    fn layer(x: f64, y: f64, per: f64, light: f64) -> Layer { Layer { file: String::new(), x, y, per, light, curve: vec![] } }

    #[test]
    fn thin_lines_stay_when_it_is_made_smaller_and_a_curve_changes_the_brightness_first() {
        // A line of one pixel in every eight, white on black: shrunk to an eighth all of it is an eighth as bright.
        let px: Vec<(u8, u8)> = (0..64 * 64).map(|i| (if i % 8 == 3 { 240 } else { 0 }, 255)).collect();
        let fine = gray(64, 64, &px);
        let on = |l: Layer| { let mut g = Gray { w: 8, h: 8, light: vec![0; 64], there: vec![0; 64], by: 1 }; g.lay(&l, &fine); g };
        assert!(on(layer(0.0, 0.0, 8.0, 1.0)).light.iter().all(|l| l >> 8 == 30));
        let turned = on(Layer { curve: vec![(0, 200), (120, 100), (240, 40)], ..layer(0.0, 0.0, 8.0, 1.0) });
        assert!(turned.light.iter().all(|l| l >> 8 == 180), "{:?}", turned.light[0] >> 8);
        let steps = fine.drawn(&[(10, 0), (250, 240)]);
        assert_eq!((steps.light[0] >> 8, steps.light[3] >> 8), (0, 230));
    }
    #[test]
    fn the_upper_one_hides_the_lower_where_it_is() {
        let below = gray(4, 2, &[(10, 255), (20, 255), (30, 255), (40, 255), (50, 255), (60, 255), (70, 255), (80, 255)]);
        let above = gray(2, 2, &[(200, 255), (200, 0), (200, 51), (0, 0)]);
        let a = lay(&[(&layer(1.0, 0.0, 1.0, 0.5), &below), (&layer(0.0, 0.0, 1.0, 1.0), &above)]);
        assert_eq!(a.light.iter().map(|l| l >> 8).collect::<Vec<_>>(), [200, 15, 64, 35]);
        assert_eq!(a.there, [255; 4]);
        // Two of its pixels for one, and nothing beyond its edge.
        let a = lay(&[(&layer(2.0, 0.0, 2.0, 1.0), &below), (&layer(0.0, 0.0, 1.0, 1.0), &gray(2, 1, &[(0, 0), (0, 0)]))]);
        assert_eq!((a.light[0] >> 8, a.there[0], a.there[1]), (55, 255, 0));
    }

    #[test]
    fn a_large_picture_with_a_palette_is_read_smaller() {
        let mut b = vec![];
        let mut e = png::Encoder::new(&mut b, 10, 9);
        e.set_color(png::ColorType::Indexed);
        e.set_palette(vec![0, 0, 0, 200, 200, 200, 100, 100, 100]);
        e.set_trns(vec![0]);
        // Bright on the left, half as bright in the middle, and nothing further on.
        let row = [1, 1, 1, 1, 2, 2, 0, 0, 0, 0];
        e.write_header().and_then(|mut w| w.write_image_data(&row.repeat(9))).unwrap();
        let g = Gray::read(&b, 4).unwrap();
        assert_eq!((g.w, g.h, g.by), (3, 3, 4));
        assert_eq!(g.light[..3].iter().map(|l| l >> 8).collect::<Vec<_>>(), [200, 100, 0]);
        assert_eq!((g.there[0], g.there[1], g.there[2], g.there[6]), (255, 127, 0, 63));
        let all = Gray::read(&b, 1).unwrap();
        assert_eq!((all.w, all.by, all.there[9]), (10, 1, 0));
    }

    #[test]
    fn all_that_is_missing_is_asked_for() {
        let asked = std::cell::RefCell::new(vec![]);
        let plan: std::sync::Arc<[u8]> = br#"{"layers":[{"file":"a.png","light":0.5},{"file":"b.png"}]}"#.as_slice().into();
        let r = open(&["s.json".into()], |names| names.iter().map(|n| { asked.borrow_mut().push(n.clone()); if n == "s.json" { Ok(Where::Bytes(plan.clone())) } else { Err(Miss::Nowhere(format!("no {n}"))) } }).collect(), &|_| ());
        assert_eq!((r.unwrap_err(), asked.into_inner()), ("no a.png".to_string(), vec!["s.json".to_string(), "a.png".into(), "b.png".into()]));
        // Tiles: as large as said, what lies nowhere is not there, and one that cannot be had is a gap if gaps may be.
        let tile = |v: u8| Where::Bytes(crate::picture::Image { w: 2, h: 2, rgba: [v, v, v, 255].repeat(4) }.png().unwrap().into());
        let tiles = |gaps: bool| open(&["m.json".into()], |names| names.iter().map(|n| match n.as_str() {
            "m.json" => Ok(Where::Bytes(format!(r#"{{"size":[6,2],"gaps":{gaps},"layers":[{{"file":"a"}},{{"file":"b","x":-2}},{{"file":"c","x":-4}}]}}"#).as_bytes().into())),
            "a" => Ok(tile(100)), "c" => Ok(tile(200)), _ => Err(Miss::Failed("no b".into(), Default::default())),
        }).collect(), &|_| ());
        assert_eq!(tiles(false).unwrap_err(), "no b");
        assert_eq!(tiles(true).unwrap()[0].size(), (6.0, 2.0));
        // Where nothing is laid it is as bright as said, and what is darker or brighter than the levels becomes black or white.
        let r = open(&["m.json".into()], |names| names.iter().map(|n| if n == "a" { Ok(tile(150)) } else { Ok(Where::Bytes(br#"{"size":[3,2],"ground":60,"levels":[100,200],"layers":[{"file":"a"}]}"#.as_slice().into())) }).collect(), &|_| ()).unwrap();
        // 0 would mean that nothing is there.
        assert_eq!(r[0].finest(), [127, 127, 1, 127, 127, 1]);
        let bad = open(&["s.json".into()], |names| names.iter().map(|_| Ok(Where::Bytes(br#"{"layers":[{"file":"a","per":0}]}"#.as_slice().into()))).collect(), &|_| ());
        assert!(bad.unwrap_err().contains("above 0"));
        // One that is there and is no picture is named, also where it may be a gap.
        for gaps in [false, true] {
            let heard = std::sync::Mutex::new(vec![]);
            let plan = format!(r#"{{"size":[4,2],"gaps":{gaps},"layers":[{{"file":"a"}},{{"file":"b","x":-2}}]}}"#);
            let r = open(&["m.json".into()], |names| names.iter().map(|n| Ok(match n.as_str() { "a" => tile(150), "b" => Where::Bytes(b"RIFF half of it".as_slice().into()), _ => Where::Bytes(plan.as_bytes().into()) })).collect(), &|f| heard.lock().unwrap().push(f.to_string()));
            assert_eq!((r.is_ok(), heard.into_inner().unwrap()), (gaps, vec!["b".to_string()]));
        }
    }
}
