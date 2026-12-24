//! MCP server over stdio (newline-delimited JSON-RPC 2.0).
//! Implements initialize / ping / tools/list / tools/call. Data dir from
//! $DATA_DIR (default: data/kaggle relative to the working directory).

use std::io::{BufRead, Write};
use std::path::PathBuf;

use brazilian_soccer_mcp::json::{self, Json};
use brazilian_soccer_mcp::normalize::parse_date;
use brazilian_soccer_mcp::{Dataset, PlayerQuery, Query};

fn str_arg(args: &Json, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}
fn int_arg(args: &Json, key: &str) -> Option<i32> {
    args.get(key).and_then(|v| v.as_i64()).map(|v| v as i32)
}
fn bool_arg(args: &Json, key: &str) -> bool {
    args.get(key).is_some_and(|v| v.as_bool().unwrap_or(false))
}
fn parse_date_arg(args: &Json, key: &str) -> Option<String> {
    str_arg(args, key).and_then(|s| parse_date(&s))
}

fn matches_json(matches: &[brazilian_soccer_mcp::Match]) -> Json {
    Json::Array(matches.iter().map(|m| m.to_json()).collect())
}
fn players_json(players: &[brazilian_soccer_mcp::Player]) -> Json {
    Json::Array(players.iter().map(|p| p.to_json()).collect())
}

fn tool_result(text: String, structured: Option<Json>) -> Json {
    let mut r = Json::obj();
    let content = Json::Array(vec![{
        let mut t = Json::obj();
        t.push("type", Json::String("text".into()));
        t.push("text", Json::String(text));
        t
    }]);
    r.push("content", content);
    if let Some(s) = structured {
        r.push("structuredContent", s);
    }
    r
}

fn schema(props: Vec<(&str, &str, &str)>) -> Json {
    // (name, type, description)
    let mut props_obj = Json::obj();
    if let Json::Object(m) = &mut props_obj {
        for (name, ty, desc) in props {
            let mut p = Json::obj();
            p.push("type", Json::String(ty.into()));
            p.push("description", Json::String(desc.into()));
            m.insert(name.to_string(), p);
        }
    }
    let mut s = Json::obj();
    s.push("type", Json::String("object".into()));
    s.push("properties", props_obj);
    s
}

fn tools_list() -> Vec<Json> {
    let mk = |name: &str, desc: &str, props: Vec<(&str, &str, &str)>| -> Json {
        let mut t = Json::obj();
        t.push("name", Json::String(name.into()));
        t.push("description", Json::String(desc.into()));
        t.push("inputSchema", schema(props));
        t
    };
    vec![
        mk("find_matches", "Find matches by team, opponent, competition, season, or date range.", vec![
            ("team", "string", "Team name, e.g. Flamengo or Palmeiras-SP"),
            ("opponent", "string", "Second team for head-to-head filtering"),
            ("competition", "string", "Brasileirao, Copa do Brasil, Copa Libertadores, Serie B, Serie C"),
            ("season", "integer", "Season year, e.g. 2023"),
            ("date_from", "string", "Inclusive start date YYYY-MM-DD or DD/MM/YYYY"),
            ("date_to", "string", "Inclusive end date YYYY-MM-DD or DD/MM/YYYY"),
            ("home_only", "boolean", "Only matches where team played at home"),
            ("away_only", "boolean", "Only matches where team played away"),
            ("limit", "integer", "Maximum matches to return"),
        ]),
        mk("head_to_head", "Head-to-head record and match list between two teams (deduplicated across sources).", vec![
            ("team_a", "string", "First team"),
            ("team_b", "string", "Second team"),
        ]),
        mk("team_stats", "Wins/draws/losses and goals for a team, optionally filtered by season, competition, home/away.", vec![
            ("team", "string", "Team name"),
            ("season", "integer", "Season year"),
            ("competition", "string", "Competition filter"),
            ("home_only", "boolean", "Home matches only"),
            ("away_only", "boolean", "Away matches only"),
        ]),
        mk("standings", "Competition standings calculated from match results for a season (deduplicated).", vec![
            ("competition", "string", "Brasileirao, Copa do Brasil, Copa Libertadores, Serie B, Serie C"),
            ("season", "integer", "Season year"),
        ]),
        mk("search_players", "Search FIFA player database by name, nationality, club, position, or minimum overall.", vec![
            ("name", "string", "Player name substring"),
            ("nationality", "string", "e.g. Brazil"),
            ("club", "string", "Club substring"),
            ("position", "string", "e.g. ST, GK, LW"),
            ("min_overall", "integer", "Minimum Overall rating"),
            ("limit", "integer", "Maximum players to return"),
        ]),
        mk("top_players", "Highest-rated players, optionally by nationality or club.", vec![
            ("nationality", "string", "e.g. Brazil"),
            ("club", "string", "Club substring"),
            ("limit", "integer", "Maximum players (default 10)"),
        ]),
        mk("competitions_for_team", "Competitions a team appears in across all datasets.", vec![
            ("team", "string", "Team name"),
        ]),
        mk("biggest_wins", "Largest victories, optionally restricted to a competition.", vec![
            ("competition", "string", "Competition filter"),
            ("limit", "integer", "Maximum matches (default 10)"),
        ]),
        mk("averages", "Goals per match, home win rate and draw rate for a competition/season.", vec![
            ("competition", "string", "Competition filter"),
            ("season", "integer", "Season year"),
        ]),
        mk("dataset_info", "Counts of loaded matches, players and per-file rows.", vec![]),
        mk("ask", "Answer a natural-language question about Brazilian soccer using all datasets.", vec![
            ("question", "string", "The question in plain English"),
        ]),
    ]
}

fn call_tool(ds: &Dataset, name: &str, args: &Json) -> Result<Json, String> {
    Ok(match name {
        "find_matches" => {
            let q = Query {
                team: str_arg(args, "team"),
                opponent: str_arg(args, "opponent"),
                competition: str_arg(args, "competition"),
                season: int_arg(args, "season"),
                date_from: parse_date_arg(args, "date_from"),
                date_to: parse_date_arg(args, "date_to"),
                home_only: bool_arg(args, "home_only"),
                away_only: bool_arg(args, "away_only"),
                limit: args
                    .get("limit")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as usize),
            };
            let ms = ds.find_matches(&q);
            let text = ds.format_matches(&ms, "Matches");
            tool_result(text, Some(matches_json(&ms)))
        }
        "head_to_head" => {
            let (a, b) = (
                str_arg(args, "team_a").ok_or("team_a is required")?,
                str_arg(args, "team_b").ok_or("team_b is required")?,
            );
            let text = ds.format_head_to_head(&a, &b);
            let (ms, sa, sb, draws) = ds.head_to_head(&a, &b);
            let mut s = Json::obj();
            s.push("team_a", sa.to_json());
            s.push("team_b", sb.to_json());
            s.push("draws", Json::Number(draws.to_string()));
            s.push("matches", matches_json(&ms));
            tool_result(text, Some(s))
        }
        "team_stats" => {
            let team = str_arg(args, "team").ok_or("team is required")?;
            let comp = str_arg(args, "competition");
            let st = ds.team_stats(
                &team,
                int_arg(args, "season"),
                comp.as_deref(),
                bool_arg(args, "home_only"),
                bool_arg(args, "away_only"),
            );
            tool_result(
                brazilian_soccer_mcp::format_team_stats(
                    &team,
                    &st,
                    int_arg(args, "season"),
                    comp.as_deref(),
                ),
                Some(st.to_json()),
            )
        }
        "standings" => {
            let comp = str_arg(args, "competition").ok_or("competition is required")?;
            let season = int_arg(args, "season").ok_or("season is required")?;
            let rows = ds.standings(&comp, season);
            let text = brazilian_soccer_mcp::format_standings(&comp, season, &rows);
            tool_result(
                text,
                Some(Json::Array(rows.iter().map(|r| r.to_json()).collect())),
            )
        }
        "search_players" => {
            let q = PlayerQuery {
                name: str_arg(args, "name"),
                nationality: str_arg(args, "nationality"),
                club: str_arg(args, "club"),
                position: str_arg(args, "position"),
                min_overall: args.get("min_overall").and_then(|v| v.as_i64()),
                limit: args
                    .get("limit")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as usize),
            };
            let found = ds.search_players(&q);
            tool_result(
                brazilian_soccer_mcp::format_players(&found, "Players"),
                Some(players_json(&found)),
            )
        }
        "top_players" => {
            let q = PlayerQuery {
                nationality: str_arg(args, "nationality"),
                club: str_arg(args, "club"),
                limit: Some(args.get("limit").and_then(|v| v.as_i64()).unwrap_or(10) as usize),
                ..Default::default()
            };
            let found = ds.search_players(&q);
            tool_result(
                brazilian_soccer_mcp::format_players(&found, "Top-rated players"),
                Some(players_json(&found)),
            )
        }
        "competitions_for_team" => {
            let team = str_arg(args, "team").ok_or("team is required")?;
            let comps = ds.competitions_for_team(&team);
            let text = if comps.is_empty() {
                format!("No matches found for {team}.")
            } else {
                let lines: Vec<String> = comps
                    .iter()
                    .map(|(c, n)| format!("- {c}: {n} matches"))
                    .collect();
                format!("Competitions played in by {team}:\n{}", lines.join("\n"))
            };
            let mut arr = Vec::new();
            for (c, n) in comps {
                let mut e = Json::obj();
                e.push("competition", Json::String(c));
                e.push("matches", Json::Number(n.to_string()));
                arr.push(e);
            }
            tool_result(text, Some(Json::Array(arr)))
        }
        "biggest_wins" => {
            let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(10) as usize;
            let ms = ds.biggest_wins(str_arg(args, "competition").as_deref(), limit);
            tool_result(
                ds.format_matches(&ms, "Biggest victories"),
                Some(matches_json(&ms)),
            )
        }
        "averages" => {
            let comp = str_arg(args, "competition");
            let (n, avg, hw, dr) = ds.averages(comp.as_deref(), int_arg(args, "season"));
            let mut s = Json::obj();
            s.push("matches", Json::Number(n.to_string()));
            s.push("average_goals_per_match", Json::Number(format!("{avg:.4}")));
            s.push("home_win_rate", Json::Number(format!("{hw:.4}")));
            s.push("draw_rate", Json::Number(format!("{dr:.4}")));
            tool_result(
                format!("Average goals per match: {avg:.2} over {n} matches (home win rate {:.1}%, draw rate {:.1}%)", hw * 100.0, dr * 100.0),
                Some(s),
            )
        }
        "dataset_info" => tool_result(
            format!(
                "{} matches, {} players loaded from {} source files.",
                ds.matches.len(),
                ds.players.len(),
                ds.sources.len()
            ),
            Some(ds.info_json()),
        ),
        "ask" => {
            let q = str_arg(args, "question").ok_or("question is required")?;
            tool_result(ds.ask(&q), None)
        }
        other => return Err(format!("unknown tool: {other}")),
    })
}

fn result_response(id: Json, result: Json) -> String {
    let mut o = Json::obj();
    o.push("jsonrpc", Json::String("2.0".into()));
    o.push("id", id);
    o.push("result", result);
    json::stringify(&o)
}

fn error_response(id: Json, code: i64, message: String) -> String {
    let mut err = Json::obj();
    err.push("code", Json::Number(code.to_string()));
    err.push("message", Json::String(message));
    let mut o = Json::obj();
    o.push("jsonrpc", Json::String("2.0".into()));
    o.push("id", id);
    o.push("error", err);
    json::stringify(&o)
}

fn handle(ds: &Dataset, req: Json) -> Option<String> {
    let id = req.get("id").cloned().unwrap_or(Json::Null);
    let method = req
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let params = req.get("params").cloned().unwrap_or(Json::obj());
    if !matches!(
        method.as_str(),
        "initialize" | "ping" | "tools/list" | "tools/call"
    ) {
        // Notifications (no id) get no response; other unknown methods error.
        return if id == Json::Null {
            None
        } else {
            Some(error_response(
                id,
                -32601,
                format!("method not found: {method}"),
            ))
        };
    }
    let result = match method.as_str() {
        "initialize" => {
            let mut r = Json::obj();
            r.push(
                "protocolVersion",
                Json::String(
                    params
                        .get("protocolVersion")
                        .and_then(|v| v.as_str())
                        .unwrap_or("2024-11-05")
                        .to_string(),
                ),
            );
            let mut caps = Json::obj();
            caps.push("tools", Json::obj());
            r.push("capabilities", caps);
            let mut info = Json::obj();
            info.push("name", Json::String("brazilian-soccer-mcp".into()));
            info.push("version", Json::String(env!("CARGO_PKG_VERSION").into()));
            r.push("serverInfo", info);
            Ok(r)
        }
        "ping" => Ok(Json::obj()),
        "tools/list" => {
            let mut r = Json::obj();
            r.push("tools", Json::Array(tools_list()));
            Ok(r)
        }
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let args = params.get("arguments").cloned().unwrap_or(Json::obj());
            match call_tool(ds, &name, &args) {
                Ok(r) => Ok(r),
                Err(msg) => {
                    // MCP convention: tool errors are results with isError, not protocol errors.
                    let mut r = tool_result(msg, None);
                    r.push("isError", Json::Bool(true));
                    Ok(r)
                }
            }
        }
        _ => unreachable!(),
    };
    Some(match result {
        Ok(r) => result_response(id, r),
        Err(e) => error_response(id, -32603, e),
    })
}

fn main() {
    let data_dir = std::env::var("DATA_DIR").unwrap_or_else(|_| "data/kaggle".to_string());
    let ds = match Dataset::load_dir(&PathBuf::from(data_dir)) {
        Ok(ds) => ds,
        Err(e) => {
            eprintln!("failed to load data: {e}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "loaded {} matches, {} players",
        ds.matches.len(),
        ds.players.len()
    );
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let response = match json::parse(&line) {
            Ok(req) => handle(&ds, req),
            Err(e) => Some(error_response(
                Json::Null,
                -32700,
                format!("parse error: {e}"),
            )),
        };
        if let Some(resp) = response {
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
    }
}
