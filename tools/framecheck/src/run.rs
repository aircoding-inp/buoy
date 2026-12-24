//! The test itself: finds the game, alternates a few states while the player stands still, then records a walk if asked to.
use crate::{dupl::Dupl, etw::{self, Trace}, grab::*, overlay::Overlay, record, report::{self, Block, STATES}, win::*};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::{Common::*, *};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::Interface;

/// The start of every block that does not count (s).
const SETTLE: f64 = 1.0;
/// Which states alternate; their number is even, so that `order` works.
const SET: [&str; 6] = ["off", "read8", "slow1", "slow2", "calm15", "dupl8"];
/// What a state does: overlay on, times of captures of the small map a second and whether they are really made, how often the strip
/// is captured, how often the arrow turns and the marks move (0: both together, right after every n-th capture), and whether
/// desktop duplication captures the small map instead of GDI.
struct Plan { shown: bool, looks: f64, reads: bool, strip: f64, turn: f64, shift: f64, every: usize, dupl: bool }
enum Eye { Gdi(Grab), Dupl(Dupl) }
impl Eye { fn take(&mut self, x: i32, y: i32) -> windows_core::Result<&[u8]> { match self { Eye::Gdi(g) => g.take(x, y), Eye::Dupl(d) => d.take(x, y) } } }
fn plan(state: &str) -> Plan {
    let on = Plan { shown: true, looks: 8.0, reads: true, strip: 0.0, turn: 30.0, shift: 8.0, every: 1, dupl: false };
    match state {
        // keeps the times of the captures it leaves out, so that the two can be compared at the same moments
        "overlay" => Plan { reads: false, ..on },
        "read8" => on,
        "read30" => Plan { looks: 30.0, ..on },
        "wide" => Plan { strip: STRIP.1, ..on },
        "slow1" => Plan { looks: 1.0, turn: 8.0, ..on },
        "slow2" => Plan { looks: 2.0, turn: 8.0, ..on },
        "calm15" => Plan { looks: 15.0, turn: 0.0, shift: 0.0, every: 2, ..on },
        "dupl8" => Plan { turn: 0.0, shift: 0.0, dupl: true, ..on },
        _ => Plan { shown: false, looks: 0.0, reads: false, ..on },
    }
}
/// Does duplication work here? If not, its state would only spoil the test.
fn works(state: &str, game: HWND, client: RECT) -> bool {
    let m = minimap(client);
    if !plan(state).dupl { return true; }
    let Ok(mut d) = Dupl::new(game, m.right - m.left, m.bottom - m.top).inspect_err(|e| println!("{state}: {}", e.message())) else { return false };
    let end = qpc() + ticks(2.0);
    while qpc() < end {
        if d.take(m.left, m.top).is_ok_and(|px| px.chunks_exact(4).any(|c| c[0] | c[1] | c[2] != 0)) { return true; }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}
/// Half the time between two turns of an arrow that turns 30 times a second (s).
const HALF: f64 = 1.0 / 60.0;
/// The strip across the top in which a program would look for the signs of the open screen: share of the height, times a second.
const STRIP: (f64, f64) = (0.12, 4.0);
/// A block that fails this often in a row through no act of the player will not succeed.
const TRIES: usize = 20;
/// The last buffers are lost when the recording of events ends by itself; blocks this young may have holes (s).
const UNSAFE: f64 = 30.0;

/// `pid` and `screen` are asked once: after the game has gone, Windows no longer knows them. `hands`: keyboard and mouse matter.
struct Test { set: Vec<String>, hands: bool, game: HWND, pid: u32, client: RECT, screen: Screen, over: Overlay, alarm: Alarm, mock: bool, stolen: usize, core: f64, grabs: Vec<i64> }
/// What has been measured so far, and why some blocks had to be repeated.
#[derive(Default)]
struct Log { planned: usize, blocks: Vec<Block>, spoilt: Vec<&'static str>, stopped: Option<String>, lost: Option<u32> }

/// The player stands still in the game: nobody has touched anything for a while. Which keys are pressed cannot be asked:
/// Windows tells an ordinary program nothing about the keys that go to a game run as administrator.
#[derive(Default)]
struct Start { front: f64, still: f64 }
impl Start {
    const STILL: f64 = 5.0;
    fn step(&mut self, dt: f64, front: bool, untouched: f64) -> bool {
        self.front = if front { self.front + dt } else { 0.0 };
        self.still = self.front.min(untouched);
        self.still >= Self::STILL
    }
    fn hint(&self) -> String {
        if self.still < 1.0 { "走到人多的地方，站住 5 秒就开始".into() }
        else { format!("别动，也别碰鼠标　{:.0}", (Self::STILL - self.still).ceil()) }
    }
}

impl Test {
    fn front(&mut self) -> bool {
        let f = unsafe { GetForegroundWindow() };
        if self.over.owns(f) { self.stolen += 1; }
        self.mock || f == self.game
    }
    fn there(&self) -> bool { unsafe { IsWindow(Some(self.game)) }.as_bool() }
    /// Waits until the game is in front, and for the measurement until nobody touches anything. False: the game is gone.
    fn ready(&mut self, still: bool) -> Res<bool> {
        let (begin, mut away, mut other, mut asked) = (qpc(), None, None, false);
        loop {
            if !self.there() { return Ok(false); }
            let (now, front) = (client_of(self.game), self.front());
            let same = !still || now == Some(self.client);
            let calm = !self.hands || !still || untouched() > 1.0;
            if !(front && now.is_some() && same) { away = Some(qpc()); }
            if calm && away.is_none_or(|t| secs(qpc() - t) > 1.0) {
                if asked { self.over.show(false, false); }
                return Ok(true);
            }
            let ask = front && !calm && secs(qpc() - begin) > 3.0;
            if ask != asked {
                if ask { self.over.text("帧率测试", "放开键盘和鼠标就继续")?; }
                self.over.show(ask, false);
                asked = ask;
            }
            other = if now.is_some() && !same { other.or(Some(qpc())) } else { None };
            if other.is_some_and(|t| secs(qpc() - t) > 5.0) { return Err("游戏画面的大小或位置变了，请重新测".into()); }
            self.alarm.until(qpc() + ticks(0.05))?;
        }
    }
    fn wait_for_start(&mut self) -> Res<()> {
        let (mut s, mut shown, mut said) = (Start::default(), false, String::new());
        self.over.turn(90.0)?;
        loop {
            if !self.there() { return Err("游戏关掉了".into()); }
            let front = self.front();
            if s.step(0.05, front, untouched()) { break; }
            let hint = s.hint();
            if hint != said { self.over.text("帧率测试", &hint)?; said = hint; }
            if front != shown { self.over.show(front, false); shown = front; }
            self.alarm.until(qpc() + ticks(0.05))?;
        }
        self.over.show(false, false);
        Ok(())
    }
    /// One state for a while. The inner error says why the block does not count.
    fn block(&mut self, round: usize, state: &str, length: f64) -> Res<Result<Block, &'static str>> {
        let r = self.block_shown(round, state, length);
        self.over.show(false, false);
        r
    }
    fn block_shown(&mut self, round: usize, state: &str, length: f64) -> Res<Result<Block, &'static str>> {
        let p = plan(state);
        let (shown, hz) = (p.shown, p.looks);
        let (map, c) = (minimap(self.client), self.client);
        let (mw, mh) = (map.right - map.left, map.bottom - map.top);
        let mut grab = if !p.reads { None } else if p.dupl { Some(Eye::Dupl(Dupl::new(self.game, mw, mh)?)) } else { Some(Eye::Gdi(Grab::new(mw, mh)?)) };
        let mut strip = if p.strip > 0.0 { Some(Eye::Gdi(Grab::new(c.right - c.left, ((c.bottom - c.top) as f64 * STRIP.0) as i32)?)) } else { None };
        self.over.show(shown, shown);
        let begin = qpc();
        let (from, to) = (begin + ticks(SETTLE), begin + ticks(SETTLE + length));
        let on = |yes: bool, delay: f64| if yes { begin + ticks(delay) } else { i64::MAX };
        // the grabs fall half-way between two turns of an arrow that turns 30 times a second
        let (mut turn, mut shift, mut words, mut look, mut check) = (on(shown && p.turn > 0.0, 0.0), on(shown && p.shift > 0.0, 0.0), on(shown, 0.0), on(hz > 0.0, HALF), begin);
        let mut top = on(strip.is_some(), HALF + 0.5 / hz);
        let (mut took, mut times, mut cpu, mut dark, mut looked) = (vec![], vec![], None, true, 0);
        loop {
            let now = qpc();
            if now >= to { break; }
            if now >= from && cpu.is_none() { cpu = Some(own_cycles()); }
            // a late step is dropped, not made up for
            let after = |t: i64, period: f64| (t + ticks(period)).max(now);
            let t = secs(now - begin);
            if now >= check {
                check = after(check, 0.2);
                if client_of(self.game) != Some(self.client) || !self.front() { return Ok(Err("离开了游戏")); }
                if self.hands && untouched() < secs(now - begin) { return Ok(Err("碰了键盘或鼠标")); }
                if shown && !self.over.above(self.game) { return Ok(Err("叠加层被游戏盖住")); }
            }
            if now >= shift { shift = after(shift, 1.0 / p.shift); self.over.shift((t.sin() * 3.0) as f32, (t.cos() * 3.0) as f32)?; }
            if now >= turn { turn = after(turn, 1.0 / p.turn); self.over.turn((t * 40.0) as f32)?; }
            if now >= words { words = after(words, 1.0); self.over.text(&format!("示例目标　{} m", 120 - (t * 4.0) as i32 % 100), "示例提示：沿石阶上到二层平台")?; }
            for (due, g, x, y, hz) in [(&mut look, &mut grab, map.left, map.top, hz), (&mut top, &mut strip, c.left, c.top, p.strip)] {
                if now < *due { continue; }
                *due = after(*due, 1.0 / hz);
                let a = qpc();
                if let Some(g) = g {
                    let Ok(px) = g.take(x, y) else { return Ok(Err("截不到画面（锁屏或系统弹窗）")) };
                    dark &= px.chunks_exact(4).step_by(97).all(|p| p[0] | p[1] | p[2] == 0);
                    if a >= from { took.push(secs(qpc() - a) * 1e3); }
                }
                if a >= from { times.push(a); }
                looked += 1;
                if shown && p.turn == 0.0 && looked % p.every == 0 { self.over.shift((t.sin() * 3.0) as f32, (t.cos() * 3.0) as f32)?; self.over.turn((t * 40.0) as f32)?; }
            }
            self.alarm.until(turn.min(shift).min(words).min(look).min(top).min(check).min(to).min(if now < from { from } else { i64::MAX }))?;
        }
        let used = (own_cycles() - cpu.unwrap_or_else(own_cycles)) as f64 / self.core / length * 100.0;
        if p.dupl && dark { return Ok(Err("没拿到画面")); }
        if grab.is_some() && dark { return Err("截到的画面全黑：游戏可能是独占全屏，请改成无边框窗口".into()); }
        self.grabs.extend(times);
        took.sort_by(f64::total_cmp);
        Ok(Ok(Block { round, state: state.into(), from, to, cpu: used, grabs: took.len(), grab_mid: took.get(took.len() / 2).copied().unwrap_or(0.0), grab_max: took.last().copied().unwrap_or(0.0) }))
    }
    fn say(&self, title: &str, sub: &str, for_secs: f64) -> Res<()> {
        println!("{title}　{sub}");
        self.over.text(title, sub)?;
        self.over.turn(90.0)?;
        self.over.show(true, false);
        self.alarm.until(qpc() + ticks(for_secs))?;
        self.over.show(false, false);
        Ok(())
    }
    /// All blocks. The log is saved after each, so that nothing that happens later can cost those already measured.
    fn measure(&mut self, dir: &Path, rounds: usize, length: f64, log: &mut Log) -> Res<()> {
        let mut round = 0;
        'round: while round < rounds {
            let first = log.blocks.len();
            for state in order(&self.set, round) {
                let mut failed = 0;
                loop {
                    if !self.ready(true)? { return Err("游戏关掉了".into()); }
                    let b = self.block(round, &state, length)?;
                    if !etw::alive() {
                        let safe = qpc() - ticks(UNSAFE);
                        log.blocks.retain(|b| b.to < safe);
                        return Err(format!("事件记录自己停了：写满了 {} GB、磁盘满了，或被别的程序停掉", etw::LARGEST_MB / 1024).into());
                    }
                    match b {
                        Ok(b) => { log.blocks.push(b); break; }
                        Err(why) => {
                            log.spoilt.push(why);
                            // the player may see something else now, and only the same view can be compared: the whole round again
                            if ["离开了游戏", "碰了键盘或鼠标"].contains(&why) { log.blocks.truncate(first); continue 'round; }
                            failed += 1;
                            if failed == TRIES { return Err(format!("{why}，同一段重测了 {TRIES} 次").into()); }
                        }
                    }
                }
                log.save(self, dir)?;
            }
            round += 1;
            println!("{round}/{rounds}");
        }
        Ok(())
    }
    fn all(&mut self, dir: &Path, rounds: usize, length: f64, record_for: f64, log: &mut Log) -> Res<()> {
        let mut measured = Ok(());
        if rounds > 0 {
            if self.hands { self.wait_for_start()?; }
            let trace = Trace::start(&dir.join("trace.etl"))?;
            let minutes = log.planned as f64 * (length + SETTLE) / 60.0;
            self.say(&format!("帧率测试　约 {minutes:.0} 分钟"), "站着别动，也别碰鼠标。叠加层会时有时无", 6.0)?;
            measured = self.measure(dir, rounds, length, log);
            log.lost = trace.end();
            log.stopped = measured.as_ref().err().map(|e| e.to_string());
            log.save(self, dir)?;
        }
        // the recording does not need the frame rates; it is made even if they could not be finished
        if record_for > 0.0 && self.ready(false)? {
            if let Err(e) = &measured { self.say("帧率没测完", &e.to_string(), 6.0)?; }
            self.say(&format!("录像　{:.0} 分钟", record_for / 60.0), "可以走了：打开一次大地图，再进一处下水道", 8.0)?;
            let k = record::run(&dir.join("recording"), self.game, record_for, self.mock)?;
            println!("录像：小地图 {} 张，全屏 {} 张，写不及丢了 {} 张，没截到 {} 张，{:.0} MB", k.maps, k.wholes, k.skipped, k.failed, k.mb);
        }
        if measured.is_ok() && self.there() { self.say("测完了", "可以继续玩，也可以关掉游戏", 6.0)?; }
        measured
    }
}

impl Log {
    fn save(&self, t: &Test, dir: &Path) -> Res<()> {
        let (c, s) = (t.client, &t.screen);
        let mut why: Vec<(&str, usize)> = vec![];
        for w in &self.spoilt { match why.iter_mut().find(|x| x.0 == *w) { Some(x) => x.1 += 1, None => why.push((w, 1)) } }
        let mut i = format!("- 时间：{}\n- 游戏画面：{}×{}，屏幕 {}×{}，{} Hz，HDR {}\n- 量完：{}/{} 段", dir.file_name().unwrap_or_default().to_string_lossy(), c.right - c.left, c.bottom - c.top, s.rect.right - s.rect.left, s.rect.bottom - s.rect.top, s.hz,
            match hdr(c) { Some(true) => "开", Some(false) => "关", None => "不清楚" }, self.blocks.len(), self.planned);
        if let Some(e) = &self.stopped { i += &format!("，提前停下：{e}"); }
        if !why.is_empty() { i += &format!("\n- 重测过的：{}", why.iter().map(|w| format!("{} {} 次", w.0, w.1)).collect::<Vec<_>>().join("，")); }
        if t.stolen > 0 { i += &format!("\n- 叠加层抢过焦点：{} 次", t.stolen); }
        if let Some(n) = self.lost.filter(|n| *n > 0) { i += &format!("\n- 丢了 {n} 条系统事件，个别帧可能不准"); }
        i += &format!("\n- 游戏的进程号：{}\n- 计时频率：{}\n", t.pid, qpf());
        std::fs::write(dir.join("info.txt"), i)?;
        std::fs::write(dir.join("blocks.csv"), format!("{}\n{}\n", Block::HEAD, self.blocks.iter().map(|b| b.line()).collect::<Vec<_>>().join("\n")))?;
        std::fs::write(dir.join("grabs.csv"), t.grabs.iter().map(|g| format!("{g}\n")).collect::<String>())?;
        Ok(())
    }
}

/// The states in a new order each round. In as many rounds as there are states each stands once at every place and once right
/// after every other (a Williams square), so neither the place nor what a state leaves behind favours one of them.
fn order(set: &[String], round: usize) -> Vec<String> { let n = set.len(); (0..n).map(|k| set[(if k % 2 == 1 { k.div_ceil(2) } else { (n - k / 2) % n } + round) % n].clone()).collect() }
fn hdr(c: RECT) -> Option<bool> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        for i in 0.. {
            let a = f.EnumAdapters1(i).ok()?;
            for j in 0.. {
                let Ok(o) = a.EnumOutputs(j) else { break };
                let d = o.cast::<IDXGIOutput6>().ok()?.GetDesc1().ok()?;
                let r = d.DesktopCoordinates;
                let (x, y) = ((c.left + c.right) / 2, (c.top + c.bottom) / 2);
                if x >= r.left && x < r.right && y >= r.top && y < r.bottom { return Some(d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020); }
            }
        }
        None
    }
}
/// The project's folder: the one above this program that has `local/tools`.
fn home() -> Res<PathBuf> {
    let me = std::env::current_exe()?;
    me.ancestors().find(|p| p.join("local/tools").is_dir()).map(|p| p.into()).ok_or("找不到项目文件夹里的 local/tools".into())
}
pub fn presentmon() -> Res<PathBuf> {
    std::fs::read_dir(home()?.join("local/tools"))?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("PresentMon"))).ok_or("local/tools 里没有 PresentMon".into())
}
/// Waits until the game is in front and nothing else reads the screen.
fn find_game(mock: bool) -> Res<HWND> {
    let game = all_windows().into_iter().find(|h| if mock { title_of(*h) == crate::mock::TITLE } else { is_game(&title_of(*h), &class_of(*h)) }).ok_or("先进游戏，能走路了再运行")?;
    let (alarm, mut told) = (Alarm::new()?, "");
    loop {
        if !unsafe { IsWindow(Some(game)) }.as_bool() { return Err("游戏关掉了".into()); }
        let front = client_of(game).is_some() && (mock || unsafe { GetForegroundWindow() } == game);
        let say = if !mock && running("寻迹图鉴") { "请先退出寻迹图鉴，它也在截图" } else if !front { "切回游戏就开始" } else { return Ok(game) };
        if say != told { println!("{say}"); told = say; }
        alarm.until(qpc() + ticks(0.5))?;
    }
}

pub fn main() -> Res<()> {
    let (rounds, length, record_for, mock) = (arg("rounds", 30usize), arg("secs", 3.0f64), arg("record", 0.0f64), flag("mock"));
    etw::stop(); // one left over from a run that was killed
    presentmon()?; // missing it should show now, not after nine minutes
    let game = find_game(mock)?;
    let client = client_of(game).ok_or("游戏窗口刚刚最小化或关掉了")?;
    let dir = home()?.join("local/framecheck").join(stamp());
    std::fs::create_dir_all(&dir)?;
    etw::stop_when_closed();
    keep_screen_on();
    let pid = pid_of(game);
    if pid == 0 { return Err("游戏关掉了".into()); }
    let mut set: Vec<String> = arg("states", SET.join(",")).split(',').map(|s| s.to_string()).collect();
    if set.len() % 2 == 1 || set.iter().any(|s| !STATES.iter().any(|k| k.0 == s)) { return Err(format!("--states 要偶数个，可用的有：{}", STATES.map(|s| s.0).join(" ")).into()); }
    let planned = rounds * set.len();
    // another "nothing on" in its place keeps the number even
    for s in &mut set { if !works(s, game, client) { println!("{s} 在这台电脑上用不了，换成 off2"); *s = "off2".into(); } }
    let mut t = Test { set, hands: !mock || flag("hands"), game, pid, client, screen: screen_of(game), over: Overlay::new(client, minimap(client))?, alarm: Alarm::new()?, mock, stolen: 0, core: cycles_per_second(), grabs: vec![] };
    let mut log = Log { planned, ..Default::default() };
    let r = t.all(&dir, rounds, length, record_for, &mut log);
    // the player sees the game, not the console
    if let Err(e) = &r { t.say("测试中断了", &e.to_string(), 10.0)?; }
    let told = if log.blocks.is_empty() { Ok(()) } else { report::write(&dir).map(|page| println!("\n{page}")) };
    println!("结果在 {}", dir.display());
    r.and(told)
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_place_and_no_neighbour_favours_a_state() {
        for n in [4, 6, 8, 10] {
        let set: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let all: Vec<Vec<String>> = (0..n).map(|r| super::order(&set, r)).collect();
        for a in &set {
            for p in 0..n { assert_eq!(all.iter().filter(|o| o[p] == *a).count(), 1); }
            for b in &set { if a != b { assert_eq!(all.iter().filter(|o| o.windows(2).any(|w| w[0] == *a && w[1] == *b)).count(), 1); } }
        }
        }
    }
    #[test]
    fn starts_after_five_quiet_seconds_in_the_game() {
        let mut s = super::Start::default();
        let quiet = |s: &mut super::Start, n: usize| (1..=n).find(|i| s.step(0.05, true, *i as f64 * 0.05));
        // untouched for long, but only just back in the game
        assert!(!s.step(0.05, false, 60.0));
        assert!(!s.step(0.05, true, 60.0));
        // walking with a short stop, then standing
        for _ in 0..200 { assert!(!s.step(0.05, true, 0.0)); }
        assert!(s.hint().contains("站住 5 秒"));
        assert_eq!(quiet(&mut s, 60), None);
        assert!(s.hint().contains("别动"));
        for _ in 0..200 { assert!(!s.step(0.05, true, 0.0)); }
        assert_eq!(quiet(&mut s, 200), Some(100));
        // away from the game nothing starts
        assert!(!s.step(0.05, false, 60.0));
    }
}
