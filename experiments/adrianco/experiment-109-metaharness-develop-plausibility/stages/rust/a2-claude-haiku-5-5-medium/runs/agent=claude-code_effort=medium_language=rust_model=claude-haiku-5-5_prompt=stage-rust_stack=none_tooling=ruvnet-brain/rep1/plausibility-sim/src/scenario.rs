//! Scenario files (TOML): a seed, a duration and a list of injections (ADR 12).

use crate::hazard::Hazard;
use crate::model::{self, SeriesDef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub struct ScenarioFile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub seed: u64,
    pub duration_s: u64,
    #[serde(default)]
    pub injection: Vec<InjectionSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct InjectionSpec {
    pub hazard: Hazard,
    /// `component/zone/metric`; any part may be `*`.
    pub selector: String,
    pub start_s: f64,
    pub end_s: f64,
    /// too_rapid: arrivals per second during the interval (default 60).
    pub rate_per_s: Option<f64>,
    /// too_infrequent: keep one emission in this many (default 3).
    pub keep: Option<u32>,
    /// delayed: extra arrival delay in ms (default 8000).
    /// out_of_order: extra delay for even sequence numbers in ms (default 1500).
    pub delay_ms: Option<f64>,
    /// overflowed: multiplier applied to the value (default 10000).
    pub scale: Option<f64>,
    /// corrupted: every n-th emission becomes NaN (default 3).
    pub nan_every: Option<u32>,
    /// degradation: drift in value units per second (default 0.5).
    pub drift_per_s: Option<f64>,
}

/// Ground truth for one injection (one line of `truth.jsonl`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Truth {
    pub hazard: Hazard,
    pub number: u8,
    pub path: String,
    pub selector: String,
    pub series: Vec<u64>,
    /// Injection interval on arrival time (extended by any arrival delay it adds).
    pub start_ns: i64,
    pub end_ns: i64,
    /// Scoring grace: 3 x the largest expected interval among the series.
    pub grace_ns: i64,
}

/// A resolved injection, used by the generator.
#[derive(Clone, Debug)]
pub struct Injection {
    pub truth: Truth,
    pub emit_start_ns: i64,
    pub emit_end_ns: i64,
    pub rate_per_s: f64,
    pub keep: u64,
    pub delay_ns: i64,
    pub scale: f64,
    pub nan_every: u64,
    pub drift_per_s: f64,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_ns: i64,
    pub injections: Vec<Injection>,
}

pub fn ns_of_s(s: f64) -> i64 {
    (s * 1e9).round() as i64
}

/// Expand a selector to the series it names, in series-id order.
pub fn expand_selector(sel: &str, defs: &[SeriesDef]) -> Result<Vec<u64>, String> {
    let parts: Vec<&str> = sel.split('/').collect();
    if parts.len() != 3 {
        return Err(format!("selector '{sel}' must be component/zone/metric"));
    }
    let mut out = Vec::new();
    for d in defs {
        let comp = model::COMPONENTS[d.comp].0;
        let zone = model::ZONES[d.zone].0;
        let metric = model::METRICS[d.metric];
        let ok = (parts[0] == "*" || parts[0] == comp)
            && (parts[1] == "*" || parts[1] == zone)
            && (parts[2] == "*" || parts[2] == metric);
        if ok {
            out.push(d.id);
        }
    }
    if out.is_empty() {
        return Err(format!("selector '{sel}' matches no series"));
    }
    Ok(out)
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Scenario, String> {
        let f: ScenarioFile = toml::from_str(text).map_err(|e| e.to_string())?;
        Self::resolve(f)
    }

    pub fn resolve(f: ScenarioFile) -> Result<Scenario, String> {
        let defs = model::series_defs();
        let duration_ns = f.duration_s as i64 * 1_000_000_000;
        let mut injections = Vec::new();
        for spec in &f.injection {
            let series = expand_selector(&spec.selector, &defs)?;
            let start_ns = ns_of_s(spec.start_s);
            let end_ns = ns_of_s(spec.end_s);
            if !(0 <= start_ns && start_ns < end_ns && end_ns <= duration_ns) {
                return Err(format!("injection {} interval must lie within the run", spec.hazard.name()));
            }
            let delay_ms = match spec.hazard {
                Hazard::Delayed => spec.delay_ms.unwrap_or(8000.0),
                Hazard::OutOfOrder => spec.delay_ms.unwrap_or(1500.0),
                _ => 0.0,
            };
            let delay_ns = (delay_ms * 1e6).round() as i64;
            // arrivals of affected samples can land up to delay_ns after the emission interval
            let extra = if matches!(spec.hazard, Hazard::Delayed | Hazard::OutOfOrder) { delay_ns } else { 0 };
            let grace_ns = 3 * model::PERIOD_NS;
            injections.push(Injection {
                truth: Truth {
                    hazard: spec.hazard,
                    number: spec.hazard.number(),
                    path: spec.hazard.path().to_string(),
                    selector: spec.selector.clone(),
                    series,
                    start_ns,
                    end_ns: end_ns + extra,
                    grace_ns,
                },
                emit_start_ns: start_ns,
                emit_end_ns: end_ns,
                rate_per_s: spec.rate_per_s.unwrap_or(60.0),
                keep: spec.keep.unwrap_or(3).max(1) as u64,
                delay_ns,
                scale: spec.scale.unwrap_or(10_000.0),
                nan_every: spec.nan_every.unwrap_or(3).max(1) as u64,
                drift_per_s: spec.drift_per_s.unwrap_or(0.5),
            });
        }
        Ok(Scenario { name: f.name, seed: f.seed, duration_ns, injections })
    }
}
