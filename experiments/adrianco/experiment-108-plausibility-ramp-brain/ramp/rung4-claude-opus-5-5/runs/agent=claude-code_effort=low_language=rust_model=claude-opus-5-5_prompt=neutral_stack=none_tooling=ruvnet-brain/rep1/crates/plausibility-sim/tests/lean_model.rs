//! Differential test against the Lean model's executable (ADR 4, ADR 9):
//! the confidence of every 12-bit flag word and the rung target table must
//! match. Skipped (with a message) when `lean` is not installed.
use plausibility_core::{confidence, rung_target};
use std::process::Command;

#[test]
fn rust_matches_lean_model_tables() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/lean/Plausibility.lean");
    let out = match Command::new("lean").args(["--run", file]).output() {
        Ok(o) if o.status.success() => String::from_utf8(o.stdout).unwrap(),
        Ok(o) => panic!("lean failed: {}", String::from_utf8_lossy(&o.stderr)),
        Err(_) => {
            eprintln!("lean not installed; skipping Lean differential test");
            return;
        }
    };
    let mut n = 0;
    for line in out.lines() {
        let w: Vec<&str> = line.split(' ').collect();
        match w[0] {
            "confidence" => assert_eq!(confidence(w[1].parse().unwrap()) as u64, w[2].parse::<u64>().unwrap(), "{line}"),
            "rung" => assert_eq!(rung_target(w[1].parse().unwrap(), w[2].parse().unwrap()) as u64, w[3].parse::<u64>().unwrap(), "{line}"),
            _ => panic!("{line}"),
        }
        n += 1;
    }
    assert_eq!(n, 4096 + 4 * 140);
}
