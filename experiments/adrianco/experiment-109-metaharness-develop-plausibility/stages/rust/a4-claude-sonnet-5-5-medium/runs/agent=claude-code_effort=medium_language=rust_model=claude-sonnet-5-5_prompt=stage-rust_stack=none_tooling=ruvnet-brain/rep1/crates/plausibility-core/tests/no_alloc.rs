//! ADR: no allocation per sample. A counting global allocator proves it: after
//! construction and series creation, millions of observe/tick calls allocate nothing.
use plausibility_core::table::{SeriesPatch, TablePatch, SEC};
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
fn observe_tick_flush_do_not_allocate() {
    let mut c = Core::new(Params { max_series: 1000, sketch_pool: 8 });
    c.set_table(&TablePatch {
        version: Some(1),
        defaults: SeriesPatch { budget: Some(2), ..Default::default() },
        ..Default::default()
    });
    let mut n = 0u64;
    let mut sink = |_: &Record| n += 1;
    let mut x = 88172645463325252u64;
    let before = ALLOCS.load(Ordering::SeqCst);
    for i in 0..300_000i64 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let id = x % 1200; // exceeds the cap: exercises the untracked path
        let v = match x % 7 {
            0 => f64::NAN,
            1 => -1.0,
            _ => (x % 5) as f64,
        };
        let t = 1_800_000_000 * SEC + i * 700_000; // dense: climbs the whole ladder
        c.observe(&Sample { series: id, seq: Some(i as u64 / 3), event_ns: t, arrival_ns: t + 1000, value: v }, &mut sink);
        if i % 5000 == 0 {
            c.tick(t, &mut sink);
        }
    }
    c.flush(&mut sink);
    let after = ALLOCS.load(Ordering::SeqCst);
    assert_eq!(after - before, 0, "hot path allocated");
    assert!(n > 0);
    assert!(c.stats().untracked > 0);
}
