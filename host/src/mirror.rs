//! Mirror 酱: a line for the program itself that the player pays for, with a key of his, the CDK. What is new and whether a file is
//! right our own list says; here is only how they are asked, and what they answer.
//!
//! The key and the address of a file are worth money. Neither is in any text that leaves this file: a fault says what kind it is, and of
//! what the network says only plain words.

use crate::files::{Answer, Net};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const AT: &str = "https://mirrorchyan.com/api/resources/buoy/latest";
/// Where a key is to be had. What follows the question mark tells them that somebody came from here, not who.
pub const BUY: &str = "https://mirrorchyan.com/?source=buoy_settings";
/// How often it may be sent on for a file: they do it once.
const HOPS: usize = 5;

/// The player's key. It has no `Debug`, so that it gets into no message by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);
impl Key {
    /// What he has typed or pasted, if it can be one at all.
    pub fn read(text: &str) -> Option<Key> { let t = text.trim(); (!t.is_empty() && t.len() <= 128 && t.bytes().all(|b| b.is_ascii_graphic())).then(|| Key(t.into())) }
    /// To be kept, and for nothing else.
    pub fn bare(&self) -> &str { &self.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Expired, Wrong, Mismatch, Blocked, Spent, Trial, Missing, Spoilt, Line, Server, Disk }
impl Kind {
    fn of(code: i64) -> Kind { match code { 7001 => Kind::Expired, 7002 => Kind::Wrong, 7003 => Kind::Spent, 7004 => Kind::Mismatch, 7005 => Kind::Blocked, 8001 => Kind::Missing, 8009 => Kind::Trial, _ => Kind::Server } }
    /// For the page.
    pub fn id(self) -> &'static str {
        match self { Kind::Expired => "expired", Kind::Wrong => "wrong", Kind::Mismatch => "mismatch", Kind::Blocked => "blocked", Kind::Spent => "spent", Kind::Trial => "trial", Kind::Missing => "missing", Kind::Spoilt => "spoilt", Kind::Line => "line", Kind::Server => "server", Kind::Disk => "disk" }
    }
    /// For the player.
    pub fn say(self) -> &'static str {
        match self {
            Kind::Expired => "CDK 已过期", Kind::Wrong => "CDK 无效", Kind::Mismatch => "这个 CDK 不能用于 Buoy", Kind::Blocked => "CDK 已封禁", Kind::Spent => "今天的下载次数用完了", Kind::Trial => "测试用的 CDK 不能下载",
            Kind::Missing => "Mirror 酱上没有这一版", Kind::Spoilt => "下载的文件不对，没有安装", Kind::Line => "连不上 Mirror 酱", Kind::Server => "Mirror 酱暂时用不了", Kind::Disk => crate::files::FULL,
        }
    }
    /// It says something of the key itself, and holds until the key is another or was looked at again.
    pub fn of_key(self) -> bool { matches!(self, Kind::Expired | Kind::Wrong | Kind::Mismatch | Kind::Blocked) }
}
/// `why` is for the log.
#[derive(Debug)]
pub struct Fault { pub kind: Kind, pub why: String }
pub fn fault(kind: Kind, why: impl Into<String>) -> Fault { Fault { kind, why: why.into() } }

/// What the network says, if it is nothing but plain words: Android puts servers and whole addresses into it, and a key is one long word.
fn plain(why: String) -> String {
    let word = |w: &str| w.len() <= 14 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'\'');
    if why.split(' ').all(word) { why } else { "the network failed".into() }
}
fn line(why: String) -> Fault { fault(Kind::Line, plain(why)) }
/// An answer that is not what was asked for. Their words are left out: nobody knows what is in them.
fn refused(a: &Answer) -> Fault {
    match serde_json::from_slice::<Value>(&a.body).ok().and_then(|v| v["code"].as_i64()) { Some(c) => fault(Kind::of(c), format!("code {c}")), None => fault(Kind::Server, format!("status {}", a.status)) }
}

/// What they have. `until`: when the key ends, in Unix milliseconds.
pub struct Found { pub version: String, pub until: Option<u64>, /// Of what is fetched.
    pub size: Option<u64>, url: Option<String> }

/// The one question. It costs nothing of what the key has for the day.
pub fn ask(net: &dyn Net, key: &Key, phone: bool) -> Result<Found, Fault> {
    let cdk: String = key.0.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    // Without the version that is here: they would send only what has changed, and we take whole files.
    let a = net.any(&format!("{AT}?current_version=&cdk={cdk}&user_agent=buoy&{}", if phone { "os=android&arch=arm64" } else { "os=win&arch=x64" }), &mut |_| ()).map_err(line)?;
    let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
    if a.status != 200 || v["code"] != 0 { return Err(refused(&a)); }
    let d = &v["data"];
    Ok(Found {
        version: d["version_name"].as_str().unwrap_or_default().trim_start_matches('v').into(), until: d["cdk_expired_time"].as_u64().filter(|t| *t > 0).map(|t| t.saturating_mul(1000)),
        size: d["filesize"].as_u64().filter(|s| *s > 0), url: d["url"].as_str().filter(|u| u.starts_with("https://")).map(String::from),
    })
}
/// The file. Every request counts for the day, so there is one.
pub fn fetch(net: &dyn Net, from: &Found, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, Fault> {
    let mut at = from.url.clone().ok_or_else(|| fault(Kind::Missing, "no address in the answer"))?;
    for _ in 0..HOPS {
        let a = net.any(&at, so_far).map_err(line)?;
        match (a.status, a.to.as_deref()) {
            // Their servers say what is wrong also in place of the file.
            (200, _) if a.body.starts_with(b"{") => return Err(refused(&a)),
            (200, _) => return Ok(a.body),
            (301 | 302 | 303 | 307 | 308, Some(to)) if to.starts_with("https://") => at = to.into(),
            _ => return Err(refused(&a)),
        }
    }
    Err(fault(Kind::Server, "sent on and on"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Says(Result<(u16, &'static str), &'static str>, Mutex<Vec<String>>);
    impl Net for Says {
        fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err("no".into()) }
        fn any(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Answer, String> { self.1.lock().unwrap().push(url.into()); self.0.map(|(status, b)| Answer { status, to: None, body: b.into() }).map_err(String::from) }
    }
    fn says(a: Result<(u16, &'static str), &'static str>) -> Says { Says(a, Mutex::default()) }

    #[test]
    fn what_can_be_a_key() {
        for (t, is) in [(" abc-1\r\n", Some("abc-1")), ("", None), ("  ", None), ("a b", None), ("密钥", None), ("a\u{0}b", None)] { assert_eq!(Key::read(t).as_ref().map(Key::bare), is, "{t:?}"); }
        assert!(Key::read(&"x".repeat(129)).is_none());
    }
    #[test]
    fn how_they_are_asked() {
        let n = says(Ok((200, r#"{"code":0,"msg":"","data":{"version_name":"v0.3.9","cdk_expired_time":1769875200,"filesize":7,"url":"https://a/b"}}"#)));
        let f = ask(&n, &Key::read("a&os=x#%+1").unwrap(), false).ok().unwrap();
        assert_eq!((f.version.as_str(), f.until, f.size, f.url.as_deref()), ("0.3.9", Some(1_769_875_200_000), Some(7), Some("https://a/b")));
        let _ = ask(&n, &Key::read("k").unwrap(), true);
        assert_eq!(*n.1.lock().unwrap(), ["https://mirrorchyan.com/api/resources/buoy/latest?current_version=&cdk=a%26os%3Dx%23%25%2B1&user_agent=buoy&os=win&arch=x64", "https://mirrorchyan.com/api/resources/buoy/latest?current_version=&cdk=k&user_agent=buoy&os=android&arch=arm64"]);
    }
    #[test]
    fn a_fault_tells_neither_key_nor_address() {
        let key = Key::read("SECRETKEY0123456789").unwrap();
        for (a, kind) in [
            (Ok((403, r#"{"code":7002,"msg":"SECRETKEY0123456789"}"#)), Kind::Wrong), (Ok((200, r#"{"code":7001,"msg":"SECRETKEY0123456789"}"#)), Kind::Expired), (Ok((502, "<html>SECRETKEY0123456789")), Kind::Server), (Ok((200, "")), Kind::Server), (Ok((400, r#"{"code":-1,"msg":"x"}"#)), Kind::Server),
            (Err("java.net.UnknownHostException: https://mirrorchyan.com/?cdk=SECRETKEY0123456789"), Kind::Line), (Err("no such SECRETKEY0123456789"), Kind::Line), (Err("the server does not answer"), Kind::Line),
        ] {
            let f = ask(&says(a), &key, false).err().unwrap();
            assert!(f.kind == kind && !format!("{f:?}{}", kind.say()).contains("SECRET") && !f.why.contains("mirrorchyan"), "{f:?}");
        }
        assert_eq!(ask(&says(Err("the server does not answer")), &key, false).err().unwrap().why, "the server does not answer");
    }
}
