//! Corpus I/O (ADR 4): JSON Lines input -> core -> JSON Lines output.
use crate::json::{self, fnum, Json};
use plausibility_core::{Config, Core, Record, Sample};

pub fn config_to_json(c: &Config) -> String {
    format!(
        "{{\"config\":{{\"max_series\":{},\"window_ns\":{},\"budget\":{},\"global_budget\":{},\"sample_keep\":{},\"max_interval_ns\":{},\"stale_ns\":{},\"max_lag_ns\":{},\"min_value\":{},\"max_value\":{},\"max_step\":{},\"threshold_version\":{},\"cold_enabled\":{}}}}}",
        c.max_series, c.window_ns, c.budget, c.global_budget, c.sample_keep, c.max_interval_ns, c.stale_ns,
        c.max_lag_ns, fnum(c.min_value), fnum(c.max_value), fnum(c.max_step), c.threshold_version, c.cold_enabled
    )
}

pub fn config_from_json(j: &Json) -> Config {
    let mut c = Config::default();
    let g = |k: &str| j.get(k);
    if let Some(v) = g("max_series").and_then(|x| x.as_i64()) { c.max_series = v as usize; }
    if let Some(v) = g("window_ns").and_then(|x| x.as_i64()) { c.window_ns = v; }
    if let Some(v) = g("budget").and_then(|x| x.as_i64()) { c.budget = v as u32; }
    if let Some(v) = g("global_budget").and_then(|x| x.as_i64()) { c.global_budget = v as u32; }
    if let Some(v) = g("sample_keep").and_then(|x| x.as_i64()) { c.sample_keep = v as u32; }
    if let Some(v) = g("max_interval_ns").and_then(|x| x.as_i64()) { c.max_interval_ns = v; }
    if let Some(v) = g("stale_ns").and_then(|x| x.as_i64()) { c.stale_ns = v; }
    if let Some(v) = g("max_lag_ns").and_then(|x| x.as_i64()) { c.max_lag_ns = v; }
    if let Some(v) = g("min_value").and_then(|x| x.as_f64()) { c.min_value = v; }
    if let Some(v) = g("max_value").and_then(|x| x.as_f64()) { c.max_value = v; }
    if let Some(v) = g("max_step").and_then(|x| x.as_f64()) { c.max_step = v; }
    if let Some(v) = g("threshold_version").and_then(|x| x.as_i64()) { c.threshold_version = v as u16; }
    if let Some(v) = g("cold_enabled").and_then(|x| x.as_bool()) { c.cold_enabled = v; }
    c
}

pub fn sample_to_json(s: &Sample) -> String {
    let seq = match s.seq {
        Some(q) => format!(",\"seq\":{}", q),
        None => String::new(),
    };
    format!(
        "{{\"series\":\"{}\",\"t\":{},\"a\":{}{},\"v\":{},\"counter\":{}}}",
        s.series, s.t, s.a, seq, fnum(s.value), s.counter
    )
}

pub fn record_to_json(r: &Record) -> String {
    let v = &r.verdict;
    format!(
        "{{\"kind\":\"{}\",\"series\":\"{}\",\"t_first\":{},\"t\":{},\"a\":{},\"value\":{},\"count\":{},\"sum\":{},\"min\":{},\"max\":{},\"v\":{{\"confidence\":{},\"action\":{},\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\"format_version\":{},\"rung\":{},\"threshold_version\":{}}}}}",
        r.kind.name(), r.series, r.t_first, r.t, r.a, fnum(r.value), r.count, fnum(r.sum), fnum(r.min), fnum(r.max),
        v.confidence, v.action, v.flags, v.suppressed, v.lag_ms, v.format_version, v.rung, v.threshold_version
    )
}

/// Run an input stream (JSON Lines text) through the reference core; returns output lines.
pub fn run_stream(input: &str) -> Result<Vec<String>, String> {
    let mut core: Option<Core> = None;
    let mut out: Vec<String> = Vec::new();
    for (n, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let j = json::parse(line).map_err(|e| format!("line {}: {}", n + 1, e))?;
        if let Some(c) = j.get("config") {
            core = Some(Core::new(config_from_json(c)));
            continue;
        }
        let c = core.get_or_insert_with(|| Core::new(Config::default()));
        if let Some(t) = j.get("tick") {
            let now = t.as_i64().ok_or("tick")?;
            c.tick(now, |r| out.push(record_to_json(r)));
        } else {
            let s = Sample {
                series: j.get("series").and_then(|x| x.as_u64()).ok_or(format!("line {}: series", n + 1))?,
                t: j.get("t").and_then(|x| x.as_i64()).ok_or("t")?,
                a: j.get("a").and_then(|x| x.as_i64()).ok_or("a")?,
                seq: j.get("seq").and_then(|x| x.as_u64()),
                value: j.get("v").and_then(|x| x.as_f64()).ok_or("v")?,
                counter: j.get("counter").and_then(|x| x.as_bool()).unwrap_or(false),
            };
            c.observe(&s, |r| out.push(record_to_json(r)));
        }
    }
    if let Some(c) = core.as_mut() {
        c.flush(|r| out.push(record_to_json(r)));
    }
    Ok(out)
}
