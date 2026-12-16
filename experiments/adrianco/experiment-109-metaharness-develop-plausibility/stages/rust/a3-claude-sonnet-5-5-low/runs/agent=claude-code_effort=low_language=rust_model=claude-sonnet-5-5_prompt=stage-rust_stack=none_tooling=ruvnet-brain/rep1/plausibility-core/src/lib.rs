//! `plausibility-core`: the dependency-free reference hot path (ADRs 2, 5, 6, 7).
//!
//! One call per sample: [`Filter::observe`]. No I/O, no allocation after
//! construction, integer arithmetic for all time/count logic. See `SPEC.md`.
#![forbid(unsafe_code)]

mod filter;
mod sketch;
mod table;
mod verdict;

pub use filter::{Filter, FilterStats, Kind, Record, Sample, Sink};
pub use sketch::{bucket_index, bucket_lower_bound, BUCKETS};
pub use table::{SeriesKind, SeriesConfig, ThresholdTable};
pub use verdict::{action, flags, Verdict, FORMAT_VERSION};
