use plausibility_sim::corpus;
use plausibility_sim::scenario::Scenario;
use plausibility_sim::score;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  plausibility-sim list [--scenarios DIR]
  plausibility-sim gen <name|file.toml> [--seed N] [--duration-s N] [--scenarios DIR] [--out DIR]
  plausibility-sim gen-all [--seed N] [--duration-s N] [--scenarios DIR] [--out DIR]
  plausibility-sim score <input.jsonl> <expected.jsonl> <truth.jsonl>
  plausibility-sim verify [--out DIR] [--scenarios DIR]";

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].as_str())
}
fn opt_u64(args: &[String], name: &str) -> Result<Option<u64>, String> {
    match opt(args, name) {
        None => Ok(None),
        Some(v) => v.parse().map(Some).map_err(|_| format!("{name} needs an integer")),
    }
}
fn read_lines(p: &str) -> Result<Vec<String>, String> {
    Ok(fs::read_to_string(p)
        .map_err(|e| format!("{p}: {e}"))?
        .lines()
        .map(str::to_string)
        .collect())
}

fn run(args: &[String]) -> Result<(), String> {
    let scenarios = PathBuf::from(opt(args, "--scenarios").unwrap_or("scenarios"));
    let out = PathBuf::from(opt(args, "--out").unwrap_or("corpus"));
    match args.first().map(String::as_str) {
        Some("list") => {
            for (path, sc) in Scenario::load_dir(&scenarios)? {
                println!("{:<14} {:>3} injection(s)  {}", sc.name, sc.injections.len(), path.display());
            }
        }
        Some("gen") => {
            let arg = args.get(1).ok_or(USAGE)?;
            let path = corpus::scenario_path(arg, &scenarios);
            let mut sc = Scenario::load_file(&path)?;
            if let Some(s) = opt_u64(args, "--seed")? {
                sc.seed = s;
            }
            if let Some(d) = opt_u64(args, "--duration-s")? {
                sc.duration_s = d;
            }
            sc.validate()?;
            let dir = if opt(args, "--out").is_some() {
                out.clone()
            } else {
                out.join(&sc.name)
            };
            let s = corpus::gen_to(&sc, &dir)?;
            println!("{}", serde_json::to_string_pretty(&s).unwrap());
        }
        Some("gen-all") => {
            let rows = corpus::gen_all(
                &scenarios,
                &out,
                opt_u64(args, "--seed")?,
                opt_u64(args, "--duration-s")?,
            )?;
            println!("generated {} scenarios under {}", rows.len(), out.display());
        }
        Some("score") => {
            let input = read_lines(args.get(1).ok_or(USAGE)?)?;
            let expected = read_lines(args.get(2).ok_or(USAGE)?)?;
            let truth = read_lines(args.get(3).ok_or(USAGE)?)?;
            if score::run_filter(&input)? != expected {
                return Err("recomputed expected != provided expected file".into());
            }
            println!("{}", serde_json::to_string_pretty(&score::score(&input, &expected, &truth)?).unwrap());
        }
        Some("verify") => {
            corpus::verify(Path::new(&out), &scenarios)?;
            println!("verify ok");
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
