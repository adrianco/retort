//! Core domain types shared by loaders, queries and the MCP layer.

use crate::date::Date;
use crate::team::TeamName;

/// Result of a match from one team's perspective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

/// A single played match, normalised across all match files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub date: Date,
    /// Canonical competition name, e.g. `"Brasileirão Série A"`.
    pub competition: String,
    pub season: i32,
    pub round: Option<String>,
    pub stage: Option<String>,
    pub home: TeamName,
    pub away: TeamName,
    pub home_goals: u32,
    pub away_goals: u32,
    /// Dataset file the record was loaded from.
    pub source: &'static str,
}

impl Match {
    pub fn total_goals(&self) -> u32 {
        self.home_goals + self.away_goals
    }

    pub fn margin(&self) -> u32 {
        self.home_goals.abs_diff(self.away_goals)
    }

    /// Outcome from the home side's perspective.
    pub fn home_outcome(&self) -> Outcome {
        match self.home_goals.cmp(&self.away_goals) {
            std::cmp::Ordering::Greater => Outcome::Win,
            std::cmp::Ordering::Equal => Outcome::Draw,
            std::cmp::Ordering::Less => Outcome::Loss,
        }
    }
}

/// A player from the FIFA player database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub id: u64,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub overall: u32,
    pub potential: u32,
    pub club: String,
    pub position: String,
    pub jersey_number: Option<u32>,
    pub preferred_foot: String,
    pub value: String,
    pub wage: String,
}
