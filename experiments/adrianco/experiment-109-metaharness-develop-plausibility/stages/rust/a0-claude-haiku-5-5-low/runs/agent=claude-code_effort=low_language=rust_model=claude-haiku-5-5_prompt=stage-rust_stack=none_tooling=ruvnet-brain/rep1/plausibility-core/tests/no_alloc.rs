//! Verifies the zero-allocation claim (SPEC section 9): steady-state `observe`
//! and `tick` do not allocate, on every rung. This is its own test binary so
//! that the counting allocator sees only this test.

use plausibility_core::record::Record;
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::{Engine, Sample};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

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

#[test]
fn steady_state_observe_and_tick_do_not_allocate() {
    let series = 2_000u64;
    let mut t = Table::new(1, Thresholds::permissive(1_000_000_000));
    t.budget = 2; // so the ladder reaches every rung during the run
    t.global_budget = u64::MAX;
    let mut e = Engine::new(series as usize, t).unwrap();
    let mut count = 0u64;
    let mut sink = |_: &Record| count += 1;

    // Warm up: every series is created, and the ladder state exists.
    for id in 0..series {
        e.observe(
            &Sample {
                series: id,
                event_ns: 0,
                arrival_ns: 0,
                seq: Some(0),
                value: 1.0,
            },
            &mut sink,
        );
    }
    let mut x: u64 = 12345;
    let mut t_ns: i64 = 1;
    let before = ALLOCS.load(Ordering::SeqCst);
    for i in 0..200_000u64 {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        t_ns += 1_000_000 * ((x >> 40) % 3) as i64;
        let id = (x >> 20) % series;
        let value = (x % 1000) as f64;
        e.observe(
            &Sample {
                series: id,
                event_ns: t_ns,
                arrival_ns: t_ns,
                seq: Some(i),
                value,
            },
            &mut sink,
        );
        if i % 500 == 0 {
            e.tick(t_ns, &mut sink);
        }
    }
    let after = ALLOCS.load(Ordering::SeqCst);
    assert!(count > 0, "records were emitted");
    assert_eq!(
        after - before,
        0,
        "observe/tick allocated {} times",
        after - before
    );
}
