//! Deterministic discrete-event simulation of the payment model system (ADR 12).
use crate::io::{config_to_json, sample_to_json};
use crate::rng::Rng;
use crate::scenario::{Injection, Scenario, HAZARD_NAMES};
use plausibility_core::{Config, Sample};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const NS: i64 = 1_000_000_000;
pub const INTERVAL_NS: i64 = NS;

#[derive(Clone, Debug)]
pub struct SeriesDef {
    pub name: String,
    pub id: u64,
    pub counter: bool,
    pub base: i64,
}

pub fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// customer -> api -> fraud gateway -> payment, replicated in zones a, b, c.
pub fn catalog() -> Vec<SeriesDef> {
    let mut v = Vec::new();
    for comp in ["api", "fraud", "payment"] {
        for zone in ["a", "b", "c"] {
            for (metric, counter, base) in [("requests", true, 100), ("latency_ms", false, 50), ("errors", false, 5), ("queue", false, 20)] {
                let name = format!("{}.{}.{}", comp, zone, metric);
                v.push(SeriesDef { id: fnv1a(&name), name, counter, base });
            }
        }
    }
    v.push(SeriesDef { id: fnv1a("canary.a.heartbeat"), name: "canary.a.heartbeat".into(), counter: false, base: 42 });
    v
}

fn matches(sel: &str, name: &str) -> bool {
    match sel.strip_suffix('*') {
        Some(p) => name.starts_with(p),
        None => sel == name,
    }
}

#[derive(Clone, Debug)]
pub struct Truth {
    pub id: usize,
    pub hazard: u8,
    pub series: Vec<(String, u64)>,
    pub start: i64,
    pub end: i64,
    pub grace: i64,
    pub derived: bool,
}

impl Truth {
    pub fn to_json(&self) -> String {
        let names: Vec<String> = self.series.iter().map(|(n, _)| format!("\"{}\"", n)).collect();
        let ids: Vec<String> = self.series.iter().map(|(_, i)| format!("\"{}\"", i)).collect();
        format!(
            "{{\"id\":{},\"hazard\":{},\"name\":\"{}\",\"series\":[{}],\"ids\":[{}],\"start\":{},\"end\":{},\"grace\":{},\"derived\":{}}}",
            self.id, self.hazard, HAZARD_NAMES[self.hazard as usize - 1], names.join(","), ids.join(","), self.start, self.end, self.grace, self.derived
        )
    }
}

struct Pt {
    t: i64,
    a: i64,
    seq: Option<u64>,
    v: f64,
}

pub struct Generated {
    pub input: Vec<String>,
    pub truth: Vec<Truth>,
}

/// The default hot-path configuration used by the simulator and the corpus.
pub fn sim_config() -> Config {
    Config::default()
}

fn in_range(t: i64, i: &Injection) -> bool {
    t >= (i.start_s * NS as f64) as i64 && t < (i.end_s * NS as f64) as i64
}

pub fn generate(sc: &Scenario) -> Generated {
    let mut rng = Rng::new(sc.seed);
    let cat = catalog();
    let dur = sc.duration_s * NS;
    let mut truth = Vec::new();
    for (k, inj) in sc.injections.iter().enumerate() {
        let series: Vec<(String, u64)> = cat.iter().filter(|s| matches(&inj.series, &s.name)).map(|s| (s.name.clone(), s.id)).collect();
        let delay_extra = if inj.hazard == 8 { (inj.param * NS as f64) as i64 } else { 0 };
        truth.push(Truth {
            id: k,
            hazard: inj.hazard,
            series,
            start: (inj.start_s * NS as f64) as i64,
            end: (inj.end_s * NS as f64) as i64 + delay_extra,
            grace: 3 * INTERVAL_NS,
            derived: inj.derived,
        });
    }

    // event queue ordered by (time, sequence)
    let mut heap: BinaryHeap<Reverse<(i64, u64, usize)>> = BinaryHeap::new();
    let mut events: Vec<String> = Vec::new();
    let mut eseq = 0u64;
    let mut push = |heap: &mut BinaryHeap<Reverse<(i64, u64, usize)>>, events: &mut Vec<String>, time: i64, line: String| {
        events.push(line);
        heap.push(Reverse((time, eseq, events.len() - 1)));
        eseq += 1;
    };

    for (si, def) in cat.iter().enumerate() {
        let offset = rng.below(900_000_000) as i64;
        let mut pts: Vec<Pt> = Vec::new();
        let mut counter_val = 0i64;
        let n = dur / INTERVAL_NS;
        for k in 0..n {
            let t = offset + k * INTERVAL_NS;
            // diurnal load: triangle wave compressed into the run
            let phase = (k * 4) % (2 * n.max(1)).max(2);
            let tri = if phase < n.max(1) { phase } else { 2 * n.max(1) - phase };
            let load = def.base * (100 + 40 * tri / n.max(1)) / 100;
            let v = if def.counter {
                counter_val += load + rng.noise(def.base / 10 + 1);
                counter_val as f64
            } else {
                (load + rng.noise(def.base / 10 + 1)).max(1) as f64
            };
            pts.push(Pt { t, a: t, seq: None, v });
        }
        // source-side injectors
        for inj in sc.injections.iter().filter(|i| matches(&i.series, &def.name)) {
            match inj.hazard {
                2 => pts.iter_mut().filter(|p| in_range(p.t, inj)).for_each(|p| p.v = 0.0),
                3 => pts.iter_mut().filter(|p| in_range(p.t, inj)).for_each(|p| p.v += 4.0e9),
                4 => {
                    for (j, p) in pts.iter_mut().filter(|p| in_range(p.t, inj)).enumerate() {
                        p.v = if j % 2 == 0 { f64::NAN } else { p.v + 5.0e6 };
                    }
                }
                6 => {
                    let nx = inj.param.max(2.0) as i64;
                    let mut out = Vec::new();
                    for p in pts.drain(..) {
                        if in_range(p.t, inj) {
                            for j in 0..nx {
                                out.push(Pt { t: p.t + j * (INTERVAL_NS / nx), a: p.t + j * (INTERVAL_NS / nx), seq: None, v: p.v });
                            }
                        } else {
                            out.push(p);
                        }
                    }
                    pts = out;
                }
                7 => {
                    let keep = inj.param.max(2.0) as usize;
                    let mut j = 0usize;
                    pts.retain(|p| {
                        if in_range(p.t, inj) {
                            j += 1;
                            (j - 1) % keep == 0
                        } else {
                            true
                        }
                    });
                }
                10 => {
                    let mut k2 = 0.0;
                    for p in pts.iter_mut().filter(|p| in_range(p.t, inj)) {
                        k2 += inj.param;
                        p.v += k2;
                    }
                }
                _ => {}
            }
        }
        for (q, p) in pts.iter_mut().enumerate() {
            p.seq = Some(q as u64);
        }
        // path-side injectors
        for inj in sc.injections.iter().filter(|i| matches(&i.series, &def.name)) {
            match inj.hazard {
                1 => pts.retain(|p| !in_range(p.t, inj)),
                5 => {
                    for (j, p) in pts.iter_mut().filter(|p| in_range(p.t, inj)).enumerate() {
                        if j % 2 == 0 {
                            p.a += 3 * INTERVAL_NS / 2;
                        }
                    }
                }
                8 => pts.iter_mut().filter(|p| in_range(p.t, inj)).for_each(|p| p.a = p.t + (inj.param * NS as f64) as i64),
                _ => {}
            }
        }
        for p in pts {
            let s = Sample { series: def.id, t: p.t, a: p.a, seq: p.seq, value: p.v, counter: def.counter };
            push(&mut heap, &mut events, p.a, sample_to_json(&s));
        }
        let _ = si;
    }
    // ticks once per second of stream time (after samples at the same instant)
    let mut tk = NS;
    while tk <= dur {
        push(&mut heap, &mut events, tk, format!("{{\"tick\":{}}}", tk));
        tk += NS;
    }
    let mut input = vec![config_to_json(&sim_config())];
    while let Some(Reverse((_, _, idx))) = heap.pop() {
        input.push(std::mem::take(&mut events[idx]));
    }
    Generated { input, truth }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario;

    fn sc(inj: &str) -> Scenario {
        scenario::parse(&format!("name=\"t\"\nseed=3\nduration_s=60\n{}", inj)).unwrap()
    }

    #[test]
    fn deterministic() {
        let s = sc("");
        assert_eq!(generate(&s).input, generate(&s).input);
    }
    #[test]
    fn missing_drops_samples() {
        let clean = generate(&sc("")).input.len();
        let g = generate(&sc("[[inject]]\nhazard=\"missing\"\nseries=\"api.a.requests\"\nstart_s=10\nend_s=20\n"));
        assert!(g.input.len() < clean);
        assert_eq!(g.truth.len(), 1);
        assert_eq!(g.truth[0].series.len(), 1);
    }
    #[test]
    fn input_sorted_by_arrival() {
        let g = generate(&sc("[[inject]]\nhazard=\"delayed\"\nseries=\"api.a.*\"\nstart_s=10\nend_s=20\nparam=5\n"));
        let mut last = i64::MIN;
        for l in g.input.iter().skip(1) {
            let j = crate::json::parse(l).unwrap();
            let a = j.get("a").or(j.get("tick")).unwrap().as_i64().unwrap();
            assert!(a >= last);
            last = a;
        }
    }
    #[test]
    fn rapid_adds_samples() {
        let clean = generate(&sc("")).input.len();
        let g = generate(&sc("[[inject]]\nhazard=\"too_rapid\"\nseries=\"api.a.requests\"\nstart_s=10\nend_s=12\nparam=50\n"));
        assert!(g.input.len() > clean + 90);
    }
}
