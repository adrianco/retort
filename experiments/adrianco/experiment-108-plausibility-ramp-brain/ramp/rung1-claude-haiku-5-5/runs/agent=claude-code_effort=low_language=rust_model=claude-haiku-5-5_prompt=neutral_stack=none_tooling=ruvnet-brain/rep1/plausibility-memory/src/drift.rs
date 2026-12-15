//! Two-sided CUSUM (ADR 14). The baseline is the mean of the first `warmup` observations.

use crate::traits::Drift;

#[derive(Clone, Copy, Debug)]
pub struct CusumParams {
    /// Slack: deviations below `k` are ignored.
    pub k: f64,
    /// Decision threshold.
    pub h: f64,
    /// Observations used to estimate the baseline.
    pub warmup: u32,
}

impl Default for CusumParams {
    fn default() -> Self {
        CusumParams { k: 0.5, h: 5.0, warmup: 8 }
    }
}

#[derive(Clone, Debug)]
pub struct Cusum {
    p: CusumParams,
    n: u32,
    sum: f64,
    mu: f64,
    pos: f64,
    neg: f64,
}

impl Cusum {
    pub fn new(p: CusumParams) -> Self {
        Cusum { p, n: 0, sum: 0.0, mu: 0.0, pos: 0.0, neg: 0.0 }
    }
}

impl Drift for Cusum {
    fn observe(&mut self, x: f64) -> bool {
        if !x.is_finite() {
            return false;
        }
        if self.n < self.p.warmup {
            self.n += 1;
            self.sum += x;
            self.mu = self.sum / self.n as f64;
            return false;
        }
        let dev = x - self.mu;
        self.pos = (self.pos + dev - self.p.k).max(0.0);
        self.neg = (self.neg - dev - self.p.k).max(0.0);
        if self.pos > self.p.h || self.neg > self.p.h {
            *self = Cusum::new(self.p);
            return true;
        }
        false
    }
}
