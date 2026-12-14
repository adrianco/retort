//! MCP proxy adapter (ADR 13): maps JSON-RPC `tools/call` requests from an AI
//! agent to contract actions, judges them, and either forwards the call or
//! returns an error carrying the decision, flags and receipt.

use crate::*;
use serde_json::{json, Value};

/// Map of tool name -> contract action name.
pub struct ToolMap {
    pub controller: String,
    pub tools: HashMap<String, String>,
}

pub enum ProxyResult {
    /// Forward the original request to the tool server.
    Forward(Value, Verdict),
    /// Reply to the agent directly.
    Reply(Value),
}

/// Handle one JSON-RPC message. Non-`tools/call` messages pass through.
/// `signal_confidence` is the confidence of the signals the agent read
/// (from the observability filter's verdicts).
pub fn handle<G: Gate>(
    filter: &mut ControlFilter<G>,
    map: &ToolMap,
    msg: &Value,
    time_ns: i64,
    signal_confidence: &HashMap<String, u8>,
) -> ProxyResult {
    if msg["method"] != "tools/call" {
        return ProxyResult::Forward(msg.clone(), Verdict { decision: Decision::Allow, flags: 0, reasons: vec![], fallback: None, receipt: String::new() });
    }
    let id = msg["id"].clone();
    let tool = msg["params"]["name"].as_str().unwrap_or("");
    let args = &msg["params"]["arguments"];
    let Some(action) = map.tools.get(tool) else {
        return ProxyResult::Reply(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32001, "message": format!("tool {tool} is not declared in the control contract"), "data": {"decision": "deny"}}}));
    };
    let req = ActionRequest {
        controller: map.controller.clone(),
        action: action.clone(),
        target: args["target"].as_str().unwrap_or("").to_string(),
        time_ns,
        blast_radius: args["count"].as_u64().unwrap_or(1) as u32,
        signal_confidence: signal_confidence.clone(),
        target_ready: args["target_ready"].as_bool().unwrap_or(true),
    };
    let v = filter.check(&req);
    match v.decision {
        Decision::Allow => ProxyResult::Forward(msg.clone(), v),
        d => ProxyResult::Reply(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": if d == Decision::Hold { -32002 } else { -32003 },
                "message": format!("plausibility control filter: {:?}: {}", d, v.reasons.join("; ")),
                "data": {"decision": d, "flags": v.flags, "receipt": v.receipt, "fallback": v.fallback}
            }
        })),
    }
}
