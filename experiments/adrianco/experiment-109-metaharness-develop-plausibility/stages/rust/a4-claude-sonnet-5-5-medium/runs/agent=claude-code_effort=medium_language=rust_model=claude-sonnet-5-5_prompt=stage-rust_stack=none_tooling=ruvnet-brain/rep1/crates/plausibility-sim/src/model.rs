//! The model system (customer, API, fraud gateway, payment x zones a/b/c) and the
//! discrete-event generator. Integer nanosecond time; priority queue ordered by
//! (time, sequence) (ADR 12). Output: the hot-path JSONL input and ground truth.

use crate::rng::{fnv1a, Xoshiro256};
use crate::scenario::{glob_match, Injection, Scenario, HAZARD_NAMES};
use plausibility_core::table::{MS, SEC};
use plausibility_core::wire::{fmt_id, format_sample, format_tick};
use plausibility_core::Sample;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const EPOCH_NS: i64 = 1_800_000_000 * SEC;
const COMPONENTS: [(&str, i64); 4] = [("customer", 800), ("api", 760), ("fraud_gw", 700), ("payment", 600)];
const ZONES: [(&str, i64); 3] = [("a", 400), ("b", 350), ("c", 250)];
const METRICS: [&str; 5] = ["requests_total", "errors_total", "latency_ms", "cpu_pct", "queue_depth"];
const DAY_MS: i64 = 600_000; // compressed diurnal cycle
const BUDGET: u32 = 3;

#[derive(Clone)]
pub struct Signal {
    pub name: String,
    pub id: u64,
    comp: usize,
    zone: usize,
    metric: usize,
}

pub fn signals() -> Vec<Signal> {
    let mut v = Vec::new();
    for (ci, (c, _)) in COMPONENTS.iter().enumerate() {
        for (zi, (z, _)) in ZONES.iter().enumerate() {
            for (mi, m) in METRICS.iter().enumerate() {
                let name = format!("{c}.{z}.{m}");
                // top bit pattern keeps ids above 2^53 so the string encoding is exercised
                let id = fnv1a(&name) | (1u64 << 60);
                v.push(Signal { name, id, comp: ci, zone: zi, metric: mi });
            }
        }
    }
    v
}

fn series_json(s: &Signal, interval_ns: i64) -> String {
    let cfg = match s.metric {
        0 | 1 => "\"kind\":\"counter\",\"min\":0",
        2 => "\"kind\":\"gauge\",\"min\":0,\"max\":60000,\"max_step\":20000",
        3 => "\"kind\":\"gauge\",\"min\":0,\"max\":100,\"max_step\":60",
        _ => "\"kind\":\"gauge\",\"min\":0,\"max\":100000,\"max_step\":5000",
    };
    format!(
        "{{\"t\":\"series\",\"series\":{},\"name\":\"{}\",{},\"expected_interval_ns\":{}}}",
        fmt_id(s.id),
        s.name,
        cfg,
        interval_ns
    )
}

/// Triangle-wave load in permille (400..=1000), integer only.
fn load_permille(t_ms: i64) -> i64 {
    let p = t_ms.rem_euclid(DAY_MS);
    let half = DAY_MS / 2;
    let tri = if p < half { p * 1000 / half } else { (DAY_MS - p) * 1000 / half };
    400 + tri * 600 / 1000
}

#[derive(Clone, Debug)]
pub struct TruthRec {
    pub id: u32,
    pub hazard: u8,
    pub signals: Vec<u64>,
    pub names: Vec<String>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
    pub grace_ns: i64,
}

impl TruthRec {
    pub fn to_json(&self, scenario: &str) -> String {
        // signals / names are comma-joined strings so every line is a flat JSON object.
        let ids: Vec<String> = self.signals.iter().map(|i| i.to_string()).collect();
        format!(
            "{{\"id\":{},\"scenario\":\"{}\",\"hazard\":{},\"name\":\"{}\",\"signals\":\"{}\",\"names\":\"{}\",\"start_ns\":{},\"end_ns\":{},\"derived\":{},\"grace_ns\":{}}}",
            self.id, scenario, self.hazard, HAZARD_NAMES[self.hazard as usize - 1],
            ids.join(","), self.names.join(","), self.start_ns, self.end_ns, self.derived, self.grace_ns
        )
    }
}

pub struct Generated {
    pub input: String,
    pub truth: Vec<TruthRec>,
    pub truth_jsonl: String,
    pub samples: u64,
}

/// An injection instance (one repeat) resolved to signal indices and ns times.
struct Active {
    inj: Injection,
    sigs: Vec<usize>,
    start_ns: i64,
    end_ns: i64,
}

enum Ev {
    Emit(usize),
    Deliver(Sample),
    Tick,
}

struct SigState {
    noise: Xoshiro256,
    inj: Xoshiro256,
    counter: i64,
    seq: u64,
    emitted: u64,
}

pub fn generate(sc: &Scenario, seed_override: Option<u64>) -> Generated {
    let seed = seed_override.unwrap_or(sc.seed);
    let sigs = signals();
    let interval_ns = sc.interval_ms * MS;
    let end_ns = EPOCH_NS + sc.duration_s * SEC;
    let grace_ns = 3 * interval_ns;

    // Resolve injections (repeats) and write the ground-truth log.
    let mut actives: Vec<Active> = Vec::new();
    let mut truth: Vec<TruthRec> = Vec::new();
    let mut tid = 0u32;
    let mut add_truth = |hazard: u8, sel: &[usize], s: i64, e: i64, derived: bool, truth: &mut Vec<TruthRec>| {
        tid += 1;
        truth.push(TruthRec {
            id: tid,
            hazard,
            signals: sel.iter().map(|&i| sigs[i].id).collect(),
            names: sel.iter().map(|&i| sigs[i].name.clone()).collect(),
            start_ns: s,
            end_ns: e,
            derived,
            grace_ns,
        });
    };
    for inj in &sc.injections {
        let sel: Vec<usize> = (0..sigs.len()).filter(|&i| glob_match(&inj.signal, &sigs[i].name)).collect();
        for r in 0..inj.repeat {
            let s = EPOCH_NS + (inj.start_s + r * inj.period_s) * SEC;
            let e = EPOCH_NS + (inj.end_s + r * inj.period_s) * SEC;
            add_truth(inj.hazard, &sel, s, e, false, &mut truth);
            if inj.hazard == 8 {
                // A delay opens a gap and, when it ends, delayed samples arrive behind newer ones.
                let d = inj.param("delay_ms", 3000) * MS;
                add_truth(7, &sel, s, s + d + interval_ns, true, &mut truth);
                add_truth(5, &sel, e, e + d + interval_ns, true, &mut truth);
            }
            actives.push(Active { inj: inj.clone(), sigs: sel.clone(), start_ns: s, end_ns: e });
        }
    }

    // Header: threshold table and series declarations.
    let mut out = String::new();
    out.push_str(&format!(
        "{{\"t\":\"table\",\"version\":1,\"window_ns\":{},\"global_budget\":1000,\"sample_keep\":10,\"budget\":{},\"expected_interval_ns\":{}}}\n",
        SEC, BUDGET, interval_ns
    ));
    for s in &sigs {
        out.push_str(&series_json(s, interval_ns));
        out.push('\n');
    }

    let mut st: Vec<SigState> = (0..sigs.len())
        .map(|i| SigState {
            noise: Xoshiro256::new(seed ^ fnv1a(&format!("noise{i}"))),
            inj: Xoshiro256::new(seed ^ fnv1a(&format!("inj{i}"))),
            counter: 0,
            seq: 0,
            emitted: 0,
        })
        .collect();

    let mut heap: BinaryHeap<Reverse<(i64, u64)>> = BinaryHeap::new();
    let mut slab: Vec<Option<Ev>> = Vec::new();
    let push = |heap: &mut BinaryHeap<Reverse<(i64, u64)>>, slab: &mut Vec<Option<Ev>>, t: i64, e: Ev| {
        let seq = slab.len() as u64;
        slab.push(Some(e));
        heap.push(Reverse((t, seq)));
    };
    push(&mut heap, &mut slab, EPOCH_NS + SEC, Ev::Tick);
    for (i, _) in sigs.iter().enumerate() {
        let phase = (fnv1a(&sigs[i].name) % (interval_ns as u64 / 1000)) as i64 * 1000; // stagger, ns
        push(&mut heap, &mut slab, EPOCH_NS + phase, Ev::Emit(i));
    }

    let mut samples = 0u64;
    while let Some(Reverse((t, seq))) = heap.pop() {
        let ev = slab[seq as usize].take().unwrap();
        match ev {
            Ev::Tick => {
                if t <= end_ns {
                    out.push_str(&format_tick(t));
                    out.push('\n');
                    push(&mut heap, &mut slab, t + SEC, Ev::Tick);
                }
            }
            Ev::Deliver(s) => {
                out.push_str(&format_sample(&s));
                out.push('\n');
                samples += 1;
            }
            Ev::Emit(i) => {
                if t >= end_ns {
                    continue;
                }
                push(&mut heap, &mut slab, t + interval_ns, Ev::Emit(i));
                emit(i, t, &sigs[i], &mut st[i], &actives, interval_ns, &mut |at, s| {
                    push(&mut heap, &mut slab, at, Ev::Deliver(s))
                });
            }
        }
    }

    let truth_jsonl: String = truth.iter().map(|t| t.to_json(&sc.name) + "\n").collect();
    Generated { input: out, truth, truth_jsonl, samples }
}

fn base_value(sig: &Signal, t: i64, stt: &mut SigState, interval_ms: i64) -> f64 {
    let t_ms = (t - EPOCH_NS) / MS;
    let load = load_permille(t_ms);
    let comp_rate = COMPONENTS[sig.comp].1;
    let zone_pm = ZONES[sig.zone].1;
    match sig.metric {
        0 | 1 => {
            let mut rate = comp_rate * zone_pm / 1000 * load / 1000; // requests per second
            if sig.metric == 1 {
                rate /= 150;
            }
            let noise = stt.noise.range(-3, 3) * rate / 100;
            stt.counter += (rate + noise).max(0) * interval_ms / 1000 + stt.noise.range(0, 2);
            stt.counter as f64
        }
        2 => (20 + 10 * sig.comp as i64 + load * 30 / 1000 + stt.noise.range(0, 5)) as f64,
        3 => (15 + load * 55 / 1000 + stt.noise.range(0, 4)) as f64,
        _ => ((load - 700) / 50 + stt.noise.range(-1, 1)).max(0) as f64,
    }
}

/// One emission of one signal at event time `t`: applies injectors, assigns the
/// sequence number, schedules delivery (and burst extras).
fn emit(
    i: usize,
    t: i64,
    sig: &Signal,
    st: &mut SigState,
    actives: &[Active],
    interval_ns: i64,
    deliver: &mut dyn FnMut(i64, Sample),
) {
    let mut v = base_value(sig, t, st, interval_ns / MS);
    st.emitted += 1;
    let mut thin_skip = false;
    let mut drop = false;
    let mut extra_delay = 0i64;
    let mut burst = 1i64;
    for a in actives {
        if t < a.start_ns || t >= a.end_ns || !a.sigs.contains(&i) {
            continue;
        }
        let inj = &a.inj;
        match inj.hazard {
            1 => drop = true,
            2 => v = 0.0,
            3 => {
                let m = inj.param("modulus", 4096);
                v = (v as i64).rem_euclid(m) as f64;
            }
            4 => {
                const GARBAGE: [f64; 5] = [f64::NAN, f64::INFINITY, 1e9, -1000.0, 1e308];
                v = GARBAGE[st.inj.below(5) as usize];
            }
            5 => {
                if st.emitted % inj.param("every", 4) as u64 == 0 {
                    extra_delay += inj.param("delay_ms", 1500) * MS;
                }
            }
            6 => burst = burst.max(inj.param("factor", 10)),
            7 => {
                if st.emitted % inj.param("factor", 4) as u64 != 0 {
                    thin_skip = true;
                }
            }
            8 => extra_delay += inj.param("delay_ms", 3000) * MS,
            9 => {} // version mismatch lives in ground truth only (cold path)
            10 => v += (inj.param("drift_milli_per_s", 5000) * ((t - a.start_ns) / MS) / 1_000_000) as f64,
            _ => {}
        }
    }
    if thin_skip {
        return;
    }
    st.seq += 1;
    if drop {
        return;
    }
    let base = st.inj.range(10, 50) * MS;
    deliver(
        t + base + extra_delay,
        Sample { series: sig.id, seq: Some(st.seq), event_ns: t, arrival_ns: t + base + extra_delay, value: v },
    );
    for k in 1..burst {
        st.seq += 1;
        let at = t + base + k * (interval_ns * 8 / 10) / burst;
        deliver(at, Sample { series: sig.id, seq: Some(st.seq), event_ns: t, arrival_ns: at, value: v });
    }
}
