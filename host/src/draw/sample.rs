//! One of everything, to judge a skin by.

use crate::contract::{Area, Corner, Point};
use crate::draw::skin::Skin;
use crate::files::Where;
use crate::overlay::{Mark, Marks, Panel, Pictures, Piece, Scene, View};
use crate::picture::Image;
use std::sync::Arc;

const PHOTO: &str = "photo";
const ICON: &str = "icon";

/// The pictures in it, with what the caller has at hand as the photo.
fn pictures(photo: &Image) -> Pictures {
    // A diamond, white on nothing.
    let rgba = (0..64 * 64).flat_map(|i| { let far = (i % 64 - 32i32).abs() + (i / 64 - 32i32).abs(); [255, 255, 255, if (18..=26).contains(&far) || far < 9 { 255 } else { 0 }] }).collect();
    let icon = Image { w: 64, h: 64, rgba };
    [(PHOTO, photo), (ICON, &icon)].into_iter().filter_map(|(n, i)| Some(((String::new(), n.into()), (1, Where::Bytes(i.png().ok()?.into()))))).collect()
}

/// Without a photo no picture is there.
pub fn scene(skin: Arc<Skin>, photo: Option<&Image>) -> Scene {
    use Piece::*;
    let t = |t: &str, look| Text(t.into(), look);
    let at = |origin, x, y, w, h| Area { origin, x, y, w, h };
    let panel = |id: &str, at, pieces| (String::new(), Arc::new(Panel { id: id.into(), at, movable: true, pieces }));
    let panels = vec![
        panel("bar", at(Corner::Top, -0.2, 0.02, 0.4, 0.1), vec![Row("apart"), Arrow(35.0, "arrow"), Column("plain"), t("精致宝箱", "title"), t("临河区 · 一处短的说明", "note"), End, Column("plain"), t("128 米", "number"), t("剩 1037", "note"), End, End]),
        panel("photo", at(Corner::Right, -0.36, -0.2, 0.32, 0.3), vec![Image(PHOTO.into(), "photo"), t("从石阶上到二层平台，绕过铁门，在花坛后面的长椅旁边，这一段文字长得要换行", "text"), Row("line"), Key("k".into(), "Alt+C".into()), t("标为已收集", "note"), End]),
        panel("alone", at(Corner::BottomRight, -0.3, -0.2, 0.26, 0.15), vec![Image(PHOTO.into(), "photo")]),
        panel("list", at(Corner::Left, 0.04, -0.05, 0.32, 0.3), vec![
            Row("plain"), Image(ICON.into(), "icon"), t("组队推荐", "title"), End, Row("apart"), t("第一项", "text"), t("+12%", "good"), End, Row("apart"), t("第二项", "text"), t("缺 3", "warn"), End,
            Column("line"), t("一行普通的字", "text"), t("一行说明的字", "note"), End]),
        panel("free", at(Corner::Top, -0.2, 0.14, 0.4, 0.1), vec![Row("free"), Arrow(-30.0, "arrow"), Column("plain"), Row("plain"), t("精致宝箱", "title"), t("二层平台", "text"), End, Row("plain"), t("128 米", "number"), t("上方 12 米", "text"), End, Row("plain"), Key("k".into(), "Alt+C".into()), t("已收集", "text"), End, End, End]),
        panel("small", at(Corner::Bottom, -0.1, -0.12, 0.2, 0.1), vec![t("骑行中 2:05", "text")]),
        panel("take", at(Corner::Bottom, -0.33, -0.36, 0.2, 0.2), vec![Outline("pick"), t("选这个", "good")]),
        panel("leave", at(Corner::Bottom, -0.1, -0.36, 0.2, 0.2), vec![Outline("drop"), t("不选", "note")]),
    ];
    let view = View { chart: "c".into(), on: at(Corner::Middle, -0.16, -0.24, 0.32, 0.32), round: true, origin: Point { x: 0.0, y: 0.0 }, scale: 1000.0, turn: 0.0 };
    let mark = |x, y, look, image: &str| Mark { x, y, look, image: image.into() };
    let marks = Marks { chart: "c".into(), path: true, veil: None, items: vec![mark(20.0, -40.0, "next", ICON), mark(70.0, -70.0, "stop", ""), mark(95.0, 0.0, "way", ICON), mark(40.0, 70.0, "stop", ICON), mark(-60.0, 60.0, "stop", ICON)] };
    let far = Marks { chart: "c".into(), path: false, veil: None, items: vec![mark(-400.0, -300.0, "next", "")] };
    Scene { serial: 1, arrange: false, pictures: Arc::new(photo.map(pictures).unwrap_or_default()), own: Default::default(), skin, panels, views: vec![(String::new(), "v".into(), view)], marks: vec![(String::new(), "m".into(), Arc::new(marks)), (String::new(), "f".into(), Arc::new(far))], player: Some(("c".into(), 0.0, 0.0)) }
}
