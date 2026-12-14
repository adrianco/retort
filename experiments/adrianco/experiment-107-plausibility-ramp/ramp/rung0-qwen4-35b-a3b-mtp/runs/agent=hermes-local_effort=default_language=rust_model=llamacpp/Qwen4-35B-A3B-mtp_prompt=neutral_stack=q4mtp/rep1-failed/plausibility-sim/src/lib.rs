//! # plausibility-sim — the deterministic simulator (ADR 12)
//!
//! Generates telemetry for the model system (customer load, API, fraud gateway,
//! payment service across zones a/b/c, an observability path and controllers),
//! injects hazards on a script, records ground truth, and scores the reference
//! hot path against it.
//!
//! Determinism (ADR 12): a discrete-event simulation over integer-nanosecond
//! time with an in-crate SplitMix64-seeded xoshiro256** PRNG. The same scenario
//! file plus seed produces a byte-identical stream on any platform — recorded
//! runs are the golden corpus that keeps the Rust and Go hot paths identical
//! (ADR 4).
//!
//! Milestone 1 scope: the simulator, the single-hazard scenarios, ground truth
//! and the scorer.

#![forbid(unsafe_code)]

pub mod engine;
pub mod inject;
pub mod model;
pub mod output;
pub mod rng;
pub mod scenario;
pub mod scorer;

pub use engine::{run, run_with_seed, GroundTruth, SimEvent, SimOutput};
pub use inject::{CorruptKind, Hazard, Injection};
pub use model::{model_system, Component, LoadProfile, SignalKind, SignalSpec, Zone};
pub use scenario::{parse_scenario, Scenario, ScenarioError};
pub use scorer::{evaluate, run_filter, run_filter_records, HazardScore, RecordView, ScoreReport};

/// Run a scenario from TOML text and score it (the one-call entry point).
pub fn evaluate_toml(text: &str) -> Result<(SimOutput, ScoreReport), ScenarioError> {
    let scenario = parse_scenario(text)?;
    Ok(evaluate(&scenario))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_evaluate_clean() {
        let (out, rep) = evaluate_toml(
            r#"
[meta]
name = "smoke"
seed = 1
duration_ns = 2000000000
tick_every_ns = 100000000
"#,
        )
        .unwrap();
        assert!(!out.events.is_empty());
        assert_eq!(rep.false_positive_samples, 0);
    }
}
