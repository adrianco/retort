//! Plausibility hot path (version 1). See `SPEC.md` at the repository root.
//!
//! The crate has no dependencies (ADR 10) and allocates nothing per sample: all state is
//! sized at construction (`EngineConfig::max_series`) and records are written to a caller-supplied
//! [`Sink`].

#![forbid(unsafe_code)]

mod hash;

pub mod config;
pub mod filter;
pub mod sketch;
pub mod table;
pub mod verdict;

pub use config::{ConfigError, EngineConfig, SeriesConfig};
pub use filter::{Filter, Kind, Record, Sample, Sink, Stats};
pub use sketch::Sketch;
pub use table::{Entry, Resolved, Table, TableError, TableSpec};
pub use verdict::{action, flag, Verdict};
