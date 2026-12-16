//! `plausibility-sim`: the deterministic simulator (ADR 12), its scenarios,
//! ground truth, scorer and the golden corpus tooling (ADR 4).

pub mod corpus;
pub mod jsonio;
pub mod model;
pub mod replay;
pub mod rng;
pub mod scenario;
pub mod score;

pub use model::{generate, Injection};
pub use replay::replay;
pub use scenario::{Hazard, ScenarioFile};
pub use score::{render, score, Scorecard};
