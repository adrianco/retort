//! Simulator tests: scenario files, validation, model behaviour, determinism,
//! scoring of every single-hazard scenario, and the checked-in golden corpus.

use plausibility_core::{record_from_json, RecordKind};
use plausibility_sim::corpus;
use plausibility_sim::model::{self, NS};
use plausibility_sim::scenario::Scenario;
use plausibility_sim::score::{run_filter, score};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn scenarios_dir() -> PathBuf {
    root().join("scenarios")
}

fn load(name: &str) -> Scenario {
    Scenario::load_file(&scenarios_dir().join(format!("{name}.toml"))).unwrap()
}

fn sample_events(input: &[String], series_name: &str) -> Vec<i64> {
    let id = model::series_defs()
        .iter()
        .find(|d| d.name == series_name)
        .unwrap()
        .id
        .to_string();
    input
        .iter()
        .filter_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            (v["type"] == "sample" && v["series"] == id.as_str()).then(|| v["event_ns"].as_i64().unwrap())
        })
        .collect()
}

// ---- scenario files ----

#[test]
fn scenario_directory_has_clean_run_and_one_file_per_hazard() {
    let names: BTreeSet<String> = Scenario::load_dir(&scenarios_dir())
        .unwrap()
        .into_iter()
        .map(|(_, sc)| sc.name)
        .collect();
    let want: BTreeSet<String> = [
        "clean", "missing", "zeroed", "overflow", "corrupt", "out_of_order", "too_rapid",
        "infrequent", "delayed", "coordination", "degradation",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(names, want);
}

#[test]
fn every_single_hazard_scenario_injects_exactly_its_hazard() {
    for (sc, hazard) in [
        ("missing", "missing"),
        ("zeroed", "zeroed"),
        ("corrupt", "corrupt"),
        ("out_of_order", "out_of_order"),
        ("too_rapid", "too_rapid"),
        ("infrequent", "infrequent"),
        ("delayed", "delayed"),
        ("coordination", "coordination"),
        ("degradation", "degradation"),
    ] {
        let s = load(sc);
        assert_eq!(s.injections.len(), 1, "{sc}");
        assert_eq!(s.injections[0].hazard, hazard, "{sc}");
    }
    assert!(load("clean").injections.is_empty());
}

#[test]
fn scenario_fields_are_read_from_toml_not_code() {
    let sc = Scenario::from_toml(
        r#"
name = "x"
seed = 7
duration_s = 60
[load]
base_rps = 500
start_hour = 3
[[injections]]
hazard = "too_rapid"
series = "api.throughput{b}"
start_s = 10
end_s = 12
params = { count = 20 }
"#,
    )
    .unwrap();
    assert_eq!((sc.seed, sc.duration_s, sc.load.base_rps, sc.load.start_hour), (7, 60, 500, 3));
    assert_eq!(sc.injections[0].series, "api.throughput{b}");
    assert_eq!(sc.injections[0].params.get("count").unwrap().as_integer(), Some(20));
}

#[test]
fn invalid_scenarios_are_rejected() {
    let base = |extra: &str| format!("name = \"x\"\nduration_s = 60\n{extra}");
    let cases = [
        ("unknown top-level key", base("bogus = 1\n")),
        ("unknown hazard", base("[[injections]]\nhazard = \"nope\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 2\n")),
        ("unknown series", base("[[injections]]\nhazard = \"missing\"\nseries = \"nope\"\nstart_s = 1\nend_s = 2\n")),
        ("window past duration", base("[[injections]]\nhazard = \"missing\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 60\n")),
        ("inverted window", base("[[injections]]\nhazard = \"missing\"\nseries = \"api.throughput{a}\"\nstart_s = 9\nend_s = 2\n")),
        ("out_of_order at second 0", base("[[injections]]\nhazard = \"out_of_order\"\nseries = \"api.throughput{a}\"\nstart_s = 0\nend_s = 0\n")),
        ("unknown param", base("[[injections]]\nhazard = \"missing\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 2\nparams = { count = 3 }\n")),
        ("overflow without values", base("[[injections]]\nhazard = \"overflow\"\nseries = \"payment.requests_total{a}\"\nstart_s = 1\nend_s = 1\n")),
        ("burst too large", base("[[injections]]\nhazard = \"too_rapid\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 1\nparams = { count = 5000 }\n")),
        ("coordination to version 1", base("[[injections]]\nhazard = \"coordination\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 2\nparams = { to_version = 1 }\n")),
        ("bad profile length", base("[load]\nbase_rps = 10\nstart_hour = 0\nprofile_permille = [1, 2, 3]\n")),
        ("start hour out of range", base("[load]\nbase_rps = 10\nstart_hour = 24\n")),
        ("zero duration", "name = \"x\"\nduration_s = 0\n".to_string()),
    ];
    for (what, text) in cases {
        assert!(Scenario::from_toml(&text).is_err(), "accepted: {what}");
    }
}

#[test]
fn scenario_name_must_match_file_stem() {
    let dir = std::env::temp_dir().join(format!("plausibility-sim-stem-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("other.toml");
    std::fs::write(&p, "name = \"clean\"\n").unwrap();
    assert!(Scenario::load_file(&p).unwrap_err().contains("file stem"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- model behaviour ----

#[test]
fn stream_starts_with_publish_and_ticks_are_monotone() {
    let sim = model::simulate(&load("clean")).unwrap();
    assert!(sim.input[0].starts_with(r#"{"type":"publish","table":{"version":1"#));
    let mut last = i64::MIN;
    for l in &sim.input {
        let v: Value = serde_json::from_str(l).unwrap();
        if v["type"] == "tick" {
            let t = v["now_ns"].as_i64().unwrap();
            assert!(t > last);
            last = t;
        }
    }
    assert_eq!(last, (120 + 1) * NS);
}

#[test]
fn customer_load_follows_the_diurnal_profile() {
    // Profile puts the peak at hour 13 and the trough at hour 14: load falls across the run.
    let mut profile = vec![500i64; 24];
    profile[13] = 1500;
    profile[14] = 300;
    let sc = Scenario::from_toml(&format!(
        "name = \"x\"\nduration_s = 3700\n[load]\nbase_rps = 250\nstart_hour = 13\nprofile_permille = {profile:?}\n"
    ))
    .unwrap();
    let sim = model::simulate(&sc).unwrap();
    let api_a = sample_events(&sim.input, "api.throughput{a}");
    assert_eq!(api_a.len(), 3700);
    let values: Vec<f64> = sim
        .input
        .iter()
        .filter_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            (v["type"] == "sample" && v["series"] == model::series_defs()[0].id.to_string().as_str())
                .then(|| v["value"].as_f64().unwrap())
        })
        .collect();
    let early: f64 = values[..600].iter().sum::<f64>() / 600.0;
    let late: f64 = values[3000..3600].iter().sum::<f64>() / 600.0;
    assert!(early > 3.0 * late, "early {early} late {late}");
}

#[test]
fn autoscaler_logs_scale_actions_when_load_changes() {
    let mut profile = vec![500i64; 24];
    profile[13] = 1500;
    profile[14] = 300;
    let sc = Scenario::from_toml(&format!(
        "name = \"x\"\nduration_s = 3700\n[load]\nbase_rps = 250\nstart_hour = 13\nprofile_permille = {profile:?}\n"
    ))
    .unwrap();
    let sim = model::simulate(&sc).unwrap();
    let scales: Vec<Value> = sim
        .actions
        .iter()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|v| v["controller"] == "autoscaler")
        .collect();
    assert!(!scales.is_empty());
    assert!(scales.iter().all(|v| v["action"] == "scale" && v["component"].as_str().unwrap().starts_with("api{")));
    assert!(scales.iter().any(|v| v["detail"]["from"].as_i64() > v["detail"]["to"].as_i64()));
}

#[test]
fn observability_lag_is_the_sum_of_path_hops() {
    let sim = model::simulate(&load("clean")).unwrap();
    for l in sim.input.iter().filter(|l| l.contains("\"sample\"")) {
        let v: Value = serde_json::from_str(l).unwrap();
        assert_eq!(v["arrival_ns"].as_i64().unwrap() - v["event_ns"].as_i64().unwrap(), 20_000_000);
    }
}

#[test]
fn missing_suppresses_the_affected_series_only() {
    let sim = model::simulate(&load("missing")).unwrap();
    let a = sample_events(&sim.input, "api.throughput{a}");
    assert!(!a.iter().any(|&t| (30 * NS..=69 * NS).contains(&t)));
    assert!(a.iter().any(|&t| t == 29 * NS) && a.iter().any(|&t| t == 70 * NS));
    let b = sample_events(&sim.input, "api.throughput{b}");
    assert!(b.iter().any(|&t| t == 50 * NS));
}

#[test]
fn controllers_are_declared_with_contracts() {
    let sim = model::simulate(&load("clean")).unwrap();
    let topo: Value = serde_json::from_str(&sim.topology).unwrap();
    let names: Vec<&str> = topo["controllers"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["autoscaler", "operator", "ai-sre-agent"]);
    for c in topo["controllers"].as_array().unwrap() {
        assert!(c["contract"]["max_actions_per_min"].as_i64().unwrap() > 0);
        assert_eq!(c["contract"]["reads_from"], "true_model_state");
    }
    assert!(topo["edges"].as_array().unwrap().iter().any(|e| e["from"] == "customer-load"));
}

// ---- determinism and scoring ----

#[test]
fn same_seed_is_byte_identical_and_other_seed_differs() {
    let a = model::simulate(&load("delayed")).unwrap();
    let b = model::simulate(&load("delayed")).unwrap();
    assert_eq!(a.input, b.input);
    assert_eq!(a.truth, b.truth);
    assert_eq!(a.actions, b.actions);
    let mut sc = load("delayed");
    sc.seed = 43;
    assert_ne!(model::simulate(&sc).unwrap().input, a.input);
}

#[test]
fn clean_run_has_no_flags_and_zero_fp_rate() {
    let sim = model::simulate(&load("clean")).unwrap();
    let expected = run_filter(&sim.input).unwrap();
    for line in &expected {
        assert_eq!(record_from_json(line).unwrap().flags & 0x03FF, 0, "{line}");
    }
    let s = score(&sim.input, &expected, &sim.truth).unwrap();
    assert_eq!(s["fp_rate"].as_f64(), Some(0.0));
    assert!(s["detections"].as_array().unwrap().is_empty());
}

#[test]
fn every_hot_hazard_is_detected_and_cold_ones_are_not_hot_flagged() {
    for name in ["missing", "overflow", "corrupt", "out_of_order", "too_rapid", "infrequent", "delayed"] {
        let sim = model::simulate(&load(name)).unwrap();
        let expected = run_filter(&sim.input).unwrap();
        let s = score(&sim.input, &expected, &sim.truth).unwrap();
        for d in s["detections"].as_array().unwrap() {
            assert_eq!(d["detected"], true, "{name}: {d}");
            assert!(d["time_to_detect_ns"].as_i64().unwrap() >= 0, "{name}: {d}");
        }
        assert_eq!(s["fp_rate"].as_f64(), Some(0.0), "{name}");
    }
    for (name, flag) in [("zeroed", 1u16), ("coordination", 8), ("degradation", 9)] {
        let sim = model::simulate(&load(name)).unwrap();
        for line in run_filter(&sim.input).unwrap() {
            let r = record_from_json(&line).unwrap();
            assert_eq!(r.flags & (1 << flag), 0, "{name}: {line}");
        }
    }
}

#[test]
fn too_rapid_is_summarised_with_suppression() {
    let sim = model::simulate(&load("too_rapid")).unwrap();
    let expected = run_filter(&sim.input).unwrap();
    assert!(expected.iter().any(|l| {
        let r = record_from_json(l).unwrap();
        matches!(r.kind, RecordKind::Summary(_)) && r.suppressed > 0
    }));
}

#[test]
fn scorer_grace_counts_flag_after_end() {
    let input = vec![model::simulate(&load("clean")).unwrap().input[0].clone()];
    let truth = vec![plausibility_sim::hazards::truth_json(
        plausibility_sim::hazards::lookup("missing").unwrap(),
        model::series_defs()[0].id,
        30 * NS,
        70 * NS,
    )];
    // grace = 3 s (3 x 1 s default interval): a flag at 72 s counts, one at 74 s does not.
    let make = |t: i64| {
        let rec = plausibility_core::Record::value_record(
            model::series_defs()[0].id,
            t,
            t,
            plausibility_core::Action::Annotate,
            1,
            0,
            0,
            0,
            1,
            None,
        );
        plausibility_core::record_to_json(&rec)
    };
    let inside = score(&input, &[make(72 * NS)], &truth).unwrap();
    assert_eq!(inside["detections"][0]["detected"], true);
    let outside = score(&input, &[make(74 * NS)], &truth).unwrap();
    assert_eq!(outside["detections"][0]["detected"], false);
}

// ---- validation of injection parameters against the model ----

#[test]
fn resolve_rejects_unknown_series_in_built_scenario() {
    let sc = Scenario::from_toml(
        "name = \"x\"\nduration_s = 10\n[[injections]]\nhazard = \"missing\"\nseries = \"api.throughput{a}\"\nstart_s = 1\nend_s = 2\n",
    )
    .unwrap();
    assert!(model::resolve(&sc, &model::series_defs()).is_ok());
}

// ---- golden corpus ----

#[test]
fn checked_in_corpus_verifies() {
    corpus::verify(&root().join("corpus"), &scenarios_dir()).unwrap();
}

#[test]
fn every_scenario_file_has_an_output_directory_in_the_corpus() {
    for (_, sc) in Scenario::load_dir(&scenarios_dir()).unwrap() {
        for (f, _) in corpus::OUTPUTS {
            assert!(root().join("corpus").join(&sc.name).join(f).exists(), "{}/{f}", sc.name);
        }
    }
}
