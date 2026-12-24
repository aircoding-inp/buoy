//! Keys as authors and the player write them: "Alt+Shift+C".

/// `held`: Ctrl, Alt and Shift as Windows numbers them for its hot keys; `key`: its number of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Press { pub held: u32, pub key: u16 }

const HELD: [(&str, u32); 3] = [("Ctrl", 2), ("Alt", 1), ("Shift", 4)];
const NAMED: [(&str, u16); 10] = [("PageUp", 0x21), ("PageDown", 0x22), ("End", 0x23), ("Home", 0x24), ("Left", 0x25), ("Up", 0x26), ("Right", 0x27), ("Down", 0x28), ("Insert", 0x2d), ("Delete", 0x2e)];

pub fn read(text: &str) -> Result<Press, String> {
    let wrong = |w: &str| Err(format!("key \"{text}\": {w}; write Ctrl, Alt or Shift and one of A to Z, 0 to 9, F1 to F24, Num0 to Num9, {}, such as \"Alt+Shift+C\"", NAMED.map(|n| n.0).join(", ")));
    let mut parts: Vec<&str> = text.split('+').collect();
    let last = parts.pop().unwrap_or("");
    let mut held = 0;
    for p in parts {
        let Some(h) = HELD.iter().find(|h| h.0 == p) else { return wrong(&format!("\"{p}\" is not held")) };
        if held & h.1 != 0 { return wrong(&format!("{p} twice")); }
        held |= h.1;
    }
    let number = |begin: &str, most: u16| last.strip_prefix(begin).filter(|n| !n.starts_with('0') || *n == "0").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n <= most);
    let (key, plain) = match last.as_bytes() {
        [c @ (b'A'..=b'Z' | b'0'..=b'9')] => (*c as u16, true),
        _ => match (number("F", 24).filter(|n| *n > 0), number("Num", 9), NAMED.iter().find(|n| n.0 == last)) {
            (Some(n), ..) => (0x6f + n, false),
            (_, Some(n), _) => (0x60 + n, false),
            (.., Some(n)) => (n.1, true),
            _ => return wrong(&format!("\"{last}\" is no key")),
        },
    };
    // The host takes the key away from the game.
    if plain && held & 3 == 0 { return wrong("the game itself may need it without Ctrl or Alt"); }
    Ok(Press { held, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read() {
        assert_eq!(read("Alt+C"), Ok(Press { held: 1, key: 0x43 }));
        assert_eq!(read("Shift+Alt+C"), read("Alt+Shift+C"));
        assert_eq!((read("F1").unwrap().key, read("Ctrl+F24").unwrap().key, read("Num0").unwrap().key, read("Ctrl+PageUp").unwrap().key), (0x70, 0x87, 0x60, 0x21));
        for bad in ["", "C", "Alt", "Alt+", "Alt+Foo+B", "Alt+c", "alt+C", "Alt+Alt+C", "Shift+C", "F0", "F25", "F01", "Num10", "Alt+Ü", "Alt+C+", "+C"] { assert!(read(bad).is_err(), "{bad}"); }
    }
}
