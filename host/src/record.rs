//! What the player has collected, one record for each account of a game. The host keeps it, so that it outlasts the plugin that
//! marks it; what a mark means for the way is the plugin's own matter.
//!
//! Of an account only a sum with a salt of this PC is kept, and nobody hears more of it than "a1" or "a2".

use crate::me::{Form, Healed, Kept, Me, Mended, id};
use crate::store::Page;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// Of each place the last ones stay: enough to undo a mistake and to see where it came from.
const STEPS: usize = 8;
/// More than any game has.
const MOST: usize = 200_000;
/// More than anybody plays with.
const PEOPLE: usize = 100;
/// An account is known when two pictures say the same, at least so far apart.
const TWICE: (u32, u64) = (2, 800);
/// The first of all gets the record that was there before any number was read, so it has to say so more often and for longer.
const FIRST: (u32, u64) = (4, 30_000);
/// So long he can take back that a record was given to another account.
const BACK_MS: u64 = 7 * 86_400_000;
const NAME: usize = 16;

/// What became of a place, when (Unix milliseconds, 0 where nobody knows), and by whose word.
type Step = (String, u64, String);
type Places = BTreeMap<String, Vec<Step>>;

#[derive(Default, Serialize, Deserialize)]
struct Record { #[serde(default)] places: Places, #[serde(flatten)] rest: Map<String, Value> }
impl Form for Record { const NAME: &'static str = "record"; const NOW: u32 = 1; }

#[derive(Default, Serialize, Deserialize)]
struct Who {
    #[serde(default)] salt: String,
    /// The account seen last.
    #[serde(default)] now: String,
    /// The first one has no sum until it is seen: until then all is his.
    #[serde(default)] all: BTreeMap<String, Option<String>>,
    /// Marked since the world was entered last, while nobody knew who plays.
    #[serde(default)] waits: Vec<(String, Step)>,
    /// The same from the times before, in none of which anybody was read. Only one account was known then: it is his if he is read next, and else nobody's.
    #[serde(default)] earlier: Vec<(String, Step)>,
    /// What he calls them.
    #[serde(default)] names: BTreeMap<String, String>,
    /// Since when, in Unix milliseconds, also of one that he took away.
    #[serde(default)] named: BTreeMap<String, u64>,
    /// Those whose records came from another folder.
    #[serde(default)] came: Vec<Came>,
    /// The same records on his other devices, if he has signed in.
    #[serde(default)] there: There,
    #[serde(flatten)] rest: Map<String, Value>,
}
impl Form for Who { const NAME: &'static str = "accounts"; const NOW: u32 = 1; }
impl Who {
    /// A time in which nobody was read is over. What was marked in it is kept for the only one there is, or is nobody's if there are several, or if
    /// `other`: another number was seen then. How much is nobody's.
    fn over(&mut self, other: bool) -> usize {
        let mut waits = std::mem::take(&mut self.waits);
        if self.all.len() == 1 && !other { self.earlier.append(&mut waits); }
        waits.len()
    }
}
const ACCOUNTS: &str = "accounts.json";
/// An account of another folder: how it was called and known there, and which one it `is` here. The sums of two folders cannot be compared, only a
/// number tells that two are the same.
#[derive(Clone, Serialize, Deserialize)]
struct Came { salt: String, id: String, #[serde(default)] sum: Option<String>, is: String }

/// How the accounts here are called where all his devices meet. Two of there can be one here: each device finds out by itself that they are.
#[derive(Clone, Default, Serialize, Deserialize)]
struct There { /// Of whose signing in this is.
    #[serde(default)] of: String, #[serde(default)] all: BTreeMap<String, Link>, /// By the salt that all his devices have.
    #[serde(default)] sums: BTreeMap<String, String>, /// He was asked whether the one here is the one there, and it is not.
    #[serde(default)] apart: bool }
/// Which account it `is` here. `turn` grows when a record is not only longer but another one than before, as after it was given away.
#[derive(Clone, Serialize, Deserialize)]
struct Link { is: String, #[serde(default)] turn: u64 }
/// One account as it lies there.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared { sum: Option<String>, name: Option<String>, named: u64, turn: u64, places: Places }
/// All accounts of a game, as his devices hand them to each other.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meeting { pub form: u32, pub accounts: BTreeMap<String, Shared> }
pub const FORM: u32 = 1;
/// What came of it: whether there is more here than before, and what is to lie there now. `ask`: he has to say first whether both are the same account, of
/// which so many places are collected here and so many there.
#[derive(Debug, PartialEq)]
pub enum Met { Done { new: bool, all: Meeting }, Ask(usize, usize) }

/// How two records were before all of the one went to the other, so that it can be taken back; nothing in it: that was done.
#[derive(Default, Serialize, Deserialize)]
struct Handed {
    #[serde(default)] at: u64,
    #[serde(default)] from: String,
    #[serde(default)] to: String,
    #[serde(default)] his: Places,
    #[serde(default)] others: Places,
    #[serde(flatten)] rest: Map<String, Value>,
}
impl Form for Handed { const NAME: &'static str = "handed"; const NOW: u32 = 1; }
const HANDED: &str = "handed.json";

/// What follows from a number: nothing, that the account is sure from now on and still the same, that there is more in its record now, or that another's
/// record holds.
#[derive(Debug, PartialEq)]
pub enum Turn { Nothing, Sure, More, Other }

/// What the game shows of an account: its sum, which one that is if it is known, since when it says so, and how often it has.
struct Heard { sum: String, who: Option<String>, since: u64, times: u32 }

pub struct Records { me: Me, who: Kept<Who>, record: Kept<Record>, /// Of the others: which places they have in their record, and how many of those are collected.
    others: BTreeMap<String, (BTreeSet<String>, usize)>, handed: Kept<Handed>, /// The account was seen, and nothing since says that another may play.
    sure: bool, heard: Option<Heard>, /// The salt of all his devices and whose it is, while he is signed in.
    signed: Option<(String, String)>, /// Something changed since somebody asked last that his other devices do not know.
    pub stirred: bool, /// How many marks turned out to be nobody's, since somebody asked last.
    pub nobodys: usize, /// What was broken, and what was used instead, since somebody asked last.
    pub healed: Vec<Mended> }

fn file(account: &str) -> String { format!("record/{account}.json") }
fn told(what: &str, h: Option<Healed>) -> Option<String> {
    h.map(|h| format!("{what} was broken; {}", match h { Healed::Copy => "went back to the copy before it".into(), Healed::Backup(day) => format!("went back to the backup of {day}"), Healed::Nothing => "there is no good copy, beginning empty".to_string() }))
}
fn put(places: &mut Places, id: String, mut s: Step) {
    let all = places.entry(id).or_default();
    // What he does now comes after what he did before, also when the clock was wrong then: his other devices go by the time alone.
    // The same once more, from a file that knows no time, leaves the time that is known.
    if let Some(l) = all.last() && s.1 < l.1 { s.1 = l.1.saturating_add((l.0 != s.0) as u64); }
    match all.last_mut() { Some(l) if l.0 == s.0 => *l = s, _ => all.push(s) }
    if all.len() > STEPS { all.remove(0); }
}

/// What became of one place by two records: in the order of time, and the same again only once.
fn both(a: &[Step], b: &[Step]) -> Vec<Step> {
    let mut all: Vec<Step> = a.iter().chain(b).cloned().collect();
    // The same whichever of the two comes first, or two devices would never agree.
    all.sort_by(|a, b| (a.1, &a.0, &a.2).cmp(&(b.1, &b.0, &b.2)));
    all.reverse();
    all.dedup_by(|x, y| x.0 == y.0);
    all.truncate(STEPS);
    all.reverse();
    all
}
fn join(into: &mut Places, from: &Places) { for (id, steps) in from { let all = into.entry(id.clone()).or_default(); *all = both(all, steps); } }
/// The places in it, and how many of them are collected.
fn number(r: &Record) -> (BTreeSet<String>, usize) { (r.places.keys().cloned().collect(), r.places.values().filter(|s| s.last().is_some_and(|s| s.0 == "got")).count()) }
/// To the disk at once; what could not be written is tried again with the rest.
fn save<T: Form>(k: &mut Kept<T>) -> Result<(), String> {
    let Some(p) = k.take() else { return Ok(()) };
    p.write().inspect_err(|_| k.again(&p))
}

pub const LATER: &str = "a later program wrote it";

fn summed(salt: &str, number: &str) -> String { Sha256::digest(format!("{salt}{number}")).iter().take(16).map(|b| format!("{b:02x}")).collect() }
fn accounts(me: &Me) -> Result<(Kept<Who>, Option<Healed>), String> {
    let (mut who, healed) = me.open::<Who>(ACCOUNTS)?;
    if who.now.is_empty() {
        // Also after the file was lost: the records are still there, and he is told apart anew.
        let w = who.change();
        (w.salt, w.now) = (id() + &id(), "a1".into());
        for n in me.names("record").iter().filter_map(|n| n.strip_suffix(".json")).chain(["a1"]) { w.all.entry(n.into()).or_default(); }
    }
    Ok((who, healed))
}
/// Whether no number was ever read. Then there is only one who can play.
fn unread(w: &Who) -> bool { w.all.len() == 1 && w.all.values().all(Option::is_none) && w.came.iter().all(|c| c.sum.is_none()) }
/// The name for one more.
fn free(w: &Who, me: &Me) -> String { (1..).map(|n| format!("a{n}")).find(|a| !w.all.contains_key(a) && !me.at(&file(a)).exists()).unwrap_or_default() }

/// Takes in what was collected in another folder; the game runs in neither. An account of there is one by itself here until a number says who he is:
/// then `seen` lays the two together, and nothing is marked for somebody else. At once only where the program would have done so if all had been
/// collected here. It can be done again: nothing comes twice. What is worth a line in the log.
pub fn bring(from: &Me, to: &Me) -> Result<Vec<String>, String> {
    let ((there, a), (mut here, b)) = (accounts(from)?, accounts(to)?);
    if there.later || here.later { return Err(LATER.into()) }
    let mut said: Vec<String> = [told("the other list of accounts", a), told("the list of accounts", b)].into_iter().flatten().collect();
    let mut all: Vec<(String, Option<String>, Places)> = vec![];
    for (id, sum) in &there.all {
        let (r, healed) = from.open::<Record>(&file(id))?;
        if r.later { return Err(LATER.into()) }
        said.extend(told("the other record", healed));
        all.push((id.clone(), sum.clone(), r.places.clone()));
    }
    // What still waits there is his who was alone there. Else nobody knows whose it is, and he can give it to one himself.
    let alone = all.len() == 1;
    if !alone { all.push(Default::default()); }
    if let Some(last) = all.last_mut() { for (id, s) in there.earlier.iter().chain(&there.waits) { put(&mut last.2, id.clone(), s.clone()); } }
    all.retain(|a| !a.2.is_empty());
    if all.is_empty() { return Ok(said) }

    let (one, first, lead) = (here.all.len() == 1, unread(&here), there.all.keys().next().cloned().unwrap_or_default());
    // Before there are more: what waits here from the last run is from when he was the only one.
    if one { here.change().over(false); }
    let mut into = vec![];
    for (id, sum, _) in &all {
        let came = here.came.iter().find(|c| c.salt == there.salt && c.id == *id && c.sum == *sum).map(|c| c.is.clone());
        // One folder is a copy of the other.
        let same = || if there.salt != here.salt { None } else if sum.is_some() { here.all.iter().find(|a| a.1 == sum).map(|a| a.0.clone()) } else { here.all.contains_key(id).then(|| id.clone()) };
        // The first who is ever read has what was there before, and where nobody was read there is only one.
        let his = || (first && *id == lead || one && alone && sum.is_none()).then(|| here.now.clone());
        let is = came.or_else(same).or_else(his).unwrap_or_else(|| free(&here, to));
        let w = here.change();
        w.all.entry(is.clone()).or_default();
        if !w.came.iter().any(|c| c.salt == there.salt && c.id == *id && c.sum == *sum) { w.came.push(Came { salt: there.salt.clone(), id: id.clone(), sum: sum.clone(), is: is.clone() }); }
        if let Some(n) = there.names.get(id) { w.names.entry(is.clone()).or_insert(n.clone()); }
        into.push(is);
    }
    // Who they are comes first: broken off after that, the next try finds them again.
    save(&mut here)?;
    for ((_, _, places), is) in all.iter().zip(&into) {
        let (mut r, healed) = to.open::<Record>(&file(is))?;
        if r.later { return Err(LATER.into()) }
        said.extend(told("the record", healed));
        join(&mut r.change().places, places);
        save(&mut r)?;
        said.push(format!("{} places from beside the program are in the record of {is}", places.len()));
    }
    Ok(said)
}

impl Records {
    /// Also what was wrong with the files.
    pub fn open(me: Me) -> Result<(Records, Vec<String>), String> {
        let (who, a) = accounts(&me)?;
        let (record, b) = me.open::<Record>(&file(&who.now))?;
        let healed = [("账号", &a), ("收集记录", &b)].into_iter().filter_map(|(what, h)| Some((what, h.clone()?))).collect();
        let said = [told("the list of accounts", a), told("the record", b)].into_iter().flatten().collect();
        let (handed, _) = me.open::<Handed>(HANDED)?;
        let mut r = Records { me, who, record, others: BTreeMap::new(), handed, sure: false, heard: None, signed: None, stirred: true, nobodys: 0, healed };
        for a in r.who.all.keys().filter(|a| **a != r.who.now).cloned().collect::<Vec<_>>() { let k = r.of(&a)?; let n = number(&k); r.others.insert(a, n); }
        // Since the program ended another may have begun to play.
        r.unsure();
        Ok((r, said))
    }
    fn of(&mut self, account: &str) -> Result<Kept<Record>, String> {
        let (r, h) = self.me.open::<Record>(&file(account))?;
        self.healed.extend(h.map(|h| ("收集记录", h)));
        Ok(r)
    }
    /// The record is by a later program, so nothing new is written to it.
    pub fn later(&self) -> bool { self.record.later || self.who.later }
    pub fn account(&self) -> &str { &self.who.now }
    /// For the log: how much is in it and whose it is, without what.
    pub fn stands(&self) -> String {
        let got = self.record.places.values().filter(|s| s.last().is_some_and(|s| s.0 == "got")).count();
        format!("the record: {got} collected, account {} of {}{}", self.who.now, self.who.all.len(), if self.waits() { ", not known who plays" } else { "" })
    }
    pub fn accounts(&self) -> impl Iterator<Item = &String> { self.who.all.keys() }

    /// Whether nobody knows who plays, so that what is marked waits. While no number was ever seen there is only one who can.
    fn waits(&self) -> bool { !self.sure && !unread(&self.who) }
    /// Another may play from now on: the game was closed, or its world was left and entered again. Until his number is there nothing is
    /// marked for the one before, and what was marked while nobody was read is not his either: it is kept for the only one there is, or is nobody's
    /// if there are several or another number was seen meanwhile. Whether something is nobody's now.
    pub fn unsure(&mut self) -> bool {
        self.sure = false;
        if !self.waits() { return false }
        let other = self.heard.take().is_some_and(|h| h.who.as_ref() != Some(&self.who.now));
        if self.who.waits.is_empty() { return false }
        let nobodys = self.who.change().over(other);
        self.nobodys += nobodys;
        nobodys > 0
    }
    /// The accounts with this number, first the one that it was read for here. Several, if he was known in another folder too.
    fn whose(&self, number: &str) -> Vec<String> {
        let own = summed(&self.who.salt, number);
        let here = self.who.all.iter().filter(|a| a.1.as_ref() == Some(&own)).map(|a| a.0);
        let came = self.who.came.iter().filter(|c| c.sum.as_ref().is_some_and(|s| *s == summed(&c.salt, number))).map(|c| &c.is);
        let mut all: Vec<String> = vec![];
        for a in here.chain(came) { if !all.contains(a) { all.push(a.clone()); } }
        all
    }
    /// All that is known of the account that plays.
    pub fn all(&self) -> Value {
        let mut r = Record { places: self.record.places.clone(), rest: Map::new() };
        for (id, s) in self.who.earlier.iter().chain(&self.who.waits) { put(&mut r.places, id.clone(), s.clone()); }
        let elsewhere: BTreeSet<&String> = self.others.values().flat_map(|o| &o.0).filter(|i| !r.places.contains_key(*i)).collect();
        json!({ "account": self.who.now, "sure": !self.waits(), "places": r.places, "elsewhere": elsewhere })
    }
    /// Whether the last that is known of it is that he has not collected it.
    pub fn not_got(&self, id: &str) -> bool { self.record.places.get(id).and_then(|s| s.last()).is_some_and(|s| ["left", "none"].contains(&s.0.as_str())) }
    /// Whether he has collected it at that time or later, and not taken that back.
    pub fn got_since(&self, id: &str, at: u64) -> bool { self.record.places.get(id).and_then(|s| s.last()).is_some_and(|s| s.0 == "got" && s.1 >= at) }
    pub fn mark(&mut self, all: Vec<(String, Step)>) -> Result<(), String> {
        if let Some(bad) = all.iter().find(|a| a.0.is_empty() || a.0.len() > 200) { return Err(format!("\"{}\" is no id", bad.0.chars().take(40).collect::<String>())) }
        if self.record.places.len() + all.len() > MOST { return Err(format!("more than {MOST} places")) }
        if self.waits() { self.who.change().waits.extend(all); return Ok(()) }
        self.stirred = true;
        let r = self.record.change();
        for (id, s) in all { put(&mut r.places, id, s); }
        Ok(())
    }

    /// What the game shows of the account that plays.
    pub fn seen(&mut self, now: u64, text: &str) -> Result<Turn, String> {
        let sum = summed(&self.who.salt, text);
        // Another number than a moment ago: from here on it may be somebody else who collects.
        if self.heard.as_ref().is_none_or(|h| h.sum != sum) { (self.sure, self.heard) = (false, Some(Heard { sum: sum.clone(), who: self.whose(text).into_iter().next(), since: now, times: 0 })); }
        let first = unread(&self.who);
        let Some(h) = &mut self.heard else { return Ok(Turn::Nothing) };
        h.times += 1;
        let least = if first { FIRST } else { TWICE };
        if h.times < least.0 || now < h.since + least.1 { return Ok(Turn::Nothing) }
        let mut all = self.whose(text).into_iter();
        // The first that is ever seen is he whose the record always was.
        let to = match all.next() { Some(a) => a, None if first => self.who.now.clone(), None => free(&self.who, &self.me) };
        if self.who.all.get(&to).is_none_or(|s| s.as_ref() != Some(&sum)) { self.who.change().all.insert(to.clone(), Some(sum)); }
        let other = to != self.who.now;
        if other {
            let r = self.of(&to)?;
            save(&mut self.record)?;
            self.others.remove(&to);
            self.others.insert(self.who.now.clone(), number(&self.record));
            self.record = r;
            let w = self.who.change();
            w.now = to;
            // That was for the one who was alone here.
            self.nobodys += std::mem::take(&mut w.earlier).len();
        }
        let was = std::mem::replace(&mut self.sure, true);
        if let Some((salt, _)) = &self.signed { let s = summed(salt, text); if self.who.there.sums.get(&self.who.now) != Some(&s) { let w = self.who.change(); w.there.sums.insert(w.now.clone(), s); self.stirred = true; } }
        self.stirred |= !was || other;
        if !self.who.waits.is_empty() || !self.who.earlier.is_empty() {
            let w = self.who.change();
            let (earlier, waits) = (std::mem::take(&mut w.earlier), std::mem::take(&mut w.waits));
            let r = self.record.change();
            for (id, s) in earlier.into_iter().chain(waits) { put(&mut r.places, id, s); }
        }
        if other { return Ok(Turn::Other) }
        if !was { return Ok(Turn::Sure) }
        // Only at the next reading, and one at a time: where that fails it is known all the same who plays, and it is tried again.
        let Some(a) = all.next() else { return Ok(Turn::Nothing) };
        self.is_too(&a)?;
        Ok(Turn::More)
    }
    /// `a` is the one who plays, too: what is in its record is in his from now on, and `a` is no more.
    fn is_too(&mut self, a: &str) -> Result<(), String> {
        let from = self.of(a)?;
        if from.later || self.later() { return Err(LATER.into()) }
        // Where it is to be comes first, then that they are one: broken off in between, it is there twice and not gone. The file of `a` stays, so
        // nobody else is called so.
        join(&mut self.record.change().places, &from.places);
        save(&mut self.record)?;
        self.others.remove(a);
        let w = self.who.change();
        let now = w.now.clone();
        w.all.remove(a);
        let at = w.named.remove(a).unwrap_or(0);
        if let Some(n) = w.names.remove(a) && !w.names.contains_key(&now) { w.names.insert(now.clone(), n); w.named.insert(now.clone(), at); }
        for c in w.came.iter_mut().filter(|c| c.is == a) { c.is = now.clone(); }
        for l in w.there.all.values_mut().filter(|l| l.is == a) { l.is = now.clone(); }
        w.there.sums.remove(a);
        self.stirred = true;
        Ok(())
    }

    /// Gives all of one record to another account: the game's sign was misread, or he says whose it is.
    pub fn hand_over(&mut self, from: &str, to: &str, now: u64) -> Result<(), String> {
        if from == to || !self.who.all.contains_key(from) || !self.who.all.contains_key(to) { return Err(format!("no account \"{from}\" or \"{to}\"")) }
        save(&mut self.record)?;
        let (mut a, mut b) = (self.of(from)?, self.of(to)?);
        if a.later || b.later { return Err(LATER.into()) }
        // How it was comes first, then where it is to be, then away from where it was: broken off in between, it is there twice and not gone.
        *self.handed.change() = Handed { at: now.max(1), from: from.into(), to: to.into(), his: a.places.clone(), others: b.places.clone(), rest: Map::new() };
        save(&mut self.handed)?;
        join(&mut b.change().places, &a.places);
        save(&mut b)?;
        a.change().places.clear();
        save(&mut a)?;
        self.put_back([(from, a), (to, b)]);
        self.turned(&[from]);
        Ok(())
    }
    /// Takes that back. What came since stays with the one who has got it.
    pub fn take_back(&mut self, now: u64) -> Result<(), String> {
        if !self.can_take_back(now) { return Err("nothing to take back".into()) }
        save(&mut self.record)?;
        let (from, to) = (self.handed.from.clone(), self.handed.to.clone());
        let (mut a, mut b) = (self.of(&from)?, self.of(&to)?);
        if a.later || b.later { return Err(LATER.into()) }
        let mut his = self.handed.his.clone();
        join(&mut his, &a.places);
        let mut others = self.handed.others.clone();
        for (id, steps) in &b.places {
            let given = self.handed.his.get(id).map(Vec::as_slice).unwrap_or_default();
            let new: Vec<Step> = steps.iter().filter(|s| !given.contains(s)).cloned().collect();
            if !new.is_empty() { let all = others.entry(id.clone()).or_default(); *all = both(all, &new); }
        }
        a.change().places = his;
        save(&mut a)?;
        b.change().places = others;
        save(&mut b)?;
        self.put_back([(from.as_str(), a), (to.as_str(), b)]);
        self.turned(&[&from, &to]);
        *self.handed.change() = Handed::default();
        save(&mut self.handed)
    }
    fn can_take_back(&self, now: u64) -> bool { self.handed.at > 0 && now < self.handed.at + BACK_MS && [&self.handed.from, &self.handed.to].iter().all(|a| self.who.all.contains_key(*a)) }
    fn put_back(&mut self, all: [(&str, Kept<Record>); 2]) {
        for (a, r) in all { if self.who.now == a { self.record = r; } else { self.others.insert(a.into(), number(&r)); } }
    }
    /// Of these something was taken away: his other devices take them as they are here.
    fn turned(&mut self, all: &[&str]) {
        for l in self.who.change().there.all.values_mut().filter(|l| all.contains(&l.is.as_str())) { l.turn += 1; }
        self.stirred = true;
    }

    // ---- his other devices

    /// Whether anything was ever collected in this game.
    pub fn any(me: &Me) -> bool { !me.names("record").is_empty() }
    /// The same again changes nothing.
    pub fn signs(&mut self, vault: &str) { if self.signed.as_ref().is_none_or(|s| s.1 != crate::commons::keyed(vault, "who")[..16]) { self.sign(Some(vault)); } }
    /// He is signed in, with the key that all his devices have; nothing: he is not.
    pub fn sign(&mut self, vault: Option<&str>) {
        self.signed = vault.map(|v| (crate::commons::keyed(v, "accounts"), crate::commons::keyed(v, "who")[..16].to_string()));
        // What another has is nothing to this one.
        if let Some((_, of)) = &self.signed && self.who.there.of != *of { self.who.change().there = There { of: of.clone(), ..There::default() }; }
        self.stirred = true;
    }
    /// Lays what is here together with what lies there, and what was done last of a place holds. `same`: what he has answered.
    pub fn meet(&mut self, mut all: Meeting, same: Option<bool>) -> Result<Met, String> {
        let Some((salt, _)) = self.signed.clone() else { return Err("he is not signed in".into()) };
        if all.form > FORM || self.later() { return Err(LATER.into()) }
        if all.accounts.len() > PEOPLE || all.accounts.values().any(|a| a.places.len() > MOST) { return Err("more than anybody collects".into()) }
        all.form = FORM;
        let was = self.who.there.all.clone();
        let mut link = was.clone();
        // One that is gone there, because all was deleted, begins anew.
        link.retain(|id, _| all.accounts.contains_key(id));
        let full = |r: &Records, a: &String| if *a == r.who.now { !r.record.places.is_empty() } else { r.others.get(a).is_some_and(|o| !o.0.is_empty()) };
        let got = |p: &Places| p.values().filter(|s| s.last().is_some_and(|s| s.0 == "got")).count();
        let here: Vec<String> = self.who.all.keys().filter(|a| full(self, a) || **a == self.who.now).cloned().collect();
        let sums = self.who.there.sums.clone();
        // By the game's own number, as both have read it.
        for (id, s) in &all.accounts { if !link.contains_key(id) && let Some(a) = s.sum.as_ref().and_then(|s| sums.iter().find(|o| o.1 == s)) { link.insert(id.clone(), Link { is: a.0.clone(), turn: s.turn }); } }
        let free_there: Vec<String> = all.accounts.keys().filter(|i| !link.contains_key(*i)).cloned().collect();
        let alone: Vec<String> = here.iter().filter(|a| !link.values().any(|l| l.is == **a)).cloned().collect();
        // Somebody of whom nothing is known here yet is who played last there. Where both have something, only he knows.
        if let ([a], false) = (&alone[..], free_there.is_empty()) && here.len() == 1 {
            let last = free_there.iter().max_by_key(|i| all.accounts[*i].places.values().filter_map(|s| s.last()).map(|s| s.1).max()).cloned().unwrap_or_default();
            let there = &all.accounts[&last];
            let other = there.sum.is_some() && sums.contains_key(a);
            if !full(self, a) && !sums.contains_key(a) { link.insert(last, Link { is: a.clone(), turn: there.turn }); }
            else if free_there.len() == 1 && !other && !self.who.there.apart {
                match same {
                    _ if there.places.is_empty() => { link.insert(last, Link { is: a.clone(), turn: there.turn }); }
                    Some(true) => { link.insert(last, Link { is: a.clone(), turn: there.turn }); }
                    Some(false) => self.who.change().there.apart = true,
                    None => return Ok(Met::Ask(number(&self.record).1, got(&there.places))),
                }
            }
        }
        // The others of there are accounts here too, known by the same number once it is read.
        for id in all.accounts.keys().filter(|i| !link.contains_key(*i)).cloned().collect::<Vec<_>>() {
            let a = free(&self.who, &self.me);
            self.who.change().all.insert(a.clone(), None);
            self.others.insert(a.clone(), Default::default());
            link.insert(id.clone(), Link { is: a, turn: all.accounts[&id].turn });
        }
        // And those of here are there. Of several without a number nobody could tell which one is which.
        for a in &here { if !link.values().any(|l| l.is == *a) && full(self, a) && (here.len() == 1 || sums.contains_key(a)) { let i = id(); all.accounts.insert(i.clone(), Shared::default()); link.insert(i, Link { is: a.clone(), turn: 0 }); } }
        for (id, l) in &link { if let Some(s) = all.accounts[id].sum.clone() && !self.who.came.iter().any(|c| c.salt == salt && c.id == *id) { self.who.change().came.push(Came { salt: salt.clone(), id: id.clone(), sum: Some(s), is: l.is.clone() }); } }
        // Who they are comes first, as in `bring`.
        if serde_json::to_value(&link).ok() != serde_json::to_value(&was).ok() { self.who.change().there.all = link.clone(); }
        save(&mut self.who)?;
        let mut new = false;
        for a in link.values().map(|l| l.is.clone()).collect::<BTreeSet<_>>() {
            let now = a == self.who.now;
            let mut other = if now { None } else { Some(self.of(&a)?) };
            let mut mine = other.as_ref().unwrap_or(&self.record).places.clone();
            let ids: Vec<&String> = link.iter().filter(|l| l.1.is == a).map(|l| l.0).collect();
            for id in &ids {
                let (s, turn) = (&all.accounts[*id], link[*id].turn);
                if s.turn > turn { mine = s.places.clone(); } else if s.turn == turn { join(&mut mine, &s.places); }
            }
            let turn = ids.iter().map(|i| all.accounts[*i].turn.max(link[*i].turn)).max().unwrap_or(0);
            let r = other.as_mut().unwrap_or(&mut self.record);
            if r.places != mine { r.change().places = mine.clone(); save(r)?; new = true; }
            if let Some(r) = other { self.others.insert(a.clone(), number(&r)); }
            // Of two names the later one, and of two numbers the same on every device, or they would write over each other for ever.
            let called = (self.who.named.get(&a).copied().unwrap_or(0), self.who.names.get(&a).cloned());
            let (named, name) = ids.iter().map(|i| (all.accounts[*i].named, all.accounts[*i].name.clone())).chain([called.clone()]).max().unwrap_or_default();
            if (named, &name) != (called.0, &called.1) { let w = self.who.change(); w.named.insert(a.clone(), named); if let Some(n) = &name { w.names.insert(a.clone(), n.clone()); } else { w.names.remove(&a); } new = true; }
            let sum = ids.iter().map(|i| all.accounts[*i].sum.clone()).chain([sums.get(&a).cloned()]).max().flatten();
            for id in ids {
                if let Some(l) = self.who.there.all.get(id) && l.turn != turn { self.who.change().there.all.insert(id.clone(), Link { is: a.clone(), turn }); }
                if let Some(s) = all.accounts.get_mut(id) { *s = Shared { sum: sum.clone(), name: name.clone(), named, turn, places: mine.clone() }; }
            }
        }
        save(&mut self.who)?;
        self.stirred = false;
        Ok(Met::Done { new, all })
    }

    /// What he calls it; nothing: as it was called before.
    pub fn name(&mut self, account: &str, name: &str, now: u64) -> Result<(), String> {
        if !self.who.all.contains_key(account) { return Err(format!("no account \"{account}\"")) }
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(NAME).collect();
        let w = self.who.change();
        if name.is_empty() { w.names.remove(account); } else { w.names.insert(account.into(), name); }
        w.named.insert(account.into(), now);
        self.stirred = true;
        Ok(())
    }
    /// Whose records there are, for the page: those with something in it, and his who plays. Nothing if there is only that one.
    pub fn people(&self, now: u64) -> Value {
        let back = self.can_take_back(now);
        let mut all: Vec<(&String, usize)> = self.others.iter().filter(|o| !o.1.0.is_empty()).map(|(a, n)| (a, n.1)).chain([(&self.who.now, number(&self.record).1)]).collect();
        if all.len() < 2 && !back { return Value::Null }
        all.sort_by_key(|a| (a.0.len(), a.0));
        json!({ "now": self.who.now, "back": back.then_some(&self.handed.to), "all": all.iter().map(|(a, n)| json!({ "id": a, "name": self.who.names.get(*a).cloned().unwrap_or_else(|| format!("账号 {}", a.trim_start_matches('a'))), "number": n })).collect::<Vec<_>>() })
    }

    /// First what is in the records, then who waits for them.
    pub fn take(&mut self) -> impl Iterator<Item = Page> { [self.record.take(), self.who.take(), self.handed.take()].into_iter().flatten() }
    pub fn has(&self, p: &Page) -> bool { self.record.has(p) || self.who.has(p) || self.handed.has(p) }
    pub fn again(&mut self, p: &Page) { self.record.again(p); self.who.again(p); self.handed.again(p); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me(name: &str) -> Me {
        let d = std::env::temp_dir().join(format!("buoy-record-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Me::new(&d.join("games/silver"))
    }
    fn open(m: &Me) -> Records { let (r, said) = Records::open(m.clone()).unwrap(); assert!(said.is_empty(), "{said:?}"); r }
    fn write(r: &mut Records) { for p in r.take() { p.write().unwrap(); } }
    fn step(w: &str, at: u64) -> Step { (w.into(), at, "player".into()) }
    /// What was last of each.
    fn last(r: &Records) -> String { r.all()["places"].as_object().unwrap().iter().map(|(i, s)| format!("{i} {}", s.as_array().unwrap().last().unwrap()[0].as_str().unwrap())).collect::<Vec<_>>().join(", ") }
    /// Whether another record holds after this.
    fn other(r: &mut Records, now: u64, who: &str) -> bool { r.seen(now, who).unwrap() == Turn::Other }
    /// Read again and again, a second apart.
    fn plays(r: &mut Records, now: u64, who: &str) -> bool { assert!(!other(r, now, who) && !other(r, now + 100, who)); other(r, now + 1000, who) }
    /// The first of all, who has to be there for longer.
    fn first(r: &mut Records, who: &str) { for t in [0, 1000, 20_000] { assert_eq!(r.seen(t, who).unwrap(), Turn::Nothing); } assert_eq!(r.seen(40_000, who).unwrap(), Turn::Sure); }

    #[test]
    fn steps_stay_and_the_same_again_is_one() {
        let m = me("steps");
        let mut r = open(&m);
        for (w, t) in [("got", 1), ("got", 5), ("left", 6), ("later", 7)] { r.mark(vec![("p".into(), step(w, t))]).unwrap(); }
        write(&mut r);
        let mut r = open(&m);
        assert_eq!(r.all()["places"]["p"], json!([["got", 5, "player"], ["left", 6, "player"], ["later", 7, "player"]]));
        for t in 0..20 { r.mark(vec![("p".into(), step(["got", "left"][t % 2], t as u64))]).unwrap(); }
        assert_eq!(r.all()["places"]["p"].as_array().unwrap().len(), STEPS);
        assert!(r.mark(vec![("".into(), step("got", 0))]).is_err());
    }

    /// He starts the program, it takes his record from a backup and ends before he has collected anything more.
    #[test]
    fn what_came_from_a_backup_stays_at_the_next_start() {
        let m = me("back");
        let mut r = open(&m);
        r.mark(vec![("p".into(), step("got", 1))]).unwrap();
        write(&mut r);
        assert!(m.back_up(1).unwrap().0);
        for f in ["record/a1.json", "record/a1.old", "accounts.json", "accounts.old"] { let _ = std::fs::remove_file(m.at(f)); }
        let (r, said) = Records::open(m.clone()).unwrap();
        assert_eq!((last(&r), said.len()), ("p got".into(), 2));
        drop(r);
        std::fs::remove_dir_all(&m.backups).unwrap();
        assert_eq!(last(&open(&m)), "p got");
    }

    #[test]
    fn each_account_has_its_own_and_the_first_keeps_what_was_there() {
        let m = me("accounts");
        let mut r = open(&m);
        r.mark(vec![("old".into(), step("got", 1))]).unwrap();
        // Whoever plays for a moment does not get what was there before.
        assert!(!plays(&mut r, 0, "100000009") && !r.waits());
        first(&mut r, "100000001");
        assert!(r.account() == "a1" && last(&r) == "old got");
        // Misread once: nothing follows.
        assert!(!other(&mut r, 45_000, "100000007") && !other(&mut r, 49_000, "100000001") && r.account() == "a1");
        assert!(plays(&mut r, 50_000, "100000002") && r.account() == "a2" && last(&r).is_empty());
        r.mark(vec![("new".into(), step("got", 2))]).unwrap();
        write(&mut r);
        // The next time nobody knows yet who plays: what is marked waits and is seen meanwhile.
        let mut r = open(&m);
        r.mark(vec![("open".into(), step("got", 3))]).unwrap();
        assert_eq!(last(&r), "new got, open got");
        assert!(plays(&mut r, 0, "100000001") && r.account() == "a1");
        assert_eq!(last(&r), "old got, open got");
        write(&mut r);
        assert!(plays(&mut r, 3000, "100000002") && last(&r) == "new got");
        write(&mut r);
        // The number itself is nowhere.
        for f in ["accounts.json", "record/a1.json", "record/a2.json"] { assert!(!std::fs::read_to_string(m.at(f)).unwrap().contains("10000000")); }
    }

    /// One run: he leaves the world, signs in with the other account, and the first thing that he does there is to take something.
    #[test]
    fn after_a_change_of_account_nothing_is_marked_for_the_old_one() {
        let m = me("change");
        let mut r = open(&m);
        let got = |r: &mut Records, id: &str| r.mark(vec![(id.into(), step("got", 5))]).unwrap();
        first(&mut r, "1");
        got(&mut r, "a");
        // The world is entered again. It is the same one, and what he took meanwhile is his.
        r.unsure();
        got(&mut r, "b");
        assert_eq!(last(&r), "a got, b got");
        assert!(!plays(&mut r, 100_000, "1") && last(&r) == "a got, b got");
        // Only then it is the other one, of whom nobody knew before.
        r.unsure();
        got(&mut r, "c");
        assert!(plays(&mut r, 200_000, "2") && r.account() == "a2" && last(&r) == "c got");
        // And one that is seen without the world having been left.
        assert!(!other(&mut r, 300_000, "1"));
        got(&mut r, "d");
        assert!(other(&mut r, 301_000, "1") && r.account() == "a1" && last(&r) == "a got, b got, d got");
        write(&mut r);
        let mut r = open(&m);
        assert!(plays(&mut r, 0, "2") && last(&r) == "c got");
    }

    /// B collects something and leaves before his number was read, and then A plays: he had all of it.
    #[test]
    fn what_is_marked_unread_goes_to_nobody_who_comes_after() {
        let m = me("unread");
        let mut r = open(&m);
        let got = |r: &mut Records, id: &str| r.mark(vec![(id.into(), step("got", 5))]).unwrap();
        first(&mut r, "1");
        got(&mut r, "a");
        r.unsure();
        assert!(plays(&mut r, 100_000, "2"));
        assert!(!r.unsure());
        got(&mut r, "b");
        // Somebody enters the world anew.
        assert!(r.unsure() && last(&r).is_empty() && r.nobodys == 1);
        got(&mut r, "c");
        assert!(plays(&mut r, 200_000, "1") && last(&r) == "a got, c got");
        // The same over another start.
        r.unsure();
        got(&mut r, "d");
        write(&mut r);
        let mut r = open(&m);
        assert!(!plays(&mut r, 0, "1") && last(&r) == "a got, c got");
    }

    /// He has one account, and it takes long until his number can be read: nothing is lost, also not what a program before this one has left waiting.
    #[test]
    fn who_plays_alone_loses_nothing() {
        let m = me("alone");
        let mut r = open(&m);
        let got = |r: &mut Records, id: &str| r.mark(vec![(id.into(), step("got", 5))]).unwrap();
        first(&mut r, "1");
        write(&mut r);
        let mut v: Value = serde_json::from_slice(&std::fs::read(m.at(ACCOUNTS)).unwrap()).unwrap();
        v["waits"] = json!([["old", ["got", 1, "player"]]]);
        for k in ["earlier", "came"] { v.as_object_mut().unwrap().remove(k); }
        crate::files::put(&m.at(ACCOUNTS), v.to_string().as_bytes()).unwrap();
        let mut r = open(&m);
        got(&mut r, "a");
        assert!(!r.unsure());
        got(&mut r, "b");
        write(&mut r);
        let mut r = open(&m);
        got(&mut r, "c");
        assert_eq!(last(&r), "a got, b got, c got, old got");
        write(&mut r);
        // The same again, but somebody else is read first: only what was marked since he is there is his.
        let copy = me("alone-other");
        crate::files::put(&copy.at(ACCOUNTS), &std::fs::read(m.at(ACCOUNTS)).unwrap()).unwrap();
        assert!(!plays(&mut r, 0, "1") && last(&r) == "a got, b got, c got, old got" && r.nobodys == 0);
        let mut r = open(&copy);
        got(&mut r, "his");
        assert!(plays(&mut r, 0, "2") && last(&r) == "his got" && r.nobodys == 4);
        assert!(plays(&mut r, 5000, "1") && last(&r).is_empty());
        // Another number is seen once, and then he is gone again: that was not the one who was alone here.
        let m = me("alone-seen");
        let mut r = open(&m);
        first(&mut r, "1");
        r.unsure();
        got(&mut r, "x");
        r.seen(50_000, "2").unwrap();
        assert!(r.unsure() && !plays(&mut r, 60_000, "1") && last(&r).is_empty());
    }

    /// The program ran beside itself for once, and what was collected there comes into the folder where all else is.
    #[test]
    fn what_was_collected_in_another_folder_comes_to_him_who_did_it() {
        let (here, there) = (me("bring"), me("bring-from"));
        let got = |r: &mut Records, id: &str, w: &str, at: u64| r.mark(vec![(id.into(), step(w, at))]).unwrap();
        let mut r = open(&here);
        first(&mut r, "1");
        for id in ["a", "both"] { got(&mut r, id, "got", 5); }
        write(&mut r);
        let mut r = open(&there);
        first(&mut r, "1");
        got(&mut r, "b", "got", 9);
        got(&mut r, "both", "left", 9);
        assert!(plays(&mut r, 50_000, "2"));
        got(&mut r, "friend", "got", 9);
        r.unsure();
        got(&mut r, "whose", "got", 9);
        write(&mut r);
        // Also if it broke off before the records were there, and once more.
        bring(&there, &here).unwrap();
        std::fs::remove_file(here.at("record/a2.json")).unwrap();
        for _ in 0..2 { bring(&there, &here).unwrap(); }
        let mut r = open(&here);
        assert_eq!((last(&r).as_str(), r.accounts().count()), ("a got, both got", 4), "until a number is read nobody knows whose it is");
        assert_eq!([0, 100, 1000, 2500, 4000].map(|t| r.seen(t, "1").unwrap()), [Turn::Nothing, Turn::Nothing, Turn::Sure, Turn::More, Turn::Nothing]);
        assert_eq!((last(&r).as_str(), r.accounts().count()), ("a got, b got, both left", 3));
        got(&mut r, "b", "none", 20);
        write(&mut r);
        // What he has taken back since stays so.
        bring(&there, &here).unwrap();
        let mut r = open(&here);
        assert!(!plays(&mut r, 0, "1") && last(&r) == "a got, b none, both left" && r.accounts().count() == 3);
        assert!(plays(&mut r, 5000, "2") && last(&r) == "friend got");
        // What nobody was read for he can still give to somebody.
        let left = r.people(0)["all"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap().to_string()).find(|a| !["a1", r.account()].contains(&a.as_str())).unwrap();
        r.hand_over(&left, "a1", 1).unwrap();
        assert!(plays(&mut r, 9000, "1") && last(&r) == "a got, b none, both left, whose got");
    }

    /// In a game whose number was never read there is one who plays, in whichever folder; and who was read in one of them only is the same too.
    #[test]
    fn where_nobody_was_read_all_is_his() {
        for (name, read, reads) in [("nobody", false, false), ("here", true, false), ("there", false, true)] {
            let (here, there) = (me(&format!("bring-{name}")), me(&format!("bring-{name}-from")));
            for (m, id, reads) in [(&here, "a", read), (&there, "b", reads)] {
                let mut r = open(m);
                if reads { first(&mut r, "1"); }
                r.mark(vec![(id.into(), step("got", 5))]).unwrap();
                write(&mut r);
            }
            bring(&there, &here).unwrap();
            let mut r = open(&here);
            assert_eq!((last(&r).as_str(), r.account(), r.people(0)), ("a got, b got", "a1", Value::Null), "{name}");
            for t in [0, 1000, 20_000, 40_000] { assert_ne!(r.seen(t, "1").unwrap(), Turn::Other, "{name}"); }
            assert_eq!((last(&r).as_str(), r.accounts().count()), ("a got, b got", 1), "{name}");
            assert!(plays(&mut r, 50_000, "2") && last(&r).is_empty(), "{name}");
        }
    }

    #[test]
    fn without_the_list_no_record_is_lost() {
        let m = me("list");
        let mut r = open(&m);
        r.mark(vec![("a".into(), step("got", 1))]).unwrap();
        first(&mut r, "1");
        plays(&mut r, 50_000, "2");
        r.mark(vec![("b".into(), step("got", 1))]).unwrap();
        write(&mut r);
        for f in ["accounts.json", "accounts.old"] { let _ = std::fs::remove_file(m.at(f)); }
        let mut r = open(&m);
        assert_eq!((last(&r).as_str(), r.accounts().cloned().collect::<Vec<_>>().join(" ").as_str()), ("a got", "a1 a2"));
        // Which is whose nobody can tell now, so he begins a new one and is not given another's.
        assert!(plays(&mut r, 0, "2") && r.account() == "a3");
        r.hand_over("a2", "a3", 1).unwrap();
        assert_eq!(last(&r), "b got");
    }

    /// A friend played first and has got all that was there. He gives it to himself, plays on, and finds out that it was the friend's after all.
    #[test]
    fn a_record_can_be_given_to_another_account_and_taken_back() {
        let m = me("hand");
        let mut r = open(&m);
        r.mark(vec![("a".into(), step("got", 1)), ("both".into(), step("got", 9))]).unwrap();
        first(&mut r, "1");
        assert_eq!(r.people(0), Value::Null);
        plays(&mut r, 50_000, "2");
        r.mark(vec![("both".into(), step("left", 5)), ("b".into(), step("later", 5))]).unwrap();
        r.name("a2", " 大号\n", 1).unwrap();
        r.hand_over("a1", "a2", 100).unwrap();
        assert_eq!(last(&r), "a got, b later, both got");
        assert_eq!(r.people(200), json!({ "now": "a2", "back": "a2", "all": [{ "id": "a2", "name": "大号", "number": 2 }] }));
        r.mark(vec![("a".into(), step("none", 150)), ("new".into(), step("got", 150))]).unwrap();
        write(&mut r);
        let mut r = open(&m);
        r.take_back(200).unwrap();
        plays(&mut r, 0, "2");
        assert_eq!(last(&r), "a none, b later, both left, new got");
        assert_eq!(r.people(300), json!({ "now": "a2", "back": null, "all": [{ "id": "a1", "name": "账号 1", "number": 2 }, { "id": "a2", "name": "大号", "number": 1 }] }));
        assert!(plays(&mut r, 5000, "1") && last(&r) == "a got, both got");
        assert!(r.take_back(300).is_err() && r.hand_over("a1", "a1", 1).is_err() && r.hand_over("a1", "a9", 1).is_err());
    }

    // ---- two devices

    fn signed(name: &str) -> Records { let mut r = open(&me(name)); r.sign(Some(&"ab".repeat(32))); r }
    /// Both have met often enough that nothing new comes of it. What lies there then.
    fn agree(all: &mut [&mut Records], mut there: Meeting) -> Meeting {
        for _ in 0..3 { for r in all.iter_mut() { match r.meet(there.clone(), None).unwrap() { Met::Done { all, .. } => there = all, a => panic!("{a:?}") } } }
        for r in all.iter_mut() { assert_eq!(r.meet(there.clone(), None).unwrap(), Met::Done { new: false, all: there.clone() }, "they agree"); }
        there
    }
    fn mark(r: &mut Records, id: &str, w: &str, at: u64) { r.mark(vec![(id.into(), step(w, at))]).unwrap(); }

    #[test]
    fn what_was_done_last_holds_on_both() {
        let (mut pc, mut phone) = (signed("pc"), signed("phone"));
        mark(&mut pc, "a", "got", 1);
        let there = agree(&mut [&mut pc, &mut phone], Meeting::default());
        assert_eq!(last(&phone), "a got");
        // Without a network: he takes one back here, and collects another there, and the same one on both at the same moment.
        mark(&mut pc, "a", "left", 5);
        mark(&mut phone, "a", "got", 4);
        mark(&mut phone, "b", "got", 6);
        for (i, r) in [&mut pc, &mut phone].into_iter().enumerate() { mark(r, "c", ["got", "left"][i], 7); for t in 0..20 { mark(r, "d", ["got", "left"][(t + i) % 2], 10 + 2 * t as u64 + i as u64); } }
        let there = agree(&mut [&mut phone, &mut pc], there);
        assert_eq!((last(&pc), last(&phone)), ("a left, b got, c left, d got".into(), "a left, b got, c left, d got".into()));
        write(&mut phone);
        // The service has lost it all.
        assert_eq!(agree(&mut [&mut pc], Meeting::default()).accounts.values().next().unwrap().places, there.accounts.values().next().unwrap().places);
        assert!(pc.meet(Meeting { form: FORM + 1, ..Meeting::default() }, None).is_err(), "by a later program");
    }

    #[test]
    fn two_names_for_one_account_do_not_chase_each_other() {
        let (mut pc, mut phone) = (signed("name-pc"), signed("name-phone"));
        mark(&mut pc, "a", "got", 1);
        let there = agree(&mut [&mut pc, &mut phone], Meeting::default());
        let now = |r: &Records| r.who.names.get(&r.who.now).cloned();
        for (r, n, at) in [(&mut pc, "大号", 10), (&mut phone, "小号", 20)] { let a = r.who.now.clone(); r.name(&a, n, at).unwrap(); }
        let there = agree(&mut [&mut pc, &mut phone], there);
        assert_eq!((now(&pc), now(&phone)), (Some("小号".into()), Some("小号".into())));
        let a = pc.who.now.clone();
        pc.name(&a, "", 30).unwrap();
        agree(&mut [&mut phone, &mut pc], there);
        assert_eq!((now(&pc), now(&phone)), (None, None), "and one that is taken away stays away");
    }

    #[test]
    fn what_was_marked_while_the_clock_was_wrong_can_be_taken_back() {
        let (mut pc, mut phone) = (signed("clock-pc"), signed("clock-phone"));
        mark(&mut pc, "a", "got", 9_000_000);
        mark(&mut pc, "a", "left", 5);
        agree(&mut [&mut pc, &mut phone], Meeting::default());
        assert_eq!((last(&pc), last(&phone)), ("a left".into(), "a left".into()));
    }

    #[test]
    fn he_says_whether_both_are_one_account() {
        for same in [true, false] {
            let (mut pc, mut phone) = (signed("ask-pc"), signed("ask-phone"));
            mark(&mut pc, "a", "got", 1);
            mark(&mut phone, "b", "got", 2);
            mark(&mut phone, "c", "got", 2);
            let there = agree(&mut [&mut pc], Meeting::default());
            assert_eq!(phone.meet(there.clone(), None).unwrap(), Met::Ask(2, 1));
            assert_eq!(last(&phone), "b got, c got", "until then nothing happens");
            let Met::Done { all, .. } = phone.meet(there, Some(same)).unwrap() else { panic!() };
            agree(&mut [&mut pc, &mut phone], all);
            let other = |r: &Records| r.people(0)["all"].as_array().map_or(1, Vec::len);
            if same { assert_eq!((last(&pc), last(&phone), other(&pc)), ("a got, b got, c got".into(), "a got, b got, c got".into(), 1)); } else { assert_eq!((last(&pc), last(&phone), other(&pc), other(&phone)), ("a got".into(), "b got, c got".into(), 2, 2)); }
        }
    }

    #[test]
    fn accounts_find_each_other_by_the_games_number() {
        let (mut pc, mut phone) = (signed("two-pc"), signed("two-phone"));
        first(&mut pc, "1");
        mark(&mut pc, "a", "got", 1);
        assert!(plays(&mut pc, 50_000, "2"));
        mark(&mut pc, "b", "got", 2);
        // On the phone the other one is read first, who has something there already.
        first(&mut phone, "2");
        mark(&mut phone, "c", "got", 3);
        agree(&mut [&mut pc, &mut phone], Meeting::default());
        assert_eq!((last(&pc), last(&phone)), ("b got, c got".into(), "b got, c got".into()));
        assert!(plays(&mut phone, 60_000, "1") && last(&phone) == "a got" && phone.who.all.len() == 2);
        // Neither the number nor what it could be found by is in what goes there.
        let t = serde_json::to_string(&agree(&mut [&mut phone], Meeting::default())).unwrap();
        assert!(!t.contains(&pc.who.salt) && !t.contains(&phone.who.salt) && !t.contains(&phone.signed.as_ref().unwrap().0));
    }

    #[test]
    fn what_he_gives_to_another_account_does_not_come_back() {
        let (mut pc, mut phone) = (signed("give-pc"), signed("give-phone"));
        first(&mut pc, "1");
        mark(&mut pc, "a", "got", 1);
        assert!(plays(&mut pc, 50_000, "2"));
        mark(&mut pc, "b", "got", 2);
        let there = agree(&mut [&mut pc, &mut phone], Meeting::default());
        pc.hand_over("a1", "a2", 10).unwrap();
        let there = agree(&mut [&mut phone, &mut pc], there);
        assert_eq!(last(&pc), "a got, b got");
        assert_eq!([0, 1000].map(|t| phone.seen(t, "2").unwrap()), [Turn::Nothing, Turn::Sure], "known from the other device");
        assert_eq!(last(&phone), "a got, b got");
        pc.take_back(20).unwrap();
        agree(&mut [&mut phone, &mut pc], there);
        assert_eq!((last(&pc), last(&phone)), ("b got".into(), "b got".into()));
    }
}
