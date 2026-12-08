//! Query and aggregation logic over a loaded `Dataset`. All functions are pure.

use std::collections::HashMap;

use crate::data::{canonical_competition, Dataset, Match, Player};
use crate::date::Date;
use crate::team::{fold, team_matches, TeamRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Venue {
    #[default]
    Any,
    Home,
    Away,
}

#[derive(Debug, Default, Clone)]
pub struct MatchFilter {
    /// Team of interest; matched at home or away depending on `venue`.
    pub team: Option<TeamRef>,
    /// Opponent; when `team` is set it must be the other side of the match.
    pub opponent: Option<TeamRef>,
    /// Any user-supplied competition name ("Brasileirão", "Libertadores", ...).
    pub competition: Option<String>,
    pub season: Option<i32>,
    pub date_from: Option<Date>,
    pub date_to: Option<Date>,
    pub venue: Venue,
}

impl MatchFilter {
    pub fn accepts(&self, m: &Match) -> bool {
        if let Some(c) = &self.competition {
            if fold(&canonical_competition(c)) != fold(&m.competition) {
                return false;
            }
        }
        if let Some(s) = self.season {
            if m.season != s {
                return false;
            }
        }
        if let Some(from) = self.date_from {
            if m.date < from {
                return false;
            }
        }
        if let Some(to) = self.date_to {
            if m.date > to {
                return false;
            }
        }
        if let Some(t) = &self.team {
            let as_home = team_matches(&m.home, t);
            let as_away = team_matches(&m.away, t);
            let ok = match self.venue {
                Venue::Any => as_home || as_away,
                Venue::Home => as_home,
                Venue::Away => as_away,
            };
            if !ok {
                return false;
            }
        }
        if let Some(o) = &self.opponent {
            let ok = match &self.team {
                Some(t) => {
                    (team_matches(&m.home, t) && team_matches(&m.away, o))
                        || (team_matches(&m.away, t) && team_matches(&m.home, o))
                }
                None => team_matches(&m.home, o) || team_matches(&m.away, o),
            };
            if !ok {
                return false;
            }
        }
        true
    }
}

/// Matches satisfying the filter, most recent first.
pub fn find_matches<'a>(ds: &'a Dataset, f: &MatchFilter) -> Vec<&'a Match> {
    let mut v: Vec<&Match> = ds.matches.iter().filter(|m| f.accepts(m)).collect();
    v.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.home.key.cmp(&b.home.key)));
    v
}

/// Win/draw/loss record with goal totals.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
}

impl Record {
    pub fn add(&mut self, gf: u32, ga: u32) {
        self.played += 1;
        self.goals_for += gf;
        self.goals_against += ga;
        match gf.cmp(&ga) {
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

    /// Wins as a percentage of matches played (0.0 when none).
    pub fn win_rate(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            self.wins as f64 * 100.0 / self.played as f64
        }
    }
}

/// Goals (for, against, is_home) from `team`'s perspective, if the match
/// has a score and `team` took part in it.
fn perspective(m: &Match, team: &TeamRef) -> Option<(u32, u32, bool)> {
    let (hg, ag) = (m.home_goals?, m.away_goals?);
    if team_matches(&m.home, team) {
        Some((hg, ag, true))
    } else if team_matches(&m.away, team) {
        Some((ag, hg, false))
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct TeamStats {
    pub label: String,
    pub overall: Record,
    pub home: Record,
    pub away: Record,
}

/// Record for the filter's team. `None` if the filter has no team.
pub fn team_stats(ds: &Dataset, f: &MatchFilter) -> Option<TeamStats> {
    let team = f.team.as_ref()?;
    let mut stats = TeamStats {
        label: team.label(),
        overall: Record::default(),
        home: Record::default(),
        away: Record::default(),
    };
    for m in find_matches(ds, f) {
        if let Some((gf, ga, is_home)) = perspective(m, team) {
            stats.overall.add(gf, ga);
            if is_home {
                stats.home.add(gf, ga);
            } else {
                stats.away.add(gf, ga);
            }
        }
    }
    Some(stats)
}

#[derive(Debug, Clone)]
pub struct HeadToHead<'a> {
    pub team: String,
    pub opponent: String,
    /// Record from `team`'s perspective.
    pub record: Record,
    /// Matches in most-recent-first order (scores may be missing).
    pub matches: Vec<&'a Match>,
}

/// Head-to-head between `filter.team` and `filter.opponent`.
pub fn head_to_head<'a>(ds: &'a Dataset, f: &MatchFilter) -> Option<HeadToHead<'a>> {
    let team = f.team.as_ref()?;
    let opponent = f.opponent.as_ref()?;
    let matches = find_matches(ds, f);
    let mut record = Record::default();
    for m in &matches {
        if let Some((gf, ga, _)) = perspective(m, team) {
            record.add(gf, ga);
        }
    }
    Some(HeadToHead {
        team: team.label(),
        opponent: opponent.label(),
        record,
        matches,
    })
}

#[derive(Debug, Clone)]
pub struct Standing {
    pub team: String,
    pub record: Record,
}

fn group_key(t: &TeamRef) -> String {
    format!("{}|{}", t.key, t.state.as_deref().unwrap_or(""))
}

/// League table for a competition and season, computed from match results.
/// Sorted by points, goal difference, goals scored, then name.
pub fn standings(ds: &Dataset, competition: &str, season: i32) -> Vec<Standing> {
    let f = MatchFilter {
        competition: Some(competition.to_string()),
        season: Some(season),
        ..Default::default()
    };
    let mut table: HashMap<String, Standing> = HashMap::new();
    for m in find_matches(ds, &f) {
        let (Some(hg), Some(ag)) = (m.home_goals, m.away_goals) else {
            continue;
        };
        table
            .entry(group_key(&m.home))
            .or_insert_with(|| Standing { team: m.home.label(), record: Record::default() })
            .record
            .add(hg, ag);
        table
            .entry(group_key(&m.away))
            .or_insert_with(|| Standing { team: m.away.label(), record: Record::default() })
            .record
            .add(ag, hg);
    }
    let mut rows: Vec<Standing> = table.into_values().collect();
    rows.sort_by(|a, b| {
        b.record
            .points()
            .cmp(&a.record.points())
            .then(b.record.goal_difference().cmp(&a.record.goal_difference()))
            .then(b.record.goals_for.cmp(&a.record.goals_for))
            .then(a.team.cmp(&b.team))
    });
    rows
}

/// Teams ranked by their record at one venue (home or away), with at least `min_matches` played.
pub fn venue_ranking(ds: &Dataset, f: &MatchFilter, venue: Venue, min_matches: u32) -> Vec<Standing> {
    let mut table: HashMap<String, Standing> = HashMap::new();
    for m in ds.matches.iter().filter(|m| f.accepts(m)) {
        let (Some(hg), Some(ag)) = (m.home_goals, m.away_goals) else {
            continue;
        };
        let (side, gf, ga) = match venue {
            Venue::Away => (&m.away, ag, hg),
            Venue::Home | Venue::Any => (&m.home, hg, ag),
        };
        table
            .entry(group_key(side))
            .or_insert_with(|| Standing { team: side.label(), record: Record::default() })
            .record
            .add(gf, ga);
    }
    let mut rows: Vec<Standing> = table
        .into_values()
        .filter(|s| s.record.played >= min_matches)
        .collect();
    rows.sort_by(|a, b| {
        b.record
            .win_rate()
            .partial_cmp(&a.record.win_rate())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.record.played.cmp(&a.record.played))
            .then(a.team.cmp(&b.team))
    });
    rows
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LeagueStats {
    pub matches: u32,
    pub goals: u32,
    pub home_wins: u32,
    pub draws: u32,
    pub away_wins: u32,
}

impl LeagueStats {
    pub fn avg_goals(&self) -> f64 {
        ratio(self.goals as f64, self.matches as f64)
    }
    pub fn pct(&self, n: u32) -> f64 {
        ratio(n as f64 * 100.0, self.matches as f64)
    }
}

fn ratio(num: f64, den: f64) -> f64 {
    if den == 0.0 { 0.0 } else { num / den }
}

/// Aggregate goals and result shares over the scored matches in the filter.
pub fn league_stats(ds: &Dataset, f: &MatchFilter) -> LeagueStats {
    let mut s = LeagueStats::default();
    for m in find_matches(ds, f) {
        let (Some(hg), Some(ag)) = (m.home_goals, m.away_goals) else {
            continue;
        };
        s.matches += 1;
        s.goals += hg + ag;
        match hg.cmp(&ag) {
            std::cmp::Ordering::Greater => s.home_wins += 1,
            std::cmp::Ordering::Equal => s.draws += 1,
            std::cmp::Ordering::Less => s.away_wins += 1,
        }
    }
    s
}

/// Scored, decisive matches with the largest winning margins.
pub fn biggest_wins<'a>(ds: &'a Dataset, f: &MatchFilter, n: usize) -> Vec<&'a Match> {
    let margin = |m: &Match| -> i64 {
        match (m.home_goals, m.away_goals) {
            (Some(h), Some(a)) => (h as i64 - a as i64).abs(),
            _ => 0,
        }
    };
    let mut v: Vec<&Match> = find_matches(ds, f)
        .into_iter()
        .filter(|m| margin(m) > 0)
        .collect();
    v.sort_by(|a, b| margin(b).cmp(&margin(a)).then(b.date.cmp(&a.date)));
    v.truncate(n);
    v
}

#[derive(Debug, Default, Clone)]
pub struct PlayerFilter {
    pub name: Option<String>,
    pub nationality: Option<String>,
    pub club: Option<String>,
    /// Exact position code ("ST") or a group: forward, midfielder, defender, goalkeeper.
    pub position: Option<String>,
    pub min_overall: Option<u32>,
}

const FORWARDS: &[&str] = &["ST", "CF", "LW", "RW", "LF", "RF", "RS", "LS"];
const MIDFIELDERS: &[&str] = &["CAM", "CM", "CDM", "LM", "RM", "LAM", "RAM", "LCM", "RCM", "LDM", "RDM"];
const DEFENDERS: &[&str] = &["CB", "LB", "RB", "LWB", "RWB", "LCB", "RCB"];

fn position_matches(player_pos: &str, query: &str) -> bool {
    let q = fold(query);
    let group: Option<&[&str]> = match q.trim_end_matches('s') {
        "forward" | "striker" | "attacker" => Some(FORWARDS),
        "midfielder" | "midfield" => Some(MIDFIELDERS),
        "defender" | "defence" | "defense" => Some(DEFENDERS),
        "goalkeeper" | "keeper" => Some(&["GK"]),
        _ => None,
    };
    let pos = player_pos.trim().to_ascii_uppercase();
    match group {
        Some(codes) => codes.contains(&pos.as_str()),
        None => pos == query.trim().to_ascii_uppercase(),
    }
}

/// Bidirectional word-insensitive containment: "Flamengo" ~ "CR Flamengo", "São Paulo FC" ~ "Sao Paulo".
fn loose_contains(haystack: &str, needle: &str) -> bool {
    let (h, n) = (fold(haystack), fold(needle));
    !n.is_empty() && (h.contains(&n) || (!h.is_empty() && n.contains(&h)))
}

/// Players matching the filter, highest overall rating first.
pub fn find_players<'a>(ds: &'a Dataset, f: &PlayerFilter) -> Vec<&'a Player> {
    let mut v: Vec<&Player> = ds
        .players
        .iter()
        .filter(|p| f.name.as_ref().is_none_or(|n| loose_contains(&p.name, n)))
        .filter(|p| f.nationality.as_ref().is_none_or(|n| fold(&p.nationality) == fold(n)))
        .filter(|p| f.club.as_ref().is_none_or(|c| loose_contains(&p.club, c)))
        .filter(|p| f.position.as_ref().is_none_or(|q| position_matches(&p.position, q)))
        .filter(|p| f.min_overall.is_none_or(|min| p.overall.unwrap_or(0) >= min))
        .collect();
    v.sort_by(|a, b| {
        b.overall
            .unwrap_or(0)
            .cmp(&a.overall.unwrap_or(0))
            .then(a.name.cmp(&b.name))
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Dataset, Match};
    use crate::team::parse_team;

    fn m(date: &str, comp: &str, home: &str, hg: u32, away: &str, ag: u32) -> Match {
        Match {
            date: Date::parse(date).unwrap(),
            competition: comp.to_string(),
            season: Date::parse(date).unwrap().year,
            round: "1".into(),
            home: parse_team(home),
            away: parse_team(away),
            home_goals: Some(hg),
            away_goals: Some(ag),
            source: "test",
        }
    }

    fn sample() -> Dataset {
        let mut ds = Dataset::default();
        ds.matches = vec![
            m("2023-05-01", "Brasileirão Série A", "Flamengo-RJ", 2, "Fluminense-RJ", 1),
            m("2023-06-01", "Brasileirão Série A", "Fluminense-RJ", 0, "Flamengo-RJ", 0),
            m("2023-07-01", "Brasileirão Série A", "Palmeiras-SP", 3, "Flamengo-RJ", 0),
            m("2022-07-01", "Copa do Brasil", "Flamengo-RJ", 1, "Corinthians-SP", 1),
        ];
        ds.players = vec![Player {
            name: "Gabriel Barbosa".into(),
            age: Some(26),
            nationality: "Brazil".into(),
            overall: Some(84),
            potential: Some(84),
            club: "CR Flamengo".into(),
            position: "ST".into(),
            value: String::new(),
            wage: String::new(),
        }];
        ds
    }

    #[test]
    fn head_to_head_is_from_first_team_perspective() {
        let ds = sample();
        let f = MatchFilter {
            team: Some(parse_team("Flamengo")),
            opponent: Some(parse_team("Fluminense")),
            ..Default::default()
        };
        let h = head_to_head(&ds, &f).unwrap();
        assert_eq!(h.matches.len(), 2);
        assert_eq!((h.record.wins, h.record.draws, h.record.losses), (1, 1, 0));
    }

    #[test]
    fn team_stats_split_home_and_away() {
        let ds = sample();
        let f = MatchFilter {
            team: Some(parse_team("Flamengo")),
            season: Some(2023),
            ..Default::default()
        };
        let s = team_stats(&ds, &f).unwrap();
        assert_eq!(s.overall.played, 3);
        assert_eq!(s.home.played, 1);
        assert_eq!(s.away.played, 2);
        assert_eq!(s.overall.wins + s.overall.draws + s.overall.losses, s.overall.played);
    }

    #[test]
    fn standings_order_by_points() {
        let ds = sample();
        let table = standings(&ds, "Brasileirão", 2023);
        // Flamengo: W 2-1, D 0-0, L 0-3 => 4 pts; Palmeiras: W 3-0 => 3 pts; Fluminense: 1 pt.
        assert_eq!(table[0].team, "Flamengo-RJ");
        assert_eq!(table[0].record.points(), 4);
        assert_eq!(table[1].team, "Palmeiras-SP");
        assert_eq!(table[1].record.points(), 3);
        assert_eq!(table.len(), 3);
    }

    #[test]
    fn competition_filter_uses_aliases() {
        let ds = sample();
        let f = MatchFilter { competition: Some("copa do brasil".into()), ..Default::default() };
        assert_eq!(find_matches(&ds, &f).len(), 1);
    }

    #[test]
    fn player_filters_combine() {
        let ds = sample();
        let f = PlayerFilter {
            club: Some("Flamengo".into()),
            position: Some("forwards".into()),
            min_overall: Some(80),
            ..Default::default()
        };
        assert_eq!(find_players(&ds, &f).len(), 1);
        let none = PlayerFilter { position: Some("goalkeeper".into()), ..Default::default() };
        assert!(find_players(&ds, &none).is_empty());
    }

    #[test]
    fn venue_ranking_respects_min_matches() {
        let ds = sample();
        let rows = venue_ranking(&ds, &MatchFilter::default(), Venue::Home, 2);
        assert!(rows.iter().all(|r| r.record.played >= 2));
    }
}
