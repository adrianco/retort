//! End-to-end scenarios: run the real binary over stdio and speak MCP JSON-RPC to it.
//!
//! Given the server is started with the fixture data directory...

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

/// Sends newline-delimited requests to the server and returns its parsed responses.
fn run_session(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_brazilian-soccer-mcp"))
        .arg("--data-dir")
        .arg(common::fixtures_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("server binary must start");
    {
        let mut stdin = child.stdin.take().unwrap();
        for request in requests {
            writeln!(stdin, "{request}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "server exited with {:?}",
        output.status
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("each response is JSON"))
        .collect()
}

fn call(id: u64, name: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
}

fn text_of(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content")
}

#[test]
fn scenario_client_can_initialize_and_list_tools() {
    let responses = run_session(&[
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    ]);
    // The notification gets no reply, so there are exactly two responses
    assert_eq!(responses.len(), 2);
    assert_eq!(
        responses[0]["result"]["serverInfo"]["name"],
        "brazilian-soccer-mcp"
    );
    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    assert!(tools.len() >= 9);
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object"));
}

#[test]
fn scenario_natural_language_questions_answered_through_tools() {
    // "Show me all Flamengo vs Fluminense matches"
    // "Which team scored the most goals" / "Who won the 2019 Brasileirão?"
    let responses = run_session(&[
        call(
            1,
            "search_matches",
            json!({"team": "Flamengo", "opponent": "Fluminense"}),
        ),
        call(2, "standings", json!({"season": 2019})),
        call(
            3,
            "head_to_head",
            json!({"team_a": "Flamengo-RJ", "team_b": "Fluminense"}),
        ),
        call(
            4,
            "rank_teams",
            json!({"metric": "goals_for", "season": 2023, "competition": "brasileirao"}),
        ),
    ]);
    assert!(text_of(&responses[0]).starts_with("2 matches found"));
    assert!(text_of(&responses[1]).contains("1. Flamengo - 6 pts"));
    assert!(text_of(&responses[2]).contains("Meetings: 2"));
    assert!(text_of(&responses[3]).contains("Top teams by GoalsFor"));
    assert!(responses.iter().all(|r| r["result"]["isError"] == false));
}

#[test]
fn scenario_bad_input_is_reported_to_the_model_not_as_a_crash() {
    let responses = run_session(&[
        call(1, "team_record", json!({})),
        call(2, "search_matches", json!({"season": 1700})),
        call(3, "team_record", json!({"team": "Nobody FC"})),
    ]);
    for r in &responses {
        assert_eq!(r["result"]["isError"], true, "{r}");
    }
    assert!(text_of(&responses[0]).contains("'team' is required"));
    assert!(text_of(&responses[1]).contains("between 1900 and 2100"));
    assert!(text_of(&responses[2]).contains("unknown team"));
}

#[test]
fn scenario_unknown_method_gets_json_rpc_error() {
    let responses = run_session(&[json!({"jsonrpc": "2.0", "id": 9, "method": "resources/list"})]);
    assert_eq!(responses[0]["error"]["code"], -32601);
    assert_eq!(responses[0]["id"], 9);
}
