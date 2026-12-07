//! Entry point: loads the datasets and serves MCP over stdio.

use std::io::{self, BufReader};
use std::process::ExitCode;

use brazilian_soccer_mcp::data_dir::{self, DATA_DIR_ENV};
use brazilian_soccer_mcp::{Database, mcp};

fn main() -> ExitCode {
    let dir = match data_dir::resolve(std::env::args().skip(1), std::env::var(DATA_DIR_ENV).ok()) {
        Ok(dir) => dir,
        Err(message) => {
            eprintln!("error: {message}\nusage: brazilian-soccer-mcp [--data-dir <path>]");
            return ExitCode::from(2);
        }
    };

    let db = match Database::load(&dir) {
        Ok(db) => db,
        Err(err) => {
            eprintln!("error: failed to load data from {}: {err}", dir.display());
            return ExitCode::FAILURE;
        }
    };
    let matches: usize = db.report().files.iter().map(|f| f.loaded).sum();
    eprintln!(
        "brazilian-soccer-mcp: loaded {} matches, {} players",
        matches,
        db.players().len()
    );

    let stdin = BufReader::new(io::stdin().lock());
    let stdout = io::stdout().lock();
    match mcp::serve(&db, stdin, stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: transport failure: {err}");
            ExitCode::FAILURE
        }
    }
}
