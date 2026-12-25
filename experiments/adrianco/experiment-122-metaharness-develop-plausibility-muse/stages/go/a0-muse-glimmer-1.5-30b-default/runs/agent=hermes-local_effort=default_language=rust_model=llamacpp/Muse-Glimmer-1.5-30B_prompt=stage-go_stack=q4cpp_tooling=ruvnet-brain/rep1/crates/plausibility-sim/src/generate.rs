//! Generates the hot-path input stream and the ground truth for a scenario (ADR 12).
//!
//! A discrete-event loop emits each signal once a second on the model's truth. The
//! injectors change what is emitted for their signal and interval; every injection is
//! written to the ground truth with its hazard, signal and interval. Ticks are written
//! into the stream at each second, as a live timer would fire them.

use serde::{Deserialize, Serialize};

use plausibility_core::Sample;
use plausibility_stream::StreamItem;

use crate::des::{Kind, Queue};
use crate::hazards::Hazard;
use crate::model::{self, Model, TOTAL_SIGNALS};
use crate::prng::Xoshiro256;
use crate::scenario::{Injection, Scenario, S};

/// Grace period added after an injection ends: 3 times the largest expected interval
/// among its series (ADR 12). Every model series declares a 1 s interval.
pub const GRACE_NS: i64 = 3 * S;
/// Typical agent-to-filter delay, ns, and its noise amplitude.
const BASE_LAG_NS: f64 = 45_000_000.0;
const LAG_NOISE_NS: f64 = 5_000_000.0;
/// Burst samples per second for `too_rapid`, and their spacing.
const BURST_PER_SECOND: i64 = 40;
const BURST_SPACING_NS: i64 = 20_000_000;

/// One ground-truth line (ADR 12). Written as JSON Lines; read back by the scorer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GroundTruth {
    pub scenario: String,
    pub hazard: String,
    pub hazard_number: u8,
    pub signal: String,
    pub series: u64,
    pub start_ns: i64,
    pub end_ns: i64,
    pub grace_ns: i64,
    pub flag: u16,
    pub hot_checkable: bool,
    pub expect_detect: bool,
    /// Injections marked derived are excluded from detection and false-positive counts.
    pub derived: bool,
}

pub struct Generated {
    pub items: Vec<StreamItem>,
    pub truth: Vec<GroundTruth>,
}

pub fn ground_truth(scn: &Scenario) -> Vec<GroundTruth> {
    scn.injections
        .iter()
        .map(|i| GroundTruth {
            scenario: scn.name.clone(),
            hazard: i.hazard.name().to_string(),
            hazard_number: i.hazard.number(),
            signal: i.signal.clone(),
            series: i.series,
            start_ns: i.start_ns,
            end_ns: i.end_ns,
            grace_ns: GRACE_NS,
            flag: i.hazard.flag(),
            hot_checkable: i.hazard.hot_checkable(),
            expect_detect: i.expect_detect,
            derived: false,
        })
        .collect()
}

struct Emitter<'a> {
    model: &'a Model,
    injections: &'a [Injection],
    rng: Xoshiro256,
    seqs: [u64; TOTAL_SIGNALS],
    last_arrival: [i64; TOTAL_SIGNALS],
    out: Vec<Sample>,
}

impl<'a> Emitter<'a> {
    fn lag(&mut self) -> i64 {
        (BASE_LAG_NS + LAG_NOISE_NS * self.rng.signed_unit()) as i64
    }

    /// Arrival keeps each series in order: a sample never arrives before its predecessor.
    fn arrival(&mut self, idx: usize, event: i64, extra_lag: i64) -> i64 {
        let lag = self.lag() + extra_lag;
        let t = event.saturating_add(lag).max(self.last_arrival[idx].saturating_add(1));
        self.last_arrival[idx] = t;
        t
    }

    fn push(&mut self, idx: usize, seq: u64, event: i64, arrival: i64, value: f64) {
        self.out.push(Sample {
            series: model::series_id(idx),
            seq,
            event_ns: event,
            arrival_ns: arrival,
            value,
        });
    }

    /// Emits the sample of signal `idx` for second `k`, applying any active injection.
    fn emit(&mut self, idx: usize, k: u64) {
        let t = k as i64 * S;
        let series = model::series_id(idx);
        let mut value = self.model.value(idx, k);
        let mut skip = false;
        let mut out_of_order = false;
        let mut burst = false;
        let mut extra_lag: i64 = 0;

        for inj in self.injections.iter().filter(|i| i.series == series) {
            if t < inj.start_ns || t >= inj.end_ns {
                continue;
            }
            let start_k = (inj.start_ns / S) as u64;
            match inj.hazard {
                Hazard::Missing => skip = true,
                Hazard::Zeroed => value = 0.0,
                Hazard::Overflow => {
                    // A 32-bit counter that wraps just after the injection starts, and one
                    // sign flip 20 s later.
                    let offset = (1u64 << 32) - self.model.counter(idx, start_k) - 5;
                    let raw = self.model.counter(idx, k) + offset;
                    value = (raw % (1u64 << 32)) as f64;
                    if k == start_k + 20 {
                        value = -value;
                    }
                }
                Hazard::Corrupt => {
                    if t == inj.start_ns {
                        value = 1e12;
                    }
                }
                Hazard::OutOfOrder => out_of_order = out_of_order || t == inj.start_ns,
                Hazard::TooRapid => burst = true,
                Hazard::Infrequent => {
                    if !(k - start_k).is_multiple_of(4) {
                        skip = true;
                    }
                }
                Hazard::Delayed => {
                    // Ramp up over 10 s to 2.955 s extra lag, hold, ramp back down.
                    let ramp = 10 * S;
                    let up = (t - inj.start_ns).min(ramp);
                    let down = (inj.end_ns - t).min(ramp);
                    let f = up.min(down) as f64 / ramp as f64;
                    extra_lag += (2_955_000_000.0 * f) as i64;
                }
                Hazard::Coordination => value *= 60.0,
                Hazard::Degradation => extra_lag += (t - inj.start_ns) / 500,
            }
        }

        if !skip {
            self.seqs[idx] += 1;
            let seq = self.seqs[idx];
            let arrival = self.arrival(idx, t, extra_lag);
            if out_of_order {
                // One step backwards in sequence number and event time.
                self.push(idx, seq.saturating_sub(2), t - 2 * S, arrival, value);
            } else {
                self.push(idx, seq, t, arrival, value);
            }
        }

        if burst {
            for j in 1..=BURST_PER_SECOND {
                self.seqs[idx] += 1;
                let seq = self.seqs[idx];
                let event = t + j * BURST_SPACING_NS;
                let arrival = self.arrival(idx, event, 0);
                let v = self.model.value(idx, k) + 0.5 * self.rng.signed_unit();
                self.push(idx, seq, event, arrival, v);
            }
        }
    }
}

/// Runs the scenario and returns the stream and the ground truth.
pub fn generate(scn: &Scenario) -> Generated {
    let duration_s = (scn.duration_ns / S) as u64;
    let model = Model::build(scn.seed, duration_s);
    let mut em = Emitter {
        model: &model,
        injections: &scn.injections,
        rng: Xoshiro256::from_seed(scn.seed ^ 0x5EED_0000_0000_0001),
        seqs: [0; TOTAL_SIGNALS],
        last_arrival: [i64::MIN; TOTAL_SIGNALS],
        out: Vec::new(),
    };

    // The discrete-event loop: one emission per signal per second, in (time, schedule) order.
    let mut queue = Queue::new();
    for idx in 0..TOTAL_SIGNALS {
        queue.schedule(0, Kind::Emit(idx));
    }
    while let Some(ev) = queue.pop() {
        let Kind::Emit(idx) = ev.kind;
        let k = (ev.time / S) as u64;
        em.emit(idx, k);
        if k < duration_s {
            queue.schedule((k as i64 + 1) * S, Kind::Emit(idx));
        }
    }

    let mut samples = em.out;
    samples.sort_by_key(|s| (s.arrival_ns, s.series, s.seq));

    let mut items = Vec::with_capacity(samples.len() + duration_s as usize + 80);
    items.push(StreamItem::Table(Box::new(model::table(1))));
    let mut next_tick = S;
    for s in samples {
        while next_tick <= s.arrival_ns {
            items.push(StreamItem::Tick(next_tick));
            next_tick += S;
        }
        items.push(StreamItem::Observe(s));
    }
    // The run ends with the scenario: the timer runs to the end of the duration and no
    // further, so series that stop with the run are not reported missing. Then flush the
    // held records.
    while next_tick <= scn.duration_ns {
        items.push(StreamItem::Tick(next_tick));
        next_tick += S;
    }
    items.push(StreamItem::Flush);

    Generated {
        items,
        truth: ground_truth(scn),
    }
}
