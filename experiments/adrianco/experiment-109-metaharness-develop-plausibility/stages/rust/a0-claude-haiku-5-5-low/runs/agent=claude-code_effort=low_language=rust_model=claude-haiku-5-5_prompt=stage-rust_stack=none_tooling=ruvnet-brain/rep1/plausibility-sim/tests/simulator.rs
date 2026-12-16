//! Acceptance tests for the simulator, scorer and codecs. The scenario test
//! runs every file in `scenarios/` through the full pipeline (generate, replay,
//! score) and checks the release targets of DESIGN.md: at least 95 percent
//! detection per hot-path hazard, and at most 0.1 percent false positives.

use plausibility_sim::corpus;
use plausibility_sim::jsonio::{
    injection_from_json, injection_to_json, parse_out_record, OutRecord,
};
use plausibility_sim::model::{generate, Injection};
use plausibility_sim::replay::replay;
use plausibility_sim::scenario::{Hazard, ScenarioFile};
use plausibility_sim::score::score;
use std::path::Path;

fn scenarios_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios"))
}

fn run_scenario(path: &Path) -> (ScenarioFile, Vec<u8>, Vec<Injection>, Vec<OutRecord>) {
    let text = std::fs::read_to_string(path).unwrap();
    let s = ScenarioFile::from_toml(&text).unwrap();
    let (input, injections) = generate(&s).unwrap();
    let mut expected = Vec::new();
    replay(&input, &mut expected).unwrap();
    let records = std::str::from_utf8(&expected)
        .unwrap()
        .lines()
        .map(|l| parse_out_record(l).unwrap())
        .collect();
    (s, input, injections, records)
}

#[test]
fn every_scenario_meets_the_hot_path_targets() {
    let files = corpus::scenario_files(scenarios_dir()).unwrap();
    assert_eq!(
        files.len(),
        11,
        "ten single-hazard scenarios and the clean run"
    );
    for path in files {
        let (s, _, injections, records) = run_scenario(&path);
        let sc = score(&injections, &records);
        for row in &sc.rows {
            if row.injections == 0 || row.hazard.is_cold() {
                continue;
            }
            assert!(
                row.rate().unwrap() >= 0.95,
                "{}: {} detected {} of {}",
                s.name,
                row.hazard.name(),
                row.detected,
                row.injections
            );
        }
        let fp = sc.false_positive_rate().unwrap_or(0.0);
        assert!(fp <= 0.001, "{}: false positive rate {fp}", s.name);
    }
}

#[test]
fn ten_single_hazard_scenarios_cover_every_hazard_once() {
    let mut hazards: Vec<&'static str> = Vec::new();
    for path in corpus::scenario_files(scenarios_dir()).unwrap() {
        let s = ScenarioFile::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap();
        if s.injection.is_empty() {
            continue;
        }
        assert_eq!(
            s.injection.len(),
            1,
            "{} is a single-hazard scenario",
            s.name
        );
        hazards.push(Hazard::parse(&s.injection[0].hazard).unwrap().name());
    }
    hazards.sort_unstable();
    let mut all: Vec<&str> = Hazard::ALL.iter().map(|h| h.name()).collect();
    all.sort_unstable();
    assert_eq!(hazards, all);
}

#[test]
fn generation_is_deterministic_and_seed_sensitive() {
    let text = std::fs::read_to_string(scenarios_dir().join("missing.toml")).unwrap();
    let a = ScenarioFile::from_toml(&text).unwrap();
    let (x, tx) = generate(&a).unwrap();
    let (y, ty) = generate(&a).unwrap();
    assert_eq!(x, y);
    assert_eq!(tx, ty);
    let mut b = a.clone();
    b.seed += 1;
    assert_ne!(
        generate(&b).unwrap().0,
        x,
        "a different seed gives a different stream"
    );
}

#[test]
fn ground_truth_round_trips_and_derived_delay_is_marked() {
    let text = std::fs::read_to_string(scenarios_dir().join("delayed.toml")).unwrap();
    let s = ScenarioFile::from_toml(&text).unwrap();
    let (_, injections) = generate(&s).unwrap();
    assert_eq!(injections.len(), 2, "the delay and its derived backlog");
    assert!(injections[1].derived);
    assert_eq!(injections[1].hazard, Hazard::OutOfOrder);
    for inj in &injections {
        let line = injection_to_json(inj).to_string();
        assert_eq!(&injection_from_json(&line).unwrap(), inj);
    }
    let delayed = &injections[0];
    assert_eq!(
        delayed.grace_ns, 3_000_000_000,
        "grace is 3 x the expected interval"
    );
    assert!(delayed.end_ns > delayed.start_ns);
}

#[test]
fn clean_run_has_no_injections_and_no_hazard_flags() {
    let (_, _, injections, records) = run_scenario(&scenarios_dir().join("clean.toml"));
    assert!(injections.is_empty());
    assert_eq!(
        records.len(),
        5400,
        "nine series at one sample per second for 600 s"
    );
    assert!(records
        .iter()
        .all(|r| r.flags & plausibility_core::flag::HAZARDS == 0));
}

#[test]
fn replay_rejects_malformed_streams_with_line_numbers() {
    let mut out = Vec::new();
    let no_table = b"{\"kind\":\"engine\",\"max_series\":4}\n{\"kind\":\"tick\",\"now_ns\":5}\n";
    let err = replay(no_table, &mut out).unwrap_err();
    assert!(err.starts_with("line 2:"), "{err}");
    let no_end = b"{\"kind\":\"engine\",\"max_series\":4}\n";
    assert!(replay(no_end, &mut out).is_err());
    assert!(replay(b"{\"kind\":\"sample\"}\n", &mut out).is_err());
}

#[test]
fn scorer_detects_and_counts_false_positives_on_a_hand_built_case() {
    let truth = vec![Injection {
        id: 0,
        hazard: Hazard::Missing,
        series: vec![1],
        start_ns: 10_000_000_000,
        end_ns: 20_000_000_000,
        grace_ns: 3_000_000_000,
        derived: false,
        description: String::new(),
    }];
    let rec = |series, first: i64, last: i64, count, flags| OutRecord {
        series,
        action: "annotate".into(),
        first_ns: first,
        last_ns: last,
        count,
        flags,
    };
    let records = vec![
        rec(
            1,
            12_000_000_000,
            12_000_000_000,
            1,
            plausibility_core::flag::MISSING,
        ),
        rec(
            2,
            12_000_000_000,
            12_000_000_000,
            4,
            plausibility_core::flag::MISSING,
        ), // other series: a false positive
        rec(2, 1_000_000_000, 1_000_000_000, 6, 0),
    ];
    let sc = score(&truth, &records);
    let row = sc
        .rows
        .iter()
        .find(|r| r.hazard == Hazard::Missing)
        .unwrap();
    assert_eq!((row.injections, row.detected), (1, 1));
    assert_eq!(row.median_ttd_ns(), Some(2_000_000_000));
    assert_eq!(sc.false_flagged, 4);
    assert_eq!(
        sc.false_total, 10,
        "the record on series 2 at 12 s is not inside any injection"
    );
}
