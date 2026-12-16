//! `plausibility-sim`: deterministic simulator, ground truth, scorer and corpus tooling (ADR 12).
pub mod corpus;
pub mod gen;
pub mod jsonl;
pub mod prng;
pub mod scenario;
pub mod score;

use std::path::Path;

/// Generate a scenario, run the Rust core and score it. Returns (input, expected, truth, score).
pub fn simulate(sc: &scenario::Scenario) -> Result<(String, String, String, score::Score), String> {
    let g = gen::generate(sc);
    let input = jsonl::input_text(&g);
    let expected = jsonl::run_stream(&input)?;
    let truth_text = jsonl::truth_text(&g);
    let s = score_texts(&truth_text, &expected)?;
    Ok((input, expected, truth_text, s))
}

pub fn score_texts(truth: &str, expected: &str) -> Result<score::Score, String> {
    let t = score::parse_truth(truth)?;
    let recs: Vec<_> = expected
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(jsonl::record_parse)
        .collect::<Result<_, _>>()?;
    Ok(score::score(&t, &recs))
}

pub fn load_scenario(p: &Path) -> Result<scenario::Scenario, String> {
    scenario::parse(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)
}
