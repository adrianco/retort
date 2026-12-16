//! One test per hot-path check, the ladder, bounded state and the 16-byte layout.
use plausibility_core::flags as F;
use plausibility_core::table::{Kind, SeriesPatch, TablePatch, SEC};
use plausibility_core::*;

const T0: i64 = 1_800_000_000 * SEC;

fn core_with(budget: u32, cap: usize) -> Core {
    let mut c = Core::new(Params { max_series: cap, sketch_pool: 4 });
    c.set_table(&TablePatch {
        version: Some(7),
        sample_keep: Some(4),
        defaults: SeriesPatch { budget: Some(budget), expected_interval_ns: Some(SEC), ..Default::default() },
        ..Default::default()
    });
    c
}

fn smp(series: u64, seq: u64, ev: i64, arr: i64, v: f64) -> Sample {
    Sample { series, seq: Some(seq), event_ns: T0 + ev, arrival_ns: T0 + arr, value: v }
}

fn obs(c: &mut Core, s: Sample) -> (Verdict, Vec<Record>) {
    let mut out = Vec::new();
    let v = c.observe(&s, &mut |r| out.push(*r));
    (v, out)
}

#[test]
fn verdict_is_16_bytes_little_endian() {
    let v = Verdict {
        confidence: 0xAB,
        action: Action::Summarise,
        flags: 0x0A05,
        suppressed: 0x01020304,
        lag_ms: 0x0A0B0C0D,
        format_version: 1,
        rung: 2,
        threshold_version: 0x1234,
    };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(b, [0xAB, 3, 0x05, 0x0A, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A, 1, 2, 0x34, 0x12]);
    assert_eq!(Verdict::from_bytes(&b), Some(v));
}

#[test]
fn clean_sample_passes_with_full_confidence() {
    let mut c = core_with(3, 10);
    let (v, out) = obs(&mut c, smp(1, 1, 0, 10_000_000, 5.0));
    assert_eq!(v.flags, 0);
    assert_eq!(v.confidence, 255);
    assert_eq!(v.action, Action::Pass);
    assert_eq!(v.threshold_version, 7);
    assert_eq!(v.format_version, 1);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, RecKind::Sample);
    assert_eq!(v.flags & F::RESERVED_MASK, 0);
}

#[test]
fn missing_fires_on_tick_without_a_sample() {
    let mut c = core_with(3, 10);
    obs(&mut c, smp(1, 1, 0, 0, 1.0));
    let mut out = Vec::new();
    c.tick(T0 + 4 * SEC, &mut |r| out.push(*r));
    assert!(out.is_empty(), "stale deadline is 5s");
    c.tick(T0 + 5 * SEC, &mut |r| out.push(*r));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, RecKind::Missing);
    assert_eq!(out[0].verdict.flags, F::MISSING);
    assert_eq!(out[0].first_ns, T0 + 5 * SEC);
    // reported once per gap
    c.tick(T0 + 50 * SEC, &mut |r| out.push(*r));
    assert_eq!(out.len(), 1);
    // re-armed by the next sample
    obs(&mut c, smp(1, 2, 60 * SEC, 60 * SEC, 1.0));
    c.tick(T0 + 66 * SEC, &mut |r| out.push(*r));
    assert_eq!(out.len(), 2);
}

#[test]
fn counter_decrease_is_overflow_and_new_base_is_accepted() {
    let mut c = core_with(3, 10);
    c.configure_series(1, &SeriesPatch { kind: Some(Kind::Counter), min: Some(0.0), ..Default::default() });
    obs(&mut c, smp(1, 1, 0, 0, 100.0));
    let (v, _) = obs(&mut c, smp(1, 2, SEC, SEC, 10.0));
    assert_eq!(v.flags & F::OVERFLOWED, F::OVERFLOWED);
    let (v, _) = obs(&mut c, smp(1, 3, 2 * SEC, 2 * SEC, 20.0));
    assert_eq!(v.flags, 0, "counter continues from the new base");
}

#[test]
fn overflow_at_and_sign_flip() {
    let mut c = core_with(3, 10);
    c.configure_series(1, &SeriesPatch { min: Some(0.0), overflow_at: Some(1000.0), ..Default::default() });
    let (v, _) = obs(&mut c, smp(1, 1, 0, 0, 1001.0));
    assert!(v.flags & F::OVERFLOWED != 0);
    assert!(v.flags & F::CORRUPTED == 0);
    let (v, _) = obs(&mut c, smp(1, 2, SEC, SEC, -4.0));
    assert!(v.flags & F::OVERFLOWED != 0, "negative where min >= 0 is a sign flip");
}

#[test]
fn corrupted_nan_inf_bounds_and_step() {
    let mut c = core_with(3, 10);
    c.configure_series(1, &SeriesPatch { min: Some(-10.0), max: Some(100.0), max_step: Some(20.0), ..Default::default() });
    let mut t = 0;
    let mut seq = 0;
    let mut go = |c: &mut Core, v: f64| {
        seq += 1;
        t += SEC;
        obs(c, smp(1, seq, t, t, v)).0
    };
    assert_eq!(go(&mut c, 50.0).flags, 0);
    assert!(go(&mut c, f64::NAN).flags & F::CORRUPTED != 0);
    assert!(go(&mut c, f64::INFINITY).flags & F::CORRUPTED != 0);
    assert!(go(&mut c, 500.0).flags & F::CORRUPTED != 0);
    assert!(go(&mut c, -11.0).flags & F::CORRUPTED != 0);
    // previous accepted value is still 50, so 60 is a plausible step
    assert_eq!(go(&mut c, 60.0).flags, 0);
    assert!(go(&mut c, 90.0).flags & F::CORRUPTED != 0, "step 30 > 20");
    assert_eq!(go(&mut c, 70.0).flags, 0, "spike did not become the baseline");
}

#[test]
fn out_of_order_by_seq_and_by_event_time() {
    let mut c = core_with(3, 10);
    obs(&mut c, smp(1, 1, 0, 0, 1.0));
    obs(&mut c, smp(1, 3, 2 * SEC, 2 * SEC, 1.0));
    let (v, _) = obs(&mut c, smp(1, 2, SEC, 2 * SEC + 1, 1.0));
    assert!(v.flags & F::OUT_OF_ORDER != 0);
    let (v, _) = obs(&mut c, smp(1, 3, 2 * SEC, 2 * SEC + 2, 1.0));
    assert!(v.flags & F::OUT_OF_ORDER != 0, "duplicate seq");
    let (v, _) = obs(&mut c, smp(1, 9, 3 * SEC, 3 * SEC, 1.0));
    assert_eq!(v.flags, 0, "seq gap alone is not out of order");
    // no seq: event time behind the last seen
    let mut c = core_with(3, 10);
    let mk = |ev: i64, arr: i64| Sample { series: 2, seq: None, event_ns: T0 + ev, arrival_ns: T0 + arr, value: 1.0 };
    obs(&mut c, mk(5 * SEC, 5 * SEC));
    let (v, _) = obs(&mut c, mk(4 * SEC, 5 * SEC + 1));
    assert!(v.flags & F::OUT_OF_ORDER != 0);
}

#[test]
fn too_rapid_by_series_budget_and_by_global_budget() {
    let mut c = core_with(3, 10);
    let mut fl = Vec::new();
    for i in 0..5u64 {
        let (v, _) = obs(&mut c, smp(1, i, 0, (i as i64) * 1000, 1.0 + i as f64));
        fl.push(v.flags & F::TOO_RAPID != 0);
    }
    assert_eq!(fl, vec![false, false, false, true, true]);

    let mut c = core_with(100, 10);
    c.set_table(&TablePatch { global_budget: Some(2), ..Default::default() });
    let (a, _) = obs(&mut c, smp(1, 1, 0, 0, 1.0));
    let (b, _) = obs(&mut c, smp(2, 1, 0, 1, 1.0));
    let (d, _) = obs(&mut c, smp(3, 1, 0, 2, 1.0));
    assert_eq!((a.flags, b.flags), (0, 0));
    assert!(d.flags & F::TOO_RAPID != 0, "global budget flags a different series");
}

#[test]
fn infrequent_when_gap_exceeds_max_interval() {
    let mut c = core_with(3, 10);
    obs(&mut c, smp(1, 1, 0, 0, 1.0));
    let (v, _) = obs(&mut c, smp(1, 2, 3 * SEC, 3 * SEC, 1.0));
    assert_eq!(v.flags & F::INFREQUENT, 0, "exactly max_interval is fine");
    let (v, _) = obs(&mut c, smp(1, 3, 7 * SEC, 7 * SEC, 1.0));
    assert!(v.flags & F::INFREQUENT != 0);
}

#[test]
fn delayed_when_lag_exceeds_limit_and_lag_ms_reported() {
    let mut c = core_with(3, 10);
    let (v, _) = obs(&mut c, smp(1, 1, 0, 1500 * 1_000_000, 1.0));
    assert_eq!(v.flags, 0);
    assert_eq!(v.lag_ms, 1500);
    let (v, _) = obs(&mut c, smp(1, 2, SEC, 4 * SEC, 1.0));
    assert!(v.flags & F::DELAYED != 0);
    assert_eq!(v.lag_ms, 3000);
    assert_eq!(v.confidence, 255 - 100 - 0);
}

#[test]
fn confidence_is_saturating_penalty_sum() {
    assert_eq!(verdict::confidence_for(0), 255);
    assert_eq!(verdict::confidence_for(F::MISSING), 55);
    assert_eq!(verdict::confidence_for(F::MISSING | F::OVERFLOWED), 0);
    assert_eq!(verdict::confidence_for(F::SUMMARISED), 255);
}

#[test]
fn ladder_escalates_immediately_and_decays_one_rung_per_window() {
    let mut c = core_with(2, 10); // dedup > 2, summarise > 8, sample > 32
    let mut rungs = Vec::new();
    let mut seq = 0;
    // window 0: 40 arrivals
    for i in 0..40 {
        seq += 1;
        let (v, _) = obs(&mut c, smp(1, seq, 0, i * 1000, 5.0));
        rungs.push(v.rung);
    }
    assert_eq!(rungs[0], 0);
    assert_eq!(rungs[2], 1); // 3rd sample > budget 2
    assert_eq!(rungs[8], 2); // 9th > 4*2
    assert_eq!(rungs[32], 3); // 33rd > 16*2
    // quiet windows decay by one rung per window
    let mut after = Vec::new();
    for w in 1..=4 {
        seq += 1;
        let (v, _) = obs(&mut c, smp(1, seq, w * SEC, w * SEC, 5.0));
        after.push(v.rung);
    }
    // the first quiet window still inherits the busy window's target (3); then one rung per window
    assert_eq!(after, vec![3, 2, 1, 0]);
}

#[test]
fn dedup_rung_collapses_identical_values_into_a_run_with_count() {
    let mut c = core_with(1, 10); // dedup from the 2nd sample in a window
    let mut all = Vec::new();
    for i in 0..4 {
        let (_, o) = obs(&mut c, smp(1, i + 1, 0, i as i64 * 1000, 9.0));
        all.extend(o);
    }
    // first sample passes (rung 0), samples 2..=4 form a run still pending
    assert_eq!(all.len(), 1);
    let mut o = Vec::new();
    c.tick(T0 + SEC, &mut |r| o.push(*r));
    assert_eq!(o.len(), 1);
    let r = o[0];
    assert_eq!(r.kind, RecKind::Run);
    assert_eq!(r.count, 3);
    assert_eq!(r.verdict.suppressed, 2);
    assert!(r.verdict.flags & F::SUMMARISED != 0);
    assert_eq!(r.verdict.action, Action::Dedup);
    assert_eq!(r.value, 9.0);
}

#[test]
fn summary_rung_keeps_exact_count_sum_min_max_and_ors_flags() {
    let mut c = core_with(1, 10); // summarise from sample 5 (> 4*1)
    let mut recs = Vec::new();
    let mut sum = 0.0;
    for i in 0..10u64 {
        let v = if i == 7 { f64::NAN } else { (i + 1) as f64 };
        if !v.is_nan() {
            if i >= 4 {
                sum += v;
            }
        }
        let (_, o) = obs(&mut c, smp(1, i + 1, 0, i as i64 * 1000, v));
        recs.extend(o);
    }
    c.flush(&mut |r| recs.push(*r));
    let s = recs.iter().find(|r| r.kind == RecKind::Summary).expect("summary");
    assert_eq!(s.count, 6, "samples 5..=10");
    assert_eq!(s.verdict.suppressed, 5);
    assert!(s.verdict.flags & F::CORRUPTED != 0, "NaN flag survives summarisation");
    assert!(s.verdict.flags & F::SUMMARISED != 0);
    assert!(s.sum.is_nan(), "NaN poisons the sum deterministically");
    assert_eq!(s.min, 5.0);
    assert_eq!(s.max, 10.0);
    assert!(s.p50 >= 4.0 && s.p50 <= 10.0 && s.p99 >= s.p50);
    let _ = sum;
    let total: u32 = recs.iter().map(|r| r.count).sum();
    assert_eq!(total, 10);
}

#[test]
fn sample_rung_keeps_one_in_n_and_reports_the_drops() {
    let mut c = core_with(1, 10); // sample rung beyond 16 per window; keep 1 in 4
    let mut recs = Vec::new();
    for i in 0..60u64 {
        let (_, o) = obs(&mut c, smp(1, i + 1, 0, i as i64 * 1000, i as f64));
        recs.extend(o);
    }
    c.flush(&mut |r| recs.push(*r));
    let total: u32 = recs.iter().map(|r| r.count).sum();
    assert_eq!(total, 60, "every sample is accounted for");
    let kept: Vec<_> = recs.iter().filter(|r| r.verdict.action == Action::Sample && r.kind == RecKind::Sample).collect();
    assert!(!kept.is_empty());
    assert!(kept.iter().any(|r| r.verdict.suppressed == 3), "kept record reports the 3 dropped before it");
    assert!(kept.iter().filter(|r| r.verdict.suppressed > 0).all(|r| r.verdict.flags & F::SUMMARISED != 0));
}

#[test]
fn series_cap_passes_new_series_unchecked_and_counts_them() {
    let mut c = core_with(3, 2);
    obs(&mut c, smp(1, 1, 0, 0, 1.0));
    obs(&mut c, smp(2, 1, 0, 0, 1.0));
    let (v, out) = obs(&mut c, smp(3, 1, 0, 0, f64::NAN));
    assert_eq!(v.flags & F::UNCHECKED, F::UNCHECKED);
    assert_eq!(out.len(), 1, "passed through, not dropped");
    assert_eq!(c.stats().untracked, 1);
    assert_eq!(c.stats().series, 2);
    // tracked series are unaffected
    let (v, _) = obs(&mut c, smp(1, 2, SEC, SEC, 1.0));
    assert_eq!(v.flags, 0);
}

#[test]
fn cold_flags_are_unchecked_after_expiry() {
    let mut c = core_with(3, 10);
    c.set_table(&TablePatch { cold_enabled: Some(true), cold_valid_until_ns: Some(T0 + 10 * SEC), ..Default::default() });
    c.configure_series(1, &SeriesPatch { cold_flags: Some(F::ZEROED | F::OVERFLOWED), ..Default::default() });
    let (v, _) = obs(&mut c, smp(1, 1, 0, 0, 1.0));
    assert_eq!(v.flags, F::ZEROED, "cold flags are masked to cold hazards");
    let (v, _) = obs(&mut c, smp(1, 2, 11 * SEC, 11 * SEC, 1.0));
    assert_eq!(v.flags & F::UNCHECKED, F::UNCHECKED);
    assert_eq!(v.flags & F::ZEROED, 0);
}

#[test]
fn sketch_buckets_are_monotone_and_bit_derived() {
    use plausibility_core::sketch::*;
    let mut last = 0;
    let mut v = 0.01;
    while v < 1e9 {
        let b = bucket_of(v);
        assert!(b >= last);
        last = b;
        if b > 0 && b < BUCKETS - 1 {
            assert!(bucket_value(b) <= v && v < bucket_value(b) * 1.26);
        }
        v *= 1.07;
    }
    assert_eq!(bucket_of(-1.0), 0);
    assert_eq!(bucket_of(0.0), 0);
}
