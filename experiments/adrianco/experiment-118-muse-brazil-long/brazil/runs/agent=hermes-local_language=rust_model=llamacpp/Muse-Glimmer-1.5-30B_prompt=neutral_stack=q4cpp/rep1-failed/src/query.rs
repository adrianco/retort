//! Domain queries over a loaded `Store`: match search, head-to-head,
//! team stats, standings, player search, competition aggregates, and a
//! small natural-language `answer_question` heuristic used by the `query`
//! tool so an LLM client can ask in plain English.

use crate::model::{Match, Player, Store};
use crate::normalize::{
    canonical_team, competition_matches, normalize_text, parse_date, team_matches, Date,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

pub fn opt_int(v: &serde_json::Value) -> Option<i32> {
    match v {
        serde_json::Value::Number(n) => n.as_i64().map(|x| x as i32),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}
pub fn opt_str<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
}

#[derive(Clone, Copy, Default, Debug, Serialize)]
pub struct TeamStats {
    pub played: i64,
    pub wins: i64,
    pub draws: i64,
    pub losses: i64,
    pub goals_for: i64,
    pub goals_against: i64,
    pub home_played: i64,
    pub home_wins: i64,
    pub home_draws: i64,
    pub home_losses: i64,
    pub away_played: i64,
    pub away_wins: i64,
    pub away_draws: i64,
    pub away_losses: i64,
}
impl TeamStats {
    pub fn points(&self) -> i64 {
        self.wins * 3 + self.draws
    }
    pub fn win_rate(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            self.wins as f64 / self.played as f64 * 100.0
        }
    }
    pub fn goal_difference(&self) -> i64 {
        self.goals_for - self.goals_against
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CompetitionSummary {
    pub competition: String,
    pub season: Option<i32>,
    pub matches: usize,
    pub total_goals: i64,
    pub average_goals_per_match: f64,
    pub home_wins: i64,
    pub draws: i64,
    pub away_wins: i64,
    pub home_win_rate: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct StandingRow {
    pub position: usize,
    pub team: String,
    pub played: i64,
    pub wins: i64,
    pub draws: i64,
    pub losses: i64,
    pub goals_for: i64,
    pub goals_against: i64,
    pub goal_difference: i64,
    pub points: i64,
}

pub struct Filters<'a> {
    pub team: Option<&'a str>,
    pub team2: Option<&'a str>,
    pub competition: Option<&'a str>,
    pub season: Option<i32>,
    pub date_from: Option<Date>,
    pub date_to: Option<Date>,
}

fn match_filter(m: &Match, f: &Filters) -> bool {
    if let Some(t) = f.team {
        if !team_matches(t, &m.home_team) && !team_matches(t, &m.away_team) {
            return false;
        }
    }
    if let Some(t) = f.team2 {
        // both teams must appear (either orientation)
        let either = (team_matches(t, &m.home_team)
            && team_matches(f.team.unwrap_or(""), &m.away_team))
            || (team_matches(t, &m.away_team) && team_matches(f.team.unwrap_or(""), &m.home_team));
        if !either {
            return false;
        }
    }
    if let Some(c) = f.competition {
        if !competition_matches(c, &m.competition) {
            return false;
        }
    }
    if let Some(s) = f.season {
        if m.season != s {
            return false;
        }
    }
    if let Some(d) = f.date_from {
        if m.date < d {
            return false;
        }
    }
    if let Some(d) = f.date_to {
        if m.date > d {
            return false;
        }
    }
    true
}

impl Store {
    pub fn search_matches(&self, f: &Filters) -> Vec<&Match> {
        self.matches.iter().filter(|m| match_filter(m, f)).collect()
    }

    pub fn head_to_head(
        &self,
        a: &str,
        b: &str,
        competition: Option<&str>,
        season: Option<i32>,
    ) -> Vec<&Match> {
        let f = Filters {
            team: Some(a),
            team2: Some(b),
            competition,
            season,
            date_from: None,
            date_to: None,
        };
        self.search_matches(&f)
    }

    pub fn team_stats(
        &self,
        team: &str,
        season: Option<i32>,
        competition: Option<&str>,
        home_only: bool,
        away_only: bool,
    ) -> TeamStats {
        let mut st = TeamStats::default();
        for m in &self.matches {
            if season.is_some_and(|s| m.season != s) {
                continue;
            }
            if let Some(c) = competition {
                if !competition_matches(c, &m.competition) {
                    continue;
                }
            }
            let is_home = team_matches(team, &m.home_team);
            let is_away = team_matches(team, &m.away_team);
            if home_only && !is_home {
                continue;
            }
            if away_only && !is_away {
                continue;
            }
            if is_home {
                st.played += 1;
                st.home_played += 1;
                st.goals_for += m.home_goals;
                st.goals_against += m.away_goals;
                match m.winner() {
                    "home" => {
                        st.wins += 1;
                        st.home_wins += 1;
                    }
                    "draw" => {
                        st.draws += 1;
                        st.home_draws += 1;
                    }
                    _ => {
                        st.losses += 1;
                        st.home_losses += 1;
                    }
                }
            } else if is_away {
                st.played += 1;
                st.away_played += 1;
                st.goals_for += m.away_goals;
                st.goals_against += m.home_goals;
                match m.winner() {
                    "away" => {
                        st.wins += 1;
                        st.away_wins += 1;
                    }
                    "draw" => {
                        st.draws += 1;
                        st.away_draws += 1;
                    }
                    _ => {
                        st.losses += 1;
                        st.away_losses += 1;
                    }
                }
            }
        }
        st
    }

    pub fn standings(&self, season: i32, competition: Option<&str>) -> Vec<StandingRow> {
        // Key by canonical team so "Palmeiras-SP" and "Palmeiras" merge.
        let mut table: BTreeMap<String, (String, TeamStats)> = BTreeMap::new();
        for m in &self.matches {
            if m.season != season {
                continue;
            }
            if let Some(c) = competition {
                if !competition_matches(c, &m.competition) {
                    continue;
                }
            }
            for (key, display, gf, ga, won, drawn) in [
                (
                    m.home_key.clone(),
                    m.home_team.clone(),
                    m.home_goals,
                    m.away_goals,
                    m.home_goals > m.away_goals,
                    m.home_goals == m.away_goals,
                ),
                (
                    m.away_key.clone(),
                    m.away_team.clone(),
                    m.away_goals,
                    m.home_goals,
                    m.away_goals > m.home_goals,
                    m.away_goals == m.home_goals,
                ),
            ] {
                let e = table
                    .entry(key)
                    .or_insert_with(|| (display, TeamStats::default()));
                e.1.played += 1;
                e.1.goals_for += gf;
                e.1.goals_against += ga;
                if won {
                    e.1.wins += 1;
                } else if drawn {
                    e.1.draws += 1;
                } else {
                    e.1.losses += 1;
                }
            }
        }
        let mut rows: Vec<StandingRow> = table
            .into_values()
            .map(|(team, s)| StandingRow {
                position: 0,
                team,
                played: s.played,
                wins: s.wins,
                draws: s.draws,
                losses: s.losses,
                goals_for: s.goals_for,
                goals_against: s.goals_against,
                goal_difference: s.goal_difference(),
                points: s.points(),
            })
            .collect();
        rows.sort_by(|a, b| {
            b.points
                .cmp(&a.points)
                .then(b.wins.cmp(&a.wins))
                .then(b.goal_difference.cmp(&a.goal_difference))
                .then(b.goals_for.cmp(&a.goals_for))
                .then(a.team.to_lowercase().cmp(&b.team.to_lowercase()))
        });
        for (i, r) in rows.iter_mut().enumerate() {
            r.position = i + 1;
        }
        rows
    }

    pub fn search_players(
        &self,
        name: Option<&str>,
        nationality: Option<&str>,
        club: Option<&str>,
        position: Option<&str>,
        min_overall: Option<i64>,
        max_overall: Option<i64>,
    ) -> Vec<&Player> {
        self.players
            .iter()
            .filter(|p| {
                if let Some(n) = name {
                    if !normalize_text(&p.name).contains(&normalize_text(n)) {
                        return false;
                    }
                }
                if let Some(n) = nationality {
                    if !normalize_text(&p.nationality).eq_ignore_ascii_case(&normalize_text(n)) {
                        return false;
                    }
                }
                if let Some(c) = club {
                    if !normalize_text(&p.club).contains(&normalize_text(c))
                        && !team_matches(c, &p.club)
                    {
                        return false;
                    }
                }
                if let Some(pos) = position {
                    if !p.position.eq_ignore_ascii_case(pos) {
                        return false;
                    }
                }
                if let Some(m) = min_overall {
                    if p.overall.unwrap_or(0) < m {
                        return false;
                    }
                }
                if let Some(m) = max_overall {
                    if p.overall.unwrap_or(0) > m {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Top players by Overall. `group`: GK / DEF / MID / FWD, or None.
    pub fn top_players(
        &self,
        nationality: Option<&str>,
        club: Option<&str>,
        group: Option<&str>,
        limit: usize,
    ) -> Vec<&Player> {
        let mut v: Vec<&Player> = self
            .search_players(None, nationality, club, None, None, None)
            .into_iter()
            .filter(|p| {
                if let Some(g) = group {
                    let pos = p.position.to_uppercase();
                    let ok = match g.to_uppercase().as_str() {
                        "GK" => pos == "GK",
                        "DEF" => matches!(
                            pos.as_str(),
                            "LB" | "LCB" | "CB" | "RCB" | "RB" | "LWB" | "RWB"
                        ),
                        "MID" => matches!(
                            pos.as_str(),
                            "CDM"
                                | "LDM"
                                | "RDM"
                                | "CM"
                                | "LCM"
                                | "RCM"
                                | "CAM"
                                | "LAM"
                                | "RAM"
                                | "LM"
                                | "RM"
                        ),
                        "FWD" => matches!(
                            pos.as_str(),
                            "LW" | "LF" | "CF" | "RF" | "RW" | "ST" | "LS" | "RS"
                        ),
                        _ => true,
                    };
                    if !ok {
                        return false;
                    }
                }
                true
            })
            .collect();
        v.sort_by(|a, b| {
            b.overall
                .unwrap_or(0)
                .cmp(&a.overall.unwrap_or(0))
                .then(a.name.cmp(&b.name))
        });
        v.truncate(limit);
        v
    }

    pub fn biggest_wins(&self, competition: Option<&str>, limit: usize) -> Vec<&Match> {
        let mut v: Vec<&Match> = self
            .matches
            .iter()
            .filter(|m| competition.is_none_or(|c| competition_matches(c, &m.competition)))
            .collect();
        v.sort_by(|a, b| {
            b.margin()
                .cmp(&a.margin())
                .then(b.total_goals().cmp(&a.total_goals()))
                .then(a.date.cmp(&b.date))
        });
        v.truncate(limit);
        v
    }

    pub fn competition_summary(
        &self,
        competition: Option<&str>,
        season: Option<i32>,
    ) -> Vec<CompetitionSummary> {
        let mut by_comp: BTreeMap<String, Vec<&Match>> = BTreeMap::new();
        for m in &self.matches {
            if season.is_some_and(|s| m.season != s) {
                continue;
            }
            if let Some(c) = competition {
                if !competition_matches(c, &m.competition) {
                    continue;
                }
            }
            by_comp.entry(m.competition.clone()).or_default().push(m);
        }
        by_comp
            .into_iter()
            .map(|(competition, ms)| {
                let total: i64 = ms.iter().map(|m| m.total_goals()).sum();
                let home_wins = ms.iter().filter(|m| m.winner() == "home").count() as i64;
                let draws = ms.iter().filter(|m| m.winner() == "draw").count() as i64;
                CompetitionSummary {
                    matches: ms.len(),
                    total_goals: total,
                    average_goals_per_match: if ms.is_empty() {
                        0.0
                    } else {
                        total as f64 / ms.len() as f64
                    },
                    home_wins,
                    draws,
                    away_wins: ms.len() as i64 - home_wins - draws,
                    home_win_rate: if ms.is_empty() {
                        0.0
                    } else {
                        home_wins as f64 / ms.len() as f64 * 100.0
                    },
                    competition,
                    season,
                }
            })
            .collect()
    }

    /// Display names of every distinct team (canonical key -> most common raw form).
    pub fn known_teams(&self) -> Vec<String> {
        let mut counts: HashMap<String, HashMap<String, usize>> = HashMap::new();
        for m in &self.matches {
            *counts
                .entry(m.home_key.clone())
                .or_default()
                .entry(m.home_team.clone())
                .or_insert(0) += 1;
            *counts
                .entry(m.away_key.clone())
                .or_default()
                .entry(m.away_team.clone())
                .or_insert(0) += 1;
        }
        let mut names: Vec<String> = counts
            .into_values()
            .map(|mut forms| {
                forms
                    .into_iter()
                    .max_by_key(|(_, n)| *n)
                    .map(|(n, _)| n)
                    .unwrap()
            })
            .collect();
        names.sort();
        names
    }
}

// ---- natural-language handling -------------------------------------------

pub const RIVALS: &[(&str, &str)] = &[
    ("flamengo", "fluminense"),
    ("palmeiras", "sao paulo"),
    ("corinthians", "palmeiras"),
    ("gremio", "internacional"),
    ("atletico mineiro", "cruzeiro"),
    ("flamengo", "vasco"),
    ("botafogo", "fluminense"),
    ("santos", "palmeiras"),
];

fn first_season(q: &str) -> Option<i32> {
    q.split(|c: char| !c.is_ascii_digit())
        .filter(|t| t.len() == 4)
        .filter_map(|t| t.parse::<i32>().ok())
        .find(|y| (2000..=2030).contains(y))
}
fn first_date(q: &str) -> Option<Date> {
    // ISO or DD/MM/YYYY token inside the question.
    for tok in q.split_whitespace() {
        if let Some(d) = parse_date(tok.trim_matches(|c| c == ',' || c == '.' || c == '?')) {
            return Some(d);
        }
    }
    None
}

impl Store {
    /// Answer a free-text question heuristically. Returns (text, structured).
    /// Covers the sample questions in TASK.md: head-to-head, last match,
    /// team stats / home record, standings / champion, top players, players
    /// by club / nationality, biggest wins, averages, derbies, competitions
    /// a team played in, and season comparisons.
    pub fn answer_question(&self, question: &str) -> (String, serde_json::Value) {
        let q = normalize_text(question);
        let season = first_season(&q);
        let teams = self.known_teams();
        // Find mentioned teams (longest canonical names first to avoid
        // e.g. "sao paulo" being shadowed by a shorter substring match).
        let mut mentioned: Vec<String> = Vec::new();
        let mut candidates: Vec<(String, String)> = teams
            .iter()
            .map(|raw| (canonical_team(raw), raw.clone()))
            .collect();
        candidates.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        let mut used_spans: Vec<(usize, usize)> = Vec::new();
        for (canon, raw) in candidates {
            if canon.len() < 3 {
                continue;
            }
            if let Some(pos) = q.find(&canon) {
                if !used_spans
                    .iter()
                    .any(|(s, e)| pos < *e && pos + canon.len() > *s)
                {
                    used_spans.push((pos, pos + canon.len()));
                    mentioned.push(raw);
                }
            }
        }
        let has = |needle: &str| q.contains(needle);

        let structured = |text: &str, extra: serde_json::Value| (text.to_string(), extra);

        // Head-to-head / last match between two teams.
        if mentioned.len() >= 2
            && (has("head-to-head")
                || has("head to head")
                || has("vs")
                || has("versus")
                || has("last play")
                || has("last match")
                || has("played")
                || has("compare")
                || has("derby"))
        {
            let (a, b) = (mentioned[0].clone(), mentioned[1].clone());
            let mut ms = self.head_to_head(&a, &b, None, season);
            if has("last") || has("most recent") {
                ms.sort_by(|x, y| y.date.cmp(&x.date));
                if let Some(m) = ms.first() {
                    return structured(
                        &format!(
                            "{} last played {} on {}: {} {}-{} {} ({})",
                            a,
                            b,
                            m.date.iso(),
                            m.home_team,
                            m.home_goals,
                            m.away_goals,
                            m.away_team,
                            m.competition
                        ),
                        serde_json::json!({"match": m}),
                    );
                }
            }
            let wins_a = ms
                .iter()
                .filter(|m| {
                    (team_matches(&a, &m.home_team) && m.home_goals > m.away_goals)
                        || (team_matches(&a, &m.away_team) && m.away_goals > m.home_goals)
                })
                .count();
            let wins_b = ms
                .iter()
                .filter(|m| {
                    (team_matches(&b, &m.home_team) && m.home_goals > m.away_goals)
                        || (team_matches(&b, &m.away_team) && m.away_goals > m.home_goals)
                })
                .count();
            let draws = ms.len() - wins_a - wins_b;
            let mut text = format!("{a} vs {b} head-to-head in dataset: {a} {wins_a} wins, {b} {wins_b} wins, {draws} draws ({}) matches.\n",
                ms.len());
            for m in ms.iter().take(10) {
                text.push_str(&format!("- {}\n", m.display()));
            }
            if ms.len() > 10 {
                text.push_str(&format!("... and {} more matches.", ms.len() - 10));
            }
            return (
                text,
                serde_json::json!({"team_a": a, "team_b": b, "team_a_wins": wins_a, "team_b_wins": wins_b, "draws": draws, "matches": ms}),
            );
        }

        // Standings / champion.
        if (has("standings")
            || has("won the")
            || has("champion")
            || has("league table")
            || has("who won"))
            && season.is_some()
        {
            let comp = if has("libertadores") {
                Some("Copa Libertadores")
            } else if has("copa do brasil") {
                Some("Copa do Brasil")
            } else {
                Some("Brasileirão")
            };
            let rows = self.standings(season.unwrap(), comp);
            if rows.is_empty() {
                return structured(
                    &format!(
                        "No matches found for season {} in {:?}",
                        season.unwrap(),
                        comp
                    ),
                    serde_json::json!({"season": season, "competition": comp, "standings": []}),
                );
            }
            let mut text = format!(
                "{} {} standings (calculated from matches):\n",
                season.unwrap(),
                comp.unwrap_or("")
            );
            for r in rows.iter().take(10) {
                text.push_str(&format!(
                    "{}. {} - {} pts ({}W, {}D, {}L) GD {:+}\n",
                    r.position, r.team, r.points, r.wins, r.draws, r.losses, r.goal_difference
                ));
            }
            if let Some(top) = rows.first() {
                text.push_str(&format!("Champion: {} ({} pts).", top.team, top.points));
            }
            return (
                text,
                serde_json::json!({"season": season, "competition": comp, "standings": rows}),
            );
        }

        // Team stats / home record / goals.
        if mentioned.len() == 1
            && (has("home record")
                || has("record")
                || has("statistics")
                || has("stats")
                || has("goals")
                || has("performance")
                || has("scored the most"))
        {
            let team = mentioned[0].clone();
            let home_only = has("home");
            let st = self.team_stats(&team, season, None, home_only, false);
            let mut text = format!("{} {} record{}:\n- Matches: {}\n- Wins: {}, Draws: {}, Losses: {}\n- Goals For: {}, Goals Against: {}\n- Win rate: {:.1}%",
                team, season.map(|s| s.to_string()).unwrap_or_else(|| "all seasons".into()),
                if home_only { " (home)" } else { "" }, st.played, st.wins, st.draws, st.losses, st.goals_for, st.goals_against, st.win_rate());
            if !home_only {
                text.push_str(&format!(
                    "\nHome: {}P {}W {}D {}L | Away: {}P {}W {}D {}L",
                    st.home_played,
                    st.home_wins,
                    st.home_draws,
                    st.home_losses,
                    st.away_played,
                    st.away_wins,
                    st.away_draws,
                    st.away_losses
                ));
            }
            return (
                text,
                serde_json::json!({"team": team, "season": season, "home_only": home_only, "stats": st}),
            );
        }

        // Players.
        if has("highest") || has("top") || has("best") || has("rated") || has("players") {
            // club filter: prefer a mentioned team, else a known club string.
            let mut club: Option<String> = mentioned.first().cloned();
            if club.is_none() {
                for p in &self.players {
                    let cn = normalize_text(&p.club);
                    if !cn.is_empty() && q.contains(&cn) {
                        club = Some(p.club.clone());
                        break;
                    }
                }
            }
            let nationality = if has("brazilian") {
                Some("Brazil")
            } else {
                None
            };
            let group = if has("forward") || has("forwards") || has("striker") {
                Some("FWD")
            } else if has("goalkeeper") || has("goalkeepers") {
                Some("GK")
            } else if has("defender") || has("defenders") {
                Some("DEF")
            } else if has("midfielder") || has("midfielders") {
                Some("MID")
            } else {
                None
            };
            let mut top = self.top_players(nationality, club.as_deref(), group, 10);
            let mut note = String::new();
            if top.is_empty() {
                if let Some(c) = &club {
                    note = format!(
                        "No players for {c} in the FIFA data; showing top rated instead:\n"
                    );
                    top = self.top_players(nationality, None, group, 10);
                }
            }
            if top.is_empty() {
                return structured(
                    "No players matched that query.",
                    serde_json::json!({"players": []}),
                );
            }
            let mut text = note;
            for p in &top {
                text.push_str(&format!(
                    "{} - Overall: {}, Position: {}, Club: {}, Nationality: {}\n",
                    p.name,
                    p.overall.unwrap_or(0),
                    p.position,
                    p.club,
                    p.nationality
                ));
            }
            return (text, serde_json::json!({"players": top}));
        }
        if has("who is") || has("tell me about") {
            if let Some(name) = question
                .split_whitespace()
                .skip_while(|w| !w.starts_with(|c: char| c.is_uppercase()))
                .next()
            {
                let found = self.search_players(
                    Some(name.trim_matches(|c| c == ',' || c == '?')),
                    None,
                    None,
                    None,
                    None,
                    None,
                );
                if !found.is_empty() {
                    let p = &found[0];
                    return structured(&format!("{}: Overall {}, Potential {}, Age {}, Nationality {}, Club {}, Position {}, Jersey #{}, Foot: {}",
                    p.name, p.overall.unwrap_or(0), p.potential.unwrap_or(0), p.age.unwrap_or(0), p.nationality, p.club, p.position,
                    p.jersey_number.unwrap_or(0), p.preferred_foot),
                    serde_json::json!({"player": p}));
                }
            }
        }

        // Biggest wins / averages / best home or away record.
        if has("biggest") {
            let wins = self.biggest_wins(None, 10);
            let text = wins
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{}. {}", i + 1, m.display()))
                .collect::<Vec<_>>()
                .join("\n");
            return (text, serde_json::json!({"biggest_wins": wins}));
        }
        if has("average goals") || has("goals per match") {
            let sums = self.competition_summary(None, season);
            let text = sums
                .iter()
                .map(|s| {
                    format!(
                        "{} ({}): {:.2} goals/match over {} matches",
                        s.competition,
                        s.season.map(|y| y.to_string()).unwrap_or_default(),
                        s.average_goals_per_match,
                        s.matches
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            return (text, serde_json::json!({"competition_summaries": sums}));
        }
        if has("best home") || has("best away") {
            let away = has("away");
            let mut scored: Vec<(String, TeamStats)> = Vec::new();
            let mut seen_keys = std::collections::HashSet::new();
            for m in &self.matches {
                let (raw, key) = if away {
                    (&m.away_team, &m.away_key)
                } else {
                    (&m.home_team, &m.home_key)
                };
                if seen_keys.insert(key.clone()) {
                    scored.push((raw.clone(), self.team_stats(raw, season, None, !away, away)));
                }
            }
            scored.sort_by(|a, b| {
                b.1.win_rate()
                    .partial_cmp(&a.1.win_rate())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let text = scored
                .iter()
                .take(5)
                .map(|(t, s)| {
                    format!(
                        "{}: {:.1}% win rate ({}W {}D {}L)",
                        t,
                        s.win_rate(),
                        if away { s.away_wins } else { s.home_wins },
                        if away { s.away_draws } else { s.home_draws },
                        if away { s.away_losses } else { s.home_losses }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            return (
                text,
                serde_json::json!({"teams": scored.iter().map(|(t, s)| serde_json::json!({"team": t, "stats": s})).collect::<Vec<_>>()}),
            );
        }

        // Derbies.
        if has("derby") || has("derbies") {
            let rival_keys: Vec<(&str, &str)> = RIVALS.to_vec();
            let mut ms: Vec<&Match> = self
                .matches
                .iter()
                .filter(|m| {
                    rival_keys.iter().any(|(a, b)| {
                        (m.home_key == *a && m.away_key == *b)
                            || (m.home_key == *b && m.away_key == *a)
                    })
                })
                .filter(|m| season.is_none_or(|s| m.season == s))
                .collect();
            ms.sort_by(|a, b| a.date.cmp(&b.date));
            let text = ms
                .iter()
                .take(20)
                .map(|m| m.display())
                .collect::<Vec<_>>()
                .join("\n");
            return (
                format!(
                    "Derby matches{}: {}\n{}",
                    season.map(|s| format!(" in {s}")).unwrap_or_default(),
                    ms.len(),
                    text
                ),
                serde_json::json!({"derbies": ms}),
            );
        }

        // Finals (Libertadores records a `final` stage; the Copa files use
        // numeric rounds, so report that honestly instead of guessing).
        if has("final") {
            let comp_name = if has("libertadores") {
                Some("Copa Libertadores")
            } else if has("copa do brasil") {
                Some("Copa do Brasil")
            } else {
                None
            };
            let mut finals: Vec<&Match> = self
                .matches
                .iter()
                .filter(|m| {
                    m.stage
                        .as_deref()
                        .map(|s| s.eq_ignore_ascii_case("final"))
                        .unwrap_or(false)
                })
                .filter(|m| comp_name.is_none_or(|c| competition_matches(c, &m.competition)))
                .filter(|m| season.is_none_or(|s| m.season == s))
                .collect();
            finals.sort_by(|a, b| a.date.cmp(&b.date));
            let text = finals
                .iter()
                .map(|m| m.display())
                .collect::<Vec<_>>()
                .join("\n");
            let label = comp_name.unwrap_or("all competitions");
            return (
                if finals.is_empty() {
                    format!("No final-stage matches recorded for {label} in the provided datasets (the Copa do Brasil files use numeric rounds, not a final stage).")
                } else {
                    format!("Finals ({label}):\n{text}")
                },
                serde_json::json!({"finals": finals}),
            );
        }

        // Matches for one team (optionally with a date bound).
        if mentioned.len() == 1 {
            let team = mentioned[0].clone();
            let f = Filters {
                team: Some(&team),
                team2: None,
                competition: if has("libertadores") {
                    Some("Copa Libertadores")
                } else if has("copa do brasil") {
                    Some("Copa do Brasil")
                } else {
                    None
                },
                season,
                date_from: None,
                date_to: None,
            };
            let mut ms = self.search_matches(&f);
            if let Some(d) = first_date(question) {
                ms.retain(|m| m.date <= d);
                ms.sort_by(|a, b| b.date.cmp(&a.date));
            }
            let text = ms
                .iter()
                .take(10)
                .map(|m| m.display())
                .collect::<Vec<_>>()
                .join("\n");
            return (
                format!("{}: {} matches found.\n{text}", team, ms.len()),
                serde_json::json!({"team": team, "matches": ms}),
            );
        }

        (format!("I could not confidently parse that question. Try e.g. \"Flamengo vs Fluminense\", \"Who won the 2019 Brasileirão?\", \"Top Brazilian players\", or \"What is the average goals per match?\""),
            serde_json::json!({"error": "unparsed_question", "question": question}))
    }
}
