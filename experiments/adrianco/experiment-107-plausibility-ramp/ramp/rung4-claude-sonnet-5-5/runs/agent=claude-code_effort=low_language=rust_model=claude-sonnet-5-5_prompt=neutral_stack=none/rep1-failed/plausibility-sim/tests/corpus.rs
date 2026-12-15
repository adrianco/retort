//! Runs the Rust core against corpus/<name>/{input,expected}.jsonl (ADR 4).
use plausibility_sim::{io, json};
use std::fs;

fn same(a: &json::Json, b: &json::Json) -> bool {
    use json::Json::*;
    match (a, b) {
        (Obj(x), Obj(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && same(v, v2))),
        (Str(x), Str(y)) if x == y => true,
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits(),
            _ => a == b,
        },
    }
}

#[test]
fn golden_corpus() {
    let dir = std::env::var("PL_CORPUS").unwrap_or_else(|_| format!("{}/../corpus", env!("CARGO_MANIFEST_DIR")));
    let mut n = 0;
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let (inp, exp) = (p.join("input.jsonl"), p.join("expected.jsonl"));
            if !inp.exists() || !exp.exists() {
                continue;
            }
            let got = io::run_stream(&fs::read_to_string(&inp).unwrap()).unwrap();
            let want: Vec<String> = fs::read_to_string(&exp).unwrap().lines().map(String::from).collect();
            assert_eq!(got.len(), want.len(), "{}", p.display());
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                assert!(same(&json::parse(g).unwrap(), &json::parse(w).unwrap()), "{} record {}", p.display(), i + 1);
            }
            n += 1;
        }
    }
    eprintln!("corpus scenarios checked: {}", n);
}
