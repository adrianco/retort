//! Tests for the simulator, scorer and corpus writer (ADR 4, ADR 12).

use plausibility_core::{action, flags, Config, Record};
use plausibility_sim::corpus;
use plausibility_sim::model::{generate, Op};
use plausibility_sim::run_scenario;
use plausibility_sim::scenario::{Hazard, Scenario};
use std::path::PathBuf;

const MISSING_SCENARIO: &str = r#"
name = "missing"
seed = 2
duration_s = 300

[[injection]]
hazard = "missing"
signal = "api.requests"
zone = "a"
start_s = 100
end_s = 140
"#;

fn scenario(text: &str) -> Scenario {
    Scenario::parse(text).expect("valid scenario")
}

#[test]
fn same_scenario_gives_byte_identical_corpus() {
    let sc = scenario(MISSING_SCENARIO);
    let cfg = Config::default();
    let a = run_scenario(&sc, &cfg);
    let b = run_scenario(&sc, &cfg);
    assert_eq!(
        corpus::input_jsonl(&cfg, &a.stream),
        corpus::input_jsonl(&cfg, &b.stream)
    );
    assert_eq!(
        corpus::expected_jsonl(&a.records),
        corpus::expected_jsonl(&b.records)
    );
}

#[test]
fn missing_injection_is_detected_by_the_missing_flag() {
    let run = run_scenario(&scenario(MISSING_SCENARIO), &Config::default());
    let h = run
        .score
        .hazards
        .iter()
        .find(|h| h.hazard == "missing")
        .expect("missing scored");
    assert_eq!(h.injections, 1);
    assert_eq!(h.detected, 1);
    assert_eq!(h.detection_rate, Some(1.0));
    let ttd = h.mean_time_to_detect_s.expect("ttd");
    // Last sample at 99 s; deadline is 99 + 3 s; first tick after it is at 102.5 s,
    // and the record time is the deadline (102 s), so ttd is about 2 s.
    assert!((1.0..=3.0).contains(&ttd), "ttd {ttd}");
}

#[test]
fn clean_run_has_no_false_positives() {
    let run = run_scenario(
        &scenario("name = \"clean\"\nseed = 1\nduration_s = 600\n"),
        &Config::default(),
    );
    assert_eq!(run.score.flagged_clean_samples, 0);
    assert!(run.score.false_positive_rate <= 0.001);
}

#[test]
fn cold_path_hazards_are_not_scored_as_misses() {
    let run = run_scenario(
        &scenario(
            "name = \"z\"\nseed = 9\nduration_s = 200\n[[injection]]\nhazard = \"zeroed\"\nsignal = \"api.latency_ms\"\nstart_s = 50\nend_s = 90\n",
        ),
        &Config::default(),
    );
    let h = &run.score.hazards[0];
    assert_eq!(h.path, "cold");
    assert_eq!(h.detection_rate, None);
}

#[test]
fn scenario_validation_rejects_bad_windows() {
    assert!(Scenario::parse("name=\"x\"\nseed=1\nduration_s=10\n[[injection]]\nhazard=\"missing\"\nsignal=\"api.requests\"\nstart_s=5\nend_s=5\n").is_err());
    assert!(Scenario::parse("name=\"x\"\nseed=1\nduration_s=10\n[[injection]]\nhazard=\"missing\"\nsignal=\"api.requests\"\nstart_s=5\nend_s=11\n").is_err());
}

#[test]
fn every_hot_hazard_has_a_flag_and_cold_hazards_do_not() {
    for h in [
        Hazard::Missing,
        Hazard::OutOfOrder,
        Hazard::Overflow,
        Hazard::Corrupted,
        Hazard::TooRapid,
        Hazard::TooInfrequent,
        Hazard::Delayed,
    ] {
        assert!(h.hot_flag().is_some(), "{}", h.name());
    }
    for h in [Hazard::Zeroed, Hazard::Coordination, Hazard::Degradation] {
        assert_eq!(h.hot_flag(), None, "{}", h.name());
    }
}

#[test]
fn expected_output_accounts_for_every_generated_sample() {
    let sc = scenario(
        "name = \"sp\"\nseed = 3\nduration_s = 40\n[[injection]]\nhazard = \"too_rapid\"\nsignal = \"api.requests\"\nzone = \"a\"\nstart_s = 5\nend_s = 10\nfactor = 2000\n",
    );
    let stream = generate(&sc);
    let accepted = stream
        .ops
        .iter()
        .filter(|o| matches!(o, Op::Sample(_)))
        .count() as u64;
    let records: Vec<Record> = corpus::run_reference(&Config::default(), &stream.ops);
    let counted: u64 = records
        .iter()
        .filter(|r| r.verdict.flags & flags::MISSING == 0)
        .map(|r| r.count)
        .sum();
    assert_eq!(counted, accepted);
    // The burst reaches rung 3 at factor 2000 (more than 16 x budget per window).
    assert!(records.iter().any(|r| r.verdict.action == action::SAMPLE));
}

#[test]
fn committed_manifest_matches_regeneration() {
    // ADR 4: the corpus is committed as a manifest of hashes, regenerated deterministically.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let manifest = std::fs::read_to_string(root.join("corpus").join("manifest.tsv"))
        .expect("corpus/manifest.tsv: run scripts/verify-corpus.sh --write");
    let mut expected_rows = manifest.lines().skip(1);
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("scenarios"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let cfg = Config::default();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let sc = scenario(&text);
        let run = run_scenario(&sc, &cfg);
        let row = corpus::manifest_row(&text, sc.seed, &sc.name, &cfg, &run);
        assert_eq!(
            expected_rows.next(),
            Some(row.as_str()),
            "manifest row for {}",
            sc.name
        );
    }
    assert_eq!(expected_rows.next(), None, "manifest has extra rows");
}
