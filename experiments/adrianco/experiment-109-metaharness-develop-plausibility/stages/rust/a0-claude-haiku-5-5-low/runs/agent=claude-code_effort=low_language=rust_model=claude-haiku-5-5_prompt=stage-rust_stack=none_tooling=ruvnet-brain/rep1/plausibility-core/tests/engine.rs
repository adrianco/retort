//! Behavioural tests of the hot path: one test per hazard check, the spike
//! ladder, the window rules, the fail-open cap and table installation.
//! Expected behaviour is taken from SPEC.md.

use plausibility_core::record::Record;
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::verdict::{flag, Action};
use plausibility_core::{Engine, Sample};

const S: i64 = 1_000_000_000;
const MS: i64 = 1_000_000;

/// Thresholds used throughout: values in [0, 100], step at most 50, lag at most 2 s.
fn th() -> Thresholds {
    Thresholds {
        expected_interval_ns: S,
        min: 0.0,
        max: 100.0,
        max_step: 50.0,
        monotonic: false,
        max_lag_ns: 2 * S,
    }
}

/// A table with generous budgets so that only the test under way triggers the ladder.
fn table(budget: u64) -> Table {
    let mut t = Table::new(7, th());
    t.budget = budget;
    t.global_budget = 1_000_000;
    t
}

fn engine(budget: u64) -> Engine {
    Engine::new(64, table(budget)).expect("valid")
}

fn samp(series: u64, event_ns: i64, arrival_ns: i64, seq: Option<u64>, value: f64) -> Sample {
    Sample {
        series,
        event_ns,
        arrival_ns,
        seq,
        value,
    }
}

/// Feed samples and collect every record, in emission order.
fn run(e: &mut Engine, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        e.observe(s, &mut |r: &Record| out.push(*r));
    }
    out
}

fn tick(e: &mut Engine, now: i64) -> Vec<Record> {
    let mut out = Vec::new();
    e.tick(now, &mut |r: &Record| out.push(*r));
    out
}

fn finish(e: &mut Engine) -> Vec<Record> {
    let mut out = Vec::new();
    e.finish(&mut |r: &Record| out.push(*r));
    out
}

fn hazard_flags(r: &Record) -> u16 {
    r.verdict.flags & flag::HAZARDS
}

/// Samples per series in the records: sum of counts over non-annotate records.
fn represented(records: &[Record], series: u64) -> u64 {
    records
        .iter()
        .filter(|r| r.series == series && r.action != Action::Annotate)
        .map(|r| r.count)
        .sum()
}

/// A steady 1 Hz series, values 10, 11, 12, ...
fn steady(series: u64, n: u64) -> Vec<Sample> {
    (0..n)
        .map(|i| {
            let t = i as i64 * S;
            samp(series, t, t + 10 * MS, Some(i), 10.0 + (i % 5) as f64)
        })
        .collect()
}

#[test]
fn clean_stream_passes_with_full_confidence_minus_unchecked() {
    let mut e = engine(10);
    let recs = run(&mut e, &steady(1, 20));
    assert_eq!(recs.len(), 20);
    for r in &recs {
        assert_eq!(r.action, Action::Pass);
        assert_eq!(r.count, 1);
        assert_eq!(
            r.verdict.flags & flag::HAZARDS,
            0,
            "no hazard on a clean stream"
        );
        // No cold path has reported, so every record carries UNCHECKED (ADR 7).
        assert_eq!(r.verdict.flags, flag::UNCHECKED);
        assert_eq!(r.verdict.confidence, 255 - 100);
        assert_eq!(r.verdict.threshold_version, 7);
    }
}

#[test]
fn cold_path_validity_clears_unchecked() {
    let mut t = table(10);
    t.cold_valid_until_ns = Some(100 * S);
    let mut e = Engine::new(4, t).unwrap();
    let recs = run(&mut e, &steady(1, 3));
    assert!(recs.iter().all(|r| r.verdict.flags & flag::UNCHECKED == 0));
    assert_eq!(recs[0].verdict.confidence, 255);
    // After expiry, UNCHECKED comes back.
    let late = [samp(1, 200 * S, 200 * S, Some(10), 1.0)];
    let recs = run(&mut e, &late);
    assert_eq!(recs[0].verdict.flags & flag::UNCHECKED, flag::UNCHECKED);
}

#[test]
fn missing_is_raised_by_tick_at_the_deadline_once() {
    let mut e = engine(10);
    run(&mut e, &steady(1, 3)); // last arrival at 2 s + 10 ms
    let last = 2 * S + 10 * MS;
    assert!(tick(&mut e, last + 3 * S).is_empty(), "deadline is strict");
    let recs = tick(&mut e, last + 3 * S + 1);
    assert_eq!(recs.len(), 1);
    let r = recs[0];
    assert_eq!(r.action, Action::Annotate);
    assert_eq!(
        r.first_ns,
        last + 3 * S,
        "time of a missing record is its deadline"
    );
    assert_eq!(r.count, 1);
    assert_eq!(r.verdict.flags & flag::HAZARDS, flag::MISSING);
    assert!(
        tick(&mut e, last + 10 * S).is_empty(),
        "one record per silence"
    );
    // A new sample ends the silence; a later silence raises again.
    run(&mut e, &[samp(1, 20 * S, 20 * S, Some(20), 10.0)]);
    assert_eq!(tick(&mut e, 20 * S + 4 * S).len(), 1);
}

#[test]
fn overflow_above_max_and_counter_decrease() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[samp(1, 0, 0, Some(0), 50.0), samp(1, S, S, Some(1), 150.0)],
    );
    assert_eq!(
        hazard_flags(&recs[1]),
        flag::OVERFLOW | flag::CORRUPTED,
        "150 is above max, and the step is 100 > 50"
    );

    let mut t = table(10);
    t.set_series(
        2,
        Thresholds {
            monotonic: true,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            ..th()
        },
    );
    let mut e = Engine::new(4, t).unwrap();
    let recs = run(
        &mut e,
        &[
            samp(2, 0, 0, Some(0), 1000.0),
            samp(2, S, S, Some(1), 1001.0),
            samp(2, 2 * S, 2 * S, Some(2), 3.0),
        ],
    );
    assert_eq!(hazard_flags(&recs[0]), 0);
    assert_eq!(hazard_flags(&recs[1]), 0);
    assert_eq!(
        hazard_flags(&recs[2]),
        flag::OVERFLOW,
        "counter wrap is an overflow"
    );
}

#[test]
fn zero_is_not_flagged_on_the_hot_path() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[samp(1, 0, 0, Some(0), 20.0), samp(1, S, S, Some(1), 0.0)],
    );
    assert_eq!(hazard_flags(&recs[1]), 0, "zeroed is a cold-path hazard");
}

#[test]
fn corrupted_non_finite_below_min_and_step() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 20.0),
            samp(1, S, S, Some(1), f64::NAN),
            samp(1, 2 * S, 2 * S, Some(2), f64::INFINITY),
            samp(1, 3 * S, 3 * S, Some(3), -5.0),
            samp(1, 4 * S, 4 * S, Some(4), 20.0),
            samp(1, 5 * S, 5 * S, Some(5), 90.0),
        ],
    );
    assert_eq!(hazard_flags(&recs[1]), flag::CORRUPTED);
    assert_eq!(hazard_flags(&recs[2]), flag::CORRUPTED);
    assert_eq!(hazard_flags(&recs[3]), flag::CORRUPTED);
    assert_eq!(
        hazard_flags(&recs[4]),
        0,
        "back to 20: step of 25 is within max_step 50, and 20 is in range"
    );
    assert_eq!(
        hazard_flags(&recs[5]),
        flag::CORRUPTED,
        "step of 70 exceeds max_step 50"
    );
}

#[test]
fn out_of_order_by_sequence_and_by_event_time() {
    let mut e = engine(10);
    // The sample for event 2 s arrives after the sample for event 3 s.
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 10.0),
            samp(1, S, S, Some(1), 10.0),
            samp(1, 3 * S, 3 * S, Some(3), 10.0),
            samp(1, 2 * S, 4 * S, Some(2), 10.0),
        ],
    );
    assert_eq!(hazard_flags(&recs[1]), 0);
    assert_eq!(hazard_flags(&recs[2]), 0, "gap of 2 s is allowed");
    assert_eq!(
        hazard_flags(&recs[3]),
        flag::OUT_OF_ORDER,
        "late sequence and event time, no gap check"
    );
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, None, 10.0),
            samp(1, 3 * S, 3 * S, None, 10.0),
            samp(1, S, 4 * S, None, 10.0),
        ],
    );
    assert_eq!(
        hazard_flags(&recs[2]) & flag::OUT_OF_ORDER,
        flag::OUT_OF_ORDER,
        "event time behind the last seen"
    );
    assert_eq!(
        hazard_flags(&recs[2]) & flag::TOO_INFREQUENT,
        0,
        "no gap check when event time goes backwards"
    );
}

#[test]
fn duplicate_sequence_is_out_of_order() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[samp(1, 0, 0, Some(3), 1.0), samp(1, S, S, Some(3), 1.0)],
    );
    assert_eq!(hazard_flags(&recs[1]), flag::OUT_OF_ORDER);
}

#[test]
fn too_infrequent_on_event_gap_above_factor() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 1.0),
            samp(1, 2 * S, 2 * S, Some(1), 1.0),
            samp(1, 5 * S, 5 * S, Some(2), 1.0),
        ],
    );
    assert_eq!(
        hazard_flags(&recs[1]),
        0,
        "gap of exactly 2 expected intervals is allowed"
    );
    assert_eq!(
        hazard_flags(&recs[2]),
        flag::TOO_INFREQUENT,
        "gap of 3 s is above 2 x 1 s"
    );
}

#[test]
fn delayed_on_lag_above_threshold_and_lag_is_reported() {
    let mut e = engine(10);
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 1.0),
            samp(1, S, S + 3 * S, Some(1), 1.0),
        ],
    );
    assert_eq!(hazard_flags(&recs[1]), flag::DELAYED);
    assert_eq!(recs[1].verdict.lag_ms, 3000);
    assert_eq!(recs[0].verdict.lag_ms, 0);
}

#[test]
fn too_rapid_per_series_and_global_budget() {
    let mut e = engine(3);
    let burst: Vec<Sample> = (0..5)
        .map(|i| samp(1, i * 10 * MS, i * 10 * MS, Some(i as u64), 10.0))
        .collect();
    let mut recs = run(&mut e, &burst);
    assert_eq!(
        recs.len(),
        3,
        "arrivals 1 to 3 pass; arrival 4 starts a run that is emitted later"
    );
    assert_eq!(
        hazard_flags(&recs[2]) & flag::TOO_RAPID,
        0,
        "third arrival is within budget"
    );
    recs.extend(finish(&mut e));
    let run_rec = recs
        .iter()
        .find(|r| r.action == Action::Dedup)
        .expect("run of arrivals 4 and 5");
    assert_eq!(run_rec.count, 2);
    assert_eq!(
        hazard_flags(run_rec) & flag::TOO_RAPID,
        flag::TOO_RAPID,
        "arrival 4 exceeds budget 3"
    );

    let mut t = table(1000);
    t.global_budget = 2;
    let mut e = Engine::new(8, t).unwrap();
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 1.0),
            samp(2, 0, 0, Some(0), 1.0),
            samp(3, 0, 0, Some(0), 1.0),
        ],
    );
    assert_eq!(hazard_flags(&recs[1]) & flag::TOO_RAPID, 0);
    assert_eq!(
        hazard_flags(&recs[2]) & flag::TOO_RAPID,
        flag::TOO_RAPID,
        "global window count 3 > 2"
    );
}

#[test]
fn ladder_escalates_immediately_and_de_escalates_one_rung_per_window() {
    // Budget 2: rung 1 above 2, rung 2 above 8, rung 3 above 32 arrivals per window.
    let mut e = engine(2);
    let mut samples: Vec<Sample> = (0..40)
        .map(|i| samp(1, i * MS, i * MS, Some(i as u64), 10.0))
        .collect();
    // First arrival of the next window, same series.
    samples.push(samp(1, S, S, Some(40), 10.0));
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    // Arrivals 33 onwards in window 0 are on rung 3: a kept sample, then drops.
    assert!(
        recs.iter()
            .any(|r| r.action == Action::Sample && r.rung == 3),
        "rung 3 must be reached"
    );
    // Window 1 starts one rung below rung 3, so its summary is on rung 2.
    let w1 = recs
        .iter()
        .rev()
        .find(|r| r.first_ns == S && r.action == Action::Summarise)
        .expect("window 1 summary");
    assert_eq!(w1.rung, 2, "de-escalation is at most one rung per window");
    assert_eq!(represented(&recs, 1), 41, "every arrival is accounted for");
}

#[test]
fn dedup_collapses_identical_consecutive_values_into_one_run() {
    // Budget 2: arrivals 3 to 8 of a window are on the dedup rung.
    let mut e = engine(2);
    let values = [5.0, 5.0, 5.0, 5.0, 6.0, 6.0];
    let samples: Vec<Sample> = values
        .iter()
        .enumerate()
        .map(|(i, v)| samp(1, i as i64 * MS, i as i64 * MS, Some(i as u64), *v))
        .collect();
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    let runs: Vec<&Record> = recs.iter().filter(|r| r.action == Action::Dedup).collect();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        runs[0].count, 2,
        "first run: value 5 on arrivals 3 and 4 (arrivals 1 and 2 pass)"
    );
    assert_eq!(runs[0].verdict.suppressed, 1);
    assert_eq!(runs[0].verdict.flags & flag::SUMMARISED, flag::SUMMARISED);
    assert_eq!(runs[1].count, 2, "second run: value 6 on arrivals 5 and 6");
    assert_eq!(represented(&recs, 1), 6);
}

#[test]
fn dedup_ors_flags_so_suppression_never_hides_a_hazard() {
    let mut e = engine(1);
    // Arrival 3 is 30 ms late? No: make it out of order (seq back) while the run is open.
    let samples = [
        samp(1, 0, 0, Some(0), 5.0),
        samp(1, MS, MS, Some(1), 5.0),
        samp(1, 2 * MS, 2 * MS, Some(0), 5.0),
    ];
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    let r = recs.iter().find(|r| r.action == Action::Dedup).unwrap();
    assert_eq!(r.count, 2);
    assert_eq!(r.verdict.flags & flag::OUT_OF_ORDER, flag::OUT_OF_ORDER);
}

#[test]
fn summarise_keeps_exact_count_sum_min_max_and_sketch() {
    let mut e = engine(1);
    // Budget 1: rung 2 from arrival 5 (above 4) to arrival 16.
    let values: Vec<f64> = (1..=10).map(|i| i as f64).collect();
    let samples: Vec<Sample> = values
        .iter()
        .enumerate()
        .map(|(i, v)| samp(1, i as i64 * MS, i as i64 * MS, Some(i as u64), *v))
        .collect();
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    let sums: Vec<&Record> = recs
        .iter()
        .filter(|r| r.action == Action::Summarise)
        .collect();
    assert_eq!(sums.len(), 1);
    let s = sums[0].summary.expect("summary present");
    assert_eq!(
        sums[0].count, 6,
        "arrivals 5..=10 are on rung 2 (arrivals 1 to 4 are pass/dedup)"
    );
    assert_eq!(represented(&recs, 1), 10);
    assert_eq!(s.finite, 6);
    assert_eq!(s.min, 5.0);
    assert_eq!(s.max, 10.0);
    assert_eq!(s.sum, 5.0 + 6.0 + 7.0 + 8.0 + 9.0 + 10.0);
    assert_eq!(s.sketch.total(), 6);
    assert_eq!(sums[0].value, 10.0, "last value represented");
}

#[test]
fn summary_of_only_non_finite_values_has_nan_min_max_and_flags_corruption() {
    let mut e = engine(1);
    let samples: Vec<Sample> = (0..6)
        .map(|i| samp(1, i as i64 * MS, i as i64 * MS, Some(i as u64), f64::NAN))
        .collect();
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    let sums: Vec<&Record> = recs
        .iter()
        .filter(|r| r.action == Action::Summarise)
        .collect();
    let s = sums[0].summary.unwrap();
    assert_eq!(s.finite, 0);
    assert!(s.min.is_nan() && s.max.is_nan());
    assert_eq!(s.sum, 0.0);
    assert_eq!(sums[0].verdict.flags & flag::CORRUPTED, flag::CORRUPTED);
}

#[test]
fn sample_rung_keeps_one_in_k_and_reports_what_it_dropped() {
    let mut e = engine(1); // rung 3 from arrival 33 (above 32)
    let samples: Vec<Sample> = (0..60)
        .map(|i| {
            samp(
                1,
                i as i64 * MS,
                i as i64 * MS,
                Some(i as u64),
                i as f64 % 3.0,
            )
        })
        .collect();
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    let kept: Vec<&Record> = recs.iter().filter(|r| r.action == Action::Sample).collect();
    assert!(kept.len() >= 2);
    // A kept record reports the dropped samples before it: suppressed = count - 1.
    for r in &kept {
        assert_eq!(r.verdict.suppressed as u64, r.count - 1);
    }
    assert!(
        kept.iter().any(|r| r.count == 8),
        "one in eight kept on the sample rung"
    );
    assert_eq!(
        represented(&recs, 1),
        60,
        "no sample dropped without being counted"
    );
}

#[test]
fn window_roll_flushes_open_state_and_decays_the_rung() {
    let mut e = engine(1);
    // Window 0 holds 3 arrivals (rung 1, a run open); window 1 has none until a tick.
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, Some(0), 4.0),
            samp(1, MS, MS, Some(1), 4.0),
            samp(1, 2 * MS, 2 * MS, Some(2), 4.0),
        ],
    );
    assert!(
        recs.iter().all(|r| r.action != Action::Dedup),
        "run still open inside the window"
    );
    let flushed = tick(&mut e, S + MS);
    let run_rec = flushed
        .iter()
        .find(|r| r.action == Action::Dedup)
        .expect("run flushed at the window boundary");
    assert_eq!(run_rec.count, 2);
    let next = run(&mut e, &[samp(1, S + 2 * MS, S + 2 * MS, Some(3), 4.0)]);
    assert_eq!(
        next[0].action,
        Action::Pass,
        "rung decayed from 1 to 0 at the roll"
    );
}

#[test]
fn finish_accounts_for_every_sample() {
    let mut e = engine(1);
    let samples: Vec<Sample> = (0..25)
        .map(|i| {
            samp(
                1,
                i as i64 * MS,
                i as i64 * MS,
                Some(i as u64),
                (i % 2) as f64,
            )
        })
        .collect();
    let mut recs = run(&mut e, &samples);
    recs.extend(finish(&mut e));
    assert_eq!(represented(&recs, 1), 25);
    assert!(finish(&mut e).is_empty(), "finish is idempotent");
}

#[test]
fn full_series_table_passes_new_series_unchecked_and_counts_them() {
    let mut e = Engine::new(2, table(10)).unwrap();
    let recs = run(
        &mut e,
        &[
            samp(1, 0, 0, None, 1.0),
            samp(2, 0, 0, None, 1.0),
            samp(3, 0, 0, None, f64::NAN),
        ],
    );
    assert_eq!(recs[2].verdict.flags & flag::UNCHECKED, flag::UNCHECKED);
    assert_eq!(
        recs[2].verdict.flags & flag::CORRUPTED,
        0,
        "not checked, so not flagged"
    );
    assert_eq!(recs[2].action, Action::Pass);
    assert_eq!(e.stats().unchecked_samples, 1);
    assert_eq!(e.stats().series, 2);
    // Known series are still checked.
    let recs = run(&mut e, &[samp(1, S, S, None, f64::NAN)]);
    assert_eq!(hazard_flags(&recs[0]), flag::CORRUPTED);
}

#[test]
fn installed_table_applies_from_that_point_with_its_version() {
    let mut e = engine(10);
    let recs = run(&mut e, &[samp(1, 0, 0, Some(0), 90.0)]);
    assert_eq!(hazard_flags(&recs[0]), 0);
    let mut t = table(10);
    t.version = 9;
    t.set_series(1, Thresholds { max: 50.0, ..th() });
    e.install_table(t).unwrap();
    let recs = run(&mut e, &[samp(1, S, S, Some(1), 90.0)]);
    assert_eq!(hazard_flags(&recs[0]) & flag::OVERFLOW, flag::OVERFLOW);
    assert_eq!(recs[0].verdict.threshold_version, 9);
    let mut bad = table(10);
    bad.budget = 0;
    assert!(e.install_table(bad).is_err());
    assert_eq!(e.table().version, 9, "rejected tables are not installed");
}

#[test]
fn engine_rejects_invalid_initial_table() {
    let mut t = table(10);
    t.window_ns = 0;
    assert!(Engine::new(4, t).is_err());
}
