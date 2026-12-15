//! Rough per-sample latency of `Filter::observe` on this machine (release build).
//! Run: cargo run --release -p plausibility-core --example bench
use plausibility_core::*;
use std::time::Instant;

fn main() {
    let series = 100_000u64;
    let mut f = Filter::new(Config::default());
    let mut samples = Vec::with_capacity(2_000_000);
    let mut x: u64 = 0x1234_5678;
    for i in 0..2_000_000u64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let s = x % series;
        let t = (i as i64) * 1_000_000; // 1 ms apart
        samples.push(Sample { series: s, kind: Kind::Gauge, value: (x % 1000) as f64, event_ns: t, arrival_ns: t + 2_000_000, seq: i / series });
    }
    // Warm the table: create every series.
    for s in &samples[..series as usize] {
        f.observe(s);
    }
    let mut lat: Vec<u64> = Vec::with_capacity(samples.len());
    let mut sink = 0u64;
    let start = Instant::now();
    for s in &samples {
        let t0 = Instant::now();
        if let Some(r) = f.observe(s) {
            sink = sink.wrapping_add(r.count);
        }
        lat.push(t0.elapsed().as_nanos() as u64);
    }
    let total = start.elapsed();
    lat.sort_unstable();
    let p = |q: f64| lat[((lat.len() as f64 - 1.0) * q) as usize];
    println!("series={series} samples={} sink={sink}", samples.len());
    println!("mean {:.1} ns/sample (wall, incl. timer overhead)", total.as_nanos() as f64 / samples.len() as f64);
    println!("p50 {} ns  p99 {} ns  p99.9 {} ns  (timer overhead included)", p(0.5), p(0.99), p(0.999));
}
