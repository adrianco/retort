//! `plausibility-model`: the model filter (ADR 15).
//!
//! A controller's process model cannot be read directly, so this filter
//! watches proxies: expected effect versus observed (from the control
//! contract, or learned from action/outcome pairs), the confidence of the
//! signals the contract names, and version and update-rate checks.
//! Observations are verdict-weighted: samples below `min_confidence` are
//! ignored. Prediction-error trend uses the ADR 14 CUSUM.

use plausibility_control::{Contract, ExpectedEffect};
use plausibility_memory::{Cusum, Drift};
use std::collections::{BTreeMap, HashMap};

pub const MISMATCH: u16 = 1 << 0;
pub const MISSING_INPUTS: u16 = 1 << 1;
pub const MISSING_UPDATES: u16 = 1 << 2;
pub const TOO_RAPID: u16 = 1 << 3;
pub const INFREQUENT: u16 = 1 << 4;
pub const DELAYED: u16 = 1 << 5;
pub const COORDINATION: u16 = 1 << 6;
pub const DEGRADATION: u16 = 1 << 7;

pub const MODEL_HAZARD_NAMES: [&str; 8] = [
    "mismatch",
    "missing_inputs",
    "missing_updates",
    "too_rapid",
    "infrequent",
    "delayed",
    "coordination",
    "degradation",
];

#[derive(Clone, Debug, PartialEq)]
pub struct ModelVerdict {
    pub controller: String,
    pub flags: u16,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug)]
struct Pending {
    controller: String,
    action: String,
    effect: Option<ExpectedEffect>,
    signal: String,
    baseline: f64,
    due_ns: i64,
}

#[derive(Clone, Debug, Default)]
struct ControllerState {
    revisions: Vec<i64>,
    last_read_ns: Option<i64>,
    error: Cusum,
    mismatches: u32,
}

pub struct ModelFilter {
    contracts: HashMap<String, Contract>,
    state: HashMap<String, ControllerState>,
    latest: HashMap<String, (i64, f64, u8)>,
    pending: Vec<Pending>,
    system_changes: Vec<i64>,
    /// Learned (direction, magnitude) samples per (controller, action, signal).
    outcomes: BTreeMap<(String, String), Vec<f64>>,
    pub min_confidence: u8,
    pub infrequent_changes: usize,
    pub learn_after: usize,
    /// Signal to watch for actions without a declared effect.
    pub learn_signal: HashMap<String, String>,
    pub default_deadline_ns: i64,
}

impl Default for ModelFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelFilter {
    pub fn new() -> Self {
        ModelFilter {
            contracts: HashMap::new(),
            state: HashMap::new(),
            latest: HashMap::new(),
            pending: vec![],
            system_changes: vec![],
            outcomes: BTreeMap::new(),
            min_confidence: 128,
            infrequent_changes: 5,
            learn_after: 3,
            learn_signal: HashMap::new(),
            default_deadline_ns: 60_000_000_000,
        }
    }

    /// Register or revise a contract (a revision is a model update).
    pub fn register(&mut self, c: Contract, now_ns: i64) {
        let st = self.state.entry(c.controller_id.clone()).or_insert_with(|| ControllerState {
            error: Cusum::new(3, 100, 1500),
            ..Default::default()
        });
        st.revisions.push(now_ns);
        self.contracts.insert(c.controller_id.clone(), c);
    }

    /// A deploy, topology change or similar system event.
    pub fn system_change(&mut self, time_ns: i64) {
        self.system_changes.push(time_ns);
    }

    /// A signal sample with its plausibility confidence.
    pub fn observe(&mut self, signal: &str, time_ns: i64, value: f64, confidence: u8) {
        if confidence >= self.min_confidence && value.is_finite() {
            self.latest.insert(signal.to_string(), (time_ns, value, confidence));
        } else {
            // keep the time/value but record the low confidence
            let e = self.latest.entry(signal.to_string()).or_insert((time_ns, f64::NAN, confidence));
            e.2 = confidence;
        }
    }

    /// The controller read its inputs at `time_ns`.
    pub fn controller_read(&mut self, controller: &str, time_ns: i64) {
        if let Some(s) = self.state.get_mut(controller) {
            s.last_read_ns = Some(time_ns);
        }
    }

    fn trusted(&self, signal: &str) -> Option<f64> {
        self.latest.get(signal).filter(|(_, v, c)| *c >= self.min_confidence && v.is_finite()).map(|x| x.1)
    }

    /// The expected effect of an action: declared, else learned (marked learned).
    pub fn expected_effect(&self, controller: &str, action: &str) -> Option<ExpectedEffect> {
        let c = self.contracts.get(controller)?;
        if let Some(e) = c.action(action).and_then(|a| a.expected_effect.clone()) {
            return Some(e);
        }
        let obs = self.outcomes.get(&(controller.to_string(), action.to_string()))?;
        if obs.len() < self.learn_after {
            return None;
        }
        let mean = obs.iter().sum::<f64>() / obs.len() as f64;
        Some(ExpectedEffect {
            signal: self.learn_signal.get(controller)?.clone(),
            direction: if mean > 0.02 { 1 } else if mean < -0.02 { -1 } else { 0 },
            magnitude: mean.abs(),
            deadline_ns: self.default_deadline_ns,
            learned: true,
        })
    }

    /// An action the control filter allowed.
    pub fn action_allowed(&mut self, controller: &str, action: &str, time_ns: i64) {
        let effect = self.expected_effect(controller, action);
        let signal = match &effect {
            Some(e) => e.signal.clone(),
            None => match self.learn_signal.get(controller) {
                Some(s) => s.clone(),
                None => return,
            },
        };
        let Some(baseline) = self.trusted(&signal) else { return };
        let due = time_ns + effect.as_ref().map(|e| e.deadline_ns).unwrap_or(self.default_deadline_ns);
        self.pending.push(Pending { controller: controller.into(), action: action.into(), effect, signal, baseline, due_ns: due });
    }

    /// Evaluate due expectations and the controller-level checks.
    pub fn tick(&mut self, now_ns: i64) -> Vec<ModelVerdict> {
        let mut flags: BTreeMap<String, (u16, Vec<String>)> = BTreeMap::new();
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending).into_iter().partition(|p| p.due_ns <= now_ns);
        self.pending = rest;
        for p in due {
            let Some(now_v) = self.trusted(&p.signal) else {
                self.pending.push(Pending { due_ns: now_ns + 1_000_000_000, ..p });
                continue;
            };
            let rel = if p.baseline.abs() > 1e-12 { (now_v - p.baseline) / p.baseline.abs() } else { 0.0 };
            let entry = flags.entry(p.controller.clone()).or_default();
            match &p.effect {
                Some(e) => {
                    let expected = e.direction as f64 * e.magnitude;
                    let err = (rel - expected).abs();
                    let moved_right = if e.direction == 0 { rel.abs() <= e.magnitude.max(0.05) } else { rel * e.direction as f64 >= e.magnitude * 0.25 };
                    let st = self.state.get_mut(&p.controller).unwrap();
                    st.error.observe((err * 1000.0) as i64);
                    if !moved_right {
                        st.mismatches += 1;
                        entry.0 |= MISMATCH;
                        entry.1.push(format!(
                            "{}: expected {} {:+.0}% within deadline{}, observed {:+.1}%",
                            p.action,
                            e.signal,
                            expected * 100.0,
                            if e.learned { " (learned)" } else { "" },
                            rel * 100.0
                        ));
                    }
                }
                None => self.outcomes.entry((p.controller.clone(), p.action.clone())).or_default().push(rel),
            }
        }
        let ids: Vec<String> = self.contracts.keys().cloned().collect();
        for id in ids {
            let c = &self.contracts[&id];
            let st = &self.state[&id];
            let e = flags.entry(id.clone()).or_default();
            for s in &c.signals {
                match self.latest.get(&s.name) {
                    None => {
                        e.0 |= MISSING_INPUTS;
                        e.1.push(format!("input {} absent", s.name));
                    }
                    Some((_, _, conf)) if *conf < s.min_confidence => {
                        e.0 |= MISSING_INPUTS;
                        e.1.push(format!("input {} confidence {}", s.name, conf));
                    }
                    _ => {}
                }
            }
            let last_rev = *st.revisions.last().unwrap_or(&i64::MIN);
            let changes_since = self.system_changes.iter().filter(|t| **t > last_rev).count();
            let tc = c.time_constant_ns.max(1);
            if self.system_changes.iter().any(|t| *t > last_rev && now_ns - *t > tc) {
                e.0 |= MISSING_UPDATES;
                e.1.push("system changed and the model was not revised".into());
            }
            if changes_since > self.infrequent_changes {
                e.0 |= INFREQUENT;
                e.1.push(format!("{changes_since} system changes since last revision"));
            }
            let max_deadline = c.actions.iter().filter_map(|a| a.expected_effect.as_ref()).map(|x| x.deadline_ns).max().unwrap_or(0);
            if st.revisions.windows(2).any(|w| w[1] - w[0] < max_deadline) {
                e.0 |= TOO_RAPID;
                e.1.push("revised faster than its effects can be seen".into());
            }
            if let Some(r) = st.last_read_ns {
                if c.time_constant_ns > 0 && now_ns - r > c.time_constant_ns {
                    e.0 |= DELAYED;
                    e.1.push("controller's view lags more than its time constant".into());
                }
            }
            if st.error.alarm() {
                e.0 |= DEGRADATION;
                e.1.push("prediction error trending up".into());
            }
            // coordination: controllers sharing a target selector with different plan versions
            for (oid, o) in &self.contracts {
                if *oid == id {
                    continue;
                }
                let shared = c.actions.iter().any(|a| o.actions.iter().any(|b| b.target_selector == a.target_selector));
                if shared && o.plan_version != c.plan_version {
                    e.0 |= COORDINATION;
                    e.1.push(format!("{} works from {}, {} from {}", id, c.plan_version, oid, o.plan_version));
                }
            }
        }
        flags.into_iter().map(|(controller, (flags, reasons))| ModelVerdict { controller, flags, reasons }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: i64 = 1_000_000_000;

    fn autoscaler(plan: &str, with_effect: bool) -> Contract {
        let mut v = json!({
            "schema_version": 1, "controller_id": "autoscaler", "kind": "automated",
            "version": "1", "plan_version": plan, "time_constant_ns": 30 * S,
            "signals": [{"name": "payment.latency_ms", "min_confidence": 128}],
            "actions": [{"name": "scale_up", "target_selector": "deployment/payment",
                         "expected_effect": {"signal": "payment.latency_ms", "direction": -1, "magnitude": 0.2, "deadline_ns": 60 * S}}]
        });
        if !with_effect {
            v["actions"][0].as_object_mut().unwrap().remove("expected_effect");
        }
        Contract::from_json(&v.to_string()).unwrap()
    }

    fn get(v: &[ModelVerdict], c: &str) -> u16 {
        v.iter().find(|x| x.controller == c).map(|x| x.flags).unwrap_or(0)
    }

    #[test]
    fn wrong_bottleneck_is_a_model_mismatch_then_degradation() {
        // The autoscaler believes payment latency is CPU-bound; it is really the database.
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", true), 0);
        let mut t = 0;
        let mut last = vec![];
        for round in 0..10 {
            m.observe("payment.latency_ms", t, 400.0, 255);
            m.controller_read("autoscaler", t);
            m.action_allowed("autoscaler", "scale_up", t);
            t += 61 * S;
            // scaling did not help, and latency keeps climbing
            m.observe("payment.latency_ms", t, 400.0 * (1.0 + 0.1 * round as f64), 255);
            m.controller_read("autoscaler", t);
            last = m.tick(t);
            assert_ne!(get(&last, "autoscaler") & MISMATCH, 0);
        }
        assert_ne!(get(&last, "autoscaler") & DEGRADATION, 0);
        assert!(last[0].reasons.iter().any(|r| r.contains("expected payment.latency_ms -20%")));
    }

    #[test]
    fn correct_model_is_not_flagged() {
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", true), 0);
        m.observe("payment.latency_ms", 0, 400.0, 255);
        m.controller_read("autoscaler", 0);
        m.action_allowed("autoscaler", "scale_up", 0);
        m.observe("payment.latency_ms", 61 * S, 300.0, 255);
        m.controller_read("autoscaler", 61 * S);
        assert_eq!(get(&m.tick(61 * S), "autoscaler"), 0);
    }

    #[test]
    fn low_confidence_samples_are_excluded_and_reported() {
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", true), 0);
        m.observe("payment.latency_ms", 0, 400.0, 255);
        m.action_allowed("autoscaler", "scale_up", 0);
        // a zeroed, implausible reading must not count as "latency dropped"
        m.observe("payment.latency_ms", 61 * S, 0.0, 10);
        let v = m.tick(61 * S);
        assert_eq!(get(&v, "autoscaler") & MISMATCH, 0);
        assert_ne!(get(&v, "autoscaler") & MISSING_INPUTS, 0);
    }

    #[test]
    fn missing_updates_infrequent_too_rapid_delayed() {
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", true), 0);
        m.observe("payment.latency_ms", 0, 1.0, 255);
        m.controller_read("autoscaler", 0);
        for i in 1..=6 {
            m.system_change(i * S);
        }
        let f = get(&m.tick(100 * S), "autoscaler");
        assert_ne!(f & MISSING_UPDATES, 0);
        assert_ne!(f & INFREQUENT, 0);
        assert_ne!(f & DELAYED, 0);
        assert_eq!(f & TOO_RAPID, 0);
        m.register(autoscaler("v2", true), 110 * S);
        m.register(autoscaler("v3", true), 120 * S);
        m.controller_read("autoscaler", 120 * S);
        let f = get(&m.tick(121 * S), "autoscaler");
        assert_ne!(f & TOO_RAPID, 0);
        assert_eq!(f & (MISSING_UPDATES | INFREQUENT | DELAYED), 0);
    }

    #[test]
    fn coordination_between_controllers_of_one_target() {
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", true), 0);
        let mut other = autoscaler("v2", true);
        other.controller_id = "ai-sre".into();
        m.register(other, 0);
        let v = m.tick(0);
        assert_ne!(get(&v, "autoscaler") & COORDINATION, 0);
        assert_ne!(get(&v, "ai-sre") & COORDINATION, 0);
    }

    #[test]
    fn learns_undeclared_effects() {
        let mut m = ModelFilter::new();
        m.register(autoscaler("v1", false), 0);
        m.learn_signal.insert("autoscaler".into(), "payment.latency_ms".into());
        let mut t = 0;
        for _ in 0..3 {
            m.observe("payment.latency_ms", t, 400.0, 255);
            m.action_allowed("autoscaler", "scale_up", t);
            t += 61 * S;
            m.observe("payment.latency_ms", t, 300.0, 255);
            m.tick(t);
        }
        let e = m.expected_effect("autoscaler", "scale_up").unwrap();
        assert!(e.learned);
        assert_eq!(e.direction, -1);
        assert!((e.magnitude - 0.25).abs() < 1e-9);
    }
}
