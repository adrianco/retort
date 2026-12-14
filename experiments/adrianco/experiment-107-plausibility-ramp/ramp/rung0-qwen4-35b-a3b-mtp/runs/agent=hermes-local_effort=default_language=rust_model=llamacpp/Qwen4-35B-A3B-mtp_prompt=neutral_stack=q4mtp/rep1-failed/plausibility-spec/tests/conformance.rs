//! Golden-corpus conformance tests (ADR 4, SPEC.md §9).
//!
//! These prove:
//! - generation determinism: the same scenario + seed produces byte-identical
//!   `input.jsonl` / `expected.jsonl` / `table.json` and manifest on repeated
//!   generations (the "two generations differ" check of §9.4);
//! - the reference driver (strict §9.1 reader + §8 contract + §9.2 rendering)
//!   reproduces `expected.jsonl` byte-for-byte from the corpus files alone —
//!   the exact path any other implementation (the Go port) follows;
//! - `table.json` round-trips through the strict reader;
//! - `verify` passes on a fresh corpus and fails on tampering.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use plausibility_spec::corpus;
use plausibility_spec::{driver, table};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A unique temporary directory, removed when the guard is dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "plausibility-spec-{name}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scenarios_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("scenarios")
}

fn root_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn generation_is_deterministic() {
    let a = TempDir::new("det-a");
    let b = TempDir::new("det-b");
    let scenarios = scenarios_dir();

    let manifest_a = corpus::generate_all(&root_dir(), &scenarios, a.path()).unwrap();
    let manifest_b = corpus::generate_all(&root_dir(), &scenarios, b.path()).unwrap();

    assert!(
        !manifest_a.rows.is_empty(),
        "scenarios/ must hold scenarios"
    );
    assert_eq!(manifest_a, manifest_b, "manifests must be identical");

    for row in &manifest_a.rows {
        let stem = Path::new(&row.scenario)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        for file in [
            "input.jsonl",
            "expected.jsonl",
            "table.json",
            "ground_truth.jsonl",
            "score.json",
        ] {
            let pa = a.path().join("generated").join(&stem).join(file);
            let pb = b.path().join("generated").join(&stem).join(file);
            let ta = fs::read_to_string(&pa)
                .unwrap_or_else(|_| panic!("missing artefact {}", pa.display()));
            let tb = fs::read_to_string(&pb)
                .unwrap_or_else(|_| panic!("missing artefact {}", pb.display()));
            assert_eq!(ta, tb, "{}/{} differs between generations", stem, file);
        }
    }
}

#[test]
fn driver_reproduces_expected_for_every_scenario() {
    let tmp = TempDir::new("driver");
    let scenarios = scenarios_dir();
    let manifest = corpus::generate_all(&root_dir(), &scenarios, tmp.path()).unwrap();

    for row in &manifest.rows {
        let stem = Path::new(&row.scenario)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let dir = tmp.path().join("generated").join(&stem);
        let input = fs::read_to_string(dir.join("input.jsonl")).unwrap();
        let expected = fs::read_to_string(dir.join("expected.jsonl")).unwrap();
        let table_text = fs::read_to_string(dir.join("table.json")).unwrap();

        // The closed-corpus encodings must round-trip losslessly...
        let table_json = plausibility_util::json::parse(&table_text).unwrap();
        let tbl = table::table_from_json(&table_json)
            .unwrap_or_else(|e| panic!("{}: table.json: {e}", row.scenario));
        assert_eq!(
            table::table_to_json(&tbl).to_string_canonical(),
            table_text,
            "{}: table.json must round-trip",
            row.scenario
        );

        // ...and the driver must reproduce expected.jsonl byte-for-byte.
        let events =
            driver::parse_input(&input).unwrap_or_else(|e| panic!("{}: {e}", row.scenario));
        let records = driver::run_driver(&tbl, &events);
        let rendered = driver::driver_jsonl(&records);
        assert_eq!(
            rendered, expected,
            "{}: driver output differs from expected.jsonl",
            row.scenario
        );
        assert_eq!(
            rendered.lines().count() as u64,
            row.records,
            "{}: record count disagrees with the manifest",
            row.scenario
        );
    }
}

#[test]
fn verify_passes_on_fresh_corpus_and_detects_tampering() {
    let tmp = TempDir::new("verify");
    // A miniature workspace: two scenarios copied under <tmp>/scenarios.
    let tmp_scenarios = tmp.path().join("scenarios");
    fs::create_dir_all(&tmp_scenarios).unwrap();
    let scenarios = scenarios_dir();
    for name in ["clean-run.toml", "single-missing.toml"] {
        fs::copy(scenarios.join(name), tmp_scenarios.join(name)).unwrap();
    }
    let tmp_corpus = tmp.path().join("corpus");

    let manifest = corpus::generate_all(tmp.path(), &tmp_scenarios, &tmp_corpus).unwrap();
    assert_eq!(manifest.rows.len(), 2);

    // Fresh corpus verifies clean.
    let report = corpus::verify(tmp.path(), &tmp_scenarios, &tmp_corpus).unwrap();
    assert!(
        report.ok(),
        "verify must pass on a fresh corpus: {:?}",
        report.mismatches
    );
    assert_eq!(report.rows_checked, 2);
    assert_eq!(report.driver_checked, 2);

    // Tamper with the manifest: flip the first hex digit of the first
    // scenario_sha256 value (keeping the JSON valid).
    let manifest_path = tmp_corpus.join("manifest.json");
    let text = fs::read_to_string(&manifest_path).unwrap();
    let tampered = {
        let anchor = "\"scenario_sha256\":\"";
        let pos = text.find(anchor).unwrap() + anchor.len();
        let mut chars: Vec<char> = text.chars().collect();
        let first = chars[pos];
        chars[pos] = if first == 'a' { 'b' } else { 'a' };
        chars.into_iter().collect::<String>()
    };
    assert_ne!(tampered, text);
    fs::write(&manifest_path, &tampered).unwrap();
    let report = corpus::verify(tmp.path(), &tmp_scenarios, &tmp_corpus).unwrap();
    assert!(
        !report.ok(),
        "verify must fail when a manifest hash is tampered with"
    );
    assert!(report
        .mismatches
        .iter()
        .any(|m| m.contains("scenario file changed")));

    // Restore, then change a scenario file (a comment: same stream, new bytes).
    fs::write(&manifest_path, &text).unwrap();
    let scen_path = tmp_scenarios.join("clean-run.toml");
    let mut scen_text = fs::read_to_string(&scen_path).unwrap();
    scen_text.push_str("\n# touched\n");
    fs::write(&scen_path, &scen_text).unwrap();
    let report = corpus::verify(tmp.path(), &tmp_scenarios, &tmp_corpus).unwrap();
    assert!(
        !report.ok(),
        "verify must fail when a scenario file changed"
    );
    assert!(report
        .mismatches
        .iter()
        .any(|m| m.contains("scenario file changed")));
}
