//! Control contract types and JSON parsing (schemas/control-contract.schema.json).
use plausibility_io::json::{self, Json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerKind { Human, Automated, Ai }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Up, Down, None }
impl Direction {
    pub fn parse(s: &str) -> Direction { match s { "up" => Direction::Up, "down" => Direction::Down, _ => Direction::None } }
    pub fn opposite(self, o: Direction) -> bool { matches!((self, o), (Direction::Up, Direction::Down) | (Direction::Down, Direction::Up)) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowConfidencePolicy { Hold, Fallback, Escalate }

#[derive(Clone, Debug, PartialEq)]
pub struct SignalSpec { pub series: String, pub min_confidence: u8 }
#[derive(Clone, Debug, PartialEq)]
pub struct Ready { pub series: String, pub min: f64, pub max: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct ActionSpec {
    pub name: String, pub target: String, pub direction: Direction,
    pub blast_radius_limit: Option<u32>, pub ready: Option<Ready>,
    pub useful_window_ms: Option<i64>, pub trigger_deadline_ms: Option<i64>,
    pub max_repeats: Option<u32>, pub repeat_window_ms: Option<i64>, pub max_duration_ms: Option<i64>,
    pub after: Vec<String>, pub conflicts_with: Vec<String>, pub exercise_within_ms: Option<i64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Effect { pub action: String, pub signal: String, pub direction: Direction, pub magnitude: f64, pub deadline_ms: i64, pub learned: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Contract {
    pub controller_id: String, pub kind: ControllerKind, pub version: String, pub config_version: String,
    pub time_constant_ms: i64,
    pub signals: Vec<SignalSpec>, pub actions: Vec<ActionSpec>, pub effects: Vec<Effect>,
    pub low_confidence_policy: LowConfidencePolicy, pub fallback_action: Option<String>,
}

impl Contract {
    pub fn action(&self, name: &str) -> Option<&ActionSpec> { self.actions.iter().find(|a| a.name == name) }
}

fn s(o: &Json, k: &str) -> Option<String> { o.get(k).and_then(|v| v.as_str()).map(String::from) }
fn strs(o: &Json, k: &str) -> Vec<String> { o.get(k).and_then(|v| v.as_arr()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() }

/// Parse and validate a contract against the v1 schema's required fields.
pub fn parse_contract(text: &str) -> Result<Contract, String> {
    let o = json::parse(text)?;
    if o.opt_u64("schema_version")? != Some(1) { return Err("schema_version must be 1".into()); }
    let req = |k: &str| s(&o, k).ok_or(format!("missing {k}"));
    let kind = match req("kind")?.as_str() { "human" => ControllerKind::Human, "automated" => ControllerKind::Automated, "ai" => ControllerKind::Ai, k => return Err(format!("bad kind {k}")) };
    let policy = match req("low_confidence_policy")?.as_str() { "hold" => LowConfidencePolicy::Hold, "fallback" => LowConfidencePolicy::Fallback, "escalate" => LowConfidencePolicy::Escalate, p => return Err(format!("bad policy {p}")) };
    let arr = |k: &str| o.get(k).and_then(|v| v.as_arr()).map(|a| a.to_vec()).ok_or(format!("missing {k}"));
    let signals = arr("signals")?.iter().map(|x| Ok(SignalSpec { series: s(x, "series").ok_or("signal.series")?, min_confidence: x.opt_u64("min_confidence")?.unwrap_or(0).min(255) as u8 })).collect::<Result<Vec<_>, String>>()?;
    let actions = arr("actions")?.iter().map(|x| Ok(ActionSpec {
        name: s(x, "name").ok_or("action.name")?, target: s(x, "target").ok_or("action.target")?,
        direction: Direction::parse(&s(x, "direction").unwrap_or_default()),
        blast_radius_limit: x.opt_u64("blast_radius_limit")?.map(|v| v as u32),
        ready: match x.get("ready") { Some(r) => Some(Ready { series: s(r, "series").ok_or("ready.series")?, min: r.opt_f64("min")?.unwrap_or(f64::NEG_INFINITY), max: r.opt_f64("max")?.unwrap_or(f64::INFINITY) }), None => None },
        useful_window_ms: x.opt_i64("useful_window_ms")?, trigger_deadline_ms: x.opt_i64("trigger_deadline_ms")?,
        max_repeats: x.opt_u64("max_repeats")?.map(|v| v as u32), repeat_window_ms: x.opt_i64("repeat_window_ms")?, max_duration_ms: x.opt_i64("max_duration_ms")?,
        after: strs(x, "after"), conflicts_with: strs(x, "conflicts_with"), exercise_within_ms: x.opt_i64("exercise_within_ms")?,
    })).collect::<Result<Vec<_>, String>>()?;
    let effects = o.get("effects").and_then(|v| v.as_arr()).unwrap_or(&[]).iter().map(|x| Ok(Effect {
        action: s(x, "action").ok_or("effect.action")?, signal: s(x, "signal").ok_or("effect.signal")?,
        direction: Direction::parse(&s(x, "direction").ok_or("effect.direction")?), magnitude: x.opt_f64("magnitude")?.unwrap_or(0.0),
        deadline_ms: x.req_i64("deadline_ms")?, learned: x.opt_bool("learned")?.unwrap_or(false),
    })).collect::<Result<Vec<_>, String>>()?;
    for e in &effects { if !actions.iter().any(|a| a.name == e.action) { return Err(format!("effect for undeclared action {}", e.action)); } }
    Ok(Contract { controller_id: req("controller_id")?, kind, version: req("version")?, config_version: s(&o, "config_version").unwrap_or_default(),
        time_constant_ms: o.opt_i64("time_constant_ms")?.unwrap_or(60_000), signals, actions, effects, low_confidence_policy: policy, fallback_action: s(&o, "fallback_action") })
}
