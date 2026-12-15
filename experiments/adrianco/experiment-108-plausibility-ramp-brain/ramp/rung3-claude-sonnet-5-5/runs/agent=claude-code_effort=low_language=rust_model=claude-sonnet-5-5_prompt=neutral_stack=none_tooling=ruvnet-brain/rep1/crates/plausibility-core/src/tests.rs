use super::*;

const S: i64 = 1_000_000_000;

fn core(budget: u64) -> Core {
    let mut c = Config::default();
    c.budget = budget;
    c.max_series = 8;
    c.default_series.expected_interval_ns = S;
    c.default_series.lag_limit_ns = 2 * S;
    Core::new(c)
}

fn smp(series: u64, t: i64, a: i64, seq: Option<i64>, v: f64) -> Sample {
    Sample { series, t, a, seq, v }
}

fn run(c: &mut Core, ss: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in ss {
        c.observe(s, &mut |r| out.push(*r));
    }
    c.flush(&mut |r| out.push(*r));
    out
}

#[test]
fn verdict_is_16_bytes_and_roundtrips() {
    let v = Verdict {
        confidence: 7, action: 3, flags: 0x0a05, suppressed: 123456, lag_ms: 99,
        format_version: 1, rung: 2, threshold_version: 513,
    };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(b[2], 0x05);
    assert_eq!(Verdict::from_bytes(&b), v);
}

#[test]
fn clean_stream_passes_with_full_confidence() {
    let mut c = core(100);
    let ss: Vec<_> = (0..10).map(|i| smp(1, i * S, i * S + 1_000_000, Some(i), i as f64)).collect();
    let out = run(&mut c, &ss);
    assert_eq!(out.len(), 10);
    for r in out {
        assert_eq!(r.verdict.flags, 0);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.action, A_PASS);
    }
}

#[test]
fn nan_and_bounds() {
    let mut c = core(100);
    let out = run(&mut c, &[smp(1, 0, 0, None, f64::NAN), smp(1, S, S, None, 1e30)]);
    assert_eq!(out[0].verdict.flags & F_CORRUPTED, F_CORRUPTED);
    assert_eq!(out[1].verdict.flags & F_OVERFLOWED, F_OVERFLOWED);
}

#[test]
fn counter_reset_and_step() {
    let mut cfg = Config::default();
    cfg.default_series.monotonic = true;
    cfg.default_series.max_step = 10.0;
    let mut c = Core::new(cfg);
    let out = run(&mut c, &[
        smp(1, 0, 0, None, 100.0), smp(1, S, S, None, 105.0),
        smp(1, 2 * S, 2 * S, None, 3.0), smp(1, 3 * S, 3 * S, None, 500.0),
    ]);
    assert_eq!(out[1].verdict.flags, 0);
    assert!(out[2].verdict.flags & F_OVERFLOWED != 0);
    assert!(out[3].verdict.flags & F_CORRUPTED != 0);
}

#[test]
fn out_of_order_by_time_and_seq() {
    let mut c = core(100);
    let out = run(&mut c, &[
        smp(1, 2 * S, 2 * S, Some(2), 1.0), smp(1, S, 3 * S, Some(1), 1.0),
        smp(1, 4 * S, 4 * S, Some(2), 1.0),
    ]);
    assert!(out[1].verdict.flags & F_OUT_OF_ORDER != 0);
    assert!(out[2].verdict.flags & F_OUT_OF_ORDER != 0);
    assert_eq!(out[1].verdict.lag_ms, 2000);
}

#[test]
fn infrequent_and_delayed() {
    let mut c = core(100);
    let out = run(&mut c, &[smp(1, 0, 0, None, 1.0), smp(1, 5 * S, 8 * S, None, 1.0)]);
    assert!(out[1].verdict.flags & F_INFREQUENT != 0);
    assert!(out[1].verdict.flags & F_DELAYED != 0);
    assert_eq!(out[1].verdict.confidence, 255 - 60 - 80);
}

#[test]
fn missing_fires_once_on_tick() {
    let mut c = core(100);
    let mut out = Vec::new();
    c.observe(&smp(1, 0, 0, None, 1.0), &mut |r| out.push(*r));
    c.tick(2 * S, &mut |r| out.push(*r));
    assert_eq!(out.len(), 1);
    c.tick(4 * S, &mut |r| out.push(*r));
    c.tick(5 * S, &mut |r| out.push(*r));
    assert_eq!(out.len(), 2);
    assert_eq!(out[1].kind, Kind::Missing);
    assert_eq!(out[1].t0, 3 * S);
    assert_eq!(out[1].verdict.confidence, 0);
}

#[test]
fn ladder_escalates_and_deescalates_one_rung_per_window() {
    let mut c = core(10);
    let mut out = Vec::new();
    // 200 samples in window 0 -> rung 3 (> 16*10 = 160).
    for i in 0..200 {
        c.observe(&smp(1, i, i, None, i as f64), &mut |r| out.push(*r));
    }
    assert_eq!(c.series[0].rung, 3);
    // Next windows with one sample each: 3 -> 2 -> 1 -> 0
    for (k, expect) in [(1, 2u8), (2, 1), (3, 0)] {
        c.observe(&smp(1, k * S, k * S, None, 0.5), &mut |r| out.push(*r));
        assert_eq!(c.series[0].rung, expect);
    }
}

#[test]
fn accounting_and_no_hidden_hazards() {
    // Pseudo-random stream across rungs: every sample is accounted for and
    // the union of hazard flags is never lost by the ladder.
    let mut x: u64 = 0x1234_5678_9abc_def1;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for trial in 0..50 {
        let mut ss = Vec::new();
        let mut a = 0i64;
        for i in 0..2000 {
            a += (rnd() % 20_000_000) as i64;
            let t = a - (rnd() % 3_000_000_000) as i64 + if rnd() % 7 == 0 { 0 } else { 0 };
            let v = match rnd() % 10 {
                0 => f64::NAN,
                1 => 1e30,
                2 => -1.0,
                _ => (rnd() % 3) as f64,
            };
            ss.push(smp(rnd() % 3, t, a, if rnd() % 2 == 0 { Some(i) } else { None }, v));
        }
        let mk = |budget| {
            let mut cfg = Config::default();
            cfg.budget = budget;
            cfg.default_series.expected_interval_ns = S / 100;
            cfg.default_series.lag_limit_ns = S;
            cfg.default_series.min = -0.5;
            cfg.sample_keep = 3;
            Core::new(cfg)
        };
        let laddered = run(&mut mk(5 + trial), &ss);
        let free = run(&mut mk(u64::MAX / 32), &ss);
        let total: u64 = laddered.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
        assert_eq!(total, ss.len() as u64);
        for series in 0..3u64 {
            let or = |rs: &[Record]| {
                rs.iter()
                    .filter(|r| r.series == series)
                    .fold(0u16, |a, r| a | r.verdict.flags)
                    & HAZARD_MASK & !F_TOO_RAPID
            };
            assert_eq!(or(&laddered), or(&free), "trial {trial} series {series}");
        }
    }
}

#[test]
fn cap_fails_open_with_unchecked() {
    let mut cfg = Config::default();
    cfg.max_series = 2;
    let mut c = Core::new(cfg);
    let out = run(&mut c, &[smp(1, 0, 0, None, 1.0), smp(2, 0, 0, None, 1.0), smp(3, 0, 0, None, 1.0)]);
    assert_eq!(out.len(), 3);
    assert_eq!(out[2].verdict.flags, F_UNCHECKED);
    assert_eq!(c.unchecked_overflow, 1);
    assert_eq!(c.series_count(), 2);
}

#[test]
fn cold_expiry_marks_unchecked() {
    let mut cfg = Config::default();
    cfg.cold_required = true;
    let mut c = Core::new(cfg);
    c.set_cold_valid_until(S);
    let out = run(&mut c, &[smp(1, 0, 0, None, 1.0), smp(1, 2 * S, 2 * S, None, 1.0)]);
    assert_eq!(out[0].verdict.flags, 0);
    assert_eq!(out[1].verdict.flags, F_UNCHECKED);
}

#[test]
fn dedup_run_and_summary_are_exact() {
    let mut c = core(10);
    let mut ss = Vec::new();
    for i in 0..30 {
        ss.push(smp(1, i, i, None, 7.0)); // rung 1 from sample 11 (<=40)
    }
    let out = run(&mut c, &ss);
    let run_rec = out.iter().find(|r| r.kind == Kind::Run).unwrap();
    assert_eq!(run_rec.verdict.suppressed, 19); // samples 11..30 = 20 absorbed
    assert!(run_rec.verdict.flags & F_SUMMARISED != 0);
    let mut c = core(1);
    let ss: Vec<_> = (0..10).map(|i| smp(2, i, i, None, i as f64)).collect(); // rung 2 at 5..16
    let out = run(&mut c, &ss);
    let sum = out.iter().find(|r| r.kind == Kind::Summary).unwrap();
    assert_eq!((sum.min, sum.max, sum.sum), (4.0, 9.0, 39.0));
    assert_eq!(sum.verdict.suppressed, 5);
}

#[test]
fn table_swap_stamps_version_and_expires_cold() {
    let h = TableHandle::new();
    let mut c = Core::new(Config { cold_required: true, ..Config::default() });
    h.publish(ThresholdTable { version: 7, cold_valid_until_ns: 10_000_000_000, ..Default::default() });
    assert!(c.poll_table(&h));
    assert!(!c.poll_table(&h));
    let mut out = vec![];
    let mk = |t: i64| Sample { series: 1, t, a: t, seq: None, v: 1.0 };
    c.observe(&mk(1_000), &mut |r| out.push(*r));
    c.observe(&mk(20_000_000_000), &mut |r| out.push(*r));
    assert_eq!(out[0].verdict.threshold_version, 7);
    assert_eq!(out[0].verdict.flags & F_UNCHECKED, 0);
    assert_ne!(out[1].verdict.flags & F_UNCHECKED, 0);
}
