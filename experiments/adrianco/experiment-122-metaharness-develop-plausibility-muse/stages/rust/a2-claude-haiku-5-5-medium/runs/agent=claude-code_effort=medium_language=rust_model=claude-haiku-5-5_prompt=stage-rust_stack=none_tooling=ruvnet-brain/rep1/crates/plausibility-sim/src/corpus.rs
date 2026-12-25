//! The golden corpus (ADR 4): recorded input streams and the reference core's output for
//! each scenario, checked in as a manifest of SHA-256 hashes. The files themselves are
//! regenerated from the scenarios; they are too large for git.
//!
//! `update` rewrites the files and the manifest. `verify` regenerates everything, fails if
//! the scenario, the stream, the truth or the reference output differ from the manifest,
//! and therefore fails on any change in behaviour that was not recorded.

use std::fs;
use std::path::{Path, PathBuf};

use crate::pipeline::run_scenario;
use crate::scenario::{self, Scenario};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub scenario: String,
    pub seed: u64,
    pub scenario_sha256: String,
    pub input_sha256: String,
    pub truth_sha256: String,
    pub expected_sha256: String,
    pub input_records: usize,
    pub expected_records: usize,
}

const HEADER: &str =
    "scenario\tseed\tscenario_sha256\tinput_sha256\ttruth_sha256\texpected_sha256\tinput_records\texpected_records";

pub fn render_manifest(rows: &[Row]) -> String {
    let mut s = String::from(HEADER);
    s.push('\n');
    for r in rows {
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.scenario,
            r.seed,
            r.scenario_sha256,
            r.input_sha256,
            r.truth_sha256,
            r.expected_sha256,
            r.input_records,
            r.expected_records
        ));
    }
    s
}

pub fn parse_manifest(text: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if n == 0 || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err(format!("manifest line {}: expected 8 columns", n + 1));
        }
        let num = |s: &str| s.parse::<usize>().map_err(|_| format!("manifest line {}: bad number", n + 1));
        rows.push(Row {
            scenario: f[0].to_string(),
            seed: f[1].parse().map_err(|_| format!("manifest line {}: bad seed", n + 1))?,
            scenario_sha256: f[2].to_string(),
            input_sha256: f[3].to_string(),
            truth_sha256: f[4].to_string(),
            expected_sha256: f[5].to_string(),
            input_records: num(f[6])?,
            expected_records: num(f[7])?,
        });
    }
    Ok(rows)
}

/// Runs one scenario and returns its manifest row with the three generated texts.
pub fn build(scn: &Scenario) -> Result<(Row, String, String, String), String> {
    let run = run_scenario(scn)?;
    let row = Row {
        scenario: scn.name.clone(),
        seed: scn.seed,
        scenario_sha256: scn.sha256.clone(),
        input_sha256: scenario::sha256_hex(run.input.as_bytes()),
        truth_sha256: scenario::sha256_hex(run.truth.as_bytes()),
        expected_sha256: scenario::sha256_hex(run.output.as_bytes()),
        input_records: run.input.lines().count(),
        expected_records: run.output.lines().count(),
    };
    Ok((row, run.input, run.truth, run.output))
}

fn scenario_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    Ok(files)
}

/// Rewrites every scenario's files under `corpus_dir` and the manifest.
pub fn update(scenarios_dir: &Path, corpus_dir: &Path) -> Result<Vec<Row>, String> {
    fs::create_dir_all(corpus_dir).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for path in scenario_files(scenarios_dir)? {
        let scn = scenario::load(&path)?;
        let (row, input, truth, output) = build(&scn)?;
        let dir = corpus_dir.join(&scn.name);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("input.jsonl"), input).map_err(|e| e.to_string())?;
        fs::write(dir.join("truth.jsonl"), truth).map_err(|e| e.to_string())?;
        fs::write(dir.join("expected.jsonl"), output).map_err(|e| e.to_string())?;
        rows.push(row);
    }
    fs::write(corpus_dir.join("manifest.tsv"), render_manifest(&rows)).map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Regenerates every scenario and compares each hash with the manifest. Returns the rows
/// checked, or an error naming the first mismatch.
pub fn verify(scenarios_dir: &Path, corpus_dir: &Path) -> Result<Vec<Row>, String> {
    let text = fs::read_to_string(corpus_dir.join("manifest.tsv"))
        .map_err(|e| format!("manifest: {e}"))?;
    let manifest = parse_manifest(&text)?;
    let mut checked = Vec::new();
    for want in &manifest {
        let path = scenarios_dir.join(format!("{}.toml", want.scenario));
        let scn = scenario::load(&path)?;
        if scn.sha256 != want.scenario_sha256 {
            return Err(format!("{}: scenario file changed", want.scenario));
        }
        let (got, _, _, _) = build(&scn)?;
        if got != *want {
            return Err(format!(
                "{}: generated output differs from manifest\n  want {:?}\n  got  {:?}",
                want.scenario, want, got
            ));
        }
        checked.push(got);
    }
    Ok(checked)
}
