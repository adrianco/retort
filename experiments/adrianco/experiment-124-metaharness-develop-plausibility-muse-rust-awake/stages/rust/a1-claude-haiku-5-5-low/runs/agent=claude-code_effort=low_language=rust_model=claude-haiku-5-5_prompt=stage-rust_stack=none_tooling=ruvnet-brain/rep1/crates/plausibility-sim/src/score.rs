//! Ground-truth scorer (ADR 12). Detection rules are part of the specification;
//! changes to them are ADRs.

use plausibility_core::{record_from_json, record_to_json, Filter, Record, RecordKind, ThresholdTable};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Run the hot path over an input stream and return its output records.
pub fn run_filter(input: &[String]) -> Result<Vec<String>, String> {
    let mut f = Filter::new(64, ThresholdTable::default());
    let mut expected = Vec::new();
    for line in input {
        let mut recs: Vec<Record> = Vec::new();
        f.process_line(line, &mut recs)?;
        for r in &recs {
            expected.push(record_to_json(r));
        }
    }
    Ok(expected)
}

/// ADR 12: a missing record is timed at its deadline (event_ns); others at arrival.
fn record_time(r: &Record) -> i64 {
    match &r.kind {
        RecordKind::Value(None) => r.event_ns,
        _ => r.arrival_ns,
    }
}

/// A dedup run counts if its [first, last] event span intersects the window.
fn in_window(r: &Record, start: i64, end_plus_grace: i64) -> bool {
    if let RecordKind::Dedup { run, .. } = &r.kind {
        return run.first_event_ns <= end_plus_grace && run.last_event_ns >= start;
    }
    let t = record_time(r);
    t >= start && t <= end_plus_grace
}

/// A record accounts for `1 + suppressed` samples (a missing record counts as one).
fn accounted(r: &Record) -> u64 {
    1 + r.suppressed as u64
}

pub fn score(input: &[String], expected: &[String], truth: &[String]) -> Result<Value, String> {
    let mut entries = Vec::new();
    for line in truth {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        entries.push((
            v["hazard"].as_str().unwrap_or("").to_string(),
            v["flag"].as_u64().unwrap_or(0) as u16,
            v["series"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0),
            v["start_ns"].as_i64().unwrap_or(0),
            v["end_ns"].as_i64().unwrap_or(0),
            v["path"].as_str().unwrap_or("").to_string(),
            v["derived"].as_bool().unwrap_or(false),
        ));
    }

    // Grace: 3 x the largest expected interval among the injection's series.
    let mut intervals: BTreeMap<u64, i64> = BTreeMap::new();
    let mut default_interval = 1_000_000_000i64;
    if let Some(first) = input.first() {
        if let Ok(v) = serde_json::from_str::<Value>(first) {
            if let Some(table) = v.get("table") {
                if let Ok(t) = plausibility_core::table_from_json(
                    &serde_json::to_string(table).map_err(|e| e.to_string())?,
                ) {
                    for (id, cfg) in &t.per_series {
                        intervals.insert(*id, cfg.expected_interval_ns);
                    }
                    default_interval = t.defaults.expected_interval_ns;
                }
            }
        }
    }
    let grace = entries
        .iter()
        .map(|e| 3 * intervals.get(&e.2).copied().unwrap_or(default_interval))
        .max()
        .unwrap_or(0);

    let mut records: Vec<Record> = Vec::new();
    for line in expected {
        records.push(record_from_json(line)?);
    }

    let mut detections = Vec::new();
    for (hazard, flag, series, start, end, path, derived) in &entries {
        let bit = 1u16 << flag;
        let mut first: Option<i64> = None;
        for r in &records {
            if r.series != *series || r.flags & bit == 0 {
                continue;
            }
            if in_window(r, *start, end + grace) {
                first = Some(record_time(r));
                break;
            }
        }
        detections.push(json!({"hazard": hazard, "flag": flag, "series": series.to_string(),
            "start_ns": start, "end_ns": end, "path": path, "derived": derived,
            "detected": first.is_some(), "time_to_detect_ns": first.map(|t| t - start)}));
    }

    // False positives: flagged samples on series with no active injection
    // (including its grace period) over all samples on such series.
    let mut flagged: u64 = 0;
    let mut total: u64 = 0;
    for r in &records {
        let active = entries
            .iter()
            .any(|e| e.2 == r.series && in_window(r, e.3, e.4 + grace));
        if active {
            continue;
        }
        let n = accounted(r);
        total += n;
        if r.flags & 0x03FF != 0 {
            flagged += n;
        }
    }
    let fp_rate = if total == 0 { 0.0 } else { flagged as f64 / total as f64 };
    let total_samples: u64 = records.iter().map(accounted).sum();
    Ok(json!({"detections": detections, "fp_rate": fp_rate, "flagged_samples": flagged,
        "non_injection_samples": total, "total_records": records.len(), "total_samples": total_samples,
        "grace_ns": grace}))
}
