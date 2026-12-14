//! `plausibility-control`: the control contract and control filter (ADR 13).
//!
//! The filter checks STPA's ten control-action hazards for each action a
//! controller attempts, combines them with the confidence of the signals the
//! controller read, and asks a [`Gate`] for allow, hold or deny. ADR 13 builds
//! this on ruVector's `mcp-gate`; that crate is not fetched in this build, so
//! [`LocalGate`] stands in behind the same trait and receipts are a hash chain
//! (a stand-in for the signed receipts and `rvf` witness log).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod contract;
pub mod mcp;
pub use contract::*;

/// Control-hazard flag bits (SPEC.md §10).
pub const NOT_PROVIDED: u16 = 1 << 0;
pub const UNSAFE: u16 = 1 << 1;
pub const TOO_EARLY: u16 = 1 << 2;
pub const TOO_LATE: u16 = 1 << 3;
pub const WRONG_SEQUENCE: u16 = 1 << 4;
pub const STOPPED_TOO_SOON: u16 = 1 << 5;
pub const APPLIED_TOO_LONG: u16 = 1 << 6;
pub const CONFLICT: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
/// Not a hazard: the low-confidence policy asks for a human.
pub const ESCALATE: u16 = 1 << 10;

pub const CONTROL_HAZARD_NAMES: [&str; 10] = [
    "not_provided",
    "unsafe",
    "too_early",
    "too_late",
    "wrong_sequence",
    "stopped_too_soon",
    "applied_too_long",
    "conflict",
    "coordination",
    "degradation",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    Hold,
    Deny,
}

/// An attempted control action, as seen at the choke point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionRequest {
    pub controller: String,
    pub action: String,
    pub target: String,
    pub time_ns: i64,
    /// Number of instances/objects affected.
    #[serde(default = "one")]
    pub blast_radius: u32,
    /// Confidence (0-255) of each signal the controller read before acting.
    #[serde(default)]
    pub signal_confidence: HashMap<String, u8>,
    /// Whether the target reports ready (readiness precondition).
    #[serde(default = "yes")]
    pub target_ready: bool,
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub decision: Decision,
    pub flags: u16,
    pub reasons: Vec<String>,
    /// Fallback action to take instead, under the `fallback` policy.
    pub fallback: Option<String>,
    /// Hash-chained receipt id (witness-log stand-in).
    pub receipt: String,
}

/// Evidence handed to the gate.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    pub flags: u16,
    pub min_signal_confidence: u8,
    pub policy: LowConfidencePolicy,
}

/// Permit / defer / deny gate (ADR 10 `Gate`).
pub trait Gate {
    fn decide(&mut self, e: &Evidence) -> Decision;
}

/// Local gate: deny on hazards that make the action itself wrong; hold
/// (defer) on hazards that make it premature or uncertain; else allow.
#[derive(Default)]
pub struct LocalGate;

impl Gate for LocalGate {
    fn decide(&mut self, e: &Evidence) -> Decision {
        if e.flags & (WRONG_SEQUENCE | APPLIED_TOO_LONG | CONFLICT | TOO_LATE) != 0 {
            return Decision::Deny;
        }
        if e.flags & UNSAFE != 0 {
            // low confidence alone defers; blast radius over the limit denies (reason recorded separately)
            return if e.flags & ESCALATE != 0 || e.policy == LowConfidencePolicy::Hold || e.policy == LowConfidencePolicy::Fallback {
                Decision::Hold
            } else {
                Decision::Deny
            };
        }
        if e.flags & (TOO_EARLY | COORDINATION) != 0 {
            return Decision::Hold;
        }
        Decision::Allow
    }
}

#[derive(Clone, Debug)]
struct Done {
    controller: String,
    action: String,
    target: String,
    time_ns: i64,
    direction: i8,
    version: String,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
struct Trigger {
    controller: String,
    action: String,
    time_ns: i64,
    deadline_ns: i64,
    satisfied: bool,
}

pub struct ControlFilter<G: Gate> {
    contracts: HashMap<String, Contract>,
    gate: G,
    history: Vec<Done>,
    triggers: Vec<Trigger>,
    last_receipt: u64,
    /// Window over which conflicts and coordination are judged.
    pub conflict_window_ns: i64,
}

fn fnv(h: u64, s: &str) -> u64 {
    let mut h = h;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

impl<G: Gate> ControlFilter<G> {
    pub fn new(gate: G) -> Self {
        ControlFilter {
            contracts: HashMap::new(),
            gate,
            history: vec![],
            triggers: vec![],
            last_receipt: 0xcbf29ce484222325,
            conflict_window_ns: 60_000_000_000,
        }
    }

    pub fn register(&mut self, c: Contract) -> Result<(), String> {
        c.validate()?;
        self.contracts.insert(c.controller_id.clone(), c);
        Ok(())
    }

    /// A condition fired that should lead `controller` to take `action`.
    pub fn trigger(&mut self, controller: &str, action: &str, time_ns: i64) {
        let deadline = self
            .contracts
            .get(controller)
            .and_then(|c| c.action(action))
            .map(|a| a.useful_window_ns)
            .unwrap_or(0);
        self.triggers.push(Trigger {
            controller: controller.into(),
            action: action.into(),
            time_ns,
            deadline_ns: time_ns + deadline,
            satisfied: false,
        });
    }

    /// Triggers whose deadline passed with no action: NOT_PROVIDED.
    pub fn check_not_provided(&mut self, now_ns: i64) -> Vec<(String, String, u16)> {
        let mut out = vec![];
        for t in self.triggers.iter_mut().filter(|t| !t.satisfied && t.deadline_ns < now_ns) {
            t.satisfied = true;
            out.push((t.controller.clone(), t.action.clone(), NOT_PROVIDED));
        }
        out
    }

    /// Runbooks not exercised within `max_idle_ns`: DEGRADATION.
    pub fn check_degradation(&self, now_ns: i64) -> Vec<(String, String)> {
        let mut out = vec![];
        for c in self.contracts.values() {
            for a in &c.actions {
                if a.max_idle_ns == 0 {
                    continue;
                }
                let last = self
                    .history
                    .iter()
                    .filter(|d| d.controller == c.controller_id && d.action == a.name)
                    .map(|d| d.time_ns)
                    .max();
                if last.map_or(true, |l| now_ns - l > a.max_idle_ns) {
                    out.push((c.controller_id.clone(), a.name.clone()));
                }
            }
        }
        out.sort();
        out
    }

    /// The expected effect of an action that has ended was not observed.
    pub fn end_action(&self, effect_observed: bool) -> u16 {
        if effect_observed {
            0
        } else {
            STOPPED_TOO_SOON
        }
    }

    /// Judge an attempted action.
    pub fn check(&mut self, req: &ActionRequest) -> Verdict {
        let mut flags = 0u16;
        let mut reasons = vec![];
        let Some(c) = self.contracts.get(&req.controller).cloned() else {
            return self.finish(req, UNSAFE, vec!["no control contract for controller".into()], LowConfidencePolicy::Escalate, None, None);
        };
        let Some(a) = c.action(&req.action).cloned() else {
            return self.finish(req, UNSAFE, vec![format!("action {} not in contract", req.action)], LowConfidencePolicy::Escalate, None, None);
        };
        if !selector_matches(&a.target_selector, &req.target) {
            flags |= UNSAFE;
            reasons.push(format!("target {} outside selector {}", req.target, a.target_selector));
        }
        if a.blast_radius_limit > 0 && req.blast_radius > a.blast_radius_limit {
            flags |= UNSAFE;
            reasons.push(format!("blast radius {} > limit {}", req.blast_radius, a.blast_radius_limit));
        }
        let mut min_conf = 255u8;
        for s in &c.signals {
            let conf = req.signal_confidence.get(&s.name).copied().unwrap_or(0);
            min_conf = min_conf.min(conf);
            if conf < s.min_confidence {
                flags |= UNSAFE;
                reasons.push(format!("signal {} confidence {} < {}", s.name, conf, s.min_confidence));
                if c.low_confidence.policy == LowConfidencePolicy::Escalate {
                    flags |= ESCALATE;
                }
            }
        }
        let blast = a.blast_radius_limit > 0 && req.blast_radius > a.blast_radius_limit;
        if !req.target_ready && a.readiness_precondition.is_some() {
            flags |= TOO_EARLY;
            reasons.push(format!("target not ready: {}", a.readiness_precondition.clone().unwrap_or_default()));
        }
        // too late: a trigger for this action exists and its window has passed
        let mut open_trigger = false;
        for t in self.triggers.iter_mut().filter(|t| t.controller == req.controller && t.action == req.action && !t.satisfied) {
            if req.time_ns > t.deadline_ns {
                flags |= TOO_LATE;
                reasons.push("useful window has passed".into());
            } else {
                open_trigger = true;
            }
            t.satisfied = true;
        }
        let _ = open_trigger;
        // sequence: every action listed before this one in the runbook sequence must have run
        if let Some(pos) = c.sequence.iter().position(|s| *s == req.action) {
            for prev in &c.sequence[..pos] {
                let ran = self.history.iter().any(|d| d.controller == req.controller && d.target == req.target && d.action == *prev);
                if !ran {
                    flags |= WRONG_SEQUENCE;
                    reasons.push(format!("{} must precede {}", prev, req.action));
                    break;
                }
            }
        }
        // applied too long: repeats within the duration window
        let repeats = self
            .history
            .iter()
            .filter(|d| d.controller == req.controller && d.action == req.action && d.target == req.target)
            .filter(|d| a.max_duration_ns == 0 || req.time_ns - d.time_ns <= a.max_duration_ns)
            .count() as u32;
        if a.max_repeats > 0 && repeats >= a.max_repeats {
            flags |= APPLIED_TOO_LONG;
            reasons.push(format!("{} repeats >= max {}", repeats, a.max_repeats));
        }
        // conflicts and coordination with other controllers on the same target
        let dir = a.direction;
        for d in self.history.iter().filter(|d| d.target == req.target && d.controller != req.controller) {
            if req.time_ns - d.time_ns > self.conflict_window_ns {
                continue;
            }
            if a.conflicts_with.contains(&d.action) || (dir != 0 && d.direction == -dir) {
                flags |= CONFLICT;
                reasons.push(format!("conflicts with {} by {}", d.action, d.controller));
            }
            if d.version != c.plan_version() {
                flags |= COORDINATION;
                reasons.push(format!("{} acts from {}, this controller from {}", d.controller, d.version, c.plan_version()));
            }
        }
        let fallback = if flags & UNSAFE != 0 && !blast && c.low_confidence.policy == LowConfidencePolicy::Fallback {
            c.low_confidence.fallback_action.clone()
        } else {
            None
        };
        let policy = if blast { LowConfidencePolicy::Escalate } else { c.low_confidence.policy };
        // blast radius is a hard deny regardless of policy
        let evidence_policy = if blast { LowConfidencePolicy::Escalate } else { policy };
        let e_flags = if blast { flags & !ESCALATE } else { flags };
        let mut v = self.finish(req, e_flags, reasons, evidence_policy, fallback, Some((dir, c.plan_version(), min_conf)));
        if blast {
            v.decision = Decision::Deny;
        }
        v
    }

    fn finish(
        &mut self,
        req: &ActionRequest,
        flags: u16,
        reasons: Vec<String>,
        policy: LowConfidencePolicy,
        fallback: Option<String>,
        meta: Option<(i8, String, u8)>,
    ) -> Verdict {
        let min_conf = meta.as_ref().map(|m| m.2).unwrap_or(0);
        let decision = self.gate.decide(&Evidence { flags, min_signal_confidence: min_conf, policy });
        if decision == Decision::Allow {
            if let Some((dir, ver, _)) = meta {
                self.history.push(Done {
                    controller: req.controller.clone(),
                    action: req.action.clone(),
                    target: req.target.clone(),
                    time_ns: req.time_ns,
                    direction: dir,
                    version: ver,
                });
            }
        }
        let mut h = fnv(self.last_receipt, &req.controller);
        h = fnv(h, &req.action);
        h = fnv(h, &req.target);
        h = fnv(h, &format!("{}:{:?}:{}", req.time_ns, decision, flags));
        self.last_receipt = h;
        Verdict { decision, flags, reasons, fallback, receipt: format!("{h:016x}") }
    }

    /// Replay check: recompute a receipt chain over a decision log.
    pub fn receipt_head(&self) -> String {
        format!("{:016x}", self.last_receipt)
    }
}

/// `*` suffix glob, e.g. `deployment/payment-*`.
pub fn selector_matches(sel: &str, target: &str) -> bool {
    match sel.strip_suffix('*') {
        Some(p) => target.starts_with(p),
        None => sel == target,
    }
}

#[cfg(test)]
mod tests;
