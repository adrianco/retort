//! Entry point: `brazilian-soccer-mcp [--data-dir <path>]`.
//!
//! Loads the datasets once at startup, then serves MCP requests on stdin/stdout.
//! The data directory defaults to `data/kaggle` (or `$BRAZIL_SOCCER_DATA_DIR`).
//! Diagnostics go to stderr so stdout carries only protocol messages.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use brazilian_soccer_mcp::data::Dataset;
use brazilian_soccer_mcp::mcp::{serve, Server};

const DEFAULT_DATA_DIR: &str = "data/kaggle";

fn main() -> ExitCode {
    let data_dir = match parse_data_dir(std::env::args().skip(1)) {
        Ok(dir) => dir,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };

    let dataset = match Dataset::load_dir(&data_dir) {
        Ok(ds) => ds,
        Err(e) => {
            eprintln!("failed to load data from {}: {e}", data_dir.display());
            return ExitCode::FAILURE;
        }
    };
    for report in &dataset.reports {
        eprintln!(
            "loaded {}: {} rows, {} kept, {} skipped, {} duplicates",
            report.file, report.rows, report.loaded, report.skipped, report.duplicates
        );
    }

    let server = Server::new(dataset);
    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(e) = serve(&server, stdin.lock(), stdout.lock()) {
        eprintln!("I/O error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn parse_data_dir(mut args: impl Iterator<Item = String>) -> Result<PathBuf, String> {
    let mut dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                let value = args.next().ok_or("--data-dir requires a path")?;
                dir = Some(PathBuf::from(value));
            }
            "-h" | "--help" => {
                return Err("usage: brazilian-soccer-mcp [--data-dir <path>]".to_string());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(dir
        .or_else(|| std::env::var_os("BRAZIL_SOCCER_DATA_DIR").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR)))
}
