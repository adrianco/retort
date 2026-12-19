//! Logs and traces from the model system (ADR 12: "correlated metrics, logs and traces"). They
//! are a separate JSON Lines stream, `telemetry.jsonl`, that the hot path does not read (SPEC 7
//! covers metric samples only). The first line declares the topology. Every trace follows one
//! request through the payment chain in one zone and is correlated with the injections: a
//! payment span reports an error while its throughput is missing, and the API's span stretches
//! while its latency is delayed. Controllers log their actions.
//!
//! Nothing here draws random numbers: the stream is a pure function of the scenario, so it does
//! not change the metric stream and is reproducible.

use crate::scenario::{InjectionSpec, Scenario};
use crate::topology::{self, CHAIN, ZONES, ZONE_FACTOR};
use serde_json::{json, Value};

const SEC: i64 = 1_000_000_000;
const MS: i64 = 1_000_000;
/// One request trace every this many seconds per zone.
const TRACE_EVERY_S: i64 = 2;
/// Hazard 8 adds this much to the API span while the API latency is delayed (ADR 12 derived tail).
const DELAY_ADD_MS: i64 = 4000;
/// Controllers evaluate on this period.
const AUTOSCALER_EVERY_S: i64 = 30;
const OPERATOR_EVERY_S: i64 = 60;
/// The AI SRE agent raises an alert this long after an injection starts.
const ALERT_AFTER_S: i64 = 10;

/// Whether a pattern from the scenario names `name` (exact, or a trailing `*` prefix).
fn names(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => pattern == name,
    }
}

/// Whether an injection of `hazard` covers series `name` at time `t` (ns).
fn injected(sc: &Scenario, hazard: u8, name: &str, t: i64) -> bool {
    sc.injection.iter().any(|inj: &InjectionSpec| {
        inj.hazard == hazard
            && (inj.start_s as i64) * SEC <= t
            && t < (inj.end_s as i64) * SEC
            && inj.series.iter().any(|p| names(p, name))
    })
}

fn hex(v: u128, digits: usize) -> String {
    format!("{v:0digits$x}")
}

/// Builds the telemetry lines of a scenario, in time order after the topology line.
pub fn telemetry(sc: &Scenario) -> Vec<String> {
    let duration = sc.duration_s as i64 * SEC;
    let mut timed: Vec<(i64, String)> = Vec::new();
    let is_model = sc.model == "payment";

    if is_model {
        for (z, zone) in ZONES.iter().enumerate() {
            let f = ZONE_FACTOR[z];
            let api_name = format!("api.latency_ms.{zone}");
            let pay_name = format!("payment-service.throughput_rps.{zone}");
            let mut k: i64 = 0;
            while k * TRACE_EVERY_S * SEC < duration {
                let t = k * TRACE_EVERY_S * SEC;
                let trace = hex(((z as u128 + 1) << 64) | (k as u128 + 1), 32);
                let span = |c: usize| hex(((k as u128 + 1) << 8) | (c as u128 + 1), 16);

                let delayed = injected(sc, 8, &api_name, t);
                let api_ms = 40.0 * f + if delayed { DELAY_ADD_MS as f64 } else { 0.0 };
                let fraud_ms = 12.0 * f;
                let pay_ms = 60.0 * f;
                let pay_error = injected(sc, 1, &pay_name, t);

                let api_dur = (api_ms * MS as f64) as i64;
                let fraud_dur = (fraud_ms * MS as f64) as i64;
                let pay_dur = (pay_ms * MS as f64) as i64;
                let starts = [t, t + MS, t + MS + fraud_dur];
                let spans = [
                    (CHAIN[0], None, t, t + api_dur + MS, "ok"),
                    (CHAIN[1], Some(0usize), starts[1], starts[1] + api_dur, "ok"),
                    (
                        CHAIN[2],
                        Some(1),
                        starts[1] + MS,
                        starts[1] + MS + fraud_dur,
                        "ok",
                    ),
                    (
                        CHAIN[3],
                        Some(1),
                        starts[2] + MS,
                        starts[2] + MS + pay_dur,
                        if pay_error { "error" } else { "ok" },
                    ),
                ];
                for (c, (component, parent, start, end, status)) in spans.iter().enumerate() {
                    let parent_id = match parent {
                        Some(p) => json!(span(*p)),
                        None => Value::Null,
                    };
                    timed.push((
                        *start,
                        json!({
                            "type": "span",
                            "trace_id": trace,
                            "span_id": span(c),
                            "parent_span_id": parent_id,
                            "component": component,
                            "zone": zone,
                            "start_ns": start,
                            "end_ns": end,
                            "status": status,
                        })
                        .to_string(),
                    ));
                }

                if (delayed || pay_error) && k % 5 == 0 {
                    let (component, severity, body) = if pay_error {
                        (
                            "payment-service",
                            "ERROR",
                            "upstream timeout: no throughput reported to the agent",
                        )
                    } else {
                        ("api", "WARN", "upstream latency above the 1 s budget")
                    };
                    timed.push((
                        t,
                        json!({
                            "type": "log",
                            "time_ns": t,
                            "component": component,
                            "zone": zone,
                            "severity": severity,
                            "body": body,
                        })
                        .to_string(),
                    ));
                }
                k += 1;
            }

            // Autoscaler (one per zone): evaluates the payment service and logs its decision.
            let mut e: i64 = AUTOSCALER_EVERY_S;
            while e * SEC < duration {
                let t = e * SEC;
                let scale_up = injected(sc, 6, &pay_name_of(zone), t);
                let (severity, body) = if scale_up {
                    (
                        "WARN",
                        "scale up payment-service replicas 4 -> 5: throughput above budget",
                    )
                } else {
                    (
                        "INFO",
                        "hold payment-service replicas at 4: throughput steady",
                    )
                };
                timed.push((
                    t,
                    json!({
                        "type": "log",
                        "time_ns": t,
                        "component": "autoscaler",
                        "zone": zone,
                        "severity": severity,
                        "body": body,
                    })
                    .to_string(),
                ));
                e += AUTOSCALER_EVERY_S;
            }
        }

        let mut o: i64 = OPERATOR_EVERY_S;
        while o * SEC < duration {
            let t = o * SEC;
            timed.push((
                t,
                json!({
                    "type": "log",
                    "time_ns": t,
                    "component": "operator",
                    "zone": "",
                    "severity": "INFO",
                    "body": "reconcile: desired state matches observed",
                })
                .to_string(),
            ));
            o += OPERATOR_EVERY_S;
        }
    }

    // AI SRE agent: alerts shortly after each injection starts, naming the series it sees.
    for inj in &sc.injection {
        let t = (inj.start_s as i64 + ALERT_AFTER_S) * SEC;
        if t >= duration {
            continue;
        }
        timed.push((
            t,
            json!({
                "type": "log",
                "time_ns": t,
                "component": "ai-sre-agent",
                "zone": "",
                "severity": "WARN",
                "body": format!("alert: anomaly on {}", inj.series.join(", ")),
            })
            .to_string(),
        ));
    }

    timed.sort_by_key(|(t, _)| *t);
    let mut lines = vec![json!({"type": "topology", "declared": topology::declared()}).to_string()];
    lines.extend(timed.into_iter().map(|(_, l)| l));
    lines
}

fn pay_name_of(zone: &str) -> String {
    format!("payment-service.throughput_rps.{zone}")
}
