//! The library that Android's Java side, java/buoy/, loads: it runs the same program as the window on a PC, and hands its page and
//! what the player does from one side to the other. The other way, from here to Java, is host/src/java.rs.
#![cfg(target_os = "android")]

use buoy::java::{self, Arg, new_bytes, side, text};
use buoy::journal::Journal;
use buoy::live::{self, Screen, show::{Touch, touched}};
use buoy::net::Https;
use buoy::page::page;
use buoy::program::{Line, Msg, Program, Shelf, World};
use jni_sys::*;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct App { line: Line, shelf: Shelf }
static APP: OnceLock<App> = OnceLock::new();
/// What the page was told last: one that is opened anew gets it at once.
static NEWS: Mutex<String> = Mutex::new(String::new());

#[cfg(not(feature = "near"))]
fn net() -> Result<Box<dyn buoy::files::Net>, String> { Ok(Box::new(Https::new()?)) }
#[cfg(feature = "near")]
fn net() -> Result<Box<dyn buoy::files::Net>, String> { Ok(Box::new(Near(Https::new()?))) }
/// The plaza as it is in a folder of the device, and what players put down for each other at the trial service of a PC, which `adb reverse
/// tcp:47680` brings here; everything else from the network.
#[cfg(feature = "near")]
struct Near(Https);
#[cfg(feature = "near")]
impl Near {
    /// What that service says to this, if `url` is there. Java speaks to nobody without TLS, so this does it alone.
    fn online(url: &str, body: Option<&str>) -> Option<Result<buoy::files::Answer, String>> {
        use std::io::{Read, Write};
        let rest = url.strip_prefix("https://online.test/")?;
        let ask = || -> std::io::Result<Vec<u8>> {
            let mut to = std::net::TcpStream::connect(("127.0.0.1", 47680))?;
            to.set_read_timeout(Some(std::time::Duration::from_secs(20)))?;
            let b = body.unwrap_or_default();
            write!(to, "{} /{rest} HTTP/1.0\r\nHost: 127.0.0.1:47680\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", if body.is_some() { "POST" } else { "GET" }, b.len())?;
            let mut all = vec![];
            to.read_to_end(&mut all)?;
            Ok(all)
        };
        Some(ask().map_err(|e| format!("{url}: {e}")).and_then(|all| {
            let end = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no answer")?;
            let status = String::from_utf8_lossy(&all[..end]).split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or("no answer")?;
            Ok(buoy::files::Answer { status, to: None, body: all[end + 4..].to_vec() })
        }))
    }
}
#[cfg(feature = "near")]
impl buoy::files::Net for Near {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        if let Some(a) = Near::online(url, None) { return a.and_then(|a| if a.status == 200 { Ok(a.body) } else { Err(format!("the server answers {}", a.status)) }); }
        let Some(name) = buoy::shop::name(url) else { return self.0.get(url, so_far) };
        std::fs::read(std::path::Path::new("/data/local/tmp/shop").join(name)).map_err(|e| format!("{name}: {e}"))
    }
    fn rest(&self, url: &str, have: &mut buoy::files::Part, patient: bool, goes: &mut dyn FnMut(&buoy::files::Part) -> bool) -> Result<(), String> {
        if buoy::shop::name(url).is_none() && !url.starts_with("https://online.test/") { return self.0.rest(url, have, patient, goes); }
        *have = buoy::files::Part { bytes: self.get(url, &mut |_| ())?, of: None };
        Ok(())
    }
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { self.0.named(url, body) }
    fn costly(&self) -> bool { self.0.costly() }
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> { self.0.lead(url) }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.0.post(url, body) }
    fn any(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<buoy::files::Answer, String> { self.0.any(url, so_far) }
    fn tell(&self, url: &str, body: &str) -> Result<buoy::files::Answer, String> { Near::online(url, Some(body)).unwrap_or_else(|| self.0.tell(url, body)) }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> { self.0.send(url, zip, ticket, so_far) }
}

/// # Safety
/// Called by Java alone, once.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut JavaVM, _: *mut std::ffi::c_void) -> jint { unsafe { java::begin(vm); } JNI_VERSION_1_6 }

/// Begins the program on this folder, once for the whole process. What went wrong, or nothing.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_begin(e: *mut JNIEnv, _: jclass, home: jobject) {
    if APP.get().is_some() { return; }
    let home = PathBuf::from(unsafe { text(e, home) });
    let (plugins, data, program) = (home.join("plugins"), home.join("data"), home.join("program"));
    let _ = std::fs::create_dir_all(&data);
    let _ = std::fs::create_dir_all(&plugins);
    let _ = std::fs::create_dir_all(&program);
    let journal = Journal::begin(&data, &home).unwrap_or_default();
    journal.guard();
    let log = journal.clone();
    let shelf = Shelf::default();
    let (send, line) = std::sync::mpsc::channel();
    let own = shelf.clone();
    std::thread::Builder::new().name("the program".into()).spawn(move || {
        let world = World {
            plugins, data, shelf: own, journal, overlay: true, phone: true, again: { let apk = program.join("buoy.apk").to_string_lossy().into_owned(); Box::new(move || side::<()>("install", &[Arg::S(&apk)])) }, program: Some(program), shop: buoy::shop::ours(), community: buoy::community::ours(), guides: Default::default(),
            source: Box::new(|w, sight| { let _ = side::<()>("game", &[Arg::Ss(&w.apps)]); Box::new(Screen::new(sight)) }), there: Box::new(live::there), front: Box::new(|_| None), pad: Box::new(|| None), net: Box::new(net),
            out: Box::new(|news| { *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = news.clone(); let _ = side::<()>("news", &[Arg::S(&news)]); }),
            reveal: Box::new(buoy::machine::reveal),
            show: Box::new(|_| ()),
        };
        let (p, line) = Program::new(world);
        let _ = send.send(line);
        // Without it the page would be dead. Android takes this for a crash, and the next start says so.
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.run())).is_err() { log.flush(); std::process::abort(); }
    }).ok();
    if let Ok(line) = line.recv() { let _ = APP.set(App { line, shelf }); }
}

/// A file of the page: its kind, a line's end, and all of it. Null: there is none.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_page(e: *mut JNIEnv, _: jclass, path: jobject) -> jobject {
    let path = unsafe { text(e, path) };
    let own = match path.as_str() { "phone.js" => Some(("text/javascript; charset=utf-8", include_bytes!("../ui/phone.js").to_vec())), _ => None };
    let Some((kind, mut b)) = own.or_else(|| APP.get().and_then(|a| page(&path, &a.shelf))) else { return std::ptr::null_mut() };
    if path.is_empty() || path == "index.html" {
        let t = String::from_utf8_lossy(&b).replace("<div id=\"win\">", "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<script src=\"phone.js\"></script>\n<div id=\"win\">");
        b = t.into_bytes();
    }
    unsafe { new_bytes(e, &[kind.as_bytes(), b"\n", &b].concat()) }
}

/// What the page says, as JSON; and whether there is one.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_heard(e: *mut JNIEnv, _: jclass, what: jobject) {
    let t = unsafe { text(e, what) };
    if let (Some(a), Ok(v)) = (APP.get(), serde_json::from_str::<Value>(&t)) { a.line.tell(Msg::Do(v)); }
}
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_seen(_: *mut JNIEnv, _: jclass, on: jboolean) { if let Some(a) = APP.get() { a.line.tell(Msg::Window(on)); } }

/// A key that was touched; an empty plugin is the program itself.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_key(e: *mut JNIEnv, _: jclass, plugin: jobject, id: jobject) { let (p, i) = unsafe { (text(e, plugin), text(e, id)) }; touched(Touch::Key(p, i)); }
/// The finger while panels are moved. 0: down, 1: moved, 2: up.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_finger(_: *mut JNIEnv, _: jclass, how: jint, x: jfloat, y: jfloat) { touched(match how { 0 => Touch::Down(x, y), 1 => Touch::Move(x, y), _ => Touch::Up }); }

/// Lets go of the recorded pictures: `close` runs while nobody reads them.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_unread(e: *mut JNIEnv, class: jclass) {
    let _held = live::reads();
    // SAFETY: a static function without arguments of this very class.
    unsafe {
        let f = &(**e).v1_6;
        let m = (f.GetStaticMethodID)(e, class, c"close".as_ptr(), c"()V".as_ptr());
        if !m.is_null() { (f.CallStaticVoidMethodA)(e, class, m, std::ptr::null()); }
    }
}
