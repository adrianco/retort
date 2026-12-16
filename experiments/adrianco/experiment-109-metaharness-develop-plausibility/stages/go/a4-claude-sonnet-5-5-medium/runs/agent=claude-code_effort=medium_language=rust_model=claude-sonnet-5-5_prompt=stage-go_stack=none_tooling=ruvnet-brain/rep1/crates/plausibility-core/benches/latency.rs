//! Latency benchmark: per-sample `observe` cost at 100 000 active series (PRFAQ target:
//! p99 under 1 microsecond). Run with `cargo bench -p plausibility-core`.
//! Env: `BENCH_SERIES` (default 100000), `BENCH_ROUNDS` (default 20).
use plausibility_core::*;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let n: u64 = std::env::var("BENCH_SERIES").ok().and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let rounds: i64 = std::env::var("BENCH_ROUNDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut f = Filter::new(ThresholdTable::default(), n as usize);
    let cfg = SeriesConfig { expected_interval_ns: 10_000_000_000, min: 0.0, max: 1e9, max_step: 1e6, ..SeriesConfig::default_gauge() };
    let ids: Vec<u64> = (0..n).map(|i| series_id(&format!("svc.{i}.latency_ms"))).collect();
    for &id in &ids {
        f.register(id, cfg);
    }
    let mut records = 0u64;
    let mut sink = |r: &Record| {
        records += 1;
        black_box(r.verdict.confidence);
    };
    let mut lat: Vec<u32> = Vec::with_capacity((n as usize) * rounds as usize);
    // each series sends one sample per 10 s; spread arrivals evenly over the interval
    let step = 10_000_000_000 / n as i64;
    let mut t = 0i64;
    let wall = Instant::now();
    for round in 0..rounds {
        for (k, &id) in ids.iter().enumerate() {
            t += step;
            let s = Sample { series: id, event_ns: t - 15_000_000, arrival_ns: t, seq: Some(round as u64), value: (k % 97) as f64 + round as f64 };
            let t0 = Instant::now();
            f.observe(black_box(&s), &mut sink);
            lat.push(t0.elapsed().as_nanos() as u32);
            if k % 1000 == 0 {
                f.tick(t, &mut sink);
            }
        }
    }
    let total = wall.elapsed();
    lat.sort_unstable();
    let pct = |p: f64| lat[((lat.len() as f64 - 1.0) * p) as usize];
    println!("series={n} samples={} records={records}", lat.len());
    println!(
        "observe latency ns: p50={} p90={} p99={} p99.9={} max={}",
        pct(0.5),
        pct(0.9),
        pct(0.99),
        pct(0.999),
        lat[lat.len() - 1]
    );
    println!("throughput: {:.1} M samples/s (including timing overhead)", lat.len() as f64 / total.as_secs_f64() / 1e6);
    println!("p99 < 1us: {}", if pct(0.99) < 1000 { "PASS" } else { "FAIL" });
}
