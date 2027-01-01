//! The file of 素素地图, "apmap/4": tables kept column by column, some columns as differences, as one value or as a few, and texts by number.
use minimap::buoy::json::{self, Map, Value};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};

/// An object in the order in which it was written: places are counted through all kinds.
pub struct Ordered(pub Vec<(String, Value)>);
impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("an object") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Ordered, A::Error> {
                let mut all = vec![];
                while let Some(e) = m.next_entry()? { all.push(e); }
                Ok(Ordered(all))
            }
        }
        d.deserialize_map(All)
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub format: String, pub map: Value, pub entities: Value, pub entity_extra: Value, pub ref_sets: Value, pub spots: Ordered, pub assets: Vec<Value>,
    pub explore_areas: Value, pub explore_sections: Value, pub explore_items: Value, pub explore_points: Value, i18n: Texts,
    /// `layers`: what does not lie on the ground, by its number among all spots. `terrain`: how high that is, by scene. `places`: names on the map.
    #[serde(default)] pub layers: Value, #[serde(default)] pub terrain: Value, #[serde(default)] pub places: Value, #[serde(default)] pub categories: Value,
}
#[derive(serde::Deserialize)]
struct Texts { text: Value }

pub type Row = Map<String, Value>;
/// The rows of a table; what is missing in one is left out.
pub fn rows(t: &Value) -> Vec<Row> {
    let list = |key: &str| t[key].as_array().map_or(&[][..], |a| a);
    let (names, columns, steps) = (list("$col"), list("c"), list("$d"));
    let few = |c: &Value| c["$s"].as_array().cloned();
    let long = |c: &Value| c.as_array().map(Vec::len).or_else(|| few(c)?.iter().step_by(2).filter_map(Value::as_u64).max().map(|i| i as usize + 1)).unwrap_or(0);
    let n = t["$n"].as_u64().map_or_else(|| columns.iter().map(long).max().unwrap_or(0), |n| n as usize).min(1 << 20);
    let mut out = vec![Row::new(); n];
    for (name, c) in names.iter().zip(columns) {
        let Some(key) = name.as_str() else { continue };
        let mut put = |i: usize, v: Value| if !v.is_null() && let Some(r) = out.get_mut(i) { r.insert(key.into(), v); };
        if let Some(all) = c.as_array() {
            let step = steps.contains(name);
            let mut sum = 0.0;
            for (i, v) in all.iter().enumerate() {
                match v.as_f64().filter(|_| step) { Some(d) => { sum += d; put(i, if sum.fract() == 0.0 { (sum as i64).into() } else { sum.into() }) } None => put(i, v.clone()) }
            }
        } else if let Some(v) = c.get("$k") { for i in 0..n { put(i, v.clone()); } }
        else if let Some(all) = few(c) { for p in all.chunks_exact(2) { if let Some(i) = p[0].as_u64() { put(i as usize, p[1].clone()); } } }
    }
    out
}

impl File {
    pub fn read(b: &[u8]) -> Result<File, String> {
        let f: File = json::from_slice(b).map_err(|e| e.to_string())?;
        // Another format may mean anything.
        if f.format != "apmap/4" { return Err(format!("format {}", f.format)) }
        Ok(f)
    }
    /// A text as it is or as `@12`, in the first of its languages, simplified Chinese.
    pub fn text(&self, v: &Value) -> String {
        let s = v.as_str().unwrap_or("");
        let of = |s: &str| self.i18n.text["c"][0][s.strip_prefix('@')?.parse::<usize>().ok()?].as_str().map(str::to_string);
        of(s).unwrap_or_else(|| s.to_string())
    }
    pub fn family(&self, s: &crate::Spot) -> &str { &self.spots.0[s.family].0 }
    /// What an area is called; nothing if it has no name of its own.
    pub fn area(&self, id: u64) -> String { self.map["areas"].as_array().into_iter().flatten().find(|a| a["id"] == id).map_or(String::new(), |a| self.text(&a["name"])) }
    fn category(&self, family: &str) -> Option<&Value> { self.categories.as_array()?.iter().find(|c| c["key"] == family) }
    /// What the site calls a family of spots, or a part of it that has a name of its own.
    pub fn called(&self, family: &str, part: &str) -> String {
        let c = self.category(family);
        let own = c.and_then(|c| c["subs"].as_array()?.iter().find(|s| s["key"] == part)).or(c).map_or(String::new(), |c| self.text(&c["name"]));
        if own.is_empty() { family.into() } else { own }
    }
    /// Whether each of them is there only once.
    pub fn once(&self, family: &str) -> bool { self.category(family).is_some_and(|c| c["once"].as_u64().is_some_and(|n| n > 0) || c["once"] == true) }
    /// The address of a picture below that of the icons, from its name in the game: the site has left out what all have in common.
    pub fn icon(&self, n: &Value) -> Option<String> {
        let path = self.assets.get(n.as_u64()? as usize)?.as_str()?;
        let path = path.strip_prefix("Assets/").unwrap_or(path);
        let path = path.strip_suffix(".png").unwrap_or(path);
        let (head, mut name) = path.rsplit_once('/').unwrap_or(("", path));
        while let Some(rest) = ["tex_icon_", "tex_", "icon_", "img_"].iter().find_map(|p| name.strip_prefix(p)) { name = rest; }
        let folder = head.rsplit('/').next().unwrap_or("");
        Some(if folder.is_empty() { format!("{name}.webp") } else { format!("{folder}/{name}.webp") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use json::json;
    #[test]
    fn a_table_is_unpacked() {
        let t = json!({ "$col": ["id", "area", "x", "name"], "$d": ["id"], "c": [[100, 1, "a-1", 4], { "$k": 7 }, [1.5, null, 3, 4], { "$s": [2, "@0"] }] });
        let r: Vec<Value> = rows(&t).into_iter().map(Value::Object).collect();
        assert_eq!(r, [json!({ "id": 100, "area": 7, "x": 1.5 }), json!({ "id": 101, "area": 7 }), json!({ "id": "a-1", "area": 7, "x": 3, "name": "@0" }), json!({ "id": 105, "area": 7, "x": 4 })]);
    }
}
