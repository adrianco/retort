//! MCP proxy front end: JSON-RPC `tools/call` requests are mapped to contract
//! actions and judged before being forwarded. `arguments` must include
//! `controller`, `target`, optional `blast_radius` and `now_ns`; the tool name
//! is the contract action.
use crate::{ControlFilter, Decision, Gate, Request};
use plausibility_io::json::{self, esc};

/// Handle one JSON-RPC line; returns the response line. On allow, `forward`
/// is called with (tool, arguments-json) and its result is returned.
pub fn handle<G: Gate>(f: &mut ControlFilter<G>, line: &str, forward: &mut dyn FnMut(&str, &str) -> String) -> String {
    let req = match json::parse(line) { Ok(r) => r, Err(e) => return format!("{{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{{\"code\":-32700,\"message\":{}}}}}", esc(&e)) };
    let id = match req.get("id") { Some(json::Json::Num(n)) => n.clone(), Some(json::Json::Str(s)) => esc(s), _ => "null".into() };
    if req.get("method").and_then(|m| m.as_str()) != Some("tools/call") {
        return format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"only tools/call is proxied\"}}}}");
    }
    let p = req.get("params");
    let tool = p.and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("");
    let args = p.and_then(|p| p.get("arguments"));
    let g = |k: &str| args.and_then(|a| a.get(k)).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let r = Request { controller: g("controller"), action: tool.to_string(), target: g("target"),
        blast_radius: args.and_then(|a| a.get("blast_radius")).and_then(|v| v.as_u64()).unwrap_or(1) as u32,
        now_ns: args.and_then(|a| a.get("now_ns")).and_then(|v| v.as_i64()).unwrap_or(0) };
    let out = f.check(&r);
    let result = if out.decision == Decision::Allow { forward(tool, line) } else { "null".into() };
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{\"plausibility\":{},\"tool_result\":{}}}}}", out.to_json(), result)
}
