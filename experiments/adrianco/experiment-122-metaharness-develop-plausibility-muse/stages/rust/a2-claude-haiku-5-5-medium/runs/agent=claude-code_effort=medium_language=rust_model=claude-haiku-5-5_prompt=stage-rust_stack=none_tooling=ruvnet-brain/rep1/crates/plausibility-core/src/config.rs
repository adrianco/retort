//! Threshold tables (ADR 8, ADR 20): immutable, versioned, validated once when built.
//!
//! The cold path publishes a table; the hot path reads it. Building a table does all the
//! work (validation, the representative map for clusters), so installing one is O(1).

use std::collections::BTreeMap;

use crate::flags;
use crate::hash::FastMap;

/// Table-wide parameters (SPEC.md section 4.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Window length for arrival counting, ns. Default 1 s.
    pub window_ns: i64,
    /// Arrivals per window across all series before `TOO_RAPID` is set everywhere.
    pub global_budget: u32,
    /// Keep one in this many samples at the sampling rung.
    pub sample_keep: u32,
    /// Staleness deadline is `last arrival + missing_factor * expected interval`.
    pub missing_factor: u32,
    /// An interval above `infrequent_factor * expected interval` is `INFREQUENT`.
    pub infrequent_factor: u32,
    /// A lag above `delayed_factor * lag baseline` (and above the margin) is `DELAYED`.
    pub delayed_factor: u32,
    /// Absolute lag margin for `DELAYED`, ns.
    pub lag_margin_ns: i64,
    /// Samples a series must accept before interval and lag checks run.
    pub warmup: u32,
    /// Consecutive `INFREQUENT` intervals after which the interval baseline relearns.
    pub infreq_relearn: u32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            window_ns: 1_000_000_000,
            global_budget: 1000,
            sample_keep: 8,
            missing_factor: 6,
            infrequent_factor: 3,
            delayed_factor: 2,
            lag_margin_ns: 200_000_000,
            warmup: 4,
            infreq_relearn: 4,
        }
    }
}

/// Per-series configuration (SPEC.md section 4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesConfig {
    /// Declared interval between samples, ns. Seeds the interval baseline.
    pub expected_interval_ns: i64,
    /// Physical bounds: a finite value outside `[lo, hi]` is `CORRUPT`.
    pub lo: f64,
    pub hi: f64,
    /// Type range: a finite value outside `[type_min, type_max]` is `OVERFLOW`.
    pub type_min: f64,
    pub type_max: f64,
    /// A counter: a value below the previous one is `OVERFLOW` (reset or wrap).
    pub monotonic: bool,
    /// A step `|value - previous|` above this is `CORRUPT`.
    pub max_step: f64,
    /// Arrivals per window before the series is `TOO_RAPID`.
    pub budget: u32,
}

impl Default for SeriesConfig {
    fn default() -> Self {
        SeriesConfig {
            expected_interval_ns: 1_000_000_000,
            lo: f64::NEG_INFINITY,
            hi: f64::INFINITY,
            type_min: f64::NEG_INFINITY,
            type_max: f64::INFINITY,
            monotonic: false,
            max_step: f64::INFINITY,
            budget: 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableError(pub String);

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TableError {}

fn err<T>(msg: impl Into<String>) -> Result<T, TableError> {
    Err(TableError(msg.into()))
}

fn check_config(c: &SeriesConfig, what: &str) -> Result<(), TableError> {
    if c.expected_interval_ns <= 0 {
        return err(format!("{what}: expected_interval_ns must be > 0"));
    }
    if c.lo.is_nan() || c.hi.is_nan() || c.lo > c.hi {
        return err(format!("{what}: need lo <= hi, neither NaN"));
    }
    if c.type_min.is_nan() || c.type_max.is_nan() || c.type_min > c.type_max {
        return err(format!("{what}: need type_min <= type_max, neither NaN"));
    }
    if c.max_step.is_nan() || c.max_step < 0.0 {
        return err(format!("{what}: max_step must be >= 0 or +Inf"));
    }
    if c.budget == 0 {
        return err(format!("{what}: budget must be >= 1"));
    }
    Ok(())
}

fn check_params(p: &Params) -> Result<(), TableError> {
    if p.window_ns <= 0 {
        return err("window_ns must be > 0");
    }
    if p.global_budget == 0 || p.sample_keep == 0 || p.infreq_relearn == 0 {
        return err("global_budget, sample_keep and infreq_relearn must be >= 1");
    }
    if p.missing_factor == 0 || p.infrequent_factor == 0 || p.delayed_factor == 0 {
        return err("missing_factor, infrequent_factor and delayed_factor must be >= 1");
    }
    if p.lag_margin_ns < 0 {
        return err("lag_margin_ns must be >= 0");
    }
    Ok(())
}

/// Mutable description of a table, filled in by a cold path or a codec.
#[derive(Clone, Debug, PartialEq)]
pub struct TableBuilder {
    pub version: u16,
    pub params: Params,
    pub default: SeriesConfig,
    /// Class id to configuration.
    pub classes: BTreeMap<u16, SeriesConfig>,
    /// Series id to class id.
    pub members: BTreeMap<u64, u16>,
    /// Per-series configuration; wins over the class.
    pub series: BTreeMap<u64, SeriesConfig>,
    /// Series id to cluster id (ADR 20).
    pub clusters: BTreeMap<u64, u32>,
    /// Cold-path validity in stream time. `None` means the cold path has published nothing,
    /// so every sample is `UNCHECKED`.
    pub cold_valid_until_ns: Option<i64>,
    /// Cold-path hazard bits per series, OR-ed into records while the cold result is valid.
    pub cold_flags: BTreeMap<u64, u16>,
}

impl TableBuilder {
    pub fn new(version: u16) -> TableBuilder {
        TableBuilder {
            version,
            params: Params::default(),
            default: SeriesConfig::default(),
            classes: BTreeMap::new(),
            members: BTreeMap::new(),
            series: BTreeMap::new(),
            clusters: BTreeMap::new(),
            cold_valid_until_ns: None,
            cold_flags: BTreeMap::new(),
        }
    }

    pub fn build(&self) -> Result<Table, TableError> {
        check_params(&self.params)?;
        check_config(&self.default, "default")?;
        for (id, c) in &self.classes {
            check_config(c, &format!("class {id}"))?;
        }
        for (s, class) in &self.members {
            if !self.classes.contains_key(class) {
                return err(format!("series {s}: unknown class {class}"));
            }
        }
        for (s, c) in &self.series {
            check_config(c, &format!("series {s}"))?;
        }
        for (s, bits) in &self.cold_flags {
            if bits & !flags::HAZARD_MASK != 0 {
                return err(format!("series {s}: cold flags outside hazard bits 0..9"));
            }
        }

        // Representative of each cluster: the smallest series id mapped to it (ADR 20).
        // BTreeMap iterates in ascending key order, so the first member seen is the smallest.
        let mut smallest: BTreeMap<u32, u64> = BTreeMap::new();
        for (&s, &c) in &self.clusters {
            smallest.entry(c).or_insert(s);
        }
        let mut reps: FastMap<u64, u64> = FastMap::default();
        for (&s, &c) in &self.clusters {
            reps.insert(s, smallest[&c]);
        }

        Ok(Table {
            version: self.version,
            params: self.params,
            default: self.default,
            classes: self.classes.iter().map(|(k, v)| (*k, *v)).collect(),
            members: self.members.iter().map(|(k, v)| (*k, *v)).collect(),
            series: self.series.iter().map(|(k, v)| (*k, *v)).collect(),
            reps,
            cold_valid_until_ns: self.cold_valid_until_ns,
            cold_flags: self.cold_flags.iter().map(|(k, v)| (*k, *v)).collect(),
        })
    }
}

/// A validated, immutable threshold table.
#[derive(Clone, Debug)]
pub struct Table {
    version: u16,
    params: Params,
    default: SeriesConfig,
    classes: FastMap<u16, SeriesConfig>,
    members: FastMap<u64, u16>,
    series: FastMap<u64, SeriesConfig>,
    reps: FastMap<u64, u64>,
    cold_valid_until_ns: Option<i64>,
    cold_flags: FastMap<u64, u16>,
}

impl Table {
    /// A table with default parameters and no per-series entries.
    pub fn default_table(version: u16) -> Table {
        TableBuilder::new(version).build().expect("default table is valid")
    }

    pub fn version(&self) -> u16 {
        self.version
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Configuration for an effective series: per-series entry, else class, else default.
    #[inline]
    pub fn config_for(&self, series: u64) -> SeriesConfig {
        if let Some(c) = self.series.get(&series) {
            return *c;
        }
        if let Some(class) = self.members.get(&series) {
            if let Some(c) = self.classes.get(class) {
                return *c;
            }
        }
        self.default
    }

    /// Effective series id of a received id (ADR 20). One probe, free without clusters.
    #[inline]
    pub fn rep_of(&self, series: u64) -> u64 {
        if self.reps.is_empty() {
            return series;
        }
        self.reps.get(&series).copied().unwrap_or(series)
    }

    /// Whether a series id is a cluster member whose representative differs from itself.
    pub fn has_clusters(&self) -> bool {
        !self.reps.is_empty()
    }

    /// Whether the cold path's result is valid at `arrival_ns`.
    #[inline]
    pub fn cold_valid_at(&self, arrival_ns: i64) -> bool {
        match self.cold_valid_until_ns {
            Some(t) => arrival_ns <= t,
            None => false,
        }
    }

    /// Cold-path hazard bits for an effective series (zero if none).
    #[inline]
    pub fn cold_flags_for(&self, series: u64) -> u16 {
        self.cold_flags.get(&series).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_table_builds() {
        let t = Table::default_table(3);
        assert_eq!(t.version(), 3);
        assert_eq!(t.rep_of(42), 42);
        assert!(!t.has_clusters());
        assert!(!t.cold_valid_at(0));
    }

    #[test]
    fn config_resolution_is_entry_then_class_then_default() {
        let mut b = TableBuilder::new(1);
        b.default.budget = 5;
        b.classes.insert(
            7,
            SeriesConfig {
                budget: 6,
                ..SeriesConfig::default()
            },
        );
        b.members.insert(10, 7);
        b.series.insert(
            10,
            SeriesConfig {
                budget: 8,
                ..SeriesConfig::default()
            },
        );
        b.members.insert(11, 7);
        let t = b.build().unwrap();
        assert_eq!(t.config_for(10).budget, 8);
        assert_eq!(t.config_for(11).budget, 6);
        assert_eq!(t.config_for(12).budget, 5);
    }

    #[test]
    fn validation_rejects_bad_input() {
        let mut b = TableBuilder::new(1);
        b.params.window_ns = 0;
        assert!(b.build().is_err());

        let mut b = TableBuilder::new(1);
        b.default.lo = 2.0;
        b.default.hi = 1.0;
        assert!(b.build().is_err());

        let mut b = TableBuilder::new(1);
        b.default.budget = 0;
        assert!(b.build().is_err());

        let mut b = TableBuilder::new(1);
        b.members.insert(1, 99);
        assert!(b.build().is_err());

        let mut b = TableBuilder::new(1);
        b.cold_flags.insert(1, flags::UNCHECKED);
        assert!(b.build().is_err());

        let mut b = TableBuilder::new(1);
        b.default.max_step = f64::NAN;
        assert!(b.build().is_err());
    }

    #[test]
    fn representative_is_the_smallest_member_and_is_its_own_rep() {
        let mut b = TableBuilder::new(1);
        b.clusters.insert(30, 1);
        b.clusters.insert(20, 1);
        b.clusters.insert(25, 1);
        b.clusters.insert(99, 2);
        let t = b.build().unwrap();
        assert!(t.has_clusters());
        assert_eq!(t.rep_of(30), 20);
        assert_eq!(t.rep_of(25), 20);
        assert_eq!(t.rep_of(20), 20);
        assert_eq!(t.rep_of(99), 99);
        assert_eq!(t.rep_of(5), 5, "unmapped series is its own representative");
    }

    #[test]
    fn cold_validity_is_inclusive_of_the_deadline() {
        let mut b = TableBuilder::new(1);
        b.cold_valid_until_ns = Some(100);
        let t = b.build().unwrap();
        assert!(t.cold_valid_at(100));
        assert!(!t.cold_valid_at(101));
    }
}
