//! The stops of a route in the order in which the way is shortest, for the page. It costs what it costs on the way itself, see `Ways`, so what
//! is short there is short here.
use crate::data::Spot;
use crate::plan;
use crate::ways::{APART, FLOOR, Ways};
use buoy::json::Value;

/// Up to so many places all are put in order at once; of more those that are nearest, and then on from there.
const WHOLE: usize = 600;
const PIECE: usize = 120;
const KICKS: usize = 150;

/// The numbers of the stops in their new order. It begins where it began, and what is only passed stays before the place it leads to.
pub fn order(v: &Value, d: &Ways) -> Vec<usize> {
    let all: &[Value] = v["stops"].as_array().map_or(&[], |l| l);
    let at: Vec<Option<Spot>> = all.iter().map(|s| {
        let place = s["id"].as_str().and_then(|id| d.places.iter().position(|p| p.id == id));
        place.map(|p| d.spot(p)).or_else(|| d.locate(s))
    }).collect();
    let mut parts: Vec<Vec<usize>> = vec![vec![]];
    for (i, s) in all.iter().enumerate() {
        if let Some(p) = parts.last_mut() { p.push(i); }
        if s["id"].is_string() { parts.push(vec![]); }
    }
    let rest = parts.pop().unwrap_or_default();
    // From the place at the end of one to where the other begins.
    let leg = |a: usize, b: usize| {
        let (from, to) = (parts[a][parts[a].len() - 1], parts[b][0]);
        if parts[b].len() > 1 && all[to]["how"] == "teleport" { return FLOOR; }
        at[from].as_ref().zip(at[to].as_ref()).map_or(APART, |(a, b)| d.cost(a, b))
    };
    line(parts.len(), leg, v["loop"] == true).into_iter().flat_map(|p| parts[p].clone()).chain(rest).collect()
}

fn line(n: usize, leg: impl Fn(usize, usize) -> f64, round: bool) -> Vec<usize> {
    if n < 3 { return (0..n).collect(); }
    let short = |of: &[usize], round: bool| {
        let cost: Vec<f64> = of.iter().flat_map(|&a| of.iter().map(move |&b| (a, b))).map(|(a, b)| if a == b { 0.0 } else { leg(a, b) }).collect();
        plan::order(&cost, of.len(), KICKS, round).into_iter().map(|i| of[i]).collect::<Vec<_>>()
    };
    let mut out = vec![0];
    if n <= WHOLE { out.extend(short(&(0..n).collect::<Vec<_>>(), round)); return out; }
    let mut left: Vec<usize> = (1..n).collect();
    while !left.is_empty() {
        let last = out[out.len() - 1];
        left.sort_by_cached_key(|&p| (leg(last, p) * 100.0) as u64);
        let piece: Vec<usize> = std::iter::once(last).chain(left.drain(..PIECE.min(left.len()))).collect();
        out.extend(short(&piece, false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Data;
    use buoy::json::json;
    use std::rc::Rc;

    fn town() -> Ways {
        let places: Vec<Value> = [("a", 0, 0), ("b", 100, 0), ("c", 200, 0), ("d", 300, 0), ("e", 0, 90)].iter().map(|p| json!({ "id": p.0, "kind": "k", "area": "s", "chart": "g", "x": p.1, "y": p.2 })).collect();
        let v = json!({ "charts": [{ "id": "g" }, { "id": "far", "world": "w" }], "kinds": [{ "id": "k", "name": "箱" }], "areas": [{ "id": "s", "name": "街" }], "places": places });
        Ways::new(Rc::new(Data::read(v.to_string().as_bytes()).unwrap()), Default::default())
    }
    fn stop(id: &str) -> Value { json!({ "id": id, "chart": "g", "x": 0, "y": 0 }) }

    /// Nothing of a route is lost by it: not the point before a place, nor one at the end, nor a stop that this map does not have.
    #[test]
    fn a_route_keeps_all_that_it_has() {
        let d = town();
        let via = json!({ "chart": "g", "x": 90, "y": 40, "how": "door" });
        let far = json!({ "id": "gone", "chart": "nowhere", "x": 0, "y": 0 });
        let l = order(&json!({ "loop": false, "stops": [stop("a"), far, stop("c"), via, stop("b"), stop("d"), { "chart": "g", "x": 5, "y": 5 }] }), &d);
        assert_eq!(l, [0, 3, 4, 2, 5, 1, 6]);
        assert_eq!((order(&json!({ "stops": [] }), &d), order(&json!({ "stops": [stop("a")] }), &d)), (vec![], vec![0]));
    }
    /// A round ends where it began, so that what lies beside the beginning comes last; an open way goes there first.
    #[test]
    fn a_round_comes_back() {
        let (d, all) = (town(), json!([stop("a"), stop("c"), stop("e"), stop("b"), stop("d")]));
        assert_eq!(order(&json!({ "loop": false, "stops": all }), &d), [0, 2, 3, 1, 4]);
        let l = order(&json!({ "loop": true, "stops": all }), &d);
        assert!(l[1] == 2 || l[4] == 2, "{l:?}");
    }
    /// A thousand stops in pieces: each is there once.
    #[test]
    fn a_thousand_stops() {
        let all: Vec<Value> = (0..1000).map(|i| json!({ "id": format!("n{i}"), "chart": "g", "x": i * 7919 % 2003, "y": i * 104729 % 1999 })).collect();
        let mut l = order(&json!({ "loop": true, "stops": all }), &town());
        assert_eq!(l[0], 0);
        l.sort();
        assert_eq!(l, (0..1000).collect::<Vec<_>>());
    }
}
