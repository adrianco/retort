//! The MCP-style proxy: maps tool calls to contract actions, keeps the
//! stateful facts the checks need, and applies the gate.

use crate::checks::{check_call, effect_appeared, CallFacts};
use crate::contract::{Action, Contract, ContractError, Policy};
use crate::gate::{Decision, GateBackend, GateDecision, GateRequest, InProcessGate};
use crate::hazard;
use crate::request::{EffectObservation, Evidence, FiredTrigger, SignalReading};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// An open episode: one action on one target, until `end_action`.
#[derive(Clone, Debug)]
struct Episode {
    version: Option<String>,
    start_ms: i64,
    repeats: u32,
    start: BTreeMap<String, SignalReading>,
}

/// A fired trigger still waiting for an action.
#[derive(Clone, Debug)]
struct Pending {
    controller: String,
    deadline_ms: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallOutcome {
    pub decision: Decision,
    pub gate: GateDecision,
    pub flags: u16,
    pub receipt: String,
    pub reason: String,
    pub fallback_action: Option<String>,
    pub escalate: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EndOutcome {
    pub flags: u16,
    pub observations: Vec<EffectObservation>,
}

#[derive(Deserialize)]
struct EndParams {
    controller: String,
    action: String,
    target: String,
    now_ms: i64,
    #[serde(default)]
    signals: BTreeMap<String, SignalReading>,
}

/// The control filter. Holds loaded contracts and the per-controller state.
pub struct Proxy<G: GateBackend = InProcessGate> {
    contracts: BTreeMap<String, Contract>,
    gate: G,
    episodes: BTreeMap<(String, String, String), Episode>,
    pending: Vec<Pending>,
    last_trigger: BTreeMap<(String, String), i64>,
    completed: BTreeSet<(String, String)>,
    last_exercised: BTreeMap<(String, String), i64>,
    last_failed: BTreeSet<(String, String)>,
}

impl Proxy<InProcessGate> {
    pub fn new() -> Self {
        Proxy::with_gate(InProcessGate)
    }
}

impl Default for Proxy<InProcessGate> {
    fn default() -> Self {
        Proxy::new()
    }
}

fn refuse(reason: impl Into<String>) -> CallOutcome {
    CallOutcome {
        decision: Decision::Deny,
        gate: GateDecision::Deny,
        flags: 0,
        receipt: String::new(),
        reason: reason.into(),
        fallback_action: None,
        escalate: false,
    }
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

impl<G: GateBackend> Proxy<G> {
    pub fn with_gate(gate: G) -> Self {
        Proxy {
            contracts: BTreeMap::new(),
            gate,
            episodes: BTreeMap::new(),
            pending: Vec::new(),
            last_trigger: BTreeMap::new(),
            completed: BTreeSet::new(),
            last_exercised: BTreeMap::new(),
            last_failed: BTreeSet::new(),
        }
    }

    /// Load (or replace) the contract for a controller. Returns its id.
    pub fn load_contract(&mut self, json: &str) -> Result<String, ContractError> {
        let c = Contract::from_json(json)?;
        let id = c.controller.id.clone();
        self.contracts.insert(id.clone(), c);
        Ok(id)
    }

    pub fn contract(&self, controller: &str) -> Option<&Contract> {
        self.contracts.get(controller)
    }

    fn record_triggers(&mut self, ctl: &str, contract: &Contract, fired: &[FiredTrigger]) {
        for f in fired {
            if let Some(t) = contract.trigger(&f.signal) {
                self.pending.push(Pending {
                    controller: ctl.to_string(),
                    deadline_ms: f.at_ms.saturating_add(t.deadline_ms),
                });
            }
            self.last_trigger.insert((ctl.to_string(), f.signal.clone()), f.at_ms);
        }
    }

    /// Report fired triggers without an action. Each trigger with a declared
    /// deadline waits for the controller's next mapped call; if that call
    /// comes after the deadline, NOT_PROVIDED is raised on it.
    pub fn observe(&mut self, ev: &Evidence) -> Result<(), String> {
        let contract = self
            .contracts
            .get(&ev.controller)
            .ok_or_else(|| format!("unknown controller {}", ev.controller))?
            .clone();
        self.record_triggers(&ev.controller, &contract, &ev.triggers_fired);
        Ok(())
    }

    /// Judge one tool call by one controller.
    pub fn call(&mut self, tool: &str, arguments: &Value, ev: &Evidence) -> CallOutcome {
        let ctl = ev.controller.clone();
        let contract = match self.contracts.get(&ctl) {
            Some(c) => c.clone(),
            None => return refuse(format!("unknown controller {ctl}")),
        };
        let action: Action = match contract.action_for_tool(tool) {
            Some(a) => a.clone(),
            None => return refuse(format!("tool {tool} is not mapped to a contract action")),
        };
        let target = match arguments.pointer(&action.target) {
            Some(v) => value_to_string(v),
            None => {
                return CallOutcome {
                    decision: Decision::Deny,
                    gate: GateDecision::Deny,
                    flags: hazard::UNSAFE_ACTION,
                    receipt: String::new(),
                    reason: format!("target {} missing from arguments", action.target),
                    fallback_action: None,
                    escalate: false,
                }
            }
        };
        let now = ev.now_ms;

        // Triggers: record fired ones, then resolve this controller's pending
        // triggers. Any mapped action resolves them; expired ones are reported.
        self.record_triggers(&ctl, &contract, &ev.triggers_fired);
        let mut trigger_expired = false;
        self.pending.retain(|p| {
            if p.controller != ctl {
                return true;
            }
            if now > p.deadline_ms {
                trigger_expired = true;
            }
            false
        });
        let elapsed = self
            .last_trigger
            .iter()
            .filter(|(k, _)| k.0 == ctl)
            .map(|(_, t)| *t)
            .max()
            .map(|t| now - t);

        let key = (ctl.clone(), action.name.clone(), target.clone());
        let existing = self.episodes.get(&key);
        let repeats = existing.map_or(0, |e| e.repeats).saturating_add(1);
        let duration_ms = existing.map_or(0, |e| now - e.start_ms);

        // Conflicts and peer versions: other controllers' open episodes on the
        // same target.
        let mut conflict = false;
        let mut peer_version_mismatch = false;
        for (k, ep) in &self.episodes {
            if k.0 == ctl || k.2 != target {
                continue;
            }
            let theirs = self
                .contracts
                .get(&k.0)
                .and_then(|c| c.action(&k.1))
                .is_some_and(|a| a.conflicts.contains(&action.name));
            if action.conflicts.contains(&k.1) || theirs {
                conflict = true;
            }
            if let (Some(pv), Some(cv)) = (&ep.version, &ev.controller_version) {
                if pv != cv {
                    peer_version_mismatch = true;
                }
            }
        }

        let prereqs_missing = action
            .after
            .iter()
            .any(|a| !self.completed.contains(&(ctl.clone(), a.clone())));
        let idle_ms = self
            .last_exercised
            .get(&(ctl.clone(), action.name.clone()))
            .map(|t| now - t);
        let last_outcome_failed = self.last_failed.contains(&(ctl.clone(), action.name.clone()));

        let res = check_call(&CallFacts {
            contract: &contract,
            action: &action,
            arguments,
            signals: &ev.signals,
            trigger_expired,
            elapsed_since_trigger_ms: elapsed,
            prereqs_missing,
            repeats,
            duration_ms,
            conflict,
            controller_version: ev.controller_version.as_deref(),
            peer_version_mismatch,
            idle_ms,
            last_outcome_failed,
        });

        let gate_req = GateRequest {
            controller: ctl.clone(),
            action: action.name.clone(),
            target: target.clone(),
            flags: res.flags,
            blast_exceeded: res.blast_exceeded,
            low_confidence: res.low_confidence,
        };
        let gr = self.gate.evaluate(&gate_req);
        let decision = Decision::from_gate(gr.decision);

        let (fallback_action, escalate) = if decision == Decision::Hold && res.low_confidence {
            match contract.low_confidence.policy {
                Policy::Hold => (None, false),
                Policy::Fallback => (contract.low_confidence.fallback_action.clone(), false),
                Policy::Escalate => (None, true),
            }
        } else {
            (None, false)
        };

        if decision == Decision::Allow {
            let ep = self.episodes.entry(key).or_insert_with(|| Episode {
                version: ev.controller_version.clone(),
                start_ms: now,
                repeats: 0,
                start: ev.signals.clone(),
            });
            ep.repeats = repeats;
            self.completed.insert((ctl.clone(), action.name.clone()));
            self.last_exercised.insert((ctl.clone(), action.name.clone()), now);
        }

        let names = hazard::names(res.flags);
        let reason = if names.is_empty() {
            "permitted".to_string()
        } else {
            format!("hazards: {}", names.join(", "))
        };
        CallOutcome {
            decision,
            gate: gr.decision,
            flags: res.flags,
            receipt: gr.receipt,
            reason,
            fallback_action,
            escalate,
        }
    }

    /// End an episode. Checks STOPPED_TOO_SOON, records the outcome for
    /// DEGRADATION, and returns the before and after readings of each expected
    /// effect signal for the model filter.
    pub fn end_action(
        &mut self,
        controller: &str,
        action: &str,
        target: &str,
        now_ms: i64,
        signals: &BTreeMap<String, SignalReading>,
    ) -> Result<EndOutcome, String> {
        let contract = self
            .contracts
            .get(controller)
            .ok_or_else(|| format!("unknown controller {controller}"))?;
        let act = contract
            .action(action)
            .ok_or_else(|| format!("unknown action {action}"))?
            .clone();
        let key = (controller.to_string(), action.to_string(), target.to_string());
        let ep = self
            .episodes
            .remove(&key)
            .ok_or_else(|| format!("no open episode for {action} on {target}"))?;

        let mut observations = Vec::new();
        for e in &act.expected_effects {
            if let (Some(b), Some(a)) = (ep.start.get(&e.signal), signals.get(&e.signal)) {
                observations.push(EffectObservation {
                    signal: e.signal.clone(),
                    before: *b,
                    after: *a,
                });
            }
        }
        let appeared = effect_appeared(&act, &ep.start, signals);
        let mut flags = 0;
        let outcome_key = (controller.to_string(), action.to_string());
        if appeared {
            self.last_failed.remove(&outcome_key);
        } else {
            flags |= hazard::STOPPED_TOO_SOON;
            self.last_failed.insert(outcome_key.clone());
        }
        self.last_exercised.insert(outcome_key, now_ms);
        Ok(EndOutcome { flags, observations })
    }

    /// Handle one JSON-RPC 2.0 request line and return the response as JSON.
    ///
    /// Methods:
    /// - `tools/call`: `params.name`, `params.arguments`, `params.plausibility`
    ///   (the evidence). The result carries `decision` (allow, hold, deny),
    ///   `gate`, `flags`, `hazards`, `receipt`, `fallback_action`, `escalate`
    ///   and an MCP-style `content` and `isError`.
    /// - `plausibility/load_contract`: `params` is a contract object.
    /// - `plausibility/observe`: `params` is evidence; records fired triggers.
    /// - `plausibility/end_action`: `params` is `{controller, action, target,
    ///   now_ms, signals}`.
    pub fn handle_request(&mut self, line: &str) -> String {
        let req: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => return rpc_error(Value::Null, -32700, &format!("parse error: {e}")),
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = match req.get("method").and_then(|m| m.as_str()) {
            Some(m) => m.to_string(),
            None => return rpc_error(id, -32600, "missing method"),
        };
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        match method.as_str() {
            "tools/call" => {
                let name = match params.get("name").and_then(|v| v.as_str()) {
                    Some(n) => n.to_string(),
                    None => return rpc_error(id, -32602, "params.name is required"),
                };
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let ev: Evidence = match params.get("plausibility").map(|p| serde_json::from_value(p.clone())) {
                    Some(Ok(e)) => e,
                    Some(Err(e)) => return rpc_error(id, -32602, &format!("params.plausibility: {e}")),
                    None => return rpc_error(id, -32602, "params.plausibility is required"),
                };
                let o = self.call(&name, &args, &ev);
                let result = json!({
                    "content": [{"type": "text", "text": o.reason}],
                    "isError": o.decision != Decision::Allow,
                    "decision": o.decision.as_str(),
                    "gate": o.gate.as_str(),
                    "flags": o.flags,
                    "hazards": hazard::names(o.flags),
                    "receipt": o.receipt,
                    "fallback_action": o.fallback_action,
                    "escalate": o.escalate,
                });
                rpc_result(id, result)
            }
            "plausibility/load_contract" => match self.load_contract(&params.to_string()) {
                Ok(cid) => rpc_result(id, json!({"loaded": cid})),
                Err(e) => rpc_error(id, -32602, &e.to_string()),
            },
            "plausibility/observe" => {
                match serde_json::from_value::<Evidence>(params) {
                    Ok(ev) => match self.observe(&ev) {
                        Ok(()) => rpc_result(id, json!({"observed": ev.controller})),
                        Err(e) => rpc_error(id, -32602, &e),
                    },
                    Err(e) => rpc_error(id, -32602, &format!("params: {e}")),
                }
            }
            "plausibility/end_action" => {
                let p: EndParams = match serde_json::from_value(params) {
                    Ok(p) => p,
                    Err(e) => return rpc_error(id, -32602, &format!("params: {e}")),
                };
                match self.end_action(&p.controller, &p.action, &p.target, p.now_ms, &p.signals) {
                    Ok(o) => rpc_result(
                        id,
                        json!({
                            "flags": o.flags,
                            "hazards": hazard::names(o.flags),
                            "observations": o.observations,
                        }),
                    ),
                    Err(e) => rpc_error(id, -32602, &e),
                }
            }
            _ => rpc_error(id, -32601, &format!("method not found: {method}")),
        }
    }
}

fn rpc_result(id: Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn rpc_error(id: Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}
