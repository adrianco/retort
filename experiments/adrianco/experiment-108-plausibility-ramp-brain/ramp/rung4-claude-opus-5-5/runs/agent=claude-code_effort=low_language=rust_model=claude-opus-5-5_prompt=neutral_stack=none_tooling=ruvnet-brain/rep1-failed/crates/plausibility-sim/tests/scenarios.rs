use plausibility_sim::jsonl::{op_from_json, op_to_json, record_from_json, record_to_json, records_equal, run_ops};
use plausibility_sim::{corpus_config, fuzz, ops_to_jsonl, score::score, simulate, Scenario};
use std::fs;

fn load(name: &str) -> Scenario {
    let p = format!("{}/../../scenarios/{name}.toml", env!("CARGO_MANIFEST_DIR"));
    Scenario::from_toml(&fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn simulator_is_deterministic() {
    let sc = load("01-missing");
    let a = ops_to_jsonl(&simulate(&sc, &corpus_config()).ops);
    let b = ops_to_jsonl(&simulate(&sc, &corpus_config()).ops);
    assert_eq!(a, b);
    let mut sc2 = sc.clone();
    sc2.seed += 1;
    assert_ne!(a, ops_to_jsonl(&simulate(&sc2, &corpus_config()).ops));
}

#[test]
fn hot_path_hazards_detected_by_core() {
    for (name, hazard) in [
        ("01-missing", "missing"),
        ("03-overflowed", "overflowed"),
        ("04-corrupted", "corrupted"),
        ("05-out-of-order", "out_of_order"),
        ("06-too-rapid", "too_rapid"),
        ("07-infrequent", "infrequent"),
        ("08-delayed", "delayed"),
    ] {
        let sim = simulate(&load(name), &corpus_config());
        let s = score(&run_ops(&sim.ops), &sim.truth);
        let h = &s.per_hazard[hazard];
        assert_eq!((h.detected, h.injections), (1, 1), "{name}");
        assert!(s.false_positive_rate < 0.005, "{name} fp {}", s.false_positive_rate);
    }
}

#[test]
fn clean_run_has_no_false_positives_and_counts_survive() {
    let sim = simulate(&load("clean"), &corpus_config());
    let recs = run_ops(&sim.ops);
    let s = score(&recs, &sim.truth);
    assert_eq!(s.flagged_clean_samples, 0);
    let n = sim.ops.iter().filter(|o| matches!(o, plausibility_sim::jsonl::Op::Sample { .. })).count() as u64;
    assert_eq!(s.samples_accounted, n);
}

#[test]
fn spike_ladder_reached_and_accounted() {
    let sim = simulate(&load("zone-failure"), &corpus_config());
    let recs = run_ops(&sim.ops);
    let n = sim.ops.iter().filter(|o| matches!(o, plausibility_sim::jsonl::Op::Sample { .. })).count() as u64;
    let accounted: u64 = recs.iter().filter(|r| r.kind != plausibility_core::RecordKind::Missing).map(|r| r.count as u64).sum();
    assert_eq!(accounted, n, "every sample accounted for");
    for rung in 0..4u8 {
        assert!(recs.iter().any(|r| r.verdict.rung == rung), "rung {rung}");
    }
    assert!(recs.len() < n as usize / 2, "ladder reduces output");
}

#[test]
fn ground_truth_includes_derived_backlog() {
    let sim = simulate(&load("08-delayed"), &corpus_config());
    assert_eq!(sim.truth.len(), 2);
    assert!(sim.truth[1].derived && sim.truth[1].hazard == "out_of_order");
}

#[test]
fn jsonl_roundtrip_preserves_everything() {
    let ops = fuzz::batch(9, 200);
    for op in &ops {
        let line = op_to_json(op).to_string();
        let back = op_from_json(&line).unwrap();
        assert_eq!(op_to_json(&back).to_string(), line);
    }
    for r in run_ops(&ops) {
        let back = record_from_json(&record_to_json(&r).to_string()).unwrap();
        assert!(records_equal(&r, &back));
    }
}

#[test]
fn serialized_stream_replays_identically() {
    use plausibility_sim::prng::Rng;
    let mut rng = Rng::new(1);
    for i in 0..2000 {
        let ops = fuzz::stream(&mut rng);
        let text = ops_to_jsonl(&ops);
        let back: Vec<_> = text.lines().map(|l| op_from_json(l).unwrap()).collect();
        let (a, b) = (run_ops(&ops), run_ops(&back));
        if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| !records_equal(x, y)) {
            for (o, p) in ops.iter().zip(&back) {
                let (x, y) = (format!("{o:?}"), format!("{p:?}"));
                if x != y {
                    panic!("stream {i}: op differs after JSON round trip:\n{x}\n{y}");
                }
            }
            panic!("stream {i} differs");
        }
    }
}
