//! The hot path must not allocate per sample (ADR 7, DESIGN goals).
use plausibility_core::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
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
static A: Counting = Counting;

#[test]
fn observe_tick_flush_never_allocate() {
    let mut t = ThresholdTable::new(1);
    t.default.budget = 4;
    t.default.max = 1e6;
    let mut f = Filter::new(50, t);
    let mut sum = 0u64;
    let before = ALLOCS.load(Ordering::SeqCst);
    for i in 0..200_000i64 {
        // dense bursts walk the ladder through all rungs; 60 ids exceed the 50-series cap
        let at = (i / 100) * 1_000_000_000 + (i % 100) * 1000;
        let s = Sample { series: if i % 10 == 0 { 100 + (i / 10 % 60) as u64 } else { (i % 3) as u64 }, has_seq: true, seq: i as u64, event_ns: at, arrival_ns: at, value: (i % 9) as f64 };
        f.observe(&s, &mut |r: &Record| sum += r.verdict.suppressed as u64);
        if i % 1000 == 0 {
            f.tick(at, &mut |_: &Record| {});
        }
    }
    f.flush(&mut |_: &Record| {});
    assert_eq!(ALLOCS.load(Ordering::SeqCst) - before, 0);
    assert!(sum > 0);
}
