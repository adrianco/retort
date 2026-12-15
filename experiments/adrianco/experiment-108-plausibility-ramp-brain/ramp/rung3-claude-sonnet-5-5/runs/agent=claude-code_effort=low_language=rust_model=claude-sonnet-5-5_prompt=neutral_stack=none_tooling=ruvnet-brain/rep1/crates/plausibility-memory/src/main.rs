//! `plausibility-memory`: read hot-path output (expected-format JSONL, one record per line) from stdin,
//! feed it through the bounded ring in micro-batches, and print each published threshold table as JSON.
use plausibility_memory::*;
use std::io::BufRead;

fn main() {
    let batch: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(500);
    let mut m = Memory::new(MemoryConfig::default());
    let mut cur = Vec::new();
    let mut now = 0i64;
    let flush = |m: &mut Memory, cur: &mut Vec<plausibility_core::Record>, now: i64| {
        m.submit(std::mem::take(cur));
        let v = m.run_once(now);
        let t = m.handle.load().unwrap();
        let flags: Vec<String> = t.cold_flags.iter().map(|(s, f)| format!("{{\"series\":\"{s}\",\"cold_flags\":{f}}}")).collect();
        println!("{{\"version\":{v},\"cold_valid_until_ns\":{},\"cold_flags\":[{}],\"ring_dropped\":{}}}",
            t.cold_valid_until_ns, flags.join(","), m.ring.dropped_batches);
    };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json_lite(&line) else { continue };
        now = now.max(v.a);
        cur.push(v);
        if cur.len() >= batch { flush(&mut m, &mut cur, now); }
    }
    if !cur.is_empty() { flush(&mut m, &mut cur, now); }
}

fn serde_json_lite(line: &str) -> Result<plausibility_core::Record, ()> {
    plausibility_sim::codec::parse_records(line).map_err(|_| ())?.into_iter().next().ok_or(())
}
