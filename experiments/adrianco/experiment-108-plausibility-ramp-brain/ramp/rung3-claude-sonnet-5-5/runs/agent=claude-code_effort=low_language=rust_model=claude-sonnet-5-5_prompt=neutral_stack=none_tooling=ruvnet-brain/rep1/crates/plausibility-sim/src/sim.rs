//! Discrete-event simulator of the payment model system (ADR 12).
use crate::codec::*;
use crate::rng::Rng;
use plausibility_core::*;
use serde::Deserialize;
use serde_json::json;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Deserialize, Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub seed: u64,
    pub duration_s: i64,
    #[serde(default = "d_interval")]
    pub interval_ms: i64,
    #[serde(default = "d_load")]
    pub load: f64,
    pub budget: Option<u64>,
    #[serde(default)]
    pub injection: Vec<Injection>,
}
fn d_interval() -> i64 { 1000 }
fn d_load() -> f64 { 100.0 }

#[derive(Deserialize, Clone, Debug)]
pub struct Injection {
    pub hazard: String,
    pub series: String,
    pub start_s: f64,
    pub end_s: f64,
    pub factor: Option<i64>,
    pub delay_s: Option<f64>,
    pub mode: Option<String>,
}

pub fn hazard_bit(name: &str) -> Option<u32> {
    Some(match name {
        "missing" => 0, "zeroed" => 1, "overflowed" => 2, "corrupted" => 3, "out_of_order" => 4,
        "too_rapid" => 5, "infrequent" => 6, "delayed" => 7, "coordination" => 8, "degradation" => 9,
        _ => return None,
    })
}

pub fn glob(pat: &str, s: &str) -> bool {
    let p: Vec<&str> = pat.split('*').collect();
    if p.len() == 1 { return pat == s; }
    let mut rest = s;
    if !rest.starts_with(p[0]) { return false; }
    rest = &rest[p[0].len()..];
    for mid in &p[1..p.len() - 1] {
        match rest.find(mid) { Some(i) => rest = &rest[i + mid.len()..], None => return false }
    }
    rest.ends_with(p[p.len() - 1])
}

struct Sig {
    name: String,
    id: u64,
    counter: bool,
    share: f64,
    value: f64,
    seq: i64,
    k: i64,
}

enum Ev { Emit(usize), Arrive(Sample), Tick }

pub struct Generated {
    pub input: String,
    pub ground_truth: String,
    pub series: Vec<(String, u64)>,
}

const SEC: i64 = 1_000_000_000;

fn series_cfg(counter: bool, interval_ns: i64) -> SeriesConfig {
    SeriesConfig {
        expected_interval_ns: interval_ns,
        min: 0.0,
        max: 1.0e18,
        max_step: if counter { 5000.0 } else { 5000.0 },
        monotonic: counter,
        lag_limit_ns: 2 * interval_ns,
    }
}

pub fn generate(sc: &Scenario) -> Result<Generated, String> {
    let interval = sc.interval_ms * 1_000_000;
    let dur = sc.duration_s * SEC;
    let mut rng = Rng::new(sc.seed);
    let mut sigs: Vec<Sig> = Vec::new();
    for comp in ["api", "fraud", "payment"] {
        for zone in ["a", "b", "c"] {
            for (m, counter, share) in [("requests_total", true, 1.0), ("errors_total", true, 0.02), ("latency_ms", false, 1.0)] {
                let name = format!("{comp}.{zone}.{m}");
                sigs.push(Sig { id: fnv1a(&name), name, counter, share, value: if counter { 0.0 } else { 50.0 }, seq: 0, k: 0 });
            }
        }
    }
    let mut cfg = Config::default();
    cfg.budget = sc.budget.unwrap_or(100);
    cfg.max_series = 1000;
    let mut lines = vec![config_to_json(&cfg).to_string()];
    for s in &sigs {
        lines.push(series_cfg_line(s.id, &series_cfg(s.counter, interval)).to_string());
    }

    // Resolve injections.
    struct Resolved { inj: Injection, idx: Vec<usize>, start: i64, end: i64, delay: i64 }
    let mut res = Vec::new();
    let mut gt = Vec::new();
    let grace = 3 * interval;
    for (n, inj) in sc.injection.iter().enumerate() {
        let bit = hazard_bit(&inj.hazard).ok_or(format!("unknown hazard {}", inj.hazard))?;
        let idx: Vec<usize> = (0..sigs.len()).filter(|&i| glob(&inj.series, &sigs[i].name)).collect();
        if idx.is_empty() { return Err(format!("injection {n}: no series match {}", inj.series)); }
        let start = (inj.start_s * SEC as f64) as i64;
        let end = (inj.end_s * SEC as f64) as i64;
        let delay = match inj.hazard.as_str() {
            "delayed" => (inj.delay_s.unwrap_or(5.0) * SEC as f64) as i64,
            "degradation" => (inj.end_s - inj.start_s) as i64 * 50_000_000,
            _ => 0,
        };
        let cold = matches!(bit, 1 | 8 | 9);
        gt.push(json!({"id": n, "hazard": inj.hazard, "bit": bit, "series": idx.iter().map(|&i| sigs[i].id.to_string()).collect::<Vec<_>>(),
            "series_names": idx.iter().map(|&i| sigs[i].name.clone()).collect::<Vec<_>>(),
            "start_ns": start, "end_ns": end, "grace_ns": grace, "exclude_until_ns": end + grace + delay,
            "path": if cold { "cold" } else { "hot" }, "derived": false}).to_string());
        if delay > 0 {
            gt.push(json!({"id": n, "hazard": "derived", "bit": bit, "series": idx.iter().map(|&i| sigs[i].id.to_string()).collect::<Vec<_>>(),
                "series_names": [], "start_ns": end, "end_ns": end + delay, "grace_ns": grace, "exclude_until_ns": end + grace + delay,
                "path": "hot", "derived": true}).to_string());
        }
        res.push(Resolved { inj: inj.clone(), idx, start, end, delay });
    }

    let mut heap: BinaryHeap<Reverse<(i64, u64, usize)>> = BinaryHeap::new();
    let mut evs: Vec<Ev> = Vec::new();
    let mut counter = 0u64;
    macro_rules! push { ($t:expr, $e:expr) => {{ evs.push($e); heap.push(Reverse(($t, counter, evs.len() - 1))); counter += 1; }}; }
    for i in 0..sigs.len() {
        let j = rng.below(interval as u64 / 2) as i64; // stagger
        push!(j, Ev::Emit(i));
    }
    push!(SEC, Ev::Tick);

    while let Some(Reverse((now, _, e))) = heap.pop() {
        match std::mem::replace(&mut evs[e], Ev::Tick) {
            Ev::Tick => {
                lines.push(json!({"tick": now}).to_string());
                if now + SEC <= dur { push!(now + SEC, Ev::Tick); }
            }
            Ev::Arrive(s) => lines.push(sample_to_json(&s).to_string()),
            Ev::Emit(i) => {
                let t = now;
                // schedule next emission
                let jitter = rng.noise(interval / 40);
                let next = (sigs[i].k + 1) * interval + jitter;
                let base = next.max(t + 1);
                sigs[i].k += 1;
                if base < dur { push!(base, Ev::Emit(i)); }
                // produce value
                let load = sc.load * (1.0 + 0.3 * ((t as f64 / SEC as f64) * std::f64::consts::TAU / 600.0).sin());
                let sg = &mut sigs[i];
                if sg.counter {
                    let inc = (load * sg.share * interval as f64 / SEC as f64) as i64 + rng.noise(3);
                    sg.value += inc.max(0) as f64;
                } else {
                    sg.value = (50.0 + load * 0.2 + rng.noise(8) as f64).max(1.0);
                }
                let mut v = sg.value;
                let lag = 20_000_000 + rng.below(30_000_000) as i64;
                let mut arrive = t + lag;
                let mut copies = 1i64;
                let mut drop = false;
                for r in res.iter().filter(|r| r.idx.contains(&i) && t >= r.start && t < r.end) {
                    match r.inj.hazard.as_str() {
                        "missing" => drop = true,
                        "zeroed" => v = 0.0,
                        "overflowed" => v = if r.inj.mode.as_deref() == Some("reset") { v % 1000.0 } else { v + 1.0e19 },
                        "corrupted" => v = f64::NAN,
                        "out_of_order" => if sg.k % 2 == 0 { arrive = t + interval + interval / 2 + lag },
                        "too_rapid" => copies = r.inj.factor.unwrap_or(500),
                        "infrequent" => if sg.k % r.inj.factor.unwrap_or(5) != 0 { drop = true },
                        "delayed" => arrive += r.delay,
                        "degradation" => arrive += (t - r.start) / SEC * 50_000_000,
                        _ => {}
                    }
                }
                if drop { sg.seq += 1; continue; }
                for j in 0..copies {
                    let tj = t + j * interval / copies;
                    sg.seq += 1;
                    let s = Sample { series: sg.id, t: tj, a: arrive + j * interval / copies, seq: Some(sg.seq), v };
                    let at = s.a;
                    push!(at, Ev::Arrive(s));
                }
            }
        }
    }
    Ok(Generated {
        input: lines.join("\n") + "\n",
        ground_truth: gt.join("\n") + if gt.is_empty() { "" } else { "\n" },
        series: sigs.iter().map(|s| (s.name.clone(), s.id)).collect(),
    })
}

pub fn load_scenario(text: &str) -> Result<Scenario, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}
