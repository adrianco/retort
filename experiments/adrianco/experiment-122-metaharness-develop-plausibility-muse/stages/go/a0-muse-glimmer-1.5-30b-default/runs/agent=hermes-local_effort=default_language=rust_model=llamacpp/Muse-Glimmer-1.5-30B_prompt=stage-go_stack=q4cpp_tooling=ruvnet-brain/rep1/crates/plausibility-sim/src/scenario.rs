//! Scenario files (ADR 12): TOML, naming the seed, the duration and the injections.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::hazards::Hazard;
use crate::model;

pub const S: i64 = 1_000_000_000;

#[derive(Deserialize, Debug)]
struct File {
    name: String,
    #[serde(default)]
    description: String,
    seed: u64,
    duration_s: u64,
    #[serde(default)]
    injection: Vec<InjectionSpec>,
}

#[derive(Deserialize, Debug)]
struct InjectionSpec {
    hazard: String,
    signal: String,
    start_s: u64,
    end_s: u64,
    /// Whether a hot-path run should detect this injection. Defaults to the hazard's
    /// hot-path capability. Cold-path hazards are expected to go undetected here.
    expect_detect: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Injection {
    pub hazard: Hazard,
    /// Model index (zone-major) of the signal.
    pub index: usize,
    pub series: u64,
    pub signal: String,
    pub start_ns: i64,
    pub end_ns: i64,
    pub expect_detect: bool,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub seed: u64,
    pub duration_ns: i64,
    pub injections: Vec<Injection>,
    /// SHA-256 of the scenario file's bytes (ADR 4 manifest).
    pub sha256: String,
}

/// Parses a scenario from its TOML text.
pub fn parse(text: &str) -> Result<Scenario, String> {
    let file: File = toml::from_str(text).map_err(|e| format!("scenario: {e}"))?;
    if file.duration_s == 0 {
        return Err("duration_s must be > 0".into());
    }
    let mut injections = Vec::new();
    for spec in file.injection {
        let hazard = Hazard::parse(&spec.hazard)?;
        let index = model::parse_signal(&spec.signal)?;
        if spec.start_s >= spec.end_s || spec.end_s > file.duration_s {
            return Err(format!("{}: need start_s < end_s <= duration_s", spec.signal));
        }
        if hazard == Hazard::Overflow && index % model::SIGNALS_PER_ZONE != model::COUNTER {
            return Err("overflow needs a cumulative counter (svc.requests_total)".into());
        }
        injections.push(Injection {
            hazard,
            index,
            series: model::series_id(index),
            signal: spec.signal,
            start_ns: spec.start_s as i64 * S,
            end_ns: spec.end_s as i64 * S,
            expect_detect: spec.expect_detect.unwrap_or(hazard.hot_checkable()),
        });
    }
    Ok(Scenario {
        name: file.name,
        description: file.description,
        seed: file.seed,
        duration_ns: file.duration_s as i64 * S,
        injections,
        sha256: sha256_hex(text.as_bytes()),
    })
}

pub fn load(path: &std::path::Path) -> Result<Scenario, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
