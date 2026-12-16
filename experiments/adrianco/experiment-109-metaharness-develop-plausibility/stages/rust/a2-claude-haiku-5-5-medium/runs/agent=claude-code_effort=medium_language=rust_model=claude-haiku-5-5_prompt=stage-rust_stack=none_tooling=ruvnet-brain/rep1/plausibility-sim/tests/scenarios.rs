//! End-to-end checks on every scenario file: the generator is deterministic, the
//! reference core detects each hot-path hazard in its scenario, and the clean run
//! stays under the release false-positive limit (PRFAQ: at most 0.1 percent).

use plausibility_sim::hazard::Hazard;
use plausibility_sim::jsonl::{decode_record, encode_line, OutRecord};
use plausibility_sim::replay::{records_to_text, replay_lines, replay_text};
use plausibility_sim::scenario::Scenario;
use plausibility_sim::score::score;
use plausibility_sim::sim::generate;
use std::fs;

fn scenario_files() -> Vec<(String, String)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    let mut v: Vec<(String, String)> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), fs::read_to_string(p).unwrap()))
        .collect();
    v.sort();
    v
}

fn run_scenario(text: &str) -> (Scenario, Vec<plausibility_core::Record>, String) {
    let sc = Scenario::parse(text).expect("scenario parses");
    let g = generate(&sc);
    let input: String = g.lines.iter().map(|l| encode_line(l) + "\n").collect();
    let recs = replay_text(&input).expect("replay");
    (sc, recs, input)
}

fn scored(text: &str) -> plausibility_sim::score::ScoreReport {
    let (sc, recs, _) = run_scenario(text);
    let truth = generate(&sc).truth;
    let out: Vec<OutRecord> = records_to_text(&recs)
        .lines()
        .map(|l| decode_record(l).unwrap())
        .collect();
    score(&truth, &out, &sc.name, sc.seed)
}

#[test]
fn all_scenarios_parse_and_are_deterministic() {
    for (name, text) in scenario_files() {
        let sc = Scenario::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let a: String = generate(&sc).lines.iter().map(|l| encode_line(l) + "\n").collect();
        let b: String = generate(&sc).lines.iter().map(|l| encode_line(l) + "\n").collect();
        assert_eq!(a, b, "{name}: generator output differs between runs");
        let ra = replay_text(&a).unwrap();
        let rb = replay_text(&b).unwrap();
        assert_eq!(records_to_text(&ra), records_to_text(&rb), "{name}: replay differs");
    }
}

#[test]
fn ten_hazard_scenarios_exist_with_one_injection_each() {
    let files = scenario_files();
    let mut seen = Vec::new();
    for h in Hazard::ALL {
        let prefix = format!("h{:02}-", h.number());
        let (name, text) = files.iter().find(|(n, _)| n.starts_with(&prefix)).expect("scenario present");
        let sc = Scenario::parse(text).unwrap();
        assert_eq!(sc.injections.len(), 1, "{name} has one injection");
        assert_eq!(sc.injections[0].truth.hazard, h, "{name} injects {}", h.name());
        seen.push(h);
    }
    assert_eq!(seen.len(), 10);
}

#[test]
fn hot_path_detects_each_hot_hazard_in_its_scenario() {
    for (name, text) in scenario_files() {
        if !name.starts_with('h') {
            continue;
        }
        let number: u8 = name[1..3].parse().unwrap();
        let h = Hazard::ALL[number as usize - 1];
        let rep = scored(&text);
        let row = rep.hazards.iter().find(|r| r.hazard == h.name()).unwrap();
        assert_eq!(row.injections, 1, "{name}");
        if h.is_hot() {
            assert!(
                row.detection_rate.unwrap_or(0.0) >= 0.95,
                "{name}: hot hazard {} detected {}/{}",
                h.name(),
                row.detected,
                row.injections
            );
            assert!(row.median_ttd_ms.unwrap() < 10_000.0, "{name}: time to detect");
        }
    }
}

#[test]
fn clean_run_is_under_the_false_positive_limit() {
    let (_, text) = scenario_files().into_iter().find(|(n, _)| n == "clean").unwrap();
    let rep = scored(&text);
    assert_eq!(rep.hazards.iter().map(|h| h.injections).sum::<u32>(), 0);
    let rate = rep.false_positives.rate.unwrap_or(0.0);
    assert!(rate <= 0.001, "false-positive rate {rate}");
    assert!(rep.false_positives.clean_samples > 2000);
}

#[test]
fn input_round_trips_through_the_codec() {
    let (_, text) = scenario_files().into_iter().find(|(n, _)| n == "h03-overflowed").unwrap();
    let (sc, _, input) = run_scenario(&text);
    let direct = records_to_text(&replay_lines(&generate(&sc).lines).unwrap());
    let via_text = records_to_text(&replay_text(&input).unwrap());
    assert_eq!(direct, via_text, "text stream and in-memory lines replay identically");
}

#[test]
fn accounting_holds_for_every_scenario() {
    for (name, text) in scenario_files() {
        let (_, recs, input) = run_scenario(&text);
        let arrivals = input.lines().filter(|l| l.contains("\"type\":\"sample\"")).count() as u64;
        let counted: u64 = recs.iter().filter(|r| r.kind != plausibility_core::RecordKind::Missing).map(|r| r.count).sum();
        assert_eq!(counted, arrivals, "{name}: every sample accounted for");
    }
}

