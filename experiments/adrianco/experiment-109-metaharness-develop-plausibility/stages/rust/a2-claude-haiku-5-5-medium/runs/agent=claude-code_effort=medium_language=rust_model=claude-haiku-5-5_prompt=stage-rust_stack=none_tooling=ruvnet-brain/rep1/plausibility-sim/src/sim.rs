//! Discrete-event generator (ADR 12). Events are ordered by `(time, sequence)`;
//! the output stream is the arrival-ordered sequence of samples and ticks that a
//! Collector would deliver, plus the ground truth of every injection.

use crate::hazard::Hazard;
use crate::jsonl::Line;
use crate::model::{self, PERIOD_NS};
use crate::rng::Rng;
use crate::scenario::{Scenario, Truth};
use plausibility_core::Sample;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const TABLE_VERSION: u16 = 1;
pub const WINDOW_NS: i64 = 1_000_000_000;
pub const GLOBAL_BUDGET: u32 = 1000;
pub const MAX_SERIES: usize = 1024;

pub struct Generated {
    pub lines: Vec<Line>,
    pub truth: Vec<Truth>,
}

#[derive(Clone, Copy, Debug)]
enum Ev {
    Emit(usize),
    Arrive { sample: Sample, version: &'static str },
    Tick(i64),
}

struct Queue {
    heap: BinaryHeap<Reverse<(i64, u64)>>,
    evs: Vec<Ev>,
}

impl Queue {
    fn push(&mut self, t: i64, ev: Ev) {
        let k = self.evs.len() as u64;
        self.evs.push(ev);
        self.heap.push(Reverse((t, k)));
    }
}

struct SeriesState {
    seq: u64,
    prev_t: i64,
    cum: f64,
}

pub fn generate(sc: &Scenario) -> Generated {
    let defs = model::series_defs();
    let mut rng = Rng::new(sc.seed);
    let mut lines = vec![Line::Config {
        window_ns: WINDOW_NS,
        global_budget: GLOBAL_BUDGET,
        max_series: MAX_SERIES,
        table_version: TABLE_VERSION,
    }];
    lines.push(Line::Default(model::thresholds_for(&defs[0])));
    for d in &defs {
        lines.push(Line::Threshold { series: d.id, th: model::thresholds_for(d) });
    }

    let n_inj = sc.injections.len();
    // per series, per injection: emissions seen inside the interval
    let mut inj_count = vec![vec![0u64; n_inj]; defs.len()];
    let mut st: Vec<SeriesState> = defs
        .iter()
        .enumerate()
        .map(|(i, _)| SeriesState { seq: 0, prev_t: (i as i64 * 37_000_000) % PERIOD_NS - PERIOD_NS, cum: 0.0 })
        .collect();

    let mut q = Queue { heap: BinaryHeap::new(), evs: Vec::new() };
    for i in 0..defs.len() {
        let phase = (i as i64 * 37_000_000) % PERIOD_NS;
        q.push(phase, Ev::Emit(i));
    }
    for k in 1..=(sc.duration_ns / 1_000_000_000) {
        q.push(k * 1_000_000_000, Ev::Tick(k * 1_000_000_000));
    }

    while let Some(Reverse((t, k))) = q.heap.pop() {
        match q.evs[k as usize] {
            Ev::Tick(now) => lines.push(Line::Tick(now)),
            Ev::Arrive { sample, version } => {
                lines.push(Line::Sample { sample, version: version.to_string() });
            }
            Ev::Emit(i) => {
                let def = defs[i];
                let factor = model::load_factor(t, sc.duration_ns);
                let (comp_rate, comp_lat) = (model::COMPONENTS[def.comp].1, model::COMPONENTS[def.comp].2);
                let zone_w = model::ZONES[def.zone].1;
                let st_i = &mut st[i];
                let dt = (t - st_i.prev_t) as f64 / 1e9;
                st_i.prev_t = t;
                let mut value = if def.is_counter() {
                    let inc = (comp_rate * zone_w * factor * dt * (1.0 + 0.05 * rng.symmetric())).round().max(0.0);
                    st_i.cum += inc;
                    st_i.cum
                } else {
                    comp_lat * (1.0 + 0.25 * (factor - 1.0)) + 2.0 * rng.symmetric()
                };
                let base_delay = rng.below(20) as i64 * 1_000_000;

                let mut drop = false;
                let mut version: &'static str = "v2";
                let mut extra_delay = 0i64;
                let mut rate: Option<f64> = None;
                for (j, inj) in sc.injections.iter().enumerate() {
                    if !inj.truth.series.contains(&def.id) || t < inj.emit_start_ns || t >= inj.emit_end_ns {
                        continue;
                    }
                    let c = inj_count[i][j];
                    inj_count[i][j] += 1;
                    match inj.truth.hazard {
                        Hazard::Missing => drop = true,
                        Hazard::TooInfrequent => {
                            if !c.is_multiple_of(inj.keep) {
                                drop = true;
                            }
                        }
                        Hazard::Zeroed => value = 0.0,
                        Hazard::Overflowed => value *= inj.scale,
                        Hazard::Corrupted => {
                            if c.is_multiple_of(inj.nan_every) {
                                value = f64::NAN;
                            }
                        }
                        Hazard::Degradation => {
                            value += inj.drift_per_s * (t - inj.emit_start_ns) as f64 / 1e9;
                        }
                        Hazard::Coordination => version = "v1",
                        Hazard::Delayed => extra_delay += inj.delay_ns,
                        Hazard::OutOfOrder => {
                            if st_i.seq.is_multiple_of(2) {
                                extra_delay += inj.delay_ns;
                            }
                        }
                        Hazard::TooRapid => rate = Some(inj.rate_per_s),
                    }
                }

                if !drop {
                    let seq = st_i.seq;
                    st_i.seq += 1;
                    let sample = Sample {
                        series: def.id,
                        event_ns: t,
                        arrival_ns: t + base_delay + extra_delay,
                        seq: Some(seq),
                        value,
                    };
                    q.push(sample.arrival_ns, Ev::Arrive { sample, version });
                }
                let period = match rate {
                    Some(r) => (1e9 / r).round() as i64,
                    None => PERIOD_NS,
                };
                let next = t + period;
                if next < sc.duration_ns {
                    q.push(next, Ev::Emit(i));
                }
            }
        }
    }
    lines.push(Line::Flush);
    Generated { lines, truth: sc.injections.iter().map(|i| i.truth.clone()).collect() }
}
