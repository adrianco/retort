use plausibility_sim::{codec, score, sim};
use plausibility_core::*;
use std::path::PathBuf;

fn load(name: &str) -> sim::Generated {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(format!("{name}.toml"));
    sim::generate(&sim::load_scenario(&std::fs::read_to_string(p).unwrap()).unwrap()).unwrap()
}

fn scored(name: &str) -> (score::Score, Vec<Record>) {
    let g = load(name);
    let recs = codec::run_filter(&g.input).unwrap();
    (score::score(&recs, &score::parse_ground_truth(&g.ground_truth).unwrap()), recs)
}

#[test]
fn generation_is_deterministic() {
    assert_eq!(load("missing").input, load("missing").input);
    assert_ne!(load("missing").input, load("corrupted").input);
}

#[test]
fn clean_run_false_positive_rate_is_below_release_limit() {
    let (s, recs) = scored("clean");
    assert!(recs.len() > 10_000);
    assert!(s.fp_rate() <= 0.001, "{}", s.report());
}

#[test]
fn every_hot_path_hazard_is_detected() {
    for (scn, hz) in [("missing", "missing"), ("overflowed", "overflowed"), ("corrupted", "corrupted"),
        ("out-of-order", "out_of_order"), ("too-rapid", "too_rapid"), ("infrequent", "infrequent"), ("delayed", "delayed")] {
        let (s, _) = scored(scn);
        assert!(s.detection_rate(hz).unwrap() >= 0.95, "{scn}: {}", s.report());
        assert!(s.fp_rate() <= 0.001, "{scn}: {}", s.report());
    }
}

#[test]
fn cold_hazards_are_not_claimed_by_the_hot_path() {
    for (scn, hz) in [("zeroed", "zeroed"), ("coordination", "coordination"), ("degradation", "degradation")] {
        let (s, _) = scored(scn);
        assert_eq!(s.detection_rate(hz).unwrap(), 0.0);
    }
}

#[test]
fn spike_ladder_reaches_every_rung_and_counts_survive() {
    let g = load("spike-ladder");
    let recs = codec::run_filter(&g.input).unwrap();
    let mut seen = [false; 5];
    for r in &recs { seen[r.verdict.action as usize] = true; }
    assert!(seen[A_PASS as usize] && seen[A_DEDUP as usize] && seen[A_SUMMARISE as usize] && seen[A_SAMPLE as usize], "{seen:?}");
    let samples = g.input.lines().filter(|l| l.contains("\"series\"") && l.contains("\"v\"") && !l.contains("\"cfg\"")).count() as u64;
    let accounted: u64 = recs.iter().filter(|r| r.kind != Kind::Missing).map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(samples, accounted);
    // Suppression is always visible.
    assert!(recs.iter().filter(|r| r.verdict.suppressed > 0).all(|r| r.verdict.flags & F_SUMMARISED != 0));
}

#[test]
fn records_roundtrip_through_jsonl() {
    let g = load("corrupted");
    let recs = codec::run_filter(&g.input).unwrap();
    let back = codec::parse_records(&codec::records_to_jsonl(&recs)).unwrap();
    assert_eq!(recs.len(), back.len());
    assert!(recs.iter().zip(&back).all(|(a, b)| codec::records_equal(a, b)));
}
