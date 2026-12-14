//! The corpus driver (SPEC.md §8, §9.1): a strict reader for the golden-corpus
//! input stream and the record-emission contract every implementation follows.
//!
//! The driver is implementation-agnostic: it parses `input.jsonl`, runs a hot
//! path over it following the §8 contract, and renders the emitted records in
//! the §9.2 shape. The Rust reference hot path (plausibility-core) is wired in
//! here; the Go port runs the same contract over the same files (ADR 4).
//!
//! Strictness: the corpus is closed — unknown fields are rejected, `series_id`
//! must be a decimal string, values are JSON numbers or the special strings
//! `"NaN"` / `"+Inf"` / `"-Inf"` (SPEC.md §9).

use plausibility_core::{Filter, Payload, Record, RecordKind, Sample, DEFAULT_MAX_SERIES};
use plausibility_sim::output::record_json;
use plausibility_util::json::{self, Json};

/// One parsed input event (SPEC.md §9.1).
#[derive(Debug, Clone)]
pub enum InputEvent {
    Sample(Sample),
    Tick { now_ns: i64 },
    Flush { now_ns: i64 },
}

/// Parse one line of `input.jsonl` strictly.
pub fn parse_input_line(line: &str) -> Result<InputEvent, String> {
    let v = json::parse(line).map_err(|e| format!("{} at offset {}", e.msg, e.offset))?;
    let obj = match &v {
        Json::Object(_) => &v,
        _ => return Err("input line: expected a JSON object".into()),
    };
    let ty = obj
        .get("type")
        .and_then(|x| x.as_str())
        .ok_or("input line: missing or non-string `type`")?;
    match ty {
        "sample" => parse_sample(obj),
        "tick" | "flush" => {
            reject_unknown(obj, &["type", "now_ns"])?;
            let now_ns = read_i64(obj, "now_ns")?;
            if ty == "tick" {
                Ok(InputEvent::Tick { now_ns })
            } else {
                Ok(InputEvent::Flush { now_ns })
            }
        }
        other => Err(format!("input line: unknown event type `{other}`")),
    }
}

/// Parse a whole `input.jsonl` document (newline-separated, no trailing blank
/// lines required).
pub fn parse_input(text: &str) -> Result<Vec<InputEvent>, String> {
    let mut events = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            return Err(format!("input line {}: blank line", i + 1));
        }
        events.push(parse_input_line(line).map_err(|e| format!("input line {}: {e}", i + 1))?);
    }
    Ok(events)
}

const SAMPLE_FIELDS: [&str; 6] = [
    "type",
    "series_id",
    "event_time_ns",
    "arrival_time_ns",
    "value",
    "seq",
];

/// The corpus is closed (SPEC.md §9.1): reject unknown fields.
fn reject_unknown(obj: &Json, allowed: &[&str]) -> Result<(), String> {
    if let Json::Object(kv) = obj {
        for (k, _) in kv {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("input line: unknown field `{k}`"));
            }
        }
    }
    Ok(())
}

fn parse_sample(obj: &Json) -> Result<InputEvent, String> {
    reject_unknown(obj, &SAMPLE_FIELDS)?;
    let series_id = obj
        .get("series_id")
        .and_then(|x| x.as_str())
        .ok_or("input line: `series_id` must be a decimal string")?;
    let series_id: u64 = series_id
        .parse()
        .map_err(|_| format!("input line: `series_id` `{series_id}` is not a decimal u64"))?;
    let event_time_ns = read_i64(obj, "event_time_ns")?;
    let arrival_time_ns = read_i64(obj, "arrival_time_ns")?;
    let value = obj
        .get("value")
        .and_then(read_value)
        .ok_or("input line: `value` must be a number or \"NaN\"/\"+Inf\"/\"-Inf\"")?;
    let seq = match obj.get("seq") {
        None => None,
        Some(j) => {
            let n = j
                .as_u64()
                .ok_or("input line: `seq` must be a non-negative integer")?;
            Some(n)
        }
    };
    Ok(InputEvent::Sample(Sample {
        series_id,
        event_time_ns,
        arrival_time_ns,
        value,
        seq,
    }))
}

/// §9 value encoding: JSON numbers round correctly to the nearest double; the
/// special strings map to the corresponding specials.
fn read_value(j: &Json) -> Option<f64> {
    match j {
        Json::F64(v) => Some(*v),
        Json::I64(v) => Some(*v as f64),
        Json::U64(v) => Some(*v as f64),
        Json::Str(s) => match s.as_str() {
            "NaN" => Some(f64::NAN),
            "+Inf" => Some(f64::INFINITY),
            "-Inf" => Some(f64::NEG_INFINITY),
            _ => None, // numbers-as-strings are not part of the closed corpus
        },
        _ => None,
    }
}

fn read_i64(obj: &Json, key: &str) -> Result<i64, String> {
    obj.get(key)
        .and_then(|j| j.as_i64())
        .ok_or_else(|| format!("input line: `{key}` must be a JSON integer"))
}

/// Run the §8 driver contract over parsed events with the Rust reference hot
/// path, returning every emitted record in emission order.
pub fn run_driver(table: &plausibility_core::ThresholdTable, events: &[InputEvent]) -> Vec<Record> {
    let mut filter = Filter::new(table.clone(), DEFAULT_MAX_SERIES);
    let mut records = Vec::new();
    for ev in events {
        match ev {
            InputEvent::Sample(s) => {
                let obs = filter.observe(s);
                if let Some(rec) = filter.take_pending() {
                    records.push(rec);
                }
                if obs.emit {
                    records.push(Record {
                        kind: RecordKind::Sample,
                        series_id: s.series_id,
                        verdict: obs.verdict,
                        payload: Payload::Sample {
                            value: s.value,
                            event_time_ns: s.event_time_ns,
                            arrival_time_ns: s.arrival_time_ns,
                            seq: s.seq,
                        },
                    });
                }
            }
            InputEvent::Tick { now_ns } => records.extend(filter.tick(*now_ns)),
            InputEvent::Flush { .. } => records.extend(filter.flush()),
        }
    }
    // Safety net for streams not ending in a flush event (a second flush is a
    // no-op when the stream already ended with one).
    records.extend(filter.flush());
    records
}

/// Render driver output as `expected.jsonl` (§9.2 shape, canonical JSON Lines).
pub fn driver_jsonl(records: &[Record]) -> String {
    let mut s = String::new();
    for rec in records {
        s.push_str(&record_json(rec).to_string_canonical());
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_event_kinds() {
        let text = concat!(
            r#"{"type":"sample","series_id":"5","event_time_ns":1000,"arrival_time_ns":1000,"value":1.5,"seq":7}"#,
            "\n",
            r#"{"type":"sample","series_id":"5","event_time_ns":2000,"arrival_time_ns":2000,"value":"NaN"}"#,
            "\n",
            r#"{"type":"tick","now_ns":3000}"#,
            "\n",
            r#"{"type":"flush","now_ns":9000}"#,
        );
        let events = parse_input(text).unwrap();
        assert_eq!(events.len(), 4);
        match &events[0] {
            InputEvent::Sample(s) => {
                assert_eq!(s.series_id, 5);
                assert_eq!(s.value, 1.5);
                assert_eq!(s.seq, Some(7));
            }
            _ => panic!("expected sample"),
        }
        match &events[1] {
            InputEvent::Sample(s) => assert!(s.value.is_nan()),
            _ => panic!("expected sample"),
        }
        assert!(matches!(events[2], InputEvent::Tick { now_ns: 3000 }));
        assert!(matches!(events[3], InputEvent::Flush { now_ns: 9000 }));
    }

    #[test]
    fn rejects_unknown_fields_and_bad_types() {
        assert!(parse_input_line(r#"{"type":"tick","now_ns":1,"extra":2}"#).is_err());
        assert!(parse_input_line(
            r#"{"type":"sample","series_id":5,"event_time_ns":1,"arrival_time_ns":1,"value":1.0}"#
        )
        .is_err());
        assert!(parse_input_line(r#"{"type":"sample","series_id":"5","event_time_ns":1,"arrival_time_ns":1,"value":"1.5"}"#).is_err());
        assert!(parse_input_line(r#"{"type":"bogus"}"#).is_err());
        assert!(parse_input_line(r#"{"type":"tick"}"#).is_err());
    }

    #[test]
    fn driver_emits_sample_records_at_rung_zero() {
        let table = plausibility_core::ThresholdTable::default();
        let events = parse_input(
            r#"{"type":"sample","series_id":"1","event_time_ns":0,"arrival_time_ns":0,"value":1.0}
{"type":"flush","now_ns":1000}"#,
        )
        .unwrap();
        let records = run_driver(&table, &events);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, RecordKind::Sample);
        let text = driver_jsonl(&records);
        assert!(text.contains("\"kind\":\"sample\""));
        assert!(text.contains("\"action\":\"pass\""));
    }
}
