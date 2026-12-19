//! Simulator, scorer and corpus tests (ADR 12, ADR 4).

use plausibility_core::verdict::{flag, Verdict, FORMAT_VERSION};
use plausibility_core::Kind;
use plausibility_sim::codec::{decode_record, encode_record, OutRecord};
use plausibility_sim::corpus;
use plausibility_sim::generate::{generate, Injection, Input};
use plausibility_sim::runner::run;
use plausibility_sim::scenario::Scenario;
use plausibility_sim::score::{score, Report, HAZARD_NAMES};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scenario(name: &str) -> Scenario {
    Scenario::load(&root().join("scenarios").join(format!("{name}.toml")))
        .unwrap()
        .0
}

/// Generates, runs the reference, and scores, going through the codec as the CLI does.
fn scored(name: &str) -> (Report, Vec<Injection>) {
    let sc = scenario(name);
    let gen = generate(&sc);
    let result = run(&gen.inputs).unwrap();
    let records: Vec<OutRecord> = result
        .records
        .iter()
        .map(|r| decode_record(&encode_record(r)).unwrap())
        .collect();
    (score(&records, &gen.truth), gen.truth)
}

fn out(kind: Kind, series: u64, t: i64, flags: u16, suppressed: u32) -> OutRecord {
    let verdict = Verdict {
        confidence: 255,
        action: 0,
        flags,
        suppressed,
        lag_ms: 0,
        format_version: FORMAT_VERSION,
        rung: 0,
        threshold_version: 1,
    };
    OutRecord {
        kind: kind.as_str().into(),
        series,
        seq_first: 1,
        seq_last: 1,
        t_first_ns: t,
        t_last_ns: t,
        value: 1.0,
        verdict,
        sketch: Vec::new(),
        wire: String::new(),
    }
}

/// The id of a named series of a scenario (ids are assigned in declaration order).
fn id_of(sc: &Scenario, name: &str) -> u64 {
    sc.series()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no series {name}"))
        .id
}

fn truth(hazard: u8, series: u64, start: i64, end: i64, derived: bool) -> Injection {
    Injection {
        id: 0,
        hazard,
        series: vec![series],
        start_ns: start,
        end_ns: end,
        derived,
        expected_interval_ns: 1_000_000_000,
    }
}

#[test]
fn the_generator_is_deterministic_and_seed_sensitive() {
    let sc = scenario("h04-corrupted");
    // Compared as encoded text: NaN values are never equal as f64.
    let text = |sc: &Scenario| -> String {
        generate(sc)
            .inputs
            .iter()
            .map(|i| plausibility_sim::codec::encode_input(i) + "\n")
            .collect()
    };
    let a = text(&sc);
    assert_eq!(a, text(&sc));
    let mut other = sc.clone();
    other.seed += 1;
    assert_ne!(text(&other), a);
}

#[test]
fn injections_are_in_the_ground_truth_and_the_stream_ends_with_a_flush() {
    let sc = scenario("h06-too-rapid");
    let gen = generate(&sc);
    let burst_series = id_of(&sc, "customer.requests_rps.a");
    assert_eq!(gen.truth.len(), 1);
    assert_eq!(gen.truth[0].hazard, 6);
    assert_eq!(gen.truth[0].start_ns, 100_000_000_000);
    let in_burst = gen
        .inputs
        .iter()
        .filter(|i| matches!(i, Input::Sample(s, _) if s.series == burst_series && s.event_ns >= 100_000_000_000 && s.event_ns < 160_000_000_000))
        .count();
    assert!(in_burst > 2500, "burst produced {in_burst} samples");
    assert!(matches!(gen.inputs.last(), Some(Input::Flush)));
}

#[test]
fn the_missing_hazard_removes_samples_and_the_filter_reports_them() {
    let sc = scenario("h01-missing");
    let gen = generate(&sc);
    let result = run(&gen.inputs).unwrap();
    let target = id_of(&sc, "payment-service.throughput_rps.a");
    let missing: Vec<_> = result
        .records
        .iter()
        .filter(|r| r.kind == Kind::Missing && r.series == target)
        .collect();
    assert_eq!(missing.len(), 1);
    assert!(missing[0].t_first_ns >= 100_000_000_000 && missing[0].t_first_ns <= 105_000_000_000);
}

#[test]
fn the_clean_run_has_no_false_positives() {
    let (report, _) = scored("clean");
    assert_eq!(report.clean_flagged, 0);
    assert!(report.clean_samples > 800);
}

#[test]
fn the_hot_path_hazards_are_detected_with_no_false_positives() {
    for (name, hazard) in [
        ("h01-missing", 1u8),
        ("h03-overflowed", 3),
        ("h04-corrupted", 4),
        ("h05-out-of-order", 5),
        ("h06-too-rapid", 6),
        ("h07-infrequent", 7),
        ("h08-delayed", 8),
    ] {
        let (report, _) = scored(name);
        let h = &report.hazards[hazard as usize - 1];
        assert_eq!(
            h.detected,
            h.injections,
            "{name}: {}",
            HAZARD_NAMES[hazard as usize - 1]
        );
        assert_eq!(
            report.clean_flagged, 0,
            "{name}: no false positives outside the injection and its tail"
        );
    }
}

#[test]
fn the_scorer_applies_the_grace_period() {
    let inj = truth(1, 7, 10_000_000_000, 20_000_000_000, false);
    // A missing record 2 s after the end is inside the 3 x 1 s grace: detected.
    let inside = out(Kind::Missing, 7, 22_000_000_000, flag::MISSING, 0);
    let r = score(std::slice::from_ref(&inside), std::slice::from_ref(&inj));
    assert_eq!(r.hazards[0].detected, 1);
    // One 4 s after the end is outside the grace: not detected. The series is clean again by then,
    // so the record is a sample and, being flagged, a false positive.
    let after = out(Kind::Missing, 7, 24_000_000_000, flag::MISSING, 0);
    let r = score(std::slice::from_ref(&after), std::slice::from_ref(&inj));
    assert_eq!(r.hazards[0].detected, 0);
    assert_eq!(r.clean_samples, 1);
    assert_eq!(r.clean_flagged, 1);
}

#[test]
fn derived_injections_are_not_targets_but_exclude_their_window() {
    let derived = truth(8, 9, 0, 5_000_000_000, true);
    let explained = out(Kind::Sample, 9, 2_000_000_000, flag::DELAYED, 0);
    let r = score(
        std::slice::from_ref(&explained),
        std::slice::from_ref(&derived),
    );
    assert_eq!(r.hazards[7].injections, 0);
    assert_eq!(r.clean_samples, 0);
    let unexplained = out(Kind::Sample, 9, 60_000_000_000, flag::DELAYED, 0);
    let r = score(
        std::slice::from_ref(&unexplained),
        std::slice::from_ref(&derived),
    );
    assert_eq!(r.clean_flagged, 1);
}

#[test]
fn records_are_weighted_by_the_samples_they_stand_for() {
    // A summary of 5 samples, flagged, on a series with no injection counts 5 times.
    let summary = out(
        Kind::Summary,
        3,
        5_000_000_000,
        flag::OVERFLOW | flag::SUMMARISED,
        4,
    );
    let r = score(std::slice::from_ref(&summary), &[]);
    assert_eq!(r.clean_samples, 5);
    assert_eq!(r.clean_flagged, 5);
    // A missing record counts once.
    let missing = out(Kind::Missing, 3, 9_000_000_000, flag::MISSING, 0);
    let r = score(std::slice::from_ref(&missing), &[]);
    assert_eq!(r.clean_samples, 1);
}

#[test]
fn the_committed_corpus_verifies() {
    let notes = corpus::verify(&root().join("scenarios"), &root().join("corpus"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(notes.len(), 12);
}

#[test]
fn the_input_stream_is_json_lines_and_decodes_to_what_was_generated() {
    let sc = scenario("h10-degradation");
    let gen = generate(&sc);
    let text: String = gen
        .inputs
        .iter()
        .map(|i| plausibility_sim::codec::encode_input(i) + "\n")
        .collect();
    for line in text.lines() {
        assert!(line.starts_with('{') && line.ends_with('}'), "{line}");
    }
    let decoded: Vec<Input> = text
        .lines()
        .map(|l| plausibility_sim::codec::decode_input(l).unwrap())
        .collect();
    assert_eq!(decoded, gen.inputs);
    for i in &decoded {
        if let Input::Sample(s, _) = i {
            assert!(
                s.arrival_ns >= s.event_ns,
                "a sample cannot arrive before it happened"
            );
        }
    }
}
