//! A part of a chart's picture as a picture of its own: `chart.json#x,y,wide,high`, in metres, as names.md says of a chart's `picture`.
//! With `,o` at the end a ring stands in its middle. Of any other picture, `photo.webp#x,y,wide,high`, in shares of it from 0 to 1.

use crate::files::Where;
use crate::picture::Image;
use serde::Deserialize;

/// So wide and high it is made at most.
const WIDE: u32 = 960;
const HIGH: u32 = 960;
/// A finer level is taken while a pixel of this one would be so many of the cut's.
const COARSE: f64 = 1.25;
/// Tiles that one cut may be laid from.
const TILES: usize = 36;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part { x: f64, y: f64, w: f64, h: f64, ring: bool }
/// The tiles it lies on, each with its place and, if that is said, its width in metres. Of a picture that is no chart: that alone, and `per` 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut { part: Part, per: f64, tiles: Vec<(Where, f64, f64, Option<f64>)> }

#[derive(Deserialize)]
struct Levels { levels: Vec<Level> }
#[derive(Deserialize)]
struct Level { per: f64, tiles: Vec<Tile> }
#[derive(Deserialize)]
#[serde(untagged)]
enum Tile { Part(String, f64, f64, f64, f64), Whole(String, f64, f64) }
impl Tile { fn at(&self) -> (&str, f64, f64, Option<(f64, f64)>) { match self { Tile::Part(n, x, y, w, h) => (n, *x, *y, Some((*w, *h))), Tile::Whole(n, x, y) => (n, *x, *y, None) } } }

/// The file and what is wanted of it. None if it is any other name.
pub fn of(name: &str) -> Option<(&str, Part)> {
    let (file, part) = name.split_once('#')?;
    let chart = file.ends_with(".json");
    let (part, ring) = part.strip_suffix(",o").map_or((part, false), |p| (p, true));
    let n: Vec<f64> = part.split(',').map(|n| n.parse().ok().filter(|n: &f64| n.is_finite())).collect::<Option<_>>()?;
    let &[x, y, w, h] = &n[..] else { return None };
    let good = if chart { (0.1..=10.0).contains(&(w / h)) } else { !ring && x >= 0.0 && y >= 0.0 && x + w <= 1.0 && y + h <= 1.0 };
    (w > 0.0 && h > 0.0 && good).then_some((file, Part { x, y, w, h, ring }))
}

/// Of a picture that is no chart.
pub fn part(picture: Where, part: Part) -> Cut { Cut { part, per: 0.0, tiles: vec![(picture, 0.0, 0.0, None)] } }
/// `find` is asked for every tile, also after one is missing, so that all of them come.
pub fn cut<E: From<String>>(picture: &[u8], part: Part, mut find: impl FnMut(&str) -> Result<Where, E>) -> Result<Cut, E> {
    let l: Levels = serde_json::from_slice(picture).map_err(|e| format!("the picture of a chart: {e}"))?;
    let wide = WIDE as f64;
    let level = l.levels.iter().filter(|l| l.per > 0.0).find(|l| l.per <= part.w / wide * COARSE).or(l.levels.iter().rfind(|l| l.per > 0.0)).ok_or("the picture of a chart has no levels".to_string())?;
    let on = |x: f64, y: f64, size: Option<(f64, f64)>| size.is_none_or(|(w, h)| x < part.x + part.w && y < part.y + part.h && x + w > part.x && y + h > part.y);
    let tiles: Vec<_> = level.tiles.iter().map(Tile::at).filter(|t| on(t.1, t.2, t.3)).collect();
    if tiles.is_empty() || tiles.len() > TILES { return Err(format!("a cut lies on {} tiles, 1 to {TILES} are possible", tiles.len()).into()); }
    let found: Vec<_> = tiles.into_iter().map(|(n, x, y, size)| find(n).map(|at| (at, x, y, size.map(|s| s.0)))).collect();
    Ok(Cut { part, per: level.per, tiles: found.into_iter().collect::<Result<_, E>>()? })
}

impl Cut {
    pub fn read(&self) -> Result<Vec<u8>, String> {
        let p = self.part;
        if self.per == 0.0 {
            let i = Image::decode(&self.tiles.first().ok_or("a part of nothing")?.0.read()?)?;
            let at = |v: f64, size: u32| (v * size as f64).round().min(size as f64) as usize;
            let ((x0, x1), (y0, y1)) = ((at(p.x, i.w), at(p.x + p.w, i.w)), (at(p.y, i.h), at(p.y + p.h, i.h)));
            if x0 >= x1 || y0 >= y1 { return Err("a part of a picture without a pixel".into()) }
            let rgba = i.rgba.chunks_exact(i.w as usize * 4).take(y1).skip(y0).flat_map(|row| row[x0 * 4..x1 * 4].iter().copied()).collect();
            return Image { w: (x1 - x0) as u32, h: (y1 - y0) as u32, rgba }.png()
        }
        // Not finer than what it is made from, and half as large again at most.
        let k = (WIDE as f64 / p.w).min(HIGH as f64 / p.h).min(1.5 / self.per);
        let (w, h) = (((p.w * k).round() as u32).max(1), ((p.h * k).round() as u32).max(1));
        let mut rgba = vec![0u8; w as usize * h as usize * 4];
        for (at, x, y, wide) in &self.tiles {
            let i = Image::decode(&at.read()?)?;
            let per = wide.map_or(self.per, |m| m / i.w as f64);
            let range = |from: f64, size: u32, start: f64, most: u32| (((from - start) * k).floor().clamp(0.0, most as f64) as u32, ((from + size as f64 * per - start) * k).ceil().clamp(0.0, most as f64) as u32);
            let ((x0, x1), (y0, y1)) = (range(*x, i.w, p.x, w), range(*y, i.h, p.y, h));
            for j in y0..y1 {
                for n in x0..x1 {
                    let c = between(&i, (p.x + (n as f64 + 0.5) / k - x) / per - 0.5, (p.y + (j as f64 + 0.5) / k - y) / per - 0.5);
                    let to = &mut rgba[(j as usize * w as usize + n as usize) * 4..][..4];
                    let part = c[3] / 255.0;
                    for q in 0..3 { to[q] = (c[q] * part + to[q] as f64 * (1.0 - part)).round() as u8; }
                    to[3] = 255;
                }
            }
        }
        for a in rgba.chunks_exact_mut(4) { a[3] = 255; }
        if p.ring { ring(&mut rgba, w, h); }
        Image { w, h, rgba }.png()
    }
}

/// The colour between four pixels; beyond the edge that of the last one, so that tiles join.
fn between(i: &Image, x: f64, y: f64) -> [f64; 4] {
    let (l, t) = (x.floor(), y.floor());
    let (u, v) = (x - l, y - t);
    let at = |x: f64, y: f64| { let k = (y.clamp(0.0, i.h as f64 - 1.0) as usize * i.w as usize + x.clamp(0.0, i.w as f64 - 1.0) as usize) * 4; &i.rgba[k..k + 4] };
    let (a, b, c, d) = (at(l, t), at(l + 1.0, t), at(l, t + 1.0), at(l + 1.0, t + 1.0));
    std::array::from_fn(|q| (a[q] as f64 * (1.0 - u) + b[q] as f64 * u) * (1.0 - v) + (c[q] as f64 * (1.0 - u) + d[q] as f64 * u) * v)
}
/// White between two dark lines, so that it can be seen on any ground.
fn ring(rgba: &mut [u8], w: u32, h: u32) {
    let (r, thick) = (h as f32 * 0.075, h as f32 * 0.009);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    for (n, p) in rgba.chunks_exact_mut(4).enumerate() {
        let off = ((n as u32 % w) as f32 + 0.5 - cx).hypot((n as u32 / w) as f32 + 0.5 - cy) - r;
        let part = |to: f32| (to + 0.5 - off.abs()).clamp(0.0, 1.0);
        for (light, share) in [(0.0, part(thick * 1.7) * 0.7), (255.0, part(thick))] { for c in &mut p[..3] { *c = (light * share + *c as f32 * (1.0 - share)).round() as u8; } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_a_part() {
        assert_eq!(of("chart-0.json#-40,10.5,80,45,o"), Some(("chart-0.json", Part { x: -40.0, y: 10.5, w: 80.0, h: 45.0, ring: true })));
        for no in ["photos/a#1,2,3,4", "chart-0.json", "c.json#1,2,3", "c.json#1,2,0,4", "c.json#1,2,NaN,4", "c.json#1,2,3,4,5", "c.json#0,0,100,1"] { assert_eq!(of(no), None, "{no}"); }
    }
    #[test]
    fn a_part_of_a_photo_leaves_its_edge_out() {
        let rgba: Vec<u8> = (0..10 * 20).flat_map(|i| [(i / 10) as u8 * 10, (i % 10) as u8, 0, 255]).collect();
        let photo = Where::Bytes(Image { w: 10, h: 20, rgba }.png().unwrap().into());
        let (name, p) = of("photos/a.webp#0,0,1,0.95").unwrap();
        assert_eq!(name, "photos/a.webp");
        let i = Image::decode(&part(photo, p).read().unwrap()).unwrap();
        assert_eq!((i.w, i.h, i.rgba[4 * 185], i.rgba[4 * 185 + 1]), (10, 19, 180, 5));
        for bad in ["a.jpg#0,0,1,1.1", "a.jpg#0,0,1,0", "a.jpg#-0.1,0,1,1", "a.jpg#0,0,1,0.9,o"] { assert!(of(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn it_is_laid_from_the_tiles_it_lies_on() {
        let tile = |v: u8| Where::Bytes(Image { w: 64, h: 64, rgba: [v, 0, 0, 255].repeat(64 * 64) }.png().unwrap().into());
        let plan = br#"{"levels":[{"per":8,"tiles":[["far",0,0]]},{"per":0.5,"tiles":[["a",0,0,32,32],["b",32,0,32,32],["c",0,32,32,32],["d",64,0,32,32]]}]}"#;
        let mut asked = vec![];
        let c = cut::<String>(plan, of("p.json#24,4,16,8").unwrap().1, |n| { asked.push(n.to_string()); Ok(tile(match n { "a" => 50, _ => 200 })) }).unwrap();
        assert_eq!(asked, ["a", "b"], "the finest there is, and no other tile");
        let i = Image::decode(&c.read().unwrap()).unwrap();
        assert_eq!((i.w, i.h), (48, 24), "half as large again as the tiles are");
        assert_eq!((i.rgba[0], i.rgba[47 * 4], i.rgba[23 * 4], i.rgba[24 * 4]), (50, 200, 50, 200));
        let mut asked = 0;
        assert!(cut::<String>(plan, of("p.json#24,4,16,8").unwrap().1, |_| { asked += 1; Err("on its way".into()) }).is_err());
        assert_eq!(asked, 2, "all that are missing come at once");
        assert!(cut::<String>(plan, of("p.json#924,4,16,8").unwrap().1, |_| Ok(tile(1))).is_err());
    }
}
