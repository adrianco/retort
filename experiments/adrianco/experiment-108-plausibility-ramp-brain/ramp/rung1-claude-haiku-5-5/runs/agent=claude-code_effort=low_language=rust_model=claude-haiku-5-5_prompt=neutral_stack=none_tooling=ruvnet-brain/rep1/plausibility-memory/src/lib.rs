//! `plausibility-memory`: the cold path of the Plausibility filter (ADRs 8, 10, 14).
//!
//! It consumes micro-batches of hot-path records through a bounded ring (oldest dropped and
//! counted), runs the cold checks (hazards 2, 4 cross-signal, 9 and 10 canaries and CUSUM),
//! and publishes an immutable, versioned [`ThresholdTable`] with cold flags and a validity
//! deadline. Topology is ruVector's graph (`ruvector-graph` at 36563ff) behind the
//! [`traits::Topology`] trait.
pub mod drift;
pub mod ring;
pub mod service;
pub mod table;
pub mod topology;
pub mod traits;

pub use service::{MemoryConfig, MemoryService};
pub use table::{cold_outcome, ColdOutcome, ThresholdTable};
pub use topology::{GraphTopology, StaticTopology};
