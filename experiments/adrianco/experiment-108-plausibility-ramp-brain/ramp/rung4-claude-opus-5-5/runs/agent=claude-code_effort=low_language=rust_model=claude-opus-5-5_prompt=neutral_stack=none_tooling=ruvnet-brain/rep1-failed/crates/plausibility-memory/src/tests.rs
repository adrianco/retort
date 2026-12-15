use super::*;
use plausibility_core::{Config, ValueKind, MISSING};
use plausibility_sim::jsonl::run_ops;
use plausibility_sim::{catalog, score::score, series_id, simulate, topology, Scenario};

fn scenario(name: &str) -> Scenario {
    let p = format!("{}/../../scenarios/{name}.toml", env!("CARGO_MANIFEST_DIR"));
    Scenario::from_toml(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn cold_score(name: &str) -> plausibility_sim::score::Score {
    let sim = simulate(&scenario(name), &Config::default());
    let hot = run_ops(&sim.ops);
    let (rejudged, tables, _) = run_cold(&sim.ops, &hot, &sim.catalog, topology(), SEC);
    assert!(!tables.is_empty());
    score(&rejudged, &sim.truth)
}

#[test]
fn cold_hazards_detected_in_single_hazard_scenarios() {
    for (name, hazard) in
        [("02-zeroed", "zeroed"), ("09-coordination", "coordination"), ("10-degradation", "degradation")]
    {
        let s = cold_score(name);
        assert_eq!(s.per_hazard[hazard].detected, 1, "{name}");
        assert!(s.false_positive_rate < 0.01, "{name}: fp {}", s.false_positive_rate);
    }
}

#[test]
fn compound_scenarios_detected_by_hot_plus_cold() {
    for (name, hazards) in [
        ("zone-failure", vec!["zeroed", "too_rapid"]),
        ("canary-version-mismatch", vec!["coordination"]),
        ("slow-leak", vec!["degradation"]),
    ] {
        let s = cold_score(name);
        for h in hazards {
            assert_eq!(s.per_hazard[h].detected, s.per_hazard[h].injections, "{name} {h}");
        }
        assert!(s.false_positive_rate < 0.01, "{name}: fp {}", s.false_positive_rate);
    }
}

#[test]
fn clean_run_stays_clean_and_is_checked() {
    let sim = simulate(&scenario("clean"), &Config::default());
    let hot = run_ops(&sim.ops);
    let (rejudged, _, _) = run_cold(&sim.ops, &hot, &sim.catalog, topology(), SEC);
    let s = score(&rejudged, &sim.truth);
    assert_eq!(s.flagged_clean_samples, 0);
    assert!(rejudged.iter().all(|r| r.verdict.flags & UNCHECKED == 0));
}

#[test]
fn canary_failure_raises_degradation() {
    let cat = catalog();
    let mut cp = ColdPath::new(&cat, topology(), ColdConfig::default());
    let id = series_id("canary.a.value");
    assert_eq!(cp.observe(id, 0, 10_000_000, 42.0, 1) & DEGRADATION, 0);
    assert_ne!(cp.observe(id, SEC, SEC + 10_000_000, 41.0, 1) & DEGRADATION, 0);
    assert_ne!(cp.observe(id, 2 * SEC, 4 * SEC, 42.0, 1) & DEGRADATION, 0);
}

#[test]
fn mincut_locates_zeroed_node() {
    let cat = catalog();
    let mut cp = ColdPath::new(&cat, topology(), ColdConfig::default());
    for (n, v) in [("api.b.rps", 900.0), ("fraud.b.rps", 0.0), ("payment.b.rps", 880.0), ("api.a.rps", 5.0), ("fraud.a.rps", 5.0), ("payment.a.rps", 5.0)] {
        cp.observe(series_id(n), 0, 1, v, 1);
    }
    assert_eq!(cp.incoherent_boundary(&MinCutCoherence), vec!["fraud.b".to_string()]);
}

#[test]
fn table_feeds_back_into_hot_path() {
    let cat = catalog();
    let mut cp = ColdPath::new(&cat, topology(), ColdConfig::default());
    let pubr = Publisher::default();
    for (n, v) in [("api.b.rps", 900.0), ("payment.b.rps", 880.0), ("fraud.b.rps", 0.0)] {
        cp.observe(series_id(n), SEC, SEC + 1, v, 1);
    }
    pubr.publish(cp.table(2 * SEC, SEC));
    let t = pubr.load();
    assert_eq!(t.version, 1);
    let mut f = Filter::new(Config { cold_enabled: true, ..Config::default() });
    t.apply_to(&mut f);
    let mut out = Vec::new();
    let s = plausibility_core::Sample {
        series: series_id("fraud.b.rps"), seq: 1, event_ns: 2 * SEC, arrival_ns: 2 * SEC + 1, value: 0.0, kind: ValueKind::Gauge,
    };
    f.observe(&s, |r| out.push(*r));
    assert_eq!(out[0].verdict.flags, ZEROED);
    let mut s2 = s;
    s2.series = series_id("api.b.rps");
    f.observe(&s2, |r| out.push(*r));
    assert_eq!(out[1].verdict.flags, 0, "checked and clean");
    // expiry -> unchecked
    let mut s3 = s;
    s3.arrival_ns = 60 * SEC;
    s3.event_ns = 60 * SEC;
    f.observe(&s3, |r| out.push(*r));
    assert_eq!(out[2].verdict.flags & (UNCHECKED | ZEROED | MISSING), UNCHECKED);
}

#[test]
fn state_memory_recalls_incident_vs_healthy() {
    let cat = catalog();
    let windows = |name: &str| {
        let sim = simulate(&scenario(name), &Config::default());
        let hot = run_ops(&sim.ops);
        let (rj, _, _) = run_cold(&sim.ops, &hot, &sim.catalog, topology(), SEC);
        (0..18)
            .map(|w| {
                let (a, b) = (w * 10 * SEC, (w + 1) * 10 * SEC);
                let recs: Vec<_> = rj.iter().filter(|r| r.last_ns >= a && r.last_ns < b).copied().collect();
                embed_window(&cat, &recs)
            })
            .collect::<Vec<_>>()
    };
    let healthy = windows("clean");
    let incident = windows("zone-failure");
    let mem = StateMemory::new(healthy[0].len());
    for w in &healthy[..10] {
        mem.remember(w.clone(), "healthy");
    }
    for w in &incident[7..9] {
        mem.remember(w.clone(), "zone-failure");
    }
    assert_eq!(mem.len(), 12);
    assert_eq!(mem.recall(healthy[15].clone()).unwrap().0, "healthy");
    assert_eq!(mem.recall(incident[9].clone()).unwrap().0, "zone-failure");
}

#[test]
fn template_clustering_groups_near_duplicates() {
    let mut c = VectorClusterer::new(0.3);
    let (a, new_a) = c.assign("connection to fraud-b-7 timed out after 3000 ms");
    let (b, new_b) = c.assign("connection to fraud-b-9 timed out after 2950 ms");
    let (d, _) = c.assign("connection from fraud-c-1 timed out after 12 ms on retry");
    let (e, new_e) = c.assign("payment declined: insufficient funds");
    assert!(new_a && !new_b && new_e);
    assert_eq!(a, b);
    assert_eq!(a, d, "near-duplicate joins the cluster");
    assert_ne!(a, e);
    assert_eq!(c.clusters(), 2);
}

