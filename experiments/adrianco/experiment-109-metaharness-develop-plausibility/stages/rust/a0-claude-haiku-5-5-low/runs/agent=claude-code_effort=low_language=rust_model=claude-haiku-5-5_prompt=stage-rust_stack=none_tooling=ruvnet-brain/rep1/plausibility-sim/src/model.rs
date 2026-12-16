//! The simulated system and its event loop (ADR 12).
//!
//! A payment system with three zones (a, b, c), each with three signals:
//! `api.requests` (a cumulative counter), `api.latency_ms` and
//! `fraud.latency_ms` (gauges). Load follows an integer triangle wave over the
//! scenario, so the output does not depend on libm. Events live in a priority
//! queue ordered by `(time, creation order)`. Injections are applied when a
//! sample is emitted, and every injection is written to the ground truth.

use crate::jsonio::{sample_line, table_to_json};
use crate::rng::Rng;
use crate::scenario::{Hazard, ScenarioFile};
use plausibility_core::table::{Table, Thresholds};
use plausibility_core::Sample;
use serde_json::json;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::io::Write;

pub const ZONES: [&str; 3] = ["a", "b", "c"];
pub const SIGNALS: [&str; 3] = ["api.requests", "api.latency_ms", "fraud.latency_ms"];
const COUNTER: usize = 0;
pub const MAX_SERIES: usize = 64;
const MS: i64 = 1_000_000;
const SECOND: i64 = 1_000_000_000;
/// Expected interval of every series, and so the grace unit of ground truth.
pub const INTERVAL_NS: i64 = SECOND;
/// Length of the backlog released after a delay injection (its derived out-of-order window).
const DELAY_NS: i64 = 10 * SECOND;
const OUT_OF_ORDER_LAG_NS: i64 = 2_500 * MS;
const RAPID_FACTOR: i64 = 10;

/// The id of a series: 1 to 9 in zone and signal order.
pub fn series_id(zone: usize, signal: usize) -> u64 {
    1 + (zone * SIGNALS.len() + signal) as u64
}

/// One injected fault, as written to the ground-truth log.
#[derive(Clone, Debug, PartialEq)]
pub struct Injection {
    pub id: u32,
    pub hazard: Hazard,
    pub series: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    /// Grace after the end, during which flags still count as detections: 3 x the largest expected interval.
    pub grace_ns: i64,
    /// Derived injections are effects of another injection. They are excluded from detection and false positives.
    pub derived: bool,
    pub description: String,
}

fn signal_thresholds(signal: usize) -> Thresholds {
    if signal == COUNTER {
        Thresholds {
            expected_interval_ns: INTERVAL_NS,
            min: 0.0,
            max: 1e12,
            max_step: 1e5,
            monotonic: true,
            max_lag_ns: 2 * SECOND,
        }
    } else {
        Thresholds {
            expected_interval_ns: INTERVAL_NS,
            min: 0.0,
            max: 10_000.0,
            max_step: 500.0,
            monotonic: false,
            max_lag_ns: 2 * SECOND,
        }
    }
}

/// The threshold table every scenario starts with (table version 1).
pub fn scenario_table() -> Table {
    let mut t = Table::new(1, Thresholds::permissive(INTERVAL_NS));
    t.window_ns = SECOND;
    t.budget = 5;
    t.global_budget = 60;
    for (zi, _) in ZONES.iter().enumerate() {
        for (si, _) in SIGNALS.iter().enumerate() {
            t.set_series(series_id(zi, si), signal_thresholds(si));
        }
    }
    t
}

/// Turn the scenario's injection specs into injections, with derived effects.
pub fn plan_injections(s: &ScenarioFile) -> Result<Vec<Injection>, String> {
    let mut out: Vec<Injection> = Vec::new();
    for spec in &s.injection {
        let hazard = Hazard::parse(&spec.hazard)
            .ok_or_else(|| format!("unknown hazard {:?}", spec.hazard))?;
        let si = SIGNALS
            .iter()
            .position(|n| *n == spec.signal)
            .ok_or_else(|| format!("unknown signal {:?}", spec.signal))?;
        let mut series = Vec::new();
        for (zi, z) in ZONES.iter().enumerate() {
            if spec.zone.as_deref().is_none_or(|want| want == *z) {
                series.push(series_id(zi, si));
            }
        }
        if series.is_empty() {
            return Err(format!(
                "zone {:?} is not one of a, b, c",
                spec.zone.clone().unwrap_or_default()
            ));
        }
        let start_ns = spec.start_s as i64 * SECOND;
        let end_ns = spec.end_s as i64 * SECOND;
        let zone_label = spec
            .zone
            .clone()
            .map_or("all zones".to_string(), |z| format!("zone {z}"));
        let description = format!(
            "{} on {} {} from {}s to {}s",
            hazard.name(),
            spec.signal,
            zone_label,
            spec.start_s,
            spec.end_s
        );
        let id = out.len() as u32;
        out.push(Injection {
            id,
            hazard,
            series: series.clone(),
            start_ns,
            end_ns,
            grace_ns: 3 * INTERVAL_NS,
            derived: false,
            description,
        });
        if hazard == Hazard::Delayed {
            out.push(Injection {
                id: id + 1,
                hazard: Hazard::OutOfOrder,
                series,
                start_ns: end_ns,
                end_ns: end_ns + DELAY_NS,
                grace_ns: 3 * INTERVAL_NS,
                derived: true,
                description: "backlog released when the delay ends (derived)".to_string(),
            });
        }
    }
    Ok(out)
}

/// Integer triangle wave over the scenario: load in permille, 700 to 1300.
fn load_permille(t_ns: i64, duration_ns: i64) -> i64 {
    let period_ms = (duration_ns / MS).max(1);
    let x = (t_ns / MS).rem_euclid(period_ms);
    let tri = if x * 2 < period_ms {
        x * 2000 / period_ms
    } else {
        2000 - x * 2000 / period_ms
    };
    700 + tri * 600 / 1000
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ev {
    Emit {
        series: u64,
    },
    Arrive {
        series: u64,
        event_ns: i64,
        seq: u64,
        value_bits: u64,
        schema: u8,
    },
    Tick,
}

struct SimSeries {
    id: u64,
    signal: usize,
    counter: i64,
    seq: u64,
    emitted: u64,
}

/// Generate the input stream and the ground truth for a scenario.
pub fn generate(s: &ScenarioFile) -> Result<(Vec<u8>, Vec<Injection>), String> {
    let injections = plan_injections(s)?;
    let duration = s.duration_s as i64 * SECOND;
    let mut rng = Rng::new(s.seed);
    let mut out: Vec<u8> = Vec::new();
    let w = |out: &mut Vec<u8>, v: serde_json::Value| -> Result<(), String> {
        writeln!(out, "{v}").map_err(|e| e.to_string())
    };
    w(
        &mut out,
        json!({"kind": "engine", "max_series": MAX_SERIES}),
    )?;
    w(&mut out, table_to_json(&scenario_table()))?;

    let mut sims: Vec<SimSeries> = Vec::new();
    let mut heap: BinaryHeap<Reverse<(i64, u64, Ev)>> = BinaryHeap::new();
    let mut ord: u64 = 0;
    let mut push = |heap: &mut BinaryHeap<Reverse<(i64, u64, Ev)>>, time: i64, ev: Ev| {
        heap.push(Reverse((time, ord, ev)));
        ord += 1;
    };
    for (zi, _) in ZONES.iter().enumerate() {
        for (si, _) in SIGNALS.iter().enumerate() {
            let idx = sims.len() as i64;
            sims.push(SimSeries {
                id: series_id(zi, si),
                signal: si,
                counter: 0,
                seq: 0,
                emitted: 0,
            });
            push(
                &mut heap,
                idx * 100 * MS,
                Ev::Emit {
                    series: series_id(zi, si),
                },
            );
        }
    }
    // Ticks stop with the scenario: after it, every series is silent by design.
    for k in 1..=(s.duration_s as i64) {
        push(&mut heap, k * SECOND, Ev::Tick);
    }

    while let Some(Reverse((t, _, ev))) = heap.pop() {
        match ev {
            Ev::Tick => w(&mut out, json!({"kind": "tick", "now_ns": t}))?,
            Ev::Arrive {
                series,
                event_ns,
                seq,
                value_bits,
                schema,
            } => {
                let sample = Sample {
                    series,
                    event_ns,
                    arrival_ns: t,
                    seq: Some(seq),
                    value: f64::from_bits(value_bits),
                };
                let mut v = sample_line(&sample);
                v.as_object_mut().expect("object").insert(
                    "schema".to_string(),
                    json!(if schema == 2 { "v2" } else { "v1" }),
                );
                w(&mut out, v)?;
            }
            Ev::Emit { series } => {
                if t >= duration {
                    continue;
                }
                let idx = sims
                    .iter()
                    .position(|s| s.id == series)
                    .expect("known series");
                let sim = &mut sims[idx];
                let load = load_permille(t, duration);
                let mut value = match sim.signal {
                    COUNTER => {
                        let req = (200 * load / 1000 + rng.range_inclusive(-5, 5)).max(0);
                        sim.counter += req;
                        sim.counter as f64
                    }
                    1 => {
                        let lat_us = 40_000 + (load - 1000) * 40 + rng.range_inclusive(-3000, 3000);
                        lat_us as f64 / 1000.0
                    }
                    _ => {
                        let lat_us = 25_000 + rng.range_inclusive(-2000, 2000);
                        lat_us as f64 / 1000.0
                    }
                };
                let mut lag = 20 * MS + rng.range_inclusive(0, 30 * MS);
                let mut interval = INTERVAL_NS;
                let mut drop = false;
                let mut schema = 1u8;
                let k = sim.emitted;
                for inj in injections.iter().filter(|i| !i.derived) {
                    if t < inj.start_ns || t >= inj.end_ns || !inj.series.contains(&series) {
                        continue;
                    }
                    match inj.hazard {
                        Hazard::Missing => drop = true,
                        Hazard::Zeroed => value = 0.0,
                        Hazard::Overflowed => {
                            if k.is_multiple_of(5) {
                                value = if sim.signal == COUNTER {
                                    ((value as i64) & 1023) as f64 // a 10-bit counter wrap
                                } else {
                                    value + 1e9
                                };
                            }
                        }
                        Hazard::Corrupted => {
                            if k.is_multiple_of(10) {
                                value = -value;
                            }
                        }
                        Hazard::OutOfOrder => {
                            if k.is_multiple_of(4) {
                                lag = OUT_OF_ORDER_LAG_NS;
                            }
                        }
                        Hazard::TooRapid => interval = INTERVAL_NS / RAPID_FACTOR,
                        Hazard::TooInfrequent => {
                            if !k.is_multiple_of(3) {
                                drop = true;
                            }
                        }
                        Hazard::Delayed => lag += DELAY_NS,
                        Hazard::Coordination => schema = 2,
                        Hazard::Degradation => {
                            value += 0.5 * ((t - inj.start_ns) as f64 / SECOND as f64)
                        }
                    }
                }
                if !drop {
                    let value_bits = value.to_bits();
                    push(
                        &mut heap,
                        t + lag,
                        Ev::Arrive {
                            series,
                            event_ns: t,
                            seq: sim.seq,
                            value_bits,
                            schema,
                        },
                    );
                }
                sim.seq += 1;
                sim.emitted += 1;
                if t + interval < duration {
                    push(&mut heap, t + interval, Ev::Emit { series });
                }
            }
        }
    }
    w(&mut out, json!({"kind": "end"}))?;
    Ok((out, injections))
}
