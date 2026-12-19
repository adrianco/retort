//! The golden corpus (ADR 4): one row per scenario in `corpus/manifest.tsv`, holding the SHA-256
//! of the scenario file, the generated input, the ground truth and the expected output.
//! Files under `corpus/<scenario>/` are regenerated, not committed (ADR 4); the manifest is.
//!
//! Until the Lean model exists (ADR 9), `expected.jsonl` is produced by the Rust reference.

use crate::codec::{decode_input, encode_input, encode_truth};
use crate::generate::{generate, Input};
use crate::runner::{run, same_records, to_jsonl};
use crate::scenario::Scenario;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Artifacts {
    pub scenario_sha: String,
    pub input: String,
    pub truth: String,
    pub telemetry: String,
    pub expected: String,
    pub records: usize,
    pub seed: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub seed: u64,
    pub scenario_sha: String,
    pub input_sha: String,
    pub truth_sha: String,
    pub telemetry_sha: String,
    pub expected_sha: String,
    pub records: usize,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn scenario_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    Ok(files)
}

/// Builds every artifact of one scenario in memory.
pub fn build(path: &Path) -> Result<Artifacts, String> {
    let (sc, bytes) = Scenario::load(path)?;
    let gen = generate(&sc);
    let input: String = gen.inputs.iter().map(|i| encode_input(i) + "\n").collect();
    let truth: String = gen.truth.iter().map(|t| encode_truth(t) + "\n").collect();
    let telemetry: String = gen.telemetry.iter().map(|l| l.clone() + "\n").collect();
    let result = run(&gen.inputs)?;
    if !result.rejected_tables.is_empty() {
        return Err(format!(
            "{}: tables rejected: {:?}",
            sc.name, result.rejected_tables
        ));
    }
    let expected = to_jsonl(&result.records);
    Ok(Artifacts {
        scenario_sha: sha256_hex(&bytes),
        input,
        truth,
        telemetry,
        expected,
        records: result.records.len(),
        seed: sc.seed,
        name: sc.name.clone(),
    })
}

impl Artifacts {
    pub fn row(&self) -> Row {
        Row {
            name: self.name.clone(),
            seed: self.seed,
            scenario_sha: self.scenario_sha.clone(),
            input_sha: sha256_hex(self.input.as_bytes()),
            truth_sha: sha256_hex(self.truth.as_bytes()),
            telemetry_sha: sha256_hex(self.telemetry.as_bytes()),
            expected_sha: sha256_hex(self.expected.as_bytes()),
            records: self.records,
        }
    }
}

pub fn manifest_text(rows: &[Row]) -> String {
    let mut s = String::from(
        "# scenario\tseed\tscenario_sha256\tinput_sha256\ttruth_sha256\ttelemetry_sha256\texpected_sha256\trecords\n",
    );
    for r in rows {
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            r.name,
            r.seed,
            r.scenario_sha,
            r.input_sha,
            r.truth_sha,
            r.telemetry_sha,
            r.expected_sha,
            r.records
        ));
    }
    s
}

pub fn read_manifest(path: &Path) -> Result<Vec<Row>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 {
            return Err(format!("manifest row has {} fields: {line}", f.len()));
        }
        rows.push(Row {
            name: f[0].into(),
            seed: f[1].parse().map_err(|_| "seed")?,
            scenario_sha: f[2].into(),
            input_sha: f[3].into(),
            truth_sha: f[4].into(),
            telemetry_sha: f[5].into(),
            expected_sha: f[6].into(),
            records: f[7].parse().map_err(|_| "records")?,
        });
    }
    Ok(rows)
}

/// Regenerates every scenario, writes `corpus/<name>/` and the manifest.
pub fn update(scenarios: &Path, corpus: &Path) -> Result<Vec<Row>, String> {
    fs::create_dir_all(corpus).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for path in scenario_files(scenarios)? {
        let a = build(&path)?;
        let dir = corpus.join(&a.name);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("input.jsonl"), &a.input).map_err(|e| e.to_string())?;
        fs::write(dir.join("truth.jsonl"), &a.truth).map_err(|e| e.to_string())?;
        fs::write(dir.join("telemetry.jsonl"), &a.telemetry).map_err(|e| e.to_string())?;
        fs::write(dir.join("expected.jsonl"), &a.expected).map_err(|e| e.to_string())?;
        rows.push(a.row());
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    fs::write(corpus.join("manifest.tsv"), manifest_text(&rows)).map_err(|e| e.to_string())?;
    Ok(rows)
}

/// Verifies the corpus (ADR 4): regeneration is identical, every hash matches the manifest, the
/// input decodes to what was generated, and the reference reproduces `expected`.
pub fn verify(scenarios: &Path, corpus: &Path) -> Result<Vec<String>, String> {
    let manifest = read_manifest(&corpus.join("manifest.tsv"))?;
    let mut notes = Vec::new();
    let mut seen = Vec::new();
    for path in scenario_files(scenarios)? {
        let a = build(&path)?;
        let b = build(&path)?;
        if a.input != b.input
            || a.truth != b.truth
            || a.telemetry != b.telemetry
            || a.expected != b.expected
        {
            return Err(format!("{}: two generations differ", a.name));
        }
        let row = a.row();
        let want = manifest
            .iter()
            .find(|r| r.name == a.name)
            .ok_or_else(|| format!("{}: no manifest row; run `corpus update`", a.name))?;
        if *want != row {
            return Err(format!(
                "{}: hashes differ from the manifest (scenario, input, truth or expected changed). Explain the change in the commit and run `corpus update`.",
                a.name
            ));
        }

        // The committed input decodes and the reference reproduces the expected records.
        let inputs: Vec<Input> = a
            .input
            .lines()
            .map(decode_input)
            .collect::<Result<_, _>>()?;
        let result = run(&inputs)?;
        let expected: Vec<_> = a
            .expected
            .lines()
            .map(crate::codec::decode_record)
            .collect::<Result<_, _>>()?;
        let produced: Vec<_> = result
            .records
            .iter()
            .map(|r| crate::codec::decode_record(&crate::codec::encode_record(r)))
            .collect::<Result<_, _>>()?;
        same_records(&expected, &produced).map_err(|e| format!("{}: {e}", a.name))?;
        notes.push(format!("{}: {} records, hashes match", a.name, a.records));
        seen.push(a.name.clone());
    }
    for r in &manifest {
        if !seen.contains(&r.name) {
            return Err(format!("manifest row {} has no scenario file", r.name));
        }
    }
    Ok(notes)
}
