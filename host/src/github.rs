//! A plugin's package from the newest release of its repository on GitHub, without an account and without GitHub's API, which counts and
//! wants to know who asks.
//!
//! GitHub hands a file over by sending the asker on, twice. That is followed here, and only to GitHub's own servers; the only other place that follows is `mirror.rs`.

use crate::contract;
use crate::files::Net;
use crate::package::{self, Bad};

const AT: &str = "https://github.com/";
/// Where the files of releases lie.
const STORES: [&str; 2] = ["release-assets.githubusercontent.com", "objects.githubusercontent.com"];
const HOPS: usize = 6;
/// What the player hears when he may get the file in another way.
pub const NO_WAY: &str = "连不上 GitHub";

/// "owner/name", from what somebody copies out of his browser.
pub fn repo(text: &str) -> Option<String> {
    let t = text.trim();
    let t = ["https://", "http://"].iter().find_map(|p| t.strip_prefix(p)).unwrap_or(t);
    let t = t.strip_prefix("www.").unwrap_or(t);
    let whole = t.strip_prefix("github.com/");
    let mut p = whole.unwrap_or(t).split(['/', '?', '#']);
    let (owner, name) = (p.next()?, p.next()?);
    // Without the server in front only these two: "a/b/c" is something else.
    if whole.is_none() && p.next().is_some() { return None; }
    let name = name.strip_suffix(".git").unwrap_or(name);
    let good = |t: &str, more: &str| !t.is_empty() && t.len() <= 100 && t.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    (good(owner, "-") && good(name, "-_.") && !name.trim_matches('.').is_empty()).then(|| format!("{owner}/{name}"))
}

/// What the newest release is called, and where the package lies in it.
pub struct Latest { pub repo: String, pub tag: String, at: String }
impl Latest {
    /// Its version, if it is called after one.
    pub fn version(&self) -> Option<&str> { self.tag.strip_prefix('v').filter(|v| contract::parts(v).is_some()) }
}

/// No connection, or an answer that says nothing about the repository.
fn unreachable(why: String) -> Bad { Bad { say: NO_WAY, why } }

pub fn latest(net: &dyn Net, repo: &str) -> Result<Latest, Bad> {
    let mut at = format!("{AT}{repo}/releases/latest/download/{}", package::FILE);
    for _ in 0..HOPS {
        let (status, to) = net.lead(&at).map_err(unreachable)?;
        match (status, to) {
            (301 | 302 | 303 | 307 | 308, Some(to)) if to.starts_with(AT) => {
                // Two parts of the repository, then "releases/download/<tag>/<file>".
                let p: Vec<&str> = to[AT.len()..].split('/').collect();
                if let [o, n, "releases", "download", tag, file] = p[..] && file == package::FILE { return Ok(Latest { repo: format!("{o}/{n}"), tag: tag.into(), at: to.clone() }); }
                at = to;
            }
            // The same answer for a repository that is not there, or that only some may see.
            (404, _) => return Err(match net.lead(&format!("{AT}{repo}")) {
                Ok((404, _)) => Bad { say: "没有找到这个仓库", why: format!("{repo}: 404") },
                Ok(_) => Bad { say: "这个仓库还没有发布插件包", why: format!("{repo}: no {} in its newest release", package::FILE) },
                Err(e) => unreachable(e),
            }),
            (429, _) => return Err(Bad { say: "GitHub 要求过一会儿再试", why: "429".into() }),
            (s, to) => return Err(unreachable(format!("{at}: {s} {}", to.unwrap_or_default()))),
        }
    }
    Err(unreachable(format!("{repo}: sent on and on")))
}

pub fn package(net: &dyn Net, from: &Latest, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, Bad> {
    let (status, to) = net.lead(&from.at).map_err(unreachable)?;
    let to = to.filter(|t| status == 302 && t.strip_prefix("https://").and_then(|t| t.split_once('/')).is_some_and(|t| STORES.contains(&t.0))).ok_or_else(|| unreachable(format!("{}: {status}, and not to where GitHub keeps files", from.at)))?;
    net.get(&to, so_far).map_err(unreachable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn what_somebody_copies() {
        for t in ["https://github.com/some-one/my.plugin", " github.com/some-one/my.plugin/ ", "https://github.com/some-one/my.plugin.git", "https://github.com/some-one/my.plugin/releases/tag/v1", "http://www.github.com/some-one/my.plugin?tab=readme#a", "some-one/my.plugin"] {
            assert_eq!(repo(t).as_deref(), Some("some-one/my.plugin"), "{t}");
        }
        for t in ["", "abc", "https://github.com/", "https://github.com/one", "https://example.org/a/b", "https://github.com.evil.org/a/b", "a/b/c", "a b/c", "a/..", "照片/图", "https://github.com/a/b%2f"] { assert_eq!(repo(t), None, "{t}"); }
    }

    struct Hub(BTreeMap<String, (u16, String)>);
    impl Net for Hub {
        fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Ok(url.as_bytes().to_vec()) }
        fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { self.0.get(url).map(|(s, t)| (*s, Some(t.clone()).filter(|t| !t.is_empty()))).ok_or("no connection to the server".into()) }
    }
    fn hub(all: &[(&str, u16, &str)]) -> Hub { Hub(all.iter().map(|(u, s, t)| (u.to_string(), (*s, t.to_string()))).collect()) }
    const NEW: &str = "https://github.com/a/b/releases/latest/download/buoy-plugin.zip";
    const FILE: &str = "https://github.com/a/b/releases/download/v1.2/buoy-plugin.zip";

    #[test]
    fn github_sends_us_on() {
        let good = "https://release-assets.githubusercontent.com/x?sig=1";
        let h = hub(&[(NEW, 302, FILE), (FILE, 302, good)]);
        let l = latest(&h, "a/b").unwrap();
        assert_eq!((l.version(), l.repo.as_str()), (Some("1.2"), "a/b"));
        assert_eq!(package(&h, &l, &mut |_| ()).unwrap(), good.as_bytes());
        for bad in ["https://example.org/x", "http://release-assets.githubusercontent.com/x", "https://release-assets.githubusercontent.com.example.org/x", ""] {
            assert!(package(&hub(&[(FILE, 302, bad)]), &l, &mut |_| ()).is_err(), "{bad}");
        }
        // It was given another name.
        let h = hub(&[("https://github.com/old/b/releases/latest/download/buoy-plugin.zip", 301, NEW), (NEW, 302, FILE)]);
        assert_eq!(latest(&h, "old/b").unwrap().repo, "a/b");
    }

    #[test]
    fn why_there_is_none() {
        let say = |all: &[(&str, u16, &str)]| latest(&hub(all), "a/b").err().unwrap().say;
        assert_eq!(say(&[]), "连不上 GitHub");
        assert_eq!(say(&[(NEW, 404, ""), ("https://github.com/a/b", 200, "")]), "这个仓库还没有发布插件包");
        assert_eq!(say(&[(NEW, 404, ""), ("https://github.com/a/b", 404, "")]), "没有找到这个仓库");
        assert_eq!(say(&[(NEW, 429, "")]), "GitHub 要求过一会儿再试");
        assert_eq!(say(&[(NEW, 302, "https://example.org/")]), "连不上 GitHub");
        assert_eq!(say(&[(NEW, 302, NEW)]), "连不上 GitHub", "and it ends");
    }
}
