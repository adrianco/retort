//! Deterministic discrete-event simulator (ADR 12): the payment system across
//! zones, hazard injectors, ground truth, the hot+cold pipeline, and a scorer.
pub mod rng;
pub mod toml;
pub mod score;
pub mod diffgen;

use plausibility_core::{Filter, Output, Params, Sample, SeriesConfig};
use plausibility_io::Input;
use plausibility_memory::{ColdConfig, ColdPath, DeclaredTopology, SeriesMeta};
use rng::Rng;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const SEC: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hazard { Missing, Zeroed, Overflow, Corrupted, OutOfOrder, TooRapid, Infrequent, Delayed, Coordination, Degradation }

pub const HAZARDS: [Hazard; 10] = [Hazard::Missing, Hazard::Zeroed, Hazard::Overflow, Hazard::Corrupted, Hazard::OutOfOrder, Hazard::TooRapid, Hazard::Infrequent, Hazard::Delayed, Hazard::Coordination, Hazard::Degradation];

impl Hazard {
    pub fn index(self) -> usize { self as usize }
    pub fn flag(self) -> u16 { 1 << self.index() }
    pub fn name(self) -> &'static str { plausibility_core::flags::NAMES[self.index()] }
    pub fn from_name(s: &str) -> Option<Hazard> { HAZARDS.iter().copied().find(|h| h.name() == s) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Injection {
    pub hazard: Hazard,
    pub series: Vec<u64>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub derived: bool,
    /// Hazard-specific magnitude: delay ms, burst rate per second, thinning factor.
    pub magnitude: i64,
}

impl Injection {
    pub fn active(&self, t: i64) -> bool { t >= self.start_ns && t < self.end_ns }
    pub fn to_json(&self) -> String {
        format!("{{\"hazard\":\"{}\",\"series\":[{}],\"start_ns\":{},\"end_ns\":{},\"derived\":{}}}", self.hazard.name(),
            self.series.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(","), self.start_ns, self.end_ns, self.derived)
    }
    pub fn from_json(line: &str) -> Result<Injection, String> {
        let o = plausibility_io::json::parse(line)?;
        let h = o.get("hazard").and_then(|v| v.as_str()).and_then(Hazard::from_name).ok_or("bad hazard")?;
        let series = o.get("series").and_then(|v| v.as_arr()).ok_or("bad series")?.iter().filter_map(|v| v.as_u64()).collect();
        Ok(Injection { hazard: h, series, start_ns: o.req_i64("start_ns")?, end_ns: o.req_i64("end_ns")?, derived: o.opt_bool("derived")?.unwrap_or(false), magnitude: 0 })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_ns: i64,
    pub day_ns: i64,
    pub zones: u32,
    pub cold: bool,
    pub canary: bool,
    pub budget: u32,
    pub injections: Vec<Injection>,
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Scenario, String> {
        let d = toml::parse(text)?;
        let g = |k: &str| toml::get(&d.root, k);
        let mut s = Scenario {
            name: g("name").and_then(|v| v.as_str()).unwrap_or("unnamed").to_string(),
            seed: g("seed").and_then(|v| v.as_i64()).unwrap_or(1) as u64,
            duration_ns: (g("duration_s").and_then(|v| v.as_f64()).unwrap_or(60.0) * SEC as f64) as i64,
            day_ns: (g("day_s").and_then(|v| v.as_f64()).unwrap_or(600.0) * SEC as f64) as i64,
            zones: g("zones").and_then(|v| v.as_i64()).unwrap_or(3).clamp(1, 3) as u32,
            cold: g("cold").and_then(|v| v.as_bool()).unwrap_or(true),
            canary: g("canary").and_then(|v| v.as_bool()).unwrap_or(true),
            budget: g("budget").and_then(|v| v.as_i64()).unwrap_or(10) as u32,
            injections: vec![],
        };
        for (name, t) in &d.arrays {
            if name != "injection" { return Err(format!("unknown table [[{name}]]")); }
            let gi = |k: &str| toml::get(t, k);
            let hazard = gi("hazard").and_then(|v| v.as_str()).and_then(Hazard::from_name).ok_or("injection: bad hazard")?;
            let series = match gi("series") { Some(toml::Val::Arr(a)) => a.iter().filter_map(|v| v.as_i64()).map(|v| v as u64).collect(), Some(v) => vec![v.as_i64().ok_or("bad series")? as u64], None => return Err("injection: series required".into()) };
            let def_mag = match hazard { Hazard::Delayed => 5000, Hazard::TooRapid => 200, Hazard::Infrequent => 3, Hazard::Degradation => 900, _ => 0 };
            s.injections.push(Injection {
                hazard, series,
                start_ns: (gi("start_s").and_then(|v| v.as_f64()).ok_or("start_s required")? * SEC as f64) as i64,
                end_ns: (gi("end_s").and_then(|v| v.as_f64()).ok_or("end_s required")? * SEC as f64) as i64,
                derived: gi("derived").and_then(|v| v.as_bool()).unwrap_or(false),
                magnitude: gi("magnitude").and_then(|v| v.as_i64()).unwrap_or(def_mag),
            });
        }
        Ok(s)
    }
}

/// Series id: service * 1000 + zone * 100 + metric (SPEC.md §10).
pub fn series_id(service: u32, zone: u32, metric: u32) -> u64 { (service * 1000 + zone * 100 + metric) as u64 }
pub const SERVICES: [(u32, &str); 3] = [(1, "api"), (2, "fraud"), (3, "payment")];
pub const METRICS: [(u32, &str); 3] = [(1, "requests"), (2, "latency_ms"), (3, "errors")];
pub const CANARY: u64 = 9001;

pub fn series_name(id: u64) -> String {
    if id == CANARY { return "canary".into(); }
    let s = (id / 1000) as u32; let z = ((id / 100) % 10) as u32; let m = (id % 100) as u32;
    let sn = SERVICES.iter().find(|x| x.0 == s).map(|x| x.1).unwrap_or("?");
    let mn = METRICS.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or("?");
    format!("{sn}.{}.{mn}", ["a", "b", "c"].get(z as usize).unwrap_or(&"?"))
}

pub fn topology(sc: &Scenario) -> Vec<SeriesMeta> {
    let mut v = vec![];
    for &(s, _) in &SERVICES { for z in 0..sc.zones { for &(m, _) in &METRICS {
        v.push(SeriesMeta { id: series_id(s, z, m), service: s, zone: z, metric: m, counter: m != 2, version: "1.0".into(), canary_value: None, interval_ns: SEC });
    } } }
    if sc.canary { v.push(SeriesMeta { id: CANARY, service: 9, zone: 0, metric: 1, counter: false, version: "1.0".into(), canary_value: Some(42.0), interval_ns: SEC }); }
    v
}

pub fn config_for(m: &SeriesMeta, budget: u32) -> SeriesConfig {
    let base = SeriesConfig { interval_ns: m.interval_ns, max_lag_ns: 2 * SEC, budget, ..SeriesConfig::default() };
    if m.canary_value.is_some() { SeriesConfig { min: 0.0, max: 100.0, ..base } }
    else if m.counter { SeriesConfig { min: 0.0, max: 1e15, counter: true, ..base } }
    else { SeriesConfig { min: 0.0, max: 60_000.0, max_step: 1000.0, ..base } }
}

/// The result of a simulator run.
pub struct Run {
    pub inputs: Vec<Input>,
    pub outputs: Vec<Output>,
    pub ground_truth: Vec<Injection>,
    pub intervals: Vec<(u64, i64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ev { Emit(usize), Deliver(usize), Tick, Batch }

struct SimSeries { meta: SeriesMeta, seq: u64, counter: f64, emits: u64, last_value: f64 }

pub fn simulate(sc: &Scenario) -> Run {
    let mut rng = Rng::new(sc.seed);
    let metas = topology(sc);
    let params = Params { cold_enabled: sc.cold, default_config: SeriesConfig { budget: sc.budget, ..SeriesConfig::default() }, ..Params::default() };
    let mut filter = Filter::new(params);
    let mut cold = ColdPath::new(DeclaredTopology::new(metas.clone(), vec![1, 2, 3]), ColdConfig::default());
    let mut inputs = vec![Input::Params(params)];
    let mut outputs: Vec<Output> = vec![];
    let mut series: Vec<SimSeries> = vec![];
    for m in &metas {
        let c = config_for(m, sc.budget);
        filter.configure(m.id, c);
        inputs.push(Input::Config(m.id, c));
        series.push(SimSeries { meta: m.clone(), seq: 0, counter: 1000.0 * (1 + rng.below(1000)) as f64, emits: 0, last_value: 0.0 });
    }
    let mut heap: BinaryHeap<Reverse<(i64, u64, Ev)>> = BinaryHeap::new();
    let mut evseq = 0u64;
    let mut push = |heap: &mut BinaryHeap<Reverse<(i64, u64, Ev)>>, t: i64, e: Ev| { evseq += 1; heap.push(Reverse((t, evseq, e))); };
    for (i, s) in series.iter().enumerate() { push(&mut heap, (s.meta.id as i64 * 7919 % 1000) * MS, Ev::Emit(i)); }
    push(&mut heap, 250 * MS, Ev::Tick);
    if sc.cold { push(&mut heap, SEC, Ev::Batch); }
    let mut pending: Vec<Sample> = vec![];
    let mut batch_start = 0usize;
    let pct = |t: i64| -> i64 { let day = sc.day_ns.max(1); let ph = t.rem_euclid(day); 50 + (100 * (day - (2 * ph - day).abs())) / day };

    while let Some(Reverse((t, _, ev))) = heap.pop() {
        if t > sc.duration_ns { break; }
        match ev {
            Ev::Tick => {
                inputs.push(Input::Tick(t));
                filter.tick(t, &mut |o| outputs.push(*o));
                push(&mut heap, t + 250 * MS, Ev::Tick);
            }
            Ev::Batch => {
                for inj in &sc.injections {
                    if inj.hazard == Hazard::Coordination {
                        for &id in &inj.series { cold.set_version(id, if inj.active(t) { "2.0" } else { "1.0" }); }
                    }
                }
                cold.ingest(&outputs[batch_start..]);
                batch_start = outputs.len();
                let table = cold.publish(t);
                for e in &table.entries {
                    filter.set_cold(e.series, e.flags, e.valid_until_ns, table.version);
                    inputs.push(Input::Cold { series: e.series, flags: e.flags, valid_until_ns: e.valid_until_ns, version: table.version });
                }
                push(&mut heap, t + SEC, Ev::Batch);
            }
            Ev::Deliver(k) => {
                let s = pending[k];
                inputs.push(Input::Sample(s));
                filter.observe(&s, &mut |o| outputs.push(*o));
            }
            Ev::Emit(i) => {
                let s = &mut series[i];
                let m = &s.meta;
                let active: Vec<&Injection> = sc.injections.iter().filter(|j| j.active(t) && j.series.contains(&m.id)).collect();
                let has = |h: Hazard| active.iter().find(|j| j.hazard == h).copied();
                let mut next = t + m.interval_ns;
                // True value.
                let mut v = if m.canary_value.is_some() { 42.0 } else if m.counter {
                    let inc = if m.metric == 3 { 1 + rng.below(3) as i64 } else {
                        let base = 100 * pct(t) / 100;
                        let scale = match m.service { 1 => 100, 2 => 98, _ => 97 };
                        base * scale / 100 + rng.noise(3)
                    };
                    if has(Hazard::Zeroed).is_none() { s.counter += inc.max(0) as f64; }
                    s.counter
                } else {
                    let base = match m.service { 1 => 100, 2 => 30, _ => 50 };
                    (base + rng.noise(5)) as f64
                };
                let mut deliver = true;
                let mut extra_lag = 0i64;
                if let Some(j) = has(Hazard::TooRapid) {
                    next = t + m.interval_ns / j.magnitude.max(1);
                    if rng.below(2) == 0 { v = s.last_value; }
                }
                if has(Hazard::Missing).is_some() { deliver = false; }
                if has(Hazard::Zeroed).is_some() && !m.counter { v = 0.0; }
                if has(Hazard::Overflow).is_some() { v = if m.counter { s.counter % 4096.0 } else { f64::INFINITY }; }
                if has(Hazard::Corrupted).is_some() { v = match rng.below(3) { 0 => f64::NAN, 1 => -1.0, _ => 1e12 }; }
                if has(Hazard::OutOfOrder).is_some() && rng.below(2) == 0 { extra_lag += m.interval_ns * 3 / 2; }
                if let Some(j) = has(Hazard::Infrequent) { if s.emits % j.magnitude.max(1) as u64 != 0 { deliver = false; } }
                if let Some(j) = has(Hazard::Delayed) { extra_lag += j.magnitude * MS; }
                if let Some(j) = has(Hazard::Degradation) { extra_lag += (t - j.start_ns) / MS * j.magnitude / ((j.end_ns - j.start_ns) / MS).max(1) * MS; }
                s.emits += 1;
                s.last_value = v;
                if deliver {
                    s.seq += 1;
                    let lag = rng.range(5, 30) * MS + rng.range(5, 20) * MS + extra_lag;
                    pending.push(Sample { series: m.id, event_ns: t, arrival_ns: t + lag, seq: s.seq, value: v });
                    push(&mut heap, t + lag, Ev::Deliver(pending.len() - 1));
                }
                push(&mut heap, next, Ev::Emit(i));
            }
        }
    }
    inputs.push(Input::Flush(sc.duration_ns));
    filter.flush(sc.duration_ns, &mut |o| outputs.push(*o));
    Run { inputs, outputs, ground_truth: sc.injections.clone(), intervals: metas.iter().map(|m| (m.id, m.interval_ns)).collect() }
}

#[cfg(test)]
mod tests;
