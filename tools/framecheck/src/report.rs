//! Turns PresentMon's frames and the log of blocks into one page that says pass, fail or unclear.
use crate::win::Res;
use std::path::Path;

/// All states; `run::SET` says which of them alternate. `off` comes twice: what differs between the two is chance.
pub const STATES: [(&str, &str); 10] = [("off", "什么都不开"), ("off2", "什么都不开（对照）"), ("overlay", "只开叠加层"), ("read8", "叠加层 + 每秒截 8 次"), ("read30", "叠加层 + 每秒截 30 次"), ("wide", "叠加层 + 每秒截 8 次 + 顶部长条 4 次"),
    ("slow1", "每秒截 1 次"), ("slow2", "每秒截 2 次"), ("calm15", "每秒截 15 次，叠加层隔一次动一下"), ("dupl8", "桌面复制，每秒 8 次，叠加层跟着动")];
/// The first three were fixed before the first run in the game, the fourth before the second run: the first had shown that
/// captures make single pictures late, and that a slowest 1 % need not see it.
const FPS_LOSS: f64 = 2.0; // percent
const SLOW_MORE: f64 = 10.0; // percent
const HITCH_MORE: f64 = 3.0; // per minute
const LATE_MORE: f64 = 20.0; // per minute
/// The graphics card has nothing left when it is busy for more than this share of the time.
const FULL: f64 = 0.93;
/// What sets the pace may change in the middle of a block; blocks this far below the fullest are left out.
const MIXED: f64 = 0.02;
/// A block whose frames begin later or end earlier than this (s) was not recorded whole.
const EDGE: f64 = 0.15;

#[derive(Clone, Debug)]
pub struct Block { pub round: usize, pub state: String, pub from: i64, pub to: i64, pub cpu: f64, pub grabs: usize, pub grab_mid: f64, pub grab_max: f64 }
impl Block {
    pub const HEAD: &'static str = "round,state,from,to,cpu_percent,grabs,grab_ms_median,grab_ms_max";
    pub fn line(&self) -> String { format!("{},{},{},{},{:.3},{},{:.2},{:.2}", self.round, self.state, self.from, self.to, self.cpu, self.grabs, self.grab_mid, self.grab_max) }
    fn read(l: &str) -> Option<Block> {
        let c: Vec<&str> = l.split(',').collect();
        Some(Block { round: c.first()?.parse().ok()?, state: c.get(1)?.to_string(), from: c.get(2)?.parse().ok()?, to: c.get(3)?.parse().ok()?, cpu: c.get(4)?.parse().ok()?, grabs: c.get(5)?.parse().ok()?, grab_mid: c.get(6)?.parse().ok()?, grab_max: c.get(7)?.parse().ok()? })
    }
}
/// One Present: when it was called, how long after that its picture appeared (ms), how long the picture before it had stood (ms).
/// The last two are missing for a frame that was never shown.
#[derive(Clone, Copy)]
pub struct Frame { pub chain: u64, pub at: i64, pub until_shown: Option<f64>, pub gap: Option<f64>, pub composed: bool, pub gpu: Option<f64> }

fn frames(csv: &str, pid: u32) -> Res<Vec<Frame>> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines();
    let head: Vec<&str> = lines.next().ok_or("PresentMon 没有输出")?.split(',').collect();
    let col = |n: &str| head.iter().position(|h| *h == n).ok_or(format!("PresentMon 的输出里没有 {n} 这一列"));
    let (own, pid) = (col("ProcessID")?, pid.to_string());
    let (chain, mode, at, until, gap, gpu) = (col("SwapChainAddress")?, col("PresentMode")?, col("TimeInQPC")?, col("MsUntilDisplayed")?, col("MsBetweenDisplayChange")?, col("MsGPUBusy")?);
    let mut all: Vec<Frame> = lines.map(|l| l.split(',').collect::<Vec<_>>()).filter(|c| c.len() == head.len() && c[own] == pid).filter_map(|r| Some(Frame {
        chain: u64::from_str_radix(r[chain].trim_start_matches("0x"), 16).ok()?,
        at: r[at].parse().ok()?, until_shown: r[until].parse().ok(), gap: r[gap].parse().ok().filter(|g| *g > 0.0), composed: r[mode].starts_with("Composed"), gpu: r[gpu].parse().ok(),
    })).collect();
    if all.is_empty() { return Err("游戏的画面一帧都没有记到".into()); }
    all.sort_by_key(|f| f.at);
    Ok(all)
}

/// What one block was like: drawn and shown frames per second, slowest 1 % (ms), hitches per minute, latency (ms), composed (%), GPU busy per frame (ms),
/// late pictures per minute, share of the time in which the GPU was busy.
type Marks = [f64; 9];
fn quantile(v: &mut [f64], q: f64) -> f64 { if v.is_empty() { return f64::NAN; } v.sort_by(f64::total_cmp); v[((v.len() as f64 * q) as usize).min(v.len() - 1)] }
/// The game's own frames in a block: those of the swap chain that presents most. None: part of the block is missing, because
/// the recording ended or the game replaced its swap chain.
fn inside(all: &[Frame], b: &Block, qpf: f64) -> Option<Vec<Frame>> {
    let part = &all[all.partition_point(|f| f.at < b.from)..all.partition_point(|f| f.at < b.to)];
    let mut count = std::collections::HashMap::new();
    for f in part { *count.entry(f.chain).or_insert(0usize) += 1; }
    let main = count.into_iter().max_by_key(|c| c.1)?.0;
    let f: Vec<Frame> = part.iter().filter(|f| f.chain == main).copied().collect();
    let edge = (EDGE * qpf) as i64;
    (f.len() >= 30 && f[0].at < b.from + edge && f[f.len() - 1].at > b.to - edge).then_some(f)
}
fn marks(all: &[Frame], b: &Block, qpf: f64) -> Option<Marks> {
    let f = inside(all, b, qpf)?;
    let gaps: Vec<f64> = f.iter().filter_map(|f| f.gap).collect();
    if gaps.len() < 30 { return None; }
    let secs = (b.to - b.from) as f64 / qpf;
    let near: Vec<f64> = (0..gaps.len()).map(|i| quantile(&mut gaps[i.saturating_sub(20)..(i + 21).min(gaps.len())].to_vec(), 0.5)).collect();
    let a_minute = |odd: &dyn Fn(f64, f64) -> bool| gaps.iter().zip(&near).filter(|(g, n)| odd(**g, **n)).count() as f64 / secs * 60.0;
    // a hitch: a picture that stands 2.5 times as long as usual around it, and at least 8 ms longer
    let hitches = a_minute(&|g, n| g > n * 2.5 && g > n + 8.0);
    // a late one misses a refresh or so; one a second is too rare for the slowest 1 % at 144 pictures a second
    let late = a_minute(&|g, n| g > n * 1.6);
    let gpu: Vec<f64> = f.iter().filter_map(|f| f.gpu).collect();
    let full = gpu.iter().sum::<f64>() / 1e3 / secs;
    let mid = |v: Vec<f64>| quantile(&mut { v }, 0.5);
    Some([f.len() as f64 / secs, gaps.len() as f64 / secs, quantile(&mut gaps.clone(), 0.99), hitches, mid(f.iter().filter_map(|f| f.until_shown).collect()), f.iter().filter(|f| f.composed).count() as f64 / f.len() as f64 * 100.0, mid(gpu), late, full])
}

type Span = (f64, f64, f64);
/// Student's t for a 95 % interval.
fn student(free: usize) -> f64 {
    const T: [f64; 15] = [12.71, 4.30, 3.18, 2.78, 2.57, 2.45, 2.36, 2.31, 2.26, 2.23, 2.20, 2.18, 2.16, 2.14, 2.13];
    let n = free as f64;
    if free == 0 { f64::INFINITY } else { T.get(free - 1).copied().unwrap_or(1.96 + 2.4 / n + 2.5 / n.powi(2)) }
}
fn mean(v: &[f64]) -> f64 { v.iter().sum::<f64>() / v.len() as f64 }
/// How uncertain a mean is, squared.
fn doubt(v: &[f64]) -> f64 { let m = mean(v); v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0) / v.len() as f64 }
/// Mean and the 95 % interval around it.
fn interval(v: &[f64]) -> Span {
    let m = mean(v);
    if v.len() < 2 { return (m, f64::NEG_INFINITY, f64::INFINITY); }
    let half = student(v.len() - 1) * doubt(v).sqrt();
    (m, m - half, m + half)
}
/// How much more the first are than the second, not paired. The smaller group sets the degrees of freedom.
fn apart(a: &[f64], b: &[f64]) -> Span {
    let (d, half) = (mean(a) - mean(b), student(a.len().min(b.len()) - 1) * (doubt(a) + doubt(b)).sqrt());
    (d, d - half, d + half)
}
/// `worse` grows when things get worse.
fn verdict(worse: Span, limit: f64) -> &'static str { if worse.2 <= limit { "过" } else if worse.1 > limit { "不过" } else { "看不清" } }

/// One state against "nothing on" in the same rounds: loss of drawn and of shown frames (%), slowest 1 % longer by (%), more hitches and more late pictures a minute, latency (ms).
pub struct Against { pub state: &'static str, pub drawn: Span, pub shown: Span, pub slow: Span, pub hitch: Span, pub late: Span, pub wait: Span }
/// Is the graphics card full from the first frame of a block to the last?
fn full(got: &[(&Block, Marks)]) -> impl Fn(&Marks) -> bool {
    let least = (quantile(&mut got.iter().map(|g| g.1[8]).collect::<Vec<_>>(), 0.9) - MIXED).max(FULL);
    move |m| m[8] > least
}
pub fn compare(got: &[(&Block, Marks)]) -> Vec<Against> {
    let full = full(got);
    let one = |s: &str, round: usize| got.iter().find(|g| g.0.state == s && g.0.round == round).map(|g| g.1);
    STATES[1..].iter().filter_map(|(s, _)| {
        // the two "off" of a round together; the control row can only use the first
        let pairs: Vec<(Vec<Marks>, Marks)> = got.iter().filter(|g| g.0.state == *s).filter_map(|g| {
            let base: Vec<Marks> = if *s == "off2" { one("off", g.0.round).into_iter().collect() } else { ["off", "off2"].iter().filter_map(|o| one(o, g.0.round)).collect() };
            (!base.is_empty()).then_some((base, g.1))
        }).collect();
        if pairs.is_empty() { return None; }
        let by = |i: usize, f: &dyn Fn(f64) -> f64| interval(&pairs.iter().map(|(a, b)| f(b[i]) - a.iter().map(|a| f(a[i])).sum::<f64>() / a.len() as f64).collect::<Vec<_>>());
        // ratios are averaged as logarithms, so that twice as long and half as long cancel out
        // The game swings between two rates for half a minute at a time, as crowds come and go and the processor or the graphics card
        // sets the pace. Within one round that hides a few percent. Where the graphics card is full the rate is steady, so only
        // these blocks count, wherever they lie, if there are enough.
        let of = |ok: &dyn Fn(&str) -> bool, i: usize| got.iter().filter(|g| ok(&g.0.state) && full(&g.1)).map(|g| g.1[i].ln()).collect::<Vec<_>>();
        let loss = |i: usize| {
            let (a, b) = (of(&|x| x == *s, i), of(&|x| x == "off" || (x == "off2" && *s != "off2"), i));
            let d = if a.len().min(b.len()) >= 6 { apart(&a, &b) } else { by(i, &f64::ln) }; ((1.0 - d.0.exp()) * 100.0, (1.0 - d.2.exp()) * 100.0, (1.0 - d.1.exp()) * 100.0) };
        let d = by(2, &f64::ln);
        let slow = ((d.0.exp() - 1.0) * 100.0, (d.1.exp() - 1.0) * 100.0, (d.2.exp() - 1.0) * 100.0);
        Some(Against { state: s, drawn: loss(0), shown: loss(1), slow, hitch: by(3, &|v| v), late: by(7, &|v| v), wait: by(4, &|v| v) })
    }).collect()
}
/// Vertical sync or a frame limit hides what things cost: the same rate in every block, although the graphics card has time left.
fn locked(got: &[(&Block, Marks)]) -> Option<f64> {
    let off: Vec<Marks> = got.iter().filter(|g| g.0.state.starts_with("off")).map(|g| g.1).collect();
    if off.len() < 4 { return None; }
    let mut v: Vec<f64> = off.iter().map(|m| m[0]).collect();
    // GPU time as a share of the frame; unknown counts as time left
    let full = quantile(&mut off.iter().map(|m| m[8]).collect::<Vec<_>>(), 0.5) > FULL;
    let (a, m, b) = (quantile(&mut v, 0.1), quantile(&mut v, 0.5), quantile(&mut v, 0.9));
    ((b - a) / m < 0.006 && !full).then_some(m)
}
pub fn page(csv: &str, pid: u32, blocks: &str, info: &str, qpf: f64) -> Res<String> {
    let all = frames(csv, pid)?;
    let blocks: Vec<Block> = blocks.lines().skip(1).filter_map(Block::read).collect();
    let got: Vec<(&Block, Marks)> = blocks.iter().filter_map(|b| marks(&all, b, qpf).map(|m| (b, m))).collect();
    let of = |s: &str| got.iter().filter(|g| g.0.state == s).collect::<Vec<_>>();
    let rows = compare(&got);
    if rows.is_empty() { return Err("没有一段能用的数据".into()); }
    let name = |s: &str| STATES.iter().find(|n| n.0 == s).map_or("", |n| n.1);
    let mut t = String::from("# 帧率测试\n\n");
    if let Some(n) = locked(&got) { t += &format!("**帧率一直停在 {n:.0}，显卡还有空闲，像是被垂直同步或帧数上限锁住了，下面的“帧数”看不出代价。关掉它们再测一次。**\n\n"); }
    t += &format!("和同一轮里“什么都不开”比，括号里是 95% 区间。过关线在测试前定好：帧数少不超过 {FPS_LOSS:.0}%，最慢 1% 帧长不超过 {SLOW_MORE:.0}%，卡顿每分钟多不超过 {HITCH_MORE:.0} 次，慢一拍的画面每分钟多不超过 {LATE_MORE:.0} 次。\n\n| | 画出的帧数 | 显示的帧数 | 最慢 1% 帧 | 卡顿（每分钟） | 慢一拍的画面（每分钟） | 延迟 |\n|---|---|---|---|---|---|---|\n");
    for a in &rows {
        let less = |s: Span| format!("{}：{:+.1}%（{:+.1}～{:+.1}）", verdict(s, FPS_LOSS), -s.0, -s.2, -s.1);
        t += &format!("| {} | {} | {} | {}：{:+.1}%（{:+.1}～{:+.1}） | {}：{:+.1}（{:+.1}～{:+.1}） | {}：{:+.1}（{:+.1}～{:+.1}） | {:+.1} 毫秒（{:+.1}～{:+.1}） |\n", name(a.state), less(a.drawn), less(a.shown),
            verdict(a.slow, SLOW_MORE), a.slow.0, a.slow.1, a.slow.2, verdict(a.hitch, HITCH_MORE), a.hitch.0, a.hitch.1, a.hitch.2, verdict(a.late, LATE_MORE), a.late.0, a.late.1, a.late.2, a.wait.0, a.wait.1, a.wait.2);
    }
    if !of("off2").is_empty() { t += "\n“对照”那行两边都没开，应该全过；没过说明画面本身变化太大，要重测。"; }
    let (whole, mut n) = (full(&got), 0);
    for g in &got { n += whole(&g.1) as usize; }
    t += &format!("\n“卡顿”指比前后长 2.5 倍以上，“慢一拍”指 1.6 倍以上。{} 段里有 {n} 段是显卡跑满的，帧数只比这些段；不够 6 段才用全部。\n", got.len());
    let mid = |s: &str, f: &dyn Fn(&(&Block, Marks)) -> f64| quantile(&mut of(s).iter().map(|g| f(g)).collect::<Vec<_>>(), 0.5);
    t += "\n| 中位数 | 画出／显示的帧数 | 最慢 1% 帧 | 卡顿 | 慢一拍 | 延迟 | 多经过一次合成的帧 | 每帧占用显卡 | 本程序 CPU（单核） | 截一次（最长） |\n|---|---|---|---|---|---|---|---|---|---|\n";
    for (s, name) in STATES {
        if of(s).is_empty() { continue; }
        let grab = if of(s)[0].0.grab_max > 0.0 { format!("{:.1}（{:.1}）毫秒", mid(s, &|g| g.0.grab_mid), of(s).iter().map(|g| g.0.grab_max).fold(0.0, f64::max)) } else { String::new() };
        t += &format!("| {name} | {:.1}／{:.1} | {:.1} 毫秒 | 每分钟 {:.1} 次 | 每分钟 {:.0} 次 | {:.1} 毫秒 | {:.0}% | {:.1} 毫秒 | {:.2}% | {grab} |\n", mid(s, &|g| g.1[0]), mid(s, &|g| g.1[1]), mid(s, &|g| g.1[2]), mean(&of(s).iter().map(|g| g.1[3]).collect::<Vec<_>>()), mean(&of(s).iter().map(|g| g.1[7]).collect::<Vec<_>>()), mid(s, &|g| g.1[4]), mid(s, &|g| g.1[5]), mid(s, &|g| g.1[6]), mid(s, &|g| g.0.cpu));
    }
    t += "\n";
    t += info;
    let lost = blocks.len() - got.len();
    if lost > 0 { t += &format!("- 帧没记全、没有算进去的：{lost} 段\n"); }
    Ok(t)
}
/// Reads the folder of a run; turns the recorded events into frames first, if that has not been done yet.
pub fn write(dir: &Path) -> Res<String> {
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).map_err(|e| format!("{n}: {e}"));
    let info = read("info.txt")?;
    let pid = |n: f64| if n > 0.0 { Ok(n as u32) } else { Err("info.txt 里没有游戏的进程号，分不出哪些帧是游戏的") };
    let number = |k: &str| info.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<f64>().ok()).ok_or(format!("info.txt 里没有“{k}”"));
    let (csv, trace) = (dir.join("frames.csv"), dir.join("trace.etl"));
    let pid = pid(number("- 游戏的进程号：")?)?;
    if !csv.exists() { crate::etw::frames(&crate::run::presentmon()?, &trace, pid, &csv)?; }
    let t = page(&read("frames.csv")?, pid, &read("blocks.csv")?, &info, number("- 计时频率：")?)?;
    std::fs::write(dir.join("report.md"), &t)?;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    const QPF: f64 = 10_000_000.0;
    const ROUNDS: usize = 24;
    struct Made { csv: String, blocks: String }
    /// Rounds of made-up frames; `f` says how long a frame lasts in a state (ms) and `gpu` what share of it the graphics card works.
    fn made(f: impl Fn(&str, usize, f64) -> f64) -> Made { made_with(f, |_| 0.98) }
    fn made_with(f: impl Fn(&str, usize, f64) -> f64, gpu: impl Fn(usize) -> f64) -> Made {
        let mut m = Made { csv: "\u{feff}Application,ProcessID,SwapChainAddress,PresentMode,TimeInQPC,MsBetweenDisplayChange,MsUntilDisplayed,MsGPUBusy\n".into(), blocks: format!("{}\n", Block::HEAD) };
        let (mut t, mut seed, mut n) = (0f64, 7u64, 0);
        for round in 0..ROUNDS {
            for (s, _) in &STATES[..6] {
                let from = t;
                while t < from + 3_000.0 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let late = if *s == "read30" { 14.0 } else { 27.0 };
                    let d = f(s, n, (seed >> 40) as f64 / (1u64 << 24) as f64);
                    t += d;
                    m.csv += &format!("g.exe,7,0x1,{},{},{d:.4},{late},{:.4}\n", if *s == "read30" { "Composed: Flip" } else { "Hardware: Independent Flip" }, (t * QPF / 1e3) as i64, d * gpu(n));
                    n += 1;
                    // the desktop presents more often than the game does
                    for _ in 0..2 { m.csv += &format!("dwm.exe,9,0x0,Composed: Flip,{},1.0,1.0,0.1\n", (t * QPF / 1e3) as i64); }
                    if n % 12 == 0 { m.csv += &format!("g.exe,7,0x2,Composed: Flip,{},NA,NA,NA\n", (t * QPF / 1e3) as i64); }
                }
                m.blocks += &Block { round, state: s.to_string(), from: (from * QPF / 1e3) as i64, to: (t * QPF / 1e3) as i64, cpu: 0.1, grabs: 0, grab_mid: 0.0, grab_max: 0.0 }.line();
                m.blocks += "\n";
            }
        }
        m
    }
    impl Made { fn page(&self) -> String { page(&self.csv, 7, &self.blocks, "", QPF).unwrap() } }
    fn calm(_: &str, _: usize, r: f64) -> f64 { 7.0 + r * 1.4 }
    fn row<'a>(p: &'a str, name: &str) -> &'a str { p.lines().find(|l| l.starts_with(&format!("| {name} |"))).unwrap() }
    #[test]
    fn nothing_wrong_passes() {
        let p = made(calm).page();
        for (_, n) in &STATES[1..6] { assert_eq!(row(&p, n).matches("过：").count(), 5, "{p}"); assert!(!row(&p, n).contains("不过")); }
        assert!(row(&p, STATES[4].1).contains("| -13.0 毫秒"), "{p}");
        assert!(!p.contains("锁住"), "{p}");
    }
    #[test]
    fn a_slower_state_fails_and_only_that_one() {
        let p = made(|s, n, r| calm(s, n, r) * if s == "read30" { 1.05 } else { 1.0 }).page();
        assert_eq!(row(&p, STATES[4].1).matches("不过：-").count(), 2, "{p}");
        for s in 1..4 { assert!(!row(&p, STATES[s].1).contains("不过"), "{p}"); }
    }
    #[test]
    fn hitches_are_found() {
        let p = made(|s, n, r| if s == "overlay" && n % 500 == 499 { 40.0 } else { calm(s, n, r) }).page();
        assert!(row(&p, STATES[2].1).split('|').nth(5).unwrap().contains("不过：+"), "{p}");
        assert!(!row(&p, STATES[1].1).contains("不过"), "{p}");
    }
    #[test]
    fn a_game_that_swings_between_two_rates_still_gets_an_answer() {
        // the processor sets the pace for 5000 frames, the graphics card for the next 5000, as in the first run
        let slow = |n: usize| n / 5000 % 2 == 0;
        let p = made_with(|s, n, r| if slow(n) { 9.5 + r * 4.0 } else { calm(s, n, r) * if s == "wide" { 1.04 } else { 1.0 } }, |n| if slow(n) { 0.7 } else { 0.98 }).page();
        for (s, name) in &STATES[1..5] { assert!(row(&p, name).split('|').nth(2).unwrap().contains(" 过："), "{s} {p}"); }
        assert!(row(&p, STATES[5].1).split('|').nth(2).unwrap().contains("不过：-"), "{p}");
    }
    #[test]
    fn a_locked_rate_is_named() {
        assert!(made_with(|_, _, _| 1000.0 / 141.0, |_| 0.7).page().contains("帧率一直停在 141"));
        // as steady, but the graphics card has nothing left: that is the game's own rate
        assert!(!made(|_, _, _| 1000.0 / 141.0).page().contains("锁住"));
    }
    #[test]
    fn broken_blocks_do_not_count() {
        let m = made(calm);
        // the game replaces its swap chain in the middle of a block, and the recording ends in the middle of the last
        let lines: Vec<&str> = m.csv.lines().collect();
        let cut = lines[..lines.len() - 600].iter().enumerate().map(|(i, l)| if i > 6_600 { l.replace(",0x1,", ",0x7,") } else { l.to_string() }).collect::<Vec<_>>().join("\n");
        let p = page(&cut, 7, &m.blocks, "", QPF).unwrap();
        assert!(p.contains("没有算进去的：2 段"), "{p}");
        assert!(!p.contains("不过"), "{p}");
    }
    #[test]
    fn one_late_picture_a_second_shows() {
        let p = made(|s, n, r| calm(s, n, r) + if s == "overlay" && n % 130 == 0 { 7.0 } else { 0.0 }).page();
        let late = |s: usize| row(&p, STATES[s].1).split('|').nth(6).unwrap().trim().to_string();
        assert!(late(2).starts_with("不过：+5") || late(2).starts_with("不过：+6"), "{p}");
        assert!(late(3).starts_with("过：+0.0"), "{p}");
    }
    #[test]
    fn an_unsteady_game_gives_no_answer() {
        assert_eq!(verdict(interval(&[-9.0, 12.0, 3.0, -7.0, 10.0, -4.0]), 2.0), "看不清");
        assert_eq!(verdict(interval(&[5.0]), 2.0), "看不清");
        let long: Vec<f64> = (0..26).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
        assert!((interval(&long).2 - 2.060 / 26f64.sqrt() * (26.0f64 / 25.0).sqrt()).abs() < 1e-3);
    }
}
