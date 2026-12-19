//! Behavioural tests for each hot-path check, the spike ladder, templates, and fail-open (SPEC section 5).

use plausibility_core::verdict::{action, confidence, flag, Verdict, FORMAT_VERSION};
use plausibility_core::{
    EngineConfig, Entry, Filter, Kind, Record, Sample, SeriesConfig, TableSpec,
};

const S: i64 = 1_000_000_000;

fn engine(max_series: usize) -> EngineConfig {
    EngineConfig {
        window_ns: S,
        global_budget: 100_000,
        max_series,
    }
}

fn filter() -> Filter {
    Filter::new(engine(64)).unwrap()
}

fn sample(series: u64, seq: u64, event_s: f64, arrival_s: f64, value: f64) -> Sample {
    Sample {
        series,
        seq,
        event_ns: (event_s * 1e9) as i64,
        arrival_ns: (arrival_s * 1e9) as i64,
        value,
    }
}

/// Samples one second apart, 10 ms of lag.
fn regular(series: u64, n: u64, value: impl Fn(u64) -> f64) -> Vec<Sample> {
    (0..n)
        .map(|k| {
            let t = k as f64;
            sample(series, k + 1, t, t + 0.010, value(k))
        })
        .collect()
}

fn run_all(f: &mut Filter, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        f.observe(s, &mut out);
    }
    out
}

fn hazards(records: &[Record]) -> u16 {
    records.iter().fold(0, |acc, r| acc | r.verdict.flags)
}

fn with_config(cfg: SeriesConfig) -> TableSpec {
    TableSpec {
        default: cfg,
        ..TableSpec::default()
    }
}

#[test]
fn clean_regular_stream_has_no_hazard_flags() {
    let mut f = filter();
    // Valid cold results with no flags: the stream is clean on every check.
    f.install_table(TableSpec {
        cold_valid_until_ns: Some(1_000 * S),
        ..TableSpec::default()
    })
    .unwrap();
    let out = run_all(&mut f, &regular(1, 30, |k| 100.0 + (k % 3) as f64));
    assert_eq!(out.len(), 30);
    assert_eq!(hazards(&out), 0, "hot checks must not flag a clean stream");
    assert!(out
        .iter()
        .all(|r| r.kind == Kind::Sample && r.verdict.action == action::PASS));
    assert!(out.iter().all(|r| r.verdict.confidence == 255));
}

#[test]
fn missing_fires_at_the_staleness_deadline_not_before() {
    let mut f = filter();
    let mut out = Vec::new();
    f.observe(&sample(1, 1, 0.0, 0.0, 5.0), &mut out);
    f.tick(2 * S, &mut out);
    assert!(
        out.iter().all(|r| r.kind != Kind::Missing),
        "gap 2 s is below 3 s staleness"
    );
    f.tick(3 * S, &mut out);
    let missing: Vec<_> = out.iter().filter(|r| r.kind == Kind::Missing).collect();
    assert_eq!(missing.len(), 1);
    assert_eq!(
        missing[0].t_first_ns,
        3 * S,
        "a missing record is timed at its deadline"
    );
    assert_ne!(missing[0].verdict.flags & flag::MISSING, 0);
    assert_eq!(missing[0].verdict.confidence, 0);
    // Not re-reported while the series stays silent.
    f.tick(10 * S, &mut out);
    assert_eq!(out.iter().filter(|r| r.kind == Kind::Missing).count(), 1);
}

#[test]
fn a_returning_series_is_infrequent_and_can_go_missing_again() {
    let mut f = filter();
    let mut out = Vec::new();
    f.observe(&sample(1, 1, 0.0, 0.0, 5.0), &mut out);
    f.observe(&sample(1, 2, 5.0, 5.0, 5.0), &mut out);
    assert!(out.iter().any(|r| r.kind == Kind::Missing));
    let back = out.last().unwrap();
    assert_ne!(
        back.verdict.flags & flag::INFREQUENT,
        0,
        "a 5 s gap exceeds 2 expected intervals"
    );
    f.tick(20 * S, &mut out);
    assert_eq!(out.iter().filter(|r| r.kind == Kind::Missing).count(), 2);
}

#[test]
fn counter_reset_and_wrap_are_overflow() {
    let mut f = filter();
    f.install_table(with_config(SeriesConfig {
        counter: true,
        nonneg: true,
        ..SeriesConfig::default()
    }))
    .unwrap();
    let out = run_all(&mut f, &regular(1, 3, |k| [100.0, 200.0, 50.0][k as usize]));
    assert_eq!(out[0].verdict.flags & flag::OVERFLOW, 0);
    assert_eq!(out[1].verdict.flags & flag::OVERFLOW, 0);
    assert_ne!(
        out[2].verdict.flags & flag::OVERFLOW,
        0,
        "a counter that goes down wrapped or reset"
    );
}

#[test]
fn above_max_and_negative_on_a_nonnegative_series_are_overflow() {
    let mut f = filter();
    f.install_table(with_config(SeriesConfig {
        max: 1000.0,
        nonneg: true,
        ..SeriesConfig::default()
    }))
    .unwrap();
    let out = run_all(&mut f, &regular(1, 3, |k| [10.0, 5000.0, -3.0][k as usize]));
    assert_ne!(out[1].verdict.flags & flag::OVERFLOW, 0);
    assert_ne!(out[2].verdict.flags & flag::OVERFLOW, 0);
    assert_eq!(out[1].verdict.flags & flag::CORRUPT, 0);
}

#[test]
fn non_finite_values_are_corrupt_and_never_aggregated() {
    let mut f = filter();
    let samples = [10.0, f64::NAN, f64::INFINITY, 10.0];
    let out = run_all(&mut f, &regular(1, 4, |k| samples[k as usize]));
    assert_eq!(out.len(), 4, "non-finite samples are emitted one by one");
    assert_ne!(out[1].verdict.flags & flag::CORRUPT, 0);
    assert_ne!(out[2].verdict.flags & flag::CORRUPT, 0);
    assert_eq!(out[1].verdict.action, action::ANNOTATE);
}

#[test]
fn a_step_above_max_step_is_corrupt() {
    let mut f = filter();
    f.install_table(with_config(SeriesConfig {
        max_step: 100.0,
        ..SeriesConfig::default()
    }))
    .unwrap();
    let out = run_all(
        &mut f,
        &regular(1, 3, |k| [100.0, 110.0, 1000.0][k as usize]),
    );
    assert_eq!(
        out[1].verdict.flags & flag::CORRUPT,
        0,
        "a step of 10 is within max_step"
    );
    assert_ne!(
        out[2].verdict.flags & flag::CORRUPT,
        0,
        "a step of 890 is not"
    );
}

#[test]
fn out_of_order_by_event_time_and_by_sequence_is_flagged_and_does_not_move_state() {
    let mut f = filter();
    let mut out = Vec::new();
    f.observe(&sample(1, 5, 5.0, 5.0, 1.0), &mut out);
    f.observe(&sample(1, 6, 3.0, 6.0, 1.0), &mut out); // event goes back
    f.observe(&sample(1, 4, 6.0, 6.5, 1.0), &mut out); // sequence goes back
    f.observe(&sample(1, 7, 7.0, 7.0, 1.0), &mut out); // back in order
    assert_ne!(out[1].verdict.flags & flag::OUT_OF_ORDER, 0);
    assert_ne!(out[2].verdict.flags & flag::OUT_OF_ORDER, 0);
    assert_eq!(
        out[3].verdict.flags & flag::OUT_OF_ORDER,
        0,
        "state was not moved by the stragglers"
    );
}

#[test]
fn lag_above_the_limit_is_delayed_and_lag_is_reported_in_ms() {
    let mut f = filter();
    // Long staleness so that the 2.5 s arrival is not itself a missing deadline.
    f.install_table(with_config(SeriesConfig {
        stale_factor: 10,
        ..SeriesConfig::default()
    }))
    .unwrap();
    let mut out = Vec::new();
    f.observe(&sample(1, 1, 0.0, 0.0, 1.0), &mut out);
    f.observe(&sample(1, 2, 1.0, 1.0 + 2.5, 1.0), &mut out);
    assert_ne!(out[1].verdict.flags & flag::DELAYED, 0);
    assert_eq!(out[1].verdict.lag_ms, 2500);
    assert_eq!(out[0].verdict.lag_ms, 0);
}

#[test]
fn an_interval_beyond_infrequent_factor_is_infrequent_but_not_missing() {
    let mut f = filter();
    let mut out = Vec::new();
    f.observe(&sample(1, 1, 0.0, 0.0, 1.0), &mut out);
    f.observe(&sample(1, 2, 2.5, 2.5, 1.0), &mut out);
    assert!(out.iter().all(|r| r.kind != Kind::Missing));
    assert_ne!(out[1].verdict.flags & flag::INFREQUENT, 0);
}

#[test]
fn a_burst_climbs_the_ladder_and_summarises_without_losing_count_or_sum() {
    let mut f = filter();
    // Budget 4 per 1 s window: counts up to 16B = 64 are rung 2, beyond that rung 3.
    let samples: Vec<Sample> = (0..100)
        .map(|k| {
            sample(
                1,
                k + 1,
                0.0 + k as f64 * 0.001,
                0.0 + k as f64 * 0.001,
                (k % 7) as f64,
            )
        })
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    assert!(hazards(&out) & flag::TOO_RAPID != 0);
    assert!(
        out.iter().any(|r| r.verdict.rung == 3),
        "the ladder reached sampling"
    );
    assert!(
        out.iter().any(|r| r.kind == Kind::Summary),
        "rung 2 produced summaries"
    );
    assert!(
        out.iter().any(|r| r.verdict.action == action::SAMPLE),
        "rung 3 kept samples"
    );
    // Accounting: each record stands for 1 + suppressed samples.
    let total: u64 = out
        .iter()
        .filter(|r| r.kind != Kind::Missing)
        .map(|r| 1 + r.verdict.suppressed as u64)
        .sum();
    assert_eq!(total, 100);
}

#[test]
fn summaries_sum_and_count_their_samples_exactly() {
    let mut f = filter();
    // Budget 4: samples 5 to 16 are rung 1 (runs), samples 17 to 30 are rung 2 (one summary window).
    let samples: Vec<Sample> = (0..30)
        .map(|k| sample(1, k + 1, k as f64 * 0.01, k as f64 * 0.01, (k + 1) as f64))
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    let summary = out
        .iter()
        .find(|r| r.kind == Kind::Summary)
        .expect("a summary record");
    assert_eq!(summary.verdict.suppressed + 1, 14, "samples 17 to 30");
    assert_eq!(summary.seq_first, 17);
    assert_eq!(summary.seq_last, 30);
    let expected: f64 = (17..=30).map(|v| v as f64).sum();
    assert_eq!(summary.sum, expected);
    assert_eq!(summary.min, 17.0);
    assert_eq!(summary.max, 30.0);
    assert_eq!(summary.value, 30.0, "the last value");
}

#[test]
fn identical_values_in_rung_one_collapse_into_a_run_with_its_span() {
    let mut f = filter();
    // 6 samples in one window: budget 4 means the 5th and 6th climb to rung 1 (count <= 4B is rung 1).
    let samples: Vec<Sample> = (0..6)
        .map(|k| sample(1, k + 1, k as f64 * 0.01, 0.5 + k as f64 * 0.01, 42.0))
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    let run = out
        .iter()
        .find(|r| r.kind == Kind::Run)
        .expect("a run record");
    assert_eq!(run.verdict.action, action::DEDUP);
    assert_ne!(run.verdict.flags & flag::SUMMARISED, 0);
    assert_eq!(run.value, 42.0);
    assert!(
        run.t_last_ns > run.t_first_ns,
        "a run spans its first and last arrival"
    );
    let total: u64 = out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 6);
}

#[test]
fn the_ladder_steps_down_one_rung_per_window() {
    let mut f = filter();
    // Climb to rung 3 in window 0.
    let mut out = Vec::new();
    for k in 0..200u64 {
        f.observe(&sample(1, k + 1, 0.0, k as f64 * 0.001, 1.0), &mut out);
    }
    // Quiet windows afterwards: one sample per window.
    // A window drops a rung only when the window before it was below the rung it is in.
    let mut rungs = Vec::new();
    for w in 1..=4u64 {
        let mut tmp = Vec::new();
        f.observe(
            &sample(1, 1000 + w, w as f64, w as f64 + 0.5, 1.0),
            &mut tmp,
        );
        f.flush(&mut tmp); // a summary or run may be pending: emit it to read its rung
        rungs.push(tmp.last().unwrap().verdict.rung);
    }
    assert_eq!(
        rungs,
        vec![3, 2, 1, 0],
        "de-escalation is one rung per window, one window late"
    );
}

#[test]
fn sampling_keeps_one_in_n_and_reports_the_dropped_count() {
    let mut f = filter();
    f.install_table(with_config(SeriesConfig {
        budget: 1,
        sample_keep: 5,
        ..SeriesConfig::default()
    }))
    .unwrap();
    // 100 samples in one window with budget 1 reach rung 3 quickly.
    let samples: Vec<Sample> = (0..100)
        .map(|k| sample(1, k + 1, k as f64 * 1e-4, k as f64 * 1e-4, k as f64))
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    let total: u64 = out
        .iter()
        .filter(|r| r.kind != Kind::Missing)
        .map(|r| 1 + r.verdict.suppressed as u64)
        .sum();
    assert_eq!(
        total, 100,
        "every dropped sample is reported by a later record"
    );
    assert!(out.iter().any(|r| r.verdict.suppressed > 0));
}

#[test]
fn cold_results_add_their_bits_while_valid_and_mark_unchecked_after_expiry() {
    let mut f = filter();
    let mut spec = TableSpec {
        version: 7,
        cold_valid_until_ns: Some(10 * S),
        ..TableSpec::default()
    };
    spec.cold_flags = vec![(1, flag::ZEROED | flag::DEGRADATION)];
    f.install_table(spec).unwrap();

    let mut out = Vec::new();
    f.observe(&sample(1, 1, 0.0, 0.0, 1.0), &mut out);
    f.observe(&sample(1, 2, 1.0, 1.0, 1.0), &mut out);
    assert_ne!(out[0].verdict.flags & flag::ZEROED, 0);
    assert_ne!(out[0].verdict.flags & flag::DEGRADATION, 0);
    assert_eq!(out[0].verdict.flags & flag::UNCHECKED, 0);
    assert_eq!(out[0].verdict.threshold_version, 7);

    f.observe(&sample(1, 3, 11.0, 11.0, 1.0), &mut out);
    let last = out.last().unwrap();
    assert_ne!(
        last.verdict.flags & flag::UNCHECKED,
        0,
        "cold results expired"
    );
    assert_eq!(last.verdict.flags & flag::ZEROED, 0);
}

#[test]
fn a_table_without_cold_results_marks_every_record_unchecked() {
    let mut f = filter();
    let out = run_all(&mut f, &regular(1, 3, |_| 1.0));
    assert!(out.iter().all(|r| r.verdict.flags & flag::UNCHECKED != 0));
    assert!(out.iter().all(|r| r.verdict.confidence < 255));
}

#[test]
fn a_rejected_table_keeps_the_previous_one() {
    let mut f = filter();
    f.install_table(TableSpec {
        version: 3,
        cold_valid_until_ns: Some(100 * S),
        ..TableSpec::default()
    })
    .unwrap();
    let bad = TableSpec {
        version: 4,
        cold_flags: vec![(1, flag::MISSING)],
        ..TableSpec::default()
    };
    assert!(f.install_table(bad).is_err());
    assert_eq!(f.table_version(), 3);
    assert_eq!(f.stats().tables_rejected, 1);
    let bad_cfg = TableSpec {
        default: SeriesConfig {
            expected_interval_ns: 0,
            ..SeriesConfig::default()
        },
        ..TableSpec::default()
    };
    assert!(f.install_table(bad_cfg).is_err());
    assert_eq!(f.table_version(), 3);
}

#[test]
fn clustered_series_are_one_effective_series_with_one_budget() {
    let mut f = filter();
    // Members 10, 11, 12 are one template cluster; 10 is the representative.
    let spec = TableSpec {
        clusters: vec![(10, 7), (11, 7), (12, 7)],
        ..TableSpec::default()
    };
    f.install_table(spec).unwrap();
    let mut out = Vec::new();
    // A flood of 9 samples in one window, spread over the three members.
    for k in 0..9u64 {
        let id = 10 + (k % 3);
        f.observe(
            &sample(id, k + 1, k as f64 * 0.01, k as f64 * 0.01, 5.0),
            &mut out,
        );
    }
    f.flush(&mut out);
    assert!(
        out.iter().all(|r| r.series == 10),
        "every record carries the effective id"
    );
    assert_eq!(f.live_series(), 1, "members share one state");
    assert!(
        out.iter().any(|r| r.verdict.flags & flag::TOO_RAPID != 0),
        "the merged flood exceeds one budget"
    );
    let total: u64 = out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 9);
}

#[test]
fn a_member_that_had_its_own_state_is_retired_when_it_joins_a_cluster() {
    let mut f = filter();
    let mut out = Vec::new();
    f.observe(&sample(11, 1, 0.0, 0.0, 5.0), &mut out);
    f.observe(&sample(11, 2, 1.0, 1.0, 5.0), &mut out);
    assert_eq!(f.live_series(), 1);
    f.install_table(TableSpec {
        clusters: vec![(10, 7), (11, 7)],
        ..TableSpec::default()
    })
    .unwrap();
    f.observe(&sample(11, 3, 2.0, 2.0, 5.0), &mut out);
    assert_eq!(
        f.live_series(),
        1,
        "series 11's state is retired, 10 now holds the cluster"
    );
    assert!(out.iter().all(|r| r.kind != Kind::Missing));
}

#[test]
fn class_and_inline_entries_resolve_per_series_then_default() {
    let mut f = filter();
    let spec = TableSpec {
        default: SeriesConfig {
            max: 10.0,
            ..SeriesConfig::default()
        },
        classes: vec![SeriesConfig {
            max: 100.0,
            ..SeriesConfig::default()
        }],
        series: vec![
            (1, Entry::Class(0)),
            (
                2,
                Entry::Config(SeriesConfig {
                    max: 1000.0,
                    ..SeriesConfig::default()
                }),
            ),
        ],
        ..TableSpec::default()
    };
    f.install_table(spec).unwrap();
    let mut out = Vec::new();
    for id in [1u64, 2, 3] {
        f.observe(&sample(id, 1, 0.0, 0.0, 50.0), &mut out);
    }
    assert_eq!(
        out[0].verdict.flags & flag::OVERFLOW,
        0,
        "class max 100 accepts 50"
    );
    assert_eq!(
        out[1].verdict.flags & flag::OVERFLOW,
        0,
        "inline max 1000 accepts 50"
    );
    assert_ne!(
        out[2].verdict.flags & flag::OVERFLOW,
        0,
        "default max 10 rejects 50"
    );
}

#[test]
fn the_cap_passes_new_series_unchecked_and_counts_them() {
    let mut f = Filter::new(engine(2)).unwrap();
    let mut out = Vec::new();
    for id in [1u64, 2, 3] {
        f.observe(&sample(id, 1, 0.0, 0.0, 1.0), &mut out);
    }
    assert_eq!(f.live_series(), 2);
    assert_eq!(f.stats().passthrough_overflow, 1);
    let third = &out[2];
    assert_eq!(third.series, 3);
    assert_ne!(third.verdict.flags & flag::UNCHECKED, 0);
    assert_eq!(third.verdict.action, action::PASS);
    // Existing series keep working.
    f.observe(&sample(1, 2, 1.0, 1.0, 1.0), &mut out);
    assert_eq!(out.last().unwrap().series, 1);
}

#[test]
fn explicit_retire_flushes_the_pending_run_and_frees_the_slot() {
    let mut f = filter();
    let mut out = Vec::new();
    for k in 0..6u64 {
        f.observe(
            &sample(1, k + 1, k as f64 * 0.01, k as f64 * 0.01, 42.0),
            &mut out,
        );
    }
    let before = out.len();
    f.retire(1, &mut out);
    assert_eq!(f.live_series(), 0);
    let total: u64 = out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 6);
    assert!(out.len() > before);
    assert!(out.iter().all(|r| r.kind != Kind::Missing));
}

#[test]
fn verdict_bytes_are_the_documented_layout() {
    let v = Verdict {
        confidence: 0x11,
        action: 0x22,
        flags: 0x0405,
        suppressed: 0x0A0B_0C0D,
        lag_ms: 0x1020_3040,
        format_version: FORMAT_VERSION,
        rung: 3,
        threshold_version: 0x5566,
    };
    let b = v.to_bytes();
    assert_eq!(
        b,
        [
            0x11, 0x22, 0x05, 0x04, 0x0D, 0x0C, 0x0B, 0x0A, 0x40, 0x30, 0x20, 0x10, 1, 3, 0x66,
            0x55
        ]
    );
    assert_eq!(Verdict::from_bytes(b), v);
    assert_eq!(std::mem::size_of::<Verdict>(), 16);
}

#[test]
fn confidence_follows_the_penalty_table_and_saturates() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(flag::SUMMARISED), 255);
    assert_eq!(confidence(flag::MISSING), 0);
    assert_eq!(confidence(flag::UNCHECKED), 155);
    assert_eq!(confidence(flag::TOO_RAPID), 225);
    assert_eq!(confidence(0x0FFF), 0);
}

#[test]
fn reserved_bits_are_never_set() {
    let mut f = filter();
    let mut out = Vec::new();
    let samples = [1.0, f64::NAN, -1.0, 1e300, 0.0];
    for (k, v) in samples.iter().enumerate() {
        f.observe(
            &sample(1, k as u64 + 1, k as f64 * 0.0001, k as f64 * 0.0001, *v),
            &mut out,
        );
    }
    f.flush(&mut out);
    assert!(out.iter().all(|r| r.verdict.flags & 0xF000 == 0));
    assert!(out
        .iter()
        .all(|r| r.verdict.format_version == FORMAT_VERSION));
}

#[test]
fn summaries_carry_a_sketch_of_exactly_their_samples() {
    let mut f = filter();
    // Budget 4: samples 17 to 30 are one summary window. Values 100..104 share two buckets of the
    // sketch (ADR 5 bit-keyed buckets), so the sketch stays within its capacity without collapsing.
    let value = |k: u64| 100.0 + (k % 5) as f64;
    let samples: Vec<Sample> = (0..30)
        .map(|k| sample(1, k + 1, k as f64 * 0.01, k as f64 * 0.01, value(k)))
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    let summary = out
        .iter()
        .find(|r| r.kind == Kind::Summary)
        .expect("a summary record");
    let covered = 1 + summary.verdict.suppressed as u64;
    assert_eq!(
        summary.sketch.count(),
        covered,
        "the sketch counts its samples"
    );
    assert_eq!(covered, 14);
    // Exact nearest-rank median of the covered values (seq 17 to 30, k = 16 to 29).
    let mut exact: Vec<f64> = (16..30).map(value).collect();
    exact.sort_by(f64::total_cmp);
    let want = exact[(0.5 * exact.len() as f64).ceil() as usize - 1];
    let got = summary.sketch.quantile(0.5).expect("non-empty");
    assert!(
        (got - want).abs() <= want / 32.0,
        "median {got} vs exact {want}"
    );
    // Samples and missing records carry no sketch.
    assert!(out
        .iter()
        .filter(|r| r.kind == Kind::Sample)
        .all(|r| r.sketch.is_empty()));
}

#[test]
fn runs_of_identical_values_have_a_single_bucket() {
    let mut f = filter();
    let samples: Vec<Sample> = (0..30)
        .map(|k| sample(1, k + 1, k as f64 * 0.01, k as f64 * 0.01, 7.0))
        .collect();
    let mut out = Vec::new();
    for s in &samples {
        f.observe(s, &mut out);
    }
    f.flush(&mut out);
    let run = out
        .iter()
        .find(|r| r.kind == Kind::Run)
        .expect("a run record");
    assert_eq!(run.sketch.len(), 1);
    assert_eq!(run.sketch.count(), 1 + run.verdict.suppressed as u64);
}
