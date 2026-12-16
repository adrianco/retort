//! Milestone 1+2 acceptance: the simulator is deterministic, the scorer works, and the
//! Rust core meets the PRFAQ release criteria on the simulator's scenarios.
use plausibility_core::flags as F;
use plausibility_core::wire::parse_record;
use plausibility_core::{Action, RecKind};
use plausibility_sim::model::generate;
use plausibility_sim::scenario::{parse_scenario, COLD_HAZARDS};
use plausibility_sim::score::{parse_truth, score, Score};
use plausibility_sim::{corpus, load_scenario, records_jsonl, run_core};
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios")
}

fn all_scores(seeds: &[u64]) -> Score {
    let mut total = Score::default();
    for n in corpus::scenario_names(&dir()).unwrap() {
        for &s in seeds {
            let sc = load_scenario(&n, &dir()).unwrap();
            let g = generate(&sc, Some(s));
            let recs = run_core(&g.input).unwrap();
            total.merge(&score(&g.truth, &recs));
        }
    }
    total
}

#[test]
fn generation_is_byte_identical_for_the_same_seed_and_differs_across_seeds() {
    let sc = load_scenario("delayed", &dir()).unwrap();
    let a = generate(&sc, Some(5));
    let b = generate(&sc, Some(5));
    let c = generate(&sc, Some(6));
    assert_eq!(a.input, b.input);
    assert_eq!(a.truth_jsonl, b.truth_jsonl);
    assert_ne!(a.input, c.input);
}

#[test]
fn input_is_in_arrival_order_and_ids_use_the_string_encoding() {
    let sc = load_scenario("out-of-order", &dir()).unwrap();
    let g = generate(&sc, None);
    let mut last = i64::MIN;
    let mut n = 0;
    for l in g.input.lines() {
        if let plausibility_core::wire::Event::Sample(s) = plausibility_core::wire::parse_event(l).unwrap() {
            assert!(s.arrival_ns >= last, "arrival order");
            last = s.arrival_ns;
            n += 1;
        }
    }
    assert!(n > 10_000);
    assert!(g.input.contains("\"series\":\""), "ids above 2^53 are decimal strings");
}

#[test]
fn ten_single_hazard_scenarios_exist_with_one_hazard_each() {
    let mut hazards = std::collections::BTreeSet::new();
    for n in corpus::scenario_names(&dir()).unwrap() {
        let sc = load_scenario(&n, &dir()).unwrap();
        let hs: std::collections::BTreeSet<u8> = sc.injections.iter().map(|i| i.hazard).collect();
        if hs.len() == 1 && !n.starts_with("ladder") {
            hazards.insert(*hs.iter().next().unwrap());
            let sigs: std::collections::BTreeSet<_> = sc.injections.iter().map(|i| i.signal.clone()).collect();
            assert_eq!(sigs.len(), 1, "{n}: one signal");
        }
    }
    assert_eq!(hazards.len(), 10);
}

#[test]
fn hot_path_hazards_meet_the_95_percent_detection_target() {
    let t = all_scores(&[1, 2, 3]);
    for h in 1..=10u8 {
        let hs = &t.hazards[h as usize - 1];
        assert!(hs.injections > 0, "hazard {h} has injections");
        if COLD_HAZARDS.contains(&h) {
            // Without the cold path these must not be claimed, only reported unchecked.
            assert_eq!(hs.detected, 0, "hazard {h} is cold-path only");
        } else {
            assert!(hs.rate().unwrap() >= 0.95, "hazard {h}: {:?}", hs);
        }
    }
    println!("{}", t.report());
}

#[test]
fn false_positive_rate_is_at_most_0_1_percent() {
    let t = all_scores(&[1, 2, 3]);
    assert!(t.fp_total > 500_000);
    assert!(t.fp_rate() <= 0.001, "fp rate {}", t.fp_rate());
    // and on the clean run alone it is exactly zero
    let sc = load_scenario("clean-run", &dir()).unwrap();
    let g = generate(&sc, None);
    assert!(g.truth.is_empty());
    let s = score(&g.truth, &run_core(&g.input).unwrap());
    assert_eq!(s.fp_flagged, 0);
}

#[test]
fn time_to_detect_is_reported_and_within_the_injection() {
    let t = all_scores(&[1]);
    for h in [1usize, 3, 4, 5, 6, 7, 8] {
        let hs = &t.hazards[h - 1];
        assert_eq!(hs.ttd_ns.len() as u32, hs.detected);
        assert!(hs.ttd_ns.iter().all(|&x| (0..=40_000_000_000).contains(&x)), "hazard {h}: {:?}", hs.ttd_ns);
    }
}

#[test]
fn ladder_storm_climbs_every_rung_and_never_loses_count() {
    let sc = load_scenario("ladder-storm", &dir()).unwrap();
    let g = generate(&sc, None);
    let recs = run_core(&g.input).unwrap();
    let id = g.truth[0].signals[0];
    let mine: Vec<_> = recs.iter().filter(|r| r.series == id).collect();
    let mut rungs = [false; 4];
    for r in &mine {
        rungs[r.verdict.rung as usize] = true;
    }
    assert_eq!(rungs, [true; 4], "all four rungs used");
    assert!(mine.iter().any(|r| r.kind == RecKind::Run && r.verdict.action == Action::Dedup));
    assert!(mine.iter().any(|r| r.kind == RecKind::Summary && r.verdict.action == Action::Summarise && r.p99 >= r.p50));
    assert!(mine.iter().any(|r| r.verdict.action == Action::Sample && r.verdict.suppressed > 0));
    // every sample for the series is represented exactly once
    let in_samples = g
        .input
        .lines()
        .filter(|l| l.contains("\"t\":\"sample\"") && l.contains(&format!("\"series\":\"{id}\"")))
        .count() as u64;
    let rep: u64 = mine.iter().filter(|r| r.kind != RecKind::Missing).map(|r| r.count as u64).sum();
    assert_eq!(rep, in_samples);
    // suppression is visible
    assert!(mine.iter().filter(|r| r.verdict.suppressed > 0).all(|r| r.verdict.flags & F::SUMMARISED != 0));
    // far fewer records than samples at the top rung
    assert!((mine.len() as u64) < in_samples / 2);
}

#[test]
fn output_and_truth_files_round_trip_through_the_score_cli_path() {
    let sc = load_scenario("overflowed", &dir()).unwrap();
    let g = generate(&sc, None);
    let recs = run_core(&g.input).unwrap();
    let text = records_jsonl(&recs);
    let back: Vec<_> = text.lines().map(|l| parse_record(l).unwrap()).collect();
    assert_eq!(back.len(), recs.len());
    let truth = parse_truth(&g.truth_jsonl).unwrap();
    assert_eq!(truth.len(), g.truth.len());
    assert_eq!(truth[0].signals, g.truth[0].signals);
    let a = score(&g.truth, &recs).report();
    let b = score(&truth, &back).report();
    assert_eq!(a, b);
}

#[test]
fn delayed_scenario_records_derived_exclusions() {
    let sc = load_scenario("delayed", &dir()).unwrap();
    let g = generate(&sc, None);
    assert_eq!(g.truth.iter().filter(|t| !t.derived).count(), 3);
    assert_eq!(g.truth.iter().filter(|t| t.derived).count(), 6);
}

#[test]
fn scenario_parser_rejects_bad_input() {
    assert!(parse_scenario("name = \"x\"\n[[inject]]\nhazard = \"nope\"\n").is_err());
    assert!(parse_scenario("description = \"no name\"").is_err());
    assert!(parse_scenario("name = \"x\"\n[[inject]]\nhazard = \"missing\"\nsignal = \"a\"\nstart_s = 5\nend_s = 3\n").is_err());
}

#[test]
fn golden_corpus_manifest_verifies() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/MANIFEST.tsv");
    let problems = corpus::verify(&dir(), &manifest).unwrap();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
