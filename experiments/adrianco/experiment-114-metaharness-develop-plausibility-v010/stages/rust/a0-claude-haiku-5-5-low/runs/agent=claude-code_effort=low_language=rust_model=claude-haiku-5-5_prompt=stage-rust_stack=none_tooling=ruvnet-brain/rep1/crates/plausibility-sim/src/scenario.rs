//! Scenario files (ADR 12): a seed, a duration, a model system and a script of injections.
//! The format is TOML; see the README at the repository root.

use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct Scenario {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The hazard this scenario exists to exercise (0 for the clean run). Informational.
    #[serde(default)]
    pub hazard: u8,
    pub seed: u64,
    pub duration_s: u64,
    #[serde(default)]
    pub engine: EngineSpec,
    pub series: Vec<SeriesSpec>,
    #[serde(default)]
    pub injection: Vec<InjectionSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EngineSpec {
    #[serde(default = "default_window")]
    pub window_ns: i64,
    #[serde(default = "default_global")]
    pub global_budget: u32,
    #[serde(default = "default_cap")]
    pub max_series: usize,
}

impl Default for EngineSpec {
    fn default() -> Self {
        EngineSpec {
            window_ns: default_window(),
            global_budget: default_global(),
            max_series: default_cap(),
        }
    }
}

fn default_window() -> i64 {
    1_000_000_000
}
fn default_global() -> u32 {
    1000
}
fn default_cap() -> usize {
    1024
}

#[derive(Debug, Clone, Deserialize)]
pub struct SeriesSpec {
    pub name: String,
    pub id: u64,
    /// `gauge` or `counter` (a cumulative count).
    #[serde(default = "default_kind")]
    pub kind: String,
    pub interval_ms: i64,
    pub base: f64,
    #[serde(default)]
    pub amplitude: f64,
    #[serde(default)]
    pub noise: f64,
    #[serde(default)]
    pub lag_ms: i64,
    #[serde(default)]
    pub jitter_ms: i64,
    pub max_step: Option<f64>,
    pub budget: Option<u32>,
    pub max_lag_ms: Option<i64>,
}

fn default_kind() -> String {
    "gauge".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct InjectionSpec {
    pub hazard: u8,
    /// Names of the series the injection applies to.
    pub series: Vec<String>,
    pub start_s: u64,
    pub end_s: u64,
    /// Interval stretch for hazard 7 (default 2.5).
    pub factor: Option<f64>,
}

impl Scenario {
    pub fn load(path: &Path) -> Result<(Scenario, Vec<u8>), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let sc: Scenario = toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
        sc.validate()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((sc, bytes))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.duration_s == 0 {
            return Err("duration_s must be positive".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for s in &self.series {
            if !ids.insert(s.id) {
                return Err(format!("series id {} repeated", s.id));
            }
            if s.interval_ms <= 0 {
                return Err(format!("series {} interval_ms must be positive", s.name));
            }
            if s.kind != "gauge" && s.kind != "counter" {
                return Err(format!("series {} kind must be gauge or counter", s.name));
            }
        }
        for inj in &self.injection {
            if !(1..=10).contains(&inj.hazard) {
                return Err(format!(
                    "injection hazard {} out of range 1..=10",
                    inj.hazard
                ));
            }
            if inj.end_s <= inj.start_s || inj.end_s > self.duration_s {
                return Err(format!(
                    "injection window {}..{} outside the run",
                    inj.start_s, inj.end_s
                ));
            }
            for n in &inj.series {
                if !self.series.iter().any(|s| &s.name == n) {
                    return Err(format!("injection names unknown series {n}"));
                }
            }
        }
        Ok(())
    }

    pub fn series_index(&self, name: &str) -> Option<usize> {
        self.series.iter().position(|s| s.name == name)
    }
}
