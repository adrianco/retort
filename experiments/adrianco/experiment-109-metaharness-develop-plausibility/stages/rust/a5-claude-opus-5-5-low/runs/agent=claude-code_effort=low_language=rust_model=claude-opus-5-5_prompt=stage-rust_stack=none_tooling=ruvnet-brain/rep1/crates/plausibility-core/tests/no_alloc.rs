//! observe, tick and flush must not allocate (DESIGN.md goals, PRFAQ acceptance).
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::SeqCst);
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static A: Counting = Counting;

#[test]
fn hot_path_does_not_allocate() {
    let n = 10_000u64;
    let mut f = Filter::new(ThresholdTable::default(), n as usize);
    let mut sink_count = 0u64;
    let mut sink = |_: &Record| sink_count += 1;
    let before = ALLOCS.load(Ordering::SeqCst);
    let mut t = 0i64;
    for round in 0..20i64 {
        for id in 0..n + 100 {
            t += 1000;
            let v = if id % 50 == 0 { f64::NAN } else { (round % 3) as f64 };
            f.observe(&Sample { series: id, event_ns: t - 5_000_000, arrival_ns: t, seq: Some(round as u64), value: v }, &mut sink);
        }
        // a burst on one series to climb the ladder
        for k in 0..500 {
            t += 10;
            f.observe(&Sample { series: 7, event_ns: t, arrival_ns: t, seq: None, value: (k % 2) as f64 }, &mut sink);
        }
        f.tick(t, &mut sink);
    }
    f.tick(t + 1_000_000_000_000, &mut sink);
    f.flush(&mut sink);
    let after = ALLOCS.load(Ordering::SeqCst);
    assert_eq!(after - before, 0, "allocations on the hot path");
    assert!(sink_count > 0);
}
