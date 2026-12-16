//! Per-sample latency of `Engine::observe` at 100 000 active series (PRFAQ target:
//! under 1 microsecond at the 99th percentile). No external harness: run with
//! `cargo bench -p plausibility-core`.
use plausibility_core::thresholds::{Kind, SeriesThresholds, ThresholdTable};
use plausibility_core::{Engine, EngineConfig, Record, Sample, Sink};
use std::time::Instant;

struct Count(u64);
impl Sink for Count {
    fn emit(&mut self, r: Record) {
        self.0 = self.0.wrapping_add(r.count);
    }
}

fn main() {
    let series: u64 = 100_000;
    let th = SeriesThresholds {
        kind: Kind::Gauge,
        min: 0.0,
        max: 1e6,
        max_step: 1e5,
        expected_interval_ns: 1_000_000_000,
        infrequent_factor: 2,
        stale_ns: 5_000_000_000,
        lag_limit_ns: 5_000_000_000,
        budget: 3,
        sample_keep: 4,
    };
    let cfg = EngineConfig { window_ns: 1_000_000_000, global_budget: 0, max_series: series as usize };
    let mut e = Engine::new(cfg, ThresholdTable::new(1, th)).unwrap();
    let mut sink = Count(0);

    // Each series reports once per second, phase-shifted; arrivals are in time order.
    let total: u64 = 2_000_000;
    let mut samples = Vec::with_capacity(total as usize);
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    for i in 0..total {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let id = i % series;
        let t = (i / series) as i64 * 1_000_000_000 + (id as i64 * 9_973) % 1_000_000_000;
        let arrival = t + (x % 2_000_000) as i64;
        samples.push(Sample { series: id, event_ns: t, arrival_ns: arrival, seq: Some(i / series), value: (x % 5000) as f64 });
    }
    samples.sort_by_key(|s| s.arrival_ns);

    // warm up: create every series
    for s in &samples[..series as usize] {
        e.observe(*s, &mut sink);
    }
    let mut lat: Vec<u64> = Vec::with_capacity(samples.len());
    let start = Instant::now();
    for s in &samples[series as usize..] {
        let t0 = Instant::now();
        e.observe(*s, &mut sink);
        lat.push(t0.elapsed().as_nanos() as u64);
    }
    let wall = start.elapsed();
    lat.sort_unstable();
    let pct = |p: f64| lat[((lat.len() as f64 * p) as usize).min(lat.len() - 1)];
    println!("series={series} samples={} threads=1", lat.len());
    println!(
        "observe per sample (includes ~20-30 ns clock overhead): p50={}ns p90={}ns p99={}ns p999={}ns max={}ns",
        pct(0.50),
        pct(0.90),
        pct(0.99),
        pct(0.999),
        lat[lat.len() - 1]
    );
    println!(
        "throughput: {:.2} M samples/s (wall {:?}), records emitted (count sum) {}",
        lat.len() as f64 / wall.as_secs_f64() / 1e6,
        wall,
        sink.0
    );
    println!("stats: {:?}", e.stats());
}
