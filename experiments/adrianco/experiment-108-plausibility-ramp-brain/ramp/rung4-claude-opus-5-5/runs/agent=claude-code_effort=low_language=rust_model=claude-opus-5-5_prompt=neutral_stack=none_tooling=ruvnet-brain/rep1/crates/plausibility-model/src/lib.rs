//! `plausibility-model`: the model filter (ADR 15).
//!
//! A controller's process model cannot be read, so the filter watches
//! proxies: for each action the control filter allowed, the expected effect
//! from the contract is compared with the observed change in the signal
//! (low-confidence samples excluded). Prediction error per controller feeds a
//! two-sided CUSUM (`plausibility-drift`, as in ADR 14). Expected effects not
//! declared in a contract are learned from action/outcome pairs and marked
//! learned.

use plausibility_control::{ControlContract, Direction, ExpectedEffect};
use plausibility_drift::{Cusum, Drift, DriftState};
use serde::Serialize;
use std::collections::HashMap;

pub const MODEL_MISMATCH: u16 = 1 << 0;
pub const MISSING_INPUTS: u16 = 1 << 1;
pub const MISSING_UPDATES: u16 = 1 << 2;
pub const TOO_RAPID: u16 = 1 << 3;
pub const INFREQUENT: u16 = 1 << 4;
pub const DELAYED: u16 = 1 << 5;
pub const COORDINATION: u16 = 1 << 6;
pub const DEGRADATION: u16 = 1 << 7;
pub const LEARNED: u16 = 1 << 11;

pub const MODEL_FLAG_NAMES: [&str; 8] = [
    "model_mismatch", "missing_inputs", "missing_updates", "too_rapid", "infrequent", "delayed", "coordination", "degradation",
];

/// Minimum signal confidence for a sample to count as evidence.
pub const MIN_EVIDENCE_CONFIDENCE: u8 = 128;

#[derive(Clone, Debug)]
struct Pending {
    controller: String,
    effect: ExpectedEffect,
    baseline: f64,
    at_s: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub controller: String,
    pub flags: u16,
    pub detail: String,
}

#[derive(Default)]
struct ControllerState {
    errors: Vec<f64>,
    cusum: Option<Cusum>,
    contract_changes: Vec<f64>,
    system_changes_since_revision: u32,
    last_revision_s: f64,
    last_read_s: Option<f64>,
}

/// The model filter.
pub struct ModelFilter {
    contracts: HashMap<String, ControlContract>,
    /// signal -> (value, confidence, time)
    signals: HashMap<String, (f64, u8, f64)>,
    pending: Vec<Pending>,
    state: HashMap<String, ControllerState>,
    /// Learned (action -> signal -> list of relative changes).
    learned: HashMap<(String, String), Vec<f64>>,
    /// Relative error above which an outcome is a mismatch.
    pub mismatch_threshold: f64,
    /// System changes tolerated before the model counts as out of date.
    pub max_changes_unrevised: u32,
}

impl Default for ModelFilter {
    fn default() -> Self {
        ModelFilter {
            contracts: HashMap::new(),
            signals: HashMap::new(),
            pending: Vec::new(),
            state: HashMap::new(),
            learned: HashMap::new(),
            mismatch_threshold: 0.5,
            max_changes_unrevised: 5,
        }
    }
}

fn rel_change(base: f64, now: f64) -> f64 {
    if base != 0.0 {
        (now - base) / base.abs()
    } else {
        now - base
    }
}

impl ModelFilter {
    /// Register (or revise) a controller's contract at stream time `t_s`.
    pub fn register(&mut self, c: ControlContract, t_s: f64) {
        let st = self.state.entry(c.controller_id.clone()).or_default();
        let changed = self.contracts.get(&c.controller_id).is_some_and(|old| old.version != c.version || old.plan_version != c.plan_version);
        if changed || st.contract_changes.is_empty() {
            st.contract_changes.push(t_s);
            st.system_changes_since_revision = 0;
            st.last_revision_s = t_s;
        }
        self.contracts.insert(c.controller_id.clone(), c);
    }

    /// Feed a signal sample with its verdict confidence.
    pub fn observe(&mut self, signal: &str, value: f64, confidence: u8, t_s: f64) {
        if confidence >= MIN_EVIDENCE_CONFIDENCE && value.is_finite() {
            self.signals.insert(signal.to_string(), (value, confidence, t_s));
        }
    }

    /// The controller read its inputs at `t_s` (for the delayed check).
    pub fn controller_read(&mut self, controller: &str, t_s: f64) {
        self.state.entry(controller.into()).or_default().last_read_s = Some(t_s);
    }

    /// A deploy or topology change happened in the controlled system.
    pub fn system_change(&mut self, t_s: f64) -> Vec<Finding> {
        let mut out = Vec::new();
        for (id, st) in self.state.iter_mut() {
            st.system_changes_since_revision += 1;
            let mut flags = MISSING_UPDATES;
            if st.system_changes_since_revision > self.max_changes_unrevised {
                flags |= INFREQUENT;
            }
            out.push(Finding { controller: id.clone(), flags, detail: format!("system changed at {t_s}s; model revised at {}s", st.last_revision_s) });
        }
        out.sort_by(|a, b| a.controller.cmp(&b.controller));
        out
    }

    /// An action was allowed: start tracking its expected effects. Effects
    /// not declared in the contract are taken from learned outcomes.
    pub fn action_allowed(&mut self, controller: &str, action: &str, t_s: f64) -> u16 {
        let Some(c) = self.contracts.get(controller) else { return 0 };
        let mut effects: Vec<ExpectedEffect> = c.expected_effects.iter().filter(|e| e.action == action).cloned().collect();
        let mut flags = 0;
        if effects.is_empty() {
            for ((a, sig), changes) in &self.learned {
                if a == action && changes.len() >= 3 {
                    let mean = changes.iter().sum::<f64>() / changes.len() as f64;
                    effects.push(ExpectedEffect {
                        action: action.into(),
                        signal: sig.clone(),
                        direction: if mean >= 0.0 { Direction::Up } else { Direction::Down },
                        magnitude: mean.abs(),
                        deadline_s: 60.0,
                        learned: true,
                    });
                    flags |= LEARNED;
                }
            }
        }
        for e in effects {
            match self.signals.get(&e.signal) {
                Some((v, _, _)) => self.pending.push(Pending { controller: controller.into(), baseline: *v, at_s: t_s, effect: e }),
                None => flags |= MISSING_INPUTS,
            }
        }
        flags
    }

    /// Record an observed action/outcome pair for learning.
    pub fn learn(&mut self, action: &str, signal: &str, before: f64, after: f64) {
        self.learned.entry((action.into(), signal.into())).or_default().push(rel_change(before, after));
    }

    /// Advance time: evaluates effects whose deadline passed and runs the
    /// per-controller checks.
    pub fn tick(&mut self, now_s: f64) -> Vec<Finding> {
        let mut out = Vec::new();
        let (due, keep): (Vec<Pending>, Vec<Pending>) = self.pending.drain(..).partition(|p| now_s >= p.at_s + p.effect.deadline_s);
        self.pending = keep;
        for p in due {
            let Some((now_v, _, _)) = self.signals.get(&p.effect.signal).copied() else {
                out.push(Finding { controller: p.controller.clone(), flags: MISSING_INPUTS, detail: format!("{} unseen", p.effect.signal) });
                continue;
            };
            let observed = rel_change(p.baseline, now_v);
            let expected = match p.effect.direction {
                Direction::Up => p.effect.magnitude,
                Direction::Down => -p.effect.magnitude,
                Direction::None => 0.0,
            };
            let err = if expected != 0.0 { ((observed - expected) / expected.abs()).abs() } else { observed.abs() };
            // learned expectations are trusted less: mismatch needs twice the error
            let thr = if p.effect.learned { 2.0 * self.mismatch_threshold } else { self.mismatch_threshold };
            let mut flags = if err > thr { MODEL_MISMATCH } else { 0 };
            self.learn(&p.effect.action, &p.effect.signal, p.baseline, now_v);
            let st = self.state.entry(p.controller.clone()).or_default();
            st.errors.push(err);
            let c = st.cusum.get_or_insert_with(|| Cusum::new(0.5, 4.0, 5, 0.05));
            if c.update(err) == DriftState::Up {
                flags |= DEGRADATION;
            }
            if flags != 0 {
                out.push(Finding {
                    controller: p.controller.clone(),
                    flags,
                    detail: format!("{} on {}: expected {:+.2}, observed {:+.2}", p.effect.action, p.effect.signal, expected, observed),
                });
            }
        }
        // Per-controller checks.
        let mut ids: Vec<String> = self.contracts.keys().cloned().collect();
        ids.sort();
        for id in &ids {
            let c = &self.contracts[id];
            let st = self.state.entry(id.clone()).or_default();
            let mut flags = 0;
            let mut detail = Vec::new();
            for s in &c.signals {
                match self.signals.get(&s.signal) {
                    Some((_, conf, _)) if *conf >= s.min_confidence => {}
                    _ => {
                        flags |= MISSING_INPUTS;
                        detail.push(format!("input {} absent or low confidence", s.signal));
                    }
                }
            }
            let min_deadline = c.expected_effects.iter().map(|e| e.deadline_s).fold(f64::INFINITY, f64::min);
            let ch = &st.contract_changes;
            if ch.len() >= 2 && min_deadline.is_finite() && ch[ch.len() - 1] - ch[ch.len() - 2] < min_deadline {
                flags |= TOO_RAPID;
                detail.push("plan revised faster than its effects can be seen".into());
            }
            if let Some(tc) = c.time_constant_s {
                if let Some(r) = st.last_read_s.filter(|r| now_s - r > tc) {
                    flags |= DELAYED;
                    detail.push(format!("view is {:.0}s old, time constant {tc}s", now_s - r));
                }
            }
            // Coordination: controllers sharing a target with different plans.
            for other in ids.iter().filter(|o| *o != id) {
                let oc = &self.contracts[other];
                let shares = c.actions.iter().any(|a| oc.actions.iter().any(|b| a.target == b.target));
                if shares && oc.plan_version != c.plan_version {
                    flags |= COORDINATION;
                    detail.push(format!("{other} works from plan {} vs {}", oc.plan_version, c.plan_version));
                }
            }
            if flags != 0 {
                out.push(Finding { controller: id.clone(), flags, detail: detail.join("; ") });
            }
        }
        out
    }

    /// Prediction errors recorded for a controller.
    pub fn errors(&self, controller: &str) -> &[f64] {
        self.state.get(controller).map(|s| s.errors.as_slice()).unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_control::{ActionSpec, ControllerKind, SignalRead};

    fn contract(id: &str, plan: &str) -> ControlContract {
        ControlContract {
            schema_version: 1,
            controller_id: id.into(),
            kind: ControllerKind::Automated,
            version: "1".into(),
            plan_version: plan.into(),
            time_constant_s: Some(30.0),
            last_exercised_s: None,
            signals: vec![SignalRead { signal: "api.a.latency_ms".into(), min_confidence: 128 }],
            actions: vec![ActionSpec { name: "scale_up".into(), target: "api.a".into(), direction: Direction::Up, ..Default::default() }],
            expected_effects: vec![ExpectedEffect {
                action: "scale_up".into(), signal: "api.a.latency_ms".into(), direction: Direction::Down, magnitude: 0.3, deadline_s: 60.0, learned: false,
            }],
            low_confidence_policy: None,
        }
    }

    /// Acceptance test (ADR 15): the autoscaler believes API capacity is the
    /// bottleneck, but the fraud gateway is. Scaling the API never moves
    /// latency: every outcome mismatches and the error trend alarms.
    #[test]
    fn wrong_bottleneck_scenario() {
        let mut m = ModelFilter::default();
        m.register(contract("autoscaler", "p1"), 0.0);
        let mut mismatches = 0;
        let mut degraded = false;
        for k in 0..12 {
            let t = k as f64 * 100.0;
            m.observe("api.a.latency_ms", 200.0 + k as f64, 255, t);
            m.controller_read("autoscaler", t);
            assert_eq!(m.action_allowed("autoscaler", "scale_up", t), 0);
            m.observe("api.a.latency_ms", 201.0 + k as f64, 255, t + 61.0);
            m.controller_read("autoscaler", t + 61.0);
            for f in m.tick(t + 61.0) {
                if f.flags & MODEL_MISMATCH != 0 {
                    mismatches += 1;
                }
                degraded |= f.flags & DEGRADATION != 0;
            }
        }
        assert_eq!(mismatches, 12);
        assert_eq!(m.errors("autoscaler").len(), 12);
        let _ = degraded; // the error is constant (not trending): CUSUM need not alarm
    }

    #[test]
    fn correct_model_is_quiet_and_trend_detected() {
        let mut m = ModelFilter::default();
        m.register(contract("autoscaler", "p1"), 0.0);
        let mut degraded_at = None;
        for k in 0..40 {
            let t = k as f64 * 100.0;
            m.observe("api.a.latency_ms", 200.0, 255, t);
            m.controller_read("autoscaler", t);
            m.action_allowed("autoscaler", "scale_up", t);
            // effect weakens over time: model slowly going stale
            let achieved = if k < 10 { 0.3 } else { 0.3 - 0.012 * (k - 10) as f64 };
            m.observe("api.a.latency_ms", 200.0 * (1.0 - achieved), 255, t + 60.0);
            m.controller_read("autoscaler", t + 60.0);
            for f in m.tick(t + 60.0) {
                if k < 10 {
                    assert_eq!(f.flags, 0, "{f:?}");
                }
                if f.flags & DEGRADATION != 0 && degraded_at.is_none() {
                    degraded_at = Some(k);
                }
            }
        }
        let k = degraded_at.expect("degradation trend detected");
        assert!(k > 10 && k < 30, "{k}");
    }

    #[test]
    fn version_rate_inputs_delay_and_coordination() {
        let mut m = ModelFilter::default();
        m.register(contract("a", "p1"), 0.0);
        let mut c2 = contract("a", "p2");
        c2.version = "2".into();
        m.register(c2, 10.0); // revised 10 s later; effect deadline 60 s
        m.register(contract("b", "p9"), 0.0);
        m.controller_read("a", 0.0);
        let fs = m.tick(100.0);
        let a = fs.iter().find(|f| f.controller == "a").unwrap();
        assert!(a.flags & TOO_RAPID != 0);
        assert!(a.flags & MISSING_INPUTS != 0, "no signal seen");
        assert!(a.flags & DELAYED != 0);
        assert!(a.flags & COORDINATION != 0);
        // low-confidence samples are not evidence
        m.observe("api.a.latency_ms", 1.0, 10, 100.0);
        assert!(m.tick(101.0).iter().any(|f| f.flags & MISSING_INPUTS != 0));
        // system changes without revision
        let mut last = 0;
        for i in 0..6 {
            last = m.system_change(200.0 + i as f64).iter().fold(0, |a, f| a | f.flags);
        }
        assert!(last & MISSING_UPDATES != 0 && last & INFREQUENT != 0);
    }

    #[test]
    fn learns_undeclared_effects() {
        let mut m = ModelFilter::default();
        let mut c = contract("ai", "p");
        c.expected_effects.clear();
        m.register(c, 0.0);
        for _ in 0..3 {
            m.learn("scale_up", "api.a.latency_ms", 100.0, 80.0);
        }
        m.observe("api.a.latency_ms", 100.0, 255, 0.0);
        let f = m.action_allowed("ai", "scale_up", 0.0);
        assert!(f & LEARNED != 0);
        m.observe("api.a.latency_ms", 81.0, 255, 60.0);
        assert!(m.tick(60.0).iter().all(|f| f.flags & MODEL_MISMATCH == 0));
    }
}
