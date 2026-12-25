//! When something seems to go wrong with the place of the player, or of what was seen to be taken: judged from the facts alone, whichever
//! plugin gives them. What it says goes to the log, and so do a few small pictures; nobody else hears of it.

use crate::journal::Why;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// So long he must have been seen on the move without being found, on so many pictures that differ.
const LOST_MS: u64 = 30_000;
const LOST: usize = 8;
/// Nobody goes that far in that time: metres, and a second at most between the two.
const FAR: f64 = 120.0;
const SOON: u64 = 1500;
/// Back on the chart he was on so short a time ago.
const BACK: u64 = 10_000;
/// How long what the opened map showed and where he was before may be apart.
const OLD: u64 = 8_000;
/// How often the same is worth pictures in one run, and how far apart.
const TIMES: u32 = 4;
const APART: u64 = 120_000;
const SAY: u64 = 10_000;

#[derive(Clone, PartialEq, Debug)]
struct Here { chart: String, or: Vec<String>, x: f64, y: f64, at: u64 }
impl Here {
    fn read(v: &Value, at: u64) -> Option<Here> {
        let or = v["or"].as_array().into_iter().flatten().filter_map(|o| o.as_str().map(String::from)).collect();
        Some(Here { chart: v["chart"].as_str()?.into(), or, x: v["x"].as_f64()?, y: v["y"].as_f64()?, at })
    }
    fn text(&self, v: &Value) -> String { format!("{} {:.1} {:.1}, sure {}{}", self.chart, self.x, self.y, v["sure"], if self.or.is_empty() { String::new() } else { format!(", or {}", self.or.join(", ")) }) }
}

#[derive(Default)]
pub struct Moments {
    here: Option<Here>,
    /// Since when he is known, and when that was said last.
    since: u64, said: u64,
    /// Where he was last, also when he no longer is.
    last: Option<Here>,
    /// The chart before this one, and when he left it.
    left: Option<(String, u64)>,
    /// When something new was seen of the minimap since he was lost.
    seen: Vec<u64>,
    map: bool,
    taken: Option<BTreeSet<String>>,
    times: BTreeMap<Why, (u32, u64)>,
    /// For how long he was known, in all.
    known: u64,
}

/// What is worth a line, and what is worth pictures.
pub type Said = (Option<String>, Option<Why>);

impl Moments {
    fn worth(&mut self, why: Why, now: u64) -> Option<Why> {
        // What was taken costs one small picture, and the oldest go.
        if why == Why::Taken { return Some(why); }
        let t = self.times.entry(why).or_default();
        if t.0 == TIMES || t.0 > 0 && now < t.1 + APART { return None; }
        *t = (t.0 + 1, now);
        Some(why)
    }

    /// `position@1` is new, or gone.
    pub fn position(&mut self, now: u64, v: Option<&Value>) -> Said {
        let Some((v, h)) = v.and_then(|v| Some((v, Here::read(v, now)?))) else {
            if self.here.take().is_none() { return (None, None); }
            self.known += now - self.since;
            self.seen.clear();
            return (Some(format!("position gone after {} s", (now - self.since) / 1000)), None);
        };
        self.seen.clear();
        let Some(old) = self.here.replace(h.clone()) else {
            (self.since, self.said, self.last) = (now, now, Some(h.clone()));
            return (Some(format!("position {}", h.text(v))), None);
        };
        self.last = Some(h.clone());
        let mut why = None;
        let mut text = None;
        if old.chart != h.chart {
            text = Some(format!("position {}, before on {} at {:.1} {:.1}", h.text(v), old.chart, old.x, old.y));
            if self.left.as_ref().is_some_and(|(c, at)| *c == h.chart && now < at + BACK) { why = Some(Why::Jump); }
            self.left = Some((old.chart, now));
        } else {
            let far = (h.x - old.x).hypot(h.y - old.y);
            if far > FAR && now < old.at + SOON { text = Some(format!("position {}, {far:.0} from where he was {} ms before", h.text(v), now - old.at)); why = Some(Why::Jump); }
            else if now >= self.said + SAY && far > 0.0 { text = Some(format!("position {}", h.text(v))); }
        }
        if text.is_some() { self.said = now; }
        (text, why.and_then(|w| self.worth(w, now)))
    }
    /// `map@1`: what the opened map shows. It opens on the player, so what it shows first is where he is.
    pub fn map(&mut self, now: u64, v: Option<&Value>) -> Said {
        let Some((v, m)) = v.and_then(|v| Some((v, Here::read(v, now)?))) else { return (std::mem::take(&mut self.map).then(|| "opened map gone".into()), None) };
        if std::mem::replace(&mut self.map, true) { return (None, None); }
        let (wide, high) = (v["wide"].as_f64().unwrap_or(f64::MAX), v["high"].as_f64().unwrap_or(f64::MAX));
        let text = format!("opened map {} {:.0} {:.0}, {wide:.0} x {high:.0}", m.chart, m.x, m.y);
        let other = self.last.as_ref().filter(|l| now < l.at + OLD).is_some_and(|l| if l.chart == m.chart { (l.x - m.x).abs() > wide * 0.6 || (l.y - m.y).abs() > high * 0.6 } else { !l.or.contains(&m.chart) });
        (Some(if other { format!("{text}: not where he was") } else { text }), if other { self.worth(Why::Differs, now) } else { None })
    }
    /// `taken@1`: what the game itself shows as taken. The first time it is only what was known before.
    pub fn taken(&mut self, now: u64, v: Option<&Value>) -> Said {
        let Some(v) = v else { return (None, None) };
        let all: BTreeSet<String> = v["taken"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect();
        let Some(old) = self.taken.replace(all.clone()) else { return (Some(format!("{} seen to be taken before", all.len())), None) };
        let new: Vec<&str> = all.difference(&old).map(String::as_str).collect();
        if new.is_empty() { return (None, None); }
        (Some(format!("seen to be taken: {}", new.join(", "))), self.worth(Why::Taken, now))
    }
    /// A plugin has read a minimap that differs from the one before.
    pub fn piece(&mut self, now: u64) -> Option<Why> {
        if self.here.is_some() { return None; }
        self.seen.retain(|t| t + LOST_MS * 2 > now);
        self.seen.push(now);
        if self.seen.len() < LOST || self.seen.first().is_none_or(|t| now < t + LOST_MS) { return None; }
        self.seen.clear();
        self.worth(Why::Lost, now)
    }
    /// For how long he was known since the last time this was asked, in milliseconds.
    pub fn known(&mut self, now: u64) -> u64 {
        if self.here.is_some() { self.known += now.saturating_sub(self.since); self.since = now; }
        std::mem::take(&mut self.known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(chart: &str, x: f64) -> Value { json!({ "chart": chart, "or": ["roof"], "x": x, "y": 0.0, "sure": 0.7 }) }

    #[test]
    fn a_player_who_jumps() {
        let mut m = Moments::default();
        assert_eq!(m.position(1000, Some(&at("city", 0.0))), (Some("position city 0.0 0.0, sure 0.7, or roof".into()), None));
        assert_eq!(m.position(2000, Some(&at("city", 20.0))), (None, None), "nobody needs every step");
        assert_eq!(m.position(3000, Some(&at("city", 300.0))).1, Some(Why::Jump));
        assert_eq!(m.position(4000, Some(&at("city", 0.0))).1, None, "not over and over");
        // Gone in between, as when he travels: that is no jump.
        assert_eq!(m.position(200_000, None), (Some("position gone after 199 s".into()), None));
        assert_eq!(m.position(201_000, Some(&at("city", 5000.0))).1, None);
        assert_eq!(m.position(202_000, Some(&at("cellar", 5000.0))).1, None, "down the stairs");
        assert_eq!(m.position(204_000, Some(&at("city", 5000.0))).1, Some(Why::Jump), "and up again at once");
        assert_eq!(m.known(205_000), 199_000 + 4000);
        assert_eq!(m.known(206_000), 1000);
    }
    #[test]
    fn a_player_who_is_not_found() {
        let mut m = Moments::default();
        let walk = |m: &mut Moments, from: u64, every: u64| (0..12).find_map(|i| m.piece(from + i * every).map(|w| (w, i)));
        assert_eq!(walk(&mut m, 0, 3000), Some((Why::Lost, 10)));
        assert_eq!(walk(&mut m, 60_000, 3000), None, "once is enough for a while");
        assert_eq!(walk(&mut m, 300_000, 9000), None, "he stands most of the time");
        m.position(500_000, Some(&at("city", 0.0)));
        assert_eq!(walk(&mut m, 500_000, 3000), None);
    }
    #[test]
    fn an_opened_map_that_shows_another_place() {
        let mut m = Moments::default();
        let map = |chart: &str, x: f64| json!({ "chart": chart, "x": x, "y": 0.0, "wide": 400.0, "high": 300.0 });
        m.position(1000, Some(&at("city", 0.0)));
        m.position(2000, None);
        assert_eq!(m.map(3000, Some(&map("city", 100.0))), (Some("opened map city 100 0, 400 x 300".into()), None));
        assert_eq!(m.map(4000, Some(&map("island", 0.0))), (None, None), "the player looks around");
        assert_eq!(m.map(5000, None).0, Some("opened map gone".into()));
        assert_eq!(m.map(6000, Some(&map("roof", 0.0))).1, None, "that one looks the same there");
        m.map(6500, None);
        assert_eq!(m.map(7000, Some(&map("island", 0.0))).1, Some(Why::Differs));
        m.map(7500, None);
        assert_eq!(m.map(60_000, Some(&map("island", 0.0))).1, None, "that was long ago");
    }
    #[test]
    fn what_was_seen_to_be_taken() {
        let mut m = Moments::default();
        assert_eq!(m.taken(0, Some(&json!({ "taken": ["a", "b"], "left": [] }))), (Some("2 seen to be taken before".into()), None));
        assert_eq!(m.taken(1, Some(&json!({ "taken": ["a", "b"], "left": ["c"] }))), (None, None));
        assert_eq!(m.taken(2, Some(&json!({ "taken": ["a", "b", "d"], "left": [] }))), (Some("seen to be taken: d".into()), Some(Why::Taken)));
    }
}
