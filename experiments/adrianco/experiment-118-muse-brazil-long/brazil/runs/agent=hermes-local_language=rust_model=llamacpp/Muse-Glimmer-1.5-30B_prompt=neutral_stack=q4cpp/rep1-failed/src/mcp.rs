//! MCP (Model Context Protocol) stdio transport.
//!
//! Newline-delimited JSON-RPC 2.0, as used by MCP over stdio: one JSON
//! message per line on stdin/stdout. Implements `initialize`, `ping`,
//! `tools/list`, `tools/call`, and `resources/list`/`resources/read` for a
//! dataset summary. Data loading happens once at startup; tools are pure
//! lookups over the in-memory `Store`.

use crate::model::Store;
use crate::normalize::parse_date;
use crate::query::{opt_int, opt_str, Filters};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub const SERVER_NAME: &str = "brazilian-soccer-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn tool_definitions() -> Value {
    let string = |desc: &str| json!({"type": "string", "description": desc});
    let integer = |desc: &str| json!({"type": "integer", "description": desc});
    let boolean = |desc: &str| json!({"type": "boolean", "description": desc});
    json!([
        {"name": "search_matches", "description": "Search matches by team, second team, competition, season and/or date range.",
         "inputSchema": {"type": "object", "properties": {
            "team": string("Team name, e.g. 'Flamengo', 'Palmeiras-SP', 'São Paulo'"),
            "team2": string("Second team for a head-to-head search"),
            "competition": string("e.g. Brasileirão, Serie A, Copa do Brasil, Libertadores"),
            "season": integer("Season year, e.g. 2019"),
            "date_from": string("Inclusive ISO date YYYY-MM-DD"),
            "date_to": string("Inclusive ISO date YYYY-MM-DD"),
            "limit": integer("Max matches to return (default 20)")
         }}},
        {"name": "head_to_head", "description": "Head-to-head record and matches between two teams, with win/draw counts.",
         "inputSchema": {"type": "object", "required": ["team_a", "team_b"], "properties": {
            "team_a": string("First team"), "team_b": string("Second team"),
            "competition": string("Optional competition filter"), "season": integer("Optional season year"),
            "limit": integer("Max matches to return (default 20)")}}},
        {"name": "team_stats", "description": "Win/draw/loss and goals record for a team, optionally home-only, away-only, by season or competition.",
         "inputSchema": {"type": "object", "required": ["team"], "properties": {
            "team": string("Team name"), "season": integer("Optional season year"),
            "competition": string("Optional competition"), "home_only": boolean("Home matches only"),
            "away_only": boolean("Away matches only")}}},
        {"name": "standings", "description": "League standings calculated from match results for a season and competition.",
         "inputSchema": {"type": "object", "required": ["season"], "properties": {
            "season": integer("Season year, e.g. 2019"),
            "competition": string("Default: Brasileirão") }}},
        {"name": "search_players", "description": "Search FIFA player data by name, nationality, club, position or Overall range.",
         "inputSchema": {"type": "object", "properties": {
            "name": string("Substring of player name, e.g. 'Neymar'"),
            "nationality": string("e.g. Brazil"), "club": string("e.g. Flamengo"),
            "position": string("e.g. ST, LW, GK"), "min_overall": integer("Minimum Overall"),
            "max_overall": integer("Maximum Overall"), "limit": integer("Default 20")}}},
        {"name": "top_players", "description": "Highest-rated players by Overall, optionally filtered by nationality, club, or position group GK/DEF/MID/FWD.",
         "inputSchema": {"type": "object", "properties": {
            "nationality": string("e.g. Brazil"), "club": string("e.g. Flamengo"),
            "position_group": string("GK, DEF, MID or FWD"), "limit": integer("Default 10")}}},
        {"name": "competition_stats", "description": "Per-competition aggregates: matches, average goals per match, home/draw/away wins and home win rate.",
         "inputSchema": {"type": "object", "properties": {
            "competition": string("Optional competition filter"), "season": integer("Optional season year")}}},
        {"name": "biggest_wins", "description": "Largest victories by goal margin, optionally by competition.",
         "inputSchema": {"type": "object", "properties": {
            "competition": string("Optional competition filter"), "limit": integer("Default 10")}}},
        {"name": "last_match", "description": "Most recent match between two teams.",
         "inputSchema": {"type": "object", "required": ["team_a", "team_b"], "properties": {
            "team_a": string("First team"), "team_b": string("Second team")}}},
        {"name": "query", "description": "Ask a natural-language question, e.g. 'Show me all Flamengo vs Fluminense matches', 'Who won the 2019 Brasileirão?', 'Top Brazilian players', 'What is Corinthians' home record in 2022?'",
         "inputSchema": {"type": "object", "required": ["question"], "properties": {
            "question": string("The question in plain English")}}},
        {"name": "dataset_info", "description": "Per-file row counts, de-duplicated match/player totals, and distinct teams.",
         "inputSchema": {"type": "object", "properties": {}}}
    ])
}

fn limit_of(args: &Value, default: usize) -> usize {
    args.get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(default as u64) as usize
}

fn result(text: String, structured: Value) -> Value {
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": structured,
        "isError": false,
    })
}
fn tool_error(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

pub fn call_tool(store: &Store, name: &str, args: &Value) -> Value {
    let args = if args.is_object() {
        args.clone()
    } else {
        json!({})
    };
    match name {
        "search_matches" => {
            let f = Filters {
                team: opt_str(&args, "team"),
                team2: opt_str(&args, "team2"),
                competition: opt_str(&args, "competition"),
                season: opt_int(&args.get("season").cloned().unwrap_or(Value::Null)),
                date_from: opt_str(&args, "date_from").and_then(parse_date),
                date_to: opt_str(&args, "date_to").and_then(parse_date),
            };
            let mut ms = store.search_matches(&f);
            let total = ms.len();
            ms.truncate(limit_of(&args, 20));
            let text = ms
                .iter()
                .map(|m| m.display())
                .collect::<Vec<_>>()
                .join("\n");
            result(
                if total == 0 {
                    "No matches found.".into()
                } else {
                    format!("{total} matches found:\n{text}")
                },
                json!({"count": total, "matches": ms}),
            )
        }
        "head_to_head" => {
            let (Some(a), Some(b)) = (opt_str(&args, "team_a"), opt_str(&args, "team_b")) else {
                return tool_error("head_to_head requires team_a and team_b");
            };
            let mut ms = store.head_to_head(
                a,
                b,
                opt_str(&args, "competition"),
                opt_int(&args.get("season").cloned().unwrap_or(Value::Null)),
            );
            let wins_a = ms
                .iter()
                .filter(|m| {
                    (crate::normalize::team_matches(a, &m.home_team) && m.home_goals > m.away_goals)
                        || (crate::normalize::team_matches(a, &m.away_team)
                            && m.away_goals > m.home_goals)
                })
                .count();
            let wins_b = ms
                .iter()
                .filter(|m| {
                    (crate::normalize::team_matches(b, &m.home_team) && m.home_goals > m.away_goals)
                        || (crate::normalize::team_matches(b, &m.away_team)
                            && m.away_goals > m.home_goals)
                })
                .count();
            let draws = ms.len() - wins_a - wins_b;
            let total = ms.len();
            ms.truncate(limit_of(&args, 20));
            result(format!("{a} vs {b}: {a} {wins_a} wins, {b} {wins_b} wins, {draws} draws ({total} matches).\n{}",
                ms.iter().map(|m| m.display()).collect::<Vec<_>>().join("\n")),
                   json!({"team_a": a, "team_b": b, "team_a_wins": wins_a, "team_b_wins": wins_b, "draws": draws, "count": total, "matches": ms}))
        }
        "team_stats" => {
            let Some(team) = opt_str(&args, "team") else {
                return tool_error("team_stats requires team");
            };
            let st = store.team_stats(
                team,
                opt_int(&args.get("season").cloned().unwrap_or(Value::Null)),
                opt_str(&args, "competition"),
                args.get("home_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                args.get("away_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            );
            result(
                format!(
                    "{team}: {} played, {}W {}D {}L, {} GF / {} GA, {:.1}% win rate ({} pts)",
                    st.played,
                    st.wins,
                    st.draws,
                    st.losses,
                    st.goals_for,
                    st.goals_against,
                    st.win_rate(),
                    st.points()
                ),
                json!({"team": team, "stats": st}),
            )
        }
        "standings" => {
            let Some(season) = opt_int(&args.get("season").cloned().unwrap_or(Value::Null)) else {
                return tool_error("standings requires season");
            };
            let comp = opt_str(&args, "competition").unwrap_or("Brasileirão");
            let rows = store.standings(season, Some(comp));
            let text = rows
                .iter()
                .map(|r| {
                    format!(
                        "{}. {} - {} pts ({}W, {}D, {}L) GD {:+}",
                        r.position, r.team, r.points, r.wins, r.draws, r.losses, r.goal_difference
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            result(
                if rows.is_empty() {
                    format!("No standings for {season} {comp}.")
                } else {
                    format!("{season} {comp} standings:\n{text}")
                },
                json!({"season": season, "competition": comp, "standings": rows}),
            )
        }
        "search_players" => {
            let mut players = store.search_players(
                opt_str(&args, "name"),
                opt_str(&args, "nationality"),
                opt_str(&args, "club"),
                opt_str(&args, "position"),
                args.get("min_overall").and_then(Value::as_i64),
                args.get("max_overall").and_then(Value::as_i64),
            );
            let total = players.len();
            players.truncate(limit_of(&args, 20));
            let text = players
                .iter()
                .map(|p| {
                    format!(
                        "{} - Overall: {}, Potential: {}, {}, {}, {}",
                        p.name,
                        p.overall.unwrap_or(0),
                        p.potential.unwrap_or(0),
                        p.position,
                        p.club,
                        p.nationality
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            result(
                if total == 0 {
                    "No players found.".into()
                } else {
                    format!("{total} players found:\n{text}")
                },
                json!({"count": total, "players": players}),
            )
        }
        "top_players" => {
            let top = store.top_players(
                opt_str(&args, "nationality"),
                opt_str(&args, "club"),
                opt_str(&args, "position_group"),
                limit_of(&args, 10),
            );
            let text = top
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    format!(
                        "{}. {} - Overall: {}, {}, {}, {}",
                        i + 1,
                        p.name,
                        p.overall.unwrap_or(0),
                        p.position,
                        p.club,
                        p.nationality
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            result(text, json!({"players": top}))
        }
        "competition_stats" => {
            let sums = store.competition_summary(
                opt_str(&args, "competition"),
                opt_int(&args.get("season").cloned().unwrap_or(Value::Null)),
            );
            let text = sums
                .iter()
                .map(|s| {
                    format!(
                        "{}: {:.2} goals/match, {} matches, home win rate {:.1}%",
                        s.competition, s.average_goals_per_match, s.matches, s.home_win_rate
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            result(text, json!({"competition_summaries": sums}))
        }
        "biggest_wins" => {
            let wins = store.biggest_wins(opt_str(&args, "competition"), limit_of(&args, 10));
            let text = wins
                .iter()
                .enumerate()
                .map(|(i, m)| format!("{}. {}", i + 1, m.display()))
                .collect::<Vec<_>>()
                .join("\n");
            result(text, json!({"biggest_wins": wins}))
        }
        "last_match" => {
            let (Some(a), Some(b)) = (opt_str(&args, "team_a"), opt_str(&args, "team_b")) else {
                return tool_error("last_match requires team_a and team_b");
            };
            let mut ms = store.head_to_head(a, b, None, None);
            ms.sort_by(|x, y| y.date.cmp(&x.date));
            match ms.first() {
                Some(m) => result(m.display(), json!({"match": m})),
                None => result(
                    format!("No matches between {a} and {b} in the dataset."),
                    json!({"match": Value::Null}),
                ),
            }
        }
        "query" => {
            let Some(q) = opt_str(&args, "question") else {
                return tool_error("query requires question");
            };
            let (text, structured) = store.answer_question(q);
            result(text, structured)
        }
        "dataset_info" => {
            let info = json!({
                "files": store.file_counts, "unique_matches": store.matches.len(),
                "duplicate_matches_removed": store.duplicates_removed,
                "players": store.players.len(), "teams": store.known_teams(),
            });
            result(
                format!(
                    "{} unique matches, {} players, {} teams ({} duplicates removed across files).",
                    store.matches.len(),
                    store.players.len(),
                    store.known_teams().len(),
                    store.duplicates_removed
                ),
                info,
            )
        }
        other => tool_error(&format!("unknown tool: {other}")),
    }
}

fn handle(store: &Store, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();
    let is_notification = id.is_none();
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let respond = |result: Value| -> Option<Value> {
        if is_notification {
            None
        } else {
            Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
        }
    };
    let error = |code: i64, msg: &str| -> Option<Value> {
        if is_notification {
            None
        } else {
            Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}))
        }
    };
    match method {
        "initialize" => respond(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2024-11-05"),
            "capabilities": {"tools": {}, "resources": {}},
            "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
        })),
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => respond(json!({})),
        "tools/list" => respond(json!({"tools": tool_definitions()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let called = call_tool(store, name, &args);
            respond(json!({
                "content": called.get("content").cloned().unwrap_or(json!([])),
                "structuredContent": called.get("structuredContent").cloned().unwrap_or(Value::Null),
                "isError": called.get("isError").and_then(Value::as_bool).unwrap_or(false)
            }))
        }
        "resources/list" => respond(json!({"resources": [
            {"uri": "bra://dataset", "name": "Dataset summary", "mimeType": "application/json"}
        ]})),
        "resources/read" => {
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            if uri == "bra://dataset" {
                let info = json!({"unique_matches": store.matches.len(), "players": store.players.len(),
                                  "duplicates_removed": store.duplicates_removed, "files": store.file_counts});
                respond(
                    json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": info.to_string()}]}),
                )
            } else {
                error(-32002, "unknown resource")
            }
        }
        _ => error(-32601, &format!("method not found: {method}")),
    }
}

/// Run the MCP server on stdin/stdout until EOF.
pub fn run_stdio(store: &Store) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({"jsonrpc": "2.0", "id": Value::Null,
                    "error": {"code": -32700, "message": format!("parse error: {e}")}});
                writeln!(out, "{resp}")?;
                out.flush()?;
                continue;
            }
        };
        if let Some(resp) = handle(store, &req) {
            writeln!(out, "{resp}")?;
            out.flush()?;
        }
    }
    Ok(())
}
