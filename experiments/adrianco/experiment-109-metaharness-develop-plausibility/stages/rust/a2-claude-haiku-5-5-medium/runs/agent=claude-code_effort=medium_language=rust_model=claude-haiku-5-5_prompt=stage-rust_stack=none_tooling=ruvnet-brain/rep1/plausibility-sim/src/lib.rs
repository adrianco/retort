//! Deterministic simulator, ground truth and scorer for the plausibility filter.
//! See `SPEC.md` (sections 8 to 10) and ADR 12.

pub mod hazard;
pub mod jsonl;
pub mod model;
pub mod replay;
pub mod rng;
pub mod scenario;
pub mod score;
pub mod sim;
