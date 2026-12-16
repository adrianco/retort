//! JSON Lines encoding of the input stream, the verdict stream and the truth log
//! (ADR 4). Non-finite numbers are the strings "NaN", "+Inf" and "-Inf". Integers
//! above 2^53 are decimal strings. Readers accept any JSON number form.

use plausibility_core::thresholds::{Kind, SeriesThresholds};
use plausibility_core::{Record, RecordKind, Sample};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Config { window_ns: i64, global_budget: u32, max_series: usize, table_version: u16 },
    Default(SeriesThresholds),
    Threshold { series: u64, th: SeriesThresholds },
    Sample { sample: Sample, version: String },
    Tick(i64),
    Flush,
}

pub fn enc_f64(v: f64) -> Value {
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

pub fn dec_f64(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" | "Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            other => other.parse::<f64>().map_err(|e| format!("bad float '{other}': {e}")),
        },
        other => Err(format!("expected number, got {other}")),
    }
}

pub fn enc_u64(v: u64) -> Value {
    if v > (1u64 << 53) {
        json!(v.to_string())
    } else {
        json!(v)
    }
}

pub fn dec_u64(v: &Value) -> Result<u64, String> {
    match v {
        Value::Number(n) => n.as_u64().ok_or_else(|| format!("bad integer {n}")),
        Value::String(s) => s.parse::<u64>().map_err(|e| format!("bad integer '{s}': {e}")),
        other => Err(format!("expected integer, got {other}")),
    }
}

fn dec_i64(v: &Value) -> Result<i64, String> {
    match v {
        Value::Number(n) => n.as_i64().ok_or_else(|| format!("bad integer {n}")),
        Value::String(s) => s.parse::<i64>().map_err(|e| format!("bad integer '{s}': {e}")),
        other => Err(format!("expected integer, got {other}")),
    }
}

fn field<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a Value, String> {
    o.get(k).ok_or_else(|| format!("missing field '{k}'"))
}

fn enc_th(th: &SeriesThresholds, m: &mut Map<String, Value>) {
    m.insert("kind".into(), json!(if th.kind == Kind::Counter { "counter" } else { "gauge" }));
    m.insert("min".into(), enc_f64(th.min));
    m.insert("max".into(), enc_f64(th.max));
    m.insert("max_step".into(), enc_f64(th.max_step));
    m.insert("expected_interval_ns".into(), json!(th.expected_interval_ns));
    m.insert("infrequent_factor".into(), json!(th.infrequent_factor));
    m.insert("stale_ns".into(), json!(th.stale_ns));
    m.insert("lag_limit_ns".into(), json!(th.lag_limit_ns));
    m.insert("budget".into(), json!(th.budget));
    m.insert("sample_keep".into(), json!(th.sample_keep));
}

fn dec_th(o: &Map<String, Value>) -> Result<SeriesThresholds, String> {
    let kind = match field(o, "kind")?.as_str() {
        Some("counter") => Kind::Counter,
        Some("gauge") => Kind::Gauge,
        other => return Err(format!("bad kind {other:?}")),
    };
    Ok(SeriesThresholds {
        kind,
        min: dec_f64(field(o, "min")?)?,
        max: dec_f64(field(o, "max")?)?,
        max_step: dec_f64(field(o, "max_step")?)?,
        expected_interval_ns: dec_i64(field(o, "expected_interval_ns")?)?,
        infrequent_factor: dec_u64(field(o, "infrequent_factor")?)? as u32,
        stale_ns: dec_i64(field(o, "stale_ns")?)?,
        lag_limit_ns: dec_i64(field(o, "lag_limit_ns")?)?,
        budget: dec_u64(field(o, "budget")?)? as u32,
        sample_keep: dec_u64(field(o, "sample_keep")?)? as u32,
    })
}

pub fn encode_line(line: &Line) -> String {
    let mut m = Map::new();
    match line {
        Line::Config { window_ns, global_budget, max_series, table_version } => {
            m.insert("type".into(), json!("config"));
            m.insert("window_ns".into(), json!(window_ns));
            m.insert("global_budget".into(), json!(global_budget));
            m.insert("max_series".into(), json!(max_series));
            m.insert("table_version".into(), json!(table_version));
        }
        Line::Default(th) => {
            m.insert("type".into(), json!("default"));
            enc_th(th, &mut m);
        }
        Line::Threshold { series, th } => {
            m.insert("type".into(), json!("threshold"));
            m.insert("series".into(), enc_u64(*series));
            enc_th(th, &mut m);
        }
        Line::Sample { sample, version } => {
            m.insert("type".into(), json!("sample"));
            m.insert("series".into(), enc_u64(sample.series));
            m.insert("event_ns".into(), json!(sample.event_ns));
            m.insert("arrival_ns".into(), json!(sample.arrival_ns));
            m.insert("seq".into(), sample.seq.map(enc_u64).unwrap_or(Value::Null));
            m.insert("value".into(), enc_f64(sample.value));
            m.insert("attrs".into(), json!({ "version": version }));
        }
        Line::Tick(now) => {
            m.insert("type".into(), json!("tick"));
            m.insert("now_ns".into(), json!(now));
        }
        Line::Flush => {
            m.insert("type".into(), json!("flush"));
        }
    }
    serde_json::to_string(&Value::Object(m)).expect("json")
}

pub fn decode_line(text: &str) -> Result<Line, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let o = v.as_object().ok_or("line is not an object")?;
    let ty = field(o, "type")?.as_str().ok_or("type must be a string")?;
    Ok(match ty {
        "config" => Line::Config {
            window_ns: dec_i64(field(o, "window_ns")?)?,
            global_budget: dec_u64(field(o, "global_budget")?)? as u32,
            max_series: dec_u64(field(o, "max_series")?)? as usize,
            table_version: dec_u64(field(o, "table_version")?)? as u16,
        },
        "default" => Line::Default(dec_th(o)?),
        "threshold" => Line::Threshold { series: dec_u64(field(o, "series")?)?, th: dec_th(o)? },
        "sample" => {
            let seq = match field(o, "seq")? {
                Value::Null => None,
                s => Some(dec_u64(s)?),
            };
            let version = o
                .get("attrs")
                .and_then(|a| a.get("version"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            Line::Sample {
                sample: Sample {
                    series: dec_u64(field(o, "series")?)?,
                    event_ns: dec_i64(field(o, "event_ns")?)?,
                    arrival_ns: dec_i64(field(o, "arrival_ns")?)?,
                    seq,
                    value: dec_f64(field(o, "value")?)?,
                },
                version,
            }
        }
        "tick" => Line::Tick(dec_i64(field(o, "now_ns")?)?),
        "flush" => Line::Flush,
        other => return Err(format!("unknown line type '{other}'")),
    })
}

fn kind_name(k: RecordKind) -> &'static str {
    match k {
        RecordKind::Sample => "sample",
        RecordKind::Run => "run",
        RecordKind::Summary => "summary",
        RecordKind::Missing => "missing",
    }
}

pub fn encode_record(r: &Record) -> String {
    let sketch: Vec<Value> = r.sketch.bins().map(|(k, c)| json!([k, c])).collect();
    let hex: String = r.verdict.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let v = json!({
        "series": enc_u64(r.series),
        "kind": kind_name(r.kind),
        "first_ns": r.first_ns,
        "last_ns": r.last_ns,
        "count": r.count,
        "value": enc_f64(r.value),
        "sum": enc_f64(r.sum),
        "min": enc_f64(r.min),
        "max": enc_f64(r.max),
        "sketch": sketch,
        "confidence": r.verdict.confidence,
        "action": r.verdict.action,
        "flags": r.verdict.flags,
        "suppressed": r.verdict.suppressed,
        "lag_ms": r.verdict.lag_ms,
        "format_version": r.verdict.format_version,
        "rung": r.verdict.rung,
        "threshold_version": r.verdict.threshold_version,
        "verdict": hex,
    });
    serde_json::to_string(&v).expect("json")
}

/// The fields of a verdict record that scoring needs.
#[derive(Clone, Debug, PartialEq)]
pub struct OutRecord {
    pub series: u64,
    pub kind: String,
    pub first_ns: i64,
    pub last_ns: i64,
    pub count: u64,
    pub flags: u16,
    pub suppressed: u32,
    pub action: u8,
    pub rung: u8,
    pub value: f64,
}

pub fn decode_record(text: &str) -> Result<OutRecord, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let o = v.as_object().ok_or("record is not an object")?;
    Ok(OutRecord {
        series: dec_u64(field(o, "series")?)?,
        kind: field(o, "kind")?.as_str().ok_or("kind")?.to_string(),
        first_ns: dec_i64(field(o, "first_ns")?)?,
        last_ns: dec_i64(field(o, "last_ns")?)?,
        count: dec_u64(field(o, "count")?)?,
        flags: dec_u64(field(o, "flags")?)? as u16,
        suppressed: dec_u64(field(o, "suppressed")?)? as u32,
        action: dec_u64(field(o, "action")?)? as u8,
        rung: dec_u64(field(o, "rung")?)? as u8,
        value: dec_f64(field(o, "value")?)?,
    })
}
