//! The simulator's scenarios, end to end: generate, run the reference core, score.
//!
//! Each scenario states whether the hot path should detect its injection. Hot-path hazards
//! must be detected; cold-path hazards (zeroed, coordination, degradation) must go out as
//! `UNCHECKED`, never as passed (ADR 7). The clean run must raise no hazard flags.

use std::path::PathBuf;

use plausibility_sim::generate::generate;
use plausibility_sim::hazards::Hazard;
use plausibility_sim::pipeline::run_scenario;
use plausibility_sim::scenario;

fn scenario_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios")
}

fn load(name: &str) -> scenario::Scenario {
    scenario::load(&scenario_dir().join(format!("{name}.toml"))).expect("scenario loads")
}

#[test]
fn every_scenario_meets_its_expectation() {
    let mut names: Vec<String> = std::fs::read_dir(scenario_dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    assert_eq!(names.len(), 11, "one clean run and ten single-hazard scenarios");
    for name in names {
        let run = run_scenario(&load(&name)).unwrap();
        for o in &run.report.outcomes {
            assert!(o.pass, "{name}:\n{}", plausibility_sim::score::render(&run.report));
        }
    }
}

#[test]
fn the_ten_hazards_each_have_a_single_hazard_scenario() {
    for h in plausibility_sim::hazards::ALL {
        let scn = load(h.name());
        assert_eq!(scn.injections.len(), 1, "{}", h.name());
        assert_eq!(scn.injections[0].hazard, h);
    }
}

#[test]
fn hot_path_hazards_are_detected_and_cold_ones_are_unchecked() {
    for h in plausibility_sim::hazards::ALL {
        let scn = load(h.name());
        let run = run_scenario(&scn).unwrap();
        let o = &run.report.outcomes[0];
        if h.hot_checkable() {
            assert!(o.detected, "hot-path hazard {} must be detected", h.name());
            assert!(o.ttd_ns.unwrap() <= 6_000_000_000, "{} detected within 6 s", h.name());
        } else {
            assert!(!o.detected, "cold-path hazard {} is not the hot path's to detect", h.name());
            assert!(o.unchecked_share > 0.5, "{} is UNCHECKED on most of its records", h.name());
        }
    }
}

#[test]
fn clean_run_raises_no_hazard_flags() {
    let run = run_scenario(&load("clean")).unwrap();
    assert!(run.report.outcomes.is_empty());
    assert!(run.report.fp_samples > 10_000);
    assert_eq!(run.report.fp_flagged, 0, "false-positive rate {:.6}", run.report.fp_rate());
}

#[test]
fn the_same_scenario_generates_identical_bytes() {
    let scn = load("too_rapid");
    let a = generate(&scn);
    let b = generate(&scn);
    let fmt = |g: &plausibility_sim::generate::Generated| {
        g.items
            .iter()
            .map(plausibility_stream::format_item)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(fmt(&a), fmt(&b));
    assert_eq!(a.truth, b.truth);
}

#[test]
fn ground_truth_matches_the_scenario_intervals() {
    let scn = load("missing");
    let g = generate(&scn);
    assert_eq!(g.truth.len(), 1);
    let t = &g.truth[0];
    assert_eq!(t.hazard, "missing");
    assert_eq!(t.hazard_number, Hazard::Missing.number());
    assert_eq!(t.start_ns, 300_000_000_000);
    assert_eq!(t.end_ns, 360_000_000_000);
    assert_eq!(t.grace_ns, 3_000_000_000);
    assert_eq!(t.series, 101);
}

#[test]
fn bad_scenarios_are_rejected() {
    let base = "name = \"x\"\nseed = 1\nduration_s = 100\n";
    assert!(scenario::parse(&format!("{base}[[injection]]\nhazard = \"nope\"\nsignal = \"svc.throughput_rps{{a}}\"\nstart_s = 1\nend_s = 2\n")).is_err());
    assert!(scenario::parse(&format!("{base}[[injection]]\nhazard = \"missing\"\nsignal = \"nope{{a}}\"\nstart_s = 1\nend_s = 2\n")).is_err());
    assert!(scenario::parse(&format!("{base}[[injection]]\nhazard = \"missing\"\nsignal = \"svc.throughput_rps{{a}}\"\nstart_s = 5\nend_s = 2\n")).is_err());
    assert!(scenario::parse(&format!("{base}[[injection]]\nhazard = \"overflow\"\nsignal = \"svc.throughput_rps{{a}}\"\nstart_s = 1\nend_s = 2\n")).is_err());
    assert!(scenario::parse(&format!("{base}[[injection]]\nhazard = \"missing\"\nsignal = \"svc.throughput_rps{{a}}\"\nstart_s = 1\nend_s = 200\n")).is_err());
}
