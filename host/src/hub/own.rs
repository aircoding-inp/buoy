//! What the player has made himself: the map in use, the route that he follows, and the one that is written down while he walks.
use super::{Hub, Miss, Where, SIGN_MS, Stage, news};
use crate::journal;
use crate::maps::{self, Base};
use crate::me::{self, Healed, Mended};
use crate::overlay::{Panel, Piece};
use crate::signs::{self, SIGNS};
use crate::store::Page;
use crate::walk::Walk;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// After the last change to the map in use plugins get it anew.
const LAY_MS: u64 = 1500;
/// So often the walk goes to the disk: whoever loses the power loses no more than this.
const KEEP_MS: u64 = 15_000;
const WALK: &str = "walk.json";
/// Whoever finds something within this time after he stood at a sign was brought there by it.
const BROUGHT_MS: u64 = 180_000;
/// Metres: a mark is seen from here, and the one that is seen stays unless another is so much nearer.
const LIT: f64 = 15.0;
const STAYS: f64 = 3.0;
/// Metres, of those: one that was of no use to most of those who said so is seen from so much nearer, and not where a better one is.
const WEAK: f64 = 8.0;
/// It stays that long after nobody knows any more where he is: that is often so for a moment.
const LOST_MS: u64 = 5000;
/// Whoever presses the key again within this time puts something else there.
const AGAIN_MS: u64 = 6000;
/// Metres: unless he has come so far since then.
const GONE: f64 = 10.0;
/// Metres: a mark so near, on the same floor, is the one he means.
const SAME: f64 = 3.0;
/// So many kinds of targets the key goes through.
const KINDS: usize = 3;
/// The picture goes with a sign as it was when he put that down; the game may be hidden for so long.
const PHOTO_MS: u64 = 1000;
/// It is kept only if he walks for so long after it. A menu, which may show his name, is noticed late: a plugin gives up the minimap after
/// 600 ms, and looks at it every 100, and other screens are looked at every 250.
const HOLD_MS: u64 = 1200;
/// So often a picture is made of what he sees, on our map; and so long he can still send the last one.
const VIEW_MS: u64 = 3000;
const VIEW_GOOD_MS: u64 = 600_000;
/// What he saw so shortly before he called the window is the picture of that moment.
const VIEW_NOW_MS: u64 = 5000;
/// The name of the picture that the key asks for: no mark has it.
const SHOT: &str = "+";
/// Below the bar that leads him, where he looks anyway.
const MARK: crate::contract::Area = crate::contract::Area { origin: crate::contract::Corner::Top, x: -0.28, y: 0.23, w: 0.56, h: 0.12 };

/// The way he walks now, when it was last written down, and whether it is to be.
pub(super) struct Going { walk: Walk, kept: u64, due: bool }

#[derive(Clone, PartialEq)]
struct Mark { id: String, chart: String, at: [f64; 2], z: Option<f64>, sign: String, words: String, /// By this name it lies with everybody's; nothing if only here.
    all: String, /// Metres that it stands behind a better one, and is seen from nearer.
    weak: f64 }

/// The mark of which a picture is made, and the map it stands on. Without a name it is what he sees while he plays, for when he wants to show that.
pub(super) struct Pictured { map: String, id: String, since: u64, picture: Option<Vec<u8>> }
/// A picture that he made with the key: when, where he stood, if that is known, and the picture.
pub struct Kept { pub at: u64, pub spot: Option<Value>, pub picture: Arc<[u8]> }
/// `put`: he wants to put something down where he stands, else to read and write what is said at the place that he is at; `at`: where
/// that opens, see `said_at`.
pub struct Wish { pub put: bool, pub spot: Value, pub at: Option<Value> }
/// One thing that a player says of a place: who, under which name, and the words.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice { pub who: String, pub by: String, pub words: String }
/// What the sample of a panel shows in the place of what players say.
const SAMPLE: [(&str, &str); 2] = [("七号线", "从旁边的台阶绕上去"), ("自雨中来", "晚上有光，更好找")];
/// The tone of a head: each name has its own, the same on the page, see `head` in ui/zone.js.
fn tone(v: &Voice) -> u8 { (if v.who.is_empty() { &v.by } else { &v.who }.encode_utf16().fold(7u32, |n, c| n.wrapping_mul(31).wrapping_add(c as u32)) % 7) as u8 }

/// All marks, read when they are needed first; the one that he stands at, and when that was last sure; and what he has put down with the key.
#[derive(Default)]
pub(super) struct Marks { all: Option<Vec<Mark>>, near: Option<Mark>, sure: u64, put: Option<Put>, /// To where he is led, and the marks that this way had: what leads him has said what they say.
    over: (String, BTreeSet<String>), /// By others, and his own as others see them; and those of all he has stood at since that was asked last.
    others: Vec<Mark>, stood: BTreeSet<String>, /// When he stood at each, what was collected last, and what those have brought him to; and the ways that he did not want.
    when: BTreeMap<String, u64>, had: Option<BTreeSet<String>>, helped: BTreeSet<String>, refused: Vec<(String, String)>, /// Where he was led last and by which way, and before that: when he puts one off he may be led to the next already.
    by: [(String, String); 2], /// What players say of each place, the most useful first; and the panel that shows it, with its plugin, also once it is hidden.
    said: BTreeMap<String, Vec<Voice>>, frame: Option<(String, Arc<Panel>)> }

/// `n`: which of the choices it is, which stay the same while he goes through them. `id`: nothing for one that was there before.
struct Put { at: u64, spot: Value, all: Vec<What>, n: usize, id: Option<String> }
/// What the key can put down: a mark with this sign, or something to collect of this kind, which has a name.
#[derive(Clone)]
enum What { Sign(usize), Target(String, String) }

/// How often what is here of a map is weighed while it comes.
const WEIGH_MS: u64 = 1000;
/// Of `all` bytes so many hundredths are here; never all of them, since `all` is only about right. As `come` and `percent` in ui/base.js.
pub fn hundredths(got: u64, all: u64) -> u64 { ((got as f64 / all as f64).min(0.99) * 100.0).floor() as u64 }

impl Hub {
    /// What there is to collect, as the map in use has it. If that cannot be had it is the game's own: better than nothing.
    pub(super) fn laid(&mut self, by: &str, payload: String) -> String {
        let id = self.maps.now().to_string();
        match self.lay(&id, by, &payload) { Ok(Some(p)) => p.to_string(), Ok(None) => payload, Err(e) => { self.report("", &format!("the map in use: {e}")); payload } }
    }
    fn lay(&mut self, id: &str, by: &str, payload: &str) -> Result<Option<serde_json::Value>, String> {
        let v: serde_json::Value = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        let (file, version) = (v["file"].as_str().ok_or("no `file`")?, v["version"].as_str().unwrap_or_default());
        let game = self.game_file(by, file);
        let (mut told, begun) = (vec![], Instant::now());
        let r = self.maps.lay(id, version, || game?.read(), &mut told);
        if begun.elapsed().as_millis() >= 300 { told.push(format!("slow: laying the map took {} ms", begun.elapsed().as_millis())); }
        for t in told { self.note("", || t); }
        self.tell_healed();
        r
    }
    fn game_file(&mut self, by: &str, file: &str) -> Result<Where, String> { self.whole_file(by, file).map_err(Miss::why) }
    /// Something that is his was broken: he hears of it in the window, and the log says what.
    pub(super) fn tell_healed(&mut self) {
        let mut all = std::mem::take(&mut self.records.healed);
        for t in std::mem::take(&mut self.maps.healed) {
            all.push(("自己改的地图", if t.ends_with("nothing") { Healed::Nothing } else { t.split_once("the backup of ").map_or(Healed::Copy, |d| Healed::Backup(d.1.into())) }));
            self.report("", &t);
        }
        self.mend(all);
    }
    pub(super) fn mend(&mut self, all: Vec<Mended>) {
        if all.is_empty() { return; }
        self.note("", || format!("! healed: {}", me::says(&all)));
        self.mended.extend(all);
    }
    /// How these places are on the game's own map: kind, chart, grid, x, y and z.
    pub fn places(&mut self, ids: &BTreeSet<&str>) -> BTreeMap<String, Value> {
        if ids.is_empty() { return BTreeMap::new(); }
        let mut all = self.game_map().and_then(|b| Ok(Base::read(&b)?.some(ids))).unwrap_or_default();
        for p in all.values_mut() { p["grid"] = json!(self.maps.grid(p["chart"].as_str().unwrap_or_default())); }
        all
    }
    /// The game's own map, as its file has it.
    fn game_map(&mut self) -> Result<Vec<u8>, String> {
        let (by, p) = self.ground.clone().ok_or("the game's map is not there")?;
        let v: serde_json::Value = serde_json::from_str(&p).map_err(|e| e.to_string())?;
        self.game_file(&by, v["file"].as_str().unwrap_or_default())?.read()
    }
    /// Which places the game's own map has, if it is there and that was not asked yet since the program began.
    pub fn know_game(&mut self) {
        if self.maps.knows() || self.ground.is_none() { return; }
        if let Err(e) = self.game_map().and_then(|b| { self.maps.know(&Base::read(&b)?); Ok(()) }) { self.report("", &format!("the game's map: {e}")); }
    }
    /// What he took where the map in use has nothing: from now on it is a place of his own there, and collected.
    pub(super) fn told_finds(&mut self, v: &Value) {
        for f in v["found"].as_array().into_iter().flatten() {
            if self.new_find(f) && let Err(e) = self.find(f) { self.report("", &format!("a find: {e}")); }
        }
    }
    fn find(&mut self, f: &Value) -> Result<(), String> {
        let (Some(kind), Some(chart), Some(x), Some(y)) = (f["kind"].as_str(), f["chart"].as_str(), f["x"].as_f64(), f["y"].as_f64()) else { return Err("it says too little".into()) };
        let within = f["within"].as_f64().unwrap_or(0.0).clamp(0.0, 50.0);
        let id = match self.like(kind, chart, x, y, within) {
            (Some(id), _) => id,
            (None, false) => return Err(format!("no kind \"{kind}\" on the map")),
            (None, true) => {
                let (map, mut e) = (self.maps.now().to_string(), json!({ "kind": kind, "chart": chart, "x": x, "y": y, "within": within }));
                if f["z"].is_number() { e["z"] = f["z"].clone(); }
                let id = self.maps.add_to(&map, "places", e, self.now)?;
                // At once: who leads him has to have the place before he hears that it is collected.
                self.lay_again();
                self.say("发现新地点，已加到地图".into());
                id
            }
        };
        self.is_find(&id);
        self.records.mark(vec![(id, ("got".into(), self.now, "game".into()))])?;
        self.record_changed();
        Ok(())
    }
    /// Those places of his own of these that he has thrown away, or that he has not collected after all.
    pub fn not_found(&mut self, all: Vec<String>) -> Vec<String> { all.into_iter().filter(|id| self.records.not_got(id) || self.maps.threw(id)).collect() }
    pub fn got_since(&self, id: &str, at: u64) -> bool { self.records.got_since(id, at) }
    pub(super) fn lay_again(&mut self) {
        self.lay_at = None;
        if let Some((by, p)) = self.ground.clone() && let Err(e) = self.publish(&by, "places@1", Some(p), false) { self.report("", &e); }
    }
    /// The map, also one that has just been fetched, and what the player does with his are like what he does on a page: also a plugin that sleeps
    /// hears of it, for he sees it at once, and while he looks at our window the game is behind it.
    pub(super) fn reach(&mut self, name: &str) {
        let new = self.facts.get(name).map(|f| f.serial);
        for s in self.slots.values_mut().filter(|s| s.stage == Stage::Runs && !s.awake && s.manifest.reads().any(|r| r == name)) {
            if s.told.facts.get(name) == new.as_ref() { continue; }
            match new { Some(n) => { s.told.facts.insert(name.into(), n); } None => { s.told.facts.remove(name); } }
            s.tell(news("fact", name, if new.is_some() { "new" } else { "gone" }));
        }
    }
    fn game_id(&self) -> String { self.slots.values().find_map(|s| s.manifest.game.as_ref()).map(|g| g.id.clone()).unwrap_or_default() }
    /// One of the routes, as a file for a friend.
    pub fn route_file(&self, id: &str, who: &str) -> Result<Vec<u8>, String> { self.maps.export_route(id, &self.game_id(), who) }
    /// The way that the player has laid himself, while he follows it.
    pub(super) fn give_route(&mut self) {
        let new = self.maps.route();
        let (which, stops) = (new.as_ref().map(|r| journal::id(r["id"].as_str().unwrap_or_default())), new.as_ref().and_then(|r| r["stops"].as_array()).map_or(0, Vec::len));
        let new = new.map(|r| r.to_string());
        if self.facts.get("route@1").map(|f| &f.payload) != new.as_ref() {
            self.note("", || which.map_or("no route is followed".into(), |r| format!("route {r} is followed, {stops} stops")));
            if let Err(e) = self.publish("", "route@1", new, false) { self.report("", &e); }
        }
        self.reach("route@1");
    }
    /// While the map by which the player is found is not all here, he may stand on the part that still comes: whoever would say that he is
    /// being looked for says that it is being fetched.
    /// How much of it is here he reads as on the program's own page: the same bytes of the same size.
    pub(super) fn give_loading(&mut self) {
        let giver = self.giver("position@1").filter(|p| self.slots.get(*p).is_some_and(|s| s.lacks || !s.made.1.is_empty())).map(String::from);
        let was = self.facts.get("loading@1").map(|f| f.payload.clone());
        // A map is thousands of files: they are weighed once a second.
        if giver.is_some() && was.is_some() && self.map_bytes.is_some() && self.now < self.weighed + WEIGH_MS { return }
        let new = giver.map(|p| match self.map_bytes {
            Some(all) => { self.weighed = self.now; json!({ "percent": hundredths(self.got(&p), all) }).to_string() }
            None => "{}".into(),
        });
        if new == was { return }
        if new.is_some() != was.is_some() { self.note("", || format!("the map by which he is found {}", if new.is_some() { "is still coming" } else { "is all here" })); }
        if let Err(e) = self.publish("", "loading@1", new, false) { self.report("", &e); }
        self.reach("loading@1");
    }
    /// The marks on the map in use, and the ways.
    pub(super) fn give_ways(&mut self) {
        let new = match self.maps.given() { Ok(w) => w.map(|w| w.to_string()), Err(e) => { self.report("", &format!("the ways: {e}")); return } };
        if self.facts.get("ways@1").map(|f| &f.payload) != new.as_ref() && let Err(e) = self.publish("", "ways@1", new, false) { self.report("", &e); }
        self.reach("ways@1");
    }
    fn trail(&mut self) -> Result<(), String> {
        let Some((by, p)) = self.ground.clone() else { return Ok(()) };
        let v: serde_json::Value = serde_json::from_str(&p).map_err(|e| e.to_string())?;
        let (game, tracks) = (self.game_file(&by, v["file"].as_str().unwrap_or_default())?, self.options.state.join("me/tracks"));
        self.maps.trail(&tracks, v["version"].as_str().unwrap_or_default(), || game.read())
    }
    /// What the player does with his maps on the page. What he is told, or the id of a new map.
    pub fn map(&mut self, v: &serde_json::Value) -> Result<String, String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        let (id, now, used) = (t("id"), self.now, self.maps.now().to_string());
        let seen = id == used;
        let changed = v["of"].as_array().into_iter().flatten().filter_map(|o| Some(format!("{}/{}", o[0].as_str()?, journal::id(o[1].as_str()?)))).collect::<Vec<_>>();
        let mut said = String::new();
        match t("what") {
            "take" => self.maps.take(id)?,
            "new" => { said = self.maps.create(t("name"), id, now)?; self.maps.take(&said)?; }
            "bring" => {
                let b = self.game_map()?;
                // Again, once he has said which column is which.
                let (text, name) = match v["value"].as_str() { Some(v) => (v.to_string(), t("name").to_string()), None => self.maps.asked.clone().map(|a| (a.0, a.1)).ok_or("nothing to bring")? };
                self.maps.asked = None;
                match maps::any(&text, &name, &v["as"], &Base::read(&b)?)? {
                    maps::Brought::Map(m, source, pictures) => { said = self.maps.bring(m, source, pictures, now)?; self.maps.take(&said)?; }
                    maps::Brought::Ask(columns) => self.maps.asked = Some((text, name, columns)),
                }
            }
            "route" => {
                let (game, b) = (self.game_id(), self.game_map()?);
                let (name, lacks) = self.maps.bring_route(t("value"), &game, &Base::read(&b)?, now)?;
                said = format!("导入了{}{}", if name.is_empty() { "路线".into() } else { format!("「{name}」") }, if lacks > 0 { format!("，{lacks} 处你的地图上没有") } else { String::new() });
            }
            "forget" => self.maps.asked = None,
            "picture" => self.maps.picture(id, t("file"), t("data"))?,
            "shot" => { let b = self.seen().ok_or("nothing was seen")?.1; self.maps.shot(id, t("file"), &b)?; }
            "name" => self.maps.name(id, t("name"))?,
            "drop" => self.maps.drop(id, now)?,
            "follow" => self.maps.follow(t("route"))?,
            // Many come one after the other: plugins read the whole map anew each time.
            "set" => {
                let of: &[Value] = v["of"].as_array().map_or(&[], |l| l);
                if self.maps.asks(of) && let Ok(b) = self.game_map() { self.maps.know(&Base::read(&b)?); }
                self.maps.change(id, of, now)?;
                if seen && of.iter().any(|o| !o[0].as_str().is_some_and(|p| ["routes", "ways", "notes"].contains(&p))) { self.lay_at = Some(now + LAY_MS); }
            }
            // Where he went last is only made when he looks at his routes.
            "trail" => { if let Err(e) = self.trail() { self.report("", &format!("where he went last: {e}")); } return Ok(said) }
            "walk" => self.walk_or_end(),
            other => return Err(format!("unknown order \"{other}\" for a map")),
        }
        let what = t("what").to_string();
        let which = if changed.is_empty() { if ["new", "bring"].contains(&what.as_str()) { said.clone() } else { id.to_string() } } else { changed.join(", ") };
        self.note("", || format!("map {what} {which}"));
        if self.maps.now() != used || seen && ["name", "drop"].contains(&t("what")) { self.lay_again(); }
        self.tell_healed();
        self.give_route();
        self.give_ways();
        self.marks.all = None;
        self.near_mark();
        Ok(said)
    }

    // ---- while he walks

    /// Begins to write down where he goes, or makes a route of it.
    fn walk_or_end(&mut self) {
        if self.going.is_some() { return self.end_walk() }
        self.going = Some(Going { walk: Walk::new(self.now), kept: self.now, due: true });
        if let Some(f) = self.facts.get("position@1") && let Ok(v) = serde_json::from_str(&f.payload) { self.walked("position@1", &v); }
        self.note_unwritten();
        self.say("开始录制路线".into());
    }
    /// How far it is so far, in metres, and how much he has collected.
    pub fn walk(&self) -> Option<(f64, usize)> { self.going.as_ref().map(|g| g.walk.sum()) }
    pub(super) fn walked(&mut self, fact: &str, v: &serde_json::Value) {
        let now = self.now;
        let Some(g) = &mut self.going else { return };
        if fact == "position@1" { g.walk.at(now, v); } else { g.walk.collected(v); }
        if now >= g.kept + KEEP_MS { (g.kept, g.due) = (now, true); self.note_unwritten(); }
    }
    pub(super) fn walk_page(&mut self, all: bool) -> Option<Page> {
        let g = self.going.as_mut().filter(|g| g.due || all)?;
        g.due = false;
        Some(Page::new(self.options.state.join(WALK), serde_json::to_vec(&g.walk).ok()?))
    }
    pub(super) fn is_walk(&self, p: &Page) -> bool { p.is(&self.options.state.join(WALK)) }
    /// The route is one of the map in use. Without a name: the page says when it was.
    pub(super) fn end_walk(&mut self) {
        let Some(g) = self.going.take() else { return };
        let (far, took) = g.walk.sum();
        let far = if far < 995.0 { format!("{:.0} 米", (far / 10.0).round() * 10.0) } else { format!("{:.1} 公里", far / 1000.0) };
        let said = match g.walk.route("", self.now) {
            None => "没有走动，路线未录制".into(),
            Some(r) => {
                let id = self.maps.now().to_string();
                match self.maps.add_to(&id, "routes", r, self.now) {
                    Ok(route) => { self.note("", || format!("route add {route}")); self.know_kinds(); format!("路线已录制 · {}{far}", if took > 0 { format!("{took} 处 · ") } else { String::new() }) }
                    // What he has walked stays on the disk, for the next start.
                    Err(e) => { self.report("", &format!("the walk: {e}")); return self.say("没能保存路线，下次打开再试".into()) }
                }
            }
        };
        let _ = std::fs::remove_file(self.options.state.join(WALK));
        self.say(said);
    }
    /// Beside each place of what he has made stands its kind, for the day when it is no longer there.
    fn know_kinds(&mut self) {
        let mut told = vec![];
        if let Err(e) = self.game_map().and_then(|b| self.maps.settle(&Base::read(&b)?, &mut told)) { told.push(format!("the kinds of the places: {e}")); }
        for t in told { self.note("", || t); }
    }
    /// The program ended while he walked: what there is becomes a route now.
    pub(super) fn last_walk(&mut self) {
        let Some(walk) = std::fs::read(self.options.state.join(WALK)).ok().and_then(|b| serde_json::from_slice::<Walk>(&b).ok()) else { return };
        self.going = Some(Going { walk, kept: self.now, due: false });
        self.end_walk();
        self.sign = None;
    }

    // ---- where he stands

    /// `position@1` as it is now.
    fn spot(&self) -> Option<serde_json::Value> { serde_json::from_str(&self.facts.get("position@1")?.payload).ok() }
    /// Whether anything finds out where he is, so that marks and ways can be put down: a phone shows only buttons that do something.
    pub fn follows(&self) -> bool { self.giver("position@1").is_some() }
    /// What the key puts down, one after the other: over the game nobody can write or choose from a list. First a mark; then something to
    /// collect, of the kinds that he has put on the map in use most; and then marks with the other signs.
    fn choices(&mut self) -> Vec<What> {
        let mut all: Vec<What> = (0..SIGNS.len()).map(What::Sign).collect();
        let map = self.maps.now().to_string();
        let name = |v: &Value| v["name"].as_str().unwrap_or_default().to_string();
        let mut names: Vec<(String, String)> = self.game_map().ok().and_then(|b| Some(Base::read(&b).ok()?.kinds().iter().map(|k| (k["id"].as_str().unwrap_or_default().to_string(), name(k))).collect())).unwrap_or_default();
        if let Ok(m) = self.maps.map(&map) { names.extend(m.kinds.iter().map(|(i, k)| (i.clone(), name(k)))); }
        let mut kinds: Vec<What> = vec![];
        for id in self.maps.kinds(&map).into_iter().chain(names.iter().map(|n| n.0.clone())) {
            if kinds.len() == KINDS { break; }
            if kinds.iter().any(|k| matches!(k, What::Target(i, _) if *i == id)) { continue; }
            if let Some(n) = names.iter().find(|n| n.0 == id) { kinds.push(What::Target(id, n.1.clone())); }
        }
        all.splice(1..1, kinds);
        all
    }
    /// Puts down one place where he stands, or pressed again another one instead of it.
    pub fn put_down(&mut self) {
        let now = self.now;
        let here = self.spot();
        let near = |p: &Put| here.as_ref().is_none_or(|h| h["chart"] == *self.maps.below(p.spot["chart"].as_str().unwrap_or_default()) && ["x", "y"].iter().map(|k| h[k].as_f64().unwrap_or(0.0) - p.spot[k].as_f64().unwrap_or(0.0)).fold(0.0, f64::hypot) <= GONE);
        let old = self.marks.put.take().filter(|p| now <= p.at + AGAIN_MS && near(p));
        let Some(spot) = old.as_ref().map(|p| p.spot.clone()).or_else(|| self.feet()) else { return self.say("正在定位，稍后再试".into()) };
        let all = old.as_ref().map(|p| p.all.clone()).unwrap_or_else(|| self.choices());
        // Somebody has put one here already.
        if old.is_none() && let Some(l) = self.mark_at(&spot) {
            (self.marks.near, self.marks.sure, self.marks.put, self.marks.all) = (Some(l), now, Some(Put { at: now, spot, all, n: 0, id: None }), None);
            return self.drawn += 1;
        }
        let n = old.as_ref().map_or(0, |p| (p.n + 1) % all.len());
        let was = old.and_then(|p| Some((all.get(p.n)?.clone(), p.id?)));
        let old_id = was.as_ref().map(|w| w.1.clone());
        match self.lay_down(&all[n], &spot, was) {
            Ok(id) => {
                // One with another sign is still the same.
                if matches!(all[n], What::Sign(_)) && old_id.as_ref() != Some(&id) { self.photo = Some(Pictured { map: self.maps.now().into(), id: id.clone(), since: now, picture: None }); }
                // A kind of a map of his own has a name that he wrote: it is shown, and the log has only that it was.
                if let What::Target(_, name) = &all[n] { self.lay_at = Some(now + LAY_MS); self.note("", || "said over the game: the kind of the target".into()); self.sign = Some((self.now + SIGN_MS, name.clone())); } else { self.sign = None; }
                (self.marks.put, self.marks.sure, self.marks.all, self.marks.near) = (Some(Put { at: now, spot, all, n, id: Some(id) }), now, None, None);
                self.drawn += 1;
                self.near_mark();
                self.give_ways();
            }
            Err(e) => { self.report("", &format!("put down: {e}")); self.say("没能放标记，再按一次".into()); }
        }
    }
    /// The id of what is there now instead of `was`.
    fn lay_down(&mut self, what: &What, spot: &Value, was: Option<(What, String)>) -> Result<String, String> {
        let (map, now, mut e) = (self.maps.now().to_string(), self.now, spot.clone());
        match what { What::Sign(i) => (e["kind"], e["tip"], e["made"]) = (json!(signs::kind(SIGNS[*i].name)), json!(SIGNS[*i].says), json!(now)), What::Target(kind, _) => e["kind"] = json!(kind) }
        // The same mark with another sign: whatever leads over it goes on doing so, and it keeps its picture.
        if let (What::Sign(_), Some((What::Sign(_), id))) = (what, &was) {
            if let Some(p) = self.maps.map(&map)?.places.get(id).and_then(|e| e.get("photo")) { e["photo"] = p.clone(); }
            self.maps.change(&map, &[json!(["places", id, e])], now)?;
            self.note("", || format!("map set places {id}"));
            return Ok(id.clone());
        }
        let new = self.maps.add_to(&map, "places", e, now)?;
        self.note("", || format!("map add places {new}"));
        if let Some((_, id)) = was {
            self.maps.change(&map, &[json!(["places", id, null])], now)?;
            self.note("", || format!("map remove places {id}"));
            self.lay_at = Some(now + LAY_MS);
        }
        Ok(new)
    }
    fn read_marks(&mut self) -> Vec<Mark> {
        let t = |v: &Value| v.as_str().unwrap_or_default().to_string();
        self.maps.marks().into_iter().filter_map(|(id, l)| Some(Mark { chart: t(&l["chart"]), at: [l["x"].as_f64()?, l["y"].as_f64()?], z: l["z"].as_f64(), sign: signs::of(l["kind"].as_str()?)?.name.into(), words: t(&l["tip"]), id, all: String::new(), weak: 0.0 })).collect()
    }
    /// The mark that is at this spot already.
    fn mark_at(&mut self, p: &Value) -> Option<Mark> {
        let (chart, x, y, z) = (p["chart"].as_str()?, p["x"].as_f64()?, p["y"].as_f64()?, p["z"].as_f64());
        if self.marks.all.is_none() { self.marks.all = Some(self.read_marks()); }
        let far = |l: &Mark| (l.at[0] - x).hypot(l.at[1] - y);
        self.marks.all.iter().flatten().filter(|l| l.chart == chart && far(l) <= SAME && l.z.zip(z).is_none_or(|(a, b)| (a - b).abs() < SAME)).min_by(|a, b| far(a).total_cmp(&far(b))).cloned()
    }
    /// Where he is, or was last: the chart, x and y.
    pub fn here(&self) -> Option<(String, f64, f64)> { let p = self.spot()?; Some((p["chart"].as_str()?.into(), p["x"].as_f64()?, p["y"].as_f64()?)) }
    /// Of which part of the game's picture one is wanted, and for which mark. One that is here is kept as soon as it is sure that he walks:
    /// else there would be a menu on it.
    pub fn photo(&mut self) -> Option<(String, crate::picture::Rect)> {
        if self.photo.is_none() && self.view.0 && self.now >= self.view.1 { self.view.1 = self.now + VIEW_MS; self.photo = Some(Pictured { map: String::new(), id: String::new(), since: self.now, picture: None }); }
        let p = self.photo.as_ref()?;
        let game = self.slots.values().find_map(|s| s.manifest.game.as_ref());
        let at = game.filter(|g| self.game == super::Game::Front && !self.whole && (p.picture.is_some() || self.now <= p.since + PHOTO_MS) && self.open.contains(&format!("{}:walking", g.id)) && !self.open.contains(&format!("{}:map", g.id)))
            .and_then(|g| g.photo()).and_then(|a| self.place(&a).inside(self.size));
        let Some(at) = at else { if self.photo.take().is_some_and(|p| p.id == SHOT) { self.say("走动时才能截图".into()); } return None };
        if p.picture.is_none() { return Some((p.id.clone(), at)); }
        if self.now < p.since + HOLD_MS { return None; }
        let p = self.photo.take()?;
        if p.id.is_empty() { self.view.2 = p.picture.map(|b| (p.since, b.into())); return None; }
        if p.id == SHOT { self.shots.push(Kept { at: p.since, spot: self.shot_at.take(), picture: p.picture?.into() }); self.say("已截图".into()); return None; }
        if let Err(e) = self.maps.photo(&p.map, &p.id, &p.picture?, self.now) { self.report("", &format!("the picture of a mark: {e}")); }
        None
    }
    /// Whether he may want to show what he sees.
    pub fn views(&mut self, on: bool) { self.view.0 = on; if !on { self.view.2 = None; } }
    /// What he saw last while he played, and when.
    pub fn seen(&self) -> Option<(u64, Arc<[u8]>)> { self.view.2.clone().filter(|v| self.now < v.0 + VIEW_GOOD_MS) }
    /// `None`: there was none that fits.
    pub fn photo_taken(&mut self, id: &str, picture: Option<Vec<u8>>) {
        let now = self.now;
        // He may have put down another one in the meantime.
        let Some(p) = self.photo.as_mut().filter(|p| p.id == id) else { return };
        if picture.is_some() { (p.since, p.picture) = (now, picture); } else { self.photo = None; }
    }
    /// What others have put there; `mine`: the names here of his own among them.
    pub fn light<'a>(&mut self, all: impl Iterator<Item = &'a crate::commons::Mark>, mine: &BTreeMap<String, String>) {
        // The words of one that spoils something stand on the page, where he can choose to read them.
        self.marks.others = all.map(|l| Mark { id: mine.get(&l.id).cloned().unwrap_or_default(), chart: l.chart.clone(), at: [l.x, l.y], z: l.z, sign: l.sign().into(), words: l.said(), all: l.id.clone(), weak: l.weak() * WEAK }).collect();
        self.near_mark();
    }
    /// What players say of each place of the map, the most useful first: only what has words, and is no question.
    pub fn voiced(&self) -> &BTreeMap<String, Vec<Voice>> { &self.marks.said }
    pub fn voices(&mut self, said: BTreeMap<String, Vec<Voice>>) { if self.marks.said != said { self.marks.said = said; self.drawn += 1; } }
    /// A plugin shows a panel: the one with `said` in it is where all of that opens.
    pub(super) fn frames(&mut self, plugin: &str, p: &Arc<Panel>) { if p.pieces.iter().any(|p| matches!(p, Piece::Said(..))) { self.marks.frame = Some((plugin.into(), p.clone())); } }
    /// The panel with heads and words in the place of each `said`, and below them the key that opens all of it, with how much more there is.
    /// `sample`: for the page, with an example of it. Nothing: there is nothing to show in it.
    pub fn spoken(&self, p: &Arc<Panel>, sample: bool) -> Option<Arc<Panel>> {
        if !p.pieces.iter().any(|p| matches!(p, Piece::Said(..))) { return Some(p.clone()); }
        let key = self.called("", "near").filter(|_| !self.held_by_others("", "near"));
        let example: Vec<Voice> = SAMPLE.iter().map(|s| Voice { who: String::new(), by: s.0.into(), words: s.1.into() }).collect();
        let (none, mut pieces) = (vec![], Vec::with_capacity(p.pieces.len() + 24));
        for piece in &p.pieces {
            let Piece::Said(place, most, more) = piece else { pieces.push(piece.clone()); continue };
            let all = if sample || place.is_empty() { &example } else { self.marks.said.get(place).unwrap_or(&none) };
            let shown = all.len().min(*most as usize);
            let rest = all.len() - shown + *more as usize;
            if shown == 0 && (rest == 0 || key.is_none()) { continue; }
            pieces.push(Piece::Column("said"));
            for v in &all[..shown] { pieces.extend([Piece::Row("plain"), Piece::Head(v.by.chars().take(1).collect(), tone(v)), Piece::Column("plain"), Piece::Text(v.by.clone(), "note"), Piece::Text(v.words.clone(), "text"), Piece::End, Piece::End]); }
            if rest > 0 && let Some(k) = &key { pieces.extend([Piece::Row("plain"), Piece::Key("near".into(), k.clone()), Piece::Text(format!("还有 {rest} 条"), "note"), Piece::End]); }
            pieces.push(Piece::End);
        }
        pieces.iter().any(|p| matches!(p, Piece::Text(..) | Piece::Image(..) | Piece::Arrow(..) | Piece::Key(..))).then(|| Arc::new(Panel { pieces, ..(**p).clone() }))
    }
    /// Where all that is said opens: at the point from which that panel grows, as he has put it, and to the same sides of it. In shares
    /// of the game's picture, or on the screen itself where the panel is not with the game. Nothing before a plugin has shown such a panel.
    fn said_at(&self) -> Option<Value> {
        let (plugin, p) = self.marks.frame.as_ref()?;
        let own = self.own.get(&(plugin.clone(), p.id.clone())).copied().unwrap_or_default();
        let (p, (side, down)) = (self.edged(p), crate::draw::layout::sides(p));
        if let Some(s) = own.screen { return Some(json!({ "screen": s, "side": side, "down": down })) }
        let ((x, y), u) = (crate::draw::layout::hang(&p, self.size), crate::picture::unit(self.size));
        (self.size.0 > 0 && self.size.1 > 0).then(|| json!({ "x": (x + own.x * u) / self.size.0 as f32, "y": (y + own.y * u) / self.size.1 as f32, "side": side, "down": down }))
    }
    /// The marks of everybody's that he has stood at since this was asked last.
    pub fn stood(&mut self) -> BTreeSet<String> { std::mem::take(&mut self.marks.stood) }
    /// What has brought him to something since this was asked last.
    pub fn helped(&mut self) -> BTreeSet<String> { std::mem::take(&mut self.marks.helped) }
    /// Places and the ways to them that he has put off since this was asked last.
    pub fn refused(&mut self) -> Vec<(String, String)> { std::mem::take(&mut self.marks.refused) }
    /// "Later": the way there is no good for him, or the arrow is not.
    pub(super) fn put_off(&mut self, id: &str) { if let Some(b) = self.marks.by.iter().find(|b| b.0 == id) { self.marks.refused.push(b.clone()); } }
    /// `collected@1` as it comes: something new in it was found by who had just stood at a sign.
    pub fn brought(&mut self, v: Option<&str>) {
        let v: Value = v.and_then(|p| serde_json::from_str(p).ok()).unwrap_or_default();
        let new: BTreeSet<String> = v["last"].as_array().into_iter().flatten().filter_map(|l| Some(l["id"].as_str()?.to_string())).collect();
        let fresh: BTreeSet<&str> = self.marks.had.iter().flat_map(|h| new.iter().filter(move |n| !h.contains(*n))).map(String::as_str).collect();
        let (some, route) = (!fresh.is_empty(), self.maps.route_to(&fresh).map(String::from));
        let (now, l) = (self.now, &mut self.marks);
        l.when.retain(|_, t| now <= *t + BROUGHT_MS);
        if some { l.helped.extend(std::mem::take(&mut l.when).into_keys().chain(route)); }
        l.had = Some(new);
    }
    /// The ways that others have walked, one to each place at most.
    pub fn led_by_others(&mut self, ways: BTreeMap<String, Value>) { if self.maps.led_by(ways) { self.give_ways(); } }
    /// What others have found, and where one stands to take what the map has.
    pub fn beside(&mut self, new: maps::Beside) { if self.maps.beside(new) { self.lay_at = Some(self.now + LAY_MS); } }
    /// The mark that he has just put down, while the key still gives it another sign.
    pub fn fresh(&self) -> Option<&str> { self.marks.put.as_ref().filter(|p| self.now <= p.at + AGAIN_MS)?.id.as_deref() }
    /// Which mark he sees from where he stands: the nearest, and only that one. One above or below him is as far away as it is high.
    pub(super) fn near_mark(&mut self) {
        let Some(p) = self.spot() else { return };
        let (Some(chart), Some(x), Some(y)) = (p["chart"].as_str(), p["x"].as_f64(), p["y"].as_f64()) else { return };
        if self.marks.all.is_none() { self.marks.all = Some(self.read_marks()); }
        let l = &mut self.marks;
        l.sure = self.now;
        let far = |l: &Mark| (l.at[0] - x).hypot(l.at[1] - y).hypot(l.z.zip(p["z"].as_f64()).map_or(0.0, |(a, b)| a - b));
        let rank = |o: &Mark| far(o) + o.weak - if l.near.as_ref().is_some_and(|n| n.id == o.id && n.all == o.all) { STAYS } else { 0.0 };
        let own: BTreeSet<&str> = l.all.iter().flatten().map(|o| o.id.as_str()).collect();
        // His own are as he has them now, whatever others see of them yet.
        let new = l.all.iter().flatten().chain(l.others.iter().filter(|o| o.id.is_empty() || !own.contains(o.id.as_str()))).filter(|o| self.maps.below(&o.chart) == chart).map(|o| (rank(o), o)).filter(|o| o.0 <= LIT).min_by(|a, b| a.0.total_cmp(&b.0)).map(|o| o.1.clone());
        // Also one of his own here is one of everybody's.
        if let Some(n) = &new { let all = if n.all.is_empty() { l.others.iter().find(|o| o.id == n.id).map(|o| o.all.clone()) } else { Some(n.all.clone()) }; if let Some(a) = all { l.when.insert(a.clone(), l.sure); l.stood.insert(a); } }
        if new != l.near {
            l.near = new;
            self.drawn += 1;
        }
    }
    pub(super) fn led_over(&mut self, led: Option<&str>) {
        let v: Value = led.and_then(|p| serde_json::from_str(p).ok()).unwrap_or_default();
        let to = v["to"].as_str().unwrap_or_default();
        let by = (to.to_string(), v["way"].as_str().unwrap_or_default().to_string());
        if !to.is_empty() && self.marks.by[0] != by { self.marks.by[1] = std::mem::replace(&mut self.marks.by[0], by); }
        let over = &mut self.marks.over;
        if over.0 != to { *over = (to.into(), BTreeSet::new()); }
        over.1.extend(v["lamps"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).map(String::from));
        self.drawn += 1;
    }
    pub(super) fn mark_due(&self) -> Option<u64> { (self.marks.near.is_some() && !self.facts.contains_key("position@1")).then_some(self.marks.sure + LOST_MS) }
    pub(super) fn leave_mark(&mut self) {
        if self.facts.contains_key("position@1") { self.marks.sure = self.now; } else if self.mark_due().is_some_and(|t| t <= self.now) { self.marks.near = None; self.drawn += 1; }
    }
    pub(super) fn mark_panels(&self) -> Vec<(String, Arc<Panel>)> {
        let Some(l) = &self.marks.near else { return vec![] };
        if self.marks.over.1.contains(&l.id) && self.marks.put.as_ref().is_none_or(|p| self.now > p.at + AGAIN_MS) { return vec![] }
        let mut pieces = vec![Piece::Row("free"), Piece::Image(l.sign.clone(), "lamp")];
        if !l.words.is_empty() { pieces.push(Piece::Text(l.words.clone(), "text")); }
        pieces.push(Piece::End);
        vec![(String::new(), Arc::new(Panel { id: "mark".into(), at: MARK, movable: true, pieces }))]
    }

    /// One of the keys that the program itself has.
    pub fn own_key(&mut self, key: &str) {
        self.note("", || format!("key {key}"));
        match key {
            "walk" => self.walk_or_end(),
            // On a phone there is no window over the game to write in: the mark is put down as it is.
            "mark" if self.options.phone => self.put_down(),
            "mark" | "near" => self.calls(key == "mark"),
            "shot" => (self.photo, self.shot_at) = (Some(Pictured { map: String::new(), id: SHOT.into(), since: self.now, picture: None }), self.feet()),
            _ => self.noted(),
        }
    }
    /// Where something that he puts down now lies: on a floor it is put on that one.
    fn feet(&self) -> Option<Value> {
        let at = self.spot()?;
        let mut e = json!({ "chart": if at["on"].is_string() { &at["on"] } else { &at["chart"] }, "x": at["x"], "y": at["y"] });
        if at["z"].is_number() { e["z"] = at["z"].clone(); }
        Some(e)
    }
    /// He calls the window. For a new mark it comes before the game, and what he saw a moment ago lies among his pictures; for what is said
    /// where he is it lies on the game, and a picture is what he makes with its own key.
    fn calls(&mut self, put: bool) {
        let Some(spot) = self.feet() else { return self.say("正在定位，稍后再试".into()) };
        if put && let Some((at, picture)) = self.view.2.take().filter(|v| self.now < v.0 + VIEW_NOW_MS) { self.shots.push(Kept { at, spot: Some(spot.clone()), picture }); }
        self.wish = Some(Wish { put, at: if put { None } else { self.said_at() }, spot });
    }
    /// Nothing is said where he is: the window stays away.
    pub fn nothing_near(&mut self) { self.say("附近没有点位".into()); }
    /// The pictures that he has made since this was asked last, and whether he has called the window.
    pub fn shots(&mut self) -> Vec<Kept> { std::mem::take(&mut self.shots) }
    pub fn wish(&mut self) -> Option<Wish> { self.wish.take() }
    /// One line over the game, for a moment.
    pub(super) fn say(&mut self, text: String) { self.note("", || format!("said over the game: {text}")); self.sign = Some((self.now + SIGN_MS, text)); self.drawn += 1; }
}
