//! The official map sends its places packed with Snappy.

/// None if it is not that, or cut off.
pub fn unpack(b: &[u8]) -> Option<Vec<u8>> {
    let long = b.iter().take(4).position(|c| *c < 128)? + 1;
    let (size, mut b) = (b[..long].iter().rev().fold(0usize, |n, c| n << 7 | (c & 127) as usize), &b[long..]);
    let mut out: Vec<u8> = Vec::with_capacity(size.min(b.len().saturating_mul(24)));
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, z) = b.split_at_checked(n)?; *b = z; Some(a) }
    fn number(b: &[u8]) -> usize { b.iter().rev().fold(0, |n, c| n << 8 | *c as usize) }
    while !b.is_empty() {
        let tag = take(&mut b, 1)?[0] as usize;
        let (long, back) = match tag & 3 {
            0 => {
                let n = match tag >> 2 { n @ 0..60 => n, n => number(take(&mut b, n - 59)?) };
                out.extend_from_slice(take(&mut b, n + 1)?);
                continue;
            }
            1 => (4 + (tag >> 2 & 7), (tag & 224) << 3 | take(&mut b, 1)?[0] as usize),
            k => ((tag >> 2) + 1, number(take(&mut b, 2 * k - 2)?)),
        };
        let from = out.len().checked_sub(back).filter(|_| back > 0)?;
        // It may reach into what it is just writing.
        if back >= long { out.extend_from_within(from..from + long) } else { for i in from..from + long { out.push(out[i]); } }
    }
    (out.len() == size).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::unpack;
    #[test]
    fn it_unpacks_what_is_whole() {
        // "ab", then four times over what was written last, then "c".
        assert_eq!(unpack(&[7, 1 << 2, b'a', b'b', 1, 2, 0, b'c']).unwrap(), b"abababc");
        assert_eq!(unpack(&[6, 1 << 2, b'a', b'b', 3 << 2 | 2, 1, 0]).unwrap(), b"abbbbb");
        for bad in [&[7, 1 << 2, b'a'][..], &[2, 0, b'a'], &[5, 0, b'a', 1, 2], &[5, 0, b'a', 1, 0], &[], &[255; 9]] { assert!(unpack(bad).is_none(), "{bad:?}"); }
    }
}
