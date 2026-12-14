//! JSON Lines codec for the golden corpus (ADR 4, SPEC.md §8) and a runner
//! that drives `plausibility-core` over an input stream.

use plausibility_core::*;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// One line of an `input.jsonl` stream.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Init { max_series: usize },
    Table(Table),
    /// A sample; `version` is the emitting agent/schema version (cold path only).
    Sample { sample: Sample, version: u32 },
    Tick { now_ns: i64 },
    Flush,
}

pub fn f64_to_json(v: f64) -> Value {
    if v.is_nan() {
        json!("NaN")
    } else if v == f64::INFINITY {
        json!("+Inf")
    } else if v == f64::NEG_INFINITY {
        json!("-Inf")
    } else {
        json!(v)
    }
}

pub fn f64_from_json(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" | "Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            o => o.parse::<f64>().map_err(|e| e.to_string()),
        },
        o => Err(format!("expected float, got {o}")),
    }
}

fn u64_to_json(v: u64) -> Value {
    if v > (1u64 << 53) {
        json!(v.to_string())
    } else {
        json!(v)
    }
}

fn u64_from_json(v: &Value) -> Result<u64, String> {
    match v {
        Value::Number(n) => n.as_u64().ok_or_else(|| format!("bad u64 {n}")),
        Value::String(s) => s.parse::<u64>().map_err(|e| e.to_string()),
        o => Err(format!("expected u64, got {o}")),
    }
}

fn i64_from_json(v: &Value) -> Result<i64, String> {
    match v {
        Value::Number(n) => n.as_i64().ok_or_else(|| format!("bad i64 {n}")),
        Value::String(s) => s.parse::<i64>().map_err(|e| e.to_string()),
        o => Err(format!("expected i64, got {o}")),
    }
}

fn get<'a>(m: &'a Map<String, Value>, k: &str) -> Result<&'a Value, String> {
    m.get(k).ok_or_else(|| format!("missing field {k}"))
}

pub fn series_config_to_json(c: &SeriesConfig) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("expected_interval_ns".into(), json!(c.expected_interval_ns));
    m.insert("kind".into(), json!(if c.kind == SeriesKind::Counter { "counter" } else { "gauge" }));
    m.insert("min".into(), f64_to_json(c.min));
    m.insert("max".into(), f64_to_json(c.max));
    m.insert("max_step".into(), f64_to_json(c.max_step));
    m.insert("lag_limit_ns".into(), json!(c.lag_limit_ns));
    m.insert("budget".into(), json!(c.budget));
    m.insert("cold_flags".into(), json!(c.cold_flags));
    m
}

/// Missing fields take the SPEC defaults.
pub fn series_config_from_json(m: &Map<String, Value>) -> Result<SeriesConfig, String> {
    let mut c = SeriesConfig::default();
    if let Some(v) = m.get("expected_interval_ns") {
        c.expected_interval_ns = i64_from_json(v)?;
    }
    if let Some(v) = m.get("kind") {
        c.kind = match v.as_str() {
            Some("counter") => SeriesKind::Counter,
            Some("gauge") => SeriesKind::Gauge,
            _ => return Err(format!("bad kind {v}")),
        };
    }
    if let Some(v) = m.get("min") {
        c.min = f64_from_json(v)?;
    }
    if let Some(v) = m.get("max") {
        c.max = f64_from_json(v)?;
    }
    if let Some(v) = m.get("max_step") {
        c.max_step = f64_from_json(v)?;
    }
    if let Some(v) = m.get("lag_limit_ns") {
        c.lag_limit_ns = i64_from_json(v)?;
    }
    if let Some(v) = m.get("budget") {
        c.budget = u64_from_json(v)? as u32;
    }
    if let Some(v) = m.get("cold_flags") {
        c.cold_flags = u64_from_json(v)? as u16;
    }
    Ok(c)
}

pub fn table_to_json(t: &Table) -> Value {
    let mut m = Map::new();
    m.insert("op".into(), json!("table"));
    m.insert("version".into(), json!(t.version));
    m.insert("window_ns".into(), json!(t.window_ns));
    m.insert("global_budget".into(), u64_to_json(t.global_budget));
    m.insert("sample_keep".into(), json!(t.sample_keep));
    m.insert("stale_mult".into(), json!(t.stale_mult));
    m.insert("infrequent_mult".into(), json!(t.infrequent_mult));
    m.insert("cold_enabled".into(), json!(t.cold_enabled));
    m.insert("cold_valid_until_ns".into(), json!(t.cold_valid_until_ns));
    m.insert("default".into(), Value::Object(series_config_to_json(&t.default)));
    let series: Vec<Value> = t
        .series
        .iter()
        .map(|(id, c)| {
            let mut m = series_config_to_json(c);
            m.insert("id".into(), json!(id.to_string()));
            Value::Object(m)
        })
        .collect();
    m.insert("series".into(), Value::Array(series));
    Value::Object(m)
}

pub fn table_from_json(m: &Map<String, Value>) -> Result<Table, String> {
    let mut t = Table::default();
    if let Some(v) = m.get("version") {
        t.version = u64_from_json(v)? as u16;
    }
    if let Some(v) = m.get("window_ns") {
        t.window_ns = i64_from_json(v)?;
    }
    if let Some(v) = m.get("global_budget") {
        t.global_budget = u64_from_json(v)?;
    }
    if let Some(v) = m.get("sample_keep") {
        t.sample_keep = u64_from_json(v)? as u32;
    }
    if let Some(v) = m.get("stale_mult") {
        t.stale_mult = i64_from_json(v)?;
    }
    if let Some(v) = m.get("infrequent_mult") {
        t.infrequent_mult = i64_from_json(v)?;
    }
    if let Some(v) = m.get("cold_enabled") {
        t.cold_enabled = v.as_bool().ok_or("bad cold_enabled")?;
    }
    if let Some(v) = m.get("cold_valid_until_ns") {
        t.cold_valid_until_ns = i64_from_json(v)?;
    }
    if let Some(Value::Object(d)) = m.get("default") {
        t.default = series_config_from_json(d)?;
    }
    if let Some(Value::Array(a)) = m.get("series") {
        for e in a {
            let e = e.as_object().ok_or("series entry not an object")?;
            // per-series entries inherit unspecified fields from the default
            let mut merged = series_config_to_json(&t.default);
            for (k, v) in e {
                merged.insert(k.clone(), v.clone());
            }
            t.series.push((u64_from_json(get(e, "id")?)?, series_config_from_json(&merged)?));
        }
    }
    Ok(t.normalise())
}

pub fn op_to_json(op: &Op) -> Value {
    match op {
        Op::Init { max_series } => json!({"op": "init", "max_series": max_series}),
        Op::Table(t) => table_to_json(t),
        Op::Sample { sample: s, version } => {
            let mut m = Map::new();
            m.insert("op".into(), json!("sample"));
            m.insert("series".into(), json!(s.series.to_string()));
            m.insert("event_ns".into(), json!(s.event_ns));
            m.insert("arrival_ns".into(), json!(s.arrival_ns));
            if let Some(q) = s.seq {
                m.insert("seq".into(), u64_to_json(q));
            }
            m.insert("value".into(), f64_to_json(s.value));
            m.insert("version".into(), json!(version));
            Value::Object(m)
        }
        Op::Tick { now_ns } => json!({"op": "tick", "now_ns": now_ns}),
        Op::Flush => json!({"op": "flush"}),
    }
}

pub fn op_from_json(v: &Value) -> Result<Op, String> {
    let m = v.as_object().ok_or("line is not an object")?;
    match get(m, "op")?.as_str() {
        Some("init") => Ok(Op::Init { max_series: u64_from_json(get(m, "max_series")?)? as usize }),
        Some("table") => Ok(Op::Table(table_from_json(m)?)),
        Some("sample") => Ok(Op::Sample {
            sample: Sample {
                series: u64_from_json(get(m, "series")?)?,
                event_ns: i64_from_json(get(m, "event_ns")?)?,
                arrival_ns: i64_from_json(get(m, "arrival_ns")?)?,
                seq: match m.get("seq") {
                    None | Some(Value::Null) => None,
                    Some(q) => Some(u64_from_json(q)?),
                },
                value: f64_from_json(get(m, "value")?)?,
            },
            version: match m.get("version") {
                Some(v) => u64_from_json(v)? as u32,
                None => 1,
            },
        }),
        Some("tick") => Ok(Op::Tick { now_ns: i64_from_json(get(m, "now_ns")?)? }),
        Some("flush") => Ok(Op::Flush),
        o => Err(format!("unknown op {o:?}")),
    }
}

pub fn record_to_json(r: &Record) -> Value {
    let v = &r.verdict;
    let sk: Vec<Value> = r.sketch.as_slice().iter().map(|(i, c)| json!([i, c])).collect();
    let mut m = Map::new();
    m.insert("kind".into(), json!(r.kind.as_str()));
    m.insert("series".into(), json!(r.series.to_string()));
    m.insert("first_ns".into(), json!(r.first_ns));
    m.insert("last_ns".into(), json!(r.last_ns));
    m.insert("count".into(), json!(r.count));
    m.insert("sum".into(), f64_to_json(r.sum));
    m.insert("min".into(), f64_to_json(r.min));
    m.insert("max".into(), f64_to_json(r.max));
    m.insert("last".into(), f64_to_json(r.last));
    m.insert("confidence".into(), json!(v.confidence));
    m.insert("action".into(), json!(v.action.as_str()));
    m.insert("flags".into(), json!(v.flags));
    m.insert("suppressed".into(), json!(v.suppressed));
    m.insert("lag_ms".into(), json!(v.lag_ms));
    m.insert("format_version".into(), json!(v.format_version));
    m.insert("rung".into(), json!(v.rung.as_str()));
    m.insert("threshold_version".into(), json!(v.threshold_version));
    m.insert("sketch".into(), Value::Array(sk));
    Value::Object(m)
}

pub fn record_from_json(v: &Value) -> Result<Record, String> {
    let m = v.as_object().ok_or("record not an object")?;
    let u = |k: &str| -> Result<u64, String> { u64_from_json(get(m, k)?) };
    let f = |k: &str| -> Result<f64, String> { f64_from_json(get(m, k)?) };
    let mut sketch = Sketch::default();
    if let Some(Value::Array(a)) = m.get("sketch") {
        for (n, b) in a.iter().enumerate().take(SKETCH_CAP) {
            let b = b.as_array().ok_or("bad sketch")?;
            sketch.buckets[n] = (i64_from_json(&b[0])? as i32, u64_from_json(&b[1])? as u32);
            sketch.len = (n + 1) as u8;
        }
    }
    Ok(Record {
        kind: RecordKind::parse(get(m, "kind")?.as_str().unwrap_or("")).ok_or("bad kind")?,
        series: u("series")?,
        first_ns: i64_from_json(get(m, "first_ns")?)?,
        last_ns: i64_from_json(get(m, "last_ns")?)?,
        count: u("count")? as u32,
        sum: f("sum")?,
        min: f("min")?,
        max: f("max")?,
        last: f("last")?,
        verdict: Verdict {
            confidence: u("confidence")? as u8,
            action: Action::parse(get(m, "action")?.as_str().unwrap_or("")).ok_or("bad action")?,
            flags: u("flags")? as u16,
            suppressed: u("suppressed")? as u32,
            lag_ms: u("lag_ms")? as u32,
            format_version: u("format_version")? as u8,
            rung: Rung::parse(get(m, "rung")?.as_str().unwrap_or("")).ok_or("bad rung")?,
            threshold_version: u("threshold_version")? as u16,
        },
        sketch,
    })
}

fn feq(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

/// Field-by-field equality with f64 compared by bit pattern, all NaNs equal (ADR 4).
pub fn records_equal(a: &Record, b: &Record) -> bool {
    a.kind == b.kind
        && a.series == b.series
        && a.first_ns == b.first_ns
        && a.last_ns == b.last_ns
        && a.count == b.count
        && feq(a.sum, b.sum)
        && feq(a.min, b.min)
        && feq(a.max, b.max)
        && feq(a.last, b.last)
        && a.verdict == b.verdict
        && a.sketch.as_slice() == b.sketch.as_slice()
}

pub fn parse_jsonl<T>(text: &str, f: impl Fn(&Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            let v: Value = serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1))?;
            f(&v).map_err(|e| format!("line {}: {e}", i + 1))
        })
        .collect()
}

pub fn to_jsonl<T>(items: &[T], f: impl Fn(&T) -> Value) -> String {
    let mut s = String::new();
    for it in items {
        s.push_str(&f(it).to_string());
        s.push('\n');
    }
    s
}

/// Drive a fresh filter over an op stream and collect every output record.
/// Without an `init` op the filter is created with 100 000 series.
pub fn run_ops(ops: &[Op]) -> Vec<Record> {
    let mut out = Vec::new();
    let mut filter: Option<Filter> = None;
    let mut pending_table = Table::default();
    for op in ops {
        match op {
            Op::Init { max_series } => filter = Some(Filter::new(*max_series, pending_table.clone())),
            Op::Table(t) => match &mut filter {
                Some(f) => f.set_table(Arc::new(t.clone())),
                None => pending_table = t.clone(),
            },
            Op::Sample { sample, .. } => {
                let f = filter.get_or_insert_with(|| Filter::new(100_000, pending_table.clone()));
                f.observe(sample, &mut |r| out.push(*r));
            }
            Op::Tick { now_ns } => {
                if let Some(f) = &mut filter {
                    f.tick(*now_ns, &mut |r| out.push(*r));
                }
            }
            Op::Flush => {
                if let Some(f) = &mut filter {
                    f.flush(&mut |r| out.push(*r));
                }
            }
        }
    }
    out
}

/// Compare two record streams; returns a description of the first difference.
pub fn diff_records(got: &[Record], want: &[Record]) -> Option<String> {
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        if !records_equal(g, w) {
            return Some(format!("record {i} differs:\n got  {}\n want {}", record_to_json(g), record_to_json(w)));
        }
    }
    if got.len() != want.len() {
        return Some(format!("length differs: got {} want {}", got.len(), want.len()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_roundtrip() {
        let mut t = Table::default();
        t.series.push((u64::MAX, SeriesConfig { kind: SeriesKind::Counter, max: 5.0, ..Default::default() }));
        t.global_budget = u64::MAX;
        let ops = vec![
            Op::Init { max_series: 10 },
            Op::Table(t.normalise()),
            Op::Sample {
                sample: Sample { series: u64::MAX, event_ns: -3, arrival_ns: 7, seq: Some(1 << 60), value: f64::NAN },
                version: 2,
            },
            Op::Sample {
                sample: Sample { series: 1, event_ns: 0, arrival_ns: 0, seq: None, value: 0.1 + 0.2 },
                version: 1,
            },
            Op::Tick { now_ns: 100 },
            Op::Flush,
        ];
        let text = to_jsonl(&ops, op_to_json);
        let back = parse_jsonl(&text, op_from_json).unwrap();
        // NaN != NaN, so compare re-encoded text
        assert_eq!(to_jsonl(&back, op_to_json), text);
        assert!(text.contains("\"18446744073709551615\""));
    }

    #[test]
    fn record_roundtrip_and_compare() {
        let ops = vec![
            Op::Sample { sample: Sample { series: 1, event_ns: 0, arrival_ns: 0, seq: None, value: f64::INFINITY }, version: 1 },
            Op::Flush,
        ];
        let recs = run_ops(&ops);
        let text = to_jsonl(&recs, record_to_json);
        let back = parse_jsonl(&text, record_from_json).unwrap();
        assert!(diff_records(&back, &recs).is_none());
        let mut changed = back.clone();
        changed[0].verdict.lag_ms = 1;
        assert!(diff_records(&changed, &recs).is_some());
    }

    #[test]
    fn number_forms_round_to_nearest_double() {
        let v: Value = serde_json::from_str("1e-1").unwrap();
        assert_eq!(f64_from_json(&v).unwrap(), 0.1);
        let v: Value = serde_json::from_str("100").unwrap();
        assert_eq!(f64_from_json(&v).unwrap(), 100.0);
    }
}
