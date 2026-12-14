//! # plausibility-core — the hot path
//!
//! The reference Rust implementation of the Plausibility hot path: the seven
//! per-sample checks, the spike ladder, and the 16-byte verdict record
//! (SPEC.md; ADR 2, 5, 6, 7).
//!
//! Hard rules (SPEC.md §12):
//! - **No dependencies** beyond `std` (not even a proc-macro). The hot path
//!   must not pull in ruVector or anything else (ADR 10).
//! - **No allocation per sample.** `observe` is a pure state machine over a
//!   pre-allocated bounded table and a single pending record slot.
//! - **Deterministic.** Identical inputs and threshold-table version produce
//!   byte-identical verdicts and records, on this machine and in `go/core`.
//!
//! The native Go port lives in `go/core` and is verified against this crate by
//! the shared golden corpus (ADR 3, ADR 4).

#![forbid(unsafe_code)]

pub mod config;
pub mod hotpath;
pub mod record;
pub mod series;
pub mod verdict;

pub use config::{
    Config, EffectiveConfig, SeriesEntry, ThresholdTable, DEFAULT_BUDGET,
    DEFAULT_EXPECTED_INTERVAL_NS, DEFAULT_GLOBAL_BUDGET, DEFAULT_INFREQUENT_FACTOR,
    DEFAULT_MAX_SERIES, DEFAULT_MISSING_FACTOR, DEFAULT_SAMPLE_KEEP, DEFAULT_WINDOW_NS, NO_TIME,
};
pub use hotpath::{Counters, Filter, Observed, Sample};
pub use record::{Payload, Record, RecordKind};
pub use series::{Lookup, RunState, SeriesState, SeriesTable, SummaryState, SKETCH_BUCKETS};
pub use verdict::{
    action_name, action_rung, action_rung0, confidence, penalty, rung_name, Verdict,
    ACTION_ANNOTATE, ACTION_DEDUP, ACTION_PASS, ACTION_SAMPLE, ACTION_SUMMARISE, FLAG_COORDINATION,
    FLAG_CORRUPTED, FLAG_DEGRADATION, FLAG_DELAYED, FLAG_MISSING, FLAG_OUT_OF_ORDER,
    FLAG_OVERFLOWED, FLAG_SUMMARISED, FLAG_TOO_INFREQUENT, FLAG_TOO_RAPID, FLAG_UNCHECKED,
    FLAG_ZEROED, FORMAT_VERSION, HAZARD_BITS, PENALTY_COORDINATION, PENALTY_CORRUPTED,
    PENALTY_DEGRADATION, PENALTY_DELAYED, PENALTY_MISSING, PENALTY_OUT_OF_ORDER,
    PENALTY_SUMMARISED, PENALTY_TOO_INFREQUENT, PENALTY_TOO_RAPID, PENALTY_UNCHECKED,
    PENALTY_ZEROED, RESERVED_BITS, RUNG_DEDUP, RUNG_PASS, RUNG_SAMPLE, RUNG_SUMMARISE,
};
