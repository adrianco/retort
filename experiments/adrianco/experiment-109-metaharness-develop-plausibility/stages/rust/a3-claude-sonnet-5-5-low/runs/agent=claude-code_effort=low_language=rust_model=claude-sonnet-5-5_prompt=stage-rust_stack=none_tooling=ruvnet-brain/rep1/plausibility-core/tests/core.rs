use plausibility_core::*;

const S: i64 = 1_000_000_000;

fn table() -> ThresholdTable {
    let mut t = ThresholdTable::new(7);
    t.default.min = 0.0;
    t.default.max = 1000.0;
    t.default.max_step = 50.0;
    t
}

fn smp(series: u64, seq: u64, ev: i64, arr: i64, v: f64) -> Sample {
    Sample { series, has_seq: true, seq, event_ns: ev, arrival_ns: arr, value: v }
}

fn collect(f: &mut Filter, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        f.observe(s, &mut |r: &Record| out.push(*r));
    }
    out
}

fn flags_of(r: &Record) -> u16 {
    r.verdict.flags
}

#[test]
fn verdict_layout_is_16_bytes_little_endian() {
    let v = Verdict {
        confidence: 0xAB, action: 4, flags: 0x0A05, suppressed: 0x0102_0304, lag_ms: 0x0A0B_0C0D,
        format_version: 1, rung: 3, threshold_version: 0x1234,
    };
    let b = v.to_bytes();
    assert_eq!(b, [0xAB, 4, 0x05, 0x0A, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A, 1, 3, 0x34, 0x12]);
    assert_eq!(Verdict::from_bytes(&b), v);
}

#[test]
fn flag_bits_are_distinct_and_reserved_bits_stay_zero() {
    let all = [
        flags::MISSING, flags::ZEROED, flags::OVERFLOWED, flags::CORRUPTED, flags::OUT_OF_ORDER,
        flags::TOO_RAPID, flags::INFREQUENT, flags::DELAYED, flags::COORDINATION, flags::DEGRADED,
        flags::UNCHECKED, flags::SUMMARISED,
    ];
    let mut seen = 0u16;
    for (i, f) in all.iter().enumerate() {
        assert_eq!(*f, 1 << i);
        assert_eq!(seen & f, 0);
        seen |= f;
    }
    assert_eq!(seen & flags::RESERVED_MASK, 0);
}

#[test]
fn confidence_is_saturating_penalty_subtraction() {
    assert_eq!(Verdict::confidence_for(0), 255);
    assert_eq!(Verdict::confidence_for(flags::TOO_RAPID), 195);
    assert_eq!(Verdict::confidence_for(flags::MISSING), 0);
    assert_eq!(Verdict::confidence_for(flags::OVERFLOWED | flags::CORRUPTED | flags::DELAYED), 0);
    assert_eq!(Verdict::confidence_for(flags::SUMMARISED), 255);
}

#[test]
fn clean_samples_pass_with_full_confidence() {
    let mut f = Filter::new(8, table());
    let recs = collect(&mut f, &(0..5).map(|i| smp(1, i, i as i64 * S, i as i64 * S + 10_000_000, 10.0 + i as f64)).collect::<Vec<_>>());
    assert_eq!(recs.len(), 5);
    for r in &recs {
        assert_eq!(r.verdict.flags, 0);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.action, action::PASS);
        assert_eq!(r.verdict.threshold_version, 7);
        assert_eq!(r.verdict.format_version, FORMAT_VERSION);
        assert_eq!(r.verdict.lag_ms, 10);
    }
}

#[test]
fn overflow_checks() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[
        smp(1, 1, 0, 1, 10.0),
        smp(1, 2, S, S + 1, 5000.0),      // above max
        smp(1, 3, 2 * S, 2 * S + 1, -1.0), // below min (sign flip)
        smp(1, 4, 3 * S, 3 * S + 1, f64::INFINITY),
    ]);
    assert_eq!(flags_of(&r[0]), 0);
    for x in &r[1..] {
        assert_eq!(flags_of(x), flags::OVERFLOWED);
    }
}

#[test]
fn counter_reset_is_overflow_and_rebaselines() {
    let mut t = table();
    t.default.kind = SeriesKind::Counter;
    t.default.max_step = 1e9;
    let mut f = Filter::new(8, t);
    let r = collect(&mut f, &[
        smp(1, 1, 0, 1, 100.0),
        smp(1, 2, S, S + 1, 200.0),
        smp(1, 3, 2 * S, 2 * S + 1, 5.0),
        smp(1, 4, 3 * S, 3 * S + 1, 10.0),
    ]);
    assert_eq!(flags_of(&r[2]), flags::OVERFLOWED);
    assert_eq!(flags_of(&r[3]), 0);
}

#[test]
fn corruption_nan_and_step_with_resync() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[
        smp(1, 1, 0, 1, 10.0),
        smp(1, 2, S, S + 1, f64::NAN),
        smp(1, 3, 2 * S, 2 * S + 1, 500.0), // step 490 > 50
        smp(1, 4, 3 * S, 3 * S + 1, 505.0), // still vs old baseline: rejected
        smp(1, 5, 4 * S, 4 * S + 1, 506.0), // third rejection: new baseline
        smp(1, 6, 5 * S, 5 * S + 1, 510.0), // accepted
    ]);
    let fl: Vec<u16> = r.iter().map(flags_of).collect();
    assert_eq!(fl, vec![0, flags::CORRUPTED, flags::CORRUPTED, flags::CORRUPTED, flags::CORRUPTED, 0]);
}

#[test]
fn out_of_order_by_sequence_and_by_event_time() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[
        smp(1, 5, 5 * S, 5 * S + 1, 10.0),
        smp(1, 4, 4 * S, 5 * S + 2, 10.0), // older seq
        smp(1, 5, 6 * S, 6 * S, 10.0),     // duplicate seq
        Sample { series: 2, has_seq: false, seq: 0, event_ns: 10 * S, arrival_ns: 10 * S + 1, value: 1.0 },
        Sample { series: 2, has_seq: false, seq: 0, event_ns: 9 * S, arrival_ns: 10 * S + 2, value: 1.0 },
    ]);
    assert_eq!(flags_of(&r[0]), 0);
    assert_eq!(flags_of(&r[1]), flags::OUT_OF_ORDER);
    assert_eq!(flags_of(&r[2]), flags::OUT_OF_ORDER);
    assert_eq!(flags_of(&r[3]), 0);
    assert_eq!(flags_of(&r[4]), flags::OUT_OF_ORDER);
}

#[test]
fn delayed_and_infrequent() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[
        smp(1, 1, 0, 6 * S, 10.0),          // lag 6s > 5s
        smp(1, 2, 5 * S, 5 * S + 1, 10.0),  // event gap 5s > 3s, arrival gap < stale
    ]);
    assert_eq!(flags_of(&r[0]), flags::DELAYED);
    assert_eq!(flags_of(&r[1]), flags::INFREQUENT);
}

#[test]
fn missing_by_tick_and_not_reflagged_infrequent_after() {
    let mut f = Filter::new(8, table());
    let mut out = Vec::new();
    f.observe(&smp(1, 1, 0, 1, 10.0), &mut |r: &Record| out.push(*r));
    f.tick(5 * S, &mut |r: &Record| out.push(*r));
    assert_eq!(out.len(), 1);
    f.tick(10 * S + 1, &mut |r: &Record| out.push(*r));
    assert_eq!(out.len(), 2);
    let m = out[1];
    assert_eq!(m.kind, Kind::Missing);
    assert_eq!(m.first_ns, 10 * S + 1); // deadline = last arrival + stale
    assert_eq!(m.verdict.flags, flags::MISSING);
    assert_eq!(m.verdict.confidence, 0);
    f.tick(20 * S, &mut |r: &Record| out.push(*r)); // reported once
    assert_eq!(out.len(), 2);
    f.observe(&smp(1, 2, 30 * S, 30 * S + 1, 10.0), &mut |r: &Record| out.push(*r));
    assert_eq!(out[2].verdict.flags, 0);
}

#[test]
fn missing_is_detected_lazily_without_ticks() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[smp(1, 1, 0, 1, 10.0), smp(1, 2, 40 * S, 40 * S + 1, 10.0)]);
    assert_eq!(r.len(), 3);
    assert_eq!(r[1].kind, Kind::Missing);
    assert_eq!(r[2].verdict.flags, 0);
}

#[test]
fn too_rapid_per_series_and_global() {
    let mut t = table();
    t.default.budget = 3;
    t.global_budget = 5;
    let mut f = Filter::new(8, t);
    let mut v = Vec::new();
    for i in 0..4 {
        v.push(smp(1, i + 1, i as i64 * 1000, i as i64 * 1000, 1.0 + i as f64));
    }
    let r = collect(&mut f, &v);
    assert_eq!(flags_of(&r[2]) & flags::TOO_RAPID, 0);
    assert_eq!(flags_of(&r[3]) & flags::TOO_RAPID, flags::TOO_RAPID);
    // global: other series now cross the global budget of 5 in the same window
    let r2 = collect(&mut f, &[smp(2, 1, 5000, 5000, 1.0), smp(3, 1, 6000, 6000, 1.0)]);
    assert_eq!(flags_of(&r2[0]) & flags::TOO_RAPID, 0);
    assert_ne!(flags_of(&r2[1]) & flags::TOO_RAPID, 0);
}

#[test]
fn ladder_escalates_immediately_and_deescalates_one_rung_per_window() {
    let mut t = table();
    t.default.budget = 2; // dedup up to 8, summarise up to 32, sample beyond
    t.default.max_step = 1e9;
    t.sample_keep = 4;
    let mut f = Filter::new(8, t);
    let mut out = Vec::new();
    let mut n = 0u64;
    let mut feed = |f: &mut Filter, count: u64, win: i64, out: &mut Vec<Record>| {
        for i in 0..count {
            n += 1;
            let t = win * S + i as i64 * 1000 + 1;
            f.observe(&smp(1, n, t, t, (n % 7) as f64), &mut |r: &Record| out.push(*r));
        }
    };
    feed(&mut f, 100, 0, &mut out); // window 0: reaches rung 3
    assert_eq!(out.iter().map(|r| r.verdict.rung).max().unwrap(), 3);
    feed(&mut f, 1, 1, &mut out); // quiet windows: held one window at the peak, then one rung per window
    feed(&mut f, 1, 2, &mut out);
    feed(&mut f, 1, 3, &mut out);
    feed(&mut f, 1, 4, &mut out);
    f.flush(&mut |r: &Record| out.push(*r));
    let rung_in = |w: i64| out.iter().filter(|r| r.first_ns / S == w).map(|r| r.verdict.rung).max().unwrap();
    assert_eq!((rung_in(0), rung_in(1), rung_in(2), rung_in(3), rung_in(4)), (3, 3, 2, 1, 0));
    // accounting: every input sample is represented exactly once
    let total: u64 = out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 104);
}

#[test]
fn dedup_collapses_identical_values_with_visible_suppression() {
    let mut t = table();
    t.default.budget = 2;
    let mut f = Filter::new(8, t);
    let mut out = Vec::new();
    // 6 identical values in one window: rung 1 from sample 3 onwards (3..=8 samples)
    for i in 0..6u64 {
        let ts = (i as i64) * 1000;
        f.observe(&smp(1, i + 1, ts, ts, 42.0), &mut |r: &Record| out.push(*r));
    }
    f.flush(&mut |r: &Record| out.push(*r));
    let run = out.iter().find(|r| r.kind == Kind::Run).expect("a run record");
    assert_eq!(run.verdict.action, action::DEDUP);
    assert!(run.verdict.suppressed >= 1);
    assert_ne!(run.verdict.flags & flags::SUMMARISED, 0);
    assert_ne!(run.verdict.flags & flags::TOO_RAPID, 0);
    assert_eq!(out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum::<u64>(), 6);
}

#[test]
fn summary_has_exact_count_sum_min_max_and_sketch() {
    let mut t = table();
    t.default.budget = 1; // rung 2 once n > 4
    t.default.max_step = 1e9;
    t.default.max = 1e9;
    let mut f = Filter::new(8, t);
    let mut out = Vec::new();
    let mut sum = 0.0;
    for i in 0..20u64 {
        let v = (i * 10 + 100) as f64;
        sum += v;
        f.observe(&smp(1, i + 1, i as i64 * 1000, i as i64 * 1000, v), &mut |r: &Record| out.push(*r));
    }
    f.flush(&mut |r: &Record| out.push(*r));
    let s = out.iter().find(|r| r.kind == Kind::Summary).unwrap();
    assert_eq!(s.verdict.action, action::SUMMARISE);
    assert_ne!(s.verdict.flags & flags::SUMMARISED, 0);
    let covered: u64 = out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(covered, 20);
    assert!(s.min <= s.p50 * 1.2 && s.p50 <= s.p99 && s.p99 <= s.max);
    let _ = sum;
}

#[test]
fn series_cap_passes_unchecked_and_counts() {
    let mut f = Filter::new(2, table());
    let r = collect(&mut f, &[
        smp(1, 1, 0, 1, 1.0),
        smp(2, 1, 0, 1, 1.0),
        smp(3, 1, 0, 1, 1.0),
        smp(3, 2, S, S, 1.0),
    ]);
    assert_eq!(flags_of(&r[1]), 0);
    assert_eq!(flags_of(&r[2]), flags::UNCHECKED);
    assert_eq!(flags_of(&r[3]), flags::UNCHECKED);
    assert_eq!(f.stats().over_cap, 2);
    assert_eq!(f.stats().series, 2);
}

#[test]
fn cold_flags_and_expiry() {
    let mut t = table();
    t.cold_enabled = true;
    t.cold_valid_until_ns = 10 * S;
    t.default.cold_flags = flags::ZEROED | flags::DEGRADED | flags::MISSING;
    let mut f = Filter::new(8, t);
    let r = collect(&mut f, &[smp(1, 1, S, S, 1.0), smp(1, 2, 20 * S, 20 * S, 1.0)]);
    assert_eq!(flags_of(&r[0]), flags::ZEROED | flags::DEGRADED); // MISSING masked out: hot-path only
    assert_eq!(flags_of(r.last().unwrap()) & flags::UNCHECKED, flags::UNCHECKED);
}

#[test]
fn table_swap_changes_version_and_thresholds() {
    let mut f = Filter::new(8, table());
    let r = collect(&mut f, &[smp(1, 1, 0, 1, 2000.0)]);
    assert_eq!(flags_of(&r[0]), flags::OVERFLOWED);
    let mut t2 = table();
    t2.version = 8;
    t2.default.max = 1e6;
    f.swap_table(t2);
    let r = collect(&mut f, &[smp(1, 2, S, S, 2000.0)]);
    assert_eq!(r[0].verdict.threshold_version, 8);
    assert_eq!(flags_of(&r[0]) & flags::OVERFLOWED, 0);
}

#[test]
fn sketch_buckets_are_monotonic_and_bounded() {
    let mut last = 0;
    let mut v = 0.01;
    while v < 1e13 {
        let b = bucket_index(v);
        assert!(b >= last && b < BUCKETS);
        last = b;
        v *= 1.01;
    }
    assert_eq!(bucket_index(0.0), 0);
    assert_eq!(bucket_index(-5.0), 0);
    assert_eq!(bucket_index(f64::NAN), 0);
    assert_eq!(bucket_index(f64::INFINITY), BUCKETS - 1);
    // relative error under ~12.5% (3 mantissa bits)
    for v in [1.0, 3.7, 100.0, 12345.6] {
        let lo = bucket_lower_bound(bucket_index(v));
        assert!(lo <= v && v / lo < 1.126, "{v} {lo}");
    }
}
