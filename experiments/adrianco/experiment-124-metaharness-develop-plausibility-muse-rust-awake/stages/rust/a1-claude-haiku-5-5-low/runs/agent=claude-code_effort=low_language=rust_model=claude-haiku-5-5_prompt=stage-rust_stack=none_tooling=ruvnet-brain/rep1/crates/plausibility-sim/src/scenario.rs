//! Scenario files (ADR 12): TOML documents in `scenarios/` naming the seed,
//! duration, customer load and injections for one run.

use crate::model;
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub const DEFAULT_SEED: u64 = 42;
pub const DEFAULT_DURATION_S: u64 = 120;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_duration")]
    pub duration_s: u64,
    #[serde(default)]
    pub load: Load,
    #[serde(default)]
    pub injections: Vec<Injection>,
}

fn default_seed() -> u64 {
    DEFAULT_SEED
}
fn default_duration() -> u64 {
    DEFAULT_DURATION_S
}

/// Customer load driver: requests per second at the diurnal peak-scale of 1000
/// permille, a start hour of day, and an optional 24-entry diurnal profile.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Load {
    pub base_rps: i64,
    pub start_hour: i64,
    pub profile_permille: Option<Vec<i64>>,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            base_rps: 250,
            start_hour: 14,
            profile_permille: None,
        }
    }
}

impl Load {
    /// The 24 hourly multipliers (permille of `base_rps`).
    pub fn profile(&self) -> [i64; 24] {
        match &self.profile_permille {
            Some(v) if v.len() == 24 => std::array::from_fn(|i| v[i]),
            _ => model::DIURNAL_24H_PERMILLE,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Injection {
    pub hazard: String,
    pub series: String,
    /// First affected second (inclusive).
    pub start_s: i64,
    /// Last affected second (inclusive).
    pub end_s: i64,
    #[serde(default)]
    pub params: toml::Table,
}

impl Scenario {
    /// Parse and validate a scenario document.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let sc: Scenario = toml::from_str(text).map_err(|e| format!("invalid scenario: {e}"))?;
        sc.validate()?;
        Ok(sc)
    }

    /// Load a scenario file. The `name` field must equal the file stem.
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sc = Self::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if sc.name != stem {
            return Err(format!(
                "{}: name {:?} must equal the file stem {stem:?}",
                path.display(),
                sc.name
            ));
        }
        Ok(sc)
    }

    /// Every scenario file in `dir`, sorted by file name.
    pub fn load_dir(dir: &Path) -> Result<Vec<(std::path::PathBuf, Self)>, String> {
        let mut paths: Vec<_> = fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
            .collect();
        paths.sort();
        paths
            .into_iter()
            .map(|p| Self::load_file(&p).map(|sc| (p, sc)))
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        let name = &self.name;
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("scenario name {name:?} must be [A-Za-z0-9_]+"));
        }
        if self.duration_s == 0 {
            return Err(format!("scenario {name}: duration_s must be > 0"));
        }
        if self.load.base_rps <= 0 {
            return Err(format!("scenario {name}: load.base_rps must be > 0"));
        }
        if !(0..=23).contains(&self.load.start_hour) {
            return Err(format!("scenario {name}: load.start_hour must be 0..=23"));
        }
        if let Some(p) = &self.load.profile_permille {
            if p.len() != 24 || p.iter().any(|&v| v < 0) {
                return Err(format!(
                    "scenario {name}: load.profile_permille needs 24 values >= 0"
                ));
            }
        }
        model::resolve(self, &model::series_defs())
            .map(|_| ())
            .map_err(|e| format!("scenario {name}: {e}"))
    }
}
