//! Scorer (ADR 12): detection, false-positive rate and time to detect per hazard.
use crate::json::{self, Json};
use plausibility_core::flags;

pub struct Truth {
    pub id: i64,
    pub hazard: u8,
    pub ids: Vec<u64>,
    pub start: i64,
    pub end: i64,
    pub grace: i64,
    pub derived: bool,
}

pub struct OutRec {
    pub kind: String,
    pub series: u64,
    pub t_first: i64,
    pub t: i64,
    pub a: i64,
    pub flags: u16,
    pub suppressed: u64,
}

pub fn parse_truth(text: &str) -> Result<Vec<Truth>, String> {
    let mut v = vec![];
    for l in text.lines().filter(|l| !l.trim().is_empty()) {
        let j = json::parse(l)?;
        let ids = match j.get("ids") {
            Some(Json::Arr(a)) => a.iter().filter_map(|x| x.as_u64()).collect(),
            _ => vec![],
        };
        v.push(Truth {
            id: j.get("id").and_then(|x| x.as_i64()).ok_or("id")?,
            hazard: j.get("hazard").and_then(|x| x.as_i64()).ok_or("hazard")? as u8,
            ids,
            start: j.get("start").and_then(|x| x.as_i64()).ok_or("start")?,
            end: j.get("end").and_then(|x| x.as_i64()).ok_or("end")?,
            grace: j.get("grace").and_then(|x| x.as_i64()).ok_or("grace")?,
            derived: j.get("derived").and_then(|x| x.as_bool()).unwrap_or(false),
        });
    }
    Ok(v)
}

pub fn parse_records(lines: &[String]) -> Result<Vec<OutRec>, String> {
    let mut v = vec![];
    for l in lines.iter().filter(|l| !l.trim().is_empty()) {
        let j = json::parse(l)?;
        let vd = j.get("v").ok_or("v")?;
        v.push(OutRec {
            kind: j.get("kind").and_then(|x| x.as_str()).ok_or("kind")?.to_string(),
            series: j.get("series").and_then(|x| x.as_u64()).ok_or("series")?,
            t_first: j.get("t_first").and_then(|x| x.as_i64()).ok_or("t_first")?,
            t: j.get("t").and_then(|x| x.as_i64()).ok_or("t")?,
            a: j.get("a").and_then(|x| x.as_i64()).ok_or("a")?,
            flags: vd.get("flags").and_then(|x| x.as_i64()).ok_or("flags")? as u16,
            suppressed: vd.get("suppressed").and_then(|x| x.as_i64()).ok_or("suppressed")? as u64,
        });
    }
    Ok(v)
}

/// Record time range per ADR 12.
fn span(r: &OutRec) -> (i64, i64) {
    match r.kind.as_str() {
        "run" | "summary" => (r.t_first, r.t),
        _ => (r.a, r.a),
    }
}

#[derive(Default, Clone, Debug)]
pub struct HazardScore {
    pub injections: u32,
    pub detected: u32,
    pub ttd_sum: i64,
}

#[derive(Debug)]
pub struct Score {
    pub per_hazard: [HazardScore; 10],
    pub fp_flagged: u64,
    pub fp_total: u64,
}

impl Score {
    pub fn fp_rate(&self) -> f64 {
        if self.fp_total == 0 { 0.0 } else { self.fp_flagged as f64 / self.fp_total as f64 }
    }
    pub fn report(&self) -> String {
        let mut s = String::from("hazard            injections detected  rate   mean_ttd_s\n");
        for (i, h) in self.per_hazard.iter().enumerate() {
            if h.injections == 0 {
                continue;
            }
            let ttd = if h.detected > 0 { h.ttd_sum as f64 / h.detected as f64 / 1e9 } else { f64::NAN };
            s += &format!(
                "{:<17} {:>10} {:>8} {:>5.2} {:>10.2}\n",
                crate::scenario::HAZARD_NAMES[i], h.injections, h.detected, h.detected as f64 / h.injections as f64, ttd
            );
        }
        s += &format!("false-positive rate: {:.5} ({} flagged of {} samples)\n", self.fp_rate(), self.fp_flagged, self.fp_total);
        s
    }
}

pub fn score(truth: &[Truth], recs: &[OutRec]) -> Score {
    let mut per: [HazardScore; 10] = Default::default();
    for t in truth.iter().filter(|t| !t.derived) {
        let h = &mut per[t.hazard as usize - 1];
        h.injections += 1;
        let bit = 1u16 << (t.hazard - 1);
        let mut first: Option<i64> = None;
        for r in recs.iter().filter(|r| r.flags & bit != 0 && t.ids.contains(&r.series)) {
            let (lo, hi) = span(r);
            if hi >= t.start && lo <= t.end + t.grace {
                let at = lo.max(t.start);
                first = Some(first.map_or(at, |f| f.min(at)));
            }
        }
        if let Some(f) = first {
            h.detected += 1;
            h.ttd_sum += f - t.start;
        }
    }
    let (mut flagged, mut total) = (0u64, 0u64);
    for r in recs {
        let (lo, hi) = span(r);
        let active = truth.iter().any(|t| t.ids.contains(&r.series) && hi >= t.start && lo <= t.end + t.grace);
        if active {
            continue;
        }
        let n = if r.kind == "missing" { 1 } else { 1 + r.suppressed };
        total += n;
        if r.flags & flags::HAZARD_MASK != 0 {
            flagged += n;
        }
    }
    Score { per_hazard: per, fp_flagged: flagged, fp_total: total }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(kind: &str, series: u64, a: i64, fl: u16, sup: u64) -> OutRec {
        OutRec { kind: kind.into(), series, t_first: a, t: a, a, flags: fl, suppressed: sup }
    }
    fn tr(h: u8) -> Truth {
        Truth { id: 0, hazard: h, ids: vec![1], start: 10, end: 20, grace: 5, derived: false }
    }
    #[test]
    fn detects_within_grace_with_ttd() {
        let s = score(&[tr(1)], &[rec("missing", 1, 13, 1, 0), rec("sample", 1, 40, 0, 0)]);
        assert_eq!(s.per_hazard[0].detected, 1);
        assert_eq!(s.per_hazard[0].ttd_sum, 3);
    }
    #[test]
    fn late_flag_is_not_detection_and_is_false_positive() {
        let s = score(&[tr(1)], &[rec("missing", 1, 26, 1, 0)]);
        assert_eq!(s.per_hazard[0].detected, 0);
        assert_eq!((s.fp_flagged, s.fp_total), (1, 1));
    }
    #[test]
    fn suppressed_counts_toward_totals() {
        let s = score(&[], &[rec("sample", 2, 1, 0, 9), rec("sample", 2, 2, 4, 0)]);
        assert_eq!((s.fp_flagged, s.fp_total), (1, 11));
    }
    #[test]
    fn derived_excluded_from_targets_and_fp() {
        let mut t = tr(6);
        t.derived = true;
        let s = score(&[t], &[rec("sample", 1, 12, 32, 0)]);
        assert_eq!(s.per_hazard[5].injections, 0);
        assert_eq!(s.fp_total, 0);
    }
}
