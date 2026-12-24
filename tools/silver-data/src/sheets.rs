//! The sheets that plugins/silver searches.
//!
//! In a sewer the minimap shows the plan of the floor and, darkened, the city above wherever the plan is empty. The plan
//! alone is not enough to tell one stretch of corridor from the next; with the city it is. So the sheets have both.
use std::path::Path;

/// Pixels of the city's map for one of a floor's, and where the floor's first one lies on it. From places that are marked
/// on both; then moved by what the minimap showed in church-north, 1.9 to the east.
pub const PER: f64 = 0.512;
const EAST: f64 = 1.9;
pub const FLOORS: [(&str, f64, f64); 7] = [
    ("11601", 1943.2, 1960.1), ("11602", 1943.2, 1960.1), ("11603", 1943.2, 1960.1), ("11604", 1943.2, 1960.1),
    ("11701", 3873.5, 2159.0), ("11801", 4499.1, 157.1), ("11901", 2095.8, 492.7),
];
/// How bright the city is there: 1 is as bright as on its own map. Measured to be linear, r = 0.98.
const DARK: f64 = 0.38;

pub struct Sheet { pub w: usize, pub h: usize, pub gray: Vec<f64>, there: Vec<f64> }

fn read(file: &Path) -> Result<Sheet, Box<dyn std::error::Error>> {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?))?;
    let (w, h) = d.dimensions();
    let n = if d.has_alpha() { 4 } else { 3 };
    let mut px = vec![0; d.output_buffer_size().ok_or("too large")?];
    d.read_image(&mut px)?;
    let gray = px.chunks_exact(n).map(|p| (p[0] as f64 * 77.0 + p[1] as f64 * 151.0 + p[2] as f64 * 28.0) / 256.0).collect();
    let there = px.chunks_exact(n).map(|p| p.get(3).map_or(1.0, |&a| a as f64 / 255.0)).collect();
    Ok(Sheet { w: w as usize, h: h as usize, gray, there })
}

/// Between pixels; x and y from the sheet's corner. Black outside.
fn at(s: &Sheet, x: f64, y: f64) -> f64 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let g = |i: f64, j: f64| if i < 0.0 || j < 0.0 || i >= s.w as f64 || j >= s.h as f64 { 0.0 } else { s.gray[j as usize * s.w + i as usize] };
    let (u, v) = (x - i, y - j);
    (g(i, j) * (1.0 - u) + g(i + 1.0, j) * u) * (1.0 - v) + (g(i, j + 1.0) * (1.0 - u) + g(i + 1.0, j + 1.0) * u) * v
}

/// Writes them all, and gives them back in the order of FLOORS; the height of the city's map too.
pub fn make(from: &Path, to: &Path) -> Result<(usize, Vec<Sheet>), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(to)?;
    let city = read(&from.join("map.webp"))?;
    std::fs::copy(from.join("map.webp"), to.join("city.webp"))?;
    let mut all = vec![];
    for (id, x, y) in FLOORS {
        let mut f = read(&from.join(format!("floors/floor_{id}.webp")))?;
        for i in 0..f.w * f.h {
            let above = at(&city, x + EAST + (i % f.w) as f64 * PER + PER / 2.0, y + (i / f.w) as f64 * PER + PER / 2.0) * DARK;
            f.gray[i] = (f.gray[i] * f.there[i] + above * (1.0 - f.there[i])).round();
        }
        let px: Vec<u8> = f.gray.iter().map(|g| *g as u8).collect();
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to.join(format!("{id}.png")))?), f.w as u32, f.h as u32);
        e.set_color(png::ColorType::Grayscale);
        e.write_header()?.write_image_data(&px)?;
        all.push(f);
    }
    Ok((city.h, all))
}
