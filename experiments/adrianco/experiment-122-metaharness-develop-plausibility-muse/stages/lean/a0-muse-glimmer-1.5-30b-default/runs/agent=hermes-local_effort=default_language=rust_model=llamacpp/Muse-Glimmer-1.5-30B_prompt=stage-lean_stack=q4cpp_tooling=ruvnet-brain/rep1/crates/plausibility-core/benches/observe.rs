//! Hot-path latency benchmark (ADR 7 targets: about 1 microsecond per sample, zero allocations).
//!
//! Run with `cargo bench -p plausibility-core`. There is no harness dependency: the bench
//! times batches of `observe` calls with `std::time::Instant` and reports the per-sample
//! cost across batches. Instant itself costs tens of nanoseconds, so the figures are an
//! upper bound per sample, and the batch size keeps that overhead small.

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use plausibility_core::config::TableBuilder;
use plausibility_core::{Filter, Record, Sample};

const BATCH: usize = 64;

/// Samples for `seconds` seconds starting at `from_s`, continuing the sequence numbers in
/// `seq`, so that consecutive workloads form one in-order stream.
fn workload(series: u64, from_s: u64, seconds: u64, spike: bool, seq: &mut [u64]) -> Vec<Sample> {
    let mut out = Vec::with_capacity((series * seconds) as usize + 1024);
    for t in from_s..from_s + seconds {
        let base = t as i64 * 1_000_000_000;
        for s in 0..series {
            // A tenth of the series burst past budget when `spike` is set.
            let burst = if spike && s % 10 == 0 { 40 } else { 1 };
            for k in 0..burst {
                seq[s as usize] += 1;
                out.push(Sample {
                    series: s,
                    seq: seq[s as usize],
                    event_ns: base + k as i64 * 20_000,
                    arrival_ns: base + k as i64 * 20_000 + 45_000_000,
                    value: 100.0 + ((s + t + k) % 7) as f64,
                });
            }
        }
    }
    out
}

fn bench(name: &str, series: u64, spike: bool) {
    let mut b = TableBuilder::new(1);
    b.cold_valid_until_ns = Some(i64::MAX);
    b.default.budget = 20;
    let table = Arc::new(b.build().unwrap());
    let mut filter = Filter::new(table, series as usize);
    let mut sink = |r: &Record| {
        black_box(r.verdict.flags);
    };

    // Two seconds of warm-up create the state for every series; the measured run follows
    // on the same timeline and sequence numbers.
    let mut seq = vec![0u64; series as usize];
    let warm = workload(series, 0, 2, false, &mut seq);
    for s in &warm {
        filter.observe(s, &mut sink);
    }
    let run = workload(series, 2, 4, spike, &mut seq);
    let n = run.len();
    let records_before = filter.stats().records;

    let mut batch_ns: Vec<f64> = Vec::with_capacity(n / BATCH + 1);
    let total_start = Instant::now();
    for chunk in run.chunks(BATCH) {
        let t0 = Instant::now();
        for s in chunk {
            filter.observe(black_box(s), &mut sink);
        }
        let dt = t0.elapsed().as_nanos() as f64;
        batch_ns.push(dt / chunk.len() as f64);
    }
    let total = total_start.elapsed();
    let records = filter.stats().records - records_before;
    batch_ns.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f64| batch_ns[((batch_ns.len() as f64 - 1.0) * p).round() as usize];
    println!(
        "{name:<28} series={series:>7} samples={n:>9} records={records:>9} \
         mean={:>7.1} ns  p50={:>7.1} ns  p99={:>7.1} ns  p99.9={:>7.1} ns  max={:>7.1} ns  (batches of {BATCH})",
        total.as_nanos() as f64 / n as f64,
        pct(0.50),
        pct(0.99),
        pct(0.999),
        batch_ns.last().copied().unwrap_or(0.0),
    );
}

fn main() {
    println!("plausibility-core hot-path latency (per sample, release profile)");
    bench("steady, 1 per window", 1_000, false);
    bench("steady, 1 per window", 100_000, false);
    bench("spike, 10% at 40x budget", 100_000, true);
}
