//! Threshold tables (ADR 8): immutable, versioned, swapped as a whole.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesKind {
    Gauge = 0,
    Counter = 1,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    pub kind: SeriesKind,
    /// Valid range; finite values outside are OVERFLOWED.
    pub min: f64,
    pub max: f64,
    /// Largest plausible |value - previous accepted value|; larger is CORRUPTED.
    pub max_step: f64,
    /// Expected event interval.
    pub interval_ns: i64,
    /// No arrival for this long: MISSING.
    pub stale_ns: i64,
    /// Event gap above this (but below stale_ns): INFREQUENT.
    pub infrequent_ns: i64,
    /// Event-to-arrival lag above this: DELAYED.
    pub max_lag_ns: i64,
    /// Arrivals per window before TOO_RAPID and the ladder engage.
    pub budget: u32,
    /// Consecutive step rejections after which the new level becomes the baseline.
    pub resync_after: u32,
    /// Cold-path flags OR-ed into every verdict while valid (hazards 2, 4, 9, 10).
    pub cold_flags: u16,
}

impl SeriesConfig {
    /// Defaults derived from an interval: stale 10x, infrequent 3x, lag 5x, budget 8 per second window.
    pub fn with_interval(interval_ns: i64) -> Self {
        SeriesConfig {
            kind: SeriesKind::Gauge,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            interval_ns,
            stale_ns: interval_ns.saturating_mul(10),
            infrequent_ns: interval_ns.saturating_mul(3),
            max_lag_ns: interval_ns.saturating_mul(5),
            budget: 8,
            resync_after: 3,
            cold_flags: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ThresholdTable {
    pub version: u16,
    /// Ladder window length.
    pub window_ns: i64,
    /// Arrivals per window across all series before TOO_RAPID is set everywhere.
    pub global_budget: u32,
    /// Rung 3 keeps one record in `sample_keep`.
    pub sample_keep: u32,
    /// Cold flags are honoured (and UNCHECKED set once expired) only when true.
    pub cold_enabled: bool,
    /// Stream time until which `cold_flags` are valid.
    pub cold_valid_until_ns: i64,
    pub default: SeriesConfig,
    /// Sorted by series id.
    overrides: Vec<(u64, SeriesConfig)>,
}

impl ThresholdTable {
    pub fn new(version: u16) -> Self {
        ThresholdTable {
            version,
            window_ns: 1_000_000_000,
            global_budget: u32::MAX,
            sample_keep: 4,
            cold_enabled: false,
            cold_valid_until_ns: 0,
            default: SeriesConfig::with_interval(1_000_000_000),
            overrides: Vec::new(),
        }
    }

    pub fn set(&mut self, id: u64, cfg: SeriesConfig) {
        match self.overrides.binary_search_by_key(&id, |e| e.0) {
            Ok(i) => self.overrides[i].1 = cfg,
            Err(i) => self.overrides.insert(i, (id, cfg)),
        }
    }

    pub fn get(&self, id: u64) -> &SeriesConfig {
        match self.overrides.binary_search_by_key(&id, |e| e.0) {
            Ok(i) => &self.overrides[i].1,
            Err(_) => &self.default,
        }
    }

    pub fn overrides(&self) -> &[(u64, SeriesConfig)] {
        &self.overrides
    }
}
