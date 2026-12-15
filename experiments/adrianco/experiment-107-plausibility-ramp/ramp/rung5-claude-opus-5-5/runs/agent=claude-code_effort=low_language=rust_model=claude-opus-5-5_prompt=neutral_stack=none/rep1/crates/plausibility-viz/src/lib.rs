//! Visualisation (ADR 11). One event interface (`verdict`, `truth`, `score`,
//! `health` events as JSON lines) with two sources: embedded in a
//! self-contained HTML page, or streamed by `serve` over a WebSocket (`/ws`).
use plausibility_io::{json::esc, write_output};
use plausibility_sim::{score, series_name, Injection, Run};

const HTML: &str = include_str!("../../../viz/index.html");
/// Compiled from viz/src/app.ts (TypeScript) by viz/build.mjs.
pub const APP_JS: &str = include_str!("../../../viz/app.js");

/// The page with the app script inlined and `data` (a script tag) injected.
pub fn page(data: &str) -> String {
    HTML.replace("<!--APP-->", &format!("<script>{}</script>", APP_JS.replace("</", "<\\/"))).replace("<!--DATA-->", data)
}

/// Build the event stream for a recorded run.
pub fn events(run: &Run) -> Vec<String> {
    let mut ev = vec![];
    for (id, _) in &run.intervals { ev.push(format!("{{\"type\":\"series\",\"series\":\"{id}\",\"name\":{}}}", esc(&series_name(*id)))); }
    for inj in &run.ground_truth { ev.push(format!("{{\"type\":\"truth\",\"truth\":{}}}", inj.to_json())); }
    for o in &run.outputs { ev.push(format!("{{\"type\":\"verdict\",\"v\":{}}}", write_output(o))); }
    let s = score::score(&run.ground_truth, &run.outputs, &run.intervals);
    ev.push(format!("{{\"type\":\"score\",\"score\":{}}}", s.to_json()));
    let samples = run.inputs.iter().filter(|i| matches!(i, plausibility_io::Input::Sample(_))).count();
    ev.push(format!("{{\"type\":\"health\",\"series\":{},\"samples_in\":{},\"records_out\":{}}}", run.intervals.len(), samples, run.outputs.len()));
    ev
}

/// Events from recorded files (outputs.jsonl and optional ground_truth.jsonl).
pub fn events_from_files(outputs: &str, truth: Option<&str>) -> Result<Vec<String>, String> {
    let outs = plausibility_io::parse_outputs(outputs)?;
    let gt: Vec<Injection> = truth.unwrap_or("").lines().filter(|l| !l.trim().is_empty()).map(Injection::from_json).collect::<Result<_, _>>()?;
    let mut ids: Vec<u64> = outs.iter().map(|o| o.series).collect(); ids.sort(); ids.dedup();
    let run = Run { inputs: vec![], outputs: outs, ground_truth: gt, intervals: ids.iter().map(|&i| (i, plausibility_sim::SEC)).collect() };
    Ok(events(&run))
}

/// A self-contained HTML page with the events embedded.
pub fn render(events: &[String]) -> String {
    let data = format!("<script>window.PLAUSIBILITY_EVENTS=[{}];</script>", events.join(",\n").replace("</", "<\\/"));
    page(&data)
}

/// Minimal RFC 6455 server side: handshake accept key and unmasked text frames.
pub mod ws {
    pub fn sha1(data: &[u8]) -> [u8; 20] {
        let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
        let mut m = data.to_vec();
        let bits = (data.len() as u64).wrapping_mul(8);
        m.push(0x80);
        while m.len() % 64 != 56 { m.push(0); }
        m.extend_from_slice(&bits.to_be_bytes());
        for chunk in m.chunks(64) {
            let mut w = [0u32; 80];
            for i in 0..16 { w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]); }
            for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); }
            let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
            for (i, wi) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | (!b & d), 0x5A827999),
                    20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                    _ => (b ^ c ^ d, 0xCA62C1D6),
                };
                let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
                e = d; d = c; c = b.rotate_left(30); b = a; a = t;
            }
            for (x, y) in h.iter_mut().zip([a, b, c, d, e]) { *x = x.wrapping_add(y); }
        }
        let mut out = [0u8; 20];
        for i in 0..5 { out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes()); }
        out
    }
    pub fn base64(data: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in data.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 { if i <= c.len() { s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char); } else { s.push('='); } }
        }
        s
    }
    /// Sec-WebSocket-Accept for a client key.
    pub fn accept_key(key: &str) -> String {
        base64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key.trim()).as_bytes()))
    }
    /// One unmasked, final text frame.
    pub fn text_frame(payload: &str) -> Vec<u8> {
        let b = payload.as_bytes();
        let mut f = vec![0x81u8];
        if b.len() < 126 { f.push(b.len() as u8); }
        else if b.len() <= 0xFFFF { f.push(126); f.extend_from_slice(&(b.len() as u16).to_be_bytes()); }
        else { f.push(127); f.extend_from_slice(&(b.len() as u64).to_be_bytes()); }
        f.extend_from_slice(b);
        f
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn websocket_handshake_and_frames() {
        // RFC 6455 section 1.3 example.
        assert_eq!(ws::accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert_eq!(ws::base64(b"ab"), "YWI=");
        assert_eq!(&ws::text_frame("hi")[..], &[0x81, 2, b'h', b'i']);
        let big = "x".repeat(300);
        let f = ws::text_frame(&big);
        assert_eq!(&f[..4], &[0x81, 126, 1, 44]);
        assert_eq!(f.len(), 304);
    }

    use super::*;
    #[test]
    fn render_embeds_valid_events() {
        let sc = plausibility_sim::Scenario::parse("name = \"t\"\nduration_s = 10\n[[injection]]\nhazard = \"delayed\"\nseries = [1001]\nstart_s = 3\nend_s = 6\n").unwrap();
        let run = plausibility_sim::simulate(&sc);
        let ev = events(&run);
        for e in &ev { plausibility_io::json::parse(e).unwrap(); }
        assert!(ev.iter().any(|e| e.contains("\"type\":\"truth\"")));
        assert!(ev.last().unwrap().contains("\"health\""));
        let html = render(&ev);
        assert!(html.contains("PLAUSIBILITY_EVENTS") && html.contains("<svg") && !html.contains("<!--DATA-->") && html.contains("function ingest") && !html.contains("<!--APP-->"));
    }
}
