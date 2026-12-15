//! `plausibility-memory`: the cold path (ADRs 8, 10, 14).
//!
//! Consumes the hot path's input samples and output records off the hot path,
//! decides hazards 2, 4, 9 and 10 from cross-signal evidence, re-judges the
//! hot records with those flags, and publishes a versioned threshold table
//! that the hot path reads (ADR 8).
//!
//! Each ruVector component sits behind a small trait (ADR 10):
//! - [`Coherence`] — `ruvector-mincut` locates the incoherent boundary of the
//!   topology graph ([`MinCutCoherence`]).
//! - [`Clusterer`] — `ruvector-core` `VectorDB` clusters log templates by
//!   similarity ([`VectorClusterer`]), with a telemetry template embedder that
//!   implements ruVector's `EmbeddingProvider`.
//! - State memory — `ruvector-core` `VectorDB` of labelled state windows
//!   ([`StateMemory`]).
//! - [`plausibility_drift::Drift`] — two-sided CUSUM for hazard 10.

use plausibility_core::{
    Filter, Record, RecordKind, COORDINATION, CORRUPTED, DEGRADATION, HAZARD_MASK, UNCHECKED, ZEROED,
};
use plausibility_drift::{Cusum, Drift, DriftState};
use plausibility_sim::jsonl::Op;
use plausibility_sim::{SeriesInfo, CANARY_VALUE, SEC};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

pub mod memory;
pub use memory::{embed_window, Clusterer, StateMemory, TemplateEmbedder, VectorClusterer};

// ------------------------------------------------------------- traits ----

/// The declared topology (ADR 12): which service nodes feed which.
pub trait Topology {
    fn neighbours(&self, node: &str) -> Vec<String>;
    fn edges(&self) -> Vec<(String, String)>;
}

/// Scores disagreement across the topology and locates its boundary.
pub trait Coherence {
    /// `agree(u, v)` says whether two adjacent nodes' signals agree.
    /// Returns the nodes on the incoherent side of the minimum cut, or empty
    /// if the graph is coherent.
    fn incoherent(&self, topo: &dyn Topology, agree: &dyn Fn(&str, &str) -> bool) -> Vec<String>;
}

pub struct DeclaredTopology {
    edges: Vec<(String, String)>,
}

impl DeclaredTopology {
    pub fn new(edges: Vec<(String, String)>) -> Self {
        DeclaredTopology { edges }
    }
}

impl Topology for DeclaredTopology {
    fn neighbours(&self, node: &str) -> Vec<String> {
        let mut v = Vec::new();
        for (a, b) in &self.edges {
            if a == node {
                v.push(b.clone());
            } else if b == node {
                v.push(a.clone());
            }
        }
        v
    }
    fn edges(&self) -> Vec<(String, String)> {
        self.edges.clone()
    }
}

/// [`Coherence`] backed by `ruvector-mincut`'s exact dynamic minimum cut.
/// Agreeing edges weigh 1, disagreeing edges weigh 0.01, so a min cut far
/// below 1 separates the incoherent part of a connected component.
pub struct MinCutCoherence;

impl Coherence for MinCutCoherence {
    fn incoherent(&self, topo: &dyn Topology, agree: &dyn Fn(&str, &str) -> bool) -> Vec<String> {
        use ruvector_mincut::MinCutBuilder;
        let edges = topo.edges();
        let mut ids: BTreeMap<String, u64> = BTreeMap::new();
        for (a, b) in &edges {
            let n = ids.len() as u64;
            ids.entry(a.clone()).or_insert(n);
            let n = ids.len() as u64;
            ids.entry(b.clone()).or_insert(n);
        }
        let names: HashMap<u64, String> = ids.iter().map(|(k, v)| (*v, k.clone())).collect();
        // Each connected component is judged separately (zones are disjoint).
        let mut comp: HashMap<String, usize> = HashMap::new();
        for n in ids.keys() {
            if comp.contains_key(n) {
                continue;
            }
            let c = comp.len();
            let mut stack = vec![n.clone()];
            while let Some(x) = stack.pop() {
                if comp.insert(x.clone(), c).is_none() {
                    stack.extend(topo.neighbours(&x));
                }
            }
        }
        let mut comps: BTreeMap<usize, Vec<(u64, u64, f64, bool)>> = BTreeMap::new();
        for (a, b) in &edges {
            let ok = agree(a, b);
            comps.entry(comp[a]).or_default().push((ids[a], ids[b], if ok { 1.0 } else { 0.01 }, ok));
        }
        let mut out = Vec::new();
        for (_, es) in comps {
            if es.iter().all(|e| e.3) {
                continue;
            }
            let mc = MinCutBuilder::new().exact().with_edges(es.iter().map(|e| (e.0, e.1, e.2)).collect()).build();
            let Ok(mc) = mc else { continue };
            let r = mc.min_cut();
            if r.value >= 0.5 {
                continue;
            }
            // The min cut says the component is incoherent; the culprit is
            // the vertex shared by every disagreeing edge, if one exists,
            // otherwise the smaller side of the cut.
            let bad: Vec<&(u64, u64, f64, bool)> = es.iter().filter(|e| !e.3).collect();
            let common: Vec<u64> = [bad[0].0, bad[0].1]
                .into_iter()
                .filter(|v| bad.iter().all(|e| e.0 == *v || e.1 == *v))
                .collect();
            if common.len() == 1 {
                out.extend(names.get(&common[0]).cloned());
            } else if let Some((s, t)) = r.partition {
                let side = if s.len() <= t.len() { s } else { t };
                out.extend(side.iter().filter_map(|v| names.get(v).cloned()));
            }
        }
        out.sort();
        out
    }
}

// --------------------------------------------------- threshold table ----

/// Immutable cold-path output read by the hot path (ADR 8).
#[derive(Clone, Debug, Default)]
pub struct ThresholdTable {
    pub version: u64,
    pub entries: BTreeMap<u64, (u16, i64)>,
}

impl ThresholdTable {
    /// Install the table into a hot-path filter.
    pub fn apply_to(&self, f: &mut Filter) {
        for (id, (flags, until)) in &self.entries {
            f.apply_cold(*id, *flags, *until);
        }
    }
}

/// Publication point: readers take an `Arc` snapshot and never wait on the
/// cold path for longer than a pointer copy; writers swap the whole table.
#[derive(Default)]
pub struct Publisher {
    current: RwLock<Arc<ThresholdTable>>,
}

impl Publisher {
    pub fn load(&self) -> Arc<ThresholdTable> {
        self.current.read().map(|g| Arc::clone(&g)).unwrap_or_default()
    }
    pub fn publish(&self, t: ThresholdTable) {
        if let Ok(mut g) = self.current.write() {
            *g = Arc::new(t);
        }
    }
}

// ----------------------------------------------------------- cold path ----

#[derive(Clone, Copy, Debug)]
pub struct ColdConfig {
    /// Validity of published flags in stream time.
    pub valid_ns: i64,
    /// Redundancy tolerance (fraction) between counter rate and rps gauge.
    pub redundancy_tolerance: f64,
    /// Canary lag limit.
    pub canary_max_lag_ns: i64,
}

impl Default for ColdConfig {
    fn default() -> Self {
        ColdConfig { valid_ns: 5 * SEC, redundancy_tolerance: 0.25, canary_max_lag_ns: SEC }
    }
}

#[derive(Clone, Copy, Default)]
struct Last {
    value: f64,
    event_ns: i64,
    version: u32,
    seen: bool,
}

/// The cold path for the simulated payment system.
pub struct ColdPath {
    pub cfg: ColdConfig,
    cat: HashMap<u64, SeriesInfo>,
    by_name: HashMap<String, u64>,
    topo: DeclaredTopology,
    last: HashMap<u64, Last>,
    cusum: HashMap<u64, Cusum>,
    /// Per series: arrival time -> cold flags decided for that sample.
    decided: HashMap<u64, BTreeMap<i64, u16>>,
    table_version: u64,
    pub batches: u64,
}

impl ColdPath {
    pub fn new(catalog: &[SeriesInfo], topology: Vec<(String, String)>, cfg: ColdConfig) -> ColdPath {
        ColdPath {
            cfg,
            cat: catalog.iter().map(|s| (s.id, s.clone())).collect(),
            by_name: catalog.iter().map(|s| (s.name.clone(), s.id)).collect(),
            topo: DeclaredTopology::new(topology),
            last: HashMap::new(),
            cusum: HashMap::new(),
            decided: HashMap::new(),
            table_version: 0,
            batches: 0,
        }
    }

    fn value_of(&self, name: &str) -> Option<f64> {
        let id = self.by_name.get(name)?;
        self.last.get(id).filter(|l| l.seen).map(|l| l.value)
    }

    /// Judge one input sample; returns the cold flags for it.
    pub fn observe(&mut self, id: u64, event_ns: i64, arrival_ns: i64, value: f64, version: u32) -> u16 {
        let Some(info) = self.cat.get(&id).cloned() else { return UNCHECKED };
        let mut flags = 0u16;
        let node = format!("{}.{}", info.service, info.zone);

        // Hazard 2: zero while every topology neighbour is non-zero.
        if info.metric == "rps" && value == 0.0 {
            let nb = self.topo.neighbours(&node);
            let vals: Vec<f64> = nb.iter().filter_map(|n| self.value_of(&format!("{n}.rps"))).collect();
            if !vals.is_empty() && vals.iter().all(|v| *v > 0.0) {
                flags |= ZEROED;
            }
        }

        // Hazard 4: a counter's rate must agree with its redundant gauge.
        if info.metric == "requests" && value.is_finite() {
            if let (Some(prev), Some(rps)) = (self.last.get(&id).copied(), self.value_of(&format!("{node}.rps"))) {
                let dt = event_ns - prev.event_ns;
                if prev.seen && dt > SEC / 2 && prev.value.is_finite() {
                    let rate = (value - prev.value) * 1e9 / dt as f64;
                    let gauge_zeroed = self
                        .by_name
                        .get(&format!("{node}.rps"))
                        .and_then(|g| self.decided.get(g))
                        .and_then(|m| m.values().next_back())
                        .is_some_and(|f| f & ZEROED != 0);
                    if !gauge_zeroed && (rate - rps).abs() > self.cfg.redundancy_tolerance * rps.abs().max(10.0) {
                        flags |= CORRUPTED;
                    }
                }
            }
        }

        // Hazard 9: version disagrees with the majority for the same metric.
        let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
        for (sid, l) in &self.last {
            if *sid != id && l.seen && self.cat[sid].metric == info.metric {
                *counts.entry(l.version).or_default() += 1;
            }
        }
        *counts.entry(version).or_default() += 1;
        let majority = counts.iter().max_by_key(|(v, c)| (**c, std::cmp::Reverse(**v))).map(|(v, _)| *v).unwrap_or(version);
        if version != majority {
            flags |= COORDINATION;
        }

        // Hazard 10: canaries, then lag drift.
        let lag = arrival_ns - event_ns;
        if info.service == "canary" && (value != CANARY_VALUE || lag > self.cfg.canary_max_lag_ns) {
            flags |= DEGRADATION;
        }
        let c = self.cusum.entry(id).or_insert_with(|| Cusum::new(0.5, 10.0, 30, 5.0));
        match c.update(lag as f64 / 1e6) {
            DriftState::Up => {
                flags |= DEGRADATION;
                c.reset();
            }
            DriftState::Down => c.reset(),
            _ => {}
        }

        self.last.insert(id, Last { value, event_ns, version, seen: true });
        self.decided.entry(id).or_default().insert(arrival_ns, flags);
        flags
    }

    /// Nodes on the incoherent side of the topology min cut, judged on the
    /// latest `rps` values (zero vs non-zero).
    pub fn incoherent_boundary(&self, coh: &dyn Coherence) -> Vec<String> {
        let agree = |a: &str, b: &str| {
            match (self.value_of(&format!("{a}.rps")), self.value_of(&format!("{b}.rps"))) {
                (Some(x), Some(y)) => (x == 0.0) == (y == 0.0),
                _ => true,
            }
        };
        coh.incoherent(&self.topo, &agree)
    }

    /// Cold flags for every series as of `now_ns`, as a new table version.
    pub fn table(&mut self, now_ns: i64, window_ns: i64) -> ThresholdTable {
        self.table_version += 1;
        let mut entries = BTreeMap::new();
        for id in self.cat.keys() {
            let flags = self
                .decided
                .get(id)
                .map(|m| m.range(now_ns - window_ns..=now_ns).fold(0u16, |a, (_, f)| a | f))
                .unwrap_or(0);
            entries.insert(*id, (flags, now_ns + self.cfg.valid_ns));
        }
        ThresholdTable { version: self.table_version, entries }
    }

    /// Cold flags decided for samples of `series` arriving in `[a, b]`.
    pub fn flags_between(&self, series: u64, a: i64, b: i64) -> Option<u16> {
        if !self.cat.contains_key(&series) {
            return None;
        }
        Some(self.decided.get(&series).map(|m| m.range(a..=b).fold(0, |x, (_, f)| x | f)).unwrap_or(0))
    }

    /// Re-judge hot records with cold flags (gateway tier, ADR 8): ORs the
    /// cold hazards in, clears UNCHECKED where the cold path judged the
    /// series, and recomputes confidence.
    pub fn rejudge(&self, recs: &[Record]) -> Vec<Record> {
        recs.iter()
            .map(|r| {
                let mut r = *r;
                if r.kind == RecordKind::Missing {
                    if self.cat.contains_key(&r.series) {
                        r.verdict.flags &= !UNCHECKED;
                    }
                } else if let Some(f) = self.flags_between(r.series, r.first_ns, r.last_ns) {
                    r.verdict.flags = (r.verdict.flags & !UNCHECKED) | (f & HAZARD_MASK);
                }
                r.verdict.confidence = plausibility_core::confidence(r.verdict.flags);
                r
            })
            .collect()
    }
}

/// Run the cold path over a simulated input stream and the hot records,
/// in micro-batches of `batch_ns` of arrival time. Returns re-judged records
/// and the published tables.
pub fn run_cold(
    ops: &[Op],
    hot: &[Record],
    catalog: &[SeriesInfo],
    topology: Vec<(String, String)>,
    batch_ns: i64,
) -> (Vec<Record>, Vec<ThresholdTable>, ColdPath) {
    let mut cp = ColdPath::new(catalog, topology, ColdConfig::default());
    let mut tables = Vec::new();
    let mut batch_end: Option<i64> = None;
    for op in ops {
        if let Op::Sample { sample, version, .. } = op {
            let end = *batch_end.get_or_insert(sample.arrival_ns + batch_ns);
            if sample.arrival_ns >= end {
                cp.batches += 1;
                tables.push(cp.table(end, batch_ns));
                batch_end = Some(end + batch_ns);
            }
            cp.observe(sample.series, sample.event_ns, sample.arrival_ns, sample.value, *version);
        }
    }
    (cp.rejudge(hot), tables, cp)
}

#[cfg(test)]
mod tests;
