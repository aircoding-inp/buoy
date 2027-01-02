//! The overlay on the real screen, over a small window that stands in for the game. With BUOY_SCREEN=1; without, nothing is shown and nothing
//! tested. For about ten seconds small windows are seen in the corner of the screen; none of them takes the focus or a click.

use buoy::contract::{Area, Corner, Point};
use buoy::draw::{paint::Painter, sample, skin::Skin};
use buoy::host::Source;
use buoy::hub::Game;
use buoy::live::{self, Sight, panes::Panes, screen::Screen, stage::{self, Stage}};
use buoy::manifest::Window;
use buoy::overlay::{Mark, Marks, Own, Panel, Piece, Scene, View};
use buoy::picture::{Image, Picture, Rect};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const SIZE: (u32, u32) = (960, 540);
const ALL: Rect = Rect { x: 0, y: 0, w: SIZE.0, h: SIZE.1 };

/// Something with edges everywhere, so that a slip of one pixel is seen.
fn ground() -> Picture {
    let px = (0..SIZE.0 * SIZE.1).flat_map(|i| { let (x, y) = (i % SIZE.0, i / SIZE.0); [(x / 4) as u8, (y / 3) as u8, if (x / 16 + y / 16) % 2 == 0 { 120 } else { 80 }, 0] }).collect();
    Picture { at: ALL, px }
}
/// All of them stand in the same corner: one after the other.
static CORNER: Mutex<()> = Mutex::new(());
struct On { stage: Stage, sight: Arc<Sight>, game: Rect, title: String, _alone: MutexGuard<'static, ()> }
fn on(title: &str) -> Option<On> {
    if std::env::var("BUOY_SCREEN").is_err() { println!("not tested: this needs the screen, BUOY_SCREEN=1 allows it"); return None; }
    let alone = CORNER.lock().unwrap_or_else(|e| e.into_inner());
    live::real_pixels();
    let sight = Arc::new(Sight::default());
    let mut first = Some(ground());
    let stage = Stage::open(title, SIZE.0, sight.clone(), move |_| first.take());
    let t = Instant::now();
    while sight.game().is_none() { assert!(t.elapsed() < Duration::from_secs(5), "no window"); std::thread::sleep(Duration::from_millis(20)); }
    std::thread::sleep(Duration::from_millis(400));
    let game = sight.game().unwrap().1;
    assert_eq!((game.w, game.h), SIZE);
    Some(On { stage, sight, game, title: title.into(), _alone: alone })
}
impl On {
    /// As the program sees the game; with a sight of its own it sees the overlay too.
    fn screen(&self, sight: Arc<Sight>) -> Screen {
        let mut s = Screen::new(vec![Window { class: stage::CLASS.into(), title: vec![self.title.clone()], apps: vec![] }], sight);
        s.always = true;
        assert_eq!(s.game(0), (Game::Front, SIZE));
        s
    }
    /// What the player sees.
    fn photo(&self) -> Picture { let mut s = self.screen(Arc::new(Sight::default())); s.whole = true; s.take(0, &[ALL]).unwrap().remove(0) }
}
/// Whether the monitor is on.
fn awake() -> bool {
    use std::ffi::c_void;
    windows::core::link!("powrprof.dll" "system" fn PowerSettingRegisterNotification(what: *const windows::core::GUID, how: u32, to: *const [*const c_void; 2], out: *mut *mut c_void) -> u32);
    windows::core::link!("powrprof.dll" "system" fn PowerSettingUnregisterNotification(which: *mut c_void) -> u32);
    // The last four of these 24 bytes say it: 0 is off.
    unsafe extern "system" fn told(to: *const c_void, _: u32, setting: *const c_void) -> u32 { unsafe { (*(to as *const std::sync::atomic::AtomicU32)).store(*(setting as *const u32).add(5), std::sync::atomic::Ordering::SeqCst); } 0 }
    let state = std::sync::atomic::AtomicU32::new(u32::MAX);
    let mut h = std::ptr::null_mut();
    // SAFETY: `state` lives until nothing is told any more; the first word comes at once.
    unsafe {
        let how = [told as *const c_void, &raw const state as *const c_void];
        assert_eq!(PowerSettingRegisterNotification(&windows::core::GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47), 2, &how, &mut h), 0);
        let t = Instant::now();
        while state.load(std::sync::atomic::Ordering::SeqCst) == u32::MAX && t.elapsed() < Duration::from_secs(1) { std::thread::sleep(Duration::from_millis(5)); }
        PowerSettingUnregisterNotification(h);
    }
    state.into_inner() != 0
}
fn pump(ms: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        let mut m = MSG::default();
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn photo() -> Image { Image { w: 320, h: 180, rgba: (0..320 * 180).flat_map(|i| [(i % 320 / 2) as u8, (i / 320) as u8, 90, 255]).collect() } }
/// How many pixels differ by more than this, and where the first one is.
fn differ(a: &Picture, b: &Picture, by: u8) -> (usize, Option<(usize, usize)>) {
    let bad: Vec<usize> = a.px.chunks_exact(4).zip(b.px.chunks_exact(4)).enumerate().filter(|(_, (a, b))| (0..3).any(|c| a[c].abs_diff(b[c]) > by)).map(|(i, _)| i).collect();
    (bad.len(), bad.first().map(|i| (i % SIZE.0 as usize, i / SIZE.0 as usize)))
}
fn keep(name: &str, p: &Picture) {
    let Ok(to) = std::env::var("BUOY_PICTURES") else { return };
    let rgb: Vec<u8> = p.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let mut e = png::Encoder::new(std::fs::File::create(format!("{to}/{name}.png")).unwrap(), p.at.w, p.at.h);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
}

/// What the windows show is what the painter makes of the same scene in one picture, for every kind of piece and mark.
#[test]
fn as_painted() {
    let Some(on) = on("Buoy stage as painted") else { return };
    let before = unsafe { GetForegroundWindow() };
    let mut panes = Panes::new(on.sight.clone()).unwrap();
    let mut painter = Painter::new().unwrap();
    let photo = photo();
    for (n, skin) in ["", "[plate]\nshape = \"hollow\"\nframe = \"#ffffff80\""].into_iter().enumerate() {
        let mut scene = sample::scene(Arc::new(Skin::read(skin).unwrap()), Some(&photo));
        // Smoothing an arrow that Windows turns gives other edges than painting it turned.
        if n == 0 { for p in &mut scene.panels { let p = Arc::make_mut(&mut p.1); for i in &mut p.pieces { if let Piece::Arrow(t, _) = i { *t = 0.0; } } } }
        let whole = painter.whole(&scene, &ground()).unwrap();
        let t = Instant::now();
        assert!(panes.update(&scene, &on.game).unwrap());
        println!("everything painted in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        assert!(!panes.update(&scene, &on.game).unwrap(), "painted again although nothing changed");
        pump(500);
        let real = on.photo();
        keep(&format!("live-{n}"), &real);
        keep(&format!("whole-{n}"), &whole);
        let (many, first) = differ(&whole, &real, 12);
        assert!(many < if n == 0 { 40 } else { 200 }, "{many} pixels differ, the first at {first:?}");
    }
    assert!(panes.above(on.sight.game().unwrap().0));
    // Clicks and focus stay with whatever is below.
    let (x, y) = (on.game.x + SIZE.0 as i32 / 2, on.game.y + 30);
    let (mut of, hit) = (0, unsafe { WindowFromPoint(POINT { x, y }) });
    unsafe { GetWindowThreadProcessId(hit, Some(&mut of)); }
    assert_ne!(of, std::process::id());
    assert_eq!(unsafe { GetForegroundWindow() }, before);
    // Nothing is left behind.
    let mut empty = sample::scene(Default::default(), None);
    (empty.panels, empty.views) = (vec![], vec![]);
    panes.update(&empty, &on.game).unwrap();
    assert!(panes.is_empty());
    pump(200);
    assert_eq!(differ(&ground(), &on.photo(), 2).0, 0);
    drop(on.stage);
}

fn scene(at: f64, text: &str, turn: f32) -> Scene {
    let area = |origin, x, y, w, h| Area { origin, x, y, w, h };
    // The same skin each time, as from the hub.
    static SKIN: std::sync::LazyLock<Arc<Skin>> = std::sync::LazyLock::new(Default::default);
    let mut s = sample::scene(SKIN.clone(), None);
    let bar = Panel { id: "bar".into(), at: area(Corner::Top, -0.2, 0.02, 0.4, 0.12), movable: true, pieces: vec![Piece::Row("apart"), Piece::Arrow(turn, "arrow"), Piece::Text(text.into(), "title"), Piece::Text("剩 1037".into(), "note"), Piece::End] };
    s.panels = vec![("p".into(), Arc::new(bar))];
    s.views = vec![("p".into(), "v".into(), View { chart: "c".into(), on: area(Corner::TopLeft, 0.1, 0.1, 0.4, 0.4), round: true, origin: Point { x: at, y: 0.0 }, scale: 540.0, turn: 0.0 })];
    let items = (0..300).map(|i| Mark { x: (i % 20) as f64 * 40.0 - 380.0, y: (i / 20) as f64 * 40.0 - 300.0, image: String::new(), look: if i == 150 { "next" } else { "stop" } }).collect();
    s.marks = vec![("p".into(), "m".into(), Arc::new(Marks { chart: "c".into(), path: false, veil: None, items }))];
    s.player = None;
    s
}

/// How many of our windows are left out of everybody's pictures.
fn left_out() -> usize {
    let (mut n, mut h) = (0, unsafe { GetTopWindow(None) });
    while let Ok(w) = h {
        let (mut of, mut how) = (0, 0);
        unsafe { GetWindowThreadProcessId(w, Some(&mut of)); }
        if of == std::process::id() && unsafe { GetWindowDisplayAffinity(w, &mut how) }.is_ok() && how != 0 { n += 1; }
        h = unsafe { GetWindow(w, GW_HWNDNEXT) };
    }
    n
}

/// The program's own pictures of the game never show the overlay, wherever it is.
#[test]
fn not_in_our_own_pictures() { not_in_pictures(false); }
/// The same where Windows does not give the window alone.
#[test]
fn not_in_our_own_pictures_of_the_screen() { not_in_pictures(true); }

/// `whole`: only the screen is read. Else no window of ours may stay left out: Windows does not show such a one on every PC all the time.
fn not_in_pictures(whole: bool) {
    let Some(on) = on(if whole { "Buoy stage not in pictures of the screen" } else { "Buoy stage not in our pictures" }) else { return };
    let mut panes = Panes::new(on.sight.clone()).unwrap();
    let mut screen = on.screen(on.sight.clone());
    screen.whole = whole;
    let bar = Rect { x: 380, y: 10, w: 200, h: 60 };
    let clean = |p: Option<Vec<Picture>>| p.map(|p| p[0].px.chunks_exact(4).eq(ground().cut(p[0].at).px.chunks_exact(4)) || differ(&Picture { at: ALL, px: { let mut g = ground(); g.paste(&p[0]); g.px } }, &ground(), 2).0 == 0);
    assert_eq!(clean(screen.take(0, &[bar])), Some(true));
    let (mut taken, mut refused) = (0, 0);
    let t = Instant::now();
    // It moves all the time, now over what is looked at and now beside it, while pictures are taken as fast as they come.
    while t.elapsed() < Duration::from_millis(2500) {
        let mut s = scene(t.elapsed().as_secs_f64() * 20.0, "宝箱", 0.0);
        if t.elapsed().as_millis() / 500 % 2 == 1 { s.panels.clear(); }
        s.own.insert(("p".into(), "bar".into()), Own { x: (t.elapsed().as_secs_f32() * 3.0).sin() * 0.5, ..Own::default() });
        panes.update(&s, &on.game).unwrap();
        pump(5);
        match clean(screen.take(0, &[bar])) { Some(true) => taken += 1, Some(false) => panic!("the overlay is on the picture"), None => refused += 1 }
    }
    println!("{taken} pictures, {refused} times none; {} windows are left out", left_out());
    assert!(taken > 20);
    assert_eq!(left_out() > 0, whole);
    assert!(screen.alone(&bar), "only the game is to be seen there: ours are never on it");
    // And the player still sees it: in the end it stands there, for everybody but us.
    panes.update(&scene(0.0, "宝箱", 0.0), &on.game).unwrap();
    pump(300);
    assert_eq!(clean(screen.take(0, &[bar])), Some(true));
    // All at once gone, as when the game's window is made small: nothing of it is left in the way.
    let mut s = scene(0.0, "宝箱", 0.0);
    s.own.insert(("p".into(), "bar".into()), Own { y: 0.4, ..Own::default() });
    panes.update(&s, &on.game).unwrap();
    drop(panes);
    pump(100);
    assert_eq!(clean(screen.take(0, &[ALL])), Some(true));
}

/// What the next test needs over the game: this program once more, as another one. It ends when nobody listens any more.
#[test]
fn as_another_program() {
    if std::env::var("BUOY_OVER").is_err() { return; }
    live::real_pixels();
    let mut first = Some(Picture { at: Rect { x: 0, y: 0, w: 16, h: 9 }, px: [40, 40, 250, 0].repeat(16 * 9) });
    let _over = Stage::open("Buoy stage of another program", 320, Arc::new(Sight::default()), move |_| first.take());
    let _ = std::io::stdin().read_line(&mut String::new());
}
/// A picture that others will see is only taken where nothing of another program can be on it: from the window alone, or where nothing lies over it.
#[test]
fn a_picture_for_others_shows_no_other_program() {
    let Some(on) = on("Buoy stage below another program") else { return };
    let (mut alone, mut whole) = (on.screen(on.sight.clone()), on.screen(on.sight.clone()));
    whole.whole = true;
    // The other one stands in the lower right corner.
    let (below, beside) = (Rect { x: 700, y: 400, w: 200, h: 100 }, Rect { x: 380, y: 10, w: 200, h: 60 });
    let as_it_is = |p: Option<Vec<Picture>>, at: Rect| differ(&p.unwrap()[0], &ground().cut(at), 2).0 == 0;
    assert!(as_it_is(alone.take(0, &[below]), below) && as_it_is(whole.take(0, &[below]), below));
    assert!(alone.alone(&below) && whole.alone(&below), "nothing lies over it");
    let mut other = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "as_another_program"]).env("BUOY_OVER", "1").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
    let t = Instant::now();
    while whole.alone(&below) { assert!(t.elapsed() < Duration::from_secs(5), "the other one is not seen"); std::thread::sleep(Duration::from_millis(20)); }
    std::thread::sleep(Duration::from_millis(400));
    let seen = whole.take(0, &[ALL]).unwrap().remove(0);
    keep("another-program", &seen);
    assert!(!as_it_is(whole.take(0, &[below]), below), "it would be on a picture of the screen");
    assert!(!whole.alone(&below) && whole.alone(&beside));
    // Of the window alone it is not on it, and that is known.
    assert!(alone.alone(&below) && as_it_is(alone.take(0, &[below]), below) && alone.alone(&below));
    // Another window in front than the game's: none, whatever is read.
    alone.always = false;
    assert!(!alone.alone(&beside));
    drop(other.stdin.take());
    other.wait().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(whole.alone(&below));
}

/// The map slides below a mark that is held at the rim.
#[test]
fn what_is_held_at_the_rim_stays_there() {
    if !awake() { println!("not tested: the monitor sleeps, and Windows moves nothing then"); return; }
    let Some(on) = on("Buoy stage at the rim") else { return };
    let mut panes = Panes::new(on.sight.clone()).unwrap();
    // One metre is one pixel; both marks are amber, one of them near the middle.
    let at = |x: f64| {
        let mut s = scene(x, "", 0.0);
        s.panels.clear();
        s.marks = vec![("p".into(), "m".into(), Arc::new(Marks { chart: "c".into(), path: false, veil: None, items: [(1e6, 0.0), (0.0, 60.0)].map(|(x, y)| Mark { x, y, image: String::new(), look: "next" }).into() }))];
        s
    };
    // The middle of all that is amber, left and right of here.
    let marks = || {
        let p = on.photo();
        let all: Vec<(usize, usize)> = p.px.chunks_exact(4).enumerate().filter(|(_, c)| c[2] > 220 && c[1] > 150 && c[0] < 90).map(|(i, _)| (i % SIZE.0 as usize, i / SIZE.0 as usize)).collect();
        [false, true].map(|right| { let x: Vec<usize> = all.iter().map(|a| a.0).filter(|x| (*x > 220) == right).collect(); x.iter().sum::<usize>() as f64 / x.len().max(1) as f64 })
    };
    panes.update(&at(0.0), &on.game).unwrap();
    pump(400);
    let first = marks();
    panes.update(&at(24.0), &on.game).unwrap();
    let mut all = vec![];
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(400) { pump(15); all.push(marks()); }
    println!("at first {first:.1?}, on the way {:.0?}", all.iter().map(|a| a[0]).collect::<Vec<_>>());
    assert!(all.iter().all(|a| (a[1] - first[1]).abs() < 1.0), "{first:?} {all:?}");
    assert!(all.iter().any(|a| (3.0..21.0).contains(&(first[0] - a[0]))), "it did not slide: {all:?}");
    assert!((first[0] - all.last().unwrap()[0] - 24.0).abs() < 1.0, "{all:?}");
}

/// What a walk costs: ten updates a second, each with another distance, direction and place on the map.
#[test]
fn what_it_costs() {
    let Some(on) = on("Buoy stage what it costs") else { return };
    let mut panes = Panes::new(on.sight.clone()).unwrap();
    panes.update(&scene(0.0, "0 米", 0.0), &on.game).unwrap();
    let cycles = || { let mut c = 0u64; unsafe { windows::Win32::System::WindowsProgramming::QueryProcessCycleTime(windows::Win32::System::Threading::GetCurrentProcess(), &mut c).unwrap(); } c };
    // How many cycles make a second of one core.
    let (a, t) = (cycles(), Instant::now());
    while t.elapsed() < Duration::from_millis(50) { std::hint::spin_loop(); }
    let second = (cycles() - a) as f64 / t.elapsed().as_secs_f64();
    let mut run = |name: &str, mut next: Box<dyn FnMut(u32) -> Scene>| {
        let (from, t, mut most) = (cycles(), Instant::now(), 0f64);
        let mut ms = 0.0;
        for i in 0..20 {
            let s = next(i);
            let u = Instant::now();
            panes.update(&s, &on.game).unwrap();
            let took = u.elapsed().as_secs_f64() * 1000.0;
            (ms, most) = (ms + took, most.max(took));
            while t.elapsed() < Duration::from_millis(100 * (i as u64 + 1)) { std::thread::sleep(Duration::from_millis(5)); }
        }
        println!("{name}: {:.2} ms an update, {most:.2} at most; {:.2} % of a core", ms / 20.0, (cycles() - from) as f64 / second / t.elapsed().as_secs_f64() * 100.0);
    };
    run("nothing new", Box::new(|_| scene(0.0, "0 米", 0.0)));
    run("only the arrow", Box::new(|i| scene(0.0, "0 米", i as f32 * 5.0)));
    run("the arrow and the text", Box::new(|i| scene(0.0, &format!("{i} 米"), i as f32 * 5.0)));
    run("the map too", Box::new(|i| scene(i as f64, &format!("{i} 米"), i as f32 * 5.0)));
}

/// Everything together: a plugin's panel comes, changes and goes with the game's window, all by itself.
#[test]
fn the_whole_program() {
    use buoy::{files::Net, host::Host, hub::Options, live::show, words::For};
    struct None_;
    impl Net for None_ { fn get(&self, _: &str, _: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { Err("no network here".into()) } }
    /// The screen, with the game in front only while the test says so.
    struct Switch { screen: Screen, front: Arc<std::sync::atomic::AtomicBool> }
    impl Source for Switch {
        fn game(&mut self, now: u64) -> (Game, (u32, u32)) { self.screen.always = self.front.load(std::sync::atomic::Ordering::Relaxed); self.screen.game(now) }
        fn take(&mut self, now: u64, parts: &[Rect]) -> Option<Vec<Picture>> { self.screen.take(now, parts) }
    }
    let Some(on) = on("Buoy stage whole program") else { return };
    let folder = std::env::temp_dir().join(format!("buoy-live-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let options = Options { who: For::Developer, state: folder.join("state"), every_ms: 50, agreed: Default::default(), ours: true, chosen: Default::default(), game: None, phone: false };
    let front = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut host = Host::new(options, Box::new(Switch { screen: on.screen(on.sight.clone()), front: front.clone() }), Box::new(None_), None).unwrap();
    let v = buoy::contract::version();
    host.puppet(&format!("id = \"p\"\nname = \"p\"\nversion = \"0\"\ninterface = \"{}.{}\"", v.0, v.1), &folder).unwrap();
    host.show(on.sight.clone(), show::Options { keys: false });
    let run = |host: &mut Host, ms: u64| { let t = Instant::now(); host.run(|_| t.elapsed() >= Duration::from_millis(ms)); };
    let panel = |text: &str| Arc::new(Panel { id: "a".into(), at: Area { origin: Corner::Middle, x: -0.3, y: -0.1, w: 0.6, h: 0.2 }, movable: false, pieces: vec![Piece::Text(text.into(), "title")] });
    let wide = |of: &On| { let p = of.photo(); let (g, w) = (ground(), SIZE.0 as usize); let x: Vec<usize> = (0..w).filter(|x| (200..340).any(|y| { let i = (y * w + x) * 4; (0..3).any(|c| p.px[i + c].abs_diff(g.px[i + c]) > 10) })).collect(); x.last().map_or(0, |l| l - x[0] + 1) };
    host.hub().show("p", panel("短"));
    run(&mut host, 600);
    let short = wide(&on);
    host.hub().show("p", panel("这一行要长得多"));
    run(&mut host, 300);
    let long = wide(&on);
    assert!(short > 20 && long > short * 2, "{short} {long}");
    // Something else comes in front of the game.
    front.store(false, std::sync::atomic::Ordering::Relaxed);
    run(&mut host, 600);
    assert_eq!(wide(&on), 0);
    front.store(true, std::sync::atomic::Ordering::Relaxed);
    run(&mut host, 600);
    assert_eq!(wide(&on), long);
    println!("{}", host.summary());
    let t = Instant::now();
    drop(host);
    assert!(t.elapsed() < Duration::from_secs(1));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(wide(&on), 0);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A panel that is not with the game stays where he has put it on the screen when the game's window goes elsewhere. It takes the mouse only
/// while he arranges the panels, and where the mouse lets it go is told as the place that puts it there.
#[test]
fn not_with_the_game() {
    let Some(on) = on("Buoy stage apart") else { return };
    let mut panes = Panes::new(on.sight.clone()).unwrap();
    let mut scene = sample::scene(Default::default(), None);
    (scene.views, scene.marks) = (vec![], vec![]);
    scene.panels.retain(|p| p.1.id == "small");
    let p = scene.panels[0].1.clone();
    let hang = buoy::draw::layout::hang(&p, SIZE);
    // A little beside where the plugin wants it.
    let to = [on.game.x + hang.0 as i32 + 60, on.game.y + hang.1 as i32 - 40];
    scene.own.insert((String::new(), p.id.clone()), Own { screen: Some(to), ..Own::default() });
    let (_, at, pushed) = Painter::new().unwrap().alone(&scene, "", &p, SIZE).unwrap();
    let mid = POINT { x: to[0] - (hang.0 + pushed.0).round() as i32 + at.x + at.w as i32 / 2, y: to[1] - (hang.1 + pushed.1).round() as i32 + at.y + at.h as i32 / 2 };
    let ours = || { let (mut of, hit) = (0, unsafe { WindowFromPoint(mid) }); unsafe { GetWindowThreadProcessId(hit, Some(&mut of)); } (of == std::process::id()).then_some(hit) };
    let lies = |h: HWND| { let mut r = RECT::default(); unsafe { GetWindowRect(h, &mut r).unwrap(); } r };
    scene.arrange = true;
    panes.update(&scene, &on.game).unwrap();
    pump(300);
    let h = ours().expect("while he arranges them it takes the mouse where he has put it");
    let there = lies(h);
    // The game's window goes elsewhere.
    panes.update(&scene, &Rect { x: on.game.x + 50, y: on.game.y + 30, ..on.game }).unwrap();
    pump(100);
    assert_eq!(lies(h), there);
    // Taken and let go: it is told to lie as far from where it was as its window has gone with the mouse since.
    unsafe { for m in [WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_LBUTTONUP] { SendMessageW(h, m, None, None); } }
    let (gone, now) = (panes.moved(), lies(h));
    assert_eq!(gone, vec![(String::new(), p.id.clone(), [to[0] + now.left - there.left, to[1] + now.top - there.top])]);
    scene.own.insert((String::new(), p.id.clone()), Own { screen: Some(gone[0].2), ..Own::default() });
    scene.arrange = false;
    panes.update(&scene, &on.game).unwrap();
    pump(100);
    assert!(ours().is_none() || (now.left, now.top) != (there.left, there.top), "a click goes through it again");
    assert_eq!(lies(h), now);
    drop(on.stage);
}
