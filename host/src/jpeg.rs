//! Writes a picture as a JPEG, the plainest kind: a photo of a game is a tenth as large that way as as a PNG. Colour at half the size.

use crate::picture::Image;

/// Brightness and colour: how coarse each of the 64 waves is written, in rows, and the Huffman codes. All from annex K of the standard.
const COARSE: [[u8; 64]; 2] = [
    [16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99],
    [17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99],
];
/// How many codes there are of each length from 1 to 16, and what they mean: of the mean of a block, then of its waves.
const MEANS: [([u8; 16], &[u8]); 2] = [([0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]), ([0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])];
const WAVES: [([u8; 16], &[u8]); 2] = [
    ([0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d], b"\x01\x02\x03\x00\x04\x11\x05\x12\x21\x31\x41\x06\x13\x51\x61\x07\x22\x71\x14\x32\x81\x91\xa1\x08\x23\x42\xb1\xc1\x15\x52\xd1\xf0\x24\x33\x62\x72\x82\x09\x0a\x16\x17\x18\x19\x1a\x25\x26\x27\x28\x29\x2a\x34\x35\x36\x37\x38\x39\x3a\x43\x44\x45\x46\x47\x48\x49\x4a\x53\x54\x55\x56\x57\x58\x59\x5a\x63\x64\x65\x66\x67\x68\x69\x6a\x73\x74\x75\x76\x77\x78\x79\x7a\x83\x84\x85\x86\x87\x88\x89\x8a\x92\x93\x94\x95\x96\x97\x98\x99\x9a\xa2\xa3\xa4\xa5\xa6\xa7\xa8\xa9\xaa\xb2\xb3\xb4\xb5\xb6\xb7\xb8\xb9\xba\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\xca\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa"),
    ([0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77], b"\x00\x01\x02\x03\x11\x04\x05\x21\x31\x06\x12\x41\x51\x07\x61\x71\x13\x22\x32\x81\x08\x14\x42\x91\xa1\xb1\xc1\x09\x23\x33\x52\xf0\x15\x62\x72\xd1\x0a\x16\x24\x34\xe1\x25\xf1\x17\x18\x19\x1a\x26\x27\x28\x29\x2a\x35\x36\x37\x38\x39\x3a\x43\x44\x45\x46\x47\x48\x49\x4a\x53\x54\x55\x56\x57\x58\x59\x5a\x63\x64\x65\x66\x67\x68\x69\x6a\x73\x74\x75\x76\x77\x78\x79\x7a\x82\x83\x84\x85\x86\x87\x88\x89\x8a\x92\x93\x94\x95\x96\x97\x98\x99\x9a\xa2\xa3\xa4\xa5\xa6\xa7\xa8\xa9\xaa\xb2\xb3\xb4\xb5\xb6\xb7\xb8\xb9\xba\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\xca\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa"),
];
/// The waves of a block in the order in which they are written.
const ORDER: [u8; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];

type Codes = [(u32, u32); 256];
/// The code and its length for each meaning.
fn codes((counts, of): &([u8; 16], &[u8])) -> Codes {
    let (mut all, mut code, mut next) = ([(0, 0); 256], 0, of.iter());
    for (i, n) in counts.iter().enumerate() {
        for v in next.by_ref().take(*n as usize) { all[*v as usize] = (code, i as u32 + 1); code += 1; }
        code <<= 1;
    }
    all
}

struct Bits { out: Vec<u8>, held: u64, n: u32 }
impl Bits {
    fn put(&mut self, (code, long): (u32, u32)) {
        (self.held, self.n) = (self.held << long | code as u64, self.n + long);
        while self.n >= 8 {
            self.n -= 8;
            let b = (self.held >> self.n) as u8;
            self.out.push(b);
            // Else it would begin a mark.
            if b == 0xff { self.out.push(0); }
        }
    }
    /// How many bits a value takes, and these: a negative one is one less.
    fn value(v: i32) -> (u32, u32) { let long = 32 - v.unsigned_abs().leading_zeros(); (long, (if v < 0 { v - 1 } else { v }) as u32 & ((1 << long) - 1)) }
    fn block(&mut self, b: &[i32; 64], before: &mut i32, means: &Codes, waves: &Codes) {
        let (long, v) = Self::value(b[0] - std::mem::replace(before, b[0]));
        self.put(means[long as usize]);
        self.put((v, long));
        let mut none = 0;
        for v in &b[1..] {
            if *v == 0 { none += 1; continue; }
            while none > 15 { self.put(waves[0xf0]); none -= 16; }
            let (long, v) = Self::value(*v);
            self.put(waves[(none << 4 | long) as usize]);
            self.put((v, long));
            none = 0;
        }
        if none > 0 { self.put(waves[0]); }
    }
}

/// Eight values as waves, in place, each `step` from the next. By Arai, Agui and Nakajima; what is left over is in `coarse`.
fn waves(b: &mut [f32; 64], at: usize, step: usize) {
    let v: [f32; 8] = std::array::from_fn(|i| b[at + i * step]);
    let (s, d): ([f32; 4], [f32; 4]) = (std::array::from_fn(|i| v[i] + v[7 - i]), std::array::from_fn(|i| v[i] - v[7 - i]));
    let (a, c, e, f) = (s[0] + s[3], s[1] + s[2], s[0] - s[3], s[1] - s[2]);
    let z = (f + e) * std::f32::consts::FRAC_1_SQRT_2;
    let (p, q, r) = (d[3] + d[2], d[2] + d[1], d[1] + d[0]);
    let m = (p - r) * 0.382_683_43;
    let (l, h, k) = (0.541_196_1 * p + m, 1.306_563 * r + m, q * std::f32::consts::FRAC_1_SQRT_2);
    let (x, y) = (d[0] + k, d[0] - k);
    for (i, w) in [a + c, x + h, e + z, y - l, a - c, y + l, e - z, x - h].into_iter().enumerate() { b[at + i * step] = w; }
}

/// `good`: from 1 to 100, as other programs count it.
pub fn write(i: &Image, good: u32) -> Vec<u8> {
    let (w, h) = (i.w as usize, i.h as usize);
    let scale = if good < 50 { 5000 / good.max(1) } else { 200 - good.min(100) * 2 };
    let coarse = COARSE.map(|c| c.map(|v| ((v as u32 * scale + 50) / 100).clamp(1, 255) as u8));
    // What the quick way to the waves leaves out.
    let left: [f32; 8] = std::array::from_fn(|i| if i == 0 { 1.0 } else { (i as f32 * std::f32::consts::PI / 16.0).cos() * std::f32::consts::SQRT_2 });
    let by = coarse.map(|c| std::array::from_fn::<f32, 64, _>(|i| 1.0 / (c[i] as f32 * left[i / 8] * left[i % 8] * 8.0)));

    let mut b = Bits { out: vec![0xff, 0xd8], held: 0, n: 0 };
    let mut part = |mark: u8, all: &[u8]| { b.out.extend([0xff, mark]); b.out.extend((all.len() as u16 + 2).to_be_bytes()); b.out.extend(all); };
    part(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    for (n, c) in coarse.iter().enumerate() { part(0xdb, &std::iter::once(n as u8).chain(ORDER.iter().map(|o| c[*o as usize])).collect::<Vec<_>>()); }
    let (wide, high) = ((w as u16).to_be_bytes(), (h as u16).to_be_bytes());
    part(0xc0, &[8, high[0], high[1], wide[0], wide[1], 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    for n in 0..2 { for (kind, t) in [&MEANS[n], &WAVES[n]].into_iter().enumerate() { part(0xc4, &std::iter::once((kind << 4 | n) as u8).chain(t.0).chain(t.1.iter().copied()).collect::<Vec<_>>()); } }
    part(0xda, &[3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);

    let (means, all) = (MEANS.each_ref().map(codes), WAVES.each_ref().map(codes));
    let mut before = [0; 3];
    let mut put = |v: &mut [f32; 64], of: usize| {
        for r in 0..8 { waves(v, r * 8, 1); }
        for c in 0..8 { waves(v, c, 8); }
        let n = (of > 0) as usize;
        let whole = ORDER.map(|o| (v[o as usize] * by[n][o as usize]).round() as i32);
        b.block(&whole, &mut before[of], &means[n], &all[n]);
    };
    for y0 in (0..h).step_by(16) {
        for x0 in (0..w).step_by(16) {
            // 16 x 16 pixels: four blocks of brightness, one of each colour. Beyond the edge the last pixel goes on.
            let (mut light, mut blue, mut red) = ([[0f32; 64]; 4], [0f32; 64], [0f32; 64]);
            for y in 0..16 {
                let row = (y0 + y).min(h - 1) * w;
                for x in 0..16 {
                    let p = &i.rgba[(row + (x0 + x).min(w - 1)) * 4..][..3];
                    let [r, g, b] = [p[0] as f32, p[1] as f32, p[2] as f32];
                    light[y / 8 * 2 + x / 8][y % 8 * 8 + x % 8] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                    let at = y / 2 * 8 + x / 2;
                    blue[at] += (-0.168_736 * r - 0.331_264 * g + 0.5 * b) / 4.0;
                    red[at] += (0.5 * r - 0.418_688 * g - 0.081_312 * b) / 4.0;
                }
            }
            for l in &mut light { put(l, 0); }
            put(&mut blue, 1);
            put(&mut red, 2);
        }
    }
    b.put((0x7f, 7));
    b.out.extend([0xff, 0xd9]);
    b.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_read_again() {
        for (w, h) in [(48, 32), (37, 21), (1, 1)] {
            let of = |x: u32, y: u32| [(x * 5) as u8, (y * 7) as u8, (200 - x * 2) as u8, 255];
            let i = Image { w, h, rgba: (0..w * h).flat_map(|n| of(n % w, n / w)).collect() };
            let far = |good| {
                let b = write(&i, good);
                let r = Image::decode(&b).unwrap();
                assert_eq!((r.w, r.h), (w, h));
                (r.rgba.iter().zip(&i.rgba).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() as f32 / r.rgba.len() as f32, b.len())
            };
            let (fine, rough) = (far(95), far(30));
            println!("{w} x {h}: {fine:?} {rough:?}");
            assert!(fine.0 < 2.5 && rough.0 < 8.0 && fine.1 >= rough.1);
        }
    }
}

