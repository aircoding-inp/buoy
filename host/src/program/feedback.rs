//! What the player wants to tell us: his words, a few pictures, and what happened, if he lets it go along. It stays in a folder here
//! until he sends it, and is still there after a failure or the next day.

use super::*;
use crate::host::safely;
use crate::journal::{Run, Zip};
use sha2::{Digest, Sha256};
use std::hash::{BuildHasher, Hasher};

/// Where it goes, unless the shop's list names another place: whoever keeps it may move.
const TO: &str = "https://buoy-shop.pages.dev/feedback";
/// Pictures, and the size of one: the page makes them smaller.
const PICTURES: usize = 3;
const PICTURE: usize = 5 << 20;
/// Of the runs, the newest; and as much again of the pictures from their ways.
const RUNS: u64 = 10 << 20;
/// What the place where it goes takes at once.
const MOST: usize = 32 << 20;
/// For the list of files at its end.
const ROOM: usize = 1 << 20;
const LETTERS: usize = 4000;

/// `draft.json`; the pictures lie beside it, numbered. `salt` is made anew for each.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Draft { text: String, contact: String, salt: String }

#[derive(Default)]
pub(super) struct Feedback {
    draft: Draft,
    /// The names of its pictures, in order.
    pictures: Vec<String>,
    /// How much of it has gone, in shares.
    sends: Option<f64>,
    why: Option<&'static str>,
    /// Its number, until the player has seen it.
    code: Option<String>,
}

/// From the thread that sends or packs.
pub enum Sent { Gone(f64), Done(Result<String, Fault>), Packed(Result<PathBuf, Fault>) }
/// What the player hears, and what the log does.
pub struct Fault { say: &'static str, why: String }

/// All that is to go.
struct Report { draft: Draft, about: String, pictures: Vec<(String, PathBuf)>, runs: Vec<Run> }
impl Report {
    fn zip(&self) -> Result<Vec<u8>, String> {
        let mut z = Zip::default();
        let contact = if self.draft.contact.is_empty() { String::new() } else { format!("联系方式 {}\n", self.draft.contact) };
        z.add("反馈.txt", format!("{}\n{contact}\n{}\n", self.about, self.draft.text).as_bytes())?;
        for (n, p) in &self.pictures { z.add(n, &std::fs::read(p).map_err(|e| format!("{n}: {e}"))?)?; }
        for (n, f) in self.runs.iter().flat_map(|r| r.files.iter().map(move |f| (format!("{}/{}", r.name, f.0), &f.1))) { if let Ok(b) = crate::journal::read(f) { z.add(&n, &b)?; } }
        // The newest first, as many as go in with all the rest: he could not make it smaller himself.
        for (n, f) in self.runs.iter().flat_map(|r| r.scenes.iter().rev().map(move |f| (format!("{}/{}", r.name, f.0), &f.1))) { if let Ok(b) = std::fs::read(f) { if z.size() + b.len() > MOST - ROOM { break; } z.add(&n, &b)?; } }
        Ok(z.end())
    }
    /// The same for the same words and pictures: if only the answer was lost, sending it again gives the number it has.
    fn ticket(&self) -> Result<String, String> {
        let mut h = Sha256::new();
        for t in [&self.draft.salt, &self.draft.text, &self.draft.contact] { h.update((t.len() as u64).to_le_bytes()); h.update(t); }
        for (n, p) in &self.pictures { h.update(Sha256::digest(std::fs::read(p).map_err(|e| format!("{n}: {e}"))?)); }
        Ok(crate::seal::hex(&h.finalize()[..16]))
    }
}

fn send(net: &dyn Net, to: &str, r: &Report, so_far: &mut dyn FnMut(f64)) -> Result<String, Fault> {
    let fault = |why: String| Fault { say: "没发出去", why };
    let (zip, ticket) = (r.zip().map_err(fault)?, r.ticket().map_err(fault)?);
    let large = |why: String| Fault { say: "内容太大，移除一张截图再试", why };
    if zip.len() > MOST { return Err(large(format!("{} bytes", zip.len()))); }
    // The last bit is the answer.
    let (status, answer) = net.send(to, &zip, &ticket, &mut |n| so_far(n as f64 / zip.len() as f64 * 0.98)).map_err(fault)?;
    match status {
        200 => serde_json::from_slice::<Value>(&answer).ok().and_then(|v| v["code"].as_str().filter(|c| (3..=8).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric())).map(str::to_string)).ok_or_else(|| fault("no number in the answer".into())),
        413 => Err(large("the server answers 413".into())),
        429 => Err(Fault { say: "发得太多了，过一小时再试", why: "the server answers 429".into() }),
        s => Err(fault(format!("the server answers {s}"))),
    }
}

/// How the page hands over a picture.
fn unpack(t: &str) -> Option<Vec<u8>> {
    let (mut all, mut have, mut bits) = (Vec::with_capacity(t.len() / 4 * 3), 0u32, 0);
    for b in t.trim_end_matches('=').bytes() {
        let n = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        have = have << 6 | n as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; all.push((have >> bits) as u8); have &= (1 << bits) - 1; }
    }
    Some(all)
}
fn some_number() -> u64 { std::collections::hash_map::RandomState::new().build_hasher().finish() }
fn short(t: &str) -> String { t.chars().take(LETTERS).collect() }

impl Program {
    fn draft(&self) -> PathBuf { self.world.data.join("feedback").join("draft") }
    /// What was not sent the last time.
    pub(super) fn remember_draft(&mut self) {
        let f = &mut self.feedback;
        f.draft = std::fs::read(self.world.data.join("feedback/draft/draft.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let number = |n: &String| n.strip_suffix(".jpg").and_then(|n| n.parse::<u32>().ok());
        f.pictures = std::fs::read_dir(self.world.data.join("feedback/draft")).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| number(n).is_some()).collect();
        f.pictures.sort_by_key(number);
        f.pictures.truncate(PICTURES);
    }
    fn keep_draft(&mut self) -> Result<(), String> {
        if self.feedback.draft.salt.is_empty() { self.feedback.draft.salt = format!("{:016x}{:016x}", some_number(), some_number()); }
        serde_json::to_vec(&self.feedback.draft).map_err(|e| e.to_string()).and_then(|b| files::put(&self.draft().join("draft.json"), &b)).map_err(|e| self.unsaved("the draft", e))
    }
    fn off_the_shelf(&self, below: &str) { self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).retain(|n, _| !n.starts_with(below)); }

    /// Where the service for players lies stands in no log.
    pub(super) fn hide_online(&self) {
        for (to, is) in [(self.shop.commons().0, "<online>"), (self.shop.feedback(), "<feedback>")] {
            let at = crate::traffic::server(to);
            if at != crate::traffic::server(TO) { self.world.journal.hide(at, is); }
        }
    }
    pub(super) fn feedback_order(&mut self, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        // Its number was seen, or that it did not go.
        if t("do") == "seen" { (self.feedback.code, self.feedback.why) = (None, None); return Ok(()); }
        // What goes is what the player saw when he sent it, and goes once.
        if self.feedback.sends.is_some() { return Ok(()); }
        match t("do") {
            "draft" => { (self.feedback.draft.text, self.feedback.draft.contact) = (short(t("text")), short(t("contact"))); self.keep_draft() }
            "shot" => {
                if self.feedback.pictures.len() >= PICTURES { return Ok(()); }
                let b = unpack(t("data")).filter(|b| b.len() <= PICTURE && b.starts_with(&[0xff, 0xd8])).ok_or("这张图打不开")?;
                let last = self.feedback.pictures.last().and_then(|n| n.strip_suffix(".jpg")?.parse::<u32>().ok()).unwrap_or(0);
                let name = format!("{}.jpg", last + 1);
                self.off_the_shelf(&format!("draft/{name}"));
                files::put(&self.draft().join(&name), &b).map_err(|e| self.unsaved("a picture of the draft", e))?;
                self.feedback.pictures.push(name);
                Ok(())
            }
            "unshot" => {
                let Some(i) = self.feedback.pictures.iter().position(|p| p == t("id")) else { return Ok(()) };
                let name = self.feedback.pictures.remove(i);
                self.off_the_shelf(&format!("draft/{name}"));
                match std::fs::remove_file(self.draft().join(name)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(self.instead("没移除，再试一次", "a picture of the draft", e)), _ => Ok(()) }
            }
            "send" => {
                if self.feedback.draft.text.trim().is_empty() { return Ok(()); }
                self.keep_draft()?;
                let (r, net, line) = (self.report(), (self.world.net)()?, self.line.clone());
                let to = Some(self.shop.feedback()).filter(|t| t.starts_with("https://")).unwrap_or(TO).to_string();
                (self.feedback.sends, self.feedback.why) = (Some(0.0), None);
                std::thread::spawn(move || {
                    let mut told = Instant::now();
                    let done = safely(|| send(&*net, &to, &r, &mut |d| if told.elapsed() >= TELL { told = Instant::now(); line.tell(Msg::Sent(Sent::Gone(d))); }));
                    line.tell(Msg::Sent(Sent::Done(done.unwrap_or_else(|| Err(Fault { say: "没发出去", why: "a mistake of the program".into() })))));
                });
                Ok(())
            }
            // All of it in one file, for the player to send himself.
            "pack" => {
                let (r, line, to) = (self.report(), self.line.clone(), self.world.data.join("feedback"));
                std::thread::spawn(move || {
                    let fault = |why: String| Fault { say: "没导出，再试一次", why };
                    let done = safely(|| {
                        // Those made before are of no use any more; until 0.3.5 they had another name.
                        for f in std::fs::read_dir(&to).into_iter().flatten().flatten().filter(|f| { let n = f.file_name(); ["Buoy 反馈-", "浮标反馈-"].iter().any(|b| n.to_string_lossy().starts_with(b)) }) { let _ = std::fs::remove_file(f.path()); }
                        let file = to.join(format!("Buoy 反馈-{}.zip", crate::journal::name_now()));
                        files::put(&file, &r.zip().map_err(fault)?).map(|()| file).map_err(|why| Fault { say: files::FULL, why })
                    });
                    line.tell(Msg::Sent(Sent::Packed(done.unwrap_or_else(|| Err(fault("a mistake of the program".into()))))));
                });
                Ok(())
            }
            other => Err(format!("unknown order \"{other}\"")),
        }
    }
    fn report(&self) -> Report {
        let f = &self.feedback;
        let game = self.all_games().into_iter().find(|g| g.0 == self.kept.game).map(|g| format!(" · {}", g.1)).unwrap_or_default();
        Report {
            draft: f.draft.clone(), about: format!("Buoy {} · {}{game}", env!("CARGO_PKG_VERSION"), if self.world.phone { "安卓" } else { "Windows" }),
            pictures: f.pictures.iter().enumerate().map(|(i, p)| (format!("截图-{}.jpg", i + 1), self.draft().join(p))).collect(),
            runs: self.world.journal.runs(RUNS),
        }
    }
    pub(super) fn sent(&mut self, s: Sent) {
        match s {
            Sent::Gone(d) => if self.feedback.sends.is_some() { self.feedback.sends = Some(d); },
            Sent::Done(r) => {
                self.feedback.sends = None;
                self.world.journal.say(|| match &r { Ok(c) => format!("the feedback is there, number {c}"), Err(f) => format!("! the feedback was not sent: {}", f.why) });
                match r {
                    Ok(code) => {
                        self.off_the_shelf("draft/");
                        let _ = std::fs::remove_dir_all(self.draft());
                        // How he can be reached stays the same.
                        let contact = std::mem::take(&mut self.feedback.draft.contact);
                        self.feedback.pictures.clear();
                        (self.feedback.code, self.feedback.draft) = (Some(code), Draft { contact, ..Draft::default() });
                        if let Err(e) = self.keep_draft() { self.say(e); }
                    }
                    Err(f) => self.feedback.why = Some(f.say),
                }
            }
            Sent::Packed(Ok(f)) => { (self.world.reveal)(&f); self.say("已导出，发到 QQ 群 1134761752".into()); }
            Sent::Packed(Err(f)) => self.say(self.instead(f.say, "the report", f.why)),
        }
    }

    /// For the page.
    pub(super) fn feedback_state(&self) -> Value {
        let f = &self.feedback;
        let pictures: Vec<Value> = f.pictures.iter().map(|p| { let name = format!("draft/{p}"); self.shelve(&name, self.draft().join(p)); json!({ "id": p, "image": name }) }).collect();
        json!({ "text": f.draft.text, "contact": f.draft.contact, "pictures": pictures, "sends": f.sends, "why": f.why, "code": f.code })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Run;
    #[test]
    fn what_the_page_packs_is_unpacked() {
        let u = super::unpack;
        assert_eq!((u("/9j/"), u("TQ=="), u("TWE="), u("TWFu"), u("")), (Some(vec![0xff, 0xd8, 0xff]), Some(b"M".to_vec()), Some(b"Ma".to_vec()), Some(b"Man".to_vec()), Some(vec![])));
        assert_eq!(u("a b"), None);
    }

    #[test]
    fn the_way_and_its_pictures_go_along() {
        let root = std::env::temp_dir().join(format!("buoy-feedback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let route = root.join("route.txt");
        let scene = root.join("near-1.jpg");
        std::fs::write(&route, b"route").unwrap();
        std::fs::write(&scene, b"scene").unwrap();
        let run = Run { name: "20261230-010203".into(), files: vec![("route.txt".into(), route)], size: 5, scenes: vec![("near-1.jpg".into(), scene)] };
        let with = Report { draft: Draft::default(), about: "about".into(), pictures: vec![], runs: vec![run] }.zip().unwrap();
        assert!(with.windows("20261230-010203/route.txt".len()).any(|w| w == b"20261230-010203/route.txt"));
        assert!(with.windows("20261230-010203/near-1.jpg".len()).any(|w| w == b"20261230-010203/near-1.jpg"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn too_many_pictures_never_keep_it_from_going() {
        let root = std::env::temp_dir().join(format!("buoy-feedback-large-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // What cannot be packed any smaller.
        let mut x = 1u64;
        let b: Vec<u8> = (0..(12 << 20) / 8).flat_map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x.to_le_bytes() }).collect();
        let scenes = (1..4).map(|i| { let (n, f) = (format!("near-{i}.jpg"), root.join(format!("near-{i}.jpg"))); std::fs::write(&f, &b).unwrap(); (n, f) }).collect();
        let run = Run { name: "20261230-010203".into(), files: vec![], size: 0, scenes };
        let z = Report { draft: Draft::default(), about: "about".into(), pictures: vec![], runs: vec![run] }.zip().unwrap();
        assert!(z.len() <= MOST, "{}", z.len());
        let has = |n: &str| z.windows(n.len()).any(|w| w == n.as_bytes());
        assert_eq!((has("near-1.jpg"), has("near-2.jpg"), has("near-3.jpg")), (false, true, true), "the oldest stays here");
        std::fs::remove_dir_all(root).unwrap();
    }
}
