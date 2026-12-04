//! MCP tool surface: JSON Schema definitions, argument validation, and text rendering
//! of query results. Each tool maps onto one or more functions in `query`.

use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::data::{Dataset, Match, BRASILEIRAO_A};
use crate::dates::Date;
use crate::query::{self, MatchFilter, Metric, PlayerFilter, Scope, Venue};
use crate::QueryError;

const MAX_MATCH_RESULTS: usize = 200;
const DEFAULT_MATCH_RESULTS: usize = 20;
const MAX_PLAYER_RESULTS: usize = 100;
const DEFAULT_PLAYER_RESULTS: usize = 10;
const MIN_SEASON: i64 = 1900;
const MAX_SEASON: i64 = 2100;
const RATE_METRIC_MIN_MATCHES: u32 = 10;

/// Names of all tools, in the order they are advertised.
pub const TOOL_NAMES: [&str; 9] = [
    "search_matches",
    "team_record",
    "head_to_head",
    "standings",
    "league_stats",
    "rank_teams",
    "search_players",
    "player_club_summary",
    "resolve_team",
];

pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

/// Runs a tool and returns its text output. Errors are user-facing messages.
pub fn call(ds: &Dataset, name: &str, args: &Value) -> Result<String, QueryError> {
    match name {
        "search_matches" => search_matches(ds, args),
        "team_record" => team_record(ds, args),
        "head_to_head" => head_to_head(ds, args),
        "standings" => standings(ds, args),
        "league_stats" => league_stats(ds, args),
        "rank_teams" => rank_teams(ds, args),
        "search_players" => search_players(ds, args),
        "player_club_summary" => player_club_summary(ds, args),
        "resolve_team" => resolve_team(ds, args),
        other => Err(QueryError(format!("unknown tool: {other}"))),
    }
}

/// JSON Schema tool list for `tools/list`.
pub fn definitions() -> Value {
    let team = || json!({"type": "string", "description": "Team name. Accepts state suffixes (Flamengo-RJ), accents optional, full names (Sport Club Corinthians Paulista)."});
    let competition = || json!({"type": "string", "description": "Competition filter, case/accent-insensitive substring: 'brasileirao' (Serie A/B/C), 'brasileirao serie a', 'copa do brasil', 'libertadores'."});
    let season = || json!({"type": "integer", "description": "Season year, e.g. 2023."});
    let date_from = || json!({"type": "string", "description": "Inclusive start date: YYYY-MM-DD or DD/MM/YYYY."});
    let date_to = || json!({"type": "string", "description": "Inclusive end date: YYYY-MM-DD or DD/MM/YYYY."});
    let venue = || json!({"type": "string", "enum": ["any", "home", "away"], "description": "Which side the team must be on. Default any."});
    let limit = |max: usize, default: usize| json!({"type": "integer", "minimum": 1, "maximum": max, "description": format!("Maximum results to return. Default {default}.")});

    json!([
        tool(
            "search_matches",
            "Find matches by team, opponent, venue, competition, season and/or date range. Newest first. Example: team=Flamengo, opponent=Fluminense.",
            json!({
                "team": team(), "opponent": team(), "venue": venue(), "competition": competition(),
                "season": season(), "date_from": date_from(), "date_to": date_to(),
                "limit": limit(MAX_MATCH_RESULTS, DEFAULT_MATCH_RESULTS),
            }),
            &[],
        ),
        tool(
            "team_record",
            "Wins, draws, losses, goals for/against and win rate for one team, optionally filtered by venue, competition, season or dates.",
            json!({
                "team": team(), "venue": venue(), "competition": competition(),
                "season": season(), "date_from": date_from(), "date_to": date_to(),
            }),
            &["team"],
        ),
        tool(
            "head_to_head",
            "Head-to-head record between two teams: wins, draws, goals and recent meetings.",
            json!({
                "team_a": team(), "team_b": team(), "competition": competition(),
                "season": season(), "date_from": date_from(), "date_to": date_to(),
                "limit": limit(MAX_MATCH_RESULTS, 10),
            }),
            &["team_a", "team_b"],
        ),
        tool(
            "standings",
            "League table for a season calculated from match results (3 points per win, 1 per draw). Default competition: Brasileirão Série A.",
            json!({"season": season(), "competition": competition()}),
            &["season"],
        ),
        tool(
            "league_stats",
            "Aggregate statistics for a competition/season: match count, average goals per match, home/draw/away rates and biggest wins.",
            json!({"competition": competition(), "season": season(), "date_from": date_from(), "date_to": date_to()}),
            &[],
        ),
        tool(
            "rank_teams",
            "Rank teams by a metric: wins, win_rate, home_win_rate, away_win_rate, goals_for or goal_difference. Rate metrics default to min_matches=10.",
            json!({
                "metric": {"type": "string", "enum": ["wins", "win_rate", "home_win_rate", "away_win_rate", "goals_for", "goal_difference"]},
                "competition": competition(), "season": season(), "date_from": date_from(), "date_to": date_to(),
                "min_matches": {"type": "integer", "minimum": 1},
                "limit": limit(100, 10),
            }),
            &["metric"],
        ),
        tool(
            "search_players",
            "Search FIFA player data by name, nationality, club, position or minimum overall rating. Highest overall first.",
            json!({
                "name": {"type": "string", "description": "Name substring, e.g. 'Neymar' or 'Gabriel Barbosa'."},
                "nationality": {"type": "string", "description": "Exact nationality, e.g. 'Brazil'."},
                "club": {"type": "string", "description": "Club name substring, e.g. 'Flamengo'."},
                "position": {"type": "string", "description": "Position code, e.g. 'ST', 'CDM', 'GK'."},
                "min_overall": {"type": "integer", "minimum": 0, "maximum": 100},
                "limit": limit(MAX_PLAYER_RESULTS, DEFAULT_PLAYER_RESULTS),
            }),
            &[],
        ),
        tool(
            "player_club_summary",
            "Number of players and average overall rating per club, optionally for one nationality (e.g. Brazil), largest squads first.",
            json!({
                "nationality": {"type": "string", "description": "Exact nationality, e.g. 'Brazil'."},
                "limit": limit(100, 20),
            }),
            &[],
        ),
        tool(
            "resolve_team",
            "Show which dataset team(s) a name refers to, e.g. 'Atletico' -> Atletico MG and Athletico PR keys. Useful before other queries.",
            json!({"name": team()}),
            &["name"],
        ),
    ])
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
        },
    })
}

// ---------------------------------------------------------------------------
// Argument helpers. Values are validated at the boundary; errors name the argument.
// ---------------------------------------------------------------------------

fn opt_text(args: &Value, key: &str) -> Result<Option<String>, QueryError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim();
            Ok((!t.is_empty()).then(|| t.to_string()))
        }
        Some(_) => Err(QueryError(format!("'{key}' must be a string"))),
    }
}

fn req_text(args: &Value, key: &str) -> Result<String, QueryError> {
    opt_text(args, key)?.ok_or_else(|| QueryError(format!("'{key}' is required")))
}

fn opt_int(args: &Value, key: &str) -> Result<Option<i64>, QueryError> {
    let invalid = || QueryError(format!("'{key}' must be an integer"));
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or_else(invalid),
        Some(Value::String(s)) => s.trim().parse().map(Some).map_err(|_| invalid()),
        Some(_) => Err(invalid()),
    }
}

fn opt_season(args: &Value) -> Result<Option<i32>, QueryError> {
    match opt_int(args, "season")? {
        None => Ok(None),
        Some(y) if (MIN_SEASON..=MAX_SEASON).contains(&y) => Ok(Some(y as i32)),
        Some(y) => Err(QueryError(format!(
            "'season' must be between {MIN_SEASON} and {MAX_SEASON} (got {y})"
        ))),
    }
}

fn opt_date(args: &Value, key: &str) -> Result<Option<Date>, QueryError> {
    match opt_text(args, key)? {
        None => Ok(None),
        Some(s) => Date::parse(&s)
            .map(Some)
            .ok_or_else(|| QueryError(format!("'{key}' is not a valid date: {s}"))),
    }
}

fn opt_limit(args: &Value, max: usize, default: usize) -> Result<usize, QueryError> {
    match opt_int(args, "limit")? {
        None => Ok(default),
        Some(n) if n >= 1 && n as u64 <= max as u64 => Ok(n as usize),
        Some(n) => Err(QueryError(format!(
            "'limit' must be between 1 and {max} (got {n})"
        ))),
    }
}

fn opt_venue(args: &Value) -> Result<Venue, QueryError> {
    match opt_text(args, "venue")? {
        None => Ok(Venue::Any),
        Some(v) => Venue::parse(&v),
    }
}

fn parse_scope(args: &Value) -> Result<Scope, QueryError> {
    let date_from = opt_date(args, "date_from")?;
    let date_to = opt_date(args, "date_to")?;
    if let (Some(from), Some(to)) = (date_from, date_to) {
        if from > to {
            return Err(QueryError("'date_from' is after 'date_to'".to_string()));
        }
    }
    Ok(Scope {
        competition: opt_text(args, "competition")?,
        season: opt_season(args)?,
        date_from,
        date_to,
    })
}

// ---------------------------------------------------------------------------
// Tool implementations
// ---------------------------------------------------------------------------

fn search_matches(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let filter = MatchFilter {
        team: opt_text(args, "team")?,
        opponent: opt_text(args, "opponent")?,
        venue: opt_venue(args)?,
        scope: parse_scope(args)?,
    };
    let limit = opt_limit(args, MAX_MATCH_RESULTS, DEFAULT_MATCH_RESULTS)?;
    let found = query::find_matches(ds, &filter)?;
    if found.is_empty() {
        return Ok("No matches found for the given criteria.".to_string());
    }
    let mut out = format!(
        "{} matches found (showing {}):\n",
        found.len(),
        found.len().min(limit)
    );
    for m in found.iter().take(limit) {
        let _ = writeln!(out, "- {}", format_match(ds, m));
    }
    Ok(out.trim_end().to_string())
}

fn team_record(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let team = req_text(args, "team")?;
    let scope = parse_scope(args)?;
    let venue = opt_venue(args)?;
    let rec = query::team_record(ds, &team, &scope, venue)?;
    let r = rec.record;
    let venue_label = match venue {
        Venue::Any => "",
        Venue::Home => ", home matches",
        Venue::Away => ", away matches",
    };
    let mut out = format!(
        "{} record ({}{venue_label}):\n",
        rec.names.join(" / "),
        describe_scope(&scope)
    );
    if r.played == 0 {
        out.push_str("- No matches in this scope.");
        return Ok(out);
    }
    let _ = writeln!(out, "- Matches: {}", r.played);
    let _ = writeln!(
        out,
        "- Wins: {}, Draws: {}, Losses: {}",
        r.wins, r.draws, r.losses
    );
    let _ = writeln!(
        out,
        "- Goals For: {}, Goals Against: {}",
        r.goals_for, r.goals_against
    );
    let _ = write!(out, "- Win rate: {:.1}%", r.win_rate() * 100.0);
    Ok(out)
}

fn head_to_head(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let a = req_text(args, "team_a")?;
    let b = req_text(args, "team_b")?;
    let scope = parse_scope(args)?;
    let limit = opt_limit(args, MAX_MATCH_RESULTS, 10)?;
    let h = query::head_to_head(ds, &a, &b, &scope)?;
    let mut out = format!(
        "Head-to-head: {} vs {} ({}):\n",
        h.a_name,
        h.b_name,
        describe_scope(&scope)
    );
    if h.matches.is_empty() {
        out.push_str("- No meetings in this scope.");
        return Ok(out);
    }
    let _ = writeln!(out, "- Meetings: {}", h.matches.len());
    let _ = writeln!(
        out,
        "- {} wins: {}, {} wins: {}, Draws: {}",
        h.a_name, h.a_wins, h.b_name, h.b_wins, h.draws
    );
    let _ = writeln!(
        out,
        "- Goals: {} {} - {} {}",
        h.a_name, h.a_goals, h.b_goals, h.b_name
    );
    out.push_str("Recent meetings:\n");
    for m in h.matches.iter().take(limit) {
        let _ = writeln!(out, "- {}", format_match(ds, m));
    }
    Ok(out.trim_end().to_string())
}

fn standings(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let season = opt_season(args)?.ok_or_else(|| QueryError("'season' is required".to_string()))?;
    let competition = opt_text(args, "competition")?.unwrap_or_else(|| BRASILEIRAO_A.to_string());
    let table = query::standings(ds, &competition, season)?;
    let mut out = format!("{season} {competition} standings (calculated from matches):\n");
    for row in &table {
        let r = row.record;
        let _ = writeln!(
            out,
            "{:>2}. {} - {} pts ({}W {}D {}L, GF {}, GA {}, GD {:+})",
            row.position,
            row.name,
            r.points(),
            r.wins,
            r.draws,
            r.losses,
            r.goals_for,
            r.goals_against,
            r.goal_difference()
        );
    }
    Ok(out.trim_end().to_string())
}

fn league_stats(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let scope = parse_scope(args)?;
    let s = query::league_stats(ds, &scope)?;
    let mut out = format!("League statistics ({}):\n", describe_scope(&scope));
    let _ = writeln!(out, "- Matches: {}", s.matches);
    let _ = writeln!(out, "- Average goals per match: {:.2}", s.avg_goals);
    let _ = writeln!(
        out,
        "- Home win rate: {:.1}%, Draw rate: {:.1}%, Away win rate: {:.1}%",
        s.home_win_rate * 100.0,
        s.draw_rate * 100.0,
        s.away_win_rate * 100.0
    );
    out.push_str("Biggest wins:\n");
    for m in &s.biggest_wins {
        let _ = writeln!(out, "- {}", format_match(ds, m));
    }
    Ok(out.trim_end().to_string())
}

fn rank_teams(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let metric = Metric::parse(&req_text(args, "metric")?)?;
    let scope = parse_scope(args)?;
    let default_min = if metric.is_rate() {
        RATE_METRIC_MIN_MATCHES
    } else {
        1
    };
    let min_matches = match opt_int(args, "min_matches")? {
        None => default_min,
        Some(n) if n >= 1 => n as u32,
        Some(n) => {
            return Err(QueryError(format!(
                "'min_matches' must be at least 1 (got {n})"
            )))
        }
    };
    let limit = opt_limit(args, 100, 10)?;
    let rows = query::rank_teams(ds, metric, &scope, min_matches, limit);
    if rows.is_empty() {
        return Ok("No teams meet the criteria.".to_string());
    }
    let mut out = format!(
        "Top teams by {:?} ({}, min {} matches):\n",
        metric,
        describe_scope(&scope),
        min_matches
    );
    for (i, row) in rows.iter().enumerate() {
        let value = if metric.is_rate() {
            format!("{:.1}%", row.value * 100.0)
        } else if matches!(metric, Metric::GoalDifference) {
            format!("{:+}", row.value as i64)
        } else {
            format!("{}", row.value as i64)
        };
        let _ = writeln!(
            out,
            "{:>2}. {} - {} ({} matches)",
            i + 1,
            row.name,
            value,
            row.played
        );
    }
    Ok(out.trim_end().to_string())
}

fn search_players(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let min_overall = match opt_int(args, "min_overall")? {
        None => None,
        Some(n) if (0..=100).contains(&n) => Some(n as u32),
        Some(n) => {
            return Err(QueryError(format!(
                "'min_overall' must be between 0 and 100 (got {n})"
            )))
        }
    };
    let filter = PlayerFilter {
        name: opt_text(args, "name")?,
        nationality: opt_text(args, "nationality")?,
        club: opt_text(args, "club")?,
        position: opt_text(args, "position")?,
        min_overall,
    };
    let limit = opt_limit(args, MAX_PLAYER_RESULTS, DEFAULT_PLAYER_RESULTS)?;
    let found = query::search_players(ds, &filter, limit);
    if found.is_empty() {
        return Ok("No players found for the given criteria.".to_string());
    }
    let mut out = format!("{} players (showing {}):\n", found.len(), found.len());
    for (i, p) in found.iter().enumerate() {
        let club = if p.club.is_empty() {
            "(no club)"
        } else {
            p.club.as_str()
        };
        let _ = writeln!(
            out,
            "{:>2}. {} - Overall: {}, Potential: {}, Position: {}, Club: {}, Nationality: {}, Age: {}",
            i + 1,
            p.name,
            p.overall,
            p.potential,
            p.position,
            club,
            p.nationality,
            p.age
        );
    }
    Ok(out.trim_end().to_string())
}

fn player_club_summary(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let nationality = opt_text(args, "nationality")?;
    let limit = opt_limit(args, 100, 20)?;
    let rows = query::club_summary(ds, nationality.as_deref(), limit);
    if rows.is_empty() {
        return Ok("No players found for the given criteria.".to_string());
    }
    let label = nationality.map_or_else(
        || "all nationalities".to_string(),
        |n| format!("nationality {n}"),
    );
    let mut out = format!("Players by club ({label}):\n");
    for (i, row) in rows.iter().enumerate() {
        let _ = writeln!(
            out,
            "{:>2}. {} - {} players, avg overall {:.1}",
            i + 1,
            row.club,
            row.players,
            row.avg_overall
        );
    }
    Ok(out.trim_end().to_string())
}

fn resolve_team(ds: &Dataset, args: &Value) -> Result<String, QueryError> {
    let name = req_text(args, "name")?;
    let keys = ds.resolve_team(&name)?;
    let mut out = format!("'{name}' refers to:\n");
    for key in keys {
        let display = ds.team_name(&key).unwrap_or(key.as_str());
        let _ = writeln!(out, "- {display} (key: {key})");
    }
    Ok(out.trim_end().to_string())
}

// ---------------------------------------------------------------------------
// Rendering helpers
// ---------------------------------------------------------------------------

/// e.g. `2019-10-27: Flamengo 5-0 Grêmio (Brasileirão Série A, Round 30)`.
fn format_match(ds: &Dataset, m: &Match) -> String {
    let home = ds.team_name(&m.home_key).unwrap_or(m.home.as_str());
    let away = ds.team_name(&m.away_key).unwrap_or(m.away.as_str());
    let round = match m.round.as_deref() {
        Some(r) if !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()) => format!(", Round {r}"),
        Some(r) if !r.is_empty() => format!(", {r}"),
        _ => String::new(),
    };
    format!(
        "{}: {} {}-{} {} ({}{})",
        m.date, home, m.home_goals, m.away_goals, away, m.competition, round
    )
}

fn describe_scope(scope: &Scope) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(c) = &scope.competition {
        parts.push(c.clone());
    }
    if let Some(s) = scope.season {
        parts.push(s.to_string());
    }
    if let Some(from) = scope.date_from {
        parts.push(format!("from {from}"));
    }
    if let Some(to) = scope.date_to {
        parts.push(format!("to {to}"));
    }
    if parts.is_empty() {
        "all data".to_string()
    } else {
        parts.join(", ")
    }
}
