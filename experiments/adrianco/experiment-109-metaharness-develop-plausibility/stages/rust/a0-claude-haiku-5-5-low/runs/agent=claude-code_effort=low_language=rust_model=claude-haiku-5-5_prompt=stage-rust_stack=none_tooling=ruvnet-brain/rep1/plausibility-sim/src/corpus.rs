//! The golden corpus (ADR 4). Recorded files are too large for git, so the
//! checked-in part is a manifest: one row per scenario with the SHA-256 of the
//! scenario, the generated input, the ground truth and the expected output.
//! `verify` regenerates everything, checks that two generations are identical,
//! and compares every hash with the manifest.

use crate::jsonio::injection_to_json;
use crate::model::{generate, Injection};
use crate::replay::replay;
use crate::scenario::ScenarioFile;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Who produced `expected.jsonl`. The Lean model (ADR 9) becomes the producer
/// once it exists; until then the Rust reference does.
pub const EXPECTED_PRODUCER: &str = "rust-reference";

pub struct Produced {
    pub input: Vec<u8>,
    pub truth: Vec<u8>,
    pub expected: Vec<u8>,
    pub injections: Vec<Injection>,
    pub records: u64,
}

pub fn produce(s: &ScenarioFile) -> Result<Produced, String> {
    let (input, injections) = generate(s)?;
    let mut truth = Vec::new();
    for inj in &injections {
        truth.extend_from_slice(injection_to_json(inj).to_string().as_bytes());
        truth.push(b'\n');
    }
    let mut expected = Vec::new();
    let stats = replay(&input, &mut expected)?;
    Ok(Produced {
        input,
        truth,
        expected,
        injections,
        records: stats.records,
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestRow {
    pub scenario: String,
    pub seed: u64,
    pub scenario_sha256: String,
    pub input_sha256: String,
    pub ground_truth_sha256: String,
    pub expected_sha256: String,
    pub records: u64,
    pub producer: String,
}

const HEADER: &str = "scenario\tseed\tscenario_sha256\tinput_sha256\tground_truth_sha256\texpected_sha256\trecords\tproducer";

pub fn manifest_text(rows: &[ManifestRow]) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for r in rows {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.scenario,
            r.seed,
            r.scenario_sha256,
            r.input_sha256,
            r.ground_truth_sha256,
            r.expected_sha256,
            r.records,
            r.producer
        ));
    }
    out
}

pub fn parse_manifest(text: &str) -> Result<Vec<ManifestRow>, String> {
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err("manifest header does not match".into());
    }
    let mut rows = Vec::new();
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err(format!("manifest line {}: expected 8 columns", n + 2));
        }
        rows.push(ManifestRow {
            scenario: f[0].into(),
            seed: f[1]
                .parse()
                .map_err(|_| format!("manifest line {}: bad seed", n + 2))?,
            scenario_sha256: f[2].into(),
            input_sha256: f[3].into(),
            ground_truth_sha256: f[4].into(),
            expected_sha256: f[5].into(),
            records: f[6]
                .parse()
                .map_err(|_| format!("manifest line {}: bad record count", n + 2))?,
            producer: f[7].into(),
        });
    }
    Ok(rows)
}

/// Scenario files in `dir`, sorted by name.
pub fn scenario_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    Ok(files)
}

fn load(path: &Path) -> Result<(ScenarioFile, Vec<u8>), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((
        ScenarioFile::from_toml(text).map_err(|e| format!("{}: {e}", path.display()))?,
        bytes,
    ))
}

/// Regenerate every scenario into `corpus_dir` and rewrite the manifest.
pub fn build(scenarios_dir: &Path, corpus_dir: &Path) -> Result<Vec<ManifestRow>, String> {
    let mut rows = Vec::new();
    for path in scenario_files(scenarios_dir)? {
        let (s, scenario_bytes) = load(&path)?;
        let p = produce(&s)?;
        let dir = corpus_dir.join(&s.name);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("input.jsonl"), &p.input).map_err(|e| e.to_string())?;
        fs::write(dir.join("ground_truth.jsonl"), &p.truth).map_err(|e| e.to_string())?;
        fs::write(dir.join("expected.jsonl"), &p.expected).map_err(|e| e.to_string())?;
        rows.push(row_for(&s, &scenario_bytes, &p));
    }
    fs::create_dir_all(corpus_dir).map_err(|e| e.to_string())?;
    fs::write(corpus_dir.join("manifest.tsv"), manifest_text(&rows)).map_err(|e| e.to_string())?;
    Ok(rows)
}

fn row_for(s: &ScenarioFile, scenario_bytes: &[u8], p: &Produced) -> ManifestRow {
    ManifestRow {
        scenario: s.name.clone(),
        seed: s.seed,
        scenario_sha256: sha256_hex(scenario_bytes),
        input_sha256: sha256_hex(&p.input),
        ground_truth_sha256: sha256_hex(&p.truth),
        expected_sha256: sha256_hex(&p.expected),
        records: p.records,
        producer: EXPECTED_PRODUCER.into(),
    }
}

/// Check the corpus. Returns the list of problems; empty means the corpus verifies.
pub fn verify(scenarios_dir: &Path, corpus_dir: &Path) -> Result<Vec<String>, String> {
    let manifest_path = corpus_dir.join("manifest.tsv");
    let manifest = parse_manifest(
        &fs::read_to_string(&manifest_path)
            .map_err(|e| format!("{}: {e}", manifest_path.display()))?,
    )?;
    let mut problems = Vec::new();
    let mut seen = Vec::new();
    for path in scenario_files(scenarios_dir)? {
        let (s, scenario_bytes) = load(&path)?;
        seen.push(s.name.clone());
        let a = produce(&s)?;
        let b = produce(&s)?;
        if a.input != b.input || a.truth != b.truth || a.expected != b.expected {
            problems.push(format!(
                "{}: two generations differ (not deterministic)",
                s.name
            ));
        }
        let fresh = row_for(&s, &scenario_bytes, &a);
        match manifest.iter().find(|r| r.scenario == s.name) {
            None => problems.push(format!("{}: no manifest row", s.name)),
            Some(row) if *row != fresh => {
                problems.push(format!(
                    "{}: manifest row does not match regenerated output",
                    s.name
                ));
                if row.scenario_sha256 != fresh.scenario_sha256 {
                    problems
                        .push("  scenario file changed: explain it in the same commit".to_string());
                }
                if row.input_sha256 != fresh.input_sha256 {
                    problems.push("  input hash changed".to_string());
                }
                if row.expected_sha256 != fresh.expected_sha256 {
                    problems.push("  expected hash changed".to_string());
                }
            }
            Some(_) => {}
        }
        // Local copies are optional (they are git-ignored); check them when present.
        let local = corpus_dir.join(&s.name).join("expected.jsonl");
        if let Ok(on_disk) = fs::read(&local) {
            if sha256_hex(&on_disk) != fresh.expected_sha256 {
                problems.push(format!(
                    "{}: local expected.jsonl differs from the manifest",
                    s.name
                ));
            }
        }
    }
    for row in &manifest {
        if !seen.contains(&row.scenario) {
            problems.push(format!(
                "{}: manifest row has no scenario file",
                row.scenario
            ));
        }
    }
    Ok(problems)
}
