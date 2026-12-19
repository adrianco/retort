//! The model system (ADR 12): the payment topology, its declared graph, correlated telemetry,
//! the cluster flood fixture (ADR 20) and the sketch in run and summary records (ADR 6).

use plausibility_core::Kind;
use plausibility_sim::codec::{decode_record, encode_record};
use plausibility_sim::generate::{generate, Input};
use plausibility_sim::runner::run;
use plausibility_sim::scenario::Scenario;
use plausibility_sim::telemetry::telemetry;
use plausibility_sim::topology::{declared, CHAIN, OBSERVABILITY, ZONES};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scenario(name: &str) -> Scenario {
    Scenario::load(&root().join("scenarios").join(format!("{name}.toml")))
        .unwrap()
        .0
}

fn telemetry_values(sc: &Scenario) -> Vec<Value> {
    telemetry(sc)
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

const SEC: i64 = 1_000_000_000;

#[test]
fn the_model_replicates_the_payment_chain_across_three_zones_with_an_observability_path() {
    let sc = scenario("clean");
    let names: Vec<String> = sc.series().iter().map(|s| s.name.clone()).collect();
    for zone in ZONES {
        for c in CHAIN {
            assert!(
                names
                    .iter()
                    .any(|n| n.starts_with(&format!("{c}.")) && n.ends_with(&format!(".{zone}"))),
                "{c} in zone {zone}"
            );
        }
        for c in OBSERVABILITY {
            assert!(
                names
                    .iter()
                    .any(|n| n.starts_with(&format!("{c}.")) && n.ends_with(&format!(".{zone}"))),
                "{c} in zone {zone}"
            );
        }
    }
    // Eight metric series per zone, zone-major ids from 1.
    assert_eq!(sc.series().len(), 24);
    assert_eq!(sc.series()[0].id, 1);
    assert_eq!(sc.series()[23].id, 24);

    let d = declared();
    assert_eq!(
        d.nodes
            .iter()
            .filter(|n| n.component == "payment-service")
            .count(),
        3
    );
    assert!(d.edges.contains(&(
        "fraud-gateway.b".to_string(),
        "payment-service.b".to_string()
    )));
    assert!(d
        .nodes
        .iter()
        .any(|n| n.component == "autoscaler" && n.zone == "c"));
    assert!(d.nodes.iter().any(|n| n.id == "ai-sre-agent"));
    assert!(d.nodes.iter().any(|n| n.id == "operator"));
}

#[test]
fn the_telemetry_starts_with_the_declared_topology_and_has_logs_and_traces_from_controllers() {
    let sc = scenario("h04-corrupted");
    let lines = telemetry_values(&sc);
    assert_eq!(lines[0]["type"], "topology");
    assert_eq!(
        lines[0]["declared"]["nodes"].as_array().unwrap().len(),
        declared().nodes.len()
    );
    let spans = lines.iter().filter(|v| v["type"] == "span").count();
    assert!(spans > 1000, "{spans} spans");
    for controller in ["autoscaler", "ai-sre-agent", "operator"] {
        assert!(
            lines
                .iter()
                .any(|v| v["type"] == "log" && v["component"] == controller),
            "{controller} logs"
        );
    }
}

#[test]
fn a_trace_follows_the_chain_and_each_span_ends_after_it_starts() {
    let sc = scenario("clean");
    let lines = telemetry_values(&sc);
    let first = lines.iter().find(|v| v["type"] == "span").unwrap();
    let trace = first["trace_id"].as_str().unwrap();
    let spans: Vec<&Value> = lines
        .iter()
        .filter(|v| v["type"] == "span" && v["trace_id"] == trace)
        .collect();
    let order: Vec<&str> = spans
        .iter()
        .map(|s| s["component"].as_str().unwrap())
        .collect();
    assert_eq!(
        order,
        ["customer", "api", "fraud-gateway", "payment-service"]
    );
    assert!(spans[0]["parent_span_id"].is_null());
    assert_eq!(spans[1]["parent_span_id"], spans[0]["span_id"]);
    for s in &spans {
        assert!(s["end_ns"].as_i64().unwrap() >= s["start_ns"].as_i64().unwrap());
    }
}

#[test]
fn payment_errors_and_api_delays_in_the_traces_are_the_injected_intervals() {
    // h01: the payment throughput of zone a is missing from 100 s to 160 s, so its spans error.
    let lines = telemetry_values(&scenario("h01-missing"));
    let errors: Vec<i64> = lines
        .iter()
        .filter(|v| v["type"] == "span" && v["status"] == "error")
        .map(|v| v["start_ns"].as_i64().unwrap())
        .collect();
    assert!(!errors.is_empty());
    assert!(
        errors.iter().all(|t| *t >= 100 * SEC && *t < 160 * SEC),
        "{errors:?}"
    );
    assert!(lines
        .iter()
        .any(|v| v["type"] == "log" && v["severity"] == "ERROR"));

    // h08: the API latency of zone b is delayed by 4 s from 100 s to 160 s.
    let lines = telemetry_values(&scenario("h08-delayed"));
    let api_b: Vec<(i64, i64)> = lines
        .iter()
        .filter(|v| v["type"] == "span" && v["component"] == "api" && v["zone"] == "b")
        .map(|v| {
            (
                v["start_ns"].as_i64().unwrap(),
                v["end_ns"].as_i64().unwrap() - v["start_ns"].as_i64().unwrap(),
            )
        })
        .collect();
    let slow: Vec<i64> = api_b
        .iter()
        .filter(|(_, d)| *d > 4 * SEC)
        .map(|(t, _)| *t)
        .collect();
    assert!(!slow.is_empty());
    assert!(slow.iter().all(|t| *t >= 100 * SEC && *t < 160 * SEC));
    assert!(api_b.iter().any(|(t, d)| *t < 100 * SEC && *d < SEC));
}

#[test]
fn telemetry_is_a_pure_function_of_the_scenario() {
    let sc = scenario("h03-overflowed");
    assert_eq!(telemetry(&sc), telemetry(&sc));
}

#[test]
fn the_flood_members_share_one_cluster_and_their_output_is_the_representatives() {
    let sc = scenario("flood-cluster");
    let gen = generate(&sc);
    let table = gen
        .inputs
        .iter()
        .find_map(|i| match i {
            Input::Table(t) => Some(t.clone()),
            _ => None,
        })
        .unwrap();
    let members: Vec<u64> = sc
        .series()
        .iter()
        .filter(|s| s.name.starts_with("ingest.error_template."))
        .map(|s| s.id)
        .collect();
    assert_eq!(members.len(), 30);
    for m in &members {
        assert!(
            table.clusters.contains(&(*m, 9000)),
            "member {m} is clustered"
        );
    }
    // Staggered emissions: no two members share a first emission time (no burst at the start).
    let phases: std::collections::BTreeSet<i64> = sc
        .series()
        .iter()
        .filter(|s| s.name.starts_with("ingest.error_template."))
        .map(|s| s.phase_ms)
        .collect();
    assert_eq!(phases.len(), 30);

    let result = run(&gen.inputs).unwrap();
    let rep = *members.iter().min().unwrap();
    let flood_records: Vec<_> = result
        .records
        .iter()
        .filter(|r| members.contains(&r.series) || r.series == rep)
        .collect();
    assert!(!flood_records.is_empty());
    // Records carry the effective id (ADR 20): only the representative appears.
    assert!(flood_records.iter().all(|r| r.series == rep));
    // The burst climbs the cluster's ladder as one series: it reaches sampling.
    assert!(result
        .records
        .iter()
        .any(|r| r.series == rep && r.verdict.rung == 3));
}

#[test]
fn summaries_and_runs_in_the_output_carry_their_sketch_and_nothing_else_does() {
    let sc = scenario("h06-too-rapid");
    let gen = generate(&sc);
    let result = run(&gen.inputs).unwrap();
    let mut saw_summary = false;
    for r in &result.records {
        let line = encode_record(r);
        let back = decode_record(&line).unwrap();
        match r.kind {
            Kind::Summary | Kind::Run => {
                assert!(line.contains("\"sketch\":["), "{line}");
                let total: u64 = back.sketch.iter().map(|b| b.1).sum();
                assert_eq!(total, 1 + r.verdict.suppressed as u64);
                saw_summary |= r.kind == Kind::Summary;
            }
            _ => assert!(!line.contains("\"sketch\""), "{line}"),
        }
    }
    assert!(saw_summary);
}
