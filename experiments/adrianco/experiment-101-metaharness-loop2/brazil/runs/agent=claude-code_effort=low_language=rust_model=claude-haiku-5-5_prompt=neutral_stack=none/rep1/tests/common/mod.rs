//! Shared fixtures: the real Kaggle datasets, loaded once per test binary.

use std::path::PathBuf;
use std::sync::OnceLock;

use brazilian_soccer_mcp::Database;

/// Path to the bundled data directory, relative to the crate root.
pub fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("kaggle")
}

/// The fully loaded database. Panics with the loader error if loading fails.
pub fn db() -> &'static Database {
    static DB: OnceLock<Database> = OnceLock::new();
    DB.get_or_init(|| Database::load(&data_dir()).expect("bundled datasets should load"))
}
