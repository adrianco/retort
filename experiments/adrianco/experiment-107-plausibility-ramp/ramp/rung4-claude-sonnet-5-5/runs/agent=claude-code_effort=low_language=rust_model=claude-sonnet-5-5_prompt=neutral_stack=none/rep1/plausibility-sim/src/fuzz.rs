//! Edge-biased random stream generator (ADR 4): window boundaries, wraps, NaN,
//! sequence gaps, bursts across rung thresholds, cardinality at the cap.
use crate::io::{config_to_json, sample_to_json};
use crate::rng::Rng;
use plausibility_core::{Config, Sample};

pub fn stream(seed: u64, n: usize) -> (Config, Vec<(bool, Sample, i64)>) {
    let mut r = Rng::new(seed);
    let cfg = Config {
        max_series: 1 + r.below(6) as usize,
        budget: 1 + r.below(4) as u32,
        global_budget: 5 + r.below(50) as u32,
        sample_keep: 1 + r.below(5) as u32,
        window_ns: 1000,
        max_interval_ns: 3000,
        stale_ns: 4000,
        max_lag_ns: 2000,
        max_step: 100.0,
        max_value: 1000.0,
        ..Config::default()
    };
    let mut ev = vec![];
    let mut now = 0i64;
    let mut seq = [0u64; 8];
    for _ in 0..n {
        let burst = if r.below(10) == 0 { 0 } else { r.below(700) as i64 };
        now += burst;
        if r.below(15) == 0 {
            ev.push((true, Sample { series: 0, t: 0, a: now, seq: None, value: 0.0, counter: false }, now));
            continue;
        }
        let id = r.below(8);
        let t = now - r.below(3000) as i64 + if r.below(5) == 0 { 4000 } else { 0 };
        if r.below(6) != 0 {
            seq[id as usize] += 1 + (r.below(8) == 0) as u64;
        }
        let v = match r.below(12) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => -0.0,
            3 => 1e9,
            _ => r.below(500) as f64,
        };
        ev.push((false, Sample { series: id * 0x1_0000_0000_0001, t, a: now.max(t), seq: if r.below(9) == 0 { None } else { Some(seq[id as usize]) }, value: v, counter: r.below(3) == 0 }, now));
    }
    (cfg, ev)
}


/// The stream as input.jsonl lines.
pub fn lines(seed: u64, n: usize) -> Vec<String> {
    let (cfg, ev) = stream(seed, n);
    let mut v = vec![config_to_json(&cfg)];
    for (tick, s, now) in ev {
        v.push(if tick { format!("{{\"tick\":{}}}", now) } else { sample_to_json(&s) });
    }
    v
}
