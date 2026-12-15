//! `plausibility-sim`: deterministic discrete-event simulator (ADR 12).
//!
//! The model system is the payment example: customer load drives an API,
//! a fraud gateway and a payment service in zones a, b and c. Each service
//! in each zone emits `rps` (gauge), `latency_ms` (gauge), `requests` and
//! `errors` (counters); each zone also carries a canary (gauge, constant 42).
//! Everything is integer arithmetic on nanosecond time from a seeded PRNG.

pub mod jsonl;
pub mod prng;
pub mod score;
pub mod fuzz;

use jsonl::Op;
use plausibility_core::{Config, Sample, ValueKind};
use prng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BinaryHeap;
use std::cmp::Reverse;

pub const SEC: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;
pub const SERVICES: [&str; 3] = ["api", "fraud", "payment"];
pub const ZONES: [&str; 3] = ["a", "b", "c"];
pub const METRICS: [(&str, ValueKind); 4] = [
    ("rps", ValueKind::Gauge),
    ("latency_ms", ValueKind::Gauge),
    ("requests", ValueKind::Counter),
    ("errors", ValueKind::Counter),
];
pub const CANARY_VALUE: f64 = 42.0;

/// The ten sensor-metric hazards, in flag-bit order.
pub const HAZARDS: [&str; 10] = [
    "missing",
    "zeroed",
    "overflowed",
    "corrupted",
    "out_of_order",
    "too_rapid",
    "infrequent",
    "delayed",
    "coordination",
    "degradation",
];

pub fn hazard_bit(h: &str) -> Option<u16> {
    HAZARDS.iter().position(|x| *x == h).map(|i| 1u16 << i)
}

/// FNV-1a 64 of the series name: the 64-bit series id.
pub fn series_id(name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[derive(Clone, Debug, Serialize)]
pub struct SeriesInfo {
    pub name: String,
    pub id: u64,
    pub service: String,
    pub zone: String,
    pub metric: String,
    #[serde(skip)]
    pub kind: ValueKind,
    pub period_ns: i64,
}

pub fn catalog() -> Vec<SeriesInfo> {
    let mut v = Vec::new();
    for z in ZONES {
        for s in SERVICES {
            for (m, k) in METRICS {
                let name = format!("{s}.{z}.{m}");
                v.push(SeriesInfo {
                    id: series_id(&name),
                    name,
                    service: s.into(),
                    zone: z.into(),
                    metric: m.into(),
                    kind: k,
                    period_ns: SEC,
                });
            }
        }
        let name = format!("canary.{z}.value");
        v.push(SeriesInfo {
            id: series_id(&name),
            name,
            service: "canary".into(),
            zone: z.into(),
            metric: "value".into(),
            kind: ValueKind::Gauge,
            period_ns: SEC,
        });
    }
    v
}

/// Declared topology (ADR 12): directed service edges per zone.
pub fn topology() -> Vec<(String, String)> {
    let mut e = Vec::new();
    for z in ZONES {
        e.push((format!("api.{z}"), format!("fraud.{z}")));
        e.push((format!("fraud.{z}"), format!("payment.{z}")));
    }
    e
}

// ------------------------------------------------------------- scenario ----

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Injection {
    pub hazard: String,
    /// Glob over series names (`*` matches any substring).
    pub series: String,
    pub start_s: f64,
    pub end_s: f64,
    #[serde(default)]
    pub derived: bool,
    /// Hazard-specific magnitude (see SPEC.md §8); 0 means the default.
    #[serde(default)]
    pub magnitude: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Scenario {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub seed: u64,
    pub duration_s: i64,
    #[serde(default = "default_tick_ms")]
    pub tick_ms: i64,
    /// Load multiplier in percent (100 = nominal).
    #[serde(default = "default_load")]
    pub load_pct: i64,
    #[serde(default, rename = "inject")]
    pub injections: Vec<Injection>,
}

fn default_tick_ms() -> i64 {
    100
}
fn default_load() -> i64 {
    100
}

impl Scenario {
    pub fn from_toml(s: &str) -> Result<Scenario, String> {
        toml::from_str(s).map_err(|e| e.to_string())
    }
}

pub fn glob(pat: &str, s: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == s;
    }
    let mut pos = 0;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            if !s.starts_with(p) {
                return false;
            }
            pos = p.len();
        } else if i == parts.len() - 1 {
            return s.len() >= pos + p.len() && s[pos..].ends_with(p);
        } else if let Some(k) = s[pos..].find(p) {
            pos += k + p.len();
        } else {
            return false;
        }
    }
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroundTruth {
    pub id: usize,
    pub hazard: String,
    pub series: Vec<String>,
    pub series_ids: Vec<String>,
    pub start_ns: i64,
    pub end_ns: i64,
    pub grace_ns: i64,
    pub derived: bool,
}

pub struct SimOutput {
    pub ops: Vec<Op>,
    pub truth: Vec<GroundTruth>,
    pub catalog: Vec<SeriesInfo>,
}

struct Emit {
    arrival: i64,
    order: u64,
    sample: Sample,
    name: usize,
    version: u32,
}

/// Generate the hot-path input stream and ground truth for a scenario.
pub fn simulate(sc: &Scenario, cfg: &Config) -> SimOutput {
    let cat = catalog();
    let mut rng = Rng::new(sc.seed);
    let dur = sc.duration_s * SEC;

    // Ground truth.
    let mut truth = Vec::new();
    for (i, inj) in sc.injections.iter().enumerate() {
        let sel: Vec<&SeriesInfo> = cat.iter().filter(|s| glob(&inj.series, &s.name)).collect();
        let maxp = sel.iter().map(|s| s.period_ns).max().unwrap_or(SEC);
        truth.push(GroundTruth {
            id: i,
            hazard: inj.hazard.clone(),
            series: sel.iter().map(|s| s.name.clone()).collect(),
            series_ids: sel.iter().map(|s| s.id.to_string()).collect(),
            start_ns: (inj.start_s * 1e3) as i64 * MS,
            end_ns: (inj.end_s * 1e3) as i64 * MS,
            grace_ns: 3 * maxp,
            derived: inj.derived,
        });
        // A delay produces out-of-order arrivals as the backlog drains.
        if inj.hazard == "delayed" && !inj.derived {
            let mag = if inj.magnitude > 0 { inj.magnitude * MS } else { 3 * SEC };
            let t = truth.last().unwrap().clone();
            truth.push(GroundTruth {
                id: 0,
                hazard: "out_of_order".into(),
                start_ns: t.end_ns,
                end_ns: t.end_ns + mag,
                derived: true,
                ..t
            });
        }
    }
    for (i, t) in truth.iter_mut().enumerate() {
        t.id = i;
    }

    // Discrete-event generation: one source event per series per period,
    // ordered by (time, sequence).
    let mut heap: BinaryHeap<Reverse<(i64, u64, usize)>> = BinaryHeap::new();
    let mut order = 0u64;
    let mut seqs = vec![0u64; cat.len()];
    let mut counters = vec![0i64; cat.len()];
    let mut phase_count = vec![0u64; cat.len()];
    for (i, s) in cat.iter().enumerate() {
        let phase = rng.range_i64(0, s.period_ns - 1);
        heap.push(Reverse((phase, order, i)));
        order += 1;
    }
    let mut emits: Vec<Emit> = Vec::new();
    while let Some(Reverse((t, _, i))) = heap.pop() {
        if t >= dur {
            continue;
        }
        let s = &cat[i];
        let next = t + s.period_ns + rng.noise(s.period_ns / 50);
        heap.push(Reverse((next, order, i)));
        order += 1;
        phase_count[i] += 1;

        // Load: triangle-wave "diurnal" cycle of 600 s, integer only.
        let cyc = (t / SEC) % 600;
        let tri = if cyc < 300 { cyc } else { 600 - cyc }; // 0..300
        let mut rps = (1000 + tri * 2) * sc.load_pct / 100;
        rps = rps * match s.service.as_str() {
            "api" => 100,
            "fraud" => 98,
            _ => 96,
        } / 100;
        rps += rng.noise(20);
        let active: Vec<(usize, &Injection)> = sc
            .injections
            .iter()
            .enumerate()
            .filter(|(_, inj)| {
                glob(&inj.series, &s.name)
                    && t >= (inj.start_s * 1e3) as i64 * MS
                    && t < (inj.end_s * 1e3) as i64 * MS
            })
            .collect();
        // Zone failure: a zeroed `rps` on a service also zeroes its traffic.
        let zeroed = active.iter().any(|(_, j)| j.hazard == "zeroed");
        if zeroed {
            rps = 0;
        }
        let mut value: f64 = match s.metric.as_str() {
            "rps" => rps as f64,
            "latency_ms" => (20 + rng.noise(4) + if s.service == "fraud" { 15 } else { 0 }) as f64,
            "requests" => {
                counters[i] += rps * s.period_ns / SEC;
                counters[i] as f64
            }
            "errors" => {
                counters[i] += rps / 200 + rng.range_i64(0, 1);
                counters[i] as f64
            }
            _ => CANARY_VALUE,
        };
        let mut lag = rng.range_i64(5 * MS, 20 * MS);
        let mut version = 1u32;
        let mut copies = 1i64;
        let mut drop = false;
        let mut extra_arrival = 0i64;
        let parity = phase_count[i] % 2 == 1;
        for (_, inj) in &active {
            let mag = inj.magnitude;
            let start = (inj.start_s * 1e3) as i64 * MS;
            match inj.hazard.as_str() {
                "missing" => drop = true,
                "zeroed" => value = 0.0,
                "overflowed" => {
                    value = if s.kind == ValueKind::Counter {
                        (counters[i] % 4096) as f64
                    } else {
                        f64::INFINITY
                    }
                }
                "corrupted" => value = if parity { f64::NAN } else { 7.5e13 },
                "out_of_order" => {
                    if parity {
                        extra_arrival += s.period_ns * 3 / 2
                    }
                }
                "too_rapid" => copies = if mag > 0 { mag } else { 40 },
                "infrequent" => drop = drop || phase_count[i] % (if mag > 0 { mag as u64 } else { 4 }) != 0,
                "delayed" => lag += if mag > 0 { mag * MS } else { 3 * SEC },
                "coordination" => version = if mag > 0 { mag as u32 } else { 2 },
                "degradation" => {
                    // Lag grows by `mag` µs per second of injection (default 10 ms/s).
                    let rate = if mag > 0 { mag * 1000 } else { 10 * MS };
                    lag += (t - start) / SEC * rate;
                }
                _ => {}
            }
        }
        if drop {
            continue;
        }
        for c in 0..copies {
            seqs[i] += 1;
            let ev = t + c * (s.period_ns / copies.max(1));
            let sample = Sample {
                series: s.id,
                seq: seqs[i],
                event_ns: ev,
                arrival_ns: ev + lag + extra_arrival,
                value,
                kind: s.kind,
            };
            emits.push(Emit { arrival: sample.arrival_ns, order: order + c as u64, sample, name: i, version });
        }
        order += copies as u64;
    }
    emits.sort_by_key(|e| (e.arrival, e.order));

    let mut ops = vec![Op::Reset(*cfg)];
    let tick = sc.tick_ms * MS;
    let mut next_tick = tick;
    for e in emits {
        while next_tick < e.arrival {
            ops.push(Op::Tick(next_tick));
            next_tick += tick;
        }
        ops.push(Op::Sample { sample: e.sample, name: Some(cat[e.name].name.clone()), version: e.version });
    }
    let end = dur;
    while next_tick <= end {
        ops.push(Op::Tick(next_tick));
        next_tick += tick;
    }
    ops.push(Op::Flush);
    SimOutput { ops, truth, catalog: cat }
}

pub fn ops_to_jsonl(ops: &[Op]) -> String {
    let mut s = String::new();
    for op in ops {
        s.push_str(&jsonl::op_to_json(op).to_string());
        s.push('\n');
    }
    s
}

pub fn records_to_jsonl(recs: &[plausibility_core::Record]) -> String {
    let mut s = String::new();
    for r in recs {
        s.push_str(&jsonl::record_to_json(r).to_string());
        s.push('\n');
    }
    s
}

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(data);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// The default hot-path configuration used for the corpus.
pub fn corpus_config() -> Config {
    Config::default()
}
