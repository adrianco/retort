//! Hot-path behavioural tests (SPEC.md §3–§8). These exercise the public API
//! end to end: the seven checks, the spike ladder, fail-open, determinism and
//! the accounting invariants.

use plausibility_core::*;

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn sample(id: u64, event: i64, arrival: i64, value: f64) -> Sample {
    Sample {
        series_id: id,
        event_time_ns: event,
        arrival_time_ns: arrival,
        value,
        seq: None,
    }
}

fn sample_seq(id: u64, event: i64, arrival: i64, value: f64, seq: u64) -> Sample {
    Sample {
        series_id: id,
        event_time_ns: event,
        arrival_time_ns: arrival,
        value,
        seq: Some(seq),
    }
}

/// A table with the cold path "valid" so UNCHECKED does not mask hazard flags.
fn cold_table() -> ThresholdTable {
    let mut t = ThresholdTable::default();
    t.cold_valid = true;
    t
}

fn entry(expected_interval_ns: u64) -> SeriesEntry {
    SeriesEntry {
        expected_interval_ns: Some(expected_interval_ns),
        cold_valid_until_ns: i64::MAX, // always fresh
        ..Default::default()
    }
}

fn filter_with(ids: &[u64], expected_interval_ns: u64, max_series: usize) -> Filter {
    let mut t = cold_table();
    for &id in ids {
        t.series.insert(id, entry(expected_interval_ns));
    }
    Filter::new(t, max_series)
}

// ---------------------------------------------------------------------------
// baseline
// ---------------------------------------------------------------------------

#[test]
fn clean_sample_passes() {
    let mut f = filter_with(&[1], 1_000_000_000, 16);
    let o = f.observe(&sample(1, 1000, 1000, 42.0));
    assert_eq!(o.verdict.flags, 0, "clean sample, cold path valid");
    assert_eq!(o.verdict.action, ACTION_PASS);
    assert_eq!(o.verdict.confidence, 255);
    assert_eq!(o.verdict.rung, RUNG_PASS);
    assert_eq!(o.verdict.format_version, FORMAT_VERSION);
    assert!(o.emit);
    assert_eq!(o.verdict.lag_ms, 0);
    assert!(o.verdict.reserved_bits_zero());
}

#[test]
fn default_config_marks_unchecked() {
    // PRFAQ default: no cold path yet, so every verdict is UNCHECKED.
    let mut f = Filter::new(ThresholdTable::default(), 16);
    let o = f.observe(&sample(1, 0, 0, 1.0));
    assert_ne!(o.verdict.flags & FLAG_UNCHECKED, 0);
    assert_eq!(o.verdict.action, ACTION_PASS, "unchecked is not a hazard");
    assert_eq!(o.verdict.confidence, 235, "255 - penalty(UNCHECKED)=20");
}

// ---------------------------------------------------------------------------
// the seven checks
// ---------------------------------------------------------------------------

#[test]
fn nan_and_inf_are_corrupted() {
    let mut f = filter_with(&[1], 1_000_000_000, 16);
    let o = f.observe(&sample(1, 0, 0, f64::NAN));
    assert_ne!(o.verdict.flags & FLAG_CORRUPTED, 0);
    assert_eq!(o.verdict.action, ACTION_ANNOTATE);
    let o = f.observe(&sample(1, 1, 1, f64::INFINITY));
    assert_ne!(o.verdict.flags & FLAG_CORRUPTED, 0);
}

#[test]
fn out_of_bounds_overflows() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            min: Some(0.0),
            max: Some(100.0),
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    assert_ne!(
        f.observe(&sample(1, 0, 0, 150.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
    assert_ne!(
        f.observe(&sample(1, 1, 1, -5.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
    assert_eq!(
        f.observe(&sample(1, 2, 2, 50.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
}

#[test]
fn sign_violation_overflows() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            sign: Some(1),
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    assert_ne!(
        f.observe(&sample(1, 0, 0, -1.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
    assert_eq!(
        f.observe(&sample(1, 1, 1, 1.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
}

#[test]
fn monotonic_reset_overflows() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            monotonic: Some(true),
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    f.observe(&sample(1, 0, 0, 10.0));
    assert_ne!(
        f.observe(&sample(1, 1, 1, 5.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
    assert_eq!(
        f.observe(&sample(1, 2, 2, 20.0)).verdict.flags & FLAG_OVERFLOWED,
        0
    );
}

#[test]
fn max_step_exceeded_corrupts() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            max_step: Some(5.0),
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    f.observe(&sample(1, 0, 0, 10.0));
    assert_ne!(
        f.observe(&sample(1, 1, 1, 20.0)).verdict.flags & FLAG_CORRUPTED,
        0
    );
    assert_eq!(
        f.observe(&sample(1, 2, 2, 23.0)).verdict.flags & FLAG_CORRUPTED,
        0
    );
}

#[test]
fn seq_out_of_order() {
    let mut f = filter_with(&[1], 1_000_000_000, 16);
    f.observe(&sample_seq(1, 0, 0, 1.0, 5));
    assert_ne!(
        f.observe(&sample_seq(1, 1, 1, 2.0, 3)).verdict.flags & FLAG_OUT_OF_ORDER,
        0
    );
    // last_seq stays at the max (5); 9 > 5 so not out of order
    assert_eq!(
        f.observe(&sample_seq(1, 2, 2, 3.0, 9)).verdict.flags & FLAG_OUT_OF_ORDER,
        0
    );
}

#[test]
fn event_time_out_of_order() {
    let mut f = filter_with(&[1], 1_000_000_000, 16);
    f.observe(&sample(1, 1000, 1000, 1.0));
    assert_ne!(
        f.observe(&sample(1, 500, 1001, 2.0)).verdict.flags & FLAG_OUT_OF_ORDER,
        0
    );
}

#[test]
fn delayed_when_lag_at_or_over_budget() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            lag_budget_ns: Some(1000),
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    assert_eq!(
        f.observe(&sample(1, 0, 999, 1.0)).verdict.flags & FLAG_DELAYED,
        0
    );
    assert_ne!(
        f.observe(&sample(1, 1000, 2000, 2.0)).verdict.flags & FLAG_DELAYED,
        0
    );
}

#[test]
fn lag_ms_computed() {
    let mut f = filter_with(&[1], 1_000_000_000_000, 16);
    // lag = 2_500_000 ns = 2 ms (budget huge so no DELAYED)
    let o = f.observe(&sample(1, 0, 2_500_000, 1.0));
    assert_eq!(o.verdict.lag_ms, 2);
}

#[test]
fn too_rapid_over_window_budget() {
    let mut t = cold_table();
    t.budget = 3;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut rapid = false;
    for i in 0..5 {
        let o = f.observe(&sample(1, i * 1000, i * 1000, 1.0));
        if o.verdict.flags & FLAG_TOO_RAPID != 0 {
            rapid = true;
        }
    }
    assert!(rapid, "expected TOO_RAPID once count exceeds budget");
}

#[test]
fn too_infrequent_on_gap() {
    let mut t = cold_table();
    t.series.insert(1, entry(1000));
    let mut f = Filter::new(t, 16);
    f.observe(&sample(1, 0, 0, 1.0));
    f.observe(&sample(1, 1000, 1000, 2.0));
    // interval 49000 > ewma*3
    assert_ne!(
        f.observe(&sample(1, 2000, 50000, 3.0)).verdict.flags & FLAG_TOO_INFREQUENT,
        0
    );
}

#[test]
fn missing_fires_after_deadline() {
    let mut t = cold_table();
    t.series.insert(1, entry(1000));
    let mut f = Filter::new(t, 16);
    f.observe(&sample(1, 0, 0, 1.0)); // deadline = 0 + 3*1000
    assert!(f.tick(2999).is_empty());
    let recs = f.tick(3000);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].kind, RecordKind::Missing);
    assert_eq!(recs[0].series_id, 1);
    assert_ne!(recs[0].verdict.flags & FLAG_MISSING, 0);
    assert_eq!(recs[0].verdict.action, ACTION_ANNOTATE);
}

// ---------------------------------------------------------------------------
// spike ladder
// ---------------------------------------------------------------------------

#[test]
fn rung_thresholds() {
    // budget=2: c<=2 rung0, 2<c<=8 rung1, 8<c<=32 rung2, c>32 rung3
    let mut t = cold_table();
    t.budget = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut rungs = Vec::new();
    for i in 0..40 {
        let o = f.observe(&sample(1, i * 10, i * 10, i as f64));
        f.take_pending();
        rungs.push(o.verdict.rung);
    }
    assert_eq!(rungs[0], RUNG_PASS);
    assert_eq!(rungs[1], RUNG_PASS);
    assert_eq!(rungs[2], RUNG_DEDUP); // c=3
    assert_eq!(rungs[7], RUNG_DEDUP); // c=8
    assert_eq!(rungs[8], RUNG_SUMMARISE); // c=9 escalates to rung 2
    assert_eq!(rungs[39], RUNG_SAMPLE); // c=40
}

#[test]
fn dedup_run_at_rung1() {
    let mut t = cold_table();
    t.budget = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut emitted = 0;
    for i in 0..2 {
        if f.observe(&sample(1, i, i, 7.0)).emit {
            emitted += 1;
        }
        f.take_pending();
    }
    assert_eq!(emitted, 2, "two rung-0 samples emit");
    for i in 2..8 {
        let o = f.observe(&sample(1, i * 10, i * 10, 7.0));
        assert!(!o.emit, "rung-1 samples fold");
        assert_eq!(o.verdict.action, ACTION_DEDUP);
        f.take_pending();
    }
    let recs = f.flush();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].kind, RecordKind::Run);
    match recs[0].payload {
        Payload::Run { count, value, .. } => {
            assert_eq!(count, 6);
            assert_eq!(value, 7.0);
        }
        _ => panic!("expected run payload"),
    }
    assert_eq!(recs[0].verdict.suppressed, 5);
    assert_ne!(recs[0].verdict.flags & FLAG_SUMMARISED, 0);
}

#[test]
fn dedup_splits_on_value_change() {
    let mut t = cold_table();
    t.budget = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut runs = Vec::new();
    for i in 0..10 {
        let v = if i < 5 { 1.0 } else { 2.0 };
        f.observe(&sample(1, i * 10, i * 10, v));
        if let Some(r) = f.take_pending() {
            runs.push(r);
        }
    }
    // values 1.0 x5 then 2.0 x5 at rung1 produce runs; first value's run is
    // closed when 2.0 arrives. Count runs with value 1.0.
    let one_runs: Vec<_> = runs
        .iter()
        .filter(|r| matches!(r.payload, Payload::Run { value, .. } if value == 1.0))
        .collect();
    assert!(!one_runs.is_empty(), "expected a run for value 1.0");
}

#[test]
fn summarise_at_rung2() {
    let mut t = cold_table();
    t.budget = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    for i in 0..12 {
        f.observe(&sample(1, i * 10, i * 10, i as f64));
        f.take_pending();
    }
    let recs = f.flush();
    let summary = recs
        .iter()
        .find(|r| r.kind == RecordKind::Summary)
        .expect("summary record");
    match summary.payload {
        Payload::Summary {
            count,
            sum,
            min,
            max,
            ..
        } => {
            // summary covers the rung-2 samples: values 8,9,10,11
            assert_eq!(count, 4);
            assert_eq!(sum, 38.0);
            assert_eq!(min, 8.0);
            assert_eq!(max, 11.0);
        }
        _ => panic!("expected summary payload"),
    }
    assert_eq!(summary.verdict.suppressed, 3);
    assert_ne!(summary.verdict.flags & FLAG_SUMMARISED, 0);
}

#[test]
fn sampling_at_rung3() {
    let mut t = cold_table();
    t.budget = 2;
    t.sample_keep = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut kept = 0;
    let mut dropped = 0;
    for i in 0..40 {
        let o = f.observe(&sample(1, i * 10, i * 10, i as f64));
        f.take_pending();
        if o.verdict.rung == RUNG_SAMPLE {
            if o.emit {
                kept += 1;
            } else {
                dropped += 1;
            }
        }
    }
    // rung-3 samples are i=32..39 (c=33..40); sample_counter 1..8, keep on
    // counter%2==0 -> counters 2,4,6,8 kept.
    assert_eq!(kept, 4);
    assert_eq!(dropped, 4);
    assert_eq!(f.metrics().samples_dropped_by_sampler, 4);
}

#[test]
fn deescalation_one_rung_per_window() {
    let mut t = cold_table();
    t.budget = 2;
    t.window_ns = 1000; // small window so rollover happens quickly
    t.series.insert(1, entry(100));
    let mut f = Filter::new(t, 16);
    // push into rung 1 within window 0
    for i in 0..5 {
        f.observe(&sample(1, i * 10, i * 10, 1.0));
        f.take_pending();
    }
    // a sample in a new window de-escalates at most one rung
    let o = f.observe(&sample(1, 1000, 1000, 2.0));
    assert!(
        o.verdict.rung <= RUNG_DEDUP,
        "de-escalated by at most one rung"
    );
}

// ---------------------------------------------------------------------------
// fail-open / bounded state
// ---------------------------------------------------------------------------

#[test]
fn over_cap_passes_through_unchecked() {
    let mut f = filter_with(&[1, 2], 1_000_000_000, 2);
    f.observe(&sample(1, 0, 0, 1.0));
    f.observe(&sample(2, 0, 0, 2.0));
    let o = f.observe(&sample(3, 0, 0, 3.0));
    assert_ne!(o.verdict.flags & FLAG_UNCHECKED, 0);
    assert_eq!(o.verdict.action, ACTION_PASS);
    assert!(o.emit, "over-cap sample still emits (pass-through)");
    assert_eq!(f.metrics().over_cap_samples, 1);
}

#[test]
fn cold_flags_applied_when_valid() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            cold_flags: FLAG_DEGRADATION,
            cold_valid_until_ns: i64::MAX,
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    let o = f.observe(&sample(1, 0, 0, 1.0));
    assert_ne!(o.verdict.flags & FLAG_DEGRADATION, 0);
    assert_eq!(o.verdict.flags & FLAG_UNCHECKED, 0, "cold path valid");
}

#[test]
fn expired_cold_flags_fall_back_to_unchecked() {
    let mut t = cold_table();
    t.series.insert(
        1,
        SeriesEntry {
            cold_flags: FLAG_DEGRADATION,
            cold_valid_until_ns: 100, // expires after t=100
            ..Default::default()
        },
    );
    let mut f = Filter::new(t, 16);
    let o = f.observe(&sample(1, 0, 50, 1.0)); // valid
    assert_ne!(o.verdict.flags & FLAG_DEGRADATION, 0);
    let o = f.observe(&sample(1, 1, 200, 2.0)); // expired
    assert_eq!(o.verdict.flags & FLAG_DEGRADATION, 0);
    assert_ne!(o.verdict.flags & FLAG_UNCHECKED, 0);
}

// ---------------------------------------------------------------------------
// invariants
// ---------------------------------------------------------------------------

#[test]
fn reserved_bits_always_zero() {
    let mut f = filter_with(&[1], 1000, 16);
    for i in 0..200 {
        let o = f.observe(&sample(1, i, i, (i % 5) as f64));
        assert!(o.verdict.reserved_bits_zero());
        if let Some(r) = f.take_pending() {
            assert!(r.verdict.reserved_bits_zero());
        }
    }
}

#[test]
fn deterministic_same_stream() {
    fn run() -> Vec<[u8; 16]> {
        let mut t = cold_table();
        t.budget = 3;
        t.series.insert(1, entry(1000));
        let mut f = Filter::new(t, 16);
        let mut out = Vec::new();
        for i in 0..50 {
            let o = f.observe(&sample(1, i * 100, i * 100, (i % 7) as f64));
            out.push(o.verdict.to_bytes());
            if let Some(r) = f.take_pending() {
                out.push(r.verdict.to_bytes());
            }
        }
        for r in f.flush() {
            out.push(r.verdict.to_bytes());
        }
        out
    }
    assert_eq!(run(), run());
}

#[test]
fn accounting_dedup_records_every_sample() {
    // 8 identical samples, budget 2: 2 emit at rung 0, 6 fold into one run of
    // count 6. Records account for 2*1 + 1*(1+5) = 8 samples.
    let mut t = cold_table();
    t.budget = 2;
    t.series.insert(1, entry(1_000_000_000));
    let mut f = Filter::new(t, 16);
    let mut accounted = 0u32;
    for i in 0..8 {
        let o = f.observe(&sample(1, i * 10, i * 10, 7.0));
        if o.emit {
            accounted += 1;
        }
        if let Some(r) = f.take_pending() {
            accounted += 1 + r.verdict.suppressed;
        }
    }
    for r in f.flush() {
        accounted += 1 + r.verdict.suppressed;
    }
    assert_eq!(accounted, 8);
    assert_eq!(f.metrics().samples_observed, 8);
}

#[test]
fn observe_never_panics_on_adversarial_input() {
    // Invariant 3: no panics on any input, including extremes.
    let mut f = filter_with(&[1, 2, 3], 1, 4);
    let values = [
        0.0,
        -0.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
        f64::MIN,
        1e-300,
        -1e-300,
        123.456,
    ];
    let mut t = 0i64;
    for i in 0..100 {
        let v = values[i % values.len()];
        let o = f.observe(&Sample {
            series_id: (i % 5) as u64,
            event_time_ns: t,
            arrival_time_ns: t,
            value: v,
            seq: Some(i as u64),
        });
        assert!(o.verdict.reserved_bits_zero());
        t += 7;
        f.take_pending();
    }
    let _ = f.tick(i64::MAX);
    let _ = f.flush();
}
