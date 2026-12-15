//! plausibility-viz: serves the viz/ SPA and streams a recorded run over WebSocket (ADR 11).
//! Usage: plausibility-viz <rundir> [port] [speed-records-per-sec (0 = as fast as possible)]
//! <rundir> holds output.jsonl and truth.jsonl (pl-sim gen + run). Replays are deterministic.
use plausibility_sim::{score};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, thread, time::Duration};

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for ch in m.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([ch[4 * i], ch[4 * i + 1], ch[4 * i + 2], ch[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut o = [0u8; 20];
    for i in 0..5 {
        o[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    o
}

pub fn base64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

pub fn accept_key(key: &str) -> String {
    base64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key).as_bytes()))
}

pub fn ws_text_frame(payload: &str) -> Vec<u8> {
    let p = payload.as_bytes();
    let mut f = vec![0x81u8];
    if p.len() < 126 {
        f.push(p.len() as u8);
    } else if p.len() < 65536 {
        f.push(126);
        f.extend_from_slice(&(p.len() as u16).to_be_bytes());
    } else {
        f.push(127);
        f.extend_from_slice(&(p.len() as u64).to_be_bytes());
    }
    f.extend_from_slice(p);
    f
}

struct Run {
    out: Vec<String>,
    truth: Vec<String>,
    scoreboard: String,
}

fn load(dir: &Path) -> Run {
    let rd = |n: &str| fs::read_to_string(dir.join(n)).unwrap_or_default();
    let out_text = rd("output.jsonl");
    let truth_text = rd("truth.jsonl");
    let out: Vec<String> = out_text.lines().map(String::from).collect();
    let scoreboard = match (score::parse_truth(&truth_text), score::parse_records(&out)) {
        (Ok(t), Ok(r)) => score::score(&t, &r).report(),
        _ => String::new(),
    };
    Run { out, truth: truth_text.lines().map(String::from).collect(), scoreboard }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn serve(mut st: TcpStream, run: Arc<Run>, web: PathBuf, rate: u64) {
    let mut rd = BufReader::new(st.try_clone().unwrap());
    let mut first = String::new();
    if rd.read_line(&mut first).is_err() {
        return;
    }
    let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
    let mut key = None;
    loop {
        let mut l = String::new();
        if rd.read_line(&mut l).unwrap_or(0) == 0 || l.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            if k.eq_ignore_ascii_case("sec-websocket-key") {
                key = Some(v.trim().to_string());
            }
        }
    }
    if path == "/ws" {
        let Some(key) = key else { return };
        let _ = write!(st, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept_key(&key));
        let send = |st: &mut TcpStream, s: &str| st.write_all(&ws_text_frame(s)).is_ok();
        if !send(&mut st, &format!("{{\"type\":\"hello\",\"scoreboard\":\"{}\",\"records\":{}}}", esc(&run.scoreboard), run.out.len())) {
            return;
        }
        for t in &run.truth {
            if !send(&mut st, &format!("{{\"type\":\"truth\",\"data\":{}}}", t)) {
                return;
            }
        }
        for r in &run.out {
            if !send(&mut st, &format!("{{\"type\":\"record\",\"data\":{}}}", r)) {
                return;
            }
            if rate > 0 {
                thread::sleep(Duration::from_micros(1_000_000 / rate));
            }
        }
        let _ = send(&mut st, "{\"type\":\"end\"}");
        let _ = st.write_all(&[0x88, 0]);
        return;
    }
    let name = match path.as_str() {
        "/" | "/index.html" => "index.html",
        "/app.js" => "dist/app.js",
        "/style.css" => "style.css",
        _ => {
            let _ = st.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            return;
        }
    };
    let body = fs::read(web.join(name)).unwrap_or_default();
    let ct = if name.ends_with(".js") { "text/javascript" } else if name.ends_with(".css") { "text/css" } else { "text/html" };
    let _ = write!(st, "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n\r\n", ct, body.len());
    let _ = st.write_all(&body);
    let _ = st.flush();
    let mut sink = [0u8; 1];
    let _ = st.set_read_timeout(Some(Duration::from_millis(1)));
    let _ = st.read(&mut sink);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 2 {
        eprintln!("usage: plausibility-viz <rundir> [port=8080] [records/sec=200]");
        std::process::exit(2);
    }
    let port: u16 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(8080);
    let rate: u64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(200);
    let run = Arc::new(load(Path::new(&a[1])));
    let web = PathBuf::from(std::env::var("PL_VIZ_DIR").unwrap_or_else(|_| format!("{}/../viz", env!("CARGO_MANIFEST_DIR"))));
    let l = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    eprintln!("plausibility-viz on http://127.0.0.1:{} ({} records)", port, run.out.len());
    for s in l.incoming().flatten() {
        let (r, w) = (run.clone(), web.clone());
        thread::spawn(move || serve(s, r, w, rate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc6455_accept() {
        assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }
    #[test]
    fn frames() {
        assert_eq!(ws_text_frame("hi"), vec![0x81, 2, b'h', b'i']);
        assert_eq!(ws_text_frame(&"x".repeat(300))[..4], [0x81, 126, 1, 44]);
    }
}
