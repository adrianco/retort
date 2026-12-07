//! MCP tool catalogue: JSON schemas, argument validation and dispatch.

use serde_json::{Value, json};

use crate::date::Date;
use crate::db::Database;
use crate::query_matches::{MatchFilter, Venue};
use crate::query_players::PlayerFilter;
use crate::render;
use crate::team::{TeamName, fold, parse_team};

const DEFAULT_COMPETITION: &str = "Brasileirão Série A";
const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 200;

/// Tool definitions for `tools/list`.
pub fn definitions() -> Value {
    let team = json!({"type": "string", "description": "Team name; state suffixes like 'Atletico-MG' are optional."});
    let season = json!({"type": "integer", "description": "Season year, e.g. 2023."});
    let competition = json!({"type": "string", "description": "Competition, e.g. 'Brasileirão Série A', 'Serie B', 'Copa do Brasil', 'Copa Libertadores'."});
    let limit = json!({"type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "description": "Maximum results to return (default 20)."});
    json!([
        {
            "name": "search_matches",
            "description": "Find matches by team, opponent, venue, competition, season or date range. Most recent first.",
            "inputSchema": {"type": "object", "properties": {
                "team": team, "opponent": team,
                "venue": {"type": "string", "enum": ["any", "home", "away"]},
                "competition": competition, "season": season,
                "round": {"type": "string", "description": "Round number or stage, e.g. '8' or 'final' (Libertadores)."},
                "date_from": {"type": "string", "description": "YYYY-MM-DD or DD/MM/YYYY"},
                "date_to": {"type": "string", "description": "YYYY-MM-DD or DD/MM/YYYY"},
                "limit": limit
            }}
        },
        {
            "name": "team_stats",
            "description": "Win/draw/loss record, goals and home/away split for a team.",
            "inputSchema": {"type": "object", "required": ["team"], "properties": {
                "team": team, "season": season, "competition": competition,
                "venue": {"type": "string", "enum": ["any", "home", "away"]},
                "opponent": team
            }}
        },
        {
            "name": "head_to_head",
            "description": "Head-to-head record between two teams across the dataset.",
            "inputSchema": {"type": "object", "required": ["team_a", "team_b"], "properties": {
                "team_a": team, "team_b": team, "season": season,
                "competition": competition, "limit": limit
            }}
        },
        {
            "name": "standings",
            "description": "League table for a competition and season, calculated from match results (3 points per win).",
            "inputSchema": {"type": "object", "required": ["season"], "properties": {
                "season": season, "competition": competition
            }}
        },
        {
            "name": "league_stats",
            "description": "Average goals per match and home/away/draw rates for matches matching the filters.",
            "inputSchema": {"type": "object", "properties": {
                "competition": competition, "season": season, "team": team
            }}
        },
        {
            "name": "biggest_wins",
            "description": "Largest winning margins in the dataset.",
            "inputSchema": {"type": "object", "properties": {
                "competition": competition, "season": season, "limit": limit
            }}
        },
        {
            "name": "search_players",
            "description": "Search the FIFA player database by name, nationality, club, position and rating. Highest overall first.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string"},
                "nationality": {"type": "string", "description": "e.g. 'Brazil'"},
                "club": {"type": "string", "description": "e.g. 'Flamengo'"},
                "position": {"type": "string", "description": "Position code, e.g. 'ST', 'GK', 'CAM'."},
                "min_overall": {"type": "integer"},
                "limit": limit
            }}
        },
        {
            "name": "dataset_info",
            "description": "Describe the loaded data: files, record counts and available competitions and seasons.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

/// Runs a tool. `Err` carries a message for the caller to report as a tool error.
pub fn call(db: &Database, name: &str, args: &Value) -> Result<String, String> {
    let args = match args {
        Value::Null => &Value::Object(Default::default()),
        other => other,
    };
    if !args.is_object() {
        return Err("arguments must be a JSON object".to_string());
    }
    match name {
        "search_matches" => search_matches(db, args),
        "team_stats" => team_stats(db, args),
        "head_to_head" => head_to_head(db, args),
        "standings" => standings(db, args),
        "league_stats" => league_stats(db, args),
        "biggest_wins" => biggest_wins(db, args),
        "search_players" => search_players(db, args),
        "dataset_info" => Ok(dataset_info(db)),
        other => Err(format!("unknown tool '{other}'")),
    }
}

// ---- argument helpers -----------------------------------------------------

fn opt_str(args: &Value, key: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim().to_string())),
        Some(_) => Err(format!("'{key}' must be a string")),
    }
}

fn req_str(args: &Value, key: &str) -> Result<String, String> {
    opt_str(args, key)?.ok_or_else(|| format!("'{key}' is required"))
}

fn opt_int(args: &Value, key: &str) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be an integer")),
    }
}

fn opt_season(args: &Value) -> Result<Option<i32>, String> {
    match opt_int(args, "season")? {
        None => Ok(None),
        Some(s) => i32::try_from(s)
            .map(Some)
            .map_err(|_| "'season' is out of range".to_string()),
    }
}

fn opt_date(args: &Value, key: &str) -> Result<Option<Date>, String> {
    match opt_str(args, key)? {
        None => Ok(None),
        Some(raw) => Date::parse(&raw)
            .map(Some)
            .ok_or_else(|| format!("'{key}' is not a valid date: '{raw}'")),
    }
}

fn opt_team(args: &Value, key: &str) -> Result<Option<TeamName>, String> {
    Ok(opt_str(args, key)?.map(|raw| parse_team(&raw)))
}

fn opt_venue(args: &Value) -> Result<Venue, String> {
    match opt_str(args, "venue")?.as_deref().map(fold).as_deref() {
        None | Some("any") => Ok(Venue::Any),
        Some("home") => Ok(Venue::Home),
        Some("away") => Ok(Venue::Away),
        Some(other) => Err(format!("'venue' must be any, home or away (got '{other}')")),
    }
}

fn limit(args: &Value) -> Result<usize, String> {
    match opt_int(args, "limit")? {
        None => Ok(DEFAULT_LIMIT),
        Some(n) if (1..=MAX_LIMIT as i64).contains(&n) => Ok(n as usize),
        Some(_) => Err(format!("'limit' must be between 1 and {MAX_LIMIT}")),
    }
}

fn competition_filter(args: &Value) -> Result<Option<String>, String> {
    opt_str(args, "competition")
}

fn date_range_ok(from: Option<Date>, to: Option<Date>) -> Result<(), String> {
    match (from, to) {
        (Some(f), Some(t)) if f > t => Err("'date_from' must not be after 'date_to'".to_string()),
        _ => Ok(()),
    }
}

// ---- handlers -------------------------------------------------------------

fn search_matches(db: &Database, args: &Value) -> Result<String, String> {
    let from = opt_date(args, "date_from")?;
    let to = opt_date(args, "date_to")?;
    date_range_ok(from, to)?;
    let filter = MatchFilter {
        team: opt_team(args, "team")?,
        opponent: opt_team(args, "opponent")?,
        venue: opt_venue(args)?,
        competition: competition_filter(args)?,
        season: opt_season(args)?,
        round: opt_str(args, "round")?,
        from,
        to,
    };
    if filter.team.is_none()
        && filter.opponent.is_none()
        && filter.season.is_none()
        && filter.competition.is_none()
        && filter.round.is_none()
        && from.is_none()
        && to.is_none()
    {
        return Err(
            "provide at least one filter (team, opponent, season, competition, round or dates)"
                .to_string(),
        );
    }
    let found = db.find_matches(&filter);
    Ok(render::match_list("Matches", &found, limit(args)?))
}

fn team_stats(db: &Database, args: &Value) -> Result<String, String> {
    let team = parse_team(&req_str(args, "team")?);
    let filter = MatchFilter {
        opponent: opt_team(args, "opponent")?,
        venue: opt_venue(args)?,
        competition: competition_filter(args)?,
        season: opt_season(args)?,
        ..MatchFilter::default()
    };
    let record = db.team_record(&team, &filter);
    if record.total.played == 0 {
        return Ok(format!("No matches found for {team} with these filters."));
    }
    Ok(render::team_record(&format!("{team} record:"), &record))
}

fn head_to_head(db: &Database, args: &Value) -> Result<String, String> {
    let a = parse_team(&req_str(args, "team_a")?);
    let b = parse_team(&req_str(args, "team_b")?);
    let filter = MatchFilter {
        competition: competition_filter(args)?,
        season: opt_season(args)?,
        ..MatchFilter::default()
    };
    let h = db.head_to_head(&a, &b, &filter);
    if h.matches.is_empty() {
        return Ok(format!(
            "No meetings between {a} and {b} found in the dataset."
        ));
    }
    Ok(render::head_to_head(&h, limit(args)?))
}

fn standings(db: &Database, args: &Value) -> Result<String, String> {
    let season = opt_season(args)?.ok_or("'season' is required")?;
    let competition = competition_filter(args)?.unwrap_or_else(|| DEFAULT_COMPETITION.to_string());
    let rows = db.standings(&competition, season);
    Ok(render::standings(
        &format!("{competition} {season} standings (calculated from matches):"),
        &rows,
    ))
}

fn league_stats(db: &Database, args: &Value) -> Result<String, String> {
    let filter = MatchFilter {
        team: opt_team(args, "team")?,
        competition: competition_filter(args)?,
        season: opt_season(args)?,
        ..MatchFilter::default()
    };
    let stats = db.league_stats(&filter);
    if stats.matches == 0 {
        return Ok("No matches found for these filters.".to_string());
    }
    Ok(render::league_stats("Statistics:", &stats))
}

fn biggest_wins(db: &Database, args: &Value) -> Result<String, String> {
    let filter = MatchFilter {
        competition: competition_filter(args)?,
        season: opt_season(args)?,
        ..MatchFilter::default()
    };
    let wins = db.biggest_wins(&filter, limit(args)?);
    Ok(render::match_list(
        "Biggest wins (by goal margin):",
        &wins,
        usize::MAX,
    ))
}

fn search_players(db: &Database, args: &Value) -> Result<String, String> {
    let min_overall = match opt_int(args, "min_overall")? {
        None => None,
        Some(n) => {
            Some(u32::try_from(n).map_err(|_| "'min_overall' must be non-negative".to_string())?)
        }
    };
    let filter = PlayerFilter {
        name: opt_str(args, "name")?,
        nationality: opt_str(args, "nationality")?,
        club: opt_str(args, "club")?,
        position: opt_str(args, "position")?,
        min_overall,
        limit: limit(args)?,
    };
    if filter.name.is_none()
        && filter.nationality.is_none()
        && filter.club.is_none()
        && filter.position.is_none()
        && filter.min_overall.is_none()
    {
        return Err(
            "provide at least one filter (name, nationality, club, position or min_overall)"
                .to_string(),
        );
    }
    let found = db.search_players(&filter);
    Ok(render::player_list("Players:", &found))
}

fn dataset_info(db: &Database) -> String {
    let mut out = String::from("Loaded files:\n");
    for f in &db.report().files {
        out.push_str(&format!(
            "- {}: {} rows, {} loaded, {} skipped, {} duplicates removed\n",
            f.file, f.rows, f.loaded, f.skipped, f.duplicates
        ));
    }
    let mut competitions: Vec<(String, usize)> = Vec::new();
    for m in db.matches() {
        match competitions
            .iter_mut()
            .find(|(name, _)| *name == m.competition)
        {
            Some(entry) => entry.1 += 1,
            None => competitions.push((m.competition.clone(), 1)),
        }
    }
    competitions.sort();
    out.push_str(&format!("Matches: {}\nCompetitions:\n", db.matches().len()));
    for (name, count) in &competitions {
        out.push_str(&format!("- {name}: {count} matches\n"));
    }
    let first = db.matches().iter().map(|m| m.season).min();
    let last = db.matches().iter().map(|m| m.season).max();
    if let (Some(first), Some(last)) = (first, last) {
        out.push_str(&format!("Seasons: {first}-{last}\n"));
    }
    out.push_str(&format!("Players: {}\n", db.players().len()));
    out
}
