//! Control filter (ADR 13): contract types, the ten control-hazard checks, and an MCP proxy that
//! asks `mcp-gate` (ruVector, pinned at 36563ff) for permit / defer / deny and maps it to allow / hold / deny.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod import;

// ------------------------------------------------------------------ contract (schemas/control-contract.schema.json)

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Contract {
    pub schema_version: u32,
    pub controller: Controller,
    pub signals: Vec<SignalSpec>,
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    pub low_confidence: LowConfidence,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Controller {
    pub id: String,
    pub kind: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runbook_version: Option<String>,
    #[serde(default)]
    pub runbook: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SignalSpec {
    pub name: String,
    pub min_confidence: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_constant_ms: Option<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Readiness { pub signal: String, pub min: f64, pub max: f64 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Window { pub earliest_ms: Option<u64>, pub latest_ms: Option<u64> }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Effect {
    pub signal: String,
    pub direction: String,
    pub magnitude: f64,
    pub deadline_ms: u64,
    #[serde(default)]
    pub learned: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ActionSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast_radius_limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness: Option<Readiness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_repeats: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_duration_ms: Option<u64>,
    #[serde(default)]
    pub conflicts_with: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_effect: Option<Effect>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Trigger { pub name: String, pub action: String, pub deadline_ms: u64 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LowConfidence {
    pub policy: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_action: Option<String>,
}

impl Contract {
    pub fn from_json(s: &str) -> Result<Contract, String> {
        let c: Contract = serde_json::from_str(s).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 { return Err("schema_version must be 1".into()); }
        if self.controller.id.is_empty() { return Err("controller.id empty".into()); }
        if !["human", "automated", "ai"].contains(&self.controller.kind.as_str()) { return Err("bad controller.kind".into()); }
        if !["hold", "fallback", "escalate"].contains(&self.low_confidence.policy.as_str()) { return Err("bad low_confidence.policy".into()); }
        if self.low_confidence.policy == "fallback" && self.low_confidence.fallback_action.is_none() {
            return Err("fallback policy needs fallback_action".into());
        }
        for a in &self.actions {
            if a.expected_effect.as_ref().map_or(false, |e| e.direction != "up" && e.direction != "down") { return Err("bad direction".into()); }
        }
        Ok(())
    }
    pub fn action_for_tool(&self, tool: &str) -> Option<&ActionSpec> {
        self.actions.iter().find(|a| a.tool.as_deref().unwrap_or(&a.name) == tool)
    }
}

// ------------------------------------------------------------------ control hazard flags (one bit per hazard)

pub const CF_NOT_PROVIDED: u16 = 1 << 0;
pub const CF_UNSAFE: u16 = 1 << 1;
pub const CF_TOO_EARLY: u16 = 1 << 2;
pub const CF_TOO_LATE: u16 = 1 << 3;
pub const CF_WRONG_SEQUENCE: u16 = 1 << 4;
pub const CF_STOPPED_TOO_SOON: u16 = 1 << 5;
pub const CF_APPLIED_TOO_LONG: u16 = 1 << 6;
pub const CF_CONFLICT: u16 = 1 << 7;
pub const CF_COORDINATION: u16 = 1 << 8;
pub const CF_DEGRADATION: u16 = 1 << 9;
const HARD: u16 = CF_UNSAFE | CF_APPLIED_TOO_LONG | CF_CONFLICT;

pub fn flag_names(f: u16) -> Vec<&'static str> {
    const N: [&str; 10] = ["not_provided", "unsafe", "too_early", "too_late", "wrong_sequence", "stopped_too_soon",
        "applied_too_long", "conflict", "coordination", "degradation"];
    (0..10).filter(|i| f & (1 << i) != 0).map(|i| N[i]).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision { Allow, Hold, Deny }

/// One signal the controller read, with the hot-path confidence of that reading.
#[derive(Clone, Debug)]
pub struct SignalRead { pub name: String, pub confidence: u8, pub value: f64 }

#[derive(Clone, Debug)]
pub struct ActionRequest {
    pub controller: String,
    pub tool: String,
    pub target: String,
    pub blast_radius: u64,
    pub now_ms: u64,
    pub signals: Vec<SignalRead>,
    /// Controller's declared version at call time (coordination check).
    pub runbook_version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ControlResult {
    pub decision: Decision,
    pub flags: u16,
    pub flag_names: Vec<&'static str>,
    pub gate: Option<String>,
    pub receipt_sequence: Option<u64>,
    pub fallback_action: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug)]
struct Past { controller: String, action: String, target: String, t: u64, runbook_version: Option<String>, effect_seen: bool, run_start: u64, run_len: u32 }

/// Pure (synchronous) checks over contracts and action history.
#[derive(Default)]
pub struct Checker {
    contracts: HashMap<String, Contract>,
    history: Vec<Past>,
    triggers: Vec<(String, String, u64)>, // controller, trigger name, fired ms
    last_exercised: HashMap<(String, String), u64>,
    pub stale_ms: u64,
    pub conflict_window_ms: u64,
    pub canary_failed: HashMap<String, bool>,
}

fn glob(p: &str, s: &str) -> bool {
    match p.split_once('*') {
        None => p == s,
        Some((a, b)) => s.len() >= a.len() + b.len() && s.starts_with(a) && s.ends_with(b),
    }
}

impl Checker {
    pub fn new() -> Self {
        Checker { stale_ms: 7 * 24 * 3600 * 1000, conflict_window_ms: 60_000, ..Default::default() }
    }
    pub fn register(&mut self, c: Contract) -> Result<(), String> {
        c.validate()?;
        self.contracts.insert(c.controller.id.clone(), c);
        Ok(())
    }
    pub fn contract(&self, id: &str) -> Option<&Contract> {
        self.contracts.get(id)
    }
    pub fn fire_trigger(&mut self, controller: &str, trigger: &str, now_ms: u64) {
        self.triggers.push((controller.into(), trigger.into(), now_ms));
    }
    /// Record that the declared effect of the controller's last action was (or was not) observed.
    pub fn effect_observed(&mut self, controller: &str, action: &str, seen: bool) {
        if let Some(p) = self.history.iter_mut().rev().find(|p| p.controller == controller && p.action == action) {
            p.effect_seen = seen;
        }
    }
    /// Hazard 1: triggers fired with no expected action within the deadline.
    pub fn overdue(&self, now_ms: u64) -> Vec<(String, String)> {
        let mut out = vec![];
        for (c, name, fired) in &self.triggers {
            let Some(ct) = self.contracts.get(c) else { continue };
            let Some(tr) = ct.triggers.iter().find(|t| &t.name == name) else { continue };
            let done = self.history.iter().any(|h| &h.controller == c && h.action == tr.action && h.t >= *fired);
            if !done && now_ms > fired + tr.deadline_ms {
                out.push((c.clone(), name.clone()));
            }
        }
        out
    }

    /// Run the ten checks; records the action in history. Returns the flags.
    pub fn check(&mut self, r: &ActionRequest) -> (u16, Option<String>) {
        let mut f = 0u16;
        let Some(ct) = self.contracts.get(&r.controller).cloned() else { return (CF_UNSAFE, None) };
        let Some(act) = ct.action_for_tool(&r.tool).cloned() else { return (CF_UNSAFE, None) };
        if !glob(&act.target, &r.target) { f |= CF_UNSAFE; }
        // 2 unsafe: blast radius, or acting on low-confidence / missing signals
        if act.blast_radius_limit.map_or(false, |l| r.blast_radius > l) { f |= CF_UNSAFE; }
        let mut low_conf = false;
        for s in &ct.signals {
            match r.signals.iter().find(|x| x.name == s.name) {
                Some(x) if x.confidence >= s.min_confidence => {}
                _ => { low_conf = true; }
            }
        }
        if low_conf { f |= CF_UNSAFE; }
        // 3 too early: readiness precondition, or before the window opens
        if let Some(rd) = &act.readiness {
            match r.signals.iter().find(|x| x.name == rd.signal) {
                Some(x) if x.value >= rd.min && x.value <= rd.max => {}
                _ => f |= CF_TOO_EARLY,
            }
        }
        let fired = self.triggers.iter().rev().find(|(c, n, _)| {
            c == &r.controller && ct.triggers.iter().any(|t| &t.name == n && t.action == act.name)
        }).map(|x| x.2);
        if let (Some(w), Some(t0)) = (&act.window, fired) {
            let el = r.now_ms.saturating_sub(t0);
            if w.earliest_ms.map_or(false, |e| el < e) { f |= CF_TOO_EARLY; }
            if w.latest_ms.map_or(false, |l| el > l) { f |= CF_TOO_LATE; }
        }
        // 5 wrong sequence: runbook order
        let mine: Vec<&Past> = self.history.iter().filter(|p| p.controller == r.controller).collect();
        if let Some(idx) = ct.controller.runbook.iter().position(|a| a == &act.name) {
            let prev_idx = mine.last().and_then(|p| ct.controller.runbook.iter().position(|a| a == &p.action));
            let ok = match prev_idx {
                None => idx == 0 || mine.is_empty() && idx == 0,
                Some(p) => idx == p || idx == p + 1 || idx == 0,
            };
            if !ok { f |= CF_WRONG_SEQUENCE; }
        }
        // 6 stopped too soon: a previous action on this target changed to a different action before its effect appeared
        if let Some(p) = mine.last() {
            if p.action != act.name && p.target == r.target {
                let eff = ct.actions.iter().find(|a| a.name == p.action).and_then(|a| a.expected_effect.as_ref());
                if eff.is_some() && !p.effect_seen { f |= CF_STOPPED_TOO_SOON; }
            }
        }
        // 7 applied too long: repeats / duration
        let (run_start, run_len) = match mine.last() {
            Some(p) if p.action == act.name && p.target == r.target => (p.run_start, p.run_len + 1),
            _ => (r.now_ms, 1),
        };
        if act.max_repeats.map_or(false, |m| run_len > m) { f |= CF_APPLIED_TOO_LONG; }
        if act.max_duration_ms.map_or(false, |d| r.now_ms.saturating_sub(run_start) > d) { f |= CF_APPLIED_TOO_LONG; }
        // 8 conflicts / 9 coordination: other controllers acting on one target
        for p in self.history.iter().filter(|p| p.controller != r.controller && p.target == r.target
            && r.now_ms.saturating_sub(p.t) <= self.conflict_window_ms) {
            let opposite = act.conflicts_with.contains(&p.action)
                || self.contracts.get(&p.controller).and_then(|c| c.actions.iter().find(|a| a.name == p.action))
                    .map_or(false, |a| a.conflicts_with.contains(&act.name));
            let dir = |c: &Contract, name: &str| c.actions.iter().find(|a| a.name == name).and_then(|a| a.expected_effect.clone());
            let opp_effect = match (dir(&ct, &act.name), self.contracts.get(&p.controller).and_then(|c| dir(c, &p.action))) {
                (Some(a), Some(b)) => a.signal == b.signal && a.direction != b.direction,
                _ => false,
            };
            if opposite || opp_effect { f |= CF_CONFLICT; }
            let theirs = self.contracts.get(&p.controller).and_then(|c| p.runbook_version.clone().or(c.controller.runbook_version.clone()));
            let mine_v = r.runbook_version.clone().or(ct.controller.runbook_version.clone());
            if theirs.is_some() && mine_v.is_some() && theirs != mine_v { f |= CF_COORDINATION; }
        }
        // 10 degradation: tool not exercised recently, or its canary failing
        if let Some(last) = self.last_exercised.get(&(r.controller.clone(), act.name.clone())) {
            if r.now_ms.saturating_sub(*last) > self.stale_ms { f |= CF_DEGRADATION; }
        }
        if self.canary_failed.get(&act.name).copied().unwrap_or(false) { f |= CF_DEGRADATION; }

        self.last_exercised.insert((r.controller.clone(), act.name.clone()), r.now_ms);
        self.history.push(Past { controller: r.controller.clone(), action: act.name.clone(), target: r.target.clone(), t: r.now_ms,
            runbook_version: r.runbook_version.clone(), effect_seen: false, run_start, run_len });
        let fb = if low_conf && ct.low_confidence.policy == "fallback" { ct.low_confidence.fallback_action.clone() } else { None };
        (f, fb)
    }

    /// Local policy (before the gate): hard hazards deny; low-confidence follows the contract; other flags hold.
    pub fn local_decision(&self, controller: &str, flags: u16) -> Decision {
        if flags == 0 { return Decision::Allow; }
        let unsafe_only_conf = flags & CF_UNSAFE != 0 && flags & (HARD & !CF_UNSAFE) == 0;
        if flags & (HARD & !CF_UNSAFE) != 0 { return Decision::Deny; }
        if unsafe_only_conf {
            return match self.contracts.get(controller).map(|c| c.low_confidence.policy.as_str()) {
                Some("hold") | Some("fallback") | Some("escalate") => Decision::Hold,
                _ => Decision::Deny,
            };
        }
        Decision::Hold
    }
}

// ------------------------------------------------------------------ gate (mcp-gate) mapping

use mcp_gate::{McpGateTools, McpToolCall, McpToolResult, PermitActionResponse};

/// permit -> allow, defer -> hold, deny -> deny.
pub fn map_gate(r: &PermitActionResponse) -> (Decision, u64) {
    match r {
        PermitActionResponse::Permit(p) => (Decision::Allow, p.receipt_sequence),
        PermitActionResponse::Defer(d) => (Decision::Hold, d.receipt_sequence),
        PermitActionResponse::Deny(d) => (Decision::Deny, d.receipt_sequence),
    }
}

fn severity(d: Decision) -> u8 { match d { Decision::Allow => 0, Decision::Hold => 1, Decision::Deny => 2 } }

/// MCP proxy: maps an agent's tool call to a contract action, runs the checks, asks the gate, and returns the
/// most restrictive of (local policy, gate) with flags and a receipt sequence.
pub struct ControlProxy {
    pub checker: Checker,
    gate: McpGateTools,
}

impl ControlProxy {
    pub fn new() -> Self {
        let tz = cognitum_gate_tilezero::TileZero::new(cognitum_gate_tilezero::GateThresholds::default());
        ControlProxy { checker: Checker::new(), gate: McpGateTools::new(std::sync::Arc::new(tokio::sync::RwLock::new(tz))) }
    }

    pub async fn handle(&mut self, req: &ActionRequest) -> ControlResult {
        let (flags, fallback) = self.checker.check(req);
        let local = self.checker.local_decision(&req.controller, flags);
        // flags and signal confidence become evidence for the gate
        let min_conf = req.signals.iter().map(|s| s.confidence).min().unwrap_or(255);
        let call = McpToolCall { name: "permit_action".into(), arguments: serde_json::json!({
            "action_id": format!("{}:{}:{}", req.controller, req.tool, req.now_ms),
            "action_type": req.tool,
            "target": {"device": req.target},
            "context": {"agent_id": req.controller, "prior_actions": flag_names(flags), "urgency": if min_conf < 128 { "low-confidence" } else { "normal" }}
        })};
        let (gd, seq, gname) = match self.gate.call_tool(call).await {
            Ok(McpToolResult::Success { content }) => match serde_json::from_value::<PermitActionResponse>(content) {
                Ok(resp) => { let (d, s) = map_gate(&resp);
                    (d, Some(s), Some(match resp { PermitActionResponse::Permit(_) => "permit", PermitActionResponse::Defer(_) => "defer", PermitActionResponse::Deny(_) => "deny" }.to_string())) }
                Err(_) => (Decision::Hold, None, None),
            },
            // gate unavailable: do not allow blind
            _ => (Decision::Hold, None, None),
        };
        let decision = if severity(local) >= severity(gd) { local } else { gd };
        ControlResult { decision, flags, flag_names: flag_names(flags), gate: gname, receipt_sequence: seq,
            fallback_action: fallback, reason: format!("local={:?} gate={:?}", local, gd) }
    }
}

impl Default for ControlProxy { fn default() -> Self { Self::new() } }

