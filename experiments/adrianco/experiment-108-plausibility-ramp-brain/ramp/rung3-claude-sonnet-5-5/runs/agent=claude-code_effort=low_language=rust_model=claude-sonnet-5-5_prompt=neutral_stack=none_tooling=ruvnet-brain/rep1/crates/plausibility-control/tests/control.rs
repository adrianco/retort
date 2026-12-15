use plausibility_control::*;
use mcp_gate::*;

const CONTRACT: &str = r#"{
 "schema_version":1,
 "controller":{"id":"agent-1","kind":"ai","version":"1.0","runbook_version":"rb1","runbook":["drain","restart","restore"]},
 "signals":[{"name":"error_rate","min_confidence":200}],
 "actions":[
  {"name":"drain","target":"svc-*","blast_radius_limit":10,"max_repeats":2,"expected_effect":{"signal":"error_rate","direction":"down","magnitude":0.1,"deadline_ms":1000}},
  {"name":"restart","tool":"restart_pod","target":"svc-*","readiness":{"signal":"ready","min":1,"max":1},"window":{"earliest_ms":100,"latest_ms":5000},"conflicts_with":["scale_up"]},
  {"name":"restore","target":"svc-*"}],
 "triggers":[{"name":"alert","action":"drain","deadline_ms":1000},{"name":"ra","action":"restart","deadline_ms":9000}],
 "low_confidence":{"policy":"fallback","fallback_action":"restore"}}"#;

fn req(tool: &str, now: u64, conf: u8) -> ActionRequest {
    ActionRequest { controller: "agent-1".into(), tool: tool.into(), target: "svc-a".into(), blast_radius: 1, now_ms: now,
        signals: vec![SignalRead { name: "error_rate".into(), confidence: conf, value: 0.5 }, SignalRead { name: "ready".into(), confidence: 255, value: 1.0 }],
        runbook_version: None }
}
fn checker() -> Checker { let mut c = Checker::new(); c.register(Contract::from_json(CONTRACT).unwrap()).unwrap(); c }

#[test]
fn contract_matches_schema_fields_and_rejects_bad() {
    let schema: serde_json::Value = serde_json::from_str(include_str!("../../../schemas/control-contract.schema.json")).unwrap();
    let props = schema["properties"].as_object().unwrap();
    let c: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
    for k in c.as_object().unwrap().keys() { assert!(props.contains_key(k), "{k}"); }
    assert!(Contract::from_json(&CONTRACT.replace("\"fallback\"", "\"panic\"")).is_err());
    assert!(Contract::from_json(&CONTRACT.replace("\"ai\"", "\"cat\"")).is_err());
}

#[test]
fn clean_sequence_has_no_flags() {
    let mut c = checker();
    assert_eq!(c.check(&req("drain", 0, 255)).0, 0);
    c.effect_observed("agent-1", "drain", true);
    assert_eq!(c.check(&req("restart_pod", 500, 255)).0, 0);
}

#[test]
fn unsafe_blast_radius_and_low_confidence() {
    let mut c = checker();
    let mut r = req("drain", 0, 255); r.blast_radius = 99;
    assert_ne!(c.check(&r).0 & CF_UNSAFE, 0);
    assert_eq!(c.local_decision("agent-1", CF_UNSAFE | CF_CONFLICT), Decision::Deny);
    let (f, fb) = c.check(&req("drain", 1, 10));
    assert_ne!(f & CF_UNSAFE, 0);
    assert_eq!(fb.as_deref(), Some("restore"));
    assert_eq!(c.local_decision("agent-1", f & CF_UNSAFE), Decision::Hold);
}

#[test]
fn early_late_sequence_repeats_stopped() {
    let mut c = checker();
    c.fire_trigger("agent-1", "alert", 0);
    // restart before drain: wrong sequence; ready ok
    c.fire_trigger("agent-1", "ra", 0);
    let (f, _) = c.check(&req("restart_pod", 10, 255));
    assert_ne!(f & CF_WRONG_SEQUENCE, 0);
    assert_ne!(f & CF_TOO_EARLY, 0); // before earliest window
    let mut c = checker();
    c.fire_trigger("agent-1", "ra", 0);
    c.check(&req("drain", 0, 255));
    c.effect_observed("agent-1", "drain", true);
    let (f, _) = c.check(&req("restart_pod", 10_000, 255));
    assert_ne!(f & CF_TOO_LATE, 0);
    // readiness
    let mut r = req("restart_pod", 600, 255); r.signals[1].value = 0.0;
    let (f, _) = checker().check(&r);
    assert_ne!(f & CF_TOO_EARLY, 0);
    // repeats
    let mut c = checker();
    c.check(&req("drain", 0, 255)); c.check(&req("drain", 1, 255));
    assert_ne!(c.check(&req("drain", 2, 255)).0 & CF_APPLIED_TOO_LONG, 0);
    // stopped too soon: drain effect not seen, move on
    let mut c = checker();
    c.check(&req("drain", 0, 255));
    assert_ne!(c.check(&req("restart_pod", 500, 255)).0 & CF_STOPPED_TOO_SOON, 0);
}

#[test]
fn not_provided_after_deadline() {
    let mut c = checker();
    c.fire_trigger("agent-1", "alert", 0);
    assert!(c.overdue(500).is_empty());
    assert_eq!(c.overdue(1500), vec![("agent-1".to_string(), "alert".to_string())]);
    c.check(&req("drain", 1600, 255));
    assert!(c.overdue(1700).is_empty());
}

#[test]
fn conflict_coordination_and_degradation() {
    let mut c = checker();
    let other = CONTRACT.replace("agent-1", "agent-2").replace("rb1", "rb2").replace("\"drain\",\"restart\",\"restore\"", "")
        .replace("\"runbook\":[]", "\"runbook\":[]");
    let other = other.replace("{\"name\":\"restore\",\"target\":\"svc-*\"}", "{\"name\":\"scale_up\",\"target\":\"svc-*\"}");
    c.register(Contract::from_json(&other).unwrap()).unwrap();
    let mut r = req("scale_up", 0, 255); r.controller = "agent-2".into();
    c.check(&r);
    c.check(&req("drain", 0, 255));
    let (f, _) = c.check(&req("restart_pod", 500, 255));
    assert_ne!(f & CF_CONFLICT, 0);
    assert_ne!(f & CF_COORDINATION, 0);
    // degradation: stale tool
    let mut c = checker();
    c.stale_ms = 1000;
    c.check(&req("drain", 0, 255));
    c.effect_observed("agent-1", "drain", true);
    assert_ne!(c.check(&req("drain", 5000, 255)).0 & CF_DEGRADATION, 0);
    let mut c = checker();
    c.canary_failed.insert("restore".into(), true);
    assert_ne!(c.check(&req("restore", 0, 255)).0 & CF_DEGRADATION, 0);
}

#[test]
fn gate_decision_mapping() {
    let w = |s: &str| serde_json::json!({"structural":{"cut_value":1.0,"partition":s,"critical_edges":0,"boundary":[]},"predictive":{"set_size":1,"coverage":0.9},"evidential":{"e_value":1.0,"verdict":"x"}});
    let _ = w;
    // end-to-end through the real gate: decision is one of the three mapped values and carries a receipt
    let rt = tokio::runtime::Runtime::new().unwrap();
    let mut p = ControlProxy::new();
    p.checker.register(Contract::from_json(CONTRACT).unwrap()).unwrap();
    let res = rt.block_on(p.handle(&req("drain", 0, 255)));
    assert!(res.gate.is_some(), "gate must answer: {res:?}");
    assert!(res.receipt_sequence.is_some());
    let expect = match res.gate.as_deref().unwrap() { "permit" => Decision::Allow, "defer" => Decision::Hold, _ => Decision::Deny };
    assert_eq!(res.decision, expect);
    // hazards override a permissive gate
    let mut r = req("drain", 1, 255); r.blast_radius = 100;
    let res = rt.block_on(p.handle(&r));
    assert_ne!(res.decision, Decision::Allow);
    assert!(res.flag_names.contains(&"unsafe"));
}

#[test]
fn importers_produce_valid_contracts() {
    let hpa = serde_json::json!({"metadata":{"name":"web"},"spec":{"scaleTargetRef":{"name":"web"},"maxReplicas":10,"metrics":[{"resource":{"name":"cpu"}}]}});
    let c = plausibility_control::import::from_hpa(&hpa).unwrap();
    assert_eq!(c.actions[0].blast_radius_limit, Some(10));
    assert_eq!(c.signals[0].name, "cpu");
    let slo = serde_json::json!({"apiVersion":"openslo/v1","metadata":{"name":"lat"},"spec":{"service":"api","objectives":[{"displayName":"p99"}]}});
    assert_eq!(plausibility_control::import::from_openslo(&slo).unwrap().controller.kind, "human");
    let _ = McpGateTools::list_tools();
}
