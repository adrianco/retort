//! Scorer: verdicts against ground truth (ADR 12, SPEC.md 8.3).

use crate::scenario::Hazard;
use crate::sim::Truth;
use plausibility_core::{flags, Record, RecordKind};

#[derive(Clone, Debug, PartialEq)]
pub struct InjectionScore {
    pub injection: usize,
    pub hazard: Hazard,
    pub hot: bool,
    pub detected: bool,
    /// First flag time minus injection start, if detected.
    pub ttd_ns: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub injections: Vec<InjectionScore>,
    /// Samples (weighted by 1 + suppressed) on series with no active injection.
    pub clean_samples: u64,
    pub false_positive_samples: u64,
    /// Count of records per action / rung name, for the ladder panel.
    pub records: u64,
    pub samples_represented: u64,
}

impl Score {
    pub fn fp_rate(&self) -> f64 {
        if self.clean_samples == 0 {
            0.0
        } else {
            self.false_positive_samples as f64 / self.clean_samples as f64
        }
    }

    pub fn to_json(&self) -> String {
        let inj: Vec<String> = self
            .injections
            .iter()
            .map(|i| {
                format!(
                    "{{\"injection\":{},\"hazard\":\"{}\",\"path\":\"{}\",\"detected\":{},\"ttd_ns\":{}}}",
                    i.injection,
                    i.hazard.name(),
                    if i.hot { "hot" } else { "cold" },
                    i.detected,
                    i.ttd_ns.map(|t| t.to_string()).unwrap_or_else(|| "null".into())
                )
            })
            .collect();
        format!(
            "{{\"injections\":[{}],\"clean_samples\":{},\"false_positive_samples\":{},\"false_positive_rate\":{},\"records\":{},\"samples_represented\":{}}}",
            inj.join(","),
            self.clean_samples,
            self.false_positive_samples,
            self.fp_rate(),
            self.records,
            self.samples_represented
        )
    }

    pub fn report(&self) -> String {
        let mut s = String::new();
        for i in &self.injections {
            s.push_str(&format!(
                "injection {} {:<13} path={:<4} detected={:<5} ttd={}\n",
                i.injection,
                i.hazard.name(),
                if i.hot { "hot" } else { "cold" },
                i.detected,
                match i.ttd_ns {
                    Some(t) => format!("{:.3}s", t as f64 / 1e9),
                    None if !i.hot => "n/a (cold path, not in this build)".into(),
                    None => "-".into(),
                }
            ));
        }
        s.push_str(&format!(
            "false positives: {} of {} clean samples ({:.4}%)\nrecords: {}  samples represented: {}\n",
            self.false_positive_samples,
            self.clean_samples,
            self.fp_rate() * 100.0,
            self.records,
            self.samples_represented
        ));
        s
    }
}

/// Time span of a record (ADR 12): arrival for sample, first-to-last for run and
/// summary, deadline for missing (t_first_ns == t_last_ns in those cases).
fn span(r: &Record) -> (i64, i64) {
    (r.t_first_ns, r.t_last_ns)
}

fn weight(r: &Record) -> u64 {
    if r.kind == RecordKind::Missing {
        1
    } else {
        1 + r.verdict.suppressed as u64
    }
}

fn overlaps(a: (i64, i64), lo: i64, hi: i64) -> bool {
    a.0 <= hi && a.1 >= lo
}

pub fn score(truth: &[Truth], records: &[Record]) -> Score {
    let mut injections = Vec::new();
    for t in truth.iter().filter(|t| !t.derived) {
        let hi = t.end_ns + t.grace_ns;
        let mut first: Option<i64> = None;
        for r in records {
            if r.verdict.flags & t.hazard.flag() == 0 || !t.series.contains(&r.series) {
                continue;
            }
            let sp = span(r);
            if overlaps(sp, t.start_ns, hi) {
                let at = sp.0.max(t.start_ns);
                first = Some(first.map_or(at, |f: i64| f.min(at)));
            }
        }
        injections.push(InjectionScore {
            injection: t.injection,
            hazard: t.hazard,
            hot: t.hazard.hot(),
            detected: first.is_some(),
            ttd_ns: first.map(|f| f - t.start_ns),
        });
    }
    let mut clean = 0u64;
    let mut fp = 0u64;
    let mut represented = 0u64;
    for r in records {
        let w = weight(r);
        if r.kind != RecordKind::Missing {
            represented += w;
        }
        let sp = span(r);
        let affected =
            truth.iter().any(|t| t.series.contains(&r.series) && overlaps(sp, t.start_ns, t.end_ns + t.grace_ns));
        if affected {
            continue;
        }
        clean += w;
        if r.verdict.flags & flags::HAZARD_MASK != 0 {
            fp += w;
        }
    }
    Score {
        injections,
        clean_samples: clean,
        false_positive_samples: fp,
        records: records.len() as u64,
        samples_represented: represented,
    }
}
