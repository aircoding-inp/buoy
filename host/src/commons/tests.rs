use super::*;

fn me() -> Me { Me { me: "ab".repeat(32), ..Me::default() } }
/// His marks, as `settle` gets them.
fn put(all: &[(&str, &str)]) -> BTreeMap<String, (Value, String)> { all.iter().map(|(id, sign)| (id.to_string(), (json!({ "do": "mark", "chart": "g", "grid": 1, "x": 1, "y": 2, "kind": format!("sign.{sign}"), "words": "" }), String::new()))).collect() }
const A: &str = "00000000000000a1";
const B: &str = "00000000000000b2";
/// Those that he has shared.
fn shared(all: &[(&str, &str)]) -> Ledger { let mut l = Ledger::default(); for (id, _) in all { l.publish(&me(), "game", &format!("mark/{id}")); } l.settle("mark", &put(all), &BTreeSet::new()); l }
fn said(all: &[(About, Value)]) -> Vec<String> { all.iter().map(|o| o.1["do"].as_str().unwrap().to_string()).collect() }
/// Everything goes well.
fn go(l: &mut Ledger) -> Vec<String> {
    let all = l.orders("game", |_| Some(json!({ "buoy": "map@1" })), false);
    for (a, _) in &all { if *a != About::Mine { l.heard(a, &json!({ "ok": 1, "state": "lit" })); } }
    said(&all)
}

#[test]
fn only_what_he_shares_goes_there_and_once() {
    let mut l = shared(&[(A, "eye")]);
    // What he only put down is his alone.
    l.settle("mark", &put(&[(A, "eye"), (B, "up")]), &BTreeSet::new());
    let first = l.orders("game", |_| None, false);
    assert_eq!((said(&first), &first[0].1["id"]), (vec!["mark".to_string(), "mine".into()], &json!(A)));
    // The answer was lost: the same goes again, by the same name.
    assert_eq!(l.orders("game", |_| None, false), first);
    assert_eq!(go(&mut l), ["mark", "mine"]);
    assert!(go(&mut l).is_empty() && !l.waits());
    // Changed, also if the program was closed in between; and no longer there, or in his own words.
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    l.settle("mark", &put(&[(A, "door")]), &BTreeSet::new());
    assert_eq!(go(&mut l), ["mark", "mine"]);
    // The file with it was broken: then nothing is taken away there. That is for him to do.
    l.settle("mark", &BTreeMap::new(), &BTreeSet::new());
    assert!(go(&mut l).is_empty() && l.things.len() == 1);
    l.settle("mark", &BTreeMap::new(), &[A.to_string()].into());
    assert_eq!(go(&mut l), ["out", "mine"]);
    assert!(l.things.is_empty() && !l.waits());
}

#[test]
fn nobody_reads_the_number_from_an_id() {
    let m = me();
    let id = m.id(&["game", "say"]);
    assert!(!m.me.contains(&id) && id != Me { me: "cd".repeat(32), ..Me::default() }.id(&["game", "say"]));
    assert_ne!(m.id(&["ab", "c"]), m.id(&["a", "bc"]));
    let (a, b) = (Me::new().unwrap(), Me::new().unwrap());
    assert!(a.good() && b.good() && a.me != b.me && !Me::default().good());
}

/// While a game is closed there only what he takes back goes, and the rest when it is open again.
#[test]
fn a_closed_game_takes_nothing() {
    let mut l = shared(&[(A, "eye")]);
    go(&mut l);
    l.settle("mark", &put(&[(A, "up")]), &BTreeSet::new());
    let all = l.orders("game", |_| None, false);
    assert_eq!(l.heard(&all[0].0, &json!({ "ok": 0, "why": "off" })), Came::Later);
    assert!(l.shut && !l.waits() && l.orders("game", |_| None, true).is_empty());
    let mut back = Ledger { shut: true, ..serde_json::from_value(json!(l)).unwrap() };
    back.leave(&format!("mark/{A}"));
    assert!(back.waits());
    assert_eq!(said(&back.orders("game", |_| None, false)), ["out"]);
    l.shut = false;
    l.again();
    assert_eq!(go(&mut l), ["mark", "mine"]);
}

/// Off and on again, taken back, or never answered: only what he walked under the word that holds now.
#[test]
fn only_what_he_walks_while_it_is_on_may_go() {
    let mut m = Me::default();
    assert!(!m.may("t", "") && !m.may("t", &mark("", "t")));
    m.shares(true).unwrap();
    let (first, way) = (mark(&m.turn, "t"), m.way.clone());
    assert!(m.may("t", &first) && !m.may("u", &first) && !m.may("t", "") && !first.contains(&m.turn));
    // Asked once more it stays as it is, also after the program was closed.
    let mut m: Me = serde_json::from_value(json!(m)).unwrap();
    m.shares(true).unwrap();
    assert!(m.may("t", &first));
    m.shares(false).unwrap();
    assert!(!m.may("t", &first) && !m.may("t", &mark("", "t")));
    m.shares(true).unwrap();
    assert!(!m.may("t", &first) && m.way == way);
    // Whatever may lie there is taken back, and what waited does not follow.
    let second = mark(&m.turn, "t");
    (m.walks, m.tried) = (vec!["a".into()], vec!["b".into()]);
    m.unwalk().unwrap();
    assert!(m.back == ["a", "b"] && m.walks.is_empty() && m.tried.is_empty() && m.share && !m.may("t", &second));
}

/// What goes there of his ways tells neither who he is nor that two are by the same one, except at one place; and only he can take them back.
#[test]
fn a_way_says_nothing_of_him() {
    // RFC 4231, the second.
    assert_eq!(keyed("Jefe", "what do ya want for nothing?"), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    let m = Me { way: "ef".repeat(32), ..me() };
    let w = |id: &str, place: &str| m.walk(id, json!({ "game": "g", "place": place, "spots": [] }));
    let (a, b, c) = (w("t|0", "p"), w("t|1", "p"), w("t|2", "q"));
    assert_eq!((&a["voice"], a["voice"] == c["voice"], a["id"] == b["id"], a["id"].as_str().unwrap().len()), (&b["voice"], false, false, 16));
    assert_eq!(a["gone"], hex(&Sha256::digest(m.word(a["id"].as_str().unwrap()))));
    // Places that no map has are told apart by where they are, or one voice would say all that he found of a kind.
    let f = |id: &str, x: f64| m.walk(id, json!({ "game": "g", "kind": "k", "chart": "c", "grid": 1, "spots": [[0, 0, 0], [9, x, 5]] }))["voice"].clone();
    assert!(f("t|3", 100.0) == f("t|4", 103.0) && f("t|3", 100.0) != f("t|5", 400.0));
    let all = format!("{a}{b}{c}");
    assert!(!all.contains(&m.me) && !all.contains(&m.way) && !all.contains(&m.word(a["id"].as_str().unwrap())) && !all.contains("t|"));
}

/// Who plays for months has more of them than fit in one list, and wants the first back too.
#[test]
fn all_that_was_walked_can_be_taken_back() {
    let mut m = Me { way: "ef".repeat(32), ..me() };
    for i in 0..6000 { m.walked(&format!("{i:016x}")); m.walked(&format!("{i:016x}")); }
    let m: Me = serde_json::from_value(json!(m)).unwrap();
    assert_eq!((m.walks.len(), m.walks[0].as_str()), (6000, "0000000000000000"));
}

#[test]
fn an_answer_that_comes_late_undoes_nothing() {
    let mut l = shared(&[(A, "eye")]);
    let first = l.orders("game", |_| None, false);
    // While it is on its way he gives it another sign, and then takes it back.
    l.settle("mark", &put(&[(A, "up")]), &BTreeSet::new());
    l.heard(&first[0].0, &json!({ "ok": 1, "state": "lit" }));
    assert_eq!(said(&l.orders("game", |_| None, false)), ["mark", "mine"], "the other sign is still to go");
    l.leave(&format!("mark/{A}"));
    let out = l.orders("game", |_| None, false);
    assert_eq!(said(&out)[0], "out");
    // And shares it again before that is answered.
    l.publish(&me(), "game", &format!("mark/{A}"));
    l.heard(&out[0].0, &json!({ "ok": 1 }));
    assert_eq!(said(&l.orders("game", |_| None, false))[0], "mark");
}

#[test]
fn what_is_not_taken_is_not_sent_for_ever() {
    let mut l = shared(&[(A, "eye"), (B, "eye")]);
    let put = |l: &mut Ledger, n: usize, v: Value| { let a = l.orders("game", |_| None, false); l.heard(&a[n].0, &v) };
    assert_eq!(put(&mut l, 0, json!({ "ok": 1, "state": "lit" })), Came::Done);
    assert_eq!(put(&mut l, 0, json!({ "ok": 0, "why": "often" })), Came::Later);
    assert!(!l.waits() && l.orders("game", |_| None, false).is_empty(), "not at once");
    l.again();
    assert!(l.waits());
    assert_eq!(put(&mut l, 0, json!({ "ok": 0, "why": "full" })), Came::Never);
    assert!(!l.waits() && l.things[&format!("mark/{B}")].why == "full");
    // One is taken back: there is room.
    l.leave(&format!("mark/{A}"));
    assert_eq!(go(&mut l), ["out", "mine"]);
    assert_eq!(go(&mut l), ["mark", "mine"]);
    // One that is hidden stays so.
    l.stands(&[json!({ "id": B, "state": "hidden", "up": 3, "led": 2 })]);
    assert!(go(&mut l).is_empty());
    assert_eq!((l.things[&format!("mark/{B}")].up, l.things[&format!("mark/{B}")].led), (3, 2));
}

/// One that we have taken away is known there no more: it does not go again by itself, but it does when he shares it once more.
#[test]
fn what_was_put_away_does_not_come_back_by_itself() {
    let mut l = shared(&[(A, "eye")]);
    go(&mut l);
    l.stands(&[json!({ "id": A, "state": "gone" })]);
    assert!(go(&mut l).is_empty());
    l.stands(&[]);
    // Also after a start, and when his marks are read again.
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    l.settle("mark", &put(&[(A, "eye")]), &BTreeSet::new());
    assert!(!l.waits() && go(&mut l).is_empty());
    l.publish(&me(), "game", &format!("mark/{A}"));
    l.settle("mark", &put(&[(A, "eye")]), &BTreeSet::new());
    assert_eq!(go(&mut l), ["mark", "mine"]);
}

/// There is no room for one now: that goes by, and what is smaller goes on meanwhile.
#[test]
fn what_has_to_wait_holds_up_nothing() {
    let (map, route) = ("map/0a1b2c3d4e5f6071", "route/1a1b2c3d4e5f6071");
    let mut l = Ledger::default();
    for k in [map, route] { l.publish(&me(), "game", k); }
    l.settle("map", &BTreeMap::from([(map[4..].to_string(), (Value::Null, "5".into()))]), &BTreeSet::new());
    l.settle("route", &BTreeMap::from([(route[6..].to_string(), (json!({ "do": "route", "stops": [] }), String::new()))]), &BTreeSet::new());
    let whole = |_: &str| Some(json!({ "x": "y".repeat(1 << 20) }));
    let first = l.orders("game", whole, false);
    assert_eq!(said(&first), ["route", "mine"], "a large one goes alone");
    assert_eq!(l.heard(&first[0].0, &json!({ "ok": 0, "why": "room" })), Came::Later);
    assert_eq!((l.things[route].state.as_str(), l.things[route].why.as_str(), l.waits()), ("", "", true));
    let next = l.orders("game", whole, false);
    assert_eq!(said(&next), ["map", "mine"]);
    l.heard(&next[0].0, &json!({ "ok": 1, "state": "lit" }));
    assert!(!l.waits() && l.orders("game", whole, false).is_empty(), "it waits until it is tried again");
    l.again();
    assert_eq!(said(&l.orders("game", whole, false)), ["route", "mine"]);
}

/// So many reports in one hour are too many: his marks go on, and one that he shares once more himself is tried at once.
#[test]
fn what_he_says_of_others_waits_alone() {
    let mut l = shared(&[(A, "eye")]);
    let key = format!("mark/{A}");
    l.bad(B).unwrap();
    let all = l.orders("game", |_| None, false);
    assert_eq!(said(&all), ["report", "mark", "mine"]);
    for (a, _) in &all[..2] { assert_eq!(l.heard(a, &json!({ "ok": 0, "why": "often" })), Came::Later); }
    assert!(!l.waits() && l.orders("game", |_| None, false).is_empty());
    l.publish(&me(), "game", &key);
    assert!(l.waits());
    assert_eq!(go(&mut l), ["mark", "mine"]);
    assert!(!l.waits());
    l.again();
    assert_eq!(go(&mut l), ["report", "mine"]);
}

/// What is no place, or has a number that is none, is left out: a wrong place is worse than none.
#[test]
fn a_find_of_others_is_a_place_or_nothing() {
    let on = Block { chart: "g".into(), grid: 3, at: [0.0, 0.0, 512.0], file: String::new() };
    let all = json!([
        { "place": "b.1", "kind": "box", "at": [1.5, 2, 3], "sure": 0 }, { "place": "b.2", "kind": "box", "at": [1, 2], "sure": 1, "stand": [1, 2] },
        { "place": "b.3", "kind": "box", "at": [1, "2"] }, { "place": "b.4", "at": [1, 2] }, { "place": "b.5", "kind": "box", "at": [1e9, 2] }, { "place": "p", "kind": "box", "at": [1, 2], "stand": [4, 5, 6] },
    ]);
    let l = ground(all.as_array().unwrap(), Some(&on));
    assert!(l.iter().all(|g| g.grid == 3));
    assert_eq!(l.iter().map(|g| g.find().is_some()).collect::<Vec<_>>(), [true, true, false, false, false, false]);
    assert_eq!(l[0].find().unwrap(), json!({ "kind": "box", "chart": "g", "x": 1.5, "y": 2.0, "z": 3.0, "within": 8.0, "maybe": true }));
    assert_eq!(l[1].find().unwrap()["maybe"], Value::Null);
    assert_eq!(l.iter().filter_map(Ground::stands).collect::<Vec<_>>(), [json!(["g", 4.0, 5.0, 6.0])]);
}

/// Of all ways that are counted only his are his, and what he has heard is not less later.
#[test]
fn his_ways_have_led_so_many() {
    let mut m = me();
    m.walked(A);
    let told = |n: u64| BTreeMap::from([(A.to_string(), n), (B.to_string(), 90)]);
    assert!(m.thanked(&told(3)) && !m.thanked(&told(2)) && !m.thanked(&told(3)));
    assert_eq!(m.led, BTreeMap::from([(A.to_string(), 3)]));
}

/// One way to each place, drawn by how often each is to be taken, and one that he put off does not come back.
#[test]
fn the_way_there_is_drawn_once() {
    let g = |shares: &[(&str, f64)]| Ground { place: "p".into(), ways: shares.iter().map(|(id, s)| Way { id: id.to_string(), share: *s, ..Way::default() }).collect(), ..Ground::default() };
    let two = g(&[("a", 0.5), ("b", 0.3)]);
    let drawn = |dice: f64| Ledger::default().pick(&two, dice);
    assert_eq!([0.1, 0.6, 0.9].map(drawn), [Some("a".into()), Some("b".into()), None]);
    let mut l = Ledger::default();
    assert_eq!((l.pick(&two, 0.1), l.pick(&two, 0.6)), (Some("a".into()), Some("a".into())), "it stays");
    l.not.insert(("p".into(), "a".into()));
    assert_eq!(l.pick(&two, 0.0).as_deref(), Some("b"));
    // That way is gone there.
    assert_eq!(l.pick(&g(&[("a", 1.0)]), 0.5), None);
}

#[test]
fn only_who_was_there_says_something() {
    let (mut l, id) = (Ledger::default(), "0123456789abcdef");
    assert!(l.judge(id, "", Some(true)).is_err());
    l.stood(id);
    l.judge(id, "", Some(true)).unwrap();
    l.judge(id, "", Some(true)).unwrap();
    assert!(l.judge("0c", "0d", Some(true)).is_err(), "a comment under a mark where he has not been");
    Ledger::default().judge("00000000000000cc", "@p", Some(true)).unwrap();
    // To say something or that something is bad he need not have been there: he may know it.
    let (at, say) = (json!({ "chart": "g", "grid": 1, "x": 1, "y": 2 }), |l: &mut Ledger, of: &str, at: &Value, w: &str| l.say(&me(), of, at.clone(), w, "", 0, false));
    assert!(say(&mut l, "@p", &Value::Null, "a").is_err() && say(&mut l, id, &at, "a").is_err() && say(&mut l, "../x", &Value::Null, "a").is_err());
    say(&mut l, id, &Value::Null, " 前面\n有宝箱\u{202e} ").unwrap();
    say(&mut l, id, &Value::Null, "前面 有宝箱").unwrap();
    assert_eq!(l.says.len(), 1);
    assert_eq!(l.says[0].words, "前面 有宝箱");
    let first = l.orders("game", |_| None, false);
    assert_eq!(said(&first), ["judge", "say"], "who has nothing there does not ask how it stands");
    // He changes his mind while it is on its way.
    l.judge(id, "", None).unwrap();
    for (a, _) in &first { l.heard(a, &json!({ "ok": 1, "state": "lit" })); }
    assert_eq!(l.says[0].state, "lit");
    let again = l.orders("game", |_| None, false);
    assert_eq!((said(&again), again[0].1["up"].is_null()), (vec!["judge".to_string()], true));
    l.heard(&again[0].0, &json!({ "ok": 1 }));
    assert!(l.voices.is_empty() && !l.waits());
    l.unsay(&l.says[0].id.clone());
    assert_eq!(go(&mut l), ["out"]);
    assert!(l.says.is_empty());
    // It is gone there: there is nothing left to judge.
    l.judge(id, "", Some(false)).unwrap();
    let a = l.orders("game", |_| None, false);
    assert_eq!(a[0].1["up"], false, "that it was of no use is said too");
    assert_eq!(l.heard(&a[0].0, &json!({ "ok": 0, "why": "id" })), Came::Never);
    assert!(l.voices.is_empty() && !l.waits());
}

#[test]
fn whoever_was_brought_somewhere_thanks_once() {
    let mut l = shared(&[(A, "eye")]);
    go(&mut l);
    l.helped(A);
    assert!(!l.waits(), "his own");
    l.helped("not published");
    assert!(!l.waits());
    for _ in 0..2 { l.helped(B); }
    assert_eq!(go(&mut l), ["led", "mine"]);
    l.helped(B);
    assert!(!l.waits());
}

/// He shares his ways no more before that was told: it stays here. On again, only what helps him from then on is told, and nothing twice.
#[test]
fn who_shares_no_more_tells_no_more() {
    let mut l = Ledger::default();
    l.helped(A);
    assert_eq!(go(&mut l), ["led"]);
    l.helped(B);
    l.unhelped();
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    assert!(!l.waits() && go(&mut l).is_empty());
    for id in [A, B] { l.helped(id); }
    let all = l.orders("game", |_| None, false);
    assert_eq!((all.len(), &all[0].1), (1, &json!({ "do": "led", "id": B })));
}

#[test]
fn a_map_goes_alone_and_not_too_large() {
    let mut l = Ledger { most: (2 << 20, 3), ..shared(&[(A, "eye")]) };
    let (m, n) = ("map/0a1b2c3d4e5f6071", "map/1a1b2c3d4e5f6071");
    for k in [m, n] { l.publish(&me(), "game", k); }
    l.settle("map", &[m, n].iter().map(|m| (m[4..].to_string(), (Value::Null, "5".into()))).collect(), &BTreeSet::new());
    let whole = |m: &str| Some(json!({ "x": "y".repeat(if m.starts_with('0') { 1 << 20 } else { 9 << 20 }) }));
    let first = l.orders("game", whole, false);
    assert_eq!(said(&first), ["mark", "mine"]);
    l.heard(&first[0].0, &json!({ "ok": 1, "state": "lit" }));
    let next = l.orders("game", whole, false);
    assert_eq!(said(&next), ["map", "mine"]);
    l.heard(&next[0].0, &json!({ "ok": 1, "state": "lit", "code": "abcd2345" }));
    assert!(l.orders("game", whole, false).is_empty());
    assert_eq!((l.things[n].why.as_str(), l.things[m].code.as_str(), l.waits()), ("large", "abcd2345", false));
    l.leave(m);
    assert_eq!(go(&mut l), ["out", "mine"]);
    assert!(!l.things.contains_key(m));
    // A route with more places than are taken is told so too.
    l.publish(&me(), "game", "route/2a1b2c3d4e5f6071");
    let mut route = |n: usize| { l.settle("route", &BTreeMap::from([("2a1b2c3d4e5f6071".to_string(), (json!({ "do": "route", "stops": vec![json!({}); n] }), String::new()))]), &BTreeSet::new()); (go(&mut l).len(), l.things["route/2a1b2c3d4e5f6071"].why.clone()) };
    assert_eq!((route(4), route(3)), ((0, "large".into()), (2, "".into())));
}

/// Somebody on the way takes less than the service says: what is refused there is not tried for ever before all that comes after it.
#[test]
fn what_is_too_large_on_the_way_is_refused() {
    struct Full;
    impl Net for Full {
        fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err("no".into()) }
        fn tell(&self, _: &str, _: &str) -> Result<crate::files::Answer, String> { Ok(crate::files::Answer { status: 413, to: None, body: vec![] }) }
    }
    let ask = |orders: &[Value]| write(&Full, "x", "ab", "", orders);
    let said = ask(&[json!({ "do": "map" }), json!({ "do": "mine" })]).unwrap();
    assert_eq!(said, vec![json!({ "ok": 0, "why": "large" }); 2]);
    assert!(ask(&[json!({ "do": "mark" }), json!({ "do": "mark" })]).is_err(), "of small ones none is too large");
    let k = "map/0a1b2c3d4e5f6071";
    let mut l = Ledger::default();
    l.publish(&me(), "game", k);
    l.settle("map", &BTreeMap::from([(k[4..].to_string(), (Value::Null, "5".into()))]), &BTreeSet::new());
    let o = l.orders("game", |_| Some(json!({})), false);
    assert_eq!((l.heard(&o[0].0, &said[0]), l.things[k].why.as_str(), l.waits()), (Came::Never, "large", false));
}

#[test]
fn who_is_forgotten_stays_so() {
    let m = Me { name: "阿德".into(), forget: true, ..me() };
    assert_eq!(said(&m.orders()), ["forget"], "nothing else before that");
    assert_eq!(m.heard(&json!({ "ok": 0, "why": "busy" })), Came::Later);
    let mut l = shared(&[(A, "eye")]);
    go(&mut l);
    l.forget();
    l.settle("mark", &put(&[(A, "eye")]), &BTreeSet::new());
    assert!(!l.waits(), "until he shares it again");
}

// ---- what comes from there

struct There(BTreeMap<String, Vec<u8>>, crate::seal::Secret);
type Squares<'a> = &'a [(&'a str, [f64; 3], Value)];
impl There {
    fn new(blocks: Squares, ground: Squares, routes: Option<Value>, number: u64) -> There {
        let mut all = BTreeMap::new();
        let mut put = |b: Vec<u8>| { let n = format!("{}.json", hex(&Sha256::digest(&b)[..16])); all.insert(format!("https://x.test/c/game/{n}"), b); n };
        let mut square = |l: Squares| -> Vec<Value> { l.iter().map(|(c, at, l)| json!({ "chart": c, "grid": 2, "at": at, "number": 1, "file": put(l.to_string().into_bytes()) })).collect() };
        let mut i = json!({ "numbers": { "marks_each": 20 }, "walks": 1, "marks": square(blocks), "ground": square(ground) });
        if let Some(r) = routes { i["routes"] = json!(put(r.to_string().into_bytes())); }
        let i = put(i.to_string().into_bytes());
        let mut t = There(all, key());
        t.list(json!({ "form": 3, "number": number, "ask_every": 1, "games": { "game": i } }));
        t
    }
    /// Something for the index of the game that `new` has made; a new list says so.
    fn with(&mut self, number: u64, k: &str, v: Value) {
        let old: Value = serde_json::from_slice(self.0["https://x.test/c/list.json"].splitn(2, |b| *b == b'\n').nth(1).unwrap()).unwrap();
        let mut i: Value = serde_json::from_slice(&self.0[&format!("https://x.test/c/game/{}", old["games"]["game"].as_str().unwrap())]).unwrap();
        i[k] = v;
        let n = self.file(i.to_string().into_bytes());
        self.list(json!({ "form": 3, "number": number, "ask_every": 1, "games": { "game": n }, "editions": old["editions"] }));
    }
    fn file(&mut self, b: Vec<u8>) -> String { let n = format!("{}.json", hex(&Sha256::digest(&b)[..16])); self.0.insert(format!("https://x.test/c/game/{n}"), b); n }
    fn says(&mut self, l: Value, number: u64) { let f = self.file(l.to_string().into_bytes()); self.with(number, "says", json!([{ "chart": "g", "grid": 2, "at": [0, 0, 512], "number": 1, "file": f }])); }
    fn edition(&mut self, v: Value, number: u64) {
        let v = v.to_string();
        let f = self.file(format!("{}\n{v}", hex(&crate::seal::sign(&self.1, v.as_bytes()).unwrap())).into_bytes());
        let game = index_of(self);
        self.list(json!({ "form": 3, "number": number, "ask_every": 1, "games": { "game": game }, "editions": { "game": f } }));
    }
    fn list(&mut self, mut v: Value) { if v["until"].is_null() { v["until"] = json!(clock() + 1000); } let v = v.to_string(); self.0.insert("https://x.test/c/list.json".into(), format!("{}\n{v}", hex(&crate::seal::sign(&self.1, v.as_bytes()).unwrap())).into_bytes()); }
}
/// The same for all, as it is in life.
fn key() -> crate::seal::Secret { static K: std::sync::LazyLock<crate::seal::Secret> = std::sync::LazyLock::new(|| crate::seal::new().unwrap()); *K }
fn public() -> crate::seal::Public { key()[..64].try_into().unwrap() }
impl Net for There { fn get(&self, url: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.0.get(url).cloned().ok_or("the server answers 404".into()) } }
fn a_mark(id: u32, x: f64) -> Value { json!({ "id": format!("{id:016x}"), "x": x, "y": 0, "kind": "sign.eye", "words": "", "up": 1 }) }
fn index_of(net: &There) -> Value { let b = &net.0["https://x.test/c/list.json"]; let v: Value = serde_json::from_slice(b.splitn(2, |b| *b == b'\n').nth(1).unwrap()).unwrap(); v["games"]["game"].clone() }
/// Our map is in use, and he wants to see what others do.
fn ours() -> Kept { Kept { ours: true, live: true, ..Kept::default() } }
fn read_all(net: &There, k: &mut Kept, here: &Here, looks: Looks) -> (usize, Option<String>) { let r = read(net, "https://x.test/c", &public(), "game", true, k, here, looks).unwrap(); let n = (r.files.len(), r.why.clone()); assert!(k.take(r).is_empty()); n }

#[test]
fn only_what_is_about_him_is_fetched() {
    let west = json!([a_mark(1, -100.0)]);
    let way = json!([{ "place": "p", "stand": [100, 0, null], "ways": [{ "id": "00000000000000aa-00000000000000bb", "share": 0.6, "spots": [[0, 90, 0, null], [20, 100, 0, 3]] }, { "id": "../x", "share": 0.4, "spots": [[0, 1, 1], [1, 2, 2]] }] }]);
    let net = There::new(&[("g", [-512.0, 0.0, 512.0], west), ("g", [512.0, 0.0, 512.0], json!([a_mark(2, 100.0)])), ("b", [0.0, 0.0, 32.0], json!([a_mark(3, 0.0)]))], &[("g", [512.0, 0.0, 512.0], way)], Some(json!([{ "id": "0123456789abcdef", "name": "一圈", "file": "0".repeat(32) + ".json", "number": 9 }])), 5);
    let mut k = ours();
    assert!(!k.lacks(&None, Looks::Marks), "without an index nobody knows");
    assert_eq!(read_all(&net, &mut k, &None, Looks::Nothing).0, 0);
    let far = Some(("g".to_string(), 700.0, 0.0));
    assert!(k.lacks(&far, Looks::Nothing));
    assert_eq!(read_all(&net, &mut k, &far, Looks::Nothing).0, 2);
    let g: Vec<&Ground> = k.ground().collect();
    assert_eq!((g[0].ways.len(), g[0].ways[0].grid, g[0].ways[0].spots[1]), (1, 2, (20.0, 100.0, 0.0, Some(3.0))));
    assert!(!k.lacks(&far, Looks::Nothing) && k.lacks(&Some(("g".into(), 20.0, 0.0)), Looks::Nothing), "the neighbour is near");
    assert_eq!(read_all(&net, &mut k, &far, Looks::Marks).0, 2, "what is here is not fetched again");
    assert_eq!((k.marks().count(), k.index.as_ref().unwrap().every), (3, 10));
    read_all(&net, &mut k, &None, Looks::Routes);
    assert_eq!(k.offers(Looks::Routes)[0].name, "一圈");
    // Kept for a day without the network.
    let k = Kept { ours: true, live: true, ..serde_json::from_slice(&serde_json::to_vec(&k).unwrap()).unwrap() };
    assert_eq!(k.marks().count(), 3);
    // The next has one square less, and one whose file does not come: what was there stays until then.
    let mut k = k;
    let mut net = There::new(&[("g", [512.0, 0.0, 512.0], json!([a_mark(4, 100.0)])), ("b", [0.0, 0.0, 32.0], json!([a_mark(3, 0.0)]))], &[], None, 6);
    net.0.retain(|n, b| n.ends_with("list.json") || String::from_utf8_lossy(b).contains("marks_each") || String::from_utf8_lossy(b).contains("\"0000000000000003\""));
    assert!(read_all(&net, &mut k, &None, Looks::Marks).1.is_some());
    let mut ids: Vec<String> = k.marks().map(|l| l.id[15..].to_string()).collect();
    ids.sort();
    assert_eq!((ids, k.offers(Looks::Routes).len()), (vec!["2".to_string(), "3".into()], 0));
    // An old list is handed out again, one is not by us, and at last we switch the game off.
    let old = There::new(&[], &[], None, 5);
    assert!(read(&old, "https://x.test/c", &public(), "game", true, &k, &None, Looks::Nothing).unwrap_err().contains("old list"));
    assert!(read(&net, "https://x.test/c", &[7; 64], "game", true, &k, &None, Looks::Nothing).unwrap_err().contains("seal"));
    net.list(json!({ "form": 3, "number": 7, "games": {} }));
    read_all(&net, &mut k, &None, Looks::Marks);
    assert_eq!((k.marks().count(), k.index.as_ref().unwrap().number), (0, 7));
}

/// Who keeps an old list before him sees for a week at most what was taken back, and what lies here without the network is no older either.
#[test]
fn a_list_is_good_until_its_end() {
    let mut net = There::new(&[("g", [0.0, 0.0, 512.0], json!([a_mark(1, 5.0)]))], &[], None, 5);
    let mut k = ours();
    read_all(&net, &mut k, &None, Looks::Marks);
    assert!(!k.lapse(clock()) && k.marks().count() == 1);
    assert!(k.lapse(clock() + 2000) && !k.lapse(clock() + 2000) && k.marks().count() == 0);
    let again = |net: &There, k: &Kept| read(net, "https://x.test/c", &public(), "game", true, k, &None, Looks::Marks).map(|r| r.files.len());
    // The same list is still good, so it all comes again; one from before is not.
    assert_eq!(again(&net, &k), Ok(1));
    assert!(again(&There::new(&[], &[], None, 4), &k).unwrap_err().contains("an old list"));
    net.list(json!({ "form": 3, "number": 9, "until": clock() - 10, "games": {} }));
    assert!(again(&net, &k).unwrap_err().contains("too old"));
}

/// A friend's code is found of whatever game it is, and which one he has nobody learns.
#[test]
fn a_code_says_where_it_belongs() {
    let mut net = There::new(&[], &[], None, 5);
    let all = json!({ "ABCD2345": ["other", "route", A], "BADC2345": ["other", "mark", A] }).to_string().into_bytes();
    let n = format!("{}.json", hex(&Sha256::digest(&all)[..16]));
    net.0.insert(format!("https://x.test/c/codes/{n}"), all);
    let of = |net: &There, code: &str| coded(net, "https://x.test/c", &public(), code, 5);
    assert_eq!(of(&net, "ABCD2345"), Ok((5, None)), "there is none yet");
    net.list(json!({ "form": 3, "number": 6, "games": {}, "codes": n }));
    assert_eq!(of(&net, "ABCD2345"), Ok((6, Some(("other".into(), "route".into(), A.into())))));
    assert_eq!([of(&net, "BADC2345"), of(&net, "ZZZZ2222")], [Ok((6, None)), Ok((6, None))]);
    net.0.clear();
    assert!(of(&net, "ABCD2345").is_err());
}

#[test]
fn what_is_no_good_is_left_out() {
    let bad = json!([
        a_mark(1, 5.0), 7, null, { "id": "no", "x": 1, "y": 1, "kind": "sign.eye" }, { "id": "0123456789abcdef", "x": "1", "y": 1, "kind": "sign.eye" }, { "id": "0123456789abcdef", "x": 1e300, "y": 1, "kind": "sign.eye" },
        { "id": "0123456789abcde0", "x": 1, "y": 1, "kind": "sign.<img>" },
        { "id": "0123456789abcde1", "x": 1, "y": 1, "kind": "sign.eye", "words": "一\n二\u{202e}三\u{0}".repeat(40), "by": "x".repeat(500), "up": -4, "says": [{ "id": "0123456789abcde2", "words": "" }, { "id": "0123456789abcde2", "words": "好" }, 3] }]);
    let net = There::new(&[("g", [0.0, 0.0, 512.0], bad)], &[], None, 1);
    let mut k = ours();
    read_all(&net, &mut k, &None, Looks::Marks);
    let all: Vec<_> = k.marks().collect();
    assert_eq!(all.len(), 2);
    assert!(all[1].words.starts_with("一 二三一") && all[1].words.chars().count() == 80 && all[1].by.len() == 20 && all[1].up == 0 && all[1].says.len() == 1, "{:?}", all[1]);
    // Files that are not what their names say, no lists, and a list of another form.
    for (what, with) in [("file", "[]"), ("list", "<html>"), ("form", "")] {
        let mut net = There::new(&[("g", [0.0, 0.0, 512.0], json!([a_mark(1, 5.0)]))], &[], None, 2);
        match what {
            "form" => net.list(json!({ "form": 4, "number": 9, "games": {} })),
            _ => for (_, b) in net.0.iter_mut().filter(|n| n.0.ends_with("list.json") == (what == "list")) { *b = with.into(); },
        }
        assert!(read(&net, "https://x.test/c", &public(), "game", true, &k, &None, Looks::Marks).is_err(), "{what}");
    }
    // One with a path in its name is never asked for.
    let i = index(json!({ "marks": [{ "chart": "g", "grid": 1, "at": [0, 0, 5], "file": "../../x.json" }, { "chart": "g", "grid": 1, "at": [0, 0, -5], "file": "0".repeat(32) + ".json" }], "routes": "https://evil.test/x.json" }).to_string().as_bytes(), Index::default()).unwrap();
    assert_eq!((i.marks.len(), i.routes.as_str()), (0, ""));
}

#[test]
fn an_answer_that_is_none_is_an_error() {
    struct Says(u16, &'static str);
    impl Net for Says {
        fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err("no".into()) }
        fn tell(&self, _: &str, body: &str) -> Result<crate::files::Answer, String> { let _ = body; Ok(crate::files::Answer { status: self.0, to: None, body: self.1.into() }) }
    }
    let ask = |s, b| write(&Says(s, b), "x", "ab", "", &[json!({ "do": "mark" })]);
    assert_eq!(ask(200, "{\"did\":[{\"ok\":1}]}").unwrap().len(), 1);
    for (s, b) in [(200, "{\"did\":[]}"), (200, "{}"), (200, "<html>"), (429, "{\"did\":[{\"ok\":1}]}"), (302, "")] { assert!(ask(s, b).is_err()); }
}

/// It goes with the mark when that is new there, and not again; and refused the mark goes without.
#[test]
fn a_picture_goes_with_its_mark_once() {
    let key = format!("mark/{A}");
    let is = |words: &str| BTreeMap::from([(A.to_string(), (json!({ "do": "mark", "words": words, "photo": true }), String::new()))]);
    let new = || { let mut l = Ledger::default(); l.publish(&me(), "game", &key); l.settle("mark", &is("a"), &BTreeSet::new()); l };
    let go = |l: &mut Ledger| l.orders("game", |k| (k == key).then(|| json!("PICTURE")), false).into_iter().next();
    let mut l = new();
    let (about, o) = go(&mut l).unwrap();
    assert_eq!(o["photo"], "PICTURE");
    l.heard(&about, &json!({ "ok": 1, "state": "lit" }));
    assert!(go(&mut l).is_none_or(|o| o.1["do"] == "mine"));
    l.settle("mark", &is("b"), &BTreeSet::new());
    assert_eq!(go(&mut l).unwrap().1["photo"], true, "the one that it has");
    let mut l = new();
    let (about, _) = go(&mut l).unwrap();
    assert_eq!(l.heard(&about, &json!({ "ok": 0, "why": "picture" })), Came::Later);
    let (about, o) = go(&mut l).unwrap();
    assert!(o["photo"].is_null() && o["words"] == "a");
    assert_eq!((l.heard(&about, &json!({ "ok": 1, "state": "lit" })), l.things[&key].photo.as_str(), l.waits()), (Came::Done, "no", false));
    // Taken back and shared again before that is answered: nothing of it is there, so the picture goes too.
    let mut l = new();
    let (about, _) = go(&mut l).unwrap();
    l.heard(&about, &json!({ "ok": 1, "state": "lit" }));
    l.leave(&key);
    let out = l.orders("game", |_| None, false);
    l.publish(&me(), "game", &key);
    l.heard(&out[0].0, &json!({ "ok": 1 }));
    assert_eq!(go(&mut l).unwrap().1["photo"], "PICTURE");
    // One whose file is gone in the meantime goes without.
    assert!(new().orders("game", |_| None, false)[0].1["photo"].is_null());
}

/// What is under one place and what is wrong with it: each has the place and where that is, and two players who say the same are two.
#[test]
fn what_is_said_of_a_place_says_which() {
    let at = json!({ "chart": "g", "grid": 1, "x": 1, "y": 2 });
    let mut l = Ledger::default();
    l.ask("@p", at.clone()).unwrap();
    l.say(&me(), "@p", at.clone(), "", "shot", 0, true).unwrap();
    let all = l.orders("game", |k| k.starts_with("say/").then(|| json!("PICTURE")), false);
    assert_eq!(all[0].1, json!({ "do": "lost", "lost": true, "place": "p", "game": "game", "chart": "g", "grid": 1, "x": 1, "y": 2 }));
    assert_eq!((&all[1].1["place"], &all[1].1["photo"], &all[1].1["asks"], &all[1].1["x"]), (&json!("p"), &json!("PICTURE"), &json!(true), &json!(1)));
    let key = "change/gone/p";
    let mut two = [Ledger::default(), Ledger::default()];
    let who = [me(), Me { me: "cd".repeat(32), ..Me::default() }];
    for (l, m) in two.iter_mut().zip(&who) { l.publish(m, "game", key); }
    assert_ne!(two[0].things[key].id, two[1].things[key].id);
    // From another PC it is the same one.
    let id = two[0].things[key].id.clone();
    let mut l = Ledger::default();
    l.finds("game", &[json!({ "id": id, "what": "change", "game": "game", "place": "p", "to": { "was": "gone" }, "state": "lit" })]);
    assert_eq!(l.things[key].id, id);
}

/// He asks, somebody answers, and he hears of it once. What was said before, by himself or by others who ask, is no answer; once he has it he asks no more.
#[test]
fn who_asks_hears_of_an_answer_once() {
    let said = |id: &str, asks: bool| json!({ "id": id, "words": "在下面", "asks": asks as u8, "up": 0 });
    let there = |l: Vec<Value>, number: u64| { let mut net = There::new(&[], &[], None, number); net.says(json!([{ "place": "p", "lost": 1, "says": l }]), number); net };
    let mut k = ours();
    let mut l = Ledger::default();
    l.ask("@p", json!({ "chart": "g", "grid": 1, "x": 1, "y": 2 })).unwrap();
    l.answers(&k, k.heard());
    assert_eq!(l.asks["@p"].had, None, "nothing has been read yet");
    let mine = l.say(&me(), "@p", json!({}), "这里找不到", "", 0, true).unwrap().unwrap();
    let mut read = |l: &mut Ledger, says: Vec<Value>, n: u64| { read_all(&there(says, n), &mut k, &None, Looks::Marks); assert!(k.heard()); l.answers(&k, true); (l.asks["@p"].answers, l.asks["@p"].told) };
    assert_eq!(read(&mut l, vec![said(A, false)], 1), (0, false));
    assert_eq!(read(&mut l, vec![said(A, false), said(&mine, true), said("00000000000000c3", true)], 2), (0, false));
    assert_eq!(read(&mut l, vec![said(A, false), said(B, false)], 3), (1, false));
    l.told("@p");
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    assert_eq!(read(&mut l, vec![said(A, false), said(B, false)], 4), (1, true), "he knows it already");
    assert_eq!(read(&mut l, vec![said(B, false), said("00000000000000d4", false)], 5), (2, false));
    go(&mut l);
    l.found("@p");
    assert!(l.says.iter().all(|s| !s.asks));
    let o = l.orders("game", |_| None, false);
    assert_eq!((o[0].1["do"].as_str(), &o[0].1["lost"]), (Some("lost"), &json!(false)));
    go(&mut l);
    assert!(l.asks.is_empty() && !l.waits());
}

/// The edition is there without a network and when he wants nothing else; what is gone there now is not shown from it, and an old one is not taken.
#[test]
fn the_edition_stays_and_shows_nothing_that_is_gone() {
    let mark = |id: u32, x: f64| { let mut m = a_mark(id, x); (m["chart"], m["grid"]) = (json!("g"), json!(2)); m };
    let new = |live: Value, number: u64, day: u64, of: &[Value]| {
        let mut net = There::new(&[("g", [0.0, 0.0, 512.0], live)], &[], None, number);
        net.edition(json!({ "form": 1, "game": "game", "number": day, "marks": of, "says": [{ "place": "p", "says": [{ "id": B, "words": "在下面", "up": 3 }] }],
            "changed": [{ "place": "q", "at": { "chart": "g", "grid": 2, "x": 7, "y": 8 } }, { "place": "r", "gone": 1 }], "finds": [{ "place": "b.1", "kind": "box", "chart": "g", "grid": 2, "x": 3, "y": 4 }] }), number);
        net
    };
    let ids = |k: &Kept| { let mut l: Vec<String> = k.marks().map(|m| m.id[14..].to_string()).collect(); l.sort(); l };
    let mut k = ours();
    // 2 was taken back since; 9 lies where the list says nothing any more.
    read_all(&new(json!([a_mark(1, 5.0), a_mark(3, 6.0)]), 1, 4, &[mark(1, 5.0), mark(2, 6.0), mark(9, 5000.0)]), &mut k, &None, Looks::Marks);
    assert_eq!(ids(&k), ["01", "03"]);
    assert_eq!(k.changes().count(), 0, "the list has none, and it is newer");
    k.live = false;
    assert_eq!((ids(&k), k.changes().count(), k.says("@p").len()), (vec!["01".to_string(), "02".into(), "09".into()], 2, 1));
    assert!(k.marks().all(|m| m.sure) && k.ground().next().unwrap().find().unwrap()["maybe"].is_null());
    k.live = true;
    assert!(k.lapse(clock() + 2000));
    assert_eq!((ids(&k).len(), k.changes().count()), (3, 2), "without a network for long");
    k.ours = false;
    assert_eq!((k.marks().count(), k.changes().count(), k.ground().count(), k.says("@p").len()), (0, 0, 0, 0), "another map is in use");
    k.ours = true;
    let old = new(json!([]), 2, 3, &[]);
    read_all(&old, &mut k, &None, Looks::Nothing);
    k.live = false;
    assert_eq!(ids(&k).len(), 3);
    assert!(!k.lacks(&None, Looks::Nothing), "it is not asked for again and again");
    read_all(&new(json!([]), 3, 5, &[mark(1, 5.0)]), &mut k, &None, Looks::Nothing);
    assert_eq!(ids(&k), ["01"]);
    // One that has no seal of ours is none.
    let mut net = new(json!([]), 4, 6, &[]);
    let f = net.file(format!("{}\n{{\"form\":1,\"number\":6}}", "0".repeat(128)).into_bytes());
    let game = index_of(&net);
    net.list(json!({ "form": 3, "number": 4, "games": { "game": game }, "editions": { "game": f } }));
    let r = read(&net, "https://x.test/c", &public(), "game", true, &k, &None, Looks::Nothing).unwrap();
    assert!(r.why.is_some() && r.files.is_empty());
}

/// We close the game: then nothing of the others is shown any more, also not out of the edition, until it is open again. A list that is only too old closes nothing.
#[test]
fn a_closed_game_shows_nothing() {
    let open = |number: u64| {
        let mut net = There::new(&[], &[], None, number);
        let mut mark = a_mark(1, 5.0);
        (mark["chart"], mark["grid"], mark["photo"]) = (json!("g"), json!(2), json!("0".repeat(32) + ".jpg"));
        net.edition(json!({ "form": 1, "game": "game", "number": 1, "marks": [mark], "says": [{ "place": "p", "says": [{ "id": B, "words": "在下面", "up": 3 }] }],
            "changed": [{ "place": "r", "gone": 1 }], "finds": [{ "place": "b.1", "kind": "box", "chart": "g", "grid": 2, "x": 3, "y": 4 }] }), number);
        net
    };
    let all = |k: &Kept| (k.marks().count(), k.unders().count(), k.changes().count(), k.ground().count(), k.edition_photos().count());
    let mut k = Kept { live: false, ..ours() };
    read_all(&open(1), &mut k, &None, Looks::Marks);
    assert_eq!(all(&k), (1, 1, 1, 1, 1));
    let mut shut = open(2);
    shut.list(json!({ "form": 3, "number": 2, "games": {} }));
    read_all(&shut, &mut k, &None, Looks::Marks);
    for live in [false, true] { k.live = live; assert_eq!(all(&k), (0, 0, 0, 0, 0), "live: {live}"); }
    // Also after a start without a network, however long that lasts.
    let mut k = Kept { ours: true, ..serde_json::from_slice(&serde_json::to_vec(&k).unwrap()).unwrap() };
    assert!(!k.lapse(clock() + 2000));
    assert_eq!(all(&k), (0, 0, 0, 0, 0));
    read_all(&open(3), &mut k, &None, Looks::Marks);
    assert_eq!(all(&k), (1, 1, 1, 1, 1), "open again");
    assert!(k.lapse(clock() + 2000));
    assert_eq!(all(&k), (1, 1, 1, 1, 1), "only too old");
}

/// Two of the others, as the lists name them, and what each has put down.
const W: &str = "aaaaaaaaaaaaaaaa";
const X: &str = "bbbbbbbbbbbbbbbb";
fn by(who: &str, mut v: Value) -> Value { v["who"] = json!(who); v }
fn word_(id: &str, asks: bool) -> Value { json!({ "id": id, "words": "在下面", "asks": asks as u8, "up": 0 }) }
fn ids(k: &Kept) -> Vec<String> { let mut l: Vec<String> = k.marks().map(|m| m.id[14..].to_string()).collect(); l.sort(); l }
/// Marks 1 and 2 with what is said under the second, what is said under the place `p`, two routes and a map, and the same marks in the edition.
fn town(number: u64) -> There {
    let mut two = by(X, a_mark(2, 6.0));
    (two["says"], two["lost"]) = (json!([by(W, word_(A, true)), by(X, word_(B, false))]), json!(1));
    // Each list has files of its own.
    two["up"] = json!(number);
    let marks = json!([by(W, a_mark(1, 5.0)), two]);
    let offer = |id: &str, who: &str| by(who, json!({ "id": id, "name": "一圈", "up": number, "file": "0".repeat(32) + ".json", "says": [by(W, word_("00000000000000d4", false))] }));
    let mut net = There::new(&[("g", [0.0, 0.0, 512.0], marks.clone())], &[], Some(json!([offer("00000000000000e1", W), offer("00000000000000e2", X)])), number);
    let maps = net.file(json!([offer("00000000000000f1", W)]).to_string().into_bytes());
    net.with(number, "maps", json!(maps));
    net.says(json!([{ "place": "p", "lost": 2, "says": [by(W, word_("00000000000000c3", true)), by(X, word_("00000000000000c4", true))] }, { "place": "q", "lost": 1, "says": [by(W, word_("00000000000000c5", true))] }]), number);
    let mut all = marks;
    for m in all.as_array_mut().unwrap() { (m["chart"], m["grid"]) = (json!("g"), json!(2)); }
    net.edition(json!({ "form": 1, "game": "game", "number": number, "marks": all, "says": [], "changed": [], "finds": [] }), number);
    net
}
fn seen(net: &There, k: &mut Kept) { for looks in [Looks::Marks, Looks::Routes, Looks::Maps] { read_all(net, k, &None, looks); } }

/// What he has reported is gone for him, whatever the service says to that: also after a start, with the next list, in the edition, and when he has
/// deleted all of his.
#[test]
fn what_he_has_reported_does_not_come_back() {
    let (mut k, mut l) = (ours(), Ledger::default());
    seen(&town(1), &mut k);
    assert_eq!((ids(&k), k.says("0000000000000002").len(), k.offers(Looks::Routes).len(), k.offers(Looks::Maps).len()), (vec!["01".to_string(), "02".into()], 2, 2, 1));
    for id in ["0000000000000001", B, "00000000000000e1", "00000000000000f1"] { l.bad(id).unwrap(); }
    let gone = |k: &Kept| assert_eq!((ids(k), k.says("0000000000000002").iter().map(|s| s.id.clone()).collect::<Vec<_>>(), k.offers(Looks::Routes).len(), k.offers(Looks::Maps).len()), (vec!["02".to_string()], vec![A.to_string()], 1, 0));
    // At once, before the service has heard of it.
    k.unseen = l.hides();
    gone(&k);
    // It is not there any more, or he may not say so: then nothing is sent again, and nothing comes back.
    for (a, _) in l.orders("game", |_| None, false) { assert_eq!(l.heard(&a, &json!({ "ok": 0, "why": "id" })), Came::Never); }
    assert!(!l.waits());
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    let mut k = Kept { ours: true, live: true, unseen: l.hides(), ..serde_json::from_slice(&serde_json::to_vec(&k).unwrap()).unwrap() };
    seen(&town(2), &mut k);
    gone(&k);
    k.live = false;
    assert_eq!(ids(&k), ["02"], "in the edition");
    k.live = true;
    assert!(k.lapse(clock() + 2000));
    assert_eq!(ids(&k), ["02"], "without a network for long");
    let was = l.hides();
    l.forget();
    assert!(l.hides() == was && !l.waits());
}

/// Of whom he wants to see nothing there is nothing, also not where it would be counted; nobody is told, and it is all there again without a network.
#[test]
fn of_whom_he_wants_to_see_nothing_nothing_is_there() {
    let (mut k, mut l) = (ours(), Ledger::default());
    seen(&town(1), &mut k);
    let all = |k: &Kept| (ids(k), k.marks().map(|m| m.lost).sum::<u64>(), k.unders().map(|u| (u.place.clone(), u.lost, u.says.len())).collect::<Vec<_>>(), k.offers(Looks::Routes).len(), k.offers(Looks::Maps).len());
    let before = all(&k);
    assert_eq!(before.2, [("p".to_string(), 2, 2), ("q".into(), 1, 1)]);
    l.unsee(W, true).unwrap();
    assert!(l.unsee("someone", true).is_err() && !l.waits() && l.orders("game", |_| None, false).is_empty());
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    k.unseen = l.hides();
    // One still looks for `p`, for `q` nobody does; what he has said is under nothing any more.
    assert_eq!(all(&k), (vec!["02".to_string()], 0, vec![("p".to_string(), 1, 1)], 1, 0));
    assert!(k.says("0000000000000002").iter().all(|s| s.who == X) && k.offers(Looks::Routes)[0].says.is_empty());
    seen(&town(2), &mut k);
    assert_eq!(ids(&k), ["02"], "with the next list");
    k.live = false;
    assert_eq!((ids(&k), k.says("0000000000000002").len()), (vec!["02".to_string()], 1), "in the edition");
    k.live = true;
    let was = l.hides();
    l.forget();
    assert!(l.hides() == was, "also when he has deleted all of his");
    l.unsee(W, false).unwrap();
    k.unseen = l.hides();
    assert_eq!(all(&k), before);
    // Himself he does not lose by that.
    assert!(k.any_by(W, |id| id == A) && k.any_by(W, |id| id == "00000000000000f1") && !k.any_by(X, |id| id == A));
}

/// Who is shut out, or whose network is: nothing of what others would see goes again and again, all else goes on, and one press of his is one more try.
#[test]
fn who_is_shut_out_does_not_send_without_end() {
    fn turn(m: &mut Me, l: &mut Ledger, why: &str, now: u64) -> Vec<String> {
        l.barred = m.barred(now).into();
        let all = l.orders("game", |_| None, false);
        for (a, _) in &all {
            let v = if why.is_empty() || !matches!(a, About::Put(..) | About::Say(_)) { json!({ "ok": 1, "state": "lit" }) } else { json!({ "ok": 0, "why": why }) };
            m.bars(a, &v, now);
            l.heard(a, &v);
        }
        l.barred = m.barred(now).into();
        said(&all)
    }
    let now = clock();
    for why in ["shut", "net"] {
        let (mut m, mut l) = (me(), shared(&[(A, "eye")]));
        l.say(&me(), "@p", json!({ "chart": "g", "grid": 1, "x": 1, "y": 2 }), "在下面", "", 0, false).unwrap();
        assert_eq!(turn(&mut m, &mut l, why, now), ["say", "mark", "mine"]);
        assert!(!l.waits() && turn(&mut m, &mut l, why, now).is_empty(), "{why}");
        // What he says of others still goes, and what he takes back.
        l.bad(B).unwrap();
        assert_eq!(turn(&mut m, &mut l, why, now), ["report", "mine"]);
        // After a start it is the same, nothing goes by itself.
        let (mut m, mut l): (Me, Ledger) = (serde_json::from_value(json!(m)).unwrap(), serde_json::from_value(json!(l)).unwrap());
        assert!(turn(&mut m, &mut l, why, now + 3600).is_empty());
        // For the network it is tried again a day later, for himself never by itself.
        let day = m.barred(now + NET + 1);
        assert_eq!(day, if why == "net" { "" } else { "shut" });
        m.press();
        assert_eq!(turn(&mut m, &mut l, why, now), ["say", "mark", "mine"], "{why}: he shares something himself");
        assert!(turn(&mut m, &mut l, why, now).is_empty());
        // He is let in again: what had to wait goes with the next.
        m.press();
        assert_eq!(turn(&mut m, &mut l, "", now), ["say", "mark", "mine"]);
        assert!(m.barred(now).is_empty() && !l.waits() && l.things[&format!("mark/{A}")].state == "lit");
    }
}

/// He has said that it is still there: that is known here as long as he says it, also on another PC.
#[test]
fn what_he_says_is_still_there_is_known() {
    let (mut l, key) = (Ledger::default(), "change/gone/p");
    let now = |to: Value| BTreeMap::from([("gone/p".to_string(), (json!({ "do": "change", "place": "p", "to": to }), String::new()))]);
    l.publish(&me(), "game", key);
    l.settle("change", &now(json!({ "gone": true })), &BTreeSet::new());
    assert_eq!(l.still().count(), 0, "that it is gone is something else");
    l.settle("change", &now(json!({ "was": "gone" })), &BTreeSet::new());
    go(&mut l);
    assert_eq!(l.still().collect::<Vec<_>>(), ["p"]);
    let mut two = Ledger::default();
    two.finds("game", &[json!({ "id": A, "what": "change", "game": "game", "place": "p", "to": { "was": "gone" }, "state": "lit" }), json!({ "id": B, "what": "change", "game": "game", "place": "q", "to": { "gone": true }, "state": "lit" })]);
    assert_eq!(two.still().collect::<Vec<_>>(), ["p"]);
    l.leave(key);
    assert_eq!(l.still().count(), 0);
}

#[test]
fn what_he_shared_elsewhere_is_his_here() {
    let there = |id: &str| json!({ "id": id, "what": "mark", "game": "game", "state": "lit", "up": 2, "led": 1 });
    let mut l = Ledger::default();
    l.finds("game", &[there(A), there(B), json!({ "id": "00000000000000c3", "what": "say", "game": "game", "of": "00000000000000d4", "words": "对", "state": "lit" }), json!({ "id": "00000000000000e5", "what": "route", "game": "another", "state": "lit" })]);
    assert_eq!((l.things.keys().map(String::as_str).collect::<Vec<_>>(), l.says.len(), l.led()), (vec![&*format!("mark/@{A}"), &*format!("mark/@{B}")], 1, 2));
    // Nothing of it is on his map, and still it is not taken away; nor does it go there again.
    l.settle("mark", &BTreeMap::new(), &BTreeSet::new());
    assert!(go(&mut l).is_empty());
    // His map comes along too: one sign and not two, and only a change goes there.
    l.meets(&me(), "game", "mark", &put(&[(A, "eye")]));
    l.settle("mark", &put(&[(A, "eye")]), &BTreeSet::new());
    assert!(l.things.contains_key(&format!("mark/{A}")) && l.things.len() == 2 && go(&mut l).is_empty());
    l.settle("mark", &put(&[(A, "up")]), &BTreeSet::new());
    assert_eq!(go(&mut l), ["mark", "mine"]);
    l.leave(&format!("mark/@{B}"));
    assert_eq!(go(&mut l), ["out", "mine"]);
    // On the other PC he has taken back the last one: it does not go there again by itself.
    l.stands(&[]);
    assert!(l.things.is_empty() && l.says.is_empty() && go(&mut l).is_empty());
}

// ---- how many like a map

/// What he presses stands in the number at once, and goes there once; the numbers of a later day have him in them, and then he is not counted twice.
#[test]
fn a_like_is_seen_at_once_and_counted_once() {
    let mut l = Ledger::default();
    l.like("ours", true, 7).unwrap();
    l.like("ours", true, 7).unwrap();
    assert_eq!((l.likes("ours"), l.liked("ours", 5, 7)), (true, 6));
    // Without a network it waits, also after a start, and the numbers of another day do not have him yet.
    let mut l: Ledger = serde_json::from_value(json!(l)).unwrap();
    let all = l.orders("game", |_| None, false);
    assert_eq!((all.len(), &all[0].1, l.liked("ours", 5, 8)), (1, &json!({ "do": "like", "game": "game", "map": "ours", "up": true }), 6));
    l.heard(&all[0].0, &json!({ "ok": 1, "day": 8 }));
    assert_eq!((l.waits(), l.liked("ours", 5, 8), l.liked("ours", 6, 9)), (false, 6, 6));
    // He takes it back: one less until the next numbers, which are without him.
    l.like("ours", false, 9).unwrap();
    let all = l.orders("game", |_| None, false);
    assert_eq!((&all[0].1["up"], l.likes("ours"), l.liked("ours", 6, 9)), (&json!(false), false, 5));
    l.heard(&all[0].0, &json!({ "ok": 1, "day": 9 }));
    assert_eq!((l.liked("ours", 6, 9), l.liked("ours", 5, 10), l.liked("ours", 0, 10)), (5, 5, 0));
}

/// An answer to what he has taken back since says nothing, and what is not taken there is not liked here either.
#[test]
fn a_like_that_is_not_taken_is_none() {
    let mut l = Ledger::default();
    l.like(A, true, 1).unwrap();
    let first = l.orders("game", |_| None, false);
    l.like(A, false, 1).unwrap();
    l.heard(&first[0].0, &json!({ "ok": 1, "day": 1 }));
    assert!(l.waits() && !l.likes(A));
    assert_eq!(l.orders("game", |_| None, false)[0].1["up"], false);
    l.like(A, true, 1).unwrap();
    let all = l.orders("game", |_| None, false);
    assert_eq!((l.heard(&all[0].0, &json!({ "ok": 0, "why": "often" })), l.waits(), l.likes(A)), (Came::Later, false, true));
    l.again();
    assert_eq!((l.heard(&all[0].0, &json!({ "ok": 0, "why": "id" })), l.waits(), l.liked(A, 3, 1)), (Came::Never, false, 3));
    let mut l = shared(&[(B, "eye")]);
    assert!(l.like(B, true, 1).is_err() && l.like("mine", true, 1).is_err() && l.like("", true, 1).is_err(), "his own, and what is no map");
}

/// What he called useful before there were hearts is a like, and only one.
#[test]
fn what_was_useful_is_liked() {
    let mut l = Ledger::default();
    l.stood(A);
    l.judge(A, "", Some(true)).unwrap();
    go(&mut l);
    assert_eq!((l.likes(A), l.liked(A, 4, 3)), (true, 4));
    l.like(A, false, 3).unwrap();
    assert_eq!((l.likes(A), l.liked(A, 4, 3), go(&mut l)), (false, 3, vec!["like".to_string()]));
}

#[test]
fn a_map_is_fetched_once_and_who_is_alone_says_nothing() {
    let mut l = shared(&[(B, "eye")]);
    go(&mut l);
    for m in ["game", "game", A, B] { l.fetched(m); }
    l.like("ours", true, 0).unwrap();
    l.alone = true;
    assert!(!l.waits() && go(&mut l).is_empty());
    l.alone = false;
    let all = l.orders("game", |_| None, false);
    assert_eq!(all.iter().filter(|o| o.1["do"] == "took").map(|o| &o.1["map"]).collect::<Vec<_>>(), [&json!(A), &json!("game")]);
    go(&mut l);
    l.fetched(A);
    assert!(!l.waits());
    // Whoever has deleted all of his likes nothing there.
    l.forget();
    assert!(!l.likes("ours") && !l.waits());
}

/// The numbers of the two maps stand in the index, those of the others with them, and nothing else is taken for one.
#[test]
fn the_numbers_of_maps_are_of_one_day() {
    let map = |id: &str, n: Value| json!({ "id": id, "name": "图", "file": format!("{}.json", "0".repeat(32)), "liked": n, "taken": 9 });
    let mut net = There::new(&[], &[], None, 1);
    let maps = net.file(json!([map(A, json!(12)), map(B, json!("many"))]).to_string().into_bytes());
    for (k, v) in [("maps", json!(maps)), ("liked", json!({ "ours": 3, "game": -1, "evil": 5 })), ("taken", json!({ "game": 12000 })), ("counted", json!(20))] { net.with(2, k, v); }
    let mut k = ours();
    read_all(&net, &mut k, &None, Looks::Maps);
    let i = k.index.clone().unwrap();
    assert_eq!((i.of_map("ours"), i.of_map("game"), i.of_map("evil"), i.day), ((3, 0), (0, 12000), (0, 0), 20));
    assert_eq!(k.offers(Looks::Maps).iter().map(|o| (o.liked, o.taken)).collect::<Vec<_>>(), [(12, 9), (0, 9)]);
    // Without a network for long he still sees those of the two.
    assert!(k.lapse(u64::MAX));
    let i = k.index.unwrap();
    assert!(!i.open() && i.of_map("ours") == (3, 0) && i.day == 20);
}

/// Who signs in is that one here, with what is counted for him there; who signs out is nobody, and what this PC has of its ways stays.
#[test]
fn who_signs_in_is_that_one() {
    let of = |me: &str| crate::account::In { me: me.repeat(32), key: "ab".repeat(32), vault: "cd".repeat(32), user: "ade2027".into(), name: "阿德".into(), until: 9 };
    let mut m = Me { way: "ef".repeat(32), ..me() };
    assert!(m.account().is_none() && !m.joined());
    // Registered with the number that he had: all that he has put there is still his.
    assert!(!m.is(of("ab")) && m.joined() && m.name == "阿德" && m.way == "ef".repeat(32));
    assert_eq!(m.account(), Some(of("ab")));
    assert!(m.is(of("12")) && m.me == "12".repeat(32));
    m.leaves();
    assert!(!m.joined() && m.account().is_none() && m.name.is_empty() && m.me.is_empty() && m.whole());
}
