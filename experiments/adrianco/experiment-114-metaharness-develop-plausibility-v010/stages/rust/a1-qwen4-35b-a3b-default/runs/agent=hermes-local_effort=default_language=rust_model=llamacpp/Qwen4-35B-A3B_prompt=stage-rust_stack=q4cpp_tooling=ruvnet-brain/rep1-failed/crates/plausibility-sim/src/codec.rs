//! JSON Lines codecs for the input stream, output records and ground truth (SPEC.md section 7, ADR 4).

use crate::generate::{Injection, Input};
use plausibility_core::table::{Entry, TableSpec};
use plausibility_core::verdict::Verdict;
use plausibility_core::{EngineConfig, Kind, Record, Sample, SeriesConfig};
use serde_json::Value;
use std::fmt::Write as _;

/// Floats as JSON numbers, or the strings for non-finite values. Rust's `Debug` for `f64`
/// gives the shortest round-tripping form, which is valid JSON (`1.0`, `1e300`, `-0.0`).
pub fn fmt_f64(v: f64) -> String {
    if v.is_nan() {
        "\"NaN\"".to_string()
    } else if v == f64::INFINITY {
        "\"+Inf\"".to_string()
    } else if v == f64::NEG_INFINITY {
        "\"-Inf\"".to_string()
    } else {
        format!("{v:?}")
    }
}

fn fmt_cfg(c: &SeriesConfig) -> String {
    format!(
        "{{\"expected_interval_ns\":{},\"stale_factor\":{},\"infrequent_factor\":{},\"min\":{},\"max\":{},\"nonneg\":{},\"counter\":{},\"max_step\":{},\"max_lag_ns\":{},\"budget\":{},\"sample_keep\":{}}}",
        c.expected_interval_ns,
        c.stale_factor,
        c.infrequent_factor,
        fmt_f64(c.min),
        fmt_f64(c.max),
        c.nonneg,
        c.counter,
        fmt_f64(c.max_step),
        c.max_lag_ns,
        c.budget,
        c.sample_keep
    )
}

pub fn encode_input(input: &Input) -> String {
    match input {
        Input::Config(e) => format!(
            "{{\"type\":\"config\",\"window_ns\":{},\"global_budget\":{},\"max_series\":{}}}",
            e.window_ns, e.global_budget, e.max_series
        ),
        Input::Table(t) => encode_table(t),
        Input::Sample(s, version) => format!(
            "{{\"type\":\"sample\",\"series\":{},\"seq\":{},\"event_ns\":{},\"arrival_ns\":{},\"value\":{},\"agent_version\":{}}}",
            s.series,
            s.seq,
            s.event_ns,
            s.arrival_ns,
            fmt_f64(s.value),
            version
        ),
        Input::Tick(t) => format!("{{\"type\":\"tick\",\"now_ns\":{t}}}"),
        Input::Retire(id) => format!("{{\"type\":\"retire\",\"series\":{id}}}"),
        Input::Flush => "{\"type\":\"flush\"}".to_string(),
    }
}

fn encode_table(t: &TableSpec) -> String {
    let mut s = String::new();
    let until = match t.cold_valid_until_ns {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    };
    let _ = write!(
        s,
        "{{\"type\":\"table\",\"version\":{},\"cold_valid_until_ns\":{until},",
        t.version
    );
    let _ = write!(s, "\"default\":{},", fmt_cfg(&t.default));
    let classes: Vec<String> = t.classes.iter().map(fmt_cfg).collect();
    let _ = write!(s, "\"classes\":[{}],", classes.join(","));
    let series: Vec<String> = t
        .series
        .iter()
        .map(|(id, e)| match e {
            Entry::Config(c) => format!("\"{id}\":{{\"config\":{}}}", fmt_cfg(c)),
            Entry::Class(i) => format!("\"{id}\":{{\"class\":{i}}}"),
        })
        .collect();
    let _ = write!(s, "\"series\":{{{}}},", series.join(","));
    let clusters: Vec<String> = t
        .clusters
        .iter()
        .map(|(id, c)| format!("\"{id}\":{c}"))
        .collect();
    let _ = write!(s, "\"clusters\":{{{}}},", clusters.join(","));
    let cold: Vec<String> = t
        .cold_flags
        .iter()
        .map(|(id, f)| format!("\"{id}\":{f}"))
        .collect();
    let _ = write!(s, "\"cold_flags\":{{{}}}}}", cold.join(","));
    s
}

pub fn encode_record(r: &Record) -> String {
    let wire: String = r
        .verdict
        .to_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    // Summary records carry their value sketch (SPEC 5.3): only the non-zero buckets, in
    // ascending bucket order, as [[bucket,count],...]. Other kinds omit the field entirely.
    // The comma after "sum" is hardcoded in the format string, so a present sketch is
    // `"sketch":[...],` (no leading comma, trailing comma) and an absent sketch is empty.
    let sketch = if r.kind == Kind::Summary {
        let mut s = String::from("\"sketch\":[");
        let mut first = true;
        for (i, &c) in r.sketch.counts.iter().enumerate() {
            if c != 0 {
                if !first {
                    s.push(',');
                }
                first = false;
                let _ = write!(s, "[{i},{c}]");
            }
        }
        s.push(']');
        s.push(',');
        s
    } else {
        String::new()
    };
    format!(
        "{{\"kind\":\"{}\",\"series\":{},\"seq_first\":{},\"seq_last\":{},\"t_first_ns\":{},\"t_last_ns\":{},\"value\":{},\"min\":{},\"max\":{},\"sum\":{},{}\"verdict\":{{\"confidence\":{},\"action\":{},\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\"format_version\":{},\"rung\":{},\"threshold_version\":{}}},\"wire\":\"{}\"}}",
        r.kind.as_str(),
        r.series,
        r.seq_first,
        r.seq_last,
        r.t_first_ns,
        r.t_last_ns,
        fmt_f64(r.value),
        fmt_f64(r.min),
        fmt_f64(r.max),
        fmt_f64(r.sum),
        sketch,
        r.verdict.confidence,
        r.verdict.action,
        r.verdict.flags,
        r.verdict.suppressed,
        r.verdict.lag_ms,
        r.verdict.format_version,
        r.verdict.rung,
        r.verdict.threshold_version,
        wire
    )
}

pub fn encode_truth(t: &Injection) -> String {
    let series: Vec<String> = t.series.iter().map(|s| s.to_string()).collect();
    format!(
        "{{\"type\":\"injection\",\"id\":{},\"hazard\":{},\"series\":[{}],\"start_ns\":{},\"end_ns\":{},\"derived\":{},\"expected_interval_ns\":{}}}",
        t.id,
        t.hazard,
        series.join(","),
        t.start_ns,
        t.end_ns,
        t.derived,
        t.expected_interval_ns
    )
}

// ---- decoding ----

fn num_f64(v: &Value, key: &str) -> Result<f64, String> {
    match v {
        Value::Number(n) => n.as_f64().ok_or_else(|| format!("{key}: not a float")),
        Value::String(s) => match s.as_str() {
            "NaN" => Ok(f64::NAN),
            "+Inf" | "Inf" | "+Infinity" => Ok(f64::INFINITY),
            "-Inf" | "-Infinity" => Ok(f64::NEG_INFINITY),
            other => other
                .parse::<f64>()
                .map_err(|_| format!("{key}: bad float {other:?}")),
        },
        _ => Err(format!("{key}: expected a number")),
    }
}

fn id_u64(v: &Value, key: &str) -> Result<u64, String> {
    match v {
        Value::Number(n) => n
            .as_u64()
            .ok_or_else(|| format!("{key}: not an unsigned integer")),
        Value::String(s) => s.parse::<u64>().map_err(|_| format!("{key}: bad id {s:?}")),
        _ => Err(format!("{key}: expected an id")),
    }
}

fn int_i64(v: &Value, key: &str) -> Result<i64, String> {
    v.as_i64()
        .ok_or_else(|| format!("{key}: expected an integer"))
}

fn get<'a>(obj: &'a Value, key: &str) -> Result<&'a Value, String> {
    obj.get(key).ok_or_else(|| format!("missing field {key}"))
}

/// The optional `"sketch"` field: an array of `[bucket, count]` integer pairs, absent (or
/// null) for records that carry no sketch.
fn decode_sketch(v: &Value) -> Result<Vec<(u32, u32)>, String> {
    match v.get("sketch") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .enumerate()
            .map(|(n, e)| {
                let pair = e
                    .as_array()
                    .ok_or_else(|| format!("sketch[{n}]: expected [bucket,count]"))?;
                if pair.len() != 2 {
                    return Err(format!("sketch[{n}]: expected 2 elements"));
                }
                let bucket = u32::try_from(pair[0].as_u64().ok_or("sketch bucket")?)
                    .map_err(|_| "sketch bucket out of u32 range")?;
                let count = u32::try_from(pair[1].as_u64().ok_or("sketch count")?)
                    .map_err(|_| "sketch count out of u32 range")?;
                Ok((bucket, count))
            })
            .collect(),
        Some(_) => Err("sketch: expected an array".to_string()),
    }
}

fn opt_f64(obj: &Value, key: &str, default: f64) -> Result<f64, String> {
    match obj.get(key) {
        Some(v) => num_f64(v, key),
        None => Ok(default),
    }
}

fn opt_i64(obj: &Value, key: &str, default: i64) -> Result<i64, String> {
    match obj.get(key) {
        Some(v) => int_i64(v, key),
        None => Ok(default),
    }
}

fn opt_u32(obj: &Value, key: &str, default: u32) -> Result<u32, String> {
    match obj.get(key) {
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| format!("{key}: expected an unsigned integer"))?;
            u32::try_from(n).map_err(|_| format!("{key}: out of u32 range"))
        }
        None => Ok(default),
    }
}

fn opt_bool(obj: &Value, key: &str, default: bool) -> Result<bool, String> {
    match obj.get(key) {
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("{key}: expected a boolean")),
        None => Ok(default),
    }
}

fn decode_cfg(v: &Value) -> Result<SeriesConfig, String> {
    let d = SeriesConfig::default();
    Ok(SeriesConfig {
        expected_interval_ns: opt_i64(v, "expected_interval_ns", d.expected_interval_ns)?,
        stale_factor: opt_u32(v, "stale_factor", d.stale_factor)?,
        infrequent_factor: opt_u32(v, "infrequent_factor", d.infrequent_factor)?,
        min: opt_f64(v, "min", d.min)?,
        max: opt_f64(v, "max", d.max)?,
        nonneg: opt_bool(v, "nonneg", d.nonneg)?,
        counter: opt_bool(v, "counter", d.counter)?,
        max_step: opt_f64(v, "max_step", d.max_step)?,
        max_lag_ns: opt_i64(v, "max_lag_ns", d.max_lag_ns)?,
        budget: opt_u32(v, "budget", d.budget)?,
        sample_keep: opt_u32(v, "sample_keep", d.sample_keep)?,
    })
}

pub fn decode_input(line: &str) -> Result<Input, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let kind = get(&v, "type")?.as_str().ok_or("type must be a string")?;
    match kind {
        "config" => Ok(Input::Config(EngineConfig {
            window_ns: int_i64(get(&v, "window_ns")?, "window_ns")?,
            global_budget: opt_u32(&v, "global_budget", 1000)?,
            max_series: usize::try_from(id_u64(get(&v, "max_series")?, "max_series")?)
                .map_err(|_| "max_series")?,
        })),
        "table" => {
            let version = opt_u32(&v, "version", 0)?;
            let version = u16::try_from(version).map_err(|_| "table version out of u16 range")?;
            let cold_valid_until_ns = match v.get("cold_valid_until_ns") {
                None | Some(Value::Null) => None,
                Some(x) => Some(int_i64(x, "cold_valid_until_ns")?),
            };
            let default = match v.get("default") {
                Some(d) => decode_cfg(d)?,
                None => SeriesConfig::default(),
            };
            let classes = match v.get("classes") {
                Some(Value::Array(a)) => a.iter().map(decode_cfg).collect::<Result<Vec<_>, _>>()?,
                _ => Vec::new(),
            };
            let mut series = Vec::new();
            if let Some(Value::Object(m)) = v.get("series") {
                for (k, e) in m {
                    let id: u64 = k.parse().map_err(|_| format!("series key {k:?}"))?;
                    let entry = if let Some(c) = e.get("config") {
                        Entry::Config(decode_cfg(c)?)
                    } else if let Some(i) = e.get("class") {
                        Entry::Class(i.as_u64().ok_or("class index")? as usize)
                    } else {
                        return Err(format!("series {id}: needs config or class"));
                    };
                    series.push((id, entry));
                }
            }
            let mut clusters = Vec::new();
            if let Some(Value::Object(m)) = v.get("clusters") {
                for (k, c) in m {
                    let id: u64 = k.parse().map_err(|_| format!("cluster key {k:?}"))?;
                    let n = c.as_u64().ok_or("cluster value must be an integer")?;
                    clusters.push((
                        id,
                        u32::try_from(n).map_err(|_| "cluster value out of u32 range")?,
                    ));
                }
            }
            let mut cold_flags = Vec::new();
            if let Some(Value::Object(m)) = v.get("cold_flags") {
                for (k, f) in m {
                    let id: u64 = k.parse().map_err(|_| format!("cold key {k:?}"))?;
                    let bits = f.as_u64().ok_or("cold flags")?;
                    cold_flags.push((
                        id,
                        u16::try_from(bits).map_err(|_| "cold flags out of u16 range")?,
                    ));
                }
            }
            // Sort for a canonical order; the table is order-independent.
            series.sort_by_key(|(id, _)| *id);
            clusters.sort_by_key(|(id, _)| *id);
            cold_flags.sort_by_key(|(id, _)| *id);
            Ok(Input::Table(TableSpec {
                version,
                cold_valid_until_ns,
                default,
                classes,
                series,
                clusters,
                cold_flags,
            }))
        }
        "sample" => {
            let s = Sample {
                series: id_u64(get(&v, "series")?, "series")?,
                seq: id_u64(get(&v, "seq")?, "seq")?,
                event_ns: int_i64(get(&v, "event_ns")?, "event_ns")?,
                arrival_ns: int_i64(get(&v, "arrival_ns")?, "arrival_ns")?,
                value: num_f64(get(&v, "value")?, "value")?,
            };
            Ok(Input::Sample(s, opt_u32(&v, "agent_version", 1)?))
        }
        "tick" => Ok(Input::Tick(int_i64(get(&v, "now_ns")?, "now_ns")?)),
        "retire" => Ok(Input::Retire(id_u64(get(&v, "series")?, "series")?)),
        "flush" => Ok(Input::Flush),
        other => Err(format!("unknown input record type {other:?}")),
    }
}

/// An output record as read back from a file, for the scorer and for conformance checks.
#[derive(Clone, Debug, PartialEq)]
pub struct OutRecord {
    pub kind: String,
    pub series: u64,
    pub seq_first: u64,
    pub seq_last: u64,
    pub t_first_ns: i64,
    pub t_last_ns: i64,
    pub value: f64,
    /// Sparse value sketch of a summary record: `(bucket, count)` pairs in ascending bucket
    /// order, non-zero counts only. Empty for every other kind.
    pub sketch: Vec<(u32, u32)>,
    pub verdict: Verdict,
    pub wire: String,
}

impl OutRecord {
    pub fn count(&self) -> u64 {
        1 + self.verdict.suppressed as u64
    }
}

pub fn decode_record(line: &str) -> Result<OutRecord, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    let vd = get(&v, "verdict")?;
    let verdict = Verdict {
        confidence: u8::try_from(opt_u32(vd, "confidence", 0)?).map_err(|_| "confidence")?,
        action: u8::try_from(opt_u32(vd, "action", 0)?).map_err(|_| "action")?,
        flags: u16::try_from(opt_u32(vd, "flags", 0)?).map_err(|_| "flags")?,
        suppressed: opt_u32(vd, "suppressed", 0)?,
        lag_ms: opt_u32(vd, "lag_ms", 0)?,
        format_version: u8::try_from(opt_u32(vd, "format_version", 1)?)
            .map_err(|_| "format_version")?,
        rung: u8::try_from(opt_u32(vd, "rung", 0)?).map_err(|_| "rung")?,
        threshold_version: u16::try_from(opt_u32(vd, "threshold_version", 0)?)
            .map_err(|_| "threshold_version")?,
    };
    Ok(OutRecord {
        kind: get(&v, "kind")?.as_str().ok_or("kind")?.to_string(),
        series: id_u64(get(&v, "series")?, "series")?,
        seq_first: id_u64(get(&v, "seq_first")?, "seq_first")?,
        seq_last: id_u64(get(&v, "seq_last")?, "seq_last")?,
        t_first_ns: int_i64(get(&v, "t_first_ns")?, "t_first_ns")?,
        t_last_ns: int_i64(get(&v, "t_last_ns")?, "t_last_ns")?,
        value: num_f64(get(&v, "value")?, "value")?,
        sketch: decode_sketch(&v)?,
        verdict,
        wire: get(&v, "wire")?.as_str().unwrap_or_default().to_string(),
    })
}

/// Parses a ground-truth line.
pub fn decode_truth(line: &str) -> Result<Injection, String> {
    let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
    if get(&v, "type")?.as_str() != Some("injection") {
        return Err("not an injection record".into());
    }
    let series = get(&v, "series")?
        .as_array()
        .ok_or("series must be an array")?
        .iter()
        .map(|s| id_u64(s, "series"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Injection {
        id: opt_u32(&v, "id", 0)? as usize,
        hazard: u8::try_from(opt_u32(&v, "hazard", 0)?).map_err(|_| "hazard")?,
        series,
        start_ns: int_i64(get(&v, "start_ns")?, "start_ns")?,
        end_ns: int_i64(get(&v, "end_ns")?, "end_ns")?,
        derived: opt_bool(&v, "derived", false)?,
        expected_interval_ns: int_i64(get(&v, "expected_interval_ns")?, "expected_interval_ns")?,
    })
}

/// The output kinds the scorer distinguishes.
pub fn is_missing(r: &OutRecord) -> bool {
    r.kind == Kind::Missing.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_round_trip_through_the_codec() {
        for v in [
            0.0,
            -0.0,
            1.5,
            1e300,
            5e-324,
            f64::MAX,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            let text = fmt_f64(v);
            let parsed: Value = serde_json::from_str(&format!("[{text}]")).unwrap();
            let back = num_f64(&parsed[0], "v").unwrap();
            assert_eq!(back.to_bits(), v.to_bits(), "{text}");
        }
    }

    #[test]
    fn sample_and_table_lines_decode_to_what_was_encoded() {
        let s = Input::Sample(
            Sample {
                series: 9_007_199_254_740_993,
                seq: 4,
                event_ns: -5,
                arrival_ns: 7,
                value: f64::NAN,
            },
            2,
        );
        let line = encode_input(&s);
        match decode_input(&line).unwrap() {
            Input::Sample(d, v) => {
                assert_eq!(d.series, 9_007_199_254_740_993);
                assert!(d.value.is_nan());
                assert_eq!(v, 2);
            }
            other => panic!("{other:?}"),
        }
        let t = TableSpec {
            version: 3,
            cold_valid_until_ns: Some(10),
            classes: vec![SeriesConfig {
                budget: 9,
                ..SeriesConfig::default()
            }],
            series: vec![
                (1, Entry::Class(0)),
                (
                    2,
                    Entry::Config(SeriesConfig {
                        max: 5.0,
                        ..SeriesConfig::default()
                    }),
                ),
            ],
            clusters: vec![(1, 4), (2, 4)],
            cold_flags: vec![(2, 0x0204)],
            ..TableSpec::default()
        };
        let line = encode_input(&Input::Table(t.clone()));
        assert_eq!(decode_input(&line).unwrap(), Input::Table(t));
    }

    #[test]
    fn records_decode_back_with_their_wire_bytes() {
        use plausibility_core::{Record, Sketch};
        let mut sketch = Sketch::ZERO;
        sketch.add(1.0);
        sketch.add(2.0);
        sketch.add(2.0);
        let r = Record {
            kind: Kind::Summary,
            series: 3,
            seq_first: 1,
            seq_last: 9,
            t_first_ns: 1,
            t_last_ns: 2,
            value: 2.5,
            min: 1.0,
            max: 4.0,
            sum: 10.0,
            sketch,
            verdict: Verdict {
                confidence: 200,
                action: 3,
                flags: 0x0801,
                suppressed: 7,
                lag_ms: 12,
                format_version: 1,
                rung: 2,
                threshold_version: 5,
            },
        };
        let line = encode_record(&r);
        // The sketch is encoded as sparse [bucket,count] pairs in ascending bucket order.
        assert!(
            line.contains(&format!(
                ",\"sketch\":[[{},1],[{},2]]",
                Sketch::bucket_of(1.0).unwrap(),
                Sketch::bucket_of(2.0).unwrap()
            )),
            "{line}"
        );
        let d = decode_record(&line).unwrap();
        assert_eq!(d.kind, "summary");
        assert_eq!(d.verdict, r.verdict);
        assert_eq!(d.count(), 8);
        assert_eq!(
            d.sketch,
            vec![
                (Sketch::bucket_of(1.0).unwrap(), 1),
                (Sketch::bucket_of(2.0).unwrap(), 2)
            ],
            "the sketch round-trips"
        );
        assert_eq!(Verdict::from_bytes(parse_hex(&d.wire)), r.verdict);
        // A record without a sketch field decodes to an empty sketch.
        let mut r2 = r;
        r2.kind = Kind::Sample;
        r2.sketch = Sketch::ZERO;
        let d2 = decode_record(&encode_record(&r2)).unwrap();
        assert!(d2.sketch.is_empty());
    }

    fn parse_hex(s: &str) -> [u8; 16] {
        let mut out = [0u8; 16];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }
}
