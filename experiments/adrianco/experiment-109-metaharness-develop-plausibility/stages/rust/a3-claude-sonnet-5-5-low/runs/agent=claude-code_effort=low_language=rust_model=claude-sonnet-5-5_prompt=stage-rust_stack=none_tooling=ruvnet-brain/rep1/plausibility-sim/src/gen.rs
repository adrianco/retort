//! Deterministic discrete-event generation of the model system's telemetry.

use crate::prng::{fnv1a, Rng};
use crate::scenario::{matches, Scenario};
use plausibility_core::{SeriesConfig, SeriesKind, ThresholdTable};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const SEC: i64 = 1_000_000_000;
pub const COMPONENTS: [&str; 4] = ["customer", "api", "fraud", "payment"];
pub const ZONES: [&str; 3] = ["a", "b", "c"];
const SIGNALS: [&str; 3] = ["requests", "latency_ms", "cpu_pct"];

#[derive(Clone, Debug)]
pub struct SeriesDef {
    pub name: String,
    pub id: u64,
    pub cfg: SeriesConfig,
}

#[derive(Clone, Copy, Debug)]
pub struct Ev {
    pub arrival: i64,
    pub event: i64,
    pub series: usize,
    pub seq: u64,
    pub value: f64,
}

#[derive(Clone, Debug)]
pub struct Truth {
    pub id: usize,
    pub hazard: u8,
    pub signals: Vec<String>,
    pub series_ids: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
    /// Largest expected interval among the injection's series.
    pub max_interval_ns: i64,
}

pub struct Generated {
    pub series: Vec<SeriesDef>,
    /// Sorted by arrival.
    pub events: Vec<Ev>,
    pub truth: Vec<Truth>,
    pub duration_ns: i64,
}

pub fn series_defs() -> Vec<SeriesDef> {
    let mut v = Vec::new();
    for c in COMPONENTS {
        for z in ZONES {
            for s in SIGNALS {
                let name = format!("{c}.{z}.{s}");
                let mut cfg = SeriesConfig::with_interval(SEC);
                match s {
                    "requests" => {
                        cfg.kind = SeriesKind::Counter;
                        cfg.min = 0.0;
                        cfg.max = 1e15;
                        cfg.max_step = 100_000.0;
                    }
                    "latency_ms" => {
                        cfg.min = 0.0;
                        cfg.max = 10_000.0;
                        cfg.max_step = 500.0;
                    }
                    _ => {
                        cfg.min = 0.0;
                        cfg.max = 100.0;
                        cfg.max_step = 40.0;
                    }
                }
                v.push(SeriesDef { id: fnv1a(&name), name, cfg });
            }
        }
    }
    v
}

pub fn table_for(series: &[SeriesDef]) -> ThresholdTable {
    let mut t = ThresholdTable::new(1);
    t.global_budget = 4000;
    for s in series {
        t.set(s.id, s.cfg);
    }
    t
}

pub fn generate(sc: &Scenario) -> Generated {
    let series = series_defs();
    let duration_ns = sc.duration_s as i64 * SEC;
    let mut truth = Vec::new();
    // matching series per injection
    let mut inj_series: Vec<Vec<usize>> = Vec::new();
    for inj in sc.injections.iter() {
        let idxs: Vec<usize> =
            series.iter().enumerate().filter(|(_, s)| matches(&inj.signal, &s.name)).map(|(k, _)| k).collect();
        let (start_ns, end_ns) = ((inj.start_s * SEC as f64) as i64, (inj.end_s * SEC as f64) as i64);
        let mk = |hazard: u8, s: i64, e: i64, derived: bool, id: usize| Truth {
            id,
            hazard,
            signals: idxs.iter().map(|k| series[*k].name.clone()).collect(),
            series_ids: idxs.iter().map(|k| series[*k].id).collect(),
            start_ns: s,
            end_ns: e,
            derived,
            max_interval_ns: idxs.iter().map(|k| series[*k].cfg.interval_ns).max().unwrap_or(SEC),
        };
        truth.push(mk(inj.hazard, start_ns, end_ns, false, truth.len()));
        if inj.hazard == 8 {
            // the backlog after a delay arrives late and interleaved with fresh data
            let d = (if inj.param > 0.0 { inj.param } else { 8.0 } * SEC as f64) as i64;
            truth.push(mk(5, end_ns, end_ns + d, true, truth.len()));
        }
        inj_series.push(idxs);
    }

    let mut heap: BinaryHeap<Reverse<(i64, u64, usize)>> = BinaryHeap::new();
    let mut store: Vec<Ev> = Vec::new();
    let mut ord = 0u64;
    for (si, def) in series.iter().enumerate() {
        let mut rng = Rng::new(sc.seed ^ def.id);
        let phase = rng.below(SEC as u64) as i64;
        let lag0 = 5_000_000 + rng.below(45_000_000) as i64;
        let (comp_w, _) = (50 + (def.id % 100) as i64, 0);
        let is_counter = def.cfg.kind == SeriesKind::Counter;
        let mut cum: i64 = 1_000_000 + (def.id % 1000) as i64 * 1000;
        let mut last_t: Option<i64> = None;
        let active: Vec<usize> =
            (0..sc.injections.len()).filter(|i| inj_series[*i].contains(&si)).collect();
        let mut cnt = vec![0u64; sc.injections.len()];
        let mut base = vec![f64::NAN; sc.injections.len()];
        let mut seq = 0u64;
        let mut k = 0i64;
        loop {
            let base_t = phase + k * SEC;
            if base_t >= duration_ns {
                break;
            }
            k += 1;
            let mut factor = 1i64;
            for &i in &active {
                let inj = &sc.injections[i];
                let (s, e) = ((inj.start_s * SEC as f64) as i64, (inj.end_s * SEC as f64) as i64);
                if inj.hazard == 6 && base_t >= s && base_t < e {
                    factor = factor.max(if inj.param >= 1.0 { inj.param as i64 } else { 40 });
                }
            }
            for j in 0..factor {
                let t = base_t + j * (SEC / factor);
                // underlying value
                let tsec = t.div_euclid(SEC);
                let ph = tsec.rem_euclid(600);
                let tri = if ph < 300 { ph } else { 600 - ph };
                let mut v: f64;
                if is_counter {
                    let dt = t - last_t.unwrap_or(t - SEC);
                    let rate = comp_w * (70 + tri * 60 / 300) / 100;
                    cum += rate * dt / SEC + rng.below(3) as i64;
                    v = cum as f64;
                } else if def.name.ends_with("latency_ms") {
                    v = (120 + tri * 4 / 10 + rng.noise(20) + (def.id % 10) as i64) as f64 / 4.0 * 1.0
                        + 30.0;
                } else {
                    v = (80 + tri * 4 / 10 + rng.noise(10)) as f64 / 4.0 + (def.id % 5) as f64;
                }
                last_t = Some(t);
                seq += 1;
                let mut dropped = false;
                let mut extra = 0i64;
                for &i in &active {
                    let inj = &sc.injections[i];
                    let (s, e) = ((inj.start_s * SEC as f64) as i64, (inj.end_s * SEC as f64) as i64);
                    if t < s || t >= e {
                        continue;
                    }
                    let c = cnt[i];
                    cnt[i] += 1;
                    match inj.hazard {
                        1 => dropped = true,
                        2 => v = 0.0,
                        3 => {
                            if is_counter {
                                if base[i].is_nan() {
                                    base[i] = v;
                                }
                                v -= base[i];
                            } else {
                                v = 1e30;
                            }
                        }
                        4 => {
                            if c % 4 == 3 {
                                v = f64::NAN;
                            } else if is_counter {
                                v += 1e9;
                            } else {
                                v += 4000.0;
                            }
                        }
                        5 => {
                            if c % 3 == 0 {
                                extra += SEC + SEC / 2;
                            }
                        }
                        7 => {
                            let n = if inj.param >= 2.0 { inj.param as u64 } else { 5 };
                            if c % n != 0 {
                                dropped = true;
                            }
                        }
                        8 => extra += (if inj.param > 0.0 { inj.param } else { 8.0 } * SEC as f64) as i64,
                        10 => {
                            if !is_counter {
                                let pct = if inj.param > 0.0 { inj.param } else { 25.0 };
                                let frac = (t - s) as f64 / (e - s) as f64;
                                v *= 1.0 + pct / 100.0 * frac;
                            }
                        }
                        _ => {}
                    }
                }
                // lag jitter small enough never to reorder a burst on its own
                let spacing = SEC / factor;
                let jit = rng.below(((spacing / 2).min(10_000_000)).max(1) as u64) as i64;
                if dropped {
                    continue;
                }
                let arrival = t + lag0.min(spacing * 2).max(1_000) + jit + extra;
                let ev = Ev { arrival, event: t, series: si, seq, value: v };
                heap.push(Reverse((arrival, ord, store.len())));
                store.push(ev);
                ord += 1;
            }
        }
    }
    let mut events = Vec::with_capacity(store.len());
    while let Some(Reverse((_, _, i))) = heap.pop() {
        events.push(store[i]);
    }
    Generated { series, events, truth, duration_ns }
}
