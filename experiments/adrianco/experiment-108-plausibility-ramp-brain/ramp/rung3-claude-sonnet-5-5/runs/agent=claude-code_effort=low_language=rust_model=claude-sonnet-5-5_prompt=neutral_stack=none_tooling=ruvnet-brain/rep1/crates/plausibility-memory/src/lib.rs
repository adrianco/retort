//! Cold path service (`plausibility-memory`). Consumes hot-path records in micro-batches from a
//! bounded ring (oldest dropped and counted), and publishes versioned immutable threshold tables with
//! cold flags and validity deadlines (ADR 8).
//!
//! ruVector is used behind small traits (ADR 10): [`Topology`] is backed by `ruvector-mincut`
//! (pinned at git commit 36563ff). Drift (hazard 10) is a dependency-free two-sided CUSUM.
use plausibility_core::*;
use std::collections::{BTreeMap, VecDeque};

pub use plausibility_core::{TableHandle, ThresholdTable};

// ----------------------------------------------------------------------------------- traits

/// Topology graph over series; locates the incoherent boundary.
pub trait Topology {
    fn add_edge(&mut self, a: u64, b: u64, weight: f64);
    fn neighbours(&self, id: u64) -> Vec<u64>;
    /// Edges of the minimum cut: the boundary between the incoherent region and the rest.
    fn boundary(&self) -> Vec<(u64, u64)>;
}

/// Cross-signal agreement between redundant measures (hazards 4 cross-signal and 9).
pub trait Coherence {
    fn disagrees(&self, a: f64, b: f64) -> bool;
}

/// Silent-neighbour detection (hazard 2).
pub trait Absence {
    fn silent_while_neighbours_busy(&self, own: f64, neighbours: &[f64]) -> bool;
}

/// Template / near-duplicate clustering of series feature vectors.
pub trait Clusterer {
    fn assign(&mut self, features: &[f64]) -> u32;
}

/// Drift detector (hazard 10).
pub trait Drift {
    /// Feed one observation; returns true when drift is flagged.
    fn update(&mut self, x: f64) -> bool;
}

// ----------------------------------------------------------------------------------- ruVector topology

/// `Topology` over `ruvector_mincut::DynamicMinCut`.
pub struct RuvTopology {
    mc: ruvector_mincut::DynamicMinCut,
    adj: BTreeMap<u64, Vec<u64>>,
}

impl Default for RuvTopology {
    fn default() -> Self {
        Self::new()
    }
}

impl RuvTopology {
    pub fn new() -> Self {
        let cfg = ruvector_mincut::MinCutConfig::default();
        RuvTopology { mc: ruvector_mincut::DynamicMinCut::new(cfg), adj: BTreeMap::new() }
    }
    pub fn min_cut_value(&self) -> f64 {
        self.mc.min_cut_value()
    }
}

impl Topology for RuvTopology {
    fn add_edge(&mut self, a: u64, b: u64, weight: f64) {
        if a == b {
            return;
        }
        if self.mc.insert_edge(a, b, weight).is_ok() {
            self.adj.entry(a).or_default().push(b);
            self.adj.entry(b).or_default().push(a);
        }
    }
    fn neighbours(&self, id: u64) -> Vec<u64> {
        self.adj.get(&id).cloned().unwrap_or_default()
    }
    fn boundary(&self) -> Vec<(u64, u64)> {
        let mut v: Vec<(u64, u64)> = self.mc.cut_edges().iter().map(|e| (e.source.min(e.target), e.source.max(e.target))).collect();
        v.sort();
        v
    }
}

/// Relative-difference coherence.
pub struct RelCoherence(pub f64);
impl Coherence for RelCoherence {
    fn disagrees(&self, a: f64, b: f64) -> bool {
        let m = a.abs().max(b.abs());
        m > 0.0 && (a - b).abs() / m > self.0
    }
}

/// Zero-while-neighbours-busy.
pub struct ZeroAbsence {
    pub busy_min: f64,
}
impl Absence for ZeroAbsence {
    fn silent_while_neighbours_busy(&self, own: f64, n: &[f64]) -> bool {
        !n.is_empty() && own == 0.0 && n.iter().filter(|x| **x >= self.busy_min).count() * 2 > n.len()
    }
}

/// Leader clusterer on L2 distance (stands in for ruvector-core HNSW; see ADR 10 replacement rule).
pub struct LeaderClusterer {
    pub radius: f64,
    leaders: Vec<Vec<f64>>,
}
impl LeaderClusterer {
    pub fn new(radius: f64) -> Self {
        Self { radius, leaders: vec![] }
    }
}
impl Clusterer for LeaderClusterer {
    fn assign(&mut self, f: &[f64]) -> u32 {
        for (i, l) in self.leaders.iter().enumerate() {
            let d: f64 = l.iter().zip(f).map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt();
            if d <= self.radius {
                return i as u32;
            }
        }
        self.leaders.push(f.to_vec());
        (self.leaders.len() - 1) as u32
    }
}

// ----------------------------------------------------------------------------------- CUSUM

/// Two-sided CUSUM. Baseline mean/sd are learned from the first `warmup` observations;
/// afterwards S+ / S- accumulate standardised deviations beyond slack `k`; alarm above `h`.
#[derive(Clone, Debug)]
pub struct Cusum {
    pub warmup: u32,
    pub k: f64,
    pub h: f64,
    /// Minimum standard deviation (guards constant baselines).
    pub sd_floor: f64,
    n: u32,
    mean: f64,
    m2: f64,
    pub s_pos: f64,
    pub s_neg: f64,
}
impl Cusum {
    pub fn new(warmup: u32, k: f64, h: f64, sd_floor: f64) -> Self {
        Cusum { warmup, k, h, sd_floor, n: 0, mean: 0.0, m2: 0.0, s_pos: 0.0, s_neg: 0.0 }
    }
    pub fn baseline(&self) -> f64 {
        self.mean
    }
}
impl Drift for Cusum {
    fn update(&mut self, x: f64) -> bool {
        if !x.is_finite() {
            return false;
        }
        if self.n < self.warmup {
            self.n += 1;
            let d = x - self.mean;
            self.mean += d / self.n as f64;
            self.m2 += d * (x - self.mean);
            return false;
        }
        let sd = (self.m2 / (self.n.max(2) - 1) as f64).sqrt().max(self.sd_floor);
        let z = (x - self.mean) / sd;
        self.s_pos = (self.s_pos + z - self.k).max(0.0);
        self.s_neg = (self.s_neg - z - self.k).max(0.0);
        self.s_pos > self.h || self.s_neg > self.h
    }
}

// ----------------------------------------------------------------------------------- ring

/// Bounded ring of micro-batches; when full the oldest batch is dropped and counted (ADR 8).
pub struct Ring {
    cap: usize,
    q: VecDeque<Vec<Record>>,
    pub dropped_batches: u64,
    pub dropped_records: u64,
}
impl Ring {
    pub fn new(cap: usize) -> Self {
        Ring { cap: cap.max(1), q: VecDeque::new(), dropped_batches: 0, dropped_records: 0 }
    }
    pub fn push(&mut self, batch: Vec<Record>) {
        if self.q.len() >= self.cap {
            if let Some(old) = self.q.pop_front() {
                self.dropped_batches += 1;
                self.dropped_records += old.len() as u64;
            }
        }
        self.q.push_back(batch);
    }
    pub fn pop(&mut self) -> Option<Vec<Record>> {
        self.q.pop_front()
    }
    pub fn len(&self) -> usize {
        self.q.len()
    }
    pub fn is_empty(&self) -> bool {
        self.q.is_empty()
    }
}

// ----------------------------------------------------------------------------------- memory service

#[derive(Clone, Debug)]
pub enum GroupKind {
    /// Same metric on peer components (e.g. one counter per zone): zero-while-neighbours-busy (hazard 2).
    Peers,
    /// Redundant measures of the same quantity: disagreement is hazard 4 (cross-signal).
    Redundant,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub kind: GroupKind,
    pub members: Vec<u64>,
}

/// A synthetic series with known value, interval and schedule (ADR 14). `path` lists series that
/// travel the same path and receive DEGRADATION when the canary fails.
#[derive(Clone, Debug)]
pub struct Canary {
    pub series: u64,
    pub value: f64,
    pub interval_ns: i64,
    pub max_lag_ms: u32,
    pub path: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct MemoryConfig {
    pub validity_ns: i64,
    pub busy_min: f64,
    pub coherence_tol: f64,
    pub ring_cap: usize,
    pub cusum_warmup: u32,
    pub cusum_k: f64,
    pub cusum_h: f64,
    /// Expected `format_version`; other values are hazard 9 (version mismatch).
    pub format_version: u8,
}
impl Default for MemoryConfig {
    fn default() -> Self {
        MemoryConfig { validity_ns: 60_000_000_000, busy_min: 1.0, coherence_tol: 0.5, ring_cap: 64,
            cusum_warmup: 20, cusum_k: 1.0, cusum_h: 8.0, format_version: FORMAT_VERSION }
    }
}

#[derive(Default)]
struct SeriesState {
    prev_v: Option<f64>,
    cur_v: Option<f64>,
    last_t: Option<i64>,
    last_seq_t: Option<i64>,
    version_bad: bool,
    drift: bool,
    lag: Option<Cusum>,
    interval: Option<Cusum>,
    hazard_rate: Option<Cusum>,
    batch_n: u32,
    batch_flagged: u32,
    canary_fail: bool,
}

pub struct Memory<T: Topology = RuvTopology> {
    pub cfg: MemoryConfig,
    pub ring: Ring,
    pub topology: T,
    groups: Vec<Group>,
    canaries: Vec<Canary>,
    state: BTreeMap<u64, SeriesState>,
    version: u16,
    coh: Box<dyn Coherence + Send>,
    abs: Box<dyn Absence + Send>,
    pub handle: std::sync::Arc<TableHandle>,
    series_cfg: Vec<(u64, SeriesConfig)>,
}

impl Memory<RuvTopology> {
    pub fn new(cfg: MemoryConfig) -> Self {
        Memory::with_topology(cfg, RuvTopology::new())
    }
}

impl<T: Topology> Memory<T> {
    pub fn with_topology(cfg: MemoryConfig, topology: T) -> Self {
        let coh = Box::new(RelCoherence(cfg.coherence_tol));
        let abs = Box::new(ZeroAbsence { busy_min: cfg.busy_min });
        Memory { ring: Ring::new(cfg.ring_cap), cfg, topology, groups: vec![], canaries: vec![], state: BTreeMap::new(),
            version: 1, coh, abs, handle: std::sync::Arc::new(TableHandle::new()), series_cfg: vec![] }
    }
    pub fn add_group(&mut self, g: Group) {
        for (i, a) in g.members.iter().enumerate() {
            for b in &g.members[i + 1..] {
                self.topology.add_edge(*a, *b, 1.0);
            }
        }
        self.groups.push(g);
    }
    pub fn add_canary(&mut self, c: Canary) {
        self.canaries.push(c);
    }
    /// Per-series hot-path config to republish with each table.
    pub fn set_series_configs(&mut self, v: Vec<(u64, SeriesConfig)>) {
        self.series_cfg = v;
    }

    /// Hot-path side: enqueue a micro-batch.
    pub fn submit(&mut self, batch: Vec<Record>) {
        self.ring.push(batch);
    }

    /// Cold-path side: drain the ring, analyse, and publish a new table valid until `now + validity`.
    pub fn run_once(&mut self, now: i64) -> u16 {
        while let Some(b) = self.ring.pop() {
            self.ingest(&b);
        }
        self.publish(now)
    }

    fn mk_cusum(&self, sd_floor: f64) -> Cusum {
        Cusum::new(self.cfg.cusum_warmup, self.cfg.cusum_k, self.cfg.cusum_h, sd_floor)
    }

    pub fn ingest(&mut self, batch: &[Record]) {
        for r in batch {
            if r.kind == Kind::Missing {
                continue;
            }
            let tmpl = (self.mk_cusum(20.0), self.mk_cusum(100_000_000.0), self.mk_cusum(0.1));
            let st = self.state.entry(r.series).or_default();
            // hazard 9: version mismatch
            if r.verdict.format_version != self.cfg.format_version {
                st.version_bad = true;
            }
            if r.v.is_finite() && r.kind != Kind::Summary {
                st.cur_v = Some(r.v);
            }
            // baselines: lag, interval, hazard rate (ADR 14)
            let lag = st.lag.get_or_insert(tmpl.0);
            if lag.update(r.verdict.lag_ms as f64) {
                st.drift = true;
            }
            if let Some(lt) = st.last_t {
                let iv = st.interval.get_or_insert(tmpl.1);
                if r.t1 > lt && iv.update((r.t1 - lt) as f64) {
                    st.drift = true;
                }
            }
            if r.t1 > st.last_t.unwrap_or(i64::MIN) {
                st.last_t = Some(r.t1);
            }
            st.batch_n += 1;
            if r.verdict.flags & HAZARD_MASK != 0 {
                st.batch_flagged += 1;
            }
            // canary checks
            if let Some(c) = self.canaries.iter().find(|c| c.series == r.series) {
                let mut bad = r.v != c.value || r.verdict.lag_ms > c.max_lag_ms
                    || r.verdict.flags & (F_OUT_OF_ORDER | F_MISSING | F_DELAYED | F_INFREQUENT) != 0;
                if let Some(lt) = st.last_seq_t {
                    if r.t1 <= lt || (r.t1 - lt - c.interval_ns).abs() > c.interval_ns / 2 {
                        bad = true;
                    }
                }
                st.last_seq_t = Some(r.t1);
                if bad {
                    st.canary_fail = true;
                }
            }
        }
        // hazard-rate baseline per ingest batch
        let tmpl = self.mk_cusum(0.05);
        for st in self.state.values_mut() {
            if st.batch_n > 0 {
                let hr = st.hazard_rate.get_or_insert(tmpl.clone());
                if hr.update(st.batch_flagged as f64 / st.batch_n as f64) {
                    st.drift = true;
                }
                st.batch_n = 0;
                st.batch_flagged = 0;
            }
        }
    }

    fn rate(&self, id: u64) -> Option<f64> {
        let s = self.state.get(&id)?;
        Some(s.cur_v? - s.prev_v.unwrap_or(0.0))
    }

    /// Compute cold flags for every known series.
    pub fn cold_flags(&self) -> BTreeMap<u64, u16> {
        let mut out: BTreeMap<u64, u16> = BTreeMap::new();
        let mut or = |id: u64, f: u16| *out.entry(id).or_insert(0) |= f;
        for g in &self.groups {
            let rates: Vec<(u64, f64)> = g.members.iter().filter_map(|m| self.rate(*m).map(|r| (*m, r))).collect();
            match g.kind {
                GroupKind::Peers => {
                    for (m, r) in &rates {
                        let others: Vec<f64> = rates.iter().filter(|(o, _)| o != m).map(|(_, x)| *x).collect();
                        if self.abs.silent_while_neighbours_busy(*r, &others) {
                            or(*m, F_ZEROED);
                        }
                    }
                }
                GroupKind::Redundant => {
                    if rates.len() == 2 {
                        if self.coh.disagrees(rates[0].1, rates[1].1) {
                            or(rates[0].0, F_CORRUPTED);
                            or(rates[1].0, F_CORRUPTED);
                        }
                    } else if rates.len() > 2 {
                        let mut s: Vec<f64> = rates.iter().map(|x| x.1).collect();
                        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        let med = s[s.len() / 2];
                        for (m, r) in &rates {
                            if self.coh.disagrees(*r, med) {
                                or(*m, F_CORRUPTED);
                            }
                        }
                    }
                }
            }
        }
        for (id, st) in &self.state {
            if st.version_bad {
                or(*id, F_COORDINATION);
            }
            if st.drift || st.canary_fail {
                or(*id, F_DEGRADATION);
            }
        }
        for c in &self.canaries {
            if self.state.get(&c.series).map_or(false, |s| s.canary_fail) {
                for p in &c.path {
                    or(*p, F_DEGRADATION);
                }
            }
        }
        out.retain(|_, f| *f != 0);
        out
    }

    /// Publish a new immutable table and roll the rate window.
    pub fn publish(&mut self, now: i64) -> u16 {
        let flags = self.cold_flags();
        self.version = self.version.wrapping_add(1).max(2);
        let t = ThresholdTable {
            version: self.version,
            cold_valid_until_ns: now.saturating_add(self.cfg.validity_ns),
            series: self.series_cfg.clone(),
            cold_flags: flags.into_iter().collect(),
        };
        self.handle.publish(t);
        for st in self.state.values_mut() {
            st.prev_v = st.cur_v;
            st.version_bad = false;
            st.canary_fail = false;
            st.drift = false;
        }
        self.version
    }
}
