//! Threshold table and per-series configuration (SPEC.md §4, §7; ADR 8).
//!
//! An immutable, versioned table published by the cold path (or constructed
//! with defaults at startup). The hot path reads it; verdicts stamp its
//! version so any verdict is reproducible from input + table version.

use std::collections::BTreeMap;

// ---- defaults (SPEC.md §12.6) -------------------------------------------
pub const DEFAULT_WINDOW_NS: u64 = 1_000_000_000;
pub const DEFAULT_BUDGET: u32 = 100;
pub const DEFAULT_GLOBAL_BUDGET: u32 = 10_000;
pub const DEFAULT_SAMPLE_KEEP: u32 = 16;
pub const DEFAULT_MISSING_FACTOR: u32 = 3;
pub const DEFAULT_INFREQUENT_FACTOR: u32 = 3;
pub const DEFAULT_EXPECTED_INTERVAL_NS: u64 = 60_000_000_000;
pub const DEFAULT_MAX_SERIES: usize = 65_536;
/// Sentinel for "no deadline" / "never valid" times.
pub const NO_TIME: i64 = i64::MIN;

/// Per-series overrides published by the cold path (SPEC.md §7.1).
#[derive(Debug, Clone, Default)]
pub struct SeriesEntry {
    pub expected_interval_ns: Option<u64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub monotonic: Option<bool>,
    pub sign: Option<i8>,
    pub max_step: Option<f64>,
    pub lag_budget_ns: Option<u64>,
    /// Hazards the cold path asserts for this series (bits from SPEC §1.1).
    pub cold_flags: u16,
    /// Cold flags are valid while `arrival_time_ns < cold_valid_until_ns`.
    /// `NO_TIME` (i64::MIN) means never valid.
    pub cold_valid_until_ns: i64,
}

/// The immutable, versioned threshold table (SPEC.md §7.1).
#[derive(Debug, Clone)]
pub struct ThresholdTable {
    pub version: u16,
    pub window_ns: u64,
    pub budget: u32,
    pub global_budget: u32,
    pub sample_keep: u32,
    pub missing_factor: u32,
    pub infrequent_factor: u32,
    /// Whether the cold path is reachable and its results fresh.
    pub cold_valid: bool,
    pub default_expected_interval_ns: u64,
    /// Per-series entries; a BTreeMap keeps lookup deterministic and
    /// allocation-free (std, not an external dep).
    pub series: BTreeMap<u64, SeriesEntry>,
}

impl Default for ThresholdTable {
    fn default() -> Self {
        ThresholdTable {
            version: 1,
            window_ns: DEFAULT_WINDOW_NS,
            budget: DEFAULT_BUDGET,
            global_budget: DEFAULT_GLOBAL_BUDGET,
            sample_keep: DEFAULT_SAMPLE_KEEP,
            missing_factor: DEFAULT_MISSING_FACTOR,
            infrequent_factor: DEFAULT_INFREQUENT_FACTOR,
            cold_valid: false,
            default_expected_interval_ns: DEFAULT_EXPECTED_INTERVAL_NS,
            series: BTreeMap::new(),
        }
    }
}

impl ThresholdTable {
    pub fn new(version: u16) -> Self {
        let mut t = ThresholdTable::default();
        t.version = version;
        t
    }

    pub fn has_series(&self, series_id: u64) -> bool {
        self.series.contains_key(&series_id)
    }

    pub fn entry(&self, series_id: u64) -> Option<&SeriesEntry> {
        self.series.get(&series_id)
    }

    /// Effective per-series configuration: table entry where present, else the
    /// table-wide defaults (SPEC.md §4).
    pub fn effective(&self, series_id: u64) -> EffectiveConfig {
        let e = self.series.get(&series_id);
        let expected = e
            .and_then(|e| e.expected_interval_ns)
            .unwrap_or(self.default_expected_interval_ns);
        let lag_budget = e
            .and_then(|e| e.lag_budget_ns)
            .unwrap_or_else(|| expected.saturating_mul(3));
        EffectiveConfig {
            expected_interval_ns: expected,
            min: e.and_then(|e| e.min).unwrap_or(f64::NEG_INFINITY),
            max: e.and_then(|e| e.max).unwrap_or(f64::INFINITY),
            monotonic: e.and_then(|e| e.monotonic).unwrap_or(false),
            sign: e.and_then(|e| e.sign).unwrap_or(0),
            max_step: e.and_then(|e| e.max_step),
            lag_budget_ns: lag_budget,
            cold_flags: e.map(|e| e.cold_flags).unwrap_or(0),
            cold_valid_until_ns: e.map(|e| e.cold_valid_until_ns).unwrap_or(NO_TIME),
            has_entry: e.is_some(),
        }
    }
}

/// Resolved configuration for one series (SPEC.md §4).
#[derive(Debug, Clone, Copy)]
pub struct EffectiveConfig {
    pub expected_interval_ns: u64,
    pub min: f64,
    pub max: f64,
    pub monotonic: bool,
    pub sign: i8,
    pub max_step: Option<f64>,
    pub lag_budget_ns: u64,
    pub cold_flags: u16,
    pub cold_valid_until_ns: i64,
    pub has_entry: bool,
}

/// Construction configuration for a [`Filter`](crate::Filter).
#[derive(Debug, Clone)]
pub struct Config {
    pub max_series: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_series: DEFAULT_MAX_SERIES,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_effective() {
        let t = ThresholdTable::default();
        let eff = t.effective(123);
        assert_eq!(eff.expected_interval_ns, DEFAULT_EXPECTED_INTERVAL_NS);
        assert_eq!(eff.min, f64::NEG_INFINITY);
        assert_eq!(eff.max, f64::INFINITY);
        assert!(!eff.monotonic);
        assert_eq!(eff.sign, 0);
        assert!(eff.max_step.is_none());
        assert_eq!(eff.lag_budget_ns, DEFAULT_EXPECTED_INTERVAL_NS * 3);
        assert!(!eff.has_entry);
    }

    #[test]
    fn entry_overrides() {
        let mut t = ThresholdTable::default();
        t.series.insert(
            7,
            SeriesEntry {
                expected_interval_ns: Some(1_000_000),
                min: Some(0.0),
                max: Some(100.0),
                monotonic: Some(true),
                sign: Some(1),
                max_step: Some(10.0),
                lag_budget_ns: Some(5_000_000),
                cold_flags: 0,
                cold_valid_until_ns: NO_TIME,
            },
        );
        let eff = t.effective(7);
        assert_eq!(eff.expected_interval_ns, 1_000_000);
        assert_eq!(eff.min, 0.0);
        assert_eq!(eff.max, 100.0);
        assert!(eff.monotonic);
        assert_eq!(eff.sign, 1);
        assert_eq!(eff.max_step, Some(10.0));
        assert_eq!(eff.lag_budget_ns, 5_000_000);
        assert!(eff.has_entry);
    }

    #[test]
    fn lag_budget_defaults_to_3x_expected() {
        let mut t = ThresholdTable::default();
        t.series.insert(
            1,
            SeriesEntry {
                expected_interval_ns: Some(1000),
                ..Default::default()
            },
        );
        assert_eq!(t.effective(1).lag_budget_ns, 3000);
    }
}
