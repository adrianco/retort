//! Feature: MCP server protocol
//! The server speaks newline-delimited JSON-RPC 2.0 and exposes soccer query tools.

mod common;

use brazilian_soccer_mcp::mcp::{self, PROTOCOL_VERSION};
use brazilian_soccer_mcp::tools;
use serde_json::{Value, json};

fn request(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
}

fn call(name: &str, arguments: Value) -> String {
    request("tools/call", json!({"name": name, "arguments": arguments}))
}

fn reply(line: &str) -> Value {
    let raw = mcp::handle_line(common::db(), line).expect("request should be answered");
    serde_json::from_str(&raw).expect("response should be valid JSON")
}

fn tool_text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content")
}

#[test]
fn given_initialize_when_called_then_protocol_version_and_tool_capability_are_advertised() {
    let response = reply(&request("initialize", json!({})));
    assert_eq!(response["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert!(response["result"]["capabilities"]["tools"].is_object());
    assert_eq!(
        response["result"]["serverInfo"]["name"],
        "brazilian-soccer-mcp"
    );
}

#[test]
fn given_tools_list_when_called_then_every_query_tool_is_described_with_a_schema() {
    let response = reply(&request("tools/list", json!({})));
    let names: Vec<&str> = response["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for expected in [
        "search_matches",
        "team_stats",
        "head_to_head",
        "standings",
        "league_stats",
        "biggest_wins",
        "search_players",
        "dataset_info",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }
    for tool in response["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
    }
}

#[test]
fn given_a_head_to_head_question_when_tool_called_then_a_readable_answer_is_returned() {
    let response = reply(&call(
        "head_to_head",
        json!({"team_a": "Flamengo", "team_b": "Fluminense", "limit": 2}),
    ));
    assert_eq!(response["result"]["isError"], false);
    let text = tool_text(&response);
    assert!(
        text.starts_with("Head-to-head Flamengo vs Fluminense"),
        "{text}"
    );
    assert!(text.contains("wins"));
}

#[test]
fn given_a_standings_request_when_tool_called_then_the_2019_champion_is_first() {
    let response = reply(&call("standings", json!({"season": 2019})));
    let text = tool_text(&response);
    assert!(text.contains("1. Flamengo-RJ - 90 pts"), "{text}");
}

#[test]
fn given_a_team_stats_request_when_tool_called_then_home_and_away_splits_are_reported() {
    let response = reply(&call(
        "team_stats",
        json!({"team": "Corinthians", "season": 2022, "competition": "Brasileirão"}),
    ));
    let text = tool_text(&response);
    assert!(text.contains("Home:") && text.contains("Away:"), "{text}");
    assert!(text.contains("Matches: 38"), "{text}");
}

#[test]
fn given_a_player_question_when_tool_called_then_players_are_listed_by_rating() {
    let response = reply(&call(
        "search_players",
        json!({"nationality": "Brazil", "club": "Real Madrid"}),
    ));
    let text = tool_text(&response);
    assert!(text.contains("Casemiro"), "{text}");
}

#[test]
fn given_a_missing_required_argument_when_tool_called_then_an_in_band_tool_error_is_returned() {
    let response = reply(&call("standings", json!({})));
    assert_eq!(response["result"]["isError"], true);
    assert!(tool_text(&response).contains("'season' is required"));
}

#[test]
fn given_an_invalid_date_when_tool_called_then_the_error_names_the_field() {
    let response = reply(&call(
        "search_matches",
        json!({"team": "Palmeiras", "date_from": "31/02/2020"}),
    ));
    assert_eq!(response["result"]["isError"], true);
    assert!(tool_text(&response).contains("date_from"));
}

#[test]
fn given_an_inverted_date_range_when_tool_called_then_it_is_rejected() {
    let response = reply(&call(
        "search_matches",
        json!({"team": "Palmeiras", "date_from": "2020-01-01", "date_to": "2019-01-01"}),
    ));
    assert_eq!(response["result"]["isError"], true);
}

#[test]
fn given_wrongly_typed_argument_when_tool_called_then_the_error_names_the_field() {
    let response = reply(&call("biggest_wins", json!({"limit": "ten"})));
    assert_eq!(response["result"]["isError"], true);
    assert!(tool_text(&response).contains("'limit' must be an integer"));
}

#[test]
fn given_an_unknown_tool_when_called_then_a_protocol_error_is_returned() {
    let response = reply(&call("no_such_tool", json!({})));
    assert_eq!(response["error"]["code"], -32602);
}

#[test]
fn given_an_unknown_method_when_called_then_method_not_found_is_returned() {
    let response = reply(&request("resources/list", json!({})));
    assert_eq!(response["error"]["code"], -32601);
}

#[test]
fn given_malformed_json_when_received_then_parse_error_is_returned() {
    let response = reply("{not json");
    assert_eq!(response["error"]["code"], -32700);
    assert!(response["id"].is_null());
}

#[test]
fn given_a_notification_when_received_then_no_response_is_sent() {
    let line = json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string();
    assert!(mcp::handle_line(common::db(), &line).is_none());
}

#[test]
fn given_a_request_without_method_when_received_then_invalid_request_is_returned() {
    let response = reply(&json!({"jsonrpc": "2.0", "id": 7}).to_string());
    assert_eq!(response["error"]["code"], -32600);
    assert_eq!(response["id"], 7);
}

#[test]
fn given_a_stream_of_requests_when_served_then_each_gets_one_ordered_response() {
    let input = [
        request("initialize", json!({})),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        String::new(),
        call("dataset_info", json!({})),
        request("ping", json!({})),
    ]
    .join("\n");
    let mut output = Vec::new();
    mcp::serve(common::db(), input.as_bytes(), &mut output).unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        lines.len(),
        3,
        "notification and blank line must not be answered"
    );
    assert_eq!(lines[0]["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert!(tool_text(&lines[1]).contains("Players: 18207"));
    assert_eq!(lines[2]["result"], json!({}));
}

#[test]
fn given_a_simple_lookup_when_timed_then_it_answers_well_under_two_seconds() {
    let start = std::time::Instant::now();
    let _ = reply(&call(
        "search_matches",
        json!({"team": "Flamengo", "opponent": "Corinthians"}),
    ));
    assert!(start.elapsed().as_secs_f64() < 2.0);
}

#[test]
fn given_an_aggregate_query_when_timed_then_it_answers_under_five_seconds() {
    let start = std::time::Instant::now();
    let _ = tools::call(common::db(), "league_stats", &json!({})).unwrap();
    let _ = tools::call(common::db(), "standings", &json!({"season": 2010})).unwrap();
    assert!(start.elapsed().as_secs_f64() < 5.0);
}
