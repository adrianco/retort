//! Differential stream generator (ADR 4, layer 2), biased towards edge cases:
//! window boundaries, counter wraps, NaN/Inf, sequence gaps and repeats,
//! bursts that cross rung thresholds, cardinality at the cap, cold tables.

use crate::jsonl::Op;
use crate::prng::Rng;
use plausibility_core::{Config, Sample, ValueKind};

const SPECIAL: [f64; 10] = [
    0.0, -0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e12, 1.0000000001e12,
    9.223372036854775807e18, -5.0, 4.9e-324,
];

/// One random stream: a reset with a random small config followed by ops.
pub fn stream(rng: &mut Rng) -> Vec<Op> {
    let window_ns = [1_000, 1_000_000, 1_000_000_000][rng.below(3) as usize];
    let cfg = Config {
        max_series: 1 + rng.below(6) as usize,
        window_ns,
        budget: 1 + rng.below(5) as u32,
        global_budget: 1 + rng.below(40) as u32,
        sample_keep: 1 + rng.below(4) as u32,
        value_limit: 1e12,
        max_step: [1e9, 10.0, 0.5][rng.below(3) as usize],
        ewma_shift: rng.below(4) as u32,
        warmup: rng.below(5) as u32,
        infrequent_num: 3,
        infrequent_den: 2,
        stale_factor: 1 + rng.below(4) as i64,
        delay_factor: 1 + rng.below(5) as i64,
        delay_slack_ns: rng.range_i64(0, window_ns),
        max_lag_ns: rng.range_i64(window_ns, window_ns * 10),
        cold_enabled: rng.chance(1, 2),
        threshold_version: rng.below(5) as u16,
        ..Config::default()
    };
    let mut ops = vec![Op::Reset(cfg)];
    let nseries = 1 + rng.below(8);
    let mut t: i64 = rng.range_i64(-3 * window_ns, 3 * window_ns);
    let mut seq = vec![0u64; nseries as usize];
    let mut last = vec![0.0f64; nseries as usize];
    let n = rng.below(120);
    for _ in 0..n {
        let r = rng.below(100);
        if r < 6 {
            t += rng.range_i64(0, window_ns * 4);
            ops.push(Op::Tick(t));
            continue;
        }
        if r < 8 {
            ops.push(Op::Flush);
            continue;
        }
        let si = rng.below(nseries) as usize;
        let series = if si == 0 { u64::MAX - rng.below(2) } else { si as u64 * 0x1_0000_0001 };
        if r < 11 {
            ops.push(Op::Cold {
                series,
                flags: rng.below(1 << 12) as u16,
                valid_until_ns: t + rng.range_i64(-window_ns, window_ns * 3),
            });
            continue;
        }
        // time step: zero, tiny, around a window edge, or large
        t += match rng.below(5) {
            0 => 0,
            1 => rng.range_i64(0, 3),
            2 => window_ns - t.rem_euclid(window_ns) + rng.range_i64(-1, 1),
            3 => rng.range_i64(0, window_ns),
            _ => rng.range_i64(0, window_ns * 5),
        };
        seq[si] = match rng.below(6) {
            0 => seq[si],
            1 => seq[si].saturating_sub(rng.below(3)),
            2 => 0,
            _ => seq[si] + 1 + rng.below(2),
        };
        let kind = if rng.chance(1, 3) { ValueKind::Counter } else { ValueKind::Gauge };
        let value = match rng.below(5) {
            0 => SPECIAL[rng.below(SPECIAL.len() as u64) as usize],
            1 => last[si],
            2 => last[si] + rng.range_i64(-3, 3) as f64 * 0.25,
            3 => -last[si],
            _ => rng.range_i64(-1000, 100_000) as f64 / 8.0,
        };
        last[si] = value;
        let event_ns = t - rng.range_i64(-window_ns / 2, window_ns * 2);
        let burst = if rng.chance(1, 10) { 1 + rng.below(30) } else { 1 };
        for _ in 0..burst {
            ops.push(Op::Sample {
                sample: Sample { series, seq: seq[si], event_ns, arrival_ns: t, value, kind },
                name: None,
                version: 1,
            });
        }
    }
    if rng.chance(3, 4) {
        ops.push(Op::Flush);
    }
    ops
}

/// `count` streams concatenated into one batch (each starts with a reset).
pub fn batch(seed: u64, count: usize) -> Vec<Op> {
    let mut rng = Rng::new(seed);
    let mut ops = Vec::new();
    for _ in 0..count {
        ops.extend(stream(&mut rng));
    }
    ops
}
