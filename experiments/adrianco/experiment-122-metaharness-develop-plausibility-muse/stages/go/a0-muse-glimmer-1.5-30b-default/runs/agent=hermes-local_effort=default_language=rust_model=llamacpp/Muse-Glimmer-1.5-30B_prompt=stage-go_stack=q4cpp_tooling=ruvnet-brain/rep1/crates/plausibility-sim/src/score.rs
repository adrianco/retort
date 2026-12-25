//! The scorer (ADR 12, "Scoring").
//!
//! An injection is detected when a record for its signal carries the hazard's flag and
//! overlaps the injection's interval plus its grace period. A record's interval is its
//! arrival for a sample, its first-to-last arrival for a run or summary, and its deadline
//! for a missing record. Time to detect is the first flagged record's start minus the
//! injection start. The false-positive rate counts samples with any hazard flag on signals
//! outside an active injection window, over all such samples. A missing record counts as one.

use std::collections::BTreeMap;
use std::fmt::Write;

use plausibility_core::flags;
use plausibility_stream::OutRecord;

use crate::generate::GroundTruth;

#[derive(Clone, Debug)]
pub struct Outcome {
    pub truth: GroundTruth,
    pub detected: bool,
    /// Time to detect, ns, from the injection start to the first flagged record.
    pub ttd_ns: Option<i64>,
    /// Share of records overlapping the injection that are `UNCHECKED`.
    pub unchecked_share: f64,
    pub records: usize,
    /// Whether the outcome matches the scenario's expectation.
    pub pass: bool,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub scenario: String,
    pub outcomes: Vec<Outcome>,
    pub fp_flagged: u64,
    pub fp_samples: u64,
    pub records: usize,
}

impl Report {
    pub fn fp_rate(&self) -> f64 {
        if self.fp_samples == 0 {
            0.0
        } else {
            self.fp_flagged as f64 / self.fp_samples as f64
        }
    }

    pub fn all_pass(&self) -> bool {
        self.outcomes.iter().all(|o| o.pass)
    }
}

/// Start and end of a record's time span, in ns.
fn span(r: &OutRecord) -> (i64, i64) {
    if r.kind == "missing" {
        (r.first_arrival_ns, r.first_arrival_ns)
    } else {
        (r.first_arrival_ns, r.last_arrival_ns)
    }
}

pub fn score(scenario: &str, truth: &[GroundTruth], recs: &[OutRecord]) -> Report {
    let mut outcomes = Vec::new();
    for gt in truth {
        let a = gt.start_ns;
        let b = gt.end_ns + gt.grace_ns;
        let mut first: Option<i64> = None;
        let mut overlapping = 0usize;
        let mut unchecked = 0usize;
        for r in recs.iter().filter(|r| r.series == gt.series) {
            let (fa, la) = span(r);
            if fa > b || la < a {
                continue;
            }
            overlapping += 1;
            if r.flags & flags::UNCHECKED != 0 {
                unchecked += 1;
            }
            if r.flags & gt.flag != 0 {
                let ttd = (fa - a).max(0);
                first = Some(first.map_or(ttd, |f| f.min(ttd)));
            }
        }
        let detected = first.is_some();
        outcomes.push(Outcome {
            truth: gt.clone(),
            detected,
            ttd_ns: first,
            unchecked_share: if overlapping == 0 {
                0.0
            } else {
                unchecked as f64 / overlapping as f64
            },
            records: overlapping,
            pass: detected == gt.expect_detect,
        });
    }

    // Active injection windows per series, including grace.
    let mut windows: BTreeMap<u64, Vec<(i64, i64)>> = BTreeMap::new();
    for gt in truth {
        windows
            .entry(gt.series)
            .or_default()
            .push((gt.start_ns, gt.end_ns + gt.grace_ns));
    }
    let active = |series: u64, t: i64| {
        windows
            .get(&series)
            .is_some_and(|ws| ws.iter().any(|(a, b)| t >= *a && t <= *b))
    };

    let mut fp_flagged = 0u64;
    let mut fp_samples = 0u64;
    for r in recs {
        if active(r.series, r.first_arrival_ns) {
            continue;
        }
        let n = if r.kind == "missing" { 1 } else { r.count };
        fp_samples += n;
        if r.flags & flags::HAZARD_MASK != 0 {
            fp_flagged += n;
        }
    }

    Report {
        scenario: scenario.to_string(),
        outcomes,
        fp_flagged,
        fp_samples,
        records: recs.len(),
    }
}

pub fn render(r: &Report) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "scenario: {}", r.scenario);
    let _ = writeln!(
        s,
        "  {:<14} {:>2}  {:<8} {:<8} {:<9} {:>12} {:>10}  result",
        "hazard", "#", "path", "expect", "detected", "time-to-det", "unchecked"
    );
    for o in &r.outcomes {
        let ttd = o
            .ttd_ns
            .map_or("-".to_string(), |t| format!("{:.3} s", t as f64 / 1e9));
        let _ = writeln!(
            s,
            "  {:<14} {:>2}  {:<8} {:<8} {:<9} {:>12} {:>9.0}%  {}",
            o.truth.hazard,
            o.truth.hazard_number,
            if o.truth.hot_checkable { "hot" } else { "cold" },
            if o.truth.expect_detect { "detect" } else { "miss" },
            if o.detected { "yes" } else { "no" },
            ttd,
            o.unchecked_share * 100.0,
            if o.pass { "PASS" } else { "FAIL" }
        );
    }
    let _ = writeln!(
        s,
        "  records {}  samples {}  false-positive samples {} ({:.4}%)",
        r.records,
        r.fp_samples,
        r.fp_flagged,
        r.fp_rate() * 100.0
    );
    s
}
