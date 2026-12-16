//! Command-line front end for the simulator, scorer and golden corpus.

use plausibility_sim::corpus;
use plausibility_sim::jsonio::injection_from_json;
use plausibility_sim::jsonio::parse_out_record;
use plausibility_sim::model::{generate, Injection};
use plausibility_sim::replay::replay;
use plausibility_sim::scenario::ScenarioFile;
use plausibility_sim::score::{render, score};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
plausibility-sim: deterministic simulator, scorer and golden corpus

USAGE:
  plausibility-sim run <scenario.toml> [--out DIR]
      Generate the input stream and ground truth, replay them through the
      Rust reference, print the scorecard. With --out, write input.jsonl,
      ground_truth.jsonl and expected.jsonl to DIR.
  plausibility-sim run-all [--scenarios DIR]
      Run every scenario and print one scorecard each (default DIR: scenarios).
  plausibility-sim generate <scenario.toml> --input FILE --truth FILE
  plausibility-sim replay --input FILE --output FILE
  plausibility-sim score --truth FILE --verdicts FILE
  plausibility-sim corpus build [--scenarios DIR] [--dir DIR]
  plausibility-sim corpus verify [--scenarios DIR] [--dir DIR]
      Defaults: scenarios, corpus.
";

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        out.push(a.clone());
    }
    out
}

fn need(args: &[String], name: &str) -> Result<String, String> {
    flag_value(args, name).ok_or_else(|| format!("missing {name}"))
}

fn read_scenario(path: &Path) -> Result<ScenarioFile, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    ScenarioFile::from_toml(&text)
}

fn truth_bytes(injections: &[Injection]) -> Vec<u8> {
    let mut out = Vec::new();
    for inj in injections {
        out.extend_from_slice(
            plausibility_sim::jsonio::injection_to_json(inj)
                .to_string()
                .as_bytes(),
        );
        out.push(b'\n');
    }
    out
}

fn score_bytes(truth: &[u8], verdicts: &[u8]) -> Result<plausibility_sim::Scorecard, String> {
    let truth_text = std::str::from_utf8(truth).map_err(|e| e.to_string())?;
    let injections = truth_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(injection_from_json)
        .collect::<Result<Vec<_>, _>>()?;
    let verdict_text = std::str::from_utf8(verdicts).map_err(|e| e.to_string())?;
    let records = verdict_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse_out_record)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(score(&injections, &records))
}

fn run(args: &[String]) -> Result<(), String> {
    let path = PathBuf::from(
        positional(args)
            .first()
            .ok_or("run needs a scenario file")?,
    );
    let s = read_scenario(&path)?;
    let (input, injections) = generate(&s)?;
    let mut expected = Vec::new();
    replay(&input, &mut expected)?;
    let truth = truth_bytes(&injections);
    if let Some(dir) = flag_value(args, "--out") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("input.jsonl"), &input).map_err(|e| e.to_string())?;
        fs::write(dir.join("ground_truth.jsonl"), &truth).map_err(|e| e.to_string())?;
        fs::write(dir.join("expected.jsonl"), &expected).map_err(|e| e.to_string())?;
        println!("wrote {}", dir.display());
    }
    let sc = score_bytes(&truth, &expected)?;
    print!("{}", render(&s.name, &sc));
    Ok(())
}

fn run_all(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(flag_value(args, "--scenarios").unwrap_or_else(|| "scenarios".into()));
    let mut failures = 0;
    for path in corpus::scenario_files(&dir)? {
        let s = read_scenario(&path)?;
        let (input, injections) = generate(&s)?;
        let mut expected = Vec::new();
        replay(&input, &mut expected)?;
        let sc = score_bytes(&truth_bytes(&injections), &expected)?;
        print!("{}", render(&s.name, &sc));
        println!();
        for row in sc
            .rows
            .iter()
            .filter(|r| !r.hazard.is_cold() && r.injections > 0)
        {
            if row.rate().unwrap_or(0.0) < 0.95 {
                failures += 1;
            }
        }
        if sc.false_positive_rate().unwrap_or(0.0) > 0.001 {
            failures += 1;
        }
    }
    if failures > 0 {
        return Err(format!(
            "{failures} hot-path target(s) missed (95% detection, 0.1% false positives)"
        ));
    }
    Ok(())
}

fn corpus_cmd(args: &[String]) -> Result<(), String> {
    let scenarios =
        PathBuf::from(flag_value(args, "--scenarios").unwrap_or_else(|| "scenarios".into()));
    let dir = PathBuf::from(flag_value(args, "--dir").unwrap_or_else(|| "corpus".into()));
    match positional(args).first().map(String::as_str) {
        Some("build") => {
            let rows = corpus::build(&scenarios, &dir)?;
            println!("built {} scenarios into {}", rows.len(), dir.display());
            Ok(())
        }
        Some("verify") => {
            let problems = corpus::verify(&scenarios, &dir)?;
            if problems.is_empty() {
                println!("corpus verifies: every scenario regenerates identically and matches the manifest");
                Ok(())
            } else {
                for p in &problems {
                    eprintln!("{p}");
                }
                Err(format!("{} problem(s)", problems.len()))
            }
        }
        _ => Err("corpus needs 'build' or 'verify'".into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => run(&args[1..]),
        Some("run-all") => run_all(&args[1..]),
        Some("generate") => (|| {
            let rest = &args[1..];
            let s = read_scenario(&PathBuf::from(
                positional(rest)
                    .first()
                    .ok_or("generate needs a scenario file")?,
            ))?;
            let (input, injections) = generate(&s)?;
            fs::write(need(rest, "--input")?, &input).map_err(|e| e.to_string())?;
            fs::write(need(rest, "--truth")?, truth_bytes(&injections))
                .map_err(|e| e.to_string())?;
            Ok(())
        })(),
        Some("replay") => (|| {
            let input = fs::read(need(&args[1..], "--input")?).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            let stats = replay(&input, &mut out)?;
            fs::write(need(&args[1..], "--output")?, &out).map_err(|e| e.to_string())?;
            println!("{} samples, {} records", stats.samples, stats.records);
            Ok(())
        })(),
        Some("score") => (|| {
            let truth = fs::read(need(&args[1..], "--truth")?).map_err(|e| e.to_string())?;
            let verdicts = fs::read(need(&args[1..], "--verdicts")?).map_err(|e| e.to_string())?;
            let sc = score_bytes(&truth, &verdicts)?;
            print!("{}", render("scored", &sc));
            Ok(())
        })(),
        Some("corpus") => corpus_cmd(&args[1..]),
        Some("-h") | Some("--help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other:?}\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
