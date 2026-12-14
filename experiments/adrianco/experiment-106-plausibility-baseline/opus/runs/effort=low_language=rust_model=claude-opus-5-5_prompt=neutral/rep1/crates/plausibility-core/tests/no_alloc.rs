//! Zero allocation per sample on the hot path (DESIGN.md goals).
use plausibility_core::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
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
static A: Counting = Counting;

#[test]
fn observe_tick_flush_do_not_allocate() {
    let c = SeriesConfig { expected_interval_ns: 1_000_000, budget: 3, ..SeriesConfig::default() };
    let mut f = Filter::new(1000, Table { default: c, ..Table::default() });
    let mut n = 0u64;
    let mut sink = |r: &Record| n += r.count as u64;
    // warm up
    f.observe(&Sample { series: 1, event_ns: 0, arrival_ns: 0, seq: None, value: 1.0 }, &mut sink);
    let before = ALLOCS.load(Ordering::SeqCst);
    for i in 0..100_000i64 {
        let x = Sample { series: (i % 500) as u64, event_ns: i * 1000, arrival_ns: i * 1000, seq: Some(i as u64), value: (i % 7) as f64 };
        f.observe(&x, &mut sink);
        if i % 1000 == 0 {
            f.tick(i * 1000, &mut sink);
        }
    }
    f.flush(&mut sink);
    assert_eq!(ALLOCS.load(Ordering::SeqCst) - before, 0);
}
