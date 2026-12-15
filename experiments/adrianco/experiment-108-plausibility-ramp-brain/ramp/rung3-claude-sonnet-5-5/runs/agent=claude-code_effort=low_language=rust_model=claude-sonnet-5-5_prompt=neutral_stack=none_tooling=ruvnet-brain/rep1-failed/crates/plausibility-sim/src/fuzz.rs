//! Edge-biased random stream generator for differential testing (ADR 4).
use crate::codec::*;
use crate::rng::Rng;
use plausibility_core::*;
use serde_json::json;

pub fn stream(seed: u64) -> String {
    let mut r = Rng::new(seed);
    let mut cfg = Config::default();
    cfg.window_ns = [1_000, 1_000_000, 1_000_000_000][r.below(3) as usize];
    cfg.budget = 1 + r.below(8);
    cfg.global_budget = if r.below(4) == 0 { 1 + r.below(30) } else { 1_000_000 };
    cfg.sample_keep = r.below(5);
    cfg.max_series = 1 + r.below(5) as usize;
    cfg.threshold_version = r.below(1000) as u16;
    cfg.cold_required = r.below(5) == 0;
    cfg.default_series.expected_interval_ns = (cfg.window_ns / 4).max(1);
    cfg.default_series.lag_limit_ns = cfg.window_ns;
    cfg.default_series.max_step = if r.below(2) == 0 { 50.0 } else { 0.0 };
    cfg.default_series.min = -100.0;
    cfg.default_series.max = 1.0e6;
    let w = cfg.window_ns;
    let mut lines = vec![config_to_json(&cfg).to_string()];
    let mut c2 = cfg.default_series;
    c2.monotonic = true;
    lines.push(series_cfg_line(7, &c2).to_string());
    let (mut a, mut t) = (r.below(3) as i64 * w, 0i64);
    let ids = [7u64, 8, 9, u64::MAX, 1 << 60, 3, 4, 5];
    for i in 0..(20 + r.below(400)) {
        a += match r.below(6) { 0 => 0, 1 => w - 1, 2 => w, 3 => w + 1, 4 => 3 * w, _ => r.below(w as u64 / 3 + 1) as i64 };
        t = match r.below(6) { 0 => a, 1 => a - w - 1, 2 => t - 1, 3 => t + w, _ => a - r.below(w as u64) as i64 };
        if r.below(12) == 0 {
            lines.push(json!({"tick": a}).to_string());
            continue;
        }
        let v = match r.below(12) {
            0 => f64::NAN, 1 => f64::INFINITY, 2 => f64::NEG_INFINITY, 3 => 0.0, 4 => -0.0, 5 => 1e30, 6 => -5000.0,
            7 => 5.0, 8 => (i / 3) as f64, _ => r.below(200) as f64 - 20.0 + (r.below(1000) as f64) / 1000.0,
        };
        let seq = if r.below(3) == 0 { None } else { Some(i as i64 + r.below(3) as i64 - 1) };
        let s = Sample { series: ids[r.below(ids.len() as u64) as usize], t, a, seq, v };
        lines.push(sample_to_json(&s).to_string());
    }
    lines.join("\n") + "\n"
}

/// Write `count` streams and the reference outputs into `dir`.
pub fn write(dir: &std::path::Path, first_seed: u64, count: u64) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for s in first_seed..first_seed + count {
        let input = stream(s);
        let out = records_to_jsonl(&run_filter(&input)?);
        std::fs::write(dir.join(format!("{s}.input.jsonl")), input).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{s}.expected.jsonl")), out).map_err(|e| e.to_string())?;
    }
    Ok(())
}
