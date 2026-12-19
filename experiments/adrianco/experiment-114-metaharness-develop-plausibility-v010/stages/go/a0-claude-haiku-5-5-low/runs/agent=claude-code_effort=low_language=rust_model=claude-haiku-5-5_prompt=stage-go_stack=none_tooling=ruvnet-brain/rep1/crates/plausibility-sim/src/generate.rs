//! Discrete-event generator (ADR 12). Integer-nanosecond time, a priority queue ordered by
//! `(time, sequence)`, and hazard injectors applied to chosen series for chosen intervals.
//! Every injection is written to the ground truth.
//!
//! Only `+ - * /`, comparisons and `floor` are used on floats, so output is bit-identical on any
//! IEEE 754 platform (no `sin`, `exp` or `ln`: those differ between libm implementations).

use crate::rng::Rng;
use crate::scenario::{Scenario, SeriesSpec};
use crate::telemetry;
use plausibility_core::table::TableSpec;
use plausibility_core::{EngineConfig, Entry, Sample, SeriesConfig};
use std::cmp::Ordering;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const SEC: i64 = 1_000_000_000;
const MS: i64 = 1_000_000;
/// Diurnal triangle wave period.
const PERIOD_S: f64 = 3600.0;
/// Hazard 10: value drift per second of the injection, as a fraction.
const DRIFT_PER_S: f64 = 0.002;
/// Hazard 10: lag ramp, milliseconds added per second of the injection.
const RAMP_MS_PER_S: i64 = 2;
/// Hazard 8: lag added while the injection holds.
const DELAY_ADD_MS: i64 = 4000;
/// Hazard 6: samples per emission during the injection.
const BURST: u32 = 50;
/// Hazard 3: counter wrap bound.
const WRAP: f64 = 65536.0;
/// Hazard 5: every this many emissions, one arrives with a sequence and event time 3 steps back.
const OUT_OF_ORDER_EVERY: u64 = 5;
const OUT_OF_ORDER_BACK: u64 = 3;
/// Hazard 9: the agent version a series reports during the injection.
const NEW_AGENT_VERSION: u32 = 2;

/// One line of the input stream, before encoding.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Config(EngineConfig),
    Table(TableSpec),
    /// A sample with the simulator's `agent_version` annotation (ignored by the hot path).
    Sample(Sample, u32),
    Tick(i64),
    Retire(u64),
    Flush,
}

/// One injection in the ground truth (ADR 12, "Scoring").
#[derive(Clone, Debug, PartialEq)]
pub struct Injection {
    pub id: usize,
    pub hazard: u8,
    pub series: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
    /// The largest expected interval among the injection's series, for the scorer's grace period.
    pub expected_interval_ns: i64,
}

pub struct Generated {
    pub inputs: Vec<Input>,
    pub truth: Vec<Injection>,
    /// Logs, traces and the declared topology (`telemetry.jsonl`), not read by the hot path.
    pub telemetry: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hazard {
    Missing,
    Zeroed,
    Overflow,
    Corrupt,
    OutOfOrder,
    TooRapid,
    Infrequent,
    Delayed,
    Coordination,
    Degradation,
}

impl Hazard {
    fn from_number(n: u8) -> Hazard {
        match n {
            1 => Hazard::Missing,
            2 => Hazard::Zeroed,
            3 => Hazard::Overflow,
            4 => Hazard::Corrupt,
            5 => Hazard::OutOfOrder,
            6 => Hazard::TooRapid,
            7 => Hazard::Infrequent,
            8 => Hazard::Delayed,
            9 => Hazard::Coordination,
            _ => Hazard::Degradation,
        }
    }
}

struct Inj {
    hazard: Hazard,
    series: Vec<usize>,
    start: i64,
    end: i64,
    factor: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum EvKind {
    Emit(usize),
    Deliver(Sample, u32),
    Tick(i64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ev {
    time: i64,
    seq: u64,
    kind: EvKind,
}

impl Eq for Ev {}

impl Ord for Ev {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.time, self.seq).cmp(&(other.time, other.seq))
    }
}

impl PartialOrd for Ev {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Live {
    next_seq: u64,
    emitted: u64,
    cum: f64,
    corrupt_done: bool,
}

struct Queue {
    heap: BinaryHeap<Reverse<Ev>>,
    seq: u64,
}

impl Queue {
    fn push(&mut self, time: i64, kind: EvKind) {
        self.seq += 1;
        self.heap.push(Reverse(Ev {
            time,
            seq: self.seq,
            kind,
        }));
    }
}

/// Triangle wave in [0, 1] over `PERIOD_S`, from exact arithmetic on the time.
fn triangle(t: i64) -> f64 {
    let x = t as f64 / (SEC as f64 * PERIOD_S);
    let frac = x - x.floor();
    1.0 - (2.0 * frac - 1.0).abs()
}

pub fn generate(sc: &Scenario) -> Generated {
    let duration = sc.duration_s as i64 * SEC;
    let mut rng = Rng::new(sc.seed);
    let series = sc.series();

    let injections: Vec<Inj> = sc
        .injection
        .iter()
        .map(|spec| Inj {
            hazard: Hazard::from_number(spec.hazard),
            series: spec
                .series
                .iter()
                .flat_map(|n| sc.resolve(n, &series))
                .collect(),
            start: spec.start_s as i64 * SEC,
            end: spec.end_s as i64 * SEC,
            factor: spec.factor.unwrap_or(2.5),
        })
        .collect();

    let truth: Vec<Injection> = sc
        .injection
        .iter()
        .enumerate()
        .map(|(id, spec)| {
            let hit: Vec<&SeriesSpec> = sc
                .resolve_all(&spec.series, &series)
                .into_iter()
                .map(|i| &series[i])
                .collect();
            Injection {
                id,
                hazard: spec.hazard,
                series: hit.iter().map(|s| s.id).collect(),
                start_ns: spec.start_s as i64 * SEC,
                end_ns: spec.end_s as i64 * SEC,
                derived: false,
                expected_interval_ns: hit.iter().map(|s| s.interval_ms * MS).max().unwrap_or(SEC),
            }
        })
        .collect();

    let mut inputs = vec![
        Input::Config(EngineConfig {
            window_ns: sc.engine.window_ns,
            global_budget: sc.engine.global_budget,
            max_series: sc.engine.max_series,
        }),
        Input::Table(table_spec(&series)),
    ];

    let mut live: Vec<Live> = series
        .iter()
        .map(|_| Live {
            next_seq: 0,
            emitted: 0,
            cum: 0.0,
            corrupt_done: false,
        })
        .collect();
    let mut q = Queue {
        heap: BinaryHeap::new(),
        seq: 0,
    };
    for (i, s) in series.iter().enumerate() {
        q.push((s.interval_ms + s.phase_ms) * MS, EvKind::Emit(i));
    }
    for k in 1..=sc.duration_s as i64 {
        q.push(k * SEC, EvKind::Tick(k * SEC));
    }

    while let Some(Reverse(ev)) = q.heap.pop() {
        match ev.kind {
            EvKind::Tick(t) => inputs.push(Input::Tick(t)),
            EvKind::Deliver(sample, version) => inputs.push(Input::Sample(sample, version)),
            EvKind::Emit(i) => {
                let spec = &series[i];
                let t = ev.time;
                let interval = spec.interval_ms * MS;
                let emission = live[i].emitted;
                live[i].emitted += 1;

                let burst_active = active(&injections, Hazard::TooRapid, i, t).is_some();
                let count = if burst_active { BURST } else { 1 };
                for j in 0..count {
                    let event_t = t + (j as i64) * interval / count as i64;
                    if let Some((sample, version, arrival)) = make_sample(
                        spec,
                        i,
                        event_t,
                        &mut live[i],
                        emission,
                        &injections,
                        &mut rng,
                    ) {
                        q.push(arrival, EvKind::Deliver(sample, version));
                    }
                }

                // Hazard 7 stretches the next interval.
                let next = match active(&injections, Hazard::Infrequent, i, t) {
                    Some(inj) => t + (interval as f64 * inj.factor) as i64,
                    None => t + interval,
                };
                if next < duration {
                    q.push(next, EvKind::Emit(i));
                }
            }
        }
    }
    inputs.push(Input::Flush);

    // A delay's tail: samples sent during the injection arrive up to DELAY_ADD_MS late. Their
    // lateness is a consequence of the injection, so it is written as a derived injection (ADR 12):
    // scored as an exclusion from the false-positive count, never as a detection target.
    let mut truth = truth;
    let tails: Vec<Injection> = truth
        .iter()
        .filter(|t| t.hazard == 8)
        .map(|t| Injection {
            id: truth.len(),
            hazard: 8,
            series: t.series.clone(),
            start_ns: t.end_ns,
            end_ns: t.end_ns + DELAY_ADD_MS * MS,
            derived: true,
            expected_interval_ns: t.expected_interval_ns,
        })
        .collect();
    truth.extend(tails.into_iter().enumerate().map(|(k, mut t)| {
        t.id += k;
        t
    }));

    Generated {
        inputs,
        truth,
        telemetry: telemetry::telemetry(sc),
    }
}

/// Builds one sample: value, lag and version, with the injectors applied. Returns the sample,
/// its agent version and its arrival time, or `None` when the sample never arrives (hazard 1).
fn make_sample(
    spec: &SeriesSpec,
    i: usize,
    t: i64,
    live: &mut Live,
    emission: u64,
    injections: &[Inj],
    rng: &mut Rng,
) -> Option<(Sample, u32, i64)> {
    let interval_s = spec.interval_ms as f64 / 1000.0;
    let noise = 1.0 + spec.noise * rng.signed_unit();
    let level = spec.base * (1.0 + spec.amplitude * triangle(t)) * noise;
    let mut value = if spec.kind == "counter" {
        live.cum += level * interval_s;
        live.cum
    } else {
        level
    };

    if active(injections, Hazard::Zeroed, i, t).is_some() {
        value = 0.0;
    }
    if active(injections, Hazard::Overflow, i, t).is_some() {
        value -= (value / WRAP).floor() * WRAP;
    }
    if active(injections, Hazard::Corrupt, i, t).is_some() {
        if live.corrupt_done {
            value *= 3.0;
        } else {
            value = f64::NAN;
            live.corrupt_done = true;
        }
    }
    if let Some(inj) = active(injections, Hazard::Degradation, i, t) {
        let secs = (t - inj.start) as f64 / SEC as f64;
        value *= 1.0 + DRIFT_PER_S * secs;
    }

    let seq_now = live.next_seq + 1;
    live.next_seq += 1;
    let (seq, event) = if active(injections, Hazard::OutOfOrder, i, t).is_some()
        && emission % OUT_OF_ORDER_EVERY == OUT_OF_ORDER_EVERY - 1
    {
        (
            seq_now.saturating_sub(OUT_OF_ORDER_BACK),
            t - OUT_OF_ORDER_BACK as i64 * spec.interval_ms * MS,
        )
    } else {
        (seq_now, t)
    };

    let jitter = if spec.jitter_ms > 0 {
        rng.below(spec.jitter_ms as u64 + 1) as i64
    } else {
        0
    };
    let mut lag = (spec.lag_ms + jitter) * MS;
    if active(injections, Hazard::Delayed, i, t).is_some() {
        lag += DELAY_ADD_MS * MS;
    }
    if let Some(inj) = active(injections, Hazard::Degradation, i, t) {
        let secs = (t - inj.start) / SEC;
        lag += RAMP_MS_PER_S * secs * MS;
    }
    let version = if active(injections, Hazard::Coordination, i, t).is_some() {
        NEW_AGENT_VERSION
    } else {
        1
    };

    if active(injections, Hazard::Missing, i, t).is_some() {
        return None;
    }
    let sample = Sample {
        series: spec.id,
        seq,
        event_ns: event,
        arrival_ns: t + lag,
        value,
    };
    Some((sample, version, t + lag))
}

/// The injection of `hazard` active on series `i` at time `t`, if any.
fn active(injections: &[Inj], hazard: Hazard, i: usize, t: i64) -> Option<&Inj> {
    injections.iter().find(|inj| {
        inj.hazard == hazard && inj.series.contains(&i) && inj.start <= t && t < inj.end
    })
}

fn table_spec(all: &[SeriesSpec]) -> TableSpec {
    let clusters = all
        .iter()
        .filter_map(|s| s.cluster.map(|c| (s.id, c)))
        .collect();
    let series = all
        .iter()
        .map(|s| {
            let cfg = SeriesConfig {
                expected_interval_ns: s.interval_ms * MS,
                nonneg: true,
                counter: s.kind == "counter",
                max_step: s.max_step.unwrap_or(f64::INFINITY),
                max_lag_ns: s.max_lag_ms.unwrap_or(2000) * MS,
                budget: s.budget.unwrap_or(4),
                ..SeriesConfig::default()
            };
            (s.id, Entry::Config(cfg))
        })
        .collect();
    TableSpec {
        version: 1,
        cold_valid_until_ns: None,
        series,
        clusters,
        ..TableSpec::default()
    }
}
