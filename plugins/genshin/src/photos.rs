//! Where the official map keeps the photo it shows of each place: only the addresses, the pictures stay with their makers.
//! 35 bytes each, by the number of the place: that, the day (years since 2020, month and day in 7, 4 and 5 bits),
//! which host and how it ends, who sent it in, and its name.

const PHOTOS: &[u8] = include_bytes!("photos.bin");
const LONG: usize = 35;
const HOSTS: [&str; 4] = ["act-upload.mihoyo.com/ys-map-op", "uploadstatic.mihoyo.com/ys-obc", "webstatic.mihoyo.com/upload/wiki-ys-map", "act-upload.mihoyo.com/wiki-ys-map"];
const ENDINGS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "PNG", "JPG"];

pub fn photo(id: u32) -> Option<String> {
    let of = |i: usize| u32::from_le_bytes(PHOTOS[i * LONG..][..4].try_into().unwrap_or_default());
    let (mut from, mut to) = (0, PHOTOS.len() / LONG);
    while from < to { let i = (from + to) / 2; if of(i) < id { from = i + 1 } else { to = i } }
    let p = PHOTOS.get(from * LONG..(from + 1) * LONG).filter(|_| of(from) == id)?;
    let (day, how, who) = (u16::from_le_bytes(p[4..6].try_into().ok()?), p[6] as usize, u32::from_le_bytes(p[7..11].try_into().ok()?));
    let name = u128::from_be_bytes(p[11..27].try_into().ok()?);
    let number = u64::from_le_bytes(p[27..].try_into().ok()?);
    let ((y, m, d), ending) = ((2020 + (day >> 9), day >> 5 & 15, day & 31), ENDINGS.get(how / 8)?);
    // So large a picture has some 40 KB instead of a few MB; of one that moves the first is taken, or it would be as large as before.
    let format = if *ending == "gif" { "jpg" } else { "webp" };
    Some(format!("https://{}/{y}/{m:02}/{d:02}/{who}/{name:032x}_{number}.{ending}?x-oss-process=image/resize,w_960/format,{format}", HOSTS.get(how % 8)?))
}

/// One whose address is only known from the page of its place, as small as those. Nobody has looked whether one that moves is too large for that.
pub fn small(url: &str) -> Option<String> { (!url.is_empty() && !url.to_ascii_lowercase().ends_with(".gif")).then(|| format!("{url}?x-oss-process=image/resize,w_960/format,webp")) }

#[cfg(test)]
mod tests {
    #[test]
    fn what_the_map_shows_is_found_by_its_number() {
        assert_eq!(super::photo(477).unwrap(), "https://webstatic.mihoyo.com/upload/wiki-ys-map/2021/08/26/232743710/18eea0e5907569529f4069a246aa38d6_3356896516186891452.jpg?x-oss-process=image/resize,w_960/format,webp");
        assert!(super::photo(1).is_none() && super::photo(u32::MAX).is_none());
    }
}
