//! Latency benchmark for `observe` (SPEC section 8).
//!
//! Run: `cargo run --release -p plausibility-core --example bench [series] [samples]`
//! Defaults: 100 000 active series, 5 000 000 samples. Prints percentiles of ns per sample.
//! Timing is per block of 64 samples: a single `Instant` call is coarser than one `observe`
//! on some platforms (the macOS clock steps by about 41 ns), so percentiles are over block means.

use plausibility_core::{EngineConfig, Filter, Record, Sample, SeriesConfig, Sink, TableSpec};
use std::time::Instant;

struct Counter(u64);

impl Sink for Counter {
    fn emit(&mut self, _r: Record) {
        self.0 += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let series: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let samples: usize = args
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(5_000_000);

    let mut f = Filter::new(EngineConfig {
        window_ns: 1_000_000_000,
        global_budget: u32::MAX,
        max_series: series as usize,
    })
    .unwrap();
    f.install_table(TableSpec {
        default: SeriesConfig {
            max_step: 1e6,
            ..SeriesConfig::default()
        },
        ..TableSpec::default()
    })
    .unwrap();

    // Each series reports once per second, arrivals spread over the second.
    let mut sink = Counter(0);
    const BLOCK: usize = 64;
    let mut timings: Vec<f64> = Vec::with_capacity(samples / BLOCK + 1);
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    let start_wall = Instant::now();
    let mut block_start = Instant::now();
    for i in 0..samples {
        if i % BLOCK == 0 && i > 0 {
            timings.push(block_start.elapsed().as_nanos() as f64 / BLOCK as f64);
            block_start = Instant::now();
        }
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let id = (i as u64) % series;
        let round = (i as u64) / series;
        let event = round as i64 * 1_000_000_000 + (id as i64 % 1000) * 1_000_000;
        let s = Sample {
            series: id,
            seq: round + 1,
            event_ns: event,
            arrival_ns: event + 20_000_000 + (rng % 5_000_000) as i64,
            value: 100.0 + (rng % 1000) as f64 * 0.01,
        };
        f.observe(&s, &mut sink);
    }
    timings.push(block_start.elapsed().as_nanos() as f64 / BLOCK as f64);
    let wall = start_wall.elapsed();

    timings.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pct = |p: f64| timings[((timings.len() as f64 - 1.0) * p) as usize];
    let mean = timings.iter().sum::<f64>() / timings.len() as f64;
    println!("series={series} samples={samples} records={}", sink.0);
    println!(
        "observe() ns per sample, over {} blocks of {BLOCK}: mean {mean:.1} p50 {:.1} p99 {:.1} p99.9 {:.1} max {:.1}",
        timings.len(),
        pct(0.50),
        pct(0.99),
        pct(0.999),
        timings[timings.len() - 1]
    );
    println!(
        "wall {:.3} s for {samples} samples ({:.0} ns per sample)",
        wall.as_secs_f64(),
        wall.as_nanos() as f64 / samples as f64
    );
    println!("live series {}, stats {:?}", f.live_series(), f.stats());
}
