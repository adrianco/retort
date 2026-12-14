//! The model system (ADR 12): three zones, each with an API, a payment service
//! and an error counter. Generates a deterministic stream of samples and ticks,
//! applies hazard injections, and records ground truth.

use crate::rng::Rng;
use crate::scenario::{Hazard, Injection, Scenario};
use plausibility_core::{Kind, Sample, SeriesSpec};

pub const NS: i64 = 1_000_000_000;
pub const ZONES: [&str; 3] = ["a", "b", "c"];

/// The signals of each zone, in series-id order.
pub const SIGNALS: [&str; 3] = ["api.requests", "api.latency_ms", "payment.errors"];

/// Base lag between event and arrival in nanoseconds, plus up to 20 ms jitter.
const BASE_LAG_NS: i64 = 50_000_000;
const JITTER_NS: u64 = 20_000_000;

/// Latest offset inside a second at which a series emits its first sample.
const MAX_OFFSET_MS: i64 = 400;

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Register(u64, SeriesSpec),
    Sample(Sample),
    Tick(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeriesInfo {
    pub id: u64,
    pub zone: &'static str,
    pub signal: &'static str,
    pub spec: SeriesSpec,
    pub expected_interval_ns: i64,
}

/// One injected fault as recorded in the ground-truth log.
#[derive(Clone, Debug, PartialEq)]
pub struct Truth {
    pub hazard: Hazard,
    pub signal: String,
    pub zone: Option<String>,
    pub series: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    /// Derived backlog after the injection (late arrivals of a delay), excluded from
    /// false positives as ADR 12 requires for derived injections.
    pub tail_ns: i64,
}

#[derive(Clone, Debug)]
pub struct Stream {
    pub ops: Vec<Op>,
    pub series: Vec<SeriesInfo>,
    pub truth: Vec<Truth>,
}

fn spec_for(signal: &str) -> SeriesSpec {
    let base = SeriesSpec {
        expected_interval_ns: NS,
        max_lag_ns: 2 * NS,
        // Cold-path hazards (2, 4, 9, 10) can hit any signal; with no threshold
        // table installed, the hot path reports them UNCHECKED.
        cold: true,
        ..SeriesSpec::default()
    };
    match signal {
        "api.requests" | "payment.errors" => SeriesSpec {
            kind: Kind::Counter,
            min: 0.0,
            max: 1e12,
            non_negative: true,
            ..base
        },
        _ => SeriesSpec {
            kind: Kind::Gauge,
            min: 0.0,
            max: 60_000.0,
            ..base
        },
    }
}

/// Series id for zone index `z` and signal index `s` (1-based, so ids are never 0).
pub fn series_id(z: usize, s: usize) -> u64 {
    (z * SIGNALS.len() + s + 1) as u64
}

fn applies(inj: &Injection, series: &SeriesInfo, sec: u64) -> bool {
    inj.signal == series.signal
        && inj.zone.as_deref().is_none_or(|z| z == series.zone)
        && sec >= inj.start_s
        && sec < inj.end_s
}

/// Generate the stream for a scenario. Deterministic in `scenario.seed`.
pub fn generate(sc: &Scenario) -> Stream {
    let mut rng = Rng::new(sc.seed);

    let mut series = Vec::new();
    for (z, zone) in ZONES.iter().enumerate() {
        for (s, signal) in SIGNALS.iter().enumerate() {
            let spec = spec_for(signal);
            series.push(SeriesInfo {
                id: series_id(z, s),
                zone,
                signal,
                spec,
                expected_interval_ns: spec.expected_interval_ns,
            });
        }
    }

    let truth: Vec<Truth> = sc
        .injections
        .iter()
        .map(|inj| Truth {
            hazard: inj.hazard,
            signal: inj.signal.clone(),
            zone: inj.zone.clone(),
            series: series
                .iter()
                .filter(|s| applies(inj, s, inj.start_s))
                .map(|s| s.id)
                .collect(),
            start_ns: inj.start_s as i64 * NS,
            end_ns: inj.end_s as i64 * NS,
            tail_ns: if inj.hazard == Hazard::Delayed {
                inj.delay_s as i64 * NS
            } else {
                0
            },
        })
        .collect();

    // Timed events: (arrival, is_sample, series, seq, op).
    let mut events: Vec<(i64, u8, u64, u64, Op)> = Vec::new();
    for info in &series {
        let mut cumulative: f64 = 0.0;
        let mut seq: u64 = 0;
        let offset_ns = (info.id as i64 * 37 % MAX_OFFSET_MS) * 1_000_000;
        for sec in 0..sc.duration_s {
            let active: Vec<&Injection> = sc
                .injections
                .iter()
                .filter(|inj| applies(inj, info, sec))
                .collect();

            // Counters and requests follow a diurnal load; latency is noise around 45 ms.
            let diurnal = 1.0 + 0.3 * (2.0 * std::f64::consts::PI * sec as f64 / 86_400.0).sin();
            let per_sec = (50.0 * diurnal + 10.0 * rng.unit()).floor();
            if info.signal == "api.requests" {
                cumulative += per_sec;
            } else if info.signal == "payment.errors" && rng.below(20) == 0 {
                cumulative += 1.0;
            }

            let mut emissions: u64 = 1;
            for inj in &active {
                if inj.hazard == Hazard::TooRapid {
                    emissions = emissions.max(inj.factor);
                }
            }
            let step = NS / emissions as i64;

            for j in 0..emissions {
                let event = sec as i64 * NS + offset_ns + j as i64 * step;
                let mut arrival = event + BASE_LAG_NS + rng.below(JITTER_NS) as i64;
                let mut value = if info.signal == "api.latency_ms" {
                    40.0 + 10.0 * rng.unit()
                } else {
                    cumulative
                };
                let mut event_ns = event;
                let mut keep = true;
                seq += 1;

                for inj in &active {
                    match inj.hazard {
                        Hazard::Missing => keep = false,
                        Hazard::Degradation | Hazard::Coordination => {}
                        Hazard::Zeroed => value = 0.0,
                        Hazard::Overflow => {
                            value = if info.spec.kind == Kind::Counter {
                                // A counter wrapping to a small value.
                                (cumulative % 1000.0).floor()
                            } else {
                                1e12
                            };
                        }
                        Hazard::Corrupted => value = f64::NAN,
                        Hazard::OutOfOrder => event_ns = event - 5 * NS,
                        Hazard::Delayed => arrival += inj.delay_s as i64 * NS,
                        Hazard::TooRapid => {}
                        Hazard::TooInfrequent => {
                            // Keep one sample in four: a gap of four intervals.
                            if sec % 4 != 0 {
                                keep = false;
                            }
                        }
                    }
                }

                if keep {
                    let sample = Sample {
                        series: info.id,
                        event_ns,
                        arrival_ns: arrival,
                        seq: Some(seq),
                        value,
                    };
                    events.push((arrival, 1, info.id, seq, Op::Sample(sample)));
                }
            }
        }
    }

    // Ticks: every second of arrival time, half a second after each boundary.
    for k in 1..sc.duration_s as i64 {
        let t = k * NS + NS / 2;
        events.push((t, 0, 0, 0, Op::Tick(t)));
    }

    events.sort_by_key(|e| (e.0, e.1, e.2, e.3));

    let mut ops = Vec::with_capacity(events.len() + series.len());
    for info in &series {
        ops.push(Op::Register(info.id, info.spec));
    }
    ops.extend(events.into_iter().map(|e| e.4));

    Stream { ops, series, truth }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(injections: Vec<Injection>) -> Scenario {
        Scenario {
            name: "t".into(),
            seed: 9,
            duration_s: 60,
            injections,
        }
    }

    #[test]
    fn generation_is_deterministic() {
        let sc = scenario(vec![]);
        assert_eq!(generate(&sc).ops, generate(&sc).ops);
    }

    #[test]
    fn clean_run_has_one_sample_per_series_per_second_and_no_drops() {
        let stream = generate(&scenario(vec![]));
        let samples = stream
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Sample(_)))
            .count();
        assert_eq!(samples, 9 * 60);
    }

    #[test]
    fn missing_injection_drops_only_the_affected_series() {
        let inj = Injection {
            hazard: Hazard::Missing,
            signal: "api.requests".into(),
            zone: Some("a".into()),
            start_s: 10,
            end_s: 20,
            factor: 1,
            delay_s: 5,
        };
        let stream = generate(&scenario(vec![inj]));
        let affected = series_id(0, 0);
        let count = |id: u64| {
            stream
                .ops
                .iter()
                .filter(|o| matches!(o, Op::Sample(s) if s.series == id))
                .count()
        };
        assert_eq!(count(affected), 60 - 10);
        assert_eq!(count(series_id(1, 0)), 60);
        assert_eq!(stream.truth[0].series, vec![affected]);
    }

    #[test]
    fn corrupted_injection_produces_nan() {
        let inj = Injection {
            hazard: Hazard::Corrupted,
            signal: "api.latency_ms".into(),
            zone: None,
            start_s: 5,
            end_s: 6,
            factor: 1,
            delay_s: 5,
        };
        let stream = generate(&scenario(vec![inj]));
        assert!(stream
            .ops
            .iter()
            .any(|o| matches!(o, Op::Sample(s) if s.value.is_nan())));
    }
}
