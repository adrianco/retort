//! Deterministic simulator, ground truth, scorer and golden corpus for the plausibility hot path
//! (ADR 12, ADR 4). The simulator produces the JSON Lines input stream; the reference hot path
//! (`plausibility-core`) turns it into verdicts; the scorer compares the verdicts with ground truth.

#![forbid(unsafe_code)]

pub mod codec;
pub mod corpus;
pub mod generate;
pub mod rng;
pub mod runner;
pub mod scenario;
pub mod score;
pub mod telemetry;
pub mod topology;
