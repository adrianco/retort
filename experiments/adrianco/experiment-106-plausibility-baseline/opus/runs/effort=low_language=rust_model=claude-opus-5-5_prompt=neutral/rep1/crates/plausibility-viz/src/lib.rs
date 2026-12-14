//! `plausibility-viz`: renders a recorded run (simulator output directory) as
//! a self-contained HTML page with the topology view, signal timeline, spike
//! ladder panel, scoreboard and filter health (ADR 11, DESIGN.md
//! "Visualisation"). The page needs no server and no external assets.

use plausibility_core::{Record, RecordKind};
use plausibility_corpus::{parse_jsonl, record_from_json};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const PAGE: &str = include_str!("page.html");

/// Compact event stream for the page: one array per record.
/// `[series_index, first_ms, last_ms, kind, confidence, flags, rung, count, value]`
pub fn events(records: &[Record], index: &BTreeMap<u64, usize>) -> Value {
    Value::Array(
        records
            .iter()
            .filter_map(|r| {
                let i = *index.get(&r.series)?;
                let kind = match r.kind {
                    RecordKind::Sample => 0,
                    RecordKind::Run => 1,
                    RecordKind::Summary => 2,
                    RecordKind::Missing => 3,
                };
                let v = if r.last.is_finite() { json!(r.last) } else { Value::Null };
                Some(json!([
                    i,
                    r.first_ns / 1_000_000,
                    r.last_ns / 1_000_000,
                    kind,
                    r.verdict.confidence,
                    r.verdict.flags,
                    r.verdict.rung as u8,
                    r.count,
                    v
                ]))
            })
            .collect(),
    )
}

/// Build the page data from a run directory written by `plausibility-sim run`.
pub fn load_run(dir: &Path) -> Result<Value, String> {
    let rd = |f: &str| std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{}: {e}", dir.join(f).display()));
    let names: BTreeMap<String, String> = serde_json::from_str(&rd("series.json")?).map_err(|e| e.to_string())?;
    let mut series: Vec<(u64, String)> = names.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.clone()))).collect();
    series.sort_by(|a, b| a.1.cmp(&b.1));
    let index: BTreeMap<u64, usize> = series.iter().enumerate().map(|(i, (id, _))| (*id, i)).collect();
    let records = parse_jsonl(&rd("output.jsonl")?, record_from_json)?;
    let truth: Vec<Value> = rd("ground_truth.jsonl")?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let score: Value = rd("score.json").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let samples_in = records.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.count as u64).sum::<u64>();
    let suppressed = records.iter().filter(|r| r.kind != RecordKind::Missing).map(|r| r.verdict.suppressed as u64).sum::<u64>();
    Ok(json!({
        "name": dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        "series": series.iter().map(|s| &s.1).collect::<Vec<_>>(),
        "events": events(&records, &index),
        "truth": truth.iter().map(|t| json!({
            "hazard": t["hazard"], "names": t["names"], "derived": t["derived"],
            "start_ms": t["start_ns"].as_i64().unwrap_or(0) / 1_000_000,
            "end_ms": t["end_ns"].as_i64().unwrap_or(0) / 1_000_000,
        })).collect::<Vec<_>>(),
        "score": score,
        "health": {"samples_in": samples_in, "records_out": records.len(), "suppressed": suppressed, "series": series.len()},
    }))
}

/// Embed run data into the page. `</` is escaped so the JSON cannot close the script tag.
pub fn render(data: &Value) -> String {
    let js = data.to_string().replace("</", "<\\/");
    PAGE.replace("/*__DATA__*/null", &js)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::*;

    #[test]
    fn events_are_compact_and_skip_unknown_series() {
        let mut f = Filter::new(4, Table::default());
        let mut recs = vec![];
        for s in [1u64, 2] {
            f.observe(&Sample { series: s, event_ns: 0, arrival_ns: 5_000_000, seq: None, value: f64::NAN }, &mut |r| recs.push(*r));
        }
        let idx: BTreeMap<u64, usize> = [(1u64, 0usize)].into_iter().collect();
        let e = events(&recs, &idx);
        assert_eq!(e.as_array().unwrap().len(), 1);
        assert_eq!(e[0][0], 0);
        assert_eq!(e[0][1], 5);
        assert_eq!(e[0][5], CORRUPTED);
        assert!(e[0][8].is_null());
    }

    #[test]
    fn render_embeds_data_safely() {
        let html = render(&json!({"name": "</script><b>x", "series": []}));
        assert!(html.contains("<\\/script><b>x"));
        assert!(!html.contains("/*__DATA__*/null"));
        assert!(html.starts_with("<!doctype html>"));
    }
}
