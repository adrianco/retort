//! Proves the hot path allocates nothing per sample (SPEC.md §12, ADR 5).
//!
//! A counting global allocator wraps the system allocator. Outside a tight
//! measurement window it is fully transparent; inside the window every call to
//! the global allocator is counted. `observe` must not allocate, so the count
//! must stay at zero across a long stream that exercises every rung of the
//! spike ladder.
//!
//! This lives in its own integration-test binary so the process-global
//! allocator and the measurement window are not disturbed by other tests.
//! `tick`/`flush` are control-plane and may allocate (they return `Vec`s); the
//! no-allocation guarantee is specifically about the per-sample `observe`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use plausibility_core::*;

static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        // The default `realloc`/`alloc_zeroed` route through `alloc`, so every
        // allocation path is counted.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

fn make_table() -> ThresholdTable {
    let mut t = ThresholdTable::default();
    t.cold_valid = true;
    t.budget = 10; // small: a short stream climbs to rung 3
    for id in 0..4u64 {
        t.series.insert(
            id,
            SeriesEntry {
                expected_interval_ns: Some(1_000_000),
                cold_valid_until_ns: i64::MAX,
                ..Default::default()
            },
        );
    }
    t
}

fn make_samples(n: usize) -> Vec<Sample> {
    (0..n)
        .map(|i| Sample {
            series_id: (i % 4) as u64,
            event_time_ns: i as i64,
            arrival_time_ns: i as i64,
            value: (i % 100) as f64,
            seq: Some(i as u64),
        })
        .collect()
}

#[test]
fn observe_allocates_nothing_per_sample() {
    // Warm-up filter: exercises any lazy first-use initialisation in std with
    // counting off, so the measurement window is not polluted by one-time set
    // up. This filter is then dropped.
    {
        let mut f = Filter::new(make_table(), 64);
        for s in &make_samples(500) {
            f.observe(s);
            f.take_pending();
        }
        f.flush();
    }

    // Measurement filter: fresh state so the stream climbs rung 0 -> 1 -> 2 ->
    // 3 (budget 10, 2000 samples), exercising dedup, summarise and sampling.
    let mut f = Filter::new(make_table(), 64);
    let samples = make_samples(2000);

    ALLOCS.store(0, Ordering::Relaxed);

    // ---- measurement window: only observe/take_pending run here ----
    COUNTING.store(true, Ordering::Relaxed);
    let mut emitted = 0u64;
    for s in &samples {
        let o = f.observe(s);
        if o.emit {
            emitted += 1;
        }
        f.take_pending();
    }
    COUNTING.store(false, Ordering::Relaxed);
    // ---------------------------------------------------------------

    let allocs = ALLOCS.load(Ordering::Relaxed);
    assert_eq!(
        allocs,
        0,
        "observe allocated {} times across {} samples",
        allocs,
        samples.len()
    );
    assert!(emitted > 0, "sanity: the stream should emit records");
    // The stream must have reached the sampling rung (c > 4*budget = 40).
    assert!(
        f.metrics().samples_dropped_by_sampler > 0,
        "sanity: rung-3 sampling should have dropped samples"
    );
}
