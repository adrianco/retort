use std::path::PathBuf;

fn main() {
    let data_dir: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/kaggle"));
    let store = match brazilian_soccer_mcp::Store::load_from_dir(&data_dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "brazilian-soccer-mcp: failed to load data from {}: {e}",
                data_dir.display()
            );
            std::process::exit(1);
        }
    };
    eprintln!(
        "brazilian-soccer-mcp: loaded {} unique matches, {} players",
        store.matches.len(),
        store.players.len()
    );
    if let Err(e) = brazilian_soccer_mcp::mcp::run_stdio(&store) {
        eprintln!("brazilian-soccer-mcp: I/O error: {e}");
        std::process::exit(1);
    }
}
