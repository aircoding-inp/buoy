//! Who made a file: ECDSA on the curve P-256 over SHA-256, as the system does it.
//!
//! What the program fetches of itself and of plugins comes over servers of others, and it runs. So it takes only what the holder of
//! the key has sealed, whoever hands it over.

/// The point that everybody may know, x and y.
pub type Public = [u8; 64];
/// The same with the number that only the maker has.
pub type Secret = [u8; 96];

#[cfg(windows)]
#[path = "seal/windows.rs"]
mod made;
#[cfg(target_os = "android")]
#[path = "seal/android.rs"]
mod made;

pub use made::*;

pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn unhex(t: &str) -> Option<Vec<u8>> {
    if !t.is_ascii() || t.len() % 2 != 0 { return None; }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok()).collect()
}

/// What stands below a seal of this key: the seal in hex, a line break, the rest.
pub fn opened<'a>(text: &'a [u8], key: &Public) -> Result<&'a [u8], String> {
    let at = text.iter().position(|b| *b == b'\n').ok_or("not a list")?;
    let sealed = std::str::from_utf8(&text[..at]).ok().and_then(|t| unhex(t.trim())).ok_or("not a list")?;
    if holds(key, &text[at + 1..], &sealed) { Ok(&text[at + 1..]) } else { Err("the seal is not the maker's".into()) }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn only_the_holder_of_the_key_can_seal() {
        let (a, b) = (new().unwrap(), new().unwrap());
        let public = |s: &Secret| -> Public { s[..64].try_into().unwrap() };
        let seal = sign(&a, b"text").unwrap();
        assert!(holds(&public(&a), b"text", &seal));
        assert!(!holds(&public(&a), b"Text", &seal) && !holds(&public(&b), b"text", &seal) && !holds(&public(&a), b"text", &[]) && !holds(&[0; 64], b"text", &seal));
        assert_eq!((unhex(&hex(&seal)).unwrap(), unhex("0g"), unhex("1")), (seal, None, None));
    }
}
