//! Two-sided CUSUM drift detection behind the `Drift` trait (ADRs 10, 14).
pub trait Drift {
    fn update(&mut self, x: f64);
    fn alarm(&self) -> bool;
}

#[derive(Clone, Debug)]
pub struct Cusum { k: f64, h: f64, warmup: usize, n: usize, sum: f64, mu: f64, pub hi: f64, pub lo: f64 }

impl Cusum {
    pub fn new(k: f64, h: f64, warmup: usize) -> Cusum { Cusum { k, h, warmup, n: 0, sum: 0.0, mu: 0.0, hi: 0.0, lo: 0.0 } }
    pub fn baseline(&self) -> Option<f64> { if self.n >= self.warmup { Some(self.mu) } else { None } }
}

impl Drift for Cusum {
    fn update(&mut self, x: f64) {
        if !x.is_finite() { return; }
        if self.n < self.warmup {
            self.n += 1; self.sum += x; self.mu = self.sum / self.n as f64;
            return;
        }
        // Winsorise each step to 5k and cap the statistics at 2h, so one
        // outlier cannot latch an alarm and recovery is bounded.
        let d = (x - self.mu).clamp(-5.0 * self.k, 5.0 * self.k);
        self.hi = (self.hi + d - self.k).clamp(0.0, 2.0 * self.h);
        self.lo = (self.lo - d - self.k).clamp(0.0, 2.0 * self.h);
    }
    fn alarm(&self) -> bool { self.hi > self.h || self.lo > self.h }
}
