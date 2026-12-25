//! Plausibility hot path (ADR 2, 5, 6, 7, 20).
//!
//! The crate has no dependencies and performs no I/O. `Filter::observe` judges one
//! sample from local state, and emits output records through a [`Sink`]. Records are
//! fixed-size `Copy` values, so the steady-state path does not allocate.
//!
//! The behaviour is specified in `SPEC.md` at the repository root. Where this code and
//! that document disagree, the document is the specification and the code is the bug.

pub mod config;
pub mod filter;
pub mod hash;
pub mod record;
pub mod sketch;
pub mod verdict;

pub use config::{Params, SeriesConfig, Table, TableBuilder, TableError};
pub use filter::{Filter, Stats};
pub use record::{Record, RecordKind, Sample, Sink, VecSink};
pub use sketch::Sketch;
pub use verdict::{action, flags, Verdict, FORMAT_VERSION};
