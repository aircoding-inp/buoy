//! Who he is on all his PCs and phones: a name and a password, and nothing else. From the password two things are made here. One proves to the
//! service that he knows it, the other opens a box that lies there, with his number and with the key of his records. So the service can let him in, and
//! can read neither the password nor what he has collected.

use crate::commons::{keyed, plain, write};
use crate::files::Net;
use crate::seal::{hex, random, unhex};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

/// How often a password is turned before it is used (PBKDF2 over HMAC-SHA256), so that trying many takes long also for who has the service's data.
const ROUNDS: u32 = 600_000;
/// Letters of the words for who has forgotten his password: none that is easily taken for another.
const LETTERS: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// The shortest password.
pub const SHORT: usize = 8;
/// What he asks for himself is said three times before he hears that nothing answers: so long it waits before the second and the third, in milliseconds.
const AGAIN_MS: [u64; 2] = [1000, 3000];
/// A record opened is no larger than this.
const LARGE: u64 = 64 << 20;

/// What he has on this device once he is signed in.
#[derive(Clone, Debug, PartialEq)]
pub struct In { pub me: String, /// What the service knows this device by.
    pub key: String, /// Opens his records. It never leaves his devices but in the box.
    pub vault: String, /// What he signs in with, and what the others see.
    pub user: String, pub name: String, /// Before this he cannot sign in by another, in Unix seconds.
    pub until: u64 }

/// PBKDF2 with HMAC-SHA256 as RFC 8018 has it, the first block of it.
fn turned(word: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut k = [0u8; 64];
    if word.len() > 64 { k[..32].copy_from_slice(&Sha256::digest(word)); } else { k[..word.len()].copy_from_slice(word); }
    let (inner, outer) = (Sha256::new().chain_update(k.map(|b| b ^ 0x36)), Sha256::new().chain_update(k.map(|b| b ^ 0x5c)));
    let mac = |t: &[&[u8]]| -> [u8; 32] { let mut h = inner.clone(); for t in t { h.update(t); } outer.clone().chain_update(h.finalize()).finalize().into() };
    let mut u = mac(&[salt, &1u32.to_be_bytes()]);
    let mut all = u;
    for _ in 1..rounds { u = mac(&[&u]); for (a, b) in all.iter_mut().zip(u) { *a ^= b; } }
    all
}

/// The same again makes it readable: a stream of HMAC-SHA256, another for each `nonce`.
fn stream(key: &str, nonce: &[u8], b: &[u8]) -> Vec<u8> {
    let key = keyed(key, "stream");
    b.chunks(32).enumerate().flat_map(|(i, c)| c.iter().zip(unhex(&keyed(&key, &format!("{}|{i}", hex(nonce)))).unwrap_or_default()).map(|(a, b)| a ^ b).collect::<Vec<u8>>()).collect()
}
fn held(key: &str, b: &[u8]) -> [u8; 32] { turned(keyed(key, "hold").as_bytes(), b, 1) }
/// Closed so that only who has the key can read it, and nobody can change it unseen.
pub fn closed(key: &str, b: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = random()?[..16].to_vec();
    let mut all = nonce.clone();
    all.extend(stream(key, &nonce, b));
    let sum = held(key, &all);
    all.extend(sum);
    Ok(all)
}
pub fn opened(key: &str, b: &[u8]) -> Option<Vec<u8>> {
    let (b, sum) = b.split_at(b.len().checked_sub(32).filter(|n| *n >= 16)?);
    // All of it is compared, whatever is found.
    (held(key, b).iter().zip(sum).fold(0, |d, (a, b)| d | (a ^ b)) == 0).then(|| stream(key, &b[..16], &b[16..]))
}
/// The same for the record of one game: it is packed first, and the key is that of this game alone, so that the service cannot give out one for another.
pub fn packed(key: &str, game: &str, v: &Value) -> Result<String, String> {
    let mut z = GzEncoder::new(vec![], Compression::default());
    z.write_all(v.to_string().as_bytes()).map_err(|e| e.to_string())?;
    Ok(crate::maps::base64(&closed(&of(key, game), &z.finish().map_err(|e| e.to_string())?)?))
}
fn of(key: &str, game: &str) -> String { keyed(key, &format!("record|{game}")) }
pub fn unpacked(key: &str, game: &str, t: &str) -> Option<Value> {
    let mut all = vec![];
    GzDecoder::new(&opened(&of(key, game), &crate::maps::from_base64(t)?)?[..]).take(LARGE).read_to_end(&mut all).ok()?;
    serde_json::from_slice(&all).ok()
}

/// What is made of a word: the proof that goes to the service, and what closes the box.
fn halves(word: &str, salt: &str) -> (String, String) { let k = hex(&turned(word.as_bytes(), salt.as_bytes(), ROUNDS)); (keyed(&k, "proof"), keyed(&k, "box")) }
/// The words for who has forgotten his password, as he writes them down.
fn words() -> Result<String, String> {
    let mut all = String::new();
    while all.len() < 20 { all.extend(random()?.iter().filter(|b| (**b as usize) < 256 / LETTERS.len() * LETTERS.len()).map(|b| LETTERS[*b as usize % LETTERS.len()] as char).take(20 - all.len())); }
    Ok(all)
}
/// As it is shown: easier to read and to write down.
pub fn spaced(t: &str) -> String { t.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-") }
fn bare(t: &str) -> String { t.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase() }
/// What goes to the service with a new password, and the words that open the same.
fn locks(me: &str, vault: &str, word: &str) -> Result<(Value, String), String> {
    let (salt, spare) = (hex(&random()?[..16]), words()?);
    let both = unhex(&format!("{me}{vault}")).ok_or("no number")?;
    let ((proof, a), (spare_proof, b)) = (halves(word, &salt), halves(&spare, &salt));
    Ok((json!({ "salt": salt, "proof": proof, "box": hex(&closed(&a, &both)?), "spare": spare_proof, "spare_box": hex(&closed(&b, &both)?) }), spaced(&spare)))
}

/// One order, and why it was not taken.
pub fn one(net: &dyn Net, to: &str, me: &str, key: &str, what: &str, mut o: Value) -> Result<Value, String> {
    o["do"] = json!(what);
    heard(write(net, to, me, key, &[o]))
}
fn heard(a: Result<Vec<Value>, String>) -> Result<Value, String> {
    let a = a.map_err(|_| "away".to_string())?.pop().ok_or("away")?;
    if a["ok"] == 1 { Ok(a) } else { Err(a["why"].as_str().unwrap_or("?").into()) }
}
/// An order that he stands waiting for, said again where nothing answered or the service stumbled; not where it said no. Whether it was said
/// more than once: then an earlier one may have arrived with only its answer lost.
fn waited(net: &dyn Net, to: &str, me: &str, key: &str, what: &str, mut o: Value) -> (Result<Value, String>, bool) {
    o["do"] = json!(what);
    for (n, ms) in AGAIN_MS.iter().enumerate() {
        match write(net, to, me, key, std::slice::from_ref(&o)) {
            Err(e) if !e.starts_with("the server answers 4") => std::thread::sleep(std::time::Duration::from_millis(*ms)),
            a => return (heard(a), n > 0),
        }
    }
    (heard(write(net, to, me, key, &[o])), true)
}
fn text(v: &Value, k: &str) -> Result<String, String> { v[k].as_str().filter(|t| t.len() == 64).map(String::from).ok_or("away".into()) }

/// He registers, with the number that he has here. The words are for who forgets his password. What is refused has the service's word, `away` if it cannot be reached.
pub fn join(net: &dyn Net, to: &str, me: &str, user: &str, name: &str, word: &str) -> Result<(In, String), String> {
    let (vault, name) = (hex(&random()?), plain(name, 20));
    let (mut o, spare) = locks(me, &vault, word)?;
    (o["user"], o["name"]) = (json!(user), json!(name));
    let a = match waited(net, to, me, "", "join", o) {
        // An earlier one arrived: he is registered, by this very password, and the words made here are those that lie there. The service then
        // asks this number for the key that the lost answer had.
        (Err(e), true) if e == "key" || e == "has" => return enter(net, to, user, word, false).ok().filter(|i| i.me == me && i.vault == vault).map(|i| (i, spare)).ok_or(e),
        (a, _) => a?,
    };
    Ok((In { me: me.into(), key: text(&a, "key")?, vault, user: user.into(), name, until: a["until"].as_u64().unwrap_or(0) }, spare))
}
/// He signs in, by his password or by the words for who forgot it.
pub fn enter(net: &dyn Net, to: &str, user: &str, word: &str, spare: bool) -> Result<In, String> {
    // Whoever asks is nobody yet.
    let me = hex(&random()?);
    let salt = waited(net, to, &me, "", "enter", json!({ "user": user })).0?["salt"].as_str().ok_or("away")?.to_string();
    let (proof, key) = halves(&if spare { bare(word) } else { word.into() }, &salt);
    let a = waited(net, to, &me, "", "enter", json!({ "user": user, if spare { "spare" } else { "proof" }: proof })).0?;
    let both = a["box"].as_str().and_then(unhex).and_then(|b| opened(&key, &b)).filter(|b| b.len() == 64).ok_or("word")?;
    Ok(In { me: hex(&both[..32]), key: text(&a, "key")?, vault: hex(&both[32..]), user: user.into(), name: plain(a["name"].as_str().unwrap_or_default(), 20), until: a["until"].as_u64().unwrap_or(0) })
}
/// Another password: every other device has to sign in again. What this one is known by from now on, and the new words.
pub fn lock(net: &dyn Net, to: &str, of: &In, word: &str) -> Result<(String, String), String> {
    let (o, spare) = locks(&of.me, &of.vault, word)?;
    match waited(net, to, &of.me, &of.key, "lock", o) {
        // An earlier one arrived: the key of before went with the password of before, and the new one lets him in.
        (Err(e), true) if e == "key" => Ok((enter(net, to, &of.user, word, false).map_err(|_| e)?.key, spare)),
        (a, _) => Ok((text(&a?, "key")?, spare)),
    }
}
/// He signs in by another name, or the others see another.
pub fn call(net: &dyn Net, to: &str, of: &In, user: &str, name: &str) -> Result<In, String> {
    let name = plain(name, 20);
    let a = waited(net, to, &of.me, &of.key, "name", json!({ "user": user, "name": name })).0?;
    Ok(In { user: user.into(), name, until: a["until"].as_u64().unwrap_or(0), ..of.clone() })
}
/// This device is his no more. Where the service cannot be reached it is so here all the same.
pub fn leave(net: &dyn Net, to: &str, of: &In) -> Result<(), String> { one(net, to, &of.me, &of.key, "leave", json!({ "key": of.key })).map(|_| ()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_turned_as_the_rule_has_it() {
        // RFC 7914, section 11, and the vector that everybody has for 4096 rounds.
        assert_eq!(hex(&turned(b"passwd", b"salt", 1)), "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc");
        assert_eq!(hex(&turned(b"password", b"salt", 4096)), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
    }
    #[test]
    fn only_the_key_opens_it_and_nobody_changes_it_unseen() {
        let (a, b) = ("12".repeat(32), "34".repeat(32));
        let v = json!({ "places": { "p1": [["got", 5, "game"]] } });
        let t = packed(&a, "silver", &v).unwrap();
        assert!(unpacked(&a, "silver", &t) == Some(v.clone()) && unpacked(&a, "genshin", &t).is_none() && unpacked(&b, "silver", &t).is_none() && t != packed(&a, "silver", &v).unwrap());
        let c = closed(&a, b"all that he has").unwrap();
        for i in 0..c.len() { let mut bad = c.clone(); bad[i] ^= 1; assert!(opened(&a, &bad).is_none(), "{i}"); }
        assert!(opened(&a, &c[..40]).is_none() && opened(&a, &[]).is_none() && !c.windows(3).any(|w| w == b"all"));
        let w = words().unwrap();
        assert!(w.len() == 20 && bare(&spaced(&w).to_lowercase()) == w);
    }
}
