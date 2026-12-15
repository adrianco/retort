use super::*;

const S: i64 = 1_000_000_000;

fn run(f: &mut Filter, samples: &[Sample]) -> Vec<Output> {
    let mut out = Vec::new();
    for s in samples { f.observe(s, &mut |o| out.push(*o)); }
    out
}

fn smp(series: u64, t: i64, v: f64) -> Sample { Sample { series, event_ns: t, arrival_ns: t + 10_000_000, seq: 0, value: v } }

#[test]
fn verdict_roundtrip_and_layout() {
    let v = Verdict { confidence: 7, action: Action::Summarise, flags: 0x0801, suppressed: 0x01020304, lag_ms: 0x0A0B0C0D, format_version: 1, rung: Rung::Summarise, threshold_version: 0x1234 };
    let b = v.to_bytes();
    assert_eq!(b, [7, 3, 0x01, 0x08, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A, 1, 2, 0x34, 0x12]);
    assert_eq!(Verdict::from_bytes(&b), Some(v));
    let mut bad = b; bad[3] = 0x10; // reserved bit 12
    assert_eq!(Verdict::from_bytes(&bad), None);
    assert_eq!(std::mem::size_of::<[u8; 16]>(), 16);
}

#[test]
fn confidence_table() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(flags::MISSING), 0);
    assert_eq!(confidence(flags::DELAYED), 195);
    assert_eq!(confidence(flags::DELAYED | flags::OUT_OF_ORDER), 115);
    assert_eq!(confidence(flags::SUMMARISED), 255);
    assert_eq!(confidence(flags::ALL), 0);
}

#[test]
fn ladder_targets() {
    assert_eq!(ladder_target(10, 10), Rung::Pass);
    assert_eq!(ladder_target(11, 10), Rung::Dedup);
    assert_eq!(ladder_target(40, 10), Rung::Dedup);
    assert_eq!(ladder_target(41, 10), Rung::Summarise);
    assert_eq!(ladder_target(160, 10), Rung::Summarise);
    assert_eq!(ladder_target(161, 10), Rung::Sample);
    assert_eq!(ladder_target(u32::MAX, u32::MAX), Rung::Pass);
}

#[test]
fn clean_stream_passes() {
    let mut f = Filter::new(Params::default());
    let out = run(&mut f, &(0..10).map(|i| smp(1, i * S, 1.0)).collect::<Vec<_>>());
    assert_eq!(out.len(), 10);
    assert!(out.iter().all(|o| o.verdict.flags == 0 && o.verdict.action == Action::Pass && o.verdict.confidence == 255 && o.verdict.lag_ms == 10));
}

#[test]
fn delayed_out_of_order_infrequent() {
    let mut f = Filter::new(Params::default());
    let mut s = vec![smp(1, 0, 1.0), smp(1, S, 1.0)];
    s.push(Sample { arrival_ns: 2 * S + 3 * S, ..smp(1, 2 * S, 1.0) }); // delayed 3s
    s.push(smp(1, S / 2, 1.0)); // out of order
    s.push(smp(1, 6 * S, 1.0)); // gap 4s > 2s
    let out = run(&mut f, &s);
    assert_eq!(out[2].verdict.flags, flags::DELAYED);
    assert_eq!(out[2].verdict.lag_ms, 3000);
    assert_eq!(out[3].verdict.flags, flags::OUT_OF_ORDER);
    assert_eq!(out[4].verdict.flags, flags::INFREQUENT);
    assert_eq!(out[4].verdict.action, Action::Annotate);
}

#[test]
fn sequence_numbers() {
    let mut f = Filter::new(Params::default());
    let s = [Sample { seq: 5, ..smp(1, 0, 1.0) }, Sample { seq: 5, ..smp(1, S, 1.0) }, Sample { seq: 6, ..smp(1, 2 * S, 1.0) }];
    let out = run(&mut f, &s);
    assert_eq!(out[1].verdict.flags, flags::OUT_OF_ORDER);
    assert_eq!(out[2].verdict.flags, 0);
}

#[test]
fn value_checks() {
    let mut f = Filter::new(Params::default());
    f.configure(1, SeriesConfig { min: 0.0, max: 100.0, max_step: 10.0, counter: false, ..Default::default() });
    f.configure(2, SeriesConfig { counter: true, ..Default::default() });
    let s = [smp(1, 0, 50.0), smp(1, S, f64::NAN), smp(1, 2 * S, 200.0), smp(1, 3 * S, 75.0), smp(1, 4 * S, f64::INFINITY),
             smp(2, 0, 100.0), smp(2, S, 150.0), smp(2, 2 * S, 3.0)];
    let out = run(&mut f, &s);
    let fl: Vec<u16> = out.iter().map(|o| o.verdict.flags).collect();
    assert_eq!(fl, vec![0, flags::CORRUPTED, flags::CORRUPTED, flags::CORRUPTED, flags::OVERFLOW, 0, 0, flags::OVERFLOW]);
}

#[test]
fn missing_via_tick() {
    let mut f = Filter::new(Params::default());
    run(&mut f, &[smp(1, 0, 1.0)]);
    let mut out = Vec::new();
    f.tick(3 * S, &mut |o| out.push(*o));
    assert!(out.is_empty());
    f.tick(4 * S, &mut |o| out.push(*o));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].kind, Kind::Missing);
    assert_eq!(out[0].time_ns, 3 * S + 10_000_000);
    assert_eq!(out[0].verdict.confidence, 0);
    f.tick(5 * S, &mut |o| out.push(*o));
    assert_eq!(out.len(), 1, "reported once");
}

#[test]
fn ladder_escalates_and_accounts() {
    let mut f = Filter::new(Params::default());
    // 200 samples within one window, budget 10.
    let mut samples: Vec<Sample> = (0..200).map(|i| smp(1, i * 4_000_000, (i % 3) as f64)).collect();
    // Then quiet windows.
    for k in 1..6 { samples.push(smp(1, k * S + 500_000_000, 1.0)); }
    let mut out = run(&mut f, &samples);
    f.flush(10 * S, &mut |o| out.push(*o));
    let total: u64 = out.iter().filter(|o| o.kind != Kind::Missing).map(|o| 1 + o.verdict.suppressed as u64).sum();
    assert_eq!(total, samples.len() as u64);
    for r in [Rung::Pass, Rung::Dedup, Rung::Summarise, Rung::Sample] {
        assert!(out.iter().any(|o| o.verdict.rung == r), "rung {:?} reached", r);
    }
    assert!(out.iter().filter(|o| o.verdict.suppressed > 0).all(|o| o.verdict.flags & flags::SUMMARISED != 0));
    // Too-rapid never hidden: every aggregate from the burst carries it.
    assert!(out.iter().filter(|o| o.kind == Kind::Summary && o.last_ns < S).all(|o| o.verdict.flags & flags::TOO_RAPID != 0));
    // De-escalation is one rung per window.
    let tail: Vec<Rung> = out.iter().filter(|o| o.first_ns >= S).map(|o| o.verdict.rung).collect();
    assert_eq!(tail[0], Rung::Summarise);
}

#[test]
fn dedup_collapses_runs() {
    let mut p = Params::default();
    p.default_config.budget = 2;
    let mut f = Filter::new(p);
    let samples: Vec<Sample> = (0..8).map(|i| smp(1, i * 1_000_000, if i < 6 { 5.0 } else { 6.0 })).collect();
    let mut out = run(&mut f, &samples);
    f.flush(0, &mut |o| out.push(*o));
    let runs: Vec<&Output> = out.iter().filter(|o| o.kind == Kind::Run).collect();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].count, 4);
    assert_eq!(runs[0].sum, 20.0);
    assert_eq!(runs[1].count, 2);
}

#[test]
fn cardinality_cap_fails_open() {
    let mut p = Params::default();
    p.max_series = 2;
    let mut f = Filter::new(p);
    let out = run(&mut f, &[smp(1, 0, 1.0), smp(2, 0, 1.0), smp(3, 0, 1.0)]);
    assert_eq!(out.len(), 3);
    assert_eq!(out[2].verdict.flags, flags::UNCHECKED);
    assert_eq!(f.overflow_series(), 1);
    assert_eq!(f.series_count(), 2);
}

#[test]
fn cold_flags_and_expiry() {
    let mut p = Params::default();
    p.cold_enabled = true;
    let mut f = Filter::new(p);
    let out = run(&mut f, &[smp(1, 0, 1.0)]);
    assert_eq!(out[0].verdict.flags, flags::UNCHECKED);
    f.set_cold(1, flags::ZEROED | flags::DELAYED, 2 * S, 7);
    let out = run(&mut f, &[smp(1, S, 1.0), smp(1, 2 * S, 1.0)]);
    assert_eq!(out[0].verdict.flags, flags::ZEROED);
    assert_eq!(out[0].verdict.threshold_version, 7);
    assert_eq!(out[1].verdict.flags, flags::UNCHECKED);
}

#[test]
fn global_budget() {
    let mut p = Params::default();
    p.global_budget = 3;
    let mut f = Filter::new(p);
    let out = run(&mut f, &(0..5).map(|i| smp(i, 0, 1.0)).collect::<Vec<_>>());
    assert_eq!(out[2].verdict.flags, 0);
    assert_eq!(out[3].verdict.flags, flags::TOO_RAPID);
}

#[test]
fn sketch_accuracy_and_merge() {
    use sketch::*;
    for &v in &[1.0, 3.7, 1e-9, 12345.678, 1e200] {
        let lo = lower(bucket(v).unwrap());
        assert!(lo <= v && v / lo < 1.0 + 1.0 / 16.0 + 1e-12);
    }
    let base = bucket(1.0).unwrap();
    let mut a = Sketch::new(base); let mut b = Sketch::new(base);
    for i in 1..=50 { a.add(i as f64); b.add((i + 50) as f64); }
    a.merge(&b);
    assert_eq!(a.total(), 100);
    let med = a.quantile(0.5).unwrap();
    assert!((46.0..=51.0).contains(&med), "{med}");
}

/// Property: accounting holds and confidence matches flags on random streams.
#[test]
fn prop_accounting_random() {
    let mut x: u64 = 42;
    let mut rnd = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    for _ in 0..200 {
        let mut p = Params::default();
        p.max_series = 1 + (rnd() % 4) as u32;
        p.default_config.budget = 1 + (rnd() % 5) as u32;
        p.cold_enabled = rnd() % 2 == 0;
        let mut f = Filter::new(p);
        let mut out = Vec::new();
        let mut n = 0u64;
        let mut t = 0i64;
        for _ in 0..300 {
            t += (rnd() % 400_000_000) as i64 - 50_000_000;
            match rnd() % 10 {
                0 => f.tick(t, &mut |o| out.push(*o)),
                1 => { f.set_cold(rnd() % 6, (rnd() & 0xFFFF) as u16, t + (rnd() % 3_000_000_000) as i64, 1); }
                _ => {
                    n += 1;
                    let v = match rnd() % 8 { 0 => f64::NAN, 1 => f64::INFINITY, 2 => 0.0, _ => (rnd() % 5) as f64 };
                    let s = Sample { series: rnd() % 6, event_ns: t - (rnd() % 3_000_000_000) as i64, arrival_ns: t, seq: rnd() % 4, value: v };
                    f.observe(&s, &mut |o| out.push(*o));
                }
            }
        }
        f.flush(t, &mut |o| out.push(*o));
        let total: u64 = out.iter().filter(|o| o.kind != Kind::Missing).map(|o| 1 + o.verdict.suppressed as u64).sum();
        assert_eq!(total, n);
        for o in &out {
            assert_eq!(o.verdict.confidence, confidence(o.verdict.flags));
            assert_eq!(o.verdict.flags & !flags::ALL, 0);
            if o.verdict.suppressed > 0 { assert!(o.verdict.flags & flags::SUMMARISED != 0); }
        }
    }
}
