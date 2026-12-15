//! Latency benchmark: 100 000 active series, in-order samples under budget.
//! Reports mean ns/sample and the p99 of per-batch (1000 samples) means.
use plausibility_core::*;
use std::time::Instant;

fn main() {
    let n_series = 100_000u64;
    let mut cfg = Config::default();
    cfg.max_series = n_series as usize;
    cfg.default_series.expected_interval_ns = 1_000_000_000;
    cfg.default_series.lag_limit_ns = 2_000_000_000;
    let mut c = Core::new(cfg);
    let mut sink = 0u64;
    let mut emit = |r: &Record| sink = sink.wrapping_add(r.verdict.confidence as u64);
    // warm: create all series
    for i in 0..n_series {
        c.observe(&Sample { series: i * 7919, t: 0, a: 1_000_000, seq: Some(0), v: 1.0 }, &mut emit);
    }
    let rounds = 30u64;
    let mut batches: Vec<f64> = Vec::new();
    let t_all = Instant::now();
    for k in 1..=rounds {
        let mut i = 0;
        while i < n_series {
            let t0 = Instant::now();
            for j in i..(i + 1000).min(n_series) {
                let t = k as i64 * 1_000_000_000 + j as i64 * 1_000;
                c.observe(&Sample { series: j * 7919, t, a: t + 1_000_000, seq: Some(k as i64), v: k as f64 }, &mut emit);
            }
            batches.push(t0.elapsed().as_nanos() as f64 / 1000.0);
            i += 1000;
        }
    }
    let total = t_all.elapsed().as_nanos() as f64 / (rounds * n_series) as f64;
    batches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("series={n_series} mean={total:.1} ns/sample p99(batch means)={:.1} ns/sample (sink {sink})", batches[batches.len() * 99 / 100]);
}
