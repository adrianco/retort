//! The scorer (ADR 12, SPEC.md §10.1): runs the reference hot path over a
//! simulated stream and scores its verdicts against the ground-truth log.
//!
//! Detection: a hazard injection counts as detected if a record for an affected
//! signal carries the hazard's flag with the record's time within
//! `[start, end + grace]`, where `grace = 3 × max(expected_interval of the
//! injection's series)`. A record accounts for `1 + suppressed` samples (a
//! missing record counts as one). Record time: arrival for `sample`; the
//! first-to-last arrival span for `run`/`summary` (span intersects the window);
//! the deadline for `missing`.
//!
//! False positives: flagged records (any hazard bit 0–9) on series-time with no
//! active injection (including grace), over all such series-time. Derived
//! injections are exclusions from the FP count, not detection targets.

use crate::engine::{run, SimOutput};
use crate::inject::Hazard;
use crate::scenario::Scenario;
use plausibility_core::{Filter, Payload, Record, RecordKind, DEFAULT_MAX_SERIES, HAZARD_BITS};

/// A record reduced to what the scorer needs.
#[derive(Debug, Clone)]
pub struct RecordView {
    pub series_id: u64,
    pub kind: RecordKind,
    pub flags: u16,
    pub suppressed: u32,
    pub time_start: i64,
    pub time_end: i64,
}

impl RecordView {
    pub fn from_record(rec: &Record) -> RecordView {
        let (time_start, time_end) = match rec.payload {
            Payload::Sample {
                arrival_time_ns, ..
            } => (arrival_time_ns, arrival_time_ns),
            Payload::Run {
                first_arrival_ns,
                last_arrival_ns,
                ..
            } => (first_arrival_ns, last_arrival_ns),
            Payload::Summary {
                first_arrival_ns,
                last_arrival_ns,
                ..
            } => (first_arrival_ns, last_arrival_ns),
            Payload::Missing { deadline_ns } => (deadline_ns, deadline_ns),
        };
        RecordView {
            series_id: rec.series_id,
            kind: rec.kind,
            flags: rec.verdict.flags,
            suppressed: rec.verdict.suppressed,
            time_start,
            time_end,
        }
    }

    /// Weighted sample count this record accounts for (1 + suppressed).
    pub fn weight(&self) -> u64 {
        1 + self.suppressed as u64
    }

    pub fn flagged(&self) -> bool {
        self.flags & HAZARD_BITS != 0
    }
}

/// Per-hazard detection score.
#[derive(Debug, Clone)]
pub struct HazardScore {
    pub hazard: Hazard,
    pub injected: usize,
    pub detected: usize,
    /// Detected / injected (1.0 if injected == 0 is not meaningful; reported as
    /// `None` when there were no injections).
    pub detection_rate: Option<f64>,
    /// Minimum time-to-detect across detected injections (ns), if any.
    pub min_time_to_detect_ns: Option<i64>,
}

/// The full score report for one scenario run.
#[derive(Debug, Clone)]
pub struct ScoreReport {
    pub scenario_name: String,
    pub seed: u64,
    pub hazards: Vec<HazardScore>,
    pub false_positive_rate: f64,
    pub false_positive_samples: u64,
    pub clean_samples: u64,
    pub total_records: usize,
    pub total_samples_observed: u64,
}

impl ScoreReport {
    /// Detection rate across the seven hot-path-detectable hazards that had
    /// injections (the honest hot-path-only metric).
    pub fn hot_path_detection_rate(&self) -> Option<f64> {
        let mut injected = 0;
        let mut detected = 0;
        for h in &self.hazards {
            if h.hazard.hot_path_detectable() {
                injected += h.injected;
                detected += h.detected;
            }
        }
        if injected == 0 {
            None
        } else {
            Some(detected as f64 / injected as f64)
        }
    }
}

/// Run the reference hot path over a simulated stream, returning every record
/// it emits (sample records, deferred runs/summaries, missing records).
pub fn run_filter_records(scenario: &Scenario, out: &SimOutput) -> Vec<Record> {
    let mut filter = Filter::new(scenario.table.clone(), DEFAULT_MAX_SERIES);
    let mut records = Vec::new();
    for ev in &out.events {
        match ev {
            crate::engine::SimEvent::Sample(s) => {
                let obs = filter.observe(s);
                if let Some(rec) = filter.take_pending() {
                    records.push(rec);
                }
                if obs.emit {
                    records.push(Record {
                        kind: RecordKind::Sample,
                        series_id: s.series_id,
                        verdict: obs.verdict,
                        payload: Payload::Sample {
                            value: s.value,
                            event_time_ns: s.event_time_ns,
                            arrival_time_ns: s.arrival_time_ns,
                            seq: s.seq,
                        },
                    });
                }
            }
            crate::engine::SimEvent::Tick { now_ns } => {
                records.extend(filter.tick(*now_ns));
            }
            crate::engine::SimEvent::Flush { .. } => {
                records.extend(filter.flush());
            }
        }
    }
    // Safety net for streams not ending in a flush event (the engine always
    // appends one; a second flush is a no-op).
    records.extend(filter.flush());
    records
}

/// Same as [`run_filter_records`] but reduced to [`RecordView`].
pub fn run_filter(scenario: &Scenario, out: &SimOutput) -> Vec<RecordView> {
    run_filter_records(scenario, out)
        .iter()
        .map(RecordView::from_record)
        .collect()
}

/// A coverage window: `(series_id, start, end_inclusive)` over which records are
/// excluded from the false-positive count.
fn coverage_windows(scenario: &Scenario) -> Vec<(u64, i64, i64)> {
    let mut out = Vec::new();
    for inj in &scenario.injections {
        let max_iv = inj
            .signals
            .iter()
            .filter_map(|id| scenario.signal(*id))
            .map(|s| s.expected_interval_ns)
            .max()
            .unwrap_or(plausibility_core::DEFAULT_EXPECTED_INTERVAL_NS);
        let grace = (max_iv.saturating_mul(3)) as i64;
        let end = inj.end_ns.saturating_add(grace);
        for &sid in &inj.signals {
            out.push((sid, inj.start_ns, end));
        }
    }
    out
}

fn overlaps(a_start: i64, a_end: i64, b_start: i64, b_end: i64) -> bool {
    a_start <= b_end && a_end >= b_start
}

/// Score a simulated run against its ground truth.
pub fn score(scenario: &Scenario, out: &SimOutput, views: &[RecordView]) -> ScoreReport {
    let coverage = coverage_windows(scenario);

    // ---- detection per injection ----
    // Group by hazard.
    let mut per_hazard: Vec<(Hazard, usize, usize, Option<i64>)> = Hazard::ALL
        .iter()
        .map(|&h| (h, 0usize, 0usize, None))
        .collect();

    for gt in &out.ground_truth {
        if gt.derived {
            continue; // exclusions, not detection targets
        }
        let slot = per_hazard
            .iter_mut()
            .find(|(h, _, _, _)| *h == gt.hazard)
            .unwrap();
        slot.1 += 1; // injected

        let flag = gt.hazard.flag();
        let max_iv = gt
            .series_ids
            .iter()
            .filter_map(|id| scenario.signal(*id))
            .map(|s| s.expected_interval_ns)
            .max()
            .unwrap_or(plausibility_core::DEFAULT_EXPECTED_INTERVAL_NS);
        let grace = (max_iv.saturating_mul(3)) as i64;
        let win_end = gt.end_ns.saturating_add(grace);

        // earliest matching record time -> time-to-detect
        let mut best_ttd: Option<i64> = None;
        let mut detected = false;
        for v in views {
            if !gt.series_ids.contains(&v.series_id) {
                continue;
            }
            if v.flags & flag == 0 {
                continue;
            }
            if overlaps(v.time_start, v.time_end, gt.start_ns, win_end) {
                detected = true;
                let ttd = v.time_start.saturating_sub(gt.start_ns);
                best_ttd = Some(match best_ttd {
                    Some(b) => b.min(ttd),
                    None => ttd,
                });
            }
        }
        if detected {
            slot.2 += 1;
            slot.3 = Some(match slot.3 {
                Some(b) => b.min(best_ttd.unwrap()),
                None => best_ttd.unwrap(),
            });
        }
    }

    let hazards = per_hazard
        .into_iter()
        .map(|(h, injected, detected, min_ttd)| HazardScore {
            hazard: h,
            injected,
            detected,
            detection_rate: if injected > 0 {
                Some(detected as f64 / injected as f64)
            } else {
                None
            },
            min_time_to_detect_ns: min_ttd,
        })
        .collect();

    // ---- false positives ----
    let mut fp_samples = 0u64;
    let mut clean_samples = 0u64;
    for v in views {
        let covered = coverage
            .iter()
            .any(|&(sid, s, e)| sid == v.series_id && overlaps(v.time_start, v.time_end, s, e));
        if covered {
            continue;
        }
        clean_samples += v.weight();
        if v.flagged() {
            fp_samples += v.weight();
        }
    }
    let false_positive_rate = if clean_samples > 0 {
        fp_samples as f64 / clean_samples as f64
    } else {
        0.0
    };

    ScoreReport {
        scenario_name: out.scenario_name.clone(),
        seed: out.seed,
        hazards,
        false_positive_rate,
        false_positive_samples: fp_samples,
        clean_samples,
        total_records: views.len(),
        total_samples_observed: out.samples().count() as u64,
    }
}

/// Run + score in one step (the simulator's headline output).
pub fn evaluate(scenario: &Scenario) -> (SimOutput, ScoreReport) {
    let out = run(scenario);
    let views = run_filter(scenario, &out);
    let report = score(scenario, &out, &views);
    (out, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::run;
    use crate::scenario::parse_scenario;

    #[test]
    fn record_view_weights() {
        let rec = Record {
            kind: RecordKind::Sample,
            series_id: 1,
            verdict: plausibility_core::Verdict::new(0, 0, 3, 0, 0, 1),
            payload: Payload::Sample {
                value: 1.0,
                event_time_ns: 0,
                arrival_time_ns: 5,
                seq: None,
            },
        };
        let v = RecordView::from_record(&rec);
        assert_eq!(v.weight(), 4); // 1 + 3 suppressed
        assert!(!v.flagged());
    }

    #[test]
    fn clean_run_has_no_false_positives() {
        let scen = r#"
[meta]
name = "clean"
seed = 11
duration_ns = 3000000000
tick_every_ns = 100000000
"#;
        let s = parse_scenario(scen).unwrap();
        let out = run(&s);
        let views = run_filter(&s, &out);
        let rep = score(&s, &out, &views);
        assert_eq!(rep.false_positive_samples, 0, "clean run must be FP-free");
        assert_eq!(rep.false_positive_rate, 0.0);
        assert!(rep.clean_samples > 0);
    }

    #[test]
    fn missing_hazard_detected() {
        let scen = r#"
[meta]
name = "missing"
seed = 5
duration_ns = 4000000000
tick_every_ns = 50000000
[[injection]]
hazard = "missing"
signals = ["api.latency.zone-a"]
start_ns = 500000000
end_ns = 2500000000
"#;
        let s = parse_scenario(scen).unwrap();
        let out = run(&s);
        let views = run_filter(&s, &out);
        let rep = score(&s, &out, &views);
        let h = rep
            .hazards
            .iter()
            .find(|h| h.hazard == Hazard::Missing)
            .unwrap();
        assert_eq!(h.injected, 1);
        assert_eq!(h.detected, 1, "missing must be detected by tick");
        assert!(h.min_time_to_detect_ns.unwrap() >= 0);
    }

    #[test]
    fn corrupted_hazard_detected() {
        let scen = r#"
[meta]
name = "corrupted"
seed = 5
duration_ns = 3000000000
[[injection]]
hazard = "corrupted"
signals = ["api.latency.zone-b"]
start_ns = 500000000
end_ns = 2000000000
corrupt = "nan"
"#;
        let s = parse_scenario(scen).unwrap();
        let out = run(&s);
        let views = run_filter(&s, &out);
        let rep = score(&s, &out, &views);
        let h = rep
            .hazards
            .iter()
            .find(|h| h.hazard == Hazard::Corrupted)
            .unwrap();
        assert_eq!(h.detected, 1, "NaN must be flagged CORRUPTED");
    }
}
