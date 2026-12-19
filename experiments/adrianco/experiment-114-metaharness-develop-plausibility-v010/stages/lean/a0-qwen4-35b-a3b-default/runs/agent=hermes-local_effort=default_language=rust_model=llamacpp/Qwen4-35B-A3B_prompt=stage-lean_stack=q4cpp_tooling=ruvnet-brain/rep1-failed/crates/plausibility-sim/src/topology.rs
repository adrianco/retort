//! The model system (ADR 12, DESIGN.md "Simulator"): the payment example. Customer load, API,
//! fraud gateway and payment service are replicated across zones a, b and c. The observability
//! path (an agent per zone and a gateway per zone) carries the telemetry, and controllers (an
//! autoscaler per zone, an AI SRE agent and an operator) emit actions.
//!
//! The topology is declared: `declared()` lists its nodes and edges, and the telemetry stream
//! begins with that declaration so a consumer can compare it with what the traces show.

use crate::scenario::SeriesSpec;
use serde::Serialize;

pub const ZONES: [&str; 3] = ["a", "b", "c"];
/// Per-zone share of the load (fixed, so every zone's series is reproducible).
pub const ZONE_FACTOR: [f64; 3] = [1.0, 0.92, 1.08];
/// Components that run in every zone, in call order (customer load enters first).
pub const CHAIN: [&str; 4] = ["customer", "api", "fraud-gateway", "payment-service"];
/// The observability path, per zone.
pub const OBSERVABILITY: [&str; 2] = ["otel-agent", "otel-gateway"];
/// Controllers and their scope.
pub const CONTROLLERS: [&str; 3] = ["autoscaler", "ai-sre-agent", "operator"];

/// One metric template, replicated per zone.
struct Metric {
    component: &'static str,
    metric: &'static str,
    kind: &'static str,
    interval_ms: i64,
    base: f64,
    amplitude: f64,
    noise: f64,
    lag_ms: i64,
    jitter_ms: i64,
    max_step: Option<f64>,
}

const METRICS: [Metric; 8] = [
    Metric {
        component: "customer",
        metric: "requests_rps",
        kind: "gauge",
        interval_ms: 1000,
        base: 400.0,
        amplitude: 0.2,
        noise: 0.02,
        lag_ms: 20,
        jitter_ms: 5,
        max_step: Some(200.0),
    },
    Metric {
        component: "api",
        metric: "requests_total",
        kind: "counter",
        interval_ms: 1000,
        base: 1000.0,
        amplitude: 0.2,
        noise: 0.02,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: None,
    },
    Metric {
        component: "api",
        metric: "latency_ms",
        kind: "gauge",
        interval_ms: 5000,
        base: 40.0,
        amplitude: 0.1,
        noise: 0.05,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(30.0),
    },
    Metric {
        component: "fraud-gateway",
        metric: "latency_ms",
        kind: "gauge",
        interval_ms: 5000,
        base: 12.0,
        amplitude: 0.1,
        noise: 0.05,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(10.0),
    },
    Metric {
        component: "payment-service",
        metric: "throughput_rps",
        kind: "gauge",
        interval_ms: 1000,
        base: 380.0,
        amplitude: 0.2,
        noise: 0.02,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(300.0),
    },
    Metric {
        component: "payment-service",
        metric: "latency_ms",
        kind: "gauge",
        interval_ms: 5000,
        base: 60.0,
        amplitude: 0.1,
        noise: 0.05,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(30.0),
    },
    Metric {
        component: "otel-agent",
        metric: "export_rps",
        kind: "gauge",
        interval_ms: 1000,
        base: 380.0,
        amplitude: 0.2,
        noise: 0.02,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(300.0),
    },
    Metric {
        component: "otel-gateway",
        metric: "received_rps",
        kind: "gauge",
        interval_ms: 1000,
        base: 380.0,
        amplitude: 0.2,
        noise: 0.02,
        lag_ms: 40,
        jitter_ms: 10,
        max_step: Some(300.0),
    },
];

/// The model's metric series, zone-major: all series of zone a, then b, then c. Ids are assigned
/// by the scenario.
pub fn payment_series() -> Vec<SeriesSpec> {
    let mut out = Vec::new();
    for (z, zone) in ZONES.iter().enumerate() {
        let f = ZONE_FACTOR[z];
        for m in METRICS.iter() {
            out.push(SeriesSpec {
                name: format!("{}.{}.{}", m.component, m.metric, zone),
                id: 0,
                component: m.component.into(),
                zone: (*zone).into(),
                kind: m.kind.into(),
                interval_ms: m.interval_ms,
                base: m.base * f,
                amplitude: m.amplitude,
                noise: m.noise,
                lag_ms: m.lag_ms,
                jitter_ms: m.jitter_ms,
                phase_ms: 0,
                max_step: m.max_step,
                budget: None,
                max_lag_ms: None,
                cluster: None,
            });
        }
    }
    out
}

/// A declared node: a component instance in a zone (controllers have no zone).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Node {
    pub id: String,
    pub component: String,
    pub zone: String,
}

/// The declared topology: nodes and directed edges (`from`, `to`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Declared {
    pub nodes: Vec<Node>,
    pub edges: Vec<(String, String)>,
}

pub fn declared() -> Declared {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for zone in ZONES {
        for c in CHAIN.iter().chain(OBSERVABILITY.iter()) {
            nodes.push(Node {
                id: format!("{c}.{zone}"),
                component: (*c).into(),
                zone: zone.into(),
            });
        }
        for pair in CHAIN.windows(2) {
            edges.push((format!("{}.{zone}", pair[0]), format!("{}.{zone}", pair[1])));
        }
        edges.push((
            format!("payment-service.{zone}"),
            format!("otel-agent.{zone}"),
        ));
        edges.push((format!("otel-agent.{zone}"), format!("otel-gateway.{zone}")));
        let scaler = format!("autoscaler.{zone}");
        nodes.push(Node {
            id: scaler.clone(),
            component: "autoscaler".into(),
            zone: zone.into(),
        });
        edges.push((scaler, format!("payment-service.{zone}")));
    }
    for c in ["ai-sre-agent", "operator"] {
        nodes.push(Node {
            id: c.into(),
            component: c.into(),
            zone: String::new(),
        });
    }
    Declared { nodes, edges }
}
