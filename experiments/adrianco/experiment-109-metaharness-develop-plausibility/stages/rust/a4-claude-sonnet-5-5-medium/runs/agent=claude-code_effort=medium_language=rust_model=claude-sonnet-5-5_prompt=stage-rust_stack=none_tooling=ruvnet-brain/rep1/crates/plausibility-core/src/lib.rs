//! `plausibility-core`: the dependency-free Plausibility hot path (ADRs 2, 5, 6, 7).
//!
//! `Core::observe(sample) -> Verdict` judges one sample from local state with
//! the seven hot-path checks (missing, overflowed, corrupted, out of order, too
//! rapid, infrequent, delayed), steps the four-rung spike ladder, and emits
//! output records that always say how many samples they stand for.

pub mod engine;
pub mod sketch;
pub mod table;
pub mod verdict;
pub mod wire;

pub use engine::{Core, Params, RecKind, Record, Sample, Stats};
pub use table::{Kind, SeriesCfg, SeriesPatch, Table, TablePatch};
pub use verdict::{flags, Action, Verdict};
