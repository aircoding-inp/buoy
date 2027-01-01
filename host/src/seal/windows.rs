//! With what Windows brings along.

use super::{Public, Secret};
use sha2::{Digest, Sha256};
use windows::Win32::Security::Cryptography::*;
use windows::core::PCWSTR;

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

/// Numbers that nobody can guess.
pub fn random() -> Result<[u8; 32], String> {
    let mut b = [0; 32];
    // SAFETY: a plain call.
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.message())?;
    Ok(b)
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
