//! Loading a recorded run and turning its lines into WebSocket events.
//!
//! A run file is JSON Lines: `expected.jsonl` records (objects with a `verdict`
//! key) and `ground_truth.jsonl` injections (objects with a `hazard` key), in
//! any order. Passing `expected.jsonl` also picks up the sibling
//! `ground_truth.jsonl`, and a sibling `score.json` is sent once as a score event.

use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Record,
    Truth,
    Other,
}

/// Classify one JSON line by its distinguishing key.
pub fn classify(line: &str) -> Kind {
    if line.contains("\"verdict\"") {
        Kind::Record
    } else if line.contains("\"hazard\"") {
        Kind::Truth
    } else {
        Kind::Other
    }
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Record => "record",
        Kind::Truth => "truth",
        Kind::Other => "other",
    }
}

/// Wrap one raw JSON object line in the event envelope sent to clients.
/// The line is embedded verbatim, so it must already be a JSON object.
pub fn envelope(kind: &str, data: &str) -> String {
    format!("{{\"kind\":\"{kind}\",\"data\":{data}}}")
}

/// A loaded run: envelopes ready to send, in replay order.
pub struct Run {
    pub events: Vec<String>,
}

/// Read a run file, its sibling `ground_truth.jsonl` (when the run file is not
/// that file itself), and the optional sibling `score.json`.
pub fn load(path: &Path) -> io::Result<Run> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut truth = Vec::new();
    let mut records = Vec::new();

    let mut sources = vec![path.to_path_buf()];
    let truth_path = dir.join("ground_truth.jsonl");
    if truth_path != path && truth_path.is_file() {
        sources.push(truth_path);
    }
    for src in &sources {
        let text = fs::read_to_string(src)?;
        for (n, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if !(line.starts_with('{') && line.ends_with('}')) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}:{}: not a JSON object line", src.display(), n + 1),
                ));
            }
            match classify(line) {
                Kind::Truth => truth.push(envelope("truth", line)),
                Kind::Record => records.push(envelope("record", line)),
                Kind::Other => {}
            }
        }
    }

    // Ground truth first so the timeline can draw injection bands before records.
    let mut events = truth;
    events.extend(records);

    if let Ok(score) = fs::read_to_string(dir.join("score.json")) {
        let compact = score.trim();
        if compact.starts_with('{') {
            events.push(envelope("score", compact));
        }
    }
    events.push(envelope("end", "null"));
    Ok(Run { events })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_lines() {
        assert_eq!(
            classify(r#"{"series":1,"verdict":"00ff"}"#),
            Kind::Record
        );
        assert_eq!(classify(r#"{"hazard":"missing","signal":"x"}"#), Kind::Truth);
        assert_eq!(classify(r#"{"other":1}"#), Kind::Other);
    }

    #[test]
    fn envelope_embeds_object() {
        assert_eq!(
            envelope("truth", r#"{"hazard":"missing"}"#),
            r#"{"kind":"truth","data":{"hazard":"missing"}}"#
        );
    }
}
