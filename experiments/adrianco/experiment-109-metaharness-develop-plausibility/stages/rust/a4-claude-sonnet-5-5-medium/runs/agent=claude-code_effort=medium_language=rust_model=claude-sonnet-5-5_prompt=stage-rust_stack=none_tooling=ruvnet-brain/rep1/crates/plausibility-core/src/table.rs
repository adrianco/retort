//! Threshold table (SPEC.md section 4): global parameters plus the defaults new
//! series are created with, and per-series configuration.

use crate::verdict::flags;

pub const MS: i64 = 1_000_000;
pub const SEC: i64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gauge,
    Counter,
}

/// Per-series thresholds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesCfg {
    pub kind: Kind,
    pub expected_interval_ns: i64,
    /// Silence longer than this (from last arrival) is MISSING.
    pub stale_ns: i64,
    /// Arrival gap longer than this is INFREQUENT.
    pub max_interval_ns: i64,
    /// Event-to-arrival lag above this is DELAYED.
    pub lag_limit_ns: i64,
    /// Samples per window before TOO_RAPID and the ladder engage.
    pub budget: u32,
    pub min: f64,
    pub max: f64,
    /// Largest plausible |value - previous value| (single IEEE subtraction).
    pub max_step: f64,
    /// Values above this are OVERFLOWED.
    pub overflow_at: f64,
    /// Hazard bits the cold path asserts for this series (masked to COLD_MASK).
    pub cold_flags: u16,
}

impl Default for SeriesCfg {
    fn default() -> Self {
        SeriesCfg {
            kind: Kind::Gauge,
            expected_interval_ns: SEC,
            stale_ns: 5 * SEC,
            max_interval_ns: 3 * SEC,
            lag_limit_ns: 2 * SEC,
            budget: 8,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            overflow_at: 9_007_199_254_740_992.0, // 2^53
            cold_flags: 0,
        }
    }
}

/// Optional fields of a `table` default block or a `series` record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeriesPatch {
    pub kind: Option<Kind>,
    pub expected_interval_ns: Option<i64>,
    pub stale_ns: Option<i64>,
    pub max_interval_ns: Option<i64>,
    pub lag_limit_ns: Option<i64>,
    pub budget: Option<u32>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub max_step: Option<f64>,
    pub overflow_at: Option<f64>,
    pub cold_flags: Option<u16>,
}

impl SeriesCfg {
    /// `expected_interval_ns` derives stale (5x) and max interval (3x) first;
    /// explicit fields in the same patch then override.
    pub fn apply(&mut self, p: &SeriesPatch) {
        if let Some(k) = p.kind {
            self.kind = k;
        }
        if let Some(e) = p.expected_interval_ns {
            self.expected_interval_ns = e;
            self.stale_ns = e.saturating_mul(5);
            self.max_interval_ns = e.saturating_mul(3);
        }
        if let Some(v) = p.stale_ns {
            self.stale_ns = v;
        }
        if let Some(v) = p.max_interval_ns {
            self.max_interval_ns = v;
        }
        if let Some(v) = p.lag_limit_ns {
            self.lag_limit_ns = v;
        }
        if let Some(v) = p.budget {
            self.budget = v;
        }
        if let Some(v) = p.min {
            self.min = v;
        }
        if let Some(v) = p.max {
            self.max = v;
        }
        if let Some(v) = p.max_step {
            self.max_step = v;
        }
        if let Some(v) = p.overflow_at {
            self.overflow_at = v;
        }
        if let Some(v) = p.cold_flags {
            self.cold_flags = v & flags::COLD_MASK;
        }
    }
}

/// Global table fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Table {
    pub version: u16,
    pub window_ns: i64,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub cold_enabled: bool,
    pub cold_valid_until_ns: i64,
    pub defaults: SeriesCfg,
}

impl Default for Table {
    fn default() -> Self {
        Table {
            version: 0,
            window_ns: SEC,
            global_budget: 1_000_000,
            sample_keep: 10,
            cold_enabled: false,
            cold_valid_until_ns: 0,
            defaults: SeriesCfg::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TablePatch {
    pub version: Option<u16>,
    pub window_ns: Option<i64>,
    pub global_budget: Option<u32>,
    pub sample_keep: Option<u32>,
    pub cold_enabled: Option<bool>,
    pub cold_valid_until_ns: Option<i64>,
    pub defaults: SeriesPatch,
}

impl Table {
    pub fn apply(&mut self, p: &TablePatch) {
        if let Some(v) = p.version {
            self.version = v;
        }
        if let Some(v) = p.window_ns {
            // A non-positive window is meaningless; keep the old value.
            if v > 0 {
                self.window_ns = v;
            }
        }
        if let Some(v) = p.global_budget {
            self.global_budget = v;
        }
        if let Some(v) = p.sample_keep {
            self.sample_keep = v;
        }
        if let Some(v) = p.cold_enabled {
            self.cold_enabled = v;
        }
        if let Some(v) = p.cold_valid_until_ns {
            self.cold_valid_until_ns = v;
        }
        self.defaults.apply(&p.defaults);
    }
}
