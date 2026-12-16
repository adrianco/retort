//! Threshold tables (SPEC.md section 4). All times are i64 nanoseconds.

use crate::verdict::DEFAULT_PENALTIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gauge,
    Counter,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Gauge => "gauge",
            Kind::Counter => "counter",
        }
    }
    pub fn from_name(s: &str) -> Option<Kind> {
        match s {
            "gauge" => Some(Kind::Gauge),
            "counter" => Some(Kind::Counter),
            _ => None,
        }
    }
}

/// Per-series thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    pub kind: Kind,
    /// Nominal interval between samples (event time). Must be > 0.
    pub expected_interval_ns: i64,
    /// Inclusive physical bounds; values outside are CORRUPTED.
    pub min: f64,
    pub max: f64,
    /// Largest plausible |v - last| for gauges; +Inf disables.
    pub max_step: f64,
    /// Event-to-arrival lag above which DELAYED is set.
    pub max_lag_ns: i64,
    /// Arrival may precede the event time by at most this (clock skew); beyond is CORRUPTED.
    pub max_skew_ns: i64,
    /// Samples per window before the series leaves the `pass` rung. 0 = derive (SPEC 4.2).
    pub budget: u32,
}

impl SeriesConfig {
    pub const fn default_gauge() -> SeriesConfig {
        SeriesConfig {
            kind: Kind::Gauge,
            expected_interval_ns: 10_000_000_000,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            max_lag_ns: 2_000_000_000,
            max_skew_ns: 1_000_000_000,
            budget: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColdMode {
    /// Agent tier: cold-path hazards are not judged here and not flagged (ADR 8).
    Disabled,
    /// Gateway tier: if cold results have expired, every record carries UNCHECKED (ADR 7).
    Required,
}

/// The immutable table the cold path publishes (ADR 8). Version 1 holds only global
/// parameters and the default series config; per-series configs are registered on the filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThresholdTable {
    pub version: u16,
    pub window_ns: i64,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub missing_factor: i64,
    pub infrequent_factor: i64,
    pub cold_mode: ColdMode,
    pub cold_valid_until_ns: i64,
    pub penalties: [u8; 12],
    pub default_series: SeriesConfig,
}

impl Default for ThresholdTable {
    fn default() -> Self {
        ThresholdTable {
            version: 1,
            window_ns: 1_000_000_000,
            global_budget: 100_000,
            sample_keep: 10,
            missing_factor: 3,
            infrequent_factor: 2,
            cold_mode: ColdMode::Disabled,
            cold_valid_until_ns: i64::MIN,
            penalties: DEFAULT_PENALTIES,
            default_series: SeriesConfig::default_gauge(),
        }
    }
}

impl ThresholdTable {
    /// Effective budget for a series (SPEC 4.2):
    /// configured value, or max(4, 2 * window / expected_interval).
    pub fn budget(&self, c: &SeriesConfig) -> u32 {
        if c.budget > 0 {
            return c.budget;
        }
        let iv = if c.expected_interval_ns > 0 { c.expected_interval_ns } else { 1 };
        let b = (self.window_ns / iv).saturating_mul(2);
        b.clamp(4, u32::MAX as i64) as u32
    }
}
