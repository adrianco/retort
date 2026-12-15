//! Hot-path latency: `cargo run --release -p plausibility-core --example bench`
use plausibility_core::*;
use std::time::Instant;

fn main() {
    let n: i64 = 5_000_000;
    let series = 1000u64;
    let mut core = Core::new(Config { max_series: 4096, budget: 1_000_000, global_budget: u32::MAX, ..Config::default() });
    let mut sink = 0u64;
    let start = Instant::now();
    for i in 0..n {
        let t = i * 1_000;
        let s = Sample { series: (i as u64 % series).wrapping_mul(0x1234_5678_9ABC_DEF1), t, a: t, seq: Some(i as u64 / series), value: (i % 100) as f64, counter: false };
        core.observe(&s, |r| sink += r.verdict.confidence as u64);
    }
    let el = start.elapsed();
    println!("{} samples, {} series: {:.1} ns/sample (sink {})", n, series, el.as_nanos() as f64 / n as f64, sink);
}
