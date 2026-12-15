//! The hot path must not allocate per sample (PRFAQ, ADR 7). This test counts heap
//! allocations made by `observe` after the filter is built and its series are created.
use plausibility_core::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::SeqCst);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn observe_does_not_allocate_per_sample() {
    let cfg = Config { budget: 5, sample_keep: 3, ..Config::default() };
    let mut f = Filter::new(cfg);
    // Create all series first: table creation is the only allocation the design permits.
    for series in 0..64u64 {
        f.observe(&Sample { series, kind: Kind::Gauge, value: 1.0, event_ns: 0, arrival_ns: 0, seq: NO_SEQ });
    }
    let before = ALLOCS.load(Ordering::SeqCst);
    let mut emitted = 0u64;
    for i in 0..200_000u64 {
        let s = Sample {
            series: i % 64,
            kind: Kind::Counter,
            value: (i % 7) as f64,
            event_ns: i as i64 * 1_000,
            arrival_ns: i as i64 * 1_000 + 500,
            seq: i / 64,
        };
        if f.observe(&s).is_some() {
            emitted += 1;
        }
    }
    let after = ALLOCS.load(Ordering::SeqCst);
    assert!(emitted > 0);
    assert_eq!(after - before, 0, "observe allocated {} times", after - before);
}
