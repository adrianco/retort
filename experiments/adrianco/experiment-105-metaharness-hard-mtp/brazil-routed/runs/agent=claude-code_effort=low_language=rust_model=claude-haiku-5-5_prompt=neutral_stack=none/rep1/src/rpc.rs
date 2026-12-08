//! JSON-RPC 2.0 / Model Context Protocol message handling (stdio transport).

use crate::data::Dataset;
use crate::json::{self, Json};
use crate::tools;

pub const PROTOCOL_VERSION: &str = "2024-11-05";
pub const SERVER_NAME: &str = "brazilian-soccer-mcp";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Handle one incoming line. Returns the response line, or `None` for notifications.
pub fn handle_line(ds: &Dataset, line: &str) -> Option<String> {
    let msg = match json::parse(line) {
        Ok(m) => m,
        Err(e) => return Some(error_response(Json::Null, PARSE_ERROR, &e).to_string()),
    };
    let id = msg.get("id").cloned();
    let method = match msg.get("method").and_then(Json::as_str) {
        Some(m) => m,
        // Responses from the client (no method) and malformed requests get no reply unless they have an id.
        None => {
            return id.map(|id| error_response(id, INVALID_REQUEST, "missing method").to_string());
        }
    };
    let params = msg.get("params").cloned().unwrap_or(Json::Obj(vec![]));

    let outcome: Result<Json, (i64, String)> = match method {
        "initialize" => Ok(initialize_result()),
        "ping" => Ok(Json::Obj(vec![])),
        "tools/list" => Ok(Json::obj(vec![("tools", tools::tool_definitions())])),
        "tools/call" => call_tool(ds, &params),
        m if m.starts_with("notifications/") => return None,
        other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
    };

    // Notifications (no id) never get a response.
    let id = id?;
    Some(
        match outcome {
            Ok(result) => success_response(id, result),
            Err((code, message)) => error_response(id, code, &message),
        }
        .to_string(),
    )
}

fn initialize_result() -> Json {
    Json::obj(vec![
        ("protocolVersion", Json::str(PROTOCOL_VERSION)),
        ("capabilities", Json::obj(vec![("tools", Json::Obj(vec![]))])),
        (
            "serverInfo",
            Json::obj(vec![
                ("name", Json::str(SERVER_NAME)),
                ("version", Json::str(SERVER_VERSION)),
            ]),
        ),
        (
            "instructions",
            Json::str("Query Brazilian soccer match, team, competition and FIFA player data. Team names accept state suffixes (Palmeiras-SP) or plain names."),
        ),
    ])
}

fn call_tool(ds: &Dataset, params: &Json) -> Result<Json, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Json::as_str)
        .ok_or((INVALID_PARAMS, "missing tool name".to_string()))?;
    if !tools::is_tool(name) {
        return Err((INVALID_PARAMS, format!("unknown tool: {name}")));
    }
    let empty = Json::Obj(vec![]);
    let args = match params.get("arguments") {
        None | Some(Json::Null) => &empty,
        Some(a @ Json::Obj(_)) => a,
        Some(_) => return Err((INVALID_PARAMS, "arguments must be an object".to_string())),
    };
    let (text, is_error) = match tools::call_tool(ds, name, args) {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };
    Ok(Json::obj(vec![
        (
            "content",
            Json::Arr(vec![Json::obj(vec![
                ("type", Json::str("text")),
                ("text", Json::str(text)),
            ])]),
        ),
        ("isError", Json::Bool(is_error)),
    ]))
}

fn success_response(id: Json, result: Json) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", id),
        ("result", result),
    ])
}

fn error_response(id: Json, code: i64, message: &str) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::Num(code as f64)),
                ("message", Json::str(message)),
            ]),
        ),
    ])
}
