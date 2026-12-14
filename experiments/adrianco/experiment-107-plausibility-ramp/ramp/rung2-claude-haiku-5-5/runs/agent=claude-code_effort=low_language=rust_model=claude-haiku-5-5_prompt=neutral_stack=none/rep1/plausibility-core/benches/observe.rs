//! Latency and allocation benchmark for the hot path (requirement R22).
//!
//! No external crates: timing uses `Instant`, and allocations are counted by a
//! wrapping global allocator. Run with `cargo bench -p plausibility-core`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use plausibility_core::{Config, Filter, Sample, SeriesSpec};

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const SERIES: u64 = 10_000;
const SAMPLES: u64 = 2_000_000;
const S: i64 = 1_000_000_000;

fn main() {
    let cfg = Config {
        max_series: 2 * SERIES as usize,
        ..Config::default()
    };
    let mut f = Filter::new(cfg).unwrap();
    for id in 0..SERIES {
        f.register(
            id,
            SeriesSpec {
                expected_interval_ns: S,
                max_lag_ns: 2 * S,
                max_step: 1000.0,
                min: 0.0,
                max: 1e6,
                ..SeriesSpec::default()
            },
        );
    }

    // Warm up: first sample per series inserts state.
    let mut emitted = 0u64;
    for i in 0..SERIES {
        let s = Sample { series: i, event_ns: S, arrival_ns: S, seq: None, value: 1.0 };
        f.observe(&s, &mut |_| emitted += 1);
    }

    let mut lat = Vec::with_capacity(SAMPLES as usize);
    let allocs_before = ALLOCS.load(Ordering::Relaxed);
    let mut t = 2 * S;
    for n in 0..SAMPLES {
        let series = n % SERIES;
        if series == 0 {
            t += S;
        }
        let s = Sample {
            series,
            event_ns: t,
            arrival_ns: t,
            seq: Some(n),
            value: (n % 97) as f64,
        };
        let start = Instant::now();
        f.observe(&s, &mut |_| emitted += 1);
        lat.push(start.elapsed().as_nanos() as u64);
    }
    let allocs = ALLOCS.load(Ordering::Relaxed) - allocs_before;
    f.drain(&mut |_| emitted += 1);

    lat.sort_unstable();
    let pct = |p: f64| lat[((lat.len() as f64 - 1.0) * p) as usize];
    println!("plausibility-core observe benchmark");
    println!("  active series : {SERIES}");
    println!("  samples       : {SAMPLES}");
    println!("  records out   : {emitted}");
    println!("  p50 ns/sample : {}", pct(0.50));
    println!("  p99 ns/sample : {}", pct(0.99));
    println!("  p99.9 ns      : {}", pct(0.999));
    println!("  allocations during measured loop: {allocs}");
    // Timing includes Instant overhead (~20-30 ns); the allocation count is exact.
    assert_eq!(allocs, 0, "observe must not allocate per sample");
}
