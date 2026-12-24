use brazilian_soccer_mcp::{mcp, resolve_data_dir, Store};
use std::process::ExitCode;

fn main() -> ExitCode {
    let dir = resolve_data_dir();
    let store = match Store::load(&dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to load datasets from {}: {}", dir.display(), e);
            eprintln!("set BRAZILIAN_SOCCER_DATA_DIR to the data/kaggle directory");
            return ExitCode::from(1);
        }
    };
    eprintln!(
        "Loaded {} matches and {} players from {}",
        store.matches.len(),
        store.players.len(),
        dir.display()
    );
    match mcp::run(store) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("stdio error: {}", e);
            ExitCode::from(1)
        }
    }
}
