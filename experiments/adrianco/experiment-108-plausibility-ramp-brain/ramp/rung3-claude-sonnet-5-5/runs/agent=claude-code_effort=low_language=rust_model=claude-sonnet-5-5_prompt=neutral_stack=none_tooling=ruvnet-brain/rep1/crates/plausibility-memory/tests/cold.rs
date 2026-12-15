use plausibility_core::*;
use plausibility_memory::*;
use plausibility_sim::{codec, sim};
use std::path::PathBuf;

fn recs(name: &str) -> (Vec<Record>, sim::Generated) {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(format!("{name}.toml"));
    let g = sim::generate(&sim::load_scenario(&std::fs::read_to_string(p).unwrap()).unwrap()).unwrap();
    (codec::run_filter(&g.input).unwrap(), g)
}

fn rec(series: u64, t: i64, v: f64) -> Record {
    let verdict = Verdict { confidence: 255, action: 0, flags: 0, suppressed: 0, lag_ms: 20, format_version: 1, rung: 0, threshold_version: 1 };
    Record { series, kind: Kind::Sample, t0: t, t1: t, a: t + 20_000_000, v, sum: v, min: v, max: v, verdict }
}

#[test]
fn cusum_two_sided() {
    let mut up = Cusum::new(10, 0.5, 5.0, 1.0);
    let mut dn = Cusum::new(10, 0.5, 5.0, 1.0);
    for i in 0..10 { assert!(!up.update(100.0 + (i % 2) as f64)); dn.update(100.0 + (i % 2) as f64); }
    for _ in 0..3 { assert!(!up.update(100.5)); }
    let mut alarm = false;
    for _ in 0..20 { alarm |= up.update(105.0); }
    assert!(alarm);
    let mut alarm = false;
    for _ in 0..20 { alarm |= dn.update(95.0); }
    assert!(alarm && dn.s_neg > 5.0);
}

#[test]
fn ring_drops_oldest_and_counts() {
    let mut r = Ring::new(2);
    for i in 0..5 { r.push(vec![rec(1, i, 1.0)]); }
    assert_eq!(r.len(), 2);
    assert_eq!(r.dropped_batches, 3);
    assert_eq!(r.dropped_records, 3);
    assert_eq!(r.pop().unwrap()[0].t1, 3);
}

#[test]
fn topology_boundary_uses_ruvector_mincut() {
    let mut t = RuvTopology::new();
    for (a, b) in [(1, 2), (2, 3), (1, 3)] { t.add_edge(a, b, 5.0); }
    for (a, b) in [(4, 5), (5, 6), (4, 6)] { t.add_edge(a, b, 5.0); }
    t.add_edge(3, 4, 1.0);
    assert_eq!(t.boundary(), vec![(3, 4)]);
    assert!(t.neighbours(3).contains(&4));
}

#[test]
fn zero_while_neighbours_busy_is_hazard_2() {
    let mut m = Memory::new(MemoryConfig::default());
    m.add_group(Group { kind: GroupKind::Peers, members: vec![1, 2, 3] });
    m.submit(vec![rec(1, 1, 0.0), rec(2, 1, 0.0), rec(3, 1, 0.0)]);
    m.run_once(0); // roll the window
    m.submit(vec![rec(1, 2, 0.0), rec(2, 2, 500.0), rec(3, 2, 480.0)]);
    m.run_once(1);
    let t = m.handle.load().unwrap();
    assert_eq!(t.cold_flags, vec![(1, F_ZEROED)]);
    assert!(t.cold_valid_until_ns > 1);
}

#[test]
fn redundant_disagreement_and_version_mismatch() {
    let mut m = Memory::new(MemoryConfig::default());
    m.add_group(Group { kind: GroupKind::Redundant, members: vec![10, 11, 12] });
    let mut bad = rec(12, 1, 100.0);
    bad.verdict.format_version = 2;
    m.submit(vec![rec(10, 1, 100.0), rec(11, 1, 100.0), bad, rec(12, 1, 900.0)]);
    m.run_once(0);
    let f: std::collections::BTreeMap<_, _> = m.handle.load().unwrap().cold_flags.iter().cloned().collect();
    assert_eq!(f[&12], F_CORRUPTED | F_COORDINATION);
    assert!(!f.contains_key(&10));
}

#[test]
fn canary_failure_flags_its_path() {
    let mut m = Memory::new(MemoryConfig::default());
    m.add_canary(Canary { series: 99, value: 42.0, interval_ns: 1_000_000_000, max_lag_ms: 100, path: vec![5, 6] });
    m.submit(vec![rec(99, 1_000_000_000, 42.0), rec(99, 2_000_000_000, 42.0), rec(99, 3_000_000_000, 41.0)]);
    m.run_once(0);
    let f: std::collections::BTreeMap<_, _> = m.handle.load().unwrap().cold_flags.iter().cloned().collect();
    assert_eq!(f[&5], F_DEGRADATION);
    assert_eq!(f[&99], F_DEGRADATION);
    // healthy canary raises nothing
    let mut m = Memory::new(MemoryConfig::default());
    m.add_canary(Canary { series: 99, value: 42.0, interval_ns: 1_000_000_000, max_lag_ms: 100, path: vec![5] });
    m.submit((1..5).map(|i| rec(99, i * 1_000_000_000, 42.0)).collect());
    m.run_once(0);
    assert!(m.handle.load().unwrap().cold_flags.is_empty());
}

#[test]
fn cusum_detects_simulated_degradation_and_not_clean() {
    let target = fnv("payment.a.requests_total");
    let (r, _) = recs("degradation");
    let mut m = Memory::new(MemoryConfig::default());
    let mut hit = false;
    for chunk in r.chunks(500) {
        m.submit(chunk.to_vec());
        m.run_once(0);
        hit |= m.handle.load().unwrap().cold_flags.iter().any(|(s, f)| *s == target && f & F_DEGRADATION != 0);
    }
    assert!(hit, "degradation not detected");
    let (r, _) = recs("clean");
    let mut m = Memory::new(MemoryConfig::default());
    for chunk in r.chunks(500) {
        m.submit(chunk.to_vec());
        m.run_once(0);
        assert!(m.handle.load().unwrap().cold_flags.is_empty(), "false positive on clean run: {:?}", m.handle.load().unwrap().cold_flags);
    }
}

#[test]
fn table_reaches_hot_path_with_version() {
    let mut m = Memory::new(MemoryConfig::default());
    let v = m.run_once(5);
    let mut core = Core::new(Config { cold_required: true, ..Config::default() });
    assert!(core.poll_table(&m.handle));
    let mut out = vec![];
    core.observe(&Sample { series: 1, t: 10, a: 10, seq: None, v: 1.0 }, &mut |r| out.push(*r));
    assert_eq!(out[0].verdict.threshold_version, v);
}

fn fnv(name: &str) -> u64 { codec::fnv1a(name) }
