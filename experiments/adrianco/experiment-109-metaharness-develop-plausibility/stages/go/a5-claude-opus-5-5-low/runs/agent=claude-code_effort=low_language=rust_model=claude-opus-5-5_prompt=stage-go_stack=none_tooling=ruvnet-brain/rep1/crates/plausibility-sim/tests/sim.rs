use plausibility_core::{flags, Record, RecordKind, Rung};
use plausibility_sim::corpus;
use plausibility_sim::jsonl::*;
use plausibility_sim::scenario::{Hazard, Scenario};
use plausibility_sim::score::score;
use plausibility_sim::sim::{input_text, simulate, truth_text};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(name: &str) -> Scenario {
    let p = root().join("scenarios").join(format!("{name}.toml"));
    Scenario::parse(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn run(name: &str) -> (plausibility_sim::sim::SimOutput, Vec<Record>) {
    let sim = simulate(&load(name));
    let recs = run_stream(&sim.input).unwrap();
    (sim, recs)
}

#[test]
fn simulator_is_deterministic_and_seed_sensitive() {
    let sc = load("04-corrupted");
    let a = simulate(&sc);
    let b = simulate(&sc);
    assert_eq!(input_text(&a.input), input_text(&b.input));
    assert_eq!(truth_text(&a.truth), truth_text(&b.truth));
    let mut sc2 = sc.clone();
    sc2.seed += 1;
    assert_ne!(input_text(&a.input), input_text(&simulate(&sc2).input));
}

#[test]
fn input_stream_round_trips_through_json() {
    let (sim, recs) = run("04-corrupted");
    let text = input_text(&sim.input);
    let parsed = parse_input(&text).unwrap();
    assert_eq!(input_text(&parsed), text);
    // the corrupted scenario contains NaN; records round-trip field by field
    assert!(text.contains("\"NaN\""));
    let back = parse_records(&records_text(&recs)).unwrap();
    compare_records(&recs, &back).unwrap();
}

#[test]
fn special_floats_and_compare() {
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.1, 1e300, 5e-324, 123456789.125] {
        let s = f64_json(v);
        let back = f64_from(&serde_json::from_str(&s).unwrap()).unwrap();
        assert!(f64_same(v, back), "{v} -> {s}");
    }
    assert!(!f64_same(0.0, -0.0));
    assert!(f64_same(f64::NAN, -f64::NAN));
}

#[test]
fn every_hot_hazard_scenario_is_detected_and_cold_ones_are_not_flagged() {
    for f in corpus::scenario_files(&root()).unwrap() {
        let sc = Scenario::parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let sim = simulate(&sc);
        let recs = run_stream(&sim.input).unwrap();
        let s = score(&sim.truth, &recs);
        for i in &s.injections {
            if i.hot {
                assert!(i.detected, "{}: {:?} not detected", sc.name, i.hazard);
                // detected within a few expected intervals (worst: delay 5 s)
                assert!(i.ttd_ns.unwrap() < 10_000_000_000, "{}: slow", sc.name);
            }
        }
        // PRFAQ release criterion: at most 0.1 percent false positives
        assert!(s.fp_rate() <= 0.001, "{}: fp rate {}", sc.name, s.fp_rate());
        // accounting: every emitted sample is represented exactly once
        let samples = sim.input.iter().filter(|l| matches!(l, InputLine::Sample(_))).count() as u64;
        assert_eq!(s.samples_represented, samples, "{}", sc.name);
        // the hot path never claims a cold-path hazard
        assert!(recs.iter().all(|r| r.verdict.flags & (flags::ZEROED | flags::COORDINATION | flags::DEGRADATION) == 0));
    }
}

#[test]
fn clean_run_has_no_flags() {
    let (sim, recs) = run("00-clean");
    assert!(sim.truth.is_empty());
    assert!(recs.iter().all(|r| r.verdict.flags == 0 && r.verdict.confidence == 255));
    assert!(recs.len() > 15_000);
}

#[test]
fn too_rapid_scenario_drives_every_ladder_rung() {
    let (sim, recs) = run("06-too-rapid");
    let id = sim.truth[0].series[0];
    let mine: Vec<&Record> = recs.iter().filter(|r| r.series == id).collect();
    for rung in Rung::ALL {
        assert!(mine.iter().any(|r| r.verdict.rung == rung), "rung {rung:?} not reached");
    }
    assert!(mine.iter().any(|r| r.kind == RecordKind::Summary && r.verdict.suppressed > 0));
    assert!(mine.iter().any(|r| r.kind == RecordKind::Run && r.verdict.suppressed > 0));
    // summaries keep exact counts
    for r in &mine {
        if r.kind == RecordKind::Summary {
            assert_eq!(r.count, r.verdict.suppressed + 1);
            assert_ne!(r.verdict.flags & flags::SUMMARISED, 0);
        }
    }
}

#[test]
fn derived_injection_for_delay_backlog() {
    let (sim, _) = run("08-delayed");
    assert!(sim.truth.iter().any(|t| t.derived && t.hazard == Hazard::OutOfOrder));
}

#[test]
fn golden_corpus_verifies() {
    let problems = corpus::verify(&root()).unwrap();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
