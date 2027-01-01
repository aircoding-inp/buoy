//! The signs that a mark can have, as the page has them: `ui/signs.js` is read here as text, so that both draw the same.
use std::sync::LazyLock;

pub struct Sign { pub name: &'static str, /// Strokes in a square of 24.
    pub strokes: Vec<Vec<(f32, f32)>>, /// What a mark says that was put down without a word.
    pub says: String }

/// In the order in which one key goes through them.
pub static SIGNS: LazyLock<Vec<Sign>> = LazyLock::new(|| include_str!("../ui/signs.js").lines().filter_map(read).collect());

/// The kind of a mark with this sign, as an entry of a map has it, and which sign that is: these are the host's own and in no game's map.
pub fn kind(sign: &str) -> String { format!("{KIND}{sign}") }
pub fn of(kind: &str) -> Option<&'static Sign> { sign(kind.strip_prefix(KIND)?) }
pub const KIND: &str = "sign.";
pub fn sign(name: &str) -> Option<&'static Sign> { SIGNS.iter().find(|s| s.name == name) }

fn read(line: &'static str) -> Option<Sign> {
    let (name, rest) = line.trim().split_once(": { d: '")?;
    let parts: Vec<&str> = rest.split('\'').collect();
    let strokes = parts[0].split('M').skip(1).map(|s| s.split('L').filter_map(|p| p.split_once(' ')).filter_map(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))).collect()).collect();
    Some(Sign { name, strokes, says: parts.get(2)?.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_are_read() {
        assert_eq!(SIGNS.iter().map(|s| s.name).collect::<Vec<_>>(), ["eye", "up", "down", "hook", "door", "swords", "warn", "star"]);
        // No ready sentence can become longer than what a mark keeps, whichever he takes.
        for l in include_str!("../ui/signs.js").lines().filter(|l| l.contains("says: [")) {
            for s in l.split_once("says: [").unwrap().1.split(']').next().unwrap().split('\'').skip(1).step_by(2) {
                assert!(s.chars().count() <= 40, "{s}");
            }
        }
        for s in SIGNS.iter() {
            assert!(!s.strokes.is_empty() && s.strokes.iter().all(|s| s.len() > 1 && s.iter().all(|p| (0.0..=24.0).contains(&p.0) && (0.0..=24.0).contains(&p.1))), "{}", s.name);
            assert!(!s.says.is_empty(), "{}", s.name);
        }
        assert_eq!((sign("up").unwrap().says.as_str(), sign("x").is_none()), ("从这里上去", true));
    }
}
