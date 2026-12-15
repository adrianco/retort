use plausibility_core::{flag, Record, Verdict};
use plausibility_memory::drift::{Cusum, CusumParams};
use plausibility_memory::ring::BatchRing;
use plausibility_memory::table::{cold_outcome, ThresholdTable, COLD_MASK};
use plausibility_memory::traits::{Coherence, Drift, EdgeKind, RelativeCoherence, Topology};
use plausibility_memory::{GraphTopology, MemoryConfig, MemoryService, StaticTopology};
use std::collections::HashMap;

fn rec(series: u64, value: f64, lag_ms: u32, last_ns: i64) -> Record {
    Record {
        series,
        verdict: Verdict {
            confidence: 255,
            action: 0,
            flags: 0,
            suppressed: 0,
            lag_ms,
            format_version: 1,
            rung: 0,
            threshold_version: 1,
        },
        count: 1,
        sum: value,
        min: value,
        max: value,
        last: value,
        first_ns: last_ns,
        last_ns,
    }
}

fn topo(edges: Vec<(EdgeKind, u64, u64)>) -> StaticTopology {
    StaticTopology { edges }
}

#[test]
fn ring_drops_oldest_and_counts() {
    let mut r = BatchRing::new(2);
    assert!(!r.push(1));
    assert!(!r.push(2));
    assert!(r.push(3));
    assert_eq!(r.dropped(), 1);
    assert_eq!(r.drain(), vec![2, 3]);
    assert!(r.is_empty());
}

#[test]
fn coherence_is_relative() {
    let c = RelativeCoherence { tol: 0.1 };
    assert!(!c.disagree(10.0, 10.5));
    assert!(c.disagree(10.0, 12.0));
    assert!(!c.disagree(0.0, 0.0));
    assert!(c.disagree(f64::NAN, 1.0));
}

#[test]
fn cusum_detects_step_and_is_quiet_on_constant() {
    let mut quiet = Cusum::new(CusumParams::default());
    assert!((0..500).all(|_| !quiet.observe(10.0)));
    let mut d = Cusum::new(CusumParams::default());
    for _ in 0..8 {
        d.observe(10.0);
    }
    assert!((0..50).any(|_| d.observe(20.0)), "a step of 10 on baseline 10 must raise drift");
}

#[test]
fn table_expiry_and_missing_table_are_unchecked() {
    let mut flags = HashMap::new();
    flags.insert(3u64, flag::ZEROED | flag::UNCHECKED);
    let t = ThresholdTable { version: 1, cold_flags: flags, cold_valid_until_ns: 100 };
    let ok = cold_outcome(Some(&t), 3, 50);
    assert!(!ok.unchecked);
    assert_eq!(ok.flags, flag::ZEROED);
    assert_eq!(ok.flags & !COLD_MASK, 0, "only cold bits are taken from the table");
    assert!(cold_outcome(Some(&t), 3, 101).unchecked);
    assert!(cold_outcome(None, 3, 0).unchecked);
}

#[test]
fn hazard2_zero_while_neighbours_busy() {
    // 2 and 3 feed 1. Series 1 reads zero while both feeders are busy.
    let t = topo(vec![(EdgeKind::Feeds, 2, 1), (EdgeKind::Feeds, 3, 1)]);
    let mut svc = MemoryService::new(MemoryConfig::default(), &t);
    svc.submit(vec![rec(1, 0.0, 0, 10), rec(2, 5.0, 0, 10), rec(3, 7.0, 0, 10)]);
    let table = svc.run().unwrap();
    assert_ne!(table.cold_flags[&1] & flag::ZEROED, 0);

    // a zero with an idle feeder is not flagged
    svc.submit(vec![rec(1, 0.0, 0, 20), rec(2, 0.0, 0, 20), rec(3, 7.0, 0, 20)]);
    let table = svc.run().unwrap();
    assert_eq!(table.cold_flags.get(&1).copied().unwrap_or(0) & flag::ZEROED, 0);
}

#[test]
fn hazard4_redundant_measures_disagree() {
    let t = topo(vec![(EdgeKind::Redundant, 10, 11)]);
    let mut svc = MemoryService::new(MemoryConfig::default(), &t);
    svc.submit(vec![rec(10, 100.0, 0, 1), rec(11, 50.0, 0, 1)]);
    let table = svc.run().unwrap();
    assert_ne!(table.cold_flags[&10] & flag::CORRUPTED, 0);
    assert_ne!(table.cold_flags[&11] & flag::CORRUPTED, 0);
}

#[test]
fn hazard9_version_mismatch_on_coordinated_series() {
    let t = topo(vec![(EdgeKind::Coordinates, 20, 21)]);
    let mut cfg = MemoryConfig::default();
    cfg.schema_versions.insert(20, 1);
    cfg.schema_versions.insert(21, 2);
    let mut svc = MemoryService::new(cfg, &t);
    svc.submit(vec![rec(20, 1.0, 0, 1), rec(21, 1.0, 0, 1)]);
    let table = svc.run().unwrap();
    assert_ne!(table.cold_flags[&20] & flag::COORDINATION, 0);
}

#[test]
fn hazard10_canary_failure_marks_its_path() {
    let t = topo(vec![(EdgeKind::Path, 30, 31)]);
    let mut cfg = MemoryConfig::default();
    cfg.canaries.insert(30, 42.0);
    let mut svc = MemoryService::new(cfg, &t);
    svc.submit(vec![rec(30, 42.0, 0, 1), rec(31, 1.0, 0, 1)]);
    let ok = svc.run().unwrap();
    assert_eq!(ok.cold_flags.get(&30).copied().unwrap_or(0) & flag::DEGRADATION, 0);
    svc.submit(vec![rec(30, 41.0, 0, 2), rec(31, 1.0, 0, 2)]);
    let bad = svc.run().unwrap();
    assert_ne!(bad.cold_flags[&30] & flag::DEGRADATION, 0);
    assert_ne!(bad.cold_flags[&31] & flag::DEGRADATION, 0);
}

#[test]
fn hazard10_cusum_on_lag_raises_degradation() {
    let t = topo(vec![]);
    let mut svc = MemoryService::new(MemoryConfig::default(), &t);
    let mut raised = false;
    for i in 0..40i64 {
        let lag = if i < 10 { 100 } else { 3000 };
        svc.submit(vec![rec(40, 1.0, lag, i)]);
        let table = svc.run().unwrap();
        raised |= table.cold_flags.get(&40).copied().unwrap_or(0) & flag::DEGRADATION != 0;
    }
    assert!(raised);
}

#[test]
fn publishes_versioned_tables_visible_through_handle() {
    let t = topo(vec![]);
    let mut svc = MemoryService::new(MemoryConfig::default(), &t);
    let handle = svc.table_handle();
    assert!(handle.read().unwrap().is_none());
    svc.submit(vec![rec(1, 1.0, 0, 1_000)]);
    let a = svc.run().unwrap();
    svc.submit(vec![rec(1, 1.0, 0, 2_000)]);
    let b = svc.run().unwrap();
    assert_eq!(b.version, a.version + 1);
    assert_eq!(b.cold_valid_until_ns, 2_000 + MemoryConfig::default().validity_ns);
    let cur = handle.read().unwrap().clone().unwrap();
    assert_eq!(cur.version, b.version);
    assert!(svc.run().is_none());
}

#[test]
fn ring_overflow_is_counted_by_service() {
    let t = topo(vec![]);
    let cfg = MemoryConfig { ring_capacity: 2, ..MemoryConfig::default() };
    let mut svc = MemoryService::new(cfg, &t);
    for i in 0..5 {
        svc.submit(vec![rec(1, 1.0, 0, i)]);
    }
    assert_eq!(svc.dropped_batches(), 3);
}

#[test]
fn ruvector_graph_topology_feeds_the_service() {
    let big = 1u64 << 60; // above 2^53: ids travel as decimal strings
    let g = GraphTopology::new();
    g.relate(EdgeKind::Redundant, big, big + 1);
    g.relate(EdgeKind::Feeds, 5, 6);
    assert_eq!(g.edges(EdgeKind::Redundant), vec![(big, big + 1)]);
    let mut svc = MemoryService::new(MemoryConfig::default(), &g);
    svc.submit(vec![rec(big, 100.0, 0, 1), rec(big + 1, 10.0, 0, 1)]);
    let table = svc.run().unwrap();
    assert_ne!(table.cold_flags[&big] & flag::CORRUPTED, 0);
}
