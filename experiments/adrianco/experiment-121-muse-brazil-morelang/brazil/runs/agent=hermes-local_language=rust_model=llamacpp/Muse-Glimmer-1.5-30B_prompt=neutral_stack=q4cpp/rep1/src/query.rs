//! Query engine: match search, head-to-head, team stats, standings,
//! competition aggregates and player search. All pure functions over `Store`.

use crate::data::*;
use crate::json::{self, Value};
use std::collections::HashMap;

pub fn sort_by_date(matches: &mut [Match]) {
    matches.sort_by(|a, b| a.date.cmp(&b.date).then(a.datetime.cmp(&b.datetime)));
}

pub fn match_involves(m: &Match, team: &str) -> bool {
    teams_match(&m.home_team, team) || teams_match(&m.away_team, team)
}

#[derive(Debug, Default, Clone)]
pub struct MatchQuery {
    pub team: Option<String>,
    pub opponent: Option<String>,
    pub competition: Option<String>,
    pub season: Option<i32>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub round: Option<i32>,
    pub stage: Option<String>,
    pub limit: Option<usize>,
}

pub fn search_matches(store: &Store, q: &MatchQuery) -> Vec<Match> {
    let mut out: Vec<Match> = store
        .matches
        .iter()
        .filter(|m| {
            if let Some(team) = &q.team {
                if !match_involves(m, team) {
                    return false;
                }
            }
            if let Some(opp) = &q.opponent {
                if let Some(team) = &q.team {
                    let pair = (teams_match(&m.home_team, team) && teams_match(&m.away_team, opp))
                        || (teams_match(&m.away_team, team) && teams_match(&m.home_team, opp));
                    if !pair {
                        return false;
                    }
                } else if !match_involves(m, opp) {
                    return false;
                }
            }
            if let Some(comp) = &q.competition {
                if !competition_matches(comp, m) {
                    return false;
                }
            }
            if let Some(season) = q.season {
                if m.season != season {
                    return false;
                }
            }
            if let Some(from) = &q.date_from {
                if !m.date.is_empty() && m.date.as_str() < from.as_str() {
                    return false;
                }
            }
            if let Some(to) = &q.date_to {
                if !m.date.is_empty() && m.date.as_str() > to.as_str() {
                    return false;
                }
            }
            if let Some(round) = q.round {
                if m.round != Some(round) {
                    return false;
                }
            }
            if let Some(stage) = &q.stage {
                match &m.stage {
                    Some(s) if normalize_text(s) == normalize_text(stage) => {}
                    _ => return false,
                }
            }
            true
        })
        .cloned()
        .collect();
    sort_by_date(&mut out);
    if let Some(limit) = q.limit {
        out.truncate(limit);
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadToHead {
    pub team_a: String,
    pub team_b: String,
    pub a_wins: i32,
    pub b_wins: i32,
    pub draws: i32,
    pub a_goals: i32,
    pub b_goals: i32,
    pub matches: Vec<Match>,
}
impl HeadToHead {
    pub fn total(&self) -> usize {
        self.matches.len()
    }
}

pub fn head_to_head(store: &Store, a: &str, b: &str) -> HeadToHead {
    let mut matches = search_matches(
        store,
        &MatchQuery {
            team: Some(a.to_string()),
            opponent: Some(b.to_string()),
            ..Default::default()
        },
    );
    sort_by_date(&mut matches);
    let mut h = HeadToHead {
        team_a: a.to_string(),
        team_b: b.to_string(),
        a_wins: 0,
        b_wins: 0,
        draws: 0,
        a_goals: 0,
        b_goals: 0,
        matches,
    };
    for m in &h.matches {
        let a_home = teams_match(&m.home_team, a);
        if a_home {
            h.a_goals += m.home_goal;
            h.b_goals += m.away_goal;
        } else {
            h.a_goals += m.away_goal;
            h.b_goals += m.home_goal;
        }
        if m.home_goal == m.away_goal {
            h.draws += 1;
        } else if (a_home && m.home_goal > m.away_goal) || (!a_home && m.away_goal > m.home_goal) {
            h.a_wins += 1;
        } else {
            h.b_wins += 1;
        }
    }
    h
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamStats {
    pub team: String,
    pub played: i32,
    pub wins: i32,
    pub draws: i32,
    pub losses: i32,
    pub goals_for: i32,
    pub goals_against: i32,
    pub home_played: i32,
    pub home_wins: i32,
    pub home_draws: i32,
    pub home_losses: i32,
    pub away_played: i32,
    pub away_wins: i32,
    pub away_draws: i32,
    pub away_losses: i32,
}
impl TeamStats {
    pub fn points(&self) -> i32 {
        self.wins * 3 + self.draws
    }
    pub fn goal_difference(&self) -> i32 {
        self.goals_for - self.goals_against
    }
    pub fn win_rate(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            self.wins as f64 / self.played as f64
        }
    }
    pub fn home_win_rate(&self) -> f64 {
        if self.home_played == 0 {
            0.0
        } else {
            self.home_wins as f64 / self.home_played as f64
        }
    }
    pub fn away_win_rate(&self) -> f64 {
        if self.away_played == 0 {
            0.0
        } else {
            self.away_wins as f64 / self.away_played as f64
        }
    }
}

/// When a season + Brasileirao/Serie A filter is given, prefer the
/// dedicated file for that season (the BR-Football file shifts some
/// dates by a day, so date-based de-duplication alone is unreliable).
fn preferred_league_source(
    store: &Store,
    season: Option<i32>,
    competition: Option<&str>,
) -> Option<&'static str> {
    let (Some(season), Some(comp)) = (season, competition) else {
        return None;
    };
    let n = normalize_text(comp);
    if !n.contains("brasileirao") && !n.contains("serie a") {
        return None;
    }
    if store
        .matches
        .iter()
        .any(|m| m.source == "Brasileirao_Matches" && m.season == season)
    {
        return Some("Brasileirao_Matches");
    }
    if store
        .matches
        .iter()
        .any(|m| m.source == "novo_campeonato_brasileiro" && m.season == season)
    {
        return Some("novo_campeonato_brasileiro");
    }
    None
}

pub fn team_stats(
    store: &Store,
    team: &str,
    season: Option<i32>,
    competition: Option<&str>,
) -> TeamStats {
    let mut stats = TeamStats {
        team: display_team(team),
        ..Default::default()
    };
    // League sources duplicate each other (Brasileirao_Matches,
    // novo_campeonato_brasileiro, BR-Football Serie A); count each
    // fixture once, keyed by date + canonical teams.
    let preferred = preferred_league_source(store, season, competition);
    let mut seen: std::collections::HashSet<(String, String, String)> =
        std::collections::HashSet::new();
    for m in &store.matches {
        if preferred.is_some_and(|src| m.source != src) {
            continue;
        }
        if let Some(season) = season {
            if m.season != season {
                continue;
            }
        }
        if let Some(comp) = competition {
            if !competition_matches(comp, m) {
                continue;
            }
        }
        if !seen.insert((
            m.date.clone(),
            canonical_team(&m.home_team),
            canonical_team(&m.away_team),
        )) {
            continue;
        }
        let (is_home, gf, ga) = if teams_match(&m.home_team, team) {
            (true, m.home_goal, m.away_goal)
        } else if teams_match(&m.away_team, team) {
            (false, m.away_goal, m.home_goal)
        } else {
            continue;
        };
        stats.played += 1;
        stats.goals_for += gf;
        stats.goals_against += ga;
        let (w, d, l) = if gf > ga {
            (1, 0, 0)
        } else if gf == ga {
            (0, 1, 0)
        } else {
            (0, 0, 1)
        };
        stats.wins += w;
        stats.draws += d;
        stats.losses += l;
        if is_home {
            stats.home_played += 1;
            stats.home_wins += w;
            stats.home_draws += d;
            stats.home_losses += l;
        } else {
            stats.away_played += 1;
            stats.away_wins += w;
            stats.away_draws += d;
            stats.away_losses += l;
        }
    }
    stats
}

/// All teams' stats in one filtered pool (for "best home record", top scorers).
pub fn all_team_stats(
    store: &Store,
    season: Option<i32>,
    competition: Option<&str>,
) -> Vec<TeamStats> {
    let mut by_canon: HashMap<String, TeamStats> = HashMap::new();
    let preferred = preferred_league_source(store, season, competition);
    let mut seen: std::collections::HashSet<(String, String, String)> =
        std::collections::HashSet::new();
    for m in &store.matches {
        if preferred.is_some_and(|src| m.source != src) {
            continue;
        }
        if let Some(season) = season {
            if m.season != season {
                continue;
            }
        }
        if let Some(comp) = competition {
            if !competition_matches(comp, m) {
                continue;
            }
        }
        if !seen.insert((
            m.date.clone(),
            canonical_team(&m.home_team),
            canonical_team(&m.away_team),
        )) {
            continue;
        }
        for (team, gf, ga, is_home) in [
            (&m.home_team, m.home_goal, m.away_goal, true),
            (&m.away_team, m.away_goal, m.home_goal, false),
        ] {
            let canon = canonical_team(team);
            let entry = by_canon.entry(canon).or_insert_with(|| TeamStats {
                team: display_team(team),
                ..Default::default()
            });
            entry.played += 1;
            entry.goals_for += gf;
            entry.goals_against += ga;
            let (w, d, l) = if gf > ga {
                (1, 0, 0)
            } else if gf == ga {
                (0, 1, 0)
            } else {
                (0, 0, 1)
            };
            entry.wins += w;
            entry.draws += d;
            entry.losses += l;
            if is_home {
                entry.home_played += 1;
                entry.home_wins += w;
                entry.home_draws += d;
                entry.home_losses += l;
            } else {
                entry.away_played += 1;
                entry.away_wins += w;
                entry.away_draws += d;
                entry.away_losses += l;
            }
        }
    }
    let mut out: Vec<TeamStats> = by_canon.into_values().collect();
    out.sort_by(|a, b| {
        b.points()
            .cmp(&a.points())
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
    });
    out
}

/// League standings. When `season` is given and both Brasileirão files cover
/// it, only the modern file is used (they duplicate 2012-2019); earlier
/// seasons fall back to the historical file.
pub fn standings(
    store: &Store,
    season: Option<i32>,
    competition: Option<&str>,
) -> (i32, Vec<TeamStats>) {
    let mut pool: Vec<Match> = store
        .matches
        .iter()
        .filter(|m| {
            is_league_brasileirao(m)
                && season.map(|s| m.season == s).unwrap_or(true)
                && competition
                    .map(|c| competition_matches(c, m))
                    .unwrap_or(true)
        })
        .cloned()
        .collect();
    if pool.is_empty() {
        // Fall back to any league match in the latest season.
        let latest = store
            .matches
            .iter()
            .filter(|m| is_league_brasileirao(m))
            .map(|m| m.season)
            .max()
            .unwrap_or(0);
        pool = store
            .matches
            .iter()
            .filter(|m| is_league_brasileirao(m) && m.season == latest)
            .cloned()
            .collect();
        return (latest, all_team_stats_from(&pool));
    }
    if let Some(_season) = season {
        let modern: Vec<Match> = pool
            .iter()
            .filter(|m| m.source == "Brasileirao_Matches")
            .cloned()
            .collect();
        if !modern.is_empty()
            && pool
                .iter()
                .any(|m| m.source == "novo_campeonato_brasileiro")
        {
            pool = modern;
        }
    }
    let season = pool
        .first()
        .map(|m| m.season)
        .unwrap_or(season.unwrap_or(0));
    (season, all_team_stats_from(&pool))
}

fn all_team_stats_from(pool: &[Match]) -> Vec<TeamStats> {
    let mut by_canon: HashMap<String, TeamStats> = HashMap::new();
    for m in pool {
        for (team, gf, ga, is_home) in [
            (&m.home_team, m.home_goal, m.away_goal, true),
            (&m.away_team, m.away_goal, m.home_goal, false),
        ] {
            let entry = by_canon
                .entry(canonical_team(team))
                .or_insert_with(|| TeamStats {
                    team: display_team(team),
                    ..Default::default()
                });
            entry.played += 1;
            entry.goals_for += gf;
            entry.goals_against += ga;
            let (w, d, l) = if gf > ga {
                (1, 0, 0)
            } else if gf == ga {
                (0, 1, 0)
            } else {
                (0, 0, 1)
            };
            entry.wins += w;
            entry.draws += d;
            entry.losses += l;
            if is_home {
                entry.home_played += 1;
                entry.home_wins += w;
                entry.home_draws += d;
                entry.home_losses += l;
            } else {
                entry.away_played += 1;
                entry.away_wins += w;
                entry.away_draws += d;
                entry.away_losses += l;
            }
        }
    }
    let mut out: Vec<TeamStats> = by_canon.into_values().collect();
    out.sort_by(|a, b| {
        b.points()
            .cmp(&a.points())
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
    });
    out
}

#[derive(Debug, Clone, Default)]
pub struct CompetitionStats {
    pub competition: String,
    pub season: Option<i32>,
    pub matches: i32,
    pub total_goals: i32,
    pub home_wins: i32,
    pub away_wins: i32,
    pub draws: i32,
}
impl CompetitionStats {
    pub fn avg_goals(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.total_goals as f64 / self.matches as f64
        }
    }
    pub fn home_win_rate(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.home_wins as f64 / self.matches as f64
        }
    }
    pub fn away_win_rate(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.away_wins as f64 / self.matches as f64
        }
    }
    pub fn draw_rate(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.draws as f64 / self.matches as f64
        }
    }
}

pub fn competition_stats(
    store: &Store,
    competition: Option<&str>,
    season: Option<i32>,
) -> CompetitionStats {
    let mut out = CompetitionStats {
        competition: competition.unwrap_or("all").to_string(),
        season,
        ..Default::default()
    };
    for m in &store.matches {
        if let Some(season) = season {
            if m.season != season {
                continue;
            }
        }
        if let Some(comp) = competition {
            if !competition_matches(comp, m) {
                continue;
            }
        }
        out.matches += 1;
        out.total_goals += m.home_goal + m.away_goal;
        if m.home_goal > m.away_goal {
            out.home_wins += 1;
        } else if m.away_goal > m.home_goal {
            out.away_wins += 1;
        } else {
            out.draws += 1;
        }
    }
    out
}

pub fn biggest_wins(
    store: &Store,
    competition: Option<&str>,
    season: Option<i32>,
    limit: usize,
) -> Vec<Match> {
    let mut out: Vec<Match> = store
        .matches
        .iter()
        .filter(|m| {
            season.map(|s| m.season == s).unwrap_or(true)
                && competition
                    .map(|c| competition_matches(c, m))
                    .unwrap_or(true)
        })
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        let ma = (a.home_goal - a.away_goal).abs();
        let mb = (b.home_goal - b.away_goal).abs();
        mb.cmp(&ma)
            .then((b.home_goal + b.away_goal).cmp(&(a.home_goal + a.away_goal)))
            .then(a.date.cmp(&b.date))
    });
    out.truncate(limit);
    out
}

#[derive(Debug, Default, Clone)]
pub struct PlayerQuery {
    pub name: Option<String>,
    pub nationality: Option<String>,
    pub club: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>, // "forward" | "midfielder" | "defender" | "goalkeeper"
    pub min_overall: Option<i32>,
    pub limit: Option<usize>,
}

pub fn position_in_group(position: &str, group: &str) -> bool {
    match normalize_text(group).as_str() {
        "forward" | "forwards" | "attacker" => matches!(
            position,
            "ST" | "CF" | "LW" | "RW" | "LF" | "RF" | "LS" | "RS"
        ),
        "midfielder" | "midfielders" => matches!(
            position,
            "CAM"
                | "LAM"
                | "RAM"
                | "CM"
                | "LCM"
                | "RCM"
                | "LM"
                | "RM"
                | "CDM"
                | "LDM"
                | "RDM"
                | "DM"
        ),
        "defender" | "defenders" => matches!(
            position,
            "CB" | "LCB" | "RCB" | "LB" | "RB" | "LWB" | "RWB" | "DF"
        ),
        "goalkeeper" | "goalkeepers" | "gk" => position == "GK",
        _ => false,
    }
}

pub fn search_players(store: &Store, q: &PlayerQuery) -> Vec<Player> {
    let mut out: Vec<Player> = store
        .players
        .iter()
        .filter(|p| {
            if let Some(name) = &q.name {
                let nn = normalize_text(name);
                let pn = normalize_text(&p.name);
                if !(pn.contains(&nn) || nn.contains(&pn)) {
                    return false;
                }
            }
            if let Some(nat) = &q.nationality {
                if normalize_text(&p.nationality) != normalize_text(nat) {
                    return false;
                }
            }
            if let Some(club) = &q.club {
                if !normalize_text(&p.club).contains(&normalize_text(club)) {
                    return false;
                }
            }
            if let Some(pos) = &q.position {
                if normalize_text(&p.position) != normalize_text(pos) {
                    return false;
                }
            }
            if let Some(group) = &q.position_group {
                if !position_in_group(&p.position, group) {
                    return false;
                }
            }
            if let Some(min) = q.min_overall {
                if p.overall.unwrap_or(0) < min {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    // Highest-rated first; deterministic tie-break on name.
    out.sort_by(|a, b| {
        b.overall
            .unwrap_or(0)
            .cmp(&a.overall.unwrap_or(0))
            .then(a.name.cmp(&b.name))
    });
    if let Some(limit) = q.limit {
        out.truncate(limit);
    }
    out
}

pub fn competitions_played_by(store: &Store, team: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for m in &store.matches {
        if match_involves(m, team) && !seen.iter().any(|c| *c == m.competition) {
            seen.push(m.competition.clone());
        }
    }
    seen
}

pub fn dataset_info(store: &Store) -> String {
    let mut lines = vec![
        "Brazilian Soccer MCP Server - dataset summary".to_string(),
        format!(
            "Total matches: {} across {} files",
            store.matches.len(),
            store.files_loaded.len()
        ),
        format!("Total players: {}", store.players.len()),
    ];
    for source in &store.files_loaded {
        lines.push(format!(
            "- {}: {} matches",
            source,
            store.count_by_source(source)
        ));
    }
    lines.push(format!("- fifa_data.csv: {} players", store.players.len()));
    lines.push(format!(
        "Seasons in match data: {}-{}",
        store.matches.iter().map(|m| m.season).min().unwrap_or(0),
        store.matches.iter().map(|m| m.season).max().unwrap_or(0)
    ));
    lines.push(format!(
        "Distinct canonical teams: {}",
        distinct_teams(&store.matches).len()
    ));
    lines.join("\n")
}

// ---------- JSON / text rendering ----------

pub fn match_to_json(m: &Match) -> Value {
    json::obj(vec![
        ("date", json::s(&m.date)),
        ("datetime", json::s(&m.datetime)),
        ("home_team", json::s(&m.home_team)),
        ("away_team", json::s(&m.away_team)),
        ("home_goal", json::i(m.home_goal as i64)),
        ("away_goal", json::i(m.away_goal as i64)),
        ("season", json::i(m.season as i64)),
        ("competition", json::s(&m.competition)),
        ("source", json::s(&m.source)),
        (
            "round",
            m.round.map(|r| json::i(r as i64)).unwrap_or(Value::Null),
        ),
        ("stage", m.stage.clone().map(json::s).unwrap_or(Value::Null)),
        (
            "stadium",
            m.stadium.clone().map(json::s).unwrap_or(Value::Null),
        ),
    ])
}

pub fn player_to_json(p: &Player) -> Value {
    json::obj(vec![
        ("id", json::i(p.id)),
        ("name", json::s(&p.name)),
        (
            "age",
            p.age.map(|v| json::i(v as i64)).unwrap_or(Value::Null),
        ),
        ("nationality", json::s(&p.nationality)),
        (
            "overall",
            p.overall.map(|v| json::i(v as i64)).unwrap_or(Value::Null),
        ),
        (
            "potential",
            p.potential
                .map(|v| json::i(v as i64))
                .unwrap_or(Value::Null),
        ),
        ("club", json::s(&p.club)),
        ("position", json::s(&p.position)),
        (
            "jersey_number",
            p.jersey.map(|v| json::i(v as i64)).unwrap_or(Value::Null),
        ),
    ])
}

pub fn stats_to_json(s: &TeamStats) -> Value {
    json::obj(vec![
        ("team", json::s(&s.team)),
        ("played", json::i(s.played as i64)),
        ("wins", json::i(s.wins as i64)),
        ("draws", json::i(s.draws as i64)),
        ("losses", json::i(s.losses as i64)),
        ("goals_for", json::i(s.goals_for as i64)),
        ("goals_against", json::i(s.goals_against as i64)),
        ("points", json::i(s.points() as i64)),
        ("win_rate", json::f(s.win_rate())),
        (
            "home",
            json::obj(vec![
                ("played", json::i(s.home_played as i64)),
                ("wins", json::i(s.home_wins as i64)),
                ("draws", json::i(s.home_draws as i64)),
                ("losses", json::i(s.home_losses as i64)),
            ]),
        ),
        (
            "away",
            json::obj(vec![
                ("played", json::i(s.away_played as i64)),
                ("wins", json::i(s.away_wins as i64)),
                ("draws", json::i(s.away_draws as i64)),
                ("losses", json::i(s.away_losses as i64)),
            ]),
        ),
    ])
}

pub fn format_match(m: &Match) -> String {
    let mut line = format!(
        "{}: {} {}-{} {} ({})",
        if m.date.is_empty() {
            &m.datetime
        } else {
            &m.date
        },
        m.home_team,
        m.home_goal,
        m.away_goal,
        m.away_team,
        m.competition
    );
    if let Some(r) = m.round {
        line.push_str(&format!(" Round {}", r));
    }
    if let Some(s) = &m.stage {
        line.push_str(&format!(" [{}]", s));
    }
    line
}

pub fn format_matches(title: &str, matches: &[Match]) -> String {
    let mut out = format!("{}\n", title);
    if matches.is_empty() {
        out.push_str("No matches found.\n");
        return out;
    }
    for m in matches {
        out.push_str(&format!("- {}\n", format_match(m)));
    }
    out
}

pub fn format_stats(title: &str, s: &TeamStats, venue: Option<&str>) -> String {
    let mut out = format!("{}\n", title);
    match venue {
        Some("home") => out.push_str(&format!("- Home: {} matches, {}W {}D {}L, {:.1}% win rate\n", s.home_played, s.home_wins, s.home_draws, s.home_losses, s.home_win_rate() * 100.0)),
        Some("away") => out.push_str(&format!("- Away: {} matches, {}W {}D {}L, {:.1}% win rate\n", s.away_played, s.away_wins, s.away_draws, s.away_losses, s.away_win_rate() * 100.0)),
        _ => out.push_str(&format!("- Matches: {}\n- Wins: {}, Draws: {}, Losses: {}\n- Goals For: {}, Goals Against: {}\n- Points: {}\n- Win rate: {:.1}%\n- Home: {}W {}D {}L | Away: {}W {}D {}L\n", s.played, s.wins, s.draws, s.losses, s.goals_for, s.goals_against, s.points(), s.win_rate() * 100.0, s.home_wins, s.home_draws, s.home_losses, s.away_wins, s.away_draws, s.away_losses)),
    }
    out
}

pub fn format_standings(season: i32, competition: &str, rows: &[TeamStats]) -> String {
    let mut out = format!(
        "{} {} Final Standings (calculated from matches):\n",
        season, competition
    );
    for (idx, r) in rows.iter().enumerate() {
        let suffix = if idx == 0 { " - Champion" } else { "" };
        out.push_str(&format!(
            "{}. {} - {} pts ({}W, {}D, {}L) - GF {} GA {}{}\n",
            idx + 1,
            r.team,
            r.points(),
            r.wins,
            r.draws,
            r.losses,
            r.goals_for,
            r.goals_against,
            suffix
        ));
    }
    out
}

pub fn format_h2h(h: &HeadToHead) -> String {
    let mut out = format!(
        "Head-to-head: {} vs {}\n",
        display_team(&h.team_a),
        display_team(&h.team_b)
    );
    out.push_str(&format!(
        "Matches: {}\n{} wins: {}, {} wins: {}, draws: {}\nGoals: {}-{} ({} vs {})\n",
        h.total(),
        display_team(&h.team_a),
        h.a_wins,
        display_team(&h.team_b),
        h.b_wins,
        h.draws,
        h.a_goals,
        h.b_goals,
        display_team(&h.team_a),
        display_team(&h.team_b)
    ));
    for m in &h.matches {
        out.push_str(&format!("- {}\n", format_match(m)));
    }
    out
}

pub fn format_players(title: &str, players: &[Player]) -> String {
    let mut out = format!("{}\n", title);
    if players.is_empty() {
        out.push_str("No players found.\n");
        return out;
    }
    for (idx, p) in players.iter().enumerate() {
        out.push_str(&format!(
            "{}. {} - Overall: {}, Position: {}, Club: {}, Nationality: {}\n",
            idx + 1,
            p.name,
            p.overall.unwrap_or(0),
            p.position,
            p.club,
            p.nationality
        ));
    }
    out
}

pub fn format_competition_stats(s: &CompetitionStats) -> String {
    format!("Competition stats: {} {}\n- Matches: {}\n- Total goals: {} (avg {:.2} per match)\n- Home wins: {} ({:.1}%)\n- Away wins: {} ({:.1}%)\n- Draws: {} ({:.1}%)\n",
        s.competition, s.season.map(|y| y.to_string()).unwrap_or_else(|| "all seasons".to_string()),
        s.matches, s.total_goals, s.avg_goals(), s.home_wins, s.home_win_rate() * 100.0,
        s.away_wins, s.away_win_rate() * 100.0, s.draws, s.draw_rate() * 100.0)
}
