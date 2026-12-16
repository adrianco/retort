//! `plausibility-core`: the reference hot path of the Plausibility filter.
//!
//! The crate has no dependencies and performs no allocation per sample (see
//! `SPEC.md`, sections 3 and 9). Its behaviour is defined by `SPEC.md`; the
//! Rust code is the reference implementation of that specification.

pub mod engine;
pub mod record;
pub mod sketch;
pub mod table;
pub mod verdict;

pub use engine::{Engine, Sample, Stats};
pub use record::{Record, Sink, Summary};
pub use table::{Table, TableError, Thresholds};
pub use verdict::{flag, Action, Verdict, FORMAT_VERSION};
