//! JSON Lines codecs for the input stream, the output records, the threshold
//! table and the ground truth (ADR 4). Non-finite numbers are the strings
//! "NaN", "+Inf" and "-Inf". Series ids are decimal strings.

use crate::model::Injection;
use crate::scenario::Hazard;
use plausibility_core::record::{Record, Summary};
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::Sample;
use serde_json::{json, Map, Number, Value};

pub fn f64_to_json(v: f64) -> Value {
    if v.is_nan() {
        Value::String("NaN".into())
    } else if v == f64::INFINITY {
        Value::String("+Inf".into())
    } else if v == f64::NEG_INFINITY {
        Value::String("-Inf".into())
    } else {
        Value::Number(Number::from_f64(v).expect("finite"))
    }
}

pub fn f64_from_json(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" | "Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            other => Err(format!("bad float string {other:?}")),
        },
        other => Err(format!("expected a number, got {other}")),
    }
}

fn field<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a Value, String> {
    o.get(k).ok_or_else(|| format!("missing field {k:?}"))
}

fn i64_field(o: &Map<String, Value>, k: &str) -> Result<i64, String> {
    field(o, k)?
        .as_i64()
        .ok_or_else(|| format!("field {k:?} is not an integer"))
}

fn u64_field(o: &Map<String, Value>, k: &str) -> Result<u64, String> {
    field(o, k)?
        .as_u64()
        .ok_or_else(|| format!("field {k:?} is not an unsigned integer"))
}

fn series_field(o: &Map<String, Value>, k: &str) -> Result<u64, String> {
    match field(o, k)? {
        Value::String(s) => s
            .parse()
            .map_err(|_| format!("series {s:?} is not a decimal u64")),
        v => v
            .as_u64()
            .ok_or_else(|| format!("series field {k:?} is not an id")),
    }
}

pub fn thresholds_to_json(t: &Thresholds) -> Value {
    json!({
        "expected_interval_ns": t.expected_interval_ns,
        "min": f64_to_json(t.min),
        "max": f64_to_json(t.max),
        "max_step": f64_to_json(t.max_step),
        "monotonic": t.monotonic,
        "max_lag_ns": t.max_lag_ns,
    })
}

fn thresholds_from_json(v: &Value) -> Result<Thresholds, String> {
    let o = v.as_object().ok_or("thresholds must be an object")?;
    Ok(Thresholds {
        expected_interval_ns: i64_field(o, "expected_interval_ns")?,
        min: f64_from_json(field(o, "min")?)?,
        max: f64_from_json(field(o, "max")?)?,
        max_step: f64_from_json(field(o, "max_step")?)?,
        monotonic: field(o, "monotonic")?
            .as_bool()
            .ok_or("monotonic must be a boolean")?,
        max_lag_ns: i64_field(o, "max_lag_ns")?,
    })
}

pub fn table_to_json(t: &Table) -> Value {
    let series: Map<String, Value> = t
        .series_overrides()
        .iter()
        .map(|(id, th)| (id.to_string(), thresholds_to_json(th)))
        .collect();
    json!({
        "kind": "table",
        "version": t.version,
        "window_ns": t.window_ns,
        "budget": t.budget,
        "global_budget": t.global_budget,
        "dedup_factor": t.dedup_factor,
        "summarise_factor": t.summarise_factor,
        "sample_keep": t.sample_keep,
        "missing_factor": t.missing_factor,
        "infrequent_factor": t.infrequent_factor,
        "penalties": t.penalties.to_vec(),
        "cold_valid_until_ns": t.cold_valid_until_ns,
        "defaults": thresholds_to_json(t.defaults()),
        "series": series,
    })
}

pub fn table_from_json(v: &Value) -> Result<Table, String> {
    let o = v.as_object().ok_or("table must be an object")?;
    let version = u64_field(o, "version")?;
    let version = u16::try_from(version).map_err(|_| "version out of range")?;
    let mut t = Table::new(version, thresholds_from_json(field(o, "defaults")?)?);
    t.window_ns = i64_field(o, "window_ns")?;
    t.budget = u64_field(o, "budget")?;
    t.global_budget = u64_field(o, "global_budget")?;
    t.dedup_factor = u64_field(o, "dedup_factor")?;
    t.summarise_factor = u64_field(o, "summarise_factor")?;
    t.sample_keep = u64_field(o, "sample_keep")?;
    t.missing_factor = i64_field(o, "missing_factor")?;
    t.infrequent_factor = i64_field(o, "infrequent_factor")?;
    let pen = field(o, "penalties")?
        .as_array()
        .ok_or("penalties must be an array")?;
    if pen.len() != 12 {
        return Err("penalties must have 12 entries".into());
    }
    for (i, p) in pen.iter().enumerate() {
        t.penalties[i] = u8::try_from(p.as_u64().ok_or("penalty must be an integer")?)
            .map_err(|_| "penalty out of range")?;
    }
    t.cold_valid_until_ns = match field(o, "cold_valid_until_ns")? {
        Value::Null => None,
        v => Some(
            v.as_i64()
                .ok_or("cold_valid_until_ns must be an integer or null")?,
        ),
    };
    if let Some(series) = field(o, "series")?.as_object() {
        let mut keys: Vec<(&String, &Value)> = series.iter().collect();
        keys.sort_by_key(|(k, _)| k.parse::<u64>().unwrap_or(u64::MAX));
        for (k, v) in keys {
            let id: u64 = k
                .parse()
                .map_err(|_| format!("series key {k:?} is not an id"))?;
            t.set_series(id, thresholds_from_json(v)?);
        }
    } else {
        return Err("series must be an object".into());
    }
    Ok(t)
}

/// One line of the input stream.
pub enum InEvent {
    Engine { max_series: usize },
    Table(Table),
    Sample(Sample),
    Tick(i64),
    End,
}

pub fn sample_line(s: &Sample) -> Value {
    json!({
        "kind": "sample",
        "series": s.series.to_string(),
        "event_ns": s.event_ns,
        "arrival_ns": s.arrival_ns,
        "seq": s.seq,
        "value": f64_to_json(s.value),
    })
}

pub fn parse_line(line: &str) -> Result<InEvent, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("invalid JSON: {e}"))?;
    let o = v.as_object().ok_or("each line must be a JSON object")?;
    match field(o, "kind")?.as_str().ok_or("kind must be a string")? {
        "engine" => Ok(InEvent::Engine {
            max_series: u64_field(o, "max_series")? as usize,
        }),
        "table" => Ok(InEvent::Table(table_from_json(&v)?)),
        "sample" => {
            let seq = match o.get("seq") {
                None | Some(Value::Null) => None,
                Some(s) => Some(
                    s.as_u64()
                        .ok_or("seq must be an unsigned integer or null")?,
                ),
            };
            Ok(InEvent::Sample(Sample {
                series: series_field(o, "series")?,
                event_ns: i64_field(o, "event_ns")?,
                arrival_ns: i64_field(o, "arrival_ns")?,
                seq,
                value: f64_from_json(field(o, "value")?)?,
            }))
        }
        "tick" => Ok(InEvent::Tick(i64_field(o, "now_ns")?)),
        "end" => Ok(InEvent::End),
        other => Err(format!("unknown kind {other:?}")),
    }
}

/// The JSON form of one output record. Keys are sorted, so output is stable.
pub fn record_to_json(r: &Record) -> Value {
    let v = r.verdict;
    let summary = match r.summary {
        None => Value::Null,
        Some(s) => summary_json(&s),
    };
    json!({
        "series": r.series.to_string(),
        "action": r.action.name(),
        "rung": r.rung,
        "first_ns": r.first_ns,
        "last_ns": r.last_ns,
        "count": r.count,
        "value": f64_to_json(r.value),
        "summary": summary,
        "confidence": v.confidence,
        "flags": v.flags,
        "suppressed": v.suppressed,
        "lag_ms": v.lag_ms,
        "threshold_version": v.threshold_version,
        "verdict": v.to_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>(),
    })
}

fn summary_json(s: &Summary) -> Value {
    let buckets: Vec<Value> = s
        .sketch
        .buckets()
        .iter()
        .map(|(k, c)| json!([k, c]))
        .collect();
    json!({
        "finite": s.finite,
        "sum": f64_to_json(s.sum),
        "min": f64_to_json(s.min),
        "max": f64_to_json(s.max),
        "unbucketed": s.sketch.unbucketed,
        "sketch": buckets,
    })
}

/// The fields of an output record that scoring reads.
#[derive(Clone, Debug)]
pub struct OutRecord {
    pub series: u64,
    pub action: String,
    pub first_ns: i64,
    pub last_ns: i64,
    pub count: u64,
    pub flags: u16,
}

pub fn parse_out_record(line: &str) -> Result<OutRecord, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("invalid JSON: {e}"))?;
    let o = v.as_object().ok_or("record must be an object")?;
    Ok(OutRecord {
        series: series_field(o, "series")?,
        action: field(o, "action")?
            .as_str()
            .ok_or("action must be a string")?
            .to_string(),
        first_ns: i64_field(o, "first_ns")?,
        last_ns: i64_field(o, "last_ns")?,
        count: u64_field(o, "count")?,
        flags: u16::try_from(u64_field(o, "flags")?).map_err(|_| "flags out of range")?,
    })
}

pub fn injection_to_json(i: &Injection) -> Value {
    json!({
        "id": i.id,
        "hazard": i.hazard.name(),
        "series": i.series.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        "start_ns": i.start_ns,
        "end_ns": i.end_ns,
        "grace_ns": i.grace_ns,
        "derived": i.derived,
        "cold": i.hazard.is_cold(),
        "description": i.description,
    })
}

pub fn injection_from_json(line: &str) -> Result<Injection, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| format!("invalid JSON: {e}"))?;
    let o = v.as_object().ok_or("truth line must be an object")?;
    let hazard_name = field(o, "hazard")?
        .as_str()
        .ok_or("hazard must be a string")?;
    let hazard =
        Hazard::parse(hazard_name).ok_or_else(|| format!("unknown hazard {hazard_name:?}"))?;
    let series = field(o, "series")?
        .as_array()
        .ok_or("series must be an array")?
        .iter()
        .map(|s| {
            s.as_str()
                .and_then(|x| x.parse::<u64>().ok())
                .ok_or_else(|| "series id must be a string".to_string())
        })
        .collect::<Result<Vec<u64>, String>>()?;
    Ok(Injection {
        id: u64_field(o, "id")? as u32,
        hazard,
        series,
        start_ns: i64_field(o, "start_ns")?,
        end_ns: i64_field(o, "end_ns")?,
        grace_ns: i64_field(o, "grace_ns")?,
        derived: field(o, "derived")?
            .as_bool()
            .ok_or("derived must be a boolean")?,
        description: field(o, "description")?
            .as_str()
            .unwrap_or_default()
            .to_string(),
    })
}
