//! Decision mapping: gate permit/defer/deny to allow/hold/deny, and the
//! contract validation rules.

use plausibility_control::gate::{decide, GateBackend, GateRequest, InProcessGate};
use plausibility_control::hazard::*;
use plausibility_control::{Contract, Decision, GateDecision};

fn req(flags: u16, blast_exceeded: bool) -> GateRequest {
    GateRequest {
        controller: "c".into(),
        action: "a".into(),
        target: "t".into(),
        flags,
        blast_exceeded,
        low_confidence: false,
    }
}

#[test]
fn permit_defer_deny_map_to_allow_hold_deny() {
    assert_eq!(Decision::from_gate(GateDecision::Permit), Decision::Allow);
    assert_eq!(Decision::from_gate(GateDecision::Defer), Decision::Hold);
    assert_eq!(Decision::from_gate(GateDecision::Deny), Decision::Deny);
    assert_eq!(Decision::Allow.as_str(), "allow");
    assert_eq!(Decision::Hold.as_str(), "hold");
    assert_eq!(Decision::Deny.as_str(), "deny");
}

#[test]
fn no_flags_permits() {
    assert_eq!(decide(&req(0, false)), GateDecision::Permit);
}

#[test]
fn each_hazard_maps_to_a_gate_decision() {
    // Deny: conflict, applied too long, wrong sequence, blast-radius unsafe.
    for f in [CONFLICT, APPLIED_TOO_LONG, WRONG_SEQUENCE] {
        assert_eq!(decide(&req(f, false)), GateDecision::Deny, "flag {f:#x}");
    }
    assert_eq!(decide(&req(UNSAFE_ACTION, true)), GateDecision::Deny);
    // Defer: low-confidence unsafe, timing, not provided, stopped, coordination, degradation.
    assert_eq!(decide(&req(UNSAFE_ACTION, false)), GateDecision::Defer);
    for f in [NOT_PROVIDED, TOO_EARLY, TOO_LATE, STOPPED_TOO_SOON, COORDINATION, DEGRADATION] {
        assert_eq!(decide(&req(f, false)), GateDecision::Defer, "flag {f:#x}");
    }
}

#[test]
fn deny_dominates_defer_when_both_present() {
    assert_eq!(decide(&req(TOO_EARLY | CONFLICT, false)), GateDecision::Deny);
}

#[test]
fn in_process_gate_issues_deterministic_receipt() {
    let mut g = InProcessGate;
    let a = g.evaluate(&req(TOO_EARLY, false));
    let b = g.evaluate(&req(TOO_EARLY, false));
    assert_eq!(a, b);
    assert_eq!(a.decision, GateDecision::Defer);
    assert_ne!(a.receipt, g.evaluate(&req(0, false)).receipt);
}

#[test]
fn hazard_names_cover_all_bits() {
    assert_eq!(names(ALL).len(), 10);
    assert_eq!(names(TOO_LATE), vec!["too_late"]);
}

const OK: &str = r#"{
  "contract_version": 1,
  "controller": {"id": "c", "kind": "ai", "version": "1", "runbook_version": "r1"},
  "signals": [{"name": "s", "min_confidence": 10}],
  "actions": [{"name": "a", "target": "/t", "blast_radius_limit": 1, "max_repeats": 1,
    "max_duration_ms": 10, "expected_effects": [{"signal": "s", "direction": "increase", "magnitude": 1, "deadline_ms": 5}]}],
  "low_confidence": {"policy": "hold"}
}"#;

#[test]
fn valid_contract_loads() {
    let c = Contract::from_json(OK).unwrap();
    assert_eq!(c.time_constant_ms(), 5);
}

#[test]
fn invalid_contracts_are_rejected() {
    let cases = [
        OK.replace("\"contract_version\": 1", "\"contract_version\": 2"),
        OK.replace("\"policy\": \"hold\"", "\"policy\": \"fallback\""),
        OK.replace("\"policy\": \"hold\"", "\"policy\": \"panic\""),
        OK.replace("\"direction\": \"increase\"", "\"direction\": \"up\""),
        OK.replace("\"min_confidence\": 10", "\"min_confidence\": 300"),
        OK.replace("\"target\": \"/t\"", "\"target\": \"t\""),
        OK.replace("\"signal\": \"s\", \"direction\"", "\"signal\": \"zz\", \"direction\""),
        OK.replace("\"max_repeats\": 1", "\"max_repeats\": 0"),
        OK.replace("\"low_confidence\"", "\"extra\": 1, \"low_confidence\""),
    ];
    for c in cases {
        assert!(Contract::from_json(&c).is_err(), "should reject: {c}");
    }
}
