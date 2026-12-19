//! The scorer (ADR 12, "Scoring"): detection, time to detect and false-positive rate from
//! output records and ground truth.

use crate::codec::OutRecord;
use crate::generate::Injection;
use plausibility_core::verdict::HAZARD_MASK;

pub const HAZARD_NAMES: [&str; 10] = [
    "missing updates",
    "zeroed",
    "overflowed",
    "corrupted",
    "out of order",
    "updates too rapid",
    "updates infrequent",
    "updates delayed",
    "coordination problems",
    "degradation over time",
];

/// Hazards decided on the hot path. The others need the cold path (ADR 10), which this build
/// does not include, so they report `UNCHECKED` and are not detected.
pub fn hot_path_hazard(h: u8) -> bool {
    matches!(h, 1 | 3 | 4 | 5 | 6 | 7 | 8)
}

#[derive(Clone, Debug, PartialEq)]
pub struct HazardScore {
    pub hazard: u8,
    pub path: &'static str,
    pub injections: usize,
    pub detected: usize,
    /// Median time to detect in milliseconds, over detected injections.
    pub median_ttd_ms: Option<f64>,
}

impl HazardScore {
    pub fn rate(&self) -> Option<f64> {
        if self.injections == 0 {
            None
        } else {
            Some(self.detected as f64 / self.injections as f64)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub hazards: Vec<HazardScore>,
    /// Samples (weighted by `1 + suppressed`) on series with no active injection.
    pub clean_samples: u64,
    /// Of those, samples carrying a hazard flag.
    pub clean_flagged: u64,
    pub records: usize,
}

impl Report {
    pub fn false_positive_rate(&self) -> Option<f64> {
        if self.clean_samples == 0 {
            None
        } else {
            Some(self.clean_flagged as f64 / self.clean_samples as f64)
        }
    }
}

pub fn score(records: &[OutRecord], truth: &[Injection]) -> Report {
    let mut hazards = Vec::new();
    for h in 1..=10u8 {
        let injs: Vec<&Injection> = truth
            .iter()
            .filter(|t| t.hazard == h && !t.derived)
            .collect();
        let mut ttds = Vec::new();
        let mut detected = 0;
        for inj in &injs {
            let grace = 3 * inj.expected_interval_ns;
            let until = inj.end_ns.saturating_add(grace);
            let bit = 1u16 << (h - 1);
            let first = records
                .iter()
                .filter(|r| {
                    inj.series.contains(&r.series)
                        && r.verdict.flags & bit != 0
                        && r.t_last_ns >= inj.start_ns
                        && r.t_first_ns <= until
                })
                .map(|r| r.t_first_ns)
                .min();
            if let Some(t) = first {
                detected += 1;
                ttds.push((t - inj.start_ns).max(0) as f64 / 1e6);
            }
        }
        ttds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = if ttds.is_empty() {
            None
        } else {
            let m = ttds.len() / 2;
            Some(if ttds.len() % 2 == 1 {
                ttds[m]
            } else {
                (ttds[m - 1] + ttds[m]) / 2.0
            })
        };
        hazards.push(HazardScore {
            hazard: h,
            path: if hot_path_hazard(h) { "hot" } else { "cold" },
            injections: injs.len(),
            detected,
            median_ttd_ms: median,
        });
    }

    let mut clean_samples = 0u64;
    let mut clean_flagged = 0u64;
    for r in records {
        let overlaps_injection = truth.iter().any(|t| {
            t.series.contains(&r.series)
                && r.t_first_ns <= t.end_ns.saturating_add(3 * t.expected_interval_ns)
                && r.t_last_ns >= t.start_ns
        });
        if overlaps_injection {
            continue;
        }
        let weight = if crate::codec::is_missing(r) {
            1
        } else {
            r.count()
        };
        clean_samples += weight;
        if r.verdict.flags & HAZARD_MASK != 0 {
            clean_flagged += weight;
        }
    }

    Report {
        hazards,
        clean_samples,
        clean_flagged,
        records: records.len(),
    }
}

pub fn to_markdown(name: &str, report: &Report) -> String {
    let mut s = String::new();
    s.push_str(&format!("### {name}\n\n"));
    s.push_str("| # | hazard | path | injections | detected | rate | median time to detect |\n");
    s.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");
    for h in &report.hazards {
        if h.injections == 0 {
            continue;
        }
        let rate = h
            .rate()
            .map(|r| format!("{:.0}%", r * 100.0))
            .unwrap_or_else(|| "-".into());
        let ttd = h
            .median_ttd_ms
            .map(|m| format!("{m:.0} ms"))
            .unwrap_or_else(|| "-".into());
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            h.hazard,
            HAZARD_NAMES[h.hazard as usize - 1],
            h.path,
            h.injections,
            h.detected,
            rate,
            ttd
        ));
    }
    let fp = report
        .false_positive_rate()
        .map(|r| format!("{:.3}%", r * 100.0))
        .unwrap_or_else(|| "-".into());
    s.push_str(&format!(
        "\nFalse positives: {} of {} clean samples flagged ({}).\n",
        report.clean_flagged, report.clean_samples, fp
    ));
    s
}
