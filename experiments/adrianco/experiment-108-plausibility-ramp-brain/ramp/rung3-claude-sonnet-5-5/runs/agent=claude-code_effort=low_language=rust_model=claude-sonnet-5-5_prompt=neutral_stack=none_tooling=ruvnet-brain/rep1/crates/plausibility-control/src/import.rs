//! Derived contracts: Kubernetes HPA spec and OpenSLO document (ADR 13).
use crate::*;
use serde_json::Value;

/// HorizontalPodAutoscaler (autoscaling/v2) -> contract. Reads the metrics, acts on the scale target.
pub fn from_hpa(v: &Value) -> Result<Contract, String> {
    let name = v["metadata"]["name"].as_str().ok_or("metadata.name")?;
    let spec = &v["spec"];
    let target = spec["scaleTargetRef"]["name"].as_str().ok_or("spec.scaleTargetRef.name")?;
    let max = spec["maxReplicas"].as_u64().ok_or("spec.maxReplicas")?;
    let mut signals = vec![];
    for m in spec["metrics"].as_array().unwrap_or(&vec![]) {
        let n = m["resource"]["name"].as_str().or_else(|| m["pods"]["metric"]["name"].as_str()).unwrap_or("metric");
        signals.push(SignalSpec { name: n.to_string(), min_confidence: 128, time_constant_ms: Some(15_000) });
    }
    let first = signals.first().map(|s| s.name.clone()).unwrap_or_default();
    let c = Contract {
        schema_version: 1,
        controller: Controller { id: format!("hpa/{name}"), kind: "automated".into(), version: "autoscaling/v2".into(), runbook_version: None, runbook: vec![] },
        signals,
        actions: vec![ActionSpec { name: "scale".into(), tool: None, target: target.to_string(), blast_radius_limit: Some(max),
            readiness: None, window: None, max_repeats: None, max_duration_ms: None, conflicts_with: vec![],
            expected_effect: Some(Effect { signal: first, direction: "down".into(), magnitude: 0.1, deadline_ms: 60_000, learned: false }) }],
        triggers: vec![],
        low_confidence: LowConfidence { policy: "hold".into(), fallback_action: None },
    };
    c.validate()?;
    Ok(c)
}

/// OpenSLO `SLO` document -> contract for the human/automated owner of the service.
pub fn from_openslo(v: &Value) -> Result<Contract, String> {
    let name = v["metadata"]["name"].as_str().ok_or("metadata.name")?;
    let svc = v["spec"]["service"].as_str().ok_or("spec.service")?;
    let mut signals = vec![];
    for o in v["spec"]["objectives"].as_array().unwrap_or(&vec![]) {
        if let Some(m) = o["indicator"]["spec"]["ratioMetric"]["good"]["metricSource"]["spec"]["query"].as_str()
            .or_else(|| o["displayName"].as_str()) {
            signals.push(SignalSpec { name: m.to_string(), min_confidence: 128, time_constant_ms: None });
        }
    }
    let c = Contract {
        schema_version: 1,
        controller: Controller { id: format!("slo/{name}"), kind: "human".into(), version: v["apiVersion"].as_str().unwrap_or("openslo/v1").into(), runbook_version: None, runbook: vec![] },
        signals,
        actions: vec![ActionSpec { name: "mitigate".into(), tool: None, target: svc.to_string(), blast_radius_limit: None, readiness: None,
            window: None, max_repeats: Some(3), max_duration_ms: None, conflicts_with: vec![], expected_effect: None }],
        triggers: vec![],
        low_confidence: LowConfidence { policy: "escalate".into(), fallback_action: None },
    };
    c.validate()?;
    Ok(c)
}
