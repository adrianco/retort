//! Property tests (SPEC section 5.5, ADR 4 property layer): accounting, determinism, and
//! fail-open behaviour on random streams with edge values. Randomness is a fixed-seed xorshift,
//! so failures reproduce exactly.

use plausibility_core::verdict::HAZARD_MASK;
use plausibility_core::{EngineConfig, Filter, Kind, Record, Sample, SeriesConfig, TableSpec};
use std::collections::BTreeMap;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn edge_value(r: &mut Rng) -> f64 {
    match r.below(12) {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => f64::NEG_INFINITY,
        3 => -0.0,
        4 => f64::MAX,
        5 => -1e300,
        6 => 1e-300,
        _ => (r.below(2000) as f64) - 500.0,
    }
}

/// Generates a random stream over `series` ids with bursts, gaps, reordering and edge values.
fn stream(r: &mut Rng, n: usize, series: u64) -> Vec<Sample> {
    let mut out = Vec::with_capacity(n);
    let mut t: i64 = 0;
    let mut seq = vec![0u64; series as usize];
    for _ in 0..n {
        t += (r.below(40_000_000) as i64) - 2_000_000;
        let id = r.below(series);
        let burst = if r.below(50) == 0 { 30 } else { 1 };
        for _ in 0..burst {
            seq[id as usize] += 1 + r.below(2);
            let back = if r.below(15) == 0 {
                r.below(3_000_000_000) as i64
            } else {
                0
            };
            let event = t - back;
            let arrival = t + r.below(300_000_000) as i64;
            out.push(Sample {
                series: id,
                seq: seq[id as usize],
                event_ns: event,
                arrival_ns: arrival,
                value: edge_value(r),
            });
        }
        if r.below(20) == 0 {
            // a gap: the series stays quiet
            t += 4_000_000_000;
        }
    }
    out
}

fn engine() -> EngineConfig {
    EngineConfig {
        window_ns: 1_000_000_000,
        global_budget: 500,
        max_series: 64,
    }
}

fn table() -> TableSpec {
    TableSpec {
        default: SeriesConfig {
            max_step: 1000.0,
            counter: true,
            nonneg: false,
            budget: 3,
            sample_keep: 4,
            ..SeriesConfig::default()
        },
        ..TableSpec::default()
    }
}

fn run(samples: &[Sample], ticks: bool) -> (Vec<Record>, Filter) {
    let mut f = Filter::new(engine()).unwrap();
    f.install_table(table()).unwrap();
    let mut out = Vec::new();
    for s in samples {
        f.observe(s, &mut out);
        if ticks && s.seq % 7 == 0 {
            f.tick(s.arrival_ns.saturating_add(1_000_000_000), &mut out);
        }
    }
    f.flush(&mut out);
    (out, f)
}

#[test]
fn accounting_holds_for_every_series_on_random_streams() {
    for seed in 1..=60u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let samples = stream(&mut r, 3000, 12);
        let (out, _) = run(&samples, true);

        let mut accepted: BTreeMap<u64, u64> = BTreeMap::new();
        for s in &samples {
            *accepted.entry(s.series).or_default() += 1;
        }
        let mut accounted: BTreeMap<u64, u64> = BTreeMap::new();
        for rec in out.iter().filter(|r| r.kind != Kind::Missing) {
            *accounted.entry(rec.series).or_default() += 1 + rec.verdict.suppressed as u64;
        }
        assert_eq!(
            accepted, accounted,
            "seed {seed}: every accepted sample is counted exactly once"
        );
    }
}

#[test]
fn output_is_deterministic() {
    let mut r = Rng(0xDEAD_BEEF);
    let samples = stream(&mut r, 2000, 8);
    let (a, _) = run(&samples, true);
    let (b, _) = run(&samples, true);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert_eq!(x.kind, y.kind);
        assert_eq!(x.series, y.series);
        assert_eq!(x.verdict, y.verdict);
        assert_eq!(x.value.to_bits(), y.value.to_bits());
        assert_eq!(x.sum.to_bits(), y.sum.to_bits());
    }
}

#[test]
fn summaries_and_runs_never_hide_a_hazard() {
    // Every hazard flagged on a sample is on the record that covers it (SPEC 5.5: flags are OR-ed).
    for seed in 1..=30u64 {
        let mut r = Rng(seed * 7919 + 3);
        let samples = stream(&mut r, 2000, 6);
        let mut f = Filter::new(engine()).unwrap();
        f.install_table(table()).unwrap();
        let mut out = Vec::new();
        let mut flagged_inputs = 0u16;
        for s in &samples {
            let before = out.len();
            f.observe(s, &mut out);
            if out.len() > before {
                flagged_inputs |= out[before..].iter().fold(0, |a, rec| a | rec.verdict.flags);
            }
        }
        f.flush(&mut out);
        let out_flags = out.iter().fold(0u16, |a, rec| a | rec.verdict.flags);
        assert_eq!(
            out_flags & HAZARD_MASK,
            flagged_inputs & HAZARD_MASK,
            "seed {seed}"
        );
    }
}

#[test]
fn random_streams_with_edge_values_never_panic_and_keep_reserved_bits_zero() {
    for seed in 1..=40u64 {
        let mut r = Rng(seed.wrapping_mul(31) + 7);
        let mut samples = stream(&mut r, 1000, 40);
        for s in samples.iter_mut().step_by(17) {
            s.event_ns = [i64::MIN, i64::MAX, 0][r.below(3) as usize];
            s.arrival_ns = [i64::MAX, i64::MIN, 5][r.below(3) as usize];
        }
        let (out, f) = run(&samples, true);
        assert!(out.iter().all(|rec| rec.verdict.flags & 0xF000 == 0));
        assert!(f.live_series() <= 64);
    }
}
