//! Scorer (ADR 12): detection, time to detect and false-positive rate.

use crate::{hazard_bit, GroundTruth, HAZARDS};
use plausibility_core::{Record, RecordKind, HAZARD_MASK};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Serialize, Default)]
pub struct HazardScore {
    pub injections: u32,
    pub detected: u32,
    /// Mean time to detect over detected injections, in ms.
    pub mean_ttd_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct InjectionResult {
    pub id: usize,
    pub hazard: String,
    pub detected: bool,
    pub ttd_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Score {
    pub per_hazard: BTreeMap<String, HazardScore>,
    pub injections: Vec<InjectionResult>,
    pub clean_samples: u64,
    pub flagged_clean_samples: u64,
    pub false_positive_rate: f64,
    pub samples_accounted: u64,
}

/// Time span of a record for scoring.
pub fn record_span(r: &Record) -> (i64, i64) {
    match r.kind {
        RecordKind::Sample => (r.last_ns, r.last_ns),
        RecordKind::Run | RecordKind::Summary => (r.first_ns, r.last_ns),
        RecordKind::Missing => (r.first_ns, r.first_ns),
    }
}

fn weight(r: &Record) -> u64 {
    if r.kind == RecordKind::Missing {
        1
    } else {
        1 + r.verdict.suppressed as u64
    }
}

pub fn score(records: &[Record], truth: &[GroundTruth]) -> Score {
    let mut sc = Score::default();
    for h in HAZARDS {
        sc.per_hazard.insert(h.to_string(), HazardScore::default());
    }
    let ids: Vec<HashSet<u64>> = truth
        .iter()
        .map(|t| t.series_ids.iter().filter_map(|s| s.parse().ok()).collect())
        .collect();

    for (k, t) in truth.iter().enumerate() {
        if t.derived {
            continue;
        }
        let bit = hazard_bit(&t.hazard).unwrap_or(0);
        let hi = t.end_ns + t.grace_ns;
        let mut first: Option<i64> = None;
        for r in records {
            if r.verdict.flags & bit == 0 || !ids[k].contains(&r.series) {
                continue;
            }
            let (a, b) = record_span(r);
            if b >= t.start_ns && a <= hi {
                let at = a.max(t.start_ns);
                first = Some(first.map_or(at, |f: i64| f.min(at)));
            }
        }
        let ttd = first.map(|f| (f - t.start_ns) as f64 / 1e6);
        let e = sc.per_hazard.entry(t.hazard.clone()).or_default();
        e.injections += 1;
        if let Some(d) = ttd {
            e.detected += 1;
            let n = e.detected as f64;
            e.mean_ttd_ms = Some(e.mean_ttd_ms.unwrap_or(0.0) * (n - 1.0) / n + d / n);
        }
        sc.injections.push(InjectionResult { id: t.id, hazard: t.hazard.clone(), detected: ttd.is_some(), ttd_ms: ttd });
    }

    for r in records {
        let w = weight(r);
        sc.samples_accounted += w;
        let (a, b) = record_span(r);
        let affected = truth.iter().enumerate().any(|(k, t)| {
            ids[k].contains(&r.series) && b >= t.start_ns && a <= t.end_ns + t.grace_ns
        });
        if affected {
            continue;
        }
        sc.clean_samples += w;
        if r.verdict.flags & HAZARD_MASK != 0 {
            sc.flagged_clean_samples += w;
        }
    }
    sc.false_positive_rate =
        if sc.clean_samples == 0 { 0.0 } else { sc.flagged_clean_samples as f64 / sc.clean_samples as f64 };
    sc
}
