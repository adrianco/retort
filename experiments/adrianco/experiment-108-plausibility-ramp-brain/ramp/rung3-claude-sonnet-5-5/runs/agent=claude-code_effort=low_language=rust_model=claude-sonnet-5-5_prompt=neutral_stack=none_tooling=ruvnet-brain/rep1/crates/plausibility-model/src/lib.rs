//! Model filter (ADR 15): per-controller expected-vs-observed effect with verdict-weighted values,
//! prediction-error trend by CUSUM (the ADR 14 detector from `plausibility-memory`), and the model hazards.
use plausibility_control::{ActionSpec, Contract};
use plausibility_memory::{Cusum, Drift};
use std::collections::HashMap;

pub const MF_MISMATCH: u16 = 1 << 0;
pub const MF_MISSING_INPUTS: u16 = 1 << 1;
pub const MF_MISSING_UPDATES: u16 = 1 << 2;
pub const MF_TOO_RAPID: u16 = 1 << 3;
pub const MF_INFREQUENT: u16 = 1 << 4;
pub const MF_DELAYED: u16 = 1 << 5;
pub const MF_COORDINATION: u16 = 1 << 6;
pub const MF_DEGRADATION: u16 = 1 << 7;

pub fn flag_names(f: u16) -> Vec<&'static str> {
    const N: [&str; 8] = ["mismatch", "missing_inputs", "missing_updates", "too_rapid", "infrequent", "delayed", "coordination", "degradation"];
    (0..8).filter(|i| f & (1 << i) != 0).map(|i| N[i]).collect()
}

#[derive(Clone, Debug)]
struct Pending { action: String, t_ms: u64, deadline_ms: u64, signal: String, direction: f64, magnitude: f64, baseline: Option<f64>, learned: bool }

#[derive(Clone, Debug, Default)]
struct Reading { value: f64, confidence: u8, t_ms: u64 }

struct Ctl {
    contract: Contract,
    readings: HashMap<String, Reading>,
    pending: Vec<Pending>,
    err: Cusum,
    mismatch: bool,
    degraded: bool,
    changes: Vec<u64>,
    updates: Vec<u64>,
    last_error: f64,
}

/// Tunables; defaults recorded in SPEC.md section 9.
#[derive(Clone, Debug)]
pub struct ModelConfig {
    /// Allowed change in a controller's model (version updates) inside one effect deadline before TOO_RAPID.
    pub max_updates_per_deadline: usize,
    /// System changes tolerated since the last model update before MISSING_UPDATES / INFREQUENT.
    pub grace_ms: u64,
    pub infrequent_changes: usize,
    /// Fraction of expected magnitude below which an effect counts as missing.
    pub min_effect_ratio: f64,
}
impl Default for ModelConfig {
    fn default() -> Self { ModelConfig { max_updates_per_deadline: 2, grace_ms: 60_000, infrequent_changes: 5, min_effect_ratio: 0.5 } }
}

pub struct ModelFilter {
    cfg: ModelConfig,
    ctls: HashMap<String, Ctl>,
    /// Versions per target, for coordination.
    versions: HashMap<String, HashMap<String, String>>,
}

impl ModelFilter {
    pub fn new(cfg: ModelConfig) -> Self { ModelFilter { cfg, ctls: HashMap::new(), versions: HashMap::new() } }

    pub fn register(&mut self, c: Contract) -> Result<(), String> {
        c.validate()?;
        let id = c.controller.id.clone();
        for a in &c.actions {
            self.versions.entry(a.target.clone()).or_default().insert(id.clone(), c.controller.version.clone());
        }
        self.ctls.insert(id, Ctl { contract: c, readings: HashMap::new(), pending: vec![], err: Cusum::new(0, 0.5, 4.0, 0.25),
            mismatch: false, degraded: false, changes: vec![], updates: vec![], last_error: 0.0 });
        Ok(())
    }

    /// Verdict-weighted reading: values below the contract's minimum confidence are excluded.
    pub fn observe(&mut self, controller: &str, signal: &str, value: f64, confidence: u8, t_ms: u64) -> bool {
        let Some(c) = self.ctls.get_mut(controller) else { return false };
        let min = c.contract.signals.iter().find(|s| s.name == signal).map(|s| s.min_confidence).unwrap_or(0);
        if confidence < min || !value.is_finite() { return false; }
        c.readings.insert(signal.to_string(), Reading { value, confidence, t_ms });
        true
    }

    /// The control filter allowed `action`: remember the expected effect and the baseline.
    pub fn action_allowed(&mut self, controller: &str, action: &str, t_ms: u64) {
        let Some(c) = self.ctls.get_mut(controller) else { return };
        let Some(a): Option<&ActionSpec> = c.contract.actions.iter().find(|a| a.name == action) else { return };
        let Some(e) = &a.expected_effect else { return };
        let baseline = c.readings.get(&e.signal).map(|r| r.value);
        c.pending.push(Pending { action: action.into(), t_ms, deadline_ms: e.deadline_ms, signal: e.signal.clone(),
            direction: if e.direction == "up" { 1.0 } else { -1.0 }, magnitude: e.magnitude, baseline, learned: e.learned });
    }

    /// A deploy or topology change in the system.
    pub fn system_change(&mut self, controller: &str, t_ms: u64) {
        if let Some(c) = self.ctls.get_mut(controller) { c.changes.push(t_ms); }
    }
    /// The controller's model (prompt, runbook, configuration) was updated.
    pub fn model_update(&mut self, controller: &str, version: &str, t_ms: u64) {
        let Some(c) = self.ctls.get_mut(controller) else { return };
        c.updates.push(t_ms);
        c.contract.controller.version = version.to_string();
        for a in c.contract.actions.clone() {
            self.versions.entry(a.target).or_default().insert(controller.to_string(), version.to_string());
        }
    }

    /// Resolve effects whose deadline has passed, update the CUSUM, and return the model flags.
    pub fn evaluate(&mut self, controller: &str, now_ms: u64) -> u16 {
        let cfg = self.cfg.clone();
        let mut f = 0u16;
        let versions = self.versions.clone();
        let Some(c) = self.ctls.get_mut(controller) else { return 0 };
        // prediction error
        let (due, rest): (Vec<Pending>, Vec<Pending>) = c.pending.drain(..).partition(|p| now_ms >= p.t_ms + p.deadline_ms);
        c.pending = rest;
        for p in due {
            let cur = c.readings.get(&p.signal).filter(|r| r.t_ms >= p.t_ms).map(|r| r.value);
            match (p.baseline, cur) {
                (Some(b), Some(v)) => {
                    let observed = (v - b) * p.direction; // positive = moved the expected way
                    let rel = if p.magnitude != 0.0 { observed / p.magnitude.abs() } else { observed };
                    let err = (1.0 - rel).max(0.0); // 0 = as expected, 1 = no effect, >1 = wrong way
                    c.last_error = err;
                    if rel < cfg.min_effect_ratio { c.mismatch = true; }
                    if c.err.update(err) { c.degraded = true; }
                    let _ = p.learned;
                }
                _ => { c.mismatch = true; if c.err.update(1.0) { c.degraded = true; } }
            }
        }
        if c.mismatch { f |= MF_MISMATCH; }
        if c.degraded { f |= MF_DEGRADATION; }
        // missing inputs / delayed
        for s in &c.contract.signals {
            match c.readings.get(&s.name) {
                None => f |= MF_MISSING_INPUTS,
                Some(r) => {
                    if r.confidence < s.min_confidence { f |= MF_MISSING_INPUTS; }
                    if s.time_constant_ms.map_or(false, |tc| now_ms.saturating_sub(r.t_ms) > tc) { f |= MF_DELAYED; }
                }
            }
        }
        // updates vs system changes
        let last_update = c.updates.last().copied();
        let since: Vec<&u64> = c.changes.iter().filter(|t| last_update.map_or(true, |u| **t > u)).collect();
        if since.iter().any(|t| now_ms.saturating_sub(**t) > cfg.grace_ms) { f |= MF_MISSING_UPDATES; }
        if since.len() >= cfg.infrequent_changes { f |= MF_INFREQUENT; }
        let window = c.contract.actions.iter().filter_map(|a| a.expected_effect.as_ref().map(|e| e.deadline_ms)).max().unwrap_or(60_000);
        if c.updates.iter().filter(|t| now_ms.saturating_sub(**t) <= window).count() > cfg.max_updates_per_deadline { f |= MF_TOO_RAPID; }
        // coordination: controllers of one target with different versions
        for a in &c.contract.actions {
            if let Some(m) = versions.get(&a.target) {
                if m.values().any(|v| v != &c.contract.controller.version) { f |= MF_COORDINATION; }
            }
        }
        f
    }

    pub fn prediction_error(&self, controller: &str) -> Option<f64> { self.ctls.get(controller).map(|c| c.last_error) }
}
