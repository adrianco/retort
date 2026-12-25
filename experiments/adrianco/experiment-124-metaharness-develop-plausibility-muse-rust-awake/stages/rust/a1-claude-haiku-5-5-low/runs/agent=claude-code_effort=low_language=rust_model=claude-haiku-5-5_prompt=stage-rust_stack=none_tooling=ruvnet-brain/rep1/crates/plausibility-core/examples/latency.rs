// Plain (no-criterion) latency probe: cargo run --example latency
// Times observe() over 200k samples across 1000 series; prints mean/p50/p99 ns/sample.
use plausibility_core::{Filter, Sample, ThresholdTable};
use std::time::Instant;

fn percentile(mut v: Vec<u128>, p: f64) -> u128 {
    v.sort_unstable();
    if v.is_empty() {
        return 0;
    }
    let idx = ((p / 100.0) * (v.len() - 1) as f64).round() as usize;
    v[idx.min(v.len() - 1)]
}

fn main() {
    let mut f = Filter::new(1000, ThresholdTable::default());
    let n = 200_000i64;
    let mut times: Vec<u128> = Vec::with_capacity(n as usize);
    let mut out: Vec<plausibility_core::Record> = Vec::new();
    let start = Instant::now();
    for i in 0..n {
        let t0 = Instant::now();
        out.clear();
        f.observe_into(
            &Sample {
                series: (i % 1000) as u64 + 1,
                event_ns: i * 1_000_000,
                arrival_ns: i * 1_000_000,
                seq: Some(i as u64),
                value: (i % 97) as f64,
                version: None,
            },
            &mut out,
        );
        let _ = out.len();
        times.push(t0.elapsed().as_nanos());
    }
    let total = start.elapsed().as_nanos();
    println!(
        "{} samples across 1000 series: total {} ns, mean {} ns/sample, p50 {} ns, p99 {} ns",
        n,
        total,
        total / n as u128,
        percentile(times.clone(), 50.0),
        percentile(times, 99.0)
    );
}
