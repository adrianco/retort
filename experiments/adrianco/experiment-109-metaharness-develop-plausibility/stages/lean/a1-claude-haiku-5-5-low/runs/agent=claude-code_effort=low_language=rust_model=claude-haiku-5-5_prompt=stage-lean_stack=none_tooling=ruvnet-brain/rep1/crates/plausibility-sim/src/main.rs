use plausibility_sim::corpus;
use plausibility_sim::jsonl::{compare_records, parse_input, parse_records, records_text, run_stream};
use plausibility_sim::scenario::Scenario;
use plausibility_sim::score::score;
use plausibility_sim::sim::{input_text, simulate, truth_text, Truth};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "plausibility-sim — deterministic simulator, reference runner and scorer

USAGE:
  plausibility-sim run --scenario <file.toml> [--out <dir>]   simulate, filter, score
  plausibility-sim all [--out <dir>]                          run every scenarios/*.toml
  plausibility-sim generate --scenario <file.toml> --out <dir> input.jsonl + ground_truth.jsonl
  plausibility-sim filter <input.jsonl> [--out <file>]        reference hot path over a stream
  plausibility-sim filter-many <in_dir> <out_dir>             batch: every <in_dir>/*.jsonl to <out_dir>/
  plausibility-sim score --truth <gt.jsonl> --output <out.jsonl>
  plausibility-sim compare <expected.jsonl> <actual.jsonl>    field-by-field conformance
  plausibility-sim corpus update [--write]                    rewrite corpus/manifest.tsv
  plausibility-sim corpus verify                              regenerate and check the corpus
Options:
  --root <dir>   repository root (default: current directory)";

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn read(p: &str) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))
}

fn write(p: &Path, s: &str) -> Result<(), String> {
    std::fs::write(p, s).map_err(|e| format!("{}: {e}", p.display()))
}

fn run_one(path: &Path, out: Option<&Path>) -> Result<plausibility_sim::score::Score, String> {
    let sc = Scenario::parse(&read(&path.to_string_lossy())?)?;
    let sim = simulate(&sc);
    let records = run_stream(&sim.input)?;
    let s = score(&sim.truth, &records);
    if let Some(dir) = out {
        let d = dir.join(&sc.name);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        write(&d.join("input.jsonl"), &input_text(&sim.input))?;
        write(&d.join("ground_truth.jsonl"), &truth_text(&sim.truth))?;
        write(&d.join("output.jsonl"), &records_text(&records))?;
        write(&d.join("score.json"), &s.to_json())?;
    }
    println!("== {} ({})", sc.name, sc.description);
    print!("{}", s.report());
    Ok(s)
}

fn real_main() -> Result<bool, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(opt(&args, "--root").unwrap_or_else(|| ".".into()));
    let out = opt(&args, "--out").map(PathBuf::from);
    match args.first().map(String::as_str) {
        Some("run") => {
            let p = opt(&args, "--scenario").ok_or("--scenario required")?;
            run_one(Path::new(&p), out.as_deref())?;
            Ok(true)
        }
        Some("all") => {
            let mut ok = true;
            for p in corpus::scenario_files(&root)? {
                let s = run_one(&p, out.as_deref())?;
                ok &= s.injections.iter().filter(|i| i.hot).all(|i| i.detected);
            }
            Ok(ok)
        }
        Some("generate") => {
            let p = opt(&args, "--scenario").ok_or("--scenario required")?;
            let d = out.ok_or("--out required")?;
            let sim = simulate(&Scenario::parse(&read(&p)?)?);
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            write(&d.join("input.jsonl"), &input_text(&sim.input))?;
            write(&d.join("ground_truth.jsonl"), &truth_text(&sim.truth))?;
            Ok(true)
        }
        Some("filter") => {
            let p = args.get(1).ok_or("input file required")?;
            let recs = run_stream(&parse_input(&read(p)?)?)?;
            let text = records_text(&recs);
            match out {
                Some(o) => write(&o, &text)?,
                None => print!("{text}"),
            }
            Ok(true)
        }
        Some("filter-many") => {
            // Batch harness for differential testing (ADR 4): one process, many streams.
            let ind = PathBuf::from(args.get(1).ok_or("input directory required")?);
            let outd = PathBuf::from(args.get(2).ok_or("output directory required")?);
            std::fs::create_dir_all(&outd).map_err(|e| e.to_string())?;
            let mut files: Vec<PathBuf> = std::fs::read_dir(&ind)
                .map_err(|e| format!("{}: {e}", ind.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().map(|x| x == "jsonl").unwrap_or(false))
                .collect();
            files.sort();
            for p in &files {
                let recs = run_stream(&parse_input(&read(&p.to_string_lossy())?)?)
                    .map_err(|e| format!("{}: {e}", p.display()))?;
                write(&outd.join(p.file_name().unwrap()), &records_text(&recs))?;
            }
            println!("filtered {} streams", files.len());
            Ok(true)
        }
        Some("score") => {
            let gt = read(&opt(&args, "--truth").ok_or("--truth required")?)?;
            let truth: Vec<Truth> =
                gt.lines().filter(|l| !l.trim().is_empty()).map(Truth::parse).collect::<Result<_, _>>()?;
            let recs = parse_records(&read(&opt(&args, "--output").ok_or("--output required")?)?)?;
            let s = score(&truth, &recs);
            print!("{}", s.report());
            println!("{}", s.to_json());
            Ok(true)
        }
        Some("compare") => {
            let e = parse_records(&read(args.get(1).ok_or("expected file required")?)?)?;
            let a = parse_records(&read(args.get(2).ok_or("actual file required")?)?)?;
            match compare_records(&e, &a) {
                Ok(()) => {
                    println!("identical: {} records", e.len());
                    Ok(true)
                }
                Err(msg) => {
                    eprintln!("{msg}");
                    Ok(false)
                }
            }
        }
        Some("corpus") => match args.get(1).map(String::as_str) {
            Some("update") => {
                let rows = corpus::update(&root, args.iter().any(|a| a == "--write"))?;
                for r in rows {
                    println!("{}", r.line());
                }
                Ok(true)
            }
            Some("verify") => {
                let problems = corpus::verify(&root)?;
                for p in &problems {
                    eprintln!("{p}");
                }
                if problems.is_empty() {
                    println!("corpus verified: {} scenarios", corpus::read_manifest(&root)?.len());
                }
                Ok(problems.is_empty())
            }
            _ => Err(USAGE.into()),
        },
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    match real_main() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
