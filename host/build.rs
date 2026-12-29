//! The icon of the .exe files, drawn from the same lines as the one in the tray.
include!("src/mark.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/mark.rs");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() { return; }
    let to = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&to, resources(&[16, 20, 24, 32, 40, 48, 64, 256])).unwrap();
    println!("cargo:rustc-link-arg-bins={}", to.display());
}

/// A file with compiled resources: each has a header with its sizes, kind and number; the first one is empty.
fn resources(sides: &[u32]) -> Vec<u8> {
    const ICON: u16 = 3;
    const GROUP: u16 = 14;
    let mut all = vec![];
    let mut put = |kind: u16, number: u16, data: &[u8]| {
        for v in [data.len() as u32, 32, 0xffff | (kind as u32) << 16, 0xffff | (number as u32) << 16, 0, 0, 0, 0] { all.extend(v.to_le_bytes()); }
        all.extend(data);
        while all.len() % 4 != 0 { all.push(0); }
    };
    put(0, 0, &[]);
    let mut group: Vec<u8> = [0, 1, sides.len() as u16].iter().flat_map(|v: &u16| v.to_le_bytes()).collect();
    for (i, &s) in sides.iter().enumerate() {
        let (px, number) = (mark(s), i as u16 + 1);
        // A bitmap from the bottom up, and a mask of one bit for each pixel that nobody looks at any more.
        let mut b: Vec<u8> = [40, s, s * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
        for row in px.chunks_exact(s as usize * 4).rev() { for p in row.chunks_exact(4) { b.extend([p[2], p[1], p[0], p[3]]); } }
        b.extend(vec![0; (s.div_ceil(32) * 4 * s) as usize]);
        put(ICON, number, &b);
        group.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((b.len() as u32).to_le_bytes());
        group.extend(number.to_le_bytes());
    }
    put(GROUP, 1, &group);
    all
}
