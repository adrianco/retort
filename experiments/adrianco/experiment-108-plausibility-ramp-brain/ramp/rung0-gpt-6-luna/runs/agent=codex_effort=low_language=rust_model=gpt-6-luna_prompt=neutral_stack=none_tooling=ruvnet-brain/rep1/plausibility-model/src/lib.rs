//! Expected-effect tracker for controller model checks.
use plausibility_memory::{Cusum, Drift};
#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Increase,
    Decrease,
}
#[derive(Clone, Debug)]
pub struct ExpectedEffect {
    pub signal: String,
    pub direction: Direction,
    pub magnitude: f64,
    pub deadline_ns: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prediction {
    pub matched: bool,
    pub missing_input: bool,
    pub delayed: bool,
    pub degrading: bool,
    pub confidence: u8,
}
pub struct ModelTracker {
    effect: ExpectedEffect,
    before: f64,
    action_time_ns: i64,
    drift: Cusum,
}
impl ModelTracker {
    pub fn begin(effect: ExpectedEffect, before: f64, action_time_ns: i64) -> Self {
        Self {
            effect,
            before,
            action_time_ns,
            drift: Cusum::new(2, 12),
        }
    }
    pub fn observe(&mut self, now: i64, value: Option<(f64, u8)>) -> Prediction {
        let Some((v, c)) = value else {
            return Prediction {
                matched: false,
                missing_input: true,
                delayed: now > self.effect.deadline_ns,
                degrading: false,
                confidence: 0,
            };
        };
        let delta = v - self.before;
        let matched = match self.effect.direction {
            Direction::Increase => delta >= self.effect.magnitude,
            Direction::Decrease => delta <= -self.effect.magnitude,
        };
        let error = if matched {
            0
        } else {
            (self.effect.magnitude - delta.abs()).abs() as i64 + 1
        };
        let degrading = self.drift.update(error);
        Prediction {
            matched,
            missing_input: c < 100,
            delayed: now > self.action_time_ns.saturating_add(self.effect.deadline_ns),
            degrading,
            confidence: c,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks_expected_effect_and_confidence() {
        let mut m = ModelTracker::begin(
            ExpectedEffect {
                signal: "rps".into(),
                direction: Direction::Increase,
                magnitude: 5.,
                deadline_ns: 100,
            },
            10.,
            0,
        );
        let p = m.observe(20, Some((17., 220)));
        assert!(p.matched);
        assert!(!p.missing_input)
    }
    #[test]
    fn flags_absent_input() {
        let mut m = ModelTracker::begin(
            ExpectedEffect {
                signal: "rps".into(),
                direction: Direction::Decrease,
                magnitude: 1.,
                deadline_ns: 10,
            },
            2.,
            0,
        );
        assert!(m.observe(20, None).missing_input)
    }
}
