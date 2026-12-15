//! Differential stream generator (ADR 4 layer 2), biased towards edge cases:
//! window boundaries, counter wraps, NaN/Inf, sequence gaps, bursts across
//! rung thresholds, cardinality at the cap, cold expiry.
use crate::rng::Rng;
use plausibility_core::{Params, Sample, SeriesConfig};
use plausibility_io::Input;

pub fn stream(seed: u64, len: usize) -> Vec<Input> {
    let mut r = Rng::new(seed);
    let window = [1_000_000_000i64, 100, 7, 250_000_000][r.below(4) as usize];
    let p = Params {
        window_ns: window,
        global_budget: [3u32, 50, 100_000][r.below(3) as usize],
        max_series: 1 + r.below(5) as u32,
        sample_keep: 1 + r.below(4) as u32,
        stale_factor: 1 + r.below(3) as u32,
        infrequent_factor: 1 + r.below(3) as u32,
        cold_enabled: r.below(2) == 0,
        default_config: SeriesConfig { budget: r.below(6) as u32, interval_ns: window / 4 + 1, max_lag_ns: window / 2, ..SeriesConfig::default() },
    };
    let mut v = vec![Input::Params(p)];
    let mut t: i64 = if r.below(4) == 0 { i64::MAX - 1000 * window.min(1_000_000) } else { (r.below(1000) as i64 - 500) * window };
    let vals = [0.0, -0.0, 1.0, 2.0, 1e300, -1e300, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 5e-324, 0.1, 4294967295.0, 3.0];
    let mut last_vals = [0.0f64; 8];
    for _ in 0..len {
        let id = r.below(7);
        match r.below(20) {
            0 => v.push(Input::Tick(t.saturating_add(r.below(3) as i64 * window - window))),
            1 => v.push(Input::Flush(t)),
            2 => v.push(Input::Cold { series: id, flags: r.next_u64() as u16, valid_until_ns: t.saturating_add(r.range(-2, 4) * window), version: r.below(70000) as u16 }),
            3 => v.push(Input::Config(id, SeriesConfig { interval_ns: 1 + r.below(window as u64 * 3) as i64, max_lag_ns: r.range(-1, 3) * window, min: [-1e300, 0.0, -5.0][r.below(3) as usize], max: [1e300, 2.0, 1e10][r.below(3) as usize], max_step: [0.0, 1.0, 1e299, -1.0][r.below(4) as usize], counter: r.below(2) == 0, budget: r.below(8) as u32 })),
            _ => {
                // Advance time: mostly small steps, sometimes window jumps or backwards.
                t = t.saturating_add(match r.below(6) { 0 => 0, 1 => window, 2 => -(r.below(window as u64 + 1) as i64), 3 => window * r.below(5) as i64, _ => r.below(window as u64 / 3 + 1) as i64 });
                let burst = if r.below(10) == 0 { 1 + r.below(40) } else { 1 };
                for _ in 0..burst {
                    let value = if r.below(3) == 0 { last_vals[id as usize] } else { vals[r.below(vals.len() as u64) as usize] };
                    last_vals[id as usize] = value;
                    let ev = t.saturating_sub(r.below(2 * window as u64 + 1) as i64);
                    v.push(Input::Sample(Sample { series: id, event_ns: ev, arrival_ns: t, seq: if r.below(3) == 0 { 0 } else { r.below(6) }, value }));
                }
            }
        }
    }
    v.push(Input::Flush(t));
    v
}
