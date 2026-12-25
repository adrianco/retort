//! Deterministic simulator, ground truth and scorer for the plausibility filter (ADR 12).
//!
//! The simulator models a three-zone system, injects one hazard per scenario on a script,
//! writes the hot-path input stream and the ground truth, runs the reference core, and
//! scores the verdicts against the truth. Every output is a function of the scenario file,
//! so the same file gives byte-identical output on every machine.

pub mod corpus;
pub mod des;
pub mod generate;
pub mod hazards;
pub mod model;
pub mod pipeline;
pub mod prng;
pub mod scenario;
pub mod score;
