//! Scenario files (ADR 12): a seed, a duration, a model system and a script of injections.
//! The format is TOML; see the README at the repository root.
//!
//! The model system is the payment topology (`topology.rs`) unless `model = "none"`. Scenarios
//! can add series (`[[series]]`) and near-duplicate floods (`[[flood]]`, ADR 20). Series ids are
//! assigned in declaration order: model series first (zone-major), then `[[series]]`, then flood
//! members. Injections name series; a trailing `*` names every series with that prefix.

use crate::topology;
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
    /// `payment` (the default model, ADR 12) or `none` (only the series below).
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub engine: EngineSpec,
    #[serde(default)]
    pub series: Vec<SeriesSpec>,
    #[serde(default)]
    pub flood: Vec<FloodSpec>,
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

fn default_model() -> String {
    "payment".to_string()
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

/// One metric series: name `<component>.<metric>.<zone>` for the model, free for extras.
#[derive(Debug, Clone, Deserialize)]
pub struct SeriesSpec {
    pub name: String,
    /// Assigned by `Scenario::series` (declared ids are ignored).
    #[serde(default)]
    pub id: u64,
    /// Component and zone, for the telemetry and the declared topology. Empty for free series.
    #[serde(default)]
    pub component: String,
    #[serde(default)]
    pub zone: String,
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
    /// Offset of the first emission from the interval boundary (staggers floods).
    #[serde(default)]
    pub phase_ms: i64,
    pub max_step: Option<f64>,
    pub budget: Option<u32>,
    pub max_lag_ms: Option<i64>,
    /// Template cluster id (ADR 20): the series is a member of this cluster in the threshold table.
    pub cluster: Option<u32>,
}

fn default_kind() -> String {
    "gauge".to_string()
}

/// A flood of near-duplicate series (ADR 20 golden fixture): `count` members named
/// `<prefix>.<i>`, all in cluster `cluster`.
#[derive(Debug, Clone, Deserialize)]
pub struct FloodSpec {
    pub prefix: String,
    pub count: u32,
    pub cluster: u32,
    pub interval_ms: i64,
    pub base: f64,
    #[serde(default)]
    pub noise: f64,
    #[serde(default)]
    pub lag_ms: i64,
    #[serde(default)]
    pub jitter_ms: i64,
    pub max_step: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InjectionSpec {
    pub hazard: u8,
    /// Names of the series the injection applies to (a trailing `*` matches a prefix).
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

    /// Every series of the scenario, with ids assigned in declaration order.
    pub fn series(&self) -> Vec<SeriesSpec> {
        let mut out: Vec<SeriesSpec> = Vec::new();
        match self.model.as_str() {
            "payment" => out.extend(topology::payment_series()),
            _ => {}
        }
        out.extend(self.series.iter().cloned());
        for f in &self.flood {
            for i in 0..f.count as i64 {
                out.push(SeriesSpec {
                    name: format!("{}.{i}", f.prefix),
                    id: 0,
                    component: f.prefix.clone(),
                    zone: String::new(),
                    kind: "gauge".into(),
                    interval_ms: f.interval_ms,
                    base: f.base,
                    amplitude: 0.0,
                    noise: f.noise,
                    lag_ms: f.lag_ms,
                    jitter_ms: f.jitter_ms,
                    phase_ms: i as i64 * f.interval_ms / f.count.max(1) as i64,
                    max_step: f.max_step,
                    budget: None,
                    max_lag_ms: None,
                    cluster: Some(f.cluster),
                });
            }
        }
        for (i, s) in out.iter_mut().enumerate() {
            s.id = i as u64 + 1;
        }
        out
    }

    /// Indices into `series()` named by an injection pattern.
    pub fn resolve(&self, pattern: &str, series: &[SeriesSpec]) -> Vec<usize> {
        match pattern.strip_suffix('*') {
            Some(prefix) => series
                .iter()
                .enumerate()
                .filter(|(_, s)| s.name.starts_with(prefix))
                .map(|(i, _)| i)
                .collect(),
            None => series
                .iter()
                .enumerate()
                .filter(|(_, s)| s.name == pattern)
                .map(|(i, _)| i)
                .collect(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.duration_s == 0 {
            return Err("duration_s must be positive".into());
        }
        if self.model != "payment" && self.model != "none" {
            return Err(format!("model {:?} unknown (payment or none)", self.model));
        }
        let series = self.series();
        let mut names = std::collections::BTreeSet::new();
        for s in &series {
            if !names.insert(s.name.clone()) {
                return Err(format!("series name {} repeated", s.name));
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
                if self.resolve(n, &series).is_empty() {
                    return Err(format!("injection names unknown series {n}"));
                }
            }
        }
        Ok(())
    }
}

impl Scenario {
    /// Indices of every series named by any of the patterns, in pattern order, without repeats.
    pub fn resolve_all(&self, patterns: &[String], series: &[SeriesSpec]) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for p in patterns {
            for i in self.resolve(p, series) {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
        }
        out
    }
}
