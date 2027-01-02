//! Leads from one collectable place to the next. Knows no game: where the player is and what there is comes as facts.
mod data;
mod ground;
mod laid;
mod line;
mod plan;
mod route;
mod shown;
mod steps;
mod ways;

use buoy::json::{self, Value, json};
use buoy::overlay::{self, Panel};
use buoy::{Area, Corner, Event, Point, Settings, capture, facts, keeping, log, page, store, timer, touch};
use data::{Data, Known, Lamp, Link, Place, Spot, called};
use ground::Ground;
use laid::Laid;
use route::{LOST_MS, Mark, Marked, Route, Undone, View, What};
use shown::Shown;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use ways::Ways;

const POSITION: &str = "position@1";
const MAP: &str = "map@1";
/// The opened map is so many marks wide: of more in one spot one is drawn, and the others when he looks closer.
const ACROSS: f64 = 40.0;
const PLACES: &str = "places@1";
const TAKEN: &str = "taken@1";
const KNOWN: &str = "known@1";
const COUNT: &str = "count@1";
const COLLECTED: &str = "collected@1";
/// The way that the player has laid himself and walks now.
const ROUTE: &str = "route@1";
/// His lamps, and how one gets from one to the other.
const WAYS: &str = "ways@1";
/// The map by which he is found is still being fetched.
const LOADING: &str = "loading@1";
/// To where he is led, and over which lamps.
const LED: &str = "led@1";
/// While the guide is on, whether or not he is led anywhere yet: by this the key for it is called what the next press does.
const LEADS: &str = "collect.leads@1";
/// So many of the last ones others are told.
const LAST: usize = 20;
/// Kept: whether the ground that is not known yet is covered on the opened map.
const VEIL: &str = "veil";
const BAR: Area = Area { origin: Corner::Top, x: -0.21, y: 0.02, w: 0.42, h: 0.18 };
/// The map's photo of it, and below that how it is done.
/// It lies where the program lays what is said there, which the key opens from it.
const PHOTO: Area = Area { origin: Corner::TopRight, x: -0.333, y: 0.14, w: 0.28, h: 0.34 };
/// On a phone the right side is full of the game's buttons; free is what lies between a minimap at the top left and the middle.
const PHOTO_ON_PHONE: Area = Area { origin: Corner::TopLeft, x: 0.43, y: 0.165, w: 0.32, h: 0.34 };
/// Between two redraws while the arrow is still right.
const TEXT_MS: u64 = 240;
/// Degrees: below this the arrow stays, from here on it does not wait.
const ARROW: [f64; 2] = [2.0, 6.0];
/// Who has been away, in a menu or so, is not on the move: so long a position is waited for then.
const WAIT_MS: u64 = 1500;
/// So long he walks without a position before he reads that it is the place: what is only covered or loading is back before that.
const UNKNOWN_MS: u64 = 8000;
const DONE_MS: u64 = 6000;
/// After each that is collected the player is told for so long how many are left.
const COUNT_MS: u64 = 3000;
/// Metres: who has been so far away from a place that he marked and sees its sign when he comes back has not collected it. A sign
/// that is seen for so long is there.
const AWAY: f64 = 60.0;
const STAYS_MS: u64 = 2000;
/// Stops drawn while walking; on the open map all of the district.
const STOPS: usize = 4;
const PHOTOS: usize = 3;
/// A place with several pictures shows each for so long, one after the other.
const LEAF_MS: u64 = 6000;
/// So many of the stops to come the page is told.
const AHEAD: usize = 120;
/// So many the page lists: his log, in which he also takes back those that he has not collected after all.
const RECENT: usize = 5000;
/// Where he collects what.
const PICKS: &str = "picks";
/// The record as this plugin kept it itself until 0.3.14, and how much of that the host's has taken over.
const TAKEN_OVER: &str = "taken-over";
/// The host's name for the first account.
const FIRST: &str = "a1";
const BULK_UNDO: &str = "bulk-undo";
/// What the lamp of free ground is called, and where it is kept.
const SPOT: &str = "spot";
/// All that is collected, for the player to save.
const PROGRESS: &str = "progress.json";
const ROUND: &str = "round";
/// The sign that the player holds on to the order, and where its ids are kept.
const LOCK: &str = "lock.png";
const LOCKED: &str = "locked";
/// Kept: whether he is led.
const LEADING: &str = "leading";
/// The ways he has laid of which he goes only to what he has chosen and has not collected, by their ids.
const LOOSE: &str = "loose";

/// What stands over the game, as it was drawn last: the arrow, what and where it is, and below that how far and what to know of the way.
#[derive(Default, PartialEq)]
struct Bar { turn: Option<f64>, metres: String, name: String, place: String, line: String, arrived: bool, lock: bool, /// He says himself that this step is done.
    next: bool, /// He is not led yet: only the key for it.
    start: bool }
impl Bar { fn says(name: impl Into<String>) -> Bar { Bar { name: name.into(), ..Bar::default() } } }

/// What there is to see and to know of where he is led. From afar one sentence: how he gets there, or where the map has none the most useful
/// thing that players say. Once he is close the map's photo of it, a code, how it is done, whose map says so, and the two most useful things
/// of the players. How much of that he wants, from afar and close by, he says himself: see `Show`. `said`: the place they speak of, how many of their words have room, and how much of the map's own is left out here. All that
/// is said there he reads in the program's window, which its key lays on the game where this stands.
#[derive(Default, PartialEq)]
struct Card { photo: Option<String>, code: String, tips: Vec<String>, by: String, said: Option<(String, u8, u8)> }
/// So many things that players say stand on the card once he is close.
const SAID: u8 = 2;
/// How much of the card stands beside the game by itself: with the map's photo, in words alone, or nothing. He says it once for the way
/// there and once for when he is close; all of it is in the program's window either way.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Show { Photo, Text, Nothing }
impl Show { fn read(v: &str, or: Show) -> Show { match v { "photo" => Show::Photo, "text" => Show::Text, "none" => Show::Nothing, _ => or } } }

/// Once more to all places of a kind in an area that he has marked, because the game counts fewer: which are left, and where he has been in
/// it, with whether that was his by the record. The record stays as it is, unless the game shows that one of them is not collected.
/// An area that he collects in, and which kinds there; one that the map did not have yet is as it is elsewhere.
struct Pick { area: String, kinds: BTreeMap<String, bool> }
impl Pick {
    fn read(v: &Value) -> Option<Pick> { Some(Pick { area: v["area"].as_str()?.into(), kinds: switches(v["kinds"].clone()) }) }
    fn value(&self) -> Value { json!({ "area": self.area, "kinds": self.kinds }) }
}
/// What is to be collected where: for each area which of the `kinds` lists holds there, if any.
struct Wanted { of: Vec<Option<usize>>, kinds: Vec<Vec<bool>> }
impl Wanted {
    fn has(&self, area: usize, kind: usize) -> bool { self.of[area].is_some_and(|i| self.kinds[i][kind]) }
    /// Whether that kind is wanted in any area.
    fn any(&self, kind: usize) -> bool { self.kinds.iter().any(|l| l[kind]) }
}

struct Round { kind: String, area: String, left: BTreeSet<String>, done: BTreeMap<String, bool> }

struct Collect {
    payload: String,
    /// Its file for the page, and what tells it from another one.
    file: (String, String),
    /// The place that the player wants to go to next.
    aim: Option<String>,
    /// Free ground that he wants to go to, as a lamp of his own, kept until he is there.
    spot: Option<Value>,
    way: Value,
    /// What the page wanted to have in order last, and how it comes out.
    sorted: Value,
    data: Rc<Data>,
    /// With the links: those of the map, and his own as they were read last.
    ways: Rc<Ways>,
    joins: String,
    route: Route,
    /// What was told of it last.
    led: Value,
    /// Whether `LEADS` is there.
    leads_said: bool,
    marked: Marked,
    /// Ids, the last one collected at the end; also some that are not on the map.
    got: Vec<String>,
    /// When the latest of them were collected, in Unix milliseconds.
    when: BTreeMap<String, u64>,
    /// Collected once more, after they had grown again, and not told to the host's record yet.
    anew: BTreeSet<String>,
    /// What is his by the record, for each place, without what has grown again. `marked.got` lacks what he goes to once more.
    had: Vec<bool>,
    round: Option<Round>,
    /// The one that has just ended, for his last key in it can be taken back.
    over: Option<Round>,
    /// When the next of them has grown again.
    grown: u64,
    /// Since when this runs, and what it has told others since then of what was collected.
    began: u64,
    last: Value,
    later: BTreeSet<String>,
    /// What the host's record says of each place.
    kept: BTreeMap<String, &'static str>,
    /// Whose record it is, whether that is sure, and that a bulk mark is to be undone as soon as it is.
    account: String,
    sure: bool,
    undoes: bool,
    now: u64,
    /// The player said that they are not collected; that holds against the game until it shows them itself.
    doubt: BTreeSet<String>,
    /// Put back because the game showed them. If they are marked again that holds: the sign may be another's.
    returned: BTreeSet<String>,
    /// Marked since he last was well away from them: their signs may still stand there.
    recent: BTreeSet<String>,
    /// What the game has shown so far of him who plays.
    game: Shown,
    /// Of `taken@1` and `count@1`: those that are said now; those that are still about the account before, until they are taken back; and those whose next
    /// word tells what was so already.
    heard: BTreeSet<&'static str>,
    before: BTreeSet<&'static str>,
    first: BTreeSet<&'static str>,
    /// The areas that he collects in, in the order in which he chose them; with none it is all of the map, and `kinds` says what.
    picks: Vec<Pick>,
    kinds: BTreeMap<String, bool>,
    /// What the game shows as collected is marked without him.
    marks_itself: bool,
    /// How much of the card he wants from afar, and how much close by.
    far: Show, near: Show,
    /// He has pressed start. While he has not, nothing is drawn and the other keys do nothing.
    leading: bool,
    /// Until when he is shown the key for it: once, as he begins to walk.
    offer: Option<u64>,
    walking: bool,
    on_map: bool,
    /// When the position was last known, or began to be waited for.
    seen: u64,
    /// Since when he walks, the map is here and nobody knows where he is.
    blind: Option<u64>,
    done: Option<u64>,
    bar: Option<(Bar, u64)>,
    card: Card,
    /// What the card is about, and since when.
    leafs: (Option<usize>, Option<usize>, u64),
    /// How many are collected, and until when he is told what is left.
    count: (usize, u64),
    marks: BTreeMap<usize, Vec<Mark>>,
    /// What else is seen on the opened map, and on which chart.
    sight: (usize, Vec<Mark>),
    prepared: BTreeSet<String>,
    /// What the files of `told` say, as far as they were asked for; nothing if they are not here.
    said: BTreeMap<String, String>,
    ground: Option<Ground>,
    /// What the game's own signs say of places: true for higher than he is, false for lower.
    high: BTreeMap<String, bool>,
    /// By area, where the game counts other than this record.
    differs: BTreeMap<usize, Vec<Value>>,
    /// For the log: which signs and counts of the game are not believed now, by the reason; and the target that was told last.
    refused: BTreeMap<&'static str, BTreeSet<String>>,
    aimed: Option<String>,
    /// Whether what is not known is to be covered, and whether that is drawn as it is now.
    veil: bool,
    veiled: Option<bool>,
    /// What he chose or marked on the page is not counted yet. Many of these come at once, and some games have 70000 places.
    stale: bool,
    visit: Option<(usize, bool)>,
}

buoy::plugin!(Collect);


fn stored(key: &str) -> Value {
    store::get(key).map_or(Value::Null, |b| json::from_slice(&b).unwrap_or_else(|e| { log(&format!("store {key}: {e}")); Value::Null }))
}
/// How he comes to the next stop of his own way.
fn how(word: &str) -> &'static str { match word { "up" => "往上走", "down" => "往下走", "jump" => "跳下去", "hook" => "用钩爪过去", "door" => "从门进去", "teleport" => "传送过去", _ => "" } }
/// So many characters fit beside the game.
const LONGEST: usize = 90;
/// What stands at this place of a JSON file, in one line, and of a long text its first sentences.
fn word(b: &[u8], at: &str) -> Option<String> {
    let v: Value = json::from_slice(b).ok()?;
    let t = v.pointer(at)?.as_str()?.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("，");
    if t.chars().count() <= LONGEST { return Some(t) }
    let part: String = t.chars().take(LONGEST).collect();
    let end = |of: &[char]| part.char_indices().filter(|(_, c)| of.contains(c)).last().map(|(i, _)| i).filter(|i| *i > part.len() / 3);
    Some(match end(&['。', '；', '！', '？']).or_else(|| end(&['，', '、'])) { Some(i) => part[..i].into(), None => format!("{part}…") })
}
/// How the record has these places now: what the undo of a change to all of them together puts back.
fn as_now<'a>(name: &str, ids: impl Iterator<Item = &'a str>) -> Value {
    let before: Value = json::from_str(&keeping::all()).unwrap_or_default();
    let places: Vec<Value> = ids.map(|id| {
        let s = before["places"][id].as_array().and_then(|all| all.last());
        json!({ "place": id, "state": s.and_then(|s| s[0].as_str()).unwrap_or("none"), "at": s.and_then(|s| s[1].as_u64()).unwrap_or(0), "grounds": s.and_then(|s| s[2].as_str()).unwrap_or("bulk") })
    }).collect();
    json!({ "name": name, "places": places, "account": before["account"], "sure": before["sure"] })
}
/// What a fact says now.
fn said(fact: &str) -> Option<Value> { json::from_str(&facts::read(fact)?.payload).ok() }
fn save(key: &str, v: Value) { if let Err(e) = store::set(key, Some(v.to_string().as_bytes())) { log(&format!("store {key}: {e}")); } }
fn forget(key: &str) { if let Err(e) = store::set(key, None) { log(&format!("store {key}: {e}")); } }
fn show(form: &str, v: &Value) { if let Err(e) = page::show(form, &v.to_string()) { log(&format!("{form}: {e}")); } }
fn words(v: &Value) -> impl Iterator<Item = String> { v.as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)) }
fn switches(v: Value) -> BTreeMap<String, bool> { v.as_object().into_iter().flatten().filter_map(|(k, on)| Some((k.clone(), on.as_bool()?))).collect() }

impl buoy::Plugin for Collect {
    fn start(now: u64, s: Settings) -> Collect {
        let data = Rc::new(Data::default());
        let ways = Rc::new(Ways::new(data.clone(), Default::default()));
        let mut c = Collect {
            payload: String::new(), file: Default::default(), account: String::new(), sure: true, undoes: false, aim: stored("aim").as_str().map(String::from), spot: Some(stored(SPOT)).filter(|s| s["chart"].is_string()), way: Value::Null, sorted: Value::Null, route: Route::new(ways.clone()), ways, joins: String::new(), led: Value::Null, leads_said: false, data, marked: Marked::default(), got: vec![], when: BTreeMap::new(), anew: BTreeSet::new(), had: vec![], round: Round::read(&stored(ROUND)), over: None, grown: u64::MAX, kept: BTreeMap::new(), now, began: now, last: json!({ "last": [] }), later: BTreeSet::new(), doubt: words(&stored("doubt")).collect(),
            returned: BTreeSet::new(), recent: BTreeSet::new(), game: Shown::default(), heard: BTreeSet::new(), before: BTreeSet::new(), first: BTreeSet::new(),
            picks: stored(PICKS).as_array().into_iter().flatten().filter_map(Pick::read).collect(), kinds: switches(stored("kinds")), marks_itself: s.on("taken"), far: Show::read(&s.get("far"), Show::Text), near: Show::read(&s.get("near"), Show::Photo), leading: false, offer: None, walking: false, on_map: false, blind: None, seen: (now + WAIT_MS).saturating_sub(LOST_MS), done: None, bar: None, card: Card::default(), leafs: (None, None, 0), count: (0, 0),
            marks: BTreeMap::new(), sight: Default::default(), prepared: BTreeSet::new(), said: BTreeMap::new(), ground: None, high: BTreeMap::new(), differs: BTreeMap::new(), refused: BTreeMap::new(), aimed: None, veil: stored(VEIL) != json!(false), veiled: None, stale: false, visit: None,
        };
        c.take_over_old();
        c.recall();
        c.leading = c.led_before();
        save(LEADING, json!(c.leading));
        c.load();
        c.ground();
        // It was said before this began.
        if let Some(v) = said(TAKEN) { c.game.know(&v); }
        if let Some(v) = said(COUNT) { c.game.count(&v); }
        if !c.sure { c.first = [TAKEN, COUNT].into(); }
        c.shown(now);
        c.counted(now);
        c.count.0 = c.have();
        c
    }

    fn handle(&mut self, now: u64, events: Vec<Event>) {
        let mut at_once = false;
        self.now = now;
        if now >= self.grown { self.grow(); }
        for e in events {
            at_once |= e.kind != "fact" || e.value == "gone";
            if e.kind != "page" || !["collect", "mark"].contains(&e.id.as_str()) { self.count(); }
            match e.parts() {
                ("fact", PLACES, _) => { self.load(); self.ground(); self.counted(now); }
                ("fact", ROUTE, v) => { if v == "new" { self.end_round(); } self.follow(); self.marked(); }
                ("fact", WAYS, _) => if self.join() { self.route.know(self.ways.clone()) },
                ("fact", KNOWN, _) => self.ground(),
                ("record", _, "sure") => { self.sure = true; if self.take_over_old() { self.other_record(); } self.owns_undo(); if std::mem::take(&mut self.undoes) { self.bulk_undo(); } self.shown(now); self.counted(now); }
                ("record", _, _) => self.other_record(),
                ("fact", TAKEN, "new") => { self.heard.insert(TAKEN); self.shown(now); }
                ("fact", COUNT, "new") => { self.heard.insert(COUNT); self.counted(now); }
                ("fact", TAKEN, _) => self.taken_back(TAKEN),
                ("fact", COUNT, _) => self.taken_back(COUNT),
                ("file", name, "here") => {
                    if self.data.places.is_empty() { self.load(); self.ground(); }
                    self.said.remove(name);
                }
                ("screen", id, v) => {
                    if v == "open" { self.wakes(); }
                    if id.ends_with(":map") { self.on_map = v == "open"; }
                    if id.ends_with(":walking") {
                        (self.walking, self.seen) = (v == "open", (now + WAIT_MS).saturating_sub(LOST_MS));
                        if self.walking && !self.leading && self.offer.is_none() { self.offer = Some(now + DONE_MS); }
                    }
                }
                ("setting", "taken", v) => { self.marks_itself = v == "true"; self.shown(now); self.counted(now); }
                ("setting", "far", v) => self.far = Show::read(v, Show::Text),
                ("setting", "near", v) => self.near = Show::read(v, Show::Photo),
                ("page", "collect", v) => self.choose(v),
                ("page", "mark", v) => self.set(now, v),
                ("page", "round", v) => self.begin_round(v),
                ("page", "bulk", v) => self.bulk(now, v),
                ("page", "clear", v) => self.clear(v),
                ("page", "bulk-undo", _) => self.bulk_undo(),
                ("page", "veil", v) => if let Some(on) = json::from_str::<Value>(v).ok().and_then(|v| v["on"].as_bool()) { self.cover_or_not(on) },
                ("page", "import", v) => self.take_over(v),
                ("page", "order", v) => self.put_in_order(v),
                ("page", "go", v) => { let v: Value = json::from_str(v).unwrap_or_default(); if v["chart"].is_string() { self.lead_to_spot(v) } else { self.lead_to(v["id"].as_str().filter(|i| !i.is_empty()).map(String::from)) } }
                ("page", "lead", v) => if let Some(on) = json::from_str::<Value>(v).ok().and_then(|v| v["on"].as_bool()) { self.start_or_pause(on) },
                ("page", "lock", v) => self.lock(v),
                ("key", "guide", _) => self.start_or_pause(!self.leading),
                ("key", "veil", _) => if self.on_map && self.leading { self.cover_or_not(!self.veil) },
                ("key", key, _) if self.leading => self.key(now, key),
                _ => {}
            }
        }
        self.count();
        self.go(now, at_once);
    }
}

impl Round {
    fn read(v: &Value) -> Option<Round> { Some(Round { kind: v["kind"].as_str()?.into(), area: v["area"].as_str()?.into(), left: words(&v["left"]).collect(), done: BTreeMap::new() }) }
    fn value(&self) -> Value { json!({ "kind": self.kind, "area": self.area, "left": self.left }) }
}

impl Collect {
    /// Whether he was led when this ran last. Who comes from a version that always led goes on as he is used to; who is new here starts it himself.
    fn led_before(&self) -> bool { stored(LEADING).as_bool().unwrap_or(!self.kept.is_empty() || !self.picks.is_empty() || !self.kinds.is_empty()) }
    fn start_or_pause(&mut self, on: bool) {
        // He knows the key now. What there is to say is said again when he starts.
        (self.leading, self.offer, self.done) = (on, Some(self.now), None);
        save(LEADING, json!(on));
    }
    /// `{"on":true,"order":["ids"]}`: from now on in the order that he sees there.
    fn lock(&mut self, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        match v["on"].as_bool() { Some(on) if self.route.laid.is_some() => self.turn(on), Some(true) => self.route.lock(self.places(&v["order"])), Some(false) => self.route.unlock(), None => log(&format!("page lock: {value}")) }
    }
    /// Along every stop of the way that he has laid, or only to what he has chosen and has not collected. Each way keeps what he wants of it.
    fn turn(&mut self, whole: bool) {
        let Some(l) = &mut self.route.laid else { return };
        l.turn(whole);
        let mut loose: BTreeSet<String> = words(&stored(LOOSE)).collect();
        if whole { loose.remove(&l.id); } else { loose.insert(l.id.clone()); }
        save(LOOSE, json!(loose));
        self.marked();
        self.route.chosen();
    }
    /// Those of these ids that are on this map.
    fn places(&self, ids: &Value) -> Vec<usize> {
        let at: BTreeMap<&str, usize> = self.data.places.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        words(ids).filter_map(|id| at.get(id.as_str()).copied()).collect()
    }
    /// The order that he holds on to outlives the program.
    fn keep_order(&mut self) {
        if !std::mem::take(&mut self.route.froze) { return }
        match &self.route.fixed { Some(f) => save(LOCKED, json!(f.iter().map(|&i| self.data.places[i].id.as_str()).collect::<Vec<_>>())), None => forget(LOCKED) }
    }
    /// Time has passed, and some are there again.
    fn grow(&mut self) {
        let had = self.had.clone();
        self.marked();
        self.route.grown(&(0..had.len()).filter(|&i| had[i] && !self.had[i]).collect::<Vec<_>>());
    }
    /// The player wants to go there, whatever else he collects.
    fn lead_to(&mut self, id: Option<String>) {
        self.leave_spot();
        if let Some(l) = id.as_ref().and_then(|id| self.ways.lamps.iter().position(|l| l.id == *id)) { return self.route.lead_to_lamp(l) }
        let place = id.as_ref().and_then(|id| self.data.places.iter().position(|p| p.id == *id));
        self.aim = id.filter(|_| place.is_some());
        save("aim", json!(self.aim));
        if let Some(id) = &self.aim { self.later.remove(id); }
        self.marked();
        self.route.lead_to(place);
    }
    /// To a spot where nothing lies, once: it is a lamp that only he has, and gone when he is there.
    fn lead_to_spot(&mut self, at: Value) {
        self.aim = None;
        save("aim", Value::Null);
        let spot = json!({ "id": SPOT, "chart": at["chart"], "x": at["x"], "y": at["y"], "sign": "eye", "words": "去这里" });
        save(SPOT, spot.clone());
        self.spot = Some(spot);
        self.join_anew();
        self.route.know(self.ways.clone());
        self.on_to_spot();
    }
    /// The page has no order of its own: of a route it says the stops, and of what is left the chart to whose world it belongs.
    fn put_in_order(&mut self, value: &str) {
        let (v, d): (Value, _) = (json::from_str(value).unwrap_or_default(), &self.data);
        let chart = |v: &Value| v["chart"].as_str().and_then(|c| d.chart(c));
        let order = if v["stops"].is_array() { json!(line::order(&v, &self.ways)) } else {
            let all = chart(&v).map_or(vec![], |c| self.route.tour(c, Some(v["again"] == true), d.locate(&v["from"]), v["high"] == true, &self.marked));
            json!(all.into_iter().map(|i| d.places[i].id.as_str()).collect::<Vec<_>>())
        };
        self.sorted = json!({ "ask": v["ask"], "order": order });
    }
    /// The lamp of it; none on a map that does not have its chart.
    fn spot_lamp(&self) -> Option<usize> { self.spot.as_ref()?; self.ways.lamps.iter().position(|l| l.id == SPOT) }
    fn on_to_spot(&mut self) { if let Some(l) = self.spot_lamp() { self.route.lead_to_lamp(l) } }
    fn leave_spot(&mut self) { if self.spot.take().is_some() { forget(SPOT); } }
    /// Where he is led and what comes after that, if it is another way than the page knows.
    fn way_page(&mut self) {
        let order: Vec<&str> = if self.route.here.is_some() { self.route.order.iter().take(AHEAD).map(|&i| self.data.places[i].id.as_str()).collect() } else { vec![] };
        let spot = self.spot.as_ref().filter(|_| self.route.heads_to() == Some(SPOT)).map(|s| json!({ "chart": s["chart"], "x": s["x"], "y": s["y"] }));
        let mut new = json!({ "aim": self.aim.clone().unwrap_or_default(), "order": order, "spot": spot, "leading": self.leading, "locked": self.route.shut(), "costs": { "climb": ways::CLIMB, "floor": ways::FLOOR } });
        if self.sorted.is_object() { new["sorted"] = self.sorted.clone(); }
        if let Some(r) = &self.round { new["round"] = json!({ "kind": r.kind, "area": r.area, "left": self.data.places.iter().filter(|p| !p.gone && r.left.contains(&p.id)).count() }); }
        if new != self.way { show("way@1", &new); self.way = new; }
    }

    /// The progress in a file: what is new in it is added, and nothing taken away.
    fn take_over(&mut self, text: &str) {
        let read = json::from_str::<Value>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string()).and_then(|v| Ok((self.data.collected(&v)?, v)));
        let said = match read {
            Ok((all, v)) => {
                let (before, mut had) = (self.have(), self.got.iter().cloned().collect::<BTreeSet<_>>());
                for id in all { self.later.remove(&id); self.doubt.remove(&id); if had.insert(id.clone()) { self.recent.insert(id.clone()); self.got.push(id); } }
                self.data.clone().renew(&mut self.got, &mut self.when, [&mut self.later, &mut self.doubt, &mut self.returned]);
                self.later.extend(words(&v["laterIds"]).filter(|i| !had.contains(i)));
                forget(BULK_UNDO);
                self.keep("file");
                self.marked();
                match self.have().saturating_sub(before) { 0 => "没有新的，都已收集过".into(), n => format!("已导入 {n} 处") }
            }
            Err(_) => { log(&format!("import, {} bytes: not the progress of this game", text.len())); "这不是这个游戏的收集进度".into() }
        };
        show("said@1", &json!({ "text": said }));
    }
    /// One that he marks on the map of the page, or not.
    fn set(&mut self, now: u64, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let (Some(id), Some(got)) = (v["id"].as_str().map(str::to_string), v["got"].as_bool()) else { return log(&format!("page mark: {value}")) };
        if self.data.places.iter().position(|p| p.id == id).is_none_or(|i| self.marked.got[i] == got) { return }
        if got { if self.visit.as_ref().is_some_and(|v| self.data.places[v.0].id == id) { self.finish_visit("taken"); } self.later.remove(&id); self.doubt.remove(&id); self.recent.insert(id.clone()); self.take(now, vec![id]); }
        else { self.got.retain(|g| *g != id); self.doubt.insert(id); }
        forget(BULK_UNDO);
        self.keep("player");
        self.stale = true;
    }
    /// Marks the chosen places together, so one record change and one undo cover them all: those of an `area`, of several `areas`, or of all floors of the place that has
    /// this `chart`.
    fn bulk(&mut self, now: u64, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let d = self.data.clone();
        let Some((name, own)) = d.part(&v) else { return log(&format!("page bulk: {value}")) };
        let kinds: BTreeSet<String> = words(&v["kinds"]).collect();
        let wants = self.chosen();
        let places: Vec<usize> = d.places.iter().enumerate().filter(|(i, p)| !p.maybe && !self.marked.got[*i] && own[*i] && kinds.contains(&d.kinds[p.kind].id) && wants.has(p.area, p.kind)).map(|(i, _)| i).collect();
        let (again, places): (Vec<usize>, Vec<usize>) = places.into_iter().partition(|&i| self.had[i]);
        if !again.is_empty() { self.take(now, again.into_iter().map(|i| d.places[i].id.clone()).collect()); self.marked(); }
        if places.is_empty() { return }

        let undo = as_now(name, places.iter().map(|&i| d.places[i].id.as_str()));
        let marks: Vec<_> = places.iter().map(|&i| keeping::Step { place: d.places[i].id.clone(), state: "got".into(), at: now, grounds: "bulk".into() }).collect();
        if let Err(e) = keeping::mark(&marks) { return log(&format!("record bulk: {e}")) }
        log(&format!("bulk marked {} places", places.len()));
        save(BULK_UNDO, undo);
        self.take(now, places.into_iter().map(|i| d.places[i].id.clone()).collect());
        self.marked();
    }
    /// What he has collected of the chosen places is not collected any more, as if he had said so of each one on the map: he is led there again,
    /// whatever the game shows. One record change, and the undo is that of marking them together.
    fn clear(&mut self, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let d = self.data.clone();
        let Some((name, own)) = d.part(&v) else { return log(&format!("page clear: {value}")) };
        let kinds: BTreeSet<String> = words(&v["kinds"]).collect();
        let (wants, got): (_, BTreeSet<&str>) = (self.chosen(), self.got.iter().map(String::as_str).collect());
        let ids: BTreeSet<String> = d.places.iter().enumerate().filter(|(i, p)| got.contains(p.id.as_str()) && own[*i] && kinds.contains(&d.kinds[p.kind].id) && wants.has(p.area, p.kind)).map(|(_, p)| p.id.clone()).collect();
        if ids.is_empty() { return }
        let undo = as_now(name, ids.iter().map(String::as_str));
        self.got.retain(|g| !ids.contains(g));
        log(&format!("cleared {} places", ids.len()));
        self.doubt.extend(ids);
        self.keep("player");
        save(BULK_UNDO, undo);
        self.stale = true;
    }
    /// The record is another one, or he has changed it in the window.
    fn other_record(&mut self) {
        let was = std::mem::take(&mut self.account);
        self.take_over_old();
        self.recall();
        (self.stale, self.undoes) = (true, false);
        if self.account == was { self.tell_collected(); return forget(BULK_UNDO) }
        // What the other one has collected today was told when he did it.
        self.began = self.now;
        (self.game, self.before, self.first) = (Shown::default(), self.heard.clone(), [TAKEN, COUNT].into());
        self.differs.clear();
        self.route.forget();
        self.owns_undo();
    }
    /// What was marked together while nobody knew who plays has come to him who does.
    fn owns_undo(&self) {
        let mut undo = stored(BULK_UNDO);
        if undo["sure"] == false { (undo["account"], undo["sure"]) = (json!(self.account), json!(true)); save(BULK_UNDO, undo); }
    }
    /// Restores the states that were there before the last bulk mark, in one record change. Only in the record that has it.
    fn bulk_undo(&mut self) {
        let undo = stored(BULK_UNDO);
        let Some(old) = undo["places"].as_array() else { return };
        self.recall();
        if undo["account"] != self.account.as_str() { return }
        if undo["sure"] == true && !self.sure { self.undoes = true; return }
        let all: Vec<_> = old.iter().filter_map(|s| Some(keeping::Step { place: s["place"].as_str()?.into(), state: s["state"].as_str()?.into(), at: s["at"].as_u64().unwrap_or(0), grounds: s["grounds"].as_str()?.into() })).collect();
        if all.is_empty() { return }
        if let Err(e) = keeping::mark(&all) { return log(&format!("record bulk undo: {e}")) }
        forget(BULK_UNDO);
        log(&format!("bulk undo {} places", all.len()));
        self.recall();
        self.marked();
    }
    fn cover_or_not(&mut self, on: bool) { self.veil = on; save(VEIL, json!(on)); self.map_page(); }
    fn map_page(&self) {
        let (file, version) = &self.file;
        if file.is_empty() || !self.data.charts.iter().any(|c| c.drawn) { return }
        let mut bits = vec![0u8; self.marked.got.len().div_ceil(8)];
        for i in (0..self.marked.got.len()).filter(|&i| self.marked.got[i]) { bits[i / 8] |= 128 >> (i % 8); }
        let ground = self.ground.as_ref().and_then(|_| json::from_str::<Value>(&facts::read(KNOWN)?.payload).ok());
        let mut map = json!({ "file": file, "version": version, "got": buoy::base64(&bits), "ground": ground, "veil": self.veil });
        let until: BTreeMap<&str, u64> = self.data.places.iter().zip(&self.marked.got).filter(|p| *p.1).filter_map(|(p, _)| Some((p.id.as_str(), self.until(p)?))).collect();
        if !until.is_empty() { map["until"] = json!(until); }
        show("map@1", &map);
    }

    /// The plugin stopped, or what it said was about another one. What it says next is no news.
    fn taken_back(&mut self, fact: &'static str) { self.heard.remove(fact); self.before.remove(fact); self.first.insert(fact); }
    /// What the game's plugin says of him who plays. After another one has signed in it takes back what it had said of the one before.
    fn says(&mut self, fact: &'static str) -> Option<Value> {
        if self.before.contains(fact) { return None }
        let v = said(fact)?;
        if self.first.remove(fact) { if fact == TAKEN { self.game.know(&v); } else { self.game.count(&v); } }
        Some(v)
    }
    /// It may have said something of the one before while this slept, and by now another one may play.
    fn wakes(&mut self) {
        if self.plays_still() != Some(false) { return }
        if let Some(v) = self.says(TAKEN) { self.game.know_taken(&v); }
        if let Some(v) = self.says(COUNT) { self.game.count(&v); }
    }
    /// Whether it is sure that he still plays whose record is here. None: it is another one, and a `record` event is on its way.
    fn plays_still(&self) -> Option<bool> { let (account, sure) = buoy::playing(); (account == self.account).then_some(sure) }

    /// What the game itself shows as collected is marked; as long as nobody knows who plays, only what it had not shown before. What it shows as left
    /// although it is marked is put back, see `put_back`. Neither where he marks all himself: then only how high the places lie is taken from it.
    fn shown(&mut self, now: u64) {
        let Some(v) = self.says(TAKEN) else { return };
        self.high = [("above", true), ("below", false)].into_iter().flat_map(|(key, up)| words(&v[key]).map(move |i| (i, up))).collect();
        if !self.marks_itself { return self.game.know(&v) }
        let of = |all: &[bool]| -> BTreeSet<&str> { self.data.places.iter().zip(all).filter(|p| *p.1).map(|p| p.0.id.as_str()).collect() };
        let (had, been) = (of(&self.had), of(&self.marked.got));
        let known: BTreeSet<&str> = self.data.places.iter().map(|p| p.id.as_str()).collect();
        let mut news = self.game.hear(now, &v, &self.got, |i| known.contains(i) && !been.contains(i), |i| had.contains(i) && !self.recent.contains(i) && !self.returned.contains(i));
        if !news.new.is_empty() { match self.plays_still() { Some(true) => {} Some(false) => news.new.retain(|i| news.fresh.contains(i)), None => return } }
        for (id, since) in &news.gone { log(&format!("{} was seen as left for {:.0} s only, so it stays collected", called(id), now.saturating_sub(*since) as f64 / 1000.0)); }
        let of = |all: &mut dyn Iterator<Item = String>| all.map(|i| called(&i)).collect::<BTreeSet<_>>();
        let not = [
            ("seen as taken, but not on this map", of(&mut words(&v["taken"]).filter(|i| !known.contains(i.as_str())))),
            ("seen as taken, but he has said that he does not have it", of(&mut news.new.union(&news.old).filter(|i| self.doubt.contains(*i)).cloned())),
            ("seen as taken, but that was known before he was to go there again", of(&mut news.old.difference(&self.doubt).cloned())),
            ("seen as left, but collected only just now", of(&mut news.left.iter().filter(|i| had.contains(i.as_str()) && self.recent.contains(*i)).cloned())),
            ("seen as left, but marked again after it was put back", of(&mut news.left.iter().filter(|i| had.contains(i.as_str()) && self.returned.contains(*i)).cloned())),
        ];
        let taken: Vec<String> = news.new.difference(&self.doubt).cloned().collect();
        for (why, all) in not { self.refuse(why, all); }
        let doubts = self.doubt.len();
        self.doubt.retain(|d| !news.left.contains(d));
        if taken.is_empty() && self.doubt.len() == doubts { return }
        let places: Vec<usize> = (0..self.data.places.len()).filter(|&i| taken.contains(&self.data.places[i].id)).collect();
        self.finish_if_taken(&places);
        self.route.seen_taken(now, &places);
        for id in &taken { log(&format!("collected {}, the game shows it as taken", called(id))); }
        self.recent.extend(taken.iter().cloned());
        self.take(now, taken);
        forget(BULK_UNDO);
        self.keep("game");
        self.marked();
    }

    /// Where the game says that all of an area are collected, they are. Otherwise only how many are missing is known, not which; the page tells
    /// that. A count of other than as many as are known here means other places, so nothing follows from it. Where it had said so before, those
    /// that he goes to once more are not marked again.
    fn counted(&mut self, now: u64) {
        let Some(v) = self.says(COUNT) else { return };
        let d = self.data.clone();
        let (full, has) = (self.game.count(&v), self.got.iter().map(String::as_str).collect::<BTreeSet<_>>());
        let (mut new, mut differs, mut other) = (Vec::<(usize, bool)>::new(), BTreeMap::<usize, Vec<Value>>::new(), BTreeSet::new());
        for (c, full) in v["counts"].as_array().into_iter().flatten().zip(full) {
            let kinds: BTreeSet<String> = words(&c["kinds"]).collect();
            let (Some(area), Some(got), Some(all)) = (d.areas.iter().position(|a| Some(a.id.as_str()) == c["area"].as_str()), c["got"].as_u64(), c["all"].as_u64()) else { continue };
            let within = d.under(area);
            let of: Vec<usize> = (0..d.places.len()).filter(|&i| !d.places[i].maybe && within[d.places[i].area] && kinds.contains(&d.kinds[d.places[i].kind].id)).collect();
            let number = |of: &mut dyn Iterator<Item = &usize>| of.map(|&i| d.places[i].count as u64).sum::<u64>();
            let there = number(&mut of.iter());
            if there != all || got > all { other.insert(format!("{}: {got} of {all}, on this map {there}", called(&d.areas[area].id))); continue }
            let here = number(&mut of.iter().filter(|&&i| self.had[i]));
            if got == all && self.marks_itself { new.extend(of.into_iter().filter(|&i| !self.marked.got[i] && (full || !has.contains(d.places[i].id.as_str()))).map(|i| (i, full))); }
            else if got != here {
                let names: Vec<&str> = d.kinds.iter().filter(|k| kinds.contains(&k.id)).map(|k| k.name.as_str()).collect();
                let name = match &names[..] { [one] => one.to_string(), _ => d.kinds.iter().find(|k| kinds.contains(&k.id)).map(|k| k.group.clone()).unwrap_or_default() };
                differs.entry(area).or_default().push(json!({ "name": name, "here": here, "game": got }));
            }
        }
        // What it had counted before may be of the one before.
        if !new.is_empty() { match self.plays_still() { Some(true) => {} Some(false) => new.retain(|n| n.1), None => new.clear() } }
        let mut new: Vec<usize> = new.into_iter().map(|n| n.0).collect();
        new.sort_unstable();
        new.dedup();
        self.refuse("counted by the game, but not the same places", other);
        let same = differs == self.differs;
        if !same { for (a, all) in &differs { for v in all { log(&format!("{}: the game counts {} collected, the record {}", called(&d.areas[*a].id), v["game"], v["here"])); } } }
        self.differs = differs;
        if new.is_empty() { if !same { self.pages(); } return }
        log(&format!("collected {}, the game counts all of theirs", new.iter().take(5).map(|&i| called(&d.places[i].id)).chain((new.len() > 5).then(|| format!("{} more", new.len() - 5))).collect::<Vec<_>>().join(", ")));
        self.finish_if_taken(&new);
        self.route.seen_taken(now, &new);
        let new: Vec<String> = new.into_iter().map(|i| d.places[i].id.clone()).collect();
        self.recent.extend(new.iter().cloned());
        self.take(now, new);
        forget(BULK_UNDO);
        self.keep("count");
        self.marked();
    }

    /// What the game shows and is not believed goes to the log, each once for as long as it is so.
    fn refuse(&mut self, why: &'static str, all: BTreeSet<String>) {
        let old = self.refused.insert(why, all).unwrap_or_default();
        let new: Vec<&str> = self.refused[why].difference(&old).map(String::as_str).collect();
        if !new.is_empty() { log(&format!("{why}: {}{}", new[..new.len().min(5)].join(", "), if new.len() > 5 { format!(" and {} more", new.len() - 5) } else { String::new() })); }
    }

    /// He has come back to places that are marked, and there are their signs: they were marked by mistake.
    fn put_back(&mut self, now: u64, here: Option<&Spot>) {
        let d = self.data.clone();
        if let Some(here) = here && !self.recent.is_empty() { self.recent.retain(|r| d.places.iter().any(|p| p.id == *r && d.away(here, &p.at) <= AWAY)); }
        if self.game.signs.is_empty() { return }
        let places: Vec<usize> = (0..d.places.len()).filter(|&i| self.had[i] && self.game.signs.get(&d.places[i].id).is_some_and(|since| now >= since + STAYS_MS)).collect();
        if places.is_empty() { return }
        for id in places.iter().map(|&i| &d.places[i].id) { log(&format!("not collected after all, its sign stands there: {}", called(id))); self.game.signs.remove(id); self.got.retain(|g| g != id); self.returned.insert(id.clone()); }
        forget(BULK_UNDO);
        self.keep("game");
        self.marked();
        self.route.put_back(now, &places.into_iter().filter(|&i| self.marked.left(i)).collect::<Vec<_>>());
    }

    fn load(&mut self) {
        let Some(fact) = facts::read(PLACES) else { self.file = Default::default(); return self.know(String::new(), Data::default()) };
        if fact.payload == self.payload && !self.data.places.is_empty() { return; }
        let read = || -> Result<_, String> {
            let v: Value = json::from_str(&fact.payload).map_err(|e| e.to_string())?;
            let (file, version) = (v["file"].as_str().ok_or("no `file`")?, v["version"].as_str().unwrap_or_default());
            Ok(((file.into(), version.into()), store::file(file).and_then(|b| Data::read(&b)).map_err(|e| format!("{file}: {e}"))?))
        };
        match read() {
            Ok((file, d)) => { self.file = file; self.know(fact.payload, d) }
            Err(e) => { log(&e); self.file = Default::default(); self.know(String::new(), Data::default()) }
        }
    }
    fn know(&mut self, payload: String, d: Data) {
        self.keep_order();
        // Its number means another place from here on.
        self.finish_visit("missed");
        self.mark(vec![]);
        (self.payload, self.data) = (payload, Rc::new(d));
        if self.data.renew(&mut self.got, &mut self.when, [&mut self.later, &mut self.doubt, &mut self.returned]) { log("the record names its places anew"); forget(BULK_UNDO); self.keep("before"); }
        self.joins.clear();
        self.ways = Rc::new(Ways::new(self.data.clone(), Default::default()));
        self.join_anew();
        self.route = Route::new(self.ways.clone());
        // An empty one is made as soon as it is known where he is; one of which this map has nothing waits for its own map.
        let locked = stored(LOCKED);
        let order = self.places(&locked);
        if !order.is_empty() || locked.as_array().is_some_and(|l| l.is_empty()) { self.route.fixed = Some(order); }
        self.picks_before();
        self.picks_anew();
        self.follow();
        self.marked();
        self.route.lead_to(self.aim.as_ref().and_then(|a| self.data.places.iter().position(|p| p.id == *a)).filter(|&i| self.marked.left(i)));
        self.on_to_spot();
    }

    /// Whether his lamps and links are others than before. A file that cannot be read changes nothing.
    fn join(&mut self) -> bool {
        let new = facts::read(WAYS).map(|f| f.payload).unwrap_or_default();
        new != self.joins && self.join_with(new)
    }
    fn join_anew(&mut self) { let new = facts::read(WAYS).map(|f| f.payload).unwrap_or_default(); self.join_with(new); }
    fn join_with(&mut self, new: String) -> bool {
        let read = || -> Result<(Vec<Lamp>, Vec<Link>), String> {
            if new.is_empty() { return Ok(Default::default()) }
            let of = |b: &[u8]| json::from_slice::<Value>(b).map_err(|e| e.to_string());
            let v = of(&store::file(of(new.as_bytes())?["file"].as_str().ok_or("no `file`")?)?)?;
            Ok(self.data.laid(&v["lamps"], &v["ways"]))
        };
        match read() {
            Ok(mut more) => { more.0.extend(self.spot.iter().flat_map(|s| self.data.joins(&Value::from(vec![s.clone()]), &Value::Null).0)); self.ways = Rc::new(Ways::new(self.data.clone(), more)); self.joins = new; true }
            Err(e) => { log(&format!("{WAYS}: {e}")); false }
        }
    }
    /// Others are told of the way that he is on: whoever keeps ways has to know whether this one helped.
    fn lead_told(&mut self) {
        if self.leads_said != self.leading {
            if let Err(e) = facts::publish(LEADS, self.leading.then_some("{}"), false) { log(&format!("{LEADS}: {e}")); }
            self.leads_said = self.leading;
        }
        let to = self.route.heads_to().filter(|_| self.leading);
        let way = self.route.ahead().next().and_then(|n| self.ways.id(n).split_once('#').and_then(|(_, rest)| rest.rsplit_once('/').map(|p| p.0)));
        let new = to.map_or(Value::Null, |to| {
            let mut v = json!({ "to": to, "locked": self.route.locked(), "lamps": self.route.ahead().filter_map(|n| self.ways.id(n).split('#').next().filter(|i| !i.is_empty())).collect::<Vec<_>>() });
            if let Some(way) = way { v["way"] = json!(way); }
            v
        });
        if new == self.led { return }
        if let Err(e) = facts::publish(LED, (!new.is_null()).then(|| new.to_string()).as_deref(), false) { log(&format!("{LED}: {e}")); }
        self.led = new;
    }

    fn follow(&mut self) {
        // His own way waits until he has been everywhere once more.
        let new = facts::read(ROUTE).filter(|_| self.round.is_none()).and_then(|f| json::from_str::<Value>(&f.payload).ok()).and_then(|v| Laid::read(&v, &self.ways)).map(|mut l| { l.turn(!words(&stored(LOOSE)).any(|i| i == l.id)); l });
        if new.is_some() || self.route.laid.is_some() { self.route.follow(new); }
    }

    fn ground(&mut self) {
        let new = facts::read(KNOWN).and_then(|f| json::from_str(&f.payload).ok()).and_then(|v| Ground::read(&v, &self.data));
        if new == self.ground { return }
        if let Some(old) = &self.ground && new.as_ref().is_none_or(|n| n.chart != old.chart) { overlay::veil("unknown", &old.chart, Point { x: 0.0, y: 0.0 }, 1.0, 1, &[]); }
        (self.ground, self.veiled) = (new, None);
        self.map_page();
    }
    /// It is drawn anew only while the map is open: every few steps some more is known.
    fn cover(&mut self) {
        let on = self.veil && self.leading;
        let Some(g) = self.ground.as_ref().filter(|_| self.on_map && self.veiled != Some(on)) else { return };
        overlay::veil("unknown", &g.chart, Point { x: g.x, y: g.y }, g.cell, g.wide as u32, &if on { g.veil() } else { vec![] });
        self.veiled = Some(on);
    }

    /// They are his now, also those that he had before and that have grown again since.
    fn take(&mut self, now: u64, ids: Vec<String>) {
        let ids = self.been(ids);
        let new: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        self.got.retain(|g| !new.contains(g.as_str()));
        for id in ids {
            self.later.remove(&id);
            self.doubt.remove(&id);
            if self.kept.get(&id) == Some(&"got") { self.anew.insert(id.clone()); }
            self.when.insert(id.clone(), now);
            self.got.push(id);
        }
    }
    /// Those that he was only to go to once more are behind him; what is left are new ones.
    fn been(&mut self, ids: Vec<String>) -> Vec<String> {
        let Some(r) = &mut self.round else { return ids };
        let got: BTreeSet<&String> = self.got.iter().collect();
        let new = ids.into_iter().filter(|i| {
            if !r.left.remove(i) { return true }
            let had = got.contains(i);
            r.done.insert(i.clone(), had);
            self.later.remove(i);
            !had
        }).collect();
        save(ROUND, r.value());
        new
    }
    /// He has to go to them again after all; what is left were new ones.
    fn not_been(&mut self, ids: Vec<String>) -> Vec<String> {
        if self.round.is_none() && self.over.as_ref().is_some_and(|r| ids.iter().any(|i| r.done.contains_key(i))) { self.round = self.over.take(); self.route.anew(); self.follow(); }
        let Some(r) = &mut self.round else { return ids };
        let new = ids.into_iter().filter(|i| r.done.remove(i).is_none_or(|had| { self.recent.remove(i); r.left.insert(i.clone()); !had })).collect();
        save(ROUND, r.value());
        new
    }
    fn begin_round(&mut self, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        self.end_round();
        self.over = None;
        let d = self.data.clone();
        if let Some(kind) = d.kinds.iter().position(|k| v["kind"] == k.id.as_str() && !k.again) && let Some(area) = v["area"].as_str() && let Some((_, own)) = d.part(&v) {
            let left: BTreeSet<String> = d.places.iter().zip(own).filter(|(p, own)| !p.maybe && p.kind == kind && *own).map(|p| p.0.id.clone()).collect();
            // A sign that stands at one of them now is no rest of what he has just taken.
            self.recent.retain(|i| !left.contains(i));
            let r = Round { kind: d.kinds[kind].id.clone(), area: area.into(), left, done: BTreeMap::new() };
            save(ROUND, r.value());
            self.round = Some(r);
            self.route.anew();
            self.aim = None;
            save("aim", Value::Null);
            self.route.lead_to(None);
        }
        self.follow();
        self.marked();
        self.route.chosen();
    }
    fn end_round(&mut self) {
        let Some(r) = self.round.take() else { return };
        self.later.retain(|i| !self.got.contains(i));
        self.over = Some(r);
        self.route.anew();
        forget(ROUND);
    }
    /// Until when it is gone, if it grows again and was collected; 0 if nobody knows when that was. A time that this PC's clock has yet to
    /// reach, by more than it takes to grow, was written down by a wrong clock.
    fn until(&self, p: &Place) -> Option<u64> { let every = self.data.kinds[p.kind].every?; Some(self.when.get(&p.id).filter(|t| **t < self.now + every).map_or(0, |t| t + every)) }
    /// How many are collected, without those that have grown again.
    fn have(&self) -> usize { self.marked.got.iter().filter(|g| **g).count() }
    fn on(&self, kind: usize) -> bool { let k = &self.data.kinds[kind]; *self.kinds.get(&k.id).unwrap_or(&!(k.again || k.aside)) }
    /// What the ids say, for each place; and the pages, which count them.
    fn marked(&mut self) {
        let d = self.data.clone();
        if let Some(r) = &self.round && !d.places.is_empty() && !d.places.iter().any(|p| !p.gone && r.left.contains(&p.id)) {
            let name = d.kinds.iter().find(|k| k.id == r.kind).map_or("", |k| k.name.as_str());
            self.route.tell(self.now, format!("「{name}」走完了"));
            self.end_round();
            self.follow();
        }
        let got: BTreeSet<&str> = self.got.iter().map(String::as_str).collect();
        self.had = d.places.iter().map(|p| got.contains(p.id.as_str()) && self.until(p).is_none_or(|t| t > self.now)).collect();
        self.grown = d.places.iter().zip(&self.had).filter(|p| *p.1).filter_map(|p| self.until(p.0)).min().unwrap_or(u64::MAX);
        let wants = self.chosen();
        let left = self.round.as_ref().map(|r| d.places.iter().map(|p| r.left.contains(&p.id)).collect::<Vec<bool>>());
        self.marked.got = self.had.iter().enumerate().map(|(i, had)| *had && !left.as_ref().is_some_and(|l| l[i])).collect();
        self.marked.off = match &left { Some(l) => l.iter().map(|l| !l).collect(), None => d.places.iter().map(|p| !wants.has(p.area, p.kind)).collect() };
        self.marked.later = d.places.iter().map(|p| self.later.contains(&p.id)).collect();
        if let Some(i) = self.aim.as_ref().and_then(|a| d.places.iter().position(|p| p.id == *a)) {
            // He goes there though its kind is off; and once it is collected he does not any more.
            if self.marked.got[i] { self.aim = None; save("aim", Value::Null); } else { self.marked.off[i] = false; }
        }
        // What lies on his own way is to be collected, whatever its kind, unless he goes only to what he has chosen.
        let way = self.route.laid.as_ref().map(|l| l.places().collect::<BTreeSet<usize>>());
        if self.route.shut() { for &i in way.iter().flatten() { self.marked.off[i] = false; } }
        for (off, p) in self.marked.off.iter_mut().zip(&d.places) { *off |= p.gone; }
        // Nothing else is left: now those that were put off.
        let left: Vec<usize> = (0..d.places.len()).filter(|&i| self.marked.left(i) && way.as_ref().is_none_or(|w| w.contains(&i))).collect();
        if !left.is_empty() && left.iter().all(|&i| self.marked.later[i]) {
            for i in left { self.later.remove(&d.places[i].id); self.marked.later[i] = false; }
            self.keep("player");
        }
        self.pages();
    }
    /// Reads the host's record.
    fn recall(&mut self) {
        let v: Value = json::from_str(&keeping::all()).unwrap_or_else(|e| { log(&format!("record: {e}")); Value::Null });
        (self.account, self.sure) = (v["account"].as_str().unwrap_or_default().into(), v["sure"] != false);
        for all in [&mut self.later, &mut self.doubt, &mut self.returned] { all.clear(); }
        self.when.clear();
        self.kept.clear();
        for (id, steps) in v["places"].as_object().into_iter().flatten() {
            let mut state = "none";
            for s in steps.as_array().into_iter().flatten() {
                let of_game = s[2] == "game";
                state = match s[0].as_str() { Some("got") => "got", Some("later") => "later", Some("left") => "left", _ => "none" };
                if state != "later" { self.doubt.remove(id); }
                match state {
                    "got" => { self.when.insert(id.clone(), s[1].as_u64().unwrap_or(0)); }
                    "left" if of_game => { self.returned.insert(id.clone()); }
                    "left" => { self.doubt.insert(id.clone()); }
                    _ => {}
                }
            }
            if state != "got" { self.when.remove(id); }
            if state == "later" { self.later.insert(id.clone()); }
            if state != "none" { self.kept.insert(id.clone(), state); }
        }
        // The last one last.
        let mut got: Vec<(u64, String)> = self.when.iter().map(|(i, t)| (*t, i.clone())).collect();
        got.sort();
        self.got = got.into_iter().map(|g| g.1).collect();
        self.when.retain(|_, t| *t > 0);
    }
    /// What this plugin kept itself until the host did. Its old store stays as it was, so if the record of the account that has taken it over is
    /// lost, it is taken over once more: only what no record knows, or what an older version has collected since.
    /// Whether anything was.
    fn take_over_old(&mut self) -> bool {
        let old = |k: &str| words(&stored(k)).collect::<Vec<_>>();
        let (got, left, doubt, later) = (old("got"), old("returned"), old("doubt"), old("later"));
        if [&got, &left, &doubt, &later].iter().all(|l| l.is_empty()) { return false }
        let v: Value = match json::from_str(&keeping::all()) { Ok(v) => v, Err(e) => { log(&format!("record: {e}")); return false } };
        let (account, by) = (v["account"].as_str().unwrap_or_default(), stored(TAKEN_OVER));
        // Until 0.4.0 was out the ids stood here; then there was one account.
        if !by.is_null() && (by.as_str().unwrap_or(FIRST) != account || v["sure"] == false) { return false }
        let elsewhere: BTreeSet<String> = words(&v["elsewhere"]).collect();
        let last = |i: &str| v["places"][i].as_array().and_then(|s| s.last()).map(|s| s[1].as_u64().unwrap_or(0));
        let new = |i: &str| last(i).is_none() && !elsewhere.contains(i);
        let when: BTreeMap<String, u64> = json::from_value(stored("when")).unwrap_or_default();
        let mut all = vec![];
        for (ids, state, grounds) in [(left, "left", "game"), (doubt, "left", "player"), (later, "later", "before")] {
            all.extend(ids.into_iter().filter(|i| new(i)).map(|place| keeping::Step { place, state: state.into(), at: 0, grounds: grounds.into() }));
        }
        for place in got {
            let at = when.get(&place).copied().unwrap_or(0);
            if new(&place) || last(&place).is_some_and(|t| at > t) { all.push(keeping::Step { place, state: "got".into(), at, grounds: "before".into() }); }
        }
        if !all.is_empty() {
            log(&format!("the host keeps the record from now on: {} places", all.len()));
            if let Err(e) = keeping::mark(&all) { log(&format!("record: {e}")); return false }
        }
        if by.as_str() != Some(account) { save(TAKEN_OVER, json!(account)); }
        !all.is_empty()
    }
    /// What has changed goes to the host's record, by whose word it is.
    fn keep(&mut self, grounds: &str) {
        let mut new: BTreeMap<&str, &'static str> = BTreeMap::new();
        for (all, state) in [(&self.returned, "left"), (&self.doubt, "left"), (&self.later, "later")] { new.extend(all.iter().map(|i| (i.as_str(), state))); }
        new.extend(self.got.iter().map(|i| (i.as_str(), "got")));
        let mark = |id: &str, state: &str| keeping::Step {
            place: id.into(), state: state.into(),
            // One that a file or an old record says was collected, but not when, has no time.
            at: if state == "got" { self.when.get(id).copied().unwrap_or(0) } else { self.now },
            grounds: if state != "left" { grounds } else if self.doubt.contains(id) { "player" } else { "game" }.into(),
        };
        let mut all: Vec<_> = new.iter().filter(|(i, s)| self.kept.get(**i) != Some(*s) || **s == "got" && self.anew.contains(**i)).map(|(i, s)| mark(i, s)).collect();
        all.extend(self.kept.keys().filter(|i| !new.contains_key(i.as_str())).map(|i| mark(i, "none")));
        self.anew.clear();
        if !all.is_empty() {
            if let Err(e) = keeping::mark(&all) { log(&format!("record: {e}")); }
            for m in all { let s = *new.get(m.place.as_str()).unwrap_or(&"none"); if s == "none" { self.kept.remove(&m.place); } else { self.kept.insert(m.place, s); } }
        }
        self.tell_collected();
    }
    fn tell_collected(&mut self) {
        let mut new: Vec<(u64, &String)> = self.when.iter().filter(|w| *w.1 >= self.began).map(|(i, t)| (*t, i)).collect();
        new.sort_by(|a, b| b.cmp(a));
        let new = json!({ "last": new.iter().take(LAST).map(|(t, i)| json!({ "id": i, "at": t })).collect::<Vec<_>>() });
        if new != self.last { if let Err(e) = facts::publish(COLLECTED, Some(&new.to_string()), false) { log(&format!("publish: {e}")); } self.last = new; }
    }

    /// `{"in":"area","kinds":["ids"]}`: what he collects there, or without an area on all of the map; no `kinds`: that area is none of them any more.
    fn choose(&mut self, value: &str) {
        let v: Value = json::from_str(value).unwrap_or_default();
        let Some(area) = v["in"].as_str() else { return log(&format!("page collect: {value}")) };
        let d = self.data.clone();
        let on: Option<BTreeSet<String>> = v["kinds"].is_array().then(|| words(&v["kinds"]).collect());
        let on = on.map(|on| d.kinds.iter().map(move |k| (k.id.clone(), on.contains(&k.id))));
        let once = self.round.as_ref().and_then(|r| Some((d.area(&r.area)?, d.kinds.iter().position(|k| k.id == r.kind)?)));
        let goes = once.is_some_and(|(a, k)| self.chosen().has(a, k));
        let at = self.picks.iter().position(|p| p.area == area);
        match (at, on) {
            (_, Some(on)) if area.is_empty() => { self.kinds.extend(on); save("kinds", json!(self.kinds)); }
            (Some(i), Some(on)) => self.picks[i].kinds.extend(on),
            (None, Some(on)) => self.picks.push(Pick { area: area.into(), kinds: on.collect() }),
            (Some(i), None) => { self.picks.remove(i); }
            (None, None) => {}
        }
        if !area.is_empty() { self.keep_picks(); }
        if goes && once.is_some_and(|(a, k)| !self.chosen().has(a, k)) { self.end_round(); self.follow(); }
        self.route.anew();
        self.stale = true;
    }
    fn keep_picks(&self) { save(PICKS, json!(self.picks.iter().map(Pick::value).collect::<Vec<_>>())); }
    /// Until 0.2.16 each area was on or off. Those that were on are the ones he collects in, unless that was all of them. It waits for the map that has them.
    fn picks_before(&mut self) {
        let was = switches(stored("areas"));
        if !was.keys().any(|id| self.data.area(id).is_some()) { return }
        let (d, on) = (self.data.clone(), self.data.on(&was));
        if on.contains(&false) && self.picks.is_empty() {
            self.picks = d.areas.iter().zip(&on).filter(|(a, is)| **is && !d.area(&a.within).is_some_and(|o| on[o])).map(|(a, _)| Pick { area: a.id.clone(), kinds: BTreeMap::new() }).collect();
            self.keep_picks();
        }
        forget("areas");
    }
    /// An area that he chose and that is several now, as a map that got regions of its own, is all of them: as the first alone he would lose the others, and
    /// the page, which knows only the new names, could not take the old one away.
    fn picks_anew(&mut self) {
        let d = self.data.clone();
        let (old, mut new): (Vec<Pick>, Vec<Pick>) = std::mem::take(&mut self.picks).into_iter().partition(|p| !d.areas.iter().any(|a| a.id == p.area) && d.area(&p.area).is_some());
        for p in &old {
            for a in d.areas.iter().filter(|a| a.was.contains(&p.area)) { if !new.iter().any(|n| n.area == a.id) { new.push(Pick { area: a.id.clone(), kinds: p.kinds.clone() }); } }
        }
        self.picks = new;
        if !old.is_empty() { self.keep_picks(); }
    }
    fn count(&mut self) { if std::mem::take(&mut self.stale) { self.marked(); self.route.chosen(); } }

    fn finish_visit(&mut self, how: &str) { let Some((i, _)) = self.visit.take() else { return }; capture::visit(&self.data.places[i].id, how); }
    fn finish_if_taken(&mut self, places: &[usize]) { if self.visit.as_ref().is_some_and(|v| places.contains(&v.0)) { self.finish_visit("taken"); } }

    fn trail(&mut self) {
        let target = self.route.target();
        if target != self.visit.as_ref().map(|v| v.0) {
            if self.visit.is_some() { self.finish_visit("missed"); }
            self.visit = target.map(|i| (i, false));
        }
        if let Some((i, near)) = &mut self.visit && !*near && self.route.near() {
            capture::visit(&self.data.places[*i].id, "near");
            *near = true;
        }
    }

    fn key(&mut self, now: u64, key: &str) {
        let d = self.data.clone();
        let id = |i: usize| d.places[i].id.clone();
        if matches!(key, "collect" | "later") { forget(BULK_UNDO); if self.route.leave(key == "later") { return } }
        match key {
            "collect" => { let target = self.route.target(); let places = self.route.collect(now, &self.marked); if target.is_some_and(|i| places.contains(&i)) { self.finish_visit("taken"); } for &i in &places { log(&format!("collected {}, by the key", called(&id(i)))); self.recent.insert(id(i)); } self.take(now, places.into_iter().map(id).collect()); },
            // He does not want to go to that ground after all; no place is put off for it.
            "later" if self.route.to_lamp() => { self.route.lead_to(None); self.finish_visit("missed"); }
            "later" => if let Some(i) = self.route.put_off() { self.finish_visit("missed"); log(&format!("later {}", called(&id(i)))); if self.aim.as_deref() == Some(d.places[i].id.as_str()) { self.aim = None; save("aim", Value::Null); } if !self.had[i] { self.got.retain(|g| *g != id(i)); } self.later.insert(id(i)); },
            "undo" => {
                if stored(BULK_UNDO)["account"] == self.account.as_str() { return self.bulk_undo() }
                match self.route.undo(now) {
                Some(Undone::Collected { places, later }) => { log(&format!("not collected {}", places.iter().map(|&i| called(&id(i))).collect::<Vec<_>>().join(", "))); let places = self.not_been(places.into_iter().map(id).collect()); self.got.retain(|g| !places.contains(g)); self.doubt.extend(places); self.later.extend(later.into_iter().map(id)); }
                Some(Undone::PutOff(i)) => { self.later.remove(&id(i)); }
                None => return,
                }
            },
            "next" => return self.route.next_step(now),
            "lock" => { if self.route.laid.is_some() { self.turn(!self.route.shut()); } else { self.route.turn_lock(); } return log(if self.route.shut() { "locked" } else { "unlocked" }) }
            _ => return,
        }
        self.keep("player");
        self.marked();
    }

    /// Areas of another map say nothing here: with none of this one it is all of it.
    fn picked(&self) -> Vec<(usize, &Pick)> { self.picks.iter().filter_map(|p| Some((self.data.area(&p.area)?, p))).collect() }
    fn chosen(&self) -> Wanted {
        let (d, picks) = (&self.data, self.picked());
        let common: Vec<bool> = (0..d.kinds.len()).map(|k| self.on(k)).collect();
        if picks.is_empty() { return Wanted { of: vec![Some(0); d.areas.len()], kinds: vec![common] } }
        // What lies within goes with it, unless it is one of them itself.
        let of = (0..d.areas.len()).map(|mut a| {
            for _ in 0..d.areas.len() {
                if let Some(i) = picks.iter().position(|p| p.0 == a) { return Some(i) }
                a = d.area(&d.areas[a].within)?;
            }
            None
        }).collect();
        Wanted { of, kinds: picks.iter().map(|(_, p)| d.kinds.iter().zip(&common).map(|(k, on)| *p.kinds.get(&k.id).unwrap_or(on)).collect()).collect() }
    }

    fn pages(&self) {
        let (d, m) = (&self.data, &self.marked);
        let wants = self.chosen();
        let on: Vec<bool> = (0..d.kinds.len()).map(|k| wants.any(k)).collect();
        // What grows again is never complete, so it does not count.
        let counts: Vec<bool> = d.kinds.iter().zip(&on).map(|(k, on)| !k.again && (!k.aside || *on)).collect();
        // Of each area those that are collected, all, and what is left of the kinds that are on; of each kind what is left in the areas that are on.
        let (mut of_areas, mut of_kinds) = (vec![[0; 3]; d.areas.len()], vec![0; d.kinds.len()]);
        // A map also names areas in which there is nothing.
        let mut has = vec![false; d.areas.len()];
        for (p, got) in d.places.iter().zip(&self.had).filter(|p| !p.0.maybe) {
            has[p.area] = true;
            if counts[p.kind] { of_areas[p.area][0] += *got as u32 * p.count; of_areas[p.area][1] += p.count; }
            if !got { of_areas[p.area][2] += wants.of[p.area].map_or(on[p.kind], |i| wants.kinds[i][p.kind]) as u32 * p.count; of_kinds[p.kind] += wants.of[p.area].is_some() as u32 * p.count; }
        }
        let holds: BTreeSet<&str> = d.areas.iter().zip(&has).filter(|a| *a.1).flat_map(|(a, _)| [a.id.as_str(), a.within.as_str()]).collect();
        let areas: Vec<Value> = d.areas.iter().enumerate().filter(|(_, z)| holds.contains(z.id.as_str())).map(|(a, z)| { let [got, all, left] = of_areas[a]; { let mut v = json!({ "id": z.id, "name": z.name, "in": z.within, "on": wants.of[a].is_some(), "got": got, "all": all, "left": left }); if let Some(x) = self.differs.get(&a) { v["differs"] = json!(x); } v } }).collect();
        let mut groups: Vec<(&str, Vec<Value>)> = vec![];
        for (k, kind) in d.kinds.iter().enumerate() {
            let v = json!({ "id": kind.id, "name": kind.name, "image": kind.image, "left": of_kinds[k], "on": on[k] });
            match groups.iter_mut().find(|g| g.0 == kind.group) { Some(g) => g.1.push(v), None => groups.push((&kind.group, vec![v])) }
        }
        let groups: Vec<Value> = groups.into_iter().map(|(name, kinds)| json!({ "name": name, "kinds": kinds })).collect();
        let of: BTreeSet<&str> = d.places.iter().zip(&self.had).filter(|p| *p.1).map(|(p, _)| p.id.as_str()).collect();
        let recent: Vec<Value> = self.got.iter().rev().filter(|g| of.contains(g.as_str())).take(RECENT).map(|id| json!({ "id": id, "at": self.when.get(id).copied().unwrap_or(0) })).collect();
        let picks: Vec<Value> = self.picked().iter().zip(&wants.kinds).map(|((a, _), l)| json!({ "area": d.areas[*a].id, "kinds": d.kinds.iter().zip(l).filter(|k| *k.1).map(|(k, _)| &k.id).collect::<Vec<_>>() })).collect();
        let mut choice = json!({ "number": of_areas.iter().fold([0, 0], |n, a| [n[0] + a[0], n[1] + a[1]]), "areas": areas, "groups": groups, "picks": picks, "recent": recent });
        // What grows again is no progress to take along.
        let again: BTreeSet<&str> = d.places.iter().filter(|p| d.kinds[p.kind].again).map(|p| p.id.as_str()).collect();
        let got: Vec<String> = self.got.iter().filter(|g| !again.contains(g.as_str())).cloned().collect();
        if !got.is_empty() && !d.places.is_empty() { save(PROGRESS, d.file(&got)); choice["export"] = PROGRESS.into(); }
        // As on the map: what grows again is a number of its own, and stands here only if nothing else is chosen.
        let again = !d.kinds.iter().zip(&on).any(|(k, on)| *on && !k.again) && d.kinds.iter().zip(&on).any(|(k, on)| *on && k.again);
        let home = json!({ "number": d.places.iter().enumerate().filter(|(i, p)| !p.maybe && (if self.round.is_some() { !self.had[*i] && wants.has(p.area, p.kind) } else { m.left(*i) }) && d.kinds[p.kind].again == again).map(|(_, p)| p.count).sum::<u32>(), "note": if again { "已刷新" } else { "待收集" } });
        show("choice@1", &choice);
        show("home@1", &home);
        self.map_page();
    }

    fn pose(&self) -> Option<(Spot, f64)> {
        let mut v: Value = json::from_str(&facts::read(POSITION)?.payload).map_err(|e| log(&format!("{POSITION}: {e}"))).ok()?;
        // Its `floor` is a name for him, and `on` the chart; the map in use may lack that and what looks like it.
        let d = &self.data;
        v["floor"] = v["on"].as_str().filter(|c| d.chart(c).is_some_and(|c| d.charts[c].under.is_some_and(|g| v["chart"] == d.charts[g].id.as_str()))).into();
        v["or"] = words(&v["or"]).filter(|c| d.chart(c).is_some()).collect();
        Some((d.locate(&v)?, v["turn"].as_f64()?))
    }

    fn go(&mut self, now: u64, at_once: bool) {
        let pose = self.pose();
        if pose.is_some() || self.route.stood(now) { self.seen = now; }
        self.blind = if pose.is_some() || !self.walking || said(LOADING).is_some() { None } else { self.blind.or(Some(now)) };
        self.put_back(now, pose.as_ref().map(|p| &p.0));
        // Without a position there is nothing to lead to; a moment without one is no matter.
        let (unseen, lost) = (pose.is_none(), pose.is_none() && (now >= self.seen + LOST_MS || self.route.by_hand()));
        self.route.tick(now, pose, &self.marked);
        if lost && self.walking { self.route.lost(now); }
        // He is there: neither the page nor the next start leads him to it again.
        if self.spot_lamp().is_some() && !self.route.to_lamp() { self.leave_spot(); }
        let target = self.route.target().map(|i| self.data.places[i].id.clone());
        if target != self.aimed {
            if let Some(t) = self.route.because() { log(&t); }
            self.aimed = target;
        }
        self.keep_order();
        self.way_page();
        self.lead_told();
        self.trail();
        let mut again = self.route.next_change(now);
        let mut wake = |at: u64| again = Some(again.map_or(at, |a| a.min(at)));
        if let Some(since) = self.game.signs.values().min().filter(|s| *s + STAYS_MS > now) { wake(since + STAYS_MS); }

        if unseen && !lost && self.walking { wake((self.seen + LOST_MS).min(now + TEXT_MS)); }
        if let Some(b) = self.blind.filter(|b| now < b + UNKNOWN_MS) { wake(b + UNKNOWN_MS); }
        let view = if !self.leading { None } else { self.route.view(now, &self.marked) };
        if let Some(t) = view.as_ref().and_then(|v| v.told.as_ref()) && !self.said.contains_key(t) {
            // Not here yet: a `file` event tells when it is.
            let says = store::file(t).ok().and_then(|b| word(&b, &self.data.told)).unwrap_or_default();
            self.said.insert(t.clone(), says);
        }
        let have = self.have();
        if have > self.count.0 { self.count.1 = now + COUNT_MS; }
        self.count.0 = have;
        if self.grown < u64::MAX { wake(self.grown); }
        if now < self.count.1 { wake(self.count.1); }
        let bar = if self.on_map || !self.walking || self.data.places.is_empty() { None } else if !self.leading {
            self.offer.filter(|until| now < *until).map(|until| { wake(until); Bar { start: true, ..Bar::default() } })
        } else {
            match &view {
                Some(v) => { self.done = None; Some(self.lead(v, lost, now)) }
                None if self.route.here.is_none() => lost.then(|| Bar::says(self.sought())),
                None => {
                    let until = *self.done.get_or_insert(now) + DONE_MS;
                    if now < until { wake(until); }
                    (now < until).then(|| Bar::says(self.nothing()))
                }
            }
        };
        if let Some(at) = self.show(bar, now, at_once) { wake(at); }

        if let Some(v) = &view && (v.gate, v.target) != (self.leafs.0, self.leafs.1) { self.leafs = (v.gate, v.target, now); }
        let card = view.as_ref().filter(|_| self.walking && !self.on_map).map(|v| self.about(v, now)).unwrap_or_default();
        if card.photo.is_some() && view.as_ref().is_some_and(|v| v.close && self.route.leaves(v).len() > 1) { wake(self.leafs.2 + (now.saturating_sub(self.leafs.2) / LEAF_MS + 1) * LEAF_MS); }
        if card != self.card {
            // One with nothing but a place for what players say is shown too: the program leaves it away while nothing is said.
            if card == Card::default() { overlay::hide("photo"); } else {
                let p = Panel::new("photo", if touch() { PHOTO_ON_PHONE } else { PHOTO }, true);
                if let Some(f) = &card.photo { p.image(f, "photo"); }
                if !card.code.is_empty() { p.text(&card.code, "number"); }
                for t in &card.tips { p.text(t, "text"); }
                if !card.by.is_empty() { p.text(&card.by, "note"); }
                if let Some((place, most, more)) = &card.said { p.said(place, *most, *more); }
                p.show();
            }
            self.card = card;
        }
        let new: Vec<String> = self.route.files(PHOTOS).into_iter().filter(|p| self.prepared.insert(p.clone())).collect();
        if !new.is_empty() { store::prepare(&new); }

        let marks = if !self.leading { vec![] } else { self.route.marks(if self.on_map { usize::MAX } else { STOPS }, &self.marked) };
        let sight = if !self.leading || !self.on_map { None } else { self.in_sight(&marks) }.unwrap_or_default();
        if sight != self.sight && let Some(c) = self.data.charts.get(sight.0) {
            overlay::marks("sight", &c.id, false, &self.drawn(&sight.1));
            self.sight = sight;
        }
        self.mark(marks);
        self.cover();
        match again { Some(at) => timer::after("draw", (at.saturating_sub(now) as u32).max(1)), None => timer::cancel("draw") }
    }

    fn nothing(&self) -> String {
        let m = &self.marked;
        if self.route.laid.is_some() { return "路线走完了".into() }
        let some = |f: &dyn Fn(usize) -> bool| (0..m.got.len()).any(f);
        if some(&|i| m.left(i)) || !some(&|i| !m.off[i]) { "还没选收集物".into() } else { "选的都收集完了".into() }
    }

    fn about(&self, v: &View, now: u64) -> Card {
        let place = v.target.map(|t| &self.data.places[t]);
        // All that the map says of the place in words, as the program's window has it: what of it does not stand here is to be read there.
        let left = |shown: &[String]| place.map_or(0, |p| [&p.way, &p.tip].into_iter().chain(self.said.get(&p.told)).chain(p.more.iter().map(|m| &m.1)).filter(|w| !w.is_empty() && !shown.contains(w)).count().min(99) as u8);
        let show = if v.close { self.near } else { self.far };
        if show == Show::Nothing { return Card::default() }
        let leaves = if show == Show::Photo { self.route.leaves(v) } else { vec![] };
        if !v.close {
            // On the way he reads one sentence, and sees the first picture if he wants pictures: it helps to know the spot before he is there.
            let tips: Vec<String> = v.tips.iter().filter(|t| !t.is_empty()).take(1).cloned().collect();
            return Card { photo: leaves.first().map(|l| l.0.to_string()), said: place.map(|p| (p.id.clone(), if tips.is_empty() { 1 } else { 0 }, left(&tips))), tips, ..Card::default() }
        }
        let said = v.told.as_ref().and_then(|t| self.said.get(t)).filter(|t| !t.is_empty());
        // Several pictures take turns; what is said of one alone stands below it.
        let turns = now.saturating_sub(self.leafs.2) / LEAF_MS;
        let leaf = leaves.get(turns as usize % leaves.len().max(1));
        let own = leaf.map(|l| l.1.to_string()).filter(|t| !t.is_empty());
        let card = Card { photo: leaf.map(|l| l.0.to_string()), code: v.target.map_or(String::new(), |t| self.data.places[t].code.join(" / ")), tips: v.tips.iter().chain(said).chain(&own).cloned().collect(), by: String::new(), said: None };
        let by = if card == Card::default() { String::new() } else { self.data.by.clone() };
        Card { by, said: place.map(|p| (p.id.clone(), SAID, left(&card.tips))), ..card }
    }

    /// To a point of his own way: the name is that of the place it leads to, if it leads to one.
    fn pass(&self, v: &View, lost: bool, now: u64) -> Bar {
        let here = self.route.here.unwrap_or_default();
        let place = v.target.map(|t| &self.data.places[t]);
        let line = match &v.notice {
            Some(n) => n.clone(),
            None if now < self.count.1 && v.lamp.is_none() => self.still(v.left),
            None if lost => self.unseen(v),
            None if v.gate.is_some() => self.route.says().unwrap_or_else(|| self.step(v)),
            None => [Some(how(&v.how).to_string()).filter(|h| !h.is_empty()), v.above.map(|h| format!("{} {} 米", if h > 0 { "上方" } else { "下方" }, h.abs()))].into_iter().flatten().collect::<Vec<_>>().join(" · "),
        };
        let lamp = v.lamp.and_then(|l| self.ways.lamp(l)).map(|l| if l.words.is_empty() { "标记".to_string() } else { l.words.clone() });
        let name = lamp.or_else(|| v.lacks.clone()).unwrap_or_else(|| place.map_or_else(|| self.route.laid.as_ref().map(|l| l.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "路线".into()), |p| p.name.to_string()));
        let area = place.filter(|p| self.data.area_at(&here) != Some(p.area)).map(|p| self.data.areas[p.area].name.clone()).unwrap_or_default();
        Bar { turn: (!lost && !v.apart && !v.blind).then_some(v.turn), metres: if lost { v.by_hand.clone().unwrap_or_default() } else if v.apart || v.blind { String::new() } else { format!("{}{:.0} 米", if self.data.rough { "约 " } else { "" }, v.metres) }, name, place: area, line, arrived: false, lock: v.locked,
            next: if lost { v.by_hand.is_some() } else { v.blind }, start: false }
    }
    /// Why nobody knows yet where he is: the map itself may still be on its way, and then so much of it is here. After a while it is the place
    /// that cannot be known, a house or a region that no map has, and only another one helps.
    fn sought(&self) -> String {
        match said(LOADING) {
            Some(v) => v["percent"].as_u64().map_or("正在下载地图".into(), |p| format!("正在下载地图 {p}%")),
            None if self.blind.is_some_and(|b| self.now >= b + UNKNOWN_MS) => "这里认不出位置，换个地方会自动接上".into(),
            None => "正在定位".into(),
        }
    }
    /// Without a position: what is said of the step that he is at stands where else the metres do.
    fn unseen(&self, v: &View) -> String { match v.by_hand.as_deref() { None => self.sought(), Some("") => "就在附近".into(), Some(_) => String::new() } }
    /// Of the place below or above the ground that he is in, or if nothing is left there of the area.
    fn still(&self, left: usize) -> String {
        let d = &self.data;
        let (name, left) = if self.route.laid.is_some() { ("路线", left) } else { self.route.left_here(&self.marked).filter(|h| h.1 > 0).map_or((self.route.area.map_or("", |a| &d.areas[a].name), left), |(g, n)| (d.name(g), n)) };
        format!("{name}还剩 {left} 处")
    }
    /// How a place lies to the ground, where nobody says on which floor it is.
    fn high(&self, p: &Place) -> String {
        let far = p.high.map(|m| format!("{} {:.0} 米", if self.data.rough { "约" } else { "" }, m.abs())).unwrap_or_default();
        match p.at.known { Known::Below => format!("地下{far}"), Known::Above => format!("高出地面{far}"), _ => String::new() }
    }

    /// Where it lies below or above the ground: what that is called, and the floor there.
    fn level(&self, p: &Place) -> String {
        let d = &self.data;
        [d.name(d.group(&p.at)), &d.charts[p.at.on()].floor].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }
    /// What he does at the next lamp.
    fn step(&self, v: &View) -> String {
        let Some(node) = v.gate else { return String::new() };
        let words = match self.ways.lamp(node) { Some(l) => l.words.clone(), None => self.ways.place(node).map_or(String::new(), |p| format!("先到{}", self.data.places[p].name)) };
        let mut all: Vec<String> = [how(&v.how).to_string(), words].into_iter().filter(|t| !t.is_empty()).collect();
        // The words of a lamp mostly say how one gets on from there; how he comes to it matters where that is no walk.
        if all.len() > 1 && ["door", ""].contains(&v.how.as_str()) { all.remove(0); }
        if all.is_empty() { all.push("先到这里".into()); }
        all.join(" · ")
    }
    fn lead(&self, v: &View, lost: bool, now: u64) -> Bar {
        let d = &self.data;
        let Some(p) = v.target.filter(|_| !v.pass).map(|t| &d.places[t]) else { return self.pass(v, lost, now) };
        let c = &d.charts[p.at.on()];
        let here = self.route.here.unwrap_or_default();
        let (mut place, mut line) = (vec![], vec![]);
        let says = self.route.says().filter(|_| !v.fled && !v.arrived);
        match (&v.notice, v.gate) {
            (Some(n), _) => line.push(n.clone()),
            _ if now < self.count.1 => line.push(self.still(v.left)),
            _ if lost => line.push(self.unseen(v)),
            _ if v.apart && v.gate.is_none() => {
                let a = &d.areas[p.area];
                let within = d.areas.iter().find(|o| o.id == a.within);
                line.push(format!("先到{}", within.map(|w| w.name.as_str()).into_iter().chain([a.name.as_str()]).collect::<Vec<_>>().join(" · ")));
            }
            _ if says.is_some() => line.extend(says),
            (_, Some(g)) => line.push(match self.ways.leads(g) {
                None => self.step(v),
                Some(_) if self.ways.leads_into(g, &here) => format!("先离开{}", d.name(d.group(&here))),
                Some(_) if self.ways.leads_into(g, &p.at) => format!("先到入口 · {}", self.level(p)),
                Some(on) => format!("先到入口 · {}", d.name(on)),
            }),
            _ if v.floors != 0 => line.push(format!("往{}，到 {}", if v.floors > 0 { "下" } else { "上" }, c.floor)),
            _ => {
                if !how(&v.how).is_empty() { line.push(how(&v.how).into()); }
                if v.arrived && p.within > 0.0 { line.push("就在附近".into()); }
                if !v.fled && d.area_at(&here) != Some(p.area) { place.push(d.areas[p.area].name.clone()); }
                // What the place around it is called says nothing new where the area has the same name, or to who is in there.
                let level = if !d.on_floor(&p.at) || d.group(&p.at) == d.group(&here) || place.iter().any(|n| n == d.name(d.group(&p.at))) { c.floor.clone() } else { self.level(p) };
                if p.maybe { place.insert(0, "可能有".into()); }
                place.extend([level, p.words.clone(), self.high(p)].into_iter().filter(|t| !v.fled && !t.is_empty()));
                if let Some(h) = v.above.filter(|_| !v.fled) { line.push(format!("{} {} 米", if h > 0 { "上方" } else { "下方" }, h.abs())); }
                else if let Some(up) = self.high.get(&p.id) { line.push(if *up { "在上方" } else { "在下方" }.into()); }
                else if let Some(h) = v.climb.filter(|_| !v.fled) { line.push(format!("比上一处{} {} 米", if h > 0 { "高" } else { "低" }, h.abs())); }
            }
        }
        // Of an entrance the spot is known.
        let about = v.gate.is_none() && p.within > 0.0;
        Bar { turn: (!lost && !v.apart && !v.blind && !v.fled && !(about && v.arrived)).then_some(v.turn), metres: if lost { v.by_hand.clone().unwrap_or_default() } else if v.arrived || v.apart || v.blind { String::new() } else { format!("{}{:.0} 米", if d.rough || about { "约 " } else { "" }, v.metres) },
            name: p.name.to_string(), place: place.join(" · "), line: line.join(" · "), arrived: v.arrived, lock: v.locked, next: !v.arrived && if lost { v.by_hand.is_some() } else { v.blind }, start: false }
    }

    /// Draws it if it differs enough; else tells when to look again.
    fn show(&mut self, bar: Option<Bar>, now: u64, at_once: bool) -> Option<u64> {
        let Some(new) = bar else { if self.bar.take().is_some() { overlay::hide("guide"); } return None };
        if let Some((old, at)) = &self.bar && (&old.name, &old.place, &old.line, old.arrived, old.lock, old.next, old.start) == (&new.name, &new.place, &new.line, new.arrived, new.lock, new.next, new.start) && old.turn.is_some() == new.turn.is_some() {
            let off = old.turn.zip(new.turn).map_or(0.0, |(a, b)| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs());
            if off < ARROW[0] && old.metres == new.metres { return None; }
            if !at_once && off < ARROW[1] && now < at + TEXT_MS { return Some(at + TEXT_MS); }
        }
        let p = Panel::new("guide", BAR, true);
        p.row("free");
        if new.start {
            p.key("guide");
            if !touch() { p.text("开始指引", "text"); }
            p.show();
            self.bar = Some((new, now));
            return None;
        }
        if let Some(t) = new.turn { p.arrow(t.round() as f32, "arrow"); }
        p.column("plain");
        p.row("plain");
        p.text(&new.name, "title");
        if new.lock { p.image(LOCK, "icon"); }
        if !new.place.is_empty() { p.text(&new.place, "text"); }
        p.end();
        p.row("plain");
        // Where he touches it, the key itself says what it does.
        if new.arrived { p.key("collect"); if !touch() { p.text("已收集", "text"); } p.key("later"); if !touch() { p.text("稍后再去", "text"); } } else if !new.metres.is_empty() { p.text(&new.metres, "number"); }
        if !new.line.is_empty() { p.text(&new.line, "text"); }
        if new.next { p.key("next"); if !touch() { p.text("下一步", "text"); } }
        p.end();
        p.show();
        self.bar = Some((new, now));
        None
    }

    /// Sends the charts that differ from what was sent before; an empty list takes marks away.
    fn drawn(&self, all: &[Mark]) -> Vec<overlay::Mark> {
        let d = &self.data;
        all.iter().map(|m| {
            let (image, look) = match m.what { What::Next(i) => (d.kinds[d.places[i].kind].image.clone(), "next"), What::Stop(i) => (d.kinds[d.places[i].kind].image.clone(), if d.places[i].maybe { "maybe" } else { "stop" }), What::Way => (String::new(), "way") };
            overlay::Mark { at: Point { x: m.x, y: m.y }, image, look: look.into() }
        }).collect()
    }
    /// All that is left on the part of the map he looks at, besides the route.
    fn in_sight(&self, route: &[Vec<Mark>]) -> Option<(usize, Vec<Mark>)> {
        let d = &self.data;
        let v: Value = json::from_str(&facts::read(MAP)?.payload).map_err(|e| log(&format!("{MAP}: {e}"))).ok()?;
        let n = |key: &str| v[key].as_f64();
        let (chart, x, y, wide, high) = (d.chart(v["chart"].as_str()?)?, n("x")?, n("y")?, n("wide")?, n("high")?);
        // In steps, so that a little zoom does not choose others.
        let cell = 2f64.powf((2.0 * (wide / ACROSS).log2()).round() / 2.0);
        let of = |x: f64, y: f64| ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let mut taken: BTreeSet<(i64, i64)> = route.get(chart).into_iter().flatten().map(|m| of(m.x, m.y)).collect();
        let all = d.places.iter().enumerate().filter(|(i, p)| self.marked.left(*i) && !p.opened_by.is_some_and(|o| self.marked.left(o)));
        let seen = all.filter(|(_, p)| (p.lies.0 - x).abs() <= wide / 2.0 && (p.lies.1 - y).abs() <= high / 2.0 && p.at.is_on(chart));
        Some((chart, seen.filter(|(_, p)| taken.insert(of(p.lies.0, p.lies.1))).map(|(i, p)| Mark { x: p.lies.0, y: p.lies.1, what: What::Stop(i) }).collect()))
    }
    fn mark(&mut self, all: Vec<Vec<Mark>>) {
        let d = &self.data;
        for c in 0..d.charts.len().max(self.marks.keys().next_back().map_or(0, |c| c + 1)) {
            let new = all.get(c).cloned().unwrap_or_default();
            if *self.marks.get(&c).unwrap_or(&vec![]) == new { continue; }
            let Some(chart) = d.charts.get(c) else { continue };
            overlay::marks(&format!("route-{}", chart.id), &chart.id, true, &self.drawn(&new));
            if new.is_empty() { self.marks.remove(&c); } else { self.marks.insert(c, new); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_word_from_a_file_fits_beside_the_game() {
        let of = |t: &str| word(json!({ "data": { "post": { "text": t } } }).to_string().as_bytes(), "/data/post/text");
        assert_eq!(of(" 跳上房顶\r\n\n往左 "), Some("跳上房顶，往左".into()));
        let long = format!("{}。{}，{}", "一".repeat(50), "二".repeat(30), "三".repeat(40));
        assert_eq!(of(&long), Some("一".repeat(50)));
        assert_eq!(of(&"四".repeat(100)).unwrap().chars().count(), LONGEST + 1);
        assert_eq!(word(b"{}", "/data/post/text"), None);
        assert_eq!(word(b"<html>", ""), None);
    }
}
