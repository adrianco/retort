//! Golden corpus manifest: regenerate, hash, verify (ADR 4, SPEC.md section 9).

use crate::jsonl::{compare_records, parse_records, records_text, run_stream};
use crate::scenario::Scenario;
use crate::sha256::sha256_hex;
use crate::sim::{input_text, simulate, truth_text};
use std::path::{Path, PathBuf};

pub const MANIFEST_HEADER: &str =
    "scenario\tseed\tscenario_sha256\tinput_sha256\texpected_sha256\tinput_records\texpected_records\tproducer";
/// Who produced `expected.jsonl`: the Lean model (ADR 4, `spec/lean`). The Rust generator
/// writes the same bytes; `tests/lean_model.rs` runs the Lean executable and checks that,
/// and `spec/lean/scripts/generate-corpus.sh` reproduces every hash with it.
pub const PRODUCER: &str = "lean-model";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub scenario: String,
    pub seed: u64,
    pub scenario_sha256: String,
    pub input_sha256: String,
    pub expected_sha256: String,
    pub input_records: usize,
    pub expected_records: usize,
    pub producer: String,
}

impl Row {
    pub fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.scenario,
            self.seed,
            self.scenario_sha256,
            self.input_sha256,
            self.expected_sha256,
            self.input_records,
            self.expected_records,
            self.producer
        )
    }
    pub fn parse(l: &str) -> Result<Row, String> {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() != 8 {
            return Err(format!("bad manifest row: {l}"));
        }
        Ok(Row {
            scenario: f[0].into(),
            seed: f[1].parse().map_err(|_| "seed")?,
            scenario_sha256: f[2].into(),
            input_sha256: f[3].into(),
            expected_sha256: f[4].into(),
            input_records: f[5].parse().map_err(|_| "input_records")?,
            expected_records: f[6].parse().map_err(|_| "expected_records")?,
            producer: f[7].into(),
        })
    }
}

pub struct Generated {
    pub row: Row,
    pub input: String,
    pub expected: String,
    pub truth: String,
}

pub fn scenario_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("scenarios");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
        .collect();
    v.sort();
    Ok(v)
}

/// Generate one scenario: simulator input, ground truth and reference output.
pub fn generate(path: &Path) -> Result<Generated, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sc = Scenario::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let out = simulate(&sc);
    let records = run_stream(&out.input)?;
    let input = input_text(&out.input);
    let expected = records_text(&records);
    Ok(Generated {
        row: Row {
            scenario: sc.name.clone(),
            seed: sc.seed,
            scenario_sha256: sha256_hex(text.as_bytes()),
            input_sha256: sha256_hex(input.as_bytes()),
            expected_sha256: sha256_hex(expected.as_bytes()),
            input_records: out.input.len(),
            expected_records: records.len(),
            producer: PRODUCER.into(),
        },
        input,
        expected,
        truth: truth_text(&out.truth),
    })
}

/// Rewrite `corpus/manifest.tsv`; with `write_files`, also write the recorded runs
/// to `corpus/<scenario>/` (git-ignored).
pub fn update(root: &Path, write_files: bool) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for p in scenario_files(root)? {
        let g = generate(&p)?;
        if write_files {
            let d = root.join("corpus").join(&g.row.scenario);
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            std::fs::write(d.join("input.jsonl"), &g.input).map_err(|e| e.to_string())?;
            std::fs::write(d.join("expected.jsonl"), &g.expected).map_err(|e| e.to_string())?;
            std::fs::write(d.join("ground_truth.jsonl"), &g.truth).map_err(|e| e.to_string())?;
        }
        rows.push(g.row);
    }
    let mut s = String::from(MANIFEST_HEADER);
    s.push('\n');
    for r in &rows {
        s.push_str(&r.line());
        s.push('\n');
    }
    std::fs::create_dir_all(root.join("corpus")).map_err(|e| e.to_string())?;
    std::fs::write(root.join("corpus/manifest.tsv"), s).map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn read_manifest(root: &Path) -> Result<Vec<Row>, String> {
    let p = root.join("corpus/manifest.tsv");
    let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    t.lines().skip(1).filter(|l| !l.trim().is_empty()).map(Row::parse).collect()
}

/// Regenerate every manifest row twice, check determinism and hashes, then run the
/// reference hot path and compare its records field by field with the expected output.
/// Returns one line per problem; empty means the corpus verifies.
pub fn verify(root: &Path) -> Result<Vec<String>, String> {
    let rows = read_manifest(root)?;
    let files = scenario_files(root)?;
    let mut problems = Vec::new();
    for row in &rows {
        let path = files.iter().find(|p| {
            std::fs::read_to_string(p).ok().and_then(|t| Scenario::parse(&t).ok()).map(|s| s.name == row.scenario).unwrap_or(false)
        });
        let Some(path) = path else {
            problems.push(format!("{}: scenario file not found", row.scenario));
            continue;
        };
        let a = generate(path)?;
        let b = generate(path)?;
        if a.input != b.input || a.expected != b.expected || a.truth != b.truth {
            problems.push(format!("{}: two generations differ (non-deterministic)", row.scenario));
        }
        if a.row != *row {
            problems.push(format!("{}: manifest row changed\n  manifest {}\n  now      {}", row.scenario, row.line(), a.row.line()));
        }
        // conformance: parse expected and compare against a fresh run, field by field
        let expected = parse_records(&a.expected)?;
        let input = crate::jsonl::parse_input(&a.input)?;
        let actual = run_stream(&input)?;
        if let Err(e) = compare_records(&expected, &actual) {
            problems.push(format!("{}: {e}", row.scenario));
        }
    }
    if rows.len() != files.len() {
        problems.push(format!("manifest has {} rows but scenarios/ has {} files", rows.len(), files.len()));
    }
    Ok(problems)
}
