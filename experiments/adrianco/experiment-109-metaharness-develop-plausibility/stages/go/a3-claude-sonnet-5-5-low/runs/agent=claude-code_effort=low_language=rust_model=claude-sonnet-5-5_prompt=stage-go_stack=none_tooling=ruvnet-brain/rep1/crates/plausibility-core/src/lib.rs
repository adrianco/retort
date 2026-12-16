//! `plausibility-core`: the dependency-free reference hot path (ADRs 2, 5, 6, 7).
//!
//! One call per sample, [`Filter::observe`], judges it from local state and emits
//! records carrying a 16-byte [`Verdict`]. [`Filter::tick`] fires staleness deadlines
//! and [`Filter::flush`] closes pending runs and summaries. The behaviour is specified
//! in `SPEC.md` at the repository root.
#![forbid(unsafe_code)]

pub mod filter;
pub mod sketch;
pub mod table;
pub mod verdict;

pub use filter::{Filter, Record, RecordKind, Sample, Sink, Stats};
pub use sketch::Sketch;
pub use table::{ColdMode, Kind, SeriesConfig, ThresholdTable};
pub use verdict::{confidence, flags, Action, Rung, Verdict, DEFAULT_PENALTIES, FORMAT_VERSION};

/// Series id from a series name: 64-bit FNV-1a over the UTF-8 bytes (SPEC.md 3.1).
pub fn series_id(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
