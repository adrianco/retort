//! The cold-path service: consumes hot-path micro-batches, runs the cold checks
//! (hazards 2, 4-cross-signal, 9, 10) and publishes a new threshold table.

use crate::drift::{Cusum, CusumParams};
use crate::ring::BatchRing;
use crate::table::ThresholdTable;
use crate::traits::{Coherence, Drift, EdgeKind, RelativeCoherence, Topology};
use plausibility_core::{flag, Record};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Settings of the cold path. Defaults are the choices recorded in SPEC.md section 8.
#[derive(Clone, Debug)]
pub struct MemoryConfig {
    /// Micro-batches held between the hot path and the cold path.
    pub ring_capacity: usize,
    /// How long a published table stays valid after the newest record in the batch.
    pub validity_ns: i64,
    /// Hazard 2: a zero is suspicious when every feeding neighbour has |value| >= this.
    pub busy_threshold: f64,
    /// Hazard 4: relative tolerance between redundant measures.
    pub coherence_tol: f64,
    /// Hazard 10: canaries with their expected value.
    pub canaries: HashMap<u64, f64>,
    /// Hazard 10: canary lag above this (ms) is a failure.
    pub max_canary_lag_ms: u32,
    /// Hazard 10: two-sided CUSUM parameters applied to every series' lag.
    pub cusum: CusumParams,
    /// Hazard 9: schema version per series.
    pub schema_versions: HashMap<u64, u16>,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        MemoryConfig {
            ring_capacity: 64,
            validity_ns: 60_000_000_000,
            busy_threshold: 1.0,
            coherence_tol: 0.1,
            canaries: HashMap::new(),
            max_canary_lag_ms: 5_000,
            cusum: CusumParams::default(),
            schema_versions: HashMap::new(),
        }
    }
}

/// Lookup of adjacency per relation kind, built once from the topology.
struct Adjacency {
    feeds: HashMap<u64, Vec<u64>>,
    path: HashMap<u64, Vec<u64>>,
    redundant: Vec<(u64, u64)>,
    coordinates: Vec<(u64, u64)>,
}

fn undirected(pairs: Vec<(u64, u64)>) -> HashMap<u64, Vec<u64>> {
    let mut m: HashMap<u64, Vec<u64>> = HashMap::new();
    for (a, b) in pairs {
        m.entry(a).or_default().push(b);
        m.entry(b).or_default().push(a);
    }
    m
}

impl Adjacency {
    fn from(t: &dyn Topology) -> Adjacency {
        Adjacency {
            feeds: undirected(t.edges(EdgeKind::Feeds)),
            path: undirected(t.edges(EdgeKind::Path)),
            redundant: t.edges(EdgeKind::Redundant),
            coordinates: t.edges(EdgeKind::Coordinates),
        }
    }
}

pub struct MemoryService {
    cfg: MemoryConfig,
    adj: Adjacency,
    ring: BatchRing<Vec<Record>>,
    published: Arc<RwLock<Option<Arc<ThresholdTable>>>>,
    version: u16,
    coherence: RelativeCoherence,
    drift: HashMap<u64, Cusum>,
    last_canary_ns: HashMap<u64, i64>,
    tables_published: u64,
}

impl MemoryService {
    pub fn new(cfg: MemoryConfig, topology: &dyn Topology) -> MemoryService {
        MemoryService {
            adj: Adjacency::from(topology),
            ring: BatchRing::new(cfg.ring_capacity),
            coherence: RelativeCoherence { tol: cfg.coherence_tol },
            cfg,
            published: Arc::new(RwLock::new(None)),
            version: 0,
            drift: HashMap::new(),
            last_canary_ns: HashMap::new(),
            tables_published: 0,
        }
    }

    /// Hot-path side: hand over a micro-batch. Never blocks; drops the oldest when full.
    pub fn submit(&mut self, batch: Vec<Record>) -> bool {
        self.ring.push(batch)
    }

    /// Batches dropped because the ring was full (ADR 8).
    pub fn dropped_batches(&self) -> u64 {
        self.ring.dropped()
    }

    pub fn tables_published(&self) -> u64 {
        self.tables_published
    }

    /// Handle for the hot path to read the current table (atomic swap on publish).
    pub fn table_handle(&self) -> Arc<RwLock<Option<Arc<ThresholdTable>>>> {
        Arc::clone(&self.published)
    }

    /// Process everything in the ring and publish one table covering it. Returns the
    /// table published, or None if there was nothing to process.
    pub fn run(&mut self) -> Option<Arc<ThresholdTable>> {
        let batches = self.ring.drain();
        if batches.is_empty() {
            return None;
        }
        let records: Vec<Record> = batches.into_iter().flatten().collect();
        let mut latest: HashMap<u64, Record> = HashMap::new();
        let mut newest_ns = i64::MIN;
        for r in &records {
            latest.insert(r.series, *r);
            newest_ns = newest_ns.max(r.last_ns);
        }
        let mut flags: HashMap<u64, u16> = HashMap::new();
        let set = |flags: &mut HashMap<u64, u16>, s: u64, f: u16| {
            *flags.entry(s).or_insert(0) |= f;
        };

        // Hazard 2: a zero while every feeding neighbour is busy.
        for (&s, r) in &latest {
            if r.last != 0.0 {
                continue;
            }
            if let Some(ns) = self.adj.feeds.get(&s) {
                let busy = !ns.is_empty()
                    && ns.iter().all(|n| {
                        latest.get(n).is_some_and(|nr| nr.last.is_finite() && nr.last.abs() >= self.cfg.busy_threshold)
                    });
                if busy {
                    set(&mut flags, s, flag::ZEROED);
                }
            }
        }

        // Hazard 4 (cross-signal): redundant measures disagree.
        for &(a, b) in &self.adj.redundant {
            if let (Some(ra), Some(rb)) = (latest.get(&a), latest.get(&b)) {
                if self.coherence.disagree(ra.last, rb.last) {
                    set(&mut flags, a, flag::CORRUPTED);
                    set(&mut flags, b, flag::CORRUPTED);
                }
            }
        }

        // Hazard 9: coordinated series disagree on schema version.
        for &(a, b) in &self.adj.coordinates {
            let (va, vb) = (self.cfg.schema_versions.get(&a), self.cfg.schema_versions.get(&b));
            if let (Some(va), Some(vb)) = (va, vb) {
                if va != vb {
                    set(&mut flags, a, flag::COORDINATION);
                    set(&mut flags, b, flag::COORDINATION);
                }
            }
        }

        // Hazard 10a: canaries checked for value, lag and order; failure marks its path.
        for (&c, &expected) in &self.cfg.canaries {
            let Some(r) = latest.get(&c) else { continue };
            let last_seen = self.last_canary_ns.get(&c).copied().unwrap_or(i64::MIN);
            let bad_value = r.last.to_bits() != expected.to_bits();
            let bad_lag = r.verdict.lag_ms > self.cfg.max_canary_lag_ms;
            let bad_order = r.last_ns < last_seen;
            self.last_canary_ns.insert(c, r.last_ns.max(last_seen));
            if bad_value || bad_lag || bad_order {
                set(&mut flags, c, flag::DEGRADATION);
                for &p in self.adj.path.get(&c).into_iter().flatten() {
                    set(&mut flags, p, flag::DEGRADATION);
                }
            }
        }

        // Hazard 10b: two-sided CUSUM on each series' lag.
        let params = self.cfg.cusum;
        for (&s, r) in &latest {
            let det = self.drift.entry(s).or_insert_with(|| Cusum::new(params));
            if det.observe(r.verdict.lag_ms as f64) {
                set(&mut flags, s, flag::DEGRADATION);
            }
        }

        self.version = self.version.wrapping_add(1).max(1);
        self.tables_published += 1;
        let table = Arc::new(ThresholdTable {
            version: self.version,
            cold_flags: flags,
            cold_valid_until_ns: newest_ns.saturating_add(self.cfg.validity_ns),
        });
        *self.published.write().expect("table lock") = Some(Arc::clone(&table));
        Some(table)
    }
}
