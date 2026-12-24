//! Makes what plugins/silver keeps on this PC, from the maps and points of Gucia Library and the tables checked against them:
//!     silver-data <folder with data.js, indoor-data.js and assets> <folder with the tables and icons> <plugins/silver>
mod places;
mod sheets;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [pack, tables, to] = &a[..] else { return Err("silver-data <map pack> <tables> <plugins/silver>".into()) };
    let (pack, tables, to) = (Path::new(pack), Path::new(tables), Path::new(to));
    let (high, floors) = sheets::make(&pack.join("assets"), &to.join("sheets"))?;
    places::make(pack, tables, to, high as f64, &floors)
}
