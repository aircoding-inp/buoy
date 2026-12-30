//! With WinHTTP: Windows' certificates and the proxy the player has set.

use super::{ANSWER_MS, BEGIN, MOST, PART, SHORT, SILENT_MS, SLOW};
use crate::files::Net;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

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
    if !tls && name != "127.0.0.1" { return Err("without a certificate only to this PC".into()); }
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') { return Err(format!("\"{name}\" is no name of a server")); }
    let path = path.bytes().map(|b| if b.is_ascii_graphic() && b != b'#' { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    Ok((name, port, if path.is_empty() { "/".into() } else { path }))
}

impl Https {
    pub fn new() -> Result<Https, String> { Https::with(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, true, MOST, BEGIN) }
    /// For trying things out: without a certificate, and to this PC alone.
    pub fn here() -> Result<Https, String> { Https::with(WINHTTP_ACCESS_TYPE_NO_PROXY, false, MOST, BEGIN) }
    fn with(proxy: WINHTTP_ACCESS_TYPE, tls: bool, most: u64, begin: Duration) -> Result<Https, String> {
        // SAFETY: no pointer outlives the call.
        unsafe {
            // Without a name: whom it serves is nobody's business. `named` is for the servers that ask.
            let session = Handle::new(WinHttpOpen(PCWSTR::null(), proxy, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(session.0, SILENT_MS, SILENT_MS, SILENT_MS, SILENT_MS).map_err(why)?;
            Ok(Https { session, tls, most, begin })
        }
    }
}

impl Net for Https {
    fn get(&self, url: &str, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> { self.ask(w!("GET"), url, "", false, so_far) }
    fn post(&self, url: &str, body: &str) -> Result<Vec<u8>, String> { self.ask(w!("POST"), url, body, false, &mut |_| ()) }
    fn named(&self, url: &str, body: Option<&str>) -> Result<Vec<u8>, String> { self.ask(if body.is_some() { w!("POST") } else { w!("GET") }, url, body.unwrap_or(""), true, &mut |_| ()) }
    fn lead(&self, url: &str) -> Result<(u16, Option<String>), String> {
        let (r, _to) = self.open(w!("GET"), url)?;
        // SAFETY: nothing is handed over.
        unsafe {
            WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(why)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(why)?;
        }
        Ok((header(&r, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.parse().ok()).ok_or("no answer")?, header(&r, WINHTTP_QUERY_LOCATION)))
    }
    fn send(&self, url: &str, zip: &[u8], ticket: &str, so_far: &mut dyn FnMut(u64)) -> Result<(u16, Vec<u8>), String> {
        let begun = Instant::now();
        let (r, _to) = self.open(w!("POST"), url)?;
        let head: Vec<u16> = format!("Content-Type: application/zip\r\nX-Ticket: {ticket}").encode_utf16().collect();
        // SAFETY: every pointer is to something that lives through its call, and lengths are those of the buffers.
        unsafe {
            WinHttpSetTimeouts(r.0, SILENT_MS, SILENT_MS, SILENT_MS, ANSWER_MS).map_err(why)?;
            WinHttpSendRequest(r.0, Some(&head), None, 0, zip.len() as u32, 0).map_err(why)?;
            let mut gone = 0;
            while gone < zip.len() {
                let (part, mut n) = (&zip[gone..zip.len().min(gone + PART)], 0);
                WinHttpWriteData(r.0, Some(part.as_ptr().cast()), part.len() as u32, &mut n).map_err(why)?;
                gone += n as usize;
                so_far(gone as u64);
                if n == 0 { return Err("the connection broke off".into()); }
                if begun.elapsed() > self.begin && (gone as f64) < SLOW as f64 * begun.elapsed().as_secs_f64() { return Err("the server is too slow".into()); }
            }
            WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(why)?;
            let status = header(&r, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.parse().ok()).ok_or("no answer")?;
            let (mut all, mut n) = (vec![0u8; SHORT], 0);
            let mut have = 0;
            while have < SHORT {
                WinHttpReadData(r.0, all[have..].as_mut_ptr().cast(), (SHORT - have) as u32, &mut n).map_err(why)?;
                if n == 0 { break; }
                have += n as usize;
            }
            all.truncate(have);
            Ok((status, all))
        }
    }
}

impl Https {
    /// The request, and the connection that it needs as long as it lives.
    fn open(&self, how: PCWSTR, url: &str) -> Result<(Handle, Handle), String> {
        let (server, port, path) = split(url, self.tls)?;
        // SAFETY: every pointer is to something that lives through its call.
        unsafe {
            let to = Handle::new(WinHttpConnect(self.session.0, &HSTRING::from(server), port, 0))?;
            let secure = if self.tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let r = Handle::new(WinHttpOpenRequest(to.0, how, &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), secure | WINHTTP_FLAG_ESCAPE_DISABLE))?;
            // The player agreed to this server and no other, and it learns nothing but the name of the file and what is meant for it.
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&(WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes())).map_err(why)?;
            Ok((r, to))
        }
    }
    fn ask(&self, how: PCWSTR, url: &str, body: &str, named: bool, so_far: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        let begun = Instant::now();
        let (r, _to) = self.open(how, url)?;
        // SAFETY: every pointer is to something that lives through its call, and lengths are those of the buffers.
        unsafe {
            // Lists of places come packed at a tenth of their size, if one asks. Not from every Windows 8; there they come as they are.
            let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&WINHTTP_DECOMPRESSION_FLAG_GZIP.to_ne_bytes()));
            let mut head = vec![];
            if named { head.push("User-Agent: Buoy"); }
            if !body.is_empty() { head.push("Content-Type: application/json"); }
            let head: Vec<u16> = head.join("\r\n").encode_utf16().collect();
            WinHttpSendRequest(r.0, Some(&head[..]).filter(|h| !h.is_empty()), Some(body.as_ptr().cast()).filter(|_| !body.is_empty()), body.len() as u32, body.len() as u32, 0).map_err(why)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(why)?;

            let status = header(&r, WINHTTP_QUERY_STATUS_CODE).unwrap_or_default();
            if status != "200" { return Err(format!("the server answers {status}")); }
            // A page instead of the file is a message of somebody on the way.
            if header(&r, WINHTTP_QUERY_CONTENT_TYPE).is_some_and(|t| t.trim_start().to_ascii_lowercase().starts_with("text/html")) { return Err("the server answers with a web page".into()); }
            // Of what came packed the length says nothing.
            let long: Option<u64> = header(&r, WINHTTP_QUERY_CONTENT_LENGTH).filter(|_| header(&r, WINHTTP_QUERY_CONTENT_ENCODING).is_none()).and_then(|l| l.trim().parse().ok());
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
    // An address with a signature in it is a thousand letters long.
    let mut b = [0u16; 4096];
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
            // What is posted here ends with a brace, or is nothing.
            while !asked.ends_with(b"\r\n\r\n") && !asked.ends_with(b"}") || asked.starts_with(b"POST") && !asked.ends_with(b"}") && !asked.windows(19).any(|w| w == b"Content-Length: 0\r\n") {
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

    fn packed(b: &[u8]) -> Vec<u8> { let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::default()); e.write_all(b).unwrap(); e.finish().unwrap() }

    #[test]
    fn a_list_comes_packed() {
        let body = r#"{"id":1,"name":"宝箱"},"#.repeat(20_000);
        let p = packed(body.as_bytes());
        assert!(p.len() * 20 < body.len());
        for head in [format!("200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}", p.len()), "200 OK\r\nContent-Encoding: gzip".into()] {
            let (at, asked) = serve(answer(&head, &p), Duration::ZERO);
            assert!(net(1 << 20, BEGIN).get(&(at + "/x"), &mut |_| ()).unwrap() == body.as_bytes());
            assert!(asked.join().unwrap().contains("Accept-Encoding: gzip"));
        }
    }

    #[test]
    fn a_server_that_asks_is_told_the_name_and_no_more() {
        for body in [None, Some(r#"{"a":1}"#)] {
            let (at, asked) = serve(answer("200 OK\r\nContent-Length: 2", b"ok"), Duration::ZERO);
            assert_eq!(net(1 << 20, BEGIN).named(&(at + "/x"), body).unwrap(), b"ok");
            let asked = asked.join().unwrap();
            assert!(asked.contains("User-Agent: Buoy\r\n") && asked.starts_with("POST") == body.is_some() && asked.contains("application/json") == body.is_some(), "{asked}");
            for name in ["cookie", "referer", "authorization"] { assert!(!asked.to_ascii_lowercase().contains(name), "{asked}"); }
        }
    }

    #[test]
    fn a_question_goes_along_with_a_post() {
        let (at, asked) = serve(answer("200 OK\r\nContent-Length: 2", b"ok"), Duration::ZERO);
        assert_eq!(net(1 << 20, BEGIN).post(&(at + "/list"), r#"{"map":"岛"}"#).unwrap(), b"ok");
        let asked = asked.join().unwrap();
        assert!(asked.starts_with("POST /list HTTP/1.1\r\n") && asked.contains("Content-Type: application/json\r\n") && asked.contains("Content-Length: 13\r\n") && asked.ends_with("\r\n\r\n{\"map\":\"岛\"}"), "{asked}");
    }

    /// Some lists are only given to a POST, though there is nothing to say.
    #[test]
    fn a_post_without_a_word_stays_a_post() {
        for named in [false, true] {
            let (at, asked) = serve(answer("200 OK\r\nContent-Length: 2", b"ok"), Duration::ZERO);
            let n = net(1 << 20, BEGIN);
            assert_eq!(if named { n.named(&(at + "/list"), Some("")) } else { n.post(&(at + "/list"), "") }.unwrap(), b"ok");
            let asked = asked.join().unwrap();
            assert!(asked.starts_with("POST /list HTTP/1.1\r\n") && asked.contains("Content-Length: 0\r\n"), "{asked}");
        }
    }

    /// Takes as much as is announced, or only `most`, and answers.
    fn takes(most: usize, parts: Vec<Vec<u8>>) -> (String, std::thread::JoinHandle<Vec<u8>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://127.0.0.1:{}/feedback", l.local_addr().unwrap().port());
        (at, std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let (mut asked, mut b) = (vec![], [0; 4096]);
            let mut want = usize::MAX;
            while asked.len() < want.min(most) {
                let n = s.read(&mut b).unwrap();
                if n == 0 { break; }
                asked.extend_from_slice(&b[..n]);
                if want == usize::MAX && let Some(end) = asked.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&asked[..end]).into_owned();
                    want = end + 4 + head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).unwrap().parse::<usize>().unwrap();
                }
            }
            for p in parts { let _ = s.write_all(&p); }
            asked
        }))
    }

    #[test]
    fn a_zip_is_handed_over_whole_and_any_answer_is_told() {
        let zip: Vec<u8> = (0..200_000u32).map(|i| (i * 7) as u8).collect();
        let (at, asked) = takes(usize::MAX, answer("200 OK\r\nContent-Length: 15", br#"{"code":"K7M2"}"#));
        let mut so_far = vec![];
        assert_eq!(net(1 << 20, BEGIN).send(&at, &zip, "0a1b", &mut |n| so_far.push(n)).unwrap(), (200, br#"{"code":"K7M2"}"#.to_vec()));
        let asked = asked.join().unwrap();
        let head = String::from_utf8_lossy(&asked[..asked.len() - zip.len()]).into_owned();
        assert!(asked.ends_with(&zip) && head.starts_with("POST /feedback HTTP/1.1\r\n") && head.contains("Content-Type: application/zip\r\n") && head.contains("X-Ticket: 0a1b\r\n") && head.contains("Content-Length: 200000\r\n"), "{head}");
        for name in ["user-agent", "cookie", "referer", "authorization"] { assert!(!head.to_ascii_lowercase().contains(name), "{head}"); }
        assert!(so_far.is_sorted() && so_far.len() > 3 && so_far.last() == Some(&200_000));

        let (at, _) = takes(usize::MAX, answer("429 Too Many Requests\r\nContent-Length: 2", b"{}"));
        assert_eq!(net(1 << 20, BEGIN).send(&at, &zip, "0", &mut |_| ()).unwrap().0, 429);
        // One that hangs up in the middle, and none at all.
        let (at, _) = takes(5000, vec![]);
        assert!(net(1 << 20, BEGIN).send(&at, &vec![1; 8 << 20], "0", &mut |_| ()).is_err());
        assert!(net(1 << 20, BEGIN).send("http://127.0.0.1:1/x", &zip, "0", &mut |_| ()).is_err());
    }

    #[test]
    fn whatever_is_not_the_file_is_an_error() {
        let bad = |parts| get(parts).unwrap_err();
        assert!(bad(answer("404 Not Found\r\nContent-Length: 2", b"no")).contains("404"));
        assert!(bad(answer("302 Found\r\nLocation: http://127.0.0.1:1/other\r\nContent-Length: 0", b"")).contains("302"), "it goes nowhere else");
        assert!(bad(answer("200 OK\r\nContent-Type: Text/HTML; charset=utf-8\r\nContent-Length: 6", b"<html>")).contains("web page"));
        assert!(bad(answer("200 OK\r\nContent-Length: 0", b"")).contains("empty"));
        // One that was packed and is not whole, and one that is larger than it looks.
        let half = packed(&vec![7; 100_000]);
        bad(answer(&format!("200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}", half.len()), &half[..half.len() / 2]));
        let large = packed(&vec![7; 3_000_000]);
        assert!(bad(answer(&format!("200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}", large.len()), &large)).contains("larger"));
        assert!(bad(answer("200 OK\r\nContent-Length: 10", b"half")).contains("broke off"));
        bad(answer("200 OK\r\nTransfer-Encoding: chunked", b"9\r\nabc"));
        assert!(bad(answer("200 OK\r\nContent-Length: 2000000", b"")).contains("larger"), "before it is read");
        assert!(bad(answer("200 OK", &vec![1; 1_100_000])).contains("larger"), "also if the server does not say so");
    }

    #[test]
    fn where_to_it_sends_us() {
        let far = format!("https://example.org/{}", "x".repeat(2000));
        let lead = |parts| net(1 << 20, BEGIN).lead(&(serve(parts, Duration::ZERO).0 + "/x"));
        assert_eq!(lead(answer(&format!("302 Found\r\nLocation: {far}\r\nContent-Length: 0"), b"")).unwrap(), (302, Some(far)));
        assert_eq!(lead(answer("404 Not Found\r\nContent-Length: 0", b"")).unwrap(), (404, None));
        assert!(net(1 << 20, BEGIN).lead("http://127.0.0.1:1/x").is_err());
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
