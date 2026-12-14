//! The ten control-hazard checks (DESIGN.md "Control filter"). Pure
//! functions over the facts the proxy gathers for one call. Stateful facts
//! (pending triggers, episodes, history) are computed by `proxy`.

use crate::contract::{Action, Contract};
use crate::hazard::*;
use crate::request::SignalReading;
use std::collections::BTreeMap;

pub struct CallFacts<'a> {
    pub contract: &'a Contract,
    pub action: &'a Action,
    pub arguments: &'a serde_json::Value,
    pub signals: &'a BTreeMap<String, SignalReading>,
    /// A trigger of this controller expired without an action (NOT_PROVIDED).
    pub trigger_expired: bool,
    /// Ms since the controller's most recent trigger, if any.
    pub elapsed_since_trigger_ms: Option<i64>,
    /// An action listed in `after` has not been taken by this controller.
    pub prereqs_missing: bool,
    /// Repeat count this call would make in its episode (including this call).
    pub repeats: u32,
    /// Ms since the episode started (0 for a new episode).
    pub duration_ms: i64,
    /// Another controller has an active episode on the same target that conflicts.
    pub conflict: bool,
    pub controller_version: Option<&'a str>,
    /// Another controller acting on the same target runs a different version.
    pub peer_version_mismatch: bool,
    /// Ms since this action was last exercised, if ever.
    pub idle_ms: Option<i64>,
    /// The last recorded outcome of this action was a failed effect.
    pub last_outcome_failed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub flags: u16,
    /// A dependent signal was missing or below its minimum confidence.
    pub low_confidence: bool,
    /// Blast radius above the limit, or not measurable.
    pub blast_exceeded: bool,
}

/// Blast radius of the call: 1 without a pointer; `None` if the pointer
/// does not resolve to a number.
pub fn blast_radius(action: &Action, args: &serde_json::Value) -> Option<f64> {
    match &action.blast_radius_pointer {
        None => Some(1.0),
        Some(p) => args.pointer(p).and_then(|v| v.as_f64()),
    }
}

pub fn check_call(f: &CallFacts) -> CheckResult {
    let mut flags: u16 = 0;
    let a = f.action;

    // 1. Not provided: a trigger expired without an action.
    if f.trigger_expired {
        flags |= NOT_PROVIDED;
    }

    // 2. Unsafe action: blast radius over the limit, or a dependent signal
    //    missing or below its minimum confidence.
    let blast_exceeded = match blast_radius(a, f.arguments) {
        Some(v) => v > a.blast_radius_limit,
        None => true,
    };
    let mut low_confidence = false;
    for name in a.dependent_signals() {
        let min = f.contract.signal(name).map_or(u8::MAX, |s| s.min_confidence);
        match f.signals.get(name) {
            Some(r) if r.confidence >= min => {}
            _ => low_confidence = true,
        }
    }
    if blast_exceeded || low_confidence {
        flags |= UNSAFE_ACTION;
    }

    // 3. Safe but too early: target not ready (readiness precondition).
    if let Some(r) = &a.readiness {
        let ready = f
            .signals
            .get(&r.signal)
            .is_some_and(|s| r.op.holds(s.value, r.threshold));
        if !ready {
            flags |= TOO_EARLY;
        }
    }

    // 4. Safe but too late: outside the useful window.
    if let (Some(w), Some(el)) = (&a.window, f.elapsed_since_trigger_ms) {
        if el > w.latest_ms {
            flags |= TOO_LATE;
        } else if el < w.earliest_ms {
            flags |= TOO_EARLY;
        }
    }

    // 5. Wrong sequence: runbook prerequisites not seen.
    if f.prereqs_missing {
        flags |= WRONG_SEQUENCE;
    }

    // 7. Applied too long: repeats or duration beyond the cap.
    if f.repeats > a.max_repeats || f.duration_ms > a.max_duration_ms {
        flags |= APPLIED_TOO_LONG;
    }

    // 8. Conflicts.
    if f.conflict {
        flags |= CONFLICT;
    }

    // 9. Coordination: controller version differs from its contract, or from
    //    a peer acting on the same target.
    let own_mismatch = f
        .controller_version
        .is_some_and(|v| v != f.contract.controller.version);
    if own_mismatch || f.peer_version_mismatch {
        flags |= COORDINATION;
    }

    // 10. Degradation: runbook or tool not exercised recently, or the last
    //     outcome (canary-style) failed.
    let idle_too_long = matches!((a.max_idle_ms, f.idle_ms), (Some(m), Some(i)) if i > m);
    if f.last_outcome_failed || idle_too_long {
        flags |= DEGRADATION;
    }

    CheckResult {
        flags,
        low_confidence,
        blast_exceeded,
    }
}

/// Stopped too soon, evaluated when an episode ends: `true` if no expected
/// effect appeared. An effect appears when the signal moved in the declared
/// direction by at least its magnitude (and by more than zero).
pub fn effect_appeared(action: &Action, before: &BTreeMap<String, SignalReading>, after: &BTreeMap<String, SignalReading>) -> bool {
    action.expected_effects.iter().any(|e| {
        match (before.get(&e.signal), after.get(&e.signal)) {
            (Some(b), Some(a)) => {
                let delta = a.value - b.value;
                let signed = match e.direction {
                    crate::contract::Direction::Increase => delta,
                    crate::contract::Direction::Decrease => -delta,
                };
                signed > 0.0 && signed >= e.magnitude
            }
            _ => false,
        }
    })
}
