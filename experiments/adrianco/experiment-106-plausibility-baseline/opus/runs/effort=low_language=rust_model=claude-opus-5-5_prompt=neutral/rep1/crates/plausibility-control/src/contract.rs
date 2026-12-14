//! The control contract (ADR 13), schema in `schemas/control-contract.schema.json`.

use serde::{Deserialize, Serialize};

pub const CONTRACT_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControllerKind {
    Human,
    Automated,
    Ai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LowConfidencePolicy {
    #[default]
    Hold,
    Fallback,
    Escalate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalRead {
    pub name: String,
    #[serde(default = "default_min_conf")]
    pub min_confidence: u8,
}

fn default_min_conf() -> u8 {
    128
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpectedEffect {
    pub signal: String,
    /// +1 up, -1 down, 0 unchanged.
    pub direction: i8,
    /// Expected relative change (0.2 = 20%).
    pub magnitude: f64,
    pub deadline_ns: i64,
    /// Learned from history rather than declared (ADR 15).
    #[serde(default)]
    pub learned: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContractAction {
    pub name: String,
    pub target_selector: String,
    #[serde(default)]
    pub blast_radius_limit: u32,
    #[serde(default)]
    pub readiness_precondition: Option<String>,
    #[serde(default)]
    pub useful_window_ns: i64,
    #[serde(default)]
    pub max_repeats: u32,
    #[serde(default)]
    pub max_duration_ns: i64,
    #[serde(default)]
    pub conflicts_with: Vec<String>,
    /// +1 increases capacity/load, -1 decreases, 0 neutral (for conflict detection).
    #[serde(default)]
    pub direction: i8,
    /// Runbook considered stale if not exercised for this long (0 = never).
    #[serde(default)]
    pub max_idle_ns: i64,
    #[serde(default)]
    pub expected_effect: Option<ExpectedEffect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct LowConfidence {
    pub policy: LowConfidencePolicy,
    #[serde(default)]
    pub fallback_action: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contract {
    pub schema_version: u32,
    pub controller_id: String,
    pub kind: ControllerKind,
    pub version: String,
    /// Version of the runbook, configuration or prompt it works from.
    pub plan_version: String,
    #[serde(default)]
    pub time_constant_ns: i64,
    pub signals: Vec<SignalRead>,
    pub actions: Vec<ContractAction>,
    #[serde(default)]
    pub sequence: Vec<String>,
    #[serde(default)]
    pub low_confidence: LowConfidence,
    /// For human controllers: the runbook and dashboard they work from (ADR 15).
    #[serde(default)]
    pub runbook: Option<String>,
    #[serde(default)]
    pub dashboard: Option<String>,
}

impl Contract {
    pub fn action(&self, name: &str) -> Option<&ContractAction> {
        self.actions.iter().find(|a| a.name == name)
    }

    pub fn plan_version(&self) -> String {
        format!("{}@{}", self.version, self.plan_version)
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let c: Contract = serde_json::from_str(s).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != CONTRACT_SCHEMA_VERSION {
            return Err(format!("unsupported schema_version {}", self.schema_version));
        }
        if self.controller_id.is_empty() {
            return Err("controller_id is empty".into());
        }
        if self.actions.is_empty() {
            return Err("contract declares no actions".into());
        }
        for s in &self.sequence {
            if self.action(s).is_none() {
                return Err(format!("sequence names unknown action {s}"));
            }
        }
        if self.low_confidence.policy == LowConfidencePolicy::Fallback && self.low_confidence.fallback_action.is_none() {
            return Err("fallback policy needs fallback_action".into());
        }
        Ok(())
    }
}

/// Derive a contract from a Kubernetes HorizontalPodAutoscaler (autoscaling/v2) JSON.
pub fn from_hpa(hpa: &serde_json::Value) -> Result<Contract, String> {
    let name = hpa["metadata"]["name"].as_str().ok_or("metadata.name")?;
    let gen = hpa["metadata"]["generation"].as_i64().unwrap_or(1);
    let spec = &hpa["spec"];
    let target = format!(
        "{}/{}",
        spec["scaleTargetRef"]["kind"].as_str().unwrap_or("Deployment").to_lowercase(),
        spec["scaleTargetRef"]["name"].as_str().ok_or("spec.scaleTargetRef.name")?
    );
    let max = spec["maxReplicas"].as_u64().unwrap_or(10) as u32;
    let min = spec["minReplicas"].as_u64().unwrap_or(1) as u32;
    let mut signals = vec![];
    for m in spec["metrics"].as_array().cloned().unwrap_or_default() {
        let n = m["resource"]["name"].as_str().or(m["pods"]["metric"]["name"].as_str()).or(m["external"]["metric"]["name"].as_str());
        if let Some(n) = n {
            signals.push(SignalRead { name: n.to_string(), min_confidence: 128 });
        }
    }
    let window = |k: &str| {
        spec["behavior"][k]["stabilizationWindowSeconds"].as_i64().unwrap_or(if k == "scaleDown" { 300 } else { 0 }) * 1_000_000_000
    };
    let mk = |n: &str, dir: i8, win: i64, conflicts: &str| ContractAction {
        name: n.into(),
        target_selector: target.clone(),
        blast_radius_limit: max.saturating_sub(min),
        readiness_precondition: None,
        useful_window_ns: 0,
        max_repeats: 0,
        max_duration_ns: win,
        conflicts_with: vec![conflicts.into()],
        direction: dir,
        max_idle_ns: 0,
        expected_effect: signals.first().map(|s| ExpectedEffect {
            signal: s.name.clone(),
            direction: -dir,
            magnitude: 0.1,
            deadline_ns: 120_000_000_000,
            learned: false,
        }),
    };
    Ok(Contract {
        schema_version: CONTRACT_SCHEMA_VERSION,
        controller_id: format!("hpa/{name}"),
        kind: ControllerKind::Automated,
        version: "autoscaling/v2".into(),
        plan_version: format!("generation-{gen}"),
        time_constant_ns: 15_000_000_000,
        signals: signals.clone(),
        actions: vec![mk("scale_up", 1, window("scaleUp"), "scale_down"), mk("scale_down", -1, window("scaleDown"), "scale_up")],
        sequence: vec![],
        low_confidence: LowConfidence { policy: LowConfidencePolicy::Hold, fallback_action: None },
        runbook: None,
        dashboard: None,
    })
}

/// Derive a contract from an OpenSLO `SLO` document (JSON form): the SLO's
/// indicator becomes the signal read, and an alerting controller acts on it.
pub fn from_openslo(slo: &serde_json::Value) -> Result<Contract, String> {
    if slo["kind"].as_str() != Some("SLO") {
        return Err("not an OpenSLO SLO".into());
    }
    let name = slo["metadata"]["name"].as_str().ok_or("metadata.name")?;
    let service = slo["spec"]["service"].as_str().unwrap_or(name);
    let indicator = slo["spec"]["indicatorRef"].as_str().or(slo["spec"]["indicator"]["metadata"]["name"].as_str()).unwrap_or(name);
    Ok(Contract {
        schema_version: CONTRACT_SCHEMA_VERSION,
        controller_id: format!("slo/{name}"),
        kind: ControllerKind::Automated,
        version: slo["apiVersion"].as_str().unwrap_or("openslo/v1").into(),
        plan_version: name.into(),
        time_constant_ns: 300_000_000_000,
        signals: vec![SignalRead { name: indicator.into(), min_confidence: 128 }],
        actions: vec![ContractAction {
            name: "page".into(),
            target_selector: format!("service/{service}"),
            blast_radius_limit: 1,
            readiness_precondition: None,
            useful_window_ns: 3_600_000_000_000,
            max_repeats: 3,
            max_duration_ns: 3_600_000_000_000,
            conflicts_with: vec![],
            direction: 0,
            max_idle_ns: 0,
            expected_effect: None,
        }],
        sequence: vec![],
        low_confidence: LowConfidence { policy: LowConfidencePolicy::Escalate, fallback_action: None },
        runbook: None,
        dashboard: None,
    })
}
