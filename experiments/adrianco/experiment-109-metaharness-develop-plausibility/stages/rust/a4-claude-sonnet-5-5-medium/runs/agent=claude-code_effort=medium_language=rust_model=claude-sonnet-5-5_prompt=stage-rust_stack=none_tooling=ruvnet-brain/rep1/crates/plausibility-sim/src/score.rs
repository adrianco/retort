//! Scorer (ADR 12): detection, false positives and time to detect against ground truth.
//!
//! A hazard injection is detected if a record for an affected signal carries the
//! hazard's flag between injection start and injection end plus a grace period.
//! A record stands for `1 + suppressed` samples. A record's time span is its
//! arrival span (run/summary), its arrival (sample) or its deadline (missing).
//! False-positive rate = flagged samples on series with no active injection
//! (grace included, derived injections count as active) / all samples on such series.

use crate::model::TruthRec;
use crate::scenario::{COLD_HAZARDS, HAZARD_NAMES};
use plausibility_core::flags::HAZARD_MASK;
use plausibility_core::wire::{as_i64, as_u64, get, parse_object, Val};
use plausibility_core::Record;
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct HazardScore {
    pub injections: u32,
    pub detected: u32,
    pub ttd_ns: Vec<i64>,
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

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub hazards: [HazardScore; 10],
    pub fp_flagged: u64,
    pub fp_total: u64,
}

impl Score {
    pub fn fp_rate(&self) -> f64 {
        if self.fp_total == 0 {
            0.0
        } else {
            self.fp_flagged as f64 / self.fp_total as f64
        }
    }

    /// Merge another score (for scoring many scenarios together).
    pub fn merge(&mut self, o: &Score) {
        for i in 0..10 {
            self.hazards[i].injections += o.hazards[i].injections;
            self.hazards[i].detected += o.hazards[i].detected;
            self.hazards[i].ttd_ns.extend_from_slice(&o.hazards[i].ttd_ns);
        }
        self.fp_flagged += o.fp_flagged;
        self.fp_total += o.fp_total;
    }

    pub fn report(&self) -> String {
        let mut s = String::new();
        s.push_str("hazard             path  injections detected  rate    ttd mean/max (ms)\n");
        for (i, h) in self.hazards.iter().enumerate() {
            let n = i as u8 + 1;
            let path = if COLD_HAZARDS.contains(&n) { "cold" } else { "hot " };
            let rate = h.rate().map(|r| format!("{:5.1}%", r * 100.0)).unwrap_or_else(|| "   n/a".into());
            let ttd = if h.ttd_ns.is_empty() {
                "-".to_string()
            } else {
                let mean = h.ttd_ns.iter().sum::<i64>() / h.ttd_ns.len() as i64 / 1_000_000;
                let max = h.ttd_ns.iter().max().unwrap() / 1_000_000;
                format!("{mean}/{max}")
            };
            s.push_str(&format!("{:2} {:15} {}  {:10} {:8}  {}  {}\n", n, HAZARD_NAMES[i], path, h.injections, h.detected, rate, ttd));
        }
        s.push_str(&format!(
            "false positives: {} flagged of {} samples on series with no active injection = {:.4}%\n",
            self.fp_flagged,
            self.fp_total,
            self.fp_rate() * 100.0
        ));
        s
    }
}

pub fn parse_truth(text: &str) -> Result<Vec<TruthRec>, String> {
    let mut out = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let o = parse_object(line)?;
        let g = |k: &str| get(&o, k).ok_or(format!("truth missing {k}"));
        let list = |k: &str| -> Result<Vec<String>, String> {
            match g(k)? {
                Val::Str(s) => Ok(s.split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect()),
                _ => Err(format!("{k} must be a string")),
            }
        };
        out.push(TruthRec {
            id: as_u64(g("id")?)? as u32,
            hazard: as_u64(g("hazard")?)? as u8,
            signals: list("signals")?.iter().map(|x| x.parse::<u64>().map_err(|e| e.to_string())).collect::<Result<_, _>>()?,
            names: list("names")?,
            start_ns: as_i64(g("start_ns")?)?,
            end_ns: as_i64(g("end_ns")?)?,
            derived: matches!(g("derived")?, Val::Bool(true)),
            grace_ns: as_i64(g("grace_ns")?)?,
        });
    }
    Ok(out)
}

pub fn score(truth: &[TruthRec], records: &[Record]) -> Score {
    let mut sc = Score::default();
    // Active intervals per series, derived ones included (they exclude FP counting).
    let mut active: HashMap<u64, Vec<(i64, i64)>> = HashMap::new();
    for t in truth {
        for s in &t.signals {
            active.entry(*s).or_default().push((t.start_ns, t.end_ns + t.grace_ns));
        }
    }
    for t in truth.iter().filter(|t| !t.derived) {
        let h = &mut sc.hazards[t.hazard as usize - 1];
        h.injections += 1;
        let bit = 1u16 << (t.hazard - 1);
        let (lo, hi) = (t.start_ns, t.end_ns + t.grace_ns);
        let mut first: Option<i64> = None;
        for r in records {
            if r.verdict.flags & bit == 0 || r.last_ns < lo || r.first_ns > hi || !t.signals.contains(&r.series) {
                continue;
            }
            let at = r.first_ns.max(lo);
            first = Some(first.map_or(at, |f| f.min(at)));
        }
        if let Some(f) = first {
            h.detected += 1;
            h.ttd_ns.push(f - t.start_ns);
        }
    }
    for r in records {
        let busy = active
            .get(&r.series)
            .map_or(false, |v| v.iter().any(|&(a, b)| r.last_ns >= a && r.first_ns <= b));
        if busy {
            continue;
        }
        sc.fp_total += r.count as u64;
        if r.verdict.flags & HAZARD_MASK != 0 {
            sc.fp_flagged += r.count as u64;
        }
    }
    sc
}
