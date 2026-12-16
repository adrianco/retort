//! Scorer (ADR 12): detection rate, false-positive rate and time to detect per hazard.

use crate::jsonl::{u64_parse, OutRecord};
use plausibility_core::{flags, Kind};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct TruthRow {
    pub id: usize,
    pub hazard: u8,
    pub series: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
    pub max_interval_ns: i64,
}

pub fn parse_truth(text: &str) -> Result<Vec<TruthRow>, String> {
    let mut v = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let j: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        v.push(TruthRow {
            id: j["id"].as_u64().ok_or("id")? as usize,
            hazard: j["hazard"].as_u64().ok_or("hazard")? as u8,
            series: j["series"].as_array().ok_or("series")?.iter().map(u64_parse).collect::<Result<_, _>>()?,
            start_ns: j["start_ns"].as_i64().ok_or("start")?,
            end_ns: j["end_ns"].as_i64().ok_or("end")?,
            derived: j["derived"].as_bool().unwrap_or(false),
            max_interval_ns: j["max_interval_ns"].as_i64().ok_or("interval")?,
        });
    }
    Ok(v)
}

/// Hazards decided on the hot path; 2, 9 and 10 need the cold path (stage later).
pub const HOT_HAZARDS: [u8; 7] = [1, 3, 4, 5, 6, 7, 8];

#[derive(Clone, Debug, Default)]
pub struct HazardScore {
    pub hazard: u8,
    pub injections: u32,
    pub detected: u32,
    pub ttd_sum_ns: i64,
}

#[derive(Clone, Debug)]
pub struct Score {
    pub per_hazard: Vec<HazardScore>,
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
    pub fn detection(&self, hazard: u8) -> Option<&HazardScore> {
        self.per_hazard.iter().find(|h| h.hazard == hazard)
    }
    pub fn to_json(&self) -> Value {
        let hz: Vec<Value> = self
            .per_hazard
            .iter()
            .map(|h| {
                json!({
                    "hazard": h.hazard,
                    "hot_path": HOT_HAZARDS.contains(&h.hazard),
                    "injections": h.injections,
                    "detected": h.detected,
                    "detection_rate": if h.injections == 0 { 0.0 } else { h.detected as f64 / h.injections as f64 },
                    "mean_time_to_detect_ns": if h.detected == 0 { Value::Null } else { json!(h.ttd_sum_ns / h.detected as i64) },
                })
            })
            .collect();
        json!({"hazards": hz, "false_positive_flagged": self.fp_flagged,
               "false_positive_total": self.fp_total, "false_positive_rate": self.fp_rate()})
    }
}

fn weight(r: &OutRecord) -> u64 {
    if r.kind == Kind::Missing {
        1
    } else {
        1 + r.verdict.suppressed as u64
    }
}

fn overlaps(r: &OutRecord, lo: i64, hi: i64) -> bool {
    r.first_ns <= hi && r.last_ns >= lo
}

pub fn score(truth: &[TruthRow], records: &[OutRecord]) -> Score {
    let grace = |t: &TruthRow| 3 * t.max_interval_ns;
    let mut per: Vec<HazardScore> =
        (1..=10).map(|h| HazardScore { hazard: h, ..Default::default() }).collect();
    for t in truth.iter().filter(|t| !t.derived) {
        let bit = 1u16 << (t.hazard - 1);
        let (lo, hi) = (t.start_ns, t.end_ns + grace(t));
        let hs = &mut per[t.hazard as usize - 1];
        hs.injections += 1;
        let first = records
            .iter()
            .filter(|r| t.series.contains(&r.series) && r.verdict.flags & bit != 0 && overlaps(r, lo, hi))
            .map(|r| r.first_ns.max(lo))
            .min();
        if let Some(f) = first {
            hs.detected += 1;
            hs.ttd_sum_ns += f - lo;
        }
    }
    let (mut flagged, mut total) = (0u64, 0u64);
    for r in records {
        let excluded = truth
            .iter()
            .any(|t| t.series.contains(&r.series) && overlaps(r, t.start_ns, t.end_ns + grace(t)));
        if excluded {
            continue;
        }
        let w = weight(r);
        total += w;
        if r.verdict.flags & flags::HAZARD_MASK != 0 {
            flagged += w;
        }
    }
    Score { per_hazard: per, fp_flagged: flagged, fp_total: total }
}
