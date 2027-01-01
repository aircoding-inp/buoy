//! With what Android brings along.

use super::{Public, Secret};
use crate::java::{Arg, side};

pub fn holds(who: &Public, text: &[u8], seal: &[u8]) -> bool { seal.len() == 64 && side("holds", &[Arg::B(who), Arg::B(text), Arg::B(seal)]).unwrap_or(false) }

/// Numbers that nobody can guess.
pub fn random() -> Result<[u8; 32], String> {
    use std::io::Read;
    let mut b = [0; 32];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| e.to_string())?;
    Ok(b)
}

// Only the developer's PC seals.
pub fn sign(_: &Secret, _: &[u8]) -> Result<Vec<u8>, String> { Err("not here".into()) }
pub fn new() -> Result<Secret, String> { Err("not here".into()) }
