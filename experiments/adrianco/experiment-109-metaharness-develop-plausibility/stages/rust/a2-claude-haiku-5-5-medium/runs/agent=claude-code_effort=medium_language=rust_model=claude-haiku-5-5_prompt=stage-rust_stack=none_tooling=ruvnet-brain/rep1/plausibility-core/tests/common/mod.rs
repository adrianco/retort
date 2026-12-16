#![allow(dead_code)]
use plausibility_core::thresholds::{Kind, SeriesThresholds, ThresholdTable};
use plausibility_core::{Engine, EngineConfig, Record, Sample};

pub const S: i64 = 1_000_000_000;
pub const MS: i64 = 1_000_000;

pub fn sample(series: u64, t_ns: i64, value: f64) -> Sample {
    Sample { series, event_ns: t_ns, arrival_ns: t_ns, seq: None, value }
}

pub fn gauge() -> SeriesThresholds {
    SeriesThresholds {
        kind: Kind::Gauge,
        min: 0.0,
        max: 1000.0,
        max_step: 0.0,
        expected_interval_ns: S,
        infrequent_factor: 2,
        stale_ns: 5 * S,
        lag_limit_ns: 5 * S,
        budget: 0,
        sample_keep: 1,
    }
}

pub fn engine_with(th: SeriesThresholds) -> Engine {
    let table = ThresholdTable::new(7, th);
    Engine::new(EngineConfig { window_ns: S, global_budget: 0, max_series: 64 }, table).unwrap()
}

pub fn engine_default(th: SeriesThresholds) -> Engine {
    engine_with(th)
}

pub fn run(e: &mut Engine, samples: &[Sample]) -> Vec<Record> {
    let mut out = Vec::new();
    for s in samples {
        e.observe(*s, &mut out);
    }
    out
}

pub fn flushed(e: &mut Engine, mut out: Vec<Record>) -> Vec<Record> {
    e.flush(&mut out);
    out
}

pub fn total_count(recs: &[Record]) -> u64 {
    recs.iter().map(|r| r.count).sum()
}
