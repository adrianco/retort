//! The JSON Lines input stream and output records (ADR 4, SPEC.md section 7).

use plausibility_core::{
    Action, ColdMode, Filter, Kind, Record, RecordKind, Rung, Sample, SeriesConfig, Sketch, ThresholdTable,
    Verdict,
};
use serde_json::{Map, Value};
use std::fmt::Write as _;

/// Encode an f64: shortest round-trip JSON number, or "NaN", "+Inf", "-Inf".
pub fn f64_json(v: f64) -> String {
    if v.is_nan() {
        "\"NaN\"".into()
    } else if v == f64::INFINITY {
        "\"+Inf\"".into()
    } else if v == f64::NEG_INFINITY {
        "\"-Inf\"".into()
    } else {
        format!("{v:?}")
    }
}

pub fn f64_from(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("bad number {n}")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" => Ok(f64::INFINITY),
            "-Inf" => Ok(f64::NEG_INFINITY),
            _ => Err(format!("bad float string {s}")),
        },
        _ => Err(format!("bad float {v}")),
    }
}

fn get<'a>(m: &'a Map<String, Value>, k: &str) -> Result<&'a Value, String> {
    m.get(k).ok_or_else(|| format!("missing field {k}"))
}
fn get_i64(m: &Map<String, Value>, k: &str) -> Result<i64, String> {
    get(m, k)?.as_i64().ok_or_else(|| format!("field {k} not i64"))
}
fn get_u64(m: &Map<String, Value>, k: &str) -> Result<u64, String> {
    let v = get(m, k)?;
    match v {
        Value::String(s) => s.parse().map_err(|_| format!("field {k} not u64")),
        _ => v.as_u64().ok_or_else(|| format!("field {k} not u64")),
    }
}
fn get_f64(m: &Map<String, Value>, k: &str) -> Result<f64, String> {
    f64_from(get(m, k)?)
}
fn get_str<'a>(m: &'a Map<String, Value>, k: &str) -> Result<&'a str, String> {
    get(m, k)?.as_str().ok_or_else(|| format!("field {k} not a string"))
}

/// One line of the input stream.
#[derive(Clone, Debug, PartialEq)]
pub enum InputLine {
    Table { table: ThresholdTable, max_series: u64 },
    Series { id: u64, name: String, cfg: SeriesConfig },
    Sample(Sample),
    Tick(i64),
    Flush,
}

impl InputLine {
    pub fn to_json(&self) -> String {
        match self {
            InputLine::Table { table: t, max_series } => {
                let pens: Vec<String> = t.penalties.iter().map(|p| p.to_string()).collect();
                format!(
                    "{{\"type\":\"table\",\"version\":{},\"window_ns\":{},\"global_budget\":{},\"sample_keep\":{},\"missing_factor\":{},\"infrequent_factor\":{},\"cold_mode\":\"{}\",\"cold_valid_until_ns\":{},\"penalties\":[{}],\"max_series\":{}}}",
                    t.version,
                    t.window_ns,
                    t.global_budget,
                    t.sample_keep,
                    t.missing_factor,
                    t.infrequent_factor,
                    match t.cold_mode {
                        ColdMode::Disabled => "disabled",
                        ColdMode::Required => "required",
                    },
                    t.cold_valid_until_ns,
                    pens.join(","),
                    max_series
                )
            }
            InputLine::Series { id, name, cfg } => format!(
                "{{\"type\":\"series\",\"series\":\"{}\",\"name\":\"{}\",\"kind\":\"{}\",\"expected_interval_ns\":{},\"min\":{},\"max\":{},\"max_step\":{},\"max_lag_ns\":{},\"max_skew_ns\":{},\"budget\":{}}}",
                id,
                name,
                cfg.kind.name(),
                cfg.expected_interval_ns,
                f64_json(cfg.min),
                f64_json(cfg.max),
                f64_json(cfg.max_step),
                cfg.max_lag_ns,
                cfg.max_skew_ns,
                cfg.budget
            ),
            InputLine::Sample(s) => format!(
                "{{\"type\":\"sample\",\"series\":\"{}\",\"event_ns\":{},\"arrival_ns\":{},\"seq\":{},\"value\":{}}}",
                s.series,
                s.event_ns,
                s.arrival_ns,
                s.seq.map(|q| format!("\"{q}\"")).unwrap_or_else(|| "null".into()),
                f64_json(s.value)
            ),
            InputLine::Tick(t) => format!("{{\"type\":\"tick\",\"now_ns\":{t}}}"),
            InputLine::Flush => "{\"type\":\"flush\"}".into(),
        }
    }

    pub fn parse(line: &str) -> Result<InputLine, String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let m = v.as_object().ok_or("line is not an object")?;
        Ok(match get_str(m, "type")? {
            "table" => {
                let pa = get(m, "penalties")?.as_array().ok_or("penalties")?;
                if pa.len() != 12 {
                    return Err("penalties must have 12 entries".into());
                }
                let mut penalties = [0u8; 12];
                for (i, p) in pa.iter().enumerate() {
                    penalties[i] = p.as_u64().filter(|&x| x <= 255).ok_or("penalty")? as u8;
                }
                InputLine::Table {
                    table: ThresholdTable {
                        version: get_u64(m, "version")? as u16,
                        window_ns: get_i64(m, "window_ns")?,
                        global_budget: get_u64(m, "global_budget")? as u32,
                        sample_keep: get_u64(m, "sample_keep")? as u32,
                        missing_factor: get_i64(m, "missing_factor")?,
                        infrequent_factor: get_i64(m, "infrequent_factor")?,
                        cold_mode: match get_str(m, "cold_mode")? {
                            "required" => ColdMode::Required,
                            _ => ColdMode::Disabled,
                        },
                        cold_valid_until_ns: get_i64(m, "cold_valid_until_ns")?,
                        penalties,
                        default_series: SeriesConfig::default_gauge(),
                    },
                    max_series: get_u64(m, "max_series")?,
                }
            }
            "series" => InputLine::Series {
                id: get_u64(m, "series")?,
                name: get_str(m, "name")?.to_string(),
                cfg: SeriesConfig {
                    kind: Kind::from_name(get_str(m, "kind")?).ok_or("kind")?,
                    expected_interval_ns: get_i64(m, "expected_interval_ns")?,
                    min: get_f64(m, "min")?,
                    max: get_f64(m, "max")?,
                    max_step: get_f64(m, "max_step")?,
                    max_lag_ns: get_i64(m, "max_lag_ns")?,
                    max_skew_ns: get_i64(m, "max_skew_ns")?,
                    budget: get_u64(m, "budget")? as u32,
                },
            },
            "sample" => InputLine::Sample(Sample {
                series: get_u64(m, "series")?,
                event_ns: get_i64(m, "event_ns")?,
                arrival_ns: get_i64(m, "arrival_ns")?,
                seq: match m.get("seq") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(get_u64(m, "seq")?),
                },
                value: get_f64(m, "value")?,
            }),
            "tick" => InputLine::Tick(get_i64(m, "now_ns")?),
            "flush" => InputLine::Flush,
            t => return Err(format!("unknown line type {t}")),
        })
    }
}

pub fn record_json(r: &Record) -> String {
    let v = &r.verdict;
    let mut sk = String::new();
    for (i, (k, c)) in r.sketch.iter().enumerate() {
        if i > 0 {
            sk.push(',');
        }
        let _ = write!(sk, "[{k},{c}]");
    }
    format!(
        "{{\"kind\":\"{}\",\"series\":\"{}\",\"t_first_ns\":{},\"t_last_ns\":{},\"event_ns\":{},\"value\":{},\"count\":{},\"sum\":{},\"min\":{},\"max\":{},\"sketch\":[{}],\"confidence\":{},\"action\":\"{}\",\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\"format_version\":{},\"rung\":\"{}\",\"threshold_version\":{}}}",
        r.kind.name(),
        r.series,
        r.t_first_ns,
        r.t_last_ns,
        r.event_ns,
        f64_json(r.value),
        r.count,
        f64_json(r.sum),
        f64_json(r.min),
        f64_json(r.max),
        sk,
        v.confidence,
        v.action.name(),
        v.flags,
        v.suppressed,
        v.lag_ms,
        v.format_version,
        v.rung.name(),
        v.threshold_version
    )
}

pub fn parse_record(line: &str) -> Result<Record, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let m = v.as_object().ok_or("record is not an object")?;
    let mut sketch = Sketch::default();
    for (i, p) in get(m, "sketch")?.as_array().ok_or("sketch")?.iter().enumerate() {
        let a = p.as_array().ok_or("sketch entry")?;
        if i >= sketch.keys.len() || a.len() != 2 {
            return Err("bad sketch".into());
        }
        sketch.keys[i] = a[0].as_i64().ok_or("sketch key")? as i32;
        sketch.counts[i] = a[1].as_u64().ok_or("sketch count")? as u32;
        sketch.len += 1;
    }
    Ok(Record {
        kind: RecordKind::from_name(get_str(m, "kind")?).ok_or("kind")?,
        series: get_u64(m, "series")?,
        t_first_ns: get_i64(m, "t_first_ns")?,
        t_last_ns: get_i64(m, "t_last_ns")?,
        event_ns: get_i64(m, "event_ns")?,
        value: get_f64(m, "value")?,
        count: get_u64(m, "count")? as u32,
        sum: get_f64(m, "sum")?,
        min: get_f64(m, "min")?,
        max: get_f64(m, "max")?,
        sketch,
        verdict: Verdict {
            confidence: get_u64(m, "confidence")? as u8,
            action: Action::from_name(get_str(m, "action")?).ok_or("action")?,
            flags: get_u64(m, "flags")? as u16,
            suppressed: get_u64(m, "suppressed")? as u32,
            lag_ms: get_u64(m, "lag_ms")? as u32,
            format_version: get_u64(m, "format_version")? as u8,
            rung: Rung::from_name(get_str(m, "rung")?).ok_or("rung")?,
            threshold_version: get_u64(m, "threshold_version")? as u16,
        },
    })
}

/// f64 equality by bit pattern, all NaNs equal (ADR 4).
pub fn f64_same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

/// Field-by-field record comparison. Returns the name of the first differing field.
pub fn record_diff(a: &Record, b: &Record) -> Option<&'static str> {
    if a.kind != b.kind {
        return Some("kind");
    }
    if a.series != b.series {
        return Some("series");
    }
    if a.t_first_ns != b.t_first_ns {
        return Some("t_first_ns");
    }
    if a.t_last_ns != b.t_last_ns {
        return Some("t_last_ns");
    }
    if a.event_ns != b.event_ns {
        return Some("event_ns");
    }
    if !f64_same(a.value, b.value) {
        return Some("value");
    }
    if a.count != b.count {
        return Some("count");
    }
    if !f64_same(a.sum, b.sum) {
        return Some("sum");
    }
    if !f64_same(a.min, b.min) {
        return Some("min");
    }
    if !f64_same(a.max, b.max) {
        return Some("max");
    }
    if a.sketch != b.sketch {
        return Some("sketch");
    }
    if a.verdict != b.verdict {
        return Some("verdict");
    }
    None
}

/// Run the reference hot path over an input stream (the corpus runner, SPEC.md 7.3).
pub fn run_stream<'a, I: IntoIterator<Item = &'a InputLine>>(lines: I) -> Result<Vec<Record>, String> {
    let mut out: Vec<Record> = Vec::new();
    let mut filter: Option<Filter> = None;
    let mut sink = |r: &Record| out.push(*r);
    for l in lines {
        match l {
            InputLine::Table { table, max_series } => match filter.as_mut() {
                None => filter = Some(Filter::new(*table, *max_series as usize)),
                Some(f) => f.set_table(*table),
            },
            InputLine::Series { id, cfg, .. } => {
                let f = filter.as_mut().ok_or("series before table")?;
                f.register(*id, *cfg);
            }
            InputLine::Sample(s) => filter.as_mut().ok_or("sample before table")?.observe(s, &mut sink),
            InputLine::Tick(t) => filter.as_mut().ok_or("tick before table")?.tick(*t, &mut sink),
            InputLine::Flush => filter.as_mut().ok_or("flush before table")?.flush(&mut sink),
        }
    }
    Ok(out)
}

pub fn parse_input(text: &str) -> Result<Vec<InputLine>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| InputLine::parse(l).map_err(|e| format!("line {}: {e}", i + 1)))
        .collect()
}

pub fn parse_records(text: &str) -> Result<Vec<Record>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| parse_record(l).map_err(|e| format!("line {}: {e}", i + 1)))
        .collect()
}

pub fn records_text(rs: &[Record]) -> String {
    let mut s = String::new();
    for r in rs {
        s.push_str(&record_json(r));
        s.push('\n');
    }
    s
}

/// Compare two record lists; Err describes the first divergence.
pub fn compare_records(expected: &[Record], actual: &[Record]) -> Result<(), String> {
    for (i, (e, a)) in expected.iter().zip(actual.iter()).enumerate() {
        if let Some(f) = record_diff(e, a) {
            return Err(format!("record {} differs in {f}:\n  expected {}\n  actual   {}", i + 1, record_json(e), record_json(a)));
        }
    }
    if expected.len() != actual.len() {
        return Err(format!("record count differs: expected {}, actual {}", expected.len(), actual.len()));
    }
    Ok(())
}
