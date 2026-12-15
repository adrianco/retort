//! Control contract (ADR 13), parsed from JSON matching schemas/control-contract.schema.json.
use plausibility_sim::json::{self, Json};

#[derive(Clone, Debug, PartialEq)]
pub enum Policy {
    Hold,
    Fallback(String),
    Escalate,
}

#[derive(Clone, Debug)]
pub struct SignalRead {
    pub name: String,
    pub min_confidence: u8,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub name: String,
    pub blast_radius: u32,
    pub max_repeats: u32,
    pub window_ns: i64,
    pub conflicts: Vec<String>,
    pub readiness_signal: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Effect {
    pub action: String,
    pub signal: String,
    /// +1 increase, -1 decrease
    pub direction: i8,
    pub magnitude: f64,
    pub deadline_ns: i64,
    pub learned: bool,
}

#[derive(Clone, Debug)]
pub struct Contract {
    pub version: u32,
    pub controller: String,
    pub kind: String,
    pub controller_version: String,
    pub runbook_version: String,
    pub reads: Vec<SignalRead>,
    pub actions: Vec<Action>,
    pub effects: Vec<Effect>,
    pub policy: Policy,
}

fn s(j: &Json, k: &str) -> Result<String, String> {
    j.get(k).and_then(|x| x.as_str()).map(String::from).ok_or(format!("missing string field {}", k))
}
fn arr<'a>(j: &'a Json, k: &str) -> Result<&'a [Json], String> {
    match j.get(k) {
        Some(Json::Arr(a)) => Ok(a),
        _ => Err(format!("missing array field {}", k)),
    }
}

pub fn parse(text: &str) -> Result<Contract, String> {
    let j = json::parse(text)?;
    let version = j.get("contract_version").and_then(|x| x.as_i64()).ok_or("missing contract_version")? as u32;
    if version != 1 {
        return Err(format!("unsupported contract_version {}", version));
    }
    let c = j.get("controller").ok_or("missing controller")?;
    let kind = s(c, "kind")?;
    if !["human", "automated", "ai"].contains(&kind.as_str()) {
        return Err(format!("bad controller kind {}", kind));
    }
    let mut reads = vec![];
    for r in arr(&j, "signals_read")? {
        reads.push(SignalRead { name: s(r, "name")?, min_confidence: r.get("min_confidence").and_then(|x| x.as_i64()).unwrap_or(0).clamp(0, 255) as u8 });
    }
    let mut actions = vec![];
    for a in arr(&j, "actions")? {
        let conflicts = match a.get("conflicts") {
            Some(Json::Arr(v)) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
            _ => vec![],
        };
        actions.push(Action {
            name: s(a, "name")?,
            blast_radius: a.get("blast_radius").and_then(|x| x.as_i64()).unwrap_or(1) as u32,
            max_repeats: a.get("max_repeats").and_then(|x| x.as_i64()).unwrap_or(1) as u32,
            window_ns: a.get("window_ns").and_then(|x| x.as_i64()).unwrap_or(60_000_000_000),
            conflicts,
            readiness_signal: a.get("readiness_signal").and_then(|x| x.as_str()).map(String::from),
        });
    }
    let mut effects = vec![];
    if j.get("expected_effects").is_some() {
        for e in arr(&j, "expected_effects")? {
            let dir = match s(e, "direction")?.as_str() {
                "up" => 1,
                "down" => -1,
                d => return Err(format!("bad direction {}", d)),
            };
            effects.push(Effect {
                action: s(e, "action")?,
                signal: s(e, "signal")?,
                direction: dir,
                magnitude: e.get("magnitude").and_then(|x| x.as_f64()).unwrap_or(0.0),
                deadline_ns: e.get("deadline_ns").and_then(|x| x.as_i64()).ok_or("effect deadline_ns")?,
                learned: false,
            });
        }
    }
    let p = j.get("low_confidence_policy").ok_or("missing low_confidence_policy")?;
    let policy = match s(p, "mode")?.as_str() {
        "hold" => Policy::Hold,
        "escalate" => Policy::Escalate,
        "fallback" => Policy::Fallback(s(p, "fallback_action")?),
        m => return Err(format!("bad policy mode {}", m)),
    };
    for a in &actions {
        if a.conflicts.iter().any(|c| !actions.iter().any(|b| &b.name == c)) {
            return Err(format!("action {} conflicts with an undeclared action", a.name));
        }
    }
    for e in &effects {
        if !actions.iter().any(|a| a.name == e.action) {
            return Err(format!("expected effect for undeclared action {}", e.action));
        }
    }
    Ok(Contract {
        version,
        controller: s(c, "id")?,
        kind,
        controller_version: s(c, "version")?,
        runbook_version: s(c, "runbook_version").unwrap_or_default(),
        reads,
        actions,
        effects,
        policy,
    })
}

/// Derived contract from a minimal HorizontalPodAutoscaler description (ADR 13 importers).
pub fn from_hpa(name: &str, min_replicas: u32, max_replicas: u32, metric: &str) -> Contract {
    Contract {
        version: 1,
        controller: format!("hpa/{}", name),
        kind: "automated".into(),
        controller_version: "hpa-v2".into(),
        runbook_version: String::new(),
        reads: vec![SignalRead { name: metric.into(), min_confidence: 128 }],
        actions: vec![
            Action { name: "scale_up".into(), blast_radius: max_replicas.saturating_sub(min_replicas), max_repeats: 3, window_ns: 300_000_000_000, conflicts: vec!["scale_down".into()], readiness_signal: None },
            Action { name: "scale_down".into(), blast_radius: max_replicas.saturating_sub(min_replicas), max_repeats: 3, window_ns: 300_000_000_000, conflicts: vec!["scale_up".into()], readiness_signal: None },
        ],
        effects: vec![Effect { action: "scale_up".into(), signal: metric.into(), direction: -1, magnitude: 0.0, deadline_ns: 120_000_000_000, learned: false }],
        policy: Policy::Hold,
    }
}

#[cfg(test)]
pub const EXAMPLE: &str = r#"{
 "contract_version": 1,
 "controller": {"id": "autoscaler", "kind": "automated", "version": "3.1", "runbook_version": "r7"},
 "signals_read": [{"name": "payment.latency_ms", "min_confidence": 150}],
 "actions": [
  {"name": "scale_up", "blast_radius": 3, "max_repeats": 2, "window_ns": 60000000000, "conflicts": ["scale_down"]},
  {"name": "scale_down", "blast_radius": 3, "max_repeats": 2, "window_ns": 60000000000, "conflicts": ["scale_up"]},
  {"name": "restart", "blast_radius": 1}
 ],
 "expected_effects": [{"action": "scale_up", "signal": "payment.latency_ms", "direction": "down", "magnitude": 10, "deadline_ns": 30000000000}],
 "low_confidence_policy": {"mode": "fallback", "fallback_action": "restart"}
}"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_example() {
        let c = parse(EXAMPLE).unwrap();
        assert_eq!(c.controller, "autoscaler");
        assert_eq!(c.actions.len(), 3);
        assert_eq!(c.policy, Policy::Fallback("restart".into()));
        assert_eq!(c.effects[0].direction, -1);
    }
    #[test]
    fn rejects_bad_contracts() {
        assert!(parse(&EXAMPLE.replace("\"contract_version\": 1", "\"contract_version\": 2")).is_err());
        assert!(parse(&EXAMPLE.replace("automated", "robot")).is_err());
        assert!(parse(&EXAMPLE.replace("\"conflicts\": [\"scale_down\"]", "\"conflicts\": [\"nope\"]")).is_err());
        assert!(parse(&EXAMPLE.replace("fallback_action", "x")).is_err());
    }
    #[test]
    fn hpa_importer() {
        let c = from_hpa("web", 2, 10, "cpu");
        assert_eq!(c.actions[0].blast_radius, 8);
    }
}
