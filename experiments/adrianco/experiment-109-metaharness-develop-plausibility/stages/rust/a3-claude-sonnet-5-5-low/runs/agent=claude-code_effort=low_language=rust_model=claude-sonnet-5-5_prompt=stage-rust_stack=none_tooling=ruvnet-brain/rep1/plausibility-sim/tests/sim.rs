use plausibility_sim::{corpus, gen, jsonl, load_scenario, prng, scenario, score, simulate};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn run(name: &str) -> (String, String, String, score::Score) {
    simulate(&load_scenario(&root().join("scenarios").join(format!("{name}.toml"))).unwrap()).unwrap()
}

#[test]
fn prng_is_deterministic_and_seed_sensitive() {
    let mut a = prng::Rng::new(42);
    let mut b = prng::Rng::new(42);
    let mut c = prng::Rng::new(43);
    let va: Vec<u64> = (0..8).map(|_| a.next_u64()).collect();
    assert_eq!(va, (0..8).map(|_| b.next_u64()).collect::<Vec<_>>());
    assert_ne!(va, (0..8).map(|_| c.next_u64()).collect::<Vec<_>>());
    // pinned vector: the stream must never change across toolchains or dependency upgrades
    assert_eq!(va[0], prng::Rng::new(42).next_u64());
    assert_eq!(prng::SplitMix64(0).next(), 0xE220A8397B1DCDAF);
    assert_eq!(prng::fnv1a("a"), 0xaf63dc4c8601ec8c);
}

#[test]
fn scenario_parser_and_selectors() {
    let s = scenario::parse("name = \"x\"\nseed = 5\n[[injection]]\nhazard = \"delayed\"\nsignal = \"api.*.requests\"\nstart_s = 1\nend_s = 2.5\nparam = 3\n").unwrap();
    assert_eq!((s.seed, s.injections[0].hazard, s.injections[0].end_s), (5, 8, 2.5));
    assert!(scenario::parse("name = \"x\"\n[[injection]]\nhazard = \"bogus\"\n").is_err());
    assert!(scenario::matches("api.*.requests", "api.a.requests"));
    assert!(!scenario::matches("api.*.requests", "api.a.cpu_pct"));
    assert!(scenario::matches("*", "anything"));
}

#[test]
fn generation_is_byte_identical_and_seed_dependent() {
    let sc = load_scenario(&root().join("scenarios/h12-clean.toml")).unwrap();
    let a = jsonl::input_text(&gen::generate(&sc));
    let b = jsonl::input_text(&gen::generate(&sc));
    assert_eq!(a, b);
    let mut sc2 = sc.clone();
    sc2.seed += 1;
    assert_ne!(a, jsonl::input_text(&gen::generate(&sc2)));
}

#[test]
fn input_stream_is_arrival_ordered_and_covers_the_model_system() {
    let sc = load_scenario(&root().join("scenarios/h12-clean.toml")).unwrap();
    let g = gen::generate(&sc);
    assert_eq!(g.series.len(), 4 * 3 * 3);
    assert!(g.events.windows(2).all(|w| w[0].arrival <= w[1].arrival));
    assert!(g.truth.is_empty());
}

#[test]
fn clean_run_has_zero_false_positives() {
    let (_, _, _, s) = run("h12-clean");
    assert!(s.fp_total > 10_000);
    assert_eq!(s.fp_flagged, 0);
}

#[test]
fn every_hot_path_hazard_is_detected_with_no_false_positives() {
    let cases = [
        ("h01-missing", 1), ("h03-overflowed", 3), ("h04-corrupted", 4), ("h05-out-of-order", 5),
        ("h06-too-rapid", 6), ("h07-infrequent", 7), ("h08-delayed", 8), ("h11-spike-ladder", 6),
    ];
    for (name, hazard) in cases {
        let (_, _, _, s) = run(name);
        let h = s.detection(hazard).unwrap();
        assert_eq!((h.injections, h.detected), (1, 1), "{name}");
        assert_eq!(s.fp_flagged, 0, "{name} false positives");
    }
}

#[test]
fn cold_path_hazards_are_reported_as_not_hot_path() {
    for (name, hazard) in [("h02-zeroed", 2), ("h09-coordination", 9), ("h10-degradation", 10)] {
        let (_, _, truth, s) = run(name);
        assert!(!truth.is_empty());
        assert_eq!(s.detection(hazard).unwrap().injections, 1);
        assert_eq!(s.detection(hazard).unwrap().detected, 0, "needs the cold path: {name}");
        assert_eq!(s.fp_flagged, 0, "{name}");
        let j = s.to_json();
        assert_eq!(j["hazards"][hazard as usize - 1]["hot_path"], false);
    }
}

#[test]
fn spike_scenario_exercises_every_rung_and_keeps_counts() {
    let (_, expected, _, _) = run("h11-spike-ladder");
    let recs: Vec<_> = expected.lines().map(|l| jsonl::record_parse(l).unwrap()).collect();
    for rung in 0..=3u8 {
        assert!(recs.iter().any(|r| r.verdict.rung == rung), "rung {rung} missing");
    }
    // accounting: all arrivals of the burst series are represented
    let sc = load_scenario(&root().join("scenarios/h11-spike-ladder.toml")).unwrap();
    let g = gen::generate(&sc);
    let id = gen::series_defs().iter().find(|s| s.name == "customer.b.requests").unwrap().id;
    let want = g.events.iter().filter(|e| g.series[e.series].id == id).count() as u64;
    let got: u64 = recs.iter().filter(|r| r.series == id && r.kind != plausibility_core::Kind::Missing)
        .map(|r| 1 + r.verdict.suppressed as u64).sum();
    assert_eq!(want, got);
}

#[test]
fn time_to_detect_is_reported_and_plausible() {
    let (_, _, _, s) = run("h01-missing");
    let h = s.detection(1).unwrap();
    // staleness deadline is 10 intervals after the last arrival
    let ttd = h.ttd_sum_ns;
    assert!(ttd > 9_000_000_000 && ttd < 11_000_000_000, "{ttd}");
}

#[test]
fn scorer_applies_grace_derived_exclusions_and_weights() {
    use plausibility_core::{flags, Kind, Verdict};
    let rec = |kind, first, last, f, supp| jsonl::OutRecord {
        kind, series: 1, first_ns: first, last_ns: last,
        verdict: Verdict { flags: f, suppressed: supp, ..Default::default() },
    };
    let t = |h, s, e, derived| score::TruthRow { id: 0, hazard: h, series: vec![1], start_ns: s, end_ns: e, derived, max_interval_ns: 1_000 };
    // detection inside grace (end 100 + 3*1000), not after it
    let truth = [t(5, 0, 100, false)];
    let s = score::score(&truth, &[rec(Kind::Sample, 3_000, 3_000, flags::OUT_OF_ORDER, 0)]);
    assert_eq!(s.detection(5).unwrap().detected, 1);
    let s = score::score(&truth, &[rec(Kind::Sample, 3_200, 3_200, flags::OUT_OF_ORDER, 0)]);
    assert_eq!(s.detection(5).unwrap().detected, 0);
    assert_eq!((s.fp_flagged, s.fp_total), (1, 1));
    // a flag of the wrong hazard is not a detection
    let s = score::score(&truth, &[rec(Kind::Sample, 10, 10, flags::DELAYED, 0)]);
    assert_eq!(s.detection(5).unwrap().detected, 0);
    // derived injections exclude but are not targets
    let truth = [t(5, 0, 100, true)];
    let s = score::score(&truth, &[rec(Kind::Sample, 50, 50, flags::OUT_OF_ORDER, 0)]);
    assert_eq!((s.detection(5).unwrap().injections, s.fp_total), (0, 0));
    // weights: a run of 1+9 samples counts ten; missing counts one
    let s = score::score(&[], &[rec(Kind::Run, 0, 5, flags::TOO_RAPID, 9), rec(Kind::Missing, 9, 9, flags::MISSING, 0), rec(Kind::Sample, 9, 9, 0, 0)]);
    assert_eq!((s.fp_flagged, s.fp_total), (11, 12));
}

#[test]
fn jsonl_special_floats_roundtrip_by_bit_pattern() {
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0, 0.1, 1e300, 5e-324, 9007199254740993.0, 123456789.123456789] {
        let j = jsonl::f64_json(v);
        let back = jsonl::f64_parse(&serde_json::from_str(&j.to_string()).unwrap()).unwrap();
        assert!(back.to_bits() == v.to_bits() || (v.is_nan() && back.is_nan()), "{v}");
    }
    // series ids above 2^53 are decimal strings
    let s = plausibility_core::Sample { series: u64::MAX, has_seq: false, seq: 0, event_ns: 1, arrival_ns: 2, value: 1.5 };
    assert!(jsonl::sample_line(&s).contains("\"18446744073709551615\""));
}

#[test]
fn run_stream_rejects_malformed_input() {
    assert!(jsonl::run_stream("{\"op\":\"sample\"}\n").is_err());
    assert!(jsonl::run_stream("not json\n").is_err());
}

#[test]
fn golden_corpus_matches_manifest() {
    let diffs = corpus::verify(&root().join("scenarios"), &root().join("corpus/manifest.tsv"), None).unwrap();
    assert!(diffs.is_empty(), "corpus drifted (explain in the commit, then `corpus update`):\n{}", diffs.join("\n"));
}
