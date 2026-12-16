//! Drive the Rust reference core from an input stream (the conformance harness).

use crate::jsonl::{decode_line, encode_record, Line};
use plausibility_core::thresholds::ThresholdTable;
use plausibility_core::{Engine, EngineConfig, Record};

/// Replay a whole input stream (JSON Lines text) and return the records in order.
pub fn replay_text(input: &str) -> Result<Vec<Record>, String> {
    let mut lines = Vec::new();
    for (n, l) in input.lines().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        lines.push(decode_line(l).map_err(|e| format!("line {}: {e}", n + 1))?);
    }
    replay_lines(&lines)
}

pub fn replay_lines(lines: &[Line]) -> Result<Vec<Record>, String> {
    let mut config = None;
    let mut default = None;
    let mut thresholds = Vec::new();
    let mut body_start = lines.len();
    for (i, l) in lines.iter().enumerate() {
        match l {
            Line::Config { window_ns, global_budget, max_series, table_version } => {
                config = Some((
                    EngineConfig { window_ns: *window_ns, global_budget: *global_budget, max_series: *max_series },
                    *table_version,
                ));
            }
            Line::Default(th) => default = Some(*th),
            Line::Threshold { series, th } => thresholds.push((*series, *th)),
            _ => {
                body_start = i;
                break;
            }
        }
    }
    let ((cfg, version), default) = match (config, default) {
        (Some(c), Some(d)) => (c, d),
        _ => return Err("input must start with config and default lines".into()),
    };
    let mut table = ThresholdTable::new(version, default);
    for (s, th) in thresholds {
        table = table.with_series(s, th);
    }
    let mut engine = Engine::new(cfg, table)?;
    let mut out: Vec<Record> = Vec::new();
    for l in &lines[body_start..] {
        match l {
            Line::Sample { sample, .. } => engine.observe(*sample, &mut out),
            Line::Tick(now) => engine.tick(*now, &mut out),
            Line::Flush => engine.flush(&mut out),
            _ => return Err("config lines must precede samples".into()),
        }
    }
    Ok(out)
}

/// Verdict stream text: one JSON record per line.
pub fn records_to_text(records: &[Record]) -> String {
    let mut s = String::new();
    for r in records {
        s.push_str(&encode_record(r));
        s.push('\n');
    }
    s
}
