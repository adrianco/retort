//! One test per model hazard (ADR 15), CUSUM, learned effects, and an
//! end-to-end run from the control proxy's action stream.

use plausibility_control::{Contract, EffectObservation, Proxy, SignalReading};
use plausibility_model::flags::*;
use plausibility_model::{Config, ModelTracker, TwoSidedCusum};
use std::collections::BTreeMap;

const SCALER: &str = r#"{
  "contract_version": 1,
  "controller": {"id": "scaler-1", "kind": "automated", "version": "2.0", "runbook_version": "rb-7"},
  "signals": [{"name": "queue", "min_confidence": 100}, {"name": "cpu", "min_confidence": 150}],
  "actions": [{
    "name": "scale_up", "target": "/service", "blast_radius_limit": 3, "max_repeats": 2,
    "max_duration_ms": 60000,
    "expected_effects": [{"signal": "queue", "direction": "decrease", "magnitude": 10, "deadline_ms": 30000}]
  }],
  "low_confidence": {"policy": "hold"}
}"#;

fn contract(id: &str, version: &str) -> Contract {
    let s = SCALER
        .replace("\"scaler-1\"", &format!("\"{id}\""))
        .replace("\"version\": \"2.0\"", &format!("\"version\": \"{version}\""));
    Contract::from_json(&s).unwrap()
}

fn reading(value: f64, confidence: u8) -> SignalReading {
    SignalReading { value, confidence }
}

fn obs(signal: &str, before: f64, after: f64) -> EffectObservation {
    EffectObservation {
        signal: signal.into(),
        before: reading(before, 230),
        after: reading(after, 230),
    }
}

fn readings(queue: f64, qc: u8, cpu: f64, cc: u8) -> BTreeMap<String, SignalReading> {
    let mut m = BTreeMap::new();
    m.insert("queue".to_string(), reading(queue, qc));
    m.insert("cpu".to_string(), reading(cpu, cc));
    m
}

fn tracker() -> ModelTracker {
    let mut t = ModelTracker::new(Config::default());
    t.register(contract("scaler-1", "2.0"), &["svc-a"], 0);
    t
}

#[test]
fn mismatch_when_observed_change_differs_from_expected() {
    let mut t = tracker();
    // Expected queue -10 (tolerance 5). Observed -12: consistent.
    let ok = t.observe_outcome("scaler-1", "scale_up", &[obs("queue", 50.0, 38.0)]).unwrap();
    assert_eq!(ok & MISMATCH, 0);
    // Observed +10: the queue rose when it should have fallen.
    let bad = t.observe_outcome("scaler-1", "scale_up", &[obs("queue", 50.0, 60.0)]).unwrap();
    assert_ne!(bad & MISMATCH, 0);
}

#[test]
fn missing_inputs_excludes_low_confidence_samples_and_flags_absent_signals() {
    let mut t = tracker();
    let low = EffectObservation {
        signal: "queue".into(),
        before: reading(50.0, 230),
        after: reading(10.0, 40), // below the 128 floor
    };
    let f = t.observe_outcome("scaler-1", "scale_up", &[low]).unwrap();
    assert_ne!(f & MISSING_INPUTS, 0);
    // Excluded: the wild change did not reach the mismatch test.
    assert_eq!(f & MISMATCH, 0);

    // A contract signal missing from the controller's read.
    let mut only_queue = BTreeMap::new();
    only_queue.insert("queue".to_string(), reading(50.0, 230));
    t.record_read("scaler-1", 100, &only_queue).unwrap();
    assert_ne!(t.assess("scaler-1", 100).unwrap() & MISSING_INPUTS, 0);

    // Once every signal is present and confident, the flag clears.
    t.record_read("scaler-1", 200, &readings(50.0, 230, 0.5, 230)).unwrap();
    assert_eq!(t.assess("scaler-1", 200).unwrap() & MISSING_INPUTS, 0);
}

#[test]
fn missing_updates_when_system_changed_and_model_did_not() {
    let mut t = tracker();
    t.record_change("svc-a", 1000);
    assert_ne!(t.assess("scaler-1", 2000).unwrap() & MISSING_UPDATES, 0);
    // A change on an unrelated target does not count.
    let mut u = tracker();
    u.record_change("svc-other", 1000);
    assert_eq!(u.assess("scaler-1", 2000).unwrap() & MISSING_UPDATES, 0);
    // Revising the model after the change clears it.
    t.revise("scaler-1", "2.1", 3000).unwrap();
    assert_eq!(t.assess("scaler-1", 4000).unwrap() & MISSING_UPDATES, 0);
}

#[test]
fn too_rapid_when_revised_sooner_than_effects_can_show() {
    let mut t = tracker();
    // Time constant is the 30000 ms effect deadline.
    assert_eq!(t.revise("scaler-1", "2.1", 3_000).unwrap(), 0);
    let f = t.revise("scaler-1", "2.2", 5_000).unwrap();
    assert_ne!(f & TOO_RAPID, 0);
    assert_ne!(t.assess("scaler-1", 5_000).unwrap() & TOO_RAPID, 0);
    // A revision after a full time constant clears it.
    let later = t.revise("scaler-1", "2.3", 40_000).unwrap();
    assert_eq!(later & TOO_RAPID, 0);
    assert_eq!(t.assess("scaler-1", 40_000).unwrap() & TOO_RAPID, 0);
}

#[test]
fn too_infrequent_when_many_changes_since_revision() {
    let mut t = tracker(); // max_changes = 5
    for i in 0..5 {
        t.record_change("svc-a", 1000 + i);
    }
    let f = t.assess("scaler-1", 2000).unwrap();
    assert_ne!(f & MISSING_UPDATES, 0);
    assert_eq!(f & TOO_INFREQUENT, 0, "five changes is not over the limit");
    t.record_change("svc-a", 1100);
    assert_ne!(t.assess("scaler-1", 2000).unwrap() & TOO_INFREQUENT, 0);
}

#[test]
fn delayed_when_last_read_older_than_time_constant() {
    let mut t = tracker();
    t.record_read("scaler-1", 0, &readings(50.0, 230, 0.5, 230)).unwrap();
    assert_eq!(t.assess("scaler-1", 10_000).unwrap() & DELAYED, 0);
    assert_ne!(t.assess("scaler-1", 40_000).unwrap() & DELAYED, 0);
}

#[test]
fn coordination_when_controllers_on_one_target_differ_in_version() {
    let mut t = ModelTracker::new(Config::default());
    t.register(contract("scaler-1", "2.0"), &["svc-a"], 0);
    t.register(contract("scaler-2", "2.1"), &["svc-a"], 0);
    t.register(contract("scaler-3", "9.9"), &["svc-z"], 0);
    assert_ne!(t.assess("scaler-1", 1).unwrap() & COORDINATION, 0);
    assert_ne!(t.assess("scaler-2", 1).unwrap() & COORDINATION, 0);
    assert_eq!(t.assess("scaler-3", 1).unwrap() & COORDINATION, 0);
}

#[test]
fn degradation_when_prediction_error_drifts_one_way() {
    let mut t = tracker();
    // Expected -10. Observed -5.5 each time: error +4.5 (within tolerance, so
    // no MISMATCH), normalised 0.45 per sample. Each sample is weighted by its
    // verdict confidence, 230/255 = 0.902, so it adds 0.406 and the slack of
    // 0.25 leaves about 0.156 of drift per sample. The statistic passes the
    // threshold of 2.0 on the 13th sample (index 12).
    let mut alarmed_at = None;
    for i in 0..20 {
        let f = t.observe_outcome("scaler-1", "scale_up", &[obs("queue", 50.0, 44.5)]).unwrap();
        assert_eq!(f & MISMATCH, 0, "sample {i} should be within tolerance");
        if f & DEGRADATION != 0 {
            alarmed_at = Some(i);
            break;
        }
    }
    let i = alarmed_at.expect("persistent drift must alarm");
    assert_eq!(i, 12, "alarm at sample {i}");
    assert_ne!(t.assess("scaler-1", 1).unwrap() & DEGRADATION, 0);
    // Revising the model clears the degraded state.
    t.revise("scaler-1", "2.1", 100_000).unwrap();
    assert_eq!(t.assess("scaler-1", 100_000).unwrap() & DEGRADATION, 0);
}

#[test]
fn degradation_not_raised_for_noise_around_expectation() {
    let mut t = tracker();
    for i in 0..50 {
        let after = if i % 2 == 0 { 40.5 } else { 39.5 }; // error +0.5 / -0.5
        let f = t.observe_outcome("scaler-1", "scale_up", &[obs("queue", 50.0, after)]).unwrap();
        assert_eq!(f & (DEGRADATION | MISMATCH), 0);
    }
}

#[test]
fn two_sided_cusum_detects_downward_drift_too() {
    let mut c = TwoSidedCusum::new(0.25, 2.0);
    let mut alarm = false;
    for _ in 0..20 {
        alarm |= c.update(-0.45);
    }
    assert!(alarm);
    let mut c = TwoSidedCusum::new(0.25, 2.0);
    assert!(!(0..100).any(|i| c.update(if i % 2 == 0 { 0.4 } else { -0.4 })));
}

#[test]
fn undeclared_effect_is_learned_and_marked() {
    let mut t = tracker();
    t.observe_outcome("scaler-1", "scale_up", &[obs("cpu", 0.2, 0.4)]).unwrap();
    t.observe_outcome("scaler-1", "scale_up", &[obs("cpu", 0.2, 0.4)]).unwrap();
    let l = t.learned("scaler-1", "scale_up", "cpu").unwrap();
    assert!(l.learned);
    assert_eq!(l.samples, 2);
    assert!((l.mean - 0.2).abs() < 1e-9);
    assert!(l.confidence < 1.0, "learned confidence is below declared");
    assert!(t.learned("scaler-1", "scale_up", "queue").is_none());
}

#[test]
fn unknown_controller_or_action_is_an_error() {
    let mut t = tracker();
    assert!(t.assess("nobody", 0).is_err());
    assert!(t.observe_outcome("scaler-1", "nope", &[]).is_err());
    assert_eq!(plausibility_model::names(MISMATCH | DEGRADATION), vec!["mismatch", "degradation"]);
}

fn run_episode(queue_end: f64) -> u16 {
    let mut proxy = Proxy::new();
    proxy.load_contract(SCALER).unwrap();
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
        "name":"scale_up","arguments":{"service":"svc-a","count":1},
        "plausibility":{"controller":"scaler-1","controller_version":"2.0","now_ms":1000,
          "signals":{"queue":{"value":50,"confidence":230},"cpu":{"value":0.5,"confidence":230}}}}}"#;
    let resp = proxy.handle_request(call);
    assert!(resp.contains("\"decision\":\"allow\""), "{resp}");

    let mut end = BTreeMap::new();
    end.insert("queue".to_string(), reading(queue_end, 230));
    let outcome = proxy.end_action("scaler-1", "scale_up", "svc-a", 31_000, &end).unwrap();
    assert_eq!(outcome.observations.len(), 1, "one expected-effect signal observed");

    let mut t = ModelTracker::new(Config::default());
    t.register(contract("scaler-1", "2.0"), &["svc-a"], 0);
    t.observe_outcome("scaler-1", "scale_up", &outcome.observations).unwrap()
}

#[test]
fn end_to_end_from_control_proxy_action_stream() {
    // Queue fell 50 to 38 (expected -10 within tolerance): no mismatch.
    assert_eq!(run_episode(38.0) & MISMATCH, 0);
    // Queue rose 50 to 60: the model's expectation was wrong.
    assert_ne!(run_episode(60.0) & MISMATCH, 0);
}
