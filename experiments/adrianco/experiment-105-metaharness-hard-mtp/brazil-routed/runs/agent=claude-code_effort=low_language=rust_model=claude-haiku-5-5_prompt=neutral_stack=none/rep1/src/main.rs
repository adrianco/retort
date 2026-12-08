//! Entry point: loads the datasets, then serves MCP requests over stdin/stdout.
//!
//! Usage: `brazilian-soccer-mcp [DATA_DIR]`
//! DATA_DIR defaults to `$SOCCER_DATA_DIR` or `data/kaggle`.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use brazilian_soccer_mcp::{handle_line, Dataset};

fn main() -> ExitCode {
    let dir = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("SOCCER_DATA_DIR").ok())
        .unwrap_or_else(|| "data/kaggle".to_string());

    let started = std::time::Instant::now();
    let ds = match Dataset::load_from_dir(Path::new(&dir)) {
        Ok(ds) => ds,
        Err(e) => {
            eprintln!("brazilian-soccer-mcp: failed to load data from {dir}: {e}");
            return ExitCode::FAILURE;
        }
    };
    for (file, count) in &ds.sources {
        eprintln!("loaded {count:>6} rows from {file}");
    }
    eprintln!(
        "ready: {} matches ({} duplicates dropped, {} rows skipped), {} players, in {:?}",
        ds.matches.len(),
        ds.duplicate_matches,
        ds.skipped_rows,
        ds.players.len(),
        started.elapsed()
    );

    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_line(&ds, &line) {
            if writeln!(stdout, "{response}").is_err() || stdout.flush().is_err() {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}
