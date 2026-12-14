//! End-to-end scenario conformance: load every `scenarios/*.toml`, run it
//! through the deterministic simulator and the reference hot path, and check
//! the scorer's verdicts against the documented expectations.
//!
//! The seven hot-path-detectable hazards must be detected; the three
//! cold-path hazards (zeroed, version_mismatch, drift) must stay quiet in the
//! hot path (the honest boundary the cold path will close); the clean run must
//! meet the PRFAQ false-positive target.

use plausibility_sim::inject::Hazard;
use plausibility_sim::{evaluate, parse_scenario, Scenario};
use std::path::PathBuf;

fn scenarios_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("scenarios")
}

fn load(name: &str) -> Scenario {
    let path = scenarios_dir().join(format!("{name}.toml"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    parse_scenario(&text).unwrap_or_else(|e| panic!("cannot parse {}: {e}", path.display()))
}

fn hazard_rate(scen: &Scenario, h: Hazard) -> Option<f64> {
    let (_, rep) = evaluate(scen);
    rep.hazards
        .iter()
        .find(|x| x.hazard == h)
        .and_then(|x| x.detection_rate)
}

fn all_scenario_names() -> Vec<&'static str> {
    vec![
        "single-missing",
        "single-zeroed",
        "single-overflowed",
        "single-corrupted",
        "single-out-of-order",
        "single-too-rapid",
        "single-too-infrequent",
        "single-delayed",
        "single-version-mismatch",
        "single-drift",
        "zone-failure",
        "stale-dashboard",
        "canary-update",
        "slow-leak",
        "clean-run",
    ]
}

#[test]
fn every_scenario_file_parses() {
    for name in all_scenario_names() {
        let s = load(name);
        assert!(!s.signals.is_empty(), "{name}: no signals");
    }
}

#[test]
fn seven_hot_path_hazards_are_detected() {
    let cases = [
        ("single-missing", Hazard::Missing),
        ("single-overflowed", Hazard::Overflowed),
        ("single-corrupted", Hazard::Corrupted),
        ("single-out-of-order", Hazard::OutOfOrder),
        ("single-too-rapid", Hazard::TooRapid),
        ("single-too-infrequent", Hazard::TooInfrequent),
        ("single-delayed", Hazard::Delayed),
    ];
    for (name, hazard) in cases {
        let rate = hazard_rate(&load(name), hazard);
        assert_eq!(
            rate,
            Some(1.0),
            "{name}: expected {hazard:?} to be detected, got {rate:?}"
        );
    }
}

#[test]
fn cold_path_hazards_stay_quiet_in_hot_path() {
    // The hot path has no learned baseline, no version awareness and no trend
    // analysis: it must NOT claim these. (The cold path closes this gap.)
    let cases = [
        ("single-zeroed", Hazard::Zeroed),
        ("single-version-mismatch", Hazard::VersionMismatch),
        ("single-drift", Hazard::Drift),
    ];
    for (name, hazard) in cases {
        let s = load(name);
        let (_, rep) = evaluate(&s);
        let h = rep.hazards.iter().find(|x| x.hazard == hazard).unwrap();
        assert_eq!(h.injected, 1, "{name}: injection should be recorded");
        assert_eq!(
            h.detected, 0,
            "{name}: hot path must not detect {hazard:?} (cold-path hazard)"
        );
    }
}

#[test]
fn clean_run_meets_false_positive_target() {
    let s = load("clean-run");
    let (_, rep) = evaluate(&s);
    // PRFAQ: clean-run false positives <= 0.1% of samples.
    assert!(
        rep.false_positive_rate <= 0.001,
        "clean-run FP rate {:.4}% exceeds 0.1%",
        rep.false_positive_rate * 100.0
    );
    assert!(rep.clean_samples > 0);
}

#[test]
fn composite_scenarios_detect_their_hot_path_hazards() {
    // zone failure: the error-counter storm and the missing transactions are
    // hot-path hazards; the zeroed latency and the derived backlog burst are not
    // detection targets.
    let s = load("zone-failure");
    let (_, rep) = evaluate(&s);
    let rapid = rep
        .hazards
        .iter()
        .find(|x| x.hazard == Hazard::TooRapid)
        .unwrap();
    assert_eq!(
        rapid.detected, rapid.injected,
        "zone-failure: too_rapid undetected"
    );
    let missing = rep
        .hazards
        .iter()
        .find(|x| x.hazard == Hazard::Missing)
        .unwrap();
    assert_eq!(
        missing.detected, missing.injected,
        "zone-failure: missing undetected"
    );

    // stale dashboard: delayed + out_of_order on one signal.
    let s = load("stale-dashboard");
    let (_, rep) = evaluate(&s);
    for h in [Hazard::Delayed, Hazard::OutOfOrder] {
        let x = rep.hazards.iter().find(|x| x.hazard == h).unwrap();
        assert_eq!(x.detected, x.injected, "stale-dashboard: {h:?} undetected");
    }
}

#[test]
fn runs_are_deterministic() {
    for name in all_scenario_names() {
        let s = load(name);
        let (a, _) = evaluate(&s);
        let (b, _) = evaluate(&s);
        assert_eq!(
            plausibility_sim::output::input_stream_jsonl(&a),
            plausibility_sim::output::input_stream_jsonl(&b),
            "{name}: stream not deterministic across runs"
        );
        assert_eq!(a.events.len(), b.events.len());
    }
}

#[test]
fn time_to_detect_is_reported_for_hot_path_hazards() {
    let s = load("single-corrupted");
    let (_, rep) = evaluate(&s);
    let h = rep
        .hazards
        .iter()
        .find(|x| x.hazard == Hazard::Corrupted)
        .unwrap();
    let ttd = h
        .min_time_to_detect_ns
        .expect("corrupted should report time-to-detect");
    assert!(ttd >= 0, "time-to-detect must be non-negative");
}
