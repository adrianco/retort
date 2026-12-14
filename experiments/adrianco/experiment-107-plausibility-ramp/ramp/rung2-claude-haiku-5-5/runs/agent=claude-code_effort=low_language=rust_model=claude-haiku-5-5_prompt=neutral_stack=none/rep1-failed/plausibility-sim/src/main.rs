//! `plausibility-sim`: run scenarios, write golden corpus files, ground truth
//! and scores, and maintain the corpus manifest (ADR 4).
//!
//!   plausibility-sim --scenario scenarios/missing.toml --out corpus/missing
//!   plausibility-sim --all scenarios --out corpus
//!   plausibility-sim --all scenarios --manifest corpus/manifest.tsv --write-manifest
//!   plausibility-sim --all scenarios --manifest corpus/manifest.tsv --check

use plausibility_core::Config;
use plausibility_sim::{corpus, run_scenario, scenario::Scenario, score};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "usage: plausibility-sim (--scenario FILE | --all DIR) [--out DIR] [--manifest FILE (--write-manifest | --check)]"
    );
    ExitCode::from(2)
}

fn write_outputs(out_dir: &Path, run: &plausibility_sim::Run, cfg: &Config) -> std::io::Result<()> {
    fs::create_dir_all(out_dir)?;
    fs::write(
        out_dir.join("input.jsonl"),
        corpus::input_jsonl(cfg, &run.stream),
    )?;
    fs::write(
        out_dir.join("expected.jsonl"),
        corpus::expected_jsonl(&run.records),
    )?;
    let mut truth = String::new();
    for t in &run.stream.truth {
        truth.push_str(
            &json!({
                "hazard": t.hazard.name(),
                "signal": t.signal,
                "zone": t.zone,
                "series": t.series,
                "start_ns": t.start_ns,
                "end_ns": t.end_ns,
            })
            .to_string(),
        );
        truth.push('\n');
    }
    fs::write(out_dir.join("ground_truth.jsonl"), truth)?;
    fs::write(
        out_dir.join("score.json"),
        serde_json::to_string_pretty(&run.score).unwrap() + "\n",
    )?;
    Ok(())
}

fn scenario_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    Ok(files)
}

/// Run one scenario file. Returns the manifest row.
fn run_one(file: &Path, out: Option<&Path>) -> Result<String, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let sc = Scenario::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let cfg = Config::default();
    let run = run_scenario(&sc, &cfg);
    if let Some(out) = out {
        let dir = out.join(&sc.name);
        write_outputs(&dir, &run, &cfg).map_err(|e| format!("{}: {e}", dir.display()))?;
        print!("{}", score::table(&run.score));
        println!("written to {}\n", dir.display());
    }
    Ok(corpus::manifest_row(&text, sc.seed, &sc.name, &cfg, &run))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut scenario: Option<PathBuf> = None;
    let mut all: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut manifest: Option<PathBuf> = None;
    let mut write_manifest = false;
    let mut check = false;
    let mut i = 0;
    while i < args.len() {
        let next = |i: &mut usize| -> Option<PathBuf> {
            *i += 1;
            args.get(*i).map(PathBuf::from)
        };
        match args[i].as_str() {
            "--scenario" => scenario = next(&mut i),
            "--all" => all = next(&mut i),
            "--out" => out = next(&mut i),
            "--manifest" => manifest = next(&mut i),
            "--write-manifest" => write_manifest = true,
            "--check" => check = true,
            _ => return usage(),
        }
        i += 1;
    }
    let files = match (scenario, all) {
        (Some(f), None) => vec![f],
        (None, Some(dir)) => match scenario_files(&dir) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                return ExitCode::FAILURE;
            }
        },
        _ => return usage(),
    };
    if out.is_none() && manifest.is_none() {
        return usage();
    }

    let mut rows = Vec::new();
    for file in &files {
        match run_one(file, out.as_deref()) {
            Ok(row) => rows.push(row),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(path) = manifest {
        let mut text = format!("{}\n", corpus::MANIFEST_HEADER);
        for r in &rows {
            text.push_str(r);
            text.push('\n');
        }
        if write_manifest {
            if let Err(e) = fs::write(&path, &text) {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
            println!("manifest written: {} ({} rows)", path.display(), rows.len());
        } else if check {
            let existing = fs::read_to_string(&path).unwrap_or_default();
            if existing != text {
                eprintln!(
                    "manifest mismatch: {} differs from regenerated output",
                    path.display()
                );
                return ExitCode::FAILURE;
            }
            println!("manifest ok: {} ({} rows)", path.display(), rows.len());
        }
    }
    ExitCode::SUCCESS
}
