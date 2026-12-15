//! Control contract (ADR 13, `schemas/control-contract.schema.json`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ControllerKind {
    Human,
    Automated,
    Ai,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
    #[default]
    None,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SignalRead {
    pub signal: String,
    #[serde(default = "default_min_conf")]
    pub min_confidence: u8,
}

fn default_min_conf() -> u8 {
    128
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct ActionSpec {
    pub name: String,
    pub target: String,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast_radius_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_signal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub useful_window_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_repeats: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_window_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_duration_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts_with: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExpectedEffect {
    pub action: String,
    pub signal: String,
    pub direction: Direction,
    #[serde(default)]
    pub magnitude: f64,
    pub deadline_s: f64,
    #[serde(default)]
    pub learned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Hold,
    Fallback,
    Escalate,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LowConfidencePolicy {
    pub policy: Policy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_action: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ControlContract {
    pub schema_version: u32,
    pub controller_id: String,
    pub kind: ControllerKind,
    pub version: String,
    #[serde(default)]
    pub plan_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_constant_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_exercised_s: Option<f64>,
    pub signals: Vec<SignalRead>,
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    pub expected_effects: Vec<ExpectedEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_confidence_policy: Option<LowConfidencePolicy>,
}

impl ControlContract {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let c: ControlContract = serde_json::from_str(s).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!("unsupported schema_version {}", self.schema_version));
        }
        if self.controller_id.is_empty() {
            return Err("controller_id is empty".into());
        }
        for e in &self.expected_effects {
            if !self.actions.iter().any(|a| a.name == e.action) {
                return Err(format!("expected effect for unknown action {}", e.action));
            }
        }
        for a in &self.actions {
            // `conflicts_with` may name other controllers' actions; `after` may not.
            for x in &a.after {
                if !self.actions.iter().any(|b| &b.name == x) {
                    return Err(format!("action {} refers to unknown action {x}", a.name));
                }
            }
        }
        if let Some(p) = &self.low_confidence_policy {
            if p.policy == Policy::Fallback && p.fallback_action.is_none() {
                return Err("fallback policy needs fallback_action".into());
            }
        }
        Ok(())
    }

    pub fn action(&self, name: &str) -> Option<&ActionSpec> {
        self.actions.iter().find(|a| a.name == name)
    }

    pub fn action_for_tool(&self, tool: &str) -> Option<&ActionSpec> {
        self.actions.iter().find(|a| a.tool.as_deref() == Some(tool) || a.name == tool)
    }
}

// ------------------------------------------------------------ importers ----

/// Derive a contract from a Kubernetes HorizontalPodAutoscaler (autoscaling/v2)
/// given as JSON.
pub fn from_hpa(hpa_json: &str) -> Result<ControlContract, String> {
    let v: serde_json::Value = serde_json::from_str(hpa_json).map_err(|e| e.to_string())?;
    let name = v["metadata"]["name"].as_str().ok_or("metadata.name missing")?;
    let ns = v["metadata"]["namespace"].as_str().unwrap_or("default");
    let spec = &v["spec"];
    let target = spec["scaleTargetRef"]["name"].as_str().ok_or("spec.scaleTargetRef.name missing")?;
    let min = spec["minReplicas"].as_u64().unwrap_or(1);
    let max = spec["maxReplicas"].as_u64().ok_or("spec.maxReplicas missing")?;
    let mut signals = Vec::new();
    let mut effects = Vec::new();
    for m in spec["metrics"].as_array().cloned().unwrap_or_default() {
        let sig = match m["type"].as_str() {
            Some("Resource") => format!("{target}.{}", m["resource"]["name"].as_str().unwrap_or("cpu")),
            Some("Pods") => format!("{target}.{}", m["pods"]["metric"]["name"].as_str().unwrap_or("metric")),
            Some("External") => m["external"]["metric"]["name"].as_str().unwrap_or("external").to_string(),
            _ => continue,
        };
        signals.push(SignalRead { signal: sig.clone(), min_confidence: 128 });
        effects.push(ExpectedEffect { action: "scale_up".into(), signal: sig.clone(), direction: Direction::Down, magnitude: 0.1, deadline_s: 120.0, learned: false });
    }
    let window = |dir: &str| spec["behavior"][dir]["stabilizationWindowSeconds"].as_f64();
    let c = ControlContract {
        schema_version: 1,
        controller_id: format!("hpa/{ns}/{name}"),
        kind: ControllerKind::Automated,
        version: v["metadata"]["resourceVersion"].as_str().unwrap_or("0").to_string(),
        plan_version: v["metadata"]["generation"].as_u64().map(|g| g.to_string()).unwrap_or_default(),
        time_constant_s: Some(15.0),
        last_exercised_s: None,
        signals,
        actions: vec![
            ActionSpec {
                name: "scale_up".into(),
                target: target.into(),
                direction: Direction::Up,
                blast_radius_limit: Some((max - min) as u32),
                repeat_window_s: window("scaleUp").or(Some(60.0)),
                max_repeats: Some(4),
                conflicts_with: vec!["scale_down".into()],
                ..Default::default()
            },
            ActionSpec {
                name: "scale_down".into(),
                target: target.into(),
                direction: Direction::Down,
                blast_radius_limit: Some((max - min) as u32),
                repeat_window_s: window("scaleDown").or(Some(300.0)),
                max_repeats: Some(2),
                conflicts_with: vec!["scale_up".into()],
                ..Default::default()
            },
        ],
        expected_effects: effects,
        low_confidence_policy: Some(LowConfidencePolicy { policy: Policy::Hold, fallback_action: None }),
    };
    c.validate()?;
    Ok(c)
}

/// Derive a contract for the operator responsible for an OpenSLO `SLO`
/// document (given as JSON): it reads the SLI and may roll back the service.
pub fn from_openslo(doc_json: &str) -> Result<ControlContract, String> {
    let v: serde_json::Value = serde_json::from_str(doc_json).map_err(|e| e.to_string())?;
    if v["kind"].as_str() != Some("SLO") {
        return Err("not an OpenSLO SLO document".into());
    }
    let name = v["metadata"]["name"].as_str().ok_or("metadata.name missing")?;
    let service = v["spec"]["service"].as_str().ok_or("spec.service missing")?;
    let sli = v["spec"]["indicatorRef"]
        .as_str()
        .or_else(|| v["spec"]["indicator"]["metadata"]["name"].as_str())
        .unwrap_or(name);
    let budget_window = v["spec"]["timeWindow"][0]["duration"].as_str().unwrap_or("28d").to_string();
    let c = ControlContract {
        schema_version: 1,
        controller_id: format!("slo/{name}"),
        kind: ControllerKind::Human,
        version: v["apiVersion"].as_str().unwrap_or("openslo/v1").to_string(),
        plan_version: budget_window,
        time_constant_s: Some(300.0),
        last_exercised_s: None,
        signals: vec![SignalRead { signal: format!("{service}.{sli}"), min_confidence: 160 }],
        actions: vec![ActionSpec {
            name: "rollback".into(),
            target: service.into(),
            direction: Direction::Down,
            blast_radius_limit: Some(1),
            max_repeats: Some(1),
            repeat_window_s: Some(3600.0),
            ..Default::default()
        }],
        expected_effects: vec![ExpectedEffect {
            action: "rollback".into(),
            signal: format!("{service}.{sli}"),
            direction: Direction::Up,
            magnitude: 0.0,
            deadline_s: 600.0,
            learned: false,
        }],
        low_confidence_policy: Some(LowConfidencePolicy { policy: Policy::Escalate, fallback_action: None }),
    };
    c.validate()?;
    Ok(c)
}
