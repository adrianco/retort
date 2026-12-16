//! Threshold tables (SPEC.md section 5). A table is immutable once built and
//! carries a version that every verdict reports.

/// Series kind: a gauge may move in both directions, a counter only up
/// (a decrease is a reset or wrap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Gauge,
    Counter,
}

/// Per-series thresholds. A zero value disables the check it controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesThresholds {
    pub kind: Kind,
    /// Inclusive bounds for finite values. Values outside them raise OVERFLOW.
    pub min: f64,
    pub max: f64,
    /// Largest allowed change between consecutive accepted values (0 disables). Raises CORRUPT.
    pub max_step: f64,
    /// Expected interval between arrivals in ns (0 disables the interval check).
    pub expected_interval_ns: i64,
    /// Gap larger than `factor * expected_interval_ns` raises INFREQUENT.
    pub infrequent_factor: u32,
    /// No arrival within this many ns of the last one raises MISSING (0 disables).
    pub stale_ns: i64,
    /// Arrival lag (arrival - event) above this raises DELAYED (0 disables).
    pub lag_limit_ns: i64,
    /// Arrivals allowed per window before TOO_RAPID and the ladder (0 disables both).
    pub budget: u32,
    /// At rung 3, keep one sample in this many (must be at least 1).
    pub sample_keep: u32,
}

impl Default for SeriesThresholds {
    fn default() -> Self {
        SeriesThresholds {
            kind: Kind::Gauge,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: 0.0,
            expected_interval_ns: 0,
            infrequent_factor: 2,
            stale_ns: 0,
            lag_limit_ns: 0,
            budget: 0,
            sample_keep: 1,
        }
    }
}

impl SeriesThresholds {
    /// Check the invariants the engine relies on.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.min.is_nan() || self.max.is_nan() || self.min > self.max {
            return Err("min and max must be non-NaN with min <= max");
        }
        if self.max_step.is_nan() || self.max_step < 0.0 {
            return Err("max_step must be a non-negative number");
        }
        if self.expected_interval_ns < 0 || self.stale_ns < 0 || self.lag_limit_ns < 0 {
            return Err("intervals and limits must be non-negative");
        }
        if self.infrequent_factor == 0 {
            return Err("infrequent_factor must be at least 1");
        }
        if self.sample_keep == 0 {
            return Err("sample_keep must be at least 1");
        }
        Ok(())
    }
}

/// A versioned table: thresholds for listed series, and a default for the rest.
#[derive(Clone, Debug)]
pub struct ThresholdTable {
    version: u16,
    default: SeriesThresholds,
    entries: Vec<(u64, SeriesThresholds)>,
}

impl ThresholdTable {
    pub fn new(version: u16, default: SeriesThresholds) -> Self {
        ThresholdTable { version, default, entries: Vec::new() }
    }

    /// Add or replace the thresholds of one series. Build-time only.
    pub fn with_series(mut self, series: u64, th: SeriesThresholds) -> Self {
        match self.entries.binary_search_by_key(&series, |e| e.0) {
            Ok(i) => self.entries[i].1 = th,
            Err(i) => self.entries.insert(i, (series, th)),
        }
        self
    }

    pub fn version(&self) -> u16 {
        self.version
    }

    pub fn default_thresholds(&self) -> &SeriesThresholds {
        &self.default
    }

    /// Thresholds for `series`, falling back to the default.
    #[inline]
    pub fn lookup(&self, series: u64) -> &SeriesThresholds {
        match self.entries.binary_search_by_key(&series, |e| e.0) {
            Ok(i) => &self.entries[i].1,
            Err(_) => &self.default,
        }
    }

    /// Validate the default and every listed series.
    pub fn validate(&self) -> Result<(), &'static str> {
        self.default.validate()?;
        for (_, th) in &self.entries {
            th.validate()?;
        }
        Ok(())
    }
}
