//! The checked-in golden corpus (ADR 4) must be reproduced byte-for-byte by the simulator
//! and the Rust core. A change to the spec, simulator or scenarios must regenerate it.
use plausibility_sim::*;
use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../corpus")
}

#[test]
fn checked_in_corpus_is_reproduced_exactly() {
    let tmp = std::env::temp_dir().join(format!("plausibility-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    for scn in scenarios() {
        write_corpus(&scn, &tmp.join(scn.name)).unwrap();
        for file in ["input.jsonl", "expected.jsonl", "ground_truth.jsonl"] {
            let fresh = std::fs::read(tmp.join(scn.name).join(file)).unwrap();
            let checked_in = std::fs::read(corpus_dir().join(scn.name).join(file))
                .unwrap_or_else(|e| panic!("missing {}/{}: {e}", scn.name, file));
            assert!(fresh == checked_in, "{}/{} differs from the checked-in corpus", scn.name, file);
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
