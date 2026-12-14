//! Scoring against ground truth (SPEC section 13, ADR 12).

use crate::model::{Stream, Truth, NS};
use plausibility_core::{flags, Record};
use serde::Serialize;

/// Grace period multiplier: 3 times the largest expected interval of the affected series.
const GRACE_MULTIPLE: i64 = 3;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct HazardScore {
    pub hazard: String,
    /// "hot" when the hot path decides the hazard, "cold" when it does not.
    pub path: &'static str,
    pub injections: usize,
    pub detected: usize,
    pub detection_rate: Option<f64>,
    pub mean_time_to_detect_s: Option<f64>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Score {
    pub scenario: String,
    pub samples: u64,
    pub clean_samples: u64,
    pub flagged_clean_samples: u64,
    pub false_positive_rate: f64,
    pub hazards: Vec<HazardScore>,
}

fn grace_ns(stream: &Stream, t: &Truth) -> i64 {
    let max_interval = t
        .series
        .iter()
        .filter_map(|id| stream.series.iter().find(|s| s.id == *id))
        .map(|s| s.expected_interval_ns)
        .max()
        .unwrap_or(NS);
    GRACE_MULTIPLE * max_interval
}

/// Score the records of one run against the stream's ground truth.
pub fn score(scenario: &str, stream: &Stream, records: &[Record]) -> Score {
    let grace: Vec<i64> = stream.truth.iter().map(|t| grace_ns(stream, t)).collect();

    // Detection per injection.
    let mut per_hazard: Vec<HazardScore> = Vec::new();
    for (i, t) in stream.truth.iter().enumerate() {
        let entry = match per_hazard.iter().position(|h| h.hazard == t.hazard.name()) {
            Some(p) => p,
            None => {
                per_hazard.push(HazardScore {
                    hazard: t.hazard.name().to_string(),
                    path: if t.hazard.hot_flag().is_some() {
                        "hot"
                    } else {
                        "cold"
                    },
                    injections: 0,
                    detected: 0,
                    detection_rate: None,
                    mean_time_to_detect_s: None,
                });
                per_hazard.len() - 1
            }
        };
        per_hazard[entry].injections += 1;
        let Some(flag) = t.hazard.hot_flag() else {
            continue;
        };
        let end = t.end_ns + grace[i] + t.tail_ns;
        let first = records
            .iter()
            .filter(|r| {
                t.series.contains(&r.series)
                    && r.time_ns >= t.start_ns
                    && r.time_ns <= end
                    && r.verdict.flags & flag != 0
            })
            .map(|r| r.time_ns)
            .min();
        if let Some(first) = first {
            per_hazard[entry].detected += 1;
            let ttd = (first - t.start_ns) as f64 / NS as f64;
            let n = per_hazard[entry].detected as f64;
            let prev = per_hazard[entry].mean_time_to_detect_s.unwrap_or(0.0);
            per_hazard[entry].mean_time_to_detect_s = Some(prev + (ttd - prev) / n);
        }
    }
    for h in &mut per_hazard {
        if h.path == "hot" && h.injections > 0 {
            h.detection_rate = Some(h.detected as f64 / h.injections as f64);
        }
    }

    // False positives: samples on series with no active injection (including grace).
    let active = |r: &Record| {
        stream.truth.iter().enumerate().any(|(i, t)| {
            t.series.contains(&r.series)
                && r.time_ns >= t.start_ns
                && r.time_ns <= t.end_ns + grace[i] + t.tail_ns
        })
    };
    let mut samples = 0u64;
    let mut clean = 0u64;
    let mut flagged = 0u64;
    for r in records {
        samples += r.count;
        if active(r) {
            continue;
        }
        clean += r.count;
        if r.verdict.flags & flags::HAZARD_MASK != 0 {
            flagged += r.count;
        }
    }
    let fp = if clean == 0 {
        0.0
    } else {
        flagged as f64 / clean as f64
    };

    Score {
        scenario: scenario.to_string(),
        samples,
        clean_samples: clean,
        flagged_clean_samples: flagged,
        false_positive_rate: fp,
        hazards: per_hazard,
    }
}

/// A human-readable scoreboard.
pub fn table(score: &Score) -> String {
    let mut s = format!(
        "scenario {}: {} samples, false positives {:.4}% of {} clean samples\n",
        score.scenario,
        score.samples,
        score.false_positive_rate * 100.0,
        score.clean_samples
    );
    s.push_str("hazard            path  injected  detected  rate    mean ttd (s)\n");
    for h in &score.hazards {
        let rate = h
            .detection_rate
            .map(|r| format!("{:.0}%", r * 100.0))
            .unwrap_or_else(|| "n/a".into());
        let ttd = h
            .mean_time_to_detect_s
            .map(|t| format!("{t:.2}"))
            .unwrap_or_else(|| "-".into());
        let detected = if h.path == "cold" {
            "not scored".to_string()
        } else {
            h.detected.to_string()
        };
        s.push_str(&format!(
            "{:<17} {:<5} {:<9} {:<9} {:<7} {}\n",
            h.hazard, h.path, h.injections, detected, rate, ttd
        ));
    }
    s
}
