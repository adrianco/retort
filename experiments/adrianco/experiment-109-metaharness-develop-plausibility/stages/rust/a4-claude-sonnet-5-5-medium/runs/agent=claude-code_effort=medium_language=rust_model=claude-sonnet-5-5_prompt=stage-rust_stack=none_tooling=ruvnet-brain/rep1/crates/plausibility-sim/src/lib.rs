//! `plausibility-sim`: deterministic simulator, ground truth, scorer and golden-corpus tooling (ADR 12, ADR 4).

pub mod corpus;
pub mod model;
pub mod rng;
pub mod scenario;
pub mod score;
pub mod sha256;

use plausibility_core::wire::{format_record, replay};
use plausibility_core::{Params, Record};
use std::path::{Path, PathBuf};

/// Resolve a scenario argument: a path to a .toml file, or a name in `dir`.
pub fn scenario_path(arg: &str, dir: &Path) -> PathBuf {
    if arg.ends_with(".toml") || arg.contains('/') {
        PathBuf::from(arg)
    } else {
        dir.join(format!("{arg}.toml"))
    }
}

pub fn load_scenario(arg: &str, dir: &Path) -> Result<scenario::Scenario, String> {
    let p = scenario_path(arg, dir);
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    scenario::parse_scenario(&text)
}

/// Run the Rust reference core over a generated input stream.
pub fn run_core(input: &str) -> Result<Vec<Record>, String> {
    replay(input, Params { max_series: 100_000, sketch_pool: 256 })
}

pub fn records_jsonl(recs: &[Record]) -> String {
    let mut s = String::new();
    for r in recs {
        s.push_str(&format_record(r));
        s.push('\n');
    }
    s
}
