//! Derived contracts (ADR 13): Kubernetes HorizontalPodAutoscaler and OpenSLO
//! documents (JSON form) to control contracts.
use crate::contract::*;
use plausibility_io::json;

/// HPA (autoscaling/v2, JSON) to a contract: scale_up / scale_down on the
/// target deployment, repeat caps from behavior policies, effect on the metric.
pub fn from_hpa(text: &str) -> Result<Contract, String> {
    let o = json::parse(text)?;
    let meta = o.get("metadata").ok_or("metadata")?;
    let name = meta.get("name").and_then(|v| v.as_str()).ok_or("metadata.name")?;
    let spec = o.get("spec").ok_or("spec")?;
    let tgt = spec.get("scaleTargetRef").and_then(|r| r.get("name")).and_then(|v| v.as_str()).ok_or("scaleTargetRef.name")?;
    let min = spec.opt_u64("minReplicas")?.unwrap_or(1) as u32;
    let max = spec.opt_u64("maxReplicas")?.ok_or("maxReplicas")? as u32;
    let metric = spec.get("metrics").and_then(|m| m.as_arr()).and_then(|a| a.first())
        .and_then(|m| m.get("resource").and_then(|r| r.get("name")).and_then(|v| v.as_str())).unwrap_or("cpu");
    let window = spec.get("behavior").and_then(|b| b.get("scaleUp")).and_then(|u| u.opt_i64("stabilizationWindowSeconds").ok().flatten()).unwrap_or(0);
    let target = format!("deployment/{tgt}");
    let mk = |n: &str, d: Direction| ActionSpec { name: n.into(), target: target.clone(), direction: d, blast_radius_limit: Some(max - min), ready: None, useful_window_ms: None, trigger_deadline_ms: Some(60_000 + window * 1000), max_repeats: Some(10), repeat_window_ms: Some(600_000), max_duration_ms: None, after: vec![], conflicts_with: vec![], exercise_within_ms: None };
    Ok(Contract {
        controller_id: format!("hpa/{name}"), kind: ControllerKind::Automated, version: "autoscaling/v2".into(), config_version: meta.get("resourceVersion").and_then(|v| v.as_str()).unwrap_or("").into(),
        time_constant_ms: 60_000 + window * 1000,
        signals: vec![SignalSpec { series: format!("{tgt}.{metric}"), min_confidence: 128 }],
        actions: vec![mk("scale_up", Direction::Up), mk("scale_down", Direction::Down)],
        effects: vec![Effect { action: "scale_up".into(), signal: format!("{tgt}.{metric}"), direction: Direction::Down, magnitude: 0.0, deadline_ms: 120_000, learned: false }],
        low_confidence_policy: LowConfidencePolicy::Hold, fallback_action: None,
    })
}

/// OpenSLO SLO (JSON form) to a contract for the operator who owns it.
pub fn from_openslo(text: &str) -> Result<Contract, String> {
    let o = json::parse(text)?;
    if o.get("kind").and_then(|v| v.as_str()) != Some("SLO") { return Err("kind must be SLO".into()); }
    let name = o.get("metadata").and_then(|m| m.get("name")).and_then(|v| v.as_str()).ok_or("metadata.name")?;
    let spec = o.get("spec").ok_or("spec")?;
    let service = spec.get("service").and_then(|v| v.as_str()).ok_or("spec.service")?;
    let target = spec.get("objectives").and_then(|a| a.as_arr()).and_then(|a| a.first()).and_then(|x| x.opt_f64("target").ok().flatten()).unwrap_or(0.99);
    Ok(Contract {
        controller_id: format!("slo/{name}"), kind: ControllerKind::Human, version: "openslo/v1".into(), config_version: format!("target={target}"), time_constant_ms: 300_000,
        signals: vec![SignalSpec { series: format!("{service}.errors"), min_confidence: 128 }, SignalSpec { series: format!("{service}.requests"), min_confidence: 128 }],
        actions: vec![ActionSpec { name: "page".into(), target: format!("service/{service}"), direction: Direction::None, blast_radius_limit: Some(1), ready: None, useful_window_ms: Some(900_000), trigger_deadline_ms: Some(300_000), max_repeats: Some(3), repeat_window_ms: Some(3_600_000), max_duration_ms: None, after: vec![], conflicts_with: vec![], exercise_within_ms: None }],
        effects: vec![], low_confidence_policy: LowConfidencePolicy::Escalate, fallback_action: None,
    })
}
