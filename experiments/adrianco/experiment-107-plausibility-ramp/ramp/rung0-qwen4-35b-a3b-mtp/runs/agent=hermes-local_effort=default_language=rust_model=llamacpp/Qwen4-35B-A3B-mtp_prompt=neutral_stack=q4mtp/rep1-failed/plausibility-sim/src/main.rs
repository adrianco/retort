//! `sim` — run Plausibility simulator scenarios from the command line.
//!
//! ```text
//! sim run <scenario.toml> [--emit <dir>]
//! sim all [<dir>] [--emit <dir>]        # default dir: <workspace>/scenarios
//! ```
//!
//! `--emit <dir>` writes the ADR 12 artefacts for each scenario:
//! `input.jsonl` (hot-path stream), `ground_truth.jsonl`, `verdicted.jsonl`
//! (the hot path's records) and `score.json`.

use plausibility_sim::output::{
    ground_truth_jsonl, input_stream_jsonl, score_report_json, score_report_text,
    verdicted_stream_jsonl,
};
use plausibility_sim::{evaluate, parse_scenario};
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        eprintln!("usage: sim run <scenario.toml> [--emit <dir>]");
        eprintln!("       sim all [<dir>] [--emit <dir>]");
        std::process::exit(2);
    }

    // parse --emit <dir>
    let mut emit_dir: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--emit" {
            if i + 1 < args.len() {
                emit_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
                continue;
            } else {
                eprintln!("--emit requires a directory");
                std::process::exit(2);
            }
        } else {
            positional.push(args[i].clone());
            i += 1;
        }
    }

    let cmd = positional[0].as_str();
    let scenarios_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("scenarios");

    let ok = match cmd {
        "run" => {
            if positional.len() < 2 {
                eprintln!("run requires a scenario file");
                std::process::exit(2);
            }
            let path = PathBuf::from(&positional[1]);
            run_file(&path, emit_dir.as_deref())
        }
        "all" => {
            let dir = positional
                .get(1)
                .map(|p| PathBuf::from(p))
                .unwrap_or(scenarios_dir);
            run_dir(&dir, emit_dir.as_deref())
        }
        other => {
            eprintln!("unknown command `{other}`");
            std::process::exit(2);
        }
    };
    if !ok {
        std::process::exit(1);
    }
}

fn run_file(path: &Path, emit_dir: Option<&Path>) -> bool {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {}: {e}", path.display());
            return false;
        }
    };
    let scenario = match parse_scenario(&text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot parse {}: {e}", path.display());
            return false;
        }
    };
    let (out, rep) = evaluate(&scenario);
    print!("{}", score_report_text(&rep));
    if let Some(dir) = emit_dir {
        emit(&scenario, &out, &rep, dir);
    }
    true
}

fn run_dir(dir: &Path, emit_dir: Option<&Path>) -> bool {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("cannot read dir {}: {e}", dir.display());
            return false;
        }
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
        .collect();
    files.sort();
    let mut ok = true;
    for f in files {
        if !run_file(&f, emit_dir) {
            ok = false;
        }
    }
    ok
}

fn emit(
    scenario: &plausibility_sim::Scenario,
    out: &plausibility_sim::SimOutput,
    rep: &plausibility_sim::ScoreReport,
    dir: &Path,
) {
    let stem = scenario.name.replace(' ', "-");
    let target = dir.join(&stem);
    if let Err(e) = std::fs::create_dir_all(&target) {
        eprintln!("cannot create {}: {e}", target.display());
        return;
    }
    let files = [
        ("input.jsonl", input_stream_jsonl(out)),
        ("ground_truth.jsonl", ground_truth_jsonl(out)),
        ("verdicted.jsonl", verdicted_stream_jsonl(scenario, out)),
        ("score.json", score_report_json(rep)),
    ];
    for (name, content) in files {
        if let Err(e) = std::fs::write(target.join(name), content) {
            eprintln!("cannot write {}: {e}", target.join(name).display());
        }
    }
    eprintln!("wrote artefacts to {}", target.display());
}
