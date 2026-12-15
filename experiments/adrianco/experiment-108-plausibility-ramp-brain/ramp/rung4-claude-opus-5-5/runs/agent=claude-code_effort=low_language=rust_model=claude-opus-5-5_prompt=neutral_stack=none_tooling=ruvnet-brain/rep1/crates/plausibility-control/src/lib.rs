//! `plausibility-control`: the control filter (ADR 13).
//!
//! Every action a controller attempts is mapped to an action in its
//! [`ControlContract`] and checked for STPA's ten control-action hazards.
//! The flags and the confidence of the signals the controller read are the
//! evidence for the gate: [`CognitumGate`] builds the controller → signal →
//! target feedback graph in ruVector's `cognitum-gate-kernel` tile, checks
//! that every feedback path is trustworthy (graph connectivity) and folds
//! the result into the kernel's e-value evidence accumulator. Gate decisions
//! (permit, defer, deny) map to allow, hold and deny and carry a receipt.
//! [`McpProxy`] fronts an agent's MCP `tools/call` requests with the filter.

pub mod contract;
pub use contract::*;

use cognitum_gate_kernel::delta::{Delta, Observation};
use cognitum_gate_kernel::TileState;
use serde::Serialize;
use std::collections::HashMap;

// Control-hazard flag bits (same positions/penalties as the verdict format).
pub const NOT_PROVIDED: u16 = 1 << 0;
pub const UNSAFE: u16 = 1 << 1;
pub const TOO_EARLY: u16 = 1 << 2;
pub const TOO_LATE: u16 = 1 << 3;
pub const WRONG_SEQUENCE: u16 = 1 << 4;
pub const STOPPED_TOO_SOON: u16 = 1 << 5;
pub const APPLIED_TOO_LONG: u16 = 1 << 6;
pub const CONFLICTS: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
pub const UNCHECKED: u16 = 1 << 10;

pub const CONTROL_FLAG_NAMES: [&str; 11] = [
    "not_provided", "unsafe", "too_early", "too_late", "wrong_sequence", "stopped_too_soon",
    "applied_too_long", "conflicts", "coordination", "degradation", "unchecked",
];

/// Flags that make the gate deny outright.
pub const DENY_MASK: u16 = UNSAFE | CONFLICTS | APPLIED_TOO_LONG | WRONG_SEQUENCE;
/// Flags that make the gate hold (defer) the action.
pub const HOLD_MASK: u16 = TOO_EARLY | COORDINATION | DEGRADATION | UNCHECKED;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GateDecision {
    Permit,
    Defer,
    Deny,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Allow,
    Hold,
    Deny,
}

impl From<GateDecision> for Outcome {
    fn from(d: GateDecision) -> Self {
        match d {
            GateDecision::Permit => Outcome::Allow,
            GateDecision::Defer => Outcome::Hold,
            GateDecision::Deny => Outcome::Deny,
        }
    }
}

/// An attempted control action.
#[derive(Clone, Debug)]
pub struct ActionRequest {
    pub controller: String,
    pub action: String,
    pub target: String,
    pub time_s: f64,
    /// Number of units the action touches (replicas, hosts...).
    pub blast_radius: u32,
    /// How long the action will run, if known.
    pub duration_s: f64,
    /// Version the controller says it is running.
    pub controller_version: String,
    pub plan_version: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Decision {
    pub outcome: Outcome,
    pub flags: u16,
    pub confidence: u8,
    pub gate: GateDecision,
    pub receipt: String,
    pub fallback_action: Option<String>,
    pub escalate: bool,
    pub reasons: Vec<String>,
}

impl Decision {
    /// The 16-byte verdict for this decision: confidence and flags as in the
    /// observability verdict; action byte 0 allow, 1 hold, 2 deny.
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.outcome as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[12] = plausibility_core::FORMAT_VERSION;
        b
    }
}

/// Evidence the gate judges.
pub struct GateInput<'a> {
    pub contract: &'a ControlContract,
    pub flags: u16,
    /// Confidence of each signal the contract reads (None = never seen).
    pub signal_confidence: Vec<(String, Option<u8>, u8)>,
    pub tick: u32,
}

/// Permit / defer / deny decision maker (ADR 10 `Gate`).
pub trait Gate {
    fn decide(&mut self, input: &GateInput) -> (GateDecision, String);
}

/// [`Gate`] on `cognitum-gate-kernel`: vertex 0 is the controller, then one
/// vertex per contract signal, then the target. A signal whose confidence
/// meets its minimum contributes edges controller–signal and signal–target;
/// the action is only permitted if controller and target are connected,
/// i.e. at least the declared feedback is trustworthy, and every signal is.
pub struct CognitumGate {
    tile: Box<TileState>,
}

impl Default for CognitumGate {
    fn default() -> Self {
        CognitumGate { tile: Box::new(TileState::new(0)) }
    }
}

impl Gate for CognitumGate {
    fn decide(&mut self, input: &GateInput) -> (GateDecision, String) {
        self.tile.reset();
        let n = input.signal_confidence.len() as u16;
        let target = n + 1;
        let mut trusted = 0;
        for (i, (_, conf, min)) in input.signal_confidence.iter().enumerate() {
            let v = i as u16 + 1;
            if conf.is_some_and(|c| c >= *min) {
                trusted += 1;
                let _ = self.tile.ingest_delta(&Delta::edge_add(0, v, 100));
                let _ = self.tile.ingest_delta(&Delta::edge_add(v, target, 100));
            } else {
                // vertex exists but its feedback path is not trusted
                let _ = self.tile.ingest_delta(&Delta::edge_add(v, v.saturating_add(1000), 1));
            }
        }
        if n == 0 {
            let _ = self.tile.ingest_delta(&Delta::edge_add(0, target, 100));
        }
        self.tile.evidence.add_connectivity_hypothesis(target);
        let report = self.tile.tick(input.tick);
        let connected_ok = trusted == input.signal_confidence.len();
        self.tile
            .evidence
            .process_observation(Observation::connectivity(target, connected_ok), input.tick);
        let receipt = format!(
            "tile0/tick{}/v{}e{}c{}/loge{}/{}",
            input.tick,
            report.num_vertices,
            report.num_edges,
            report.num_components,
            self.tile.evidence.global_log_e,
            if report.is_connected() { "connected" } else { "partitioned" }
        );
        let d = if input.flags & DENY_MASK != 0 {
            GateDecision::Deny
        } else if !connected_ok || input.flags & HOLD_MASK != 0 {
            GateDecision::Defer
        } else {
            GateDecision::Permit
        };
        (d, receipt)
    }
}

#[derive(Clone, Debug)]
struct Done {
    controller: String,
    action: String,
    target: String,
    time_s: f64,
    direction: Direction,
    plan_version: String,
}

#[derive(Clone, Debug)]
struct Trigger {
    controller: String,
    action: String,
    at_s: f64,
    deadline_s: f64,
    satisfied: bool,
    reported: bool,
}

/// The control filter.
pub struct ControlFilter<G: Gate = CognitumGate> {
    contracts: HashMap<String, ControlContract>,
    /// Latest confidence and value of each signal (from observability verdicts).
    signals: HashMap<String, (u8, f64)>,
    history: Vec<Done>,
    triggers: Vec<Trigger>,
    pub gate: G,
    tick: u32,
    /// Runbooks not exercised for longer than this are degraded.
    pub max_unexercised_s: f64,
    canary_failures: HashMap<String, u32>,
}

impl Default for ControlFilter<CognitumGate> {
    fn default() -> Self {
        ControlFilter::with_gate(CognitumGate::default())
    }
}

fn glob(pat: &str, s: &str) -> bool {
    match pat.split_once('*') {
        None => pat == s,
        Some((a, b)) => s.starts_with(a) && s[a.len()..].ends_with(b),
    }
}

impl<G: Gate> ControlFilter<G> {
    pub fn with_gate(gate: G) -> Self {
        ControlFilter {
            contracts: HashMap::new(),
            signals: HashMap::new(),
            history: Vec::new(),
            triggers: Vec::new(),
            gate,
            tick: 0,
            max_unexercised_s: 30.0 * 86400.0,
            canary_failures: HashMap::new(),
        }
    }

    pub fn register(&mut self, c: ControlContract) -> Result<(), String> {
        c.validate()?;
        self.contracts.insert(c.controller_id.clone(), c);
        Ok(())
    }

    pub fn contract(&self, id: &str) -> Option<&ControlContract> {
        self.contracts.get(id)
    }

    /// Feed a signal's latest value and verdict confidence.
    pub fn observe_signal(&mut self, signal: &str, value: f64, confidence: u8) {
        self.signals.insert(signal.to_string(), (confidence, value));
    }

    pub fn signal(&self, signal: &str) -> Option<(u8, f64)> {
        self.signals.get(signal).copied()
    }

    /// A trigger fired: `action` is expected from `controller` within
    /// `deadline_s` (hazard: not provided).
    pub fn trigger(&mut self, controller: &str, action: &str, at_s: f64, deadline_s: f64) {
        self.triggers.push(Trigger { controller: controller.into(), action: action.into(), at_s, deadline_s, satisfied: false, reported: false });
    }

    /// A canary action failed on this controller's path.
    pub fn canary_failed(&mut self, controller: &str) {
        *self.canary_failures.entry(controller.into()).or_default() += 1;
    }

    /// Triggers whose deadline passed with no action: NOT_PROVIDED findings.
    pub fn check_deadlines(&mut self, now_s: f64) -> Vec<(String, String, u16)> {
        let mut out = Vec::new();
        for t in &mut self.triggers {
            if !t.satisfied && !t.reported && now_s > t.at_s + t.deadline_s {
                t.reported = true;
                out.push((t.controller.clone(), t.action.clone(), NOT_PROVIDED));
            }
        }
        out
    }

    /// Judge an attempted action.
    pub fn check(&mut self, req: &ActionRequest) -> Decision {
        let mut flags = 0u16;
        let mut reasons = Vec::new();
        let mut why = |f: u16, flags: &mut u16, r: String| {
            *flags |= f;
            reasons.push(r);
        };
        let Some(c) = self.contracts.get(&req.controller).cloned() else {
            return self.finish(req, None, UNCHECKED, vec!["no contract".into()]);
        };
        let Some(a) = c.action(&req.action).cloned() else {
            why(UNSAFE, &mut flags, format!("action {} not in contract", req.action));
            return self.finish(req, Some(&c), flags, reasons);
        };
        if !glob(&a.target, &req.target) {
            why(UNSAFE, &mut flags, format!("target {} outside {}", req.target, a.target));
        }
        // Unsafe: blast radius, or acting on low-confidence signals.
        if a.blast_radius_limit.is_some_and(|l| req.blast_radius > l) {
            why(UNSAFE, &mut flags, format!("blast radius {} above limit", req.blast_radius));
        }
        for s in &c.signals {
            match self.signals.get(&s.signal) {
                Some((conf, _)) if *conf >= s.min_confidence => {}
                Some((conf, _)) => why(UNSAFE, &mut flags, format!("signal {} confidence {conf} < {}", s.signal, s.min_confidence)),
                None => why(UNSAFE, &mut flags, format!("signal {} never seen", s.signal)),
            }
        }
        // Too early: readiness precondition.
        if let (Some(sig), Some(min)) = (&a.ready_signal, a.ready_min) {
            if self.signals.get(sig).is_none_or(|(_, v)| *v < min) {
                why(TOO_EARLY, &mut flags, format!("target not ready: {sig} < {min}"));
            }
        }
        // Too late: outside the useful window of the trigger.
        let trig = self
            .triggers
            .iter()
            .filter(|t| t.controller == req.controller && t.action == req.action && !t.satisfied)
            .map(|t| t.at_s)
            .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        if let (Some(at), Some(w)) = (trig, a.useful_window_s) {
            if req.time_s > at + w {
                why(TOO_LATE, &mut flags, format!("{:.0}s after trigger, window {w}s", req.time_s - at));
            }
        }
        // Wrong sequence.
        for pre in &a.after {
            if !self.history.iter().any(|d| d.controller == req.controller && &d.action == pre && d.target == req.target) {
                why(WRONG_SEQUENCE, &mut flags, format!("{} must follow {pre}", req.action));
            }
        }
        // Applied too long: repeats in window, or duration.
        if let Some(max) = a.max_repeats {
            let w = a.repeat_window_s.unwrap_or(f64::INFINITY);
            let n = self
                .history
                .iter()
                .filter(|d| d.controller == req.controller && d.action == req.action && d.target == req.target && req.time_s - d.time_s <= w)
                .count() as u32;
            if n >= max {
                why(APPLIED_TOO_LONG, &mut flags, format!("{} repeats within {w}s", n + 1));
            }
        }
        if a.max_duration_s.is_some_and(|m| req.duration_s > m) {
            why(APPLIED_TOO_LONG, &mut flags, format!("duration {}s above cap", req.duration_s));
        }
        // Conflicts: another controller, same target, opposite direction, recently.
        let recent = 300.0;
        for d in &self.history {
            if d.controller != req.controller
                && d.target == req.target
                && req.time_s - d.time_s <= recent
                && ((d.direction == Direction::Up && a.direction == Direction::Down)
                    || (d.direction == Direction::Down && a.direction == Direction::Up)
                    || a.conflicts_with.contains(&d.action))
            {
                why(CONFLICTS, &mut flags, format!("{} did {} on {} {:.0}s ago", d.controller, d.action, d.target, req.time_s - d.time_s));
            }
        }
        // Coordination: acting from a different version or plan.
        if req.controller_version != c.version || (!c.plan_version.is_empty() && req.plan_version != c.plan_version) {
            why(COORDINATION, &mut flags, format!("running {}/{} but contract is {}/{}", req.controller_version, req.plan_version, c.version, c.plan_version));
        }
        for d in &self.history {
            if d.controller != req.controller && d.target == req.target && req.time_s - d.time_s <= recent && d.plan_version != req.plan_version {
                why(COORDINATION, &mut flags, format!("{} acts on {} from plan {}", d.controller, d.target, d.plan_version));
                break;
            }
        }
        // Degradation: tools not exercised recently, canary actions failing.
        if c.last_exercised_s.is_some_and(|t| req.time_s - t > self.max_unexercised_s) {
            why(DEGRADATION, &mut flags, "runbook not exercised recently".into());
        }
        if self.canary_failures.get(&req.controller).is_some_and(|n| *n > 0) {
            why(DEGRADATION, &mut flags, "canary actions failing".into());
        }
        self.finish(req, Some(&c), flags, reasons)
    }

    fn finish(&mut self, req: &ActionRequest, c: Option<&ControlContract>, flags: u16, reasons: Vec<String>) -> Decision {
        self.tick += 1;
        let signal_confidence = c
            .map(|c| c.signals.iter().map(|s| (s.signal.clone(), self.signals.get(&s.signal).map(|x| x.0), s.min_confidence)).collect())
            .unwrap_or_default();
        let (gate, receipt) = match c {
            Some(c) => self.gate.decide(&GateInput { contract: c, flags, signal_confidence, tick: self.tick }),
            None => (GateDecision::Defer, "no-contract".into()),
        };
        let outcome = Outcome::from(gate);
        let low_conf = flags & UNSAFE != 0 && reasons.iter().any(|r| r.contains("confidence") || r.contains("never seen"));
        let (mut fallback_action, mut escalate) = (None, false);
        let mut outcome = outcome;
        if low_conf && flags & !UNSAFE & DENY_MASK == 0 && !reasons.iter().any(|r| r.contains("blast") || r.contains("not in contract") || r.contains("outside")) {
            // Low confidence alone: the contract's declared policy applies.
            outcome = Outcome::Hold;
            if let Some(p) = c.and_then(|c| c.low_confidence_policy.as_ref()) {
                match p.policy {
                    Policy::Hold => {}
                    Policy::Fallback => fallback_action = p.fallback_action.clone(),
                    Policy::Escalate => escalate = true,
                }
            }
        }
        if outcome == Outcome::Allow {
            let dir = c.and_then(|c| c.action(&req.action)).map(|a| a.direction).unwrap_or_default();
            self.history.push(Done {
                controller: req.controller.clone(),
                action: req.action.clone(),
                target: req.target.clone(),
                time_s: req.time_s,
                direction: dir,
                plan_version: req.plan_version.clone(),
            });
            for t in &mut self.triggers {
                if t.controller == req.controller && t.action == req.action {
                    t.satisfied = true;
                }
            }
        }
        Decision { outcome, flags, confidence: plausibility_core::confidence(flags), gate, receipt, fallback_action, escalate, reasons }
    }

    /// The controller says an action has ended: STOPPED_TOO_SOON if the
    /// declared effect has not appeared (signal moved the wrong way or not
    /// enough from `baseline`).
    pub fn end_action(&mut self, controller: &str, action: &str, baseline: &HashMap<String, f64>) -> u16 {
        let Some(c) = self.contracts.get(controller) else { return UNCHECKED };
        let mut flags = 0;
        for e in c.expected_effects.iter().filter(|e| e.action == action) {
            let (Some(b), Some((_, now))) = (baseline.get(&e.signal), self.signals.get(&e.signal)) else {
                flags |= UNCHECKED;
                continue;
            };
            let change = if *b != 0.0 { (now - b) / b.abs() } else { now - b };
            let ok = match e.direction {
                Direction::Up => change >= e.magnitude,
                Direction::Down => -change >= e.magnitude,
                Direction::None => true,
            };
            if !ok {
                flags |= STOPPED_TOO_SOON;
            }
        }
        flags
    }
}

/// Minimal MCP proxy: maps `tools/call` requests to contract actions and
/// returns either the forwarded call or a JSON-RPC error carrying the
/// decision.
pub struct McpProxy {
    pub filter: ControlFilter,
    pub controller: String,
    pub version: String,
    pub plan_version: String,
}

impl McpProxy {
    /// Handle one JSON-RPC request at stream time `now_s`. Returns
    /// (forward_to_tool, response_or_decision).
    pub fn handle(&mut self, request: &serde_json::Value, now_s: f64) -> (bool, serde_json::Value) {
        let id = request.get("id").cloned().unwrap_or(serde_json::Value::Null);
        if request["method"] != "tools/call" {
            return (true, request.clone()); // not an action: pass through
        }
        let tool = request["params"]["name"].as_str().unwrap_or("");
        let args = &request["params"]["arguments"];
        let action = self
            .filter
            .contract(&self.controller)
            .and_then(|c| c.action_for_tool(tool))
            .map(|a| a.name.clone())
            .unwrap_or_else(|| tool.to_string());
        let req = ActionRequest {
            controller: self.controller.clone(),
            action,
            target: args["target"].as_str().unwrap_or("").to_string(),
            time_s: now_s,
            blast_radius: args["count"].as_u64().unwrap_or(1) as u32,
            duration_s: args["duration_s"].as_f64().unwrap_or(0.0),
            controller_version: self.version.clone(),
            plan_version: self.plan_version.clone(),
        };
        let d = self.filter.check(&req);
        let decision = serde_json::to_value(&d).unwrap();
        if d.outcome == Outcome::Allow {
            let mut fwd = request.clone();
            fwd["params"]["_meta"] = serde_json::json!({ "plausibility": decision });
            (true, fwd)
        } else {
            (false, serde_json::json!({
                "jsonrpc": "2.0", "id": id,
                "error": { "code": -32001, "message": format!("plausibility control filter: {:?}", d.outcome), "data": decision }
            }))
        }
    }
}

#[cfg(test)]
mod tests;
