//! Shared helpers for integration tests.
//!
//! Context: `tests/fixtures/` holds six small CSV files in the same formats as the
//! Kaggle datasets, with hand-checked expectations. Tests load them through the real
//! `Dataset::load_dir` path, so the loaders and de-duplication are exercised end to end.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use brazilian_soccer_mcp::data::{Dataset, BRASILEIRAO_A};
use brazilian_soccer_mcp::query::Scope;

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

/// Real datasets shipped in `data/kaggle/`.
pub fn real_data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("kaggle")
}

pub fn load_fixtures() -> Dataset {
    Dataset::load_dir(&fixtures_dir()).expect("fixture datasets must load")
}

/// Scope for the Brasileirão Série A in one season.
pub fn serie_a(season: i32) -> Scope {
    Scope {
        competition: Some(BRASILEIRAO_A.to_string()),
        season: Some(season),
        ..Default::default()
    }
}
