use super::*;
use plausibility_control::parse_contract;

const S: i64 = 1_000_000_000;

fn autoscaler(version: &str) -> Contract {
    parse_contract(&format!(r#"{{
      "schema_version": 1, "controller_id": "autoscaler", "kind": "automated", "version": "{version}", "config_version": "c1", "time_constant_ms": 60000,
      "signals": [{{"series": "payment.latency_ms", "min_confidence": 128}}],
      "actions": [{{"name": "scale_up", "target": "deployment/payment", "direction": "up"}}],
      "effects": [{{"action": "scale_up", "signal": "payment.latency_ms", "direction": "down", "magnitude": 20, "deadline_ms": 30000}}],
      "low_confidence_policy": "hold"
    }}"#)).unwrap()
}

fn report(r: &[Report], id: &str) -> u16 { r.iter().find(|x| x.controller == id).unwrap().flags }

/// Acceptance test (ADR 15): the wrong-bottleneck scenario. The autoscaler
/// believes payment is the bottleneck and scales it, but latency is driven by
/// the fraud gateway, so the expected drop never appears.
#[test]
fn wrong_bottleneck_scenario() {
    let mut m = ModelFilter::new();
    m.set_contract(autoscaler("1"), 0);
    let mut mismatches = 0;
    let mut degraded = false;
    for k in 0..12i64 {
        let t0 = k * 60 * S;
        m.observe("payment.latency_ms", 300.0 + k as f64, 255, t0);
        m.on_read("autoscaler", t0);
        m.on_action("autoscaler", "scale_up", "deployment/payment", t0);
        // Fraud gateway still saturated: latency does not fall.
        m.observe("payment.latency_ms", 301.0 + k as f64, 255, t0 + 31 * S);
        m.on_read("autoscaler", t0 + 31 * S);
        let r = m.evaluate(t0 + 31 * S);
        let f = report(&r, "autoscaler");
        if f & mflags::MISMATCH != 0 { mismatches += 1; }
        if f & mflags::DEGRADATION != 0 { degraded = true; }
    }
    assert_eq!(mismatches, 12);
    assert!(degraded, "prediction error trend detected");
}

#[test]
fn correct_model_has_no_mismatch() {
    let mut m = ModelFilter::new();
    m.set_contract(autoscaler("1"), 0);
    for k in 0..10i64 {
        let t0 = k * 60 * S;
        m.observe("payment.latency_ms", 300.0, 255, t0);
        m.on_read("autoscaler", t0);
        m.on_action("autoscaler", "scale_up", "deployment/payment", t0);
        m.observe("payment.latency_ms", 270.0, 255, t0 + 31 * S);
        m.on_read("autoscaler", t0 + 31 * S);
        assert_eq!(report(&m.evaluate(t0 + 31 * S), "autoscaler"), 0);
    }
}

#[test]
fn low_confidence_excluded_and_missing_inputs() {
    let mut m = ModelFilter::new();
    m.set_contract(autoscaler("1"), 0);
    m.observe("payment.latency_ms", 300.0, 255, 0);
    m.on_read("autoscaler", 0);
    m.on_action("autoscaler", "scale_up", "deployment/payment", 0);
    m.observe("payment.latency_ms", 999.0, 10, 31 * S); // implausible sample ignored for value
    let f = report(&m.evaluate(31 * S), "autoscaler");
    assert!(f & mflags::MISSING_INPUTS != 0);
    assert!(f & mflags::MISMATCH != 0, "value stayed at 300 (no drop observed)");
}

#[test]
fn version_and_timing_hazards() {
    let mut m = ModelFilter::new();
    m.set_contract(autoscaler("1"), 0);
    m.observe("payment.latency_ms", 300.0, 255, 0);
    m.on_read("autoscaler", 0);
    for k in 1..=5 { m.on_system_change(k * S); }
    let f = report(&m.evaluate(120 * S), "autoscaler");
    assert!(f & mflags::MISSING_UPDATES != 0);
    assert!(f & mflags::INFREQUENT != 0);
    assert!(f & mflags::DELAYED != 0);
    let mut c2 = autoscaler("1"); c2.config_version = "c2".into();
    m.set_contract(c2, 125 * S);
    m.on_read("autoscaler", 125 * S);
    let f = report(&m.evaluate(126 * S), "autoscaler");
    assert_eq!(f & (mflags::MISSING_UPDATES | mflags::INFREQUENT | mflags::DELAYED), 0);
    let mut c3 = autoscaler("1"); c3.config_version = "c3".into();
    m.set_contract(c3, 130 * S);
    assert!(report(&m.evaluate(131 * S), "autoscaler") & mflags::TOO_RAPID != 0);
}

#[test]
fn coordination_between_controllers() {
    let mut m = ModelFilter::new();
    m.set_contract(autoscaler("1"), 0);
    let mut ai = autoscaler("2"); ai.controller_id = "ai-sre".into();
    m.set_contract(ai, 0);
    m.on_action("autoscaler", "scale_up", "deployment/payment", 0);
    m.on_action("ai-sre", "scale_up", "deployment/payment", 0);
    let r = m.evaluate(S);
    assert!(report(&r, "autoscaler") & mflags::COORDINATION != 0 && report(&r, "ai-sre") & mflags::COORDINATION != 0);
}

#[test]
fn learned_effects_have_lower_confidence() {
    let mut m = ModelFilter::new();
    let mut c = autoscaler("1"); c.effects.clear();
    m.set_contract(c, 0);
    for _ in 0..3 { m.learn("scale_up", "payment.latency_ms", -25.0); }
    m.observe("payment.latency_ms", 300.0, 255, 0);
    m.on_read("autoscaler", 0);
    m.on_action("autoscaler", "scale_up", "deployment/payment", 0);
    m.observe("payment.latency_ms", 300.0, 255, 61 * S);
    m.on_read("autoscaler", 61 * S);
    let r = m.evaluate(61 * S);
    let rep = r.iter().find(|x| x.controller == "autoscaler").unwrap();
    assert!(rep.flags & mflags::MISMATCH != 0);
    assert!(rep.confidence < 128);
}
