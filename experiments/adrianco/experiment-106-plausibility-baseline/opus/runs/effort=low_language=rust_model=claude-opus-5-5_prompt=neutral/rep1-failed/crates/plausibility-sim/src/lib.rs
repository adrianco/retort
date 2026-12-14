//! `plausibility-sim`: deterministic discrete-event simulator of the
//! three-zone payment system (ADR 12), hazard injectors, ground truth,
//! scorer, and golden-corpus tooling (ADR 4).

pub mod prng;
pub mod score;

use plausibility_core::*;
use plausibility_corpus::Op;
use plausibility_memory::{Canary, ColdConfig, ColdPath, DeclaredTopology, NeighbourCoherence, SeriesMeta};
use prng::Xoshiro256;
use serde::{Deserialize, Serialize};

pub const NS: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;
pub const COMPONENTS: [&str; 3] = ["api", "fraud", "payment"];
pub const ZONES: [&str; 3] = ["a", "b", "c"];
pub const METRICS: [&str; 3] = ["rps", "latency_ms", "errors_total"];
pub const CANARY_VALUE: f64 = 42.0;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Injection {
    pub hazard: String,
    /// Dot-separated selector; `*` matches one segment (e.g. `api.*.rps`).
    pub selector: String,
    pub start_s: f64,
    pub end_s: f64,
    /// Hazard-specific strength (burst size, delay seconds, thinning factor...).
    #[serde(default)]
    pub factor: f64,
    #[serde(default)]
    pub derived: bool,
}

fn default_interval() -> i64 {
    1000
}
fn default_rps() -> i64 {
    300
}
fn default_tick() -> i64 {
    250
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Scenario {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub seed: u64,
    pub duration_s: i64,
    #[serde(default = "default_interval")]
    pub interval_ms: i64,
    #[serde(default = "default_rps")]
    pub base_rps: i64,
    #[serde(default = "default_tick")]
    pub tick_ms: i64,
    /// Run the cold path and record its table swaps in the stream.
    #[serde(default)]
    pub cold: bool,
    #[serde(default, rename = "injection")]
    pub injections: Vec<Injection>,
}

impl Scenario {
    pub fn from_toml(s: &str) -> Result<Self, String> {
        toml::from_str(s).map_err(|e| e.to_string())
    }
}

/// FNV-1a 64 of the series name: the series id.
pub fn series_id(name: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

pub fn all_series() -> Vec<SeriesMeta> {
    let mut v = vec![];
    for c in COMPONENTS {
        for z in ZONES {
            for m in METRICS {
                let name = format!("{c}.{z}.{m}");
                v.push(SeriesMeta { id: series_id(&name), name, component: c.into(), zone: z.into(), metric: m.into() });
            }
        }
    }
    for z in ZONES {
        let name = format!("canary.{z}.value");
        v.push(SeriesMeta { id: series_id(&name), name, component: "canary".into(), zone: z.into(), metric: "value".into() });
    }
    v
}

pub fn selector_matches(sel: &str, name: &str) -> bool {
    let a: Vec<&str> = sel.split('.').collect();
    let b: Vec<&str> = name.split('.').collect();
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| *x == "*" || x == y)
}

/// The threshold table the simulator's series are configured with (SPEC.md §9).
pub fn base_table(sc: &Scenario) -> Table {
    let iv = sc.interval_ms * MS;
    let mut t = Table { version: 1, global_budget: 2000, ..Table::default() };
    for s in all_series() {
        let mut c = SeriesConfig {
            expected_interval_ns: iv,
            lag_limit_ns: 2 * NS,
            budget: 10,
            min: 0.0,
            ..SeriesConfig::default()
        };
        match s.metric.as_str() {
            "rps" => {
                c.max = 100_000.0;
                c.max_step = 10_000.0;
            }
            "latency_ms" => {
                c.max = 60_000.0;
                c.max_step = 30_000.0;
            }
            "errors_total" => c.kind = SeriesKind::Counter,
            _ => {
                c.max = 1000.0;
            }
        }
        t.series.push((s.id, c));
    }
    t.normalise()
}

pub fn topology() -> DeclaredTopology {
    DeclaredTopology { series: all_series(), chain: COMPONENTS.iter().map(|s| s.to_string()).collect() }
}

/// One line of the ground-truth log.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Truth {
    pub hazard: String,
    pub series: Vec<String>,
    pub names: Vec<String>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub grace_ns: i64,
    pub derived: bool,
}

pub struct SimOutput {
    pub ops: Vec<Op>,
    pub truth: Vec<Truth>,
    pub series: Vec<SeriesMeta>,
}

#[derive(Clone, Copy)]
struct Gen {
    sample: Sample,
    version: u32,
}

fn s_to_ns(s: f64) -> i64 {
    (s * 1000.0).round() as i64 * MS
}

/// Diurnal load factor in per mille: a triangle wave between 700 and 1300.
fn diurnal(t_ns: i64) -> i64 {
    let period = 600 * NS;
    let pos = t_ns.rem_euclid(period) / MS; // ms
    let half = period / MS / 2;
    let tri = if pos < half { pos * 1000 / half } else { (2 * half - pos) * 1000 / half };
    700 + 600 * tri / 1000
}

/// Run a scenario: generate, inject, (optionally) run the cold path, and
/// assemble the time-ordered hot-path input stream with its ground truth.
pub fn simulate(sc: &Scenario) -> SimOutput {
    let series = all_series();
    let iv = sc.interval_ms * MS;
    let dur = sc.duration_s * NS;
    let mut rng = Xoshiro256::seed(sc.seed);
    let grace = 3 * iv;

    // ground truth, including derived exclusions for delays
    let mut truth = vec![];
    for inj in &sc.injections {
        let names: Vec<String> =
            series.iter().filter(|s| selector_matches(&inj.selector, &s.name)).map(|s| s.name.clone()).collect();
        let ids: Vec<String> = names.iter().map(|n| series_id(n).to_string()).collect();
        let (start, end) = (s_to_ns(inj.start_s), s_to_ns(inj.end_s));
        truth.push(Truth {
            hazard: inj.hazard.clone(),
            series: ids.clone(),
            names: names.clone(),
            start_ns: start,
            end_ns: end,
            grace_ns: grace,
            derived: inj.derived,
        });
        let tail = match inj.hazard.as_str() {
            "delayed" => Some(s_to_ns(delay_s(inj))),
            "degradation" => Some(s_to_ns(drift_max_s(inj))),
            "out_of_order" => Some(2 * iv),
            _ => None,
        };
        if let Some(tail) = tail {
            truth.push(Truth {
                hazard: inj.hazard.clone(),
                series: ids,
                names,
                start_ns: end,
                end_ns: end + tail + grace,
                grace_ns: grace,
                derived: true,
            });
        }
    }

    // generation
    let mut errors: Vec<i64> = series.iter().map(|_| 1_000_000 + rng.range(0, 1000)).collect();
    let mut gens: Vec<Gen> = Vec::new();
    let steps = dur / iv;
    let mut rps_now = [[0i64; 3]; 3];
    for k in 0..steps {
        for (si, s) in series.iter().enumerate() {
            let phase = (si as i64 * 37 * MS) % iv;
            let t_ev = k * iv + phase;
            let zi = ZONES.iter().position(|z| *z == s.zone).unwrap();
            let ci = COMPONENTS.iter().position(|c| *c == s.component);
            let value: f64 = match (ci, s.metric.as_str()) {
                (Some(ci), "rps") => {
                    let v = if ci == 0 {
                        sc.base_rps * diurnal(t_ev) / 1000 + rng.range(-5, 5) + zi as i64 * 7
                    } else {
                        rps_now[ci - 1][zi] * (100 - ci as i64 * 2) / 100 + rng.range(-3, 3)
                    };
                    let v = v.max(0);
                    rps_now[ci][zi] = v;
                    v as f64
                }
                (Some(ci), "latency_ms") => ([40, 25, 60][ci] + rng.range(0, 20)) as f64,
                (Some(ci), _) => {
                    errors[si] += rps_now[ci][zi] / 100 + rng.range(0, 2);
                    errors[si] as f64
                }
                (None, _) => CANARY_VALUE,
            };
            let lag = 5 * MS + rng.range(0, 20) * MS;
            let base = Gen {
                sample: Sample { series: s.id, event_ns: t_ev, arrival_ns: t_ev + lag, seq: Some(k as u64 * 1000), value },
                version: 1,
            };
            let mut out = vec![base];
            for inj in &sc.injections {
                if inj.derived || !selector_matches(&inj.selector, &s.name) {
                    continue;
                }
                let (start, end) = (s_to_ns(inj.start_s), s_to_ns(inj.end_s));
                if t_ev < start || t_ev >= end {
                    continue;
                }
                out = apply(inj, out, k, start, iv, s.metric == "errors_total", &mut rng);
            }
            gens.extend(out);
        }
    }

    // assemble the time-ordered stream: (time, class, order)
    let mut events: Vec<(i64, u8, usize)> = Vec::with_capacity(gens.len() + (dur / (sc.tick_ms * MS)) as usize * 2);
    for (i, g) in gens.iter().enumerate() {
        events.push((g.sample.arrival_ns, 0, i));
    }
    let mut t = sc.tick_ms * MS;
    let end_time = dur;
    while t <= end_time {
        events.push((t, 1, 0));
        t += sc.tick_ms * MS;
    }
    if sc.cold {
        let mut t = NS;
        while t <= end_time {
            events.push((t, 2, 0));
            t += NS;
        }
    }
    events.sort();

    let base = base_table(sc);
    let mut ops = vec![Op::Init { max_series: 1024 }];
    let mut cold = sc.cold.then(|| {
        let mut c = ColdPath::new(
            topology(),
            Box::new(NeighbourCoherence { metrics: vec!["rps".into()] }),
            ColdConfig::default(),
        );
        for s in series.iter().filter(|s| s.component == "canary") {
            c.canaries.push(Canary { id: s.id, value: CANARY_VALUE, interval_ns: iv, max_lag_ns: 2 * NS });
        }
        c
    });
    let mut first = base.clone();
    if sc.cold {
        first.cold_enabled = true;
        first.cold_valid_until_ns = ColdConfig::default().validity_ns;
    }
    ops.push(Op::Table(first));
    let mut batch: Vec<(Sample, u32)> = vec![];
    for (time, class, idx) in events {
        match class {
            0 => {
                let g = gens[idx];
                if cold.is_some() {
                    batch.push((g.sample, g.version));
                }
                ops.push(Op::Sample { sample: g.sample, version: g.version });
            }
            1 => ops.push(Op::Tick { now_ns: time }),
            _ => {
                let c = cold.as_mut().unwrap();
                c.ingest(&batch);
                batch.clear();
                ops.push(Op::Table(c.publish(&base, time)));
            }
        }
    }
    ops.push(Op::Flush);
    SimOutput { ops, truth, series }
}

fn delay_s(inj: &Injection) -> f64 {
    if inj.factor > 0.0 {
        inj.factor
    } else {
        5.0
    }
}

fn drift_max_s(inj: &Injection) -> f64 {
    if inj.factor > 0.0 {
        inj.factor
    } else {
        4.0
    }
}

fn apply(inj: &Injection, mut xs: Vec<Gen>, k: i64, start: i64, iv: i64, counter: bool, rng: &mut Xoshiro256) -> Vec<Gen> {
    match inj.hazard.as_str() {
        "missing" => xs.clear(),
        "zeroed" => xs.iter_mut().for_each(|g| g.sample.value = 0.0),
        "overflowed" => xs.iter_mut().for_each(|g| {
            g.sample.value = if counter { (g.sample.value as i64 % 1024) as f64 } else { f64::INFINITY }
        }),
        "corrupted" => xs.iter_mut().for_each(|g| {
            g.sample.value = if rng.below(2) == 0 { f64::NAN } else { g.sample.value * 1e6 + 1e6 }
        }),
        "out_of_order" => {
            if k % 2 == 1 {
                xs.iter_mut().for_each(|g| g.sample.event_ns -= iv * 3 / 2);
            }
        }
        "too_rapid" => {
            let n = if inj.factor >= 2.0 { inj.factor as i64 } else { 50 };
            let mut out = vec![];
            for g in &xs {
                for j in 0..n {
                    let mut c = *g;
                    c.sample.event_ns += j * iv / n;
                    c.sample.arrival_ns += j * iv / n;
                    c.sample.seq = c.sample.seq.map(|q| q + j as u64);
                    if j >= n / 2 && !counter {
                        c.sample.value += (j - n / 2) as f64;
                    }
                    out.push(c);
                }
            }
            xs = out;
        }
        "infrequent" => {
            let f = if inj.factor >= 2.0 { inj.factor as i64 } else { 4 };
            if k % f != 0 {
                xs.clear();
            }
        }
        "delayed" => xs.iter_mut().for_each(|g| g.sample.arrival_ns += s_to_ns(delay_s(inj))),
        "coordination" => xs.iter_mut().for_each(|g| g.version = 2),
        "degradation" => {
            let end = s_to_ns(inj.end_s);
            xs.iter_mut().for_each(|g| {
                let el = (g.sample.event_ns - start).max(0) as i128;
                let extra = (s_to_ns(drift_max_s(inj)) as i128 * el / (end - start).max(1) as i128) as i64;
                g.sample.arrival_ns += extra;
            })
        }
        _ => {}
    }
    xs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(inj: &str) -> Scenario {
        Scenario::from_toml(&format!(
            "name='t'\nseed=3\nduration_s=60\n{inj}"
        ))
        .unwrap()
    }

    #[test]
    fn deterministic_from_seed() {
        let s = sc("[[injection]]\nhazard='too_rapid'\nselector='api.a.rps'\nstart_s=10\nend_s=20\n");
        let a = plausibility_corpus::to_jsonl(&simulate(&s).ops, plausibility_corpus::op_to_json);
        let b = plausibility_corpus::to_jsonl(&simulate(&s).ops, plausibility_corpus::op_to_json);
        assert_eq!(a, b);
        let mut s2 = s.clone();
        s2.seed = 4;
        let c = plausibility_corpus::to_jsonl(&simulate(&s2).ops, plausibility_corpus::op_to_json);
        assert_ne!(a, c);
    }

    #[test]
    fn stream_is_time_ordered_and_sized() {
        let out = simulate(&sc(""));
        let mut last = i64::MIN;
        let mut n = 0;
        for op in &out.ops {
            if let Op::Sample { sample, .. } = op {
                assert!(sample.arrival_ns >= last);
                last = sample.arrival_ns;
                n += 1;
            }
        }
        assert_eq!(n, 60 * 30);
    }

    #[test]
    fn selectors() {
        assert!(selector_matches("api.*.rps", "api.b.rps"));
        assert!(!selector_matches("api.*.rps", "api.b.latency_ms"));
        assert!(!selector_matches("api.*", "api.b.rps"));
    }

    #[test]
    fn missing_injection_drops_samples() {
        let out = simulate(&sc("[[injection]]\nhazard='missing'\nselector='api.a.rps'\nstart_s=10\nend_s=20\n"));
        let id = series_id("api.a.rps");
        let n = out.ops.iter().filter(|o| matches!(o, Op::Sample { sample, .. } if sample.series == id)).count();
        assert_eq!(n, 50);
        assert_eq!(out.truth.len(), 1);
    }

    #[test]
    fn delayed_adds_derived_tail() {
        let out = simulate(&sc("[[injection]]\nhazard='delayed'\nselector='api.a.rps'\nstart_s=10\nend_s=20\n"));
        assert_eq!(out.truth.len(), 2);
        assert!(out.truth[1].derived);
    }
}

/// Edge-case biased random stream for differential testing (ADR 4 layer 2):
/// window boundaries, counter wraps, NaN/Inf, sequence gaps, bursts across
/// rung thresholds, cardinality at the cap, table swaps and ticks.
pub fn random_stream(seed: u64) -> Vec<Op> {
    let mut r = Xoshiro256::seed(seed);
    let max_series = 1 + r.below(6) as usize;
    let mut table = Table { window_ns: [NS, 100 * MS, 7][r.below(3) as usize], ..Table::default() };
    table.sample_keep = 1 + r.below(5) as u32;
    table.global_budget = if r.below(3) == 0 { 5 + r.below(40) } else { u64::MAX };
    let mk_cfg = |r: &mut Xoshiro256| SeriesConfig {
        expected_interval_ns: [0, 50 * MS, 200 * MS, NS][r.below(4) as usize],
        kind: if r.below(2) == 0 { SeriesKind::Gauge } else { SeriesKind::Counter },
        min: [f64::NEG_INFINITY, 0.0, -10.0][r.below(3) as usize],
        max: [f64::INFINITY, 100.0, 1e9][r.below(3) as usize],
        max_step: [f64::INFINITY, 10.0, 0.5][r.below(3) as usize],
        lag_limit_ns: [0, 10 * MS, NS][r.below(3) as usize],
        budget: 1 + r.below(8) as u32,
        cold_flags: (r.below(1 << 12) as u16) & (COLD_MASK | MISSING),
    };
    table.default = mk_cfg(&mut r);
    for id in 0..r.below(4) {
        table.series.push((id, mk_cfg(&mut r)));
    }
    if r.below(3) == 0 {
        table.cold_enabled = true;
        table.cold_valid_until_ns = r.range(0, 3 * NS);
    }
    let mut ops = vec![Op::Init { max_series }, Op::Table(table.clone().normalise())];
    let mut t: i64 = r.range(-NS, NS);
    let n = 1 + r.below(300);
    let mut seqs = [0u64; 10];
    for _ in 0..n {
        match r.below(40) {
            0 => ops.push(Op::Tick { now_ns: t + r.range(0, 4 * NS) }),
            1 => {
                table.version = table.version.wrapping_add(1);
                table.default = mk_cfg(&mut r);
                ops.push(Op::Table(table.clone().normalise()));
            }
            2 => ops.push(Op::Flush),
            _ => {
                t += match r.below(6) {
                    0 => 0,
                    1 => table.window_ns - t.rem_euclid(table.window_ns), // exactly on a boundary
                    2 => r.range(0, 5 * NS),
                    _ => r.range(0, 30 * MS),
                };
                let series = if r.below(10) == 0 { u64::MAX - r.below(3) } else { r.below(10) };
                let si = (series % 10) as usize;
                seqs[si] = match r.below(5) {
                    0 => seqs[si].saturating_sub(r.below(3)),
                    1 => seqs[si] + 1 + r.below(10),
                    _ => seqs[si] + 1,
                };
                let value = match r.below(16) {
                    0 => f64::NAN,
                    1 => f64::INFINITY,
                    2 => f64::NEG_INFINITY,
                    3 => -0.0,
                    4 => 9.3e18,
                    5 => 5e-324,
                    6 => -(r.below(1000) as f64) / 7.0,
                    7..=9 => 3.25,
                    _ => r.below(1_000_000) as f64 / 3.0,
                };
                let sample = Sample {
                    series,
                    event_ns: t - r.range(-MS, 2 * NS),
                    arrival_ns: t,
                    seq: if r.below(4) == 0 { None } else { Some(seqs[si]) },
                    value,
                };
                ops.push(Op::Sample { sample, version: 1 });
            }
        }
    }
    ops.push(Op::Flush);
    ops
}
