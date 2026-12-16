//! Replay an input stream through `plausibility-core` and write the verdict
//! records as JSON Lines. This is the reference producer of the golden corpus
//! until the Lean model exists (ADR 4).

use crate::jsonio::{parse_line, record_to_json, InEvent};
use plausibility_core::record::Record;
use plausibility_core::Engine;
use std::io::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplayStats {
    pub samples: u64,
    pub records: u64,
}

/// Replay `input` (JSON Lines) and append the output records to `output`.
pub fn replay(input: &[u8], output: &mut Vec<u8>) -> Result<ReplayStats, String> {
    let text = std::str::from_utf8(input).map_err(|e| format!("input is not UTF-8: {e}"))?;
    let mut engine: Option<Engine> = None;
    let mut max_series: Option<usize> = None;
    let mut stats = ReplayStats::default();
    let mut buf: Vec<Record> = Vec::new();
    let mut ended = false;

    for (n, line) in text.lines().enumerate() {
        let at = |e: String| format!("line {}: {e}", n + 1);
        if line.trim().is_empty() {
            continue;
        }
        if ended {
            return Err(at("data after the end line".into()));
        }
        let ev = parse_line(line).map_err(at)?;
        match ev {
            InEvent::Engine { max_series: m } => {
                if engine.is_some() || max_series.is_some() {
                    return Err(at("engine line must come first and only once".into()));
                }
                max_series = Some(m);
            }
            InEvent::Table(t) => match engine.as_mut() {
                Some(e) => e.install_table(t).map_err(|e| at(e.to_string()))?,
                None => {
                    let m = max_series.ok_or_else(|| at("engine line missing".into()))?;
                    engine = Some(Engine::new(m, t).map_err(|e| at(e.to_string()))?);
                }
            },
            InEvent::Sample(s) => {
                let e = engine
                    .as_mut()
                    .ok_or_else(|| at("sample before table".into()))?;
                e.observe(&s, &mut |r: &Record| buf.push(*r));
                stats.samples += 1;
            }
            InEvent::Tick(now) => {
                let e = engine
                    .as_mut()
                    .ok_or_else(|| at("tick before table".into()))?;
                e.tick(now, &mut |r: &Record| buf.push(*r));
            }
            InEvent::End => {
                let e = engine
                    .as_mut()
                    .ok_or_else(|| at("end before table".into()))?;
                e.finish(&mut |r: &Record| buf.push(*r));
                ended = true;
            }
        }
        for r in buf.drain(..) {
            stats.records += 1;
            writeln!(output, "{}", record_to_json(&r)).map_err(|e| e.to_string())?;
        }
    }
    if !ended {
        return Err("input has no end line".into());
    }
    Ok(stats)
}
