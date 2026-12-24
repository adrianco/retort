//! MCP server over stdio (JSON-RPC 2.0, newline-delimited).
//! Handles initialize / ping / tools/list / tools/call and graceful
//! empty responses for resources/prompts.

use crate::data::*;
use crate::json::{self, Value};
use crate::nl::answer_query;
use crate::query::*;
use std::io::{BufRead, Write};

fn tool_result(text: String, structured: Option<Value>) -> Value {
    let mut result = json::obj(vec![
        (
            "content",
            json::arr(vec![json::obj(vec![
                ("type", json::s("text")),
                ("text", json::s(text)),
            ])]),
        ),
        ("isError", Value::Bool(false)),
    ]);
    if let Some(v) = structured {
        if let Value::Obj(ref mut pairs) = result {
            pairs.push(("structuredContent".to_string(), v));
        }
    }
    result
}

fn tool_error(msg: impl Into<String>) -> Value {
    json::obj(vec![
        (
            "content",
            json::arr(vec![json::obj(vec![
                ("type", json::s("text")),
                ("text", json::s(msg.into())),
            ])]),
        ),
        ("isError", Value::Bool(true)),
    ])
}

fn schema(properties: Vec<(&str, &str)>, required: Vec<&str>) -> Value {
    json::obj(vec![
        ("type", json::s("object")),
        (
            "properties",
            json::obj(
                properties
                    .into_iter()
                    .map(|(k, d)| {
                        (
                            k,
                            json::obj(vec![
                                ("type", json::s("string")),
                                ("description", json::s(d)),
                            ]),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "required",
            json::arr(required.into_iter().map(json::s).collect()),
        ),
    ])
}

fn tools_list() -> Value {
    let def = |name: &str, desc: &str, props: Vec<(&str, &str)>, required: Vec<&str>| {
        json::obj(vec![
            ("name", json::s(name)),
            ("description", json::s(desc)),
            ("inputSchema", schema(props, required)),
        ])
    };
    json::arr(vec![
        def("search_matches", "Search matches by team, opponent, competition, season and/or date range.", vec![
            ("team", "Team name (any naming variant, e.g. 'Palmeiras-SP')"), ("opponent", "Opposing team name"),
            ("competition", "Brasileirao / Copa do Brasil / Copa Libertadores / Serie B / Serie C"),
            ("season", "Season year, e.g. 2019"), ("date_from", "ISO date yyyy-mm-dd"), ("date_to", "ISO date yyyy-mm-dd"),
            ("round", "Round number"), ("stage", "Tournament stage, e.g. 'final'"), ("limit", "Max results (default 20)")],
            vec![]),
        def("head_to_head", "Head-to-head record between two teams across all datasets.", vec![
            ("team_a", "First team"), ("team_b", "Second team")], vec!["team_a", "team_b"]),
        def("team_stats", "Win/draw/loss, goals and venue-split statistics for a team.", vec![
            ("team", "Team name"), ("season", "Season year (optional)"), ("competition", "Competition (optional)"),
            ("venue", "home, away or all (default all)")], vec!["team"]),
        def("standings", "League standings calculated from match results for a season.", vec![
            ("season", "Season year"), ("competition", "Competition (default Brasileirao Serie A)")], vec![]),
        def("search_players", "Search FIFA player data by name, nationality, club, position and/or minimum Overall.", vec![
            ("name", "Player name (substring)"), ("nationality", "e.g. Brazil"), ("club", "Club substring"),
            ("position", "e.g. ST, LW, GK"), ("position_group", "forward, midfielder, defender or goalkeeper"),
            ("min_overall", "Minimum Overall rating"), ("limit", "Max results (default 20)")], vec![]),
        def("competition_stats", "Aggregate statistics (matches, goals, home/away win rates) for a competition/season.", vec![
            ("competition", "Competition (optional, all if omitted)"), ("season", "Season year (optional)")], vec![]),
        def("biggest_wins", "Largest-margin matches, optionally filtered by competition/season.", vec![
            ("competition", "Competition (optional)"), ("season", "Season year (optional)"), ("limit", "Max results (default 10)")], vec![]),
        def("top_teams_by_goals", "Rank teams by goals scored in a season/competition.", vec![
            ("season", "Season year (optional)"), ("competition", "Competition (optional)"), ("limit", "Max results (default 10)")], vec![]),
        def("natural_language_query", "Answer a free-text natural-language question about Brazilian soccer (matches, teams, players, standings, statistics).", vec![
            ("question", "The question in plain English")], vec!["question"]),
        def("dataset_info", "Summary of all loaded datasets: file counts, seasons, distinct teams.", vec![], vec![]),
    ])
}

pub fn call_tool(store: &Store, name: &str, args: &Value) -> Value {
    let limit = args.arg_usize("limit").unwrap_or(20);
    match name {
        "search_matches" => {
            let matches = search_matches(
                store,
                &MatchQuery {
                    team: args.arg_str("team").map(|s| s.to_string()),
                    opponent: args.arg_str("opponent").map(|s| s.to_string()),
                    competition: args.arg_str("competition").map(|s| s.to_string()),
                    season: args.arg_i64("season").map(|v| v as i32),
                    date_from: args.arg_str("date_from").map(|s| s.to_string()),
                    date_to: args.arg_str("date_to").map(|s| s.to_string()),
                    round: args.arg_i64("round").map(|v| v as i32),
                    stage: args.arg_str("stage").map(|s| s.to_string()),
                    limit: Some(limit),
                },
            );
            let structured = json::obj(vec![
                ("count", json::i(matches.len() as i64)),
                (
                    "matches",
                    json::arr(matches.iter().map(match_to_json).collect()),
                ),
            ]);
            tool_result(format_matches("Matches", &matches), Some(structured))
        }
        "head_to_head" => {
            let (a, b) = match (args.arg_str("team_a"), args.arg_str("team_b")) {
                (Some(a), Some(b)) => (a.to_string(), b.to_string()),
                _ => return tool_error("head_to_head requires team_a and team_b"),
            };
            let h = head_to_head(store, &a, &b);
            let structured = json::obj(vec![
                ("team_a", json::s(&h.team_a)),
                ("team_b", json::s(&h.team_b)),
                ("a_wins", json::i(h.a_wins as i64)),
                ("b_wins", json::i(h.b_wins as i64)),
                ("draws", json::i(h.draws as i64)),
                ("a_goals", json::i(h.a_goals as i64)),
                ("b_goals", json::i(h.b_goals as i64)),
                (
                    "matches",
                    json::arr(h.matches.iter().map(match_to_json).collect()),
                ),
            ]);
            tool_result(format_h2h(&h), Some(structured))
        }
        "team_stats" => {
            let team = match args.arg_str("team") {
                Some(t) => t.to_string(),
                None => return tool_error("team_stats requires team"),
            };
            let stats = team_stats(
                store,
                &team,
                args.arg_i64("season").map(|v| v as i32),
                args.arg_str("competition"),
            );
            let venue = args.arg_str("venue");
            tool_result(
                format_stats(&format!("{} stats", stats.team), &stats, venue),
                Some(stats_to_json(&stats)),
            )
        }
        "standings" => {
            let (season, rows) = standings(
                store,
                args.arg_i64("season").map(|v| v as i32),
                args.arg_str("competition"),
            );
            let comp = args.arg_str("competition").unwrap_or("Brasileirao Serie A");
            let structured = json::obj(vec![
                ("season", json::i(season as i64)),
                ("competition", json::s(comp)),
                (
                    "standings",
                    json::arr(rows.iter().map(stats_to_json).collect()),
                ),
            ]);
            tool_result(format_standings(season, comp, &rows), Some(structured))
        }
        "search_players" => {
            let players = search_players(
                store,
                &PlayerQuery {
                    name: args.arg_str("name").map(|s| s.to_string()),
                    nationality: args.arg_str("nationality").map(|s| s.to_string()),
                    club: args.arg_str("club").map(|s| s.to_string()),
                    position: args.arg_str("position").map(|s| s.to_string()),
                    position_group: args.arg_str("position_group").map(|s| s.to_string()),
                    min_overall: args.arg_i64("min_overall").map(|v| v as i32),
                    limit: Some(limit),
                },
            );
            let structured = json::obj(vec![
                ("count", json::i(players.len() as i64)),
                (
                    "players",
                    json::arr(players.iter().map(player_to_json).collect()),
                ),
            ]);
            tool_result(format_players("Players", &players), Some(structured))
        }
        "competition_stats" => {
            let stats = competition_stats(
                store,
                args.arg_str("competition"),
                args.arg_i64("season").map(|v| v as i32),
            );
            tool_result(format_competition_stats(&stats), None)
        }
        "biggest_wins" => {
            let wins = biggest_wins(
                store,
                args.arg_str("competition"),
                args.arg_i64("season").map(|v| v as i32),
                limit,
            );
            tool_result(format_matches("Biggest wins", &wins), None)
        }
        "top_teams_by_goals" => {
            let mut rows = all_team_stats(
                store,
                args.arg_i64("season").map(|v| v as i32),
                args.arg_str("competition"),
            );
            rows.sort_by(|a, b| b.goals_for.cmp(&a.goals_for));
            rows.truncate(limit);
            let mut out = String::from("Teams by goals scored\n");
            for r in &rows {
                out.push_str(&format!(
                    "- {}: {} goals in {} matches ({}W {}D {}L)\n",
                    r.team, r.goals_for, r.played, r.wins, r.draws, r.losses
                ));
            }
            tool_result(out, None)
        }
        "natural_language_query" => match args.arg_str("question") {
            Some(q) => tool_result(answer_query(store, q), None),
            None => tool_error("natural_language_query requires question"),
        },
        "dataset_info" => tool_result(dataset_info(store), None),
        _ => tool_error(format!("unknown tool: {}", name)),
    }
}

fn response(id: &Value, result: Value) -> String {
    json::to_json(&json::obj(vec![
        ("jsonrpc", json::s("2.0")),
        ("id", id.clone()),
        ("result", result),
    ]))
}
fn error_response(id: &Value, code: i64, message: &str) -> String {
    json::to_json(&json::obj(vec![
        ("jsonrpc", json::s("2.0")),
        ("id", id.clone()),
        (
            "error",
            json::obj(vec![("code", json::i(code)), ("message", json::s(message))]),
        ),
    ]))
}

pub fn handle_request(store: &Store, req: &Value) -> Option<String> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let is_notification =
        id == Value::Null && !req.get("id").is_some_and(|v| matches!(v, Value::Null));
    let _ = is_notification;
    let has_id = req.get("id").is_some();
    match method {
        "initialize" => {
            let params = req.get("params");
            let version = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or("2024-11-05");
            Some(response(
                &id,
                json::obj(vec![
                    ("protocolVersion", json::s(version)),
                    (
                        "capabilities",
                        json::obj(vec![("tools", json::obj(vec![]))]),
                    ),
                    (
                        "serverInfo",
                        json::obj(vec![
                            ("name", json::s("brazilian-soccer-mcp")),
                            ("version", json::s(env!("CARGO_PKG_VERSION"))),
                        ]),
                    ),
                ]),
            ))
        }
        "ping" => Some(response(&id, json::obj(vec![]))),
        "tools/list" => Some(response(&id, json::obj(vec![("tools", tools_list())]))),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or(json::obj(vec![]));
            if name.is_empty() {
                Some(error_response(
                    &id,
                    -32602,
                    "tools/call requires params.name",
                ))
            } else {
                Some(response(&id, call_tool(store, name, &args)))
            }
        }
        "resources/list" => Some(response(
            &id,
            json::obj(vec![("resources", json::arr(vec![]))]),
        )),
        "prompts/list" => Some(response(
            &id,
            json::obj(vec![("prompts", json::arr(vec![]))]),
        )),
        "notifications/initialized" | "notifications/cancelled" => None,
        _ if method.starts_with("notifications/") => None,
        _ if !has_id => None,
        _ => Some(error_response(
            &id,
            -32601,
            &format!("method not found: {}", method),
        )),
    }
}

pub fn run(store: Store) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("read error: {}", e);
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        match json::parse_json(&line) {
            Ok(req) => {
                if let Some(resp) = handle_request(&store, &req) {
                    writeln!(out, "{}", resp)?;
                    out.flush()?;
                }
            }
            Err(e) => {
                writeln!(
                    out,
                    "{}",
                    error_response(&Value::Null, -32700, &format!("parse error: {}", e))
                )?;
                out.flush()?;
            }
        }
    }
    Ok(())
}
