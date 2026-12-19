//! Threshold tables (ADR 8, ADR 20, SPEC.md section 6).

use crate::config::{ConfigError, SeriesConfig};
use crate::hash::IdMap;
use crate::verdict::COLD_MASK;
use std::collections::HashMap;
use std::fmt;

/// How a series entry is configured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// An inline configuration for this series.
    Config(SeriesConfig),
    /// Index into [`TableSpec::classes`].
    Class(usize),
}

/// The inputs to a table, as the cold path publishes them.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TableSpec {
    pub version: u16,
    pub cold_valid_until_ns: Option<i64>,
    pub default: SeriesConfig,
    pub classes: Vec<SeriesConfig>,
    pub series: Vec<(u64, Entry)>,
    pub clusters: Vec<(u64, u32)>,
    pub cold_flags: Vec<(u64, u16)>,
}

/// The resolved entry for an id: the effective series, its config and its cold bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub eff: u64,
    pub cfg: u32,
    pub cold: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableError {
    Config(ConfigError),
    DuplicateSeries(u64),
    DuplicateCluster(u64),
    BadClassIndex(u64),
    InvalidColdFlags(u64),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableError::Config(e) => write!(f, "{e}"),
            TableError::DuplicateSeries(id) => write!(f, "series {id} listed twice"),
            TableError::DuplicateCluster(id) => write!(f, "cluster entry {id} listed twice"),
            TableError::BadClassIndex(id) => {
                write!(f, "series {id} refers to a class that does not exist")
            }
            TableError::InvalidColdFlags(id) => {
                write!(f, "series {id} has cold flags outside the cold mask")
            }
        }
    }
}

impl std::error::Error for TableError {}

impl From<ConfigError> for TableError {
    fn from(e: ConfigError) -> Self {
        TableError::Config(e)
    }
}

/// An immutable, validated threshold table. Built off the hot path, read on it.
#[derive(Clone, Debug)]
pub struct Table {
    pub version: u16,
    pub cold_valid_until_ns: Option<i64>,
    configs: Vec<SeriesConfig>,
    map: IdMap<Resolved>,
}

impl Table {
    /// Validates the spec and precomputes one entry per mentioned id (SPEC.md section 6.1).
    pub fn build(spec: TableSpec) -> Result<Table, TableError> {
        spec.default.validate()?;
        for c in &spec.classes {
            c.validate()?;
        }

        // configs[0] is the default, configs[1 + i] is class i, then inline series configs.
        let mut configs = Vec::with_capacity(1 + spec.classes.len() + spec.series.len());
        configs.push(spec.default);
        configs.extend(spec.classes.iter().copied());

        let mut series_cfg: IdMap<u32> = IdMap::default();
        for (id, entry) in &spec.series {
            if series_cfg.contains_key(id) {
                return Err(TableError::DuplicateSeries(*id));
            }
            let idx = match entry {
                Entry::Config(c) => {
                    c.validate()?;
                    configs.push(*c);
                    configs.len() - 1
                }
                Entry::Class(i) => {
                    if *i >= spec.classes.len() {
                        return Err(TableError::BadClassIndex(*id));
                    }
                    1 + *i
                }
            };
            series_cfg.insert(*id, idx as u32);
        }

        let mut cluster_of: IdMap<u32> = IdMap::default();
        for (id, c) in &spec.clusters {
            if cluster_of.insert(*id, *c).is_some() {
                return Err(TableError::DuplicateCluster(*id));
            }
        }
        // The representative of a cluster is the smallest member id (ADR 20, item 1).
        let mut min_of: HashMap<u32, u64> = HashMap::new();
        for (id, c) in &spec.clusters {
            min_of
                .entry(*c)
                .and_modify(|m| *m = (*m).min(*id))
                .or_insert(*id);
        }

        let mut cold: IdMap<u16> = IdMap::default();
        for (id, flags) in &spec.cold_flags {
            if flags & !COLD_MASK != 0 {
                return Err(TableError::InvalidColdFlags(*id));
            }
            cold.insert(*id, *flags);
        }

        let rep = |k: u64| -> u64 {
            match cluster_of.get(&k) {
                Some(c) => min_of[c],
                None => k,
            }
        };

        let mut keys: Vec<u64> = spec
            .series
            .iter()
            .map(|(id, _)| *id)
            .chain(spec.clusters.iter().map(|(id, _)| *id))
            .chain(spec.cold_flags.iter().map(|(id, _)| *id))
            .collect();
        keys.sort_unstable();
        keys.dedup();

        let mut map: IdMap<Resolved> = IdMap::default();
        map.reserve(keys.len());
        for k in keys {
            let eff = rep(k);
            let cfg = series_cfg.get(&eff).copied().unwrap_or(0);
            let cold_bits = cold.get(&eff).copied().unwrap_or(0);
            map.insert(
                k,
                Resolved {
                    eff,
                    cfg,
                    cold: cold_bits,
                },
            );
        }

        Ok(Table {
            version: spec.version,
            cold_valid_until_ns: spec.cold_valid_until_ns,
            configs,
            map,
        })
    }

    /// The table in force before any cold-path publication: default config, no cold results.
    pub fn empty() -> Table {
        Table::build(TableSpec::default()).expect("the default table is valid")
    }

    /// One probe. Unmapped ids resolve to themselves with the default config.
    #[inline]
    pub fn lookup(&self, id: u64) -> Resolved {
        match self.map.get(&id) {
            Some(r) => *r,
            None => Resolved {
                eff: id,
                cfg: 0,
                cold: 0,
            },
        }
    }

    #[inline]
    pub fn config(&self, idx: u32) -> &SeriesConfig {
        &self.configs[idx as usize]
    }
}
