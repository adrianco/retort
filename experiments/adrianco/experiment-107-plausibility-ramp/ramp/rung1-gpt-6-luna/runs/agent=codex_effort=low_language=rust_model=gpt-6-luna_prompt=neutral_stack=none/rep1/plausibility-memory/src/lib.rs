//! Dependency-free cold-path primitives, behind traits so production adapters can use ruVector.
use plausibility_core::{ColdResult, FLAG_DEGRADATION};
pub trait Topology {
    fn neighbours(&self, signal: u64) -> &[u64];
}
pub trait Coherence {
    fn agrees(&self, left: f64, right: f64) -> bool;
}
pub trait Absence {
    fn expected(&self, signal: u64, now_ns: i64) -> bool;
}
pub trait Forecast {
    fn in_band(&self, signal: u64, value: f64) -> bool;
}
pub trait Clusterer {
    fn cluster(&mut self, fingerprint: u64) -> u64;
}
pub trait Gate {
    fn decide(&self, confidence: u8, hazards: u16) -> Decision;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Hold,
    Deny,
}
#[derive(Default)]
pub struct Drift {
    pub positive: i64,
    pub negative: i64,
    pub threshold: i64,
}
impl Drift {
    pub fn observe(&mut self, delta: i64) -> bool {
        self.positive = (self.positive + delta).max(0);
        self.negative = (self.negative - delta).max(0);
        self.positive >= self.threshold || self.negative >= self.threshold
    }
}
pub fn canary_result(ok: bool, valid_until_ns: i64) -> ColdResult {
    ColdResult {
        flags: if ok { 0 } else { FLAG_DEGRADATION },
        valid_until_ns,
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Contract {
    pub controller_id: String,
    pub kind: String,
    pub version: String,
    pub runbook_version: String,
    pub min_confidence: u8,
    pub low_confidence_policy: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ControlDecision {
    pub decision: Decision,
    pub flags: u16,
    pub receipt: u64,
}
pub fn control_filter(
    contract: &Contract,
    confidence: u8,
    flags: u16,
    receipt: u64,
) -> ControlDecision {
    let decision = if flags != 0 && confidence < contract.min_confidence {
        match contract.low_confidence_policy.as_str() {
            "deny" => Decision::Deny,
            _ => Decision::Hold,
        }
    } else {
        Decision::Allow
    };
    ControlDecision {
        decision,
        flags,
        receipt,
    }
}
#[derive(Clone, Debug)]
pub struct ExpectedEffect {
    pub action: String,
    pub signal: u64,
    pub direction: i8,
    pub magnitude: f64,
    pub deadline_ns: i64,
}
#[derive(Default)]
pub struct ModelFilter {
    pub prediction_errors: Vec<f64>,
    pub drift: Drift,
}
impl ModelFilter {
    pub fn observe_effect(&mut self, e: &ExpectedEffect, observed: f64) -> bool {
        let err = (observed - e.magnitude * e.direction as f64).abs();
        self.prediction_errors.push(err);
        self.drift.observe((err * 1000.) as i64)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cusum_and_canary() {
        let mut d = Drift {
            threshold: 3,
            ..Default::default()
        };
        assert!(!d.observe(1));
        assert!(d.observe(2));
        assert_ne!(canary_result(false, 10).flags, 0);
    }
    #[test]
    fn policy_and_model() {
        let c = Contract {
            controller_id: "a".into(),
            kind: "AI".into(),
            version: "1".into(),
            runbook_version: "1".into(),
            min_confidence: 200,
            low_confidence_policy: "hold".into(),
        };
        assert_eq!(control_filter(&c, 10, 1, 77).decision, Decision::Hold);
        let mut m = ModelFilter::default();
        let e = ExpectedEffect {
            action: "scale".into(),
            signal: 1,
            direction: 1,
            magnitude: 2.,
            deadline_ns: 5,
        };
        assert!(m.observe_effect(&e, 9.));
    }
}
