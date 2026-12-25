//! Deterministic simulator for the Plausibility hot path (ADR 12).
//!
//! Modules: `rng` (PRNG), `hazards` (hazard catalogue and injector effects),
//! `scenario` (TOML scenario files), `model` (customer load, API, payment,
//! fraud gateway, observability path, controllers, discrete-event scheduler),
//! `score` (ground truth scorer) and `corpus` (golden corpus generation and
//! verification).

pub mod corpus;
pub mod hazards;
pub mod model;
pub mod rng;
pub mod scenario;
pub mod score;
