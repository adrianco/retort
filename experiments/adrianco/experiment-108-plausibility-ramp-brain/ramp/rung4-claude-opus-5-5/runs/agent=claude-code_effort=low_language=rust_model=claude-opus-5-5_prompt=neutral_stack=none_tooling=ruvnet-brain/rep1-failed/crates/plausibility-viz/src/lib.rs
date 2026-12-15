//! `plausibility-viz`: builds the event payload for the demo view and
//! renders it as a self-contained HTML page (ADR 11). The same payload is
//! served live by the `plausibility-viz serve` command.

use plausibility_core::{Config, Filter, Record};
use plausibility_memory::{run_cold, MinCutCoherence};
use plausibility_sim::jsonl::Op;
use plausibility_sim::{score, simulate, topology, Scenario, SEC};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Instant;

pub const PAGE: &str = include_str!("../assets/index.html");

#[derive(Serialize)]
pub struct Health {
    pub hot_ns_per_sample: f64,
    pub samples: u64,
    pub records: u64,
    pub series: usize,
    pub suppressed: u64,
    pub cold_batches: u64,
    pub cold_tables: usize,
}

/// Compact record for the view: [series index, kind, first_ms, last_ms,
/// value, count, confidence, flags, rung, hot_flags].
fn compact(r: &Record, hot_flags: u16, idx: &std::collections::HashMap<u64, usize>) -> Value {
    let v = if r.value.is_finite() { json!(r.value) } else { Value::Null };
    json!([
        idx.get(&r.series).copied().unwrap_or(usize::MAX),
        r.kind.name(),
        r.first_ns as f64 / 1e6,
        r.last_ns as f64 / 1e6,
        v,
        r.count,
        r.verdict.confidence,
        r.verdict.flags,
        r.verdict.rung,
        hot_flags
    ])
}

/// Run a scenario through simulator, hot path and cold path and build the
/// payload the view consumes.
pub fn build_payload(sc: &Scenario, ground_truth: bool) -> Value {
    let sim = simulate(sc, &Config::default());
    // Hot path, timed (filter health).
    let mut f = Filter::new(Config::default());
    let mut hot = Vec::new();
    let mut samples = 0u64;
    let t0 = Instant::now();
    for op in &sim.ops {
        match op {
            Op::Reset(c) => f = Filter::new(*c),
            Op::Sample { sample, .. } => {
                samples += 1;
                f.observe(sample, |r| hot.push(*r))
            }
            Op::Tick(t) => f.tick(*t, |r| hot.push(*r)),
            Op::Flush => f.flush(|r| hot.push(*r)),
            Op::Cold { series, flags, valid_until_ns } => {
                f.apply_cold(*series, *flags, *valid_until_ns);
            }
        }
    }
    let hot_ns = t0.elapsed().as_nanos() as f64 / samples.max(1) as f64;
    let (rejudged, tables, cp) = run_cold(&sim.ops, &hot, &sim.catalog, topology(), SEC);
    let sc_score = score::score(&rejudged, &sim.truth);
    let idx = sim.catalog.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let records: Vec<Value> = rejudged.iter().zip(&hot).map(|(r, h)| compact(r, h.verdict.flags, &idx)).collect();
    let stats = f.stats();
    json!({
        "scenario": { "name": sc.name, "description": sc.description, "duration_s": sc.duration_s },
        "catalog": sim.catalog,
        "topology": topology(),
        "records": records,
        "truth": if ground_truth { json!(sim.truth) } else { json!([]) },
        "score": if ground_truth { json!(sc_score) } else { Value::Null },
        "boundary": cp.incoherent_boundary(&MinCutCoherence),
        "health": Health {
            hot_ns_per_sample: hot_ns,
            samples,
            records: stats.records_out,
            series: f.series_count(),
            suppressed: stats.suppressed,
            cold_batches: cp.batches,
            cold_tables: tables.len(),
        },
        "flag_names": plausibility_core::FLAG_NAMES,
    })
}

/// A self-contained HTML page with the payload embedded.
pub fn render_html(payload: &Value) -> String {
    let data = payload.to_string().replace("</", "<\\/");
    PAGE.replace("/*__PAYLOAD__*/null", &data)
}
