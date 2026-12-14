//! The gate seam. `mcp-gate` (ruVector ADR-067) decides permit / defer / deny
//! for an action and issues a signed receipt. This crate does not call it.
//! [`GateBackend`] is the seam, and [`InProcessGate`] is the in-crate
//! implementation.

use crate::hazard::*;

/// What the gate decides: the three values `mcp-gate` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateDecision {
    Permit,
    Defer,
    Deny,
}

/// What the proxy returns to the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Hold,
    Deny,
}

impl Decision {
    /// permit -> allow, defer -> hold, deny -> deny.
    pub fn from_gate(g: GateDecision) -> Decision {
        match g {
            GateDecision::Permit => Decision::Allow,
            GateDecision::Defer => Decision::Hold,
            GateDecision::Deny => Decision::Deny,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Allow => "allow",
            Decision::Hold => "hold",
            Decision::Deny => "deny",
        }
    }
}

impl GateDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            GateDecision::Permit => "permit",
            GateDecision::Defer => "defer",
            GateDecision::Deny => "deny",
        }
    }
}

/// Evidence passed to the gate for one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateRequest {
    pub controller: String,
    pub action: String,
    pub target: String,
    /// Control-hazard flags from the ten checks.
    pub flags: u16,
    /// The blast radius is over the limit (or cannot be measured).
    pub blast_exceeded: bool,
    /// A dependent signal is missing or below its minimum confidence.
    pub low_confidence: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateResult {
    pub decision: GateDecision,
    pub receipt: String,
}

pub trait GateBackend {
    fn evaluate(&mut self, req: &GateRequest) -> GateResult;
}

/// In-crate gate. Mapping of hazard flags to permit, defer or deny:
/// - deny: conflict, applied too long, wrong sequence, or unsafe action from
///   blast radius;
/// - defer: unsafe action from low confidence, too early or late, not
///   provided, coordination, degradation;
/// - permit: no flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InProcessGate;

impl GateBackend for InProcessGate {
    fn evaluate(&mut self, req: &GateRequest) -> GateResult {
        let decision = decide(req);
        GateResult {
            decision,
            receipt: receipt(req, decision),
        }
    }
}

pub fn decide(req: &GateRequest) -> GateDecision {
    let f = req.flags;
    if f & (CONFLICT | APPLIED_TOO_LONG | WRONG_SEQUENCE) != 0 {
        return GateDecision::Deny;
    }
    if f & UNSAFE_ACTION != 0 {
        return if req.blast_exceeded {
            GateDecision::Deny
        } else {
            GateDecision::Defer
        };
    }
    if f & (NOT_PROVIDED | TOO_EARLY | TOO_LATE | STOPPED_TOO_SOON | COORDINATION | DEGRADATION) != 0 {
        return GateDecision::Defer;
    }
    GateDecision::Permit
}

/// Unsigned 64-bit FNV-1a digest of the decision inputs. Stands in for the
/// signed receipt `mcp-gate` issues.
fn receipt(req: &GateRequest, d: GateDecision) -> String {
    let s = format!(
        "{}|{}|{}|{}|{}",
        req.controller,
        req.action,
        req.target,
        req.flags,
        d.as_str()
    );
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("unsigned-fnv1a:{h:016x}")
}
