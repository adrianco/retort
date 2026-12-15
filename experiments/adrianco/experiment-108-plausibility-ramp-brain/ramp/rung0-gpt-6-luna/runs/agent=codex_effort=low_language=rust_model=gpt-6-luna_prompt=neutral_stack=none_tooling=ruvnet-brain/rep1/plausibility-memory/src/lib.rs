//! Cold-path interfaces and dependency-free fallback algorithms.
//! Concrete ruVector adapters can implement these traits without entering the hot path.
use plausibility_core::{FLAG_COORDINATION, FLAG_CORRUPTED, FLAG_DEGRADATION, FLAG_ZEROED};

pub trait Topology {
    fn neighbours(&self, signal: &str) -> &[String];
}
pub trait Coherence {
    fn contradiction(&self, signal: &str, value: f64, peers: &[(String, f64)]) -> bool;
}
pub trait Absence {
    fn absent(&self, signal: &str, expected: bool, observed: bool) -> bool;
}
pub trait Forecast {
    fn outside_band(&self, signal: &str, value: f64) -> bool;
}
pub trait Clusterer {
    fn cluster(&mut self, fingerprint: u64) -> u64;
}
pub trait Gate {
    fn permit(&self, evidence: u8) -> bool;
}
pub trait Drift {
    fn update(&mut self, value: i64) -> bool;
}

#[derive(Clone, Debug)]
pub struct Cusum {
    mean: i64,
    allowance: i64,
    threshold: i64,
    positive: i64,
    negative: i64,
    samples: u32,
}
impl Cusum {
    pub fn new(allowance: i64, threshold: i64) -> Self {
        Self {
            mean: 0,
            allowance,
            threshold,
            positive: 0,
            negative: 0,
            samples: 0,
        }
    }
}
impl Drift for Cusum {
    fn update(&mut self, value: i64) -> bool {
        self.samples = self.samples.saturating_add(1);
        if self.samples == 1 {
            self.mean = value;
            return false;
        }
        let delta = value.saturating_sub(self.mean);
        self.positive = 0.max(
            self.positive
                .saturating_add(delta)
                .saturating_sub(self.allowance),
        );
        self.negative = 0.max(
            self.negative
                .saturating_sub(delta)
                .saturating_sub(self.allowance),
        );
        self.mean = self
            .mean
            .saturating_add((value.saturating_sub(self.mean)) / 8);
        self.positive >= self.threshold || self.negative >= self.threshold
    }
}

pub fn cross_signal_flags(
    signal: &str,
    value: f64,
    peers: &[(String, f64)],
    topology: &impl Topology,
    coherence: &impl Coherence,
) -> u16 {
    let expected = topology.neighbours(signal);
    let busy = peers.iter().any(|(n, v)| expected.contains(n) && *v != 0.0);
    if value == 0.0 && busy {
        FLAG_ZEROED
    } else if coherence.contradiction(signal, value, peers) {
        FLAG_CORRUPTED
    } else {
        0
    }
}
pub fn cold_unavailable_flags() -> u16 {
    FLAG_ZEROED | FLAG_CORRUPTED | FLAG_COORDINATION | FLAG_DEGRADATION
}
pub fn canary_failed() -> u16 {
    FLAG_DEGRADATION
}

#[cfg(test)]
mod tests {
    use super::*;
    struct T(Vec<String>);
    impl Topology for T {
        fn neighbours(&self, _: &str) -> &[String] {
            &self.0
        }
    }
    struct C;
    impl Coherence for C {
        fn contradiction(&self, _: &str, _: f64, _: &[(String, f64)]) -> bool {
            false
        }
    }
    #[test]
    fn cusum_detects_sustained_shift() {
        let mut d = Cusum::new(1, 5);
        for _ in 0..5 {
            d.update(10);
        }
        assert!(d.update(40));
    }
    #[test]
    fn topology_detects_zero_against_busy_neighbour() {
        let t = T(vec!["peer".into()]);
        assert_eq!(
            cross_signal_flags("a", 0., &[("peer".into(), 2.)], &t, &C),
            FLAG_ZEROED
        )
    }
    #[test]
    fn canary_marks_path_degradation() {
        assert_ne!(canary_failed() & FLAG_DEGRADATION, 0)
    }
}
