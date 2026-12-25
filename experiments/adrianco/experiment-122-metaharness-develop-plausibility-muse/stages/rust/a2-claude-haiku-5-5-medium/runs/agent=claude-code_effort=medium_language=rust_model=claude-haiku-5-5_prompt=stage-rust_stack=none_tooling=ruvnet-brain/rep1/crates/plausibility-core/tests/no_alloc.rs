//! Zero allocations per sample in steady state (ADR 7, SPEC.md section 2 "no allocation").
//!
//! A counting global allocator tracks allocations made on the test thread only. The
//! filter reserves its tables up front, so once every series has been created, observing
//! samples must not allocate, including through the rung transitions.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use plausibility_core::config::TableBuilder;
use plausibility_core::{Filter, Sample};

struct Counting;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = TRACKING.try_with(|t| {
            if t.get() {
                let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
            }
        });
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = TRACKING.try_with(|t| {
            if t.get() {
                let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
            }
        });
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn count_allocs<R>(f: impl FnOnce() -> R) -> (R, u64) {
    ALLOCS.with(|c| c.set(0));
    TRACKING.with(|t| t.set(true));
    let r = f();
    TRACKING.with(|t| t.set(false));
    (r, ALLOCS.with(|c| c.get()))
}

#[test]
fn steady_state_observe_does_not_allocate() {
    const SERIES: u64 = 2000;
    let mut b = TableBuilder::new(1);
    b.cold_valid_until_ns = Some(i64::MAX);
    b.default.budget = 3;
    let table = Arc::new(b.build().unwrap());
    let mut filter = Filter::new(table, SERIES as usize);
    let mut sink = |_: &plausibility_core::Record| {};

    // Warm-up: create every series (this allocates nothing either, but the tables are
    // sized at construction and this is the normal lifecycle).
    let mut seq = vec![0u64; SERIES as usize];
    for s in 0..SERIES {
        seq[s as usize] += 1;
        filter.observe(
            &Sample {
                series: s,
                seq: seq[s as usize],
                event_ns: 0,
                arrival_ns: 0,
                value: 1.0,
            },
            &mut sink,
        );
    }

    // Measured: one sample per series per window, plus bursts that climb the ladder.
    let (_, allocs) = count_allocs(|| {
        for round in 0..200u64 {
            let t = (round as i64 + 1) * 1_000_000_000;
            for s in 0..SERIES {
                seq[s as usize] += 1;
                let burst = if s % 50 == 0 { 8 } else { 1 };
                for k in 0..burst {
                    filter.observe(
                        &Sample {
                            series: s,
                            seq: seq[s as usize],
                            event_ns: t + k as i64,
                            arrival_ns: t + k as i64 + 10_000_000,
                            value: 1.0 + ((round + k) % 5) as f64,
                        },
                        &mut sink,
                    );
                    if k + 1 < burst {
                        seq[s as usize] += 1;
                    }
                }
            }
            filter.tick(t, &mut sink);
        }
    });
    assert_eq!(allocs, 0, "steady-state observe must not allocate");
    assert!(filter.stats().samples > 0);
}
