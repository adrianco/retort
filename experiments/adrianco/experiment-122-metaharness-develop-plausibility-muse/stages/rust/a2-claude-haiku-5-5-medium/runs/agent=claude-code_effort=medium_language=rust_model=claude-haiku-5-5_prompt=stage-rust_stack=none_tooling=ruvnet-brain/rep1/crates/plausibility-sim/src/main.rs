//! Command-line front end for the simulator. See README.md for the commands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plausibility_sim::generate::GroundTruth;
use plausibility_sim::{corpus, pipeline, scenario, score};
use plausibility_stream::parse_record;

const USAGE: &str = "usage:
  plausibility-sim run <scenario.toml> [--out DIR]
      generate the stream and truth, run the reference core, score; --out writes
      input.jsonl, truth.jsonl, output.jsonl and score.txt
  plausibility-sim scenarios [--dir scenarios]
      run every scenario in DIR and check each outcome against its expectation
  plausibility-sim score <truth.jsonl> <output.jsonl> [--name NAME]
      score an existing run
  plausibility-sim corpus update [--scenarios DIR] [--dir corpus]
      regenerate the golden corpus and its manifest
  plausibility-sim corpus verify [--scenarios DIR] [--dir corpus]
      regenerate and check every corpus row against the manifest";

/// Returns the value after `flag` in `args`, if present.
fn opt(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn positional(args: &[String]) -> Vec<&String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if a.starts_with("--") {
            skip = true;
        } else {
            out.push(a);
        }
    }
    out
}

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::from(2)
}

fn run(args: &[String]) -> ExitCode {
    let Some(path) = positional(args).first().map(PathBuf::from) else {
        return fail("run needs a scenario file");
    };
    let scn = match scenario::load(&path) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let run = match pipeline::run_scenario(&scn) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let text = score::render(&run.report);
    print!("{text}");
    if let Some(dir) = opt(args, "--out") {
        let dir = PathBuf::from(dir);
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(&dir)?;
            fs::write(dir.join("input.jsonl"), &run.input)?;
            fs::write(dir.join("truth.jsonl"), &run.truth)?;
            fs::write(dir.join("output.jsonl"), &run.output)?;
            fs::write(dir.join("score.txt"), &text)
        };
        if let Err(e) = write() {
            return fail(e);
        }
        println!("wrote {}", dir.display());
    }
    if run.report.all_pass() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn scenarios(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(opt(args, "--dir").unwrap_or_else(|| "scenarios".into()));
    let mut paths: Vec<PathBuf> = match fs::read_dir(&dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(e) => return fail(format!("{}: {e}", dir.display())),
    };
    paths.retain(|p| p.extension().is_some_and(|x| x == "toml"));
    paths.sort();
    let mut all_ok = true;
    for p in paths {
        let scn = match scenario::load(&p) {
            Ok(s) => s,
            Err(e) => return fail(e),
        };
        let run = match pipeline::run_scenario(&scn) {
            Ok(r) => r,
            Err(e) => return fail(e),
        };
        print!("{}", score::render(&run.report));
        all_ok &= run.report.all_pass();
    }
    if all_ok {
        println!("all scenario expectations met");
        ExitCode::SUCCESS
    } else {
        println!("some scenario expectations were NOT met");
        ExitCode::from(1)
    }
}

fn read_jsonl<T>(path: &Path, parse: impl Fn(&str) -> Result<T, String>) -> Result<Vec<T>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse)
        .collect()
}

fn score_cmd(args: &[String]) -> ExitCode {
    let pos = positional(args);
    if pos.len() != 2 {
        return fail("score needs <truth.jsonl> <output.jsonl>");
    }
    let truth = match read_jsonl(Path::new(pos[0]), |l| {
        serde_json::from_str::<GroundTruth>(l).map_err(|e| e.to_string())
    }) {
        Ok(t) => t,
        Err(e) => return fail(e),
    };
    let recs = match read_jsonl(Path::new(pos[1]), parse_record) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let name = opt(args, "--name").unwrap_or_else(|| truth.first().map_or("run".into(), |t| t.scenario.clone()));
    let report = score::score(&name, &truth, &recs);
    print!("{}", score::render(&report));
    ExitCode::SUCCESS
}

fn corpus_cmd(args: &[String]) -> ExitCode {
    let scen_dir = PathBuf::from(opt(args, "--scenarios").unwrap_or_else(|| "scenarios".into()));
    let corpus_dir = PathBuf::from(opt(args, "--dir").unwrap_or_else(|| "corpus".into()));
    match positional(args).first().map(|s| s.as_str()) {
        Some("update") => match corpus::update(&scen_dir, &corpus_dir) {
            Ok(rows) => {
                for r in &rows {
                    println!(
                        "{:<22} seed {}  input {:>6} records  expected {:>6} records  {}",
                        r.scenario, r.seed, r.input_records, r.expected_records, &r.expected_sha256[..16]
                    );
                }
                println!("wrote {} rows to {}", rows.len(), corpus_dir.join("manifest.tsv").display());
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        Some("verify") => match corpus::verify(&scen_dir, &corpus_dir) {
            Ok(rows) => {
                println!("corpus verified: {} rows match the manifest", rows.len());
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        _ => fail("corpus needs `update` or `verify`"),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("run") => run(&args[1..]),
        Some("scenarios") => scenarios(&args[1..]),
        Some("score") => score_cmd(&args[1..]),
        Some("corpus") => corpus_cmd(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
