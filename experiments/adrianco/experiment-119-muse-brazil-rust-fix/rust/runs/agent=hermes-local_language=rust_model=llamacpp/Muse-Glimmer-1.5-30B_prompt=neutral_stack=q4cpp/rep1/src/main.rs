//! MCP server (JSON-RPC 2.0 over newline-delimited stdio) for Brazilian
//! soccer data. Loads `data/kaggle/` (override with --data-dir or
//! BRAZILIAN_SOCCER_DATA_DIR) once at startup and answers tool calls
//! from the in-memory store in the library crate.

use brazilian_soccer_mcp::*;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn arg_str<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].as_str())
}

fn s<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
}
fn i(args: &Value, key: &str) -> Option<i32> {
    args.get(key).and_then(|v| v.as_i64()).map(|v| v as i32)
}
fn limit(args: &Value) -> usize {
    args.get("limit")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(20)
        .max(1)
}

fn tool(name: &str, description: &str, properties: Value, required: Vec<&str>) -> Value {
    json!({"name": name, "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": required}})
}

fn tools_list() -> Value {
    let str_prop = |desc: &str| json!({"type": "string", "description": desc});
    let int_prop = |desc: &str| json!({"type": "integer", "description": desc});
    let list = vec![
        tool("search_matches", "Search matches by team, opponent, competition, season and/or date range (YYYY-MM-DD).", json!({
            "team": str_prop("Team (home or away), e.g. Flamengo"),
            "opponent": str_prop("Second team, for head-to-head searches"),
            "competition": str_prop("Brasileirão, Copa do Brasil, Libertadores, Serie A/B/C"),
            "season": int_prop("Season year, e.g. 2023"),
            "date_from": str_prop("Earliest date, YYYY-MM-DD"),
            "date_to": str_prop("Latest date, YYYY-MM-DD"),
            "limit": int_prop("Maximum results (default 20)")
        }), vec![]),
        tool("head_to_head", "Head-to-head record and matches between two teams, with win/draw counts.", json!({
            "team_a": str_prop("First team"), "team_b": str_prop("Second team"),
            "competition": str_prop("Optional competition filter"), "season": int_prop("Optional season"),
            "limit": int_prop("Maximum matches (default 20)")
        }), vec!["team_a", "team_b"]),
        tool("team_stats", "Win/draw/loss, goals, points and home/away split for a team, optionally by season or competition.", json!({
            "team": str_prop("Team name"), "season": int_prop("Optional season"),
            "competition": str_prop("Optional competition")
        }), vec!["team"]),
        tool("standings", "Calculated standings for a season and competition (default Brasileirao).", json!({
            "season": int_prop("Season year"), "competition": str_prop("Optional competition, default Brasileirao"),
            "limit": int_prop("Maximum rows (default 20)")
        }), vec!["season"]),
        tool("search_players", "Search FIFA player data by name, nationality, club, position and/or minimum overall rating.", json!({
            "name": str_prop("Name substring"), "nationality": str_prop("e.g. Brazil"),
            "club": str_prop("Club substring, e.g. Flamengo or Internacional"),
            "position": str_prop("e.g. ST, LW, GK"), "min_overall": int_prop("Minimum Overall"),
            "limit": int_prop("Maximum results (default 20)")
        }), vec![]),
        tool("biggest_wins", "Largest-margin victories, optionally filtered by competition/season.", json!({
            "competition": str_prop("Optional competition"), "season": int_prop("Optional season"),
            "limit": int_prop("Maximum results (default 10)")
        }), vec![]),
        tool("competition_stats", "Aggregate statistics: matches, total and average goals, home/away win and draw counts.", json!({
            "competition": str_prop("Optional competition"), "season": int_prop("Optional season")
        }), vec![]),
        tool("dataset_info", "Per-file row counts and totals for the loaded datasets.", json!({}), vec![]),
        tool("ask", "Answer a natural-language question (standings, head-to-head, team/player stats, averages, biggest wins).", json!({
            "question": str_prop("Natural-language question")
        }), vec!["question"]),
    ];
    json!({"tools": list})
}

fn matches_text(ms: &[&Match]) -> String {
    ms.iter()
        .map(|m| m.describe())
        .collect::<Vec<_>>()
        .join("\n")
}

fn call_tool(store: &Store, name: &str, args: &Value) -> Result<Value, String> {
    let structured = |text: String, data: Value| {
        json!({
            "content": [{"type": "text", "text": text}],
            "structuredContent": data,
            "isError": false,
        })
    };
    match name {
        "search_matches" => {
            let ms = store.search_matches(
                s(args, "team"),
                s(args, "opponent"),
                s(args, "competition"),
                i(args, "season"),
                s(args, "date_from"),
                s(args, "date_to"),
                limit(args),
            );
            let text = if ms.is_empty() {
                "No matches found.".to_string()
            } else {
                matches_text(&ms)
            };
            Ok(structured(
                text,
                json!({"count": ms.len(), "matches": ms.iter().map(|m| m.to_value()).collect::<Vec<_>>() }),
            ))
        }
        "head_to_head" => {
            let (a, b) = (
                s(args, "team_a").ok_or("team_a is required")?,
                s(args, "team_b").ok_or("team_b is required")?,
            );
            let v =
                store.head_to_head(a, b, s(args, "competition"), i(args, "season"), limit(args));
            let text = format!(
                "{} vs {}: {} wins for {}, {} wins for {}, {} draws ({} matches shown)",
                a, b, v["team_a_wins"], a, v["team_b_wins"], b, v["draws"], v["count"]
            );
            Ok(structured(text, v))
        }
        "team_stats" => {
            let team = s(args, "team").ok_or("team is required")?;
            let stats = store.team_stats(team, i(args, "season"), s(args, "competition"));
            Ok(structured(
                format!(
                    "{}: {} played, {}W {}D {}L, {} GF, {} GA, {} pts, win rate {:.1}%",
                    team,
                    stats.played,
                    stats.wins,
                    stats.draws,
                    stats.losses,
                    stats.gf,
                    stats.ga,
                    stats.points(),
                    stats.win_rate()
                ),
                json!({"team": team, "season": i(args, "season"), "competition": s(args, "competition"), "stats": stats.to_value()}),
            ))
        }
        "standings" => {
            let season = i(args, "season").ok_or("season is required")?;
            let mut rows = store.standings(
                season,
                Some(s(args, "competition").unwrap_or("Brasileirão")),
            );
            rows.truncate(limit(args));
            let text = rows
                .iter()
                .map(|r| {
                    format!(
                        "{}. {} - {} pts ({}W, {}D, {}L)",
                        r["position"],
                        r["team"].as_str().unwrap_or(""),
                        r["points"],
                        r["wins"],
                        r["draws"],
                        r["losses"]
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(structured(
                text,
                json!({"season": season, "competition": s(args, "competition"), "standings": rows}),
            ))
        }
        "search_players" => {
            let ps = store.search_players(
                s(args, "name"),
                s(args, "nationality"),
                s(args, "club"),
                s(args, "position"),
                i(args, "min_overall"),
                limit(args),
            );
            let text = if ps.is_empty() {
                "No players found.".to_string()
            } else {
                ps.iter()
                    .map(|p| {
                        format!(
                            "{} - Overall: {}, Position: {}, Club: {}, Nationality: {}",
                            p.name,
                            p.overall.unwrap_or(0),
                            p.position,
                            p.club,
                            p.nationality
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            Ok(structured(
                text,
                json!({"count": ps.len(), "players": ps.iter().map(|p| p.to_value()).collect::<Vec<_>>() }),
            ))
        }
        "biggest_wins" => {
            let ms = store.biggest_wins(s(args, "competition"), i(args, "season"), limit(args));
            Ok(structured(
                if ms.is_empty() {
                    "No matches found.".into()
                } else {
                    matches_text(&ms)
                },
                json!({"count": ms.len(), "matches": ms.iter().map(|m| m.to_value()).collect::<Vec<_>>() }),
            ))
        }
        "competition_stats" => {
            let v = store.competition_stats(s(args, "competition"), i(args, "season"));
            Ok(structured(
                format!(
                    "{} matches, {:.2} goals/match, home win rate {:.1}%, away win rate {:.1}%",
                    v["matches"],
                    v["average_goals_per_match"].as_f64().unwrap_or(0.0),
                    v["home_win_rate"].as_f64().unwrap_or(0.0),
                    v["away_win_rate"].as_f64().unwrap_or(0.0)
                ),
                v,
            ))
        }
        "dataset_info" => {
            let v = store.dataset_info();
            Ok(structured(v.to_string(), v))
        }
        "ask" => {
            let q = s(args, "question").ok_or("question is required")?;
            Ok(structured(
                ask_text(store, q),
                json!({"question": q, "answer": ask_text(store, q)}),
            ))
        }
        _ => Err(format!("unknown tool: {}", name)),
    }
}

fn year_in(q: &str) -> Option<i32> {
    q.split(|c: char| !c.is_ascii_digit())
        .filter(|t| t.len() == 4)
        .find_map(|t| t.parse().ok())
}
/// Heuristic natural-language routing for the `ask` tool: standings,
/// biggest wins / averages, head-to-head (A vs B), team stats, players.
fn ask_text(store: &Store, q: &str) -> String {
    let low = fold(q);
    if low.contains("standings") || low.contains("who won") || low.contains("champion") {
        return match year_in(q) {
            Some(y) => store
                .standings(y, Some("Brasileirão"))
                .iter()
                .take(5)
                .map(|r| {
                    format!(
                        "{}. {} - {} pts",
                        r["position"],
                        r["team"].as_str().unwrap_or(""),
                        r["points"]
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            None => "Which season? e.g. 'Who won the 2019 Brasileirão?'".into(),
        };
    }
    if low.contains("biggest") || low.contains("largest") {
        let ms = store.biggest_wins(None, year_in(q), 5);
        return if ms.is_empty() {
            "No matches found.".into()
        } else {
            matches_text(&ms)
        };
    }
    if low.contains("average goals")
        || low.contains("goals per match")
        || low.contains("home win rate")
    {
        let v = store.competition_stats(
            if low.contains("libertadores") {
                Some("Libertadores")
            } else if low.contains("copa") {
                Some("Copa do Brasil")
            } else {
                Some("Brasileirão")
            },
            year_in(q),
        );
        return format!(
            "Average goals per match: {:.2} ({} matches, home win rate {:.1}%)",
            v["average_goals_per_match"].as_f64().unwrap_or(0.0),
            v["matches"],
            v["home_win_rate"].as_f64().unwrap_or(0.0)
        );
    }
    if let Some((a, b)) = q.split_once(" vs ") {
        return match store.last_match_between(a.trim(), b.trim()) {
            Some(m) => format!(
                "Last {} vs {}: {} ({}-{} {})",
                a.trim(),
                b.trim(),
                m.date,
                m.home_team,
                m.away_team,
                if m.home_goal > m.away_goal {
                    m.home_team.clone()
                } else if m.away_goal > m.home_goal {
                    m.away_team.clone()
                } else {
                    "draw".into()
                }
            ),
            None => format!(
                "No matches between {} and {} in the dataset.",
                a.trim(),
                b.trim()
            ),
        };
    }
    if low.contains("player")
        || low.contains("highest-rated")
        || low.contains("top") && low.contains("player")
    {
        let ps = store.search_players(
            None,
            if low.contains("brazil") || low.contains("brazilian") {
                Some("Brazil")
            } else {
                None
            },
            None,
            None,
            None,
            5,
        );
        return if ps.is_empty() {
            "No players found.".into()
        } else {
            ps.iter()
                .map(|p| {
                    format!(
                        "{} - Overall: {}, {}, {}",
                        p.name,
                        p.overall.unwrap_or(0),
                        p.position,
                        p.club
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
    }
    "Try tools: search_matches, head_to_head, team_stats, standings, search_players, biggest_wins, competition_stats.".into()
}

fn handle(store: &Store, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    if req.get("method").is_none() || method.starts_with("notifications/") {
        return None;
    }
    let result = |v: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": v}));
    let error = |code: i32, msg: String| {
        Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}))
    };
    match method {
        "initialize" => result(json!({
            "protocolVersion": req.get("params").and_then(|p| p.get("protocolVersion")).cloned().unwrap_or(json!("2024-11-05")),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "brazilian-soccer-mcp", "version": env!("CARGO_PKG_VERSION")}
        })),
        "ping" => result(json!({})),
        "tools/list" => result(tools_list()),
        "tools/call" => {
            let name = req
                .get("params")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            let args = req
                .get("params")
                .and_then(|p| p.get("arguments"))
                .cloned()
                .unwrap_or(json!({}));
            match call_tool(store, name, &args) {
                Ok(content) => result(
                    json!({"content": content["content"], "structuredContent": content.get("structuredContent").cloned().unwrap_or(Value::Null), "isError": false}),
                ),
                Err(e) => {
                    result(json!({"content": [{"type": "text", "text": e}], "isError": true}))
                }
            }
        }
        _ => error(-32601, format!("method not found: {}", method)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = arg_str(&args, "--data-dir")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("BRAZILIAN_SOCCER_DATA_DIR")
                .ok()
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("data/kaggle"));
    eprintln!("brazilian-soccer-mcp: loading {}", dir.display());
    let store = Store::load_from_dir(&dir);
    eprintln!(
        "loaded {} matches (deduped), {} players",
        store.matches.len(),
        store.players.len()
    );
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(
                out,
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}})
            );
            let _ = out.flush();
            continue;
        };
        if let Some(resp) = handle(&store, &req) {
            let _ = writeln!(out, "{}", serde_json::to_string(&resp).unwrap());
            let _ = out.flush();
        }
    }
}
