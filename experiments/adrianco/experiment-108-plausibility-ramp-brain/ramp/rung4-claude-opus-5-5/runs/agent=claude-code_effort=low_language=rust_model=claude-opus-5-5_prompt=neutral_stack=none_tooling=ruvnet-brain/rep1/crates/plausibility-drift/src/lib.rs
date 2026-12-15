//! Two-sided CUSUM change detection behind the `Drift` trait (ADR 10, 14).
//!
//! ruVector has CUSUM only inside `neural-trader-coherence`; this small,
//! dependency-free crate is the extraction proposed upstream (ADR 16). It is
//! used by the cold path for hazard 10 and by the model filter for the trend
//! in prediction error (ADR 15).

/// A detector of a sustained shift in a stream of observations.
pub trait Drift {
    /// Feed one observation; returns the current alarm state.
    fn update(&mut self, x: f64) -> DriftState;
    fn state(&self) -> DriftState;
    fn reset(&mut self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriftState {
    /// Still learning the baseline.
    Warmup,
    Stable,
    Up,
    Down,
}

/// Two-sided tabular CUSUM. The baseline mean and scale are learned from the
/// first `warmup` observations; `k` (slack) and `h` (threshold) are in units
/// of that scale, which is floored at `min_scale`.
#[derive(Clone, Debug)]
pub struct Cusum {
    pub k: f64,
    pub h: f64,
    pub warmup: u32,
    pub min_scale: f64,
    n: u32,
    mean: f64,
    m2: f64,
    scale: f64,
    pos: f64,
    neg: f64,
    state: DriftState,
}

impl Cusum {
    pub fn new(k: f64, h: f64, warmup: u32, min_scale: f64) -> Cusum {
        Cusum { k, h, warmup: warmup.max(2), min_scale, n: 0, mean: 0.0, m2: 0.0, scale: 0.0, pos: 0.0, neg: 0.0, state: DriftState::Warmup }
    }

    pub fn baseline(&self) -> (f64, f64) {
        (self.mean, self.scale)
    }
    pub fn statistics(&self) -> (f64, f64) {
        (self.pos, self.neg)
    }
}

impl Default for Cusum {
    fn default() -> Self {
        Cusum::new(0.5, 8.0, 20, 1e-9)
    }
}

impl Drift for Cusum {
    fn update(&mut self, x: f64) -> DriftState {
        if !x.is_finite() {
            return self.state;
        }
        if self.n < self.warmup {
            // Welford for the baseline.
            self.n += 1;
            let d = x - self.mean;
            self.mean += d / self.n as f64;
            self.m2 += d * (x - self.mean);
            if self.n == self.warmup {
                let sd = (self.m2 / (self.n - 1) as f64).sqrt();
                self.scale = sd.max(self.min_scale);
                self.state = DriftState::Stable;
            }
            return self.state;
        }
        let z = (x - self.mean) / self.scale;
        self.pos = (self.pos + z - self.k).max(0.0);
        self.neg = (self.neg - z - self.k).max(0.0);
        self.state = if self.pos > self.h {
            DriftState::Up
        } else if self.neg > self.h {
            DriftState::Down
        } else {
            DriftState::Stable
        };
        self.state
    }

    fn state(&self) -> DriftState {
        self.state
    }

    fn reset(&mut self) {
        *self = Cusum::new(self.k, self.h, self.warmup, self.min_scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(i: u64) -> f64 {
        // deterministic pseudo-noise in [-1, 1]
        let z = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
        (z as f64 / (1u64 << 24) as f64) * 2.0 - 1.0
    }

    #[test]
    fn stable_stream_never_alarms() {
        let mut c = Cusum::default();
        for i in 0..10_000 {
            assert!(matches!(c.update(10.0 + noise(i)), DriftState::Warmup | DriftState::Stable));
        }
    }

    #[test]
    fn detects_slow_upward_drift() {
        let mut c = Cusum::default();
        let mut at = None;
        for i in 0..2000u64 {
            let drift = if i > 100 { (i - 100) as f64 * 0.01 } else { 0.0 };
            if c.update(10.0 + noise(i) + drift) == DriftState::Up && at.is_none() {
                at = Some(i);
            }
        }
        let at = at.expect("drift detected");
        assert!(at > 100 && at < 400, "detected at {at}");
    }

    #[test]
    fn detects_downward_shift_and_resets() {
        let mut c = Cusum::default();
        for i in 0..50 {
            c.update(5.0 + noise(i));
        }
        let mut s = DriftState::Stable;
        for i in 0..50 {
            s = c.update(2.0 + noise(i));
        }
        assert_eq!(s, DriftState::Down);
        c.reset();
        assert_eq!(c.state(), DriftState::Warmup);
        assert_eq!(c.update(f64::NAN), DriftState::Warmup);
    }
}
