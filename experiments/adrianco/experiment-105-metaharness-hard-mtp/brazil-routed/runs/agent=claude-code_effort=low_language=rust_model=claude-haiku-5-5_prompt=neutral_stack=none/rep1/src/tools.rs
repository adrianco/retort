//! MCP tool catalogue: schemas, argument validation and plain-text formatting.

use crate::data::{canonical_competition, Dataset, Match, Player};
use crate::date::Date;
use crate::json::Json;
use crate::query::{self, MatchFilter, PlayerFilter, Record, Standing, Venue};
use crate::team::{fold, parse_team, TeamRef};

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;

pub const TOOL_NAMES: &[&str] = &[
    "search_matches",
    "team_record",
    "head_to_head",
    "competition_standings",
    "league_stats",
    "venue_ranking",
    "search_players",
];

pub fn is_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

fn prop(kind: &str, description: &str) -> Json {
    Json::obj(vec![
        ("type", Json::str(kind)),
        ("description", Json::str(description)),
    ])
}

fn schema(props: Vec<(&str, Json)>, required: &[&str]) -> Json {
    Json::obj(vec![
        ("type", Json::str("object")),
        ("properties", Json::obj(props)),
        (
            "required",
            Json::Arr(required.iter().map(|r| Json::str(*r)).collect()),
        ),
    ])
}

fn tool(name: &str, description: &str, input: Json) -> Json {
    Json::obj(vec![
        ("name", Json::str(name)),
        ("description", Json::str(description)),
        ("inputSchema", input),
    ])
}

fn match_props() -> Vec<(&'static str, Json)> {
    vec![
        ("team", prop("string", "Team name, e.g. Flamengo, Palmeiras-SP, Atlético-MG")),
        ("opponent", prop("string", "Opponent team name (with team: head-to-head)")),
        ("competition", prop("string", "Brasileirão, Copa do Brasil, or Libertadores (Serie B/C also present in BR-Football data)")),
        ("season", prop("integer", "Season year, e.g. 2023")),
        ("date_from", prop("string", "Earliest date, YYYY-MM-DD or DD/MM/YYYY")),
        ("date_to", prop("string", "Latest date, YYYY-MM-DD or DD/MM/YYYY")),
        ("venue", prop("string", "For team: home, away or any (default any)")),
    ]
}

fn with_extra(mut base: Vec<(&'static str, Json)>, extra: Vec<(&'static str, Json)>) -> Vec<(&'static str, Json)> {
    base.extend(extra);
    base
}

/// The `tools/list` payload.
pub fn tool_definitions() -> Json {
    Json::Arr(vec![
        tool(
            "search_matches",
            "Find matches by team (home, away or either), opponent, competition, season, date range. Returns most recent first.",
            schema(
                with_extra(
                    match_props(),
                    vec![("limit", prop("integer", "Max matches to list (1-100, default 20)"))],
                ),
                &[],
            ),
        ),
        tool(
            "team_record",
            "Win/draw/loss record, goals for/against and win rate for a team, optionally filtered by season, competition, opponent or venue.",
            schema(match_props(), &["team"]),
        ),
        tool(
            "head_to_head",
            "Head-to-head record between two teams, with their recent meetings.",
            schema(
                with_extra(
                    match_props(),
                    vec![("limit", prop("integer", "Max meetings to list (1-100, default 20)"))],
                ),
                &["team", "opponent"],
            ),
        ),
        tool(
            "competition_standings",
            "Calculated league table (3 points for a win, 1 for a draw) for a competition and season.",
            schema(
                vec![
                    ("competition", prop("string", "Brasileirão, Copa do Brasil, or Libertadores")),
                    ("season", prop("integer", "Season year, e.g. 2019")),
                ],
                &["competition", "season"],
            ),
        ),
        tool(
            "league_stats",
            "Aggregate statistics: matches, average goals per match, home/draw/away result shares and the biggest wins.",
            schema(
                with_extra(
                    match_props(),
                    vec![("top_wins", prop("integer", "How many biggest wins to list (1-100, default 5)"))],
                ),
                &[],
            ),
        ),
        tool(
            "venue_ranking",
            "Rank teams by their home or away win rate.",
            schema(
                with_extra(
                    match_props(),
                    vec![
                        ("min_matches", prop("integer", "Minimum matches at that venue (default 10)")),
                        ("limit", prop("integer", "Teams to list (1-100, default 10)")),
                    ],
                ),
                &[],
            ),
        ),
        tool(
            "search_players",
            "Search FIFA player data by name, nationality, club, position (or group: forwards, midfielders, defenders, goalkeepers) and minimum rating. Sorted by overall rating.",
            schema(
                vec![
                    ("name", prop("string", "Player name or part of it")),
                    ("nationality", prop("string", "e.g. Brazil")),
                    ("club", prop("string", "Club name or part of it, e.g. Flamengo")),
                    ("position", prop("string", "Position code (ST) or group (forwards, midfielders, defenders, goalkeepers)")),
                    ("min_overall", prop("integer", "Minimum overall rating")),
                    ("limit", prop("integer", "Max players to list (1-100, default 20)")),
                ],
                &[],
            ),
        ),
    ])
}

// ----- argument helpers -------------------------------------------------

fn text_arg(args: &Json, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn int_arg(args: &Json, key: &str) -> Result<Option<i64>, String> {
    match args.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Num(n)) if n.is_finite() && n.fract() == 0.0 => Ok(Some(*n as i64)),
        Some(Json::Str(s)) if !s.trim().is_empty() => s
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| format!("'{key}' must be an integer")),
        Some(_) => Err(format!("'{key}' must be an integer")),
    }
}

fn bounded_int(args: &Json, key: &str, default: usize, max: usize) -> Result<usize, String> {
    match int_arg(args, key)? {
        None => Ok(default),
        Some(n) if (1..=max as i64).contains(&n) => Ok(n as usize),
        Some(_) => Err(format!("'{key}' must be between 1 and {max}")),
    }
}

fn team_arg(args: &Json, key: &str) -> Result<Option<TeamRef>, String> {
    match text_arg(args, key) {
        None => Ok(None),
        Some(raw) => {
            let team = parse_team(&raw);
            if team.key.is_empty() {
                Err(format!("'{key}' is not a valid team name"))
            } else {
                Ok(Some(team))
            }
        }
    }
}

fn required_team(args: &Json, key: &str) -> Result<TeamRef, String> {
    team_arg(args, key)?.ok_or_else(|| format!("'{key}' is required"))
}

fn date_arg(args: &Json, key: &str) -> Result<Option<Date>, String> {
    match text_arg(args, key) {
        None => Ok(None),
        Some(raw) => Date::parse(&raw)
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be YYYY-MM-DD or DD/MM/YYYY")),
    }
}

fn season_arg(args: &Json) -> Result<Option<i32>, String> {
    match int_arg(args, "season")? {
        None => Ok(None),
        Some(s) if (1900..=2100).contains(&s) => Ok(Some(s as i32)),
        Some(_) => Err("'season' must be a year between 1900 and 2100".to_string()),
    }
}

fn venue_arg(args: &Json) -> Result<Venue, String> {
    match text_arg(args, "venue").map(|v| fold(&v)) {
        None => Ok(Venue::Any),
        Some(v) => match v.as_str() {
            "any" => Ok(Venue::Any),
            "home" => Ok(Venue::Home),
            "away" => Ok(Venue::Away),
            _ => Err("'venue' must be home, away or any".to_string()),
        },
    }
}

fn match_filter(args: &Json) -> Result<MatchFilter, String> {
    let filter = MatchFilter {
        team: team_arg(args, "team")?,
        opponent: team_arg(args, "opponent")?,
        competition: text_arg(args, "competition"),
        season: season_arg(args)?,
        date_from: date_arg(args, "date_from")?,
        date_to: date_arg(args, "date_to")?,
        venue: venue_arg(args)?,
    };
    if let (Some(from), Some(to)) = (filter.date_from, filter.date_to) {
        if from > to {
            return Err("'date_from' must not be after 'date_to'".to_string());
        }
    }
    Ok(filter)
}

/// Human-readable description of a filter, e.g. "season 2022, Copa do Brasil".
fn describe(f: &MatchFilter) -> String {
    let mut parts = Vec::new();
    if let Some(c) = &f.competition {
        parts.push(canonical_competition(c));
    }
    if let Some(s) = f.season {
        parts.push(format!("season {s}"));
    }
    if let Some(from) = f.date_from {
        parts.push(format!("from {from}"));
    }
    if let Some(to) = f.date_to {
        parts.push(format!("to {to}"));
    }
    if parts.is_empty() {
        "all competitions and seasons".to_string()
    } else {
        parts.join(", ")
    }
}

// ----- formatting -----------------------------------------------------------

fn score(g: Option<u32>) -> String {
    g.map_or("?".to_string(), |v| v.to_string())
}

fn format_match(m: &Match) -> String {
    let round = if m.round.is_empty() {
        String::new()
    } else {
        format!(", {}", m.round)
    };
    format!(
        "- {}: {} {}-{} {} ({}, {}{})",
        m.date,
        m.home.label(),
        score(m.home_goals),
        score(m.away_goals),
        m.away.label(),
        m.competition,
        m.season,
        round
    )
}

fn format_record(r: &Record) -> String {
    format!(
        "Matches: {}\n- Wins: {}, Draws: {}, Losses: {}\n- Goals For: {}, Goals Against: {}, Goal difference: {:+}\n- Win rate: {:.1}%",
        r.played,
        r.wins,
        r.draws,
        r.losses,
        r.goals_for,
        r.goals_against,
        r.goal_difference(),
        r.win_rate()
    )
}

fn format_player(p: &Player) -> String {
    let overall = p.overall.map_or("?".to_string(), |o| o.to_string());
    let age = p.age.map_or("?".to_string(), |a| a.to_string());
    format!(
        "{} - Overall: {}, Position: {}, Club: {}, Nationality: {}, Age: {}",
        p.name, overall, p.position, p.club, p.nationality, age
    )
}

// ----- tool implementations ------------------------------------------------

/// Dispatch a tool call. `Err` carries a user-facing message (reported as a tool error).
pub fn call_tool(ds: &Dataset, name: &str, args: &Json) -> Result<String, String> {
    match name {
        "search_matches" => search_matches(ds, args),
        "team_record" => team_record(ds, args),
        "head_to_head" => head_to_head(ds, args),
        "competition_standings" => competition_standings(ds, args),
        "league_stats" => league_stats(ds, args),
        "venue_ranking" => venue_ranking(ds, args),
        "search_players" => search_players(ds, args),
        other => Err(format!("unknown tool: {other}")),
    }
}

fn search_matches(ds: &Dataset, args: &Json) -> Result<String, String> {
    let f = match_filter(args)?;
    let limit = bounded_int(args, "limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let matches = query::find_matches(ds, &f);
    if matches.is_empty() {
        return Ok("No matches found for those criteria.".to_string());
    }
    let mut out = format!("Found {} matches ({}):\n", matches.len(), describe(&f));
    for m in matches.iter().take(limit) {
        out.push_str(&format_match(m));
        out.push('\n');
    }
    if matches.len() > limit {
        out.push_str(&format!("... {} more not shown\n", matches.len() - limit));
    }
    Ok(out.trim_end().to_string())
}

fn team_record(ds: &Dataset, args: &Json) -> Result<String, String> {
    let f = match_filter(args)?;
    let stats = query::team_stats(ds, &f).ok_or_else(|| "'team' is required".to_string())?;
    if stats.overall.played == 0 {
        return Ok(format!("No matches found for {} ({}).", stats.label, describe(&f)));
    }
    let mut out = format!("{} record ({}):\n", stats.label, describe(&f));
    out.push_str(&format_record(&stats.overall));
    if stats.home.played > 0 && stats.away.played > 0 {
        out.push_str(&format!(
            "\nHome: {} played, {} wins ({:.1}%)\nAway: {} played, {} wins ({:.1}%)",
            stats.home.played,
            stats.home.wins,
            stats.home.win_rate(),
            stats.away.played,
            stats.away.wins,
            stats.away.win_rate()
        ));
    }
    Ok(out)
}

fn head_to_head(ds: &Dataset, args: &Json) -> Result<String, String> {
    let mut f = match_filter(args)?;
    f.team = Some(required_team(args, "team")?);
    f.opponent = Some(required_team(args, "opponent")?);
    let limit = bounded_int(args, "limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let h = query::head_to_head(ds, &f).ok_or_else(|| "'team' and 'opponent' are required".to_string())?;
    if h.matches.is_empty() {
        return Ok(format!("No meetings between {} and {} ({}).", h.team, h.opponent, describe(&f)));
    }
    let r = h.record;
    let mut out = format!(
        "Head-to-head {} vs {} ({}):\n- Meetings: {}\n- {} wins: {}, Draws: {}, {} wins: {}\n- Goals: {} - {}\n",
        h.team,
        h.opponent,
        describe(&f),
        h.matches.len(),
        h.team,
        r.wins,
        r.draws,
        h.opponent,
        r.losses,
        r.goals_for,
        r.goals_against
    );
    out.push_str("Most recent meetings:\n");
    for m in h.matches.iter().take(limit) {
        out.push_str(&format_match(m));
        out.push('\n');
    }
    Ok(out.trim_end().to_string())
}

fn competition_standings(ds: &Dataset, args: &Json) -> Result<String, String> {
    let competition = text_arg(args, "competition").ok_or_else(|| "'competition' is required".to_string())?;
    let season = season_arg(args)?.ok_or_else(|| "'season' is required".to_string())?;
    let canonical = canonical_competition(&competition);
    let table = query::standings(ds, &canonical, season);
    if table.is_empty() {
        return Ok(format!("No scored matches for {canonical} in {season}."));
    }
    let mut out = format!("{canonical} {season} standings (calculated from matches):\n");
    for (i, row) in table.iter().enumerate() {
        out.push_str(&format_standing(i + 1, row));
        out.push('\n');
    }
    Ok(out.trim_end().to_string())
}

fn format_standing(pos: usize, s: &Standing) -> String {
    let r = &s.record;
    format!(
        "{}. {} - {} pts ({} played, {}W-{}D-{}L, GF {}, GA {}, GD {:+})",
        pos,
        s.team,
        r.points(),
        r.played,
        r.wins,
        r.draws,
        r.losses,
        r.goals_for,
        r.goals_against,
        r.goal_difference()
    )
}

fn league_stats(ds: &Dataset, args: &Json) -> Result<String, String> {
    let f = match_filter(args)?;
    let top = bounded_int(args, "top_wins", 5, MAX_LIMIT)?;
    let s = query::league_stats(ds, &f);
    if s.matches == 0 {
        return Ok(format!("No scored matches found ({}).", describe(&f)));
    }
    let mut out = format!(
        "Statistics ({}):\n- Matches: {}\n- Average goals per match: {:.2}\n- Home win rate: {:.1}%\n- Draw rate: {:.1}%\n- Away win rate: {:.1}%\nBiggest wins:\n",
        describe(&f),
        s.matches,
        s.avg_goals(),
        s.pct(s.home_wins),
        s.pct(s.draws),
        s.pct(s.away_wins)
    );
    let wins = query::biggest_wins(ds, &f, top);
    if wins.is_empty() {
        out.push_str("- none\n");
    }
    for m in wins {
        out.push_str(&format_match(m));
        out.push('\n');
    }
    Ok(out.trim_end().to_string())
}

fn venue_ranking(ds: &Dataset, args: &Json) -> Result<String, String> {
    let f = match_filter(args)?;
    let venue = match f.venue {
        Venue::Away => Venue::Away,
        _ => Venue::Home,
    };
    let min = bounded_int(args, "min_matches", 10, 10_000)? as u32;
    let limit = bounded_int(args, "limit", 10, MAX_LIMIT)?;
    let rows = query::venue_ranking(ds, &f, venue, min);
    let label = if venue == Venue::Away { "away" } else { "home" };
    if rows.is_empty() {
        return Ok(format!("No teams with at least {min} {label} matches ({}).", describe(&f)));
    }
    let mut out = format!("Best {label} win rates ({}, min {min} matches):\n", describe(&f));
    for (i, row) in rows.iter().take(limit).enumerate() {
        let r = &row.record;
        out.push_str(&format!(
            "{}. {} - {:.1}% wins ({}W-{}D-{}L in {} matches)\n",
            i + 1,
            row.team,
            r.win_rate(),
            r.wins,
            r.draws,
            r.losses,
            r.played
        ));
    }
    Ok(out.trim_end().to_string())
}

fn search_players(ds: &Dataset, args: &Json) -> Result<String, String> {
    let f = PlayerFilter {
        name: text_arg(args, "name"),
        nationality: text_arg(args, "nationality"),
        club: text_arg(args, "club"),
        position: text_arg(args, "position"),
        min_overall: match int_arg(args, "min_overall")? {
            None => None,
            Some(n) if (0..=100).contains(&n) => Some(n as u32),
            Some(_) => return Err("'min_overall' must be between 0 and 100".to_string()),
        },
    };
    let limit = bounded_int(args, "limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let players = query::find_players(ds, &f);
    if players.is_empty() {
        return Ok("No players found for those criteria.".to_string());
    }
    let mut out = format!("Found {} players (showing {}):\n", players.len(), limit.min(players.len()));
    for (i, p) in players.iter().take(limit).enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, format_player(p)));
    }
    Ok(out.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_tool_has_a_definition() {
        let defs = tool_definitions();
        let names: Vec<&str> = defs
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.get("name").and_then(Json::as_str))
            .collect();
        assert_eq!(names.len(), TOOL_NAMES.len());
        for n in TOOL_NAMES {
            assert!(names.contains(n), "missing definition for {n}");
        }
    }

    #[test]
    fn bounded_int_rejects_out_of_range() {
        let args = crate::json::parse(r#"{"limit": 500}"#).unwrap();
        assert!(bounded_int(&args, "limit", 20, 100).is_err());
        let ok = crate::json::parse(r#"{"limit": "7"}"#).unwrap();
        assert_eq!(bounded_int(&ok, "limit", 20, 100), Ok(7));
    }

    #[test]
    fn invalid_arguments_produce_messages() {
        let ds = Dataset::default();
        let args = crate::json::parse(r#"{"date_from":"nope"}"#).unwrap();
        let err = call_tool(&ds, "search_matches", &args).unwrap_err();
        assert!(err.contains("date_from"));
        let err = call_tool(&ds, "head_to_head", &Json::Obj(vec![])).unwrap_err();
        assert!(err.contains("'team' is required"));
    }
}
