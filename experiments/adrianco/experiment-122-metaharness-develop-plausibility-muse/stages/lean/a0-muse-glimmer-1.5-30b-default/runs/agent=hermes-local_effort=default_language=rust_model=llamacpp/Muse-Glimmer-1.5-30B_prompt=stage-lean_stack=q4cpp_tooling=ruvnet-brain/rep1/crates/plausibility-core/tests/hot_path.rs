//! Behavioural tests for the hot path, one group per check and per ladder rung.
//! Expectations follow SPEC.md; the numbers are worked out there.

use std::sync::Arc;

use plausibility_core::config::{SeriesConfig, TableBuilder};
use plausibility_core::verdict::{action, confidence_for, flags as f, FORMAT_VERSION};
use plausibility_core::{Filter, Record, RecordKind, Sample, VecSink};

const MS: i64 = 1_000_000;
const S: i64 = 1_000_000_000;

/// A sample whose arrival is `event + lag`.
fn samp(series: u64, seq: u64, event_ns: i64, lag_ns: i64, value: f64) -> Sample {
    Sample {
        series,
        seq,
        event_ns,
        arrival_ns: event_ns + lag_ns,
        value,
    }
}

/// Table with the cold path valid for the whole run, so `UNCHECKED` is not set.
fn cold_table(version: u16) -> TableBuilder {
    let mut b = TableBuilder::new(version);
    b.cold_valid_until_ns = Some(i64::MAX);
    b
}

fn filter(b: &TableBuilder, max_series: usize) -> Filter {
    Filter::new(Arc::new(b.build().unwrap()), max_series)
}

fn run(f: &mut Filter, samples: &[Sample]) -> Vec<Record> {
    let mut sink = VecSink::default();
    for s in samples {
        f.observe(s, &mut sink);
    }
    sink.0
}

fn of_kind(recs: &[Record], k: RecordKind) -> Vec<Record> {
    recs.iter().filter(|r| r.kind == k).cloned().collect()
}

/// Feeds the cold-valid default table one-second samples with a 45 ms lag.
fn steady(f: &mut Filter, series: u64, n: u64, value: impl Fn(u64) -> f64) -> Vec<Record> {
    let samples: Vec<Sample> = (0..n)
        .map(|i| samp(series, i + 1, i as i64 * S, 45 * MS, value(i)))
        .collect();
    run(f, &samples)
}

// ---- verdict on clean data -----------------------------------------------------------

#[test]
fn clean_stream_has_no_flags_and_passes() {
    let mut f = filter(&cold_table(1), 16);
    let recs = steady(&mut f, 1, 60, |i| 100.0 + (i % 7) as f64);
    assert_eq!(recs.len(), 60);
    for r in &recs {
        assert_eq!(r.kind, RecordKind::Sample);
        assert_eq!(r.verdict.flags, 0, "{r:?}");
        assert_eq!(r.verdict.action, action::PASS);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.suppressed, 0);
        assert_eq!(r.verdict.format_version, FORMAT_VERSION);
        assert_eq!(r.verdict.threshold_version, 1);
        assert_eq!(r.verdict.lag_ms, 45);
        assert_eq!(r.count, 1);
    }
}

#[test]
fn without_a_cold_path_every_record_is_unchecked() {
    let mut f = filter(&TableBuilder::new(2), 16);
    let recs = steady(&mut f, 1, 5, |_| 10.0);
    for r in &recs {
        assert_eq!(r.verdict.flags, f::UNCHECKED);
        assert_eq!(r.verdict.action, action::ANNOTATE);
        assert_eq!(r.verdict.confidence, 255 - 32);
    }
}

#[test]
fn cold_validity_expires_and_cold_flags_apply_only_while_valid() {
    let mut b = TableBuilder::new(4);
    b.cold_valid_until_ns = Some(5 * S);
    b.cold_flags.insert(1, f::ZEROED);
    let mut f = filter(&b, 16);
    let recs = steady(&mut f, 1, 10, |_| 10.0);
    for r in &recs {
        if r.first_arrival_ns <= 5 * S {
            assert_eq!(r.verdict.flags, f::ZEROED, "valid cold result carries its bits");
        } else {
            assert_eq!(r.verdict.flags, f::UNCHECKED, "expired cold result is unknown");
        }
    }
}

// ---- hazard 1: missing ----------------------------------------------------------------

#[test]
fn tick_past_the_deadline_emits_one_missing_record_at_the_deadline() {
    let mut f = filter(&cold_table(1), 16);
    steady(&mut f, 1, 4, |_| 10.0); // last event 3 s, arrival 3.045 s
    let mut sink = VecSink::default();
    f.tick(9 * S, &mut sink); // deadline = 3.045 s + 6 * 1 s = 9.045 s: not yet passed
    assert!(sink.0.is_empty());
    f.tick(10 * S, &mut sink);
    f.tick(20 * S, &mut sink);
    assert_eq!(sink.0.len(), 1, "missing is reported once per silence");
    let m = sink.0[0];
    assert_eq!(m.kind, RecordKind::Missing);
    assert_eq!(m.verdict.flags, f::MISSING);
    assert_eq!(m.verdict.confidence, 0);
    assert_eq!(m.count, 1);
    assert_eq!(m.first_arrival_ns, 3 * S + 45 * MS + 6 * S);
    assert_eq!(m.series, 1);
}

#[test]
fn a_late_sample_fires_staleness_before_itself_and_is_not_infrequent() {
    let mut f = filter(&cold_table(1), 16);
    steady(&mut f, 1, 4, |_| 10.0);
    let late = samp(1, 5, 30 * S, 45 * MS, 10.0);
    let recs = run(&mut f, &[late]);
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].kind, RecordKind::Missing);
    assert_eq!(recs[1].kind, RecordKind::Sample);
    assert_eq!(recs[1].verdict.flags & f::INFREQUENT, 0, "the gap is reported as missing, not as a stretched interval");
    // The silence must not have taught the interval baseline a 26 s interval.
    let next = samp(1, 6, 31 * S, 45 * MS, 10.0);
    let recs = run(&mut f, &[next]);
    assert_eq!(recs[0].verdict.flags, 0);
}

#[test]
fn resume_after_missing_rearms_the_deadline() {
    let mut f = filter(&cold_table(1), 16);
    steady(&mut f, 1, 3, |_| 10.0);
    let mut sink = VecSink::default();
    f.tick(60 * S, &mut sink);
    assert_eq!(sink.0.len(), 1);
    let recs = run(&mut f, &[samp(1, 4, 60 * S, 45 * MS, 10.0)]);
    assert_eq!(recs[0].verdict.flags, 0);
    let mut sink = VecSink::default();
    f.tick(60 * S + 500 * MS + 6 * S + 1, &mut sink);
    assert_eq!(sink.0.len(), 1, "a second silence is reported again");
}

#[test]
fn several_missing_series_fire_in_deadline_then_series_order() {
    let mut f = filter(&cold_table(1), 16);
    run(&mut f, &[samp(7, 1, 0, 0, 1.0), samp(3, 1, 0, 0, 1.0), samp(5, 1, S, 0, 1.0)]);
    let mut sink = VecSink::default();
    f.tick(100 * S, &mut sink);
    let order: Vec<u64> = sink.0.iter().map(|r| r.series).collect();
    assert_eq!(order, vec![3, 7, 5], "deadline 6 s for 3 and 7, then 7 s for 5");
}

// ---- hazard 3: overflow ---------------------------------------------------------------

#[test]
fn counter_reset_is_overflow_on_a_monotonic_series() {
    let mut b = cold_table(1);
    b.series.insert(
        1,
        SeriesConfig {
            monotonic: true,
            type_min: 0.0,
            type_max: 4_294_967_295.0,
            max_step: 1000.0,
            ..SeriesConfig::default()
        },
    );
    let mut f = filter(&b, 16);
    let vals = [4_294_967_290.0, 4_294_967_295.0, 3.0, 10.0];
    let recs = steady(&mut f, 1, 4, |i| vals[i as usize]);
    assert_eq!(recs[0].verdict.flags, 0);
    assert_eq!(recs[1].verdict.flags & f::OVERFLOW, 0);
    assert_ne!(recs[2].verdict.flags & f::OVERFLOW, 0, "wrap past the type bound");
    assert_ne!(recs[2].verdict.flags & f::CORRUPT, 0, "and the step is also a step");
}

#[test]
fn a_sign_flip_on_an_unsigned_type_is_overflow() {
    let mut b = cold_table(1);
    b.series.insert(
        1,
        SeriesConfig {
            type_min: 0.0,
            type_max: 4_294_967_295.0,
            ..SeriesConfig::default()
        },
    );
    let mut f = filter(&b, 16);
    let recs = steady(&mut f, 1, 2, |i| if i == 0 { 50.0 } else { -50.0 });
    assert_eq!(recs[1].verdict.flags & f::OVERFLOW, f::OVERFLOW);
}

// ---- hazard 4: corrupt ----------------------------------------------------------------

#[test]
fn non_finite_and_out_of_bounds_values_are_corrupt_not_overflow() {
    let mut b = cold_table(1);
    b.default.lo = 0.0;
    b.default.hi = 1e6;
    let mut f = filter(&b, 16);
    let recs = steady(&mut f, 1, 4, |i| match i {
        1 => f64::NAN,
        2 => f64::INFINITY,
        3 => 5e9,
        _ => 10.0,
    });
    assert_eq!(recs[1].verdict.flags, f::CORRUPT);
    assert_eq!(recs[2].verdict.flags & f::OVERFLOW, 0, "infinite is not an overflow");
    assert_ne!(recs[2].verdict.flags & f::CORRUPT, 0);
    assert_ne!(recs[3].verdict.flags & f::CORRUPT, 0);
    assert_eq!(recs[3].verdict.flags & f::CORRUPT, f::CORRUPT, "5e9 is out of bounds");
}

#[test]
fn a_step_above_max_step_is_corrupt_and_the_next_normal_value_is_not() {
    let mut b = cold_table(1);
    b.default.max_step = 30.0;
    let mut f = filter(&b, 16);
    let recs = steady(&mut f, 1, 4, |i| if i == 2 { 200.0 } else { 100.0 });
    assert_eq!(recs[1].verdict.flags, 0);
    assert_eq!(recs[2].verdict.flags, f::CORRUPT);
    assert_eq!(recs[3].verdict.flags, f::CORRUPT, "back down is also a step");
}

#[test]
fn a_nan_does_not_become_the_previous_value() {
    let mut b = cold_table(1);
    b.default.max_step = 30.0;
    let mut f = filter(&b, 16);
    let recs = steady(&mut f, 1, 3, |i| match i {
        1 => f64::NAN,
        _ => 100.0,
    });
    assert_eq!(recs[2].verdict.flags, 0, "no step is judged from a NaN");
}

// ---- hazard 5: out of order -----------------------------------------------------------

#[test]
fn sequence_or_event_time_going_backwards_is_out_of_order_and_state_holds() {
    let mut b = cold_table(1);
    b.default.max_step = 30.0;
    let mut f = filter(&b, 16);
    let mut samples: Vec<Sample> = (0..4).map(|i| samp(1, i + 1, i as i64 * S, 45 * MS, 100.0)).collect();
    samples.push(samp(1, 3, 4 * S, 45 * MS, 100.0)); // seq goes back
    samples.push(samp(1, 6, 2 * S, 45 * MS, 100.0)); // event time goes back
    samples.push(samp(1, 7, 5 * S, 45 * MS, 100.0)); // back in order
    let recs = run(&mut f, &samples);
    assert_eq!(recs[4].verdict.flags & f::OUT_OF_ORDER, f::OUT_OF_ORDER);
    assert_eq!(recs[5].verdict.flags & f::OUT_OF_ORDER, f::OUT_OF_ORDER);
    assert_eq!(recs[6].verdict.flags, 0, "in-order sample after the disorder is clean");
}

// ---- hazard 6: too rapid, and the ladder ----------------------------------------------

#[test]
fn bursting_past_the_series_budget_sets_too_rapid_and_climbs_the_ladder() {
    let mut b = cold_table(1);
    b.default.budget = 2;
    let mut f = filter(&b, 16);
    // 40 distinct values in one window: counts 1..=40.
    let samples: Vec<Sample> = (0..40)
        .map(|i| samp(1, i + 1, S + (i as i64) * MS, 0, 100.0 + i as f64))
        .collect();
    let mut sink = VecSink::default();
    for s in &samples {
        f.observe(s, &mut sink);
    }
    f.flush(&mut sink);
    let total: u64 = sink.0.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.count).sum();
    assert_eq!(total, 40, "every sample is accounted for");
    assert!(sink.0.iter().any(|r| r.verdict.rung == 3), "reaches the sampling rung");
    assert!(sink.0.iter().any(|r| r.verdict.flags & f::TOO_RAPID != 0));
    assert!(sink.0.iter().all(|r| r.verdict.flags & f::TOO_RAPID == 0 || r.verdict.rung >= 1));
}

#[test]
fn global_budget_sets_too_rapid_on_every_series() {
    let mut b = cold_table(1);
    b.params.global_budget = 5;
    let mut f = filter(&b, 16);
    let samples: Vec<Sample> = (0..10).map(|i| samp(i % 5 + 1, i + 1, S, i as i64 * MS, 1.0)).collect();
    let recs = run(&mut f, &samples);
    let flagged = recs.iter().filter(|r| r.verdict.flags & f::TOO_RAPID != 0).count();
    assert_eq!(flagged, 5, "arrivals 6 to 10 of the window");
}

#[test]
fn the_ladder_steps_down_at_most_one_rung_per_window() {
    let mut b = cold_table(1);
    b.default.budget = 1;
    let mut f = filter(&b, 16);
    // Window 0: 20 arrivals reach the sampling rung.
    let mut samples: Vec<Sample> = (0..20).map(|i| samp(1, i + 1, S, i as i64 * MS, 5.0)).collect();
    // One arrival in each of the next four windows.
    for w in 1..=4u64 {
        samples.push(samp(1, 20 + w, (w as i64 + 1) * S, 0, 7.0));
    }
    let mut sink = VecSink::default();
    for s in &samples {
        f.observe(s, &mut sink);
    }
    f.flush(&mut sink);
    let tail: Vec<&Record> = sink.0.iter().rev().take(6).collect();
    // The window-4 arrival is emitted directly at rung 0, the window-3 one at rung 1 (a
    // held run), and the window-2 one at rung 2 (a held summary).
    let last_rung = sink.0.last().unwrap().verdict.rung;
    assert_eq!(last_rung, 0, "back to pass after the windows of quiet: {tail:?}");
    let rungs_after_burst: Vec<u8> = sink
        .0
        .iter()
        .filter(|r| r.first_arrival_ns >= 2 * S && r.kind != RecordKind::Missing)
        .map(|r| r.verdict.rung)
        .collect();
    assert!(rungs_after_burst.windows(2).all(|w| w[0] >= w[1]), "never climbs back while quiet");
    assert!(rungs_after_burst.contains(&2) && rungs_after_burst.contains(&1) && rungs_after_burst.contains(&0));
}

#[test]
fn ladder_records_for_a_steady_burst_have_the_expected_shape() {
    let mut b = cold_table(1);
    b.default.budget = 1;
    let mut f = filter(&b, 16);
    let samples: Vec<Sample> = (0..20).map(|i| samp(1, i + 1, S, 0, i as f64 + 1.0)).collect();
    let mut sink = VecSink::default();
    for s in &samples {
        f.observe(s, &mut sink);
    }
    f.flush(&mut sink);
    let kinds: Vec<RecordKind> = sink.0.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            RecordKind::Sample,  // count 1, pass
            RecordKind::Run,     // count 2
            RecordKind::Run,     // count 3
            RecordKind::Run,     // count 4
            RecordKind::Summary, // counts 5 to 16
            RecordKind::Sample,  // count 17, the first kept sample of the sampling rung
            RecordKind::Dropped, // counts 18 to 20
        ]
    );
    let summary = sink.0[4];
    assert_eq!(summary.count, 12);
    assert_eq!(summary.sum, (5..=16).sum::<i32>() as f64);
    assert_eq!(summary.min, 5.0);
    assert_eq!(summary.max, 16.0);
    assert_eq!(summary.value, 16.0);
    assert_eq!(summary.verdict.suppressed, 11);
    assert_ne!(summary.verdict.flags & f::SUMMARISED, 0);
    assert_eq!(summary.verdict.action, action::SUMMARISE);
    assert_eq!(summary.sketch.total(), 12);
    let dropped = sink.0[6];
    assert_eq!(dropped.count, 3);
    assert_eq!(dropped.verdict.suppressed, 3);
    assert_eq!(dropped.verdict.action, action::SAMPLE);
    assert_eq!(sink.0[5].verdict.suppressed, 0);
    assert_eq!(sink.0[0].verdict.rung, 0);
    assert_eq!(sink.0[1].verdict.rung, 1);
    assert_eq!(sink.0[1].verdict.action, action::DEDUP);
}

#[test]
fn identical_values_collapse_into_a_run_with_exact_count() {
    let mut b = cold_table(1);
    b.default.budget = 1;
    let mut f = filter(&b, 16);
    let samples: Vec<Sample> = (0..6).map(|i| samp(1, i + 1, S, i as i64 * MS, 42.0)).collect();
    let mut sink = VecSink::default();
    for s in &samples {
        f.observe(s, &mut sink);
    }
    f.flush(&mut sink);
    // Counts 1 (pass), 2 to 4 (run of 3 identical), then 5 and 6 at summarise: run flushes at 5.
    let runs = of_kind(&sink.0, RecordKind::Run);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].count, 3);
    assert_eq!(runs[0].verdict.suppressed, 2);
    assert_eq!(runs[0].first_seq, 2);
    assert_eq!(runs[0].last_seq, 4);
    let total: u64 = sink.0.iter().map(|r| r.count).sum();
    assert_eq!(total, 6);
}

// ---- hazard 7: infrequent -------------------------------------------------------------

#[test]
fn a_stretched_interval_is_infrequent_and_a_persistent_one_is_relearned() {
    let mut f = filter(&cold_table(1), 16);
    let mut samples = vec![samp(1, 1, 0, 0, 1.0), samp(1, 2, S, 0, 1.0), samp(1, 3, 2 * S, 0, 1.0), samp(1, 4, 3 * S, 0, 1.0), samp(1, 5, 4 * S, 0, 1.0)];
    // Intervals of 4 s: 3 times the 1 s baseline, below the 6 s deadline.
    let mut t = 4 * S;
    for k in 0..6u64 {
        t += 4 * S;
        samples.push(samp(1, 6 + k, t, 0, 1.0));
    }
    let recs = run(&mut f, &samples);
    let flagged: Vec<usize> = recs
        .iter()
        .enumerate()
        .filter(|(_, r)| r.verdict.flags & f::INFREQUENT != 0)
        .map(|(i, _)| i)
        .collect();
    assert!(!flagged.is_empty(), "the stretch is flagged");
    assert!(flagged.len() < 6, "after 4 flagged intervals the baseline relearns: {flagged:?}");
    // Intervals of 1 s after that are not flagged against the 4 s baseline; nothing before
    // warm-up is judged.
    assert_eq!(recs[0].verdict.flags, 0);
}

// ---- hazard 8: delayed ----------------------------------------------------------------

#[test]
fn lag_far_above_its_baseline_is_delayed_and_a_slow_ramp_is_not() {
    let mut f = filter(&cold_table(1), 16);
    let mut samples: Vec<Sample> = (0..8).map(|i| samp(1, i + 1, i as i64 * S, 45 * MS, 1.0)).collect();
    samples.push(samp(1, 9, 8 * S, 3 * S, 1.0));
    let recs = run(&mut f, &samples);
    assert_ne!(recs[8].verdict.flags & f::DELAYED, 0);
    assert_eq!(recs[8].verdict.lag_ms, 3000);
    // The same 3 s gap also stretches the interval, which is judged separately.
    assert_ne!(recs[8].verdict.flags & f::INFREQUENT, 0);

    // The same path ramped by 2 ms a second never crosses the margin.
    let mut f = filter(&cold_table(1), 16);
    let ramp: Vec<Sample> = (0..200)
        .map(|i| samp(1, i + 1, i as i64 * S, (45 + 2 * i as i64) * MS, 1.0))
        .collect();
    let recs = run(&mut f, &ramp);
    assert!(recs.iter().all(|r| r.verdict.flags & f::DELAYED == 0), "slow ramp is a drift, not a delay");
}

// ---- clusters (ADR 20) ----------------------------------------------------------------

#[test]
fn cluster_members_share_the_representatives_state_and_are_reported_as_it() {
    let mut f = filter(&cold_table(1), 16);
    // Before the table: series 11 has its own state.
    run(&mut f, &[samp(11, 1, 0, 0, 1.0)]);
    assert_eq!(f.active_series(), 1);

    let mut b = cold_table(2);
    b.clusters.insert(10, 1);
    b.clusters.insert(11, 1);
    b.clusters.insert(12, 1);
    f.install_table(Arc::new(b.build().unwrap()));

    let recs = run(&mut f, &[samp(11, 2, S, 0, 1.0), samp(12, 3, 2 * S, 0, 1.0)]);
    assert!(recs.iter().all(|r| r.series == 10), "records carry the representative");
    assert_eq!(f.stats().retired, 1, "the old state of 11 was retired lazily");
    assert_eq!(f.active_series(), 1);
    assert_eq!(recs[0].verdict.threshold_version, 2);
    // A flood of members is one series to the ladder: 12 arrives in the same window.
    assert!(recs.iter().all(|r| r.verdict.flags & f::INFREQUENT == 0));
}

#[test]
fn a_member_whose_state_is_still_held_fires_its_own_staleness() {
    let mut f = filter(&cold_table(1), 16);
    run(&mut f, &[samp(11, 1, 0, 0, 1.0)]);
    let mut b = cold_table(2);
    b.clusters.insert(10, 1);
    b.clusters.insert(11, 1);
    f.install_table(Arc::new(b.build().unwrap()));
    // 11 is not sending any more: it is not retired until a sample arrives, so a tick
    // reports its silence like any other series.
    let mut sink = VecSink::default();
    f.tick(20 * S, &mut sink);
    assert_eq!(sink.0.len(), 1);
    assert_eq!(sink.0[0].series, 11);
}

#[test]
fn explicit_retire_flushes_pending_and_emits_no_missing() {
    let mut f = filter(&cold_table(1), 16);
    let mut b = TableBuilder::new(1);
    b.cold_valid_until_ns = Some(i64::MAX);
    b.default.budget = 1;
    f.install_table(Arc::new(b.build().unwrap()));
    let samples: Vec<Sample> = (0..3).map(|i| samp(9, i + 1, S, 0, 5.0)).collect();
    let recs = run(&mut f, &samples);
    assert_eq!(recs.len(), 1, "run still held");
    let mut sink = VecSink::default();
    f.retire(9, &mut sink);
    assert_eq!(sink.0.len(), 1);
    assert_eq!(sink.0[0].kind, RecordKind::Run);
    assert_eq!(sink.0[0].count, 2);
    assert_eq!(f.active_series(), 0);
    f.tick(100 * S, &mut sink);
    assert_eq!(sink.0.len(), 1, "a retired series is never reported missing");
}

// ---- bounded state (ADR 7) ------------------------------------------------------------

#[test]
fn series_beyond_the_cap_pass_unchecked_and_are_counted() {
    let mut f = filter(&cold_table(1), 2);
    let recs = run(&mut f, &[samp(1, 1, 0, 0, 1.0), samp(2, 1, 0, 0, 1.0), samp(3, 1, 0, 0, f64::NAN)]);
    assert_eq!(recs.len(), 3);
    assert_eq!(recs[2].series, 3);
    assert_eq!(recs[2].verdict.flags, f::UNCHECKED);
    assert_eq!(recs[2].count, 1);
    assert_eq!(f.stats().over_cap, 1);
    assert_eq!(f.active_series(), 2);
}

// ---- determinism, table swaps and extreme inputs --------------------------------------

#[test]
fn identical_input_gives_identical_records() {
    let make = || {
        let mut f = filter(&cold_table(1), 64);
        let mut samples = Vec::new();
        for i in 0..500u64 {
            samples.push(samp(i % 7 + 1, i + 1, (i as i64) * 50 * MS, (i as i64 % 13) * MS, pseudo_value(i)));
        }
        let mut sink = VecSink::default();
        for s in &samples {
            f.observe(s, &mut sink);
        }
        f.tick(1000 * S, &mut sink);
        f.flush(&mut sink);
        sink.0
            .iter()
            .map(|r| format!("{:?} {:?} {:?}", r.kind, r.verdict, r.value.to_bits()))
            .collect::<Vec<_>>()
    };
    assert_eq!(make(), make());
}

/// A deterministic, libm-free value sequence for test input.
fn pseudo_value(i: u64) -> f64 {
    let x = (i as f64 * 0.618_033_988_75).fract();
    100.0 + 50.0 * (x - 0.5)
}

#[test]
fn installing_a_table_changes_the_version_of_later_records_only() {
    let mut f = filter(&cold_table(1), 16);
    let before = run(&mut f, &[samp(1, 1, 0, 0, 1.0)]);
    f.install_table(Arc::new(cold_table(9).build().unwrap()));
    let after = run(&mut f, &[samp(1, 2, S, 0, 1.0)]);
    assert_eq!(before[0].verdict.threshold_version, 1);
    assert_eq!(after[0].verdict.threshold_version, 9);
    assert_eq!(f.table_version(), 9);
}

#[test]
fn extreme_times_sequences_and_values_do_not_panic() {
    let mut f = filter(&cold_table(1), 4);
    let extremes = [
        samp(u64::MAX, u64::MAX, i64::MIN, i64::MAX, f64::NAN),
        samp(u64::MAX, 0, i64::MAX, i64::MIN, f64::INFINITY),
        samp(0, u64::MAX, 0, 0, f64::NEG_INFINITY),
        samp(0, 0, i64::MIN, 0, f64::MAX),
        samp(0, 1, i64::MAX - 5, 5, f64::MIN_POSITIVE),
        samp(1, 1, -1, 0, -0.0),
    ];
    let mut sink = VecSink::default();
    for s in &extremes {
        f.observe(s, &mut sink);
    }
    f.tick(i64::MAX, &mut sink);
    f.tick(i64::MIN, &mut sink);
    f.flush(&mut sink);
    for r in &sink.0 {
        assert_eq!(r.verdict.flags & !f::DEFINED_MASK, 0, "reserved bits stay zero");
        assert_eq!(r.verdict.confidence, confidence_for(r.verdict.flags));
    }
}

// ---- regression: a burst must not shrink the interval baseline --------------------------

#[test]
fn a_burst_does_not_teach_the_interval_baseline_and_cause_endless_missing() {
    let mut f = filter(&cold_table(1), 16);
    // Steady 1 s samples, then a burst of 40 samples 20 ms apart, then steady again.
    let mut samples: Vec<Sample> = (0..5).map(|i| samp(1, i + 1, i as i64 * S, 0, 1.0)).collect();
    for j in 1..=40u64 {
        samples.push(samp(1, 5 + j, 5 * S + j as i64 * 20 * MS, 0, 1.0));
    }
    for i in 6..40u64 {
        samples.push(samp(1, 45 + i, i as i64 * S, 0, 1.0));
    }
    let mut sink = VecSink::default();
    for s in &samples {
        f.observe(s, &mut sink);
        // Advance stream time to each sample's arrival, as a live timer would.
        f.tick(s.arrival_ns, &mut sink);
    }
    f.flush(&mut sink);
    let missing = sink.0.iter().filter(|r| r.kind == RecordKind::Missing).count();
    assert_eq!(missing, 0, "steady samples after a burst are not missing");
    let infrequent_after = sink
        .0
        .iter()
        .filter(|r| r.first_arrival_ns > 10 * S && r.verdict.flags & f::INFREQUENT != 0)
        .count();
    assert_eq!(infrequent_after, 0, "the 1 s cadence is the baseline again");
}
