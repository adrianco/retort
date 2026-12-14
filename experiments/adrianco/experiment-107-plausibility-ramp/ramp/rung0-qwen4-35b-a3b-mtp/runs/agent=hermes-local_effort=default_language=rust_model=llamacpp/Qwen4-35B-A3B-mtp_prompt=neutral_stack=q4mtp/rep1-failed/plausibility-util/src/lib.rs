//! Dependency-free helpers shared by the Plausibility tools.
//!
//! This crate is deliberately **not** part of the hot path: `plausibility-core`
//! and `go/core` must stay dependency-free (ADR 10, SPEC.md §12). Everything
//! here (JSON, SHA-256/SHA-1, base64, a TOML subset, PRNGs) exists so the
//! simulator, corpus tooling, cold path, control filter and visualisation can
//! build hermetically without reaching for crates.io.

pub mod base64;
pub mod json;
pub mod rng;
pub mod sha;
pub mod toml;

pub use json::{parse as parse_json, parse_lines as parse_json_lines, Json, JsonError};
pub use rng::{splitmix64_final, SplitMix64, Xoshiro256ss};
pub use sha::{sha1, sha256, sha256_hex};
pub use toml::{parse as parse_toml, TomlError, TomlValue};
