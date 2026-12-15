use plausibility_control::Contract;
use plausibility_model::*;

fn contract(id: &str, version: &str) -> Contract {
    Contract::from_json(&format!(r#"{{"schema_version":1,
 "controller":{{"id":"{id}","kind":"automated","version":"{version}"}},
 "signals":[{{"name":"latency","min_confidence":200,"time_constant_ms":10000}}],
 "actions":[{{"name":"scale_web","target":"checkout","expected_effect":{{"signal":"latency","direction":"down","magnitude":50,"deadline_ms":1000}}}}],
 "low_confidence":{{"policy":"hold"}}}}"#)).unwrap()
}

#[test]
fn effect_as_expected_has_no_mismatch() {
    let mut m = ModelFilter::new(ModelConfig::default());
    m.register(contract("c1", "1")).unwrap();
    m.observe("c1", "latency", 200.0, 255, 0);
    m.action_allowed("c1", "scale_web", 0);
    m.observe("c1", "latency", 120.0, 255, 900);
    assert_eq!(m.evaluate("c1", 1100), 0);
}

#[test]
fn wrong_bottleneck_scenario_mismatches_then_degrades() {
    // The controller scales the web tier; the bottleneck is the database, so latency never moves.
    let mut m = ModelFilter::new(ModelConfig::default());
    m.register(contract("c1", "1")).unwrap();
    let mut flags = 0;
    for k in 0..8u64 {
        let t = k * 2000;
        m.observe("c1", "latency", 200.0, 255, t);
        m.action_allowed("c1", "scale_web", t);
        m.observe("c1", "latency", 201.0, 255, t + 900);
        flags = m.evaluate("c1", t + 1100);
        if k == 0 { assert_eq!(flags & MF_MISMATCH, MF_MISMATCH); assert_eq!(flags & MF_DEGRADATION, 0); }
    }
    assert_ne!(flags & MF_DEGRADATION, 0, "prediction-error trend should trip CUSUM: {:?}", flag_names(flags));
    assert!(m.prediction_error("c1").unwrap() > 0.9);
}

#[test]
fn low_confidence_readings_are_excluded() {
    let mut m = ModelFilter::new(ModelConfig::default());
    m.register(contract("c1", "1")).unwrap();
    assert!(!m.observe("c1", "latency", 1.0, 10, 0));
    assert_ne!(m.evaluate("c1", 10) & MF_MISSING_INPUTS, 0);
    assert!(m.observe("c1", "latency", 1.0, 250, 0));
    assert_eq!(m.evaluate("c1", 10) & MF_MISSING_INPUTS, 0);
}

#[test]
fn delayed_view_and_update_hazards() {
    let mut m = ModelFilter::new(ModelConfig::default());
    m.register(contract("c1", "1")).unwrap();
    m.observe("c1", "latency", 1.0, 255, 0);
    assert_ne!(m.evaluate("c1", 20_000) & MF_DELAYED, 0);
    // missing updates: deploy 2 minutes ago, model not revised
    m.system_change("c1", 0);
    assert_ne!(m.evaluate("c1", 120_000) & MF_MISSING_UPDATES, 0);
    m.model_update("c1", "2", 121_000);
    assert_eq!(m.evaluate("c1", 122_000) & MF_MISSING_UPDATES, 0);
    // infrequent: many changes since last update
    for t in 0..5 { m.system_change("c1", 130_000 + t); }
    assert_ne!(m.evaluate("c1", 131_000) & MF_INFREQUENT, 0);
    // too rapid
    for k in 0..3 { m.model_update("c1", "x", 140_000 + k); }
    assert_ne!(m.evaluate("c1", 141_000) & MF_TOO_RAPID, 0);
}

#[test]
fn coordination_on_version_difference() {
    let mut m = ModelFilter::new(ModelConfig::default());
    m.register(contract("c1", "1")).unwrap();
    m.register(contract("c2", "1")).unwrap();
    m.observe("c1", "latency", 1.0, 255, 0);
    assert_eq!(m.evaluate("c1", 1) & MF_COORDINATION, 0);
    m.model_update("c2", "2", 2);
    assert_ne!(m.evaluate("c1", 3) & MF_COORDINATION, 0);
}
