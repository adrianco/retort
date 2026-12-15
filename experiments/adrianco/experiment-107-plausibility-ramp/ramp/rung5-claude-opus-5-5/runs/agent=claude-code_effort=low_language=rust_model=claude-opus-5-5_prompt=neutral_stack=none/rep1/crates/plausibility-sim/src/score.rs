//! Scorer (ADR 12): detection rate, time to detect, false-positive rate.
use crate::{Hazard, Injection, HAZARDS};
use plausibility_core::{Kind, Output};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HazardScore { pub injections: u32, pub detected: u32, pub ttd_ns: Vec<i64> }

#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub per_hazard: Vec<(Hazard, HazardScore)>,
    pub fp_flagged: u64,
    pub fp_total: u64,
    /// Per injection: detected and time to detect.
    pub detail: Vec<(usize, Option<i64>)>,
}

impl Score {
    pub fn fp_rate(&self) -> f64 { if self.fp_total == 0 { 0.0 } else { self.fp_flagged as f64 / self.fp_total as f64 } }
    pub fn get(&self, h: Hazard) -> &HazardScore { &self.per_hazard.iter().find(|x| x.0 == h).unwrap().1 }

    pub fn to_json(&self) -> String {
        let hz: Vec<String> = self.per_hazard.iter().filter(|(_, s)| s.injections > 0).map(|(h, s)| {
            let ttd = if s.ttd_ns.is_empty() { "null".to_string() } else { format!("{}", s.ttd_ns.iter().sum::<i64>() / s.ttd_ns.len() as i64 / 1_000_000) };
            format!("{{\"hazard\":\"{}\",\"injections\":{},\"detected\":{},\"detection_rate\":{:.3},\"mean_ttd_ms\":{}}}", h.name(), s.injections, s.detected, s.detected as f64 / s.injections as f64, ttd)
        }).collect();
        format!("{{\"hazards\":[{}],\"fp_flagged\":{},\"fp_total\":{},\"fp_rate\":{:.5}}}", hz.join(","), self.fp_flagged, self.fp_total, self.fp_rate())
    }

    pub fn table(&self) -> String {
        let mut s = format!("{:<14} {:>10} {:>9} {:>8} {:>12}\n", "hazard", "injections", "detected", "rate", "mean ttd ms");
        for (h, x) in &self.per_hazard {
            if x.injections == 0 { continue; }
            let ttd = if x.ttd_ns.is_empty() { "-".to_string() } else { (x.ttd_ns.iter().sum::<i64>() / x.ttd_ns.len() as i64 / 1_000_000).to_string() };
            s += &format!("{:<14} {:>10} {:>9} {:>8.2} {:>12}\n", h.name(), x.injections, x.detected, x.detected as f64 / x.injections as f64, ttd);
        }
        s += &format!("false positives: {} of {} samples ({:.4}%)\n", self.fp_flagged, self.fp_total, 100.0 * self.fp_rate());
        s
    }
}

fn span(o: &Output) -> (i64, i64) { match o.kind { Kind::Run | Kind::Summary | Kind::Dropped => (o.first_ns, o.last_ns), _ => (o.time_ns, o.time_ns) } }
fn weight(o: &Output) -> u64 { if o.kind == Kind::Missing { 1 } else { 1 + o.verdict.suppressed as u64 } }

/// Grace period: 3 x the largest expected interval among the injection's series.
pub fn grace(inj: &Injection, intervals: &[(u64, i64)]) -> i64 {
    3 * inj.series.iter().filter_map(|s| intervals.iter().find(|x| x.0 == *s).map(|x| x.1)).max().unwrap_or(1_000_000_000)
}

pub fn score(truth: &[Injection], outputs: &[Output], intervals: &[(u64, i64)]) -> Score {
    let mut per: Vec<(Hazard, HazardScore)> = HAZARDS.iter().map(|h| (*h, HazardScore::default())).collect();
    let mut detail = vec![];
    for (i, inj) in truth.iter().enumerate() {
        if inj.derived { continue; }
        let g = grace(inj, intervals);
        let (lo, hi) = (inj.start_ns, inj.end_ns + g);
        let first = outputs.iter().filter(|o| inj.series.contains(&o.series) && o.verdict.flags & inj.hazard.flag() != 0)
            .filter_map(|o| { let (a, b) = span(o); if b >= lo && a <= hi { Some(a.max(lo)) } else { None } }).min();
        let hs = &mut per[inj.hazard.index()].1;
        hs.injections += 1;
        if let Some(t) = first { hs.detected += 1; hs.ttd_ns.push(t - inj.start_ns); }
        detail.push((i, first.map(|t| t - inj.start_ns)));
    }
    let (mut flagged, mut total) = (0u64, 0u64);
    for o in outputs {
        let (a, b) = span(o);
        let covered = truth.iter().any(|inj| inj.series.contains(&o.series) && b >= inj.start_ns && a <= inj.end_ns + grace(inj, intervals));
        if covered { continue; }
        total += weight(o);
        if o.verdict.flags & 0x03FF != 0 { flagged += weight(o); }
    }
    Score { per_hazard: per, fp_flagged: flagged, fp_total: total, detail }
}
