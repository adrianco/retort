//! Golden corpus manifest (ADR 4): scenario, seed, hashes and record counts.
use crate::{codec::*, sim};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn sha(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Entry {
    pub scenario: String,
    pub seed: u64,
    pub scenario_sha: String,
    pub input: String,
    pub expected: String,
}

/// Generate input twice (must be byte-identical) and compute expected output.
pub fn build(scenario_path: &Path) -> Result<(Value, String, String, String), String> {
    let text = std::fs::read_to_string(scenario_path).map_err(|e| e.to_string())?;
    let sc = sim::load_scenario(&text)?;
    let g1 = sim::generate(&sc)?;
    let g2 = sim::generate(&sc)?;
    if g1.input != g2.input || g1.ground_truth != g2.ground_truth {
        return Err(format!("{}: generation is not deterministic", sc.name));
    }
    let recs = run_filter(&g1.input)?;
    let expected = records_to_jsonl(&recs);
    let row = json!({"scenario": sc.name, "seed": sc.seed, "scenario_sha256": sha(text.as_bytes()),
        "input_sha256": sha(g1.input.as_bytes()), "expected_sha256": sha(expected.as_bytes()),
        "records": recs.len()});
    Ok((row, g1.input, g1.ground_truth, expected))
}

pub fn scenario_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "toml")).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Write corpus/<scenario>/{input,expected,ground_truth}.jsonl for every scenario; returns manifest rows.
pub fn materialise(scen_dir: &Path, out_dir: &Path) -> Result<Vec<Value>, String> {
    let mut rows = Vec::new();
    for p in scenario_files(scen_dir) {
        let (row, input, gt, expected) = build(&p)?;
        let d = out_dir.join(row["scenario"].as_str().unwrap());
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        std::fs::write(d.join("input.jsonl"), input).map_err(|e| e.to_string())?;
        std::fs::write(d.join("expected.jsonl"), expected).map_err(|e| e.to_string())?;
        std::fs::write(d.join("ground_truth.jsonl"), gt).map_err(|e| e.to_string())?;
        rows.push(row);
    }
    Ok(rows)
}
