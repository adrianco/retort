//! Per-controller model state and the eight model-hazard checks.

use crate::cusum::TwoSidedCusum;
use crate::flags::*;
use plausibility_control::{Contract, Direction, EffectObservation, SignalReading};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Readings below this verdict confidence are excluded from learning and
    /// raise MISSING_INPUTS.
    pub min_confidence: u8,
    /// MISMATCH when |observed - expected| exceeds `tolerance * magnitude`.
    pub tolerance: f64,
    /// CUSUM slack, in units of magnitude.
    pub cusum_k: f64,
    /// CUSUM alarm threshold, in units of magnitude.
    pub cusum_h: f64,
    /// System changes since the last revision above this raise TOO_INFREQUENT.
    pub max_changes: usize,
    /// Prior sample count in the learned-confidence formula n / (n + prior).
    pub learn_prior: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            min_confidence: 128,
            tolerance: 0.5,
            cusum_k: 0.25,
            cusum_h: 2.0,
            max_changes: 5,
            learn_prior: 5.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LearnedEffect {
    pub mean: f64,
    pub samples: u64,
    /// n / (n + prior). Always below 1, so learned effects rank below declared ones.
    pub confidence: f64,
    /// Always true; declared effects are not learned.
    pub learned: bool,
}

#[derive(Clone, Debug)]
struct Learned {
    mean: f64,
    n: u64,
}

#[derive(Clone, Debug)]
struct ControllerModel {
    contract: Contract,
    targets: BTreeSet<String>,
    revised_at_ms: i64,
    last_revision_ms: Option<i64>,
    rapid: bool,
    last_read_ms: Option<i64>,
    readings: BTreeMap<String, SignalReading>,
    cusum: TwoSidedCusum,
    degraded: bool,
    learned: BTreeMap<(String, String), Learned>,
}

#[derive(Clone, Debug, Default)]
struct Change {
    target: String,
    at_ms: i64,
}

/// Tracks every registered controller.
#[derive(Clone, Debug, Default)]
pub struct ModelTracker {
    cfg: Config,
    controllers: BTreeMap<String, ControllerModel>,
    changes: Vec<Change>,
}

impl ModelTracker {
    pub fn new(cfg: Config) -> Self {
        ModelTracker {
            cfg,
            controllers: BTreeMap::new(),
            changes: Vec::new(),
        }
    }

    /// Register a controller by its contract, with the targets it acts on.
    /// The model is taken as current at `now_ms`.
    pub fn register(&mut self, contract: Contract, targets: &[&str], now_ms: i64) {
        let id = contract.controller.id.clone();
        let cusum = TwoSidedCusum::new(self.cfg.cusum_k, self.cfg.cusum_h);
        self.controllers.insert(
            id,
            ControllerModel {
                contract,
                targets: targets.iter().map(|t| t.to_string()).collect(),
                revised_at_ms: now_ms,
                last_revision_ms: None,
                rapid: false,
                last_read_ms: None,
                readings: BTreeMap::new(),
                cusum,
                degraded: false,
                learned: BTreeMap::new(),
            },
        );
    }

    /// A system change (deploy, topology change) on a target.
    pub fn record_change(&mut self, target: &str, at_ms: i64) {
        self.changes.push(Change {
            target: target.to_string(),
            at_ms,
        });
    }

    /// The controller's latest readings, from its evidence.
    pub fn record_read(
        &mut self,
        controller: &str,
        now_ms: i64,
        readings: &BTreeMap<String, SignalReading>,
    ) -> Result<(), String> {
        let m = self.model_mut(controller)?;
        m.last_read_ms = Some(now_ms);
        m.readings = readings.clone();
        Ok(())
    }

    /// The controller moved to a new version (configuration, prompt or
    /// runbook). Returns TOO_RAPID if the previous revision was less than the
    /// controller's time constant ago, which is too soon for its effects to show.
    pub fn revise(&mut self, controller: &str, version: &str, at_ms: i64) -> Result<u16, String> {
        let cfg = self.cfg;
        let m = self.model_mut(controller)?;
        let tc = m.contract.time_constant_ms();
        m.rapid = match m.last_revision_ms {
            Some(prev) => at_ms - prev < tc,
            None => false,
        };
        m.last_revision_ms = Some(at_ms);
        m.revised_at_ms = at_ms;
        m.contract.controller.version = version.to_string();
        m.degraded = false;
        m.cusum = TwoSidedCusum::new(cfg.cusum_k, cfg.cusum_h);
        Ok(if m.rapid { TOO_RAPID } else { 0 })
    }

    /// Record the effect of one action episode (from `Proxy::end_action`).
    /// Returns the MISMATCH, MISSING_INPUTS and DEGRADATION flags raised.
    pub fn observe_outcome(
        &mut self,
        controller: &str,
        action: &str,
        observations: &[EffectObservation],
    ) -> Result<u16, String> {
        let cfg = self.cfg;
        let m = self.model_mut(controller)?;
        if m.contract.action(action).is_none() {
            return Err(format!("unknown action {action}"));
        }
        let mut out = 0u16;
        for o in observations {
            if o.before.confidence < cfg.min_confidence || o.after.confidence < cfg.min_confidence {
                out |= MISSING_INPUTS;
                continue;
            }
            let weight = o.before.confidence.min(o.after.confidence) as f64 / 255.0;
            let delta = o.after.value - o.before.value;
            let declared = m
                .contract
                .action(action)
                .and_then(|a| a.expected_effects.iter().find(|e| e.signal == o.signal))
                .cloned();
            match declared {
                Some(e) => {
                    let mag = e.magnitude;
                    let expected = match e.direction {
                        Direction::Increase => mag,
                        Direction::Decrease => -mag,
                    };
                    let error = delta - expected;
                    if error.abs() > (cfg.tolerance * mag).max(1e-12) {
                        out |= MISMATCH;
                    }
                    let scale = if mag > 0.0 { mag } else { 1.0 };
                    if m.cusum.update(error / scale * weight) {
                        out |= DEGRADATION;
                        m.degraded = true;
                    }
                }
                None => {
                    let entry = m
                        .learned
                        .entry((action.to_string(), o.signal.clone()))
                        .or_insert(Learned { mean: 0.0, n: 0 });
                    entry.n += 1;
                    entry.mean += (delta - entry.mean) / entry.n as f64;
                }
            }
        }
        Ok(out)
    }

    /// Learned expected effect for an undeclared (action, signal) pair.
    pub fn learned(&self, controller: &str, action: &str, signal: &str) -> Option<LearnedEffect> {
        let m = self.controllers.get(controller)?;
        let l = m.learned.get(&(action.to_string(), signal.to_string()))?;
        Some(LearnedEffect {
            mean: l.mean,
            samples: l.n,
            confidence: l.n as f64 / (l.n as f64 + self.cfg.learn_prior),
            learned: true,
        })
    }

    /// Time-based and state-based checks for one controller at `now_ms`:
    /// MISSING_INPUTS, DELAYED, MISSING_UPDATES, TOO_INFREQUENT, TOO_RAPID,
    /// COORDINATION and DEGRADATION.
    pub fn assess(&self, controller: &str, now_ms: i64) -> Result<u16, String> {
        let m = self
            .controllers
            .get(controller)
            .ok_or_else(|| format!("unknown controller {controller}"))?;
        let mut out = 0u16;

        // Missing inputs: a contract signal absent or below its minimum.
        for s in &m.contract.signals {
            match m.readings.get(&s.name) {
                Some(r) if r.confidence >= s.min_confidence => {}
                _ => out |= MISSING_INPUTS,
            }
        }

        // Delayed: last read older than the time constant.
        let tc = m.contract.time_constant_ms();
        if let Some(t) = m.last_read_ms {
            if tc > 0 && now_ms - t > tc {
                out |= DELAYED;
            }
        }

        // Missing updates and infrequent updates: system changes on this
        // controller's targets since its last revision.
        let since: usize = self
            .changes
            .iter()
            .filter(|c| c.at_ms > m.revised_at_ms && m.targets.contains(&c.target))
            .count();
        if since > 0 {
            out |= MISSING_UPDATES;
        }
        if since > self.cfg.max_changes {
            out |= TOO_INFREQUENT;
        }

        if m.rapid {
            out |= TOO_RAPID;
        }
        if m.degraded {
            out |= DEGRADATION;
        }

        // Coordination: another controller on a shared target runs another version.
        let coordinated = self.controllers.values().any(|o| {
            o.contract.controller.id != m.contract.controller.id
                && !o.targets.is_disjoint(&m.targets)
                && o.contract.controller.version != m.contract.controller.version
        });
        if coordinated {
            out |= COORDINATION;
        }
        Ok(out)
    }

    fn model_mut(&mut self, controller: &str) -> Result<&mut ControllerModel, String> {
        self.controllers
            .get_mut(controller)
            .ok_or_else(|| format!("unknown controller {controller}"))
    }
}
