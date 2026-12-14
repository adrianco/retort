//! `plausibility-spec` CLI: golden-corpus gen / verify / update (SPEC.md §9.4).
//!
//! ```text
//! plausibility-spec corpus gen    [--root DIR] [--scenarios DIR] [--corpus DIR]
//! plausibility-spec corpus verify [--root DIR] [--scenarios DIR] [--corpus DIR]
//! plausibility-spec corpus update [--root DIR] [--scenarios DIR] [--corpus DIR]
//! ```
//!
//! Defaults: `--root .`, scenarios `<root>/scenarios`, corpus `<root>/corpus`.
//! `gen` and `update` both regenerate every scenario's artefacts and rewrite
//! `corpus/manifest.json`; `verify` regenerates, compares hashes against the
//! checked-in manifest and runs the reference driver over each row.

use std::path::PathBuf;

use plausibility_spec::corpus;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        std::process::exit(2);
    }
    if args[0] != "corpus" {
        eprintln!("expected `corpus <gen|verify|update>`");
        usage();
        std::process::exit(2);
    }
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let mut root = PathBuf::from(".");
    let mut scenarios: Option<PathBuf> = None;
    let mut corpus_dir: Option<PathBuf> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                root = PathBuf::from(arg(&args, &mut i));
            }
            "--scenarios" => scenarios = Some(PathBuf::from(arg(&args, &mut i))),
            "--corpus" => corpus_dir = Some(PathBuf::from(arg(&args, &mut i))),
            other => {
                eprintln!("unknown argument `{other}`");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let scenarios = scenarios.unwrap_or_else(|| root.join("scenarios"));
    let corpus_dir = corpus_dir.unwrap_or_else(|| root.join("corpus"));

    match cmd {
        "gen" | "update" => {
            let manifest = match corpus::generate_all(&root, &scenarios, &corpus_dir) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("corpus {cmd} failed: {e}");
                    std::process::exit(1);
                }
            };
            println!(
                "corpus {cmd}: {} scenario rows written to {}",
                manifest.rows.len(),
                corpus_dir.join("manifest.json").display()
            );
        }
        "verify" => match corpus::verify(&root, &scenarios, &corpus_dir) {
            Ok(report) => {
                for m in &report.mismatches {
                    eprintln!("MISMATCH {m}");
                }
                if report.ok() {
                    println!(
                        "corpus verified: {} rows, {} driver-conformance checks passed",
                        report.rows_checked, report.driver_checked
                    );
                } else {
                    println!(
                        "corpus verification FAILED: {} mismatch(es) over {} rows",
                        report.mismatches.len(),
                        report.rows_checked
                    );
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("corpus verify failed: {e}");
                std::process::exit(1);
            }
        },
        other => {
            eprintln!("unknown command `{other}`");
            usage();
            std::process::exit(2);
        }
    }
}

fn arg(args: &[String], i: &mut usize) -> String {
    *i += 1;
    args.get(*i).cloned().unwrap_or_else(|| {
        eprintln!("missing value for argument");
        std::process::exit(2);
    })
}

fn usage() {
    eprintln!("usage: plausibility-spec corpus <gen|verify|update> [--root DIR] [--scenarios DIR] [--corpus DIR]");
}
