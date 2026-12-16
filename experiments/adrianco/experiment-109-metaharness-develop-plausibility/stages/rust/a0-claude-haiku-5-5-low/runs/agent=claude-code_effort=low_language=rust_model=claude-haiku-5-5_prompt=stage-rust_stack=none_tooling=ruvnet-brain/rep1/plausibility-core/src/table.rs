//! Threshold tables (SPEC section 5). A table is immutable once installed; the
//! engine swaps whole tables at a position in the input stream, so the table
//! version recorded in each verdict is enough to replay it.

use crate::verdict::{Penalties, DEFAULT_PENALTIES};

/// Per-series thresholds (SPEC section 5.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    /// Expected interval between samples, ns. Must be > 0.
    pub expected_interval_ns: i64,
    /// Values below `min` are CORRUPTED. May be -inf.
    pub min: f64,
    /// Values above `max` are OVERFLOW. May be +inf.
    pub max: f64,
    /// A change between consecutive finite values larger than this is CORRUPTED. Not NaN, >= 0.
    pub max_step: f64,
    /// A decrease between consecutive finite values is OVERFLOW (counter reset or wrap).
    pub monotonic: bool,
    /// Event-to-arrival lag above this is DELAYED, ns. Must be >= 0.
    pub max_lag_ns: i64,
}

impl Thresholds {
    /// Conservative defaults: no range limits, one-second expected interval, 2 s lag budget.
    pub fn permissive(expected_interval_ns: i64) -> Self {
        Thresholds {
            expected_interval_ns,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            max_step: f64::INFINITY,
            monotonic: false,
            max_lag_ns: 2_000_000_000,
        }
    }
}

/// A complete, versioned threshold table (SPEC section 5.1).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Carried in every verdict as `threshold_version`.
    pub version: u16,
    /// Length of a rate window, ns (`window_ns`, default 1 s).
    pub window_ns: i64,
    /// Arrivals per series per window that the pass rung tolerates.
    pub budget: u64,
    /// Arrivals across all series per window before TOO_RAPID is set globally.
    pub global_budget: u64,
    /// Rung 1 covers counts up to `budget * dedup_factor`; see `rung_for`.
    pub dedup_factor: u64,
    /// Rung 3 is entered above `budget * summarise_factor`.
    pub summarise_factor: u64,
    /// Rung 3 keeps one sample in `sample_keep`.
    pub sample_keep: u64,
    /// A series is MISSING once `now - last_arrival > missing_factor * expected_interval`.
    pub missing_factor: i64,
    /// A gap in event time above `infrequent_factor * expected_interval` is TOO_INFREQUENT.
    pub infrequent_factor: i64,
    /// Confidence penalties per flag bit 0..=11.
    pub penalties: Penalties,
    /// Stream time until which cold-path results are valid. `None` means no
    /// cold path has reported, so every record carries UNCHECKED (ADR 7).
    pub cold_valid_until_ns: Option<i64>,
    defaults: Thresholds,
    series: Vec<(u64, Thresholds)>,
}

/// Errors from installing a table.
#[derive(Clone, Debug, PartialEq)]
pub enum TableError {
    ZeroWindow,
    ZeroBudget,
    ZeroGlobalBudget,
    BadFactor(&'static str),
    ZeroSampleKeep,
    BadMissingFactor,
    BadInfrequentFactor,
    NonPositiveInterval { series: Option<u64> },
    NegativeLag { series: Option<u64> },
    NanBound { series: Option<u64> },
    MinAboveMax { series: Option<u64> },
    BadMaxStep { series: Option<u64> },
}

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use TableError::*;
        match self {
            ZeroWindow => write!(f, "window_ns must be > 0"),
            ZeroBudget => write!(f, "budget must be >= 1"),
            ZeroGlobalBudget => write!(f, "global_budget must be >= 1"),
            BadFactor(n) => write!(f, "{n} is out of range"),
            ZeroSampleKeep => write!(f, "sample_keep must be >= 1"),
            BadMissingFactor => write!(f, "missing_factor must be >= 1"),
            BadInfrequentFactor => write!(f, "infrequent_factor must be >= 1"),
            NonPositiveInterval { series } => {
                write!(f, "expected_interval_ns must be > 0 ({})", where_(*series))
            }
            NegativeLag { series } => write!(f, "max_lag_ns must be >= 0 ({})", where_(*series)),
            NanBound { series } => {
                write!(f, "min/max/max_step must not be NaN ({})", where_(*series))
            }
            MinAboveMax { series } => write!(f, "min above max ({})", where_(*series)),
            BadMaxStep { series } => write!(f, "max_step must be >= 0 ({})", where_(*series)),
        }
    }
}

fn where_(series: Option<u64>) -> String {
    match series {
        None => "defaults".to_string(),
        Some(id) => format!("series {id}"),
    }
}

impl std::error::Error for TableError {}

impl Table {
    /// A table with the SPEC default knobs and the given per-series defaults.
    pub fn new(version: u16, defaults: Thresholds) -> Self {
        Table {
            version,
            window_ns: 1_000_000_000,
            budget: 10,
            global_budget: 1_000,
            dedup_factor: 4,
            summarise_factor: 16,
            sample_keep: 8,
            missing_factor: 3,
            infrequent_factor: 2,
            penalties: DEFAULT_PENALTIES,
            cold_valid_until_ns: None,
            defaults,
            series: Vec::new(),
        }
    }

    /// Set (or replace) the thresholds of one series.
    pub fn set_series(&mut self, id: u64, th: Thresholds) {
        match self.series.binary_search_by_key(&id, |(k, _)| *k) {
            Ok(i) => self.series[i].1 = th,
            Err(i) => self.series.insert(i, (id, th)),
        }
    }

    /// Thresholds in force for a series: its own entry, or the defaults.
    pub fn thresholds(&self, id: u64) -> &Thresholds {
        match self.series.binary_search_by_key(&id, |(k, _)| *k) {
            Ok(i) => &self.series[i].1,
            Err(_) => &self.defaults,
        }
    }

    /// The defaults entry.
    pub fn defaults(&self) -> &Thresholds {
        &self.defaults
    }

    /// The per-series overrides, sorted by series id.
    pub fn series_overrides(&self) -> &[(u64, Thresholds)] {
        &self.series
    }

    /// The rung a series should be on when it has seen `count` arrivals in the
    /// current window: 0 up to `budget`, 1 up to `budget * dedup_factor`,
    /// 2 up to `budget * summarise_factor`, 3 beyond (SPEC section 6.2).
    pub fn rung_for(&self, count: u64) -> u8 {
        let b = self.budget;
        if count <= b {
            0
        } else if count <= b.saturating_mul(self.dedup_factor) {
            1
        } else if count <= b.saturating_mul(self.summarise_factor) {
            2
        } else {
            3
        }
    }

    /// Check every field against the rules in SPEC section 5.3.
    pub fn validate(&self) -> Result<(), TableError> {
        if self.window_ns <= 0 {
            return Err(TableError::ZeroWindow);
        }
        if self.budget == 0 {
            return Err(TableError::ZeroBudget);
        }
        if self.global_budget == 0 {
            return Err(TableError::ZeroGlobalBudget);
        }
        if self.dedup_factor == 0 {
            return Err(TableError::BadFactor("dedup_factor"));
        }
        if self.summarise_factor < self.dedup_factor {
            return Err(TableError::BadFactor("summarise_factor"));
        }
        if self.sample_keep == 0 {
            return Err(TableError::ZeroSampleKeep);
        }
        if self.missing_factor < 1 {
            return Err(TableError::BadMissingFactor);
        }
        if self.infrequent_factor < 1 {
            return Err(TableError::BadInfrequentFactor);
        }
        self.defaults.validate(None)?;
        for (id, th) in &self.series {
            th.validate(Some(*id))?;
        }
        Ok(())
    }
}

impl Thresholds {
    fn validate(&self, series: Option<u64>) -> Result<(), TableError> {
        if self.expected_interval_ns <= 0 {
            return Err(TableError::NonPositiveInterval { series });
        }
        if self.max_lag_ns < 0 {
            return Err(TableError::NegativeLag { series });
        }
        if self.min.is_nan() || self.max.is_nan() || self.max_step.is_nan() {
            return Err(TableError::NanBound { series });
        }
        if self.min > self.max {
            return Err(TableError::MinAboveMax { series });
        }
        if self.max_step < 0.0 {
            return Err(TableError::BadMaxStep { series });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        Table::new(1, Thresholds::permissive(1_000_000_000))
    }

    #[test]
    fn rung_boundaries_follow_budget_and_factors() {
        let mut t = table();
        t.budget = 5;
        assert_eq!(t.rung_for(0), 0);
        assert_eq!(t.rung_for(5), 0);
        assert_eq!(t.rung_for(6), 1);
        assert_eq!(t.rung_for(20), 1); // 4 x budget
        assert_eq!(t.rung_for(21), 2);
        assert_eq!(t.rung_for(80), 2); // 16 x budget
        assert_eq!(t.rung_for(81), 3);
        assert_eq!(t.rung_for(u64::MAX), 3);
    }

    #[test]
    fn rung_thresholds_do_not_overflow() {
        let mut t = table();
        t.budget = u64::MAX / 2;
        // budget * 4 saturates to u64::MAX, so every count is within the dedup rung.
        assert_eq!(t.rung_for(u64::MAX), 1);
        assert_eq!(t.rung_for(u64::MAX / 2), 0);
    }

    #[test]
    fn series_overrides_are_found_and_others_use_defaults() {
        let mut t = table();
        let mut th = Thresholds::permissive(5);
        th.max = 9.0;
        t.set_series(42, th);
        t.set_series(7, Thresholds::permissive(3));
        assert_eq!(t.thresholds(42).expected_interval_ns, 5);
        assert_eq!(t.thresholds(7).expected_interval_ns, 3);
        assert_eq!(t.thresholds(8), t.defaults());
        assert_eq!(
            t.series_overrides()
                .iter()
                .map(|(k, _)| *k)
                .collect::<Vec<_>>(),
            vec![7, 42]
        );
        t.set_series(42, Thresholds::permissive(6));
        assert_eq!(t.thresholds(42).expected_interval_ns, 6);
    }

    #[test]
    fn validation_rejects_each_bad_field() {
        assert!(table().validate().is_ok());
        let mut t = table();
        t.window_ns = 0;
        assert_eq!(t.validate(), Err(TableError::ZeroWindow));
        let mut t = table();
        t.budget = 0;
        assert_eq!(t.validate(), Err(TableError::ZeroBudget));
        let mut t = table();
        t.global_budget = 0;
        assert_eq!(t.validate(), Err(TableError::ZeroGlobalBudget));
        let mut t = table();
        t.summarise_factor = 2;
        assert_eq!(t.validate(), Err(TableError::BadFactor("summarise_factor")));
        let mut t = table();
        t.sample_keep = 0;
        assert_eq!(t.validate(), Err(TableError::ZeroSampleKeep));
        let mut t = table();
        t.missing_factor = 0;
        assert_eq!(t.validate(), Err(TableError::BadMissingFactor));
        let mut t = table();
        t.infrequent_factor = 0;
        assert_eq!(t.validate(), Err(TableError::BadInfrequentFactor));
        let mut t = table();
        t.set_series(3, Thresholds::permissive(0));
        assert_eq!(
            t.validate(),
            Err(TableError::NonPositiveInterval { series: Some(3) })
        );
        let mut th = Thresholds::permissive(1);
        th.max_lag_ns = -1;
        let mut t = table();
        t.set_series(4, th);
        assert_eq!(
            t.validate(),
            Err(TableError::NegativeLag { series: Some(4) })
        );
        let mut th = Thresholds::permissive(1);
        th.max_step = f64::NAN;
        let mut t = table();
        t.set_series(5, th);
        assert_eq!(t.validate(), Err(TableError::NanBound { series: Some(5) }));
        let mut th = Thresholds::permissive(1);
        th.min = 2.0;
        th.max = 1.0;
        let mut t = table();
        t.set_series(6, th);
        assert_eq!(
            t.validate(),
            Err(TableError::MinAboveMax { series: Some(6) })
        );
        let mut th = Thresholds::permissive(1);
        th.max_step = -1.0;
        let mut t = table();
        t.set_series(9, th);
        assert_eq!(
            t.validate(),
            Err(TableError::BadMaxStep { series: Some(9) })
        );
    }
}
