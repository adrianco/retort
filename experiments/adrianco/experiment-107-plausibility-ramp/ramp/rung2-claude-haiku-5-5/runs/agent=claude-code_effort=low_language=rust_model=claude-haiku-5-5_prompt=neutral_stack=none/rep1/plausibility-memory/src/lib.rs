//! Cold path (ADRs 8, 10, 14): consumes hot-path verdicts in micro-batches and
//! publishes versioned threshold tables carrying cold-path flags and a validity
//! deadline. The hot path installs these with `Filter::install_table`.
//!
//! Hazards decided here: 2 zeroed (zero while neighbours are busy), 4 cross-signal
//! corruption (redundant measures disagree), 9 coordination (threshold version
//! mismatch within a cluster), 10 degradation (canary failures and CUSUM drift on
//! per-series lag). Hazard 2 uses `ZEROED`, 4 `CORRUPTED`, 9 `COORDINATION`, 10
//! `DEGRADATION`, as in SPEC.md section 2.

pub mod drift;
pub mod ring;
pub mod traits;

use std::collections::{BTreeMap, BTreeSet};

use plausibility_core::{flags, ThresholdTable};

use drift::{Cusum, Drift};
use traits::{Absence, Clusterer, Coherence, Topology};

/// The fields of a hot-path verdict the cold path needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    pub series: u64,
    pub time_ns: i64,
    pub value: f64,
    pub flags: u16,
    pub lag_ms: u32,
    pub threshold_version: u16,
}

/// A canary: a known-good synthetic series. Its failures indicate the
/// pipeline (not the signal) is degraded.
#[derive(Clone, Copy, Debug)]
pub struct Canary {
    pub series: u64,
    pub min: f64,
    pub max: f64,
    /// Maximum acceptable lag in milliseconds.
    pub max_lag_ms: u32,
    /// Maximum acceptable gap between samples, in nanoseconds.
    pub max_interval_ns: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct ColdConfig {
    /// How long a published table is valid after it is built (ADR 8).
    pub validity_ns: i64,
    pub cusum_k: f64,
    pub cusum_h: f64,
    /// Lag baseline (ms) for the per-series CUSUM.
    pub lag_baseline_ms: f64,
}

impl Default for ColdConfig {
    fn default() -> Self {
        ColdConfig { validity_ns: 60_000_000_000, cusum_k: 5.0, cusum_h: 100.0, lag_baseline_ms: 0.0 }
    }
}

#[derive(Default, Clone, Copy)]
struct Latest {
    value: f64,
    time_ns: i64,
    version: u16,
}

/// The cold path. Single-owner: the caller serialises `ingest` and `publish`.
pub struct ColdPath<T, C, A, K> {
    cfg: ColdConfig,
    topo: T,
    coherence: C,
    absence: A,
    clusterer: K,
    canaries: Vec<Canary>,
    latest: BTreeMap<u64, Latest>,
    lag_drift: BTreeMap<u64, Cusum>,
    /// Canary series whose checks failed since the last publish.
    canary_failed: BTreeSet<u64>,
    version: u16,
    /// Records consumed so far.
    pub ingested: u64,
}

impl<T: Topology, C: Coherence, A: Absence, K: Clusterer> ColdPath<T, C, A, K> {
    pub fn new(cfg: ColdConfig, topo: T, coherence: C, absence: A, clusterer: K, canaries: Vec<Canary>, first_version: u16) -> Self {
        assert!(cfg.validity_ns > 0, "validity must be positive");
        ColdPath {
            cfg,
            topo,
            coherence,
            absence,
            clusterer,
            canaries,
            latest: BTreeMap::new(),
            lag_drift: BTreeMap::new(),
            canary_failed: BTreeSet::new(),
            version: first_version,
            ingested: 0,
        }
    }

    /// Consume one micro-batch of hot-path observations.
    pub fn ingest(&mut self, batch: &[Observation]) {
        for o in batch {
            self.ingested += 1;
            if o.value.is_finite() {
                self.latest.insert(o.series, Latest { value: o.value, time_ns: o.time_ns, version: o.threshold_version });
            } else {
                let e = self.latest.entry(o.series).or_insert(Latest { value: f64::NAN, time_ns: o.time_ns, version: o.threshold_version });
                e.time_ns = o.time_ns;
                e.version = o.threshold_version;
            }
            let cfg = self.cfg;
            let drift = self
                .lag_drift
                .entry(o.series)
                .or_insert_with(|| Cusum::new(cfg.lag_baseline_ms, cfg.cusum_k, cfg.cusum_h));
            drift.update(o.lag_ms as f64);
            if let Some(c) = self.canaries.iter().find(|c| c.series == o.series) {
                let bad_value = !o.value.is_finite() || o.value < c.min || o.value > c.max;
                let bad_lag = o.lag_ms > c.max_lag_ms;
                let bad_order = o.flags & flags::OUT_OF_ORDER != 0;
                if bad_value || bad_lag || bad_order {
                    self.canary_failed.insert(c.series);
                }
            }
        }
    }

    /// Build and return the next threshold table, valid for `validity_ns` from `now_ns`.
    /// Versions increase by one per table (SPEC section 13).
    pub fn publish(&mut self, now_ns: i64) -> ThresholdTable {
        let mut out: BTreeMap<u64, u16> = BTreeMap::new();
        let latest = self.latest.clone();
        let lookup = |s: u64| latest.get(&s).map(|l| l.value);

        // Zeroed while neighbours are busy (hazard 2). Absent series are skipped.
        let series: Vec<u64> = self.latest.keys().copied().collect();
        for &s in &series {
            let l = self.latest[&s];
            if self.absence.absent(s, Some(l.time_ns), now_ns) {
                continue;
            }
            if self.coherence.zero_while_busy(s, &lookup, &self.topo) {
                *out.entry(s).or_default() |= flags::ZEROED;
            }
        }

        // Redundant measures disagree (hazard 4, cross-signal).
        for (a, b) in self.topo.redundant_pairs() {
            if let (Some(la), Some(lb)) = (self.latest.get(&a), self.latest.get(&b)) {
                if self.coherence.disagree(la.value, lb.value) {
                    *out.entry(a).or_default() |= flags::CORRUPTED;
                    *out.entry(b).or_default() |= flags::CORRUPTED;
                }
            }
        }

        // Threshold version mismatch within a cluster (hazard 9). The series
        // behind the highest version are fine; the others are flagged.
        let mut clusters: BTreeMap<u64, Vec<(u64, u16)>> = BTreeMap::new();
        for (&s, l) in &self.latest {
            clusters.entry(self.clusterer.cluster(s)).or_default().push((s, l.version));
        }
        for members in clusters.values() {
            let max = members.iter().map(|m| m.1).max().unwrap_or(0);
            for &(s, v) in members {
                if v != max {
                    *out.entry(s).or_default() |= flags::COORDINATION;
                }
            }
        }

        // Degradation (hazard 10): failed canaries, and series whose lag CUSUM
        // has alarmed (latched until the next reset).
        for &s in &self.canary_failed {
            *out.entry(s).or_default() |= flags::DEGRADATION;
        }
        self.canary_failed.clear();
        for (&s, d) in &self.lag_drift {
            if d.alarmed() {
                *out.entry(s).or_default() |= flags::DEGRADATION;
            }
        }

        self.version = self.version.checked_add(1).expect("threshold version overflow");
        ThresholdTable {
            version: self.version,
            valid_until_ns: now_ns.saturating_add(self.cfg.validity_ns),
            cold_flags: out.into_iter().filter(|(_, f)| *f != 0).collect(),
        }
    }

    /// The version of the last published table.
    pub fn version(&self) -> u16 {
        self.version
    }
}
