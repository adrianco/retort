//! Minimal MCP (Model Context Protocol) server over newline-delimited JSON-RPC 2.0 on stdio.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::db::Database;
use crate::tools;

pub const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "brazilian-soccer-mcp";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn success_response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// Handles one raw input line. Returns the serialized response, or `None`
/// when the message is a notification and must not be answered.
pub fn handle_line(db: &Database, line: &str) -> Option<String> {
    let response = match serde_json::from_str::<Value>(line) {
        Ok(message) => handle_message(db, &message)?,
        Err(err) => error_response(Value::Null, PARSE_ERROR, &format!("parse error: {err}")),
    };
    Some(response.to_string())
}

/// Handles one parsed JSON-RPC message.
pub fn handle_message(db: &Database, message: &Value) -> Option<Value> {
    let Some(object) = message.as_object() else {
        return Some(error_response(
            Value::Null,
            INVALID_REQUEST,
            "request must be a JSON object",
        ));
    };
    let id = object.get("id").cloned();
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return id.map(|id| error_response(id, INVALID_REQUEST, "missing 'method'"));
    };
    // Notifications carry no id and never receive a response.
    let id = id?;

    let outcome = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Query Brazilian soccer match results, standings, team records and FIFA player ratings."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::definitions()})),
        "tools/call" => call_tool(db, object.get("params")),
        other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
    };

    Some(match outcome {
        Ok(result) => success_response(id, result),
        Err((code, message)) => error_response(id, code, &message),
    })
}

fn call_tool(db: &Database, params: Option<&Value>) -> Result<Value, (i64, String)> {
    let params = params.and_then(Value::as_object).ok_or((
        INVALID_PARAMS,
        "tools/call requires an object of params".to_string(),
    ))?;
    let name = params.get("name").and_then(Value::as_str).ok_or((
        INVALID_PARAMS,
        "tools/call requires a string 'name'".to_string(),
    ))?;
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);

    if !tools::definitions()
        .as_array()
        .is_some_and(|defs| defs.iter().any(|d| d["name"] == name))
    {
        return Err((INVALID_PARAMS, format!("unknown tool: {name}")));
    }

    // Tool failures are reported in-band so the model can recover.
    Ok(match tools::call(db, name, &arguments) {
        Ok(text) => json!({"content": [{"type": "text", "text": text}], "isError": false}),
        Err(message) => json!({"content": [{"type": "text", "text": message}], "isError": true}),
    })
}

/// Serves requests from `input` to `output` until end of input.
pub fn serve<R: BufRead, W: Write>(db: &Database, input: R, mut output: W) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_line(db, &line) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}
