//! Cold path (`plausibility-memory`). Each ruVector role from ADR 10 is a
//! trait here with a small dependency-free implementation; the ruVector crate
//! can be substituted behind the trait without touching callers.
pub mod drift;
pub mod drain;
pub mod cluster;
pub mod state;
pub mod ring;

use plausibility_core::{flags, Kind, Output};
use std::collections::BTreeMap;

pub use drift::{Cusum, Drift};

/// Hazards decided on the hot path (bits 0, 2-7).
pub const HOT_HAZARDS: u16 = flags::MISSING | flags::OVERFLOW | flags::CORRUPTED | flags::OUT_OF_ORDER | flags::TOO_RAPID | flags::INFREQUENT | flags::DELAYED;

/// What a series is, as declared by the simulator topology (ADR 12).
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesMeta {
    pub id: u64,
    pub service: u32,
    pub zone: u32,
    pub metric: u32,
    pub counter: bool,
    pub version: String,
    /// Canary: expected constant value.
    pub canary_value: Option<f64>,
    pub interval_ns: i64,
}

/// `ruvector-graph` role: peers and upstream neighbours of a series.
pub trait Topology {
    /// Same signal in other replicas (other zones).
    fn peers(&self, id: u64) -> Vec<u64>;
    /// Series whose rate should match this one's (redundant measure).
    fn upstream(&self, id: u64) -> Option<u64>;
    fn meta(&self, id: u64) -> Option<&SeriesMeta>;
    fn all(&self) -> Vec<u64>;
}

/// Declared topology: services chained api -> fraud -> payment per zone.
#[derive(Clone, Debug, Default)]
pub struct DeclaredTopology { pub series: BTreeMap<u64, SeriesMeta>, pub chain: Vec<u32> }

impl DeclaredTopology {
    pub fn new(series: Vec<SeriesMeta>, chain: Vec<u32>) -> Self { DeclaredTopology { series: series.into_iter().map(|m| (m.id, m)).collect(), chain } }
}

impl Topology for DeclaredTopology {
    fn peers(&self, id: u64) -> Vec<u64> {
        let Some(m) = self.series.get(&id) else { return vec![] };
        self.series.values().filter(|o| o.id != id && o.service == m.service && o.metric == m.metric).map(|o| o.id).collect()
    }
    fn upstream(&self, id: u64) -> Option<u64> {
        let m = self.series.get(&id)?;
        if !m.counter || m.metric != 1 { return None; }
        let pos = self.chain.iter().position(|&s| s == m.service)?;
        if pos == 0 { return None; }
        let up = self.chain[pos - 1];
        self.series.values().find(|o| o.service == up && o.zone == m.zone && o.metric == m.metric).map(|o| o.id)
    }
    fn meta(&self, id: u64) -> Option<&SeriesMeta> { self.series.get(&id) }
    fn all(&self) -> Vec<u64> { self.series.keys().copied().collect() }
}

/// `prime-radiant` role: disagreement between related signals.
pub trait Coherence {
    /// Returns true if the two rates contradict each other.
    fn contradicts(&self, a: f64, b: f64) -> bool;
}

/// Relative disagreement above `ratio` with an absolute floor.
pub struct RatioCoherence { pub ratio: f64, pub floor: f64 }
impl Coherence for RatioCoherence {
    fn contradicts(&self, a: f64, b: f64) -> bool {
        let d = (a - b).abs();
        d > self.floor && d > self.ratio * a.abs().max(b.abs())
    }
}

/// `ruvector-perception` role: a signal silent (zero) while its peers react.
pub trait Absence {
    fn silent(&self, value: f64, peer_values: &[f64]) -> bool;
}
pub struct ZeroWhilePeersActive { pub min_active_peers: usize }
impl Absence for ZeroWhilePeersActive {
    fn silent(&self, value: f64, peers: &[f64]) -> bool { value == 0.0 && peers.iter().filter(|&&p| p > 0.0).count() >= self.min_active_peers }
}

/// One published threshold-table entry (ADR 8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColdEntry { pub series: u64, pub flags: u16, pub valid_until_ns: i64 }

#[derive(Clone, Debug, PartialEq)]
pub struct ThresholdTable { pub version: u16, pub entries: Vec<ColdEntry> }

#[derive(Clone, Debug, Default)]
struct Track {
    last: Option<(i64, f64)>,
    prev: Option<(i64, f64)>,
    rate: Option<f64>,
    seen_in_batch: bool,
    flags: u16,
    cusum: Option<Cusum>,
    canary_last_ns: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ColdConfig {
    pub validity_ns: i64,
    pub cusum_k: f64,
    pub cusum_h: f64,
    pub cusum_warmup: usize,
    pub canary_tolerance: f64,
}
impl Default for ColdConfig {
    fn default() -> Self { ColdConfig { validity_ns: 3_000_000_000, cusum_k: 20.0, cusum_h: 2000.0, cusum_warmup: 10, canary_tolerance: 1e-9 } }
}

/// The cold-path service, fed micro-batches of hot-path output.
pub struct ColdPath<T: Topology> {
    pub topology: T,
    pub cfg: ColdConfig,
    coherence: RatioCoherence,
    absence: ZeroWhilePeersActive,
    tracks: BTreeMap<u64, Track>,
    version: u16,
    pub feedback: state::Feedback,
}

impl<T: Topology> ColdPath<T> {
    pub fn new(topology: T, cfg: ColdConfig) -> Self {
        ColdPath { topology, cfg, coherence: RatioCoherence { ratio: 0.5, floor: 20.0 }, absence: ZeroWhilePeersActive { min_active_peers: 2 }, tracks: BTreeMap::new(), version: 0, feedback: state::Feedback::default() }
    }

    pub fn set_version(&mut self, id: u64, version: &str) where T: TopologyMut { self.topology.set_version(id, version); }

    /// Ingest one micro-batch of hot-path records.
    pub fn ingest(&mut self, batch: &[Output]) {
        for t in self.tracks.values_mut() { t.seen_in_batch = false; }
        let (k, h, warm) = (self.cfg.cusum_k, self.cfg.cusum_h, self.cfg.cusum_warmup);
        for o in batch {
            if o.kind == Kind::Missing { continue; }
            let t = self.tracks.entry(o.series).or_default();
            let hot = o.verdict.flags & HOT_HAZARDS;
            if hot != 0 {
                // A hot-flagged record breaks the rate chain: rates never span it.
                t.prev = None; t.last = None; t.rate = None;
            } else if o.value.is_finite() {
                t.prev = t.last;
                t.last = Some((o.last_ns, o.value));
                t.rate = match (t.prev, t.last) {
                    (Some((t0, v0)), Some((t1, v1))) if t1 > t0 && v1 >= v0 => Some((v1 - v0) * 1e9 / (t1 - t0) as f64),
                    _ => None,
                };
            }
            t.seen_in_batch = true;
            // Drift tracks only lag the hot path has not already explained.
            if o.kind == Kind::Sample && o.verdict.flags & (flags::DELAYED | flags::OUT_OF_ORDER | flags::MISSING) == 0 {
                let c = t.cusum.get_or_insert_with(|| Cusum::new(k, h, warm));
                c.update(o.verdict.lag_ms as f64);
            }
        }
    }

    /// Compute cold flags and publish a new threshold table at stream time `now_ns`.
    pub fn publish(&mut self, now_ns: i64) -> ThresholdTable {
        self.version = self.version.wrapping_add(1);
        let ids = self.topology.all();
        let mut entries = Vec::with_capacity(ids.len());
        for &id in &ids {
            let Some(meta) = self.topology.meta(id).cloned() else { continue };
            let seen = self.tracks.get(&id).map(|t| t.seen_in_batch).unwrap_or(false);
            if !seen {
                let prev = self.tracks.get(&id).map(|t| t.flags).unwrap_or(0);
                entries.push(ColdEntry { series: id, flags: prev, valid_until_ns: now_ns + self.cfg.validity_ns });
                continue;
            }
            let mut f = 0u16;
            let track = self.tracks.get(&id).cloned().unwrap_or_default();
            // Hazard 2: zeroed while peers active (gauges by value, counters by rate).
            let peers = self.topology.peers(id);
            let mine = if meta.counter { track.rate } else { track.last.map(|x| x.1) };
            if let Some(v) = mine {
                let pv: Vec<f64> = peers.iter().filter_map(|p| self.tracks.get(p)).filter_map(|t| if meta.counter { t.rate } else { t.last.map(|x| x.1) }).collect();
                if self.absence.silent(v, &pv) { f |= flags::ZEROED; }
            }
            // Hazard 4: redundant measure disagrees.
            if let (Some(up), Some(r)) = (self.topology.upstream(id), track.rate) {
                if let Some(ur) = self.tracks.get(&up).and_then(|t| t.rate) {
                    if self.coherence.contradicts(r, ur) { f |= flags::CORRUPTED; }
                }
            }
            // Hazard 9: version differs from the majority of the same service.
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            for o in ids.iter().filter_map(|i| self.topology.meta(*i)).filter(|o| o.service == meta.service) { *counts.entry(o.version.as_str()).or_default() += 1; }
            if let Some((maj, n)) = counts.iter().max_by_key(|(_, n)| **n) {
                if *maj != meta.version && *n > 1 { f |= flags::COORDINATION; }
            }
            // Hazard 10: drift in lag, and canary checks.
            if track.cusum.as_ref().map(|c| c.alarm()).unwrap_or(false) { f |= flags::DEGRADATION; }
            if let Some(expect) = meta.canary_value {
                if let Some((t1, v)) = track.last {
                    if (v - expect).abs() > self.cfg.canary_tolerance { f |= flags::DEGRADATION; }
                    if let Some(t0) = track.canary_last_ns { if t1 - t0 > meta.interval_ns * 5 / 2 { f |= flags::DEGRADATION; } }
                }
            }
            f = self.feedback.apply(id, f);
            let tr = self.tracks.get_mut(&id).unwrap();
            tr.flags = f;
            if meta.canary_value.is_some() { tr.canary_last_ns = tr.last.map(|x| x.0); }
            entries.push(ColdEntry { series: id, flags: f, valid_until_ns: now_ns + self.cfg.validity_ns });
        }
        ThresholdTable { version: self.version, entries }
    }
}

/// Topologies whose declared versions can be updated.
pub trait TopologyMut { fn set_version(&mut self, id: u64, version: &str); }
impl TopologyMut for DeclaredTopology {
    fn set_version(&mut self, id: u64, version: &str) { if let Some(m) = self.series.get_mut(&id) { m.version = version.to_string(); } }
}

#[cfg(test)]
mod tests;
