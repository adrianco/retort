//! One test per control hazard (ADR 13 / DESIGN.md), plus the happy path.

mod common;
use common::*;

use plausibility_control::hazard::*;
use plausibility_control::{Decision, GateDecision};
use serde_json::json;
use std::collections::BTreeMap;
use plausibility_control::SignalReading;

fn one(hazard: u16, flags: u16) -> bool {
    flags & hazard != 0
}

#[test]
fn happy_path_allows_with_no_flags() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("scale_up", &args("svc-a", 2), &ev_ok("scaler-1", 1000));
    assert_eq!(o.flags, 0, "{}", o.reason);
    assert_eq!(o.decision, Decision::Allow);
    assert_eq!(o.gate, GateDecision::Permit);
    assert!(o.receipt.starts_with("unsigned-fnv1a:"));
}

#[test]
fn unknown_controller_and_unmapped_tool_are_denied_without_gate() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("scale_up", &args("svc-a", 1), &ev_ok("nobody", 0));
    assert_eq!(o.decision, Decision::Deny);
    assert!(o.receipt.is_empty());
    let o = p.call("delete_everything", &args("svc-a", 1), &ev_ok("scaler-1", 0));
    assert_eq!(o.decision, Decision::Deny);
    assert!(o.reason.contains("not mapped"));
}

#[test]
fn not_provided_when_trigger_expires_without_action() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    // Trigger fires at t=0 with a 2000 ms deadline; the next call is at t=3000.
    let fired = ev("scaler-1", Some("2.0"), 0, healthy(), json!([{"signal": "queue", "at_ms": 0}]));
    p.observe(&fired).unwrap();
    let late = ev_ok("scaler-1", 3000);
    let o = p.call("scale_down", &args("svc-a", 1), &late);
    assert!(one(NOT_PROVIDED, o.flags), "flags={:#x}", o.flags);
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn not_provided_cleared_when_action_follows_within_deadline() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let fired = ev("scaler-1", Some("2.0"), 0, healthy(), json!([{"signal": "queue", "at_ms": 0}]));
    p.observe(&fired).unwrap();
    let o = p.call("scale_down", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    assert!(!one(NOT_PROVIDED, o.flags), "flags={:#x}", o.flags);
}

#[test]
fn unsafe_action_from_blast_radius_is_denied() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("scale_up", &args("svc-a", 5), &ev_ok("scaler-1", 1000));
    assert!(one(UNSAFE_ACTION, o.flags));
    assert_eq!(o.decision, Decision::Deny);
    assert_eq!(o.gate, GateDecision::Deny);
}

#[test]
fn unsafe_action_from_low_confidence_signal_is_held_and_policy_applies() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", json!({"policy": "fallback", "fallback_action": "scale_down"}))]);
    let mut s = healthy();
    s["queue"] = json!({"value": 50.0, "confidence": 40}); // below min 100
    let o = p.call("scale_up", &args("svc-a", 1), &ev("scaler-1", Some("2.0"), 1000, s, json!([])));
    assert!(one(UNSAFE_ACTION, o.flags));
    assert_eq!(o.decision, Decision::Hold);
    assert_eq!(o.fallback_action.as_deref(), Some("scale_down"));
    assert!(!o.escalate);
}

#[test]
fn unsafe_action_from_missing_signal_and_escalate_policy() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", json!({"policy": "escalate"}))]);
    let mut s = healthy();
    s.as_object_mut().unwrap().remove("queue");
    let o = p.call("scale_up", &args("svc-a", 1), &ev("scaler-1", Some("2.0"), 1000, s, json!([])));
    assert!(one(UNSAFE_ACTION, o.flags));
    assert_eq!(o.decision, Decision::Hold);
    assert!(o.escalate);
}

#[test]
fn too_early_when_target_not_ready() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let mut s = healthy();
    s["ready"] = json!({"value": 0.0, "confidence": 240});
    let o = p.call("scale_up", &args("svc-a", 1), &ev("scaler-1", Some("2.0"), 1000, s, json!([])));
    assert!(one(TOO_EARLY, o.flags));
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn too_late_outside_useful_window() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    // Trigger at t=0, window latest is 5000 ms, call at t=6000.
    p.observe(&ev("scaler-1", Some("2.0"), 0, healthy(), json!([{"signal": "queue", "at_ms": 0}]))).unwrap();
    let o = p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 6000));
    assert!(one(TOO_LATE, o.flags), "flags={:#x}", o.flags);
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn wrong_sequence_when_runbook_prerequisite_missing() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("restart", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    assert!(one(WRONG_SEQUENCE, o.flags));
    assert_eq!(o.decision, Decision::Deny);
    // After scale_up in the runbook order, restart is permitted.
    let up = p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 2000));
    assert_eq!(up.decision, Decision::Allow);
    let r = p.call("restart", &args("svc-a", 1), &ev_ok("scaler-1", 3000));
    assert!(!one(WRONG_SEQUENCE, r.flags), "flags={:#x}", r.flags);
}

#[test]
fn stopped_too_soon_when_effect_absent_at_end() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    assert_eq!(o.decision, Decision::Allow);
    // Queue unchanged at end: effect (decrease by 10) did not appear.
    let end = p
        .end_action("scaler-1", "scale_up", "svc-a", 2000, &healthy_map())
        .unwrap();
    assert!(one(STOPPED_TOO_SOON, end.flags));
    assert_eq!(end.observations.len(), 1);
}

#[test]
fn stopped_too_soon_not_raised_when_effect_appears() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    let mut after = healthy_map();
    after.insert("queue".into(), SignalReading { value: 30.0, confidence: 230 });
    let end = p.end_action("scaler-1", "scale_up", "svc-a", 2000, &after).unwrap();
    assert_eq!(end.flags, 0);
}

#[test]
fn applied_too_long_by_repeats_and_by_duration() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    assert_eq!(p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000)).decision, Decision::Allow);
    assert_eq!(p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1100)).decision, Decision::Allow);
    let third = p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1200));
    assert!(one(APPLIED_TOO_LONG, third.flags), "repeats: flags={:#x}", third.flags);
    assert_eq!(third.decision, Decision::Deny);

    // Duration: a new episode on another target, ending too late.
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    p.call("scale_up", &args("svc-b", 1), &ev_ok("scaler-1", 1000));
    let late = p.call("scale_up", &args("svc-b", 1), &ev_ok("scaler-1", 1000 + 60_001));
    assert!(one(APPLIED_TOO_LONG, late.flags), "duration: flags={:#x}", late.flags);
}

#[test]
fn conflict_between_controllers_on_one_target() {
    let mut p = proxy_with(&[
        contract("scaler-1", "2.0", hold()),
        contract("scaler-2", "2.0", hold()),
    ]);
    assert_eq!(p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000)).decision, Decision::Allow);
    // scaler-2 scales down the same target, which conflicts with scale_up.
    let o = p.call("scale_down", &args("svc-a", 1), &ev_ok("scaler-2", 1100));
    assert!(one(CONFLICT, o.flags), "flags={:#x}", o.flags);
    assert_eq!(o.decision, Decision::Deny);
    // A different target does not conflict.
    let other = p.call("scale_down", &args("svc-z", 1), &ev_ok("scaler-2", 1200));
    assert!(!one(CONFLICT, other.flags));
}

#[test]
fn coordination_when_controller_version_differs() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let o = p.call("scale_up", &args("svc-a", 1), &ev("scaler-1", Some("1.9"), 1000, healthy(), json!([])));
    assert!(one(COORDINATION, o.flags));
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn coordination_when_peer_on_same_target_runs_another_version() {
    let mut p = proxy_with(&[
        contract("scaler-1", "2.0", hold()),
        contract("scaler-2", "2.1", hold()),
    ]);
    assert_eq!(p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000)).decision, Decision::Allow);
    let o = p.call("scale_up", &args("svc-a", 1), &ev("scaler-2", Some("2.1"), 1100, healthy(), json!([])));
    assert!(one(COORDINATION, o.flags), "flags={:#x}", o.flags);
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn degradation_after_failed_outcome() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    p.end_action("scaler-1", "scale_up", "svc-a", 2000, &healthy_map()).unwrap();
    let o = p.call("scale_up", &args("svc-b", 1), &ev_ok("scaler-1", 3000));
    assert!(one(DEGRADATION, o.flags), "flags={:#x}", o.flags);
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn degradation_when_action_not_exercised_recently() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    p.call("scale_up", &args("svc-a", 1), &ev_ok("scaler-1", 1000));
    p.end_action("scaler-1", "scale_up", "svc-a", 1500, &healthy_map_after()).unwrap();
    // max_idle_ms is 100000; the next exercise is 200000 ms later.
    let o = p.call("scale_up", &args("svc-b", 1), &ev_ok("scaler-1", 201_500));
    assert!(one(DEGRADATION, o.flags), "flags={:#x}", o.flags);
}

#[test]
fn json_rpc_tools_call_returns_decision_and_flags() {
    let mut p = proxy_with(&[contract("scaler-1", "2.0", hold())]);
    let req = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {
            "name": "scale_up",
            "arguments": {"service": "svc-a", "count": 9},
            "plausibility": {"controller": "scaler-1", "controller_version": "2.0", "now_ms": 1000,
                "signals": {"ready": {"value": 1, "confidence": 240}, "queue": {"value": 50, "confidence": 230}}}
        }
    });
    let resp: serde_json::Value = serde_json::from_str(&p.handle_request(&req.to_string())).unwrap();
    assert_eq!(resp["id"], 7);
    assert_eq!(resp["result"]["decision"], "deny");
    assert_eq!(resp["result"]["isError"], true);
    assert!(resp["result"]["hazards"].as_array().unwrap().iter().any(|h| h == "unsafe_action"));
}

#[test]
fn json_rpc_errors() {
    let mut p = proxy_with(&[]);
    let bad: serde_json::Value = serde_json::from_str(&p.handle_request("{nope")).unwrap();
    assert_eq!(bad["error"]["code"], -32700);
    let nm: serde_json::Value = serde_json::from_str(&p.handle_request(r#"{"jsonrpc":"2.0","id":1,"method":"x"}"#)).unwrap();
    assert_eq!(nm["error"]["code"], -32601);
    let np: serde_json::Value = serde_json::from_str(&p.handle_request(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"a"}}"#)).unwrap();
    assert_eq!(np["error"]["code"], -32602);
}

#[test]
fn json_rpc_load_contract_and_end_action() {
    let mut p = proxy_with(&[]);
    let c: serde_json::Value = serde_json::from_str(&contract("scaler-1", "2.0", hold())).unwrap();
    let load = json!({"jsonrpc": "2.0", "id": 1, "method": "plausibility/load_contract", "params": c});
    let r: serde_json::Value = serde_json::from_str(&p.handle_request(&load.to_string())).unwrap();
    assert_eq!(r["result"]["loaded"], "scaler-1");
    let end = json!({"jsonrpc": "2.0", "id": 2, "method": "plausibility/end_action",
        "params": {"controller": "scaler-1", "action": "scale_up", "target": "svc-a", "now_ms": 5, "signals": {}}});
    let r: serde_json::Value = serde_json::from_str(&p.handle_request(&end.to_string())).unwrap();
    assert!(r["error"]["message"].as_str().unwrap().contains("no open episode"));
}

fn healthy_map() -> BTreeMap<String, SignalReading> {
    serde_json::from_value(healthy()).unwrap()
}

fn healthy_map_after() -> BTreeMap<String, SignalReading> {
    let mut m = healthy_map();
    m.insert("queue".into(), SignalReading { value: 30.0, confidence: 230 });
    m
}
