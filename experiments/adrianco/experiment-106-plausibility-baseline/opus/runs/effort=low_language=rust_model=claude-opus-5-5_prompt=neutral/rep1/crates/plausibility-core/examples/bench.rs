//! Latency benchmark: per-sample observe latency at 100 000 active series.
//! cargo run --release -p plausibility-core --example bench
use plausibility_core::*;
use std::time::Instant;

fn main() {
    let n_series = 100_000u64;
    let cfg = SeriesConfig { expected_interval_ns: 1_000_000_000, lag_limit_ns: 2_000_000_000, budget: 10, min: 0.0, max: 1e9, ..SeriesConfig::default() };
    let mut f = Filter::new(n_series as usize, Table { default: cfg, ..Table::default() });
    let mut sink_n = 0u64;
    let mut sink = |r: &Record| sink_n += r.count as u64;
    // warm: create all series
    for s in 0..n_series {
        f.observe(&Sample { series: s.wrapping_mul(0x9E3779B97F4A7C15), event_ns: 0, arrival_ns: 1, seq: None, value: 1.0 }, &mut sink);
    }
    let rounds = 20u64;
    let batch = 1000u64;
    let mut per_sample: Vec<f64> = Vec::with_capacity((n_series * rounds / batch) as usize);
    let mut x = 0u64;
    for r in 1..=rounds {
        let t = r as i64 * 1_000_000_000;
        for b in 0..(n_series / batch) {
            let start = Instant::now();
            for i in 0..batch {
                let s = (b * batch + i).wrapping_mul(0x9E3779B97F4A7C15);
                x = x.wrapping_add(1);
                f.observe(&Sample { series: s, event_ns: t, arrival_ns: t + 5_000_000, seq: Some(r), value: (x % 100) as f64 }, &mut sink);
            }
            per_sample.push(start.elapsed().as_nanos() as f64 / batch as f64);
        }
        f.tick(t, &mut sink);
    }
    per_sample.sort_by(|a, b| a.total_cmp(b));
    let q = |p: f64| per_sample[((per_sample.len() - 1) as f64 * p) as usize];
    println!("series={n_series} samples={} p50={:.1}ns p99={:.1}ns max={:.1}ns (per-sample, batches of {batch})",
        n_series * rounds, q(0.5), q(0.99), q(1.0));
    assert!(sink_n > 0);
}
