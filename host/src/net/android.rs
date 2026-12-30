//! With Android's own client: its certificates and the proxy the player has set.

use super::{ANSWER_MS, BEGIN, MOST, PART, SHORT, SILENT_MS, SLOW};
use crate::files::Net;
use crate::java::{Arg, Thing, side};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub struct Https;
impl Https { pub fn new() -> Result<Https, String> { Ok(Https) } }

impl Net for Https {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { ask(url, None, "", so_far) }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { ask(url, Some(body), "", &mut |_| ()) }
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { ask(url, body, "Buoy", &mut |_| ()) }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> {
        let begun = Instant::now();
        let to: Thing = side::<Option<Thing>>("give", &[Arg::S(&plain(url)?), Arg::S(ticket), Arg::I(zip.len() as i32), Arg::I(SILENT_MS), Arg::I(ANSWER_MS)])?.ok_or("no connection to the server")?;
        let (last, over) = (AtomicU64::new(0), AtomicBool::new(false));
        std::thread::scope(|s| {
            // Java has no limit for how long handing over a part may take: a connection that is gone would hold it for minutes.
            s.spawn(|| while !over.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
                let still = begun.elapsed().as_millis() as u64 - last.load(Relaxed).min(begun.elapsed().as_millis() as u64);
                if still > ANSWER_MS as u64 + 5000 { let _ = side::<()>("leave", &[Arg::O(Some(&to))]); return; }
            });
            let done = (|| {
                let mut gone = 0;
                for part in zip.chunks(PART) {
                    side::<()>("put", &[Arg::O(Some(&to)), Arg::B(part)])?;
                    gone += part.len();
                    last.store(begun.elapsed().as_millis() as u64, Relaxed);
                    so_far(gone as u64);
                    if begun.elapsed() > BEGIN && (gone as f64) < SLOW as f64 * begun.elapsed().as_secs_f64() { return Err("the server is too slow".into()); }
                }
                let status = side::<i32>("answer", &[Arg::O(Some(&to))])? as u16;
                let mut all = vec![];
                while all.len() < SHORT { let part: Vec<u8> = side("more", &[Arg::O(Some(&to))])?; if part.is_empty() { break; } all.extend(part); }
                Ok((status, all))
            })();
            over.store(true, Relaxed);
            let _ = side::<()>("leave", &[Arg::O(Some(&to))]);
            done
        })
    }
}

fn plain(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") { return Err("only https:// is fetched".into()); }
    Ok(url.bytes().map(|b| if b.is_ascii_graphic() && b != b'#' { (b as char).to_string() } else { format!("%{b:02X}") }).collect())
}

/// `body`: what is sent with a POST, which may be nothing. The player agreed to this server and no other: Java follows no redirect, and sends no cookies, and `name` only to a server that asks for one.
fn ask(url: &str, body: Option<&str>, name: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
    let plain = plain(url)?;
    let begun = Instant::now();
    let to: Thing = side::<Option<Thing>>("ask", &[Arg::S(&plain), Arg::Z(body.is_some()), Arg::S(body.unwrap_or("")), Arg::S(name), Arg::I(SILENT_MS)])?.ok_or("no connection to the server")?;
    let done = (|| {
        let long = side::<String>("long_", &[Arg::O(Some(&to))])?.parse::<u64>().ok();
        let large = || format!("larger than {} MB", MOST >> 20);
        if long.is_some_and(|l| l > MOST) { return Err(large()); }
        let mut all = Vec::with_capacity(long.unwrap_or(0) as usize);
        loop {
            let part: Vec<u8> = side("more", &[Arg::O(Some(&to))])?;
            if part.is_empty() { break; }
            all.extend_from_slice(&part);
            if all.len() as u64 > MOST { return Err(large()); }
            so_far(all.len() as u64);
            if begun.elapsed() > BEGIN && (all.len() as f64) < SLOW as f64 * begun.elapsed().as_secs_f64() { return Err("the server is too slow".into()); }
        }
        if long.is_some_and(|l| l != all.len() as u64) { return Err("the connection broke off".into()); }
        if all.is_empty() { return Err("the file is empty".into()); }
        Ok(all)
    })();
    let _ = side::<()>("leave", &[Arg::O(Some(&to))]);
    done
}
