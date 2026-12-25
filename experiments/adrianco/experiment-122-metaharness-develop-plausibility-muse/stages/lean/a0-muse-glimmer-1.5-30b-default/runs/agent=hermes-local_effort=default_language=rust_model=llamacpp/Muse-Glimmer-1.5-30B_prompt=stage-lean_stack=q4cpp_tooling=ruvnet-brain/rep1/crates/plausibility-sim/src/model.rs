//! The model system (ADR 12): customer load, API, and the downstream payment service,
//! replicated across zones a, b and c, with an observability canary.
//!
//! The model is computed once per scenario as a truth signal per series and second, with
//! no injections applied. The injectors in `generate` then change what is emitted, so the
//! model and the faults stay separate and the ground truth is exact.

use std::collections::BTreeMap;

use plausibility_core::config::{SeriesConfig, TableBuilder};

use crate::prng::Xoshiro256;

/// Signal names within a zone, in series order.
pub const SIGNALS: [&str; 6] = [
    "up.load_rps",
    "svc.throughput_rps",
    "svc.requests_total",
    "svc.latency_ms",
    "down.throughput_rps",
    "canary.value",
];
pub const ZONES: [char; 3] = ['a', 'b', 'c'];
pub const SIGNALS_PER_ZONE: usize = SIGNALS.len();
/// Number of signals across all zones.
pub const TOTAL_SIGNALS: usize = ZONES.len() * SIGNALS_PER_ZONE;
/// Index within a zone of the throughput gauge that most injections target.
pub const THROUGHPUT: usize = 1;
/// Index within a zone of the cumulative request counter.
pub const COUNTER: usize = 2;
/// Length of the diurnal cycle used by the load model, in seconds.
const CYCLE_S: u64 = 600;
const CYCLE_AMPLITUDE: f64 = 60.0;

/// Series id of `signal` in `zone`: 101 is zone a's throughput, 102 its request counter.
pub fn series_id(index: usize) -> u64 {
    let zone = index / SIGNALS_PER_ZONE;
    let sig = index % SIGNALS_PER_ZONE;
    (zone as u64 + 1) * 100 + sig as u64
}

/// Index (zone-major) of a series id, if it is one of the model's series.
pub fn index_of_series(series: u64) -> Option<usize> {
    (0..TOTAL_SIGNALS).find(|&i| series_id(i) == series)
}

/// Canonical name such as `svc.throughput_rps{a}`.
pub fn signal_name(index: usize) -> String {
    format!(
        "{}{{{}}}",
        SIGNALS[index % SIGNALS_PER_ZONE],
        ZONES[index / SIGNALS_PER_ZONE]
    )
}

/// Parses a canonical name to a series index.
pub fn parse_signal(name: &str) -> Result<usize, String> {
    (0..TOTAL_SIGNALS)
        .find(|&i| signal_name(i) == name)
        .ok_or_else(|| format!("unknown signal `{name}`"))
}

/// Truth signals for one scenario: `values[index][second]` and the counter's raw value.
pub struct Model {
    values: Vec<Vec<f64>>,
    counter: Vec<Vec<u64>>,
}

impl Model {
    /// Builds the truth for seconds `0..=duration_s`.
    pub fn build(seed: u64, duration_s: u64) -> Model {
        let mut rng = Xoshiro256::from_seed(seed);
        let n = duration_s as usize + 1;
        let mut values = vec![vec![0.0f64; n]; TOTAL_SIGNALS];
        let mut counter = vec![vec![0u64; n]; TOTAL_SIGNALS];
        let mut cum = [0u64; ZONES.len()];
        let zone_scale = [1.0f64, 0.9, 1.1];
        for k in 0..n {
            let tri = triangle(k as u64);
            for zone in 0..ZONES.len() {
                let base = (100.0 + tri / 3.0) * zone_scale[zone];
                let load = base + 3.0 * rng.signed_unit();
                let thr = load * 0.98 + 0.5 * rng.signed_unit();
                let lat = 40.0 + 5.0 * rng.signed_unit();
                let down = thr * 0.9 + 0.5 * rng.signed_unit();
                cum[zone] += thr.max(0.0).round() as u64;
                let z = zone * SIGNALS_PER_ZONE;
                values[z][k] = load;
                values[z + THROUGHPUT][k] = thr;
                counter[z + COUNTER][k] = 1_000_000_000 + cum[zone];
                values[z + COUNTER][k] = counter[z + COUNTER][k] as f64;
                values[z + 3][k] = lat;
                values[z + 4][k] = down;
                values[z + 5][k] = 42.0;
            }
        }
        Model { values, counter }
    }

    pub fn value(&self, index: usize, second: u64) -> f64 {
        self.values[index][second as usize]
    }

    pub fn counter(&self, index: usize, second: u64) -> u64 {
        self.counter[index][second as usize]
    }
}

/// Integer triangle wave between 0 and `CYCLE_AMPLITUDE`, so the model needs no libm.
fn triangle(k: u64) -> f64 {
    let phase = k % CYCLE_S;
    let half = CYCLE_S / 2;
    let v = if phase < half {
        phase * CYCLE_AMPLITUDE as u64 / half
    } else {
        (CYCLE_S - phase) * CYCLE_AMPLITUDE as u64 / half
    };
    v as f64
}

/// The validated configuration the filter uses for each model series (SPEC section 9).
pub fn series_config(index: usize) -> SeriesConfig {
    let base = SeriesConfig::default();
    match index % SIGNALS_PER_ZONE {
        0 => SeriesConfig { lo: 0.0, hi: 1e5, max_step: 50.0, ..base },
        1 => SeriesConfig { lo: 0.0, hi: 1e5, max_step: 30.0, ..base },
        2 => SeriesConfig {
            lo: 0.0,
            hi: f64::INFINITY,
            monotonic: true,
            type_min: 0.0,
            type_max: 4_294_967_295.0,
            max_step: 1e6,
            ..base
        },
        3 => SeriesConfig { lo: 0.0, hi: 1e4, max_step: 100.0, ..base },
        4 => SeriesConfig { lo: 0.0, hi: 1e5, max_step: 30.0, ..base },
        _ => SeriesConfig { lo: 41.0, hi: 43.0, max_step: 0.5, ..base },
    }
}

/// The table the simulator streams first: one per-series entry for every model series.
pub fn table(version: u16) -> TableBuilder {
    let mut b = TableBuilder::new(version);
    let mut series = BTreeMap::new();
    for i in 0..TOTAL_SIGNALS {
        series.insert(series_id(i), series_config(i));
    }
    b.series = series;
    b
}
