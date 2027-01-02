//! What players put down for each other: marks on our map, words under a place, what is wrong on it, routes and maps, and the ways walked that somebody lets go. This is what lies
//! here of it and what is still to go there; `program/commons.rs` says when it goes. The service is in `online/`.
//!
//! What the player wants is written down here first, and it goes there when the network lets it: the same order twice changes nothing
//! there, so whatever got no answer is simply sent again. The clock of this PC is told to nobody and only says when a list is too old.
//! What comes from there is by strangers: it is taken apart, and only what is good is kept.

use crate::files::Net;
use crate::seal::hex;
use crate::signs;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Orders that go at once, and how large they may be together; a larger one goes alone, and how large that may be the service says.
const AT_ONCE: usize = 50;
const SMALL: usize = 200 << 10;
/// So many marks he has stood at are remembered, the last ones.
const BEEN: usize = 3000;
/// More than this is no index of ours.
const BLOCKS: usize = 20_000;
/// Metres around him that he may walk until it is looked again.
const AROUND: f64 = 60.0;
/// Seconds until something is tried again that his network may not share.
const NET: u64 = 86_400;

// ---- who he is

/// `me.json`. The number is made here and is his key: who has it can take back what he put down. It goes to the service and nowhere else.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Me { pub me: String, /// What he signs in with, his alone and told to nobody, and what others see.
    pub user: String, pub name: String, /// Before this he cannot sign in by another, in Unix seconds.
    pub fixed: u64, /// What the service knows this device by once he is signed in, and what opens his records.
    pub key: String, pub vault: String, /// He sees nothing of what others have put on our map but what is in the edition of the day.
    pub alone: bool, /// Whether what he writes to a place is for all, as he chose last.
    pub aloud: bool, /// Whether the ways he walks go there, and examples of the times in which he was lost (`lost.rs`). The page turns it on when it first tells him of it.
    pub share: bool, /// He has been told of it, or has chosen himself: it never turns itself on again.
    pub told: bool, /// He wants everything deleted that he has there.
    pub forget: bool, /// Another number for the ways he walks, made when he shares them first: nobody there learns that both are the same player.
    pub way: String, /// The ways that lie there, by their ids there, and those of them that he takes back.
    pub walks: Vec<String>, pub back: Vec<String>, /// How many each of them has led, the most that was ever told: there it fades when a way is no more.
    pub led: BTreeMap<String, u64>, /// Those of which no answer came: they may lie there.
    pub tried: Vec<String>, /// Another one each time he turns it on, and nothing while it is off: only what was walked under it goes there.
    pub turn: String, /// The examples that lie there or are on their way, and those of them that he takes back.
    pub lost: Vec<String>, pub unlost: Vec<String>, /// The day, in days since 1970, of which squares some have gone on it, and how many bytes.
    pub lost_day: (u64, Vec<String>, u64), /// The service takes nothing from him that others would see; nothing of that goes there until he shares something once more himself.
    pub shut: bool, /// Nor from his network, and it is not tried again before this, in Unix seconds.
    pub net: u64, /// Of the pictures of others only those come that he looks at or stands near, not all that go with the edition.
    pub lean: bool }
/// Stands in a track beside what he walks while `turn` is on. Another one in each track, which may go into a report.
pub fn mark(turn: &str, track: &str) -> String { keyed(turn, track)[..8].into() }
/// Metres: what lies in one square of this size is one place, if no map has it.
const SPOT: f64 = 16.0;
/// HMAC over SHA-256 in hex, as RFC 2104 has it.
pub fn keyed(key: &str, text: &str) -> String {
    let mut k = [0u8; 64];
    let short = if key.len() > 64 { Sha256::digest(key).to_vec() } else { key.as_bytes().to_vec() };
    k[..short.len()].copy_from_slice(&short);
    let inner = Sha256::new().chain_update(k.map(|b| b ^ 0x36)).chain_update(text).finalize();
    hex(&Sha256::new().chain_update(k.map(|b| b ^ 0x5c)).chain_update(inner).finalize())
}
impl Me {
    pub fn new() -> Result<Me, String> { Ok(Me { me: hex(&crate::seal::random()?), ..Me::default() }) }
    /// Whether he is signed in on this device.
    pub fn joined(&self) -> bool { self.good() && !self.key.is_empty() }
    /// From now on he is this one here; whether that is another than before.
    pub fn is(&mut self, of: crate::account::In) -> bool {
        let other = self.me != of.me;
        (self.me, self.key, self.vault, self.user, self.name, self.fixed, self.shut) = (of.me, of.key, of.vault, of.user, of.name, of.until, self.shut && !other);
        other
    }
    /// What he is known by there, if he is signed in.
    pub fn account(&self) -> Option<crate::account::In> { self.joined().then(|| crate::account::In { me: self.me.clone(), key: self.key.clone(), vault: self.vault.clone(), user: self.user.clone(), name: self.name.clone(), until: self.fixed }) }
    /// On another device he has given himself another name; whether that is new here.
    pub fn named(&mut self, said: &Value) -> bool {
        let (Some(user), Some(name), Some(until), true) = (said["user"].as_str(), said["name"].as_str(), said["until"].as_u64(), self.joined()) else { return false };
        let (was, name) = ((self.user.clone(), self.name.clone(), self.fixed), plain(name, 20));
        (self.user, self.name, self.fixed) = (user.into(), name, until);
        was != (self.user.clone(), self.name.clone(), self.fixed)
    }
    /// He is nobody here any more. What he has walked is this device's.
    pub fn leaves(&mut self) { (self.me, self.key, self.vault, self.user, self.name, self.fixed, self.shut) = (String::new(), String::new(), String::new(), String::new(), String::new(), 0, false); }
    pub fn good(&self) -> bool { self.me.len() == 64 && self.me.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }
    /// What is written down can be one without a number: he has put nothing there yet.
    pub fn whole(&self) -> bool { self.me.is_empty() || self.good() }
    /// The word with which one of his ways is taken back.
    pub fn word(&self, walk: &str) -> String { keyed(&self.way, walk) }
    /// What goes there of one way: `v` has the game, the place or the kind, and where he went. It gets a name that is another than here, a voice
    /// that is his at this one place only, and what can take it back.
    pub fn walk(&self, id: &str, mut v: Value) -> Value {
        let id = keyed(&self.way, &format!("id|{id}"))[..16].to_string();
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        // A place that no map has is where he was last: by its kind alone all that he finds of it would be told by one voice.
        let end = |i: usize| v["spots"].as_array().and_then(|s| s.last()).and_then(|s| s[i].as_f64()).map_or(0.0, |n| (n / SPOT).floor());
        let at = if t("place").is_empty() { format!("{}||{}|{}|{}|{}|{}", t("game"), t("kind"), t("chart"), v["grid"], end(1), end(2)) } else { format!("{}|{}", t("game"), t("place")) };
        (v["voice"], v["gone"]) = (json!(keyed(&self.way, &at)[..32]), json!(hex(&Sha256::digest(self.word(&id)))));
        v["id"] = json!(id);
        v
    }
    /// What was not sent before he turned it off never goes.
    pub fn shares(&mut self, on: bool) -> Result<(), String> {
        if on && self.share && !self.turn.is_empty() { return Ok(()); }
        let new = if on { hex(&crate::seal::random()?) } else { String::new() };
        if on && self.way.is_empty() { self.way = hex(&crate::seal::random()?); }
        (self.share, self.turn) = (on, new);
        Ok(())
    }
    /// Nothing lies there that only `way` can take back.
    pub fn wayless(&self) -> bool { [&self.walks, &self.back, &self.tried, &self.lost, &self.unlost].iter().all(|l| l.is_empty()) }
    /// The example in the file of this name: it gets another name there, and what can take it back.
    pub fn example(&self, name: &str, mut v: Value) -> Value {
        let id = keyed(&self.way, &format!("lost|{name}"))[..16].to_string();
        (v["gone"], v["id"]) = (json!(hex(&Sha256::digest(self.word(&id)))), json!(id));
        v
    }
    /// Whether what stands on the track `id` under this mark may go there.
    pub fn may(&self, id: &str, share: &str) -> bool { self.share && !self.turn.is_empty() && share == mark(&self.turn, id) }
    /// This one alone he takes back, if it lies there.
    pub fn unfind(&mut self, id: &str) { for l in [&mut self.walks, &mut self.tried] { if let Some(i) = l.iter().position(|w| w == id) { self.back.push(l.remove(i)); } } }
    /// All the ways that he has sent, and what of them is on its way.
    pub fn unwalk(&mut self) -> Result<(), String> {
        self.back.append(&mut self.walks);
        self.back.append(&mut self.tried);
        if self.share { self.share = false; self.shares(true)?; }
        Ok(())
    }
    /// All of them are kept, for what is not known here nobody can take back.
    pub fn walked(&mut self, id: &str) { if !self.walks.iter().any(|w| w == id) { self.walks.push(id.into()); } }
    /// What was told of all ways; whether some of his have led more than he knew.
    pub fn thanked(&mut self, all: &BTreeMap<String, u64>) -> bool {
        let mut more = false;
        for w in &self.walks { if let Some(n) = all.get(w) && *n > self.led.get(w).copied().unwrap_or(0) { self.led.insert(w.clone(), *n); more = true; } }
        more
    }
    /// What `mark/…` and the like is called there. What has a name that nobody else has goes there by it; what is wrong with a place of the map many may say.
    fn names(&self, game: &str, key: &str) -> String { let (what, local) = key.split_once('/').unwrap_or_default(); if what != "change" && tag(&json!(local)).is_some() { local.into() } else { self.id(&[game, key]) } }
    /// Why nothing that others would see may go there now: `shut`, `net` or nothing.
    pub fn barred(&self, now: u64) -> &'static str { if self.shut { "shut" } else if self.net > now && self.net <= now + NET { "net" } else { "" } }
    /// He shares something himself: that is tried once more.
    pub fn press(&mut self) { (self.shut, self.net) = (false, 0); }
    /// What the service said to an order says that too.
    pub fn bars(&mut self, about: &About, said: &Value, now: u64) {
        if !matches!(about, About::Put(..) | About::Say(_)) { return; }
        match said["why"].as_str() { Some("shut") => self.shut = true, Some("net") => self.net = now + NET, _ => if said["ok"] == 1 { self.press(); } }
    }
    /// The same for the same thing, so that it is not there twice when what is written down here is lost. Who has the id cannot tell the number.
    fn id(&self, of: &[&str]) -> String {
        let mut h = Sha256::new();
        for t in std::iter::once(&self.me.as_str()).chain(of) { h.update((t.len() as u64).to_le_bytes()); h.update(t); }
        hex(&h.finalize()[..16])
    }
}

// ---- what is to go there, for one game

/// Something that he has published, by its place here: `mark/<id>`, `change/<at, kind or gone>/<id of a place>`, `route/<id>`, `map/<id>`.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Thing { pub id: String, body: Value, want: String, /// What lies there, and whether it was ever sent: an answer may have been lost.
    sent: String, tried: bool, /// What was not taken, and why.
    refused: String, pub why: String, /// lit, hidden or gone; its picture: lit, or no if it was not taken; and the short name of a route or a map.
    pub state: String, pub photo: String, pub code: String, /// How many have thanked him, and how many it has brought somewhere.
    pub up: u64, pub led: u64, /// A map whose pictures of the ground did not go along.
    pub bare: bool, /// It is to be taken away there: for him it is taken back, though others may see it until the answer comes.
    pub out: bool }
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice { pub up: Option<bool>, due: bool, pub bad: bool, bad_due: bool }
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Say { pub id: String, /// The thing there that it is under, or `@` and a place of the game's map; that one lies `at`.
    pub of: String, #[serde(skip_serializing_if = "Value::is_null")] at: Value, pub words: String, /// With a picture, which lies here until it has gone there.
    pub photo: bool, /// So many more pictures beside that one, `<id>+1` and so on.
    pub more: u8, /// It belongs to his asking where the thing is, and goes with that.
    pub asks: bool, pub state: String, pub why: String, pub sent: bool, pub out: bool }

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger { pub things: BTreeMap<String, Thing>, pub voices: BTreeMap<String, Voice>, pub says: Vec<Say>, /// Those he has stood at, the last at the end.
    pub been: Vec<String>, /// Signs that have brought him to something, and which of them are to be told yet.
    helped: BTreeMap<String, bool>, /// To which place he is led by which way of the others, and those that he does not want again.
    pub picks: BTreeMap<String, String>, pub not: BTreeSet<(String, String)>, /// How many ends of each of his tracks went there, or need not.
    pub tracks: BTreeMap<String, usize>, /// Under which walk there each place of his own lies that no map had.
    pub finds: BTreeMap<String, String>, /// What he cannot find, by what it lies under there: an id, or `@` and a place of the map.
    pub asks: BTreeMap<String, Ask>, /// Maps that he likes or liked: `ours`, `game`, or the id of one by somebody else there.
    likes: BTreeMap<String, Like>, /// Those that he has fetched, and which of them are to be told yet.
    took: BTreeMap<String, bool>, /// Which of the two that are no thing of a player he has pressed to fetch, until it is here.
    pub gets: String, /// Players of whom he wants to see nothing, by their `who`. That is told to nobody.
    pub unseen: BTreeSet<String>, /// The game is closed there: only what he takes back goes.
    #[serde(skip)] pub shut: bool, /// Why nothing goes there that others would see, as `Me::barred` says it.
    #[serde(skip)] pub barred: String, /// He wants nothing of the others: of maps nothing goes there either.
    #[serde(skip)] pub alone: bool, #[serde(skip)] pub changed: bool, /// What there was no place for a moment ago. It waits until it is tried `again`, and all else goes on.
    #[serde(skip)] later: BTreeSet<About>, /// As the index says it.
    #[serde(skip)] pub most: (usize, usize) }

/// What he thinks of a map. Everybody's numbers are of one day: those of a later day than `since` have him in them as he says now, the others if `before`.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Like { up: bool, before: bool, since: u64, due: bool }
/// The two maps of a game that no player has put there: the one that all share, and the game's own.
pub const TWO: [&str; 2] = [crate::maps::OURS, "game"];

/// He cannot find something. `had`: what others had said to it when he asked, once that is known here; what is new since is an answer.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask { #[serde(skip_serializing_if = "Value::is_null")] at: Value, pub since: u64, had: Option<BTreeSet<String>>, pub answers: usize, pub told: bool, pub due: bool, pub out: bool }
/// Seconds that he is asked for at the longest.
const ASKED: u64 = 14 * 86_400;

/// What an order is about, to know what its answer means.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum About { Forget, Out(String), Put(String, String), Led(String), Judge(String, Option<bool>), Bad(String), Lost(String, bool), Say(String), Unsay(String), Like(String, bool), Took(String), Mine }
/// What came of it.
#[derive(Debug, PartialEq)]
pub enum Came { Done, /// Not now.
    Later, /// Nothing of this kind.
    Barred, Never }

/// Reasons that go by. `near` does not: so many places so close together are never all taken.
pub fn goes_by(why: &str) -> bool { ["often", "room", "busy", "again", "off"].contains(&why) }
/// Reasons that are not about what was sent, but about who sent it.
fn bars(why: &str) -> bool { ["shut", "net"].contains(&why) }

impl Thing {
    /// Whether it is to go there, or another than what lies there.
    pub fn due(&self) -> bool { !self.out && !self.want.is_empty() && self.want != self.sent && self.want != self.refused }
}
impl Say {
    /// Whether it is to go there.
    pub fn due(&self) -> bool { !self.out && !self.sent && self.why.is_empty() }
}

impl Ledger {
    pub fn read(b: &[u8]) -> Result<Ledger, String> { serde_json::from_slice(b).map_err(|e| e.to_string()) }
    fn want(body: &Value, want: &str) -> String { if want.is_empty() { hex(&Sha256::digest(body.to_string())[..8]) } else { want.into() } }
    /// What he has put there from another PC and has here too, because he brought his map along, is one thing. It lies there as it is until he changes it here.
    pub fn meets(&mut self, me: &Me, game: &str, what: &str, now: &BTreeMap<String, (Value, String)>) {
        if !self.things.keys().any(|k| k.contains("/@")) { return; }
        for (local, (body, want)) in now {
            let key = format!("{what}/{local}");
            if self.things.contains_key(&key) { continue; }
            let Some(mut t) = self.things.remove(&format!("{what}/@{}", me.names(game, &key))) else { continue };
            (t.want, t.body, self.changed) = (Self::want(body, want), body.clone(), true);
            t.sent = t.want.clone();
            self.things.insert(key, t);
        }
    }
    /// What lies there of his and is not known here: he has put it there from another PC. It is called `mark/@…` by its id there.
    pub fn finds(&mut self, game: &str, all: &[Value]) {
        for v in all.iter().filter(|v| v["game"] == game) {
            let Some(id) = tag(&v["id"]) else { continue };
            let state = word(&v["state"]);
            match v["what"].as_str() {
                Some("say") => if let (Some(of), words, false) = (chart(&v["place"]).map(|p| format!("@{p}")).or_else(|| tag(&v["of"])), text(&v["words"], 80), self.says.iter().any(|s| s.id == id)) { self.says.push(Say { id, of, words, photo: !v["photo"].is_null(), state, sent: true, ..Say::default() }); self.changed = true; },
                Some(what @ ("mark" | "change" | "route" | "map")) if !self.things.values().any(|t| t.id == id) => {
                    let n = |k: &str| v[k].as_u64().unwrap_or(0);
                    let local = match (what, v["to"].as_object().and_then(|t| t.iter().next()), chart(&v["place"])) { ("change", Some((k, to)), Some(p)) => format!("{}/{p}", if k == "was" { to.as_str().unwrap_or("at") } else { k }), ("change", ..) => continue, _ => format!("@{id}") };
                    let body = if what == "change" { json!({ "to": v["to"] }) } else { Value::Null };
                    self.things.insert(format!("{what}/{local}"), Thing { id, body, sent: "there".into(), tried: true, state, code: word(&v["code"]), up: n("up"), led: n("led"), ..Thing::default() });
                    self.changed = true;
                }
                _ => {}
            }
        }
    }
    /// Nothing of his lies there or is to go there.
    pub fn none(&self) -> bool { self.things.is_empty() && self.says.is_empty() && self.asks.is_empty() }

    /// How his things of one kind (`mark`, `change`, `route`, `map`) are now, each with what tells it from what it was. Only what he has
    /// published goes there. `gone`: those that he has thrown away or keeps for himself now, which are taken away there. One that is only
    /// missing stays: a file was broken, and it may come back.
    pub fn settle(&mut self, what: &str, now: &BTreeMap<String, (Value, String)>, gone: &BTreeSet<String>) {
        let kind = format!("{what}/");
        for local in gone.iter().filter(|l| !now.contains_key(*l)) { self.leave(&format!("{kind}{local}")); }
        for (local, (body, want)) in now {
            let Some(t) = self.things.get_mut(&format!("{kind}{local}")) else { continue };
            let want = Self::want(body, want);
            if t.want != want { (t.want, t.body, self.changed) = (want, body.clone(), true); }
        }
    }
    /// He publishes this one.
    pub fn publish(&mut self, me: &Me, game: &str, key: &str) {
        let t = self.things.entry(key.into()).or_default();
        if t.id.is_empty() { t.id = me.names(game, key); }
        (t.out, self.changed) = (false, true);
        t.refused.clear();
        t.why.clear();
        // A press of his is tried at once.
        self.later.remove(&About::Put(key.into(), t.want.clone()));
    }
    /// Takes it away there.
    pub fn leave(&mut self, key: &str) {
        let Some(t) = self.things.get_mut(key) else { return };
        (t.out, self.changed) = (true, true);
        if !t.tried { self.things.remove(key); }
    }
    /// He is somebody else now: nothing of his lies there. What he does not want to see he still does not.
    pub fn forget(&mut self) {
        let voices = std::mem::take(&mut self.voices).into_iter().filter(|v| v.1.bad).map(|(id, _)| (id, Voice { bad: true, ..Voice::default() })).collect();
        *self = Ledger { changed: true, voices, unseen: std::mem::take(&mut self.unseen), picks: std::mem::take(&mut self.picks), not: std::mem::take(&mut self.not), tracks: std::mem::take(&mut self.tracks), ..Ledger::default() };
    }
    /// What of the others is not there for him: what he has reported, whatever becomes of that, and all of whom he wants to see nothing.
    pub fn hides(&self) -> Unseen { Unseen { ids: self.voices.iter().filter(|v| v.1.bad).map(|v| v.0.clone()).collect(), who: self.unseen.clone() } }
    /// Of this player he wants to see nothing any more, or all again.
    pub fn unsee(&mut self, who: &str, on: bool) -> Result<(), String> {
        let who = tag(&json!(who)).ok_or("no such player there")?;
        self.changed |= if on { self.unseen.insert(who) } else { self.unseen.remove(&who) };
        Ok(())
    }
    /// Whether this is his, by its id there.
    pub fn his(&self, id: &str) -> bool { self.things.values().any(|t| t.id == id) || self.says.iter().any(|s| s.id == id) }
    /// Places of which others say that they are gone, and he that they are there.
    pub fn still(&self) -> impl Iterator<Item = &str> { self.things.iter().filter(|t| !t.1.out && t.1.body["to"]["was"] == "gone").filter_map(|t| t.0.strip_prefix("change/gone/")) }
    /// He stands at one: of those by others he may say now what he thinks.
    pub fn stood(&mut self, id: &str) {
        if self.things.values().any(|t| t.id == id) || self.been.last().is_some_and(|l| l == id) { return; }
        self.been.retain(|b| b != id);
        self.been.push(id.into());
        if self.been.len() > BEEN { self.been.remove(0); }
        self.changed = true;
    }
    /// It has brought him to something: whoever put it down hears that once.
    pub fn helped(&mut self, id: &str) {
        // A route by a friend may name something that nobody has published.
        if tag(&json!(id)).is_none() || self.things.values().any(|t| t.id == id) || self.helped.contains_key(id) { return; }
        self.helped.insert(id.into(), true);
        self.changed = true;
    }
    /// He shares no more what he walks: what was not told yet stays here. It may be told another time.
    pub fn unhelped(&mut self) {
        let had = self.helped.len();
        self.helped.retain(|_, due| !*due);
        self.changed |= self.helped.len() < had;
    }
    /// Which way he is led to this place, if one of the others': drawn once by how often each is to be taken, and then it stays. `dice`: 0 to 1.
    pub fn pick(&mut self, g: &Ground, dice: f64) -> Option<String> {
        let ok = |id: &str| !self.not.contains(&(g.place.clone(), id.into()));
        if let Some(p) = self.picks.get(&g.place) && ok(p) && (p.is_empty() || g.ways.iter().any(|w| w.id == *p)) { return Some(p.clone()).filter(|p| !p.is_empty()); }
        let ways: Vec<&Way> = g.ways.iter().filter(|w| ok(&w.id)).collect();
        // What no way takes is the arrow's.
        let straight = if ok("") { (1.0 - g.ways.iter().map(|w| w.share).sum::<f64>()).max(0.0) } else { 0.0 };
        let mut left = dice * (straight + ways.iter().map(|w| w.share).sum::<f64>());
        let mut got = String::new();
        for w in ways { if left < w.share { got = w.id.clone(); break; } left -= w.share; }
        self.picks.insert(g.place.clone(), got.clone());
        self.changed = true;
        Some(got).filter(|p| !p.is_empty())
    }
    fn may(&self, id: &str) -> Result<(), String> { if self.been.iter().any(|b| b == id) { Ok(()) } else { Err(format!("he has not been at {id}")) } }
    /// To one, or to a comment under `of`; under his own and under a place of the map he may do that too, wherever he stands.
    fn may_to(&self, id: &str, of: &str) -> Result<(), String> { if of.starts_with('@') { Ok(()) } else if of.is_empty() { self.may(id) } else if self.things.values().any(|t| t.id == of) { Ok(()) } else { self.may(of) } }
    pub fn judge(&mut self, id: &str, of: &str, up: Option<bool>) -> Result<(), String> {
        self.may_to(id, of)?;
        let v = self.voices.entry(id.into()).or_default();
        if v.up != up { (v.up, v.due, self.changed) = (up, true, true); }
        Ok(())
    }
    /// What is bad about it can be seen from anywhere.
    pub fn bad(&mut self, id: &str) -> Result<(), String> {
        tag(&json!(id)).ok_or("no such thing there")?;
        let v = self.voices.entry(id.into()).or_default();
        if !v.bad { (v.bad, v.bad_due, self.changed) = (true, true, true); }
        Ok(())
    }
    /// Whether he likes this map. Before there were hearts he may have called it useful, which is the same there.
    pub fn likes(&self, map: &str) -> bool { self.likes.get(map).map_or_else(|| self.useful(map), |l| l.up) }
    fn useful(&self, map: &str) -> bool { self.voices.get(map).is_some_and(|v| v.up == Some(true)) }
    /// Whether the numbers of this day have him in them.
    fn counted(&self, map: &str, day: u64) -> bool { self.likes.get(map).map_or_else(|| self.useful(map), |l| if day > l.since { l.up } else { l.before }) }
    /// How many like it, by the numbers of this day and by what he says now.
    pub fn liked(&self, map: &str, n: u64, day: u64) -> u64 { n.saturating_sub(self.counted(map, day) as u64) + self.likes(map) as u64 }
    /// `day`: of the numbers that lie here.
    pub fn like(&mut self, map: &str, up: bool, day: u64) -> Result<(), String> {
        if !TWO.contains(&map) && tag(&json!(map)).is_none() || self.his(map) { return Err("no such map of others".into()); }
        if self.likes(map) == up { return Ok(()); }
        let before = self.counted(map, day);
        self.likes.insert(map.into(), Like { up, before, since: u64::MAX, due: true });
        if let Some(v) = self.voices.get_mut(map) { (v.up, v.due) = (None, false); }
        self.quiet(map);
        self.later.remove(&About::Like(map.into(), up));
        self.changed = true;
        Ok(())
    }
    /// He has pressed for it, and it is here now: that counts once.
    pub fn fetched(&mut self, map: &str) {
        if self.his(map) || self.took.contains_key(map) { return; }
        self.took.insert(map.into(), true);
        self.changed = true;
    }
    /// Words under `of`, which lies `at` if it is a place of the map, and with it a picture if there is one: `photo` tells that from others. Its id.
    pub fn say(&mut self, me: &Me, of: &str, at: Value, words: &str, photo: &str, more: u8, asks: bool) -> Result<Option<String>, String> {
        let of = &under(&json!(of)).filter(|o| o.starts_with('@') == at.is_object()).ok_or("no such thing there")?;
        let words = plain(words, 80);
        let id = me.id(&["say", of, &words, photo]);
        if words.is_empty() && photo.is_empty() || self.says.iter().any(|s| s.id == id && !s.out) { return Ok(None); }
        self.says.retain(|s| s.id != id);
        self.says.push(Say { id: id.clone(), of: of.into(), at, words, photo: !photo.is_empty(), more: if photo.is_empty() { 0 } else { more }, asks, ..Say::default() });
        self.changed = true;
        Ok(Some(id))
    }
    /// He cannot find it.
    pub fn ask(&mut self, of: &str, at: Value) -> Result<(), String> {
        let of = under(&json!(of)).filter(|o| o.starts_with('@') == at.is_object()).ok_or("no such thing there")?;
        self.asks.insert(of, Ask { at, since: clock(), due: true, ..Ask::default() });
        self.changed = true;
        Ok(())
    }
    /// He has it, or does not look for it any more.
    pub fn found(&mut self, of: &str) {
        let Some(a) = self.asks.get_mut(of).filter(|a| !a.out) else { return };
        (a.out, a.due, self.changed) = (true, true, true);
        self.says.retain(|s| !(s.asks && s.of == of));
    }
    /// He has seen that somebody has answered.
    pub fn told(&mut self, of: &str) { if let Some(a) = self.asks.get_mut(of) { (a.told, self.changed) = (true, true); } }
    /// What others say now. `all`: whether everything that they say is here.
    pub fn answers(&mut self, kept: &Kept, all: bool) {
        let own: BTreeSet<&str> = self.says.iter().map(|s| s.id.as_str()).collect();
        for (of, a) in self.asks.iter_mut().filter(|a| !a.1.out) {
            if clock() > a.since + ASKED { (a.out, a.due, self.changed) = (true, true, true); continue; }
            let says = kept.says(of);
            let now: BTreeSet<&str> = says.iter().filter(|s| !s.asks && !own.contains(s.id.as_str())).map(|s| s.id.as_str()).collect();
            match &a.had {
                None if all => (a.had, self.changed) = (Some(now.into_iter().map(String::from).collect()), true),
                Some(had) => { let n = now.iter().filter(|s| !had.contains(**s)).count(); if n > a.answers { a.told = false; } if n != a.answers && (all || n > a.answers) { (a.answers, self.changed) = (n, true); } }
                None => {}
            }
        }
    }
    pub fn unsay(&mut self, id: &str) {
        let Some(s) = self.says.iter_mut().find(|s| s.id == id) else { return };
        s.out = true;
        self.changed = true;
    }

    /// What is to go there now. `whole`: a map of his in one file, or the picture of `mark/…` or `say/…`, made when it goes. `mine`: he wants to know how it stands.
    pub fn orders(&mut self, game: &str, mut whole: impl FnMut(&str) -> Option<Value>, mine: bool) -> Vec<(About, Value)> {
        let (mut all, mut size): (Vec<(About, Value)>, usize) = (vec![], 0);
        let (later, mut none) = (&self.later, vec![]);
        let mut add = |a: About, v: Value| { if later.contains(&a) { return true; } let n = v.to_string().len(); let fits = all.len() < AT_ONCE - 3 && (size + n <= SMALL || all.is_empty()); if fits { size += n; all.push((a, v)); } fits };
        let mut full = false;
        for (k, t) in self.things.iter().filter(|t| t.1.out) { full |= !add(About::Out(k.clone()), json!({ "do": "out", "id": t.id })); }
        for s in self.says.iter().filter(|s| s.out) { full |= !add(About::Unsay(s.id.clone()), json!({ "do": "out", "id": s.id })); }
        if self.shut { return all; }
        let free = self.barred.is_empty();
        for (id, v) in &self.voices {
            if v.due { full |= !add(About::Judge(id.clone(), v.up), json!({ "do": "judge", "id": id, "up": v.up })); }
            if v.bad_due { full |= !add(About::Bad(id.clone()), json!({ "do": "report", "id": id })); }
        }
        for id in self.helped.iter().filter(|h| *h.1).map(|h| h.0) { full |= !add(About::Led(id.clone()), json!({ "do": "led", "id": id })); }
        if !self.alone {
            for (m, l) in self.likes.iter().filter(|l| l.1.due) { full |= !add(About::Like(m.clone(), l.up), json!({ "do": "like", "game": game, "map": m, "up": l.up })); }
            for m in self.took.iter().filter(|t| *t.1).map(|t| t.0) { full |= !add(About::Took(m.clone()), json!({ "do": "took", "game": game, "map": m })); }
        }
        let on = |o: &mut Value, of: &str, at: &Value| match of.strip_prefix('@') { Some(p) => { if let (Some(o), Some(at)) = (o.as_object_mut(), at.as_object()) { o.extend(at.clone()); } (o["place"], o["game"]) = (json!(p), json!(game)); } None => o["of"] = json!(of) };
        for (of, a) in self.asks.iter().filter(|a| a.1.due) {
            let mut o = json!({ "do": "lost", "lost": !a.out });
            on(&mut o, of, &a.at);
            full |= !add(About::Lost(of.clone(), !a.out), o);
        }
        for s in self.says.iter().filter(|s| free && s.due()) {
            let mut o = json!({ "do": "say", "id": s.id, "words": s.words });
            on(&mut o, &s.of, &s.at);
            if s.asks { o["asks"] = json!(true); }
            if s.photo && let Some(p) = whole(&format!("say/{}", s.id)) {
                o["photo"] = p;
                let more: Vec<Value> = (1..=s.more).filter_map(|i| whole(&format!("say/{}+{i}", s.id))).collect();
                if !more.is_empty() { o["more"] = json!(more); }
            }
            full |= !add(About::Say(s.id.clone()), o);
        }
        let mut due: Vec<(&String, &mut Thing)> = self.things.iter_mut().filter(|(k, t)| free && t.due() && !later.contains(&About::Put(k.to_string(), t.want.clone()))).collect();
        // What is small first: a map goes alone.
        due.sort_by_key(|d| d.0.starts_with("map/"));
        for (k, t) in due {
            if full { break; }
            let mut o = match k.strip_prefix("map/") { Some(local) => match whole(local) { Some(m) => { if t.bare != (m["bare"] == true) { (t.bare, self.changed) = (!t.bare, true); } json!({ "do": "map", "map": m }) } None => { none.push(About::Put(k.clone(), t.want.clone())); continue } }, None => t.body.clone() };
            // Not again if it lies there.
            if o["photo"] == true && t.photo != "lit" { o["photo"] = if t.photo.is_empty() { whole(k).unwrap_or_default() } else { Value::Null }; }
            if o["photo"].is_null() { o.as_object_mut().map(|o| o.remove("photo")); }
            (o["id"], o["game"]) = (json!(t.id), json!(game));
            // What is larger is never taken, however often it is sent.
            let (bytes, stops) = self.most;
            if bytes > 0 && o.to_string().len() > bytes || stops > 0 && o["stops"].as_array().is_some_and(|s| s.len() > stops) { (t.refused, t.why, self.changed) = (t.want.clone(), "large".into(), true); continue; }
            if !add(About::Put(k.clone(), t.want.clone()), o) { break; }
            if !t.tried { (t.tried, self.changed) = (true, true); }
        }
        self.later.extend(none);
        if mine || !all.is_empty() && self.things.values().any(|t| t.tried) { all.push((About::Mine, json!({ "do": "mine" }))); }
        all
    }
    /// Whether something is to go there now: nothing that there was no place for a moment ago.
    pub fn waits(&self) -> bool {
        let (free, new) = (self.barred.is_empty(), |a: About| !self.later.contains(&a));
        if self.things.iter().any(|(k, t)| t.out && new(About::Out(k.clone()))) || self.says.iter().any(|s| s.out && new(About::Unsay(s.id.clone()))) { return true; }
        !self.shut && (self.voices.iter().any(|(id, v)| v.due && new(About::Judge(id.clone(), v.up)) || v.bad_due && new(About::Bad(id.clone())))
            || self.helped.iter().any(|(id, due)| *due && new(About::Led(id.clone()))) || self.asks.iter().any(|(of, a)| a.due && new(About::Lost(of.clone(), !a.out)))
            || !self.alone && (self.likes.iter().any(|(m, l)| l.due && new(About::Like(m.clone(), l.up))) || self.took.iter().any(|(m, due)| *due && new(About::Took(m.clone()))))
            || free && (self.says.iter().any(|s| s.due() && new(About::Say(s.id.clone()))) || self.things.iter().any(|(k, t)| t.due() && new(About::Put(k.clone(), t.want.clone())))))
    }
    /// What there was no place for may go once more.
    pub fn again(&mut self) { self.later.clear(); }
    pub fn led(&self) -> u64 { self.things.values().map(|t| t.led).sum() }
    /// Whether something of his lies there, of which he may hear how it stands.
    pub fn there(&self) -> bool { self.things.values().any(|t| !t.sent.is_empty()) || self.says.iter().any(|s| s.sent) }

    /// What the service said to one order.
    pub fn heard(&mut self, about: &About, said: &Value) -> Came {
        let (ok, why) = (said["ok"] == 1, said["why"].as_str().unwrap_or("said").to_string());
        if !ok && why == "off" { self.shut = true; }
        if !ok && goes_by(&why) { self.later.insert(about.clone()); return Came::Later; }
        if !ok && bars(&why) { self.barred = why; return Came::Barred; }
        self.changed = true;
        let state = said["state"].as_str().unwrap_or("lit").to_string();
        match about {
            About::Out(k) => {
                let Some(t) = self.things.get_mut(k) else { return Came::Done };
                // One that he has published again in the meantime goes there anew, and its picture with it.
                if t.out { self.things.remove(k); } else { (t.sent, t.tried, t.state, t.photo) = (String::new(), false, String::new(), String::new()); }
                self.room();
            }
            About::Put(k, want) => if let Some(t) = self.things.get_mut(k) {
                if ok { (t.sent, t.state, t.code) = (want.clone(), state, word(&said["code"])); if t.body["photo"] != true { t.photo.clear(); } else if t.photo.is_empty() { t.photo = "lit".into(); } t.why.clear(); t.refused.clear(); }
                // Then without it.
                else if why == "picture" && t.photo.is_empty() && t.body["photo"] == true { t.photo = "no".into(); return Came::Later; } else { (t.refused, t.why) = (want.clone(), why); return Came::Never; }
            },
            About::Led(id) => { self.helped.insert(id.clone(), false); }
            About::Judge(id, up) => { if let Some(v) = self.voices.get_mut(id) && v.up == *up { v.due = false; if !ok { v.up = None; } } self.quiet(id); }
            About::Bad(id) => { if let Some(v) = self.voices.get_mut(id) { v.bad_due = false; } self.quiet(id); }
            About::Lost(of, on) => if let Some(a) = self.asks.get_mut(of) && a.out != *on { if *on && ok { a.due = false; } else { self.asks.remove(of); } },
            About::Say(id) => if let Some(s) = self.says.iter_mut().find(|s| s.id == *id) { if ok { (s.sent, s.state) = (true, state); } else { s.why = why; return Came::Never; } },
            About::Unsay(id) => self.says.retain(|s| s.id != *id),
            About::Like(m, up) => if let Some(l) = self.likes.get_mut(m) && l.up == *up {
                // The numbers of `day` were made before it came there.
                (l.due, l.since) = (false, said["day"].as_u64().unwrap_or(0));
                if !ok || !l.up && !l.before { self.likes.remove(m); }
            },
            About::Took(m) => { self.took.insert(m.clone(), false); }
            About::Mine | About::Forget => {}
        }
        if ok { Came::Done } else { Came::Never }
    }
    /// Voices for what is gone, and those that he has taken back, need no place. What he has reported stays away here, whatever the service says to that.
    fn quiet(&mut self, id: &str) { if self.voices.get(id).is_some_and(|v| v.up.is_none() && !v.due && !v.bad) { self.voices.remove(id); } }
    /// One place is free: what there was none for may go.
    fn room(&mut self) { for t in self.things.values_mut().filter(|t| t.why == "full") { t.refused.clear(); t.why.clear(); } }
    /// How his things stand there. What is not there any more he has taken away from another device.
    pub fn stands(&mut self, all: &[Value]) {
        let of: BTreeMap<&str, &Value> = all.iter().filter_map(|v| Some((v["id"].as_str()?, v))).collect();
        let n = |v: &Value, k: &str| v[k].as_u64().unwrap_or(0);
        self.things.retain(|_, t| t.sent.is_empty() || of.contains_key(t.id.as_str()));
        for t in self.things.values_mut().filter(|t| !t.sent.is_empty()) {
            let Some(v) = of.get(t.id.as_str()) else { continue };
            (t.state, t.code, t.up, t.led) = (word(&v["state"]), word(&v["code"]), n(v, "up"), n(v, "led"));
        }
        for s in self.says.iter_mut().filter(|s| s.sent) { s.state = of.get(s.id.as_str()).map_or("out", |v| v["state"].as_str().unwrap_or("out")).into(); }
        // What he said to something that is gone is gone with it.
        self.says.retain(|s| !s.sent || s.state != "out");
        self.changed = true;
    }
}
impl Me {
    /// What concerns him and no game. Whoever wants to be forgotten says nothing else before that.
    pub fn orders(&self) -> Vec<(About, Value)> { if self.forget { vec![(About::Forget, json!({ "do": "forget" }))] } else { vec![] } }
    pub fn heard(&self, said: &Value) -> Came {
        let why = said["why"].as_str().unwrap_or("said");
        if said["ok"] == 1 { Came::Done } else if goes_by(why) { Came::Later } else { Came::Never }
    }
}

// ---- what lies there for everybody

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block { chart: String, grid: u32, at: [f64; 3], file: String }
/// The list that says what belongs together, as it was sealed.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Index { /// Grows with every list; until when it is good, in Unix seconds; seconds until it is worth asking again; what the game's own index is called.
    pub number: u64, until: u64, pub every: u64, file: String, /// How many of his marks may lie there.
    pub each: u64, /// How large a map may be there, in bytes, and how many places a route may have; 0: that is not said.
    pub most: (usize, usize), /// Whether ways walked are taken for this game.
    pub walks: bool, /// And whether examples of the times in which somebody was lost are.
    pub lost: bool, /// Of which squares it has enough of them.
    full: String, marks: Vec<Block>, ground: Vec<Block>, /// What is said under places of the map.
    says: Vec<Block>, /// The changes of places that hold, and what of all of it belongs to our map without a network: once a day it is another.
    changed: String, edition: String, routes: String, maps: String, /// How many each way has led.
    led: String, /// How many like the two maps of `TWO` and how many have fetched them, and the day of these numbers and of those of all other maps.
    liked: BTreeMap<String, u64>, taken: BTreeMap<String, u64>, pub day: u64 }
/// One way that others have walked, whole; `share`: to so many of all it is shown.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Way { pub id: String, pub share: f64, pub chart: String, pub grid: u32, /// Second/10, x, y and height.
    pub spots: Vec<(f64, f64, f64, Option<f64>)> }
/// What is known of one place: where one stands to take it, and the ways there. One that no map has: of which kind it is, where, and whether
/// that is `sure` by what has become of it.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground { pub place: String, pub chart: String, pub grid: u32, pub kind: String, pub sure: bool, pub at: Vec<f64>, pub stand: Vec<f64>, pub ways: Vec<Way> }
impl Ground {
    /// As a place of the map, if it is one that no map has.
    pub fn find(&self) -> Option<Value> {
        let (true, [x, y, z @ ..]) = (self.place.starts_with("b.") && !self.kind.is_empty(), &self.at[..]) else { return None };
        let mut v = json!({ "kind": self.kind, "chart": self.chart, "x": x, "y": y, "within": crate::maps::SAME });
        if let Some(z) = z.first() { v["z"] = json!(z); }
        if !self.sure { v["maybe"] = json!(true); }
        Some(v)
    }
    pub fn stands(&self) -> Option<Value> { (!self.place.starts_with("b.") && self.stand.len() > 1).then(|| std::iter::once(json!(self.chart)).chain(self.stand.iter().map(|n| json!(n))).collect()) }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said { pub id: String, /// The same on all that one player has put down for this game.
    pub who: String, pub words: String, pub up: u64, pub by: String, pub photo: String, /// Its other pictures, two at most.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub more: Vec<String>, /// Not an answer: he asks where it is.
    pub asks: bool }
/// A mark that somebody has put on our map: a sign, or a place of one of the game's kinds.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark { pub id: String, pub who: String, pub chart: String, pub grid: u32, pub x: f64, pub y: f64, pub z: Option<f64>, pub kind: String, /// Enough others say so.
    pub sure: bool, /// So many cannot find it.
    pub lost: u64, pub words: String, pub spoils: bool, pub up: u64, /// To so many it was of no use.
    pub down: u64, /// So many people say the same here, if more than one does.
    pub more: u64, /// The name of its picture.
    pub photo: String, pub by: String, pub says: Vec<Said> }
impl Mark {
    /// Which sign it is; nothing for all else.
    pub fn sign(&self) -> &str { signs::of(&self.kind).map_or("", |s| s.name) }
    /// As a place of the map: only what is no sign.
    pub fn find(&self) -> Option<Value> {
        if self.kind.starts_with(signs::KIND) { return None; }
        let mut v = json!({ "kind": self.kind, "chart": self.chart, "x": self.x, "y": self.y });
        if let Some(z) = self.z { v["z"] = json!(z); }
        if !self.words.is_empty() && !self.spoils { v["tip"] = json!(self.words); }
        if !self.sure { v["maybe"] = json!(true); }
        Some(v)
    }
    /// What it says over the game, with how many say it. One that spoils something says nothing there.
    pub fn said(&self) -> String { if self.spoils || self.words.is_empty() { String::new() } else if self.more > 1 { format!("{} ×{}", self.words, self.more) } else { self.words.clone() } }
    /// How much less it is worth than one of which nobody has said anything: 0 to 1.
    pub fn weak(&self) -> f64 { self.down.saturating_sub(self.up + self.more).min(5) as f64 / 5.0 }
}
/// What is said under a place of the map, and how many cannot find it.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Under { pub place: String, pub lost: u64, pub says: Vec<Said> }
/// What holds of a place because enough players have said it: it lies `at` another spot, is of another kind, or is not there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change { pub place: String, pub at: Option<(String, u32, f64, f64, Option<f64>)>, pub kind: Option<String>, pub gone: bool }
/// What belongs to our map also without a network.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edition { number: u64, marks: Vec<Mark>, says: Vec<Under>, changed: Vec<Change>, finds: Vec<Ground> }
/// A route or a map that somebody has published.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer { pub id: String, pub who: String, pub name: String, pub by: String, pub code: String, pub up: u64, /// Of a map: how many like it and how many have fetched it, as of the day that the index says.
    pub liked: u64, pub taken: u64, pub number: u64, pub size: u64, /// Where a route begins; a map says of each of its places where that is.
    pub chart: String, pub grid: u32, pub x: f64, pub y: f64, /// A route, for a small picture of it: its places, a third number where one jumps to it.
    pub line: Vec<Vec<f64>>, pub r#loop: bool, /// A map whose pictures of the ground did not go along.
    pub bare: bool, pub file: String, pub says: Vec<Said> }

/// What of the others is not there for him, by its id, or by who has put it down.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Unseen { ids: BTreeSet<String>, who: BTreeSet<String> }
impl Unseen {
    fn has(&self, id: &str, who: &str) -> bool { self.ids.contains(id) || self.who.contains(who) }
    /// What is left of what is said under something, and how many still look for it; nothing if that is all of it.
    fn left(&self, says: &[Said], lost: u64) -> Option<(Vec<Said>, u64)> {
        if !says.iter().any(|s| self.has(&s.id, &s.who)) { return None; }
        let ask: BTreeSet<&str> = says.iter().filter(|s| s.asks && self.who.contains(&s.who)).map(|s| s.who.as_str()).collect();
        Some((says.iter().filter(|s| !self.has(&s.id, &s.who)).cloned().collect(), lost.saturating_sub(ask.len() as u64)))
    }
    fn mark<'a>(&self, m: &'a Mark) -> Option<Cow<'a, Mark>> {
        if self.has(&m.id, &m.who) { return None; }
        Some(self.left(&m.says, m.lost).map_or(Cow::Borrowed(m), |(says, lost)| Cow::Owned(Mark { says, lost, ..m.clone() })))
    }
    fn under<'a>(&self, u: &'a Under) -> Option<Cow<'a, Under>> {
        let Some((says, lost)) = self.left(&u.says, u.lost) else { return Some(Cow::Borrowed(u)) };
        (!says.is_empty() || lost > 0).then(|| Cow::Owned(Under { place: u.place.clone(), says, lost }))
    }
    fn offer<'a>(&self, o: &'a Offer) -> Option<Cow<'a, Offer>> {
        if self.has(&o.id, &o.who) { return None; }
        Some(self.left(&o.says, 0).map_or(Cow::Borrowed(o), |(says, _)| Cow::Owned(Offer { says, ..o.clone() })))
    }
}

/// What of it lies here, for one game; also for the days without a network.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept { pub index: Option<Index>, marks: BTreeMap<String, (String, Vec<Mark>)>, says: BTreeMap<String, (String, Vec<Under>)>, changed: (String, Vec<Change>), edition: (String, Edition), /// Our map is in use, and he wants to see on it what others do now.
    #[serde(skip)] pub ours: bool, #[serde(skip)] pub live: bool, /// Lies here with all else, so that it is there at once when he wants it again.
    #[serde(skip)] pub unseen: Unseen, ground: BTreeMap<String, (String, Vec<Ground>)>, routes: (String, Vec<Offer>), maps: (String, Vec<Offer>), led: (String, BTreeMap<String, u64>), /// Ways of his lie there, so he wants to know how many they have led.
    #[serde(skip)] pub walked: bool, /// The squares that the service has enough examples of, and whether he gives any.
    full: (String, BTreeSet<String>), #[serde(skip)] pub improve: bool }

/// What the page shows of it.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Looks { #[default] Nothing, Marks, Routes, Maps }

/// One line without anything that turns or hides it, and short.
pub fn plain(t: &str, most: usize) -> String {
    let t: String = t.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !matches!(*c as u32, 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0xfeff | 0xe0000..=0xe007f)).collect();
    t.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(most).collect()
}
fn word(v: &Value) -> String { v.as_str().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).take(20).collect() }
fn tag(v: &Value) -> Option<String> { v.as_str().filter(|t| (16..=32).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).map(String::from) }
/// What something is said under: a thing there, or `@` and a place of the map.
fn under(v: &Value) -> Option<String> { match v.as_str()?.strip_prefix('@') { Some(p) => chart(&json!(p)).map(|p| format!("@{p}")), None => tag(v) } }
fn file(v: &Value) -> Option<String> { named(v, ".json") }
fn named(v: &Value, end: &str) -> Option<String> { v.as_str().filter(|t| t.strip_suffix(end).is_some_and(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))).map(String::from) }
fn number(v: &Value) -> Option<f64> { v.as_f64().filter(|n| n.abs() < 1e7) }
fn chart(v: &Value) -> Option<String> { v.as_str().filter(|t| !t.is_empty() && t.len() <= 200 && !t.chars().any(char::is_control)).map(String::from) }
fn text(v: &Value, most: usize) -> String { plain(v.as_str().unwrap_or(""), most) }
fn says(v: &Value) -> Vec<Said> { v["says"].as_array().into_iter().flatten().take(50).filter_map(|s| Some(Said { id: tag(&s["id"])?, who: tag(&s["who"]).unwrap_or_default(), photo: named(&s["photo"], ".jpg").unwrap_or_default(), more: s["more"].as_array().into_iter().flatten().filter_map(|n| named(n, ".jpg")).take(crate::maps::MORE).collect(), words: Some(text(&s["words"], 80)).filter(|w| !w.is_empty() || !s["photo"].is_null())?, asks: s["asks"] == 1 || s["asks"] == true, up: s["up"].as_u64().unwrap_or(0), by: text(&s["by"], 20) })).collect() }
fn list(b: &[u8]) -> Result<Vec<Value>, String> { serde_json::from_slice(b).map_err(|e| e.to_string()) }

/// The sealed list. One with a smaller number than the one that is here is an old one that somebody hands out again, and one whose time is over
/// may be: nobody can be kept for ever at what has been taken back since, or in a game that has been switched off.
fn opened(b: &[u8], key: &crate::seal::Public, had: u64) -> Result<(Value, u64, u64), String> {
    let v: Value = serde_json::from_slice(crate::seal::opened(b, key)?).map_err(|e| e.to_string())?;
    if v["form"] != 3 { return Err("of a form that is not known here".into()); }
    let number = v["number"].as_u64().ok_or("no number")?;
    if number < had { return Err(format!("an old list, {number} after {had}")); }
    let until = v["until"].as_u64().ok_or("no end")?;
    if until < clock() { return Err(format!("the list {number} is too old, or the clock of this PC is wrong")); }
    Ok((v, number, until))
}
fn sealed(b: &[u8], key: &crate::seal::Public, game: &str, had: u64) -> Result<Index, String> {
    let (v, number, until) = opened(b, key, had)?;
    Ok(Index { number, until, every: v["ask_every"].as_u64().unwrap_or(0).clamp(10, 7200), file: file(&v["games"][game]).unwrap_or_default(), edition: file(&v["editions"][game]).unwrap_or_default(), ..Index::default() })
}
/// In Unix seconds.
pub fn clock() -> u64 { crate::journal::now_ms() / 1000 }
fn index(b: &[u8], of: Index) -> Result<Index, String> {
    let v: Value = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    let blocks = |k: &str| -> Vec<Block> { v[k].as_array().into_iter().flatten().take(BLOCKS).filter_map(|b| Some(Block { chart: chart(&b["chart"])?, grid: grid(&b["grid"])?, at: [number(&b["at"][0])?, number(&b["at"][1])?, number(&b["at"][2]).filter(|h| *h > 0.0)?], file: file(&b["file"])? })).collect() };
    let n = |k: &str| v["numbers"][k].as_u64().unwrap_or(0) as usize;
    let of_maps = |k: &str| TWO.into_iter().filter_map(|m| Some((m.to_string(), v[k][m].as_u64()?))).collect();
    Ok(Index { liked: of_maps("liked"), taken: of_maps("taken"), day: v["counted"].as_u64().unwrap_or(0), each: v["numbers"]["marks_each"].as_u64().unwrap_or(0), most: (n("map_kb").saturating_mul(1024), n("stops")), walks: v["walks"] == 1, lost: v["lost"] == 1, full: file(&v["full"]).unwrap_or_default(), marks: blocks("marks"), ground: blocks("ground"), says: blocks("says"), changed: file(&v["changed"]).unwrap_or_default(), routes: file(&v["routes"]).unwrap_or_default(), maps: file(&v["maps"]).unwrap_or_default(), led: file(&v["led"]).unwrap_or_default(), ..of })
}
fn grid(v: &Value) -> Option<u32> { v.as_u64().filter(|g| (1..=1_000_000).contains(g)).map(|g| g as u32) }
/// Where one of these lies: a file about one square says it once.
fn sheet(v: &Value, on: Option<&Block>) -> Option<(String, u32)> { match on { Some(b) => Some((b.chart.clone(), b.grid)), None => Some((chart(&v["chart"])?, grid(&v["grid"])?)) } }
fn ground(l: &[Value], on: Option<&Block>) -> Vec<Ground> {
    let way = |w: &Value, on: &(String, u32)| -> Option<Way> {
        let id = w["id"].as_str().filter(|i| i.len() <= 80 && i.split(['+', '-']).all(|t| tag(&json!(t)).is_some()))?;
        let spots: Vec<_> = w["spots"].as_array()?.iter().take(2000).filter_map(|s| Some((number(&s[0])?, number(&s[1])?, number(&s[2])?, number(&s[3])))).collect();
        (spots.len() > 1).then_some(Way { id: id.into(), share: w["share"].as_f64().filter(|s| (0.0..=1.0).contains(s))?, chart: chart(&w["chart"]).unwrap_or_else(|| on.0.clone()), grid: grid(&w["grid"]).unwrap_or(on.1), spots })
    };
    // One number that is none leaves the others without meaning.
    let spot = |v: &Value| -> Vec<f64> { v.as_array().filter(|l| (2..=3).contains(&l.len())).and_then(|l| l.iter().map(number).collect()).unwrap_or_default() };
    l.iter().filter_map(|g| { let at = sheet(g, on)?; Some(Ground { place: chart(&g["place"])?, chart: at.0.clone(), grid: at.1, kind: chart(&g["kind"]).unwrap_or_default(), sure: g["sure"] == 1, at: spot(&g["at"]), stand: spot(&g["stand"]), ways: g["ways"].as_array().into_iter().flatten().take(20).filter_map(|w| way(w, &at)).collect() }) }).collect()
}
/// So many have to say that a place is there before it is one like all others; what is in an edition is.
const SURE: u64 = 3;
fn marks(l: &[Value], on: Option<&Block>) -> Vec<Mark> {
    let n = |v: &Value, k: &str| v[k].as_u64().unwrap_or(0);
    l.iter().filter_map(|v| {
        let ((chart_, grid), up, more) = (sheet(v, on)?, n(v, "up"), n(v, "more"));
        let kind = chart(&v["kind"]).filter(|k| !k.starts_with(signs::KIND) || signs::of(k).is_some())?;
        Some(Mark { id: tag(&v["id"])?, who: tag(&v["who"]).unwrap_or_default(), chart: chart_, grid, x: number(&v["x"])?, y: number(&v["y"])?, z: number(&v["z"]), kind, sure: on.is_none() || up + more >= SURE, lost: n(v, "lost"), words: text(&v["words"], 80), spoils: v["spoils"] == 1, up, down: n(v, "down"), more, photo: named(&v["photo"], ".jpg").unwrap_or_default(), by: text(&v["by"], 20), says: says(v) })
    }).collect()
}
fn unders(l: &[Value]) -> Vec<Under> { l.iter().filter_map(|v| Some(Under { place: chart(&v["place"])?, lost: v["lost"].as_u64().unwrap_or(0), says: says(v) })).collect() }
fn changes(l: &[Value]) -> Vec<Change> {
    l.iter().filter_map(|v| { let a = &v["at"]; Some(Change { place: chart(&v["place"])?, at: (|| Some((chart(&a["chart"])?, grid(&a["grid"])?, number(&a["x"])?, number(&a["y"])?, number(&a["z"]))))(), kind: chart(&v["kind"]), gone: v["gone"] == 1 }) }).collect()
}
/// It was opened by its own seal already: it stays good for as long as there is no newer one.
fn edition(b: &[u8]) -> Result<Edition, String> {
    let v: Value = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    if v["form"] != 1 { return Err("an edition of a form that is not known here".into()); }
    let l = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut finds = l("finds");
    for f in &mut finds { f["at"] = [&f["x"], &f["y"], &f["z"]].into_iter().filter(|n| n.is_number()).cloned().collect(); f["sure"] = json!(1); }
    Ok(Edition { number: v["number"].as_u64().ok_or("no number")?, marks: marks(&l("marks"), None), says: unders(&l("says")), changed: changes(&l("changed")), finds: ground(&finds, None) })
}
fn counts(b: &[u8]) -> Result<BTreeMap<String, u64>, String> {
    let v: BTreeMap<String, Value> = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    Ok(v.into_iter().filter_map(|(k, n)| Some((tag(&json!(k))?, n.as_u64()?))).collect())
}
fn offers(b: &[u8]) -> Result<Vec<Offer>, String> {
    let n = |v: &Value, k: &str| v[k].as_u64().unwrap_or(0);
    Ok(list(b)?.iter().filter_map(|v| Some(Offer { id: tag(&v["id"])?, who: tag(&v["who"]).unwrap_or_default(), name: text(&v["name"], 40), by: text(&v["by"], 20), up: n(v, "up"), liked: n(v, "liked"), taken: n(v, "taken"), code: word(&v["code"]), number: n(v, "number"), size: n(v, "size"), bare: n(v, "bare") == 1, chart: chart(&v["chart"]).unwrap_or_default(), grid: grid(&v["grid"]).unwrap_or(0), x: number(&v["x"]).unwrap_or(0.0), y: number(&v["y"]).unwrap_or(0.0), line: v["line"].as_array().into_iter().flatten().take(200).filter_map(|p| p.as_array().filter(|p| (2..=3).contains(&p.len()))?.iter().map(number).collect()).collect(), r#loop: v["loop"] == 1, file: file(&v["file"])?, says: says(v) })).collect())
}

impl Offer {
    /// On the grids that `onto` knows. None: nobody knows where it lies here.
    pub fn here(&self, onto: impl Fn(&str, u32) -> Option<[f64; 4]>) -> Option<Offer> {
        let mut o = self.clone();
        if o.chart.is_empty() { return Some(o); }
        let [a, b, c, d] = onto(&o.chart, o.grid)?;
        (o.x, o.y) = (o.x * a + b, o.y * c + d);
        for p in &mut o.line { if let [x, y, ..] = &mut p[..] { (*x, *y) = (*x * a + b, *y * c + d); } }
        Some(o)
    }
}
impl Block {
    fn key(&self) -> String { format!("{}@{} {} {} {}", self.chart, self.grid, self.at[0], self.at[1], self.at[2]) }
    fn has(&self, on: &str, grid: u32, x: f64, y: f64) -> bool { self.chart == on && self.grid == grid && (self.at[0] - x).abs() <= self.at[2] && (self.at[1] - y).abs() <= self.at[2] }
    fn near(&self, on: &str, x: f64, y: f64) -> bool { self.chart == on && (self.at[0] - x).abs() <= self.at[2] + AROUND && (self.at[1] - y).abs() <= self.at[2] + AROUND }
}
/// Where he is, if that is known.
pub type Here = Option<(String, f64, f64)>;
impl Index {
    /// How many like one of the two maps, and how many have fetched it.
    pub fn of_map(&self, map: &str) -> (u64, u64) { let n = |l: &BTreeMap<String, u64>| l.get(map).copied().unwrap_or(0); (n(&self.liked), n(&self.taken)) }
    /// Whether anything is taken and shown there for this game; if not, it was closed.
    pub fn open(&self) -> bool { !self.file.is_empty() }
    /// The files that are needed now: those about where he is, and what the page shows.
    fn needs(&self, here: &Here, looks: Looks) -> Vec<&str> {
        let at = |b: &&Block| here.as_ref().is_some_and(|h| b.near(&h.0, h.1, h.2));
        let mut all: Vec<&str> = self.ground.iter().filter(at).map(|b| b.file.as_str()).collect();
        all.extend(self.marks.iter().chain(&self.says).filter(|b| looks == Looks::Marks || here.as_ref().is_some_and(|h| b.near(&h.0, h.1, h.2))).map(|b| b.file.as_str()));
        match looks { Looks::Routes => all.push(&self.routes), Looks::Maps => all.push(&self.maps), _ => {} }
        all.retain(|f| !f.is_empty());
        all
    }
}
impl Kept {
    fn has(&self) -> BTreeSet<String> { self.marks.values().map(|l| l.0.clone()).chain(self.ground.values().map(|l| l.0.clone())).chain([self.routes.0.clone(), self.maps.0.clone(), self.led.0.clone(), self.full.0.clone(), self.changed.0.clone(), self.edition.0.clone()].into_iter().chain(self.says.values().map(|l| l.0.clone()))).collect() }
    fn needs<'a>(&self, i: &'a Index, here: &Here, looks: Looks) -> Vec<&'a str> {
        let nowhere = None;
        let mut all = i.needs(if self.ours && self.live { here } else { &nowhere }, if looks == Looks::Marks && !(self.ours && self.live) { Looks::Nothing } else { looks });
        if self.ours { all.extend([&i.edition].into_iter().chain(Some(&i.changed).filter(|_| self.live)).filter(|f| !f.is_empty()).map(String::as_str)); }
        if self.walked && !i.led.is_empty() { all.push(&i.led); } if self.improve && !i.full.is_empty() { all.push(&i.full); }
        all
    }
    /// Without the network for so long that it is not good any more: only which list it was is still known, how many liked the two maps, and the edition. Whether that was so just now.
    pub fn lapse(&mut self, now: u64) -> bool {
        let Some(i) = self.index.as_mut().filter(|i| i.until < now && !i.file.is_empty()) else { return false };
        let i = Index { number: i.number, every: i.every, liked: std::mem::take(&mut i.liked), taken: std::mem::take(&mut i.taken), day: i.day, ..Index::default() };
        *self = Kept { index: Some(i), edition: std::mem::take(&mut self.edition), ours: self.ours, live: self.live, unseen: std::mem::take(&mut self.unseen), ..Kept::default() };
        true
    }
    /// Whether something is needed that is not here.
    pub fn lacks(&self, here: &Here, looks: Looks) -> bool {
        let Some(i) = &self.index else { return false };
        let need = self.needs(i, here, looks);
        !need.is_empty() && { let has = self.has(); need.iter().any(|f| !has.contains(*f)) }
    }
    /// What has come takes the place of what was there; where nothing has come the old stays. Says what of it was no good.
    pub fn take(&mut self, new: Read) -> Vec<String> {
        let mut bad = vec![];
        if let Some(i) = new.index {
            let there: BTreeSet<String> = i.marks.iter().map(Block::key).collect();
            self.marks.retain(|k, _| there.contains(k));
            let there: BTreeSet<String> = i.ground.iter().map(Block::key).collect();
            self.ground.retain(|k, _| there.contains(k));
            let there: BTreeSet<String> = i.says.iter().map(Block::key).collect();
            self.says.retain(|k, _| there.contains(k));
            if i.routes.is_empty() { self.routes = Default::default(); }
            if i.maps.is_empty() { self.maps = Default::default(); }
            if i.led.is_empty() { self.led = Default::default(); }
            if i.changed.is_empty() { self.changed = Default::default(); }
            if i.full.is_empty() { self.full = Default::default(); }
            self.index = Some(i);
        }
        let Some(i) = &self.index else { return bad };
        for (f, b) in new.files {
            let r = if f == i.routes { offers(&b).map(|l| self.routes = (f, l)) } else if f == i.maps { offers(&b).map(|l| self.maps = (f, l)) } else if f == i.led { counts(&b).map(|l| self.led = (f, l)) } else if f == i.full { serde_json::from_slice(&b).map_err(|e| e.to_string()).map(|l| self.full = (f, l)) }
                else if f == i.changed { list(&b).map(|l| self.changed = (f, changes(&l))) }
                // An older one that somebody hands out again is not asked for a second time.
                else if f == i.edition { edition(&b).map(|e| { self.edition.0 = f; if e.number >= self.edition.1.number { self.edition.1 = e; } }) }
                else if let Some(k) = i.says.iter().find(|k| k.file == f) { list(&b).map(|l| { self.says.insert(k.key(), (f, unders(&l))); }) }
                else if let Some(k) = i.marks.iter().find(|k| k.file == f) { list(&b).map(|l| { self.marks.insert(k.key(), (f, marks(&l, Some(k)))); }) }
                else if let Some(k) = i.ground.iter().find(|k| k.file == f) { list(&b).map(|l| { self.ground.insert(k.key(), (f, ground(&l, Some(k)))); }) } else { Ok(()) };
            if let Err(e) = r { bad.push(e); }
        }
        bad
    }
    /// We have closed the game: until it is open again nothing of the others is shown, also not what is in the edition. A list that is only too old says nothing of that.
    fn closed(&self) -> bool { self.index.as_ref().is_some_and(|i| !i.open() && i.until > 0) }
    /// Whether anything of the others is to be seen on the map in use.
    fn shown(&self) -> bool { self.ours && !self.closed() }
    /// Whether he is to see what is there now, and that is known.
    fn now(&self) -> Option<&Index> { self.index.as_ref().filter(|i| self.live && i.open()) }
    /// Of the edition nothing is shown of which the list of now says that it is not there any more; what of that has not come yet is not known.
    fn stays(&self, blocks: impl Fn(&Index) -> &Vec<Block>, has: impl Fn(&str) -> bool, chart: &str, grid: u32, x: f64, y: f64) -> bool {
        self.now().is_none_or(|i| blocks(i).iter().any(|b| b.has(chart, grid, x, y) && !has(&b.key())))
    }
    /// All marks that he sees: what is there now, unless he wants none of that, and those of the edition.
    pub fn marks(&self) -> impl Iterator<Item = Cow<'_, Mark>> { self.all_marks().filter_map(move |m| self.unseen.mark(m)) }
    /// Also those that he does not want to see.
    pub fn all_marks(&self) -> impl Iterator<Item = &Mark> {
        let now = || self.marks.values().filter(|_| self.live).flat_map(|l| &l.1);
        let has: BTreeSet<&str> = now().map(|m| m.id.as_str()).collect();
        now().chain(self.edition.1.marks.iter().filter(move |m| !has.contains(m.id.as_str()) && self.stays(|i| &i.marks, |k| self.marks.contains_key(k), &m.chart, m.grid, m.x, m.y))).filter(move |_| self.shown())
    }
    /// What is said under places of the map.
    pub fn unders(&self) -> impl Iterator<Item = Cow<'_, Under>> { self.all_unders().filter_map(move |u| self.unseen.under(u)) }
    fn all_unders(&self) -> impl Iterator<Item = &Under> {
        let now = || self.says.values().filter(|_| self.live).flat_map(|l| &l.1);
        let has: BTreeSet<&str> = now().map(|u| u.place.as_str()).collect();
        let all = self.now().is_some_and(|i| i.says.iter().all(|b| self.says.contains_key(&b.key())));
        now().chain(self.edition.1.says.iter().filter(move |u| !all && !has.contains(u.place.as_str()))).filter(move |_| self.shown())
    }
    /// What is said under this: an id there, or `@` and a place of the map.
    pub fn says(&self, of: &str) -> Vec<Said> { match of.strip_prefix('@') { Some(p) => self.unders().find(|u| u.place == p).map(|u| u.into_owned().says), None => self.marks().find(|m| m.id == of).map(|m| m.into_owned().says) }.unwrap_or_default() }
    /// Whether something lies here by this player that `is` true of, by its id.
    pub fn any_by(&self, who: &str, is: impl Fn(&str) -> bool) -> bool {
        let says = |l: &[Said]| l.iter().any(|s| s.who == who && is(&s.id));
        self.marks.values().flat_map(|l| &l.1).chain(&self.edition.1.marks).any(|m| m.who == who && is(&m.id) || says(&m.says))
            || self.says.values().flat_map(|l| &l.1).chain(&self.edition.1.says).any(|u| says(&u.says)) || self.routes.1.iter().chain(&self.maps.1).any(|o| o.who == who && is(&o.id) || says(&o.says))
    }
    /// Whether all that is said there now is here.
    pub fn heard(&self) -> bool { self.ours && self.now().is_some_and(|i| i.says.iter().all(|b| self.says.get(&b.key()).is_some_and(|l| l.0 == b.file)) && i.marks.iter().all(|b| self.marks.get(&b.key()).is_some_and(|l| l.0 == b.file))) }
    pub fn changes(&self) -> impl Iterator<Item = &Change> { (if self.now().is_some_and(|i| i.changed == self.changed.0) { &self.changed.1 } else { &self.edition.1.changed }).iter().filter(move |_| self.shown()) }
    pub fn ground(&self) -> impl Iterator<Item = &Ground> {
        let now = || self.ground.values().filter(|_| self.live).flat_map(|l| &l.1);
        let has: BTreeSet<&str> = now().map(|g| g.place.as_str()).collect();
        now().chain(self.edition.1.finds.iter().filter(move |g| !has.contains(g.place.as_str()) && matches!(g.at[..], [x, y, ..] if self.stays(|i| &i.ground, |k| self.ground.contains_key(k), &g.chart, g.grid, x, y)))).filter(move |_| self.shown())
    }
    /// How many each way has led, once: of all of them only his few are to be kept.
    pub fn led(&mut self) -> BTreeMap<String, u64> { std::mem::take(&mut self.led.1) }
    /// Whether an example of there is wanted: only once it is known which are not.
    pub fn wants(&self, square: &str) -> bool { self.index.as_ref().is_some_and(|i| i.lost && i.full == self.full.0) && !self.full.1.contains(square) }
    /// The name of the picture of this mark or comment, if it has one; `<id>+1` is the second picture of a comment.
    pub fn photo(&self, id: &str) -> Option<&str> {
        let (id, nth) = id.split_once('+').map_or((id, 0), |(i, n)| (i, n.parse().unwrap_or(usize::MAX)));
        let marks = || self.all_marks().filter(|m| !self.unseen.has(&m.id, &m.who));
        marks().find(|m| m.id == id).filter(|_| nth == 0).map(|m| &m.photo).or_else(|| marks().flat_map(|m| &m.says).chain(self.all_unders().flat_map(|u| &u.says)).find(|s| s.id == id && !self.unseen.has(id, &s.who)).and_then(|s| if nth == 0 { Some(&s.photo) } else { s.more.get(nth - 1) })).map(String::as_str).filter(|p| !p.is_empty())
    }
    /// All that are still shown, though he may not look at them now; and those that belong to our map also without a network.
    pub fn photos(&self) -> BTreeSet<String> {
        let all = Unseen::default();
        self.marks.values().flat_map(|l| pictures(&l.1, &[], &all)).chain(self.says.values().flat_map(|l| pictures(&[], &l.1, &all))).chain(pictures(&self.edition.1.marks, &self.edition.1.says, &all)).cloned().collect()
    }
    pub fn edition_photos(&self) -> impl Iterator<Item = &String> { pictures(&self.edition.1.marks, &self.edition.1.says, &self.unseen).filter(move |_| !self.closed()) }
    pub fn offers(&self, looks: Looks) -> Vec<Cow<'_, Offer>> {
        let all: &[Offer] = match looks { Looks::Routes => &self.routes.1, Looks::Maps => &self.maps.1, _ => &[] };
        all.iter().filter_map(|o| self.unseen.offer(o)).collect()
    }
}

fn pictures<'a>(marks: &'a [Mark], says: &'a [Under], not: &'a Unseen) -> impl Iterator<Item = &'a String> {
    let sees = move |s: &&Said| !not.has(&s.id, &s.who);
    marks.iter().filter(move |m| !not.has(&m.id, &m.who)).flat_map(move |m| std::iter::once(&m.photo).chain(m.says.iter().filter(sees).flat_map(|s| std::iter::once(&s.photo).chain(&s.more)))).chain(says.iter().flat_map(move |u| u.says.iter().filter(sees).flat_map(|s| std::iter::once(&s.photo).chain(&s.more)))).filter(|p| !p.is_empty())
}

// ---- over the network; on a thread of its own

/// What was read. An index only if it was asked for.
#[derive(Debug, Default)]
pub struct Read { index: Option<Index>, files: Vec<(String, Vec<u8>)>, /// What did not come.
    pub why: Option<String>, /// Pictures of marks and comments; none where there is no good one any more.
    pub photos: Vec<(String, Option<Vec<u8>>)> }
impl Read { pub fn came(&self) -> usize { self.files.len() } }

/// These pictures, as far as they come.
pub fn photos(net: &dyn Net, to: &str, game: &str, names: &[String], r: &mut Read) {
    for n in names {
        match one(net, to, game, n) {
            Ok(b) => r.photos.push((n.clone(), Some(b).filter(|b| crate::photos::good(b)))),
            // Taken back a moment ago.
            Err(e) if e.contains("answers 404") || e.contains("not what its name") => r.photos.push((n.clone(), None)),
            Err(e) => { r.why.get_or_insert(e); break; }
        }
    }
}
/// One file, which has to be what its name says.
pub fn one(net: &dyn Net, to: &str, game: &str, name: &str) -> Result<Vec<u8>, String> {
    let b = net.get(&format!("{to}/{game}/{name}"), &mut |_| ())?;
    if hex(&Sha256::digest(&b)[..16]) == name.split('.').next().unwrap_or("") { Ok(b) } else { Err(format!("{name} is not what its name says")) }
}
/// `fresh`: the sealed list is asked for again.
pub fn read(net: &dyn Net, to: &str, key: &crate::seal::Public, game: &str, fresh: bool, has: &Kept, here: &Here, looks: Looks) -> Result<Read, String> {
    let mut r = Read::default();
    let i = match has.index.clone().filter(|_| !fresh) { Some(i) => i, None => {
        let (new, old) = (sealed(&net.get(&format!("{to}/list.json"), &mut |_| ())?, key, game, has.index.as_ref().map_or(0, |i| i.number))?, has.index.as_ref());
        let i = match old.filter(|o| o.file == new.file) {
            Some(o) => Index { number: new.number, until: new.until, every: new.every, edition: new.edition, ..o.clone() },
            // Switched off for this game.
            None if new.file.is_empty() => new,
            None => index(&one(net, to, game, &new.file)?, new)?,
        };
        r.index = Some(i.clone());
        i
    } };
    let (need, has) = (has.needs(&i, here, looks), has.has());
    for f in need.into_iter().filter(|f| !has.contains(*f)) {
        match one(net, to, game, f).and_then(|b| if f == i.edition { crate::seal::opened(&b, key).map(<[u8]>::to_vec) } else { Ok(b) }) { Ok(b) => r.files.push((f.into(), b)), Err(e) => { r.why = Some(e); break; } }
    }
    Ok(r)
}
/// Where it lies that has this short code: of which list, and there its game, `route` or `map`, and its id. All codes come in one file, so nobody
/// there learns which of them he has.
pub fn coded(net: &dyn Net, to: &str, key: &crate::seal::Public, code: &str, had: u64) -> Result<(u64, Option<(String, String, String)>), String> {
    let (v, number, _) = opened(&net.get(&format!("{to}/list.json"), &mut |_| ())?, key, had)?;
    let Some(f) = file(&v["codes"]) else { return Ok((number, None)) };
    let all: Value = serde_json::from_slice(&one(net, to, "codes", &f)?).map_err(|e| e.to_string())?;
    let c = &all[code];
    let (Some(game), Some(part), Some(id)) = (c[0].as_str(), c[1].as_str().filter(|p| ["route", "map"].contains(p)), tag(&c[2])) else { return Ok((number, None)) };
    Ok((number, Some((game.into(), part.into(), id))))
}
/// The answer to each of these orders.
pub fn write(net: &dyn Net, to: &str, me: &str, key: &str, orders: &[Value]) -> Result<Vec<Value>, String> {
    match ask(net, &format!("{to}/write"), &json!({ "me": me, "key": key, "do": orders }), &[("did", orders.len())]) {
        // Somebody on the way takes less than the service says. A large one goes alone, and tried for ever it would hold up all that comes after it.
        Err(e) if e.ends_with(" 413") && orders.iter().filter(|o| o["do"] != "mine").count() == 1 => Ok(vec![json!({ "ok": 0, "why": "large" }); orders.len()]),
        r => Ok(r?.remove(0)),
    }
}
/// The same for ways walked, by the other entrance; `back`: id and word of those that he takes back.
pub fn walks(net: &dyn Net, to: &str, walks: &[Value], back: &[Value]) -> Result<(Vec<Value>, Vec<Value>), String> {
    let mut a = ask(net, &format!("{to}/walk"), &json!({ "walks": walks, "back": back }), &[("did", walks.len()), ("back", back.len())])?;
    let b = a.pop().unwrap_or_default();
    Ok((a.pop().unwrap_or_default(), b))
}
/// An example, if there is one, and what is taken back of them.
pub fn lost(net: &dyn Net, to: &str, one: Option<&Value>, back: &[Value]) -> Result<(Option<Value>, Vec<Value>), String> {
    let one: Vec<&Value> = one.into_iter().collect();
    let mut a = ask(net, &format!("{to}/lost"), &json!({ "lost": one, "back": back }), &[("did", one.len()), ("back", back.len())])?;
    let b = a.pop().unwrap_or_default();
    Ok((a.pop().unwrap_or_default().pop(), b))
}
/// The text of one run, packed, and the number of the installation that it is of.
pub fn log(net: &dyn Net, to: &str, of: &str, run: &str, text: &[u8]) -> Result<Value, String> {
    let mut a = ask(net, &format!("{to}/log"), &json!({ "log": [{ "of": of, "run": run, "text": crate::maps::base64(text) }] }), &[("did", 1)])?;
    Ok(a.remove(0).remove(0))
}
fn ask(net: &dyn Net, to: &str, v: &Value, want: &[(&str, usize)]) -> Result<Vec<Vec<Value>>, String> {
    let a = net.tell(to, &v.to_string())?;
    if a.status != 200 { return Err(format!("the server answers {}", a.status)); }
    let v: Value = serde_json::from_slice(&a.body).map_err(|_| "the server answers with something else")?;
    want.iter().map(|(k, n)| v[*k].as_array().filter(|d| d.len() == *n).cloned().ok_or_else(|| "the server answers with something else".into())).collect()
}

#[cfg(test)]
#[path = "commons/tests.rs"]
mod tests;
