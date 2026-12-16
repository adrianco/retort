//! Scenario files (TOML, ADR 12).

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflowed,
    Corrupted,
    OutOfOrder,
    TooRapid,
    Infrequent,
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
        Hazard::Infrequent,
        Hazard::Delayed,
        Hazard::Coordination,
        Hazard::Degradation,
    ];
    /// Hazard number 1..=10 (DESIGN.md hazard table).
    pub fn number(self) -> u8 {
        Self::ALL.iter().position(|&h| h == self).unwrap() as u8 + 1
    }
    pub fn name(self) -> &'static str {
        plausibility_core::flags::NAMES[self.number() as usize - 1]
    }
    pub fn flag(self) -> u16 {
        plausibility_core::flags::hazard(self.number())
    }
    /// Whether the hot path is expected to detect this hazard (DESIGN.md, ADR 7).
    pub fn hot(self) -> bool {
        !matches!(self, Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation)
    }
    pub fn from_name(s: &str) -> Option<Hazard> {
        Self::ALL.iter().copied().find(|h| h.name() == s)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Injection {
    pub hazard: Hazard,
    /// Series name or glob with `*` (matches any run of characters).
    pub selector: String,
    pub start_s: f64,
    pub end_s: f64,
    /// delayed: extra lag (default 5000 ms)
    pub delay_ms: Option<i64>,
    /// too_rapid: rate multiplier (default 100)
    pub rate_mult: Option<i64>,
    /// infrequent: keep one emission in `keep` (default 4)
    pub keep: Option<u64>,
    /// degradation: lag added by the end of the interval (default 1500 ms)
    pub max_extra_lag_ms: Option<i64>,
}

fn default_tick_ms() -> i64 {
    100
}
fn default_rps() -> f64 {
    300.0
}
fn default_period() -> i64 {
    3600
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub seed: u64,
    pub duration_s: i64,
    #[serde(default = "default_tick_ms")]
    pub tick_ms: i64,
    #[serde(default = "default_rps")]
    pub base_rps: f64,
    #[serde(default = "default_period")]
    pub diurnal_period_s: i64,
    #[serde(default, rename = "injection")]
    pub injections: Vec<Injection>,
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Scenario, String> {
        let s: Scenario = toml::from_str(text).map_err(|e| e.to_string())?;
        if s.duration_s <= 0 || s.tick_ms <= 0 || s.diurnal_period_s <= 0 {
            return Err("duration_s, tick_ms and diurnal_period_s must be positive".into());
        }
        for i in &s.injections {
            if !(i.end_s > i.start_s) {
                return Err(format!("injection {:?}: end_s must exceed start_s", i.hazard));
            }
        }
        Ok(s)
    }
}

/// Glob match with `*` only.
pub fn glob(pat: &str, s: &str) -> bool {
    let p = pat.as_bytes();
    let t = s.as_bytes();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globbing() {
        assert!(glob("api.*.requests", "api.a.requests"));
        assert!(glob("*", "x"));
        assert!(!glob("api.*.requests", "api.a.errors"));
        assert!(glob("api.a.requests", "api.a.requests"));
    }
    #[test]
    fn hazard_numbers() {
        assert_eq!(Hazard::Missing.number(), 1);
        assert_eq!(Hazard::Degradation.number(), 10);
        assert_eq!(Hazard::OutOfOrder.name(), "out_of_order");
        assert_eq!(Hazard::from_name("too_rapid"), Some(Hazard::TooRapid));
    }
}
