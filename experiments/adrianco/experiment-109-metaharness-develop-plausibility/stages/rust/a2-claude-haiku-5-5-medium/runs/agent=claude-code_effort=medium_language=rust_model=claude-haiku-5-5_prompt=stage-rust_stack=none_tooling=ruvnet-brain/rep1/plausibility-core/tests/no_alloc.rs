//! Zero allocations per sample (SPEC section 9). This file holds a single test
//! because the counting allocator is process-wide.
use plausibility_core::thresholds::{Kind, SeriesThresholds, ThresholdTable};
use plausibility_core::{Engine, EngineConfig, Record, Sample, Sink};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

struct Count(u64, u16);
impl Sink for Count {
    fn emit(&mut self, r: Record) {
        self.0 += 1;
        self.1 |= r.verdict.flags;
    }
}

#[test]
fn observe_and_tick_do_not_allocate() {
    let th = SeriesThresholds {
        kind: Kind::Gauge,
        min: 0.0,
        max: 1e6,
        max_step: 1e6,
        expected_interval_ns: 1_000_000_000,
        infrequent_factor: 2,
        stale_ns: 5_000_000_000,
        lag_limit_ns: 5_000_000_000,
        budget: 4,
        sample_keep: 3,
    };
    let cfg = EngineConfig { window_ns: 1_000_000_000, global_budget: 0, max_series: 10_000 };
    let mut e = Engine::new(cfg, ThresholdTable::new(1, th)).unwrap();
    let mut sink = Count(0, 0);
    let mut t = 0i64;
    let mut x = 7u64;
    let gen = |t: i64, x: &mut u64| {
        *x ^= *x << 13;
        *x ^= *x >> 7;
        *x ^= *x << 17;
        Sample { series: *x % 5000, event_ns: t, arrival_ns: t + (*x % 1000) as i64, seq: Some(*x % 3), value: (*x % 100) as f64 }
    };
    // warm up: create the series and grow nothing afterwards
    for _ in 0..50_000 {
        t += 100_000;
        e.observe(gen(t, &mut x), &mut sink);
    }
    let before = ALLOCS.load(Ordering::SeqCst);
    for i in 0..300_000 {
        t += 100_000;
        e.observe(gen(t, &mut x), &mut sink);
        if i % 1000 == 0 {
            e.tick(t, &mut sink);
        }
    }
    let after = ALLOCS.load(Ordering::SeqCst);
    assert_eq!(after - before, 0, "allocations during observe/tick");
    assert!(sink.0 > 0);
}
