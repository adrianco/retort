//! Property-style tests over randomized streams (SPEC.md §13). No external
//! test crates (the core stays dependency-free, ADR 10); a small in-file
//! SplitMix64 PRNG drives the streams so they are fully reproducible.
//!
//! Properties checked on every sample:
//! - verdict invariants: confidence == 255 - penalty(flags), reserved bits
//!   zero, 16-byte wire round-trip, action follows the rung/flags rule;
//! - determinism: the same seed produces a byte-identical verdict + record
//!   stream across independent filters;
//! - panic-freedom on adversarial values and times (invariant 3);
//! - bounded state: the series table never exceeds max_series.

use plausibility_core::*;

// ---------------------------------------------------------------------------
// in-file PRNG (SplitMix64) — reproducible, no dependencies
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_add(1))
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_value(rng: &mut Rng) -> f64 {
    match rng.below(20) {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => f64::NEG_INFINITY,
        3 => f64::MAX,
        4 => f64::MIN,
        5 => -0.0,
        n if n < 10 => (rng.below(2000) as f64) - 1000.0, // small ints
        _ => {
            let m = rng.next() >> 11;
            (m as f64) / 1e6 // positive floats
        }
    }
}

fn random_stream(seed: u64, n: usize, num_series: u64) -> Vec<Sample> {
    let mut rng = Rng::new(seed);
    let mut arrival = 0i64;
    let mut event = 0i64;
    let mut seq = 0u64;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        // arrival is monotonic non-decreasing (driver contract)
        arrival += rng.below(50) as i64;
        // event tracks arrival but occasionally jumps backward (out-of-order)
        if rng.below(10) == 0 {
            event = (event as i64).wrapping_sub(rng.below(100) as i64);
        } else {
            event += rng.below(60) as i64;
        }
        let use_seq = rng.below(2) == 0;
        if use_seq {
            seq += rng.below(3); // may repeat -> out of order
        }
        out.push(Sample {
            series_id: rng.below(num_series),
            event_time_ns: event,
            arrival_time_ns: arrival,
            value: random_value(&mut rng),
            seq: if use_seq { Some(seq) } else { None },
        });
    }
    out
}

fn make_table(num_series: u64, budget: u32) -> ThresholdTable {
    let mut t = ThresholdTable::default();
    t.cold_valid = true;
    t.budget = budget;
    for id in 0..num_series {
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

fn record_fingerprint(r: &Record) -> String {
    let mut s = format!(
        "{}:{}:{}",
        r.kind.name(),
        r.series_id,
        r.verdict
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    match r.payload {
        Payload::Sample {
            value,
            event_time_ns,
            arrival_time_ns,
            seq,
        } => {
            s += &format!(
                "|S:{}:{}:{}:{:?}",
                value.to_bits(),
                event_time_ns,
                arrival_time_ns,
                seq
            );
        }
        Payload::Run {
            value,
            count,
            first_event_ns,
            last_event_ns,
            first_arrival_ns,
            last_arrival_ns,
        } => {
            s += &format!(
                "|R:{}:{}:{}:{}:{}:{}",
                value.to_bits(),
                count,
                first_event_ns,
                last_event_ns,
                first_arrival_ns,
                last_arrival_ns
            );
        }
        Payload::Summary {
            count,
            sum,
            min,
            max,
            last,
            window_start_ns,
            window_end_ns,
            first_arrival_ns,
            last_arrival_ns,
            sketch,
        } => {
            s += &format!(
                "|M:{}:{}:{}:{}:{}:{}:{}:{}:{}:{:?}",
                count,
                sum.to_bits(),
                min.to_bits(),
                max.to_bits(),
                last.to_bits(),
                window_start_ns,
                window_end_ns,
                first_arrival_ns,
                last_arrival_ns,
                sketch
            );
        }
        Payload::Missing { deadline_ns } => {
            s += &format!("|X:{deadline_ns}");
        }
    }
    s
}

/// Run a stream through a fresh filter, returning a deterministic fingerprint
/// of every verdict and every emitted record (pending drained each step, plus
/// ticks and a final flush).
fn run_fingerprint(seed: u64, n: usize, num_series: u64, budget: u32, max_series: usize) -> String {
    let samples = random_stream(seed, n, num_series);
    let mut f = Filter::new(make_table(num_series, budget), max_series);
    let mut fp = String::new();
    for s in &samples {
        let o = f.observe(s);
        fp += &o
            .verdict
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        fp += if o.emit { "E" } else { "-" };
        if let Some(r) = f.take_pending() {
            fp += &record_fingerprint(&r);
        }
    }
    for r in f.tick(i64::MAX) {
        fp += &record_fingerprint(&r);
    }
    for r in f.flush() {
        fp += &record_fingerprint(&r);
    }
    fp
}

// ---------------------------------------------------------------------------
// properties
// ---------------------------------------------------------------------------

#[test]
fn verdict_invariants_hold_over_random_streams() {
    for seed in 0..8u64 {
        let samples = random_stream(seed * 7919 + 13, 400, 5);
        let mut f = Filter::new(make_table(5, 20), 64);
        for s in &samples {
            let o = f.observe(s);
            let v = o.verdict;
            // confidence is exactly 255 - penalty(flags)
            assert_eq!(
                v.confidence as u16,
                255u16.saturating_sub(penalty(v.flags)),
                "seed {seed}: confidence mismatch"
            );
            // reserved bits are zero
            assert!(v.reserved_bits_zero(), "seed {seed}: reserved bits set");
            // wire round-trip
            assert_eq!(Verdict::from_bytes(&v.to_bytes()), v, "seed {seed}: wire");
            // action follows the rung/flags rule
            let expected_action = if v.rung == RUNG_PASS {
                if v.flags & HAZARD_BITS != 0 {
                    ACTION_ANNOTATE
                } else {
                    ACTION_PASS
                }
            } else {
                action_rung(v.rung)
            };
            assert_eq!(v.action, expected_action, "seed {seed}: action rule");
            // rung is always a valid ladder rung
            assert!(v.rung <= RUNG_SAMPLE, "seed {seed}: bad rung");
            if let Some(r) = f.take_pending() {
                assert!(r.verdict.reserved_bits_zero());
                assert_eq!(
                    r.verdict.confidence as u16,
                    255u16.saturating_sub(penalty(r.verdict.flags))
                );
            }
        }
    }
}

#[test]
fn deterministic_across_independent_filters() {
    for seed in 0..5u64 {
        let a = run_fingerprint(seed + 1, 300, 4, 15, 64);
        let b = run_fingerprint(seed + 1, 300, 4, 15, 64);
        assert_eq!(a, b, "seed {seed}: non-deterministic output");
        assert!(!a.is_empty());
    }
    // different seeds should (very likely) diverge
    let a = run_fingerprint(1, 300, 4, 15, 64);
    let b = run_fingerprint(2, 300, 4, 15, 64);
    assert_ne!(a, b, "different seeds produced identical streams");
}

#[test]
fn no_panics_on_adversarial_streams() {
    // invariant 3: never panic, whatever the input
    let seeds = [0u64, 1, u64::MAX, 0xDEADBEEF];
    for seed in seeds {
        let samples = random_stream(seed, 200, 8);
        let mut f = Filter::new(make_table(8, 5), 16);
        for s in &samples {
            let o = f.observe(s);
            let _ = o.verdict;
            f.take_pending();
        }
        let _ = f.tick(0);
        let _ = f.tick(i64::MIN);
        let _ = f.tick(i64::MAX);
        let _ = f.flush();
    }
}

#[test]
fn state_is_bounded() {
    // more distinct series than max_series -> over-cap pass-through, table full
    let max = 8;
    let mut f = Filter::new(make_table(100, 50), max);
    let mut over_cap = 0u64;
    for i in 0..100u64 {
        let o = f.observe(&Sample {
            series_id: i,
            event_time_ns: 0,
            arrival_time_ns: i as i64,
            value: 1.0,
            seq: None,
        });
        if o.verdict.flags & FLAG_UNCHECKED != 0 && o.emit {
            over_cap += 1;
        }
        f.take_pending();
    }
    // exactly 100 - max samples exceed the cap
    let expected_over_cap = (100 - max) as u64;
    assert_eq!(
        f.metrics().over_cap_samples,
        expected_over_cap,
        "over-cap count should match excess series"
    );
    assert_eq!(over_cap, expected_over_cap);
    assert_eq!(f.metrics().samples_observed, 100);
}

#[test]
fn rung_never_deescalates_within_a_window() {
    // Within one arrival window a series' rung is monotonically non-decreasing;
    // only a rollover may drop it (by at most one). Use a huge window so all
    // samples stay in window 0. Rung is per-series, so track it per series.
    let num_series = 3u64;
    let samples = random_stream(42, 300, num_series);
    let mut t = make_table(num_series, 10);
    t.window_ns = 1_000_000_000_000; // huge: everything in window 0
    let mut f = Filter::new(t, 16);
    let mut last_rung = vec![0u8; num_series as usize];
    for s in &samples {
        let o = f.observe(s);
        let sid = s.series_id as usize;
        assert!(
            o.verdict.rung >= last_rung[sid],
            "series {sid}: rung decreased within a window: {} -> {}",
            last_rung[sid],
            o.verdict.rung
        );
        last_rung[sid] = o.verdict.rung;
        f.take_pending();
    }
}
