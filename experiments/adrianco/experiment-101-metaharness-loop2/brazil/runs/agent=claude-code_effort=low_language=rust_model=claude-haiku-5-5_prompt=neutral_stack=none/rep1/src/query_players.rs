//! Player search over the FIFA player database.

use crate::db::Database;
use crate::model::Player;
use crate::team::fold;

/// Criteria for [`Database::search_players`]. Unset fields do not constrain.
#[derive(Clone, Debug, Default)]
pub struct PlayerFilter {
    /// Case- and accent-insensitive substring of the player name.
    pub name: Option<String>,
    /// Case- and accent-insensitive substring of the nationality.
    pub nationality: Option<String>,
    /// Case- and accent-insensitive substring of the club.
    pub club: Option<String>,
    /// Exact position code, e.g. `"ST"` or `"GK"`.
    pub position: Option<String>,
    pub min_overall: Option<u32>,
    /// Maximum results; `0` means unlimited.
    pub limit: usize,
}

fn contains(haystack: &str, needle: &str) -> bool {
    fold(haystack).contains(&fold(needle))
}

impl Database {
    /// Players matching `filter`, highest overall rating first.
    pub fn search_players(&self, filter: &PlayerFilter) -> Vec<&Player> {
        let mut found: Vec<&Player> = self
            .players()
            .iter()
            .filter(|p| filter.name.as_deref().is_none_or(|n| contains(&p.name, n)))
            .filter(|p| {
                filter
                    .nationality
                    .as_deref()
                    .is_none_or(|n| contains(&p.nationality, n))
            })
            .filter(|p| filter.club.as_deref().is_none_or(|c| contains(&p.club, c)))
            .filter(|p| {
                filter
                    .position
                    .as_deref()
                    .is_none_or(|pos| p.position.eq_ignore_ascii_case(pos.trim()))
            })
            .filter(|p| filter.min_overall.is_none_or(|min| p.overall >= min))
            .collect();
        found.sort_by(|a, b| b.overall.cmp(&a.overall).then_with(|| a.name.cmp(&b.name)));
        if filter.limit > 0 {
            found.truncate(filter.limit);
        }
        found
    }
}
