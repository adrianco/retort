//! Scenario files (ADR 12): TOML, one seeded script of load and injections.
//! Hazard names and the bits they map to follow SPEC.md.

use plausibility_core::flag;
use serde::Deserialize;

/// The ten sensor-metric hazards (DESIGN.md, hazard coverage table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflowed,
    Corrupted,
    OutOfOrder,
    TooRapid,
    TooInfrequent,
    Delayed,
    Coordination,
    Degradation,
}

impl Hazard {
    pub const ALL: [Hazard; 10] = [
        Hazard::Missing,
        Hazard::Zeroed,
        Hazard::Overflowed,
        Hazard::Corrupted,
        Hazard::OutOfOrder,
        Hazard::TooRapid,
        Hazard::TooInfrequent,
        Hazard::Delayed,
        Hazard::Coordination,
        Hazard::Degradation,
    ];

    pub fn parse(s: &str) -> Option<Hazard> {
        Hazard::ALL.iter().copied().find(|h| h.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Hazard::Missing => "missing",
            Hazard::Zeroed => "zeroed",
            Hazard::Overflowed => "overflowed",
            Hazard::Corrupted => "corrupted",
            Hazard::OutOfOrder => "out_of_order",
            Hazard::TooRapid => "too_rapid",
            Hazard::TooInfrequent => "too_infrequent",
            Hazard::Delayed => "delayed",
            Hazard::Coordination => "coordination",
            Hazard::Degradation => "degradation",
        }
    }

    /// The flag bit the hot path sets for this hazard.
    pub fn bit(self) -> u16 {
        match self {
            Hazard::Missing => flag::MISSING,
            Hazard::Zeroed => flag::ZEROED,
            Hazard::Overflowed => flag::OVERFLOW,
            Hazard::Corrupted => flag::CORRUPTED,
            Hazard::OutOfOrder => flag::OUT_OF_ORDER,
            Hazard::TooRapid => flag::TOO_RAPID,
            Hazard::TooInfrequent => flag::TOO_INFREQUENT,
            Hazard::Delayed => flag::DELAYED,
            Hazard::Coordination => flag::COORDINATION,
            Hazard::Degradation => flag::DEGRADATION,
        }
    }

    /// Hazards 2, 9 and 10 need the cold path, which is not built yet.
    pub fn is_cold(self) -> bool {
        matches!(
            self,
            Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation
        )
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct ScenarioFile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub seed: u64,
    pub duration_s: u64,
    #[serde(default)]
    pub injection: Vec<InjectionSpec>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct InjectionSpec {
    pub hazard: String,
    pub signal: String,
    #[serde(default)]
    pub zone: Option<String>,
    pub start_s: u64,
    pub end_s: u64,
}

impl ScenarioFile {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let s: ScenarioFile = toml::from_str(text).map_err(|e| format!("scenario: {e}"))?;
        for inj in &s.injection {
            if Hazard::parse(&inj.hazard).is_none() {
                return Err(format!("unknown hazard {:?}", inj.hazard));
            }
            if inj.start_s >= inj.end_s || inj.end_s > s.duration_s {
                return Err(format!(
                    "injection {} must satisfy start_s < end_s <= duration_s",
                    inj.hazard
                ));
            }
        }
        Ok(s)
    }
}
