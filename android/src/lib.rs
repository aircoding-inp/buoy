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
/// The plaza as it is in a folder of the device, everything else from the network.
#[cfg(feature = "near")]
struct Near(Https);
#[cfg(feature = "near")]
impl buoy::files::Net for Near {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        let ours = url.split_once("aircoding-inp/buoy-shop").and_then(|t| t.1.trim_start_matches(['@', '/']).split_once('/'));
        let Some((_, name)) = ours else { return self.0.get(url, so_far) };
        std::fs::read(std::path::Path::new("/data/local/tmp/shop").join(name)).map_err(|e| format!("{name}: {e}"))
    }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.0.post(url, body) }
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
            source: Box::new(|w, sight| { let _ = side::<()>("game", &[Arg::Ss(&w.apps)]); Box::new(Screen::new(sight)) }), there: Box::new(live::there), net: Box::new(net),
            out: Box::new(|news| { *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = news.clone(); let _ = side::<()>("news", &[Arg::S(&news)]); }),
            reveal: Box::new(buoy::machine::reveal),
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
    let own = match path.as_str() { "phone.js" => Some(("text/javascript; charset=utf-8", include_bytes!("../ui/phone.js").to_vec())), "phone.css" => Some(("text/css; charset=utf-8", include_bytes!("../ui/phone.css").to_vec())), _ => None };
    let Some((kind, mut b)) = own.or_else(|| APP.get().and_then(|a| page(&path, &a.shelf))) else { return std::ptr::null_mut() };
    if path.is_empty() || path == "index.html" {
        let t = String::from_utf8_lossy(&b).replace("<div id=\"win\">", "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<link rel=\"stylesheet\" href=\"phone.css\">\n<script src=\"phone.js\"></script>\n<div id=\"win\">");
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

/// The program's mark, so wide and high, as Android keeps pictures.
/// # Safety
/// Called by Java.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_buoy_Side_mark(e: *mut JNIEnv, _: jclass, side: jint) -> jobject {
    let mut px = buoy::mark::mark(side.max(1) as u32);
    for p in px.chunks_exact_mut(4) { for i in 0..3 { p[i] = (p[i] as u32 * p[3] as u32 / 255) as u8; } }
    unsafe { new_bytes(e, &px) }
}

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
