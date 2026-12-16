//! The model system: a payment path replicated across three zones (DESIGN.md, Simulator).
//! Each series is one metric of one component in one zone, sampled once per second.
//! Values are integer-valued counters or noisy gauges driven by a triangular diurnal
//! load. Only IEEE arithmetic is used, so output is identical on every platform.

use plausibility_core::thresholds::{Kind, SeriesThresholds};

pub const PERIOD_NS: i64 = 1_000_000_000;

/// (name, requests per second per zone at load 1, base latency in ms)
pub const COMPONENTS: [(&str, f64, f64); 4] = [
    ("customer", 50.0, 150.0),
    ("api", 50.0, 25.0),
    ("fraud", 25.0, 40.0),
    ("payment", 15.0, 60.0),
];
/// (name, load weight)
pub const ZONES: [(&str, f64); 3] = [("a", 1.0), ("b", 1.0), ("c", 0.8)];
pub const METRICS: [&str; 2] = ["requests", "latency_ms"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeriesDef {
    pub id: u64,
    pub comp: usize,
    pub zone: usize,
    pub metric: usize,
}

impl SeriesDef {
    pub fn name(&self) -> String {
        format!("{}/{}/{}", COMPONENTS[self.comp].0, ZONES[self.zone].0, METRICS[self.metric])
    }

    pub fn is_counter(&self) -> bool {
        self.metric == 0
    }
}

/// Series ids are 1..=24, component-major, then zone, then metric.
pub fn series_defs() -> Vec<SeriesDef> {
    let mut v = Vec::new();
    let mut id = 1u64;
    for comp in 0..COMPONENTS.len() {
        for zone in 0..ZONES.len() {
            for metric in 0..METRICS.len() {
                v.push(SeriesDef { id, comp, zone, metric });
                id += 1;
            }
        }
    }
    v
}

/// Triangular diurnal load over the run, between 0.6 and 1.4 of nominal.
pub fn load_factor(t_ns: i64, duration_ns: i64) -> f64 {
    let phase = (t_ns as f64 / duration_ns as f64).fract();
    let tri = (2.0 * phase - 1.0).abs();
    0.6 + 0.8 * tri
}

/// Thresholds the hot path uses for every series of the model.
pub fn thresholds_for(def: &SeriesDef) -> SeriesThresholds {
    if def.is_counter() {
        SeriesThresholds {
            kind: Kind::Counter,
            min: 0.0,
            max: 1e12,
            max_step: 0.0,
            expected_interval_ns: PERIOD_NS,
            infrequent_factor: 2,
            stale_ns: 5 * PERIOD_NS,
            lag_limit_ns: 5 * PERIOD_NS,
            budget: 3,
            sample_keep: 4,
        }
    } else {
        SeriesThresholds {
            kind: Kind::Gauge,
            min: 0.0,
            max: 10_000.0,
            max_step: 2_000.0,
            expected_interval_ns: PERIOD_NS,
            infrequent_factor: 2,
            stale_ns: 5 * PERIOD_NS,
            lag_limit_ns: 5 * PERIOD_NS,
            budget: 3,
            sample_keep: 4,
        }
    }
}
