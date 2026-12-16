//! JSON Lines codecs (ADR 4): hot-path input, expected output, ground truth.

use crate::gen::{Generated, SEC};
use plausibility_core::{
    action, Filter, Kind, Record, Sample, SeriesConfig, SeriesKind, ThresholdTable, Verdict,
    FORMAT_VERSION,
};
use serde_json::{json, Map, Value};

pub fn f64_json(v: f64) -> Value {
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

pub fn f64_parse(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| "bad number".to_string()),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            _ => Err(format!("bad float string {s}")),
        },
        _ => Err("expected float".into()),
    }
}

pub fn u64_parse(v: &Value) -> Result<u64, String> {
    match v {
        Value::String(s) => s.parse().map_err(|_| format!("bad u64 {s}")),
        Value::Number(n) => n.as_u64().ok_or_else(|| "bad u64".to_string()),
        _ => Err("expected u64".into()),
    }
}

fn i64_of(v: &Value, k: &str) -> Result<i64, String> {
    v.get(k).and_then(|x| x.as_i64()).ok_or_else(|| format!("missing integer {k}"))
}

fn cfg_json(c: &SeriesConfig) -> Value {
    json!({
        "kind": if c.kind == SeriesKind::Counter { "counter" } else { "gauge" },
        "min": f64_json(c.min), "max": f64_json(c.max), "max_step": f64_json(c.max_step),
        "interval_ns": c.interval_ns, "stale_ns": c.stale_ns, "infrequent_ns": c.infrequent_ns,
        "max_lag_ns": c.max_lag_ns, "budget": c.budget, "resync_after": c.resync_after,
        "cold_flags": c.cold_flags,
    })
}

fn cfg_parse(v: &Value) -> Result<SeriesConfig, String> {
    let g = |k: &str| f64_parse(v.get(k).ok_or(format!("missing {k}"))?);
    Ok(SeriesConfig {
        kind: if v.get("kind").and_then(|k| k.as_str()) == Some("counter") {
            SeriesKind::Counter
        } else {
            SeriesKind::Gauge
        },
        min: g("min")?,
        max: g("max")?,
        max_step: g("max_step")?,
        interval_ns: i64_of(v, "interval_ns")?,
        stale_ns: i64_of(v, "stale_ns")?,
        infrequent_ns: i64_of(v, "infrequent_ns")?,
        max_lag_ns: i64_of(v, "max_lag_ns")?,
        budget: i64_of(v, "budget")? as u32,
        resync_after: i64_of(v, "resync_after")? as u32,
        cold_flags: i64_of(v, "cold_flags")? as u16,
    })
}

pub fn table_line(t: &ThresholdTable, max_series: usize) -> String {
    let series: Vec<Value> = t
        .overrides()
        .iter()
        .map(|(id, c)| {
            let mut m = cfg_json(c);
            m.as_object_mut().unwrap().insert("id".into(), Value::String(id.to_string()));
            m
        })
        .collect();
    json!({
        "op": "table", "version": t.version, "max_series": max_series,
        "window_ns": t.window_ns, "global_budget": t.global_budget, "sample_keep": t.sample_keep,
        "cold_enabled": t.cold_enabled, "cold_valid_until_ns": t.cold_valid_until_ns,
        "default": cfg_json(&t.default), "series": series,
    })
    .to_string()
}

pub fn sample_line(s: &Sample) -> String {
    let mut m = Map::new();
    m.insert("op".into(), "sample".into());
    m.insert("series".into(), Value::String(s.series.to_string()));
    if s.has_seq {
        m.insert("seq".into(), json!(s.seq));
    }
    m.insert("event_ns".into(), json!(s.event_ns));
    m.insert("arrival_ns".into(), json!(s.arrival_ns));
    m.insert("value".into(), f64_json(s.value));
    Value::Object(m).to_string()
}

/// The hot-path input stream for a generated scenario: table, samples, a tick each second, flush.
pub fn input_text(g: &Generated) -> String {
    let table = crate::gen::table_for(&g.series);
    let mut out = String::new();
    out.push_str(&table_line(&table, 4096));
    out.push('\n');
    let mut next_tick = SEC;
    let push_ticks = |upto: i64, strict: bool, out: &mut String, next_tick: &mut i64| {
        while if strict { *next_tick < upto } else { *next_tick <= upto } {
            out.push_str(&json!({"op":"tick","now_ns":*next_tick}).to_string());
            out.push('\n');
            *next_tick += SEC;
        }
    };
    for e in &g.events {
        push_ticks(e.arrival, true, &mut out, &mut next_tick);
        let s = Sample {
            series: g.series[e.series].id,
            has_seq: true,
            seq: e.seq,
            event_ns: e.event,
            arrival_ns: e.arrival,
            value: e.value,
        };
        out.push_str(&sample_line(&s));
        out.push('\n');
    }
    push_ticks(g.duration_ns + 2 * SEC, false, &mut out, &mut next_tick);
    out.push_str("{\"op\":\"flush\"}\n");
    out
}

pub fn truth_text(g: &Generated) -> String {
    let mut out = String::new();
    for t in &g.truth {
        out.push_str(
            &json!({
                "id": t.id, "hazard": t.hazard, "signals": t.signals,
                "series": t.series_ids.iter().map(|i| i.to_string()).collect::<Vec<_>>(),
                "start_ns": t.start_ns, "end_ns": t.end_ns, "derived": t.derived,
                "max_interval_ns": t.max_interval_ns,
            })
            .to_string(),
        );
        out.push('\n');
    }
    out
}

pub fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Sample => "sample",
        Kind::Run => "run",
        Kind::Summary => "summary",
        Kind::Missing => "missing",
    }
}

pub fn record_line(r: &Record) -> String {
    let v = &r.verdict;
    let mut m = Map::new();
    m.insert("kind".into(), kind_name(r.kind).into());
    m.insert("series".into(), Value::String(r.series.to_string()));
    m.insert("first_ns".into(), json!(r.first_ns));
    m.insert("last_ns".into(), json!(r.last_ns));
    m.insert("value".into(), f64_json(r.value));
    if r.kind == Kind::Summary {
        for (k, x) in [("sum", r.sum), ("min", r.min), ("max", r.max), ("p50", r.p50), ("p99", r.p99)] {
            m.insert(k.into(), f64_json(x));
        }
    }
    m.insert("confidence".into(), json!(v.confidence));
    m.insert("flags".into(), json!(v.flags));
    m.insert("action".into(), action::NAMES[v.action as usize].into());
    m.insert("suppressed".into(), json!(v.suppressed));
    m.insert("lag_ms".into(), json!(v.lag_ms));
    m.insert("rung".into(), json!(v.rung));
    m.insert("threshold_version".into(), json!(v.threshold_version));
    m.insert("format_version".into(), json!(v.format_version));
    Value::Object(m).to_string()
}

#[derive(Clone, Debug)]
pub struct OutRecord {
    pub kind: Kind,
    pub series: u64,
    pub first_ns: i64,
    pub last_ns: i64,
    pub verdict: Verdict,
}

pub fn record_parse(line: &str) -> Result<OutRecord, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let kind = match v["kind"].as_str() {
        Some("sample") => Kind::Sample,
        Some("run") => Kind::Run,
        Some("summary") => Kind::Summary,
        Some("missing") => Kind::Missing,
        _ => return Err("bad kind".into()),
    };
    let act = v["action"].as_str().and_then(|a| action::NAMES.iter().position(|n| *n == a)).ok_or("bad action")?;
    Ok(OutRecord {
        kind,
        series: u64_parse(&v["series"])?,
        first_ns: i64_of(&v, "first_ns")?,
        last_ns: i64_of(&v, "last_ns")?,
        verdict: Verdict {
            confidence: i64_of(&v, "confidence")? as u8,
            action: act as u8,
            flags: i64_of(&v, "flags")? as u16,
            suppressed: i64_of(&v, "suppressed")? as u32,
            lag_ms: i64_of(&v, "lag_ms")? as u32,
            format_version: i64_of(&v, "format_version")? as u8,
            rung: i64_of(&v, "rung")? as u8,
            threshold_version: i64_of(&v, "threshold_version")? as u16,
        },
    })
}

/// Feed an input stream through the Rust core, returning `expected.jsonl` text.
pub fn run_stream(input: &str) -> Result<String, String> {
    let mut filter: Option<Filter> = None;
    let mut out = String::new();
    let mut sink = |r: &Record| {
        out.push_str(&record_line(r));
        out.push('\n');
    };
    for (n, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        match v["op"].as_str() {
            Some("table") => {
                let mut t = ThresholdTable::new(i64_of(&v, "version")? as u16);
                t.window_ns = i64_of(&v, "window_ns")?;
                t.global_budget = i64_of(&v, "global_budget")? as u32;
                t.sample_keep = i64_of(&v, "sample_keep")? as u32;
                t.cold_enabled = v["cold_enabled"].as_bool().unwrap_or(false);
                t.cold_valid_until_ns = i64_of(&v, "cold_valid_until_ns")?;
                t.default = cfg_parse(&v["default"])?;
                for s in v["series"].as_array().ok_or("series")? {
                    t.set(u64_parse(&s["id"])?, cfg_parse(s)?);
                }
                match filter.as_mut() {
                    Some(f) => {
                        f.swap_table(t);
                    }
                    None => filter = Some(Filter::new(i64_of(&v, "max_series")? as usize, t)),
                }
            }
            Some("sample") => {
                let f = filter.as_mut().ok_or("sample before table")?;
                let s = Sample {
                    series: u64_parse(&v["series"])?,
                    has_seq: v.get("seq").is_some(),
                    seq: v.get("seq").map(u64_parse).transpose()?.unwrap_or(0),
                    event_ns: i64_of(&v, "event_ns")?,
                    arrival_ns: i64_of(&v, "arrival_ns")?,
                    value: f64_parse(&v["value"])?,
                };
                f.observe(&s, &mut sink);
            }
            Some("tick") => filter.as_mut().ok_or("tick before table")?.tick(i64_of(&v, "now_ns")?, &mut sink),
            Some("flush") => filter.as_mut().ok_or("flush before table")?.flush(&mut sink),
            _ => return Err(format!("line {}: unknown op", n + 1)),
        }
    }
    let _ = FORMAT_VERSION;
    Ok(out)
}
