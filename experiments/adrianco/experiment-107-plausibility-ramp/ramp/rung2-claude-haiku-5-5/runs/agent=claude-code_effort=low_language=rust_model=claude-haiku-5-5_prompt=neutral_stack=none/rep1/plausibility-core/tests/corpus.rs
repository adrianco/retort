//! The Rust core reproduces every golden corpus scenario (ADR 4, R21).
//! Reads `../corpus/<scenario>/input.jsonl` and compares each emitted record with
//! `expected.jsonl` field by field. Floats are compared by value here; the Go
//! conformance test compares them by bit pattern.

use std::fs;
use std::path::PathBuf;

use plausibility_core::{Config, Filter, Kind, Record, Sample, SeriesSpec};
use serde_json::Value;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("corpus")
}

fn num_f(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().expect("finite number"),
        Value::String(s) => match s.as_str() {
            "NaN" => f64::NAN,
            "+Inf" => f64::INFINITY,
            "-Inf" => f64::NEG_INFINITY,
            other => other.parse().expect("float string"),
        },
        other => panic!("not a float: {other}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b
}

fn run_scenario(dir: &PathBuf) -> usize {
    let input = fs::read_to_string(dir.join("input.jsonl")).unwrap();
    let expected = fs::read_to_string(dir.join("expected.jsonl")).unwrap();

    let mut filter: Option<Filter> = None;
    let mut out: Vec<Record> = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        match v["op"].as_str().unwrap() {
            "config" => {
                let cfg = Config {
                    max_series: v["max_series"].as_u64().unwrap() as usize,
                    window_ns: v["window_ns"].as_i64().unwrap(),
                    budget: v["budget"].as_u64().unwrap(),
                    global_budget: v["global_budget"].as_u64().unwrap(),
                    sample_keep: v["sample_keep"].as_u64().unwrap(),
                    gap_mult: v["gap_mult"].as_i64().unwrap(),
                    threshold_version: v["threshold_version"].as_u64().unwrap() as u16,
                    default_spec: SeriesSpec::default(),
                };
                filter = Some(Filter::new(cfg).unwrap());
            }
            "register" => {
                let spec = SeriesSpec {
                    kind: if v["kind"] == "counter" { Kind::Counter } else { Kind::Gauge },
                    min: num_f(&v["min"]),
                    max: num_f(&v["max"]),
                    non_negative: v["non_negative"].as_bool().unwrap(),
                    max_step: num_f(&v["max_step"]),
                    expected_interval_ns: v["expected_interval_ns"].as_i64().unwrap(),
                    max_lag_ns: v["max_lag_ns"].as_i64().unwrap(),
                    cold: v["cold"].as_bool().unwrap_or(false),
                };
                filter.as_mut().unwrap().register(v["series"].as_u64().unwrap(), spec);
            }
            "sample" => {
                let s = Sample {
                    series: v["series"].as_u64().unwrap(),
                    event_ns: v["event_ns"].as_i64().unwrap(),
                    arrival_ns: v["arrival_ns"].as_i64().unwrap(),
                    seq: v["seq"].as_u64(),
                    value: num_f(&v["value"]),
                };
                filter.as_mut().unwrap().observe(&s, &mut |r| out.push(r));
            }
            "tick" => filter.as_mut().unwrap().tick(v["now_ns"].as_i64().unwrap(), &mut |r| out.push(r)),
            op => panic!("unknown op {op}"),
        }
    }
    filter.as_mut().unwrap().drain(&mut |r| out.push(r));

    let exp: Vec<Value> = expected
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(out.len(), exp.len(), "record count in {}", dir.display());
    for (i, (r, e)) in out.iter().zip(&exp).enumerate() {
        let ctx = format!("{} record {i}", dir.display());
        assert_eq!(r.series, e["series"].as_u64().unwrap(), "{ctx}: series");
        assert_eq!(r.time_ns, e["time_ns"].as_i64().unwrap(), "{ctx}: time_ns");
        assert_eq!(r.end_ns, e["end_ns"].as_i64().unwrap(), "{ctx}: end_ns");
        assert_eq!(r.count, e["count"].as_u64().unwrap(), "{ctx}: count");
        assert_eq!(r.verdict.to_hex(), e["verdict"].as_str().unwrap(), "{ctx}: verdict");
        assert!(close(r.value, num_f(&e["value"])), "{ctx}: value");
        assert!(close(r.sum, num_f(&e["sum"])), "{ctx}: sum");
        assert!(close(r.min, num_f(&e["min"])), "{ctx}: min");
        assert!(close(r.max, num_f(&e["max"])), "{ctx}: max");
    }
    out.len()
}

#[test]
fn rust_core_matches_every_golden_scenario() {
    let mut dirs: Vec<PathBuf> = fs::read_dir(corpus_dir())
        .expect("corpus/ exists; run scripts/verify-corpus.sh")
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("input.jsonl").exists())
        .collect();
    dirs.sort();
    assert!(dirs.len() >= 12, "expected 12 scenarios, found {}", dirs.len());
    let total: usize = dirs.iter().map(run_scenario).sum();
    assert!(total > 0);
}
