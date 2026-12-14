//! Every scenario meets the PRFAQ release criteria: >= 95% detection per
//! hot-path hazard, >= 80% per cold-path hazard, <= 0.1% false positives.
use plausibility_corpus::*;
use plausibility_sim::*;

const COLD: [&str; 4] = ["zeroed", "corrupted_cross", "coordination", "degradation"];

fn scenarios() -> Vec<(String, Scenario)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
        .map(|p| {
            let s = Scenario::from_toml(&std::fs::read_to_string(&p).unwrap()).unwrap();
            (s.name.clone(), s)
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

#[test]
fn all_scenarios_meet_release_criteria() {
    let all = scenarios();
    assert!(all.len() >= 11, "ten single-hazard scenarios plus clean");
    for (name, sc) in all {
        let sim = simulate(&sc);
        let recs = run_ops(&sim.ops);
        let s = score::score(&sim.truth, &recs);
        for (h, v) in &s.hazards {
            let need = if COLD.contains(&h.as_str()) { 0.80 } else { 0.95 };
            assert!(v.detection_rate >= need, "{name}: {h} detection {}", v.detection_rate);
        }
        assert!(s.false_positive_rate <= 0.001, "{name}: fp rate {}", s.false_positive_rate);
        // accounting: every generated sample is in exactly one record
        let n_in = sim.ops.iter().filter(|o| matches!(o, Op::Sample { .. })).count() as u64;
        let n_out: u64 = recs.iter().filter(|r| r.kind != plausibility_core::RecordKind::Missing).map(|r| r.count as u64).sum();
        assert_eq!(n_in, n_out, "{name}: accounting");
    }
}

#[test]
fn single_hazard_scenarios_cover_all_ten_hazards() {
    let mut seen = std::collections::BTreeSet::new();
    for (_, sc) in scenarios() {
        if sc.injections.len() == 1 {
            seen.insert(sc.injections[0].hazard.clone());
        }
    }
    for h in plausibility_core::HAZARD_NAMES {
        assert!(seen.contains(h), "no single-hazard scenario for {h}");
    }
}

#[test]
fn spike_ladder_reaches_every_rung() {
    let sc = scenarios().into_iter().find(|(n, _)| n == "too-rapid").unwrap().1;
    let recs = run_ops(&simulate(&sc).ops);
    for rung in 0..4u8 {
        assert!(recs.iter().any(|r| r.verdict.rung as u8 == rung), "rung {rung} never reached");
    }
}

#[test]
fn hot_path_alone_marks_cold_hazards_unchecked_when_cold_results_expire() {
    // Replay the zeroed scenario with cold tables stripped after the first: cold
    // hazards must be reported as UNCHECKED, never as passed (ADR 7).
    let sc = scenarios().into_iter().find(|(n, _)| n == "zeroed").unwrap().1;
    let mut ops = simulate(&sc).ops;
    let mut seen_table = 0;
    ops.retain(|o| {
        if matches!(o, Op::Table(_)) {
            seen_table += 1;
            seen_table == 1
        } else {
            true
        }
    });
    let recs = run_ops(&ops);
    let late: Vec<_> = recs.iter().filter(|r| r.last_ns > 10_000_000_000).collect();
    assert!(!late.is_empty());
    assert!(late.iter().all(|r| r.verdict.flags & plausibility_core::UNCHECKED != 0));
}

#[test]
fn checked_in_manifest_matches_regeneration() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let Ok(manifest) = std::fs::read_to_string(format!("{root}/corpus/MANIFEST.tsv")) else { return };
    let all = scenarios();
    for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let sc = &all.iter().find(|(n, _)| n == f[0]).expect("scenario in manifest exists").1;
        let sim = simulate(sc);
        let recs = run_ops(&sim.ops);
        assert_eq!(recs.len().to_string(), f[5], "{}: record count", f[0]);
    }
}
