//! `plausibility-memory FILE [VALIDITY_S]`: replays hot-path records (the
//! simulator's expected.jsonl) through the cold path in micro-batches and prints
//! each published threshold table as one JSON line.

use std::process::ExitCode;

use plausibility_memory::ring::BoundedRing;
use plausibility_memory::traits::{GapAbsence, MapClusterer, SimpleCoherence, StaticTopology};
use plausibility_memory::{ColdConfig, ColdPath, Observation};

/// Extract the raw text after `"key":` up to the next `,` or `}`.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim_matches('"'))
}

/// Parse one expected.jsonl line into an observation.
fn parse(line: &str) -> Option<Observation> {
    let hex = field(line, "verdict")?;
    if hex.len() != 32 {
        return None;
    }
    let mut b = [0u8; 16];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(Observation {
        series: field(line, "series")?.parse().ok()?,
        time_ns: field(line, "time_ns")?.parse().ok()?,
        value: field(line, "value")?.parse().unwrap_or(f64::NAN),
        flags: u16::from_le_bytes([b[2], b[3]]),
        lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
        threshold_version: u16::from_le_bytes([b[14], b[15]]),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        eprintln!("usage: plausibility-memory FILE [VALIDITY_SECONDS]");
        return ExitCode::from(2);
    };
    let validity_s: i64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(60);
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let cfg = ColdConfig { validity_ns: validity_s * 1_000_000_000, ..ColdConfig::default() };
    let mut cold = ColdPath::new(
        cfg,
        StaticTopology::default(),
        SimpleCoherence::default(),
        GapAbsence { gap_ns: 60_000_000_000 },
        MapClusterer::default(),
        Vec::new(),
        1,
    );
    let mut ring = BoundedRing::new(4096);
    let mut skipped = 0u64;
    let mut last_time = 0i64;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match parse(line) {
            Some(o) => {
                last_time = last_time.max(o.time_ns);
                ring.push(o)
            }
            None => skipped += 1,
        }
        if ring.len() >= 256 {
            cold.ingest(&ring.take_batch(256));
        }
    }
    cold.ingest(&ring.take_batch(usize::MAX));
    let table = cold.publish(last_time);
    println!(
        "{{\"version\":{},\"valid_until_ns\":{},\"cold_flags\":[{}],\"ingested\":{},\"ring_dropped\":{},\"skipped_lines\":{}}}",
        table.version,
        table.valid_until_ns,
        table
            .cold_flags
            .iter()
            .map(|(s, f)| format!("{{\"series\":{s},\"flags\":{f}}}"))
            .collect::<Vec<_>>()
            .join(","),
        cold.ingested,
        ring.dropped(),
        skipped
    );
    ExitCode::SUCCESS
}
