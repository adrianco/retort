//! Query engine over a loaded `Dataset`: match search, team records, head-to-head,
//! standings, league statistics, team rankings and player search.
//!
//! Everything here is pure and in-memory, so queries are fast (sub-millisecond on the
//! provided data) and deterministic.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::data::{Dataset, Match, Player};
use crate::dates::Date;
use crate::teams::fold_text;
use crate::QueryError;

/// Which side of the match the team filter applies to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Venue {
    #[default]
    Any,
    Home,
    Away,
}

impl Venue {
    pub fn parse(raw: &str) -> Result<Venue, QueryError> {
        match fold_text(raw).as_str() {
            "" | "any" | "both" => Ok(Venue::Any),
            "home" => Ok(Venue::Home),
            "away" => Ok(Venue::Away),
            _ => Err(QueryError(format!(
                "venue must be one of any, home, away (got '{raw}')"
            ))),
        }
    }
}

/// Restricts matches by competition, season and date range.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// Case- and accent-insensitive substring of the competition name,
    /// e.g. `brasileirao`, `copa do brasil`, `libertadores`.
    pub competition: Option<String>,
    pub season: Option<i32>,
    pub date_from: Option<Date>,
    pub date_to: Option<Date>,
}

impl Scope {
    pub fn includes(&self, m: &Match) -> bool {
        if let Some(c) = &self.competition {
            if !fold_text(&m.competition).contains(&fold_text(c)) {
                return false;
            }
        }
        if self.season.is_some_and(|s| m.season != s) {
            return false;
        }
        if self.date_from.is_some_and(|from| m.date < from) {
            return false;
        }
        if self.date_to.is_some_and(|to| m.date > to) {
            return false;
        }
        true
    }
}

/// Criteria for `find_matches`. Team and opponent are user-supplied names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchFilter {
    pub team: Option<String>,
    pub opponent: Option<String>,
    pub venue: Venue,
    pub scope: Scope,
}

/// Win/draw/loss and goal totals for a set of matches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Record {
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
}

impl Record {
    /// Adds one match from this team's perspective.
    pub fn add(&mut self, goals_for: u32, goals_against: u32) {
        self.played += 1;
        self.goals_for += goals_for;
        self.goals_against += goals_against;
        match goals_for.cmp(&goals_against) {
            Ordering::Greater => self.wins += 1,
            Ordering::Equal => self.draws += 1,
            Ordering::Less => self.losses += 1,
        }
    }

    pub fn merge(&mut self, other: &Record) {
        self.played += other.played;
        self.wins += other.wins;
        self.draws += other.draws;
        self.losses += other.losses;
        self.goals_for += other.goals_for;
        self.goals_against += other.goals_against;
    }

    /// Three points for a win, one for a draw.
    pub fn points(&self) -> u32 {
        3 * self.wins + self.draws
    }

    pub fn goal_difference(&self) -> i64 {
        i64::from(self.goals_for) - i64::from(self.goals_against)
    }

    /// Wins as a fraction of matches played (0.0 when none played).
    pub fn win_rate(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            f64::from(self.wins) / f64::from(self.played)
        }
    }
}

/// A team's record split by venue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamSplit {
    pub key: String,
    pub name: String,
    pub all: Record,
    pub home: Record,
    pub away: Record,
}

/// Aggregates every team's record within `scope`, keyed by team key.
pub fn team_splits(ds: &Dataset, scope: &Scope) -> HashMap<String, TeamSplit> {
    let mut splits: HashMap<String, TeamSplit> = HashMap::new();
    for m in ds.matches.iter().filter(|m| scope.includes(m)) {
        let home = splits
            .entry(m.home_key.clone())
            .or_insert_with(|| TeamSplit {
                key: m.home_key.clone(),
                name: ds
                    .team_name(&m.home_key)
                    .unwrap_or(m.home.as_str())
                    .to_string(),
                ..Default::default()
            });
        home.all.add(m.home_goals, m.away_goals);
        home.home.add(m.home_goals, m.away_goals);

        let away = splits
            .entry(m.away_key.clone())
            .or_insert_with(|| TeamSplit {
                key: m.away_key.clone(),
                name: ds
                    .team_name(&m.away_key)
                    .unwrap_or(m.away.as_str())
                    .to_string(),
                ..Default::default()
            });
        away.all.add(m.away_goals, m.home_goals);
        away.away.add(m.away_goals, m.home_goals);
    }
    splits
}

/// Returns matches satisfying `filter`, newest first.
pub fn find_matches<'a>(
    ds: &'a Dataset,
    filter: &MatchFilter,
) -> Result<Vec<&'a Match>, QueryError> {
    let team = resolve_optional(ds, filter.team.as_deref())?;
    let opponent = resolve_optional(ds, filter.opponent.as_deref())?;
    let mut found: Vec<&Match> = ds
        .matches
        .iter()
        .filter(|m| {
            filter.scope.includes(m)
                && sides_match(m, team.as_deref(), opponent.as_deref(), filter.venue)
        })
        .collect();
    found.sort_by_key(|m| std::cmp::Reverse(m.date));
    Ok(found)
}

fn resolve_optional(ds: &Dataset, raw: Option<&str>) -> Result<Option<Vec<String>>, QueryError> {
    raw.map(|r| ds.resolve_team(r)).transpose()
}

fn sides_match(
    m: &Match,
    team: Option<&[String]>,
    opponent: Option<&[String]>,
    venue: Venue,
) -> bool {
    let is = |key: &str, set: &[String]| set.iter().any(|k| k == key);
    match (team, opponent) {
        (None, None) => true,
        (Some(t), None) => {
            (venue != Venue::Away && is(&m.home_key, t))
                || (venue != Venue::Home && is(&m.away_key, t))
        }
        (None, Some(o)) => is(&m.home_key, o) || is(&m.away_key, o),
        (Some(t), Some(o)) => {
            (venue != Venue::Away && is(&m.home_key, t) && is(&m.away_key, o))
                || (venue != Venue::Home && is(&m.away_key, t) && is(&m.home_key, o))
        }
    }
}

/// Record for one user-named team (which may resolve to several keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRecord {
    pub names: Vec<String>,
    pub record: Record,
}

pub fn team_record(
    ds: &Dataset,
    team: &str,
    scope: &Scope,
    venue: Venue,
) -> Result<TeamRecord, QueryError> {
    let keys = ds.resolve_team(team)?;
    let splits = team_splits(ds, scope);
    let mut record = Record::default();
    for key in &keys {
        if let Some(split) = splits.get(key) {
            let part = match venue {
                Venue::Any => &split.all,
                Venue::Home => &split.home,
                Venue::Away => &split.away,
            };
            record.merge(part);
        }
    }
    let names = keys
        .iter()
        .map(|k| ds.team_name(k).unwrap_or(k.as_str()).to_string())
        .collect();
    Ok(TeamRecord { names, record })
}

/// Head-to-head summary. Goals are from each team's own perspective.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadToHead<'a> {
    pub a_name: String,
    pub b_name: String,
    pub a_wins: u32,
    pub b_wins: u32,
    pub draws: u32,
    pub a_goals: u32,
    pub b_goals: u32,
    /// Newest first.
    pub matches: Vec<&'a Match>,
}

pub fn head_to_head<'a>(
    ds: &'a Dataset,
    team_a: &str,
    team_b: &str,
    scope: &Scope,
) -> Result<HeadToHead<'a>, QueryError> {
    let a_keys = ds.resolve_team(team_a)?;
    let b_keys = ds.resolve_team(team_b)?;
    let matches = find_matches(
        ds,
        &MatchFilter {
            team: Some(team_a.to_string()),
            opponent: Some(team_b.to_string()),
            venue: Venue::Any,
            scope: scope.clone(),
        },
    )?;

    let mut h2h = HeadToHead {
        a_name: ds.team_name(&a_keys[0]).unwrap_or(&a_keys[0]).to_string(),
        b_name: ds.team_name(&b_keys[0]).unwrap_or(&b_keys[0]).to_string(),
        a_wins: 0,
        b_wins: 0,
        draws: 0,
        a_goals: 0,
        b_goals: 0,
        matches: Vec::new(),
    };
    for m in &matches {
        let (a_for, a_against) = if a_keys.contains(&m.home_key) {
            (m.home_goals, m.away_goals)
        } else {
            (m.away_goals, m.home_goals)
        };
        h2h.a_goals += a_for;
        h2h.b_goals += a_against;
        match a_for.cmp(&a_against) {
            Ordering::Greater => h2h.a_wins += 1,
            Ordering::Less => h2h.b_wins += 1,
            Ordering::Equal => h2h.draws += 1,
        }
    }
    h2h.matches = matches;
    Ok(h2h)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingRow {
    pub position: usize,
    pub name: String,
    pub record: Record,
}

/// League table for one competition and season, calculated from match results.
/// Ordering: points, wins, goal difference, goals scored, then name.
pub fn standings(
    ds: &Dataset,
    competition: &str,
    season: i32,
) -> Result<Vec<StandingRow>, QueryError> {
    let scope = Scope {
        competition: Some(competition.to_string()),
        season: Some(season),
        ..Default::default()
    };
    let splits = team_splits(ds, &scope);
    if splits.is_empty() {
        return Err(QueryError(format!(
            "no matches for {competition} in {season}"
        )));
    }
    let mut rows: Vec<(String, Record)> = splits.into_values().map(|s| (s.name, s.all)).collect();
    rows.sort_by(|(na, a), (nb, b)| {
        b.points()
            .cmp(&a.points())
            .then(b.wins.cmp(&a.wins))
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
            .then(na.cmp(nb))
    });
    Ok(rows
        .into_iter()
        .enumerate()
        .map(|(i, (name, record))| StandingRow {
            position: i + 1,
            name,
            record,
        })
        .collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeagueStats<'a> {
    pub matches: usize,
    pub total_goals: u64,
    pub avg_goals: f64,
    pub home_win_rate: f64,
    pub draw_rate: f64,
    pub away_win_rate: f64,
    /// Largest margins of victory, biggest first (ties: newest first).
    pub biggest_wins: Vec<&'a Match>,
}

pub fn league_stats<'a>(ds: &'a Dataset, scope: &Scope) -> Result<LeagueStats<'a>, QueryError> {
    let matches: Vec<&Match> = ds.matches.iter().filter(|m| scope.includes(m)).collect();
    if matches.is_empty() {
        return Err(QueryError("no matches in the requested scope".to_string()));
    }
    let n = matches.len() as f64;
    let total_goals: u64 = matches
        .iter()
        .map(|m| u64::from(m.home_goals) + u64::from(m.away_goals))
        .sum();
    let home_wins = matches
        .iter()
        .filter(|m| m.home_goals > m.away_goals)
        .count() as f64;
    let draws = matches
        .iter()
        .filter(|m| m.home_goals == m.away_goals)
        .count() as f64;
    let away_wins = matches
        .iter()
        .filter(|m| m.home_goals < m.away_goals)
        .count() as f64;

    let mut biggest: Vec<&Match> = matches
        .iter()
        .copied()
        .filter(|m| m.home_goals != m.away_goals)
        .collect();
    biggest.sort_by_key(|m| (std::cmp::Reverse(margin(m)), std::cmp::Reverse(m.date)));
    biggest.truncate(5);

    Ok(LeagueStats {
        matches: matches.len(),
        total_goals,
        avg_goals: total_goals as f64 / n,
        home_win_rate: home_wins / n,
        draw_rate: draws / n,
        away_win_rate: away_wins / n,
        biggest_wins: biggest,
    })
}

fn margin(m: &Match) -> u32 {
    m.home_goals.abs_diff(m.away_goals)
}

/// Team metric used by `rank_teams`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Wins,
    WinRate,
    HomeWinRate,
    AwayWinRate,
    GoalsFor,
    GoalDifference,
}

impl Metric {
    pub fn parse(raw: &str) -> Result<Metric, QueryError> {
        match fold_text(raw).as_str() {
            "wins" => Ok(Metric::Wins),
            "win rate" => Ok(Metric::WinRate),
            "home win rate" => Ok(Metric::HomeWinRate),
            "away win rate" => Ok(Metric::AwayWinRate),
            "goals for" => Ok(Metric::GoalsFor),
            "goal difference" => Ok(Metric::GoalDifference),
            _ => Err(QueryError(format!(
                "unknown metric '{raw}'; use wins, win_rate, home_win_rate, away_win_rate, goals_for or goal_difference"
            ))),
        }
    }

    /// Rate metrics need a minimum sample size to be meaningful.
    pub fn is_rate(self) -> bool {
        matches!(
            self,
            Metric::WinRate | Metric::HomeWinRate | Metric::AwayWinRate
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankRow {
    pub name: String,
    pub played: u32,
    pub value: f64,
}

/// Ranks teams by `metric` (highest first). Teams with fewer than `min_matches`
/// matches on the relevant venue are excluded.
pub fn rank_teams(
    ds: &Dataset,
    metric: Metric,
    scope: &Scope,
    min_matches: u32,
    limit: usize,
) -> Vec<RankRow> {
    let splits = team_splits(ds, scope);
    let mut rows: Vec<RankRow> = splits
        .values()
        .filter_map(|s| {
            let record = match metric {
                Metric::HomeWinRate => &s.home,
                Metric::AwayWinRate => &s.away,
                _ => &s.all,
            };
            if record.played == 0 || record.played < min_matches {
                return None;
            }
            let value = match metric {
                Metric::Wins => f64::from(record.wins),
                Metric::WinRate | Metric::HomeWinRate | Metric::AwayWinRate => record.win_rate(),
                Metric::GoalsFor => f64::from(record.goals_for),
                Metric::GoalDifference => record.goal_difference() as f64,
            };
            Some(RankRow {
                name: s.name.clone(),
                played: record.played,
                value,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .unwrap_or(Ordering::Equal)
            .then(a.name.cmp(&b.name))
    });
    rows.truncate(limit);
    rows
}

/// Criteria for player search. All set fields must match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerFilter {
    /// Case- and accent-insensitive substring of the player name.
    pub name: Option<String>,
    /// Exact nationality (case- and accent-insensitive), e.g. `Brazil`.
    pub nationality: Option<String>,
    /// Substring of the club name.
    pub club: Option<String>,
    /// Exact position code, e.g. `ST`, `CDM`.
    pub position: Option<String>,
    pub min_overall: Option<u32>,
}

/// Players matching `filter`, highest overall first, then potential, then name.
pub fn search_players<'a>(ds: &'a Dataset, filter: &PlayerFilter, limit: usize) -> Vec<&'a Player> {
    let name = filter.name.as_deref().map(fold_text);
    let nationality = filter.nationality.as_deref().map(fold_text);
    let club = filter.club.as_deref().map(fold_text);
    let mut found: Vec<&Player> = ds
        .players
        .iter()
        .filter(|p| {
            name.as_deref()
                .is_none_or(|n| fold_text(&p.name).contains(n))
                && nationality
                    .as_deref()
                    .is_none_or(|n| fold_text(&p.nationality) == n)
                && club
                    .as_deref()
                    .is_none_or(|c| fold_text(&p.club).contains(c))
                && filter
                    .position
                    .as_deref()
                    .is_none_or(|pos| p.position.eq_ignore_ascii_case(pos))
                && filter.min_overall.is_none_or(|min| p.overall >= min)
        })
        .collect();
    found.sort_by(|a, b| {
        b.overall
            .cmp(&a.overall)
            .then(b.potential.cmp(&a.potential))
            .then(a.name.cmp(&b.name))
    });
    found.truncate(limit);
    found
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClubRow {
    pub club: String,
    pub players: usize,
    pub avg_overall: f64,
}

/// Number of players and average overall rating per club, optionally for one nationality.
/// Largest squads first.
pub fn club_summary(ds: &Dataset, nationality: Option<&str>, limit: usize) -> Vec<ClubRow> {
    let nationality = nationality.map(fold_text);
    let mut groups: HashMap<String, (String, usize, u64)> = HashMap::new();
    for p in ds.players.iter().filter(|p| {
        !p.club.is_empty()
            && nationality
                .as_deref()
                .is_none_or(|n| fold_text(&p.nationality) == n)
    }) {
        let entry = groups
            .entry(fold_text(&p.club))
            .or_insert_with(|| (p.club.clone(), 0, 0));
        entry.1 += 1;
        entry.2 += u64::from(p.overall);
    }
    let mut rows: Vec<ClubRow> = groups
        .into_values()
        .map(|(club, count, sum)| ClubRow {
            club,
            players: count,
            avg_overall: sum as f64 / count as f64,
        })
        .collect();
    rows.sort_by(|a, b| b.players.cmp(&a.players).then(a.club.cmp(&b.club)));
    rows.truncate(limit);
    rows
}
