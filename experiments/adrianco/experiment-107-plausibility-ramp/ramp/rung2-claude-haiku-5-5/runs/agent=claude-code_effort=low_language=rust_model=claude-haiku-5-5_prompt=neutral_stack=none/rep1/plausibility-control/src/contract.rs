//! The control contract (ADR 13): declared intent of one controller.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

/// A control contract. Field names follow ADR 13.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub contract_version: u32,
    pub controller: Controller,
    pub signals: Vec<SignalRef>,
    pub actions: Vec<Action>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    pub low_confidence: LowConfidence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controller {
    pub id: String,
    pub kind: Kind,
    pub version: String,
    pub runbook_version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Human,
    Automated,
    Ai,
}

/// A signal the controller reads, with the lowest confidence it accepts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalRef {
    pub name: String,
    pub min_confidence: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub name: String,
    /// MCP tool name. Defaults to `name`.
    #[serde(default)]
    pub tool: Option<String>,
    /// JSON Pointer into the tool arguments naming the target.
    pub target: String,
    pub blast_radius_limit: f64,
    /// JSON Pointer into the arguments giving the blast radius. Absent: 1.
    #[serde(default)]
    pub blast_radius_pointer: Option<String>,
    #[serde(default)]
    pub readiness: Option<Readiness>,
    #[serde(default)]
    pub window: Option<Window>,
    pub max_repeats: u32,
    pub max_duration_ms: i64,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    pub expected_effects: Vec<ExpectedEffect>,
    #[serde(default)]
    pub max_idle_ms: Option<i64>,
}

impl Action {
    /// The MCP tool name this action is mapped from.
    pub fn tool_name(&self) -> &str {
        self.tool.as_deref().unwrap_or(&self.name)
    }

    /// Signals the action's decision depends on: the readiness signal and
    /// the signals its expected effects are judged on.
    pub fn dependent_signals(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        if let Some(r) = &self.readiness {
            v.push(&r.signal);
        }
        for e in &self.expected_effects {
            if !v.contains(&e.signal.as_str()) {
                v.push(&e.signal);
            }
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Readiness {
    pub signal: String,
    pub op: Op,
    pub threshold: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = ">")]
    Gt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = "<")]
    Lt,
}

impl Op {
    pub fn holds(self, value: f64, threshold: f64) -> bool {
        match self {
            Op::Ge => value >= threshold,
            Op::Gt => value > threshold,
            Op::Le => value <= threshold,
            Op::Lt => value < threshold,
        }
    }
}

/// Useful window in milliseconds after the controller's most recent trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub earliest_ms: i64,
    pub latest_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Increase,
    Decrease,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedEffect {
    pub signal: String,
    pub direction: Direction,
    pub magnitude: f64,
    pub deadline_ms: i64,
}

/// Optional: a signal that, when fired, requires an action within the deadline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub signal: String,
    pub deadline_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LowConfidence {
    pub policy: Policy,
    #[serde(default)]
    pub fallback_action: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Hold,
    Fallback,
    Escalate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractError {
    Parse(String),
    Invalid(String),
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ContractError::Parse(m) => write!(f, "contract parse error: {m}"),
            ContractError::Invalid(m) => write!(f, "invalid contract: {m}"),
        }
    }
}

impl std::error::Error for ContractError {}

fn bad<T>(msg: impl Into<String>) -> Result<T, ContractError> {
    Err(ContractError::Invalid(msg.into()))
}

impl Contract {
    /// Parse and validate a contract from JSON.
    pub fn from_json(s: &str) -> Result<Contract, ContractError> {
        let c: Contract =
            serde_json::from_str(s).map_err(|e| ContractError::Parse(e.to_string()))?;
        c.validate()?;
        Ok(c)
    }

    /// Checks the schema cannot express: uniqueness, references, ranges.
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.contract_version != 1 {
            return bad("contract_version must be 1");
        }
        let c = &self.controller;
        if c.id.is_empty() || c.version.is_empty() || c.runbook_version.is_empty() {
            return bad("controller id, version and runbook_version must be non-empty");
        }

        let mut signals = HashSet::new();
        for s in &self.signals {
            if s.name.is_empty() || !signals.insert(s.name.as_str()) {
                return bad(format!("signal name empty or duplicated: {}", s.name));
            }
        }
        if self.actions.is_empty() {
            return bad("at least one action is required");
        }

        let mut names = HashSet::new();
        let mut tools = HashSet::new();
        for a in &self.actions {
            if a.name.is_empty() || !names.insert(a.name.as_str()) {
                return bad(format!("action name empty or duplicated: {}", a.name));
            }
            if !tools.insert(a.tool_name()) {
                return bad(format!("two actions map to tool {}", a.tool_name()));
            }
        }
        for a in &self.actions {
            let n = &a.name;
            if !a.target.starts_with('/') {
                return bad(format!("{n}: target must be a JSON Pointer"));
            }
            if let Some(p) = &a.blast_radius_pointer {
                if !p.starts_with('/') {
                    return bad(format!("{n}: blast_radius_pointer must be a JSON Pointer"));
                }
            }
            if !a.blast_radius_limit.is_finite() || a.blast_radius_limit < 0.0 {
                return bad(format!("{n}: blast_radius_limit must be finite and >= 0"));
            }
            if a.max_repeats < 1 || a.max_duration_ms < 1 {
                return bad(format!("{n}: max_repeats and max_duration_ms must be >= 1"));
            }
            if a.max_idle_ms.is_some_and(|m| m < 1) {
                return bad(format!("{n}: max_idle_ms must be >= 1"));
            }
            if let Some(r) = &a.readiness {
                if !signals.contains(r.signal.as_str()) || !r.threshold.is_finite() {
                    return bad(format!("{n}: readiness signal undeclared or threshold invalid"));
                }
            }
            if let Some(w) = &a.window {
                if w.earliest_ms < 0 || w.latest_ms < w.earliest_ms {
                    return bad(format!("{n}: window must satisfy 0 <= earliest_ms <= latest_ms"));
                }
            }
            if a.expected_effects.is_empty() {
                return bad(format!("{n}: at least one expected effect is required"));
            }
            for e in &a.expected_effects {
                if !signals.contains(e.signal.as_str()) {
                    return bad(format!("{n}: effect signal {} is not declared", e.signal));
                }
                if !e.magnitude.is_finite() || e.magnitude < 0.0 || e.deadline_ms < 0 {
                    return bad(format!("{n}: effect magnitude/deadline out of range"));
                }
            }
            for r in a.conflicts.iter().chain(a.after.iter()) {
                if !names.contains(r.as_str()) && !self.actions.iter().any(|x| x.name == *r) {
                    return bad(format!("{n}: references unknown action {r}"));
                }
                if r == n {
                    return bad(format!("{n}: an action cannot reference itself"));
                }
            }
        }
        for t in &self.triggers {
            if !signals.contains(t.signal.as_str()) || t.deadline_ms < 0 {
                return bad(format!("trigger on undeclared signal or negative deadline: {}", t.signal));
            }
        }
        match (&self.low_confidence.policy, &self.low_confidence.fallback_action) {
            (Policy::Fallback, None) => bad("policy fallback requires fallback_action"),
            (Policy::Fallback, Some(f)) if !self.actions.iter().any(|a| a.name == *f) => {
                bad(format!("fallback_action {f} is not a declared action"))
            }
            (p, Some(_)) if *p != Policy::Fallback => {
                bad("fallback_action is only allowed with policy fallback")
            }
            _ => Ok(()),
        }
    }

    pub fn action(&self, name: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.name == name)
    }

    pub fn action_for_tool(&self, tool: &str) -> Option<&Action> {
        self.actions.iter().find(|a| a.tool_name() == tool)
    }

    pub fn signal(&self, name: &str) -> Option<&SignalRef> {
        self.signals.iter().find(|s| s.name == name)
    }

    pub fn trigger(&self, signal: &str) -> Option<&Trigger> {
        self.triggers.iter().find(|t| t.signal == signal)
    }

    /// Longest expected-effect deadline across all actions (the controller's
    /// time constant, used by the model filter). Zero if none.
    pub fn time_constant_ms(&self) -> i64 {
        self.actions
            .iter()
            .flat_map(|a| a.expected_effects.iter())
            .map(|e| e.deadline_ms)
            .max()
            .unwrap_or(0)
    }
}
