//! Engine and per-series configuration (SPEC.md sections 4 and 5.3).

use std::fmt;

/// Engine-wide parameters. Fixed for the life of a [`crate::Filter`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineConfig {
    /// Length of the arrival windows used by the spike ladder, in nanoseconds.
    pub window_ns: i64,
    /// Arrivals per window across all series before `TOO_RAPID` is set.
    pub global_budget: u32,
    /// Hard cap on live series. Beyond it, new series pass with `UNCHECKED`.
    pub max_series: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            window_ns: 1_000_000_000,
            global_budget: 1000,
            max_series: 1024,
        }
    }
}

impl EngineConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.window_ns <= 0 {
            return Err(ConfigError("window_ns must be positive"));
        }
        if self.global_budget == 0 {
            return Err(ConfigError("global_budget must be at least 1"));
        }
        if self.max_series == 0 {
            return Err(ConfigError("max_series must be at least 1"));
        }
        Ok(())
    }
}

/// Per-series thresholds. Defaults follow SPEC.md section 4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    pub expected_interval_ns: i64,
    pub stale_factor: u32,
    pub infrequent_factor: u32,
    pub min: f64,
    pub max: f64,
    pub nonneg: bool,
    pub counter: bool,
    pub max_step: f64,
    pub max_lag_ns: i64,
    pub budget: u32,
    pub sample_keep: u32,
}

impl Default for SeriesConfig {
    fn default() -> Self {
        SeriesConfig {
            expected_interval_ns: 1_000_000_000,
            stale_factor: 3,
            infrequent_factor: 2,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            nonneg: false,
            counter: false,
            max_step: f64::INFINITY,
            max_lag_ns: 2_000_000_000,
            budget: 4,
            sample_keep: 10,
        }
    }
}

impl SeriesConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.expected_interval_ns <= 0 {
            return Err(ConfigError("expected_interval_ns must be positive"));
        }
        if self.stale_factor == 0 || self.infrequent_factor == 0 {
            return Err(ConfigError(
                "stale_factor and infrequent_factor must be at least 1",
            ));
        }
        if self.budget == 0 || self.sample_keep == 0 {
            return Err(ConfigError("budget and sample_keep must be at least 1"));
        }
        if self.min.is_nan() || self.max.is_nan() || self.max_step.is_nan() {
            return Err(ConfigError("bounds must not be NaN"));
        }
        if self.min > self.max {
            return Err(ConfigError("min must not exceed max"));
        }
        if self.max_step < 0.0 {
            return Err(ConfigError("max_step must not be negative"));
        }
        if self.max_lag_ns < 0 {
            return Err(ConfigError("max_lag_ns must not be negative"));
        }
        Ok(())
    }

    /// Staleness gap: a series is missing when no sample arrived for this long.
    pub fn max_gap_ns(&self) -> i64 {
        self.expected_interval_ns
            .saturating_mul(self.stale_factor as i64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigError(pub &'static str);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid configuration: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}
