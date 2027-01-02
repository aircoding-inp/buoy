//! What players put down for each other, and when it goes there and comes from there. What lies here of it is in `crate::commons`.
//!
//! Reading asks for plain files, rarely, and only while a game is guided or the window is open; writing happens soon after the player has
//! done something, and again later if it did not work. At most one thread is on its way. Without the network all else goes on as before.

use super::*;
use crate::commons::{self as all, About, Came, Here, Kept, Ledger, Looks, Me};
use crate::host::safely;
use crate::track::Own;

/// He may do more in a moment.
const SOON: Duration = Duration::from_millis(1500);
/// After a failure, and twice as long after each further one.
const FAILED: Duration = Duration::from_secs(20);
/// Metres: pictures of marks so near are fetched before he stands there, and so many at once.
const PHOTOS_NEAR: f64 = 60.0;
const PHOTOS_AT_ONCE: usize = 6;
/// No longer than this, or he sits before a network that is there again and sees nothing.
const LONGEST: Duration = Duration::from_secs(300);
/// Until something is sent again that was too much for now.
const OFTEN: Duration = Duration::from_secs(600);
/// A game without anything online is asked for again after this.
const NONE: Duration = Duration::from_secs(3600);
/// Ways walked that go at once, and how many bytes; and those taken back at once.
const WALKS_AT_ONCE: usize = 20;
const WALKS_SIZE: usize = 60 << 10;
const BACK_AT_ONCE: usize = 500;
/// Of the times in which he was lost: so many examples a day, so many bytes a day and in one. One has up to 63 pictures of the minimap,
/// 16 KB each on average and 35 KB on a screen of 3840 x 2160 (814 pictures that players sent, 2027-01-02), and a third more as letters.
const LOST_A_DAY: usize = 5;
const LOST_BYTES: u64 = 8 << 20;
const LOST_LARGE: u64 = 4 << 20;
/// So long he has to have left the game before one goes.
const QUIET: Duration = Duration::from_secs(60);
/// Who he is, and what he has given in one game.
const ME: &str = "commons/me.json";
fn own(game: &str) -> String { format!("commons/{game}/own.json") }
/// How often it is looked whether he has walked more.
const OWN_AGAIN: Duration = Duration::from_secs(60);
/// What he reads while who he is cannot be kept: nothing goes out then.
const LAME: &str = "硬盘写不进去，联网已暂停";
const SHUT: &str = "分享用不了，重启 Buoy 再试";

pub(super) struct Commons {
    me: Me,
    /// How it stands with what he sees of others and what goes there from him, as the log has it.
    stood: String,
    /// Something of it cannot be read, or there is no number.
    lame: bool,
    ledgers: BTreeMap<String, Ledger>,
    /// What everybody sees in the game that is open, or was last.
    kept: (String, Kept),
    /// Whether that is shown: only while the maker's list says where it all lies.
    there: bool,
    looks: Looks,
    pub(super) busy: bool,
    /// What he takes over from there now, by its id.
    takes: Option<String>,
    write_at: Instant, fails: u32, /// And what there was no place for.
    again_at: Instant,
    /// When the index is asked for again, and the files that it names.
    read_at: Instant, files_at: Instant, misses: u32,
    /// When it is asked again how his own stand.
    mine_at: Instant,
    /// The ways that he has walked in that game himself, by the files that they are read from and how long those were; and when it is looked
    /// again whether there are more. This needs no network and nobody's leave.
    own: BTreeMap<String, (u64, Vec<Own>)>, own_at: Instant, own_busy: bool,
    /// When it is looked again for ways that he has walked, to send them.
    walks_at: Instant, walk_fails: u32,
    /// The same for examples of the times in which he was lost.
    lost_at: Instant, lost_fails: u32, /// When he was last seen in the game.
    played: Instant,
    /// His maps when they were looked through last; nothing: anew.
    written: Option<u64>,
    /// Changes with all that the page is given in a file of its own; and those files' names.
    version: u64,
    files: Option<(u64, Looks, String)>,
    /// The pictures that the page wants, of marks and comments by their ids there, each on the shelf as soon as it is here; and those that are not to be had.
    photos: BTreeMap<String, Option<String>>, no_photo: BTreeSet<String>,
    /// The pictures of others in this game: how many go with the edition or lie here, how many lie here, and their bytes.
    pictures: (usize, usize, u64),
    /// What the game looked like a moment before he opened the window, for whoever wants to show it.
    view: Option<(u64, String)>,
    code: Sought,
}
/// The short code that he has typed and that is not in the list he looks at. `what`: busy, away (no network), none, there (in another list: `to` is its
/// game, its part and its id), here (it is in this one by now), or unfit (nobody knows how it lies on his map). `number`: of the list that has it.
#[derive(Default)]
struct Sought { is: String, what: &'static str, to: Option<(String, String, String)>, number: u64 }
impl Default for Commons {
    fn default() -> Commons {
        let now = Instant::now();
        Commons { me: Me::default(), stood: String::new(), lame: false, ledgers: BTreeMap::new(), kept: Default::default(), there: false, looks: Looks::Nothing, busy: false, takes: None, write_at: now, fails: 0, again_at: now, read_at: now, files_at: now, misses: 0, mine_at: now, own: BTreeMap::new(), own_at: now, own_busy: false, walks_at: now, walk_fails: 0, lost_at: now, lost_fails: 0, played: now, written: None, version: 0, files: None, photos: Default::default(), pictures: (0, 0, 0), view: None, no_photo: BTreeSet::new(), code: Sought::default() }
    }
}

impl Commons {
    /// The name under which he shows what he has made; empty if he wants none.
    pub(super) fn name(&self) -> &str { &self.me.name }
    pub(super) fn number(&self) -> String { self.me.me.clone() }
    pub(super) fn goes(&self) -> bool { self.me.forget }
    pub(super) fn account(&self) -> Option<crate::account::In> { if self.me.forget { None } else { self.me.account() } }
    /// He is signed in as this one. As another than before nothing here is known of what he has put there; he hears it at once.
    pub(super) fn signs(&mut self, of: crate::account::In) -> bool {
        let other = self.me.is(of);
        if other { for l in self.ledgers.values_mut() { l.forget(); } }
        (self.mine_at, self.write_at, self.read_at, self.written, self.version) = (Instant::now(), Instant::now(), Instant::now(), None, self.version + 1);
        other
    }
    pub(super) fn leaves(&mut self) { self.me.leaves(); for l in self.ledgers.values_mut() { l.forget(); } (self.written, self.version) = (None, self.version + 1); }
}

/// From the threads.
pub enum Got {
    There { game: String, me: String, wrote: Option<(Vec<About>, Result<Vec<Value>, String>)>, read: Option<(String, Result<all::Read, String>)>, /// The index was asked for.
        fresh: bool },
    Walked { game: String, me: Box<Me>, tried: Vec<String>, is: Result<Walked, String> },
    /// An example of a time in which he was lost, from which file it was and what it is called there, and what was to be taken back.
    Lost { me: Box<Me>, one: Option<(PathBuf, String, u64, String)>, is: Result<(Option<Value>, Vec<Value>), String> },
    /// The files that are there, and the ways in those that have grown.
    Own { game: String, there: BTreeSet<String>, new: BTreeMap<String, (u64, Vec<Own>)> },
    /// A route or a map that he takes over.
    Took { game: String, offer: Box<all::Offer>, map: bool, is: Result<Vec<u8>, String> },
    /// Where it lies that has this code, and of which list that is.
    Code { code: String, is: Result<(u64, Option<(String, String, String)>), String> },
}

/// What came of the ways that he has walked. `done`: how many ends of each track need not be looked at again.
#[derive(Default)]
pub struct Walked { done: BTreeMap<String, usize>, lie: Vec<String>, back: Vec<String>, never: Vec<String>, later: bool, /// Places of his own that lie there now, each with the way to it.
    finds: Vec<(String, String)> }

/// Up to a fifth longer, so that not everybody asks at the same time.
fn about_(d: Duration) -> Duration { use std::hash::{BuildHasher, RandomState}; d + d.mul_f64((RandomState::new().hash_one(0) % 1000) as f64 / 5000.0) }
/// Whether he has made it himself: what came from somebody says so, even if that one has no name.
fn ours(e: &Value) -> bool { e["by"].is_null() && e["from"].as_str().is_none_or(str::is_empty) }
/// Where a place is, as others get it.
fn spot(e: &Value, o: &mut Value) -> bool {
    for k in ["chart", "grid", "x", "y", "z"] { if !e[k].is_null() { o[k] = e[k].clone(); } }
    o["chart"].is_string() && o["grid"].is_number() && o["x"].is_number() && o["y"].is_number()
}
/// What he has put on our map, as others get it. The picture itself goes along when it goes.
fn mark(e: &Value) -> Option<Value> {
    let mut o = json!({ "do": "mark", "kind": e["kind"].as_str()?, "words": all::plain(e["tip"].as_str().unwrap_or(""), crate::maps::WORDS) });
    if e["spoils"] == true { o["spoils"] = json!(true); }
    if e["photo"].is_string() { o["photo"] = json!(true); }
    (ours(e) && spot(e, &mut o)).then_some(o)
}
/// And what he says of a place that is not his, or of somebody else's mark: where it is, of which kind it is, or that it is not there, each by itself.
/// `was`: where it was before. What he has written on it is his alone. Said to be as it was, it speaks against what others have changed; `gone`:
/// they say that it is not there, and wherever he has it, it is.
fn changes(place: &str, e: &Value, was: &Value, gone: bool) -> Vec<(&'static str, Value)> {
    let mut o = json!({ "do": "change", "place": place });
    if !spot(was, &mut o) { return vec![]; }
    let say = |to: Value| { let mut o = o.clone(); o["to"] = to; o };
    if *e == false { return vec![("gone", say(json!({ "gone": true })))]; }
    let mut all = vec![];
    if ["x", "y", "chart"].iter().any(|k| !e[*k].is_null()) {
        let (mut at, mut to) = (was.clone(), json!({}));
        if e["chart"].is_string() && e["chart"] != was["chart"] { at["z"] = Value::Null; }
        for k in ["chart", "grid", "x", "y", "z"] { if !e[k].is_null() { at[k] = e[k].clone(); } }
        let same = ["chart", "x", "y"].iter().all(|k| at[*k] == was[*k] || at[*k].as_f64().zip(was[*k].as_f64()).is_some_and(|(a, b)| (a - b).abs() < 0.01));
        if gone { all.push(("gone", say(json!({ "was": "gone" })))); }
        if !same { if spot(&at, &mut to) { all.push(("at", say(json!({ "at": to })))); } } else if !gone { all.push(("at", say(json!({ "was": "at" })))); }
    }
    if let Some(k) = e["kind"].as_str() { all.push(("kind", say(if e["kind"] == was["kind"] { json!({ "was": "kind" }) } else { json!({ "kind": k }) }))); }
    all
}
/// Bytes for what is written about a map around it.
const ROOM: usize = 64 << 10;
/// A map as others get it: its name and what is on it, with the pictures that he has laid on the ground and of the marks he has put there, or the word
/// that they did not fit into `most` bytes. When he put it there, and what it is called here or whose it was at first, is nobody's business.
fn whole(b: &[u8], most: usize) -> Option<Value> {
    let mut v: Value = serde_json::from_slice(b).ok()?;
    let all = v["pictures"].take();
    let picture = |n: &str| all[n].as_str().and_then(crate::maps::from_base64);
    let mut shots = BTreeMap::new();
    for e in v["places"].as_object_mut().into_iter().flat_map(|o| o.values_mut()).filter_map(Value::as_object_mut) {
        for k in ["made", "by"] { e.remove(k); }
        if let Some(n) = e.get("photo").and_then(Value::as_str).map(String::from) { if let Some(b) = picture(&n).filter(|b| crate::photos::good(b)) { shots.insert(n, crate::maps::base64(&b)); } else { e.remove("photo"); } }
    }
    let grounds = v["grounds"].as_object().filter(|g| !g.is_empty()).cloned();
    let mut pictures: Option<BTreeMap<String, String>> = grounds.iter().flat_map(|g| g.values()).map(|g| {
        let n = g["file"].as_str()?;
        Some((n.into(), crate::maps::base64(&crate::photos::plain(&picture(n)?)?)))
    }).collect();
    let mut out = json!({ "map": { "name": v["map"]["name"] } });
    for k in ["buoy", "form", "only", "places", "kinds", "areas"] { if let Some(e) = v.get(k) { out[k] = e.clone(); } }
    let size = |p: &BTreeMap<String, String>| p.values().map(String::len).sum::<usize>();
    let base = out.to_string().len() + v["grounds"].to_string().len() + ROOM;
    if pictures.as_ref().is_none_or(|p| base + size(p) + size(&shots) > most) {
        // The marks are what is his: before their pictures go those of the ground do.
        (pictures, out["bare"]) = (None, json!(true));
        if base + size(&shots) > most { shots.clear(); for e in out["places"].as_object_mut().into_iter().flat_map(|o| o.values_mut()).filter_map(Value::as_object_mut) { e.remove("photo"); } }
    }
    if let (Some(g), true) = (grounds, pictures.is_some()) { out["grounds"] = json!(g); }
    shots.extend(pictures.unwrap_or_default());
    if !shots.is_empty() { out["pictures"] = json!(shots); }
    Some(out)
}
/// What he has walked, a file for each time.
fn tracks(at: &std::path::Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(at).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "jsonl")).collect();
    all.sort();
    all
}
fn stem(f: &std::path::Path) -> String { f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }
/// Sends what came to an end on the tracks in `at` since `done`, if he shared it when he walked it, and takes back what he does not want there
/// any more. `tried`: what is on its way.
fn walked(net: &dyn Net, to: &str, me: &Me, at: Option<&std::path::Path>, mut done: BTreeMap<String, usize>, tried: &mut Vec<String>) -> Result<Walked, String> {
    let (mut all_, mut size): (Vec<(String, usize, String, Value)>, usize) = (vec![], 0);
    let there = at.map(tracks).unwrap_or_default();
    let mut own: BTreeMap<String, String> = BTreeMap::new();
    if at.is_some() { done.retain(|k, _| there.iter().any(|f| stem(f) == *k)); }
    'all: for f in &there {
        let Some(t) = std::fs::read_to_string(f).ok().and_then(|t| crate::track::read(&t).ok()) else { continue };
        let (n, game) = (stem(f), t.head["game"].clone());
        for e in t.ends.iter().skip(done.get(&n).copied().unwrap_or(0)) {
            if let Some(mut w) = Some(e).filter(|e| me.may(&n, &e.share)).and_then(|e| crate::track::sent(&t.head, e)) {
                w["game"] = game.clone();
                let w = me.walk(&format!("{n}|{}", e.n), w);
                let long = w.to_string().len();
                if all_.len() == WALKS_AT_ONCE || size + long > WALKS_SIZE { break 'all; }
                size += long;
                if e.end["own"] == true && let (Some(o), Some(id)) = (e.end["id"].as_str(), w["id"].as_str()) { own.insert(id.into(), o.into()); }
                all_.push((n.clone(), e.n, w["id"].as_str().unwrap_or_default().into(), w));
            } else if !all_.iter().any(|a| a.0 == n) { done.insert(n.clone(), e.n + 1); }
        }
    }
    let back: Vec<Value> = me.back.iter().take(BACK_AT_ONCE).map(|b| json!({ "id": b, "word": me.word(b) })).collect();
    let mut r = Walked { done, ..Walked::default() };
    if all_.is_empty() && back.is_empty() { return Ok(r); }
    tried.extend(all_.iter().map(|a| a.2.clone()));
    // Not in the order in which he went there: by their ids, which say nothing.
    let mut order: Vec<usize> = (0..all_.len()).collect();
    order.sort_by(|a, b| all_[*a].2.cmp(&all_[*b].2));
    let (did, gone) = all::walks(net, to, &order.iter().map(|i| all_[*i].3.clone()).collect::<Vec<_>>(), &back)?;
    let did: BTreeMap<usize, Value> = order.into_iter().zip(did).collect();
    let mut stop = BTreeSet::new();
    for ((n, end, id, _), d) in all_.into_iter().zip(did.into_values()) {
        let why = d["why"].as_str().unwrap_or("?");
        if d["ok"] == 1 { r.finds.extend(own.remove(&id).map(|o| (o, id.clone()))); r.lie.push(id); } else if all::goes_by(why) { r.later = true; stop.insert(n.clone()); } else { r.never.push(why.into()); }
        // The rest of a track waits behind the first that has to go again.
        if !stop.contains(&n) { r.done.insert(n, end + 1); }
    }
    for (b, d) in me.back.iter().zip(gone) { if d["ok"] == 1 || !all::goes_by(d["why"].as_str().unwrap_or("?")) { r.back.push(b.clone()); } else { r.later = true; } }
    Ok(r)
}
pub(super) fn after(fails: u32) -> Duration { about_(FAILED.saturating_mul(1 << fails.saturating_sub(1).min(8)).min(LONGEST)) }

pub(super) fn land(open: &Option<Open>) -> Option<(&Host, &Open)> { open.as_ref().and_then(Open::land) }

impl Program {
    fn commons_at(&self) -> PathBuf { self.world.data.join("commons") }
    /// Where it all lies and who seals it, as the maker's list says. While that says nothing nobody asks for anything.
    pub(super) fn commons_to(&self) -> Option<(String, seal::Public)> {
        let (to, key) = self.shop.commons();
        Some((Some(to).filter(|t| t.starts_with("https://"))?.trim_end_matches('/').to_string(), seal::unhex(key)?.try_into().ok()?))
    }
    fn bad(&self, what: &str, e: &str) { self.world.journal.say(|| format!("! online: {what}: {}", journal::unquoted(e))); }

    /// What lies here from last time.
    pub(super) fn remember_commons(&mut self) {
        let mut c = Commons::default();
        match self.mend(ME, "分享", |b| serde_json::from_slice::<Me>(b).ok().filter(Me::whole)) { Some(m) => c.me = m, None => c.lame = !self.lies(ME) }
        for f in std::fs::read_dir(self.commons_at()).into_iter().flatten().flatten().map(|f| f.path()) {
            let (Some(name), true) = (f.file_name().map(|n| n.to_string_lossy().into_owned()), f.is_dir()) else { continue };
            match self.mend(&own(&name), "分享", |b| Ledger::read(b).ok()) { Some(l) => { c.ledgers.insert(name, l); } None => c.lame |= !self.lies(&own(&name)) }
        }
        // One of before this was asked for.
        let old = c.me.share && c.me.turn.is_empty();
        self.commons = c;
        if old { if let Err(e) = self.commons.me.shares(true) { self.bad("no turn", &e); } self.keep_me(); }
    }
    /// Without the same number tomorrow nothing may go there.
    fn lame(&self) -> bool { self.commons.lame || !self.lies(ME) }
    pub(super) fn keep_me(&mut self) { let r = serde_json::to_vec(&self.commons.me).map_err(|e| e.to_string()).and_then(|b| self.write(ME, b)); if let Err(e) = r { self.bad("me.json", &e); } }
    pub(super) fn keep_ledgers(&mut self) {
        let games: Vec<String> = self.commons.ledgers.iter_mut().filter_map(|(g, l)| std::mem::take(&mut l.changed).then(|| g.clone())).collect();
        for g in games {
            let r = serde_json::to_vec(&self.commons.ledgers[&g]).map_err(|e| e.to_string()).and_then(|b| self.write(&own(&g), b));
            if let Err(e) = r { self.bad("own.json", &e); }
        }
    }
    /// The number of this player, made when he puts something there himself, and for nothing less.
    pub(super) fn numbered(&mut self) -> bool {
        if !self.commons.me.good() && !self.lame() {
            match Me::new() { Ok(m) => { self.commons.me.me = m.me; self.keep_me(); } Err(e) => { self.commons.lame = true; self.bad("no number", &e); } }
        }
        !self.lame()
    }
    /// How long until the list is asked for again: while he plays by our map, or looks at it, what others put there is to be there soon.
    fn often(&self) -> Duration {
        let k = &self.commons.kept.1;
        Duration::from_secs(k.index.as_ref().map_or(600, |i| if k.ours && k.live { i.every } else { i.every.max(600) }))
    }
    /// Each game hears why nothing goes there now that others would see, and whether he wants nothing of them.
    fn bar(&mut self) { let (why, alone) = (self.commons.me.barred(all::clock()), self.commons.me.alone); for l in self.commons.ledgers.values_mut() { (l.barred, l.alone) = (why.into(), alone); } }
    fn soon(&mut self) { let c = &mut self.commons; if c.fails == 0 || c.write_at > Instant::now() + FAILED { c.write_at = Instant::now() + SOON; } }

    /// A map that he pressed for is here. Where he wants nothing of the others nobody hears of it, now or later.
    fn fetched(&mut self, game: &str, map: &str) {
        if self.commons.me.alone || self.commons_to().is_none() || self.lame() { return; }
        self.commons.ledgers.entry(game.into()).or_default().fetched(map);
        self.keep_ledgers();
        self.soon();
    }
    /// The same for one of the two maps that come as files of the plugin: whether all of them are here, and it has made a map of them.
    fn come(&mut self, h: &Host, game: &str) {
        let Some(map) = self.commons.ledgers.get(game).map(|l| l.gets.clone()).filter(|m| !m.is_empty()) else { return };
        if !{ let hub = h.hub(); hub.slots.values().any(|s| s.pages.contains_key("map@1")) && hub.slots.keys().all(|p| hub.whole(p).1 == 0) } { return; }
        if let Some(l) = self.commons.ledgers.get_mut(game) { l.gets.clear(); l.changed = true; }
        self.fetched(game, &map);
        self.keep_ledgers();
    }

    /// A game is opened: what lies here of it is there at once.
    pub(super) fn commons_enter(&mut self, h: &Host, game: &str) {
        let c = &mut self.commons;
        if c.kept.0 != game { c.kept = (game.into(), std::fs::read(self.world.data.join("commons").join(game).join("all.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()); (c.read_at, c.files_at, c.misses) = (Instant::now(), Instant::now(), 0); c.own.clear(); }
        c.kept.1.lapse(all::clock());
        // A map of his can go only from here.
        if let Some(l) = c.ledgers.get_mut(game) { l.again(); }
        c.own_at = Instant::now();
        (c.written, c.files, c.looks, c.version) = (None, None, Looks::Nothing, c.version + 1);
        self.see_photos(BTreeSet::new());
        self.weigh_pictures();
        self.commons.view = None;
        self.light(h);
        self.share_walks(h, game);
    }
    /// What he walks now is marked as shared, or not: only while it is on, and while it could go there.
    fn share_walks(&self, h: &Host, game: &str) {
        let c = &self.commons;
        let on = c.me.share && !c.me.turn.is_empty() && self.commons_to().is_some() && c.kept.0 == game && c.kept.1.index.as_ref().is_some_and(|i| i.walks);
        h.hub().shares(on.then(|| c.me.turn.clone()));
        h.hub().improves(c.me.share && self.commons_to().is_some() && c.kept.0 == game && c.kept.1.index.as_ref().is_some_and(|i| i.lost));
    }
    pub(super) fn commons_leave(&mut self, h: &Host, game: &str) {
        self.gather(h, game);
        self.keep_ledgers();
        self.commons.files = None;
    }
    /// Pictures of others' marks and comments.
    fn photos_at(&self, game: &str) -> PathBuf { self.commons_at().join(game).join("photos") }
    /// Where the picture lies that goes along with a comment of his, until it has gone.
    fn said_at(&self, game: &str, id: &str) -> PathBuf { self.commons_at().join(game).join("said").join(format!("{id}.jpg")) }
    /// The page shows these marks and comments: their pictures for it, or, of those that have to be fetched first, their names. That of a
    /// comment of his own that nobody has yet lies here only until it has gone, so the page gets what is in the file.
    /// A picture of words of his own, `<id>` or `<id>+1`: as it lies with everybody's, or here as long as it has not gone there.
    pub(super) fn said_picture(&self, id: &str) -> Option<Vec<u8>> {
        let game = &self.commons.kept.0;
        std::fs::read(match self.commons.kept.1.photo(id) { Some(n) => self.photos_at(game).join(n), None => self.said_at(game, id) }).ok()
    }
    fn see_photos(&mut self, ids: BTreeSet<String>) {
        let at = self.photos_at(&self.commons.kept.0);
        let mut had = std::mem::take(&mut self.commons.photos);
        for id in ids {
            let there = had.remove(&id).flatten().or_else(|| match self.commons.kept.1.photo(&id).map(|n| at.join(n)) {
                Some(f) => f.is_file().then(|| self.put(Where::Disk(f), "")),
                None => std::fs::read(self.said_at(&self.commons.kept.0, &id)).ok().map(|b| self.put(Where::Bytes(b.into()), ".jpg")),
            });
            self.commons.photos.insert(id, there);
        }
        let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner());
        for o in had.into_values().flatten() { shelf.remove(&o); }
    }
    /// Counts the pictures of others anew.
    fn weigh_pictures(&mut self) {
        let here: BTreeMap<String, u64> = std::fs::read_dir(self.photos_at(&self.commons.kept.0)).into_iter().flatten().flatten().filter_map(|f| Some((f.file_name().to_string_lossy().into_owned(), f.metadata().ok().filter(|m| m.is_file())?.len()))).collect();
        let c = &mut self.commons;
        let more = c.kept.1.edition_photos().filter(|n| !c.no_photo.contains(*n) && !here.contains_key(*n)).collect::<BTreeSet<_>>().len();
        c.pictures = (here.len() + more, here.len(), here.values().sum());
    }
    /// None of them stays here. What the page shows comes anew.
    fn drop_pictures(&mut self) {
        crate::photos::tidy(&self.photos_at(&self.commons.kept.0), &BTreeSet::new());
        let seen = std::mem::take(&mut self.commons.photos);
        { let mut shelf = self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()); for o in seen.values().flatten() { shelf.remove(o); } }
        self.see_photos(seen.into_keys().collect());
        self.weigh_pictures();
    }
    /// Pictures that are to be fetched now: those that the page shows, and those of the marks around him, the nearest first.
    fn photos_due(&self, here: &Here) -> Vec<String> {
        let (c, at) = (&self.commons, self.photos_at(&self.commons.kept.0));
        let near = |m: &all::Mark| here.as_ref().filter(|h| h.0 == m.chart && !m.spoils).map(|h| (m.x - h.1).hypot(m.y - h.2)).filter(|f| *f <= PHOTOS_NEAR);
        let mut all: Vec<(f64, String)> = c.kept.1.marks().filter(|m| !m.photo.is_empty()).filter_map(|m| near(&*m).map(|f| (f, m.photo.clone())))
            .chain(c.photos.iter().filter(|p| p.1.is_none()).filter_map(|p| c.kept.1.photo(p.0)).map(|n| (-1.0, n.to_string()))).filter(|l| !c.no_photo.contains(&l.1) && !at.join(&l.1).is_file()).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        // And last those that are to be here without a network too.
        if c.kept.1.ours && !c.me.lean { all.extend(c.kept.1.edition_photos().filter(|n| !c.no_photo.contains(*n) && !at.join(n).is_file()).take(PHOTOS_AT_ONCE).map(|n| (f64::MAX, n.clone()))); }
        all.dedup_by(|a, b| a.1 == b.1);
        all.into_iter().take(PHOTOS_AT_ONCE).map(|l| l.1).collect()
    }
    /// Reads what he has walked himself since it was read last.
    fn own_go(&mut self, game: &str) {
        let c = &mut self.commons;
        if c.own_busy || Instant::now() < c.own_at || c.kept.0 != game { return; }
        (c.own_at, c.own_busy) = (Instant::now() + OWN_AGAIN, true);
        let had: BTreeMap<String, u64> = c.own.iter().map(|(n, o)| (n.clone(), o.0)).collect();
        let at = self.record_at(game).join("me/tracks");
        let (line, game) = (self.line.clone(), game.to_string());
        std::thread::spawn(move || {
            let (there, new) = safely(|| {
                let all: Vec<(String, u64, PathBuf)> = tracks(&at).into_iter().map(|f| (stem(&f), f.metadata().map_or(0, |m| m.len()), f)).collect();
                let new = all.iter().filter(|(n, long, _)| had.get(n) != Some(long)).map(|(n, long, f)| (n.clone(), (*long, std::fs::read_to_string(f).ok().and_then(|t| crate::track::read(&t).ok()).map_or(vec![], |r| crate::track::own(n, &r))))).collect();
                (all.into_iter().map(|f| f.0).collect(), new)
            }).unwrap_or_default();
            line.tell(Msg::Commons(Got::Own { game, there, new }));
        });
    }
    /// Shows over the game what others have put down, and leads by a way that was walked: his own, or one of theirs. Which one is decided here
    /// and nowhere else.
    pub(super) fn light(&mut self, h: &Host) {
        let mut hub = h.hub();
        // Only on our map: whoever plays by another one sees what is on that.
        let on = self.commons_to().is_some() && hub.maps.now() == crate::maps::OURS;
        let c = &mut self.commons;
        c.there = on;
        let was = c.kept.1.ours && c.kept.1.live;
        (c.kept.1.ours, c.kept.1.live) = (on, !c.me.alone);
        // From now on he plays by our map: he waits no longer than everybody who does.
        if let Some(i) = c.kept.1.index.as_ref().filter(|_| on && !c.me.alone && !was && c.misses == 0) { c.read_at = c.read_at.min(Instant::now() + about_(Duration::from_secs(i.every))); }
        let l = c.ledgers.entry(c.kept.0.clone()).or_default();
        c.kept.1.unseen = l.hides();
        // What he has put there from another PC is not on his map: he sees it as he sees those of others.
        let mine: BTreeMap<String, String> = l.things.iter().filter_map(|(k, t)| Some((t.id.clone(), k.strip_prefix("mark/").filter(|l| !l.starts_with('@'))?.to_string()))).collect();
        let (mut ways, mut beside) = (BTreeMap::new(), crate::maps::Beside::default());
        // The best of his own to each place: he knows that it leads there. What he does not want again leads him no more.
        let mut own: BTreeMap<&str, &Own> = BTreeMap::new();
        for o in c.own.values().flat_map(|f| &f.1).filter(|o| o.grids.iter().all(|(chart, grid)| hub.maps.grid(chart) == *grid)) { if own.get(o.place.as_str()).is_none_or(|b| o.beats(b)) { own.insert(&o.place, o); } }
        own.retain(|_, o| !o.spots.is_empty() && !l.not.contains(&(o.place.clone(), o.id.clone())));
        for g in c.kept.1.ground() {
            // Metres of another grid are other metres.
            if hub.maps.grid(&g.chart) == g.grid {
                if let Some(f) = g.find() { beside.finds.insert(g.place.clone(), f); }
                if let Some(s) = g.stands() { beside.stands.insert(g.place.clone(), s); }
            }
            let same = |w: &all::Way| hub.maps.grid(&w.chart) == w.grid;
            let g = all::Ground { ways: g.ways.iter().filter(|w| same(w)).cloned().collect(), ..g.clone() };
            if g.ways.is_empty() { continue; }
            // Where one of theirs has brought him there his own is only what he made of that.
            let theirs = |o: &Own| o.led.as_ref().filter(|id| g.ways.iter().any(|w| w.id == **id) && !l.not.contains(&(g.place.clone(), (*id).clone()))).cloned();
            let led = match own.get(g.place.as_str()) { Some(o) => match theirs(o) { Some(id) => Some(id), None => continue }, None => None };
            let dice = seal::random().map_or(0.0, |r| r[..4].iter().fold(0.0, |n, b| (n + *b as f64) / 256.0));
            let Some(id) = led.or_else(|| l.pick(&g, dice)) else { continue };
            if let Some(w) = g.ways.iter().find(|w| w.id == id) {
                let spots: Vec<Value> = w.spots.iter().map(|s| { let mut p = json!({ "chart": w.chart, "grid": w.grid, "x": s.1, "y": s.2 }); if let Some(z) = s.3 { p["z"] = json!(z); } p }).collect();
                ways.insert(g.place.clone(), json!({ "id": id, "spots": spots }));
            }
        }
        for (place, o) in own { ways.entry(place.to_string()).or_insert_with(|| json!({ "id": o.id, "spots": o.spots })); }
        // One of theirs that he has moved or taken away for himself is as he has it.
        let touched = if on { hub.maps.on_ours() } else { Default::default() };
        let marks: Vec<_> = c.kept.1.marks().filter(|p| hub.maps.grid(&p.chart) == p.grid && !touched.contains_key(&p.id)).collect();
        // A new place of one of the game's kinds is one like all others; his own is there as he has it.
        for m in marks.iter().filter(|m| !mine.contains_key(&m.id)) { if let Some(f) = m.find() { beside.finds.insert(m.id.clone(), f); } }
        // He has been where he has collected it, and may say what he thinks of it.
        let new: Vec<String> = beside.finds.keys().filter(|i| i.len() == 16 && !l.been.contains(i)).cloned().collect();
        let not: BTreeSet<String> = hub.not_found(new.clone()).into_iter().collect();
        for id in new.iter().filter(|i| !not.contains(*i)) { l.stood(id); }
        for f in c.kept.1.changes() {
            let mut e = if f.gone { json!({ "gone": true }) } else { json!({}) };
            if let Some((chart, grid, x, y, z)) = &f.at && hub.maps.grid(chart) == *grid { (e["chart"], e["x"], e["y"]) = (json!(chart), json!(x), json!(y)); if let Some(z) = z { e["z"] = json!(z); } }
            if let Some(k) = &f.kind { e["kind"] = json!(k); }
            beside.fixes.insert(f.place.clone(), e);
        }
        hub.views(true);
        // What he looked for and has now is nobody's trouble any more.
        l.answers(&c.kept.1, c.kept.1.heard());
        let found: Vec<String> = l.asks.iter().filter(|a| !a.1.out && hub.got_since(a.0.trim_start_matches('@'), a.1.since)).map(|a| a.0.clone()).collect();
        for a in found { l.found(&a); }
        hub.light(marks.iter().map(|m| &**m).filter(|m| !m.sign().is_empty()), &mine);
        hub.voices(if on { voices(c.kept.1.unders().map(|u| (u.place.clone(), u.says.clone())).chain(marks.iter().map(|m| (mine.get(&m.id).unwrap_or(&m.id).clone(), m.says.clone()))), l.says.iter().map(|s| (s, s.of.strip_prefix('@').or_else(|| mine.get(&s.of).map(String::as_str)).unwrap_or(&s.of))), &c.me.name) } else { BTreeMap::new() });
        hub.beside(beside);
        hub.led_by_others(ways);
    }

    /// What he says of each of these that is not his own.
    fn was(&self, hub: &mut Hub, all: &crate::maps::Entries) -> BTreeMap<String, Vec<(&'static str, Value)>> {
        // Of what he has taken away only the map knows where it was, or whose it is.
        let mut was: BTreeMap<String, Value> = hub.places(&all.iter().filter(|e| *e.1 == false).map(|e| e.0.as_str()).collect());
        for m in self.commons.kept.1.all_marks().filter(|m| all.get(&m.id) == Some(&json!(false))) { was.insert(m.id.clone(), json!({ "kind": m.kind, "chart": m.chart, "grid": m.grid, "x": m.x, "y": m.y, "z": m.z })); }
        // His word against that counts for as long as he says it: taken back once the place is there again, it would go again.
        let still = self.commons.ledgers.get(&self.commons.kept.0).into_iter().flat_map(|l| l.still());
        let gone: BTreeSet<&str> = self.commons.kept.1.changes().filter(|c| c.gone).map(|c| c.place.as_str()).chain(still).collect();
        // What stands beside his own change is as the map says it today, and does not say by which grid.
        for (id, e) in all.iter().filter(|(_, e)| e["was"].is_object()) { let mut w = e["was"].clone(); w["grid"] = json!(hub.maps.grid(w["chart"].as_str().unwrap_or_default())); was.insert(id.clone(), w); }
        all.iter().filter_map(|(id, e)| Some((id.clone(), changes(id, e, was.get(id)?, gone.contains(id.as_str()))))).collect()
    }
    /// Looks through his own maps: what of it others should see.
    fn gather(&mut self, h: &Host, game: &str) {
        if !self.commons.ledgers.contains_key(game) { return; }
        let (now, gone) = {
            let mut hub = h.hub();
            // The key may give that one another sign yet.
            if hub.fresh().is_some() || self.commons.written == Some(hub.maps.written()) { return; }
            hub.know_game();
            let (mut marks, mut changed) = (BTreeMap::new(), BTreeMap::new());
            let mut kept = BTreeSet::new();
            // Only from our map: what is on another one is of that one alone.
            let all = hub.maps.on_ours();
            let was = self.was(&mut hub, &all);
            let heard = self.commons.kept.1.heard();
            for (id, e) in &all {
                if e.is_object() && e["was"].is_null() { if let Some(o) = mark(e) { marks.insert(id.clone(), (o, String::new())); } continue; }
                for (what, o) in was.get(id).into_iter().flatten().cloned() { changed.insert(format!("{what}/{id}"), (o, String::new())); }
                // A mark of somebody else that is not seen now may lie there all the same, as while the game is closed: what he said of it stays.
                if heard || was.contains_key(id) { kept.insert(id.clone()); }
            }
            let routes = hub.maps.routes().iter().filter(|r| ours(r.1)).map(|(k, r)| (k.clone(), (json!({ "do": "route", "name": r["name"].as_str().unwrap_or(""), "loop": r["loop"] == true, "stops": r["stops"] }), String::new()))).collect();
            let maps = hub.maps.made().into_iter().map(|(id, _, changed)| (id, (Value::Null, changed.to_string()))).collect();
            self.commons.written = Some(hub.maps.written());
            let now: [BTreeMap<String, (Value, String)>; 4] = [marks, changed, routes, maps];
            // Thrown away, or there and no longer for others.
            let mut gone = ["place", "place", "route", "map"].map(|what| hub.maps.thrown(what));
            // Of what he has touched he may say something else now, or less.
            gone[1] = gone[1].iter().chain(&kept).flat_map(|p| ["at", "kind", "gone"].map(|w| format!("{w}/{p}"))).collect();
            gone[2].extend(hub.maps.routes().keys().filter(|k| !now[2].contains_key(*k)).cloned());
            (now, gone)
        };
        let c = &mut self.commons;
        let l = c.ledgers.entry(game.into()).or_default();
        for ((what, now), gone) in ["mark", "change", "route", "map"].into_iter().zip(&now).zip(&gone) { l.meets(&c.me, game, what, now); l.settle(what, now, gone); }
        if l.changed { self.keep_ledgers(); self.soon(); self.commons.version += 1; self.light(h); }
        self.unfind(h, game);
        // Only once that is written down is it no longer to be remembered there.
        if self.lies(&own(game)) && let Err(e) = h.hub().maps.told_of_thrown() { self.bad("maps.json", &e); }
    }

    /// The games of which something is to go there now, the one that is open first. Of that nothing goes while nobody knows whether anything of it is online.
    fn turn(&self, open: Option<&str>) -> Vec<String> {
        let c = &self.commons;
        let known = |g: &str| open != Some(g) || c.kept.0 == g && c.kept.1.index.is_some();
        let mut all: Vec<String> = c.ledgers.iter().filter(|(g, l)| l.waits() && known(g)).map(|(g, _)| g.clone()).collect();
        all.sort_by_key(|g| open != Some(g.as_str()));
        all
    }
    /// Looks whether there is something to do.
    pub(super) fn commons_tick(&mut self, open: Option<(&Host, &Open)>) {
        let mut here: Here = None;
        self.bar();
        if let Some((h, o)) = open {
            self.gather(h, &o.game);
            self.share_walks(h, &o.game);
            if self.commons.there != (self.commons_to().is_some() && h.hub().maps.now() == crate::maps::OURS) { self.light(h); self.commons.version += 1; self.told.0 = None; }
            self.own_go(&o.game);
            self.come(h, &o.game);
            let (stood, helped, refused) = { let mut hub = h.hub(); here = hub.here(); (hub.stood(), hub.helped(), hub.refused()) };
            if self.commons.kept.0 == o.game && !(stood.is_empty() && helped.is_empty() && refused.is_empty()) {
                let l = self.commons.ledgers.entry(o.game.clone()).or_default();
                for id in &stood { l.stood(id); }
                // To whom a mark was of use is told only by those who share what they walk, and nobody gets a number for it.
                if self.commons.me.share && self.commons.me.good() { for id in &helped { l.helped(id); } }
                let again = !refused.is_empty();
                for r in refused { l.not.insert(r); l.changed = true; }
                if l.changed { self.commons.version += 1; self.keep_ledgers(); }
                // Another way there, at once.
                if again { self.light(h); }
            }
        }
        if self.commons.kept.1.lapse(all::clock()) { self.commons.version += 1; if let Some((h, _)) = open { self.light(h); } }
        let now = Instant::now();
        let guided = open.is_some_and(|(_, o)| o.state == Game::Front);
        if guided { self.commons.played = now; } else if let Some((to, _)) = self.commons_to() { self.lost_go(open.map(|o| o.1.game.clone()), to); }
        if self.commons.busy || !(self.window || guided) { return; }
        let Some((to, key)) = self.commons_to() else { return };
        // What there is to say.
        let mut orders: Vec<(About, Value)> = vec![];
        let game = open.map(|o| o.1.game.clone());
        let mut of = String::new();
        if now >= self.commons.write_at && !self.lame() {
            orders = self.commons.me.orders();
            if !self.commons.me.forget {
                // Where nothing is online for a game, nothing goes.
                let shut = self.commons.kept.1.index.as_ref().is_some_and(|i| !i.open());
                let ready = game.as_ref().is_some_and(|g| self.commons.kept.0 == *g && self.commons.kept.1.index.is_some());
                if ready && let Some(l) = game.as_ref().and_then(|g| self.commons.ledgers.get_mut(g)) { l.shut = shut; }
                if now >= self.commons.again_at { for l in self.commons.ledgers.values_mut() { l.again(); } }
                let ask = ready && self.window && now >= self.commons.mine_at && (self.commons.me.joined() || game.as_ref().and_then(|g| self.commons.ledgers.get(g)).is_some_and(|l| l.there()));
                // The same for all games.
                let most = self.commons.kept.1.index.as_ref().map_or((0, 0), |i| i.most);
                let mut turn = self.turn(game.as_deref());
                if ask && let Some(g) = &game && turn.first() != Some(g) { turn.insert(0, g.clone()); }
                for g in turn {
                    let is_open = game.as_ref() == Some(&g);
                    let (record, said) = (self.record_at(&g), self.said_at(&g, "").with_file_name(""));
                    let Some(l) = self.commons.ledgers.get_mut(&g) else { continue };
                    l.most = most;
                    let more = l.orders(&g, |id| if let Some(f) = id.strip_prefix("mark/").map(|m| record.join(format!("me/sets/{}/{m}.jpg", crate::maps::OURS))).or_else(|| id.strip_prefix("say/").map(|s| said.join(format!("{s}.jpg")))) { std::fs::read(f).ok().map(|b| json!(crate::maps::base64(&b))) } else { open.filter(|_| is_open).and_then(|(h, _)| whole(&h.hub().maps.export(id).ok()?, most.0)) }, is_open && ask);
                    if more.is_empty() { continue; }
                    of = g;
                    // A map goes alone.
                    if more.iter().any(|m| matches!(&m.0, About::Put(k, _) if k.starts_with("map/"))) { orders.clear(); }
                    orders.extend(more);
                    break;
                }
            }
        }
        if !orders.is_empty() && !self.numbered() { return; }
        self.keep_ledgers();
        // What there is to read.
        let mut read = None;
        self.commons.kept.1.improve = self.commons.me.share;
        self.commons.kept.1.walked = !self.commons.me.walks.is_empty();
        if let Some(g) = &game && self.commons.kept.0 == *g {
            let c = &self.commons;
            let fresh = now >= c.read_at;
            let photos = if now >= c.files_at { self.photos_due(&here) } else { vec![] };
            if fresh || now >= c.files_at && (!photos.is_empty() || c.kept.1.lacks(&here, c.looks)) { read = Some((g.clone(), c.kept.1.clone(), fresh, here, c.looks, photos)); }
        }
        if orders.is_empty() && read.is_none() {
            if let Some((h, o)) = open && now >= self.commons.walks_at { self.unfind(h, &o.game); }
            return self.walks_go(game, to);
        }
        let net = match (self.world.net)() { Ok(n) => n, Err(e) => { (self.commons.write_at, self.commons.read_at, self.commons.files_at, self.commons.walks_at) = (now + LONGEST, now + LONGEST, now + LONGEST, now + LONGEST); return self.bad("no network here", &e) } };
        let (line, me, key_) = (self.line.clone(), self.commons.me.me.clone(), self.commons.me.key.clone());
        let reads = read.as_ref().map(|r| r.0.clone());
        self.commons.busy = true;
        std::thread::spawn(move || {
            let fresh = read.as_ref().is_some_and(|r| r.2);
            let done = safely(|| {
                let (about, orders): (Vec<About>, Vec<Value>) = orders.into_iter().unzip();
                let wrote = (!orders.is_empty()).then(|| { let r = all::write(&*net, &to, &me, &key_, &orders); (about, r) });
                (wrote, read.map(|(game, kept, fresh, here, looks, photos)| all::read(&*net, &to, &key, &game, fresh, &kept, &here, looks).map(|mut r| { all::photos(&*net, &to, &game, &photos, &mut r); r })))
            });
            let (wrote, read) = done.unwrap_or_else(|| (None, fresh.then(|| Err("a mistake of the program".into()))));
            line.tell(Msg::Commons(Got::There { game: of, me, wrote, read: reads.zip(read), fresh }));
        });
    }

    /// A place of his own that is gone, or that he has not collected after all, does not stay there either.
    fn unfind(&mut self, h: &Host, game: &str) {
        let c = &mut self.commons;
        let Some(l) = c.ledgers.get_mut(game).filter(|l| !l.finds.is_empty()) else { return };
        let gone = h.hub().not_found(l.finds.keys().cloned().collect());
        if gone.is_empty() { return; }
        for id in gone { if let Some(w) = l.finds.remove(&id) { c.me.unfind(&w); } }
        l.changed = true;
        c.version += 1;
        c.walks_at = Instant::now();
        self.keep_me();
        self.keep_ledgers();
    }
    /// The ways that he has walked, when nothing else is on its way: by the other entrance, where nobody says who he is.
    fn walks_go(&mut self, game: Option<String>, to: String) {
        let now = Instant::now();
        if now < self.commons.walks_at || self.lame() { return; }
        self.commons.walks_at = now + Duration::from_secs(60);
        let me = self.commons.me.clone();
        let game = game.filter(|g| me.share && self.commons.kept.0 == *g && self.commons.kept.1.index.as_ref().is_some_and(|i| i.walks)).unwrap_or_default();
        if game.is_empty() && me.back.is_empty() { return; }
        let done = self.commons.ledgers.get(&game).map(|l| l.tracks.clone()).unwrap_or_default();
        let at = self.record_at(&game).join("me/tracks");
        let net = match (self.world.net)() { Ok(n) => n, Err(e) => return self.bad("no network here", &e) };
        let line = self.line.clone();
        self.commons.busy = true;
        std::thread::spawn(move || {
            let mut tried = vec![];
            let is = safely(|| walked(&*net, &to, &me, if game.is_empty() { None } else { Some(&at) }, done, &mut tried)).unwrap_or_else(|| Err("a mistake of the program".into()));
            line.tell(Msg::Commons(Got::Walked { game, me: Box::new(me), tried, is }));
        });
    }
    /// One example of a moment in which he was lost, and what of them he takes back. Never while he plays, and only where a byte costs nothing.
    fn lost_go(&mut self, game: Option<String>, to: String) {
        let now = Instant::now();
        if self.commons.busy || now < self.commons.lost_at.max(self.commons.played + QUIET) || self.lame() { return; }
        self.commons.lost_at = now + QUIET;
        let day = all::clock() / 86_400;
        if self.commons.me.lost_day.0 != day { self.commons.me.lost_day = (day, vec![], 0); }
        let (me, kept) = (&self.commons.me, &self.commons.kept);
        let game = game.filter(|g| me.share && me.lost_day.1.len() < LOST_A_DAY && kept.0 == *g && kept.1.index.as_ref().is_some_and(|i| i.lost));
        let one = game.and_then(|g| crate::lost::waiting(&self.record_at(&g).join(crate::lost::FOLDER)).into_iter().find_map(|f| {
            let v = std::fs::read(&f).ok().and_then(|b| Some((b.len() as u64, serde_json::from_slice::<Value>(&b).ok()?)));
            let Some((long, square, v)) = v.filter(|v| v.0 <= LOST_LARGE).map(|(long, v)| (long, crate::lost::block(&v), v)).filter(|(_, s, _)| kept.1.wants(s) && !me.lost_day.1.contains(s)) else { let _ = std::fs::remove_file(&f); return None };
            (me.lost_day.2 + long <= LOST_BYTES).then(|| (me.example(&stem(&f), v), f, long, square))
        }));
        if one.is_none() && me.unlost.is_empty() { return; }
        let back: Vec<Value> = me.unlost.iter().take(BACK_AT_ONCE).map(|b| json!({ "id": b, "word": me.word(b) })).collect();
        let net = match (self.world.net)() { Ok(n) => n, Err(e) => return self.bad("no network here", &e) };
        if net.costly() { return; }
        // Written down before it goes: an answer that is lost would leave there what nobody could take back.
        if let Some(id) = one.as_ref().and_then(|o| o.0["id"].as_str()) && !self.commons.me.lost.iter().any(|l| l == id) { self.commons.me.lost.push(id.into()); self.keep_me(); }
        let (line, me) = (self.line.clone(), Box::new(self.commons.me.clone()));
        self.commons.busy = true;
        std::thread::spawn(move || {
            let is = safely(|| all::lost(&*net, &to, one.as_ref().map(|o| &o.0), &back)).unwrap_or_else(|| Err("a mistake of the program".into()));
            line.tell(Msg::Commons(Got::Lost { me, one: one.map(|(v, f, long, s)| (f, v["id"].as_str().unwrap_or_default().into(), long, s)), is }));
        });
    }
    fn lost_went(&mut self, then: &Me, one: Option<(PathBuf, String, u64, String)>, is: Result<(Option<Value>, Vec<Value>), String>) {
        let now = Instant::now();
        self.commons.busy = false;
        if then.way != self.commons.me.way { return; }
        let (did, back) = match is {
            Ok(a) => a,
            Err(e) => { self.commons.lost_fails += 1; self.commons.lost_at = now + after(self.commons.lost_fails); return self.bad(&format!("example not sent, {} times", self.commons.lost_fails), &e); }
        };
        self.commons.lost_fails = 0;
        let done = |d: &Value| d["ok"] == 1 || !all::goes_by(d["why"].as_str().unwrap_or("?"));
        let me = &mut self.commons.me;
        for (b, d) in then.unlost.iter().zip(&back) { if done(d) { me.unlost.retain(|u| u != b); } }
        self.commons.lost_at = now + SOON;
        if let (Some((file, id, long, square)), Some(d)) = (one, did) {
            if done(&d) { let _ = std::fs::remove_file(file); } else { self.commons.lost_at = now + about_(OFTEN); }
            if d["ok"] == 1 { me.lost_day.1.push(square); me.lost_day.2 += long; } else { me.lost.retain(|l| *l != id); }
            let (today, why) = (me.lost_day.1.len(), d["why"].as_str().unwrap_or("?").to_string());
            self.world.journal.say(|| if d["ok"] == 1 { format!("online: an example of a lost place sent, {long} bytes, {today} today") } else { format!("online: an example of a lost place not taken: {}", journal::id(&why)) });
        } else if !back.iter().all(done) { self.commons.lost_at = now + about_(OFTEN); }
        if !me.share && me.wayless() { me.way.clear(); }
        self.commons.version += 1;
        self.keep_me();
    }
    /// `then`: who he was when they went.
    fn walks_went(&mut self, game: &str, then: &Me, tried: Vec<String>, is: Result<Walked, String>) {
        let now = Instant::now();
        self.commons.busy = false;
        // He has been forgotten in the meantime.
        if then.way != self.commons.me.way { return; }
        // Turned off or taken back while these were on their way: they do not stay there.
        let stays = then.turn == self.commons.me.turn;
        match is {
            Err(e) => {
                if !tried.is_empty() { let m = &mut self.commons.me; let to = if stays { &mut m.tried } else { &mut m.back }; for t in tried { if !to.contains(&t) { to.push(t); } } self.keep_me(); }
                self.commons.walk_fails += 1; self.commons.walks_at = now + after(self.commons.walk_fails); self.bad(&format!("ways not sent, {} times", self.commons.walk_fails), &e); }
            Ok(w) => {
                self.commons.walk_fails = 0;
                if w.later { self.commons.walks_at = now + about_(OFTEN); }
                let me = &mut self.commons.me;
                me.tried.retain(|t| !tried.contains(t));
                me.back.retain(|b| !w.back.contains(b));
                me.led.retain(|b, _| !w.back.contains(b));
                for id in &w.lie { if stays { me.walked(id); } else if !me.back.contains(id) { me.back.push(id.clone()); } }
                // Nothing of his lies there any more: if he shares again he is somebody new.
                if !me.share && me.wayless() { me.way.clear(); }
                // He took all back while these were on their way.
                if !me.back.is_empty() { self.commons.walks_at = now + SOON; }
                if !game.is_empty() { let l = self.commons.ledgers.entry(game.into()).or_default(); if l.tracks != w.done { (l.tracks, l.changed) = (w.done, true); } l.finds.extend(w.finds); }
                if !(w.lie.is_empty() && w.back.is_empty() && w.never.is_empty()) {
                    self.world.journal.say(|| format!("online: {} ways sent, {} taken back{}", w.lie.len(), w.back.len(), if w.never.is_empty() { String::new() } else { format!(", not taken: {}", w.never.join(" ")) }));
                    self.commons.version += 1;
                    self.keep_me();
                }
                self.keep_ledgers();
            }
        }
    }

    /// What came of it.
    pub(super) fn commons_got(&mut self, open: &mut Option<Open>, g: Got) -> Result<(), String> {
        let now = Instant::now();
        let (game, me, wrote, read, fresh) = match g { Got::There { game, me, wrote, read, fresh } => (game, me, wrote, read, fresh), Got::Took { game, offer, map, is } => return self.took(open, &game, &offer, map, is), Got::Walked { game, me, tried, is } => { self.walks_went(&game, &me, tried, is); return Ok(()) }, Got::Lost { me, one, is } => { self.lost_went(&me, one, is); return Ok(()) }, Got::Code { code, is } => { self.coded(land(open).map(|o| o.0), &code, is); return Ok(()) } Got::Own { game, there, new } => {
            let c = &mut self.commons;
            c.own_busy = false;
            // Another game is open by now.
            if c.kept.0 != game { c.own_at = now; return Ok(()) }
            let had = c.own.len();
            c.own.retain(|n, _| there.contains(n));
            if c.own.len() < had || !new.is_empty() { c.own.extend(new); if let Some((h, o)) = land(open) && o.game == game { self.light(h); } }
            return Ok(());
        } };
        self.commons.busy = false;
        self.commons.version += 1;
        if let Some((about, r)) = wrote && me == self.commons.me.me { match r {
            Err(e) => {
                self.commons.fails += 1;
                self.commons.write_at = now + after(self.commons.fails);
                self.bad(&format!("not sent, {} times", self.commons.fails), &e);
            }
            Ok(said) => {
                (self.commons.fails, self.commons.write_at) = (0, now + SOON);
                let (mut later, mut held, mut never) = (0, false, vec![]);
                for (a, s) in about.iter().zip(&said) {
                    self.commons.me.bars(a, s, all::clock());
                    let came = match a {
                        About::Forget => self.commons.me.heard(s),
                        About::Mine => { self.commons.mine_at = now + Duration::from_secs(self.commons.kept.1.index.as_ref().map_or(600, |i| i.every)); if let Some(all) = s["mine"].as_array() { self.stands_there(all); } if self.commons.me.named(s) { self.keep_me(); self.commons.version += 1; } self.commons.me.heard(s) }
                        _ => self.commons.ledgers.get_mut(&game).map_or(Came::Done, |l| l.heard(a, s)),
                    };
                    match came { Came::Later => { later += 1; held |= matches!(a, About::Forget | About::Mine); } Came::Barred | Came::Never => never.push(s["why"].as_str().unwrap_or("?").to_string()), Came::Done => if *a == About::Forget { self.forgotten(land(open).map(|o| o.0)) } }
                }
                // By another password, or deleted, on another device: here he is nobody any more.
                if self.commons.me.joined() && said.iter().any(|s| s["ok"] != 1 && ["key", "join"].contains(&s["why"].as_str().unwrap_or(""))) { self.signed_out(land(open).map(|o| o.0), "key"); }
                self.bar();
                // What there was no place for waits in its ledger, and nothing of any game waits for it. What is of no game goes again with the next, or then.
                if later > 0 && now >= self.commons.again_at { self.commons.again_at = now + about_(OFTEN); }
                if held && (self.commons.me.forget || self.turn(land(open).map(|o| o.1.game.as_str())).is_empty()) { self.commons.write_at = now + about_(OFTEN); }
                self.world.journal.say(|| format!("online: sent {}{}{}", said.len(), if later > 0 { format!(", {later} later") } else { String::new() }, if never.is_empty() { String::new() } else { format!(", not taken: {}", never.join(" ")) }));
                self.keep_me();
                // A picture that lies there is not kept here as well.
                if let Some(l) = self.commons.ledgers.get(&game) { crate::photos::tidy(self.said_at(&game, "").parent().unwrap_or(Path::new("")), &l.says.iter().filter(|s| s.photo && !s.sent && !s.out).flat_map(|s| std::iter::once(format!("{}.jpg", s.id)).chain((1..=s.more).map(move |i| format!("{}+{i}.jpg", s.id)))).collect()); }
            }
        } }
        // Another game may be open by now.
        match read.filter(|r| r.0 == self.commons.kept.0).map(|r| r.1) {
            Some(Ok(r)) => {
                if r.came() + r.photos.len() > 0 { self.world.journal.say(|| format!("online: {} lists and {} pictures read", r.came(), r.photos.len())); }
                let c = &mut self.commons;
                if fresh { c.misses = 0; }
                if let Some(e) = &r.why { c.misses += 1; c.files_at = now + after(c.misses); let e = e.clone(); self.bad("not all read", &e); } else { self.commons.files_at = now; }
                let at = self.photos_at(&self.commons.kept.0);
                let mut r = r;
                for (n, b) in std::mem::take(&mut r.photos) { match b.map(|b| files::put(&at.join(&n), &b)) { Some(Ok(())) => {} e => { if let Some(Err(e)) = e { self.bad(&n, &e); } self.commons.no_photo.insert(n); } } }
                let bad = self.commons.kept.1.take(r);
                let led = self.commons.kept.1.led();
                if self.commons.me.thanked(&led) { self.keep_me(); }
                // A picture that nobody shows any more is gone here too.
                if fresh { self.commons.no_photo.clear(); }
                crate::photos::tidy(&at, &self.commons.kept.1.photos());
                let seen = self.commons.photos.keys().cloned().collect();
                self.see_photos(seen);
                self.weigh_pictures();
                for e in bad { self.bad("no good file", &e); self.commons.files_at = now + OFTEN; }
                if fresh { self.commons.read_at = now + about_(self.often()); }
                let r = serde_json::to_vec(&self.commons.kept.1).map_err(|e| e.to_string()).and_then(|b| files::put(&self.commons_at().join(&self.commons.kept.0).join("all.json"), &b));
                if let Err(e) = r { self.bad("all.json", &e); }
                if let Some((h, o)) = land(open) && o.game == self.commons.kept.0 { self.light(h); self.placed(h, false); }
            }
            Some(Err(e)) => {
                let c = &mut self.commons;
                if c.code.what == "busy" && c.code.to.is_some() { c.code.what = "away"; }
                // This game has nothing online, or not yet.
                if e.contains("answers 404") { c.read_at = now + about_(NONE); } else { c.misses += 1; c.read_at = now + after(c.misses); if c.misses == 1 { self.bad("not read", &e); } }
            }
            None => {}
        }
        self.keep_ledgers();
        Ok(())
    }
    /// How it stands with what is his there, whichever PC he has put it there from.
    fn stands_there(&mut self, all: &[Value]) {
        let c = &mut self.commons;
        for l in c.ledgers.values_mut() { l.stands(all); }
        let of: BTreeSet<&str> = all.iter().filter_map(|v| v["game"].as_str()).filter(|g| (1..=40).contains(&g.len()) && g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).collect();
        for g in of { c.ledgers.entry(g.into()).or_default().finds(g, all); }
        // Some of it may be on his map here.
        c.written = None;
    }
    /// Nothing of his is there any more, and the number is not used again.
    fn forgotten(&mut self, h: Option<&Host>) {
        let old = std::mem::take(&mut self.commons.me);
        for l in self.commons.ledgers.values_mut() { l.forget(); }
        self.unsigned(h);
        // What he wants to see is nothing that he has shared.
        (self.commons.me.alone, self.commons.me.told) = (old.alone, old.told);
        // With this he takes back the ways that still lie there; nobody else could.
        if !old.back.is_empty() || !old.unlost.is_empty() { (self.commons.me.way, self.commons.me.back, self.commons.me.unlost) = (old.way, old.back, old.unlost); }
        if let Some(h) = h { self.light(h); }
        // What was walked goes with the next that is taken back: until then it still lies there.
        self.say(if self.commons.me.back.is_empty() && self.commons.me.unlost.is_empty() { "已全部删除" } else { "正在删除" }.into());
    }

    /// Off: what waits to be sent is gone, of every plugin.
    fn unlost(&self) { if !self.commons.me.share { for g in std::fs::read_dir(self.world.data.join("plugins")).into_iter().flatten().flatten() { let _ = std::fs::remove_dir_all(g.path().join(crate::lost::FOLDER)); } } }
    /// What the player does about it on the page.
    pub(super) fn commons_order(&mut self, open: &mut Option<Open>, v: &Value) -> Result<(), String> {
        let (t, on) = (|k: &str| v[k].as_str().unwrap_or_default(), v["on"].as_bool().unwrap_or_default());
        if !["looks", "photos", "pictures", "code", "took"].contains(&t("what")) && self.commons.lame { return Err(SHUT.into()); }
        self.commons.version += 1;
        match t("what") {
            "alone" => {
                self.commons.me.alone = on;
                self.commons.read_at = Instant::now();
                if let Some((h, _)) = land(open) { self.light(h); }
                self.keep_me();
                return Ok(());
            }
            // He has pressed to fetch this map: it counts once it is here.
            "took" => {
                let (map, alone) = (t("id"), self.commons.me.alone);
                if let Some((_, o)) = land(open).filter(|_| !alone && all::TWO.contains(&map)) { let l = self.commons.ledgers.entry(o.game.clone()).or_default(); (l.gets, l.changed) = (map.into(), true); self.keep_ledgers(); }
                return Ok(());
            }
            "aloud" => { self.commons.me.aloud = on; self.keep_me(); return Ok(()) }
            // The pictures of others: all of them come by themselves, or only those he looks at, or none stays here; and what did not come is tried now.
            "pictures" => {
                match t("value") { "all" => self.commons.me.lean = false, "stop" => self.commons.me.lean = true, "drop" => { self.commons.me.lean = true; self.drop_pictures(); } "again" => {} _ => return Err("no such order for the pictures".into()) }
                (self.commons.files_at, self.commons.misses) = (Instant::now(), 0);
                self.keep_me();
                return Ok(());
            }
            // All of whom he wanted to see nothing are there again, in every game.
            "see" => {
                for l in self.commons.ledgers.values_mut().filter(|l| !l.unseen.is_empty()) { l.unseen.clear(); l.changed = true; }
                if let Some((h, _)) = land(open) { self.light(h); }
                self.keep_ledgers();
                return Ok(());
            }
            "share" => {
                self.commons.me.shares(on)?;
                self.commons.me.told = true;
                self.commons.walks_at = Instant::now();
                if let Some((h, o)) = land(open) { self.share_walks(h, &o.game); }
                self.unlost();
                if !on { for l in self.commons.ledgers.values_mut() { l.unhelped(); } self.keep_ledgers(); }
                self.keep_me();
                return Ok(());
            }
            "unwalk" | "forget" => {
                let c = &mut self.commons;
                c.me.unlost.append(&mut c.me.lost);
                c.lost_at = Instant::now();
                if t("what") == "forget" { (c.me.told, c.me.share) = (true, false); c.me.shares(false)?; }
                c.me.unwalk()?;
                c.walks_at = Instant::now();
                if let Some((h, o)) = land(open) { self.share_walks(h, &o.game); }
                // Without a number nothing but ways lies there.
                if t("what") == "forget" { if self.commons.me.good() { self.commons.me.forget = true; self.soon(); } else { self.forgotten(land(open).map(|o| o.0)); } }
                self.unlost();
                self.keep_me();
                return Ok(());
            }
            _ => {}
        }
        let (h, o) = land(open).ok_or("no map is open")?;
        let id = t("id");
        match t("what") {
            "looks" => { self.commons.looks = match t("value") { "marks" => Looks::Marks, "routes" => Looks::Routes, "maps" => Looks::Maps, _ => Looks::Nothing }; return Ok(()) }
            "photos" => { self.see_photos(v["ids"].as_array().into_iter().flatten().filter_map(|i| Some(i.as_str()?.to_string())).take(60).collect()); return Ok(()) }
            "code" => { self.seek(t("value")); return Ok(()) }
            "take" => return self.take(o.game.clone(), id, t("part") == "map"),
            _ => {}
        }
        if self.commons.me.forget { return Err("正在删除，稍后再试".into()); }
        // `id` is `mark/…`, `change/<place>`, `route/…` or `map/…`. What somebody else has made is not his to publish.
        // All that he says of one place goes with one press.
        let mut said: Vec<String> = vec![];
        if t("what") == "publish" {
            let mut hub = h.hub();
            hub.know_game();
            if let Some(k) = id.strip_prefix("change/") { let all = hub.maps.on_ours().into_iter().filter(|e| e.0 == k).collect(); said = self.was(&mut hub, &all).remove(k).into_iter().flatten().map(|c| format!("change/{}/{k}", c.0)).collect(); }
            let is = match id.split_once('/') {
                Some(("map", m)) => hub.maps.made().iter().any(|k| k.0 == m),
                // Of a kind that is only his others would see nothing.
                Some(("mark", k)) => hub.maps.on_ours().get(k).is_some_and(|e| e["was"].is_null() && mark(e).is_some_and(|m| m["kind"].as_str().is_some_and(|k| crate::signs::of(k).is_some() || hub.maps.game_has_kind(k)))),
                Some(("change", _)) => !said.is_empty(),
                Some(("route", k)) => hub.maps.routes().get(k).is_some_and(ours),
                _ => false,
            };
            if !is { return Err("no such thing of his".into()); }
            if !self.open_there(&o.game) { return Err("这个游戏暂停分享".into()); }
        }
        if (["publish", "say", "judge", "like"].contains(&t("what")) || t("what") == "lost" && !t("words").is_empty()) && !self.commons.me.joined() { return Err("he is not signed in".into()); }
        if t("what") == "like" && self.commons.me.alone { return Err("he is alone".into()); }
        if ["publish", "say", "lost", "judge", "bad", "like"].contains(&t("what")) && !self.numbered() { return Err(if self.commons.lame { SHUT } else { LAME }.into()); }
        if t("what") == "publish" && let Some(k) = id.strip_prefix("route/") { self.name_route(h, k, t("name"))?; }
        // A press of his is tried, whatever was said to the last one.
        if ["publish", "say"].contains(&t("what")) || t("what") == "lost" && (!t("words").is_empty() || v["photo"] == true) { self.press(); }
        let me = self.commons.me.clone();
        // The pictures that go with his words: those he has chosen of what he made with the key, else what he saw last, or those of the note that all may see now.
        let chosen: Vec<&str> = v["shots"].as_array().into_iter().flatten().filter_map(Value::as_str).take(1 + crate::maps::MORE).collect();
        let pictures: Vec<Vec<u8>> = if !chosen.is_empty() { chosen.iter().filter_map(|f| self.shot(&o.game, f)).collect() } else if v["photo"] != true { vec![] } else if t("note").is_empty() { h.hub().seen().map(|p| p.1.to_vec()).into_iter().collect() } else { h.hub().maps.shots_of(t("note")) };
        let shots = self.said_at(&o.game, "").with_file_name("");
        let shot = if pictures.is_empty() { String::new() } else { format!("{:x}", pictures.iter().flatten().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))) };
        let day = self.commons.kept.1.index.as_ref().map_or(0, |i| i.day);
        let l = self.commons.ledgers.entry(o.game.clone()).or_default();
        match t("what") {
            "judge" => l.judge(id, t("of"), v["up"].as_bool())?,
            "like" => l.like(id, on, day)?,
            "bad" => l.bad(id)?,
            "unsee" => { if on && self.commons.kept.1.any_by(t("who"), |i| l.his(i)) { return Err("that is he himself".into()); } l.unsee(t("who"), on)? }
            "say" | "lost" => {
                // Where the place lies that it is under, and the picture of the moment before he opened the window, if he wants that with it, or that of the note which he shows to all now.
                let at = id.strip_prefix('@').map_or(Value::Null, |_| { let mut o = json!({}); let mut e = v["at"].clone(); if let Some(c) = e["chart"].as_str().map(String::from) { e["grid"] = json!(h.hub().maps.grid(&c)); } if spot(&e, &mut o) { o } else { Value::Null } });
                let asks = t("what") == "lost";
                if asks {
                    l.ask(id, at.clone())?;
                    // What is said there already is no answer to it.
                    if self.commons.kept.0 == o.game { l.answers(&self.commons.kept.1, self.commons.kept.1.heard()); }
                }
                if let Some(s) = l.say(&me, id, at, t("words"), &shot, pictures.len().saturating_sub(1) as u8, asks)? {
                    for (i, b) in pictures.iter().enumerate() { files::put(&shots.join(if i == 0 { format!("{s}.jpg") } else { format!("{s}+{i}.jpg") }), b).map_err(|e| self.unsaved("a picture for others", e))?; }
                }
            }
            "unsay" => l.unsay(id),
            "publish" => { if said.is_empty() { said.push(id.into()); } for k in &said { l.publish(&me, &o.game, k); } self.commons.written = None; }
            "leave" => match id.strip_prefix("change/") { Some(p) => for w in ["at", "kind", "gone"] { l.leave(&format!("change/{w}/{p}")); }, None => l.leave(id) },
            "found" => l.found(id),
            "told" => l.told(id),
            other => return Err(format!("unknown order \"{other}\"")),
        }
        // It is gone, or there again, at once.
        if ["bad", "unsee"].contains(&t("what")) { self.light(h); }
        self.keep_ledgers();
        self.soon();
        Ok(())
    }
    fn press(&mut self) { self.commons.me.press(); self.bar(); self.keep_me(); }
    /// A route without a name of its own goes out under the one that he was asked about, and has it from then on.
    fn name_route(&self, h: &Host, k: &str, name: &str) -> Result<(), String> {
        let (name, mut hub) = (all::plain(name, 40), h.hub());
        let Some(mut e) = hub.maps.routes().get(k).filter(|e| !name.is_empty() && e["name"].as_str().is_none_or(str::is_empty)).cloned() else { return Ok(()) };
        e["name"] = json!(name);
        hub.map(&json!({ "what": "set", "id": "", "of": [["routes", k, e]] })).map(|_| ()).map_err(|e| self.unkept("the name of a route", e))
    }

    // ---- a route or a map by somebody else

    /// He has the code of a friend's, which is not in the list that he looks at.
    fn seek(&mut self, code: &str) {
        let code: String = code.chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>().to_uppercase();
        if self.commons.code.is == code && self.commons.code.what == "busy" { return; }
        let had = self.commons.kept.1.index.as_ref().map_or(0, |i| i.number);
        self.commons.code = Sought { is: code.clone(), what: "busy", ..Sought::default() };
        let (Some((to, key)), Ok(net)) = (self.commons_to(), (self.world.net)()) else { self.commons.code.what = "away"; return };
        let line = self.line.clone();
        std::thread::spawn(move || {
            let is = safely(|| all::coded(&*net, &to, &key, &code, had)).unwrap_or_else(|| Err("a mistake of the program".into()));
            line.tell(Msg::Commons(Got::Code { code, is }));
        });
    }
    fn coded(&mut self, h: Option<&Host>, code: &str, is: Result<(u64, Option<(String, String, String)>), String>) {
        let c = &mut self.commons.code;
        // He has typed another one by now.
        if c.is != code || c.what != "busy" { return; }
        match is {
            Err(e) => { c.what = "away"; self.bad("no codes", &e); }
            Ok((_, None)) => c.what = "none",
            Ok((number, to)) => { (c.number, c.to) = (number, to); if let Some(h) = h { self.placed(h, true); } }
        }
    }
    /// Whether what he looks for is in his list by now. That may be older than the one that has the code: then it is asked for again, `first` at once.
    fn placed(&mut self, h: &Host, first: bool) {
        let c = &mut self.commons;
        let Some((game, part, id)) = c.code.to.as_ref().filter(|_| c.code.what == "busy") else { return };
        let looks = if part == "map" { Looks::Maps } else { Looks::Routes };
        c.code.what = if *game != c.kept.0 || c.looks != looks { "there" }
            else if let Some(o) = c.kept.1.offers(looks).iter().find(|o| o.id == *id) { let hub = h.hub(); if o.here(|c, g| hub.maps.onto(c, g)).is_some() { "here" } else { "unfit" } }
            else if c.kept.1.index.as_ref().is_some_and(|i| i.number >= c.code.number) && !c.kept.1.lacks(&None, looks) { "none" }
            else { c.read_at = Instant::now() + if first { Duration::ZERO } else { Duration::from_secs(5) }; "busy" };
    }

    fn take(&mut self, game: String, id: &str, map: bool) -> Result<(), String> {
        let offer = self.commons.kept.1.offers(if map { Looks::Maps } else { Looks::Routes }).into_iter().find(|o| o.id == id).ok_or("no such offer")?.into_owned();
        if self.commons.takes.is_some() { return Ok(()); }
        let (net, to, line) = ((self.world.net)()?, self.commons_to().ok_or("no place")?.0, self.line.clone());
        self.commons.takes = Some(id.into());
        std::thread::spawn(move || {
            let is = safely(|| all::one(&*net, &to, &game, &offer.file)).unwrap_or_else(|| Err("a mistake of the program".into()));
            line.tell(Msg::Commons(Got::Took { game, offer: Box::new(offer), map, is }));
        });
        Ok(())
    }
    fn took(&mut self, open: &mut Option<Open>, game: &str, offer: &all::Offer, map: bool, is: Result<Vec<u8>, String>) -> Result<(), String> {
        self.commons.takes = None;
        let Some((h, _)) = land(open).filter(|o| o.1.game == game) else { return Ok(()) };
        let done = is.and_then(|b| {
            let mut v: Value = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
            let mut hub = h.hub();
            if map {
                // By its number a newer one takes its place.
                (v["id"], v["map"]["by"]) = (json!(offer.id), json!(offer.by));
                return hub.map(&json!({ "what": "bring", "name": offer.name, "value": v.to_string() }));
            }
            let old = hub.maps.routes().iter().find(|r| r.1["from"] == offer.id.as_str()).map(|r| r.0.clone());
            let now = hub.now;
            // Without a name he is still somebody else.
            let mut e = json!({ "name": offer.name, "by": offer.by, "from": offer.id, "loop": v["loop"] == true, "stops": v["stops"], "at": now });
            hub.maps.ours(&mut e)?;
            let id = match old { Some(id) => { hub.maps.change("", &[json!(["routes", id, e])], now)?; id } None => hub.maps.add_to("", "routes", e, now)? };
            hub.map(&json!({ "what": "follow", "route": id }))
        });
        self.commons.written = None;
        match done {
            Ok(_) => {
                // Who has it here may say what he thinks of it.
                let l = self.commons.ledgers.entry(game.into()).or_default();
                l.stood(&offer.id);
                self.keep_ledgers();
                if map { self.fetched(game, &offer.id); }
                self.commons.version += 1;
                h.wake();
                if map { self.say_but(format!("已换成「{}」", offer.name), &format!("the map {} of somebody else is in use", offer.id)); }
                Ok(())
            }
            Err(e) => { self.bad("not taken over", &e); Err(crate::maps::unfit(&e).unwrap_or("没下完，过一会儿再试").into()) }
        }
    }

    // ---- what the page knows

    /// Whether what he gives of this game would be taken there.
    fn open_there(&self, game: &str) -> bool { self.commons_to().is_some() && self.commons.kept.0 == game && self.commons.kept.1.index.as_ref().is_some_and(|i| i.open()) }

    pub(super) fn commons_state(&mut self, open: Option<(&Host, &Open)>) -> Value {
        // Without an address there is nothing that he could use or decide: the page hears of nothing.
        let on = self.commons_to().is_some();
        // What he saw last in the game, which he may put to what he writes, also for himself.
        let shot = open.and_then(|(h, _)| h.hub().seen());
        if shot.as_ref().map(|s| s.0) != self.commons.view.as_ref().map(|v| v.0) {
            if let Some(v) = self.commons.view.take() { self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).remove(&v.1); }
            self.commons.view = shot.map(|s| (s.0, self.put(Where::Bytes(s.1), ".jpg")));
        }
        let view = self.commons.view.as_ref().map(|v| v.1.clone());
        let c = &self.commons;
        let walks = on && c.kept.1.index.as_ref().is_some_and(|i| i.walks);
        // A game of which only examples of lost places are taken has something to help with too.
        let lost = on && c.kept.1.index.as_ref().is_some_and(|i| i.lost);
        let game = open.filter(|o| on && o.1.game == c.kept.0).map(|(_, o)| {
            let empty = Ledger::default();
            let l = c.ledgers.get(&c.kept.0).unwrap_or(&empty);
            let things: serde_json::Map<String, Value> = l.things.iter().map(|(k, t)| (k.clone(), json!({ "id": t.id, "state": t.state, "why": if t.due() && !l.barred.is_empty() { &l.barred } else { &t.why }, "code": t.code, "up": t.up, "led": t.led, "bare": t.bare, "out": t.out }))).collect();
            let voices: serde_json::Map<String, Value> = l.voices.iter().filter(|v| v.1.up.is_some() || v.1.bad).map(|(k, v)| (k.clone(), json!({ "up": v.up, "bad": v.bad }))).collect();
            let says: Vec<Value> = l.says.iter().filter(|s| !s.out).map(|s| json!({ "id": s.id, "of": s.of, "words": s.words, "photo": s.photo, "more": s.more, "asks": s.asks, "state": s.state, "why": if s.due() && !l.barred.is_empty() { &l.barred } else { &s.why } })).collect();
            let asks: serde_json::Map<String, Value> = l.asks.iter().filter(|a| !a.1.out).map(|(k, a)| (k.clone(), json!({ "answers": a.answers, "told": a.told, "due": a.due }))).collect();
            let maps: serde_json::Map<String, Value> = c.kept.1.index.iter().flat_map(|i| all::TWO.map(|m| { let (liked, taken) = i.of_map(m); (m.into(), json!({ "liked": l.liked(m, liked, i.day), "taken": taken, "like": l.likes(m) })) })).collect();
            json!({ "is": self.open_there(&o.game), "maps": maps, "off": c.kept.1.index.as_ref().is_some_and(|i| !i.open()), "walks": walks, "lost": lost, "things": things, "voices": voices, "says": says, "asks": asks })
        });
        let (version, looks) = (c.version, c.looks);
        let file = match open { Some((h, _)) if game.is_some() && looks != Looks::Nothing => Some(match c.files.as_ref().filter(|f| f.0 == version && f.1 == looks) { Some(f) => f.2.clone(), None => self.commons_file(h, looks) }), _ => None };
        let c = &self.commons;
        let code = (!c.code.is.is_empty()).then(|| json!({ "is": c.code.is, "what": c.code.what, "game": c.code.to.as_ref().map(|t| &t.0), "part": c.code.to.as_ref().map(|t| &t.1) }));
        // What did not come waits for the network, and he may try at once.
        let (all, here, bytes) = c.pictures;
        let fetched = c.kept.1.ours && !c.me.lean;
        let pictures = (all > 0).then(|| json!({ "all": all, "here": here, "bytes": bytes, "failed": if fetched && c.misses > 0 { all - here } else { 0 }, "on": fetched }));
        // What he sees of others and what goes there from him explains most of what he reports: once, and whenever it is another.
        let stands = if !on { String::new() } else { format!("online: {}, others {}, 一起完善地图 {}, the game takes {}; {}; {} ways and {} examples of his there",
            if c.there { "on our map" } else { "not on our map" }, if c.me.alone { "hidden" } else { "shown" }, if c.me.share { "on" } else if c.me.told { "off" } else { "not asked yet" },
            match (walks, lost) { (true, true) => "ways and examples", (true, false) => "ways", (false, true) => "examples", _ => "neither" }, if c.account().is_some() { "signed in" } else { "not signed in" }, c.me.walks.len(), c.me.lost.len()) };
        let state = json!({ "pictures": pictures, "on": on, "code": code, "name": c.me.name, "account": self.account_state(), "unseen": c.ledgers.values().map(|l| l.unseen.len()).sum::<usize>(), "alone": c.me.alone, "aloud": c.me.aloud, "ours": c.there, "share": c.me.share, "told": c.me.told, "ways": c.me.walks.len() + c.me.lost.len(), "led": c.me.led.values().sum::<u64>() + c.ledgers.values().map(Ledger::led).sum::<u64>(), "unwalk": !c.me.back.is_empty(), "forget": c.me.forget, "away": c.fails > 0, "takes": c.takes, "photos": c.photos, "view": view, "game": game, "looks": match looks { Looks::Nothing => "", Looks::Marks => "marks", Looks::Routes => "routes", Looks::Maps => "maps" }, "file": file });
        if stands != c.stood { if !stands.is_empty() { self.world.journal.say(|| stands.clone()); } self.commons.stood = stands; }
        state
    }
    /// What the page looks at now, in a file for it: there may be thousands. `been`: he has stood there, or has it here.
    fn commons_file(&mut self, h: &Host, looks: Looks) -> String {
        let c = &self.commons;
        let empty = Ledger::default();
        let l = c.ledgers.get(&c.kept.0).unwrap_or(&empty);
        let (been, own): (BTreeSet<&str>, BTreeMap<&str, &str>) = (l.been.iter().map(String::as_str).collect(), l.things.iter().map(|(k, t)| (t.id.as_str(), k.as_str())).collect());
        let more = |id: &str, v: Result<Value, serde_json::Error>| v.ok().map(|mut v| { if been.contains(id) { v["been"] = json!(true); } if let Some(k) = own.get(id) { v[if k.contains("/@") { "mine" } else { "own" }] = json!(k); } v });
        let day = c.kept.1.index.as_ref().map_or(0, |i| i.day);
        // Everybody's numbers are of one day; what he says himself is in them at once.
        let offer = |o: &all::Offer| serde_json::to_value(o).map(|mut v| { if looks == Looks::Maps { (v["liked"], v["like"]) = (json!(l.liked(&o.id, o.liked, day)), json!(l.likes(&o.id))); } v });
        let list: Vec<Value> = if looks == Looks::Marks { c.kept.1.marks().filter_map(|p| more(&p.id, serde_json::to_value(&*p))).collect() } else { let hub = h.hub(); c.kept.1.offers(looks).iter().filter_map(|p| more(&p.id, offer(&p.here(|c, g| hub.maps.onto(c, g))?))).collect() };
        // What others have changed, and how it was before that: so he can put it back.
        let mut was = if looks == Looks::Marks { h.hub().places(&c.kept.1.changes().map(|c| c.place.as_str()).collect()) } else { BTreeMap::new() };
        for m in c.kept.1.marks().filter(|m| c.kept.1.changes().any(|c| c.place == m.id)) { was.insert(m.id.clone(), json!({ "kind": m.kind, "chart": m.chart, "grid": m.grid, "x": m.x, "y": m.y })); }
        let changed: Vec<Value> = c.kept.1.changes().map(|c| { let mut v = json!(c); v["was"] = was.remove(&c.place).unwrap_or_default(); v }).collect();
        let list = if looks == Looks::Marks { json!({ "marks": list, "says": c.kept.1.unders().collect::<Vec<_>>(), "changed": changed }) } else { json!(list) };
        let bytes: Arc<[u8]> = list.to_string().into_bytes().into();
        let same = self.commons.files.as_ref().filter(|f| f.1 == looks).map(|f| f.2.clone()).filter(|n| matches!(self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).get(n), Some(Where::Bytes(b)) if *b == bytes));
        let name = same.unwrap_or_else(|| {
            if let Some(old) = self.commons.files.take() { self.world.shelf.lock().unwrap_or_else(|e| e.into_inner()).remove(&old.2); }
            self.put(Where::Bytes(bytes), ".json")
        });
        self.commons.files = Some((self.commons.version, looks, name.clone()));
        name
    }
}

/// What is said of each place, as the list has it: the most useful first. `lists`: what is said under a place, or under what is that
/// place for the others. `own`: what he has said himself and of which place; what of it is not in the list yet comes last, under his
/// `name`. A question is no answer, and a picture alone says nothing here.
fn voices<'a>(lists: impl Iterator<Item = (String, Vec<all::Said>)>, own: impl Iterator<Item = (&'a all::Say, &'a str)>, name: &str) -> BTreeMap<String, Vec<crate::hub::Voice>> {
    let mut said: BTreeMap<String, Vec<(String, crate::hub::Voice)>> = BTreeMap::new();
    for (place, says) in lists {
        said.entry(place).or_default().extend(says.into_iter().filter(|s| !s.asks && !s.words.is_empty()).map(|s| (s.id, crate::hub::Voice { who: s.who, by: if s.by.is_empty() { "玩家".into() } else { s.by }, words: s.words })));
    }
    for (s, place) in own.filter(|s| !s.0.out && !s.0.asks && !s.0.words.is_empty()) {
        let to = said.entry(place.to_string()).or_default();
        if !to.iter().any(|v| v.0 == s.id) { to.push((s.id.clone(), crate::hub::Voice { who: String::new(), by: if name.is_empty() { "我".into() } else { name.into() }, words: s.words.clone() })); }
    }
    said.into_iter().filter(|s| !s.1.is_empty()).map(|(place, l)| (place, l.into_iter().map(|v| v.1).collect())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card beside the game gets what can be read in a line: what others and he himself have said of a place, each once, in the
    /// order of the list, and neither a question nor a picture without words.
    #[test]
    fn what_is_said_of_a_place_for_the_card() {
        let said = |id: &str, by: &str, words: &str, asks: bool| all::Said { id: id.into(), who: format!("w{id}"), by: by.into(), words: words.into(), asks, ..Default::default() };
        let say = |id: &str, of: &str, words: &str, v: Value| { let mut s: all::Say = serde_json::from_value(v).unwrap(); (s.id, s.of, s.words) = (id.into(), of.into(), words.into()); s };
        let lists = vec![
            ("C1".to_string(), vec![said("1", "甲", "从梯子上去", false), said("2", "乙", "在哪", true), said("3", "", "", false), said("4", "", "门要先开", false)]),
            ("C2".to_string(), vec![said("5", "丙", "", false)]),
        ];
        let own = [say("1", "@C1", "从梯子上去", json!({})), say("9", "@C1", "晚上才有", json!({})), say("8", "@C1", "撤回了的", json!({ "out": true })), say("7", "m1", "我的标记旁", json!({})), say("6", "@C3", "有人知道吗", json!({ "asks": true }))];
        let all = voices(lists.into_iter(), own.iter().map(|s| (s, s.of.strip_prefix('@').unwrap_or("M1"))), "");
        let of = |p: &str| all.get(p).map(|l| l.iter().map(|v| format!("{} {}", v.by, v.words)).collect::<Vec<_>>());
        assert_eq!(of("C1"), Some(vec!["甲 从梯子上去".into(), "玩家 门要先开".into(), "我 晚上才有".into()]));
        assert_eq!((of("C2"), of("C3"), of("M1")), (None, None, Some(vec!["我 我的标记旁".into()])));
        assert_eq!(all["C1"][0].who, "w1", "his head has the tone of who he is, also under another name");
    }
}
