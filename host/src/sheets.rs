//! The sheets of a plugin from their files: a picture each, or several laid upon each other, as overlay.wit says.

use crate::atlas::Sheet;
use crate::files::Where;
use crate::hub::Miss;
use crate::picture::Image;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Laid { layers: Vec<Layer> }
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    file: String,
    #[serde(default)] x: f64,
    #[serde(default)] y: f64,
    #[serde(default = "one")] per: f64,
    #[serde(default = "one")] light: f64,
}
fn one() -> f64 { 1.0 }

/// Brightness in 1/256 and what is there, from 0 to 255.
struct Gray { w: usize, h: usize, light: Vec<u16>, there: Vec<u8> }
impl Gray {
    fn read(b: &[u8]) -> Result<Gray, String> {
        let i = Image::decode(b)?;
        let (light, there) = i.rgba.chunks_exact(4).map(|p| (p[0] as u16 * 77 + p[1] as u16 * 151 + p[2] as u16 * 28, p[3])).unzip();
        Ok(Gray { w: i.w as usize, h: i.h as usize, light, there })
    }
    fn sheet(self) -> Option<Sheet> { Sheet::new(self.w, self.h, self.light.iter().map(|l| (l >> 8) as u8).collect(), Some(&self.there)) }
    /// Between pixels; x and y from the corner. How bright, and how much of it is there: nothing outside.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = (x - 0.5, y - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (u, v) = (x - i, y - j);
        let mut all = (0.0, 0.0);
        for (dx, dy, part) in [(0.0, 0.0, (1.0 - u) * (1.0 - v)), (1.0, 0.0, u * (1.0 - v)), (0.0, 1.0, (1.0 - u) * v), (1.0, 1.0, u * v)] {
            let (i, j) = (i + dx, j + dy);
            if part == 0.0 || i < 0.0 || j < 0.0 || i >= self.w as f64 || j >= self.h as f64 { continue; }
            let k = j as usize * self.w + i as usize;
            all.0 += self.light[k] as f64 / 256.0 * part;
            all.1 += self.there[k] as f64 / 255.0 * part;
        }
        all
    }
}

/// `find`: where these files are, asked for all together, so that all that are missing come.
pub fn open(files: &[String], find: impl Fn(&[String]) -> Vec<Result<Where, Miss>>) -> Result<Vec<Sheet>, String> {
    let mut found: HashMap<String, Result<Where, String>> = files.iter().cloned().zip(find(files).into_iter().map(|r| r.map_err(Miss::why))).collect();
    let read = |found: &HashMap<String, Result<Where, String>>, f: &str| found.get(f).cloned().unwrap_or_else(|| Err(format!("{f}: not asked for")))?.read().map_err(|e| format!("{f}: {e}"));
    let plans = files.iter().map(|f| {
        if !f.ends_with(".json") { return Ok(None); }
        let l: Laid = serde_json::from_slice(&read(&found, f)?).map_err(|e| format!("{f}: {e}"))?;
        let bad = l.layers.iter().any(|l| ![l.x, l.y, l.per, l.light].iter().all(|n| n.is_finite()) || l.per <= 0.0 || !(0.0..=1.0).contains(&l.light));
        if l.layers.is_empty() || l.layers.len() > 8 || bad { return Err(format!("{f}: one to 8 layers, `per` above 0, `light` from 0 to 1")); }
        Ok(Some(l.layers))
    }).collect::<Result<Vec<_>, String>>()?;
    let mut more: Vec<String> = plans.iter().flatten().flatten().map(|l| l.file.clone()).filter(|f| !found.contains_key(f)).collect();
    more.sort();
    more.dedup();
    found.extend(more.iter().cloned().zip(find(&more).into_iter().map(|r| r.map_err(Miss::why))));
    // The first that is missing, before anything is read in vain.
    for f in files.iter().chain(&more) { if let Some(Err(e)) = found.get(f) { return Err(e.clone()); } }

    // One that lies below several is read once.
    let uses = |f: &str| plans.iter().flatten().flatten().filter(|l| l.file == f).count();
    let mut kept: HashMap<String, Gray> = HashMap::new();
    files.iter().zip(&plans).map(|(f, plan)| {
        let gray = |f: &str| read(&found, f).and_then(|b| Gray::read(&b).map_err(|e| format!("{f}: {e}")));
        let Some(plan) = plan else { return gray(f)?.sheet().ok_or(format!("{f}: an empty picture")) };
        for l in plan { if !kept.contains_key(&l.file) { kept.insert(l.file.clone(), gray(&l.file)?); } }
        let layers: Vec<(&Layer, &Gray)> = plan.iter().filter_map(|l| Some((l, kept.get(&l.file)?))).collect();
        let sheet = lay(&layers).sheet().ok_or(format!("{f}: an empty picture"));
        kept.retain(|k, _| uses(k) > 1);
        sheet
    }).collect()
}

fn lay(layers: &[(&Layer, &Gray)]) -> Gray {
    let (w, h) = layers.last().map_or((0, 0), |l| (l.1.w, l.1.h));
    let mut all = Gray { w, h, light: vec![0; w * h], there: vec![0; w * h] };
    if w * h == 0 { return all; }
    // A few threads: a plugin waits for it, and the game goes on beside it.
    let rows = h.div_ceil(4);
    std::thread::scope(|s| for (n, (light, there)) in all.light.chunks_mut(rows * w).zip(all.there.chunks_mut(rows * w)).enumerate() {
        s.spawn(move || for (i, (light, there)) in light.iter_mut().zip(there).enumerate() {
            let (x, y) = ((i % w) as f64 + 0.5, (n * rows + i / w) as f64 + 0.5);
            // From the top down, until nothing below can be seen.
            let (mut sum, mut free) = (0.0, 1.0);
            for (l, g) in layers.iter().rev() {
                let (bright, part) = g.at(l.x + x * l.per, l.y + y * l.per);
                sum += bright * l.light * part * free;
                free *= 1.0 - part;
                if free <= 0.0 { break; }
            }
            *light = ((sum / (1.0 - free).max(1e-9)).round() * 256.0) as u16;
            *there = ((1.0 - free) * 255.0).round() as u8;
        });
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(w: usize, h: usize, px: &[(u8, u8)]) -> Gray { Gray { w, h, light: px.iter().map(|p| p.0 as u16 * 256).collect(), there: px.iter().map(|p| p.1).collect() } }
    fn layer(x: f64, y: f64, per: f64, light: f64) -> Layer { Layer { file: String::new(), x, y, per, light } }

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
    fn all_that_is_missing_is_asked_for() {
        let asked = std::cell::RefCell::new(vec![]);
        let plan: std::sync::Arc<[u8]> = br#"{"layers":[{"file":"a.png","light":0.5},{"file":"b.png"}]}"#.as_slice().into();
        let r = open(&["s.json".into()], |names| names.iter().map(|n| { asked.borrow_mut().push(n.clone()); if n == "s.json" { Ok(Where::Bytes(plan.clone())) } else { Err(Miss::Nowhere(format!("no {n}"))) } }).collect());
        assert_eq!((r.unwrap_err(), asked.into_inner()), ("no a.png".to_string(), vec!["s.json".to_string(), "a.png".into(), "b.png".into()]));
        let bad = open(&["s.json".into()], |names| names.iter().map(|_| Ok(Where::Bytes(br#"{"layers":[{"file":"a","per":0}]}"#.as_slice().into()))).collect());
        assert!(bad.unwrap_err().contains("above 0"));
    }
}
