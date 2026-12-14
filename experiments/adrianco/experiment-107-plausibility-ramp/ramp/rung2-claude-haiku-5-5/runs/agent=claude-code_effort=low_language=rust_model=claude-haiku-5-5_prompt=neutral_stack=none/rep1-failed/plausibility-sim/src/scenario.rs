//! Scenario files (TOML, ADR 12): a seed, a duration and a list of injections.

use serde::{Deserialize, Serialize};

/// Hazards that can be injected. The first seven are decided by the hot path;
/// the last three need the cold path and are scored as "cold path" (SPEC section 13).
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Hazard {
    Missing,
    OutOfOrder,
    Overflow,
    Corrupted,
    TooRapid,
    TooInfrequent,
    Delayed,
    Zeroed,
    Coordination,
    Degradation,
}

impl Hazard {
    pub fn name(self) -> &'static str {
        match self {
            Hazard::Missing => "missing",
            Hazard::OutOfOrder => "out_of_order",
            Hazard::Overflow => "overflow",
            Hazard::Corrupted => "corrupted",
            Hazard::TooRapid => "too_rapid",
            Hazard::TooInfrequent => "too_infrequent",
            Hazard::Delayed => "delayed",
            Hazard::Zeroed => "zeroed",
            Hazard::Coordination => "coordination",
            Hazard::Degradation => "degradation",
        }
    }

    /// The hot-path flag this hazard sets, or `None` for cold-path hazards.
    pub fn hot_flag(self) -> Option<u16> {
        use plausibility_core::flags::*;
        match self {
            Hazard::Missing => Some(MISSING),
            Hazard::OutOfOrder => Some(OUT_OF_ORDER),
            Hazard::Overflow => Some(OVERFLOW),
            Hazard::Corrupted => Some(CORRUPTED),
            Hazard::TooRapid => Some(TOO_RAPID),
            Hazard::TooInfrequent => Some(TOO_INFREQUENT),
            Hazard::Delayed => Some(DELAYED),
            Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation => None,
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Injection {
    pub hazard: Hazard,
    /// `api.requests`, `api.latency_ms` or `payment.errors`.
    pub signal: String,
    /// Optional zone (`a`, `b` or `c`); absent means every zone.
    #[serde(default)]
    pub zone: Option<String>,
    pub start_s: u64,
    pub end_s: u64,
    /// too_rapid: extra samples per second per series. Default 1 (no extra).
    #[serde(default = "one")]
    pub factor: u64,
    /// delayed: seconds added to arrival time. Default 5.
    #[serde(default = "five")]
    pub delay_s: u64,
}

fn one() -> u64 {
    1
}
fn five() -> u64 {
    5
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_s: u64,
    #[serde(default, rename = "injection")]
    pub injections: Vec<Injection>,
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Scenario, String> {
        let s: Scenario = toml::from_str(text).map_err(|e| e.to_string())?;
        for inj in &s.injections {
            if inj.end_s <= inj.start_s {
                return Err(format!(
                    "injection {:?}: end_s must exceed start_s",
                    inj.hazard
                ));
            }
            if inj.end_s > s.duration_s {
                return Err(format!("injection {:?}: ends after duration", inj.hazard));
            }
            if inj.factor == 0 {
                return Err("factor must be at least 1".into());
            }
        }
        Ok(s)
    }
}
