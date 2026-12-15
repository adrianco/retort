//! Control contract (ADR 13) and the control filter: ten control-action hazard
//! checks, a gate (the `cognitum-gate-kernel` / `mcp-gate` role behind the
//! [`Gate`] trait), hash-chained receipts, and an MCP-style proxy.
pub mod contract;
pub mod importers;
pub mod mcp;

pub use contract::*;
use plausibility_io::{json::esc, sha256_hex};
use std::collections::BTreeMap;

/// Control-hazard flag bits (SPEC.md §13). Same 16-bit field as the verdict.
pub mod cflags {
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
    pub const UNCHECKED: u16 = 1 << 10;
    pub const NAMES: [&str; 11] = ["not_provided", "unsafe", "too_early", "too_late", "wrong_sequence", "stopped_too_soon", "applied_too_long", "conflict", "coordination", "degradation", "unchecked"];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Allow, Hold, Deny }
impl Decision { pub fn name(self) -> &'static str { match self { Decision::Allow => "allow", Decision::Hold => "hold", Decision::Deny => "deny" } } }

/// Evidence passed to the gate.
#[derive(Clone, Debug)]
pub struct Evidence { pub flags: u16, pub min_signal_confidence: u8, pub required_confidence: u8, pub policy: LowConfidencePolicy }

/// `mcp-gate` role: permit, defer or deny.
pub trait Gate { fn decide(&self, e: &Evidence) -> (Decision, &'static str); }

/// Default gate: deny on hazards that make the action itself unsafe; hold on
/// timing hazards and low-confidence inputs (per the declared policy).
pub struct RuleGate;
impl Gate for RuleGate {
    fn decide(&self, e: &Evidence) -> (Decision, &'static str) {
        use cflags::*;
        if e.flags & (UNSAFE | CONFLICT | APPLIED_TOO_LONG) != 0 { return (Decision::Deny, "unsafe, conflicting or over-applied action"); }
        if e.flags & (WRONG_SEQUENCE | COORDINATION) != 0 { return (Decision::Deny, "out of runbook sequence or version mismatch"); }
        if e.flags & TOO_EARLY != 0 { return (Decision::Hold, "target not ready"); }
        if e.min_signal_confidence < e.required_confidence {
            return match e.policy { LowConfidencePolicy::Hold => (Decision::Hold, "low-confidence inputs: hold"), LowConfidencePolicy::Escalate => (Decision::Hold, "low-confidence inputs: escalated to operator"), LowConfidencePolicy::Fallback => (Decision::Deny, "low-confidence inputs: use fallback action") };
        }
        if e.flags & TOO_LATE != 0 { return (Decision::Hold, "outside useful window"); }
        (Decision::Allow, "ok")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request { pub controller: String, pub action: String, pub target: String, pub blast_radius: u32, pub now_ns: i64 }

#[derive(Clone, Debug, PartialEq)]
pub struct Receipt { pub seq: u64, pub hash: String, pub prev: String }

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome { pub decision: Decision, pub flags: u16, pub reason: String, pub fallback: Option<String>, pub receipt: Receipt, pub confidence: u8 }

impl Outcome {
    pub fn to_json(&self) -> String {
        let names: Vec<String> = (0..11).filter(|b| self.flags & (1 << b) != 0).map(|b| esc(cflags::NAMES[b])).collect();
        format!("{{\"decision\":\"{}\",\"flags\":{},\"hazards\":[{}],\"reason\":{},\"fallback\":{},\"confidence\":{},\"receipt\":{{\"seq\":{},\"hash\":\"{}\",\"prev\":\"{}\"}}}}",
            self.decision.name(), self.flags, names.join(","), esc(&self.reason), self.fallback.as_deref().map(esc).unwrap_or("null".into()), self.confidence, self.receipt.seq, self.receipt.hash, self.receipt.prev)
    }
}

#[derive(Clone, Debug)]
struct Taken { controller: String, action: String, target: String, direction: Direction, start_ns: i64, end_ns: Option<i64> }

/// Signal state as seen by the observability filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct SignalState { pub value: f64, pub confidence: u8, pub time_ns: i64 }

pub struct ControlFilter<G: Gate = RuleGate> {
    pub contracts: BTreeMap<String, Contract>,
    pub signals: BTreeMap<String, SignalState>,
    gate: G,
    history: Vec<Taken>,
    triggers: Vec<(String, String, i64, bool)>, // controller, action, time, satisfied
    last_exercised: BTreeMap<(String, String), i64>,
    receipts: Vec<(Receipt, String)>,
}

impl ControlFilter<RuleGate> { pub fn new() -> Self { Self::with_gate(RuleGate) } }
impl Default for ControlFilter<RuleGate> { fn default() -> Self { Self::new() } }

fn target_matches(sel: &str, t: &str) -> bool { match sel.strip_suffix('*') { Some(p) => t.starts_with(p), None => sel == t } }

impl<G: Gate> ControlFilter<G> {
    pub fn with_gate(gate: G) -> Self { ControlFilter { contracts: BTreeMap::new(), signals: BTreeMap::new(), gate, history: vec![], triggers: vec![], last_exercised: BTreeMap::new(), receipts: vec![] } }
    pub fn add_contract(&mut self, c: Contract) { self.contracts.insert(c.controller_id.clone(), c); }
    pub fn update_signal(&mut self, series: &str, s: SignalState) { self.signals.insert(series.to_string(), s); }

    /// A condition that should provoke `action` from `controller` fired.
    pub fn trigger(&mut self, controller: &str, action: &str, now_ns: i64) { self.triggers.push((controller.into(), action.into(), now_ns, false)); }

    /// Report triggers whose deadline passed with no action (hazard: not provided).
    pub fn tick(&mut self, now_ns: i64) -> Vec<(String, String, u16)> {
        let mut out = vec![];
        for t in self.triggers.iter_mut().filter(|t| !t.3) {
            let Some(a) = self.contracts.get(&t.0).and_then(|c| c.action(&t.1)) else { continue };
            if let Some(d) = a.trigger_deadline_ms { if now_ns > t.2 + d * 1_000_000 { t.3 = true; out.push((t.0.clone(), t.1.clone(), cflags::NOT_PROVIDED)); } }
        }
        out
    }

    /// The action ends; returns STOPPED_TOO_SOON if a declared effect has not appeared.
    pub fn end_action(&mut self, controller: &str, action: &str, target: &str, now_ns: i64, baseline: Option<f64>) -> u16 {
        let mut f = 0;
        let c = self.contracts.get(controller).cloned();
        if let Some(t) = self.history.iter_mut().rev().find(|t| t.controller == controller && t.action == action && t.target == target && t.end_ns.is_none()) {
            t.end_ns = Some(now_ns);
            if let (Some(c), Some(b)) = (c, baseline) {
                for e in c.effects.iter().filter(|e| e.action == action) {
                    if let Some(s) = self.signals.get(&e.signal) {
                        let moved = match e.direction { Direction::Up => s.value - b >= e.magnitude, Direction::Down => b - s.value >= e.magnitude, Direction::None => true };
                        if !moved { f |= cflags::STOPPED_TOO_SOON; }
                    }
                }
            }
        }
        f
    }

    fn hazards(&self, c: &Contract, a: &ActionSpec, r: &Request) -> u16 {
        use cflags::*;
        let mut f = 0u16;
        let now = r.now_ns;
        if !target_matches(&a.target, &r.target) || a.blast_radius_limit.map(|l| r.blast_radius > l).unwrap_or(false) { f |= UNSAFE; }
        if let Some(rd) = &a.ready {
            match self.signals.get(&rd.series) {
                Some(s) if s.value >= rd.min && s.value <= rd.max => {}
                _ => f |= TOO_EARLY,
            }
        }
        if let Some(w) = a.useful_window_ms {
            let last_trigger = self.triggers.iter().filter(|t| t.0 == c.controller_id && t.1 == a.name).map(|t| t.2).max();
            if let Some(t0) = last_trigger { if now > t0 + w * 1_000_000 { f |= TOO_LATE; } }
        }
        for before in &a.after {
            if !self.history.iter().any(|t| t.controller == c.controller_id && &t.action == before && t.target == r.target) { f |= WRONG_SEQUENCE; }
        }
        if let Some(m) = a.max_repeats {
            let win = a.repeat_window_ms.unwrap_or(3_600_000) * 1_000_000;
            let n = self.history.iter().filter(|t| t.controller == c.controller_id && t.action == a.name && t.target == r.target && t.start_ns > now - win).count() as u32;
            if n >= m { f |= APPLIED_TOO_LONG; }
        }
        if let Some(d) = a.max_duration_ms {
            if self.history.iter().any(|t| t.controller == c.controller_id && t.action == a.name && t.target == r.target && t.end_ns.is_none() && now - t.start_ns > d * 1_000_000) { f |= APPLIED_TOO_LONG; }
        }
        // Conflicts: another controller acting on the same target in the opposite
        // direction recently, or a declared conflicting action.
        let recent = 600 * 1_000_000_000i64;
        for t in self.history.iter().filter(|t| t.target == r.target && t.controller != c.controller_id && now - t.start_ns < recent) {
            if (a.direction.opposite(t.direction)) || a.conflicts_with.contains(&t.action) { f |= CONFLICT; }
            if let Some(o) = self.contracts.get(&t.controller) { if o.config_version != c.config_version && o.version != c.version { f |= COORDINATION; } }
        }
        if let Some(x) = a.exercise_within_ms {
            match self.last_exercised.get(&(c.controller_id.clone(), a.name.clone())) { Some(&t) if now - t <= x * 1_000_000 => {} _ => f |= DEGRADATION }
        }
        f
    }

    fn receipt(&mut self, body: &str) -> Receipt {
        let prev = self.receipts.last().map(|r| r.0.hash.clone()).unwrap_or_else(|| "0".repeat(64));
        let seq = self.receipts.len() as u64;
        let hash = sha256_hex(format!("{seq}|{prev}|{body}").as_bytes());
        let r = Receipt { seq, hash, prev };
        self.receipts.push((r.clone(), body.to_string()));
        r
    }

    /// Verify the receipt chain (`replay_decision` role).
    pub fn verify_receipts(&self) -> bool {
        let mut prev = "0".repeat(64);
        for (i, (r, body)) in self.receipts.iter().enumerate() {
            if r.prev != prev || r.seq != i as u64 || r.hash != sha256_hex(format!("{}|{}|{}", r.seq, r.prev, body).as_bytes()) { return false; }
            prev = r.hash.clone();
        }
        true
    }

    /// Judge an attempted action (`permit_action` role).
    pub fn check(&mut self, r: &Request) -> Outcome {
        let Some(c) = self.contracts.get(&r.controller).cloned() else {
            let body = format!("{}|{}|{}|unknown-controller", r.controller, r.action, r.target);
            let receipt = self.receipt(&body);
            return Outcome { decision: Decision::Hold, flags: cflags::UNCHECKED, reason: "no control contract".into(), fallback: None, receipt, confidence: 0 };
        };
        let Some(a) = c.action(&r.action).cloned() else {
            let receipt = self.receipt(&format!("{}|{}|{}|undeclared", r.controller, r.action, r.target));
            return Outcome { decision: Decision::Deny, flags: cflags::UNSAFE, reason: "action not in contract".into(), fallback: None, receipt, confidence: 0 };
        };
        let flags = self.hazards(&c, &a, r);
        let (min_conf, req) = c.signals.iter().map(|s| (self.signals.get(&s.series).map(|x| x.confidence).unwrap_or(0), s.min_confidence))
            .fold((255u8, 0u8), |(m, q), (v, need)| if v < need { (m.min(v), q.max(need)) } else { (m.min(v), q) });
        let ev = Evidence { flags, min_signal_confidence: min_conf, required_confidence: req, policy: c.low_confidence_policy };
        let (decision, reason) = self.gate.decide(&ev);
        let fallback = if min_conf < req && c.low_confidence_policy == LowConfidencePolicy::Fallback { c.fallback_action.clone() } else { None };
        if decision == Decision::Allow {
            self.history.push(Taken { controller: c.controller_id.clone(), action: a.name.clone(), target: r.target.clone(), direction: a.direction, start_ns: r.now_ns, end_ns: None });
            for t in self.triggers.iter_mut().filter(|t| t.0 == c.controller_id && t.1 == a.name) { t.3 = true; }
        }
        // Any attempt (allowed or not) exercises the path.
        self.last_exercised.insert((c.controller_id.clone(), a.name.clone()), r.now_ns);
        let body = format!("{}|{}|{}|{}|{}|{}", r.controller, r.action, r.target, r.now_ns, decision.name(), flags);
        let receipt = self.receipt(&body);
        let confidence = (255u32.saturating_sub(40 * flags.count_ones()) as u8).min(min_conf);
        Outcome { decision, flags, reason: reason.to_string(), fallback, receipt, confidence }
    }
}

#[cfg(test)]
mod tests;
