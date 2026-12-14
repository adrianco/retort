//! Scorer (ADR 12): detection rate, false-positive rate and time to detect.

use crate::Truth;
use plausibility_core::{hazard_flag, Record, HAZARD_MASK};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct InjectionScore {
    pub hazard: String,
    pub selector_series: usize,
    pub start_ns: i64,
    pub detected: bool,
    pub time_to_detect_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct HazardScore {
    pub injections: usize,
    pub detected: usize,
    pub detection_rate: f64,
    pub mean_time_to_detect_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Score {
    pub injections: Vec<InjectionScore>,
    pub hazards: BTreeMap<String, HazardScore>,
    pub fp_samples: u64,
    pub clean_samples: u64,
    pub false_positive_rate: f64,
}

fn overlaps(r: &Record, start: i64, end: i64) -> bool {
    r.last_ns >= start && r.first_ns <= end
}

pub fn score(truth: &[Truth], records: &[Record]) -> Score {
    let mut injections = vec![];
    for t in truth.iter().filter(|t| !t.derived) {
        let ids: Vec<u64> = t.series.iter().filter_map(|s| s.parse().ok()).collect();
        let flag = hazard_flag(&t.hazard).unwrap_or(0);
        let end = t.end_ns + t.grace_ns;
        let first = records
            .iter()
            .filter(|r| ids.contains(&r.series) && r.verdict.flags & flag != 0 && overlaps(r, t.start_ns, end))
            .map(|r| r.first_ns.max(t.start_ns))
            .min();
        injections.push(InjectionScore {
            hazard: t.hazard.clone(),
            selector_series: ids.len(),
            start_ns: t.start_ns,
            detected: first.is_some(),
            time_to_detect_ms: first.map(|f| (f - t.start_ns) / 1_000_000),
        });
    }
    let mut hazards: BTreeMap<String, HazardScore> = BTreeMap::new();
    for i in &injections {
        let h = hazards.entry(i.hazard.clone()).or_default();
        h.injections += 1;
        if i.detected {
            h.detected += 1;
        }
    }
    for (name, h) in hazards.iter_mut() {
        h.detection_rate = h.detected as f64 / h.injections as f64;
        let ttds: Vec<i64> = injections.iter().filter(|i| &i.hazard == name).filter_map(|i| i.time_to_detect_ms).collect();
        if !ttds.is_empty() {
            h.mean_time_to_detect_ms = Some(ttds.iter().sum::<i64>() / ttds.len() as i64);
        }
    }
    // false positives: records on series with no active injection (incl. grace and derived)
    let windows: Vec<(Vec<u64>, i64, i64)> = truth
        .iter()
        .map(|t| (t.series.iter().filter_map(|s| s.parse().ok()).collect(), t.start_ns, t.end_ns + t.grace_ns))
        .collect();
    let (mut fp, mut clean) = (0u64, 0u64);
    for r in records {
        if windows.iter().any(|(ids, s, e)| ids.contains(&r.series) && overlaps(r, *s, *e)) {
            continue;
        }
        let n = r.accounts_for();
        clean += n;
        if r.verdict.flags & HAZARD_MASK != 0 {
            fp += n;
        }
    }
    Score {
        injections,
        hazards,
        fp_samples: fp,
        clean_samples: clean,
        false_positive_rate: if clean == 0 { 0.0 } else { fp as f64 / clean as f64 },
    }
}

impl Score {
    pub fn table(&self) -> String {
        let mut s = String::from("hazard          injections detected  rate    mean_ttd_ms\n");
        for (h, v) in &self.hazards {
            s.push_str(&format!(
                "{:<15} {:>10} {:>8} {:>6.1}% {:>12}\n",
                h,
                v.injections,
                v.detected,
                v.detection_rate * 100.0,
                v.mean_time_to_detect_ms.map(|x| x.to_string()).unwrap_or("-".into())
            ));
        }
        s.push_str(&format!(
            "false positives: {} of {} clean samples ({:.4}%)\n",
            self.fp_samples,
            self.clean_samples,
            self.false_positive_rate * 100.0
        ));
        s
    }
}
