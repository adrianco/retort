//! Two-sided CUSUM, the test ADR 14 uses for drift and ADR 15 for prediction
//! error. Input is the normalised error, so `k` and `h` are in units of the
//! expected effect's magnitude.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoSidedCusum {
    k: f64,
    h: f64,
    hi: f64,
    lo: f64,
}

impl TwoSidedCusum {
    /// `k` is the slack (allowance) per sample, `h` the alarm threshold.
    pub fn new(k: f64, h: f64) -> Self {
        TwoSidedCusum { k, h, hi: 0.0, lo: 0.0 }
    }

    /// Add one normalised error sample. Returns true on an alarm; the
    /// statistics then reset, so the next alarm needs fresh evidence.
    pub fn update(&mut self, z: f64) -> bool {
        if !z.is_finite() {
            return false;
        }
        self.hi = (self.hi + z - self.k).max(0.0);
        self.lo = (self.lo - z - self.k).max(0.0);
        if self.hi > self.h || self.lo > self.h {
            self.hi = 0.0;
            self.lo = 0.0;
            true
        } else {
            false
        }
    }

    /// Upward and downward statistics (for display).
    pub fn statistics(&self) -> (f64, f64) {
        (self.hi, self.lo)
    }
}
