//! Golden-corpus manifest (ADR 4): one row per scenario with SHA-256 of the scenario,
//! the generated input and the expected output.

use crate::{gen, jsonl, scenario};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub fn sha256(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub seed: u64,
    pub scenario_sha: String,
    pub input_sha: String,
    pub expected_sha: String,
    pub records: usize,
}

impl Row {
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.name, self.seed, self.scenario_sha, self.input_sha, self.expected_sha, self.records
        )
    }
}

pub const HEADER: &str = "# scenario\tseed\tscenario_sha256\tinput_sha256\texpected_sha256\trecords (expected produced by the Rust reference until the Lean model exists)";

/// Generate (twice, to prove determinism) one scenario; optionally write files to `out/<name>/`.
pub fn build(path: &Path, out: Option<&Path>) -> Result<Row, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sc = scenario::parse(&text)?;
    let g1 = gen::generate(&sc);
    let g2 = gen::generate(&sc);
    let (in1, in2) = (jsonl::input_text(&g1), jsonl::input_text(&g2));
    if in1 != in2 {
        return Err(format!("{}: generation is not deterministic", sc.name));
    }
    let expected = jsonl::run_stream(&in1)?;
    if let Some(dir) = out {
        let d = dir.join(&sc.name);
        fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        fs::write(d.join("input.jsonl"), &in1).map_err(|e| e.to_string())?;
        fs::write(d.join("expected.jsonl"), &expected).map_err(|e| e.to_string())?;
        fs::write(d.join("ground_truth.jsonl"), jsonl::truth_text(&g1)).map_err(|e| e.to_string())?;
    }
    Ok(Row {
        name: sc.name,
        seed: sc.seed,
        scenario_sha: sha256(text.as_bytes()),
        input_sha: sha256(in1.as_bytes()),
        expected_sha: sha256(expected.as_bytes()),
        records: expected.lines().count(),
    })
}

pub fn scenario_files(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
        .collect();
    v.sort();
    Ok(v)
}

pub fn manifest_rows(scen_dir: &Path, out: Option<&Path>) -> Result<Vec<Row>, String> {
    scenario_files(scen_dir)?.iter().map(|p| build(p, out)).collect()
}

pub fn manifest_text(rows: &[Row]) -> String {
    let mut s = String::from(HEADER);
    s.push('\n');
    for r in rows {
        s.push_str(&r.to_line());
        s.push('\n');
    }
    s
}

/// Compare regenerated rows against the manifest; returns the differences.
pub fn verify(scen_dir: &Path, manifest: &Path, out: Option<&Path>) -> Result<Vec<String>, String> {
    let rows = manifest_rows(scen_dir, out)?;
    let want = fs::read_to_string(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let got = manifest_text(&rows);
    let mut diffs = Vec::new();
    let (wl, gl): (Vec<_>, Vec<_>) = (want.lines().collect(), got.lines().collect());
    for l in &gl {
        if !wl.contains(l) {
            diffs.push(format!("changed or new: {l}"));
        }
    }
    for l in &wl {
        if !gl.contains(l) {
            diffs.push(format!("missing or stale: {l}"));
        }
    }
    Ok(diffs)
}
