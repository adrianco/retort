use plausibility_core::*;

const S: i64 = 1_000_000_000;
const MS: i64 = 1_000_000;

fn gauge() -> SeriesConfig {
    SeriesConfig {
        kind: Kind::Gauge,
        expected_interval_ns: S,
        min: 0.0,
        max: 1000.0,
        max_step: 100.0,
        max_lag_ns: 2 * S,
        max_skew_ns: S,
        budget: 0,
    }
}

fn counter() -> SeriesConfig {
    SeriesConfig { kind: Kind::Counter, max: f64::INFINITY, max_step: f64::INFINITY, ..gauge() }
}

struct H {
    f: Filter,
    out: Vec<Record>,
}

impl H {
    fn new(cfg: SeriesConfig) -> H {
        let mut f = Filter::new(ThresholdTable::default(), 16);
        f.register(1, cfg);
        H { f, out: vec![] }
    }
    fn obs(&mut self, event: i64, arrival: i64, seq: Option<u64>, value: f64) -> u16 {
        let n = self.out.len();
        let out = &mut self.out;
        self.f.observe(
            &Sample { series: 1, event_ns: event, arrival_ns: arrival, seq, value },
            &mut |r: &Record| out.push(*r),
        );
        self.out[n..].iter().fold(0, |a, r| a | r.verdict.flags)
    }
    fn tick(&mut self, now: i64) -> Vec<Record> {
        let n = self.out.len();
        let out = &mut self.out;
        self.f.tick(now, &mut |r: &Record| out.push(*r));
        self.out[n..].to_vec()
    }
    fn flush(&mut self) {
        let out = &mut self.out;
        self.f.flush(&mut |r: &Record| out.push(*r));
    }
    /// Feed a regular clean stream for `n` seconds starting at t0.
    fn clean(&mut self, t0: i64, n: i64, v: f64) {
        for k in 0..n {
            let t = t0 + k * S;
            assert_eq!(self.obs(t, t + 20 * MS, None, v), 0, "clean sample at {t} flagged");
        }
    }
}

#[test]
fn clean_stream_passes_with_full_confidence() {
    let mut h = H::new(gauge());
    h.clean(0, 30, 5.0);
    for r in &h.out {
        assert_eq!(r.kind, RecordKind::Sample);
        assert_eq!(r.verdict.confidence, 255);
        assert_eq!(r.verdict.action, Action::Pass);
        assert_eq!(r.verdict.lag_ms, 20);
        assert_eq!(r.verdict.rung, Rung::Pass);
    }
}

#[test]
fn h1_missing_fires_from_tick_without_a_sample() {
    let mut h = H::new(gauge());
    h.clean(0, 5, 1.0);
    // last arrival 4.02s; deadline 7.02s
    assert!(h.tick(7 * S).is_empty());
    let m = h.tick(7 * S + 100 * MS);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].kind, RecordKind::Missing);
    assert_eq!(m[0].t_first_ns, 4 * S + 20 * MS + 3 * S);
    assert_eq!(m[0].verdict.flags, flags::MISSING);
    assert_eq!(m[0].verdict.confidence, 0);
    // fires once per gap
    assert!(h.tick(20 * S).is_empty());
    // resumed sample after a long gap is INFREQUENT
    assert_ne!(h.obs(21 * S, 21 * S, None, 1.0) & flags::INFREQUENT, 0);
}

#[test]
fn h1_missing_far_future_and_ordering() {
    let mut f = Filter::new(ThresholdTable::default(), 8);
    for id in [9u64, 3, 5] {
        f.register(id, gauge());
        f.observe(&Sample { series: id, event_ns: 0, arrival_ns: 0, seq: None, value: 1.0 }, &mut |_: &Record| {});
    }
    let mut out = vec![];
    // jump more than a full wheel rotation
    f.tick(500 * S, &mut |r: &Record| out.push(*r));
    let ids: Vec<u64> = out.iter().map(|r| r.series).collect();
    assert_eq!(ids, vec![3, 5, 9]);
}

#[test]
fn h3_counter_decrease_negative_and_inf_are_overflow() {
    let mut h = H::new(counter());
    h.clean(0, 3, 100.0);
    assert_eq!(h.obs(3 * S, 3 * S, None, 150.0), 0);
    assert_ne!(h.obs(4 * S, 4 * S, None, 3.0) & flags::OVERFLOW, 0);
    assert_eq!(h.obs(5 * S, 5 * S, None, 4.0), 0, "after a wrap the counter resumes");
    assert_ne!(h.obs(6 * S, 6 * S, None, f64::INFINITY) & flags::OVERFLOW, 0);
    assert_ne!(h.obs(7 * S, 7 * S, None, -1.0) & flags::OVERFLOW, 0);
}

#[test]
fn h4_bounds_nan_step_and_skew_are_corrupted() {
    let mut h = H::new(gauge());
    h.clean(0, 3, 50.0);
    assert_ne!(h.obs(3 * S, 3 * S, None, f64::NAN) & flags::CORRUPTED, 0);
    assert_ne!(h.obs(4 * S, 4 * S, None, 5000.0) & flags::CORRUPTED, 0);
    assert_ne!(h.obs(5 * S, 5 * S, None, -1.0) & flags::CORRUPTED, 0);
    assert_eq!(h.obs(6 * S, 6 * S, None, 60.0), 0, "compared against last good value");
    assert_ne!(h.obs(7 * S, 7 * S, None, 500.0) & flags::CORRUPTED, 0, "step > max_step");
    assert_ne!(h.obs(10 * S, 8 * S, None, 500.0) & flags::CORRUPTED, 0, "event from the future");
}

#[test]
fn h5_out_of_order_by_seq_and_event_time() {
    let mut h = H::new(gauge());
    assert_eq!(h.obs(0, 0, Some(1), 1.0), 0);
    assert_eq!(h.obs(S, S, Some(2), 1.0), 0);
    assert_ne!(h.obs(2 * S, 2 * S, Some(2), 1.0) & flags::OUT_OF_ORDER, 0, "duplicate seq");
    assert_ne!(h.obs(S / 2, 2 * S, Some(9), 1.0) & flags::OUT_OF_ORDER, 0, "event behind");
    assert_eq!(h.obs(3 * S, 3 * S, Some(10), 1.0), 0);
}

#[test]
fn h6_burst_climbs_every_rung_and_counts_survive() {
    let mut h = H::new(gauge());
    h.clean(0, 3, 5.0);
    // budget = max(4, 2*1s/1s) = 4; 200 samples in one window -> all rungs
    let t0 = 10 * S;
    let mut flagged = 0;
    for k in 0..200i64 {
        let t = t0 + k * 4 * MS;
        let v = if k % 3 == 0 { 7.0 } else { 5.0 + (k % 7) as f64 };
        flagged |= h.obs(t, t, None, v);
    }
    assert_ne!(flagged & flags::TOO_RAPID, 0);
    assert_eq!(h.f.rung_of(1), Some(Rung::Sample));
    h.flush();
    let rungs: std::collections::BTreeSet<u8> = h.out.iter().map(|r| r.verdict.rung as u8).collect();
    assert_eq!(rungs.len(), 4, "every rung used: {rungs:?}");
    // accounting: every sample is represented exactly once
    let total: u64 = h.out.iter().map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(total, 203);
    // summarised records say so
    for r in &h.out {
        assert_eq!(r.verdict.suppressed > 0, r.verdict.flags & flags::SUMMARISED != 0);
    }
    // de-escalation is at most one rung per window
    let mut last = 3u8;
    for k in 0..4i64 {
        let t = t0 + (k + 1) * S;
        h.obs(t, t, None, 5.0);
        let r = h.f.rung_of(1).unwrap() as u8;
        assert!(r + 1 >= last && r <= last);
        last = r;
    }
    assert_eq!(last, 0);
}

#[test]
fn h6_dedup_collapses_identical_values() {
    let mut cfg = gauge();
    cfg.budget = 2;
    let mut h = H::new(cfg);
    for k in 0..8i64 {
        h.obs(k * 100 * MS, k * 100 * MS, None, 3.0);
    }
    h.flush();
    let runs: Vec<_> = h.out.iter().filter(|r| r.kind == RecordKind::Run).collect();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].count, 6);
    assert_eq!(runs[0].verdict.suppressed, 5);
    assert_eq!(runs[0].sum, 18.0);
    assert_ne!(runs[0].verdict.flags & flags::TOO_RAPID, 0);
}

#[test]
fn global_budget_sets_too_rapid() {
    let t = ThresholdTable { global_budget: 3, ..ThresholdTable::default() };
    let mut f = Filter::new(t, 16);
    let mut fl = vec![];
    for id in 0..5u64 {
        f.observe(&Sample { series: id, event_ns: 0, arrival_ns: 0, seq: None, value: 1.0 }, &mut |r: &Record| {
            fl.push(r.verdict.flags)
        });
    }
    assert_eq!(fl.iter().filter(|&&x| x & flags::TOO_RAPID != 0).count(), 2);
}

#[test]
fn h7_infrequent_and_h8_delayed() {
    let mut h = H::new(gauge());
    h.clean(0, 3, 5.0);
    assert_ne!(h.obs(5 * S, 5 * S, None, 5.0) & flags::INFREQUENT, 0);
    let f = h.obs(6 * S, 9 * S, None, 5.0);
    assert_ne!(f & flags::DELAYED, 0);
    let last = h.out.last().unwrap();
    assert_eq!(last.verdict.lag_ms, 3000);
    assert_eq!(last.verdict.confidence, 255 - 64);
}

#[test]
fn cap_fails_open_with_unchecked() {
    let mut f = Filter::new(ThresholdTable::default(), 2);
    let mut out = vec![];
    for id in 0..4u64 {
        f.observe(&Sample { series: id, event_ns: 0, arrival_ns: 0, seq: None, value: 1.0 }, &mut |r: &Record| {
            out.push(*r)
        });
    }
    assert_eq!(out.len(), 4);
    assert_eq!(out[2].verdict.flags, flags::UNCHECKED);
    assert_eq!(out[3].verdict.flags, flags::UNCHECKED);
    assert_eq!(f.stats().over_cap_samples, 2);
    assert_eq!(f.stats().series, 2);
}

#[test]
fn cold_required_and_expired_sets_unchecked() {
    let t = ThresholdTable { cold_mode: ColdMode::Required, cold_valid_until_ns: 5 * S, ..ThresholdTable::default() };
    let mut f = Filter::new(t, 4);
    let mut fl = vec![];
    for k in 0..10 {
        f.observe(&Sample { series: 1, event_ns: k * S, arrival_ns: k * S, seq: None, value: 1.0 }, &mut |r: &Record| {
            fl.push(r.verdict.flags)
        });
    }
    assert_eq!(fl[..6].iter().filter(|&&x| x != 0).count(), 0);
    assert!(fl[6..].iter().all(|&x| x == flags::UNCHECKED));
}

#[test]
fn verdict_bytes_from_records_decode() {
    let mut h = H::new(gauge());
    h.clean(0, 3, 1.0);
    h.obs(3 * S, 3 * S, None, f64::NAN);
    for r in &h.out {
        let b = r.verdict.to_bytes();
        assert_eq!(Verdict::from_bytes(&b).unwrap(), r.verdict);
        assert_eq!(b[2..4], r.verdict.flags.to_le_bytes());
    }
}

#[test]
fn series_id_is_fnv1a() {
    assert_eq!(series_id(""), 0xcbf29ce484222325);
    assert_eq!(series_id("a"), 0xaf63dc4c8601ec8c);
}

// ---- property test: random streams keep the accounting and flag invariants ------------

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

#[test]
fn property_accounting_and_soundness_on_random_streams() {
    for seed in 0..300u64 {
        let mut rng = Rng(seed);
        let max_series = 1 + rng.below(6) as usize;
        let tbl = ThresholdTable {
            global_budget: 5 + rng.below(50) as u32,
            sample_keep: 1 + rng.below(5) as u32,
            ..ThresholdTable::default()
        };
        let mut f = Filter::new(tbl, max_series);
        for id in 0..4u64 {
            let mut c = if id % 2 == 0 { gauge() } else { counter() };
            c.budget = rng.below(4) as u32;
            f.register(id, c);
        }
        let mut out: Vec<Record> = vec![];
        let mut now = 0i64;
        let mut samples = 0u64;
        let n = 50 + rng.below(800);
        for _ in 0..n {
            now += match rng.below(10) {
                0 => rng.below(5 * S as u64) as i64,
                1..=4 => rng.below(10 * MS as u64) as i64,
                _ => rng.below(S as u64) as i64,
            };
            if rng.below(8) == 0 {
                f.tick(now, &mut |r: &Record| out.push(*r));
                continue;
            }
            let series = rng.below(8);
            let value = match rng.below(12) {
                0 => f64::NAN,
                1 => f64::INFINITY,
                2 => -5.0,
                3 => 1e9,
                _ => rng.below(4) as f64,
            };
            let event = now - rng.below(3 * S as u64) as i64 + S / 2;
            let seq = if rng.below(2) == 0 { Some(rng.below(1000)) } else { None };
            f.observe(&Sample { series, event_ns: event, arrival_ns: now, seq, value }, &mut |r: &Record| out.push(*r));
            samples += 1;
        }
        f.flush(&mut |r: &Record| out.push(*r));
        let represented: u64 =
            out.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| 1 + r.verdict.suppressed as u64).sum();
        assert_eq!(represented, samples, "seed {seed}: accounting");
        for r in &out {
            let v = r.verdict;
            assert_eq!(v.flags & flags::RESERVED_MASK, 0);
            assert_eq!(v.confidence, confidence(v.flags, &DEFAULT_PENALTIES));
            assert_eq!(v.suppressed > 0, v.flags & flags::SUMMARISED != 0, "seed {seed}");
            if r.kind != RecordKind::Missing {
                assert_eq!(r.count as u64 + if r.kind == RecordKind::Sample { v.suppressed as u64 } else { 0 }, 1 + v.suppressed as u64);
            }
            // cold-path hazards are never set by the hot path
            assert_eq!(v.flags & (flags::ZEROED | flags::COORDINATION | flags::DEGRADATION), 0);
            assert_eq!(v.action == Action::Pass, v.flags == 0 && v.rung == Rung::Pass && r.kind == RecordKind::Sample);
        }
    }
}
