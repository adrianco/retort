//! The checked-in golden corpus is reproduced exactly by the Rust hot path,
//! and regenerating each scenario gives a byte-identical input stream.
use plausibility_io::*;
use plausibility_sim::{simulate, Scenario};
use std::path::Path;

#[test]
fn golden_corpus_matches_rust_and_regeneration() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("corpus/MANIFEST.tsv")).unwrap();
    let mut n = 0;
    for row in manifest.lines().filter(|l| !l.starts_with('#')) {
        let cols: Vec<&str> = row.split('\t').collect();
        let name = cols[0];
        let dir = root.join("corpus").join(name);
        let input = std::fs::read_to_string(dir.join("input.jsonl")).unwrap();
        let expected = std::fs::read_to_string(dir.join("expected.jsonl")).unwrap();
        assert_eq!(sha256_hex(input.as_bytes()), cols[3], "{name}: input hash");
        assert_eq!(sha256_hex(expected.as_bytes()), cols[4], "{name}: expected hash");
        let actual = run_stream(&parse_inputs(&input).unwrap());
        compare(&parse_outputs(&expected).unwrap(), &actual).unwrap_or_else(|e| panic!("{name}: {e}"));
        let sc = Scenario::parse(&std::fs::read_to_string(root.join("scenarios").join(format!("{name}.toml"))).unwrap()).unwrap();
        let regen: String = simulate(&sc).inputs.iter().map(|i| write_input(i) + "\n").collect();
        assert!(regen == input, "{name}: regeneration differs");
        n += 1;
    }
    assert!(n >= 11);
}

#[test]
fn hot_path_has_no_dependencies() {
    let toml = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../plausibility-core/Cargo.toml")).unwrap();
    let deps = toml.split("[dependencies]").nth(1).unwrap().split('[').next().unwrap();
    assert!(deps.trim().is_empty(), "plausibility-core must not have dependencies: {deps}");
}
