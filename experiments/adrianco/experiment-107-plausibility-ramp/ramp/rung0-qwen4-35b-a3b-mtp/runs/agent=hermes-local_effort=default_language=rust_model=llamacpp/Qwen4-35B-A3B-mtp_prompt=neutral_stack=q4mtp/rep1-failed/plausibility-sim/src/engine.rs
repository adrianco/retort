//! The simulation engine (ADR 12): generates the hot-path input stream and
//! the ground-truth log from a [`Scenario`].
//!
//! Determinism rules:
//! - Samples are generated per signal (signal-major order), each signal walking
//!   its own timeline with the injection-aware effective interval. The PRNG is
//!   consumed only in that fixed order, so the stream depends only on
//!   (scenario, seed).
//! - The output stream is sorted by `(arrival_time_ns, kind, series_id)` —
//!   samples before ticks at the same instant, ticks tie-broken after all
//!   samples. Ticks fire staleness deadlines (SPEC.md §4.1).
//! - Counters ramp exactly (`base + rate * n`); gauges are
//!   `base * load_factor(t) + gauss() * sigma` with the in-crate PRNG.

use crate::inject::{active_injections, effective_interval, transform_sample, Hazard, Injection};
use crate::model::SignalSpec;
use crate::rng::Rng;
use crate::scenario::Scenario;
use plausibility_core::Sample;

/// One event of the hot-path input stream (SPEC.md §9.1).
#[derive(Debug, Clone)]
pub enum SimEvent {
    Sample(Sample),
    Tick {
        now_ns: i64,
    },
    /// Terminal event (SPEC.md §8): the driver drains open runs/summaries.
    Flush {
        now_ns: i64,
    },
}

/// One ground-truth injection record (ADR 12: "every injection is written to
/// the ground-truth log with hazard, signals and interval").
#[derive(Debug, Clone)]
pub struct GroundTruth {
    pub hazard: Hazard,
    pub series_ids: Vec<u64>,
    pub signal_names: Vec<String>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
}

/// The full simulator output for one scenario run.
#[derive(Debug, Clone)]
pub struct SimOutput {
    pub scenario_name: String,
    pub seed: u64,
    /// The input stream, in arrival order.
    pub events: Vec<SimEvent>,
    pub ground_truth: Vec<GroundTruth>,
}

impl SimOutput {
    pub fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.events.iter().filter_map(|e| match e {
            SimEvent::Sample(s) => Some(s),
            _ => None,
        })
    }
    pub fn ticks(&self) -> impl Iterator<Item = i64> + '_ {
        self.events.iter().filter_map(|e| match e {
            SimEvent::Tick { now_ns } => Some(*now_ns),
            _ => None,
        })
    }
}

/// Internal sort key carrier.
struct Ev {
    time: i64,
    kind: u8, // 0 = sample, 1 = tick
    series_id: u64,
    sample: Option<Sample>,
}

/// Run the simulation.
pub fn run(scenario: &Scenario) -> SimOutput {
    run_with_seed(scenario, scenario.seed)
}

/// Run the simulation with an explicit seed (differential testing).
pub fn run_with_seed(scenario: &Scenario, seed: u64) -> SimOutput {
    let mut rng = Rng::new(seed);
    let mut evs: Vec<Ev> = Vec::new();

    for spec in &scenario.signals {
        generate_signal(spec, scenario, &mut rng, &mut evs);
    }

    // ticks at a fixed cadence
    let mut t = scenario.tick_every_ns;
    while t < scenario.duration_ns {
        evs.push(Ev {
            time: t,
            kind: 1,
            series_id: u64::MAX,
            sample: None,
        });
        t = t.saturating_add(scenario.tick_every_ns);
    }

    evs.sort_by_key(|e| (e.time, e.kind, e.series_id));

    let mut events = evs
        .into_iter()
        .map(|e| match e.sample {
            Some(s) => SimEvent::Sample(s),
            None => SimEvent::Tick { now_ns: e.time },
        })
        .collect::<Vec<_>>();
    // SPEC.md §8: the input stream ends with a flush event.
    events.push(SimEvent::Flush {
        now_ns: scenario.duration_ns,
    });

    let ground_truth = scenario
        .injections
        .iter()
        .map(|inj| GroundTruth {
            hazard: inj.hazard,
            series_ids: inj.signals.clone(),
            signal_names: inj
                .signals
                .iter()
                .map(|id| {
                    scenario
                        .signal(*id)
                        .map(|s| s.name.clone())
                        .unwrap_or_default()
                })
                .collect(),
            start_ns: inj.start_ns,
            end_ns: inj.end_ns,
            derived: inj.derived,
        })
        .collect();

    SimOutput {
        scenario_name: scenario.name.clone(),
        seed,
        events,
        ground_truth,
    }
}

/// Generate one signal's samples over `[0, duration)`, walking its timeline
/// with the injection-aware effective interval. PRNG draws happen here, in
/// signal-major order.
fn generate_signal(spec: &SignalSpec, scenario: &Scenario, rng: &mut Rng, evs: &mut Vec<Ev>) {
    let duration = scenario.duration_ns;
    let mut n: u64 = 0; // per-signal sample index (counts dropped samples too)
    let mut t: i64 = 0;
    while t < duration {
        // base value from the model
        let value = if spec.is_counter() {
            spec.base_value + spec.counter_rate * n as f64
        } else {
            let lf = if spec.load_driven {
                scenario.load.factor(t)
            } else {
                1.0
            };
            let base = spec.base_value * lf;
            if spec.noise_sigma > 0.0 {
                base + rng.gauss() * spec.noise_sigma
            } else {
                base
            }
        };
        let base_sample = Sample {
            series_id: spec.id,
            event_time_ns: t,
            arrival_time_ns: t,
            value,
            seq: None,
        };
        if let Some(s) = transform_sample(spec, &scenario.injections, t, base_sample) {
            evs.push(Ev {
                time: s.arrival_time_ns,
                kind: 0,
                series_id: spec.id,
                sample: Some(s),
            });
        }
        n += 1;
        let interval = effective_interval(spec, &scenario.injections, t);
        t = t.saturating_add(interval as i64).max(t + 1);
    }
}

/// Grace period for an injection (SPEC.md §10.1): 3 × the maximum expected
/// interval of the injection's series.
pub fn grace_ns(scenario: &Scenario, inj: &Injection) -> i64 {
    let max_iv = inj
        .signals
        .iter()
        .filter_map(|id| scenario.signal(*id))
        .map(|s| s.expected_interval_ns)
        .max()
        .unwrap_or(plausibility_core::DEFAULT_EXPECTED_INTERVAL_NS);
    (max_iv.saturating_mul(3)) as i64
}

/// Is this injection "active" for false-positive exclusion at time `t`
/// (including its grace period)?
pub fn covers_at(scenario: &Scenario, inj: &Injection, t: i64) -> bool {
    t >= inj.start_ns && t <= inj.end_ns.saturating_add(grace_ns(scenario, inj))
}

/// Convenience: the injections active for a series at time `t` (re-export for
/// the scorer's coverage checks).
pub fn active_for(scenario: &Scenario, series_id: u64, t: i64) -> Vec<&Injection> {
    active_injections(&scenario.injections, series_id, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::parse_scenario;

    const SCEN: &str = r#"
[meta]
name = "engine-test"
seed = 3
duration_ns = 2000000000
tick_every_ns = 100000000

[[injection]]
hazard = "missing"
signals = ["api.latency.zone-a"]
start_ns = 500000000
end_ns = 1500000000
"#;

    #[test]
    fn generates_deterministic_stream() {
        let s = parse_scenario(SCEN).unwrap();
        let a = run(&s);
        let b = run(&s);
        assert_eq!(a.events.len(), b.events.len());
        for (x, y) in a.events.iter().zip(b.events.iter()) {
            match (x, y) {
                (SimEvent::Sample(p), SimEvent::Sample(q)) => {
                    assert_eq!(p.series_id, q.series_id);
                    assert_eq!(p.event_time_ns, q.event_time_ns);
                    assert_eq!(p.arrival_time_ns, q.arrival_time_ns);
                    assert_eq!(p.value.to_bits(), q.value.to_bits());
                }
                (SimEvent::Tick { now_ns: p }, SimEvent::Tick { now_ns: q }) => {
                    assert_eq!(p, q);
                }
                (SimEvent::Flush { now_ns: p }, SimEvent::Flush { now_ns: q }) => {
                    assert_eq!(p, q);
                }
                _ => panic!("event kind mismatch"),
            }
        }
    }

    #[test]
    fn stream_is_arrival_ordered() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let mut last = i64::MIN;
        for e in &out.events {
            let t = match e {
                SimEvent::Sample(s) => s.arrival_time_ns,
                SimEvent::Tick { now_ns } => *now_ns,
                SimEvent::Flush { now_ns } => *now_ns,
            };
            assert!(t >= last, "stream not ordered: {t} < {last}");
            last = t;
        }
    }

    #[test]
    fn different_seeds_differ() {
        let s = parse_scenario(SCEN).unwrap();
        let a = run_with_seed(&s, 1);
        let b = run_with_seed(&s, 2);
        // gauge noise differs somewhere
        let diff = a
            .events
            .iter()
            .zip(b.events.iter())
            .any(|(x, y)| match (x, y) {
                (SimEvent::Sample(p), SimEvent::Sample(q)) => {
                    p.value.to_bits() != q.value.to_bits()
                }
                _ => false,
            });
        assert!(diff);
    }

    #[test]
    fn missing_injection_drops_samples() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let lat = s.signal_by_name("api.latency.zone-a").unwrap();
        // no samples for the target in [500ms, 1500ms)
        for e in out.samples() {
            if e.series_id == lat.id {
                assert!(
                    !(e.event_time_ns >= 500_000_000 && e.event_time_ns < 1_500_000_000),
                    "sample leaked during missing injection"
                );
            }
        }
        // but samples exist outside
        let before = out
            .samples()
            .any(|e| e.series_id == lat.id && e.event_time_ns < 500_000_000);
        let after = out
            .samples()
            .any(|e| e.series_id == lat.id && e.event_time_ns >= 1_500_000_000);
        assert!(before && after);
    }

    #[test]
    fn ticks_present() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        let ticks: Vec<_> = out.ticks().collect();
        assert!(!ticks.is_empty());
        assert_eq!(ticks[0], 100_000_000);
    }

    #[test]
    fn ground_truth_records_injection() {
        let s = parse_scenario(SCEN).unwrap();
        let out = run(&s);
        assert_eq!(out.ground_truth.len(), 1);
        let gt = &out.ground_truth[0];
        assert_eq!(gt.hazard, Hazard::Missing);
        assert_eq!(gt.signal_names, vec!["api.latency.zone-a".to_string()]);
        assert_eq!(gt.start_ns, 500_000_000);
        assert!(!gt.derived);
    }
}
