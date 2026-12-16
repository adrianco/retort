//! Plausibility hot path (reference implementation, see `SPEC.md`).
//!
//! The crate has no dependencies and performs no allocation per sample: all
//! state is sized at construction. Every output is a [`Record`] carrying a
//! 16-byte [`Verdict`].

pub mod engine;
pub mod sketch;
pub mod thresholds;
pub mod verdict;
pub mod wheel;

pub use engine::{Engine, EngineConfig, Record, RecordKind, Sample, Sink, Stats};
pub use sketch::Sketch;
pub use thresholds::{Kind, SeriesThresholds, ThresholdTable};
pub use verdict::{action, confidence_for, flags, Verdict, FORMAT_VERSION};
