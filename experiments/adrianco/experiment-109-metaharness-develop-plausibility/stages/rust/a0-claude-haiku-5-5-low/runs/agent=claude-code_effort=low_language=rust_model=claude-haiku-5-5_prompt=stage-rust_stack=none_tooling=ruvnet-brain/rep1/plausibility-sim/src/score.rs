//! The scorer (ADR 12): compares verdict records with ground truth.
//!
//! Detection: an injection is detected when a record for an affected series
//! carries the hazard's flag and its time span overlaps the injection plus its
//! grace period. Time to detect is the first such record's start minus the
//! injection start. False positives: records on series with no active
//! injection (including grace, and derived effects), weighted by the number of
//! samples each record stands for.

use crate::jsonio::OutRecord;
use crate::model::Injection;
use crate::scenario::Hazard;
use plausibility_core::flag;
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub struct HazardRow {
    pub hazard: Hazard,
    pub injections: u64,
    pub detected: u64,
    /// Time to detect for each detected injection, ns.
    pub ttd_ns: Vec<i64>,
}

impl HazardRow {
    pub fn rate(&self) -> Option<f64> {
        (self.injections > 0).then(|| self.detected as f64 / self.injections as f64)
    }

    pub fn median_ttd_ns(&self) -> Option<i64> {
        if self.ttd_ns.is_empty() {
            return None;
        }
        let mut v = self.ttd_ns.clone();
        v.sort_unstable();
        Some(v[v.len() / 2])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scorecard {
    pub rows: Vec<HazardRow>,
    /// Flagged samples on series with no active injection.
    pub false_flagged: u64,
    /// All samples on such series.
    pub false_total: u64,
    pub records: u64,
}

impl Scorecard {
    pub fn false_positive_rate(&self) -> Option<f64> {
        (self.false_total > 0).then(|| self.false_flagged as f64 / self.false_total as f64)
    }
}

pub fn score(truth: &[Injection], records: &[OutRecord]) -> Scorecard {
    let mut rows: Vec<HazardRow> = Hazard::ALL
        .iter()
        .map(|h| HazardRow {
            hazard: *h,
            injections: 0,
            detected: 0,
            ttd_ns: Vec::new(),
        })
        .collect();

    for inj in truth.iter().filter(|i| !i.derived) {
        let row = rows
            .iter_mut()
            .find(|r| r.hazard == inj.hazard)
            .expect("every hazard has a row");
        row.injections += 1;
        let bit = inj.hazard.bit();
        let hi = inj.end_ns.saturating_add(inj.grace_ns);
        let first = records
            .iter()
            .filter(|r| inj.series.contains(&r.series))
            .filter(|r| r.flags & bit != 0)
            .filter(|r| r.first_ns <= hi && r.last_ns >= inj.start_ns)
            .map(|r| r.first_ns.max(inj.start_ns) - inj.start_ns)
            .min();
        if let Some(ttd) = first {
            row.detected += 1;
            row.ttd_ns.push(ttd);
        }
    }

    // Active intervals per series: every injection, derived ones included.
    let mut active: BTreeMap<u64, Vec<(i64, i64)>> = BTreeMap::new();
    for inj in truth {
        for s in &inj.series {
            active
                .entry(*s)
                .or_default()
                .push((inj.start_ns, inj.end_ns.saturating_add(inj.grace_ns)));
        }
    }
    let mut false_flagged = 0u64;
    let mut false_total = 0u64;
    for r in records {
        let is_active = active.get(&r.series).is_some_and(|ivs| {
            ivs.iter()
                .any(|(lo, hi)| r.first_ns <= *hi && r.last_ns >= *lo)
        });
        if is_active {
            continue;
        }
        false_total += r.count;
        if r.flags & flag::HAZARDS != 0 {
            false_flagged += r.count;
        }
    }
    Scorecard {
        rows,
        false_flagged,
        false_total,
        records: records.len() as u64,
    }
}

/// A human-readable scorecard.
pub fn render(name: &str, sc: &Scorecard) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "scenario: {name}");
    let _ = writeln!(
        out,
        "{:<16} {:<5} {:>10} {:>9} {:>8} {:>14}",
        "hazard", "path", "injections", "detected", "rate", "median TTD"
    );
    for row in &sc.rows {
        if row.injections == 0 {
            continue;
        }
        let path = if row.hazard.is_cold() { "cold" } else { "hot" };
        let rate = row
            .rate()
            .map_or("n/a".to_string(), |r| format!("{:.1}%", r * 100.0));
        let ttd = row
            .median_ttd_ns()
            .map_or("-".to_string(), |t| format!("{:.3} s", t as f64 / 1e9));
        let note = if row.hazard.is_cold() {
            "  (not scored: cold path not built)"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{:<16} {:<5} {:>10} {:>9} {:>8} {:>14}{note}",
            row.hazard.name(),
            path,
            row.injections,
            row.detected,
            rate,
            ttd
        );
    }
    let fp = sc
        .false_positive_rate()
        .map_or("n/a".to_string(), |r| format!("{:.4}%", r * 100.0));
    let _ = writeln!(
        out,
        "false positives: {} of {} samples on series with no active injection ({fp}); {} records",
        sc.false_flagged, sc.false_total, sc.records
    );
    out
}
