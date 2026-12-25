//! System model (ADR 12). Integer arithmetic throughout except the values
//! written to the stream.
//!
//! Topology: a customer-load driver feeds API and payment replicas in zones
//! a, b, c. The fraud gateway (zone a) and the API/payment services report
//! through an observability path (agent or gateway, then collector), which adds
//! a fixed lag per hop. Controllers (autoscaler, operator, AI SRE agent) read
//! the true model state, never the observed stream, and write actions to a
//! separate log. Injections corrupt only what is observed.
//!
//! Records are scheduled into a priority queue keyed by (emit time, order) and
//! drained in that order, which gives the stream its deterministic interleaving.

use crate::hazards::{self, Effect, Hazard};
use crate::rng::{fnv1a_64, Xoshiro256StarStar, GOLDEN};
use crate::scenario::Scenario;
use plausibility_core::{Config, ThresholdTable};
use serde_json::{json, Value};
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

pub const NS: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;
pub const ZONES: [char; 3] = ['a', 'b', 'c'];
/// Share of the customer load per zone (permille).
const ZONE_SHARE_PERMILLE: [i64; 3] = [400, 350, 250];
/// Payment throughput as a share of API throughput (permille).
const PAYMENT_RATIO_PERMILLE: i64 = 900;
const CAPACITY_PER_REPLICA_RPS: i64 = 30;
const MIN_REPLICAS: i64 = 2;
const FRAUD_BASE_MS: i64 = 35;
const FRAUD_SLO_MS: i64 = 100;
const SRE_BREACH_CHECKS: u32 = 3;
const BURST_SPACING_NS: i64 = 20 * MS;
/// Observability hops per series path, in ms (agent 12 + collector 8 = 20 ms).
const HOPS_AGENT_COLLECTOR: &[i64] = &[12, 8];
const HOPS_GATEWAY_COLLECTOR: &[i64] = &[12, 8];

/// Diurnal profile, permille of base load for each hour 0..23.
pub const DIURNAL_24H_PERMILLE: [i64; 24] = [
    600, 550, 500, 480, 500, 600, 800, 1000, 1150, 1200, 1250, 1250, 1200, 1200, 1250, 1300, 1300,
    1250, 1150, 1050, 950, 850, 750, 650,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Api,
    Payment,
    Latency,
    Counter,
}

#[derive(Clone, Copy, Debug)]
pub struct SeriesDef {
    pub name: &'static str,
    pub kind: Kind,
    pub zone: usize,
    pub id: u64,
    pub component: &'static str,
    pub hops: &'static [i64],
}

pub fn series_defs() -> Vec<SeriesDef> {
    let rows: [(&'static str, Kind, usize, &'static str, &'static [i64]); 8] = [
        ("api.throughput{a}", Kind::Api, 0, "api{a}", HOPS_AGENT_COLLECTOR),
        ("api.throughput{b}", Kind::Api, 1, "api{b}", HOPS_AGENT_COLLECTOR),
        ("api.throughput{c}", Kind::Api, 2, "api{c}", HOPS_AGENT_COLLECTOR),
        ("payment.throughput{a}", Kind::Payment, 0, "payment{a}", HOPS_AGENT_COLLECTOR),
        ("payment.throughput{b}", Kind::Payment, 1, "payment{b}", HOPS_AGENT_COLLECTOR),
        ("payment.throughput{c}", Kind::Payment, 2, "payment{c}", HOPS_AGENT_COLLECTOR),
        ("fraud.latency_ms{a}", Kind::Latency, 0, "fraud-gateway{a}", HOPS_GATEWAY_COLLECTOR),
        ("payment.requests_total{a}", Kind::Counter, 0, "payment{a}", HOPS_AGENT_COLLECTOR),
    ];
    rows.iter()
        .map(|&(name, kind, zone, component, hops)| SeriesDef {
            name,
            kind,
            zone,
            id: fnv1a_64(name.as_bytes()),
            component,
            hops,
        })
        .collect()
}

pub fn series_index(defs: &[SeriesDef], name: &str) -> Option<usize> {
    defs.iter().position(|d| d.name == name)
}

/// Threshold table published at the start of every stream (SPEC section 7).
pub fn make_table(defs: &[SeriesDef]) -> ThresholdTable {
    let mut d = Config::default();
    d.min_value = 0.0;
    d.max_value = 1000.0;
    d.max_step = 60.0;
    let mut per_series = Vec::new();
    for def in defs {
        match def.kind {
            Kind::Counter => {
                let mut c = d.clone();
                c.is_counter = true;
                c.max_value = 1_000_000.0;
                c.max_step = f64::INFINITY;
                c.min_value = 0.0;
                per_series.push((def.id, c));
            }
            Kind::Latency => {
                let mut c = d.clone();
                c.max_value = 5000.0;
                c.max_step = 200.0;
                per_series.push((def.id, c));
            }
            _ => {}
        }
    }
    ThresholdTable {
        version: 1,
        cold_enabled: false,
        defaults: d,
        per_series,
        rep_map: Vec::new(),
        clusters: Vec::new(),
    }
}

/// Diurnal multiplier (permille) at second `s` of the run, linearly
/// interpolated between hourly points. Integer arithmetic only.
pub fn diurnal_permille(start_hour: i64, s: i64, profile: &[i64; 24]) -> i64 {
    let t = (start_hour * 3600 + s).rem_euclid(86_400);
    let h = (t / 3600) as usize;
    let frac = t % 3600;
    let a = profile[h];
    let b = profile[(h + 1) % 24];
    a + (b - a) * frac / 3600
}

/// An injection resolved against the series table.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub idx: usize,
    pub hazard: &'static Hazard,
    pub effect: Effect,
    pub start_s: i64,
    pub end_s: i64,
}

/// Resolve and validate every injection of a scenario.
pub fn resolve(sc: &Scenario, defs: &[SeriesDef]) -> Result<Vec<Resolved>, String> {
    sc.injections
        .iter()
        .map(|inj| {
            let idx = series_index(defs, &inj.series)
                .ok_or_else(|| format!("unknown series {:?}", inj.series))?;
            let hazard = hazards::lookup(&inj.hazard)
                .ok_or_else(|| format!("unknown hazard {:?}", inj.hazard))?;
            let effect = hazards::effect_for(&inj.hazard, &inj.params)?;
            if inj.start_s < 0 || inj.start_s > inj.end_s || inj.end_s >= sc.duration_s as i64 {
                return Err(format!(
                    "{} on {}: need 0 <= start_s <= end_s < duration_s ({}), got {}..={}",
                    inj.hazard, inj.series, sc.duration_s, inj.start_s, inj.end_s
                ));
            }
            if inj.hazard == "out_of_order" && inj.start_s < 1 {
                return Err("out_of_order needs start_s >= 1".into());
            }
            Ok(Resolved {
                idx,
                hazard,
                effect,
                start_s: inj.start_s,
                end_s: inj.end_s,
            })
        })
        .collect()
}

pub struct Simulated {
    /// Hot-path input stream (JSON Lines, ADR 4).
    pub input: Vec<String>,
    /// Ground truth (JSON Lines).
    pub truth: Vec<String>,
    /// Controller action log (JSON Lines).
    pub actions: Vec<String>,
    /// Declared topology and control contracts (JSON).
    pub topology: String,
}

struct Scheduled {
    at_ns: i64,
    order: u64,
    line: String,
}
impl PartialEq for Scheduled {
    fn eq(&self, o: &Self) -> bool {
        (self.at_ns, self.order) == (o.at_ns, o.order)
    }
}
impl Eq for Scheduled {}
impl PartialOrd for Scheduled {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Scheduled {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.at_ns, self.order).cmp(&(o.at_ns, o.order))
    }
}

/// Priority queue of pending stream lines, drained in (time, order).
#[derive(Default)]
pub struct Scheduler {
    heap: BinaryHeap<Reverse<Scheduled>>,
    next_order: u64,
}
impl Scheduler {
    pub fn schedule(&mut self, at_ns: i64, line: String) {
        let order = self.next_order;
        self.next_order += 1;
        self.heap.push(Reverse(Scheduled { at_ns, order, line }));
    }
    pub fn drain(mut self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.heap.len());
        while let Some(Reverse(s)) = self.heap.pop() {
            out.push(s.line);
        }
        out
    }
}

fn sample_line(series: u64, event_ns: i64, arrival_ns: i64, seq: u64, value: f64, version: u32) -> String {
    serde_json::to_string(&json!({"type":"sample","series":series.to_string(),"event_ns":event_ns,"arrival_ns":arrival_ns,"seq":seq,"value":value,"version":version})).unwrap()
}

fn tick_line(now_ns: i64) -> String {
    serde_json::to_string(&json!({"type": "tick", "now_ns": now_ns})).unwrap()
}

fn action_line(t_ns: i64, controller: &str, component: &str, action: &str, detail: Value) -> String {
    serde_json::to_string(&json!({"t_ns": t_ns, "controller": controller, "component": component, "action": action, "detail": detail})).unwrap()
}

/// Run the model for a scenario. Deterministic in `sc.seed`.
pub fn simulate(sc: &Scenario) -> Result<Simulated, String> {
    let defs = series_defs();
    let resolved = resolve(sc, &defs)?;
    let profile = sc.load.profile();
    let duration = sc.duration_s as i64;
    let mut sched = Scheduler::default();
    sched.schedule(
        -1,
        format!(
            r#"{{"type":"publish","table":{}}}"#,
            plausibility_core::table_to_json(&make_table(&defs))
        ),
    );

    // One RNG per series (one draw per series per second), one per injection
    // (extra draws for bursts and late samples), one for the customer load.
    let mut series_rng: Vec<Xoshiro256StarStar> = (0..defs.len())
        .map(|i| Xoshiro256StarStar::seeded(sc.seed ^ (i as u64).wrapping_mul(GOLDEN)))
        .collect();
    let mut inj_rng: Vec<Xoshiro256StarStar> = (0..resolved.len())
        .map(|i| Xoshiro256StarStar::seeded(sc.seed ^ (i as u64 + 100).wrapping_mul(GOLDEN)))
        .collect();
    let mut load_rng = Xoshiro256StarStar::seeded(sc.seed ^ 0x5EED_10AD);

    let mut counter: i64 = 1000;
    let mut replicas: [Option<i64>; 3] = [None; 3];
    let mut breach: u32 = 0;
    let mut actions: Vec<String> = Vec::new();

    for s in 0..duration {
        let t = s * NS;
        // Customer load driver: diurnal profile plus integer noise.
        let permille = diurnal_permille(sc.load.start_hour, s, &profile);
        let load_noise = (load_rng.next_u64() % 11) as i64 - 5;
        let total_rps = (sc.load.base_rps * permille / 1000 + load_noise).max(0);
        let zone_rps: [i64; 3] = std::array::from_fn(|z| total_rps * ZONE_SHARE_PERMILLE[z] / 1000);
        let fraud_true_ms = FRAUD_BASE_MS + zone_rps[0] / 10;

        // Un-injected value of every series this second.
        let mut underlying = vec![0f64; defs.len()];
        for (idx, def) in defs.iter().enumerate() {
            let r = series_rng[idx].next_u64();
            let noise10 = (r % 21) as i64 - 10;
            underlying[idx] = match def.kind {
                Kind::Api => (zone_rps[def.zone] + noise10) as f64,
                Kind::Payment => (zone_rps[def.zone] * PAYMENT_RATIO_PERMILLE / 1000 + noise10) as f64,
                Kind::Latency => (fraud_true_ms + (r % 11) as i64 - 5) as f64,
                Kind::Counter => {
                    counter += zone_rps[0] * PAYMENT_RATIO_PERMILLE / 1000 / 5 + (r % 7) as i64 - 3;
                    counter as f64
                }
            };
        }

        // Observation of every series, with the active injections applied.
        for (idx, def) in defs.iter().enumerate() {
            let mut value = underlying[idx];
            let mut lag_ms: i64 = def.hops.iter().sum();
            let mut version: u32 = 1;
            let mut suppressed = false;
            let mut burst: Option<(usize, i64)> = None;
            let mut late: Option<usize> = None;
            for (k, r) in resolved.iter().enumerate() {
                if r.idx != idx || s < r.start_s || s > r.end_s {
                    continue;
                }
                match &r.effect {
                    Effect::Suppress => suppressed = true,
                    Effect::Infrequent { interval_s } => {
                        if (s - r.start_s) % interval_s != 0 {
                            suppressed = true;
                        }
                    }
                    Effect::Burst { count } => burst = Some((k, *count)),
                    Effect::Values(vs) => {
                        value = vs[((s - r.start_s) as usize).min(vs.len() - 1)];
                    }
                    Effect::LateSample => {
                        if s == r.start_s {
                            late = Some(k);
                        }
                    }
                    Effect::LagRamp { from_ms, ramp_ms_per_s } => {
                        lag_ms = from_ms + ramp_ms_per_s * (s - r.start_s);
                    }
                    Effect::Version(v) => version = *v,
                }
            }
            // Emit keys within a second: series index * 1000 + sub-slot, so
            // every key falls before the tick at (s+1) s.
            let key = |sub: i64| t + idx as i64 * 1000 + sub;
            if let (Some((k, count)), false) = (burst, suppressed) {
                for kk in 0..count {
                    let ev = t + kk * BURST_SPACING_NS;
                    let v = underlying[idx] + ((inj_rng[k].next_u64() % 21) as i64 - 10) as f64;
                    sched.schedule(
                        key(kk),
                        sample_line(def.id, ev, ev + BURST_SPACING_NS, (s * count + kk) as u64, v, version),
                    );
                }
            } else if !suppressed {
                sched.schedule(key(900), sample_line(def.id, t, t + lag_ms * MS, s as u64, value, version));
            }
            if let (Some(k), false) = (late, suppressed) {
                let v = underlying[idx] + ((inj_rng[k].next_u64() % 21) as i64 - 10) as f64;
                sched.schedule(key(901), sample_line(def.id, t - NS, t + 500 * MS, (s - 1) as u64, v, version));
            }
        }

        // Controllers (ADR 13 contracts, declared in topology.json).
        if s % 10 == 0 {
            for z in 0..3 {
                let desired = ((zone_rps[z] + CAPACITY_PER_REPLICA_RPS - 1) / CAPACITY_PER_REPLICA_RPS)
                    .max(MIN_REPLICAS);
                if let Some(cur) = replicas[z] {
                    if cur != desired {
                        let comp = format!("api{{{}}}", ZONES[z]);
                        actions.push(action_line(t, "autoscaler", &comp, "scale", json!({"from": cur, "to": desired})));
                    }
                }
                replicas[z] = Some(desired);
            }
        }
        if s % 5 == 0 {
            if fraud_true_ms > FRAUD_SLO_MS {
                breach += 1;
                if breach == SRE_BREACH_CHECKS {
                    actions.push(action_line(
                        t,
                        "ai-sre-agent",
                        "fraud-gateway{a}",
                        "investigate",
                        json!({"slo_ms": FRAUD_SLO_MS, "true_latency_ms": fraud_true_ms}),
                    ));
                }
            } else {
                breach = 0;
            }
        }
        if s > 0 && s % 60 == 0 {
            actions.push(action_line(t, "operator", "cluster", "reconcile", json!({"drift": 0})));
        }

        sched.schedule((s + 1) * NS, tick_line((s + 1) * NS));
    }
    sched.schedule((duration + 1) * NS, tick_line((duration + 1) * NS));

    let truth = resolved
        .iter()
        .map(|r| {
            hazards::truth_json(
                r.hazard,
                defs[r.idx].id,
                r.start_s * NS,
                (r.end_s + 1) * NS,
            )
        })
        .collect();
    Ok(Simulated {
        input: sched.drain(),
        truth,
        actions,
        topology: topology_json(sc, &defs),
    })
}

/// Declared topology and controller contracts (ADR 12, ADR 13).
pub fn topology_json(sc: &Scenario, defs: &[SeriesDef]) -> String {
    let mut components = vec![
        json!({"name": "customer-load", "kind": "driver"}),
        json!({"name": "collector", "kind": "observability"}),
        json!({"name": "fraud-gateway{a}", "kind": "service", "zone": "a"}),
    ];
    let mut edges = vec![
        json!({"from": "fraud-gateway{a}", "to": "collector", "path": "observability"}),
        json!({"from": "api{a}", "to": "fraud-gateway{a}", "path": "traffic"}),
    ];
    for (z, zone) in ZONES.iter().enumerate() {
        let api = format!("api{{{zone}}}");
        let pay = format!("payment{{{zone}}}");
        let agent = format!("agent{{{zone}}}");
        components.push(json!({"name": api, "kind": "service", "zone": zone.to_string()}));
        components.push(json!({"name": pay, "kind": "service", "zone": zone.to_string()}));
        components.push(json!({"name": agent, "kind": "observability", "zone": zone.to_string()}));
        edges.push(json!({"from": "customer-load", "to": api, "path": "traffic", "share_permille": ZONE_SHARE_PERMILLE[z]}));
        edges.push(json!({"from": api, "to": pay, "path": "traffic"}));
        edges.push(json!({"from": api, "to": agent, "path": "observability"}));
        edges.push(json!({"from": pay, "to": agent, "path": "observability"}));
        edges.push(json!({"from": agent, "to": "collector", "path": "observability"}));
    }
    let series_names = |pred: &dyn Fn(&SeriesDef) -> bool| -> Vec<&'static str> {
        defs.iter().filter(|d| pred(d)).map(|d| d.name).collect()
    };
    let controllers = json!([
        {"name": "autoscaler", "kind": "controller", "targets": ["api{a}", "api{b}", "api{c}"],
         "contract": {"reads": series_names(&|d| d.kind == Kind::Api), "writes": ["scale"],
                      "max_actions_per_min": 6, "reads_from": "true_model_state"}},
        {"name": "operator", "kind": "controller", "targets": ["cluster"],
         "contract": {"reads": [], "writes": ["reconcile"], "max_actions_per_min": 1,
                      "reads_from": "true_model_state"}},
        {"name": "ai-sre-agent", "kind": "controller", "targets": ["fraud-gateway{a}"],
         "contract": {"reads": series_names(&|d| d.kind == Kind::Latency), "writes": ["investigate"],
                      "max_actions_per_min": 12, "reads_from": "true_model_state"}}
    ]);
    let mut text = serde_json::to_string_pretty(&json!({
        "scenario": sc.name,
        "components": components,
        "edges": edges,
        "controllers": controllers,
    }))
    .unwrap();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diurnal_is_bounded_and_smooth() {
        let p = DIURNAL_24H_PERMILLE;
        let lo = *p.iter().min().unwrap();
        let hi = *p.iter().max().unwrap();
        let mut prev = diurnal_permille(0, 0, &p);
        for s in 1..86_400 {
            let v = diurnal_permille(0, s, &p);
            assert!(v >= lo && v <= hi);
            assert!((v - prev).abs() <= 1, "step at {s}: {prev} -> {v}");
            prev = v;
        }
        assert_eq!(diurnal_permille(0, 0, &p), p[0]);
        assert_eq!(diurnal_permille(0, 3600, &p), p[1]);
    }

    #[test]
    fn scheduler_drains_in_time_then_order() {
        let mut s = Scheduler::default();
        s.schedule(5, "c".into());
        s.schedule(1, "a".into());
        s.schedule(1, "b".into());
        assert_eq!(s.drain(), vec!["a", "b", "c"]);
    }

    #[test]
    fn series_ids_are_stable_and_unique() {
        let defs = series_defs();
        assert_eq!(defs.len(), 8);
        let mut ids: Vec<u64> = defs.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 8);
    }
}
