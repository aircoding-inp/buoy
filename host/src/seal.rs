//! Who made a file: ECDSA on the curve P-256 over SHA-256, as Windows does it.
//!
//! What the program fetches of itself and of plugins comes over servers of others, and it runs. So it takes only what the holder of
//! the key has sealed, whoever hands it over.

use sha2::{Digest, Sha256};
use windows::Win32::Security::Cryptography::*;
use windows::core::PCWSTR;

/// The point that everybody may know, x and y.
pub type Public = [u8; 64];
/// The same with the number that only the maker has.
pub type Secret = [u8; 96];

struct Key(BCRYPT_KEY_HANDLE);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: it is this one's own, and destroyed once.
        let _ = unsafe { BCryptDestroyKey(self.0) };
    }
}
impl Key {
    fn read(kind: PCWSTR, magic: u32, parts: &[u8]) -> Result<Key, String> {
        let blob = [&magic.to_le_bytes()[..], &32u32.to_le_bytes(), parts].concat();
        let mut k = BCRYPT_KEY_HANDLE::default();
        // SAFETY: the blob is a header and as many numbers of 32 bytes as its kind has.
        unsafe { BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, kind, &mut k, &blob, 0) }.ok().map_err(|e| e.message())?;
        Ok(Key(k))
    }
}

pub fn holds(who: &Public, text: &[u8], seal: &[u8]) -> bool {
    let Ok(k) = Key::read(BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, who) else { return false };
    // SAFETY: a plain call.
    unsafe { BCryptVerifySignature(k.0, None, &Sha256::digest(text), seal, BCRYPT_FLAGS(0)) }.is_ok()
}

pub fn sign(who: &Secret, text: &[u8]) -> Result<Vec<u8>, String> {
    let k = Key::read(BCRYPT_ECCPRIVATE_BLOB, BCRYPT_ECDSA_PRIVATE_P256_MAGIC, who)?;
    let (mut seal, mut n) = (vec![0; 64], 0);
    // SAFETY: a plain call.
    unsafe { BCryptSignHash(k.0, None, &Sha256::digest(text), Some(&mut seal), &mut n, BCRYPT_FLAGS(0)) }.ok().map_err(|e| e.message())?;
    if n == 64 { Ok(seal) } else { Err(format!("a seal of {n} bytes")) }
}

pub fn new() -> Result<Secret, String> {
    let (mut k, mut blob, mut n) = (BCRYPT_KEY_HANDLE::default(), [0u8; 104], 0);
    // SAFETY: plain calls; the key is destroyed by its owner below.
    unsafe {
        BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut k, 256, 0).ok().map_err(|e| e.message())?;
        let k = Key(k);
        BCryptFinalizeKeyPair(k.0, 0).ok().map_err(|e| e.message())?;
        BCryptExportKey(k.0, None, BCRYPT_ECCPRIVATE_BLOB, Some(&mut blob), &mut n, 0).ok().map_err(|e| e.message())?;
    }
    blob[8..].try_into().map_err(|_| format!("a key of {n} bytes"))
}

pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn unhex(t: &str) -> Option<Vec<u8>> {
    if !t.is_ascii() || t.len() % 2 != 0 { return None; }
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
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
