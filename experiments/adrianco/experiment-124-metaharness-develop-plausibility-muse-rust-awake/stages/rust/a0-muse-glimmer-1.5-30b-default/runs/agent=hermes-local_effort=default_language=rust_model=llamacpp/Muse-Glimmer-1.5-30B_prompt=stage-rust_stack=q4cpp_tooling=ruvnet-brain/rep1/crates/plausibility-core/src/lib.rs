//! plausibility-core: milestone 2 hot path. Zero external dependencies.
//! See crate README.md for flag bits, penalties, thresholds, action names,
//! record JSON fields, and table JSON format.

pub mod config;
pub mod filter;
pub mod json;
pub mod record;
pub mod sample;
pub mod table;
pub mod verdict;

pub use config::Config;
pub use filter::{Filter, Stats};
pub use record::{record_from_json, record_to_json, Record, RecordKind, RunInfo, Summary};
pub use sample::Sample;
pub use table::{table_from_json, table_to_json, ThresholdTable};
pub use verdict::{confidence_for_flags, penalty, Action, Verdict};
