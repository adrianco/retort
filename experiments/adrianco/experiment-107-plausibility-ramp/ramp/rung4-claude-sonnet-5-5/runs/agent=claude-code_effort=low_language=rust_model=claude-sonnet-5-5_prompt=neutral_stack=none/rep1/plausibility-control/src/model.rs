//! Model filter (ADR 15): expected effect versus observed effect per controller, with a CUSUM
//! on prediction error. Low-confidence samples are excluded.
use crate::contract::Effect;
use plausibility_cold::{Cusum, Drift};

#[derive(Clone, Debug, PartialEq)]
pub enum ModelFlag {
    /// Observed change did not match the expected direction/magnitude by the deadline.
    Mismatch,
    /// Prediction error trend crossed the CUSUM threshold.
    Degradation,
    /// The signal needed to check the effect had no confident samples.
    MissingInput,
}

struct Pending {
    effect: Effect,
    t0: i64,
    baseline: Option<f64>,
    latest: Option<f64>,
}

pub struct ModelFilter {
    pub min_confidence: u8,
    pending: Vec<Pending>,
    error: Cusum,
    last: std::collections::BTreeMap<String, f64>,
    pub flags: Vec<ModelFlag>,
}

impl ModelFilter {
    pub fn new(min_confidence: u8) -> ModelFilter {
        ModelFilter { min_confidence, pending: vec![], error: Cusum::new(0.0, 0.25, 1.5), last: Default::default(), flags: vec![] }
    }

    /// The control filter allowed `effect.action` at time `t`.
    pub fn action_allowed(&mut self, effect: Effect, t: i64) {
        let baseline = self.last.get(&effect.signal).copied();
        self.pending.push(Pending { effect, t0: t, baseline, latest: None });
    }

    /// A verdict-weighted observation of a signal.
    pub fn observe(&mut self, signal: &str, t: i64, value: f64, confidence: u8) {
        if confidence < self.min_confidence || !value.is_finite() {
            return;
        }
        self.last.insert(signal.to_string(), value);
        for p in self.pending.iter_mut().filter(|p| p.effect.signal == signal) {
            if t > p.t0 && t <= p.t0 + p.effect.deadline_ns {
                p.latest = Some(value);
            }
        }
    }

    /// Settle every effect whose deadline has passed; returns the flags raised.
    pub fn settle(&mut self, now: i64) -> Vec<ModelFlag> {
        let mut raised = vec![];
        let mut keep = vec![];
        for p in self.pending.drain(..) {
            if now < p.t0 + p.effect.deadline_ns {
                keep.push(p);
                continue;
            }
            match (p.baseline, p.latest) {
                (Some(b), Some(l)) => {
                    let delta = (l - b) * p.effect.direction as f64; // positive when the effect went the expected way
                    let scale = b.abs().max(1.0);
                    let shortfall = ((p.effect.magnitude.max(0.0) - delta) / scale).clamp(-1.0, 4.0);
                    let mismatch = delta < p.effect.magnitude.max(f64::MIN_POSITIVE);
                    if mismatch {
                        raised.push(ModelFlag::Mismatch);
                    }
                    if self.error.update(if mismatch { shortfall.max(0.5) } else { 0.0 }) {
                        raised.push(ModelFlag::Degradation);
                        self.error.reset();
                    }
                }
                _ => raised.push(ModelFlag::MissingInput),
            }
        }
        self.pending = keep;
        self.flags.extend(raised.iter().cloned());
        raised
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: i64 = 1_000_000_000;
    fn eff() -> Effect {
        Effect { action: "scale_up".into(), signal: "lat".into(), direction: -1, magnitude: 10.0, deadline_ns: 30 * S, learned: false }
    }

    #[test]
    fn effect_met_raises_nothing() {
        let mut m = ModelFilter::new(100);
        m.observe("lat", 0, 100.0, 255);
        m.action_allowed(eff(), 1);
        m.observe("lat", 10 * S, 60.0, 255);
        assert!(m.settle(31 * S).is_empty());
    }

    #[test]
    fn wrong_bottleneck_scenario_is_flagged_and_trend_trips() {
        // scaling up does nothing because the real bottleneck is elsewhere
        let mut m = ModelFilter::new(100);
        let mut all = vec![];
        for i in 0..8 {
            let t = i * 100 * S;
            m.observe("lat", t, 100.0, 255);
            m.action_allowed(eff(), t + 1);
            m.observe("lat", t + 10 * S, 100.0, 255);
            all.extend(m.settle(t + 40 * S));
        }
        assert!(all.iter().filter(|f| **f == ModelFlag::Mismatch).count() >= 7);
        assert!(all.contains(&ModelFlag::Degradation));
    }

    #[test]
    fn low_confidence_samples_are_excluded() {
        let mut m = ModelFilter::new(100);
        m.observe("lat", 0, 100.0, 255);
        m.action_allowed(eff(), 1);
        m.observe("lat", 10 * S, 1.0, 20); // would look like success, but is not trusted
        assert_eq!(m.settle(31 * S), vec![ModelFlag::MissingInput]);
    }
}
