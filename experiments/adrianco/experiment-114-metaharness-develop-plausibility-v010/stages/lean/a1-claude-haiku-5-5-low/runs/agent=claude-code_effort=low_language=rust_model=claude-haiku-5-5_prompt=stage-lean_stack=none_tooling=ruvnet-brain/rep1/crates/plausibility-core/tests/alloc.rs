//! Zero allocations per sample after construction (SPEC section 8, ADR 5 and the task's hot-path rule).
//! The counting allocator is process-wide, so this file holds one test.

use plausibility_core::{EngineConfig, Filter, Record, Sample, SeriesConfig, Sink, TableSpec};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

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
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, new)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

struct Count(u64);
impl Sink for Count {
    fn emit(&mut self, _r: Record) {
        self.0 += 1;
    }
}

#[test]
fn observe_allocates_nothing_after_construction() {
    let n = 2000u64;
    let mut f = Filter::new(EngineConfig {
        window_ns: 1_000_000_000,
        global_budget: 1000,
        max_series: n as usize,
    })
    .unwrap();
    f.install_table(TableSpec {
        default: SeriesConfig {
            max_step: 1e6,
            ..SeriesConfig::default()
        },
        clusters: (0..n).map(|i| (i, (i / 4) as u32)).collect(),
        ..TableSpec::default()
    })
    .unwrap();
    let mut sink = Count(0);
    // Warm up: the first round creates the state of every series.
    for round in 0..3u64 {
        for id in 0..n {
            let t = round as i64 * 1_000_000_000 + id as i64 * 1000;
            f.observe(
                &Sample {
                    series: id,
                    seq: round + 1,
                    event_ns: t,
                    arrival_ns: t + 5_000_000,
                    value: id as f64,
                },
                &mut sink,
            );
        }
    }
    let before = ALLOCS.load(Ordering::SeqCst);
    // Measured: bursts that climb the ladder, out-of-order samples, missing records and a table install.
    for round in 3..20u64 {
        for id in 0..n {
            let t = round as i64 * 1_000_000_000 + (id as i64 % 7) * 100_000;
            let value = if round % 5 == 0 { 3.0 } else { id as f64 };
            let seq = if round % 6 == 0 { 1 } else { round + 1 };
            f.observe(
                &Sample {
                    series: id,
                    seq,
                    event_ns: t,
                    arrival_ns: t + 5_000_000,
                    value,
                },
                &mut sink,
            );
        }
        f.tick(round as i64 * 1_000_000_000 + 900_000_000, &mut sink);
    }
    let after = ALLOCS.load(Ordering::SeqCst);
    assert_eq!(
        after - before,
        0,
        "observe/tick must not allocate per sample"
    );
    assert!(sink.0 > 0);
}
