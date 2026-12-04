//! Model Context Protocol server over stdio.
//!
//! Transport: newline-delimited JSON-RPC 2.0 on stdin/stdout (the MCP stdio transport).
//! Supported methods: `initialize`, `ping`, `tools/list`, `tools/call`.
//! Notifications (messages without an `id`) receive no response.

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use crate::data::Dataset;
use crate::tools;

pub const PROTOCOL_VERSION: &str = "2024-11-05";
pub const SERVER_NAME: &str = "brazilian-soccer-mcp";

const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const PARSE_ERROR: i64 = -32700;

#[derive(Debug)]
struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        RpcError {
            code,
            message: message.into(),
        }
    }
}

/// Holds the loaded dataset and answers JSON-RPC messages against it.
pub struct Server {
    dataset: Dataset,
}

impl Server {
    pub fn new(dataset: Dataset) -> Self {
        Server { dataset }
    }

    /// Handles one raw JSON-RPC message. Returns the serialised response, or `None`
    /// for notifications.
    pub fn handle_message(&self, message: &str) -> Option<String> {
        match serde_json::from_str::<Value>(message) {
            Ok(value) => self.handle_value(&value).map(|v| v.to_string()),
            Err(e) => Some(
                error_response(Value::Null, PARSE_ERROR, &format!("Parse error: {e}")).to_string(),
            ),
        }
    }

    /// Handles a parsed JSON-RPC message. Returns `None` for notifications.
    pub fn handle_value(&self, request: &Value) -> Option<Value> {
        let Some(object) = request.as_object() else {
            return Some(error_response(
                Value::Null,
                INVALID_REQUEST,
                "Request must be an object",
            ));
        };
        let id = object.get("id").cloned();
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return id.map(|id| error_response(id, INVALID_REQUEST, "Missing method"));
        };
        // A message without an id is a notification and must not be answered.
        let id = id?;

        let params = object.get("params").cloned().unwrap_or(Value::Null);
        let outcome = match method {
            "initialize" => Ok(self.initialize()),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools::definitions() })),
            "tools/call" => self.tools_call(&params),
            other => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {other}"),
            )),
        };

        Some(match outcome {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(e) => error_response(id, e.code, &e.message),
        })
    }

    fn initialize(&self) -> Value {
        json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Answers questions about Brazilian soccer: matches (Brasileirão, Copa do Brasil, Copa Libertadores), team records and head-to-head, league standings, statistics and FIFA player data. Use resolve_team when a team name is ambiguous.",
        })
    }

    fn tools_call(&self, params: &Value) -> Result<Value, RpcError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::new(INVALID_PARAMS, "Missing tool 'name'"))?;
        if !tools::is_tool(name) {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("Unknown tool: {name}"),
            ));
        }
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "'arguments' must be an object",
            ));
        }
        // Tool-level failures (bad input, no data) are reported in the result with
        // isError=true, per the MCP specification, not as JSON-RPC errors.
        Ok(match tools::call(&self.dataset, name, &args) {
            Ok(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": false }),
            Err(e) => {
                json!({ "content": [{ "type": "text", "text": e.to_string() }], "isError": true })
            }
        })
    }
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// Reads newline-delimited messages from `input` and writes responses to `output`
/// until end of input.
pub fn serve<R: BufRead, W: Write>(server: &Server, input: R, mut output: W) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_message(&line) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Dataset, Match};
    use crate::dates::Date;

    fn server() -> Server {
        let m = Match {
            date: Date::new(2019, 10, 27).unwrap(),
            competition: "Brasileirão Série A".into(),
            season: 2019,
            round: Some("30".into()),
            home: "Flamengo".into(),
            away: "Grêmio".into(),
            home_key: "flamengo".into(),
            away_key: "gremio".into(),
            home_goals: 5,
            away_goals: 0,
        };
        Server::new(Dataset::from_parts(vec![m], Vec::new(), Vec::new()))
    }

    #[test]
    fn initialize_reports_tools_capability() {
        let resp: Value = serde_json::from_str(
            &server()
                .handle_message(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert!(resp["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn notifications_get_no_response() {
        assert!(server()
            .handle_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());
    }

    #[test]
    fn tools_list_names_all_tools() {
        let resp = server()
            .handle_value(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
            .unwrap();
        let names: Vec<&str> = resp["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        for expected in tools::TOOL_NAMES {
            assert!(names.contains(&expected), "missing {expected}");
        }
    }

    #[test]
    fn tools_call_returns_text_content() {
        let resp = server()
            .handle_value(&json!({
                "jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{"name":"search_matches","arguments":{"team":"Flamengo-RJ"}}
            }))
            .unwrap();
        assert_eq!(resp["result"]["isError"], false);
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Flamengo 5-0 Grêmio"), "{text}");
    }

    #[test]
    fn bad_tool_arguments_are_reported_as_tool_errors() {
        let resp = server()
            .handle_value(&json!({
                "jsonrpc":"2.0","id":4,"method":"tools/call",
                "params":{"name":"search_matches","arguments":{"date_from":"not-a-date"}}
            }))
            .unwrap();
        assert_eq!(resp["result"]["isError"], true);
        assert!(resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("date_from"));
    }

    #[test]
    fn unknown_method_and_tool_are_json_rpc_errors() {
        let s = server();
        let unknown_method = s
            .handle_value(&json!({"jsonrpc":"2.0","id":5,"method":"nope"}))
            .unwrap();
        assert_eq!(unknown_method["error"]["code"], METHOD_NOT_FOUND);
        let unknown_tool = s
            .handle_value(
                &json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"nope"}}),
            )
            .unwrap();
        assert_eq!(unknown_tool["error"]["code"], INVALID_PARAMS);
    }

    #[test]
    fn malformed_json_yields_parse_error() {
        let resp: Value =
            serde_json::from_str(&server().handle_message("{not json").unwrap()).unwrap();
        assert_eq!(resp["error"]["code"], PARSE_ERROR);
    }

    #[test]
    fn serve_processes_lines_until_eof() {
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n";
        let mut out = Vec::new();
        serve(&server(), &input[..], &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("\"id\":1"));
    }
}
