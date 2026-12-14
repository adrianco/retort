//! Hazard 4 (cross-signal part): redundant measures of the same quantity that
//! disagree (ADR 10 `Coherence` over a topology graph).
//!
//! The ruVector-backed implementation uses `ruvector_perception::detect_boundary`,
//! which builds a complete coherence graph over the group and runs the
//! `ruvector-mincut` exact min cut to isolate the side that broke away.

use std::collections::HashMap;

/// Finds series in a redundant group whose value disagrees with the rest.
pub trait Disagreement {
    fn disagreeing(&self, group: &[u64], latest: &HashMap<u64, f64>) -> Vec<u64>;
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

fn deviations(group: &[u64], latest: &HashMap<u64, f64>) -> Option<Vec<(u64, f64)>> {
    let vals: Vec<(u64, f64)> =
        group.iter().filter_map(|id| latest.get(id).filter(|v| v.is_finite()).map(|v| (*id, *v))).collect();
    if vals.len() < 3 {
        return None; // need a majority to say which one is wrong
    }
    let m = median(vals.iter().map(|x| x.1).collect());
    let scale = m.abs().max(1e-9);
    Some(vals.into_iter().map(|(id, v)| (id, (v - m).abs() / scale)).collect())
}

/// ruVector min-cut boundary detection, gated by a relative tolerance.
pub struct RuvectorDisagreement {
    /// Relative deviation from the group median above which a member on the
    /// broken-away side is flagged (SPEC.md: default 0.25).
    pub tolerance: f64,
}

impl Default for RuvectorDisagreement {
    fn default() -> Self {
        RuvectorDisagreement { tolerance: 0.25 }
    }
}

impl Disagreement for RuvectorDisagreement {
    fn disagreeing(&self, group: &[u64], latest: &HashMap<u64, f64>) -> Vec<u64> {
        let Some(dev) = deviations(group, latest) else { return vec![] };
        if dev.iter().all(|d| d.1 <= self.tolerance) {
            return vec![];
        }
        let input: Vec<(String, Vec<f64>)> = dev.iter().map(|(id, d)| (id.to_string(), vec![*d])).collect();
        let Some(b) = ruvector_perception::detect_boundary(&input) else { return vec![] };
        // Only a minority can be "the one that is wrong".
        if b.side.len() * 2 >= dev.len() {
            return vec![];
        }
        let mut out: Vec<u64> = b
            .side
            .iter()
            .filter_map(|s| s.parse::<u64>().ok())
            .filter(|id| dev.iter().any(|(i, d)| i == id && *d > self.tolerance))
            .collect();
        out.sort_unstable();
        out
    }
}

/// Dependency-free fallback: flag members beyond tolerance of the median.
pub struct MedianDisagreement {
    pub tolerance: f64,
}

impl Disagreement for MedianDisagreement {
    fn disagreeing(&self, group: &[u64], latest: &HashMap<u64, f64>) -> Vec<u64> {
        let Some(dev) = deviations(group, latest) else { return vec![] };
        dev.into_iter().filter(|d| d.1 > self.tolerance).map(|d| d.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latest(v: &[(u64, f64)]) -> HashMap<u64, f64> {
        v.iter().copied().collect()
    }

    #[test]
    fn ruvector_isolates_the_disagreeing_measure() {
        let d = RuvectorDisagreement::default();
        let l = latest(&[(1, 100.0), (2, 102.0), (3, 98.0), (4, 300.0)]);
        assert_eq!(d.disagreeing(&[1, 2, 3, 4], &l), vec![4]);
    }

    #[test]
    fn agreement_and_small_groups_pass() {
        let d = RuvectorDisagreement::default();
        let l = latest(&[(1, 100.0), (2, 103.0), (3, 97.0)]);
        assert!(d.disagreeing(&[1, 2, 3], &l).is_empty());
        assert!(d.disagreeing(&[1, 2], &latest(&[(1, 1.0), (2, 50.0)])).is_empty());
    }

    #[test]
    fn fallback_agrees_with_ruvector() {
        let l = latest(&[(1, 10.0), (2, 10.5), (3, 0.5), (4, 9.8), (5, 10.1)]);
        let g = [1, 2, 3, 4, 5];
        assert_eq!(RuvectorDisagreement::default().disagreeing(&g, &l), vec![3]);
        assert_eq!(MedianDisagreement { tolerance: 0.25 }.disagreeing(&g, &l), vec![3]);
    }
}
