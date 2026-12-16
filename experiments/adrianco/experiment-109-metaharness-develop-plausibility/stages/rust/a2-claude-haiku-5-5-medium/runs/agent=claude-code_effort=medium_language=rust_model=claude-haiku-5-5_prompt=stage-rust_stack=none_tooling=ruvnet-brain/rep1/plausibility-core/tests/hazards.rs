mod common;
use common::*;
use plausibility_core::verdict::flags::*;
use plausibility_core::{RecordKind, Sample};

#[test]
fn clean_stream_has_no_flags() {
    let mut e = engine_with(gauge());
    let samples: Vec<Sample> = (0..20).map(|k| sample(1, k * S, 10.0 + (k % 3) as f64)).collect();
    let out = flushed(&mut e, run(&mut e_clone_free(), &samples));
    assert_eq!(out.len(), 20);
    assert!(out.iter().all(|r| r.verdict.flags == 0 && r.verdict.confidence == 255));
    assert!(out.iter().all(|r| r.verdict.format_version == 1 && r.verdict.threshold_version == 7));
}

fn e_clone_free() -> plausibility_core::Engine {
    engine_with(gauge())
}

#[test]
fn missing_fires_at_deadline_once_and_rearms() {
    let mut e = engine_with(gauge());
    let mut out = run(&mut e, &[sample(1, 0, 10.0)]);
    let base = out.len();
    e.tick(4 * S + 999 * MS, &mut out);
    assert_eq!(out.len(), base, "no record before the deadline");
    e.tick(5 * S, &mut out);
    assert_eq!(out.len(), base + 1);
    let r = out[base];
    assert_eq!(r.kind, RecordKind::Missing);
    assert_eq!(r.first_ns, 5 * S);
    assert_eq!(r.verdict.flags, MISSING);
    assert_eq!(r.value, 10.0, "missing record carries the last value");
    e.tick(60 * S, &mut out);
    assert_eq!(out.len(), base + 1, "one missing record per gap");
    e.observe(sample(1, 61 * S, 11.0), &mut out);
    e.tick(70 * S, &mut out);
    assert_eq!(out.len(), base + 3, "a new gap after a sample is reported again");
    assert_eq!(out[base + 2].first_ns, 66 * S);
}

#[test]
fn missing_timer_works_beyond_wheel_horizon() {
    let mut th = gauge();
    th.stale_ns = 60 * S;
    let mut e = engine_with(th);
    let mut out = run(&mut e, &[sample(1, 0, 1.0)]);
    e.tick(59 * S, &mut out);
    assert_eq!(out.len(), 1, "only the sample's own record so far");
    e.tick(61 * S, &mut out);
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].kind, RecordKind::Missing);
    assert_eq!(out[1].first_ns, 60 * S);
}

#[test]
fn overflow_on_range_and_counter_reset() {
    let mut e = engine_with(gauge());
    let out = run(&mut e, &[sample(1, 0, 500.0), sample(1, S, 2000.0), sample(1, 2 * S, 600.0)]);
    assert_eq!(out[0].verdict.flags, 0);
    assert_eq!(out[1].verdict.flags, OVERFLOW);
    // out-of-range value does not become the baseline: 600 is a plain step of 100
    assert_eq!(out[2].verdict.flags, 0);

    let mut th = gauge();
    th.kind = plausibility_core::Kind::Counter;
    th.min = 0.0;
    th.max = 1e9;
    let mut c = engine_with(th);
    let out = run(&mut c, &[sample(2, 0, 100.0), sample(2, S, 150.0), sample(2, 2 * S, 3.0)]);
    assert_eq!(out[1].verdict.flags, 0);
    assert_eq!(out[2].verdict.flags, OVERFLOW, "counter decrease is a reset");
}

#[test]
fn corrupt_on_nan_and_on_step() {
    let mut th = gauge();
    th.max_step = 50.0;
    let mut e = engine_with(th);
    let out = run(&mut e, &[sample(1, 0, 10.0), sample(1, S, f64::NAN), sample(1, 2 * S, 12.0), sample(1, 3 * S, 500.0)]);
    assert_eq!(out[0].verdict.flags, 0);
    assert_eq!(out[1].verdict.flags, CORRUPT);
    assert!(out[1].value.is_nan());
    assert_eq!(out[2].verdict.flags, 0, "NaN does not move the baseline");
    assert_eq!(out[3].verdict.flags, CORRUPT, "500 is within [0,1000] but the step is too large");
}

#[test]
fn out_of_order_by_sequence_and_event_time() {
    let mut e = engine_with(gauge());
    let mk = |t: i64, seq: u64| Sample { series: 1, event_ns: t, arrival_ns: t, seq: Some(seq), value: 1.0 };
    let out = run(&mut e, &[mk(0, 1), mk(S, 2), mk(2 * S, 2), mk(3 * S, 3)]);
    assert_eq!(out[0].verdict.flags, 0);
    assert_eq!(out[2].verdict.flags, OUT_OF_ORDER, "duplicate sequence");
    assert_eq!(out[3].verdict.flags, 0);
    let late = Sample { series: 1, event_ns: 2 * S + 1, arrival_ns: 4 * S, seq: None, value: 1.0 };
    let mut e2 = engine_with(gauge());
    let out = run(&mut e2, &[sample(1, 5 * S, 1.0), late]);
    assert_eq!(out[1].verdict.flags, OUT_OF_ORDER, "event time behind last seen");
}

#[test]
fn delayed_on_lag_limit_with_lag_ms() {
    let mut e = engine_with(gauge());
    let out = run(&mut e, &[Sample { series: 1, event_ns: 0, arrival_ns: 7 * S, seq: None, value: 1.0 }]);
    assert_eq!(out[0].verdict.flags, DELAYED);
    assert_eq!(out[0].verdict.lag_ms, 7000);
}

#[test]
fn infrequent_on_gap_above_factor() {
    let mut e = engine_with(gauge());
    let out = run(&mut e, &[sample(1, 0, 1.0), sample(1, S, 1.0), sample(1, 4 * S, 1.0)]);
    assert_eq!(out[1].verdict.flags, 0);
    assert_eq!(out[2].verdict.flags, INFREQUENT);
}

#[test]
fn per_series_too_rapid_counts_arrivals_in_window() {
    let mut th = gauge();
    th.budget = 3;
    th.stale_ns = 0;
    let mut e = engine_with(th);
    // distinct values, so the ladder does not collapse them into a run
    let samples: Vec<Sample> = (0..4).map(|k| sample(1, k * 100 * MS, 1.0 + k as f64)).collect();
    let first = run(&mut e, &samples);
    let out = flushed(&mut e, first);
    // rung 1 (4 arrivals <= 4 * budget): each value is its own run, closed at window end
    let flagged: Vec<_> = out.iter().filter(|r| r.verdict.flags & TOO_RAPID != 0).collect();
    assert_eq!(flagged.len(), 1, "only the fourth arrival exceeds budget 3");
    assert_eq!(flagged[0].value, 4.0);
    assert_eq!(out.iter().map(|r| r.count).sum::<u64>(), 4);
}

#[test]
fn global_budget_flags_all_series() {
    let mut e = plausibility_core::Engine::new(
        plausibility_core::EngineConfig { window_ns: S, global_budget: 3, max_series: 16 },
        plausibility_core::ThresholdTable::new(1, gauge()),
    )
    .unwrap();
    let samples = [sample(1, 0, 1.0), sample(2, 1, 1.0), sample(3, 2, 1.0), sample(4, 3, 1.0)];
    let out = run(&mut e, &samples);
    assert_eq!(out[2].verdict.flags, 0);
    assert_eq!(out[3].verdict.flags, TOO_RAPID);
}

#[test]
fn series_table_full_passes_unchecked_and_counts() {
    let mut e = plausibility_core::Engine::new(
        plausibility_core::EngineConfig { window_ns: S, global_budget: 0, max_series: 2 },
        plausibility_core::ThresholdTable::new(1, gauge()),
    )
    .unwrap();
    let out = run(&mut e, &[sample(1, 0, 1.0), sample(2, 0, 1.0), sample(3, 0, 1.0), sample(1, S, 1.0)]);
    assert_eq!(out[2].verdict.flags, UNCHECKED);
    assert_eq!(out[2].verdict.confidence, 128);
    assert_eq!(out[3].verdict.flags, 0, "known series still judged");
    assert_eq!(e.stats().unchecked, 1);
    assert_eq!(e.stats().series, 2);
}

#[test]
fn penalties_and_reserved_bits() {
    use plausibility_core::verdict::confidence_for;
    assert_eq!(confidence_for(0), 255);
    assert_eq!(confidence_for(OUT_OF_ORDER), 175);
    assert_eq!(confidence_for(MISSING | CORRUPT), 0);
    assert_eq!(confidence_for(SUMMARISED), 255);
}
