//! Cold path (ADRs 8, 10, 14). Runs off the hot path on batches of output records and
//! publishes cold flags into the core with a validity deadline.
//! ruVector components are not used in this build; `Drift` is the seam where
//! `ruvector-timesfm` forecast bands would plug in (ADR 10).
use plausibility_core::{flags, Core, Kind, Record};
use std::collections::BTreeMap;

pub trait Drift {
    /// Feed an observation; true when drift beyond threshold is detected.
    fn update(&mut self, x: f64) -> bool;
}

/// Two-sided CUSUM around `target` with slack `k` and decision interval `h`.
#[derive(Clone, Debug)]
pub struct Cusum {
    pub target: f64,
    pub k: f64,
    pub h: f64,
    pos: f64,
    neg: f64,
}
impl Cusum {
    pub fn new(target: f64, k: f64, h: f64) -> Cusum {
        Cusum { target, k, h, pos: 0.0, neg: 0.0 }
    }
    pub fn reset(&mut self) {
        self.pos = 0.0;
        self.neg = 0.0;
    }
}
impl Drift for Cusum {
    fn update(&mut self, x: f64) -> bool {
        let d = x - self.target;
        self.pos = (self.pos + d - self.k).max(0.0);
        self.neg = (self.neg - d - self.k).max(0.0);
        self.pos > self.h || self.neg > self.h
    }
}

/// Canary: a synthetic series with known value, schedule and bounded lag (ADR 14.1).
#[derive(Clone, Debug)]
pub struct Canary {
    pub value: f64,
    pub interval_ns: i64,
    pub max_lag_ns: i64,
    last_t: Option<i64>,
}
impl Canary {
    pub fn new(value: f64, interval_ns: i64, max_lag_ns: i64) -> Canary {
        Canary { value, interval_ns, max_lag_ns, last_t: None }
    }
    /// Check one canary sample record; true if any of value, lag, interval or order failed.
    pub fn check(&mut self, r: &Record) -> bool {
        if r.kind != Kind::Sample {
            return true;
        }
        let mut bad = r.value.to_bits() != self.value.to_bits();
        bad |= r.a - r.t > self.max_lag_ns;
        if let Some(l) = self.last_t {
            bad |= r.t <= l || r.t - l != self.interval_ns;
        }
        self.last_t = Some(self.last_t.map_or(r.t, |l| l.max(r.t)));
        bad
    }
}

/// Conservation (requests in is about requests out plus errors) over a declared topology edge.
pub fn conservation_violated(inflow: f64, outflow: f64, errors: f64, tolerance: f64) -> bool {
    let expect = outflow + errors;
    (inflow - expect).abs() > tolerance * inflow.abs().max(1.0)
}

/// Hazard 2: a signal reads zero while all neighbours it depends on are non-zero.
pub fn zeroed(value: f64, neighbours: &[f64]) -> bool {
    value == 0.0 && !neighbours.is_empty() && neighbours.iter().all(|n| *n != 0.0)
}

/// Hazard 9: versions of one signal's producers disagree.
pub fn version_mismatch(versions: &[&str]) -> bool {
    versions.windows(2).any(|w| w[0] != w[1])
}

/// The cold path state: canaries, per-series baselines, publication into the hot path.
#[derive(Default)]
pub struct ColdPath {
    canaries: BTreeMap<u64, Canary>,
    drift: BTreeMap<u64, Cusum>,
    pending: BTreeMap<u64, u16>,
    pub validity_ns: i64,
}

impl ColdPath {
    pub fn new(validity_ns: i64) -> ColdPath {
        ColdPath { validity_ns, ..Default::default() }
    }
    pub fn add_canary(&mut self, series: u64, c: Canary) {
        self.canaries.insert(series, c);
    }
    /// Track lag (ns) drift of a series against its baseline.
    pub fn add_lag_baseline(&mut self, series: u64, baseline_ns: f64, k: f64, h: f64) {
        self.drift.insert(series, Cusum::new(baseline_ns, k, h));
    }
    pub fn flag(&mut self, series: u64, f: u16) {
        *self.pending.entry(series).or_insert(0) |= f & flags::COLD_MASK;
    }
    /// Consume a micro-batch of hot-path output records (ADR 8 downstream).
    pub fn ingest(&mut self, batch: &[Record]) {
        for r in batch {
            if let Some(c) = self.canaries.get_mut(&r.series) {
                if c.check(r) {
                    self.flag(r.series, flags::DEGRADATION);
                }
            }
            let mut drifted = false;
            if let Some(d) = self.drift.get_mut(&r.series) {
                if r.kind == Kind::Sample && d.update((r.a - r.t) as f64) {
                    drifted = true;
                    d.reset();
                }
            }
            if drifted {
                self.flag(r.series, flags::DEGRADATION);
            }
        }
    }
    /// Publish pending cold flags, valid for `validity_ns` after `now`. Returns series published.
    pub fn publish(&mut self, core: &mut Core, now: i64, series: &[u64]) -> usize {
        let until = now.saturating_add(self.validity_ns);
        let mut n = 0;
        for s in series {
            let f = self.pending.get(s).copied().unwrap_or(0);
            if core.set_cold(*s, f, until) {
                n += 1;
            }
        }
        self.pending.clear();
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plausibility_core::{Config, Sample};

    const S: i64 = 1_000_000_000;

    #[test]
    fn cusum_detects_slow_drift_but_not_noise() {
        let mut c = Cusum::new(100.0, 1.0, 20.0);
        for i in 0..200 {
            assert!(!c.update(100.0 + if i % 2 == 0 { 1.0 } else { -1.0 }));
        }
        let mut hit = None;
        for i in 0..100 {
            if c.update(100.0 + 0.2 * i as f64 + 3.0) {
                hit = Some(i);
                break;
            }
        }
        assert!(hit.is_some());
        let mut down = Cusum::new(0.0, 0.5, 5.0);
        assert!((0..50).any(|_| down.update(-3.0)), "two-sided");
    }

    #[test]
    fn cross_signal_checks() {
        assert!(zeroed(0.0, &[5.0, 7.0]));
        assert!(!zeroed(0.0, &[5.0, 0.0]));
        assert!(!zeroed(1.0, &[5.0]));
        assert!(conservation_violated(100.0, 40.0, 5.0, 0.1));
        assert!(!conservation_violated(100.0, 95.0, 5.0, 0.1));
        assert!(version_mismatch(&["1.2", "1.3"]));
        assert!(!version_mismatch(&["1.2", "1.2"]));
    }

    fn feed(core: &mut Core, id: u64, t: i64, a: i64, v: f64, out: &mut Vec<Record>) {
        let s = Sample { series: id, t, a, seq: None, value: v, counter: false };
        core.observe(&s, |r| out.push(*r));
    }

    #[test]
    fn canary_failure_raises_degradation_through_the_core() {
        let mut core = Core::new(Config { cold_enabled: true, ..Config::default() });
        let mut cold = ColdPath::new(60 * S);
        cold.add_canary(9, Canary::new(42.0, S, 2 * S));
        let mut out = vec![];
        for k in 0..5 {
            feed(&mut core, 9, k * S, k * S, 42.0, &mut out);
        }
        cold.ingest(&out);
        cold.publish(&mut core, 5 * S, &[9]);
        let mut r = vec![];
        feed(&mut core, 9, 5 * S, 5 * S, 42.0, &mut r);
        assert_eq!(r[0].verdict.flags, 0, "healthy canary: cold flags valid and empty");
        // path degrades: wrong value and added lag
        let mut bad = vec![];
        feed(&mut core, 9, 6 * S, 9 * S, 41.0, &mut bad);
        cold.ingest(&bad);
        cold.publish(&mut core, 9 * S, &[9]);
        let mut r = vec![];
        feed(&mut core, 9, 7 * S, 9 * S + 1, 42.0, &mut r);
        assert_ne!(r[0].verdict.flags & flags::DEGRADATION, 0);
    }

    #[test]
    fn expired_cold_results_are_unchecked_not_passed() {
        let mut core = Core::new(Config { cold_enabled: true, ..Config::default() });
        let mut cold = ColdPath::new(2 * S);
        cold.publish(&mut core, 0, &[1]);
        let mut r = vec![];
        feed(&mut core, 1, S, S, 1.0, &mut r);
        assert_eq!(r[0].verdict.flags, 0);
        feed(&mut core, 1, 3 * S, 3 * S, 1.0, &mut r);
        assert_eq!(r[1].verdict.flags, flags::UNCHECKED);
    }

    #[test]
    fn lag_baseline_drift_flags_degradation() {
        let mut cold = ColdPath::new(S);
        cold.add_lag_baseline(1, 0.0, 1e6, 5e7);
        let mut core = Core::new(Config::default());
        let mut out = vec![];
        for k in 0..60 {
            feed(&mut core, 1, k * S, k * S + k * 10_000_000, 1.0, &mut out); // lag grows 10 ms per sample
        }
        cold.ingest(&out);
        assert_ne!(cold.pending.get(&1).copied().unwrap_or(0) & flags::DEGRADATION, 0);
    }
}
