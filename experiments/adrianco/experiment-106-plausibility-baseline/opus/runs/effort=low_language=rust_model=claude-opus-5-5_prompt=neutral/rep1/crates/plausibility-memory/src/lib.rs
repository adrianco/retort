//! `plausibility-memory`: the cold path (ADRs 8, 10, 14).
//!
//! ADR 10 puts each ruVector crate behind a small trait. ruVector is a git
//! dependency pinned to commit 36563ff; hazard 4 cross-signal disagreement
//! uses `ruvector-perception` (min-cut boundary detection via
//! `ruvector-mincut`). Other traits keep local implementations that can be
//! swapped for ruVector-backed ones without touching callers.
//!
//! The cold path consumes micro-batches of input samples copied off the hot
//! path and publishes an immutable [`Table`] whose `cold_flags` carry hazards
//! 2 (zeroed), 4 (cross-signal corrupted), 9 (coordination) and 10 (degradation), with a validity deadline.

use plausibility_core::*;
use std::collections::{BTreeMap, HashMap};

pub mod cluster;
pub mod disagree;
pub mod drift;
pub mod state;

pub use cluster::{Clusterer, TemplateMiner};
pub use disagree::{Disagreement, MedianDisagreement, RuvectorDisagreement};
pub use drift::{Cusum, Drift};
pub use state::{StateMemory, Label};

/// Static description of one series (from the simulator's declared topology, ADR 12).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesMeta {
    pub id: u64,
    pub name: String,
    pub component: String,
    pub zone: String,
    pub metric: String,
}

/// Topology: which series are expected to move together (ADR 10 `Topology`).
pub trait Topology {
    fn series(&self) -> &[SeriesMeta];
    fn neighbours(&self, id: u64) -> Vec<u64>;
}

/// Declared topology: a chain of components per zone; same metric, same zone,
/// adjacent components are neighbours.
#[derive(Clone, Debug, Default)]
pub struct DeclaredTopology {
    pub series: Vec<SeriesMeta>,
    pub chain: Vec<String>,
}

impl Topology for DeclaredTopology {
    fn series(&self) -> &[SeriesMeta] {
        &self.series
    }
    fn neighbours(&self, id: u64) -> Vec<u64> {
        let Some(me) = self.series.iter().find(|s| s.id == id) else { return vec![] };
        let Some(pos) = self.chain.iter().position(|c| *c == me.component) else { return vec![] };
        self.series
            .iter()
            .filter(|s| s.zone == me.zone && s.metric == me.metric && s.id != id)
            .filter(|s| {
                self.chain
                    .iter()
                    .position(|c| *c == s.component)
                    .map(|p| p + 1 == pos || pos + 1 == p)
                    .unwrap_or(false)
            })
            .map(|s| s.id)
            .collect()
    }
}

/// Contradiction between related signals (ADR 10 `Coherence`): hazard 2.
pub trait Coherence {
    /// Series that read zero while a neighbour is non-zero.
    fn zeroed(&self, latest: &HashMap<u64, f64>, topo: &dyn Topology) -> Vec<u64>;
}

/// Local coherence check: a zero reading with any busy neighbour is ZEROED.
pub struct NeighbourCoherence {
    /// Metrics for which "zero while neighbours busy" is implausible.
    pub metrics: Vec<String>,
}

impl Coherence for NeighbourCoherence {
    fn zeroed(&self, latest: &HashMap<u64, f64>, topo: &dyn Topology) -> Vec<u64> {
        let mut out = vec![];
        for s in topo.series() {
            if !self.metrics.contains(&s.metric) {
                continue;
            }
            if latest.get(&s.id) != Some(&0.0) {
                continue;
            }
            let busy = topo.neighbours(s.id).iter().any(|n| matches!(latest.get(n), Some(v) if *v > 0.0));
            if busy {
                out.push(s.id);
            }
        }
        out
    }
}

/// Canary specification (ADR 14): a synthetic series with a known value.
#[derive(Clone, Debug, PartialEq)]
pub struct Canary {
    pub id: u64,
    pub value: f64,
    pub interval_ns: i64,
    pub max_lag_ns: i64,
}

#[derive(Clone, Debug, Default)]
struct SeriesTrack {
    latest: Option<f64>,
    version: u32,
    lag: Cusum,
    canary_bad_until: i64,
}

/// Configuration of the cold path.
#[derive(Clone, Debug)]
pub struct ColdConfig {
    /// How long a published table's cold flags stay valid.
    pub validity_ns: i64,
    /// CUSUM parameters on lag in milliseconds.
    pub lag_slack_ms: i64,
    pub lag_threshold_ms: i64,
    pub baseline_samples: u32,
    /// How long a canary failure keeps DEGRADATION raised.
    pub canary_hold_ns: i64,
}

impl Default for ColdConfig {
    fn default() -> Self {
        ColdConfig {
            validity_ns: 2_500_000_000,
            lag_slack_ms: 50,
            lag_threshold_ms: 2_000,
            baseline_samples: 10,
            canary_hold_ns: 3_000_000_000,
        }
    }
}

/// The cold-path engine.
pub struct ColdPath<T: Topology> {
    pub topology: T,
    pub coherence: Box<dyn Coherence + Send>,
    pub canaries: Vec<Canary>,
    /// Groups of series that redundantly measure the same quantity (hazard 4).
    pub redundant_groups: Vec<Vec<u64>>,
    pub disagreement: Box<dyn Disagreement + Send>,
    pub config: ColdConfig,
    tracks: BTreeMap<u64, SeriesTrack>,
    version: u16,
    /// Operator feedback: per-series bits the operator dismissed.
    dismissed: HashMap<u64, u16>,
}

impl<T: Topology> ColdPath<T> {
    pub fn new(topology: T, coherence: Box<dyn Coherence + Send>, config: ColdConfig) -> Self {
        let mut tracks = BTreeMap::new();
        for s in topology.series() {
            tracks.insert(s.id, SeriesTrack::default());
        }
        let mut cp = ColdPath { topology, coherence, canaries: vec![], redundant_groups: vec![], disagreement: Box::new(RuvectorDisagreement::default()), config, tracks, version: 1, dismissed: HashMap::new() };
        let (b, h, k) = (cp.config.baseline_samples, cp.config.lag_threshold_ms, cp.config.lag_slack_ms);
        for t in cp.tracks.values_mut() {
            t.lag = Cusum::new(b, k, h);
        }
        cp
    }

    /// Ingest a micro-batch of samples (with their agent/schema version).
    pub fn ingest(&mut self, batch: &[(Sample, u32)]) {
        let (b, h, k) = (self.config.baseline_samples, self.config.lag_threshold_ms, self.config.lag_slack_ms);
        for (s, ver) in batch {
            let t = self.tracks.entry(s.series).or_insert_with(|| SeriesTrack { lag: Cusum::new(b, k, h), ..Default::default() });
            t.latest = Some(s.value);
            t.version = *ver;
            let lag_ms = (s.arrival_ns - s.event_ns).max(0) / 1_000_000;
            t.lag.observe(lag_ms);
            if let Some(c) = self.canaries.iter().find(|c| c.id == s.series) {
                let bad = s.value.to_bits() != c.value.to_bits() || s.arrival_ns - s.event_ns > c.max_lag_ns;
                if bad {
                    t.canary_bad_until = s.arrival_ns + self.config.canary_hold_ns;
                }
            }
        }
    }

    /// Operator dismissed a flag on a series: suppress that cold bit (bounded to cold bits).
    pub fn dismiss(&mut self, series: u64, flag: u16) {
        *self.dismissed.entry(series).or_default() |= flag & COLD_MASK;
    }

    /// Cold flags per series as of `now_ns`.
    pub fn cold_flags(&self, now_ns: i64) -> BTreeMap<u64, u16> {
        let latest: HashMap<u64, f64> =
            self.tracks.iter().filter_map(|(id, t)| t.latest.map(|v| (*id, v))).collect();
        let mut flags: BTreeMap<u64, u16> = self.tracks.keys().map(|k| (*k, 0)).collect();
        for id in self.coherence.zeroed(&latest, &self.topology) {
            *flags.entry(id).or_default() |= ZEROED;
        }
        for g in &self.redundant_groups {
            for id in self.disagreement.disagreeing(g, &latest) {
                *flags.entry(id).or_default() |= CORRUPTED;
            }
        }
        // coordination: versions differing from the majority (ties -> lowest version)
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        for t in self.tracks.values().filter(|t| t.latest.is_some()) {
            *counts.entry(t.version).or_default() += 1;
        }
        if let Some((&major, _)) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))) {
            for (id, t) in &self.tracks {
                if t.latest.is_some() && t.version != major {
                    *flags.entry(*id).or_default() |= COORDINATION;
                }
            }
        }
        for (id, t) in &self.tracks {
            if t.lag.alarm() || t.canary_bad_until > now_ns {
                *flags.entry(*id).or_default() |= DEGRADATION;
            }
        }
        for (id, d) in &self.dismissed {
            if let Some(f) = flags.get_mut(id) {
                *f &= !d;
            }
        }
        flags
    }

    /// Publish a new threshold table based on `base` with cold flags filled in.
    pub fn publish(&mut self, base: &Table, now_ns: i64) -> Table {
        self.version = self.version.wrapping_add(1).max(base.version.wrapping_add(1));
        let flags = self.cold_flags(now_ns);
        let mut t = base.clone();
        t.version = self.version;
        t.cold_enabled = true;
        t.cold_valid_until_ns = now_ns + self.config.validity_ns;
        for (id, cfg) in t.series.iter_mut() {
            cfg.cold_flags = flags.get(id).copied().unwrap_or(0);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn topo() -> DeclaredTopology {
        let mut series = vec![];
        let mut id = 0;
        for z in ["a", "b"] {
            for c in ["api", "fraud", "payment"] {
                id += 1;
                series.push(SeriesMeta { id, name: format!("{c}.{z}.rps"), component: c.into(), zone: z.into(), metric: "rps".into() });
            }
        }
        DeclaredTopology { series, chain: vec!["api".into(), "fraud".into(), "payment".into()] }
    }

    fn sample(id: u64, t: i64, lag: i64, v: f64) -> (Sample, u32) {
        (Sample { series: id, event_ns: t, arrival_ns: t + lag, seq: None, value: v }, 1)
    }

    fn engine() -> ColdPath<DeclaredTopology> {
        ColdPath::new(topo(), Box::new(NeighbourCoherence { metrics: vec!["rps".into()] }), ColdConfig::default())
    }

    #[test]
    fn neighbours_follow_chain_within_zone() {
        let t = topo();
        assert_eq!(t.neighbours(2), vec![1, 3]);
        assert_eq!(t.neighbours(4), vec![5]);
    }

    #[test]
    fn zeroed_when_neighbours_busy_not_when_all_zero() {
        let mut e = engine();
        e.ingest(&[sample(1, 0, 0, 10.0), sample(2, 0, 0, 0.0), sample(3, 0, 0, 10.0)]);
        assert_eq!(e.cold_flags(0)[&2], ZEROED);
        assert_eq!(e.cold_flags(0)[&1], 0);
        let mut e = engine();
        e.ingest(&[sample(4, 0, 0, 0.0), sample(5, 0, 0, 0.0), sample(6, 0, 0, 0.0)]);
        assert!(e.cold_flags(0).values().all(|f| *f == 0), "a real outage is plausible");
    }

    #[test]
    fn redundant_disagreement_sets_corrupted() {
        let mut e = engine();
        e.redundant_groups.push(vec![1, 4, 2]);
        e.ingest(&[sample(1, 0, 0, 10.0), sample(4, 0, 0, 10.2), sample(2, 0, 0, 40.0), sample(3, 0, 0, 10.0)]);
        let f = e.cold_flags(0);
        assert_eq!(f[&2] & CORRUPTED, CORRUPTED);
        assert_eq!(f[&1] & CORRUPTED, 0);
        assert_eq!(f[&4] & CORRUPTED, 0);
    }

    #[test]
    fn coordination_flags_minority_version() {
        let mut e = engine();
        let mut b: Vec<_> = (1..=6).map(|i| sample(i, 0, 0, 1.0)).collect();
        b[3].1 = 2;
        e.ingest(&b);
        let f = e.cold_flags(0);
        assert_eq!(f[&4], COORDINATION);
        assert_eq!(f[&1], 0);
    }

    #[test]
    fn lag_drift_raises_degradation_and_clears() {
        let mut e = engine();
        let s = 1_000_000_000;
        for i in 0..20 {
            e.ingest(&[sample(1, i * s, 10_000_000, 1.0)]);
        }
        assert_eq!(e.cold_flags(0)[&1], 0);
        let mut raised_at = None;
        for i in 20..80 {
            let lag = 10_000_000 + (i - 20) * 40_000_000; // +40 ms per second
            e.ingest(&[sample(1, i * s, lag, 1.0)]);
            if raised_at.is_none() && e.cold_flags(0)[&1] & DEGRADATION != 0 {
                raised_at = Some(i);
            }
        }
        assert!(raised_at.unwrap() < 40);
        for i in 80..90 {
            e.ingest(&[sample(1, i * s, 10_000_000, 1.0)]);
        }
        assert_eq!(e.cold_flags(0)[&1], 0);
    }

    #[test]
    fn canary_mismatch_raises_degradation() {
        let mut e = engine();
        e.canaries.push(Canary { id: 1, value: 42.0, interval_ns: 1, max_lag_ns: 1_000_000_000 });
        e.ingest(&[sample(1, 0, 0, 42.0)]);
        assert_eq!(e.cold_flags(0)[&1], 0);
        e.ingest(&[sample(1, 10, 0, 41.0)]);
        assert_eq!(e.cold_flags(10)[&1], DEGRADATION);
        assert_eq!(e.cold_flags(10 + 4_000_000_000)[&1], 0);
    }

    #[test]
    fn publish_sets_validity_and_flags_and_dismiss_works() {
        let mut e = engine();
        e.ingest(&[sample(1, 0, 0, 10.0), sample(2, 0, 0, 0.0)]);
        let mut base = Table::default();
        for i in 1..=6 {
            base.series.push((i, SeriesConfig::default()));
        }
        let t = e.publish(&base, 100);
        assert!(t.cold_enabled);
        assert_eq!(t.cold_valid_until_ns, 100 + 2_500_000_000);
        assert_eq!(t.lookup(2).cold_flags, ZEROED);
        assert!(t.version > base.version);
        e.dismiss(2, ZEROED | MISSING);
        assert_eq!(e.publish(&base, 200).lookup(2).cold_flags, 0);
    }
}
