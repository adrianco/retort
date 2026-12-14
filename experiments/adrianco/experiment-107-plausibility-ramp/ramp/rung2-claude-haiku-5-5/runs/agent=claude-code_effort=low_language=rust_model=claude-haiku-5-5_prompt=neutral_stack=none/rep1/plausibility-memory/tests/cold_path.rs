//! Cold-path behaviour (ADR 8, 10, 14): hazards 2, 4, 9, 10 and table publication.

use plausibility_core::flags;
use plausibility_memory::drift::Cusum;
use plausibility_memory::traits::{GapAbsence, MapClusterer, SimpleCoherence, StaticTopology, Tolerances};
use plausibility_memory::{Canary, ColdConfig, ColdPath, Observation};

const S: i64 = 1_000_000_000;

type Cold = ColdPath<StaticTopology, SimpleCoherence, GapAbsence, MapClusterer>;

fn obs(series: u64, t: i64, value: f64, flags_: u16, lag_ms: u32, version: u16) -> Observation {
    Observation { series, time_ns: t, value, flags: flags_, lag_ms, threshold_version: version }
}

fn cold(topo: StaticTopology, clusterer: MapClusterer, canaries: Vec<Canary>) -> Cold {
    ColdPath::new(
        ColdConfig { validity_ns: 10 * S, cusum_k: 0.5, cusum_h: 5.0, lag_baseline_ms: 0.0 },
        topo,
        SimpleCoherence { tol: Tolerances { zero_eps: 0.0, busy_level: 5.0, disagree_abs: 2.0 } },
        GapAbsence { gap_ns: 60 * S },
        clusterer,
        canaries,
        1,
    )
}

fn flags_of(t: &plausibility_core::ThresholdTable, series: u64) -> u16 {
    t.cold_flags.iter().find(|(s, _)| *s == series).map_or(0, |(_, f)| *f)
}

#[test]
fn zero_while_neighbours_busy_is_zeroed() {
    let mut topo = StaticTopology::default();
    topo.connect(1, 2);
    topo.connect(1, 3);
    let mut c = cold(topo, MapClusterer::default(), vec![]);
    c.ingest(&[
        obs(1, S, 0.0, 0, 0, 1),
        obs(2, S, 9.0, 0, 0, 1),
        obs(3, S, 8.0, 0, 0, 1),
    ]);
    let t = c.publish(S);
    assert_ne!(flags_of(&t, 1) & flags::ZEROED, 0);
    assert_eq!(flags_of(&t, 2) & flags::ZEROED, 0);
}

#[test]
fn zero_with_idle_neighbours_is_not_zeroed() {
    let mut topo = StaticTopology::default();
    topo.connect(1, 2);
    let mut c = cold(topo, MapClusterer::default(), vec![]);
    c.ingest(&[obs(1, S, 0.0, 0, 0, 1), obs(2, S, 0.5, 0, 0, 1)]);
    assert_eq!(flags_of(&c.publish(S), 1) & flags::ZEROED, 0);
}

#[test]
fn disagreeing_redundant_measures_are_corrupted() {
    let mut topo = StaticTopology::default();
    topo.redundant(10, 11);
    let mut c = cold(topo, MapClusterer::default(), vec![]);
    c.ingest(&[obs(10, S, 1.0, 0, 0, 1), obs(11, S, 50.0, 0, 0, 1)]);
    let t = c.publish(S);
    assert_ne!(flags_of(&t, 10) & flags::CORRUPTED, 0);
    assert_ne!(flags_of(&t, 11) & flags::CORRUPTED, 0);
}

#[test]
fn version_mismatch_in_cluster_is_coordination() {
    let mut cl = MapClusterer::default();
    cl.assign(20, 100);
    cl.assign(21, 100);
    let mut c = cold(StaticTopology::default(), cl, vec![]);
    c.ingest(&[obs(20, S, 1.0, 0, 0, 3), obs(21, S, 1.0, 0, 0, 2)]);
    let t = c.publish(S);
    assert_eq!(flags_of(&t, 20) & flags::COORDINATION, 0);
    assert_ne!(flags_of(&t, 21) & flags::COORDINATION, 0);
}

#[test]
fn failing_canary_raises_degradation() {
    let canary = Canary { series: 99, min: 0.0, max: 10.0, max_lag_ms: 100, max_interval_ns: S };
    let mut c = cold(StaticTopology::default(), MapClusterer::default(), vec![canary]);
    c.ingest(&[obs(99, S, 5.0, 0, 5, 1)]);
    assert_eq!(flags_of(&c.publish(S), 99) & flags::DEGRADATION, 0);
    c.ingest(&[obs(99, 2 * S, 5.0, 0, 500, 1)]); // lag too high
    assert_ne!(flags_of(&c.publish(2 * S), 99) & flags::DEGRADATION, 0);
}

#[test]
fn lag_drift_raises_degradation_and_stays_latched() {
    let mut c = cold(StaticTopology::default(), MapClusterer::default(), vec![]);
    for i in 0..10 {
        c.ingest(&[obs(5, i * S, 1.0, 0, 0, 1)]);
    }
    assert_eq!(flags_of(&c.publish(10 * S), 5) & flags::DEGRADATION, 0);
    for i in 10..40 {
        c.ingest(&[obs(5, i * S, 1.0, 0, 50, 1)]);
    }
    assert_ne!(flags_of(&c.publish(40 * S), 5) & flags::DEGRADATION, 0);
    assert_ne!(flags_of(&c.publish(41 * S), 5) & flags::DEGRADATION, 0);
}

#[test]
fn tables_are_versioned_and_carry_validity_deadlines() {
    let mut c = cold(StaticTopology::default(), MapClusterer::default(), vec![]);
    c.ingest(&[obs(1, S, 1.0, 0, 0, 1)]);
    let a = c.publish(5 * S);
    let b = c.publish(6 * S);
    assert_eq!(a.version + 1, b.version);
    assert_eq!(a.valid_until_ns, 15 * S);
    assert_eq!(b.valid_until_ns, 16 * S);
    assert_eq!(c.version(), b.version);
}

#[test]
fn cusum_detects_shift_directly() {
    use plausibility_memory::drift::Drift;
    let mut d = Cusum::new(0.0, 0.5, 3.0);
    assert!(!d.update(0.1));
    for _ in 0..10 {
        d.update(2.0);
    }
    assert!(d.alarmed());
}

#[test]
fn ring_overflow_is_counted_and_batches_feed_ingest() {
    use plausibility_memory::ring::BoundedRing;
    let mut ring = BoundedRing::new(8);
    for i in 0..20 {
        ring.push(obs(1, i * S, 1.0, 0, 0, 1));
    }
    assert_eq!(ring.dropped(), 12);
    let mut c = cold(StaticTopology::default(), MapClusterer::default(), vec![]);
    c.ingest(&ring.take_batch(100));
    assert_eq!(c.ingested, 8);
}
