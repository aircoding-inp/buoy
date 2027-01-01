//! The icon of the .exe files, `buoy.ico`; the window and the tray take it from there too.

fn main() {
    println!("cargo:rerun-if-changed=buoy.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() { return; }
    let to = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&to, resources(&std::fs::read("buoy.ico").unwrap())).unwrap();
    println!("cargo:rustc-link-arg-bins={}", to.display());
}

/// A file with compiled resources: each has a header with its sizes, kind and number; the first one is empty.
fn resources(ico: &[u8]) -> Vec<u8> {
    const ICON: u16 = 3;
    const GROUP: u16 = 14;
    let mut all = vec![];
    let mut put = |kind: u16, number: u16, data: &[u8]| {
        for v in [data.len() as u32, 32, 0xffff | (kind as u32) << 16, 0xffff | (number as u32) << 16, 0, 0, 0, 0] { all.extend(v.to_le_bytes()); }
        all.extend(data);
        while all.len() % 4 != 0 { all.push(0); }
    };
    put(0, 0, &[]);
    // The list in the file says where in it each picture lies, the one among the resources which number it has.
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for (e, number) in ico[6..].chunks_exact(16).zip(1..=count) {
        let v = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        put(ICON, number, &ico[v(12)..v(12) + v(8)]);
        group.extend(&e[..12]);
        group.extend(number.to_le_bytes());
    }
    put(GROUP, 1, &group);
    all
}
