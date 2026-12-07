//! The in-memory database that all queries run against.

use std::path::Path;

use crate::load::{LoadError, LoadReport, load_dir};
use crate::model::{Match, Player};

/// Immutable, fully loaded dataset.
pub struct Database {
    matches: Vec<Match>,
    players: Vec<Player>,
    report: LoadReport,
}

impl Database {
    /// Loads all bundled datasets from `dir`.
    pub fn load(dir: &Path) -> Result<Database, LoadError> {
        let loaded = load_dir(dir)?;
        Ok(Database {
            matches: loaded.matches,
            players: loaded.players,
            report: loaded.report,
        })
    }

    /// Builds a database from in-memory records (used by tests).
    pub fn from_parts(matches: Vec<Match>, players: Vec<Player>) -> Database {
        Database {
            matches,
            players,
            report: LoadReport::default(),
        }
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn report(&self) -> &LoadReport {
        &self.report
    }
}
