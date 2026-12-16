//! Golden corpus as a manifest (ADR 4): one row per scenario and seed with the
//! SHA-256 of the scenario file, the generated `input.jsonl` and the expected
//! output, plus the record count. Inputs and outputs are regenerated on demand.
//!
//! `expected.jsonl` currently comes from the Rust reference core; once the Lean
//! model exists it becomes the source (`update` will take its output instead)
//! and the Rust core is checked against it like every other implementation.

use crate::model::generate;
use crate::scenario::parse_scenario;
use crate::sha256::sha256_hex;
use crate::{records_jsonl, run_core};
use std::path::Path;

pub const SEEDS: [u64; 2] = [1, 2];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub scenario: String,
    pub seed: u64,
    pub scenario_sha: String,
    pub input_sha: String,
    pub expected_sha: String,
    pub records: usize,
}

impl Row {
    fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.scenario, self.seed, self.scenario_sha, self.input_sha, self.expected_sha, self.records
        )
    }
    fn from_line(l: &str) -> Result<Row, String> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 6 {
            return Err(format!("bad manifest row: {l}"));
        }
        Ok(Row {
            scenario: f[0].into(),
            seed: f[1].parse().map_err(|_| "bad seed")?,
            scenario_sha: f[2].into(),
            input_sha: f[3].into(),
            expected_sha: f[4].into(),
            records: f[5].parse().map_err(|_| "bad records")?,
        })
    }
}

pub struct Built {
    pub row: Row,
    pub input: String,
    pub truth: String,
    pub expected: String,
}

/// Generate one corpus entry; fails if two generations differ (determinism check).
pub fn build(scenarios_dir: &Path, name: &str, seed: u64) -> Result<Built, String> {
    let path = scenarios_dir.join(format!("{name}.toml"));
    let text = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sc = parse_scenario(&String::from_utf8_lossy(&text))?;
    let a = generate(&sc, Some(seed));
    let b = generate(&sc, Some(seed));
    if a.input != b.input || a.truth_jsonl != b.truth_jsonl {
        return Err(format!("{name} seed {seed}: generation is not deterministic"));
    }
    let recs = run_core(&a.input)?;
    let expected = records_jsonl(&recs);
    Ok(Built {
        row: Row {
            scenario: name.into(),
            seed,
            scenario_sha: sha256_hex(&text),
            input_sha: sha256_hex(a.input.as_bytes()),
            expected_sha: sha256_hex(expected.as_bytes()),
            records: recs.len(),
        },
        input: a.input,
        truth: a.truth_jsonl,
        expected,
    })
}

pub fn scenario_names(dir: &Path) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".toml").map(|s| s.to_string())))
        .collect();
    v.sort();
    Ok(v)
}

pub fn read_manifest(path: &Path) -> Result<Vec<Row>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(Row::from_line).collect()
}

/// Rewrite the manifest from the current scenarios.
pub fn update(dir: &Path, manifest: &Path) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for n in scenario_names(dir)? {
        for s in SEEDS {
            rows.push(build(dir, &n, s)?.row);
        }
    }
    let mut text = String::from("#scenario\tseed\tscenario_sha256\tinput_sha256\texpected_sha256\trecords\n");
    for r in &rows {
        text.push_str(&r.to_line());
        text.push('\n');
    }
    std::fs::write(manifest, text).map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Regenerate every row and compare against the manifest. Returns a list of problems.
pub fn verify(dir: &Path, manifest: &Path) -> Result<Vec<String>, String> {
    let rows = read_manifest(manifest)?;
    let mut problems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for want in &rows {
        seen.insert((want.scenario.clone(), want.seed));
        match build(dir, &want.scenario, want.seed) {
            Err(e) => problems.push(e),
            Ok(got) => {
                if got.row != *want {
                    problems.push(format!("{} seed {}: manifest row changed\n  want {:?}\n  got  {:?}", want.scenario, want.seed, want, got.row));
                }
            }
        }
    }
    for n in scenario_names(dir)? {
        for s in SEEDS {
            if !seen.contains(&(n.clone(), s)) {
                problems.push(format!("{n} seed {s}: not in manifest"));
            }
        }
    }
    Ok(problems)
}

/// Write `<out>/<scenario>/<seed>/{input,expected}.jsonl` plus `truth.jsonl` for other implementations.
pub fn export(dir: &Path, manifest: &Path, out: &Path) -> Result<usize, String> {
    let rows = read_manifest(manifest)?;
    for r in &rows {
        let b = build(dir, &r.scenario, r.seed)?;
        let d = out.join(&r.scenario).join(r.seed.to_string());
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        for (f, c) in [("input.jsonl", &b.input), ("expected.jsonl", &b.expected), ("truth.jsonl", &b.truth)] {
            std::fs::write(d.join(f), c).map_err(|e| e.to_string())?;
        }
    }
    Ok(rows.len())
}
