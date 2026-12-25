//! Record JSON (expected.jsonl, one per line):
//! {"series":"<dec>","event_ns":i64,"arrival_ns":i64,"action":"pass|annotate|dedup|summarise|sample",
//!  "confidence":u8,"flags":u16,"suppressed":u32,"lag_ms":u32,"rung":u8,"threshold_version":u16,
//!  plus exactly one of: "value": number|"NaN"|"+Inf"|"-Inf"|null (sample/missing; missing uses null),
//!  "run":{"count":u32,"first_event_ns":i64,"last_event_ns":i64} for dedup (dedup also includes "value"),
//!  "summary":{"count":u32,"sum":number,"min":number,"max":number,"last":number,"sketch":[u32,...]} for summarise
//!  (summarise has summary only, no value). Missing records have "value":null.

use crate::json::{format_f64_json, parse, parse_special_f64, Json};
use crate::verdict::{confidence_for_flags, Action};

#[derive(Debug, Clone, PartialEq)]
pub struct RunInfo {
    pub count: u32,
    pub first_event_ns: i64,
    pub last_event_ns: i64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub count: u32,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub last: f64,
    pub sketch: Vec<u32>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum RecordKind {
    /// Sample/missing record. None encodes "value":null (missing).
    Value(Option<f64>),
    Dedup {
        value: f64,
        run: RunInfo,
    },
    Summary(Summary),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub action: Action,
    pub confidence: u8,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub rung: u8,
    pub threshold_version: u16,
    pub kind: RecordKind,
}
impl Record {
    pub fn value_record(
        series: u64,
        event_ns: i64,
        arrival_ns: i64,
        action: Action,
        flags: u16,
        suppressed: u32,
        lag_ms: u32,
        rung: u8,
        tv: u16,
        value: Option<f64>,
    ) -> Self {
        Self {
            series,
            event_ns,
            arrival_ns,
            action,
            confidence: confidence_for_flags(flags),
            flags,
            suppressed,
            lag_ms,
            rung,
            threshold_version: tv,
            kind: RecordKind::Value(value),
        }
    }
}

pub fn record_to_json(r: &Record) -> String {
    let mut s = format!("{{\"series\":\"{}\",\"event_ns\":{},\"arrival_ns\":{},\"action\":\"{}\",\"confidence\":{},\"flags\":{},\"suppressed\":{},\"lag_ms\":{},\"rung\":{},\"threshold_version\":{}",
        r.series, r.event_ns, r.arrival_ns, r.action.as_str(), r.confidence, r.flags, r.suppressed, r.lag_ms, r.rung, r.threshold_version);
    match &r.kind {
        RecordKind::Value(None) => s.push_str(",\"value\":null"),
        RecordKind::Value(Some(v)) => {
            s.push_str(",\"value\":");
            s.push_str(&format_f64_json(*v));
        }
        RecordKind::Dedup { value, run } => {
            s.push_str(",\"value\":");
            s.push_str(&format_f64_json(*value));
            s.push_str(&format!(
                ",\"run\":{{\"count\":{},\"first_event_ns\":{},\"last_event_ns\":{}}}",
                run.count, run.first_event_ns, run.last_event_ns
            ));
        }
        RecordKind::Summary(sum) => {
            let sketch: Vec<String> = sum.sketch.iter().map(|v| v.to_string()).collect();
            s.push_str(&format!(",\"summary\":{{\"count\":{},\"sum\":{},\"min\":{},\"max\":{},\"last\":{},\"sketch\":[{}]}}",
                sum.count, format_f64_json(sum.sum), format_f64_json(sum.min), format_f64_json(sum.max), format_f64_json(sum.last), sketch.join(",")));
        }
    }
    s.push('}');
    s
}

pub fn record_from_json(text: &str) -> Result<Record, String> {
    let j = parse(text)?;
    let series_s = j
        .get("series")
        .and_then(|v| v.as_str())
        .ok_or("record.series must be a decimal string")?;
    let series: u64 = series_s
        .parse()
        .map_err(|_| "record.series must be a decimal u64 string".to_string())?;
    let event_ns = j
        .get("event_ns")
        .and_then(|v| v.as_i64())
        .ok_or("record.event_ns must be an integer")?;
    let arrival_ns = j
        .get("arrival_ns")
        .and_then(|v| v.as_i64())
        .ok_or("record.arrival_ns must be an integer")?;
    let action_s = j
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("record.action must be a string")?;
    let action = Action::from_str(action_s).ok_or(format!("unknown action {action_s}"))?;
    let confidence = j
        .get("confidence")
        .and_then(|v| v.as_u32())
        .map(|v| v as u8)
        .ok_or("record.confidence must be a u32")?;
    let flags = j
        .get("flags")
        .and_then(|v| v.as_u16())
        .ok_or("record.flags must be a u16")?;
    let suppressed = j
        .get("suppressed")
        .and_then(|v| v.as_u32())
        .ok_or("record.suppressed must be a u32")?;
    let lag_ms = j
        .get("lag_ms")
        .and_then(|v| v.as_u32())
        .ok_or("record.lag_ms must be a u32")?;
    let rung = j
        .get("rung")
        .and_then(|v| v.as_u32())
        .map(|v| v as u8)
        .ok_or("record.rung must be a u32")?;
    let threshold_version = j
        .get("threshold_version")
        .and_then(|v| v.as_u16())
        .ok_or("record.threshold_version must be a u16")?;
    let kind = if let Some(run_j) = j.get("run") {
        let value = match j.get("value") {
            Some(v) => {
                parse_special_f64(v).ok_or("dedup record value must be a number/special string")?
            }
            None => return Err("dedup record missing value".into()),
        };
        let run = RunInfo {
            count: run_j
                .get("count")
                .and_then(|v| v.as_u32())
                .ok_or("run.count must be a u32")?,
            first_event_ns: run_j
                .get("first_event_ns")
                .and_then(|v| v.as_i64())
                .ok_or("run.first_event_ns must be an integer")?,
            last_event_ns: run_j
                .get("last_event_ns")
                .and_then(|v| v.as_i64())
                .ok_or("run.last_event_ns must be an integer")?,
        };
        RecordKind::Dedup { value, run }
    } else if let Some(sum_j) = j.get("summary") {
        let mut sketch = Vec::new();
        if let Some(Json::Arr(items)) = sum_j.get("sketch") {
            for it in items {
                sketch.push(it.as_u32().ok_or("sketch entries must be u32")?);
            }
        } else if sum_j.get("sketch").is_some() {
            return Err("summary.sketch must be an array".into());
        }
        RecordKind::Summary(Summary {
            count: sum_j
                .get("count")
                .and_then(|v| v.as_u32())
                .ok_or("summary.count must be a u32")?,
            sum: sum_j
                .get("sum")
                .and_then(parse_special_f64)
                .ok_or("summary.sum must be a number")?,
            min: sum_j
                .get("min")
                .and_then(parse_special_f64)
                .ok_or("summary.min must be a number")?,
            max: sum_j
                .get("max")
                .and_then(parse_special_f64)
                .ok_or("summary.max must be a number")?,
            last: sum_j
                .get("last")
                .and_then(parse_special_f64)
                .ok_or("summary.last must be a number")?,
            sketch,
        })
    } else {
        match j.get("value") {
            None | Some(Json::Null) => RecordKind::Value(None),
            Some(v) => RecordKind::Value(Some(
                parse_special_f64(v)
                    .ok_or("record.value must be a number/special string or null")?,
            )),
        }
    };
    Ok(Record {
        series,
        event_ns,
        arrival_ns,
        action,
        confidence,
        flags,
        suppressed,
        lag_ms,
        rung,
        threshold_version,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_nan_and_big_series() {
        let r = Record::value_record(
            9007199254740993,
            1,
            2,
            Action::Annotate,
            8,
            0,
            0,
            0,
            1,
            Some(f64::NAN),
        );
        let back = record_from_json(&record_to_json(&r)).unwrap();
        assert_eq!(back.series, r.series);
        assert!(matches!(back.kind, RecordKind::Value(Some(v)) if v.is_nan()));
    }
    #[test]
    fn missing_null() {
        let r = Record::value_record(1, 5, 6, Action::Annotate, 1, 0, 0, 0, 1, None);
        assert!(record_to_json(&r).contains("\"value\":null"));
    }
}
