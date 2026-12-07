//! Match search, team records, head-to-head, standings and league statistics.

use std::collections::HashMap;

use crate::date::Date;
use crate::db::Database;
use crate::model::{Match, Outcome};
use crate::team::{TeamName, fold};

/// Which side of the fixture the searched team must occupy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Venue {
    #[default]
    Any,
    Home,
    Away,
}

/// Criteria for [`Database::find_matches`]. Unset fields do not constrain.
#[derive(Clone, Debug, Default)]
pub struct MatchFilter {
    pub team: Option<TeamName>,
    pub opponent: Option<TeamName>,
    pub venue: Venue,
    /// Case- and accent-insensitive substring of the competition name.
    pub competition: Option<String>,
    pub season: Option<i32>,
    /// Case-insensitive exact round or stage label, e.g. `"final"` or `"8"`.
    pub round: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Win/draw/loss and goal tallies from one team's perspective.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
}

impl Tally {
    fn add(&mut self, goals_for: u32, goals_against: u32) {
        self.played += 1;
        self.goals_for += goals_for;
        self.goals_against += goals_against;
        match goals_for.cmp(&goals_against) {
            std::cmp::Ordering::Greater => self.wins += 1,
            std::cmp::Ordering::Equal => self.draws += 1,
            std::cmp::Ordering::Less => self.losses += 1,
        }
    }

    pub fn points(&self) -> u32 {
        self.wins * 3 + self.draws
    }

    pub fn goal_difference(&self) -> i64 {
        self.goals_for as i64 - self.goals_against as i64
    }

    /// Wins as a fraction of matches played (0.0 when nothing was played).
    pub fn win_rate(&self) -> f64 {
        ratio(self.wins as f64, self.played as f64)
    }
}

/// A team's record overall and split by venue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamRecord {
    pub team: TeamName,
    pub total: Tally,
    pub home: Tally,
    pub away: Tally,
}

/// Head-to-head summary from `team_a`'s perspective.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadToHead {
    pub team_a: TeamName,
    pub team_b: TeamName,
    pub team_a_tally: Tally,
    /// Most recent first.
    pub matches: Vec<Match>,
}

/// One row of a league table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingRow {
    pub team: TeamName,
    pub tally: Tally,
}

/// Aggregate statistics over a set of matches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeagueStats {
    pub matches: usize,
    pub avg_goals_per_match: f64,
    pub avg_home_goals: f64,
    pub avg_away_goals: f64,
    pub home_win_rate: f64,
    pub draw_rate: f64,
    pub away_win_rate: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Home,
    Away,
}

fn ratio(numerator: f64, denominator: f64) -> f64 {
    if denominator == 0.0 {
        0.0
    } else {
        numerator / denominator
    }
}

/// Which side `team` occupies in `m`, honouring the venue constraint.
fn side_of(m: &Match, team: &TeamName, venue: Venue) -> Option<Side> {
    let home = m.home.matches(team);
    let away = m.away.matches(team);
    match venue {
        Venue::Home if home => Some(Side::Home),
        Venue::Away if away => Some(Side::Away),
        Venue::Any if home => Some(Side::Home),
        Venue::Any if away => Some(Side::Away),
        _ => None,
    }
}

/// Case- and accent-insensitive competition match. A bare "Brasileirão"
/// means the top division (Série A); series B and C need an explicit series.
pub fn competition_matches(competition: &str, query: &str) -> bool {
    let query = fold(query);
    let query = if query == "brasileirao" {
        "brasileirao serie a".to_string()
    } else {
        query
    };
    fold(competition).contains(&query)
}

fn matches_filter(m: &Match, f: &MatchFilter) -> bool {
    let team_ok = match &f.team {
        None => true,
        Some(team) => side_of(m, team, f.venue).is_some(),
    };
    let opponent_ok = match &f.opponent {
        None => true,
        Some(opponent) => m.home.matches(opponent) || m.away.matches(opponent),
    };
    let competition_ok = match &f.competition {
        None => true,
        Some(name) => competition_matches(&m.competition, name),
    };
    let round_ok = match &f.round {
        None => true,
        Some(round) => {
            let needle = fold(round);
            m.round.as_deref().is_some_and(|r| fold(r) == needle)
                || m.stage.as_deref().is_some_and(|s| fold(s) == needle)
        }
    };
    team_ok
        && opponent_ok
        && competition_ok
        && round_ok
        && f.season.is_none_or(|s| m.season == s)
        && f.from.is_none_or(|d| m.date >= d)
        && f.to.is_none_or(|d| m.date <= d)
}

/// Goals for and against from `side`'s perspective.
fn goals_from(m: &Match, side: Side) -> (u32, u32) {
    match side {
        Side::Home => (m.home_goals, m.away_goals),
        Side::Away => (m.away_goals, m.home_goals),
    }
}

impl Database {
    /// Returns matches satisfying `filter`, most recent first.
    pub fn find_matches(&self, filter: &MatchFilter) -> Vec<&Match> {
        let mut found: Vec<&Match> = self
            .matches()
            .iter()
            .filter(|m| matches_filter(m, filter))
            .collect();
        found.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.home.cmp(&b.home)));
        found
    }

    /// Record for `team` across the matches allowed by `filter`.
    pub fn team_record(&self, team: &TeamName, filter: &MatchFilter) -> TeamRecord {
        let mut scoped = filter.clone();
        scoped.team = Some(team.clone());

        let mut record = TeamRecord {
            team: team.clone(),
            ..TeamRecord::default()
        };
        for m in self.find_matches(&scoped) {
            let Some(side) = side_of(m, team, scoped.venue) else {
                continue;
            };
            let (gf, ga) = goals_from(m, side);
            record.total.add(gf, ga);
            match side {
                Side::Home => record.home.add(gf, ga),
                Side::Away => record.away.add(gf, ga),
            }
        }
        record
    }

    /// Meetings between two teams (either venue) and the first team's tally.
    pub fn head_to_head(
        &self,
        team_a: &TeamName,
        team_b: &TeamName,
        filter: &MatchFilter,
    ) -> HeadToHead {
        let mut scoped = filter.clone();
        scoped.team = Some(team_a.clone());
        scoped.opponent = Some(team_b.clone());
        scoped.venue = Venue::Any;

        let mut tally = Tally::default();
        let mut matches = Vec::new();
        for m in self.find_matches(&scoped) {
            let Some(side) = side_of(m, team_a, Venue::Any) else {
                continue;
            };
            let (gf, ga) = goals_from(m, side);
            tally.add(gf, ga);
            matches.push((*m).clone());
        }
        HeadToHead {
            team_a: team_a.clone(),
            team_b: team_b.clone(),
            team_a_tally: tally,
            matches,
        }
    }

    /// League table for one competition season, sorted by points, goal
    /// difference, goals scored, then name.
    pub fn standings(&self, competition: &str, season: i32) -> Vec<StandingRow> {
        let filter = MatchFilter {
            competition: Some(competition.to_string()),
            season: Some(season),
            ..MatchFilter::default()
        };
        let mut table: HashMap<String, StandingRow> = HashMap::new();
        for m in self.find_matches(&filter) {
            for (team, gf, ga) in [
                (&m.home, m.home_goals, m.away_goals),
                (&m.away, m.away_goals, m.home_goals),
            ] {
                table
                    .entry(team.key())
                    .or_insert_with(|| StandingRow {
                        team: team.clone(),
                        tally: Tally::default(),
                    })
                    .tally
                    .add(gf, ga);
            }
        }
        let mut rows: Vec<StandingRow> = table.into_values().collect();
        rows.sort_by(|a, b| {
            b.tally
                .points()
                .cmp(&a.tally.points())
                .then(b.tally.goal_difference().cmp(&a.tally.goal_difference()))
                .then(b.tally.goals_for.cmp(&a.tally.goals_for))
                .then(a.team.cmp(&b.team))
        });
        rows
    }

    /// Scoring and home/away result statistics over the filtered matches.
    pub fn league_stats(&self, filter: &MatchFilter) -> LeagueStats {
        let matches = self.find_matches(filter);
        let n = matches.len() as f64;
        let (mut home_goals, mut away_goals, mut home_w, mut draws, mut away_w) =
            (0u64, 0u64, 0usize, 0usize, 0usize);
        for m in &matches {
            home_goals += m.home_goals as u64;
            away_goals += m.away_goals as u64;
            match m.home_outcome() {
                Outcome::Win => home_w += 1,
                Outcome::Draw => draws += 1,
                Outcome::Loss => away_w += 1,
            }
        }
        LeagueStats {
            matches: matches.len(),
            avg_goals_per_match: ratio((home_goals + away_goals) as f64, n),
            avg_home_goals: ratio(home_goals as f64, n),
            avg_away_goals: ratio(away_goals as f64, n),
            home_win_rate: ratio(home_w as f64, n),
            draw_rate: ratio(draws as f64, n),
            away_win_rate: ratio(away_w as f64, n),
        }
    }

    /// Largest winning margins, biggest first (ties broken by total goals).
    pub fn biggest_wins(&self, filter: &MatchFilter, limit: usize) -> Vec<&Match> {
        let mut wins: Vec<&Match> = self
            .find_matches(filter)
            .into_iter()
            .filter(|m| m.margin() > 0)
            .collect();
        wins.sort_by(|a, b| {
            b.margin()
                .cmp(&a.margin())
                .then(b.total_goals().cmp(&a.total_goals()))
                .then(b.date.cmp(&a.date))
        });
        wins.truncate(limit);
        wins
    }
}
