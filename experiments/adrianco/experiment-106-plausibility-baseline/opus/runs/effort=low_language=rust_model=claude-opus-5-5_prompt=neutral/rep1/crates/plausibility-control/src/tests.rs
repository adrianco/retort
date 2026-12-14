use super::*;
use serde_json::json;

const S: i64 = 1_000_000_000;

fn contract(id: &str, plan: &str) -> Contract {
    Contract::from_json(
        &json!({
            "schema_version": 1,
            "controller_id": id,
            "kind": "ai",
            "version": "1.0",
            "plan_version": plan,
            "signals": [{"name": "api.rps", "min_confidence": 150}],
            "actions": [
                {"name": "scale_up", "target_selector": "deployment/payment-*", "blast_radius_limit": 5,
                 "max_repeats": 3, "max_duration_ns": 600 * S, "direction": 1, "useful_window_ns": 120 * S,
                 "conflicts_with": ["scale_down"], "max_idle_ns": 86400 * S},
                {"name": "scale_down", "target_selector": "deployment/payment-*", "direction": -1},
                {"name": "drain", "target_selector": "zone/*"},
                {"name": "failover", "target_selector": "zone/*", "readiness_precondition": "standby healthy"}
            ],
            "sequence": ["drain", "failover"],
            "low_confidence": {"policy": "hold"}
        })
        .to_string(),
    )
    .unwrap()
}

fn req(ctrl: &str, action: &str, target: &str, t: i64) -> ActionRequest {
    ActionRequest {
        controller: ctrl.into(),
        action: action.into(),
        target: target.into(),
        time_ns: t,
        blast_radius: 1,
        signal_confidence: [("api.rps".to_string(), 255u8)].into_iter().collect(),
        target_ready: true,
    }
}

fn filter() -> ControlFilter<LocalGate> {
    let mut f = ControlFilter::new(LocalGate);
    f.register(contract("agent", "runbook-7")).unwrap();
    f
}

#[test]
fn allows_a_clean_action() {
    let mut f = filter();
    let v = f.check(&req("agent", "scale_up", "deployment/payment-a", 0));
    assert_eq!(v.decision, Decision::Allow);
    assert_eq!(v.flags, 0);
    assert_eq!(v.receipt.len(), 16);
}

#[test]
fn unsafe_blast_radius_denies_and_low_confidence_holds() {
    let mut f = filter();
    let mut r = req("agent", "scale_up", "deployment/payment-a", 0);
    r.blast_radius = 50;
    let v = f.check(&r);
    assert_eq!(v.decision, Decision::Deny);
    assert_ne!(v.flags & UNSAFE, 0);
    let mut r = req("agent", "scale_up", "deployment/payment-a", 0);
    r.signal_confidence.insert("api.rps".into(), 40);
    let v = f.check(&r);
    assert_eq!(v.decision, Decision::Hold);
    assert!(v.reasons[0].contains("confidence"));
}

#[test]
fn fallback_and_escalate_policies() {
    let mut f = ControlFilter::new(LocalGate);
    let mut c = contract("agent", "p");
    c.low_confidence = LowConfidence { policy: LowConfidencePolicy::Fallback, fallback_action: Some("scale_down".into()) };
    f.register(c).unwrap();
    let mut r = req("agent", "scale_up", "deployment/payment-a", 0);
    r.signal_confidence.clear();
    let v = f.check(&r);
    assert_eq!(v.decision, Decision::Hold);
    assert_eq!(v.fallback.as_deref(), Some("scale_down"));

    let mut f = ControlFilter::new(LocalGate);
    let mut c = contract("agent", "p");
    c.low_confidence.policy = LowConfidencePolicy::Escalate;
    f.register(c).unwrap();
    let v = f.check(&r);
    assert_ne!(v.flags & ESCALATE, 0);
    assert_eq!(v.decision, Decision::Hold);
}

#[test]
fn target_outside_selector_or_unknown_action_is_unsafe() {
    let mut f = filter();
    assert_ne!(f.check(&req("agent", "scale_up", "deployment/db", 0)).flags & UNSAFE, 0);
    assert_ne!(f.check(&req("agent", "delete_all", "x", 0)).flags & UNSAFE, 0);
    assert_ne!(f.check(&req("nobody", "scale_up", "x", 0)).flags & UNSAFE, 0);
}

#[test]
fn too_early_and_wrong_sequence() {
    let mut f = filter();
    let v = f.check(&req("agent", "failover", "zone/b", 0));
    assert_ne!(v.flags & WRONG_SEQUENCE, 0);
    assert_eq!(v.decision, Decision::Deny);
    assert_eq!(f.check(&req("agent", "drain", "zone/b", 1)).decision, Decision::Allow);
    let mut r = req("agent", "failover", "zone/b", 2);
    r.target_ready = false;
    let v = f.check(&r);
    assert_eq!(v.flags, TOO_EARLY);
    assert_eq!(v.decision, Decision::Hold);
    assert_eq!(f.check(&req("agent", "failover", "zone/b", 3)).decision, Decision::Allow);
}

#[test]
fn too_late_and_not_provided() {
    let mut f = filter();
    f.trigger("agent", "scale_up", 0);
    let v = f.check(&req("agent", "scale_up", "deployment/payment-a", 200 * S));
    assert_ne!(v.flags & TOO_LATE, 0);
    f.trigger("agent", "scale_up", 300 * S);
    assert!(f.check_not_provided(310 * S).is_empty());
    let np = f.check_not_provided(500 * S);
    assert_eq!(np, vec![("agent".to_string(), "scale_up".to_string(), NOT_PROVIDED)]);
    assert!(f.check_not_provided(600 * S).is_empty(), "reported once");
}

#[test]
fn applied_too_long_after_max_repeats() {
    let mut f = filter();
    for i in 0..3 {
        assert_eq!(f.check(&req("agent", "scale_up", "deployment/payment-a", i * S)).decision, Decision::Allow);
    }
    let v = f.check(&req("agent", "scale_up", "deployment/payment-a", 4 * S));
    assert_ne!(v.flags & APPLIED_TOO_LONG, 0);
    // outside the duration window the count resets
    assert_eq!(f.check(&req("agent", "scale_up", "deployment/payment-a", 2000 * S)).decision, Decision::Allow);
}

#[test]
fn conflicts_and_coordination_between_controllers() {
    let mut f = filter();
    f.register(contract("autoscaler", "runbook-6")).unwrap();
    assert_eq!(f.check(&req("autoscaler", "scale_down", "deployment/payment-a", 0)).decision, Decision::Allow);
    let v = f.check(&req("agent", "scale_up", "deployment/payment-a", S));
    assert_ne!(v.flags & CONFLICT, 0);
    assert_ne!(v.flags & COORDINATION, 0);
    assert_eq!(v.decision, Decision::Deny);
}

#[test]
fn degradation_and_stopped_too_soon() {
    let mut f = filter();
    assert!(f.check_degradation(0).contains(&("agent".into(), "scale_up".into())));
    f.check(&req("agent", "scale_up", "deployment/payment-a", 0));
    assert!(f.check_degradation(S).is_empty());
    assert!(!f.check_degradation(100_000 * S).is_empty());
    assert_eq!(f.end_action(false), STOPPED_TOO_SOON);
    assert_eq!(f.end_action(true), 0);
}

#[test]
fn receipts_chain_and_differ() {
    let mut a = filter();
    let mut b = filter();
    let r1 = a.check(&req("agent", "scale_up", "deployment/payment-a", 0)).receipt;
    let r2 = a.check(&req("agent", "scale_up", "deployment/payment-a", 1)).receipt;
    assert_ne!(r1, r2);
    b.check(&req("agent", "scale_up", "deployment/payment-a", 0));
    b.check(&req("agent", "scale_up", "deployment/payment-a", 1));
    assert_eq!(a.receipt_head(), b.receipt_head(), "deterministic replay");
}

#[test]
fn contract_validation() {
    let mut c = contract("x", "p");
    c.sequence.push("nope".into());
    assert!(c.validate().is_err());
    let mut c = contract("x", "p");
    c.schema_version = 9;
    assert!(c.validate().is_err());
}

#[test]
fn derives_contract_from_hpa() {
    let hpa = json!({
        "apiVersion": "autoscaling/v2", "kind": "HorizontalPodAutoscaler",
        "metadata": {"name": "payment", "generation": 4},
        "spec": {"scaleTargetRef": {"kind": "Deployment", "name": "payment"}, "minReplicas": 2, "maxReplicas": 12,
                 "metrics": [{"type": "Resource", "resource": {"name": "cpu", "target": {"type": "Utilization", "averageUtilization": 60}}}],
                 "behavior": {"scaleDown": {"stabilizationWindowSeconds": 120}}}
    });
    let c = from_hpa(&hpa).unwrap();
    c.validate().unwrap();
    assert_eq!(c.controller_id, "hpa/payment");
    assert_eq!(c.plan_version, "generation-4");
    assert_eq!(c.signals[0].name, "cpu");
    assert_eq!(c.action("scale_up").unwrap().blast_radius_limit, 10);
    assert_eq!(c.action("scale_down").unwrap().max_duration_ns, 120 * S);
    assert_eq!(c.action("scale_up").unwrap().target_selector, "deployment/payment");
}

#[test]
fn derives_contract_from_openslo() {
    let slo = json!({"apiVersion": "openslo/v1", "kind": "SLO", "metadata": {"name": "checkout-latency"},
                     "spec": {"service": "checkout", "indicatorRef": "checkout-p99"}});
    let c = from_openslo(&slo).unwrap();
    assert_eq!(c.signals[0].name, "checkout-p99");
    assert_eq!(c.low_confidence.policy, LowConfidencePolicy::Escalate);
    assert!(from_openslo(&json!({"kind": "Service"})).is_err());
}

#[test]
fn mcp_proxy_forwards_allowed_and_rejects_denied() {
    let mut f = filter();
    let map = mcp::ToolMap { controller: "agent".into(), tools: [("k8s_scale".to_string(), "scale_up".to_string())].into_iter().collect() };
    let conf: HashMap<String, u8> = [("api.rps".to_string(), 255u8)].into_iter().collect();
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "k8s_scale", "arguments": {"target": "deployment/payment-a", "count": 2}}});
    assert!(matches!(mcp::handle(&mut f, &map, &call, 0, &conf), mcp::ProxyResult::Forward(..)));
    let big = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "k8s_scale", "arguments": {"target": "deployment/payment-a", "count": 99}}});
    match mcp::handle(&mut f, &map, &big, 1, &conf) {
        mcp::ProxyResult::Reply(v) => {
            assert_eq!(v["error"]["data"]["decision"], "deny");
            assert_eq!(v["id"], 2);
        }
        _ => panic!("should be denied"),
    }
    let unknown = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "rm_rf", "arguments": {}}});
    assert!(matches!(mcp::handle(&mut f, &map, &unknown, 2, &conf), mcp::ProxyResult::Reply(_)));
    let list = json!({"jsonrpc": "2.0", "id": 4, "method": "tools/list"});
    assert!(matches!(mcp::handle(&mut f, &map, &list, 3, &conf), mcp::ProxyResult::Forward(..)));
}

#[test]
fn schema_file_parses_and_names_required_fields() {
    let s: serde_json::Value = serde_json::from_str(include_str!("../../../schemas/control-contract.schema.json")).unwrap();
    let req: Vec<&str> = s["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    for k in ["schema_version", "controller_id", "kind", "version", "plan_version", "signals", "actions"] {
        assert!(req.contains(&k), "{k}");
    }
}
