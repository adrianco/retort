//! Golden corpus files (SPEC section 12, ADR 4): `input.jsonl` and `expected.jsonl`.
//! The expected output is produced by the Rust reference core; see SPEC section 12
//! for the deviation from the ADR (the Lean model does not exist yet).

use crate::model::{Op, Stream};
use plausibility_core::{Config, Filter, Kind, Record, SeriesSpec};
use serde_json::{json, Value};
use std::fmt::Write as _;

/// Encode a float as a JSON number, or as the strings required by SPEC section 12.
pub fn jf(v: f64) -> Value {
    if v.is_nan() {
        Value::String("NaN".into())
    } else if v == f64::INFINITY {
        Value::String("+Inf".into())
    } else if v == f64::NEG_INFINITY {
        Value::String("-Inf".into())
    } else {
        json!(v)
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Gauge => "gauge",
        Kind::Counter => "counter",
    }
}

fn config_line(cfg: &Config) -> String {
    json!({
        "op": "config",
        "max_series": cfg.max_series,
        "window_ns": cfg.window_ns,
        "budget": cfg.budget,
        "global_budget": cfg.global_budget,
        "sample_keep": cfg.sample_keep,
        "gap_mult": cfg.gap_mult,
        "threshold_version": cfg.threshold_version,
    })
    .to_string()
}

fn op_line(op: &Op) -> String {
    match op {
        Op::Register(id, spec) => register_line(*id, spec),
        Op::Sample(s) => json!({
            "op": "sample",
            "series": s.series,
            "event_ns": s.event_ns,
            "arrival_ns": s.arrival_ns,
            "seq": s.seq,
            "value": jf(s.value),
        })
        .to_string(),
        Op::Tick(now) => json!({ "op": "tick", "now_ns": now }).to_string(),
    }
}

fn register_line(id: u64, spec: &SeriesSpec) -> String {
    json!({
        "op": "register",
        "series": id,
        "kind": kind_name(spec.kind),
        "min": jf(spec.min),
        "max": jf(spec.max),
        "non_negative": spec.non_negative,
        "max_step": jf(spec.max_step),
        "expected_interval_ns": spec.expected_interval_ns,
        "max_lag_ns": spec.max_lag_ns,
        "cold": spec.cold,
    })
    .to_string()
}

/// The `input.jsonl` text for a stream under a configuration.
pub fn input_jsonl(cfg: &Config, stream: &Stream) -> String {
    let mut out = String::new();
    writeln!(out, "{}", config_line(cfg)).unwrap();
    for op in &stream.ops {
        writeln!(out, "{}", op_line(op)).unwrap();
    }
    out
}

/// Run the reference core over a stream and return the records in emission order.
pub fn run_reference(cfg: &Config, ops: &[Op]) -> Vec<Record> {
    let mut f = Filter::new(*cfg).expect("valid config");
    let mut out = Vec::new();
    for op in ops {
        match op {
            Op::Register(id, spec) => {
                f.register(*id, *spec);
            }
            Op::Sample(s) => f.observe(s, &mut |r| out.push(r)),
            Op::Tick(now) => f.tick(*now, &mut |r| out.push(r)),
        }
    }
    f.drain(&mut |r| out.push(r));
    out
}

/// One `expected.jsonl` line for a record.
pub fn record_line(r: &Record) -> String {
    json!({
        "series": r.series,
        "time_ns": r.time_ns,
        "end_ns": r.end_ns,
        "value": jf(r.value),
        "count": r.count,
        "sum": jf(r.sum),
        "min": jf(r.min),
        "max": jf(r.max),
        "verdict": r.verdict.to_hex(),
    })
    .to_string()
}

pub fn expected_jsonl(records: &[Record]) -> String {
    let mut out = String::new();
    for r in records {
        writeln!(out, "{}", record_line(r)).unwrap();
    }
    out
}

/// SHA-256 of bytes as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One manifest row (ADR 4): scenario, seed, hashes of the scenario file, the
/// generated input and the expected output, and the number of expected records.
pub fn manifest_row(
    scenario_text: &str,
    seed: u64,
    name: &str,
    cfg: &Config,
    run: &crate::Run,
) -> String {
    let input = input_jsonl(cfg, &run.stream);
    let expected = expected_jsonl(&run.records);
    format!(
        "{name}\t{seed}\t{}\t{}\t{}\t{}",
        sha256_hex(scenario_text.as_bytes()),
        sha256_hex(input.as_bytes()),
        sha256_hex(expected.as_bytes()),
        run.records.len()
    )
}

pub const MANIFEST_HEADER: &str =
    "scenario\tseed\tscenario_sha256\tinput_sha256\texpected_sha256\trecords";
