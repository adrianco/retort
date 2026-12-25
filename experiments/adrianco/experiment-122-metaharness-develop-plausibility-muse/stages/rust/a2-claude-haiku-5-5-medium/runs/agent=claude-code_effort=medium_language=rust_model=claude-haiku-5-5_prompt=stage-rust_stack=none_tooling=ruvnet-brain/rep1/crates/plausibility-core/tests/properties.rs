//! Randomised invariant tests (ADR 4 property tests, ADR 9 accounting and fail-open).
//!
//! Each run generates a random stream of samples, ticks, retires and table installs, with
//! edge-case values, sequence regressions, cluster membership and a series cap. The
//! invariants below must hold for every run. The generator is a local SplitMix64, so the
//! streams are the same on every machine.

use std::sync::Arc;

use plausibility_core::config::{SeriesConfig, TableBuilder};
use plausibility_core::verdict::{confidence_for, flags as f};
use plausibility_core::{Filter, Record, RecordKind, Sample, Table, VecSink};

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }
}

#[derive(Debug)]
enum Op {
    Observe(Sample),
    Tick(i64),
    Retire(u64),
    Install(u16),
}

fn random_table(rng: &mut SplitMix, version: u16) -> Arc<Table> {
    let mut b = TableBuilder::new(version);
    b.params.window_ns = [100_000_000, 1_000_000_000][rng.below(2) as usize];
    b.params.global_budget = 2 + rng.below(40) as u32;
    b.params.sample_keep = 1 + rng.below(4) as u32;
    b.params.warmup = rng.below(6) as u32;
    b.default = SeriesConfig {
        budget: 1 + rng.below(6) as u32,
        lo: if rng.chance(500) { -10.0 } else { f64::NEG_INFINITY },
        hi: if rng.chance(500) { 1e6 } else { f64::INFINITY },
        max_step: if rng.chance(500) { 50.0 } else { f64::INFINITY },
        monotonic: rng.chance(200),
        type_min: if rng.chance(300) { 0.0 } else { f64::NEG_INFINITY },
        type_max: if rng.chance(300) { 1e9 } else { f64::INFINITY },
        expected_interval_ns: [100_000_000, 1_000_000_000][rng.below(2) as usize],
    };
    if rng.chance(500) {
        let cluster = 1 + rng.below(3) as u32;
        for s in 0..24u64 {
            if rng.chance(300) {
                b.clusters.insert(s, cluster);
            }
        }
    }
    b.cold_valid_until_ns = if rng.chance(600) { Some(i64::MAX) } else { None };
    b.cold_flags.insert(3, f::ZEROED | f::COORDINATION);
    Arc::new(b.build().expect("random table is valid"))
}

fn random_ops(rng: &mut SplitMix, n: usize) -> Vec<Op> {
    let mut ops = Vec::with_capacity(n);
    let mut t: i64 = 0;
    let mut seq = [0u64; 24];
    let mut next_version = 2u16;
    for _ in 0..n {
        let roll = rng.below(1000);
        if roll < 10 {
            ops.push(Op::Tick(t + rng.below(30_000_000_000) as i64));
            continue;
        }
        if roll < 14 {
            ops.push(Op::Retire(rng.below(24)));
            continue;
        }
        if roll < 16 {
            ops.push(Op::Install(next_version));
            next_version = next_version.wrapping_add(1);
            continue;
        }
        t += rng.below(300_000_000) as i64;
        let series = if rng.chance(50) { 1 << 60 | rng.below(4) } else { rng.below(24) };
        let idx = (series & 0xff) as usize % seq.len();
        // Mostly increasing sequence numbers, sometimes a regression.
        seq[idx] = if rng.chance(30) { seq[idx].saturating_sub(rng.below(3)) } else { seq[idx] + 1 };
        let jitter = rng.below(40_000_000) as i64 - 20_000_000;
        let event = t + jitter;
        let lag = match rng.below(10) {
            0 => rng.below(5_000_000_000) as i64,
            1 => -(rng.below(1_000_000) as i64),
            _ => rng.below(50_000_000) as i64,
        };
        let value = match rng.below(12) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => 1e300,
            4 => -0.0,
            5 => 7.0,
            6 => 2e9,
            7 => (rng.below(1000) as f64) - 500.0,
            _ => 100.0 + (rng.below(3) as f64),
        };
        ops.push(Op::Observe(Sample {
            series,
            seq: seq[idx],
            event_ns: event,
            arrival_ns: event.saturating_add(lag),
            value,
        }));
    }
    ops
}

/// Runs the ops and checks every invariant. Returns the records for a determinism check.
fn run_and_check(seed: u64, ops_len: usize) -> Vec<String> {
    let mut rng = SplitMix(seed);
    let table = random_table(&mut rng, 1);
    let cap = 1 + rng.below(12) as usize;
    let mut filter = Filter::new(table, cap);
    let ops = random_ops(&mut rng, ops_len);

    let mut sink = VecSink::default();
    let mut observed = 0u64;
    for op in &ops {
        match op {
            Op::Observe(s) => {
                observed += 1;
                filter.observe(s, &mut sink);
            }
            Op::Tick(now) => filter.tick(*now, &mut sink),
            Op::Retire(s) => filter.retire(*s, &mut sink),
            Op::Install(v) => {
                let mut rng2 = SplitMix(seed ^ u64::from(*v));
                filter.install_table(random_table(&mut rng2, *v));
            }
        }
    }
    filter.flush(&mut sink);

    check_records(&sink.0, observed, &filter);
    sink.0.iter().map(|r| format!("{r:?}")).collect()
}

fn check_records(recs: &[Record], observed: u64, filter: &Filter) {
    // Fail-open and accounting: every sample is represented exactly once in some record.
    let represented: u64 = recs
        .iter()
        .filter(|r| r.kind != RecordKind::Missing)
        .map(|r| r.count)
        .sum();
    assert_eq!(represented, observed, "every sample is accounted for");

    let mut missing = 0u64;
    for r in recs {
        let v = r.verdict;
        assert_eq!(v.flags & !f::DEFINED_MASK, 0, "reserved bits are zero: {r:?}");
        assert_eq!(v.confidence, confidence_for(v.flags), "confidence follows flags: {r:?}");
        assert_eq!(v.format_version, 1);
        assert!(v.rung <= 3);
        match r.kind {
            RecordKind::Sample | RecordKind::Run | RecordKind::Summary => {
                assert!(r.count >= 1);
                assert_eq!(u64::from(v.suppressed), r.count - 1, "1 + suppressed samples: {r:?}");
            }
            RecordKind::Dropped => {
                assert!(r.count >= 1);
                assert_eq!(u64::from(v.suppressed), r.count, "dropped accounts for its count");
                assert_eq!(v.flags & f::SUMMARISED, f::SUMMARISED);
                assert_eq!(v.rung, 3);
            }
            RecordKind::Missing => {
                missing += 1;
                assert_eq!(r.count, 1);
                assert_eq!(v.flags & f::MISSING, f::MISSING);
                assert_eq!(v.confidence, 0);
            }
        }
        if r.kind == RecordKind::Summary {
            assert!(r.min <= r.max || r.min.is_nan());
            assert!(r.sketch.total() <= r.count);
        }
        if v.suppressed > 0 {
            assert_ne!(v.flags & f::SUMMARISED, 0, "suppression is always visible: {r:?}");
        }
    }
    assert_eq!(missing, filter.stats().missing, "missing records match the counter");
    assert_eq!(recs.len() as u64, filter.stats().records, "records match the counter");
}

#[test]
fn random_streams_keep_accounting_and_flag_invariants() {
    for seed in 0..400u64 {
        run_and_check(seed.wrapping_mul(0x1234_5678_9ABC_DEF1).wrapping_add(7), 1500);
    }
}

#[test]
fn random_streams_are_deterministic() {
    for seed in [1u64, 42, 99_991] {
        assert_eq!(run_and_check(seed, 2000), run_and_check(seed, 2000));
    }
}

#[test]
fn long_random_stream_with_tight_cap_accounts_for_everything() {
    run_and_check(0xDEAD_BEEF, 60_000);
}
