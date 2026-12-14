use plausibility_core::*;

const S: i64 = 1_000_000_000;

fn cfg() -> SeriesConfig {
    SeriesConfig {
        expected_interval_ns: S,
        kind: SeriesKind::Gauge,
        min: 0.0,
        max: 1000.0,
        max_step: 500.0,
        lag_limit_ns: 2 * S,
        budget: 5,
        cold_flags: 0,
    }
}

fn filter_with(c: SeriesConfig) -> Filter {
    let t = Table { default: c, ..Table::default() };
    Filter::new(16, t)
}

fn s(id: u64, ev: i64, arr: i64, v: f64) -> Sample {
    Sample { series: id, event_ns: ev, arrival_ns: arr, seq: None, value: v }
}

fn run(f: &mut Filter, xs: &[Sample]) -> Vec<Record> {
    let mut out = vec![];
    for x in xs {
        f.observe(x, &mut |r| out.push(*r));
    }
    out
}

#[test]
fn clean_stream_passes_at_full_confidence() {
    let mut f = filter_with(cfg());
    let xs: Vec<_> = (0..10).map(|i| s(1, i * S, i * S + 10_000_000, 10.0 + i as f64)).collect();
    let out = run(&mut f, &xs);
    assert_eq!(out.len(), 10);
    for r in &out {
        assert_eq!(r.verdict.flags, 0);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.action, Action::Pass);
        assert_eq!(r.verdict.lag_ms, 10);
    }
}

#[test]
fn delayed() {
    let mut f = filter_with(cfg());
    let out = run(&mut f, &[s(1, 0, 3 * S, 1.0)]);
    assert_eq!(out[0].verdict.flags, DELAYED);
    assert_eq!(out[0].verdict.lag_ms, 3000);
    assert_eq!(out[0].verdict.confidence, 255 - 64);
    assert_eq!(out[0].verdict.action, Action::Annotate);
}

#[test]
fn out_of_order_by_event_time_and_seq() {
    let mut f = filter_with(cfg());
    let out = run(&mut f, &[s(1, 2 * S, 2 * S, 1.0), s(1, S, 2 * S + 1, 1.0)]);
    assert_eq!(out[1].verdict.flags & OUT_OF_ORDER, OUT_OF_ORDER);
    let mut f = filter_with(cfg());
    let mut a = s(1, 0, 0, 1.0);
    a.seq = Some(5);
    let mut b = s(1, S, S, 1.0);
    b.seq = Some(5);
    let out = run(&mut f, &[a, b]);
    assert_eq!(out[1].verdict.flags, OUT_OF_ORDER);
}

#[test]
fn infrequent() {
    let mut f = filter_with(cfg());
    let out = run(&mut f, &[s(1, 0, 0, 1.0), s(1, 2 * S, 2 * S, 1.0), s(1, 5 * S, 5 * S, 1.0)]);
    assert_eq!(out[1].verdict.flags, 0, "gap of exactly 2x is allowed");
    assert_eq!(out[2].verdict.flags, INFREQUENT);
}

#[test]
fn corrupted_bounds_nan_and_step() {
    let mut f = filter_with(cfg());
    let out = run(
        &mut f,
        &[
            s(1, 0, 0, 1.0),
            s(1, S, S, f64::NAN),
            s(1, 2 * S, 2 * S, 2000.0),
            s(1, 3 * S, 3 * S, 1.0),
            s(1, 4 * S, 4 * S, 600.0),
        ],
    );
    assert_eq!(out[1].verdict.flags, CORRUPTED);
    assert_eq!(out[2].verdict.flags, CORRUPTED);
    assert_eq!(out[3].verdict.flags, CORRUPTED, "step back down from 2000");
    assert_eq!(out[4].verdict.flags, CORRUPTED, "step of 599 > 500");
}

#[test]
fn overflow_counter_reset_and_inf() {
    let mut c = cfg();
    c.kind = SeriesKind::Counter;
    c.max = f64::INFINITY;
    c.max_step = f64::INFINITY;
    let mut f = filter_with(c);
    let out = run(
        &mut f,
        &[s(1, 0, 0, 100.0), s(1, S, S, 50.0), s(1, 2 * S, 2 * S, f64::INFINITY), s(1, 3 * S, 3 * S, -1.0)],
    );
    assert_eq!(out[1].verdict.flags, OVERFLOWED);
    assert_eq!(out[2].verdict.flags, OVERFLOWED);
    assert_eq!(out[3].verdict.flags & OVERFLOWED, OVERFLOWED);
}

#[test]
fn missing_reported_once_by_tick() {
    let mut f = filter_with(cfg());
    let mut out = run(&mut f, &[s(1, 0, 0, 1.0)]);
    f.tick(2 * S, &mut |r| out.push(*r));
    assert_eq!(out.len(), 1);
    f.tick(3 * S, &mut |r| out.push(*r));
    f.tick(4 * S, &mut |r| out.push(*r));
    assert_eq!(out.len(), 2);
    let m = out[1];
    assert_eq!(m.kind, RecordKind::Missing);
    assert_eq!(m.first_ns, 3 * S);
    assert_eq!(m.verdict.flags, MISSING);
    assert_eq!(m.verdict.confidence, 0);
    // resumes: infrequent, and missing can fire again later
    f.observe(&s(1, 10 * S, 10 * S, 1.0), &mut |r| out.push(*r));
    assert_eq!(out[2].verdict.flags, INFREQUENT);
    f.tick(13 * S, &mut |r| out.push(*r));
    assert_eq!(out[3].kind, RecordKind::Missing);
}

#[test]
fn too_rapid_and_ladder_rungs_preserve_counts() {
    let mut f = filter_with(cfg());
    // 100 samples in one window, budget 5: pass(5), dedup(to 20), summarise(to 80), sample(rest)
    let xs: Vec<_> = (0..100).map(|i| s(1, i * 1_000_000, i * 1_000_000, 7.0)).collect();
    let mut out = run(&mut f, &xs);
    f.flush(&mut |r| out.push(*r));
    let total: u64 = out.iter().map(|r| r.count as u64).sum();
    assert_eq!(total, 100);
    assert_eq!(out[..5].iter().filter(|r| r.verdict.rung == Rung::Pass).count(), 5);
    assert!(out.iter().any(|r| r.kind == RecordKind::Run && r.count == 15));
    assert!(out.iter().any(|r| r.kind == RecordKind::Summary && r.count == 60));
    let sampled: Vec<_> = out.iter().filter(|r| r.verdict.rung == Rung::Sample).collect();
    assert_eq!(sampled.len(), 5);
    for r in &out[5..] {
        assert_eq!(r.verdict.flags & (TOO_RAPID | SUMMARISED), TOO_RAPID | SUMMARISED);
        assert_eq!(r.verdict.suppressed, r.count - 1);
    }
    let sum: f64 = out.iter().map(|r| r.sum).sum();
    assert_eq!(sum, 700.0);
}

#[test]
fn ladder_de_escalates_one_rung_per_window() {
    let mut f = filter_with(cfg());
    let mut xs: Vec<_> = (0..100).map(|i| s(1, i * 1_000_000, i * 1_000_000, 7.0)).collect();
    xs.push(s(1, S, S, 7.0)); // window 1: rung 3 -> 2
    xs.push(s(1, 2 * S, 2 * S, 7.0)); // window 2: rung 1
    xs.push(s(1, 5 * S, 5 * S, 7.0)); // window 5: rung 0
    let mut out = run(&mut f, &xs);
    f.flush(&mut |r| out.push(*r));
    let last = out.last().unwrap();
    assert_eq!(last.verdict.rung, Rung::Pass);
    assert!(out.iter().any(|r| r.kind == RecordKind::Summary && r.first_ns == S));
    assert!(out.iter().any(|r| r.kind == RecordKind::Run && r.first_ns == 2 * S));
}

#[test]
fn dedup_splits_runs_on_value_change_and_ors_flags() {
    let mut c = cfg();
    c.budget = 1;
    let mut f = filter_with(c);
    let vals = [1.0, 1.0, 1.0, 2.0];
    let mut xs: Vec<_> = vals.iter().enumerate().map(|(i, v)| s(1, i as i64, i as i64, *v)).collect();
    xs[2].event_ns = -5; // out of order inside the run
    let mut out = run(&mut f, &xs);
    f.flush(&mut |r| out.push(*r));
    assert_eq!(out[0].kind, RecordKind::Sample);
    assert_eq!(out[1].kind, RecordKind::Run);
    assert_eq!(out[1].count, 2);
    assert_ne!(out[1].verdict.flags & OUT_OF_ORDER, 0, "summarisation must not hide a hazard");
    assert_eq!(out[2].count, 1);
    assert_eq!(out[2].last, 2.0);
}

#[test]
fn global_budget_sets_too_rapid() {
    let mut t = Table { default: cfg(), ..Table::default() };
    t.global_budget = 3;
    let mut f = Filter::new(16, t);
    let xs: Vec<_> = (0..4).map(|i| s(i, 0, 0, 1.0)).collect();
    let out = run(&mut f, &xs);
    assert_eq!(out[2].verdict.flags, 0);
    assert_eq!(out[3].verdict.flags, TOO_RAPID);
}

#[test]
fn cardinality_cap_fails_open() {
    let t = Table { default: cfg(), ..Table::default() };
    let mut f = Filter::new(2, t);
    let xs: Vec<_> = (0..4).map(|i| s(i, 0, 0, 1.0)).collect();
    let out = run(&mut f, &xs);
    assert_eq!(out.len(), 4);
    assert_eq!(out[3].verdict.flags, UNCHECKED);
    assert_eq!(f.stats().overflow_series, 2);
    assert_eq!(f.stats().active_series, 2);
}

#[test]
fn cold_flags_and_expiry() {
    let mut c = cfg();
    c.cold_flags = ZEROED | MISSING; // MISSING is not a cold bit and is ignored
    let t = Table { default: c, cold_enabled: true, cold_valid_until_ns: S, ..Table::default() };
    let mut f = Filter::new(4, t);
    let out = run(&mut f, &[s(1, 0, 0, 1.0), s(1, 2 * S, 2 * S, 1.0)]);
    assert_eq!(out[0].verdict.flags, ZEROED);
    assert_eq!(out[1].verdict.flags, UNCHECKED);
}

#[test]
fn table_swap_rereads_config() {
    let mut f = filter_with(cfg());
    let out = run(&mut f, &[s(1, 0, 0, 900.0)]);
    assert_eq!(out[0].verdict.flags, 0);
    let mut c = cfg();
    c.max = 100.0;
    f.set_table_owned(Table { version: 2, default: c, ..Table::default() });
    let out = run(&mut f, &[s(1, S, S, 900.0)]);
    assert_eq!(out[0].verdict.flags, CORRUPTED);
    assert_eq!(out[0].verdict.threshold_version, 2);
}

#[test]
fn verdict_roundtrip_and_reserved_bits() {
    let v = Verdict {
        confidence: 200,
        action: Action::Summarise,
        flags: DELAYED | SUMMARISED,
        suppressed: 123456,
        lag_ms: 99,
        format_version: FORMAT_VERSION,
        rung: Rung::Summarise,
        threshold_version: 7,
    };
    let b = v.to_bytes();
    assert_eq!(b.len(), 16);
    assert_eq!(b[0], 200);
    assert_eq!(&b[2..4], &(DELAYED | SUMMARISED).to_le_bytes());
    assert_eq!(Verdict::from_bytes(&b).unwrap(), v);
    let mut bad = b;
    bad[3] |= 0x10;
    assert!(Verdict::from_bytes(&bad).is_err());
}

#[test]
fn sketch_is_bounded_and_counts_finite_values() {
    let mut sk = Sketch::default();
    for i in 0..1000 {
        sk.add((i as f64) * 1.7 + 0.5);
    }
    sk.add(f64::NAN);
    assert!(sk.len as usize <= SKETCH_CAP);
    let n: u32 = sk.as_slice().iter().map(|b| b.1).sum();
    assert_eq!(n, 1000);
    let idx: Vec<i32> = sk.as_slice().iter().map(|b| b.0).collect();
    assert!(idx.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(sketch_index(-2.0), Some(-sketch_index(2.0).unwrap()));
}

#[test]
fn confidence_saturates() {
    assert_eq!(confidence(0), 255);
    assert_eq!(confidence(MISSING), 0);
    assert_eq!(confidence(CORRUPTED | OVERFLOWED), 0);
    assert_eq!(confidence(SUMMARISED), 255);
}

// ---- property tests (ADR 4 layer 3), with a small in-test PRNG ----

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_stream(seed: u64) -> (Vec<Sample>, Vec<i64>) {
    let mut r = Rng(seed);
    let mut xs = vec![];
    let mut ticks = vec![];
    let mut t = 0i64;
    for _ in 0..(200 + r.below(800)) {
        t += r.below(400_000_000) as i64;
        let ev = t - r.below(3 * S as u64) as i64;
        let v = match r.below(20) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => -5.0,
            3 => 1e300,
            4..=10 => 3.0,
            _ => r.below(2000) as f64,
        };
        let seq = if r.below(2) == 0 { Some(r.below(50)) } else { None };
        xs.push(Sample { series: r.below(6), event_ns: ev, arrival_ns: t, seq, value: v });
        if r.below(10) == 0 {
            ticks.push(xs.len() as i64);
        }
    }
    (xs, ticks)
}

#[test]
fn property_accounting_no_hidden_hazards_determinism() {
    for seed in 0..300u64 {
        let (xs, ticks) = random_stream(seed);
        let mut outputs = vec![];
        for _ in 0..2 {
            let mut c = cfg();
            c.budget = 1 + (seed % 7) as u32;
            if seed % 2 == 0 {
                c.kind = SeriesKind::Counter;
            }
            let t = Table { default: c, sample_keep: 1 + (seed % 5) as u32, ..Table::default() };
            let mut f = Filter::new(4, t);
            let mut out: Vec<Record> = vec![];
            let mut ti = 0;
            for (i, x) in xs.iter().enumerate() {
                // sample-level flags as a reference: run a single-sample-budget-free shadow
                f.observe(x, &mut |r| out.push(*r));
                if ti < ticks.len() && ticks[ti] == i as i64 + 1 {
                    f.tick(x.arrival_ns + S, &mut |r| out.push(*r));
                    ti += 1;
                }
            }
            f.flush(&mut |r| out.push(*r));
            // accounting: every sample is in exactly one non-missing record
            let n: u64 = out.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.count as u64).sum();
            assert_eq!(n, xs.len() as u64, "seed {seed}");
            for r in &out {
                assert_eq!(r.verdict.flags & RESERVED_MASK, 0);
                assert_eq!(r.verdict.confidence, confidence(r.verdict.flags));
                if r.kind != RecordKind::Missing {
                    assert_eq!(r.verdict.suppressed, r.count - 1);
                    assert!(r.first_ns <= r.last_ns);
                }
                if matches!(r.kind, RecordKind::Run | RecordKind::Summary) || r.verdict.rung == Rung::Sample && r.kind != RecordKind::Missing {
                    assert_ne!(r.verdict.flags & SUMMARISED, 0);
                }
            }
            outputs.push(out);
        }
        assert_eq!(format!("{:?}", outputs[0]), format!("{:?}", outputs[1]), "determinism seed {seed}");
    }
}

#[test]
fn property_no_hidden_hazards() {
    // The OR of hazard flags over the aggregated stream equals the OR over a
    // pass-only stream (huge budget), per series, when ladder-specific TOO_RAPID is ignored.
    for seed in 0..200u64 {
        let (xs, _) = random_stream(seed);
        let by = |budget: u32| {
            let mut c = cfg();
            c.budget = budget;
            let mut f = Filter::new(8, Table { default: c, ..Table::default() });
            let mut acc = [0u16; 6];
            for x in &xs {
                f.observe(x, &mut |r| acc[r.series as usize] |= r.verdict.flags & HAZARD_MASK & !TOO_RAPID);
            }
            f.flush(&mut |r| acc[r.series as usize] |= r.verdict.flags & HAZARD_MASK & !TOO_RAPID);
            acc
        };
        assert_eq!(by(1), by(u32::MAX), "seed {seed}");
    }
}
