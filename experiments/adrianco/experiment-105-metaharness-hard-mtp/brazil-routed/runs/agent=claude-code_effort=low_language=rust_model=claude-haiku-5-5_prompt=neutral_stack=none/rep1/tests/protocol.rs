//! Protocol-level tests: JSON-RPC framing and MCP method handling, driven through
//! `handle_line` against a small in-memory dataset.

use brazilian_soccer_mcp::data::{Dataset, Match};
use brazilian_soccer_mcp::date::Date;
use brazilian_soccer_mcp::handle_line;
use brazilian_soccer_mcp::json::{self, Json};
use brazilian_soccer_mcp::team::parse_team;

fn tiny_dataset() -> Dataset {
    let mut ds = Dataset::default();
    ds.matches.push(Match {
        date: Date::new(2023, 9, 3).unwrap(),
        competition: "Brasileirão Série A".into(),
        season: 2023,
        round: "22".into(),
        home: parse_team("Flamengo-RJ"),
        away: parse_team("Fluminense-RJ"),
        home_goals: Some(2),
        away_goals: Some(1),
        source: "test",
    });
    ds
}

fn reply(ds: &Dataset, line: &str) -> Json {
    let out = handle_line(ds, line).expect("request should produce a response");
    json::parse(&out).expect("response must be valid JSON")
}

#[test]
fn initialize_advertises_tools_capability() {
    // Given a running server
    let ds = tiny_dataset();
    // When a client initializes
    let r = reply(&ds, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    // Then the response echoes the id and advertises tools
    assert_eq!(r.get("id").and_then(Json::as_u64), Some(1));
    let result = r.get("result").unwrap();
    assert!(result.get("capabilities").unwrap().get("tools").is_some());
    assert_eq!(
        result.get("serverInfo").unwrap().get("name").and_then(Json::as_str),
        Some("brazilian-soccer-mcp")
    );
}

#[test]
fn notifications_get_no_response() {
    let ds = tiny_dataset();
    assert!(handle_line(&ds, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
}

#[test]
fn tools_list_returns_all_seven_tools() {
    let ds = tiny_dataset();
    let r = reply(&ds, r#"{"jsonrpc":"2.0","id":"abc","method":"tools/list"}"#);
    assert_eq!(r.get("id").and_then(Json::as_str), Some("abc"));
    let tools = r.get("result").unwrap().get("tools").unwrap().as_array().unwrap();
    assert_eq!(tools.len(), 7);
    for t in tools {
        assert!(t.get("inputSchema").is_some());
    }
}

#[test]
fn tools_call_returns_text_content() {
    let ds = tiny_dataset();
    let r = reply(
        &ds,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search_matches","arguments":{"team":"Flamengo"}}}"#,
    );
    let result = r.get("result").unwrap();
    assert_eq!(result.get("isError"), Some(&Json::Bool(false)));
    let text = result.get("content").unwrap().as_array().unwrap()[0]
        .get("text")
        .and_then(Json::as_str)
        .unwrap();
    assert!(text.contains("Flamengo-RJ 2-1 Fluminense-RJ"), "{text}");
}

#[test]
fn tool_argument_errors_are_flagged_in_result_not_protocol_error() {
    let ds = tiny_dataset();
    let r = reply(
        &ds,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"team_record","arguments":{}}}"#,
    );
    assert!(r.get("error").is_none());
    assert_eq!(r.get("result").unwrap().get("isError"), Some(&Json::Bool(true)));
}

#[test]
fn unknown_tool_and_method_are_protocol_errors() {
    let ds = tiny_dataset();
    let r = reply(&ds, r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}"#);
    assert_eq!(r.get("error").unwrap().get("code").and_then(Json::as_i64), Some(-32602));
    let r = reply(&ds, r#"{"jsonrpc":"2.0","id":5,"method":"resources/list"}"#);
    assert_eq!(r.get("error").unwrap().get("code").and_then(Json::as_i64), Some(-32601));
}

#[test]
fn malformed_json_yields_parse_error_with_null_id() {
    let ds = tiny_dataset();
    let r = reply(&ds, "{not json");
    assert_eq!(r.get("id"), Some(&Json::Null));
    assert_eq!(r.get("error").unwrap().get("code").and_then(Json::as_i64), Some(-32700));
}

#[test]
fn ping_returns_empty_result() {
    let ds = tiny_dataset();
    let r = reply(&ds, r#"{"jsonrpc":"2.0","id":9,"method":"ping"}"#);
    assert_eq!(r.get("result"), Some(&Json::Obj(vec![])));
}
