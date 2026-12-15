//! Scorer (ADR 12): detection rate, false-positive rate and time to detect per hazard.
use plausibility_core::*;
use serde_json::Value;
use std::collections::HashMap;

pub struct Inj {
    pub hazard: String,
    pub bit: u16,
    pub series: Vec<u64>,
    pub start: i64,
    pub end: i64,
    pub grace: i64,
    pub exclude_until: i64,
    pub cold: bool,
    pub derived: bool,
}

pub fn parse_ground_truth(text: &str) -> Result<Vec<Inj>, String> {
    let mut out = Vec::new();
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(l).map_err(|e| e.to_string())?;
        out.push(Inj {
            hazard: v["hazard"].as_str().ok_or("hazard")?.to_string(),
            bit: 1u16 << v["bit"].as_u64().ok_or("bit")?,
            series: v["series"].as_array().ok_or("series")?.iter().map(|x| x.as_str().unwrap_or("0").parse().unwrap_or(0)).collect(),
            start: v["start_ns"].as_i64().ok_or("start")?,
            end: v["end_ns"].as_i64().ok_or("end")?,
            grace: v["grace_ns"].as_i64().ok_or("grace")?,
            exclude_until: v["exclude_until_ns"].as_i64().ok_or("ex")?,
            cold: v["path"] == "cold",
            derived: v["derived"].as_bool().unwrap_or(false),
        });
    }
    Ok(out)
}

#[derive(Default, Debug, Clone)]
pub struct HazardScore {
    pub injections: u32,
    pub detected: u32,
    pub ttd_ns: Vec<i64>,
    pub cold: bool,
}

#[derive(Debug)]
pub struct Score {
    pub per_hazard: Vec<(String, HazardScore)>,
    pub flagged_clean: u64,
    pub total_clean: u64,
}

impl Score {
    pub fn fp_rate(&self) -> f64 {
        if self.total_clean == 0 { 0.0 } else { self.flagged_clean as f64 / self.total_clean as f64 }
    }
    pub fn detection_rate(&self, hazard: &str) -> Option<f64> {
        self.per_hazard.iter().find(|(h, _)| h == hazard).map(|(_, s)| s.detected as f64 / s.injections.max(1) as f64)
    }
    pub fn report(&self) -> String {
        let mut s = String::from("hazard           path  injections detected rate   mean-ttd-ms\n");
        for (h, hs) in &self.per_hazard {
            let ttd = if hs.ttd_ns.is_empty() { "-".to_string() } else { format!("{}", hs.ttd_ns.iter().sum::<i64>() / hs.ttd_ns.len() as i64 / 1_000_000) };
            s += &format!("{:<16} {:<5} {:>10} {:>8} {:>5.2} {:>12}\n", h, if hs.cold { "cold" } else { "hot" }, hs.injections, hs.detected,
                hs.detected as f64 / hs.injections.max(1) as f64, ttd);
        }
        s += &format!("false positives: {} of {} samples on clean series ({:.4}%)\n", self.flagged_clean, self.total_clean, self.fp_rate() * 100.0);
        s
    }
}

fn span(r: &Record) -> (i64, i64) {
    match r.kind {
        Kind::Sample => (r.a, r.a),
        Kind::Missing => (r.t0, r.t0),
        _ => (r.t0, r.t1),
    }
}

pub fn score(records: &[Record], gt: &[Inj]) -> Score {
    let mut by_hazard: Vec<(String, HazardScore)> = Vec::new();
    let mut by_series: HashMap<u64, Vec<&Inj>> = HashMap::new();
    for inj in gt {
        for s in &inj.series {
            by_series.entry(*s).or_default().push(inj);
        }
    }
    for inj in gt.iter().filter(|i| !i.derived) {
        let mut hs = HazardScore { injections: 1, cold: inj.cold, ..Default::default() };
        let mut first: Option<i64> = None;
        for r in records {
            if r.verdict.flags & inj.bit == 0 || !inj.series.contains(&r.series) { continue; }
            let (lo, hi) = span(r);
            if hi >= inj.start && lo <= inj.end + inj.grace {
                let at = lo.max(inj.start);
                first = Some(first.map_or(at, |f| f.min(at)));
            }
        }
        if let Some(f) = first { hs.detected = 1; hs.ttd_ns.push(f - inj.start); }
        match by_hazard.iter_mut().find(|(h, _)| *h == inj.hazard) {
            Some((_, e)) => { e.injections += 1; e.detected += hs.detected; e.ttd_ns.extend(hs.ttd_ns); }
            None => by_hazard.push((inj.hazard.clone(), hs)),
        }
    }
    let (mut flagged, mut total) = (0u64, 0u64);
    for r in records {
        let (lo, hi) = span(r);
        let excluded = by_series.get(&r.series).map_or(false, |v| v.iter().any(|i| hi >= i.start && lo <= i.exclude_until.max(i.end + i.grace)));
        if excluded { continue; }
        let n = 1 + r.verdict.suppressed as u64;
        total += n;
        if r.verdict.flags & HAZARD_MASK != 0 { flagged += n; }
    }
    Score { per_hazard: by_hazard, flagged_clean: flagged, total_clean: total }
}
