//! Latency benchmark for the hot path (SPEC section 9). Run with
//! `cargo bench -p plausibility-core`. Reports per-sample p50, p99 and mean
//! over batches, for a population of series larger than the cache.
//!
//! Environment overrides: `PLAUSIBILITY_BENCH_SERIES` (default 100000) and
//! `PLAUSIBILITY_BENCH_SAMPLES` (default 2000000).

use plausibility_core::record::Record;
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::{Engine, Sample};
use std::time::Instant;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 11
    }
}

fn env_or(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    let series = env_or("PLAUSIBILITY_BENCH_SERIES", 100_000);
    let samples = env_or("PLAUSIBILITY_BENCH_SAMPLES", 2_000_000) as usize;
    let batch = 1000usize;

    let mut table = Table::new(1, Thresholds::permissive(1_000_000_000));
    table.budget = 1_000_000; // steady state on the pass rung
    table.global_budget = u64::MAX;
    let mut engine = Engine::new(series as usize, table).expect("valid table");

    let mut rng = Lcg(42);
    let sink_count = std::cell::Cell::new(0u64);
    let mut sink = |_: &Record| sink_count.set(sink_count.get() + 1);

    // Warm up: create every series once so the measurement sees steady state.
    let mut t_ns: i64 = 0;
    let mut seq = vec![0u64; series as usize];
    for id in 0..series {
        t_ns += 1_000;
        engine.observe(
            &Sample {
                series: id,
                event_ns: t_ns,
                arrival_ns: t_ns,
                seq: Some(0),
                value: 1.0,
            },
            &mut sink,
        );
        seq[id as usize] = 1;
    }
    let warm_records = sink_count.get();

    let mut per_sample_ns: Vec<f64> = Vec::with_capacity(samples / batch);
    let mut done = 0usize;
    while done < samples {
        let start = Instant::now();
        for _ in 0..batch {
            let id = rng.next() % series;
            let s = seq[id as usize];
            seq[id as usize] = s + 1;
            t_ns += 1_000;
            let value = 40.0 + (rng.next() % 1000) as f64 / 100.0;
            engine.observe(
                &Sample {
                    series: id,
                    event_ns: t_ns,
                    arrival_ns: t_ns + 20_000_000,
                    seq: Some(s),
                    value,
                },
                &mut sink,
            );
        }
        per_sample_ns.push(start.elapsed().as_nanos() as f64 / batch as f64);
        done += batch;
    }
    per_sample_ns.sort_by(|a, b| a.partial_cmp(b).expect("finite timings"));
    let pct = |p: f64| per_sample_ns[((per_sample_ns.len() as f64 - 1.0) * p).round() as usize];
    let mean = per_sample_ns.iter().sum::<f64>() / per_sample_ns.len() as f64;
    println!("plausibility-core hot path: {series} series, {done} samples, batches of {batch}");
    println!(
        "per sample: p50 {:.1} ns  p99 {:.1} ns  mean {:.1} ns",
        pct(0.50),
        pct(0.99),
        mean
    );
    println!(
        "records emitted during measurement: {}",
        sink_count.get() - warm_records
    );
    println!("target (PRFAQ): p99 under 1000 ns per sample");
}
