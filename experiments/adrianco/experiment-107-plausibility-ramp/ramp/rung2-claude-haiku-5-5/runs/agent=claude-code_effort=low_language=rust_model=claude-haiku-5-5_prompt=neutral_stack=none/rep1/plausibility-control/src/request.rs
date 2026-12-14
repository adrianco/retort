//! Evidence supplied by the caller with each request (`params.plausibility`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One signal reading: the controller's view of a signal, with the verdict
/// confidence (0 to 255) from the observability filter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalReading {
    pub value: f64,
    pub confidence: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FiredTrigger {
    pub signal: String,
    pub at_ms: i64,
}

/// Evidence for a `tools/call`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Evidence {
    pub controller: String,
    #[serde(default)]
    pub controller_version: Option<String>,
    pub now_ms: i64,
    #[serde(default)]
    pub signals: BTreeMap<String, SignalReading>,
    #[serde(default)]
    pub triggers_fired: Vec<FiredTrigger>,
}

/// Before and after readings of one expected-effect signal over an action
/// episode. Emitted by `end_action`, consumed by the model filter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectObservation {
    pub signal: String,
    pub before: SignalReading,
    pub after: SignalReading,
}
