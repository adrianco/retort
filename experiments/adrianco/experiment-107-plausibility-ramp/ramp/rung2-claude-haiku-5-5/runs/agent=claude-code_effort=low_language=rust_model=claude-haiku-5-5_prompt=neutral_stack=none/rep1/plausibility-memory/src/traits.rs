//! Small traits the cold path uses. Each wraps a ruVector-style capability so the
//! implementation can be replaced without touching callers (ADR 10).
//! The in-crate implementations below are used; no ruVector crate is linked (see README).

use std::collections::BTreeMap;

/// Which series are related (the topology graph).
pub trait Topology {
    fn neighbours(&self, series: u64) -> &[u64];
    /// Pairs of redundant measures of the same quantity.
    fn redundant_pairs(&self) -> Vec<(u64, u64)>;
}

/// Coherence checks over the latest values of related series.
pub trait Coherence {
    /// True when `series` reads zero while every neighbour reads busy.
    fn zero_while_busy(&self, series: u64, latest: &dyn Fn(u64) -> Option<f64>, topo: &dyn Topology) -> bool;
    /// True when two redundant measures disagree beyond tolerance.
    fn disagree(&self, a: f64, b: f64) -> bool;
}

/// Whether a series has been absent (no record) for too long.
pub trait Absence {
    fn absent(&self, series: u64, last_seen_ns: Option<i64>, now_ns: i64) -> bool;
}

/// Groups series into clusters that must agree on threshold version.
pub trait Clusterer {
    fn cluster(&self, series: u64) -> u64;
}

/// Static topology loaded from configuration.
#[derive(Default, Debug, Clone)]
pub struct StaticTopology {
    neighbours: BTreeMap<u64, Vec<u64>>,
    redundant: Vec<(u64, u64)>,
}

impl StaticTopology {
    pub fn connect(&mut self, a: u64, b: u64) {
        self.neighbours.entry(a).or_default().push(b);
        self.neighbours.entry(b).or_default().push(a);
    }

    pub fn redundant(&mut self, a: u64, b: u64) {
        self.redundant.push((a, b));
        self.connect(a, b);
    }
}

impl Topology for StaticTopology {
    fn neighbours(&self, series: u64) -> &[u64] {
        self.neighbours.get(&series).map_or(&[], |v| v.as_slice())
    }

    fn redundant_pairs(&self) -> Vec<(u64, u64)> {
        self.redundant.clone()
    }
}

/// Thresholds for the in-crate coherence rules.
#[derive(Debug, Clone, Copy)]
pub struct Tolerances {
    /// A value at or below this is "zero".
    pub zero_eps: f64,
    /// A neighbour above this is "busy".
    pub busy_level: f64,
    /// Redundant measures further apart than this disagree.
    pub disagree_abs: f64,
}

impl Default for Tolerances {
    fn default() -> Self {
        Tolerances { zero_eps: 0.0, busy_level: 1.0, disagree_abs: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SimpleCoherence {
    pub tol: Tolerances,
}

impl Coherence for SimpleCoherence {
    fn zero_while_busy(&self, series: u64, latest: &dyn Fn(u64) -> Option<f64>, topo: &dyn Topology) -> bool {
        match latest(series) {
            Some(v) if v <= self.tol.zero_eps => {}
            _ => return false,
        }
        let ns = topo.neighbours(series);
        !ns.is_empty()
            && ns.iter().all(|&n| matches!(latest(n), Some(v) if v > self.tol.busy_level))
    }

    fn disagree(&self, a: f64, b: f64) -> bool {
        a.is_finite() && b.is_finite() && (a - b).abs() > self.tol.disagree_abs
    }
}

/// Clusters by a fixed mapping; unknown series form their own cluster.
#[derive(Default, Debug, Clone)]
pub struct MapClusterer {
    map: BTreeMap<u64, u64>,
}

impl MapClusterer {
    pub fn assign(&mut self, series: u64, cluster: u64) {
        self.map.insert(series, cluster);
    }
}

impl Clusterer for MapClusterer {
    fn cluster(&self, series: u64) -> u64 {
        self.map.get(&series).copied().unwrap_or(series)
    }
}

/// Absence after `gap_ns` without a record.
#[derive(Debug, Clone, Copy)]
pub struct GapAbsence {
    pub gap_ns: i64,
}

impl Absence for GapAbsence {
    fn absent(&self, _series: u64, last_seen_ns: Option<i64>, now_ns: i64) -> bool {
        match last_seen_ns {
            Some(t) => now_ns.saturating_sub(t) > self.gap_ns,
            None => false,
        }
    }
}
