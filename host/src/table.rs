//! A table with coordinates, as players keep them: CSV as a spreadsheet writes it, or JSON of any shape that has a list of things in it.
//! What each column means is told by its name; where that says nothing, the player is asked.
use serde_json::{Value, json};

/// Names that columns have in such lists, by the field of a place. The first that fits is it.
const NAMES: [(&str, &[&str]); 9] = [
    ("x", &["x", "posx", "coordx", "x坐标", "坐标x", "横坐标", "lng", "lon", "longitude", "经度", "coordinates.0", "position.0", "pos.0"]),
    ("y", &["y", "posy", "coordy", "y坐标", "坐标y", "纵坐标", "lat", "latitude", "纬度", "coordinates.1", "position.1", "pos.1"]),
    ("z", &["z", "posz", "z坐标", "坐标z", "height", "高度", "高"]),
    ("kind", &["kind", "type", "category", "class", "种类", "类型", "分类", "类别", "图标"]),
    ("name", &["name", "title", "label", "名称", "名字", "标题", "地点"]),
    ("tip", &["tip", "note", "notes", "desc", "description", "content", "remark", "备注", "说明", "描述", "内容", "提示"]),
    ("chart", &["chart", "map", "level", "floor", "layer", "地图", "图层", "楼层", "层"]),
    ("area", &["area", "region", "区域", "地区"]),
    ("id", &["id", "编号", "序号"]),
];

pub struct Table { pub columns: Vec<String>, rows: Vec<Vec<Value>> }

/// None: there is no list of things in it.
pub fn read(t: &str) -> Option<Table> {
    let t = t.trim_start_matches('\u{feff}').trim();
    let table = if t.starts_with(['{', '[']) { things(&serde_json::from_str(t).ok()?)? } else { lines(t)? };
    (table.columns.len() > 1 && !table.rows.is_empty()).then_some(table)
}

fn things(v: &Value) -> Option<Table> {
    // The longest list of objects that is not deep inside.
    fn longest<'a>(v: &'a Value, deep: usize, best: &mut Option<&'a Vec<Value>>) {
        match v {
            Value::Array(l) if l.first().is_some_and(Value::is_object) => if best.is_none_or(|b| l.len() > b.len()) { *best = Some(l); },
            Value::Object(o) if deep < 4 => for v in o.values() { longest(v, deep + 1, best); },
            _ => {}
        }
    }
    fn flat(path: String, v: &Value, deep: usize, to: &mut Vec<(String, Value)>) {
        let next = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
        match v {
            Value::Object(o) if deep < 4 => for (k, v) in o { flat(next(k), v, deep + 1, to); },
            Value::Array(l) if l.len() < 5 => for (i, v) in l.iter().enumerate() { flat(next(&i.to_string()), v, deep + 1, to); },
            Value::Object(_) | Value::Array(_) | Value::Null => {}
            v => to.push((path, v.clone())),
        }
    }
    let mut best = None;
    longest(v, 0, &mut best);
    let (mut columns, mut at, mut rows) = (vec![], std::collections::HashMap::new(), vec![]);
    for thing in best? {
        let mut all = vec![];
        flat(String::new(), thing, 0, &mut all);
        let mut row = vec![Value::Null; columns.len()];
        for (k, v) in all {
            let i = *at.entry(k.clone()).or_insert_with(|| { columns.push(k); columns.len() - 1 });
            if row.len() <= i { row.resize(i + 1, Value::Null); }
            row[i] = v;
        }
        rows.push(row);
    }
    Some(Table { columns, rows })
}

fn lines(t: &str) -> Option<Table> {
    let first = t.lines().next()?;
    let by = [',', '\t', ';'].into_iter().max_by_key(|c| first.matches(*c).count())?;
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false);
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => { chars.next(); cell.push('"'); }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => { cell.clear(); quoted = true; }
            c if quoted => cell.push(c),
            '\r' => {}
            '\n' => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            c if c == by => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    row.push(cell);
    rows.push(row);
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    // Without a row of names the columns are only numbered.
    let named = rows.first()?.iter().all(|c| c.trim().parse::<f64>().is_err());
    let columns = if named { rows.remove(0).iter().map(|c| c.trim().to_string()).collect() } else { (1..=rows[0].len()).map(|i| i.to_string()).collect() };
    Some(Table { columns, rows: rows.into_iter().map(|r| r.into_iter().map(|c| json!(c.trim())).collect()).collect() })
}

impl Table {
    /// Which column has this field. `said`: the player's own word for it.
    fn column(&self, field: &str, said: &Value) -> Option<usize> {
        if let Some(n) = said[field].as_str() { return self.columns.iter().position(|c| c == n); }
        let plain = |c: &str| c.to_lowercase().replace([' ', '_', '-', '(', ')', '（', '）'], "");
        let names = NAMES.iter().find(|n| n.0 == field)?.1;
        names.iter().find_map(|n| self.columns.iter().position(|c| { let c = plain(c); c == *n || c.ends_with(&format!(".{n}")) }))
    }
    /// As a list of places for `maps::read`; None: nothing tells where they lie. `name`: of the map.
    pub fn list(&self, name: &str, said: &Value) -> Option<Value> {
        let of: Vec<(&str, usize)> = NAMES.iter().filter_map(|n| Some((n.0, self.column(n.0, said)?))).collect();
        let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok());
        // A column with that name that has other things in it is no place either.
        for f in ["x", "y"] { let i = of.iter().find(|o| o.0 == f)?.1; if self.rows.iter().filter(|r| r.get(i).and_then(number).is_some()).count() * 2 < self.rows.len() { return None; } }
        let places: Vec<Value> = self.rows.iter().filter_map(|r| {
            let mut p = json!({ "kind": name });
            for (f, i) in &of {
                let v = r.get(*i).unwrap_or(&Value::Null);
                if ["x", "y", "z"].contains(f) { match number(v) { Some(n) => p[*f] = json!(n), None if *f == "z" => {} None => return None } continue; }
                let t = match v { Value::String(s) => s.clone(), Value::Null => continue, v => v.to_string() };
                if !t.is_empty() { p[*f] = json!(t); }
            }
            Some(p)
        }).collect();
        Some(json!({ "map": { "name": name }, "places": places }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        let list = |t: &str, said: Value| read(t).unwrap().list("表", &said);
        let v = list("\u{feff}名称,类型,X坐标,Y坐标,备注\r\n甲,宝箱,1.5,-2,\"左边, \"\"上\"\"面\"\r\n乙,,3,4,\r\n没有坐标,宝箱,,,\r\n", Value::Null).unwrap();
        assert_eq!(v["places"], json!([{ "kind": "宝箱", "x": 1.5, "y": -2.0, "name": "甲", "tip": "左边, \"上\"面" }, { "kind": "表", "x": 3.0, "y": 4.0, "name": "乙" }]));
        // Nothing says which is which: the player does.
        let t = "左右;上下;什么\n1;2;猫\n";
        assert!(list(t, Value::Null).is_none());
        assert_eq!(list(t, json!({ "x": "左右", "y": "上下", "kind": "什么" })).unwrap()["places"], json!([{ "kind": "猫", "x": 1.0, "y": 2.0 }]));
        assert_eq!(read("5\t6\n7\t8").unwrap().columns, ["1", "2"]);
        // JSON of any shape: things in a list, with their place inside of them.
        let v = list(r#"{"ok":1,"data":{"list":[{"id":7,"title":"塔","position":{"x":"10","y":20,"z":3}},{"id":8,"position":{"x":1,"y":2}}]}}"#, Value::Null).unwrap();
        assert_eq!(v["places"], json!([{ "kind": "表", "id": "7", "name": "塔", "x": 10.0, "y": 20.0, "z": 3.0 }, { "kind": "表", "id": "8", "x": 1.0, "y": 2.0 }]));
        let v = list(r#"{"type":"FeatureCollection","features":[{"properties":{"name":"井"},"geometry":{"type":"Point","coordinates":[4,5]}}]}"#, Value::Null).unwrap();
        assert_eq!((&v["places"][0]["x"], &v["places"][0]["y"], &v["places"][0]["name"]), (&json!(4.0), &json!(5.0), &json!("井")));
        for t in ["", "word", "{}", "[1,2]", "a\nb"] { assert!(read(t).is_none(), "{t}"); }
    }
}
