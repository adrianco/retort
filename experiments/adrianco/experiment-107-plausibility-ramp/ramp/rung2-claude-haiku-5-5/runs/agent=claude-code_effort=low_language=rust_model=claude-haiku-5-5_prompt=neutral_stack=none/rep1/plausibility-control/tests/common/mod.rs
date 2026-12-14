#![allow(dead_code)]

use plausibility_control::{Evidence, Proxy};
use serde_json::{json, Value};

/// Contract for `id` at `version`. `low` is the low_confidence object.
pub fn contract(id: &str, version: &str, low: Value) -> String {
    json!({
        "contract_version": 1,
        "controller": {"id": id, "kind": "automated", "version": version, "runbook_version": "rb-7"},
        "signals": [
            {"name": "cpu", "min_confidence": 150},
            {"name": "queue", "min_confidence": 100},
            {"name": "ready", "min_confidence": 100}
        ],
        "actions": [
            {
                "name": "scale_up",
                "tool": "scale_up",
                "target": "/service",
                "blast_radius_limit": 3,
                "blast_radius_pointer": "/count",
                "readiness": {"signal": "ready", "op": ">=", "threshold": 1},
                "window": {"earliest_ms": 0, "latest_ms": 5000},
                "max_repeats": 2,
                "max_duration_ms": 60000,
                "conflicts": ["scale_down"],
                "expected_effects": [{"signal": "queue", "direction": "decrease", "magnitude": 10, "deadline_ms": 30000}],
                "max_idle_ms": 100000
            },
            {
                "name": "scale_down",
                "target": "/service",
                "blast_radius_limit": 3,
                "blast_radius_pointer": "/count",
                "max_repeats": 2,
                "max_duration_ms": 60000,
                "conflicts": ["scale_up"],
                "expected_effects": [{"signal": "cpu", "direction": "decrease", "magnitude": 0.1, "deadline_ms": 30000}]
            },
            {
                "name": "restart",
                "target": "/service",
                "blast_radius_limit": 1,
                "max_repeats": 1,
                "max_duration_ms": 1000,
                "after": ["scale_up"],
                "expected_effects": [{"signal": "queue", "direction": "decrease", "magnitude": 5, "deadline_ms": 10000}]
            }
        ],
        "triggers": [{"signal": "queue", "deadline_ms": 2000}],
        "low_confidence": low
    })
    .to_string()
}

pub fn hold() -> Value {
    json!({"policy": "hold"})
}

pub fn proxy_with(contracts: &[String]) -> Proxy {
    let mut p = Proxy::new();
    for c in contracts {
        p.load_contract(c).expect("fixture contract must load");
    }
    p
}

pub fn healthy() -> Value {
    json!({
        "cpu": {"value": 0.8, "confidence": 220},
        "queue": {"value": 50.0, "confidence": 230},
        "ready": {"value": 1.0, "confidence": 240}
    })
}

pub fn ev(ctl: &str, version: Option<&str>, now: i64, signals: Value, triggers: Value) -> Evidence {
    let mut v = json!({"controller": ctl, "now_ms": now, "signals": signals, "triggers_fired": triggers});
    if let Some(ver) = version {
        v["controller_version"] = json!(ver);
    }
    serde_json::from_value(v).expect("evidence")
}

pub fn ev_ok(ctl: &str, now: i64) -> Evidence {
    ev(ctl, Some("2.0"), now, healthy(), json!([]))
}

pub fn args(target: &str, count: i64) -> Value {
    json!({"service": target, "count": count})
}
