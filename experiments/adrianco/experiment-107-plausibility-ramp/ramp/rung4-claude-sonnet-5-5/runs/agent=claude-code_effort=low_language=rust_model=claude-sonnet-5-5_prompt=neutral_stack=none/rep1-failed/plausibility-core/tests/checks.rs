use plausibility_core::*;

const S: i64 = 1_000_000_000;

fn smp(series: u64, t: i64, a: i64, seq: u64, v: f64) -> Sample {
    Sample { series, t, a, seq: Some(seq), value: v, counter: false }
}
fn run1(core: &mut Core, s: Sample) -> Vec<Record> {
    let mut v = vec![];
    core.observe(&s, |r| v.push(*r));
    v
}

#[test]
fn clean_sample_passes_with_full_confidence() {
    let mut c = Core::new(Config::default());
    let r = run1(&mut c, smp(1, S, S, 0, 10.0));
    assert_eq!(r.len(), 1);
    let v = r[0].verdict;
    assert_eq!((v.confidence, v.action, v.flags, v.suppressed, v.rung), (255, ACTION_PASS, 0, 0, 0));
    assert_eq!(v.format_version, 1);
}

#[test]
fn verdict_is_16_bytes_and_round_trips() {
    let v = Verdict { confidence: 7, action: 2, flags: 0x0412, suppressed: 99, lag_ms: 1234, format_version: 1, rung: 3, threshold_version: 513 };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(&b[2..4], &[0x12, 0x04]);
    assert_eq!(Verdict::from_bytes(&b), v);
}

#[test]
fn out_of_order_by_seq_and_time() {
    let mut c = Core::new(Config::default());
    run1(&mut c, smp(1, 5 * S, 5 * S, 5, 1.0));
    let r = run1(&mut c, smp(1, 4 * S, 6 * S, 4, 1.0));
    assert_ne!(r[0].verdict.flags & flags::OUT_OF_ORDER, 0);
    let r = run1(&mut c, smp(1, 6 * S, 6 * S, 5, 1.0)); // duplicate seq
    assert_ne!(r[0].verdict.flags & flags::OUT_OF_ORDER, 0);
    let r = run1(&mut c, smp(1, 7 * S, 7 * S, 6, 1.0));
    assert_eq!(r[0].verdict.flags, 0);
}

#[test]
fn sequence_gap_is_missing() {
    let mut c = Core::new(Config::default());
    run1(&mut c, smp(1, S, S, 0, 1.0));
    let r = run1(&mut c, smp(1, 2 * S, 2 * S, 5, 1.0));
    assert_ne!(r[0].verdict.flags & flags::MISSING, 0);
}

#[test]
fn staleness_fires_from_tick_once() {
    let mut c = Core::new(Config::default());
    run1(&mut c, smp(1, S, S, 0, 1.0));
    let mut n = vec![];
    c.tick(3 * S, |r| n.push(*r));
    assert!(n.is_empty());
    c.tick(5 * S, |r| n.push(*r));
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].kind, Kind::Missing);
    assert_eq!(n[0].a, S + 3 * S);
    c.tick(6 * S, |r| n.push(*r));
    assert_eq!(n.len(), 1, "reported once per gap");
    let r = run1(&mut c, smp(1, 7 * S, 7 * S, 1, 1.0));
    assert_eq!(r.len(), 1);
    c.tick(11 * S, |r| n.push(*r));
    assert_eq!(n.len(), 2, "re-armed by a new sample");
}

#[test]
fn overflow_range_and_counter_reset() {
    let mut c = Core::new(Config::default());
    let r = run1(&mut c, smp(1, S, S, 0, 5e9));
    assert_ne!(r[0].verdict.flags & flags::OVERFLOWED, 0);
    let mut s = smp(2, S, S, 0, 100.0);
    s.counter = true;
    run1(&mut c, s);
    let mut s = smp(2, 2 * S, 2 * S, 1, 3.0);
    s.counter = true;
    let r = run1(&mut c, s);
    assert_ne!(r[0].verdict.flags & flags::OVERFLOWED, 0);
}

#[test]
fn corrupted_nan_and_step() {
    let mut c = Core::new(Config::default());
    let r = run1(&mut c, smp(1, S, S, 0, f64::NAN));
    assert_ne!(r[0].verdict.flags & flags::CORRUPTED, 0);
    run1(&mut c, smp(2, S, S, 0, 10.0));
    let r = run1(&mut c, smp(2, 2 * S, 2 * S, 1, 5e6));
    assert_ne!(r[0].verdict.flags & flags::CORRUPTED, 0);
}

#[test]
fn infrequent_and_delayed() {
    let mut c = Core::new(Config::default());
    run1(&mut c, smp(1, S, S, 0, 1.0));
    let r = run1(&mut c, smp(1, 10 * S, 10 * S, 1, 1.0));
    assert_ne!(r[0].verdict.flags & flags::TOO_INFREQUENT, 0);
    let r = run1(&mut c, smp(1, 11 * S, 15 * S, 2, 1.0));
    assert_ne!(r[0].verdict.flags & flags::DELAYED, 0);
    assert_eq!(r[0].verdict.lag_ms, 4000);
}

#[test]
fn confidence_is_saturating() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(flags::MISSING | flags::ZEROED), 0);
    assert_eq!(confidence(flags::OUT_OF_ORDER), 195);
}

#[test]
fn ladder_escalates_and_deescalates_one_rung_per_window() {
    let cfg = Config { budget: 2, ..Config::default() };
    let mut c = Core::new(cfg);
    let mut rungs = vec![];
    // window 0: 20 arrivals -> sample rung (>16*2=32? no: 20 -> summarise)
    for i in 0..20 {
        let t = i * 1000;
        c.observe(&smp(1, t, t, i as u64, 1.0), |r| rungs.push(r.verdict.rung));
    }
    assert!(rungs.contains(&1) && rungs.contains(&2));
    // one sample in each following window: rung falls one step at a time
    let mut seen = vec![];
    for w in 1..5i64 {
        c.observe(&smp(1, w * S, w * S, 100 + w as u64, 1.0), |r| {
            if r.kind == Kind::Sample {
                seen.push(r.verdict.rung)
            }
        });
    }
    // window 0 counted 20 (rung 2): the target stays 2 for window 1, then falls one rung per window
    // (window 1 is still on rung 2, so its sample is absorbed into a summary and emits no sample record)
    assert_eq!(seen, vec![1, 0, 0]);
}

#[test]
fn dedup_run_is_counted_and_flagged_summarised() {
    let cfg = Config { budget: 2, ..Config::default() };
    let mut c = Core::new(cfg);
    let mut recs = vec![];
    for i in 0..6 {
        c.observe(&smp(1, i * 1000, i * 1000, i as u64, 7.0), |r| recs.push(*r));
    }
    c.flush(|r| recs.push(*r));
    let total: u64 = recs.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 6);
    let run = recs.iter().find(|r| r.kind == Kind::Run).expect("run record");
    assert_ne!(run.verdict.flags & flags::SUMMARISED, 0);
    assert_eq!(run.value, 7.0);
}

#[test]
fn summary_keeps_exact_count_sum_min_max() {
    let cfg = Config { budget: 1, ..Config::default() };
    let mut c = Core::new(cfg);
    let mut recs = vec![];
    for i in 0..12i64 {
        c.observe(&smp(1, i * 1000, i * 1000, i as u64, i as f64), |r| recs.push(*r));
    }
    c.flush(|r| recs.push(*r));
    let s = recs.iter().find(|r| r.kind == Kind::Summary).expect("summary");
    assert_eq!(s.count, s.verdict.suppressed as u64 + 1);
    let expect: f64 = (12 - s.count as i64..12).map(|x| x as f64).sum();
    assert_eq!(s.sum, expect);
    assert_eq!(s.max, 11.0);
}

#[test]
fn sampling_reports_dropped_count_and_keeps_flags() {
    let cfg = Config { budget: 1, sample_keep: 4, ..Config::default() };
    let mut c = Core::new(cfg);
    let mut recs = vec![];
    for i in 0..40i64 {
        let v = if i == 30 { f64::NAN } else { 1.0 };
        c.observe(&smp(1, i * 1000, i * 1000, i as u64, v), |r| recs.push(*r));
    }
    c.flush(|r| recs.push(*r));
    assert_eq!(recs.iter().map(|r| 1 + r.verdict.suppressed as u64).sum::<u64>(), 40);
    assert!(recs.iter().any(|r| r.verdict.flags & flags::CORRUPTED != 0), "hazard on a dropped sample must survive");
}

#[test]
fn cardinality_cap_fails_open_unchecked() {
    let mut c = Core::new(Config { max_series: 2, ..Config::default() });
    run1(&mut c, smp(1, S, S, 0, 1.0));
    run1(&mut c, smp(2, S, S, 0, 1.0));
    let r = run1(&mut c, smp(3, S, S, 0, 1.0));
    assert_eq!(r.len(), 1, "sample still passes");
    assert_ne!(r[0].verdict.flags & flags::UNCHECKED, 0);
    assert_eq!(c.series_count(), 2);
    assert_eq!(c.counters.unchecked_series, 1);
}

#[test]
fn cold_flags_expire_to_unchecked() {
    let mut c = Core::new(Config { cold_enabled: true, ..Config::default() });
    assert!(c.set_cold(1, flags::ZEROED | flags::TOO_RAPID, 2 * S));
    let r = run1(&mut c, smp(1, S, S, 0, 1.0));
    assert_eq!(r[0].verdict.flags, flags::ZEROED, "only cold hazards are accepted");
    let r = run1(&mut c, smp(1, 3 * S, 3 * S, 1, 1.0));
    assert_eq!(r[0].verdict.flags, flags::UNCHECKED);
}

#[test]
fn reserved_bits_always_zero() {
    let mut c = Core::new(Config { budget: 1, cold_enabled: true, ..Config::default() });
    let mut all = 0u16;
    for i in 0..200i64 {
        let v = if i % 7 == 0 { f64::NAN } else { 1e10 };
        c.observe(&smp(1 + (i % 3) as u64, i * 100, i * 50, (i % 5) as u64, v), |r| all |= r.verdict.flags);
    }
    assert_eq!(all & flags::RESERVED_MASK, 0);
}
