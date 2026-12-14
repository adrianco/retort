//! Output renderers (ADR 12): the hot-path input stream (SPEC.md §9.1), the
//! ground-truth log, the score report, and an OTLP-to-file rendering of the
//! verdicted stream.
//!
//! Number encoding follows SPEC.md §9: JSON numbers, or the strings `"NaN"`,
//! `"+Inf"`, `"-Inf"`; series ids are decimal strings.

use crate::engine::SimOutput;
use crate::scenario::Scenario;
use crate::scorer::{run_filter_records, ScoreReport};
use plausibility_core::{action_name, Payload, Record};
use plausibility_util::json::Json;

/// Encode an f64 per SPEC.md §9 (finite → number, else special string).
pub fn value_json(v: f64) -> Json {
    if v.is_nan() {
        Json::Str("NaN".into())
    } else if v.is_infinite() {
        Json::Str(if v > 0.0 {
            "+Inf".into()
        } else {
            "-Inf".into()
        })
    } else {
        Json::F64(v)
    }
}

fn verdict_json(v: &plausibility_core::Verdict) -> Json {
    Json::Object(vec![
        ("confidence".into(), Json::I64(v.confidence as i64)),
        ("action".into(), Json::Str(action_name(v.action).into())),
        ("flags".into(), Json::I64(v.flags as i64)),
        ("suppressed".into(), Json::I64(v.suppressed as i64)),
        ("lag_ms".into(), Json::I64(v.lag_ms as i64)),
        ("format_version".into(), Json::I64(v.format_version as i64)),
        ("rung".into(), Json::I64(v.rung as i64)),
        (
            "threshold_version".into(),
            Json::I64(v.threshold_version as i64),
        ),
    ])
}

/// The hot-path input stream as JSON Lines (SPEC.md §9.1).
pub fn input_stream_jsonl(out: &SimOutput) -> String {
    let mut s = String::new();
    for ev in &out.events {
        let line = match ev {
            crate::engine::SimEvent::Sample(s) => {
                let mut obj = vec![
                    ("type".to_string(), Json::Str("sample".into())),
                    ("series_id".to_string(), Json::Str(s.series_id.to_string())),
                    ("event_time_ns".to_string(), Json::I64(s.event_time_ns)),
                    ("arrival_time_ns".to_string(), Json::I64(s.arrival_time_ns)),
                    ("value".to_string(), value_json(s.value)),
                ];
                if let Some(seq) = s.seq {
                    obj.push(("seq".to_string(), Json::U64(seq)));
                }
                Json::Object(obj)
            }
            crate::engine::SimEvent::Tick { now_ns } => Json::Object(vec![
                ("type".to_string(), Json::Str("tick".into())),
                ("now_ns".to_string(), Json::I64(*now_ns)),
            ]),
            crate::engine::SimEvent::Flush { now_ns } => Json::Object(vec![
                ("type".to_string(), Json::Str("flush".into())),
                ("now_ns".to_string(), Json::I64(*now_ns)),
            ]),
        };
        s.push_str(&line.to_string_canonical());
        s.push('\n');
    }
    s
}

/// The ground-truth log as JSON Lines (ADR 12).
pub fn ground_truth_jsonl(out: &SimOutput) -> String {
    let mut s = String::new();
    for gt in &out.ground_truth {
        let line = Json::Object(vec![
            ("hazard".to_string(), Json::Str(gt.hazard.name().into())),
            (
                "series_ids".to_string(),
                Json::Array(
                    gt.series_ids
                        .iter()
                        .map(|id| Json::Str(id.to_string()))
                        .collect(),
                ),
            ),
            (
                "signals".to_string(),
                Json::Array(
                    gt.signal_names
                        .iter()
                        .map(|n| Json::Str(n.clone()))
                        .collect(),
                ),
            ),
            ("start_ns".to_string(), Json::I64(gt.start_ns)),
            ("end_ns".to_string(), Json::I64(gt.end_ns)),
            ("derived".to_string(), Json::Bool(gt.derived)),
        ]);
        s.push_str(&line.to_string_canonical());
        s.push('\n');
    }
    s
}

/// Render one record as JSON (the §9.2 expected-output shape).
pub fn record_json(rec: &Record) -> Json {
    let mut obj = vec![
        ("kind".to_string(), Json::Str(rec.kind.name().into())),
        (
            "series_id".to_string(),
            Json::Str(rec.series_id.to_string()),
        ),
        ("verdict".to_string(), verdict_json(&rec.verdict)),
    ];
    match rec.payload {
        Payload::Sample {
            value,
            event_time_ns,
            arrival_time_ns,
            seq,
        } => {
            obj.push(("value".to_string(), value_json(value)));
            obj.push(("event_time_ns".to_string(), Json::I64(event_time_ns)));
            obj.push(("arrival_time_ns".to_string(), Json::I64(arrival_time_ns)));
            if let Some(seq) = seq {
                obj.push(("seq".to_string(), Json::U64(seq)));
            }
        }
        Payload::Run {
            value,
            count,
            first_event_ns,
            last_event_ns,
            first_arrival_ns,
            last_arrival_ns,
        } => {
            obj.push(("value".to_string(), value_json(value)));
            obj.push(("count".to_string(), Json::I64(count as i64)));
            obj.push(("first_event_ns".to_string(), Json::I64(first_event_ns)));
            obj.push(("last_event_ns".to_string(), Json::I64(last_event_ns)));
            obj.push(("first_arrival_ns".to_string(), Json::I64(first_arrival_ns)));
            obj.push(("last_arrival_ns".to_string(), Json::I64(last_arrival_ns)));
        }
        Payload::Summary {
            count,
            sum,
            min,
            max,
            last,
            window_start_ns,
            window_end_ns,
            first_arrival_ns,
            last_arrival_ns,
            sketch,
        } => {
            obj.push(("count".to_string(), Json::I64(count as i64)));
            obj.push(("sum".to_string(), value_json(sum)));
            obj.push(("min".to_string(), value_json(min)));
            obj.push(("max".to_string(), value_json(max)));
            obj.push(("last".to_string(), value_json(last)));
            obj.push(("window_start_ns".to_string(), Json::I64(window_start_ns)));
            obj.push(("window_end_ns".to_string(), Json::I64(window_end_ns)));
            obj.push(("first_arrival_ns".to_string(), Json::I64(first_arrival_ns)));
            obj.push(("last_arrival_ns".to_string(), Json::I64(last_arrival_ns)));
            let buckets: Vec<Json> = sketch
                .iter()
                .enumerate()
                .filter(|(_, c)| **c > 0)
                .map(|(b, c)| Json::Array(vec![Json::I64(b as i64), Json::I64(*c as i64)]))
                .collect();
            obj.push(("sketch".to_string(), Json::Array(buckets)));
        }
        Payload::Missing { deadline_ns } => {
            obj.push(("deadline_ns".to_string(), Json::I64(deadline_ns)));
        }
    }
    Json::Object(obj)
}

/// OTLP-to-file rendering of the verdicted stream: every record the hot path
/// emits, in emission order (the shape the golden corpus `expected.jsonl` uses).
pub fn verdicted_stream_jsonl(scenario: &Scenario, out: &SimOutput) -> String {
    let records = run_filter_records(scenario, out);
    let mut s = String::new();
    for rec in &records {
        s.push_str(&record_json(rec).to_string_canonical());
        s.push('\n');
    }
    s
}

/// The score report as canonical JSON.
pub fn score_report_json(rep: &ScoreReport) -> String {
    let hazards: Vec<Json> = rep
        .hazards
        .iter()
        .map(|h| {
            Json::Object(vec![
                ("hazard".to_string(), Json::Str(h.hazard.name().into())),
                (
                    "hot_path_detectable".to_string(),
                    Json::Bool(h.hazard.hot_path_detectable()),
                ),
                ("injected".to_string(), Json::I64(h.injected as i64)),
                ("detected".to_string(), Json::I64(h.detected as i64)),
                (
                    "detection_rate".to_string(),
                    match h.detection_rate {
                        Some(r) => Json::F64(r),
                        None => Json::Null,
                    },
                ),
                (
                    "min_time_to_detect_ns".to_string(),
                    match h.min_time_to_detect_ns {
                        Some(t) => Json::I64(t),
                        None => Json::Null,
                    },
                ),
            ])
        })
        .collect();
    let obj = Json::Object(vec![
        ("scenario".to_string(), Json::Str(rep.scenario_name.clone())),
        ("seed".to_string(), Json::U64(rep.seed)),
        ("hazards".to_string(), Json::Array(hazards)),
        (
            "false_positive_rate".to_string(),
            Json::F64(rep.false_positive_rate),
        ),
        (
            "false_positive_samples".to_string(),
            Json::U64(rep.false_positive_samples),
        ),
        ("clean_samples".to_string(), Json::U64(rep.clean_samples)),
        (
            "total_records".to_string(),
            Json::I64(rep.total_records as i64),
        ),
        (
            "total_samples_observed".to_string(),
            Json::U64(rep.total_samples_observed),
        ),
        (
            "hot_path_detection_rate".to_string(),
            match rep.hot_path_detection_rate() {
                Some(r) => Json::F64(r),
                None => Json::Null,
            },
        ),
    ]);
    obj.to_string_canonical()
}

/// A human-readable summary of a score report.
pub fn score_report_text(rep: &ScoreReport) -> String {
    let mut s = format!(
        "scenario {} (seed {}): {} records over {} samples\n",
        rep.scenario_name, rep.seed, rep.total_records, rep.total_samples_observed
    );
    for h in &rep.hazards {
        if h.injected == 0 {
            continue;
        }
        let rate = h.detection_rate.unwrap_or(0.0);
        let ttd = h
            .min_time_to_detect_ns
            .map(|t| format!("{}ns", t))
            .unwrap_or_else(|| "-".into());
        s.push_str(&format!(
            "  {:<16} {}/{} detected ({:.0}%)  ttd={}{}\n",
            h.hazard.name(),
            h.detected,
            h.injected,
            rate * 100.0,
            ttd,
            if h.hazard.hot_path_detectable() {
                ""
            } else {
                "  [cold-path hazard]"
            }
        ));
    }
    s.push_str(&format!(
        "  false-positive rate: {:.4}% ({} of {} clean samples)\n",
        rep.false_positive_rate * 100.0,
        rep.false_positive_samples,
        rep.clean_samples
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::run;
    use crate::scenario::parse_scenario;

    const SCEN: &str = r#"
[meta]
name = "out-test"
seed = 2
duration_ns = 1000000000
tick_every_ns = 100000000
[[injection]]
hazard = "corrupted"
signals = ["api.latency.zone-a"]
start_ns = 200000000
end_ns = 600000000
"#;

    #[test]
    fn value_json_specials() {
        assert_eq!(value_json(f64::NAN), Json::Str("NaN".into()));
        assert_eq!(value_json(f64::INFINITY), Json::Str("+Inf".into()));
        assert_eq!(value_json(f64::NEG_INFINITY), Json::Str("-Inf".into()));
        match value_json(1.5) {
            Json::F64(v) => assert_eq!(v, 1.5),
            _ => panic!("expected F64"),
        }
    }

    #[test]
    fn input_stream_is_valid_jsonl() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let text = input_stream_jsonl(&out);
        for line in text.lines() {
            let v = plausibility_util::json::parse(line).unwrap();
            let t = v.get("type").unwrap().as_str().unwrap();
            assert!(t == "sample" || t == "tick" || t == "flush");
        }
        // SPEC.md §8: the stream ends with a flush event.
        let last = plausibility_util::json::parse(text.lines().last().unwrap()).unwrap();
        assert_eq!(last.get("type").unwrap().as_str().unwrap(), "flush");
    }

    #[test]
    fn ground_truth_is_valid_jsonl() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let text = ground_truth_jsonl(&out);
        assert_eq!(text.lines().count(), 1);
        let v = plausibility_util::json::parse(text.lines().next().unwrap()).unwrap();
        assert_eq!(v.get("hazard").unwrap().as_str().unwrap(), "corrupted");
    }

    #[test]
    fn verdicted_stream_and_score_render() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let vt = verdicted_stream_jsonl(&s, &out);
        assert!(!vt.is_empty());
        for line in vt.lines() {
            let v = plausibility_util::json::parse(line).unwrap();
            assert!(v.get("kind").is_some());
            assert!(v.get("verdict").is_some());
        }
        let (_, rep) = crate::scorer::evaluate(&s);
        let jt = score_report_json(&rep);
        let v = plausibility_util::json::parse(&jt).unwrap();
        assert!(v.get("false_positive_rate").is_some());
        let txt = score_report_text(&rep);
        assert!(txt.contains("corrupted"));
    }
}
