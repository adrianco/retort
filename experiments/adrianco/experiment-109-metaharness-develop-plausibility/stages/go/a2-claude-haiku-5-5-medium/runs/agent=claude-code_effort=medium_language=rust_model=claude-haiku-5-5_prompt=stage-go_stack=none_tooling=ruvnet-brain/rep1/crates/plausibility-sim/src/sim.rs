//! Deterministic discrete-event simulator of the three-zone payment system (ADR 12).

use crate::jsonl::InputLine;
use crate::rng::Rng;
use crate::scenario::{glob, Hazard, Scenario};
use plausibility_core::{series_id, Kind, Sample, SeriesConfig, ThresholdTable};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const S: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;

pub const COMPONENTS: [&str; 3] = ["api", "fraud", "payment"];
pub const ZONES: [&str; 3] = ["a", "b", "c"];
pub const MAX_SERIES: u64 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    LoadRps,
    Requests,
    Errors,
    LatencyMs,
    CpuPct,
}

#[derive(Clone, Debug)]
pub struct SeriesDef {
    pub name: String,
    pub id: u64,
    pub component: usize, // index into COMPONENTS; usize::MAX for customer
    pub zone: usize,
    pub metric: Metric,
    pub cfg: SeriesConfig,
}

fn cfg(kind: Kind, interval_s: i64, min: f64, max: f64, max_step: f64) -> SeriesConfig {
    SeriesConfig {
        kind,
        expected_interval_ns: interval_s * S,
        min,
        max,
        max_step,
        max_lag_ns: 2 * S,
        max_skew_ns: S,
        budget: 0,
    }
}

/// The model system's signals, in declaration order.
pub fn model_series() -> Vec<SeriesDef> {
    let mut v = vec![SeriesDef {
        name: "customer.load_rps".into(),
        id: series_id("customer.load_rps"),
        component: usize::MAX,
        zone: usize::MAX,
        metric: Metric::LoadRps,
        cfg: cfg(Kind::Gauge, 1, 0.0, 1e6, 1e5),
    }];
    for (c, comp) in COMPONENTS.iter().enumerate() {
        for (z, zone) in ZONES.iter().enumerate() {
            for (m, suffix, cf) in [
                (Metric::Requests, "requests", cfg(Kind::Counter, 1, 0.0, f64::INFINITY, f64::INFINITY)),
                (Metric::Errors, "errors", cfg(Kind::Counter, 1, 0.0, f64::INFINITY, f64::INFINITY)),
                (Metric::LatencyMs, "latency_ms", cfg(Kind::Gauge, 1, 0.0, 60_000.0, 5_000.0)),
                (Metric::CpuPct, "cpu_pct", cfg(Kind::Gauge, 5, 0.0, 100.0, 60.0)),
            ] {
                let name = format!("{comp}.{zone}.{suffix}");
                v.push(SeriesDef { id: series_id(&name), name, component: c, zone: z, metric: m, cfg: cf });
            }
        }
    }
    v
}

/// One ground-truth row (SPEC.md 8.2).
#[derive(Clone, Debug, PartialEq)]
pub struct Truth {
    pub injection: usize,
    pub hazard: Hazard,
    pub derived: bool,
    pub series: Vec<u64>,
    pub series_names: Vec<String>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub grace_ns: i64,
}

impl Truth {
    pub fn to_json(&self) -> String {
        let ids: Vec<String> = self.series.iter().map(|i| format!("\"{i}\"")).collect();
        let names: Vec<String> = self.series_names.iter().map(|n| format!("\"{n}\"")).collect();
        format!(
            "{{\"injection\":{},\"hazard\":\"{}\",\"hazard_number\":{},\"path\":\"{}\",\"derived\":{},\"series\":[{}],\"series_names\":[{}],\"start_ns\":{},\"end_ns\":{},\"grace_ns\":{}}}",
            self.injection,
            self.hazard.name(),
            self.hazard.number(),
            if self.hazard.hot() { "hot" } else { "cold" },
            self.derived,
            ids.join(","),
            names.join(","),
            self.start_ns,
            self.end_ns,
            self.grace_ns
        )
    }

    pub fn parse(line: &str) -> Result<Truth, String> {
        let v: serde_json::Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let s = |k: &str| v.get(k).ok_or_else(|| format!("missing {k}"));
        let ids = s("series")?.as_array().ok_or("series")?;
        let names = s("series_names")?.as_array().ok_or("series_names")?;
        Ok(Truth {
            injection: s("injection")?.as_u64().ok_or("injection")? as usize,
            hazard: Hazard::from_name(s("hazard")?.as_str().ok_or("hazard")?).ok_or("hazard name")?,
            derived: s("derived")?.as_bool().ok_or("derived")?,
            series: ids.iter().map(|x| x.as_str().and_then(|t| t.parse().ok()).ok_or("id")).collect::<Result<_, _>>()?,
            series_names: names.iter().map(|x| x.as_str().map(String::from).ok_or("name")).collect::<Result<_, _>>()?,
            start_ns: s("start_ns")?.as_i64().ok_or("start")?,
            end_ns: s("end_ns")?.as_i64().ok_or("end")?,
            grace_ns: s("grace_ns")?.as_i64().ok_or("grace")?,
        })
    }
}

pub struct SimOutput {
    pub input: Vec<InputLine>,
    pub truth: Vec<Truth>,
    pub series: Vec<SeriesDef>,
}

#[derive(Clone)]
struct SeriesRt {
    counter: u64,
    last_value: f64,
    has_last: bool,
    emit_seq: u64,
}

struct Inj {
    hazard: Hazard,
    start: i64,
    end: i64,
    members: Vec<bool>,
    delay: i64,
    mult: i64,
    keep: u64,
    max_extra: i64,
    base: Vec<Option<u64>>, // overflow: counter value at injection start
    thin_ctr: Vec<u64>,
}

fn secs_to_ns(s: f64) -> i64 {
    (s * 1e9) as i64
}

/// Run a scenario. Deterministic: the same scenario gives the same output on every platform.
pub fn simulate(sc: &Scenario) -> SimOutput {
    let series = model_series();
    let n = series.len();
    let duration = sc.duration_s * S;
    let period = sc.diurnal_period_s * S;
    let mut rng = Rng::new(sc.seed);

    let mut injs: Vec<Inj> = sc
        .injections
        .iter()
        .map(|i| Inj {
            hazard: i.hazard,
            start: secs_to_ns(i.start_s),
            end: secs_to_ns(i.end_s),
            members: series.iter().map(|s| glob(&i.selector, &s.name)).collect(),
            delay: i.delay_ms.unwrap_or(5000) * MS,
            mult: i.rate_mult.unwrap_or(100).max(1),
            keep: i.keep.unwrap_or(4).max(1),
            max_extra: i.max_extra_lag_ms.unwrap_or(1500) * MS,
            base: vec![None; n],
            thin_ctr: vec![0; n],
        })
        .collect();

    // ground truth
    let mut truth = Vec::new();
    for (k, inj) in injs.iter().enumerate() {
        let idx: Vec<usize> = (0..n).filter(|&j| inj.members[j]).collect();
        let grace = 3 * idx.iter().map(|&j| series[j].cfg.expected_interval_ns).max().unwrap_or(S);
        let ids: Vec<u64> = idx.iter().map(|&j| series[j].id).collect();
        let names: Vec<String> = idx.iter().map(|&j| series[j].name.clone()).collect();
        truth.push(Truth {
            injection: k,
            hazard: inj.hazard,
            derived: false,
            series: ids.clone(),
            series_names: names.clone(),
            start_ns: inj.start,
            end_ns: inj.end,
            grace_ns: grace,
        });
        if inj.hazard == Hazard::Delayed {
            // the delayed backlog arrives after the newer samples: derived out-of-order
            truth.push(Truth {
                injection: k,
                hazard: Hazard::OutOfOrder,
                derived: true,
                series: ids,
                series_names: names,
                start_ns: inj.end,
                end_ns: inj.end + inj.delay,
                grace_ns: grace,
            });
        }
    }

    let mut rt: Vec<SeriesRt> = (0..n)
        .map(|_| SeriesRt { counter: rng.below(1_000_000), last_value: 0.0, has_last: false, emit_seq: 0 })
        .collect();
    let mut heap: BinaryHeap<Reverse<(i64, u64, usize)>> = BinaryHeap::new();
    let mut qseq = 0u64;
    for (j, s) in series.iter().enumerate() {
        let first = rng.below(s.cfg.expected_interval_ns as u64) as i64;
        heap.push(Reverse((first, qseq, j)));
        qseq += 1;
    }

    let load = |t: i64| -> f64 {
        let ph = t.rem_euclid(period) as f64 / period as f64;
        let bump = 4.0 * ph * (1.0 - ph);
        sc.base_rps * (0.6 + 0.4 * bump)
    };

    let mut samples: Vec<(i64, u64, Sample)> = Vec::new();
    let mut order = 0u64;
    while let Some(Reverse((t, _, j))) = heap.pop() {
        if t >= duration {
            continue;
        }
        let def = &series[j];
        let mut iv = def.cfg.expected_interval_ns;
        let active: Vec<usize> =
            (0..injs.len()).filter(|&k| injs[k].members[j] && injs[k].start <= t && t < injs[k].end).collect();
        let rapid = active.iter().any(|&k| injs[k].hazard == Hazard::TooRapid);
        if rapid {
            let m = active.iter().filter(|&&k| injs[k].hazard == Hazard::TooRapid).map(|&k| injs[k].mult).max().unwrap();
            iv = (iv / m).max(1);
        }
        let dt_s = iv as f64 / 1e9;
        let l = load(t);
        let r = &mut rt[j];
        let repeat = rapid && r.has_last && rng.below(4) != 0;
        let mut value = if repeat {
            r.last_value
        } else {
            let u = rng.unit();
            let comp_factor = match def.component {
                2 => 0.98,
                _ => 1.0,
            };
            let zone_rate = l / 3.0 * comp_factor;
            match def.metric {
                Metric::LoadRps => l + 3.0 * u,
                Metric::Requests => {
                    r.counter += (zone_rate * dt_s * (1.0 + 0.05 * u)) as u64;
                    r.counter as f64
                }
                Metric::Errors => {
                    r.counter += (zone_rate * dt_s * 0.005 * (1.0 + 0.5 * u)) as u64;
                    r.counter as f64
                }
                Metric::LatencyMs => {
                    let base = [40.0, 25.0, 60.0][def.component];
                    base + 20.0 * (l / sc.base_rps) + 5.0 * u
                }
                Metric::CpuPct => ((l / sc.base_rps) * 50.0 + 5.0 * u).clamp(0.0, 100.0),
            }
        };
        r.last_value = value;
        r.has_last = true;
        let seq = r.emit_seq;
        r.emit_seq += 1;
        let counter_now = r.counter;

        let mut lag = 5 * MS + 15 * MS + rng.below(20 * MS as u64) as i64;
        let mut drop = false;
        for &k in &active {
            let inj = &mut injs[k];
            match inj.hazard {
                Hazard::Missing => drop = true,
                Hazard::Zeroed => value = 0.0,
                Hazard::Overflowed => {
                    if def.cfg.kind == Kind::Counter {
                        let b = *inj.base[j].get_or_insert(counter_now.saturating_sub(1));
                        value = counter_now.wrapping_sub(b) as f64;
                    } else {
                        value = f64::INFINITY;
                    }
                }
                Hazard::Corrupted => {
                    value = match rng.below(4) {
                        0 => f64::NAN,
                        1 => -1.0,
                        2 => 1e12,
                        _ => value * 1000.0,
                    }
                }
                Hazard::OutOfOrder => lag += rng.below(3 * def.cfg.expected_interval_ns as u64) as i64,
                Hazard::TooRapid => {}
                Hazard::Infrequent => {
                    if inj.thin_ctr[j] % inj.keep != 0 {
                        drop = true;
                    }
                    inj.thin_ctr[j] += 1;
                }
                Hazard::Delayed => lag += inj.delay,
                Hazard::Coordination => value /= 1000.0,
                Hazard::Degradation => {
                    let span = (inj.end - inj.start).max(1) as i128;
                    lag += ((inj.max_extra as i128 * (t - inj.start) as i128) / span) as i64;
                }
            }
        }
        if !drop {
            samples.push((
                t + lag,
                order,
                Sample { series: def.id, event_ns: t, arrival_ns: t + lag, seq: Some(seq), value },
            ));
            order += 1;
        }
        let jitter = rng.below((iv / 25 + 1) as u64) as i64 - iv / 50;
        heap.push(Reverse((t + iv + jitter, qseq, j)));
        qseq += 1;
    }
    samples.sort_by_key(|&(a, o, _)| (a, o));

    let mut input = Vec::with_capacity(samples.len() + 64);
    input.push(InputLine::Table { table: ThresholdTable::default(), max_series: MAX_SERIES });
    for s in &series {
        input.push(InputLine::Series { id: s.id, name: s.name.clone(), cfg: s.cfg });
    }
    let tick = sc.tick_ms * MS;
    let mut next_tick = tick;
    for (arr, _, s) in samples {
        while next_tick < arr && next_tick <= duration {
            input.push(InputLine::Tick(next_tick));
            next_tick += tick;
        }
        input.push(InputLine::Sample(s));
    }
    while next_tick <= duration {
        input.push(InputLine::Tick(next_tick));
        next_tick += tick;
    }
    input.push(InputLine::Flush);
    SimOutput { input, truth, series }
}

pub fn input_text(lines: &[InputLine]) -> String {
    let mut s = String::new();
    for l in lines {
        s.push_str(&l.to_json());
        s.push('\n');
    }
    s
}

pub fn truth_text(t: &[Truth]) -> String {
    let mut s = String::new();
    for r in t {
        s.push_str(&r.to_json());
        s.push('\n');
    }
    s
}
