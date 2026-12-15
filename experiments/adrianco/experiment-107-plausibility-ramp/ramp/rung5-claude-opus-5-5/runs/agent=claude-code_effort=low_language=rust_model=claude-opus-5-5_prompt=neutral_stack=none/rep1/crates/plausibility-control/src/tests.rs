use super::*;

const S: i64 = 1_000_000_000;

fn autoscaler() -> Contract {
    parse_contract(r#"{
      "schema_version": 1, "controller_id": "autoscaler", "kind": "automated", "version": "1.4", "config_version": "cfg-7",
      "signals": [{"series": "payment.latency_ms", "min_confidence": 128}],
      "actions": [
        {"name": "scale_up", "target": "deployment/payment*", "direction": "up", "blast_radius_limit": 5,
         "ready": {"series": "payment.ready", "min": 1}, "useful_window_ms": 60000, "trigger_deadline_ms": 30000,
         "max_repeats": 3, "repeat_window_ms": 600000, "exercise_within_ms": 86400000},
        {"name": "drain", "target": "deployment/*"},
        {"name": "restart", "target": "deployment/*", "after": ["drain"]}
      ],
      "effects": [{"action": "scale_up", "signal": "payment.latency_ms", "direction": "down", "magnitude": 20, "deadline_ms": 60000}],
      "low_confidence_policy": "fallback", "fallback_action": "drain"
    }"#).unwrap()
}

fn ai_agent() -> Contract {
    let mut c = autoscaler();
    c.controller_id = "ai-sre".into(); c.kind = ControllerKind::Ai; c.version = "0.9".into(); c.config_version = "prompt-3".into();
    c.actions[0].name = "scale_down".into(); c.actions[0].direction = Direction::Down; c.actions[0].exercise_within_ms = None;
    c.effects.clear();
    c
}

fn setup() -> ControlFilter {
    let mut f = ControlFilter::new();
    f.add_contract(autoscaler());
    f.update_signal("payment.latency_ms", SignalState { value: 120.0, confidence: 255, time_ns: 0 });
    f.update_signal("payment.ready", SignalState { value: 1.0, confidence: 255, time_ns: 0 });
    f
}

fn req(c: &str, a: &str, t: &str, br: u32, now: i64) -> Request { Request { controller: c.into(), action: a.into(), target: t.into(), blast_radius: br, now_ns: now } }

#[test]
fn schema_file_is_valid_json_and_names_fields() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schemas/control-contract.schema.json")).unwrap();
    let j = plausibility_io::json::parse(&text).unwrap();
    for k in ["controller_id", "signals", "actions", "effects", "low_confidence_policy"] { assert!(j.get("properties").unwrap().get(k).is_some(), "{k}"); }
}

#[test]
fn contract_validation() {
    assert!(parse_contract(r#"{"schema_version":2}"#).is_err());
    assert!(parse_contract(r#"{"schema_version":1,"controller_id":"x","kind":"robot","version":"1","signals":[],"actions":[],"low_confidence_policy":"hold"}"#).is_err());
    let bad_effect = r#"{"schema_version":1,"controller_id":"x","kind":"ai","version":"1","signals":[],"actions":[],"effects":[{"action":"nope","signal":"s","direction":"up","deadline_ms":1}],"low_confidence_policy":"hold"}"#;
    assert!(parse_contract(bad_effect).is_err());
}

#[test]
fn allow_then_repeat_cap() {
    let mut f = setup();
    let mut decisions = vec![];
    f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 0)); // first exercise
    for i in 1..5 { decisions.push(f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, i * S)).decision); }
    assert_eq!(decisions, vec![Decision::Allow, Decision::Allow, Decision::Deny, Decision::Deny]);
    assert!(f.verify_receipts());
}

#[test]
fn unsafe_blast_radius_and_target() {
    let mut f = setup();
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 50, 0));
    assert_eq!(o.decision, Decision::Deny);
    assert!(o.flags & cflags::UNSAFE != 0);
    let o = f.check(&req("autoscaler", "scale_up", "deployment/fraud", 1, 0));
    assert!(o.flags & cflags::UNSAFE != 0);
    assert_eq!(f.check(&req("autoscaler", "delete_db", "x", 1, 0)).decision, Decision::Deny);
}

#[test]
fn too_early_and_too_late() {
    let mut f = setup();
    f.update_signal("payment.ready", SignalState { value: 0.0, confidence: 255, time_ns: 0 });
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 0));
    assert_eq!((o.decision, o.flags & cflags::TOO_EARLY != 0), (Decision::Hold, true));
    f.update_signal("payment.ready", SignalState { value: 1.0, confidence: 255, time_ns: 0 });
    f.trigger("autoscaler", "scale_up", 0);
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 120 * S));
    assert!(o.flags & cflags::TOO_LATE != 0);
    assert_eq!(o.decision, Decision::Hold);
}

#[test]
fn not_provided_via_tick() {
    let mut f = setup();
    f.trigger("autoscaler", "scale_up", 0);
    assert!(f.tick(10 * S).is_empty());
    assert_eq!(f.tick(31 * S), vec![("autoscaler".to_string(), "scale_up".to_string(), cflags::NOT_PROVIDED)]);
    assert!(f.tick(40 * S).is_empty(), "reported once");
    f.trigger("autoscaler", "scale_up", 50 * S);
    f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 55 * S));
    assert!(f.tick(90 * S).is_empty(), "satisfied trigger is not reported");
}

#[test]
fn wrong_sequence() {
    let mut f = setup();
    let o = f.check(&req("autoscaler", "restart", "deployment/api", 1, 0));
    assert!(o.flags & cflags::WRONG_SEQUENCE != 0);
    f.check(&req("autoscaler", "drain", "deployment/api", 1, S));
    assert_eq!(f.check(&req("autoscaler", "restart", "deployment/api", 1, 2 * S)).decision, Decision::Allow);
}

#[test]
fn conflict_and_coordination_between_controllers() {
    let mut f = setup();
    f.add_contract(ai_agent());
    assert_eq!(f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 0)).decision, Decision::Allow);
    let o = f.check(&req("ai-sre", "scale_down", "deployment/payment", 1, 5 * S));
    assert_eq!(o.decision, Decision::Deny);
    assert!(o.flags & cflags::CONFLICT != 0 && o.flags & cflags::COORDINATION != 0);
}

#[test]
fn low_confidence_policy_fallback() {
    let mut f = setup();
    f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 0));
    f.update_signal("payment.latency_ms", SignalState { value: 120.0, confidence: 40, time_ns: 0 });
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, S));
    assert_eq!(o.decision, Decision::Deny);
    assert_eq!(o.fallback.as_deref(), Some("drain"));
    assert!(o.confidence <= 40);
}

#[test]
fn stopped_too_soon_and_degradation() {
    let mut f = setup();
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 0));
    assert!(o.flags & cflags::DEGRADATION != 0, "never exercised");
    assert_eq!(f.end_action("autoscaler", "scale_up", "deployment/payment", 10 * S, Some(120.0)), cflags::STOPPED_TOO_SOON);
    f.update_signal("payment.latency_ms", SignalState { value: 80.0, confidence: 255, time_ns: 0 });
    f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 20 * S));
    assert_eq!(f.end_action("autoscaler", "scale_up", "deployment/payment", 30 * S, Some(120.0)), 0);
    let o = f.check(&req("autoscaler", "scale_up", "deployment/payment", 1, 40 * S));
    assert_eq!(o.flags & cflags::DEGRADATION, 0);
}

#[test]
fn unknown_controller_is_unchecked_hold() {
    let mut f = setup();
    let o = f.check(&req("ghost", "scale_up", "x", 1, 0));
    assert_eq!((o.decision, o.flags), (Decision::Hold, cflags::UNCHECKED));
}

#[test]
fn receipts_detect_tampering() {
    let mut f = setup();
    for i in 0..3 { f.check(&req("autoscaler", "drain", "deployment/a", 1, i)); }
    assert!(f.verify_receipts());
    f.receipts[1].1.push('x');
    assert!(!f.verify_receipts());
}

#[test]
fn importers() {
    let hpa = r#"{"apiVersion":"autoscaling/v2","kind":"HorizontalPodAutoscaler","metadata":{"name":"payment","resourceVersion":"42"},
      "spec":{"scaleTargetRef":{"kind":"Deployment","name":"payment"},"minReplicas":2,"maxReplicas":10,
      "metrics":[{"type":"Resource","resource":{"name":"cpu","target":{"type":"Utilization","averageUtilization":60}}}],
      "behavior":{"scaleUp":{"stabilizationWindowSeconds":30}}}}"#;
    let c = importers::from_hpa(hpa).unwrap();
    assert_eq!(c.controller_id, "hpa/payment");
    assert_eq!(c.action("scale_up").unwrap().blast_radius_limit, Some(8));
    assert_eq!(c.signals[0].series, "payment.cpu");
    let slo = r#"{"apiVersion":"openslo/v1","kind":"SLO","metadata":{"name":"checkout-availability"},"spec":{"service":"api","objectives":[{"target":0.999}]}}"#;
    let c = importers::from_openslo(slo).unwrap();
    assert_eq!(c.kind, ControllerKind::Human);
    assert_eq!(c.low_confidence_policy, LowConfidencePolicy::Escalate);
}

#[test]
fn mcp_proxy() {
    let mut f = setup();
    let mut forwarded = vec![];
    let ok = mcp::handle(&mut f, r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"drain","arguments":{"controller":"autoscaler","target":"deployment/api","now_ns":5}}}"#, &mut |t, _| { forwarded.push(t.to_string()); "{\"ok\":true}".into() });
    assert!(ok.contains("\"decision\":\"allow\"") && ok.contains("\"tool_result\":{\"ok\":true}"), "{ok}");
    let no = mcp::handle(&mut f, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"scale_up","arguments":{"controller":"autoscaler","target":"deployment/payment","blast_radius":99}}}"#, &mut |t, _| { forwarded.push(t.to_string()); "{}".into() });
    assert!(no.contains("\"decision\":\"deny\"") && no.contains("\"unsafe\"") && no.contains("\"tool_result\":null"), "{no}");
    assert_eq!(forwarded, vec!["drain"]);
    plausibility_io::json::parse(&no).unwrap();
}
