use super::*;
use std::collections::HashMap;

fn contract() -> ControlContract {
    let p = format!("{}/../../schemas/examples/autoscaler.json", env!("CARGO_MANIFEST_DIR"));
    ControlContract::from_json(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn filter() -> ControlFilter {
    let mut f = ControlFilter::default();
    f.register(contract()).unwrap();
    f.observe_signal("api.a.latency_ms", 120.0, 255);
    f.observe_signal("api.a.rps", 900.0, 239);
    f.observe_signal("api.a.capacity", 3.0, 255);
    f
}

fn req(action: &str, t: f64) -> ActionRequest {
    ActionRequest {
        controller: "autoscaler/api".into(), action: action.into(), target: "api.a".into(), time_s: t,
        blast_radius: 2, duration_s: 0.0, controller_version: "1.4.0".into(), plan_version: "hpa-gen-7".into(),
    }
}

#[test]
fn contract_schema_file_parses_and_validates() {
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{}/../../schemas/control-contract.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    // every top-level property of the Rust type is declared in the schema
    let c = serde_json::to_value(contract()).unwrap();
    for k in c.as_object().unwrap().keys() {
        assert!(schema["properties"].get(k).is_some(), "{k} not in schema");
    }
    let mut bad = contract();
    bad.low_confidence_policy = Some(LowConfidencePolicy { policy: Policy::Fallback, fallback_action: None });
    assert!(bad.validate().is_err());
    assert!(ControlContract::from_json(r#"{"schema_version":1,"controller_id":"x","kind":"ai","version":"1","signals":[],"actions":[],"bogus":1}"#).is_err());
}

#[test]
fn clean_action_is_allowed_with_receipt() {
    let mut f = filter();
    let d = f.check(&req("scale_up", 10.0));
    assert_eq!(d.outcome, Outcome::Allow, "{:?}", d.reasons);
    assert_eq!(d.flags, 0);
    assert!(d.receipt.contains("connected"));
    assert_eq!(d.to_bytes()[1], 0);
}

#[test]
fn each_control_hazard_is_flagged() {
    // unsafe: blast radius
    let mut f = filter();
    let mut r = req("scale_up", 1.0);
    r.blast_radius = 50;
    let d = f.check(&r);
    assert!(d.flags & UNSAFE != 0 && d.outcome == Outcome::Deny);

    // unsafe via low confidence -> contract fallback policy, gate defers
    let mut f = filter();
    f.observe_signal("api.a.latency_ms", 120.0, 40);
    let d = f.check(&req("scale_up", 1.0));
    assert_eq!(d.outcome, Outcome::Hold);
    assert_eq!(d.fallback_action.as_deref(), Some("hold_replicas"));
    assert!(d.receipt.contains("partitioned") || d.gate != GateDecision::Permit);

    // too early
    let mut f = filter();
    f.observe_signal("api.a.capacity", 0.0, 255);
    let d = f.check(&req("scale_up", 1.0));
    assert!(d.flags & TOO_EARLY != 0 && d.outcome == Outcome::Hold);

    // too late and not provided
    let mut f = filter();
    f.trigger("autoscaler/api", "scale_up", 0.0, 60.0);
    assert_eq!(f.check_deadlines(30.0).len(), 0);
    let nf = f.check_deadlines(61.0);
    assert_eq!(nf[0].2, NOT_PROVIDED);
    let d = f.check(&req("scale_up", 200.0));
    assert!(d.flags & TOO_LATE != 0);

    // wrong sequence
    let mut f = filter();
    let d = f.check(&req("scale_down", 1.0));
    assert!(d.flags & WRONG_SEQUENCE != 0 && d.outcome == Outcome::Deny);

    // applied too long (repeats) and duration
    let mut f = filter();
    for t in 0..3 {
        assert_eq!(f.check(&req("scale_up", t as f64)).outcome, Outcome::Allow);
    }
    assert!(f.check(&req("scale_up", 4.0)).flags & APPLIED_TOO_LONG != 0);
    let mut f = filter();
    f.check(&req("scale_up", 0.0));
    let mut r = req("scale_down", 5.0);
    r.duration_s = 9999.0;
    assert!(f.check(&r).flags & APPLIED_TOO_LONG != 0);

    // conflicts: a second controller scales the same target down
    let mut f = filter();
    let mut other = contract();
    other.controller_id = "ai-sre".into();
    other.actions[1].after.clear();
    f.register(other).unwrap();
    f.check(&req("scale_up", 0.0));
    let mut r = req("scale_down", 10.0);
    r.controller = "ai-sre".into();
    let d = f.check(&r);
    assert!(d.flags & CONFLICTS != 0 && d.outcome == Outcome::Deny);

    // coordination: stale version
    let mut f = filter();
    let mut r = req("scale_up", 1.0);
    r.plan_version = "hpa-gen-6".into();
    assert!(f.check(&r).flags & COORDINATION != 0);

    // degradation: not exercised for a long time, and failing canaries
    let mut f = filter();
    let d = f.check(&req("scale_up", 90.0 * 86400.0));
    assert!(d.flags & DEGRADATION != 0);
    let mut f = filter();
    f.canary_failed("autoscaler/api");
    assert!(f.check(&req("scale_up", 1.0)).flags & DEGRADATION != 0);

    // stopped too soon
    let mut f = filter();
    f.check(&req("scale_up", 0.0));
    let base = HashMap::from([("api.a.latency_ms".to_string(), 120.0)]);
    f.observe_signal("api.a.latency_ms", 118.0, 255);
    assert_eq!(f.end_action("autoscaler/api", "scale_up", &base), STOPPED_TOO_SOON);
    f.observe_signal("api.a.latency_ms", 80.0, 255);
    assert_eq!(f.end_action("autoscaler/api", "scale_up", &base), 0);
}

#[test]
fn unknown_controller_is_unchecked_and_held() {
    let mut f = filter();
    let mut r = req("scale_up", 1.0);
    r.controller = "nobody".into();
    let d = f.check(&r);
    assert_eq!(d.flags, UNCHECKED);
    assert_eq!(d.outcome, Outcome::Hold);
}

#[test]
fn mcp_proxy_blocks_and_forwards() {
    let mut p = McpProxy { filter: filter(), controller: "autoscaler/api".into(), version: "1.4.0".into(), plan_version: "hpa-gen-7".into() };
    let call = |n: u64| serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"k8s_scale_up","arguments":{"target":"api.a","count":n}}});
    let (fwd, v) = p.handle(&call(1), 1.0);
    assert!(fwd && v["params"]["_meta"]["plausibility"]["outcome"] == "allow");
    let (fwd, v) = p.handle(&call(99), 2.0);
    assert!(!fwd && v["error"]["data"]["outcome"] == "deny");
    let (fwd, _) = p.handle(&serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), 3.0);
    assert!(fwd);
}

#[test]
fn importers_produce_valid_contracts() {
    let hpa = r#"{"apiVersion":"autoscaling/v2","kind":"HorizontalPodAutoscaler",
      "metadata":{"name":"api","namespace":"pay","resourceVersion":"812","generation":3},
      "spec":{"scaleTargetRef":{"kind":"Deployment","name":"api"},"minReplicas":2,"maxReplicas":10,
      "metrics":[{"type":"Resource","resource":{"name":"cpu","target":{"type":"Utilization","averageUtilization":70}}}],
      "behavior":{"scaleDown":{"stabilizationWindowSeconds":300}}}}"#;
    let c = from_hpa(hpa).unwrap();
    assert_eq!(c.controller_id, "hpa/pay/api");
    assert_eq!(c.actions[0].blast_radius_limit, Some(8));
    assert_eq!(c.signals[0].signal, "api.cpu");
    let slo = r#"{"apiVersion":"openslo/v1","kind":"SLO","metadata":{"name":"checkout-latency"},
      "spec":{"service":"payment","indicatorRef":"latency_ms","timeWindow":[{"duration":"28d","isRolling":true}]}}"#;
    let c = from_openslo(slo).unwrap();
    assert_eq!(c.kind, ControllerKind::Human);
    assert_eq!(c.signals[0].signal, "payment.latency_ms");
    assert!(from_openslo(r#"{"kind":"Service"}"#).is_err());
}
