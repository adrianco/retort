//! The golden corpus check (ADR 4): every scenario regenerates to the hashes recorded in
//! `corpus/manifest.tsv`, and the reference core reproduces the recorded expected output.
//! The check runs from a clean checkout: the large files are regenerated in memory.

use std::path::PathBuf;

use plausibility_sim::corpus;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn golden_corpus_matches_its_manifest() {
    let rows = corpus::verify(&root().join("scenarios"), &root().join("corpus"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(rows.len(), 11);
}
