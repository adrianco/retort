//! Deterministic simulator, golden corpus writer and scorer for Plausibility
//! (ADR 12). The hot path under test is `plausibility-core`.

pub mod corpus;
pub mod model;
pub mod rng;
pub mod scenario;
pub mod score;

use plausibility_core::{Config, Record};
use scenario::Scenario;

/// Everything produced by running one scenario.
pub struct Run {
    pub scenario: Scenario,
    pub stream: model::Stream,
    pub records: Vec<Record>,
    pub score: score::Score,
}

/// Generate, run the reference core, and score one scenario.
pub fn run_scenario(sc: &Scenario, cfg: &Config) -> Run {
    let stream = model::generate(sc);
    let records = corpus::run_reference(cfg, &stream.ops);
    let score = score::score(&sc.name, &stream, &records);
    Run {
        scenario: sc.clone(),
        stream,
        records,
        score,
    }
}
