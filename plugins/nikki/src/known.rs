//! What stands with each place besides the map: the photo that a player gave to the official map, only its name there, how high the place
//! lies above the ground around it, and whether a player also wrote there how it is taken: that is theirs, and everybody's PC asks the map for it
//! when he goes there. From the same map, one place after the other, on 2026-12-30.

/// By number: 4 bytes the place, 1 how many metres above the ground, 1 the ending of its photo (+4: there are words; +8: they say that it leads one away), 4 the hour in the photo's address, 30 its name.
const PLACES: &[u8] = include_bytes!("known.bin");
const ONE: usize = 40;
const PHOTOS: &str = "https://material.papegames.com/5af052bffce5c899/tywzCtk3/images/";
const ENDINGS: [&str; 4] = ["jpeg", "png", "jpg", "webp"];
/// So large a picture has some 100 KB instead of 6 MB.
const SMALLER: &str = "?x-oss-process=image/resize,w_960/format,webp";
/// The ground is known to 3 metres in 95 of 100 places. With less than this between them nothing is said.
const HIGH: i8 = 6;

fn number(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }
fn find(id: u32) -> Option<&'static [u8]> {
    let of = |i: usize| &PLACES[i * ONE..(i + 1) * ONE];
    let (mut from, mut to) = (0, PLACES.len() / ONE);
    while from < to { let i = (from + to) / 2; if number(of(i)) < id { from = i + 1 } else { to = i } }
    (from * ONE < PLACES.len()).then(|| of(from)).filter(|p| number(p) == id)
}
pub fn has(id: i64) -> bool { u32::try_from(id).is_ok_and(|i| find(i).is_some()) }
pub fn photo(id: i64) -> Option<String> {
    let p = find(id.try_into().ok()?)?;
    let hour = number(&p[6..]);
    (hour > 0).then(|| Some(format!("{PHOTOS}{hour}/{}.{}{SMALLER}", std::str::from_utf8(&p[10..]).ok()?, ENDINGS[p[5] as usize & 3])))?
}
/// Where it is, if it hangs well above the ground around it or lies below it.
pub fn high(id: i64) -> Option<String> {
    let h = find(id.try_into().ok()?)?[4] as i8;
    // Far from the ground a metre more or less is nothing.
    let about = |h: i8| { let h = h.unsigned_abs(); if h > 20 { (h + 2) / 5 * 5 } else { h } };
    match h { i8::MIN => None, h if h >= HIGH => Some(format!("比周围高约 {} 米", about(h))), h if h <= -HIGH => Some(format!("比周围低约 {} 米", about(h))), _ => None }
}
pub fn told(id: i64) -> bool { u32::try_from(id).ok().and_then(find).is_some_and(|p| p[5] & 4 != 0) }
pub fn runs(id: i64) -> bool { u32::try_from(id).ok().and_then(find).is_some_and(|p| p[5] & 8 != 0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_place_is_found() {
        assert_eq!(PLACES.len() % ONE, 0);
        let all: Vec<u32> = PLACES.chunks(ONE).map(number).collect();
        assert!(all.is_sorted_by(|a, b| a < b) && all.len() > 6000);
        for i in [0, 1, all.len() / 2, all.len() - 1] { assert!(has(all[i] as i64)); }
        assert!(!has(0) && !has(-1) && !has(i64::MAX));
        let with: Vec<String> = all.iter().filter_map(|i| photo(*i as i64)).collect();
        assert!(with.len() > 5500 && with.iter().all(|p| p.starts_with(PHOTOS) && p.ends_with(SMALLER) && (p.len() - PHOTOS.len() - SMALLER.len()).abs_diff(46) <= 1), "{:?}", with.first());
    }
    #[test]
    fn some_have_words_and_a_few_run() {
        let n = |f: fn(i64) -> bool| PLACES.chunks(ONE).filter(|p| f(number(p) as i64)).count();
        assert!(n(told) > 4000 && (1..500).contains(&n(runs)), "{} {}", n(told), n(runs));
    }
}
