//! Fetches over HTTPS with what Windows brings along: its certificates and the proxy the player has set.

use crate::files::Net;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

/// More belongs to no plugin, and it has to fit into the memory.
const MOST: u64 = 64 << 20;
/// A server that sends less than this in a second is given up, after it had some time to begin.
const SLOW: u64 = 8 << 10;
const BEGIN: Duration = Duration::from_secs(20);
const SILENT_MS: i32 = 15_000;

pub struct Https { session: Handle, tls: bool, most: u64, begin: Duration }

struct Handle(*mut c_void);
// SAFETY: WinHTTP's handles belong to no thread.
unsafe impl Send for Handle {}
// SAFETY: several threads may use one session at the same time; it is closed when none has it any more.
unsafe impl Sync for Handle {}
impl Handle {
    fn new(h: *mut c_void) -> Result<Handle, String> { if h.is_null() { Err(why(windows::core::Error::from_thread())) } else { Ok(Handle(h)) } }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is this one's own, and closed once.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn why(e: windows::core::Error) -> String {
    match e.code().0 as u32 & 0xffff {
        12002 => "the server does not answer".into(),
        12007 => "no such server, or no network".into(),
        12029 => "no connection to the server".into(),
        12030 | 12152 => "the connection broke off".into(),
        12175 => "the server's certificate is not trusted".into(),
        c => format!("Windows error {c}"),
    }
}

/// Server, port, and the rest as it is sent.
fn split(url: &str, tls: bool) -> Result<(&str, u16, String), String> {
    let rest = url.strip_prefix(if tls { "https://" } else { "http://" }).ok_or("only https:// is fetched")?;
    let (server, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (name, port) = match server.split_once(':') { Some((n, p)) => (n, p.parse().map_err(|_| "a port that is none")?), None => (server, 443) };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { return Err(format!("\"{name}\" is no name of a server")); }
    let path = path.bytes().map(|b| if b.is_ascii_graphic() && b != b'#' { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    Ok((name, port, if path.is_empty() { "/".into() } else { path }))
}

impl Https {
    pub fn new() -> Result<Https, String> { Https::with(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, true, MOST, BEGIN) }
    fn with(proxy: WINHTTP_ACCESS_TYPE, tls: bool, most: u64, begin: Duration) -> Result<Https, String> {
        // SAFETY: no pointer outlives the call.
        unsafe {
            // Without a name: whom it serves is nobody's business.
            let session = Handle::new(WinHttpOpen(PCWSTR::null(), proxy, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(session.0, SILENT_MS, SILENT_MS, SILENT_MS, SILENT_MS).map_err(why)?;
            Ok(Https { session, tls, most, begin })
        }
    }
}

impl Net for Https {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.ask(w!("GET"), url, "", so_far) }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.ask(w!("POST"), url, body, &mut |_| ()) }
}

impl Https {
    fn ask(&self, how: PCWSTR, url: &str, body: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        let begun = Instant::now();
        let (server, port, path) = split(url, self.tls)?;
        // SAFETY: every pointer is to something that lives through its call, and lengths are those of the buffers.
        unsafe {
            let to = Handle::new(WinHttpConnect(self.session.0, &HSTRING::from(server), port, 0))?;
            let secure = if self.tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let r = Handle::new(WinHttpOpenRequest(to.0, how, &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), secure | WINHTTP_FLAG_ESCAPE_DISABLE))?;
            // The player agreed to this server and no other, and it learns nothing but the name of the file and what the plugin's list says.
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&(WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes())).map_err(why)?;
            let kind: Vec<u16> = "Content-Type: application/json".encode_utf16().collect();
            let (head, data) = if body.is_empty() { (None, None) } else { (Some(&kind[..]), Some(body.as_ptr().cast())) };
            WinHttpSendRequest(r.0, head, data, body.len() as u32, body.len() as u32, 0).map_err(why)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(why)?;

            let status = header(&r, WINHTTP_QUERY_STATUS_CODE).unwrap_or_default();
            if status != "200" { return Err(format!("the server answers {status}")); }
            // A page instead of the file is a message of somebody on the way.
            if header(&r, WINHTTP_QUERY_CONTENT_TYPE).is_some_and(|t| t.trim_start().to_ascii_lowercase().starts_with("text/html")) { return Err("the server answers with a web page".into()); }
            let long: Option<u64> = header(&r, WINHTTP_QUERY_CONTENT_LENGTH).and_then(|l| l.trim().parse().ok());
            let large = || format!("larger than {} MB", self.most >> 20);
            if long.is_some_and(|l| l > self.most) { return Err(large()); }

            let (mut all, mut part) = (Vec::with_capacity(long.unwrap_or(0) as usize), vec![0u8; 64 << 10]);
            loop {
                // Only what is there: a read waits until all it asks for has come, however long that takes.
                let (mut there, mut n) = (0, 0);
                WinHttpQueryDataAvailable(r.0, &mut there).map_err(why)?;
                if there == 0 { break; }
                WinHttpReadData(r.0, part.as_mut_ptr().cast(), there.min(part.len() as u32), &mut n).map_err(why)?;
                if n == 0 { break; }
                all.extend_from_slice(&part[..n as usize]);
                if all.len() as u64 > self.most { return Err(large()); }
                so_far(all.len() as u64);
                if begun.elapsed() > self.begin && (all.len() as f64) < SLOW as f64 * begun.elapsed().as_secs_f64() { return Err("the server is too slow".into()); }
            }
            if long.is_some_and(|l| l != all.len() as u64) { return Err("the connection broke off".into()); }
            if all.is_empty() { return Err("the file is empty".into()); }
            Ok(all)
        }
    }
}

/// None if it is not there, or longer than any that is of use here.
fn header(r: &Handle, which: u32) -> Option<String> {
    let mut b = [0u16; 256];
    let mut bytes = size_of_val(&b) as u32;
    // SAFETY: the length is that of the buffer.
    unsafe { WinHttpQueryHeaders(r.0, which, PCWSTR::null(), Some(b.as_mut_ptr().cast()), &mut bytes, std::ptr::null_mut()) }.ok()?;
    Some(String::from_utf16_lossy(&b[..bytes as usize / 2]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A server that gives this answer to one request, with a pause between the parts; it returns what it was asked.
    fn serve(parts: Vec<Vec<u8>>, pause: Duration) -> (String, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        (at, std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let (mut asked, mut b) = (vec![], [0; 4096]);
            // What is posted here ends with a brace.
            while !asked.ends_with(b"\r\n\r\n") && !asked.ends_with(b"}") || asked.starts_with(b"POST") && !asked.ends_with(b"}") {
                let n = s.read(&mut b).unwrap();
                asked.extend_from_slice(&b[..n]);
                if n == 0 || !asked.starts_with(b"GET") && !asked.starts_with(b"POST") { return String::new(); }
            }
            for p in parts { if s.write_all(&p).is_err() { break; } std::thread::sleep(pause); }
            String::from_utf8(asked).unwrap()
        }))
    }
    fn net(most: u64, begin: Duration) -> Https { Https::with(WINHTTP_ACCESS_TYPE_NO_PROXY, false, most, begin).unwrap() }
    fn answer(head: &str, body: &[u8]) -> Vec<Vec<u8>> { vec![[format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n").as_bytes(), body].concat()] }
    fn get(parts: Vec<Vec<u8>>) -> Result<Vec<u8>, String> { net(1 << 20, BEGIN).get(&(serve(parts, Duration::ZERO).0 + "/x"), &mut |_| ()) }

    #[test]
    fn a_file_comes_whole_and_the_server_learns_only_its_name() {
        let mut so_far = vec![];
        let body: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect();
        let (at, asked) = serve(answer("200 OK\r\nContent-Type: image/webp\r\nContent-Length: 300000", &body), Duration::ZERO);
        assert!(net(1 << 20, BEGIN).get(&format!("{at}/a%20b/照片.webp"), &mut |n| so_far.push(n)).unwrap() == body);
        assert!(so_far.is_sorted() && so_far.last() == Some(&300_000));
        let asked = asked.join().unwrap();
        assert!(asked.starts_with("GET /a%20b/%E7%85%A7%E7%89%87.webp HTTP/1.1\r\n"), "{asked}");
        for name in ["user-agent", "cookie", "referer", "authorization"] { assert!(!asked.to_ascii_lowercase().contains(name), "{asked}"); }
        assert_eq!(get(answer("200 OK\r\nTransfer-Encoding: chunked", b"3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n")).unwrap(), b"abcde");
    }

    #[test]
    fn a_question_goes_along_with_a_post() {
        let (at, asked) = serve(answer("200 OK\r\nContent-Length: 2", b"ok"), Duration::ZERO);
        assert_eq!(net(1 << 20, BEGIN).post(&(at + "/list"), r#"{"map":"岛"}"#).unwrap(), b"ok");
        let asked = asked.join().unwrap();
        assert!(asked.starts_with("POST /list HTTP/1.1\r\n") && asked.contains("Content-Type: application/json\r\n") && asked.contains("Content-Length: 13\r\n") && asked.ends_with("\r\n\r\n{\"map\":\"岛\"}"), "{asked}");
    }

    #[test]
    fn whatever_is_not_the_file_is_an_error() {
        let bad = |parts| get(parts).unwrap_err();
        assert!(bad(answer("404 Not Found\r\nContent-Length: 2", b"no")).contains("404"));
        assert!(bad(answer("302 Found\r\nLocation: http://127.0.0.1:1/other\r\nContent-Length: 0", b"")).contains("302"), "it goes nowhere else");
        assert!(bad(answer("200 OK\r\nContent-Type: Text/HTML; charset=utf-8\r\nContent-Length: 6", b"<html>")).contains("web page"));
        assert!(bad(answer("200 OK\r\nContent-Length: 0", b"")).contains("empty"));
        assert!(bad(answer("200 OK\r\nContent-Length: 10", b"half")).contains("broke off"));
        bad(answer("200 OK\r\nTransfer-Encoding: chunked", b"9\r\nabc"));
        assert!(bad(answer("200 OK\r\nContent-Length: 2000000", b"")).contains("larger"), "before it is read");
        assert!(bad(answer("200 OK", &vec![1; 1_100_000])).contains("larger"), "also if the server does not say so");
    }

    #[test]
    fn a_server_that_drips_is_given_up() {
        let mut parts = answer("200 OK", b"");
        parts.extend((0..100).map(|_| vec![1]));
        let (at, _) = serve(parts, Duration::from_millis(50));
        let begun = Instant::now();
        assert!(net(1 << 20, Duration::from_millis(400)).get(&(at + "/x"), &mut |_| ()).unwrap_err().contains("slow"));
        assert!(begun.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn only_https_and_only_servers() {
        let n = Https::new().unwrap();
        for u in ["http://example.org/a", "file:///C:/a", "example.org/a", "https:///a", "https://user@example.org/a", "https://example.org:x/a", "https://a b/c"] { assert!(n.get(u, &mut |_| ()).is_err(), "{u}"); }
        assert_eq!(split("https://example.org", true).unwrap(), ("example.org", 443, "/".into()));
        // A server without a certificate.
        let (at, _) = serve(answer("200 OK\r\nContent-Length: 1", b"x"), Duration::ZERO);
        assert!(n.get(&(at.replace("http:", "https:") + "/x"), &mut |_| ()).is_err());
    }
}
