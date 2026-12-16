//! Scorer (ADR 12). Compares verdict records with ground truth.
//!
//! - An injection is detected if a record of an affected series carries the
//!   hazard's flag and its span overlaps [start, end + grace].
//! - Time to detect is the first matching record's first arrival minus the start
//!   (clamped at zero).
//! - A record accounts for `count` samples; a missing record counts as one.
//! - False positives: samples in records on series with no active injection
//!   (including its grace), flagged with any hazard bit, over all such samples.

use crate::hazard::Hazard;
use crate::jsonl::OutRecord;
use crate::scenario::Truth;
use plausibility_core::verdict::flags::HAZARDS;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct HazardScore {
    pub hazard: String,
    pub number: u8,
    pub path: String,
    pub injections: u32,
    pub detected: u32,
    pub detection_rate: Option<f64>,
    pub median_ttd_ms: Option<f64>,
    pub max_ttd_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FalsePositives {
    pub clean_samples: u64,
    pub flagged_samples: u64,
    pub rate: Option<f64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ScoreReport {
    pub scenario: String,
    pub seed: u64,
    pub samples: u64,
    pub records: u64,
    pub hazards: Vec<HazardScore>,
    pub false_positives: FalsePositives,
}

fn overlaps(r: &OutRecord, start: i64, end: i64) -> bool {
    r.first_ns <= end && r.last_ns >= start
}

pub fn score(truth: &[Truth], records: &[OutRecord], scenario: &str, seed: u64) -> ScoreReport {
    let mut hazards = Vec::new();
    for h in Hazard::ALL {
        let injs: Vec<&Truth> = truth.iter().filter(|t| t.hazard == h).collect();
        let mut detected = 0u32;
        let mut ttds = Vec::new();
        for t in &injs {
            let end = t.end_ns + t.grace_ns;
            let mut first: Option<i64> = None;
            for r in records {
                if t.series.contains(&r.series) && r.flags & h.bit() != 0 && overlaps(r, t.start_ns, end) {
                    first = Some(first.map_or(r.first_ns, |f: i64| f.min(r.first_ns)));
                }
            }
            if let Some(f) = first {
                detected += 1;
                ttds.push((f.max(t.start_ns) - t.start_ns) as f64 / 1e6);
            }
        }
        ttds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = injs.len() as u32;
        let median = if ttds.is_empty() { None } else { Some(ttds[ttds.len() / 2]) };
        hazards.push(HazardScore {
            hazard: h.name().to_string(),
            number: h.number(),
            path: h.path().to_string(),
            injections: n,
            detected,
            detection_rate: if n == 0 { None } else { Some(detected as f64 / n as f64) },
            median_ttd_ms: median,
            max_ttd_ms: ttds.last().copied(),
        });
    }

    let mut clean = 0u64;
    let mut flagged = 0u64;
    for r in records {
        let active = truth.iter().any(|t| t.series.contains(&r.series) && overlaps(r, t.start_ns, t.end_ns + t.grace_ns));
        if active {
            continue;
        }
        clean += r.count;
        if r.flags & HAZARDS != 0 {
            flagged += r.count;
        }
    }
    let samples: u64 = records.iter().filter(|r| r.kind != "missing").map(|r| r.count).sum();
    ScoreReport {
        scenario: scenario.to_string(),
        seed,
        samples,
        records: records.len() as u64,
        hazards,
        false_positives: FalsePositives {
            clean_samples: clean,
            flagged_samples: flagged,
            rate: if clean == 0 { None } else { Some(flagged as f64 / clean as f64) },
        },
    }
}

/// Fixed-width text table of a report.
pub fn render(rep: &ScoreReport) -> String {
    let mut s = String::new();
    s.push_str(&format!("scenario {} (seed {}): {} samples, {} records\n", rep.scenario, rep.seed, rep.samples, rep.records));
    s.push_str("hazard            path  inj  det   rate    ttd_med_ms  ttd_max_ms\n");
    for h in &rep.hazards {
        let rate = h.detection_rate.map_or("   -".to_string(), |r| format!("{:>5.0}%", r * 100.0));
        let med = h.median_ttd_ms.map_or("-".to_string(), |v| format!("{v:.0}"));
        let max = h.max_ttd_ms.map_or("-".to_string(), |v| format!("{v:.0}"));
        s.push_str(&format!(
            "{:<17} {:<5} {:>3} {:>4} {}  {:>10}  {:>10}\n",
            h.hazard, h.path, h.injections, h.detected, rate, med, max
        ));
    }
    let fp = &rep.false_positives;
    let rate = fp.rate.map_or("-".to_string(), |r| format!("{:.4}%", r * 100.0));
    s.push_str(&format!(
        "false positives: {} of {} clean samples flagged ({})\n",
        fp.flagged_samples, fp.clean_samples, rate
    ));
    s
}
